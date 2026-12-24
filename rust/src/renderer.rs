//! Draws the world and the interface.

use crate::blocks::BlockType;
use crate::chunk::SIZE;
use crate::gfx::{self, BlockHighlight, Gl, Mesh, Shader, Ui};
use crate::mesher;
use crate::world::World;
use glam::{IVec2, IVec3, Mat4, Vec2, Vec3, Vec4};
use glow::HasContext;
use std::collections::HashMap;
use std::time::{Duration, Instant};

const SKY_COLOR: Vec3 = Vec3::new(0.55, 0.75, 0.98);
const WATER_FOG_COLOR: Vec3 = Vec3::new(0.08, 0.22, 0.5);
const FOV_DEGREES: f32 = 70.0;
/// time per frame spent on building chunk meshes
const MESH_BUDGET: Duration = Duration::from_millis(6);

struct ChunkMeshes {
    opaque: Mesh,
    liquid: Mesh,
}

pub struct Renderer {
    gl: Gl,
    world_shader: Shader,
    highlight: BlockHighlight,
    ui: Ui,
    meshes: HashMap<IVec2, ChunkMeshes>,
    opaque_buffer: Vec<f32>,
    liquid_buffer: Vec<f32>,
}

/// Everything about the player that affects the picture.
pub struct View<'a> {
    pub eye: Vec3,
    pub front: Vec3,
    pub target: Option<IVec3>,
    pub hotbar: &'a [BlockType],
    pub selected: usize,
}

impl Renderer {
    pub fn new(gl: Gl) -> Result<Self, String> {
        unsafe {
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
        }
        gfx::create_atlas_texture(&gl)?;
        // the texture sampler uniforms keep their default value: unit 0
        let world_shader = Shader::new(
            &gl,
            "Default",
            include_str!("../../Shaders/Default.vert"),
            include_str!("../../Shaders/Default.frag"),
        )?;
        Ok(Self {
            world_shader,
            highlight: BlockHighlight::new(&gl)?,
            ui: Ui::new(&gl)?,
            meshes: HashMap::new(),
            opaque_buffer: Vec::new(),
            liquid_buffer: Vec::new(),
            gl,
        })
    }

    pub fn has_mesh(&self, coord: IVec2) -> bool {
        self.meshes.contains_key(&coord)
    }

    /// Drops meshes of unloaded chunks and rebuilds dirty ones, nearest first.
    pub fn update_meshes(&mut self, world: &mut World, centre: IVec2) -> Result<(), String> {
        self.meshes.retain(|&coord, _| world.is_loaded(coord));

        let start = Instant::now();
        while let Some(coord) = world.next_dirty(centre) {
            self.opaque_buffer.clear();
            self.liquid_buffer.clear();
            mesher::build(&world.neighbourhood(coord), &mut self.opaque_buffer, &mut self.liquid_buffer);
            world.mark_clean(coord);

            if !self.meshes.contains_key(&coord) {
                let layout = [3, 2, 1];
                debug_assert_eq!(layout.iter().sum::<i32>() as usize, mesher::FLOATS_PER_VERTEX);
                let meshes = ChunkMeshes { opaque: Mesh::new(&self.gl, &layout)?, liquid: Mesh::new(&self.gl, &layout)? };
                self.meshes.insert(coord, meshes);
            }
            if let Some(m) = self.meshes.get_mut(&coord) {
                m.opaque.upload(&self.opaque_buffer, glow::STATIC_DRAW);
                m.liquid.upload(&self.liquid_buffer, glow::STATIC_DRAW);
            }
            if start.elapsed() > MESH_BUDGET {
                break;
            }
        }
        Ok(())
    }

