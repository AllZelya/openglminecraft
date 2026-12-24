//! Window, input and the main loop.

mod atlas;
mod blocks;
mod chunk;
mod game;
mod gfx;
mod mesher;
mod noise;
mod player;
mod raycast;
mod renderer;
mod terrain;
#[cfg(test)]
mod tests;
mod world;

use game::Game;
use glutin::config::{ConfigTemplateBuilder, GlConfig};
use glutin::context::{ContextApi, ContextAttributesBuilder, GlProfile, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::prelude::*;
use glutin::surface::{Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use renderer::{Renderer, View};
use std::error::Error;
use std::num::NonZeroU32;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winit::application::ApplicationHandler;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::keyboard::{KeyCode, PhysicalKey};
use winit::window::{CursorGrabMode, Fullscreen, Window, WindowId};

const TITLE: &str = "OpenGL Minecraft (Rust)";
/// frames between spawning and the automatic screenshot
const SCREENSHOT_FRAME: u32 = 120;

struct Graphics {
    // declared before the context: OpenGL objects are deleted while it still exists
    renderer: Renderer,
    gl: gfx::Gl,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    window: Window,
}

impl Graphics {
    fn new(event_loop: &ActiveEventLoop) -> Result<Self, Box<dyn Error>> {
        let attributes = Window::default_attributes().with_title(TITLE).with_inner_size(PhysicalSize::new(1280, 720));
        let (window, config) = DisplayBuilder::new().with_window_attributes(Some(attributes)).build(
            event_loop,
            ConfigTemplateBuilder::new().with_depth_size(24),
            |configs| configs.min_by_key(|c| c.num_samples()).expect("no OpenGL config available"),
        )?;
        let window = window.ok_or("the window was not created")?;

        if let Some(monitor) = window.current_monitor() {
            let (screen, size, origin) = (monitor.size(), window.outer_size(), monitor.position());
            window.set_outer_position(PhysicalPosition::new(
                origin.x + (screen.width as i32 - size.width as i32) / 2,
                origin.y + (screen.height as i32 - size.height as i32) / 2,
            ));
        }

        let display = config.display();
        let attributes = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .with_profile(GlProfile::Core)
            .build(Some(window.window_handle()?.as_raw()));
        let surface_attributes = window.build_surface_attributes(Default::default())?;
        // SAFETY: the window outlives the surface and the context (see the field order)
        let (surface, context, gl) = unsafe {
            let surface = display.create_window_surface(&config, &surface_attributes)?;
            let context = display.create_context(&config, &attributes)?.make_current(&surface)?;
            let gl = glow::Context::from_loader_function_cstr(|name| display.get_proc_address(name).cast());
            (surface, context, Rc::new(gl))
        };
        if let Err(e) = surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::MIN)) {
            eprintln!("VSync is not available: {e}");
        }

        Ok(Self { renderer: Renderer::new(gl.clone())?, gl, surface, context, window })
    }
}

struct App {
    game: Game,
    graphics: Option<Graphics>,
    auto_screenshot: Option<PathBuf>,
    screenshot_requested: bool,
    mouse_grabbed: bool,
    frames_since_spawn: u32,
    last_frame: Instant,
    title_time: Instant,
    title_frames: u32,
    error: Option<Box<dyn Error>>,
}

impl App {
    fn set_mouse_grab(&mut self, grab: bool) {
        let Some(g) = &self.graphics else { return };
        let window = &g.window;
        if grab {
            let result = window
                .set_cursor_grab(CursorGrabMode::Locked)
                .or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            if let Err(e) = result {
                eprintln!("Could not capture the mouse: {e}");
            }
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            self.game.release_input();
        }
        window.set_cursor_visible(!grab);
        self.mouse_grabbed = grab;
    }

