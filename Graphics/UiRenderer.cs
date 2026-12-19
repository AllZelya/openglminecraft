using OpenTK.Graphics.OpenGL4;
using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // Batches 2D quads in pixel coordinates (origin at the top-left corner) and draws them in one call
    internal sealed class UiRenderer : IDisposable
    {
        const int FloatsPerVertex = 8; // x, y, u, v, r, g, b, a

        readonly Shader shader;
        readonly TextureAtlas atlas;
        readonly int vao;
        readonly int vbo;
        readonly List<float> vertices = new();

        public UiRenderer(Shader shader, TextureAtlas atlas)
        {
            this.shader = shader;
            this.atlas = atlas;

            vao = GL.GenVertexArray();
            vbo = GL.GenBuffer();
            GL.BindVertexArray(vao);
            GL.BindBuffer(BufferTarget.ArrayBuffer, vbo);
            int stride = FloatsPerVertex * sizeof(float);
            GL.VertexAttribPointer(0, 2, VertexAttribPointerType.Float, false, stride, 0);
            GL.EnableVertexAttribArray(0);
            GL.VertexAttribPointer(1, 2, VertexAttribPointerType.Float, false, stride, 2 * sizeof(float));
            GL.EnableVertexAttribArray(1);
            GL.VertexAttribPointer(2, 4, VertexAttribPointerType.Float, false, stride, 4 * sizeof(float));
            GL.EnableVertexAttribArray(2);
            GL.BindVertexArray(0);
            GL.BindBuffer(BufferTarget.ArrayBuffer, 0);
        }

        void Vertex(Vector2 p, Vector2 uv, Vector4 c)
        {
            vertices.Add(p.X); vertices.Add(p.Y);
            vertices.Add(uv.X); vertices.Add(uv.Y);
            vertices.Add(c.X); vertices.Add(c.Y); vertices.Add(c.Z); vertices.Add(c.W);
        }

        public void Quad(Vector2 p0, Vector2 p1, Vector2 p2, Vector2 p3,
                         Vector2 uv0, Vector2 uv1, Vector2 uv2, Vector2 uv3, Vector4 color)
        {
            Vertex(p0, uv0, color); Vertex(p1, uv1, color); Vertex(p2, uv2, color);
            Vertex(p0, uv0, color); Vertex(p2, uv2, color); Vertex(p3, uv3, color);
        }

        public void Rect(float x, float y, float w, float h, Vector4 color)
        {
            Vector2 white = TextureAtlas.Uv(TextureAtlas.White, 0.5f, 0.5f);
            Quad(new(x, y), new(x + w, y), new(x + w, y + h), new(x, y + h), white, white, white, white, color);
        }

        // hollow rectangle
        public void Frame(float x, float y, float w, float h, float t, Vector4 color)
        {
            Rect(x, y, w, t, color);
            Rect(x, y + h - t, w, t, color);
            Rect(x, y + t, t, h - 2 * t, color);
            Rect(x + w - t, y + t, t, h - 2 * t, color);
        }

        // isometric block icon centred at (cx, cy)
        public void BlockIcon(BlockType type, float cx, float cy, float radius)
        {
            BlockInfo info = Blocks.Get(type);
            float rx = radius * 0.866f, ry = radius * 0.5f;
            Vector2 top = new(cx, cy - radius), ur = new(cx + rx, cy - ry), lr = new(cx + rx, cy + ry),
                    bottom = new(cx, cy + radius), ll = new(cx - rx, cy + ry), ul = new(cx - rx, cy - ry),
                    center = new(cx, cy);

            void Face(Vector2 a, Vector2 b, Vector2 c, Vector2 d, int tile, float shade)
                => Quad(a, b, c, d,
                        TextureAtlas.Uv(tile, 0, 0), TextureAtlas.Uv(tile, 1, 0),
                        TextureAtlas.Uv(tile, 1, 1), TextureAtlas.Uv(tile, 0, 1),
                        new Vector4(shade, shade, shade, 1));

            Face(ul, top, ur, center, info.Top, 1.0f);
            Face(ul, center, bottom, ll, info.Side, 0.78f);
            Face(center, ur, lr, bottom, info.Side, 0.6f);
        }

        public void Flush(Vector2i screenSize)
        {
            if (vertices.Count == 0)
                return;

            shader.Use();
            shader.SetMatrix4("uProjection", Matrix4.CreateOrthographicOffCenter(0, screenSize.X, screenSize.Y, 0, -1, 1));
            shader.SetInt("uTexture", 0);
            atlas.Bind(0);

            GL.BindVertexArray(vao);
            GL.BindBuffer(BufferTarget.ArrayBuffer, vbo);
            GL.BufferData(BufferTarget.ArrayBuffer, vertices.Count * sizeof(float), vertices.ToArray(), BufferUsageHint.StreamDraw);
            GL.DrawArrays(PrimitiveType.Triangles, 0, vertices.Count / FloatsPerVertex);
            GL.BindBuffer(BufferTarget.ArrayBuffer, 0);

            vertices.Clear();
        }

        public void Dispose()
        {
            GL.DeleteBuffer(vbo);
            GL.DeleteVertexArray(vao);
        }
    }
}
