using OpenTK.Mathematics;
using OpenTK.Windowing.GraphicsLibraryFramework;

namespace OpenTKMinecracft
{
    // First-person player: walking with gravity and block collisions, swimming and flying
    internal sealed class Player
    {
        public const float Width = 0.6f;
        public const float Height = 1.8f;
        public const float EyeHeight = 1.62f;

        const float Gravity = 28f;
        const float JumpSpeed = 8.4f;
        const float WalkSpeed = 4.3f;
        const float SprintSpeed = 5.6f;
        const float FlySpeed = 11f;

        public Vector3 Position;   // centre of the feet
        public Vector3 Velocity;
        public float Yaw = -90f;
        public float Pitch = -15f;
        public float MouseSensitivity = 0.12f;

        public bool OnGround { get; private set; }
        public bool Flying;
        public bool InWater { get; private set; }

        bool hitWall;

        public Player(Vector3 position) => Position = position;

        public Vector3 EyePosition => Position + new Vector3(0, EyeHeight, 0);

        public void Look(Vector2 mouseDelta)
        {
            Yaw += mouseDelta.X * MouseSensitivity;
            Pitch = Math.Clamp(Pitch - mouseDelta.Y * MouseSensitivity, -89.9f, 89.9f);
            Yaw %= 360f;
        }

        public void Update(float dt, KeyboardState keys, World world)
        {
            float yaw = MathHelper.DegreesToRadians(Yaw);
            var forward = new Vector3(MathF.Cos(yaw), 0, MathF.Sin(yaw));
            var right = new Vector3(-forward.Z, 0, forward.X);

            Vector3 wish = Vector3.Zero;
            if (keys.IsKeyDown(Keys.W)) wish += forward;
            if (keys.IsKeyDown(Keys.S)) wish -= forward;
            if (keys.IsKeyDown(Keys.D)) wish += right;
            if (keys.IsKeyDown(Keys.A)) wish -= right;
            if (wish.LengthSquared > 0) wish.Normalize();

            bool sprint = keys.IsKeyDown(Keys.LeftControl);
            bool jump = keys.IsKeyDown(Keys.Space);

            InWater = world.GetBlock((int)MathF.Floor(Position.X), (int)MathF.Floor(Position.Y + 0.4f),
                                     (int)MathF.Floor(Position.Z)) == BlockType.Water;

            if (Flying)
            {
                float speed = sprint ? FlySpeed * 2 : FlySpeed;
                float vertical = 0;
                if (jump) vertical += speed;
                if (keys.IsKeyDown(Keys.LeftShift)) vertical -= speed;
                Vector3 target = new(wish.X * speed, vertical, wish.Z * speed);
                Velocity = Vector3.Lerp(Velocity, target, 1 - MathF.Exp(-10 * dt));
            }
            else if (InWater)
            {
                float speed = sprint ? 3.5f : 2.5f;
                float k = 1 - MathF.Exp(-6 * dt);
                Velocity.X += (wish.X * speed - Velocity.X) * k;
                Velocity.Z += (wish.Z * speed - Velocity.Z) * k;
                Velocity.Y -= 9f * dt;
                if (jump) Velocity.Y = MathF.Min(Velocity.Y + 30f * dt, 3.5f);
                if (jump && hitWall) Velocity.Y = 5.5f; // climb out onto the shore
                Velocity.Y = MathF.Max(Velocity.Y, -3.5f);
            }
            else
            {
                float speed = sprint ? SprintSpeed : WalkSpeed;
                float k = 1 - MathF.Exp(-(OnGround ? 20f : 5f) * dt);
                Velocity.X += (wish.X * speed - Velocity.X) * k;
                Velocity.Z += (wish.Z * speed - Velocity.Z) * k;
                Velocity.Y = MathF.Max(Velocity.Y - Gravity * dt, -60f);
                if (jump && OnGround) Velocity.Y = JumpSpeed;
            }

            Move(Velocity * dt, world);

            if (Flying && OnGround)
                Flying = false;
        }

