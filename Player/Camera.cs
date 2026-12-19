using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    internal sealed class Camera
    {
        public Vector3 Position;
        public float Yaw = -90f;   // degrees, -90 looks towards -Z
        public float Pitch;        // degrees
        public float Fov = 70f;

        public Vector3 Front
        {
            get
            {
                float yaw = MathHelper.DegreesToRadians(Yaw);
                float pitch = MathHelper.DegreesToRadians(Pitch);
                return Vector3.Normalize(new Vector3(
                    MathF.Cos(pitch) * MathF.Cos(yaw),
                    MathF.Sin(pitch),
                    MathF.Cos(pitch) * MathF.Sin(yaw)));
            }
        }

        public Matrix4 ViewMatrix => Matrix4.LookAt(Position, Position + Front, Vector3.UnitY);

        public Matrix4 ProjectionMatrix(float aspect)
            => Matrix4.CreatePerspectiveFieldOfView(MathHelper.DegreesToRadians(Fov), aspect, 0.05f, 1000f);
    }
}