    fn key(&mut self, event_loop: &ActiveEventLoop, event: KeyEvent) {
        let PhysicalKey::Code(code) = event.physical_key else { return };
        let down = event.state == ElementState::Pressed;
        let controls = &mut self.game.controls;
        match code {
            KeyCode::KeyW => controls.forward = down,
            KeyCode::KeyS => controls.back = down,
            KeyCode::KeyA => controls.left = down,
            KeyCode::KeyD => controls.right = down,
            KeyCode::Space => controls.jump = down,
            KeyCode::ShiftLeft => controls.down = down,
            KeyCode::ControlLeft => controls.sprint = down,
            _ if !down || event.repeat => {}
            KeyCode::Escape if self.mouse_grabbed => self.set_mouse_grab(false),
            KeyCode::Escape => event_loop.exit(),
            KeyCode::KeyF => self.game.player.flying = !self.game.player.flying,
            KeyCode::F2 => self.screenshot_requested = true,
            KeyCode::F11 => {
                if let Some(g) = &self.graphics {
                    let fullscreen = g.window.fullscreen().is_none().then_some(Fullscreen::Borderless(None));
                    g.window.set_fullscreen(fullscreen);
                }
            }
            _ => {
                const DIGITS: [KeyCode; 9] = [
                    KeyCode::Digit1,
                    KeyCode::Digit2,
                    KeyCode::Digit3,
                    KeyCode::Digit4,
                    KeyCode::Digit5,
                    KeyCode::Digit6,
                    KeyCode::Digit7,
                    KeyCode::Digit8,
                    KeyCode::Digit9,
                ];
                if let Some(slot) = DIGITS.iter().position(|&d| d == code) {
                    self.game.selected = slot;
                }
            }
        }
    }

    fn mouse_button(&mut self, button: MouseButton, state: ElementState) {
        let down = state == ElementState::Pressed;
        if !self.mouse_grabbed {
            // the first click only captures the mouse
            if down && button == MouseButton::Left {
                self.set_mouse_grab(true);
            }
            return;
        }
        let target = match button {
            MouseButton::Left => &mut self.game.break_button,
            MouseButton::Right => &mut self.game.place_button,
            MouseButton::Middle => {
                if down {
                    self.game.pick_block();
                }
                return;
            }
            _ => return,
        };
        if down {
            target.press();
        } else {
            target.release();
        }
    }

    fn frame(&mut self, event_loop: &ActiveEventLoop) -> Result<(), Box<dyn Error>> {
        let dt = self.last_frame.elapsed().as_secs_f32().min(0.05);
        self.last_frame = Instant::now();
        self.game.update(dt);

        let Some(g) = &mut self.graphics else { return Ok(()) };
        let game = &mut self.game;
        let centre = world::chunk_coord_of(game.player.position);
        g.renderer.update_meshes(&mut game.world, centre)?;

        if !game.spawned && game.world.is_ready_around(game.player.position) && g.renderer.has_mesh(centre) {
            game.spawn();
            if self.auto_screenshot.is_some() {
                // overview shot: hover above the spawn point looking down at the terrain
                game.player.flying = true;
                game.player.position.y += 30.0;
                game.player.pitch = -30.0;
            }
        }

        let size = g.window.inner_size();
        if size.width == 0 || size.height == 0 {
            // minimised: nothing to draw and no vsync to wait for
            std::thread::sleep(Duration::from_millis(15));
            return Ok(());
        }

        let view = View {
            eye: game.player.eye(),
            front: game.player.front(),
            target: game.target.map(|hit| hit.block),
            hotbar: &game.hotbar,
            selected: game.selected,
        };
        g.renderer.draw(&game.world, game.spawned.then_some(&view), size.width, size.height);

        if std::mem::take(&mut self.screenshot_requested) {
            let now = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            let dir = std::env::current_exe()?.with_file_name("screenshots");
            if let Err(e) = gfx::save_screenshot(&g.gl, size.width, size.height, &dir.join(format!("{now}.png"))) {
                eprintln!("Could not save the screenshot: {e}");
            }
        }
        if game.spawned {
            self.frames_since_spawn += 1;
        }
        if let Some(path) = self.auto_screenshot.take_if(|_| self.frames_since_spawn >= SCREENSHOT_FRAME) {
            gfx::save_screenshot(&g.gl, size.width, size.height, &path)?;
            event_loop.exit();
        }

        g.window.pre_present_notify();
        g.surface.swap_buffers(&g.context)?;
        self.update_title();
        Ok(())
    }