        // ---------------- collisions ----------------

        public bool Intersects(Vector3i block)
        {
            Vector3 min = Position - new Vector3(Width / 2, 0, Width / 2);
            Vector3 max = Position + new Vector3(Width / 2, Height, Width / 2);
            return max.X > block.X && min.X < block.X + 1
                && max.Y > block.Y && min.Y < block.Y + 1
                && max.Z > block.Z && min.Z < block.Z + 1;
        }

        bool CollidesAt(World world)
        {
            Vector3 min = Position - new Vector3(Width / 2, 0, Width / 2);
            Vector3 max = Position + new Vector3(Width / 2, Height, Width / 2);
            for (int y = (int)MathF.Floor(min.Y); y <= (int)MathF.Floor(max.Y - 1e-4f); y++)
                for (int z = (int)MathF.Floor(min.Z); z <= (int)MathF.Floor(max.Z - 1e-4f); z++)
                    for (int x = (int)MathF.Floor(min.X); x <= (int)MathF.Floor(max.X - 1e-4f); x++)
                        if (world.IsSolid(x, y, z))
                            return true;
            return false;
        }

        // lift the player out of terrain (used once the spawn area is loaded)
        public void PlaceOnSurface(World world)
        {
            for (int i = 0; i < Chunk.Height && CollidesAt(world); i++)
                Position.Y = MathF.Floor(Position.Y) + 1;
            Velocity = Vector3.Zero;
        }

        void Move(Vector3 delta, World world)
        {
            OnGround = false;
            hitWall = false;

            // sub-steps so fast falls can't tunnel through a block
            float longest = MathF.Max(MathF.Abs(delta.X), MathF.Max(MathF.Abs(delta.Y), MathF.Abs(delta.Z)));
            int steps = Math.Max(1, (int)MathF.Ceiling(longest / 0.4f));
            Vector3 step = delta / steps;

            for (int i = 0; i < steps; i++)
            {
                MoveAxis(1, step.Y, world);
                MoveAxis(0, step.X, world);
                MoveAxis(2, step.Z, world);
            }
        }

        void MoveAxis(int axis, float d, World world)
        {
            if (d == 0)
                return;

            Position[axis] += d;

            Vector3 min = Position - new Vector3(Width / 2, 0, Width / 2);
            Vector3 max = Position + new Vector3(Width / 2, Height, Width / 2);
            int x0 = (int)MathF.Floor(min.X), x1 = (int)MathF.Floor(max.X - 1e-4f);
            int y0 = (int)MathF.Floor(min.Y), y1 = (int)MathF.Floor(max.Y - 1e-4f);
            int z0 = (int)MathF.Floor(min.Z), z1 = (int)MathF.Floor(max.Z - 1e-4f);

            // only the leading layer of blocks in the direction of movement can be newly entered
            if (axis == 0) { if (d > 0) x0 = x1; else x1 = x0; }
            if (axis == 1) { if (d > 0) y0 = y1; else y1 = y0; }
            if (axis == 2) { if (d > 0) z0 = z1; else z1 = z0; }

            for (int y = y0; y <= y1; y++)
            for (int z = z0; z <= z1; z++)
            for (int x = x0; x <= x1; x++)
            {
                if (!world.IsSolid(x, y, z))
                    continue;

                const float eps = 0.001f;
                switch (axis)
                {
                    case 0:
                        Position.X = d > 0 ? x - Width / 2 - eps : x + 1 + Width / 2 + eps;
                        Velocity.X = 0;
                        hitWall = true;
                        break;
                    case 1:
                        if (d > 0)
                            Position.Y = y - Height - eps;
                        else
                        {
                            Position.Y = y + 1;
                            OnGround = true;
                        }
                        Velocity.Y = 0;
                        break;
                    default:
                        Position.Z = d > 0 ? z - Width / 2 - eps : z + 1 + Width / 2 + eps;
                        Velocity.Z = 0;
                        hitWall = true;
                        break;
                }
                return;
            }
        }
    }
}
