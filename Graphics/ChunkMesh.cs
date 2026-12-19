using OpenTK.Graphics.OpenGL4;

namespace OpenTKMinecracft
{
    // VAO + VBO for one chunk mesh. Vertex layout: position (3), uv (2), shade (1)
    internal sealed class ChunkMesh : IDisposable
    {
        public const int FloatsPerVertex = 6;

        readonly int vao;
        readonly int vbo;
        int vertexCount;

        public ChunkMesh()
        {
            vao = GL.GenVertexArray();
            vbo = GL.GenBuffer();

            GL.BindVertexArray(vao);
            GL.BindBuffer(BufferTarget.ArrayBuffer, vbo);

            int stride = FloatsPerVertex * sizeof(float);
            GL.VertexAttribPointer(0, 3, VertexAttribPointerType.Float, false, stride, 0);
            GL.EnableVertexAttribArray(0);
            GL.VertexAttribPointer(1, 2, VertexAttribPointerType.Float, false, stride, 3 * sizeof(float));
            GL.EnableVertexAttribArray(1);
            GL.VertexAttribPointer(2, 1, VertexAttribPointerType.Float, false, stride, 5 * sizeof(float));
            GL.EnableVertexAttribArray(2);

            GL.BindVertexArray(0);
            GL.BindBuffer(BufferTarget.ArrayBuffer, 0);
        }

        public bool IsEmpty => vertexCount == 0;

        public void Upload(List<float> data)
        {
            vertexCount = data.Count / FloatsPerVertex;
            GL.BindBuffer(BufferTarget.ArrayBuffer, vbo);
            if (vertexCount > 0)
                GL.BufferData(BufferTarget.ArrayBuffer, data.Count * sizeof(float), data.ToArray(), BufferUsageHint.StaticDraw);
            else
                GL.BufferData(BufferTarget.ArrayBuffer, 0, IntPtr.Zero, BufferUsageHint.StaticDraw);
            GL.BindBuffer(BufferTarget.ArrayBuffer, 0);
        }

        public void Draw()
        {
            if (vertexCount == 0)
                return;
            GL.BindVertexArray(vao);
            GL.DrawArrays(PrimitiveType.Triangles, 0, vertexCount);
        }

        public void Dispose()
        {
            GL.DeleteBuffer(vbo);
            GL.DeleteVertexArray(vao);
        }
    }
}
