//! A 16 x 128 x 16 column of blocks.

use crate::blocks::BlockType;
use glam::IVec2;

pub const SIZE: i32 = 16;
pub const HEIGHT: i32 = 128;

pub struct Chunk {
    pub coord: IVec2,
    blocks: Box<[BlockType]>,
    /// needs a new mesh
    pub dirty: bool,
    /// changed by the player, kept in memory when unloaded
    pub modified: bool,
}

fn index(x: i32, y: i32, z: i32) -> usize {
    ((y * SIZE + z) * SIZE + x) as usize
}

impl Chunk {
    pub fn new(coord: IVec2) -> Self {
        let blocks = vec![BlockType::Air; (SIZE * SIZE * HEIGHT) as usize].into_boxed_slice();
        Self { coord, blocks, dirty: true, modified: false }
    }

    pub fn get(&self, x: i32, y: i32, z: i32) -> BlockType {
        self.blocks[index(x, y, z)]
    }

    pub fn set(&mut self, x: i32, y: i32, z: i32, block: BlockType) {
        self.blocks[index(x, y, z)] = block;
    }

    #[cfg(test)]
    pub fn blocks(&self) -> &[BlockType] {
        &self.blocks
    }
}
