using OpenTK.Graphics.OpenGL4;
using OpenTK.Mathematics;
using OpenTK.Windowing.Common;
using OpenTK.Windowing.Desktop;
using OpenTK.Windowing.GraphicsLibraryFramework;

namespace OpenTKMinecracft
{
    // Game class inherits from the Windows Class
    internal class Game : GameWindow
    {
        const int RenderDistance = 8;          // in chunks
        const float ReachDistance = 6f;        // how far the player can break / place blocks
        const float ClickRepeat = 0.25f;       // seconds between actions while a mouse button is held

        static readonly Vector3 SkyColor = new(0.55f, 0.75f, 0.98f);
        static readonly Vector3 WaterFogColor = new(0.08f, 0.22f, 0.5f);

        readonly int seed;
        readonly string? autoScreenshotPath;

        // Render pipeline
        Shader worldShader = null!;
        Shader uiShader = null!;
        Shader lineShader = null!;
        TextureAtlas atlas = null!;
        UiRenderer ui = null!;
        BlockHighlight highlight = null!;

        // Game state
        World world = null!;
        Player player = null!;
        readonly Camera camera = new();
        readonly BlockType[] hotbar = (BlockType[])Blocks.DefaultHotbar.Clone();
        int selectedSlot;
        bool spawned;

        bool hasTarget;
        Vector3i target, placeTarget;
        float breakTimer, placeTimer;
        bool ignoreLeftUntilRelease;
        int skipMouseFrames;

        bool screenshotRequested;
        int framesSinceSpawn;
        double titleTimer;
        int framesThisSecond;
        int fps;

        // constructor that sets the size and calls the base constructor (GameWindow`s Constructor)
        public Game(int width, int height, int seed, string? autoScreenshotPath)
            : base(GameWindowSettings.Default, new NativeWindowSettings
            {
                ClientSize = new Vector2i(width, height),
                Title = "OpenTK Minecraft",
                APIVersion = new Version(3, 3),
                Profile = ContextProfile.Core,
                Flags = ContextFlags.ForwardCompatible,
            })
        {
            this.seed = seed;
            this.autoScreenshotPath = autoScreenshotPath;

            // Center the window on the screen
            CenterWindow(new Vector2i(width, height));
        }

        protected override void OnLoad()
        {
            base.OnLoad();

            VSync = VSyncMode.On;

            GL.Enable(EnableCap.DepthTest);
            GL.Enable(EnableCap.CullFace);
            GL.CullFace(TriangleFace.Back);
            GL.FrontFace(FrontFaceDirection.Ccw);

            worldShader = new Shader("Default.vert", "Default.frag");
            uiShader = new Shader("Ui.vert", "Ui.frag");
            lineShader = new Shader("Line.vert", "Line.frag");
            atlas = new TextureAtlas();
            ui = new UiRenderer(uiShader, atlas);
            highlight = new BlockHighlight(lineShader);

            world = new World(seed, RenderDistance);
            player = new Player(world.Generator.FindSpawn());

            GL.Viewport(0, 0, FramebufferSize.X, FramebufferSize.Y);
            SetMouseGrab(autoScreenshotPath == null);
        }

        protected override void OnUnload()
        {
            base.OnUnload();

            world.Dispose();
            highlight.Dispose();
            ui.Dispose();
            atlas.Dispose();
            worldShader.Dispose();
            uiShader.Dispose();
            lineShader.Dispose();
        }

        protected override void OnFramebufferResize(FramebufferResizeEventArgs e)
        {
            base.OnFramebufferResize(e);
            GL.Viewport(0, 0, e.Width, e.Height);
        }

        protected override void OnFocusedChanged(FocusedChangedEventArgs e)
        {
            base.OnFocusedChanged(e);
            if (!e.IsFocused)
                SetMouseGrab(false);
        }

        void SetMouseGrab(bool grab)
        {
            CursorState = grab ? CursorState.Grabbed : CursorState.Normal;
            skipMouseFrames = 2; // the first deltas after grabbing are jumps of the cursor
        }