    fn update_title(&mut self) {
        self.title_frames += 1;
        let elapsed = self.title_time.elapsed().as_secs_f32();
        if elapsed < 0.5 {
            return;
        }
        let fps = (self.title_frames as f32 / elapsed).round();
        self.title_frames = 0;
        self.title_time = Instant::now();

        let game = &self.game;
        let chunks = game.world.loaded_chunks();
        let title = if game.spawned {
            let p = game.player.position;
            let mode = if game.player.flying {
                "Flying"
            } else if game.player.in_water {
                "Swimming"
            } else {
                "Walking"
            };
            let block = game.hotbar[game.selected].name();
            format!(
                "{TITLE} | {fps} FPS | XYZ {:.1} {:.1} {:.1} | {mode} | Block: {block} | Chunks: {chunks} | Seed: {}",
                p.x, p.y, p.z, game.seed
            )
        } else {
            format!("{TITLE} | Loading world... ({chunks} chunks)")
        };
        if let Some(g) = &self.graphics {
            g.window.set_title(&title);
        }
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.graphics.is_some() {
            return;
        }
        match Graphics::new(event_loop) {
            Ok(graphics) => {
                self.graphics = Some(graphics);
                self.last_frame = Instant::now();
                if self.auto_screenshot.is_none() {
                    self.set_mouse_grab(true);
                }
            }
            Err(e) => {
                self.error = Some(e);
                event_loop.exit();
            }
        }
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Focused(false) => self.set_mouse_grab(false),
            WindowEvent::Resized(size) => {
                if let (Some(g), Some(w), Some(h)) =
                    (&self.graphics, NonZeroU32::new(size.width), NonZeroU32::new(size.height))
                {
                    g.surface.resize(&g.context, w, h);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => self.key(event_loop, event),
            WindowEvent::MouseInput { button, state, .. } => self.mouse_button(button, state),
            WindowEvent::MouseWheel { delta, .. } => {
                let y = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                if y != 0.0 {
                    self.game.scroll_hotbar(if y > 0.0 { -1 } else { 1 });
                }
            }
            WindowEvent::RedrawRequested => {
                if let Err(e) = self.frame(event_loop) {
                    self.error = Some(e);
                    event_loop.exit();
                }
            }
            _ => {}
        }
    }

    fn device_event(&mut self, _: &ActiveEventLoop, _: DeviceId, event: DeviceEvent) {
        if let DeviceEvent::MouseMotion { delta: (dx, dy) } = event {
            if self.mouse_grabbed {
                self.game.player.look(dx as f32, dy as f32);
            }
        }
    }

    fn about_to_wait(&mut self, _: &ActiveEventLoop) {
        if let Some(g) = &self.graphics {
            g.window.request_redraw();
        }
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    // optional arguments, the same as in the C# version:
    //   --seed <number>        generate the same world every time
    //   --screenshot <file>    load the world, save a PNG of the first frames and exit
    let mut seed = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis() as i32;
    let mut auto_screenshot = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--seed" => {
                let value = args.next().unwrap_or_default();
                seed = value.parse().map_err(|_| format!("--seed needs a whole number, got '{value}'"))?;
            }
            "--screenshot" => auto_screenshot = Some(args.next().ok_or("--screenshot needs a file name")?.into()),
            other => eprintln!("Unknown argument: {other}"),
        }
    }
    println!("World seed: {seed}");

    let event_loop = EventLoop::new()?;
    event_loop.set_control_flow(ControlFlow::Poll);
    let mut app = App {
        game: Game::new(seed),
        graphics: None,
        auto_screenshot,
        screenshot_requested: false,
        mouse_grabbed: false,
        frames_since_spawn: 0,
        last_frame: Instant::now(),
        title_time: Instant::now(),
        title_frames: 0,
        error: None,
    };
    event_loop.run_app(&mut app)?;
    app.error.map_or(Ok(()), Err)
}
