using OpenTK.Graphics.OpenGL4;
using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // Wireframe cube drawn around the block the player is looking at
    internal sealed class BlockHighlight : IDisposable
    {
        readonly Shader shader;
        readonly int vao;
        readonly int vbo;
        const int VertexCount = 24;

        public BlockHighlight(Shader shader)
        {
            this.shader = shader;

            const float lo = -0.002f, hi = 1.002f;
            Vector3[] c =
            {
                new(lo, lo, lo), new(hi, lo, lo), new(hi, lo, hi), new(lo, lo, hi),
                new(lo, hi, lo), new(hi, hi, lo), new(hi, hi, hi), new(lo, hi, hi),
            };
            int[] edges = { 0,1, 1,2, 2,3, 3,0, 4,5, 5,6, 6,7, 7,4, 0,4, 1,5, 2,6, 3,7 };
            var data = new float[VertexCount * 3];
            for (int i = 0; i < edges.Length; i++)
            {
                data[i * 3] = c[edges[i]].X;
                data[i * 3 + 1] = c[edges[i]].Y;
                data[i * 3 + 2] = c[edges[i]].Z;
            }

            vao = GL.GenVertexArray();
            vbo = GL.GenBuffer();
            GL.BindVertexArray(vao);
            GL.BindBuffer(BufferTarget.ArrayBuffer, vbo);
            GL.BufferData(BufferTarget.ArrayBuffer, data.Length * sizeof(float), data, BufferUsageHint.StaticDraw);
            GL.VertexAttribPointer(0, 3, VertexAttribPointerType.Float, false, 3 * sizeof(float), 0);
            GL.EnableVertexAttribArray(0);
            GL.BindVertexArray(0);
            GL.BindBuffer(BufferTarget.ArrayBuffer, 0);
        }

        public void Draw(Vector3i block, Matrix4 viewProjection)
        {
            shader.Use();
            shader.SetMatrix4("uMvp", Matrix4.CreateTranslation(block.X, block.Y, block.Z) * viewProjection);
            shader.SetVector4("uColor", new Vector4(0, 0, 0, 0.7f));

            GL.Enable(EnableCap.Blend);
            GL.BlendFunc(BlendingFactor.SrcAlpha, BlendingFactor.OneMinusSrcAlpha);
            GL.BindVertexArray(vao);
            GL.DrawArrays(PrimitiveType.Lines, 0, VertexCount);
            GL.Disable(EnableCap.Blend);
        }

        public void Dispose()
        {
            GL.DeleteBuffer(vbo);
            GL.DeleteVertexArray(vao);
        }
    }
}
