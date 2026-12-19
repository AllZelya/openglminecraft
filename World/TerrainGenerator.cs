using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // Fills chunks with terrain. Thread-safe: only reads its own noise tables.
    internal sealed class TerrainGenerator
    {
        public const int SeaLevel = 48;

        readonly int seed;
        readonly Perlin continentNoise, hillNoise, mountainNoise, caveNoiseA, caveNoiseB, featureNoise, forestNoise;

        public TerrainGenerator(int seed)
        {
            this.seed = seed;
            continentNoise = new Perlin(seed);
            hillNoise = new Perlin(seed + 1);
            mountainNoise = new Perlin(seed + 2);
            caveNoiseA = new Perlin(seed + 3);
            caveNoiseB = new Perlin(seed + 4);
            featureNoise = new Perlin(seed + 5);
            forestNoise = new Perlin(seed + 6);
        }

        public int HeightAt(int x, int z)
        {
            double continent = continentNoise.Fbm(x * 0.003, z * 0.003, 4);
            double hills = hillNoise.Fbm(x * 0.012, z * 0.012, 4);
            double mountain = Math.Max(0, mountainNoise.Fbm(x * 0.005, z * 0.005, 4) * 1.8 - 0.1);

            double h = SeaLevel + 4 + continent * 30 + hills * 11 + mountain * mountain * 90;
            return Math.Clamp((int)Math.Round(h), 2, Chunk.Height - 12);
        }

        // what the topmost block of a column is made of
        (BlockType top, BlockType filler) Surface(int x, int z, int h)
        {
            double g = featureNoise.Noise(x * 0.05, 0.5, z * 0.05);
            if (h < SeaLevel)
                return g > 0.25 ? (BlockType.Gravel, BlockType.Gravel) : (BlockType.Sand, BlockType.Sand);
            if (h <= SeaLevel + 1)
                return (BlockType.Sand, BlockType.Sand);
            if (h > 95)
                return (BlockType.Snow, BlockType.Dirt);
            if (h > 82 && g > -0.15)
                return (BlockType.Stone, BlockType.Stone);
            return (BlockType.Grass, BlockType.Dirt);
        }

        bool IsCave(int x, int y, int z)
        {
            double a = caveNoiseA.Noise(x * 0.03, y * 0.05, z * 0.03);
            double b = caveNoiseB.Noise(x * 0.03, y * 0.05, z * 0.03);
            return a * a + b * b < 0.004;
        }

        static uint Hash(int x, int z, int seed)
        {
            unchecked
            {
                uint h = (uint)(x * 374761393) + (uint)(z * 668265263) + (uint)(seed * 982451653);
                h = (h ^ (h >> 13)) * 1274126177;
                return h ^ (h >> 16);
            }
        }

        public void Generate(Chunk chunk)
        {
            int ox = chunk.Coord.X * Chunk.Size;
            int oz = chunk.Coord.Y * Chunk.Size;

            for (int lz = 0; lz < Chunk.Size; lz++)
            {
                for (int lx = 0; lx < Chunk.Size; lx++)
                {
                    int wx = ox + lx, wz = oz + lz;
                    int h = HeightAt(wx, wz);
                    var (top, filler) = Surface(wx, wz, h);
                    bool underwater = h < SeaLevel;
                    int top_y = Math.Max(h, SeaLevel);

                    for (int y = 0; y <= top_y; y++)
                    {
                        BlockType b;
                        if (y == 0 || (y <= 2 && Hash(wx * 31 + y, wz, seed) % 3 == 0))
                            b = BlockType.Bedrock;
                        else if (y < h - 3) b = BlockType.Stone;
                        else if (y < h) b = filler;
                        else if (y == h) b = top;
                        else b = BlockType.Water;

                        // caves never break into the sea floor
                        if (b != BlockType.Bedrock && b != BlockType.Water && y > 3
                            && y <= h - (underwater ? 6 : 0) && IsCave(wx, y, wz))
                            b = BlockType.Air;

                        chunk.Set(lx, y, lz, b);
                    }
                }
            }

            // trees: look 2 blocks outside the chunk so leaves from neighbour trees are included
            for (int wz = oz - 2; wz < oz + Chunk.Size + 2; wz++)
            {
                for (int wx = ox - 2; wx < ox + Chunk.Size + 2; wx++)
                {
                    uint hash = Hash(wx, wz, seed);
                    double forest = forestNoise.Fbm(wx * 0.008, wz * 0.008, 2);
                    double density = 0.003 + Math.Max(0, forest) * 0.06;
                    if ((hash % 10000) / 10000.0 >= density)
                        continue;

                    int h = HeightAt(wx, wz);
                    if (Surface(wx, wz, h).top != BlockType.Grass || IsCave(wx, h, wz))
                        continue;

                    PlaceTree(chunk, wx - ox, h + 1, wz - oz, hash);
                }
            }
        }

        static void PlaceTree(Chunk chunk, int x, int y, int z, uint hash)
        {
            int trunk = 4 + (int)((hash >> 8) % 3);

            void SetLeaf(int lx, int ly, int lz)
            {
                if (lx < 0 || lx >= Chunk.Size || lz < 0 || lz >= Chunk.Size || ly >= Chunk.Height) return;
                if (chunk.Get(lx, ly, lz) == BlockType.Air)
                    chunk.Set(lx, ly, lz, BlockType.Leaves);
            }

            for (int dy = trunk - 3; dy <= trunk; dy++)
            {
                int radius = dy >= trunk - 1 ? 1 : 2;
                for (int dz = -radius; dz <= radius; dz++)
                {
                    for (int dx = -radius; dx <= radius; dx++)
                    {
                        bool corner = Math.Abs(dx) == radius && Math.Abs(dz) == radius;
                        if (corner && radius == 2 && ((hash >> (dx + dz * 3 + dy + 12)) & 1) == 0) continue;
                        if (corner && dy == trunk) continue; // plus shape on the very top
                        SetLeaf(x + dx, y + dy, z + dz);
                    }
                }
            }

            if (x >= 0 && x < Chunk.Size && z >= 0 && z < Chunk.Size)
            {
                for (int i = 0; i < trunk && y + i < Chunk.Height; i++)
                    chunk.Set(x, y + i, z, BlockType.Log);
                if (y > 0)
                    chunk.Set(x, y - 1, z, BlockType.Dirt);
            }
        }

        // a dry place near the origin to start
        public Vector3 FindSpawn()
        {
            for (int r = 0; r < 4000; r += 8)
            {
                for (int i = 0; i < 8; i++)
                {
                    double angle = i * Math.PI / 4;
                    int x = (int)(Math.Cos(angle) * r), z = (int)(Math.Sin(angle) * r);
                    int h = HeightAt(x, z);
                    if (h > SeaLevel + 1 && h < 80)
                        return new Vector3(x + 0.5f, h + 1, z + 0.5f);
                }
            }
            return new Vector3(0.5f, Chunk.Height - 10, 0.5f);
        }
    }
}
