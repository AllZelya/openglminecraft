using OpenTK.Mathematics;

namespace OpenTKMinecracft
{
    // 16 x 128 x 16 column of blocks
    internal sealed class Chunk
    {
        public const int Size = 16;
        public const int Height = 128;

        public readonly Vector2i Coord;
        readonly BlockType[] blocks = new BlockType[Size * Size * Height];

        public ChunkMesh? OpaqueMesh;
        public ChunkMesh? LiquidMesh;

        public bool Dirty = true;     // needs a new mesh
        public bool Modified;         // changed by the player, kept in memory when unloaded

        public Chunk(Vector2i coord) => Coord = coord;

        static int Index(int x, int y, int z) => (y * Size + z) * Size + x;

        public BlockType Get(int x, int y, int z) => blocks[Index(x, y, z)];
        public void Set(int x, int y, int z, BlockType type) => blocks[Index(x, y, z)] = type;

        public void DisposeMeshes()
        {
            OpaqueMesh?.Dispose();
            LiquidMesh?.Dispose();
            OpaqueMesh = null;
            LiquidMesh = null;
            Dirty = true;
        }
    }
}
