using OpenTK.Graphics.OpenGL4;
using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // All block textures live in one 128x128 texture: an 8x8 grid of 16x16 tiles.
    // The pixels are generated in code, so the game needs no image files.
    internal sealed class TextureAtlas : IDisposable
    {
        public const int TileSize = 16;
        public const int TilesPerRow = 8;
        public const int SizePx = TileSize * TilesPerRow;

        // tile indices
        public const int GrassTop = 0, GrassSide = 1, Dirt = 2, Stone = 3, Cobblestone = 4, Sand = 5,
            LogSide = 6, LogTop = 7, Leaves = 8, Planks = 9, Glass = 10, Water = 11, Bedrock = 12,
            Snow = 13, SnowSide = 14, Bricks = 15, Gravel = 16, White = 63;

        public readonly int Handle;

        public TextureAtlas()
        {
            byte[] pixels = Generate();

            Handle = GL.GenTexture();
            GL.BindTexture(TextureTarget.Texture2D, Handle);
            GL.PixelStore(PixelStoreParameter.UnpackAlignment, 1);
            GL.TexImage2D(TextureTarget.Texture2D, 0, PixelInternalFormat.Rgba, SizePx, SizePx, 0,
                PixelFormat.Rgba, PixelType.UnsignedByte, pixels);

            GL.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureMinFilter, (int)TextureMinFilter.NearestMipmapLinear);
            GL.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureMagFilter, (int)TextureMagFilter.Nearest);
            GL.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureWrapS, (int)TextureWrapMode.ClampToEdge);
            GL.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureWrapT, (int)TextureWrapMode.ClampToEdge);
            // 16px tiles -> 4 mip levels keep every level aligned to tile borders (no bleeding between tiles)
            GL.TexParameter(TextureTarget.Texture2D, TextureParameterName.TextureMaxLevel, 4);
            GL.GenerateMipmap(GenerateMipmapTarget.Texture2D);
        }

        public void Bind(int unit = 0)
        {
            GL.ActiveTexture(TextureUnit.Texture0 + unit);
            GL.BindTexture(TextureTarget.Texture2D, Handle);
        }

        // u, v in 0..1 inside the tile; v = 0 is the top row of the tile
        public static Vector2 Uv(int tile, float u, float v)
            => new(((tile % TilesPerRow) + u) / TilesPerRow, ((tile / TilesPerRow) + v) / TilesPerRow);

        public void Dispose() => GL.DeleteTexture(Handle);

        // ---------------- procedural pixel art ----------------

        static float Hash(int tile, int x, int y)
        {
            unchecked
            {
                uint h = (uint)(tile * 73856093) ^ (uint)(x * 19349663) ^ (uint)(y * 83492791);
                h ^= h >> 13;
                h *= 0x5bd1e995;
                h ^= h >> 15;
                return (h & 0xFFFF) / 65535f;
            }
        }

        static byte[] Generate()
        {
            byte[] px = new byte[SizePx * SizePx * 4];

            void Put(int tile, int x, int y, float r, float g, float b, float a = 255)
            {
                int tx = (tile % TilesPerRow) * TileSize + x;
                int ty = (tile / TilesPerRow) * TileSize + y;
                int i = (ty * SizePx + tx) * 4;
                px[i] = (byte)Math.Clamp(r, 0, 255);
                px[i + 1] = (byte)Math.Clamp(g, 0, 255);
                px[i + 2] = (byte)Math.Clamp(b, 0, 255);
                px[i + 3] = (byte)Math.Clamp(a, 0, 255);
            }

            void Shade(int tile, int x, int y, float r, float g, float b, float f, float a = 255)
                => Put(tile, x, y, r * f, g * f, b * f, a);

            // cobblestone: voronoi cells
            const int stones = 7;
            var cells = new Vector2[stones];
            for (int k = 0; k < stones; k++)
                cells[k] = new Vector2(Hash(200 + k, 1, 1) * 16, Hash(300 + k, 2, 2) * 16);

            for (int y = 0; y < TileSize; y++)
            {
                for (int x = 0; x < TileSize; x++)
                {
                    float n = Hash(1, x, y);
                    float n2 = Hash(2, x, y);

                    // grass top
                    Shade(GrassTop, x, y, 92, 154, 52, 0.78f + 0.35f * Hash(GrassTop, x, y));

                    // dirt
                    float dirtF = 0.75f + 0.3f * Hash(Dirt, x, y);
                    if (n2 > 0.92f) dirtF *= 0.72f;
                    Shade(Dirt, x, y, 134, 96, 67, dirtF);

                    // grass side: dirt with a ragged green top
                    int grassDepth = 3 + (int)(Hash(99, x, 0) * 3);
                    if (y < grassDepth)
                        Shade(GrassSide, x, y, 92, 154, 52, 0.78f + 0.35f * Hash(GrassSide, x, y));
                    else
                        Shade(GrassSide, x, y, 134, 96, 67, dirtF);

                    // snow side
                    int snowDepth = 4 + (int)(Hash(98, x, 0) * 2);
                    if (y < snowDepth)
                        Shade(SnowSide, x, y, 242, 246, 250, 0.93f + 0.07f * n);
                    else
                        Shade(SnowSide, x, y, 134, 96, 67, dirtF);

                    // stone
                    float stoneF = 0.82f + 0.25f * Hash(Stone, x, y);
                    if (Hash(77, x / 3, y) > 0.85f) stoneF *= 0.85f;
                    Shade(Stone, x, y, 128, 128, 128, stoneF);

                    // cobblestone
                    float d1 = float.MaxValue, d2 = float.MaxValue;
                    int nearest = 0;
                    for (int k = 0; k < stones; k++)
                    {
                        float dx = MathF.Abs(x + 0.5f - cells[k].X); dx = MathF.Min(dx, 16 - dx);
                        float dy = MathF.Abs(y + 0.5f - cells[k].Y); dy = MathF.Min(dy, 16 - dy);
                        float d = MathF.Sqrt(dx * dx + dy * dy);
                        if (d < d1) { d2 = d1; d1 = d; nearest = k; }
                        else if (d < d2) d2 = d;
                    }
                    if (d2 - d1 < 1.1f)
                        Shade(Cobblestone, x, y, 70, 70, 70, 0.9f + 0.2f * n);
                    else
                    {
                        float baseGray = 110 + 40 * Hash(400 + nearest, 0, 0);
                        Shade(Cobblestone, x, y, baseGray, baseGray, baseGray, 0.88f + 0.2f * n2);
                    }

                    // sand
                    Shade(Sand, x, y, 218, 205, 160, 0.9f + 0.14f * Hash(Sand, x, y));

                    // log side: vertical bark stripes
                    float column = 0.8f + 0.25f * Hash(500, x, 0);
                    Shade(LogSide, x, y, 105, 82, 50, column * (0.92f + 0.12f * n));

                    // log top: rings with bark border
                    {
                        float dx = x - 7.5f, dy = y - 7.5f;
                        if (MathF.Max(MathF.Abs(dx), MathF.Abs(dy)) > 6.5f)
                            Shade(LogTop, x, y, 105, 82, 50, column * (0.92f + 0.12f * n));
                        else
                        {
                            int ring = (int)(MathF.Sqrt(dx * dx + dy * dy) * 1.1f) % 2;
                            Shade(LogTop, x, y, 176, 141, 88, (ring == 0 ? 1f : 0.84f) * (0.95f + 0.1f * n));
                        }
                    }

                    // leaves: small holes for alpha cutout
                    float leafAlpha = Hash(600, x, y) < 0.18f ? 0 : 255;
                    Shade(Leaves, x, y, 58, 128, 38, 0.65f + 0.5f * Hash(Leaves, x, y), leafAlpha);

                    // planks
                    {
                        int board = y / 4;
                        bool seam = y % 4 == 3 || x == (board * 5 + 3) % 16;
                        if (seam)
                            Shade(Planks, x, y, 110, 85, 50, 0.9f + 0.1f * n);
                        else
                            Shade(Planks, x, y, 165, 132, 80, (0.88f + 0.15f * n) * (board % 2 == 0 ? 1f : 0.94f));
                    }

                    // glass: frame + a couple of highlights, transparent inside
                    {
                        bool border = x == 0 || x == 15 || y == 0 || y == 15;
                        bool shine = (x - y == 4 && x > 5 && x < 10) || (x - y == 6 && x > 8 && x < 12);
                        if (border)
                            Put(Glass, x, y, 210, 232, 240);
                        else if (shine)
                            Put(Glass, x, y, 240, 250, 255);
                        else
                            Put(Glass, x, y, 0, 0, 0, 0);
                    }

                    // water (semi-transparent)
                    Shade(Water, x, y, 45, 95, 205, 0.85f + 0.2f * Hash(Water, x, y), 165);

                    // bedrock
                    Shade(Bedrock, x, y, 100, 100, 100, 0.3f + 0.75f * Hash(Bedrock, x, y));

                    // snow
                    Shade(Snow, x, y, 242, 246, 250, 0.93f + 0.07f * n);

                    // bricks
                    {
                        int row = y / 4;
                        bool mortar = y % 4 == 3 || (x + (row % 2) * 4) % 8 == 7;
                        if (mortar)
                            Shade(Bricks, x, y, 175, 165, 155, 0.92f + 0.1f * n);
                        else
                            Shade(Bricks, x, y, 152, 72, 55, 0.85f + 0.2f * n2);
                    }

                    // gravel
                    if (Hash(700, x / 2, y / 2) > 0.7f)
                        Shade(Gravel, x, y, 100, 95, 90, 0.85f + 0.2f * n);
                    else
                        Shade(Gravel, x, y, 130, 125, 120, 0.6f + 0.6f * Hash(Gravel, x, y));

                    // plain white (used by the UI for solid colors)
                    Put(White, x, y, 255, 255, 255);
                }
            }

            return px;
        }
    }
}