        bool MouseGrabbed => CursorState == CursorState.Grabbed;

        // ---------------- update ----------------

        protected override void OnUpdateFrame(FrameEventArgs args)
        {
            base.OnUpdateFrame(args);
            float dt = MathF.Min((float)args.Time, 0.05f);

            HandleInput();
            if (!IsExiting)
            {
                world.Update(player.Position);

                if (!spawned && world.IsReadyAround(player.Position))
                {
                    player.PlaceOnSurface(world);
                    spawned = true;

                    if (autoScreenshotPath != null)
                    {
                        // overview shot: hover above the spawn point looking down at the terrain
                        player.Flying = true;
                        player.Position.Y += 30;
                        player.Pitch = -30;
                    }
                }

                if (spawned)
                    player.Update(dt, KeyboardState, world);

                camera.Position = player.EyePosition;
                camera.Yaw = player.Yaw;
                camera.Pitch = player.Pitch;

                UpdateBlockInteraction(dt);
                UpdateTitle(args.Time);
            }
        }

        void HandleInput()
        {
            KeyboardState keys = KeyboardState;
            MouseState mouse = MouseState;

            if (keys.IsKeyPressed(Keys.Escape))
            {
                if (MouseGrabbed)
                    SetMouseGrab(false);
                else
                {
                    Close();
                    return;
                }
            }

            if (!MouseGrabbed && IsFocused && mouse.IsButtonPressed(MouseButton.Left))
            {
                SetMouseGrab(true);
                ignoreLeftUntilRelease = true; // this click only captured the mouse
            }

            if (keys.IsKeyPressed(Keys.F11))
                WindowState = WindowState == WindowState.Fullscreen ? WindowState.Normal : WindowState.Fullscreen;
            if (keys.IsKeyPressed(Keys.F2))
                screenshotRequested = true;
            if (keys.IsKeyPressed(Keys.F))
                player.Flying = !player.Flying;

            for (int i = 0; i < hotbar.Length; i++)
                if (keys.IsKeyPressed(Keys.D1 + i))
                    selectedSlot = i;

            float scroll = mouse.ScrollDelta.Y;
            if (scroll > 0) selectedSlot = (selectedSlot + hotbar.Length - 1) % hotbar.Length;
            if (scroll < 0) selectedSlot = (selectedSlot + 1) % hotbar.Length;

            if (MouseGrabbed)
            {
                if (skipMouseFrames > 0)
                    skipMouseFrames--;
                else
                    player.Look(mouse.Delta);
            }
        }

        void UpdateBlockInteraction(float dt)
        {
            hasTarget = spawned && Raycast.Cast(world, camera.Position, camera.Front, ReachDistance, out target, out placeTarget);
            MouseState mouse = MouseState;

            if (!mouse.IsButtonDown(MouseButton.Left))
            {
                ignoreLeftUntilRelease = false;
                breakTimer = 0;
            }
            if (!mouse.IsButtonDown(MouseButton.Right))
                placeTimer = 0;

            breakTimer -= dt;
            placeTimer -= dt;

            if (!hasTarget || !MouseGrabbed)
                return;

            // break
            if (mouse.IsButtonDown(MouseButton.Left) && !ignoreLeftUntilRelease && breakTimer <= 0)
            {
                if (world.GetBlock(target) != BlockType.Bedrock)
                    world.SetBlock(target, BlockType.Air);
                breakTimer = ClickRepeat;
            }

            // place
            if (mouse.IsButtonDown(MouseButton.Right) && placeTimer <= 0)
            {
                BlockType block = hotbar[selectedSlot];
                BlockType existing = world.GetBlock(placeTarget);
                bool free = existing == BlockType.Air || existing == BlockType.Water;
                bool blocked = Blocks.IsSolid(block) && player.Intersects(placeTarget);
                if (free && !blocked && placeTarget != target)
                    world.SetBlock(placeTarget, block);
                placeTimer = ClickRepeat;
            }

            // pick block
            if (mouse.IsButtonPressed(MouseButton.Middle))
            {
                BlockType picked = world.GetBlock(target);
                if (picked != BlockType.Bedrock && picked != BlockType.Water)
                {
                    int existingSlot = Array.IndexOf(hotbar, picked);
                    if (existingSlot >= 0)
                        selectedSlot = existingSlot;
                    else
                        hotbar[selectedSlot] = picked;
                }
            }
        }

