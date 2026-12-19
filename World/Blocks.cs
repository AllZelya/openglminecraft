namespace OpenTKMinecracft
{
    public enum BlockType : byte
    {
        Air, Grass, Dirt, Stone, Cobblestone, Sand, Log, Leaves, Planks, Glass, Water, Bedrock, Snow, Bricks, Gravel
    }

    public enum RenderKind
    {
        None,    // not drawn (air)
        Opaque,  // full cube, hides neighbour faces
        Cutout,  // cube with see-through pixels (leaves, glass)
        Liquid   // semi-transparent, drawn in a separate blended pass
    }

    public readonly record struct BlockInfo(string Name, RenderKind Kind, bool Solid, int Top, int Side, int Bottom);

    public static class Blocks
    {
        static readonly BlockInfo[] Info =
        {
            new("Air",         RenderKind.None,   false, 0, 0, 0),
            new("Grass",       RenderKind.Opaque, true,  TextureAtlas.GrassTop, TextureAtlas.GrassSide, TextureAtlas.Dirt),
            new("Dirt",        RenderKind.Opaque, true,  TextureAtlas.Dirt, TextureAtlas.Dirt, TextureAtlas.Dirt),
            new("Stone",       RenderKind.Opaque, true,  TextureAtlas.Stone, TextureAtlas.Stone, TextureAtlas.Stone),
            new("Cobblestone", RenderKind.Opaque, true,  TextureAtlas.Cobblestone, TextureAtlas.Cobblestone, TextureAtlas.Cobblestone),
            new("Sand",        RenderKind.Opaque, true,  TextureAtlas.Sand, TextureAtlas.Sand, TextureAtlas.Sand),
            new("Log",         RenderKind.Opaque, true,  TextureAtlas.LogTop, TextureAtlas.LogSide, TextureAtlas.LogTop),
            new("Leaves",      RenderKind.Cutout, true,  TextureAtlas.Leaves, TextureAtlas.Leaves, TextureAtlas.Leaves),
            new("Planks",      RenderKind.Opaque, true,  TextureAtlas.Planks, TextureAtlas.Planks, TextureAtlas.Planks),
            new("Glass",       RenderKind.Cutout, true,  TextureAtlas.Glass, TextureAtlas.Glass, TextureAtlas.Glass),
            new("Water",       RenderKind.Liquid, false, TextureAtlas.Water, TextureAtlas.Water, TextureAtlas.Water),
            new("Bedrock",     RenderKind.Opaque, true,  TextureAtlas.Bedrock, TextureAtlas.Bedrock, TextureAtlas.Bedrock),
            new("Snow",        RenderKind.Opaque, true,  TextureAtlas.Snow, TextureAtlas.SnowSide, TextureAtlas.Dirt),
            new("Bricks",      RenderKind.Opaque, true,  TextureAtlas.Bricks, TextureAtlas.Bricks, TextureAtlas.Bricks),
            new("Gravel",      RenderKind.Opaque, true,  TextureAtlas.Gravel, TextureAtlas.Gravel, TextureAtlas.Gravel),
        };

        public static BlockInfo Get(BlockType type) => Info[(int)type];
        public static bool IsOpaque(BlockType type) => Info[(int)type].Kind == RenderKind.Opaque;
        public static bool IsSolid(BlockType type) => Info[(int)type].Solid;

        // blocks the player can place
        public static readonly BlockType[] DefaultHotbar =
        {
            BlockType.Grass, BlockType.Dirt, BlockType.Stone, BlockType.Cobblestone, BlockType.Planks,
            BlockType.Log, BlockType.Glass, BlockType.Bricks, BlockType.Sand
        };
    }
}
