//! Turns chunk blocks into triangles: hidden faces are skipped, every vertex gets
//! a face brightness and ambient occlusion from the blocks around it.

use crate::atlas;
use crate::blocks::{BlockType, RenderKind};
use crate::chunk::{Chunk, HEIGHT, SIZE};

/// position (3), uv (2), shade (1)
pub const FLOATS_PER_VERTEX: usize = 6;

struct Face {
    dir: [i32; 3],
    shade: f32,
    /// as seen from outside: bottom-left, bottom-right, top-right, top-left (CCW)
    corners: [[i32; 3]; 4],
}

const TOP: usize = 2;
const BOTTOM: usize = 3;

#[rustfmt::skip]
const FACES: [Face; 6] = [
    Face { dir: [1, 0, 0],  shade: 0.8,  corners: [[1, 0, 1], [1, 0, 0], [1, 1, 0], [1, 1, 1]] },
    Face { dir: [-1, 0, 0], shade: 0.8,  corners: [[0, 0, 0], [0, 0, 1], [0, 1, 1], [0, 1, 0]] },
    Face { dir: [0, 1, 0],  shade: 1.0,  corners: [[0, 1, 1], [1, 1, 1], [1, 1, 0], [0, 1, 0]] },
    Face { dir: [0, -1, 0], shade: 0.5,  corners: [[0, 0, 0], [1, 0, 0], [1, 0, 1], [0, 0, 1]] },
    Face { dir: [0, 0, 1],  shade: 0.65, corners: [[0, 0, 1], [1, 0, 1], [1, 1, 1], [0, 1, 1]] },
    Face { dir: [0, 0, -1], shade: 0.65, corners: [[1, 0, 0], [0, 0, 0], [0, 1, 0], [1, 1, 0]] },
];

const UVS: [[f32; 2]; 4] = [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
const AO_CURVE: [f32; 4] = [0.45, 0.65, 0.82, 1.0];

/// 3x3 chunks with the one being meshed in the middle, index = (dz + 1) * 3 + dx + 1.
pub struct Neighbourhood<'a>(pub [Option<&'a Chunk>; 9]);

impl Neighbourhood<'_> {
    /// Lookup in coordinates local to the middle chunk; may step into the neighbours.
    fn get(&self, [x, y, z]: [i32; 3]) -> BlockType {
        if y < 0 {
            return BlockType::Bedrock;
        }
        if y >= HEIGHT {
            return BlockType::Air;
        }
        let index = (z.div_euclid(SIZE) + 1) * 3 + x.div_euclid(SIZE) + 1;
        self.0[index as usize].map_or(BlockType::Air, |c| c.get(x.rem_euclid(SIZE), y, z.rem_euclid(SIZE)))
    }

    /// 0 (dark corner) ..= 3 (open)
    fn ambient_occlusion(&self, base: [i32; 3], normal_axis: usize, corner: [i32; 3]) -> usize {
        let (a1, a2) = ((normal_axis + 1) % 3, (normal_axis + 2) % 3);
        let opaque = |use1: bool, use2: bool| {
            let mut p = base;
            if use1 {
                p[a1] += corner[a1] * 2 - 1;
            }
            if use2 {
                p[a2] += corner[a2] * 2 - 1;
            }
            self.get(p).is_opaque() as usize
        };
        let (side1, side2) = (opaque(true, false), opaque(false, true));
        if side1 + side2 == 2 {
            0
        } else {
            3 - side1 - side2 - opaque(true, true)
        }
    }
}

fn face_visible(block: BlockType, other: BlockType) -> bool {
    match block.kind() {
        RenderKind::None => false,
        RenderKind::Opaque => !other.is_opaque(),
        RenderKind::Cutout => !other.is_opaque() && !(block == BlockType::Glass && other == BlockType::Glass),
        RenderKind::Liquid => !other.is_opaque() && other != block,
    }
}

pub fn build(around: &Neighbourhood, opaque: &mut Vec<f32>, liquid: &mut Vec<f32>) {
    let Some(chunk) = around.0[4] else { return };
    let (ox, oz) = (chunk.coord.x * SIZE, chunk.coord.y * SIZE);

    for y in 0..HEIGHT {
        for z in 0..SIZE {
            for x in 0..SIZE {
                let block = chunk.get(x, y, z);
                if block == BlockType::Air {
                    continue;
                }
                let is_liquid = block.kind() == RenderKind::Liquid;
                let tiles = block.tiles();
                let target = if is_liquid { &mut *liquid } else { &mut *opaque };
                // the water surface sits a bit lower than a full block
                let lowered = is_liquid && around.get([x, y + 1, z]) != BlockType::Water;
                let top_height = if lowered { 0.875 } else { 1.0 };

                for (f, face) in FACES.iter().enumerate() {
                    let next = [x + face.dir[0], y + face.dir[1], z + face.dir[2]];
                    if !face_visible(block, around.get(next)) {
                        continue;
                    }
                    let tile = match f {
                        TOP => tiles.top,
                        BOTTOM => tiles.bottom,
                        _ => tiles.side,
                    };
                    let ao: [usize; 4] = std::array::from_fn(|i| {
                        if is_liquid { 3 } else { around.ambient_occlusion(next, f / 2, face.corners[i]) }
                    });
                    // split the quad along the diagonal that interpolates the shading better
                    let order = if ao[0] + ao[2] < ao[1] + ao[3] { [1, 2, 3, 1, 3, 0] } else { [0, 1, 2, 0, 2, 3] };
                    for i in order {
                        let [cx, cy, cz] = face.corners[i];
                        let [u, v] = atlas::uv(tile, UVS[i][0], UVS[i][1]);
                        target.extend_from_slice(&[
                            (ox + x + cx) as f32,
                            y as f32 + if cy == 1 { top_height } else { 0.0 },
                            (oz + z + cz) as f32,
                            u,
                            v,
                            face.shade * AO_CURVE[ao[i]],
                        ]);
                    }
                }
            }
        }
    }
}