        void UpdateTitle(double time)
        {
            titleTimer += time;
            if (titleTimer < 0.5)
                return;

            fps = (int)Math.Round(framesThisSecond / titleTimer);
            framesThisSecond = 0;
            titleTimer = 0;

            if (!spawned)
            {
                Title = $"OpenTK Minecraft | Loading world... ({world.LoadedChunks} chunks)";
                return;
            }

            Vector3 p = player.Position;
            string mode = player.Flying ? "Flying" : player.InWater ? "Swimming" : "Walking";
            Title = $"OpenTK Minecraft | {fps} FPS | XYZ {p.X:F1} {p.Y:F1} {p.Z:F1} | {mode} | " +
                    $"Block: {Blocks.Get(hotbar[selectedSlot]).Name} | Chunks: {world.LoadedChunks} | Seed: {seed}";
        }

        // ---------------- render ----------------

        protected override void OnRenderFrame(FrameEventArgs args)
        {
            base.OnRenderFrame(args);
            framesThisSecond++;

            Vector3 eye = camera.Position;
            bool underwater = world.GetBlock((int)MathF.Floor(eye.X), (int)MathF.Floor(eye.Y), (int)MathF.Floor(eye.Z)) == BlockType.Water;
            Vector3 fogColor = underwater ? WaterFogColor : SkyColor;

            GL.ClearColor(fogColor.X, fogColor.Y, fogColor.Z, 1f);
            GL.Clear(ClearBufferMask.ColorBufferBit | ClearBufferMask.DepthBufferBit);

            Vector2i size = FramebufferSize;
            if (size.X > 0 && size.Y > 0 && spawned)
            {
                float aspect = size.X / (float)size.Y;
                Matrix4 viewProjection = camera.ViewMatrix * camera.ProjectionMatrix(aspect);

                float fogEnd = underwater ? 14f : RenderDistance * Chunk.Size - 4f;
                float fogStart = underwater ? 0f : fogEnd * 0.55f;

                worldShader.Use();
                worldShader.SetMatrix4("uViewProjection", viewProjection);
                worldShader.SetVector3("uCameraPosition", eye);
                worldShader.SetVector3("uFogColor", fogColor);
                worldShader.SetFloat("uFogStart", fogStart);
                worldShader.SetFloat("uFogEnd", fogEnd);
                worldShader.SetInt("uTexture", 0);
                worldShader.SetFloat("uAlphaCutoff", 0.5f);
                atlas.Bind(0);

                // solid and cut-out blocks
                world.RenderOpaque();

                if (hasTarget)
                    highlight.Draw(target, viewProjection);

                // water: blended, no depth writes, visible from both sides
                worldShader.Use();
                worldShader.SetFloat("uAlphaCutoff", 0.01f);
                GL.Enable(EnableCap.Blend);
                GL.BlendFunc(BlendingFactor.SrcAlpha, BlendingFactor.OneMinusSrcAlpha);
                GL.DepthMask(false);
                GL.Disable(EnableCap.CullFace);
                world.RenderLiquid(eye);
                GL.Enable(EnableCap.CullFace);
                GL.DepthMask(true);
                GL.Disable(EnableCap.Blend);

                DrawUi(size, underwater);
            }

            if (spawned)
                framesSinceSpawn++;
            if (screenshotRequested)
            {
                screenshotRequested = false;
                string dir = Path.Combine(AppContext.BaseDirectory, "screenshots");
                Directory.CreateDirectory(dir);
                SaveScreenshot(Path.Combine(dir, $"{DateTime.Now:yyyy-MM-dd_HH-mm-ss}.png"));
            }
            if (autoScreenshotPath != null && framesSinceSpawn == 120)
            {
                SaveScreenshot(autoScreenshotPath);
                Close();
            }

            Context.SwapBuffers();
        }

