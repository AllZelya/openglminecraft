namespace OpenTKMinecracft
{
    // Turns chunk blocks into triangles: hidden faces are skipped, every vertex gets
    // a face brightness and ambient occlusion from the blocks around it.
    internal static class ChunkMesher
    {
        // face order: +X, -X, +Y, -Y, +Z, -Z
        static readonly int[,] Dirs = { { 1, 0, 0 }, { -1, 0, 0 }, { 0, 1, 0 }, { 0, -1, 0 }, { 0, 0, 1 }, { 0, 0, -1 } };
        static readonly float[] FaceShade = { 0.8f, 0.8f, 1.0f, 0.5f, 0.65f, 0.65f };
        static readonly float[] AoCurve = { 0.45f, 0.65f, 0.82f, 1.0f };

        // corners of each face as seen from outside: bottom-left, bottom-right, top-right, top-left (CCW)
        static readonly int[,,] Corners =
        {
            { { 1, 0, 1 }, { 1, 0, 0 }, { 1, 1, 0 }, { 1, 1, 1 } }, // +X
            { { 0, 0, 0 }, { 0, 0, 1 }, { 0, 1, 1 }, { 0, 1, 0 } }, // -X
            { { 0, 1, 1 }, { 1, 1, 1 }, { 1, 1, 0 }, { 0, 1, 0 } }, // +Y
            { { 0, 0, 0 }, { 1, 0, 0 }, { 1, 0, 1 }, { 0, 0, 1 } }, // -Y
            { { 0, 0, 1 }, { 1, 0, 1 }, { 1, 1, 1 }, { 0, 1, 1 } }, // +Z
            { { 1, 0, 0 }, { 0, 0, 0 }, { 0, 1, 0 }, { 1, 1, 0 } }, // -Z
        };
        static readonly float[,] Uvs = { { 0, 1 }, { 1, 1 }, { 1, 0 }, { 0, 0 } };
        static readonly int[] Normal = { 0, 1, 2, 0, 2, 3 };
        static readonly int[] Flipped = { 1, 2, 3, 1, 3, 0 };

        // neighbours[1,1] is the chunk being meshed; others may be null
        public static void Build(Chunk?[,] neighbours, List<float> opaque, List<float> liquid)
        {
            Chunk chunk = neighbours[1, 1]!;
            int ox = chunk.Coord.X * Chunk.Size;
            int oz = chunk.Coord.Y * Chunk.Size;
            Span<int> ao = stackalloc int[4];

            for (int y = 0; y < Chunk.Height; y++)
            for (int z = 0; z < Chunk.Size; z++)
            for (int x = 0; x < Chunk.Size; x++)
            {
                BlockType block = chunk.Get(x, y, z);
                if (block == BlockType.Air)
                    continue;

                BlockInfo info = Blocks.Get(block);
                bool isLiquid = info.Kind == RenderKind.Liquid;
                List<float> target = isLiquid ? liquid : opaque;

                // water surface sits a bit lower than a full block
                float topHeight = 1f;
                if (isLiquid && Get(neighbours, x, y + 1, z) != BlockType.Water)
                    topHeight = 0.875f;

                for (int f = 0; f < 6; f++)
                {
                    int dx = Dirs[f, 0], dy = Dirs[f, 1], dz = Dirs[f, 2];
                    BlockType other = Get(neighbours, x + dx, y + dy, z + dz);
                    if (!FaceVisible(block, info.Kind, other))
                        continue;

                    int tile = f == 2 ? info.Top : f == 3 ? info.Bottom : info.Side;
                    int tileX = tile % TextureAtlas.TilesPerRow, tileY = tile / TextureAtlas.TilesPerRow;

                    for (int i = 0; i < 4; i++)
                        ao[i] = isLiquid ? 3 : AmbientOcclusion(neighbours, x, y, z, f, i);

                    int[] order = ao[0] + ao[2] < ao[1] + ao[3] ? Flipped : Normal;
                    foreach (int i in order)
                    {
                        int cx = Corners[f, i, 0], cy = Corners[f, i, 1], cz = Corners[f, i, 2];
                        target.Add(ox + x + cx);
                        target.Add(y + (cy == 1 ? topHeight : 0));
                        target.Add(oz + z + cz);
                        target.Add((tileX + Uvs[i, 0]) / TextureAtlas.TilesPerRow);
                        target.Add((tileY + Uvs[i, 1]) / TextureAtlas.TilesPerRow);
                        target.Add(FaceShade[f] * AoCurve[ao[i]]);
                    }
                }
            }
        }

        static bool FaceVisible(BlockType block, RenderKind kind, BlockType other)
        {
            RenderKind otherKind = Blocks.Get(other).Kind;
            switch (kind)
            {
                case RenderKind.Opaque:
                    return otherKind != RenderKind.Opaque;
                case RenderKind.Cutout:
                    if (otherKind == RenderKind.Opaque) return false;
                    return !(block == BlockType.Glass && other == BlockType.Glass);
                case RenderKind.Liquid:
                    return other != block && otherKind != RenderKind.Opaque;
                default:
                    return false;
            }
        }

        // 0 (dark corner) .. 3 (open)
        static int AmbientOcclusion(Chunk?[,] n, int x, int y, int z, int face, int corner)
        {
            Span<int> basePos = stackalloc int[3] { x + Dirs[face, 0], y + Dirs[face, 1], z + Dirs[face, 2] };
            int normalAxis = Dirs[face, 0] != 0 ? 0 : Dirs[face, 1] != 0 ? 1 : 2;
            int a1 = (normalAxis + 1) % 3, a2 = (normalAxis + 2) % 3;
            int s1 = Corners[face, corner, a1] == 1 ? 1 : -1;
            int s2 = Corners[face, corner, a2] == 1 ? 1 : -1;

            Span<int> p = stackalloc int[3];

            basePos.CopyTo(p); p[a1] += s1;
            bool side1 = Blocks.IsOpaque(Get(n, p[0], p[1], p[2]));

            basePos.CopyTo(p); p[a2] += s2;
            bool side2 = Blocks.IsOpaque(Get(n, p[0], p[1], p[2]));

            if (side1 && side2)
                return 0;

            basePos.CopyTo(p); p[a1] += s1; p[a2] += s2;
            bool cornerBlock = Blocks.IsOpaque(Get(n, p[0], p[1], p[2]));

            return 3 - (side1 ? 1 : 0) - (side2 ? 1 : 0) - (cornerBlock ? 1 : 0);
        }

        // block lookup in chunk-local coordinates that may step into neighbouring chunks
        static BlockType Get(Chunk?[,] n, int x, int y, int z)
        {
            if (y < 0) return BlockType.Bedrock;
            if (y >= Chunk.Height) return BlockType.Air;
            int ix = x < 0 ? 0 : x >= Chunk.Size ? 2 : 1;
            int iz = z < 0 ? 0 : z >= Chunk.Size ? 2 : 1;
            Chunk? c = n[ix, iz];
            if (c == null) return BlockType.Air;
            return c.Get(x - (ix - 1) * Chunk.Size, y, z - (iz - 1) * Chunk.Size);
        }
    }
}