    /// `view` is None while the world is still loading: only the sky is drawn.
    pub fn draw(&mut self, world: &World, view: Option<&View>, width: u32, height: u32) {
        let gl = self.gl.clone();
        let underwater = view.is_some_and(|v| world.block(v.eye.floor().as_ivec3()) == BlockType::Water);
        let fog = if underwater { WATER_FOG_COLOR } else { SKY_COLOR };
        unsafe {
            gl.viewport(0, 0, width as i32, height as i32);
            gl.clear_color(fog.x, fog.y, fog.z, 1.0);
            gl.clear(glow::COLOR_BUFFER_BIT | glow::DEPTH_BUFFER_BIT);
        }
        let Some(view) = view else { return };

        let aspect = width as f32 / height as f32;
        let view_projection = Mat4::perspective_rh_gl(FOV_DEGREES.to_radians(), aspect, 0.05, 1000.0)
            * Mat4::look_to_rh(view.eye, view.front, Vec3::Y);
        let fog_end = if underwater { 14.0 } else { (world.render_distance * SIZE) as f32 - 4.0 };

        self.world_shader.bind();
        self.world_shader.set_mat4("uViewProjection", &view_projection);
        self.world_shader.set_vec3("uCameraPosition", view.eye);
        self.world_shader.set_vec3("uFogColor", fog);
        self.world_shader.set_f32("uFogStart", if underwater { 0.0 } else { fog_end * 0.55 });
        self.world_shader.set_f32("uFogEnd", fog_end);
        self.world_shader.set_f32("uAlphaCutoff", 0.5);
        for m in self.meshes.values() {
            m.opaque.draw(glow::TRIANGLES);
        }

        unsafe {
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
        }
        if let Some(block) = view.target {
            self.highlight.draw(block, &view_projection);
        }

        // water: far chunks first, no depth writes, visible from both sides
        let distance = |c: IVec2| {
            let centre = (c * SIZE + SIZE / 2).as_vec2();
            centre.distance_squared(Vec2::new(view.eye.x, view.eye.z))
        };
        let mut water: Vec<_> =
            self.meshes.iter().filter(|(_, m)| !m.liquid.is_empty()).map(|(&c, m)| (distance(c), &m.liquid)).collect();
        water.sort_by(|a, b| b.0.total_cmp(&a.0));
        self.world_shader.bind();
        self.world_shader.set_f32("uAlphaCutoff", 0.01);
        unsafe {
            gl.depth_mask(false);
            gl.disable(glow::CULL_FACE);
        }
        for (_, mesh) in water {
            mesh.draw(glow::TRIANGLES);
        }

        unsafe { gl.disable(glow::DEPTH_TEST) }
        self.draw_ui(view, width as f32, height as f32, underwater);
        unsafe {
            gl.depth_mask(true);
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
            gl.disable(glow::BLEND);
        }
    }

    fn draw_ui(&mut self, view: &View, width: f32, height: f32, underwater: bool) {
        let ui = &mut self.ui;
        let scale = (height / 360.0).round_ties_even().max(1.0);
        if underwater {
            ui.rect(0.0, 0.0, width, height, Vec4::new(0.1, 0.25, 0.6, 0.25));
        }

        // hotbar
        let slot = 20.0 * scale;
        let total = slot * view.hotbar.len() as f32;
        let x0 = ((width - total) / 2.0).round_ties_even();
        let y0 = height - slot - 4.0 * scale;
        let margin = 2.0 * scale;
        ui.rect(x0 - margin, y0 - margin, total + 2.0 * margin, slot + 2.0 * margin, Vec4::new(0.0, 0.0, 0.0, 0.45));
        for (i, &block) in view.hotbar.iter().enumerate() {
            let x = x0 + i as f32 * slot;
            let inner = slot - 2.0 * scale;
            ui.rect(x + scale, y0 + scale, inner, inner, Vec4::new(0.35, 0.35, 0.35, 0.55));
            ui.block_icon(block, Vec2::new(x + slot / 2.0, y0 + slot / 2.0), slot * 0.36);
        }
        let x = x0 + view.selected as f32 * slot;
        ui.frame(x - scale, y0 - scale, slot + 2.0 * scale, slot + 2.0 * scale, 2.0 * scale, Vec4::ONE);
        ui.flush(width, height);

        // crosshair, drawn inverted against whatever is behind it
        let (arm, thick) = (7.0 * scale, scale.max(2.0));
        let (cx, cy) = ((width / 2.0).round_ties_even(), (height / 2.0).round_ties_even());
        ui.rect(cx - arm, cy - thick / 2.0, arm * 2.0, thick, Vec4::ONE);
        ui.rect(cx - thick / 2.0, cy - arm, thick, arm - thick / 2.0, Vec4::ONE);
        ui.rect(cx - thick / 2.0, cy + thick / 2.0, thick, arm - thick / 2.0, Vec4::ONE);
        unsafe { self.gl.blend_func(glow::ONE_MINUS_DST_COLOR, glow::ZERO) }
        ui.flush(width, height);
    }
}