        void DrawUi(Vector2i size, bool underwater)
        {
            GL.Disable(EnableCap.DepthTest);
            GL.Disable(EnableCap.CullFace);
            GL.Enable(EnableCap.Blend);
            GL.BlendFunc(BlendingFactor.SrcAlpha, BlendingFactor.OneMinusSrcAlpha);

            float scale = MathF.Max(1, MathF.Round(size.Y / 360f));

            if (underwater)
                ui.Rect(0, 0, size.X, size.Y, new Vector4(0.1f, 0.25f, 0.6f, 0.25f));

            // hotbar
            float slot = 20 * scale;
            float total = slot * hotbar.Length;
            float x0 = MathF.Round((size.X - total) / 2);
            float y0 = size.Y - slot - 4 * scale;
            ui.Rect(x0 - 2 * scale, y0 - 2 * scale, total + 4 * scale, slot + 4 * scale, new Vector4(0, 0, 0, 0.45f));
            for (int i = 0; i < hotbar.Length; i++)
            {
                float sx = x0 + i * slot;
                ui.Rect(sx + scale, y0 + scale, slot - 2 * scale, slot - 2 * scale, new Vector4(0.35f, 0.35f, 0.35f, 0.55f));
                ui.BlockIcon(hotbar[i], sx + slot / 2, y0 + slot / 2, slot * 0.36f);
            }
            float sel = x0 + selectedSlot * slot;
            ui.Frame(sel - scale, y0 - scale, slot + 2 * scale, slot + 2 * scale, 2 * scale, new Vector4(1, 1, 1, 1));
            ui.Flush(size);

            // crosshair, drawn inverted against whatever is behind it
            float arm = 7 * scale, thick = MathF.Max(2, scale);
            float cx = MathF.Round(size.X / 2f), cy = MathF.Round(size.Y / 2f);
            ui.Rect(cx - arm, cy - thick / 2, arm * 2, thick, Vector4.One);
            ui.Rect(cx - thick / 2, cy - arm, thick, arm - thick / 2, Vector4.One);
            ui.Rect(cx - thick / 2, cy + thick / 2, thick, arm - thick / 2, Vector4.One);
            GL.BlendFunc(BlendingFactor.OneMinusDstColor, BlendingFactor.Zero);
            ui.Flush(size);

            GL.Disable(EnableCap.Blend);
            GL.Enable(EnableCap.CullFace);
            GL.Enable(EnableCap.DepthTest);
        }

        void SaveScreenshot(string path)
        {
            Vector2i size = FramebufferSize;
            byte[] pixels = new byte[size.X * size.Y * 4];
            GL.PixelStore(PixelStoreParameter.PackAlignment, 1);
            GL.ReadPixels(0, 0, size.X, size.Y, PixelFormat.Rgba, PixelType.UnsignedByte, pixels);

            // OpenGL rows go bottom-up, PNG rows top-down
            int stride = size.X * 4;
            byte[] flipped = new byte[pixels.Length];
            for (int y = 0; y < size.Y; y++)
                System.Buffer.BlockCopy(pixels, y * stride, flipped, (size.Y - 1 - y) * stride, stride);
            for (int i = 3; i < flipped.Length; i += 4)
                flipped[i] = 255;

            string? dir = Path.GetDirectoryName(Path.GetFullPath(path));
            if (dir != null) Directory.CreateDirectory(dir);
            PngWriter.Save(path, size.X, size.Y, flipped);
            Console.WriteLine($"Screenshot saved: {Path.GetFullPath(path)}");
        }
    }
}
