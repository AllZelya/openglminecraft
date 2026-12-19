using OpenTK.Graphics.OpenGL4;
using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // Compiles a vertex + fragment shader pair from the Shaders folder next to the executable
    internal sealed class Shader : IDisposable
    {
        public readonly int Handle;
        readonly Dictionary<string, int> uniformLocations = new();

        public Shader(string vertexFile, string fragmentFile)
        {
            int vertexShader = Compile(ShaderType.VertexShader, LoadSource(vertexFile), vertexFile);
            int fragmentShader = Compile(ShaderType.FragmentShader, LoadSource(fragmentFile), fragmentFile);

            Handle = GL.CreateProgram();
            GL.AttachShader(Handle, vertexShader);
            GL.AttachShader(Handle, fragmentShader);
            GL.LinkProgram(Handle);

            GL.GetProgram(Handle, GetProgramParameterName.LinkStatus, out int linked);
            if (linked == 0)
                throw new Exception($"Shader link error ({vertexFile}, {fragmentFile}): {GL.GetProgramInfoLog(Handle)}");

            GL.DetachShader(Handle, vertexShader);
            GL.DetachShader(Handle, fragmentShader);
            GL.DeleteShader(vertexShader);
            GL.DeleteShader(fragmentShader);
        }

        static string LoadSource(string fileName)
        {
            string path = Path.Combine(AppContext.BaseDirectory, "Shaders", fileName);
            return File.ReadAllText(path);
        }

        static int Compile(ShaderType type, string source, string name)
        {
            int shader = GL.CreateShader(type);
            GL.ShaderSource(shader, source);
            GL.CompileShader(shader);
            GL.GetShader(shader, ShaderParameter.CompileStatus, out int ok);
            if (ok == 0)
                throw new Exception($"Shader compile error in {name}: {GL.GetShaderInfoLog(shader)}");
            return shader;
        }

        public void Use() => GL.UseProgram(Handle);

        int Location(string name)
        {
            if (!uniformLocations.TryGetValue(name, out int location))
            {
                location = GL.GetUniformLocation(Handle, name);
                uniformLocations[name] = location;
            }
            return location;
        }

        public void SetInt(string name, int value) => GL.Uniform1(Location(name), value);
        public void SetFloat(string name, float value) => GL.Uniform1(Location(name), value);
        public void SetVector3(string name, Vector3 value) => GL.Uniform3(Location(name), value);
        public void SetVector4(string name, Vector4 value) => GL.Uniform4(Location(name), value);

        // OpenTK matrices are row-major with row vectors; uploading without transpose gives
        // the column-major matrix GLSL expects for "matrix * vector".
        public void SetMatrix4(string name, Matrix4 value) => GL.UniformMatrix4(Location(name), false, ref value);

        public void Dispose() => GL.DeleteProgram(Handle);
    }
}
