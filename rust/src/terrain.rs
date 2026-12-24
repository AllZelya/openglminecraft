//! World generation. Mirrors World/TerrainGenerator.cs block for block:
//! change both together, otherwise seeds stop matching between the versions.

use crate::blocks::BlockType;
use crate::chunk::{Chunk, HEIGHT, SIZE};
use crate::noise::Perlin;
use glam::Vec3;

pub const SEA_LEVEL: i32 = 48;

pub struct TerrainGenerator {
    seed: i32,
    continent: Perlin,
    hills: Perlin,
    mountains: Perlin,
    cave_a: Perlin,
    cave_b: Perlin,
    feature: Perlin,
    forest: Perlin,
}

fn hash(x: i32, z: i32, seed: i32) -> u32 {
    let h = (x.wrapping_mul(374761393) as u32)
        .wrapping_add(z.wrapping_mul(668265263) as u32)
        .wrapping_add(seed.wrapping_mul(982451653) as u32);
    let h = (h ^ (h >> 13)).wrapping_mul(1274126177);
    h ^ (h >> 16)
}

impl TerrainGenerator {
    pub fn new(seed: i32) -> Self {
        let perlin = |i| Perlin::new(seed.wrapping_add(i));
        Self {
            seed,
            continent: perlin(0),
            hills: perlin(1),
            mountains: perlin(2),
            cave_a: perlin(3),
            cave_b: perlin(4),
            feature: perlin(5),
            forest: perlin(6),
        }
    }

    pub fn height_at(&self, x: i32, z: i32) -> i32 {
        let (x, z) = (x as f64, z as f64);
        let continent = self.continent.fbm(x * 0.003, z * 0.003, 4);
        let hills = self.hills.fbm(x * 0.012, z * 0.012, 4);
        let mountain = (self.mountains.fbm(x * 0.005, z * 0.005, 4) * 1.8 - 0.1).max(0.0);

        let h = (SEA_LEVEL + 4) as f64 + continent * 30.0 + hills * 11.0 + mountain * mountain * 90.0;
        (h.round_ties_even() as i32).clamp(2, HEIGHT - 12)
    }

    /// (top block, filler below it) of a column
    fn surface(&self, x: i32, z: i32, h: i32) -> (BlockType, BlockType) {
        use BlockType::*;
        let g = self.feature.noise(x as f64 * 0.05, 0.5, z as f64 * 0.05);
        if h < SEA_LEVEL {
            if g > 0.25 { (Gravel, Gravel) } else { (Sand, Sand) }
        } else if h <= SEA_LEVEL + 1 {
            (Sand, Sand)
        } else if h > 95 {
            (Snow, Dirt)
        } else if h > 82 && g > -0.15 {
            (Stone, Stone)
        } else {
            (Grass, Dirt)
        }
    }

    fn is_cave(&self, x: i32, y: i32, z: i32) -> bool {
        let (x, y, z) = (x as f64 * 0.03, y as f64 * 0.05, z as f64 * 0.03);
        let a = self.cave_a.noise(x, y, z);
        let b = self.cave_b.noise(x, y, z);
        a * a + b * b < 0.004
    }

    pub fn generate(&self, chunk: &mut Chunk) {
        let (ox, oz) = (chunk.coord.x * SIZE, chunk.coord.y * SIZE);

        for lz in 0..SIZE {
            for lx in 0..SIZE {
                let (wx, wz) = (ox + lx, oz + lz);
                let h = self.height_at(wx, wz);
                let (top, filler) = self.surface(wx, wz, h);
                // caves never break into the sea floor
                let cave_top = if h < SEA_LEVEL { h - 6 } else { h };

                for y in 0..=h.max(SEA_LEVEL) {
                    let bedrock =
                        y == 0 || (y <= 2 && hash(wx.wrapping_mul(31).wrapping_add(y), wz, self.seed) % 3 == 0);
                    let block = if bedrock {
                        BlockType::Bedrock
                    } else if y > h {
                        BlockType::Water
                    } else if y > 3 && y <= cave_top && self.is_cave(wx, y, wz) {
                        BlockType::Air
                    } else if y == h {
                        top
                    } else if y >= h - 3 {
                        filler
                    } else {
                        BlockType::Stone
                    };
                    chunk.set(lx, y, lz, block);
                }
            }
        }

        // trees: look 2 blocks outside the chunk so leaves from neighbour trees are included
        for wz in oz - 2..oz + SIZE + 2 {
            for wx in ox - 2..ox + SIZE + 2 {
                let hash = hash(wx, wz, self.seed);
                let forest = self.forest.fbm(wx as f64 * 0.008, wz as f64 * 0.008, 2);
                let density = 0.003 + forest.max(0.0) * 0.06;
                if (hash % 10000) as f64 / 10000.0 >= density {
                    continue;
                }
                let h = self.height_at(wx, wz);
                if self.surface(wx, wz, h).0 == BlockType::Grass && !self.is_cave(wx, h, wz) {
                    place_tree(chunk, wx - ox, h + 1, wz - oz, hash);
                }
            }
        }
    }

    /// a dry place near the origin to start
    pub fn find_spawn(&self) -> Vec3 {
        for r in (0..4000).step_by(8) {
            for i in 0..8 {
                let angle = i as f64 * std::f64::consts::PI / 4.0;
                let x = (angle.cos() * r as f64) as i32;
                let z = (angle.sin() * r as f64) as i32;
                let h = self.height_at(x, z);
                if h > SEA_LEVEL + 1 && h < 80 {
                    return Vec3::new(x as f32 + 0.5, h as f32 + 1.0, z as f32 + 0.5);
                }
            }
        }
        Vec3::new(0.5, HEIGHT as f32 - 10.0, 0.5)
    }
}

fn place_tree(chunk: &mut Chunk, x: i32, y: i32, z: i32, hash: u32) {
    let trunk = 4 + ((hash >> 8) % 3) as i32;
    let inside = |x: i32, z: i32| (0..SIZE).contains(&x) && (0..SIZE).contains(&z);

    for dy in trunk - 3..=trunk {
        let radius = if dy >= trunk - 1 { 1 } else { 2 };
        for dz in -radius..=radius {
            for dx in -radius..=radius {
                let corner = i32::abs(dx) == radius && i32::abs(dz) == radius;
                if corner && radius == 2 && (hash >> (dx + dz * 3 + dy + 12)) & 1 == 0 {
                    continue;
                }
                if corner && dy == trunk {
                    continue; // plus shape on the very top
                }
                let (lx, ly, lz) = (x + dx, y + dy, z + dz);
                if inside(lx, lz) && ly < HEIGHT && chunk.get(lx, ly, lz) == BlockType::Air {
                    chunk.set(lx, ly, lz, BlockType::Leaves);
                }
            }
        }
    }

    if inside(x, z) {
        for ly in y..(y + trunk).min(HEIGHT) {
            chunk.set(x, ly, z, BlockType::Log);
        }
        chunk.set(x, y - 1, z, BlockType::Dirt);
    }
}
