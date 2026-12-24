//! Block types and how each of them is drawn.

use crate::atlas;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum BlockType {
    Air,
    Grass,
    Dirt,
    Stone,
    Cobblestone,
    Sand,
    Log,
    Leaves,
    Planks,
    Glass,
    Water,
    Bedrock,
    Snow,
    Bricks,
    Gravel,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RenderKind {
    /// not drawn (air)
    None,
    /// full cube, hides neighbour faces
    Opaque,
    /// cube with see-through pixels (leaves, glass)
    Cutout,
    /// semi-transparent, drawn in a separate blended pass
    Liquid,
}

/// Atlas tiles of a block.
pub struct Tiles {
    pub top: u32,
    pub side: u32,
    pub bottom: u32,
}

impl BlockType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Air => "Air",
            Self::Grass => "Grass",
            Self::Dirt => "Dirt",
            Self::Stone => "Stone",
            Self::Cobblestone => "Cobblestone",
            Self::Sand => "Sand",
            Self::Log => "Log",
            Self::Leaves => "Leaves",
            Self::Planks => "Planks",
            Self::Glass => "Glass",
            Self::Water => "Water",
            Self::Bedrock => "Bedrock",
            Self::Snow => "Snow",
            Self::Bricks => "Bricks",
            Self::Gravel => "Gravel",
        }
    }

    pub fn kind(self) -> RenderKind {
        match self {
            Self::Air => RenderKind::None,
            Self::Leaves | Self::Glass => RenderKind::Cutout,
            Self::Water => RenderKind::Liquid,
            _ => RenderKind::Opaque,
        }
    }

    pub fn is_opaque(self) -> bool {
        self.kind() == RenderKind::Opaque
    }

    pub fn is_solid(self) -> bool {
        !self.is_replaceable()
    }

    /// Air and water: the player moves through them and can place blocks into them.
    pub fn is_replaceable(self) -> bool {
        matches!(self, Self::Air | Self::Water)
    }

    pub fn tiles(self) -> Tiles {
        let all = |t| Tiles { top: t, side: t, bottom: t };
        match self {
            Self::Air | Self::Grass => Tiles { top: atlas::GRASS_TOP, side: atlas::GRASS_SIDE, bottom: atlas::DIRT },
            Self::Snow => Tiles { top: atlas::SNOW, side: atlas::SNOW_SIDE, bottom: atlas::DIRT },
            Self::Log => Tiles { top: atlas::LOG_TOP, side: atlas::LOG_SIDE, bottom: atlas::LOG_TOP },
            Self::Dirt => all(atlas::DIRT),
            Self::Stone => all(atlas::STONE),
            Self::Cobblestone => all(atlas::COBBLESTONE),
            Self::Sand => all(atlas::SAND),
            Self::Leaves => all(atlas::LEAVES),
            Self::Planks => all(atlas::PLANKS),
            Self::Glass => all(atlas::GLASS),
            Self::Water => all(atlas::WATER),
            Self::Bedrock => all(atlas::BEDROCK),
            Self::Bricks => all(atlas::BRICKS),
            Self::Gravel => all(atlas::GRAVEL),
        }
    }
}

pub const DEFAULT_HOTBAR: [BlockType; 9] = [
    BlockType::Grass,
    BlockType::Dirt,
    BlockType::Stone,
    BlockType::Cobblestone,
    BlockType::Planks,
    BlockType::Log,
    BlockType::Glass,
    BlockType::Bricks,
    BlockType::Sand,
];
