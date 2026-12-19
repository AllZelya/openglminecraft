using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    internal static class Raycast
    {
        // Walks the voxel grid along the ray (Amanatides & Woo). Returns the first block that can be
        // targeted and the empty cell in front of it (where a new block would be placed).
        public static bool Cast(World world, Vector3 origin, Vector3 direction, float maxDistance,
                                out Vector3i hit, out Vector3i before)
        {
            int x = (int)MathF.Floor(origin.X), y = (int)MathF.Floor(origin.Y), z = (int)MathF.Floor(origin.Z);
            int stepX = Math.Sign(direction.X), stepY = Math.Sign(direction.Y), stepZ = Math.Sign(direction.Z);

            float tDeltaX = direction.X != 0 ? MathF.Abs(1 / direction.X) : float.PositiveInfinity;
            float tDeltaY = direction.Y != 0 ? MathF.Abs(1 / direction.Y) : float.PositiveInfinity;
            float tDeltaZ = direction.Z != 0 ? MathF.Abs(1 / direction.Z) : float.PositiveInfinity;

            float tMaxX = direction.X > 0 ? (x + 1 - origin.X) * tDeltaX : direction.X < 0 ? (origin.X - x) * tDeltaX : float.PositiveInfinity;
            float tMaxY = direction.Y > 0 ? (y + 1 - origin.Y) * tDeltaY : direction.Y < 0 ? (origin.Y - y) * tDeltaY : float.PositiveInfinity;
            float tMaxZ = direction.Z > 0 ? (z + 1 - origin.Z) * tDeltaZ : direction.Z < 0 ? (origin.Z - z) * tDeltaZ : float.PositiveInfinity;

            before = new Vector3i(x, y, z);
            float t = 0;
            while (t <= maxDistance)
            {
                BlockType block = world.GetBlock(x, y, z);
                if (block != BlockType.Air && block != BlockType.Water)
                {
                    hit = new Vector3i(x, y, z);
                    return true;
                }

                before = new Vector3i(x, y, z);
                if (tMaxX < tMaxY && tMaxX < tMaxZ) { x += stepX; t = tMaxX; tMaxX += tDeltaX; }
                else if (tMaxY < tMaxZ) { y += stepY; t = tMaxY; tMaxY += tDeltaY; }
                else { z += stepZ; t = tMaxZ; tMaxZ += tDeltaZ; }
            }

            hit = default;
            return false;
        }
    }
}
