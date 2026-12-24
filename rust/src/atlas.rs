//! All block textures in one 128x128 image: an 8x8 grid of 16x16 tiles, painted in code.
//! The formulas match Graphics/TextureAtlas.cs, so both versions look the same.

pub const TILE_SIZE: usize = 16;
pub const TILES_PER_ROW: usize = 8;
pub const SIZE_PX: usize = TILE_SIZE * TILES_PER_ROW;

pub const GRASS_TOP: u32 = 0;
pub const GRASS_SIDE: u32 = 1;
pub const DIRT: u32 = 2;
pub const STONE: u32 = 3;
pub const COBBLESTONE: u32 = 4;
pub const SAND: u32 = 5;
pub const LOG_SIDE: u32 = 6;
pub const LOG_TOP: u32 = 7;
pub const LEAVES: u32 = 8;
pub const PLANKS: u32 = 9;
pub const GLASS: u32 = 10;
pub const WATER: u32 = 11;
pub const BEDROCK: u32 = 12;
pub const SNOW: u32 = 13;
pub const SNOW_SIDE: u32 = 14;
pub const BRICKS: u32 = 15;
pub const GRAVEL: u32 = 16;
/// plain white, used by the UI for solid colors
pub const WHITE: u32 = 63;

/// `u`, `v` are 0..1 inside the tile; `v = 0` is the top row.
pub fn uv(tile: u32, u: f32, v: f32) -> [f32; 2] {
    let row = TILES_PER_ROW as u32;
    [((tile % row) as f32 + u) / row as f32, ((tile / row) as f32 + v) / row as f32]
}

fn hash(tile: u32, x: usize, y: usize) -> f32 {
    let mut h = tile.wrapping_mul(73856093) ^ (x as u32).wrapping_mul(19349663) ^ (y as u32).wrapping_mul(83492791);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5bd1e995);
    h ^= h >> 15;
    (h & 0xFFFF) as f32 / 65535.0
}

type Rgb = [f32; 3];

struct Canvas(Vec<u8>);

impl Canvas {
    fn put(&mut self, tile: u32, x: usize, y: usize, [r, g, b]: Rgb, shade: f32, alpha: u8) {
        let tx = (tile as usize % TILES_PER_ROW) * TILE_SIZE + x;
        let ty = (tile as usize / TILES_PER_ROW) * TILE_SIZE + y;
        let i = (ty * SIZE_PX + tx) * 4;
        // float -> u8 casts saturate, so no clamping is needed
        self.0[i..i + 4].copy_from_slice(&[(r * shade) as u8, (g * shade) as u8, (b * shade) as u8, alpha]);
    }

    fn shade(&mut self, tile: u32, x: usize, y: usize, color: Rgb, shade: f32) {
        self.put(tile, x, y, color, shade, 255);
    }
}

pub fn generate() -> Vec<u8> {
    const GRASS_COLOR: Rgb = [92.0, 154.0, 52.0];
    const DIRT_COLOR: Rgb = [134.0, 96.0, 67.0];
    const SNOW_COLOR: Rgb = [242.0, 246.0, 250.0];
    const BARK_COLOR: Rgb = [105.0, 82.0, 50.0];

    let mut c = Canvas(vec![0; SIZE_PX * SIZE_PX * 4]);

    // cobblestone: voronoi cells
    let cells: Vec<[f32; 2]> = (0..7).map(|k| [hash(200 + k, 1, 1) * 16.0, hash(300 + k, 2, 2) * 16.0]).collect();

    for y in 0..TILE_SIZE {
        for x in 0..TILE_SIZE {
            let n = hash(1, x, y);
            let n2 = hash(2, x, y);

            c.shade(GRASS_TOP, x, y, GRASS_COLOR, 0.78 + 0.35 * hash(GRASS_TOP, x, y));

            let mut dirt = 0.75 + 0.3 * hash(DIRT, x, y);
            if n2 > 0.92 {
                dirt *= 0.72;
            }
            c.shade(DIRT, x, y, DIRT_COLOR, dirt);

            // dirt with a ragged green / white top
            if y < 3 + (hash(99, x, 0) * 3.0) as usize {
                c.shade(GRASS_SIDE, x, y, GRASS_COLOR, 0.78 + 0.35 * hash(GRASS_SIDE, x, y));
            } else {
                c.shade(GRASS_SIDE, x, y, DIRT_COLOR, dirt);
            }
            if y < 4 + (hash(98, x, 0) * 2.0) as usize {
                c.shade(SNOW_SIDE, x, y, SNOW_COLOR, 0.93 + 0.07 * n);
            } else {
                c.shade(SNOW_SIDE, x, y, DIRT_COLOR, dirt);
            }
            c.shade(SNOW, x, y, SNOW_COLOR, 0.93 + 0.07 * n);

            let mut stone = 0.82 + 0.25 * hash(STONE, x, y);
            if hash(77, x / 3, y) > 0.85 {
                stone *= 0.85;
            }
            c.shade(STONE, x, y, [128.0; 3], stone);

            let (mut d1, mut d2, mut nearest) = (f32::MAX, f32::MAX, 0);
            for (k, cell) in cells.iter().enumerate() {
                let wrap = |d: f32| d.abs().min(16.0 - d.abs());
                let dx = wrap(x as f32 + 0.5 - cell[0]);
                let dy = wrap(y as f32 + 0.5 - cell[1]);
                let d = (dx * dx + dy * dy).sqrt();
                if d < d1 {
                    d2 = d1;
                    d1 = d;
                    nearest = k as u32;
                } else if d < d2 {
                    d2 = d;
                }
            }
            if d2 - d1 < 1.1 {
                c.shade(COBBLESTONE, x, y, [70.0; 3], 0.9 + 0.2 * n);
            } else {
                c.shade(COBBLESTONE, x, y, [110.0 + 40.0 * hash(400 + nearest, 0, 0); 3], 0.88 + 0.2 * n2);
            }

            c.shade(SAND, x, y, [218.0, 205.0, 160.0], 0.9 + 0.14 * hash(SAND, x, y));

            // logs: vertical bark stripes, rings on top
            let bark = (0.8 + 0.25 * hash(500, x, 0)) * (0.92 + 0.12 * n);
            c.shade(LOG_SIDE, x, y, BARK_COLOR, bark);
            let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
            if dx.abs().max(dy.abs()) > 6.5 {
                c.shade(LOG_TOP, x, y, BARK_COLOR, bark);
            } else {
                let ring = ((dx * dx + dy * dy).sqrt() * 1.1) as i32 % 2;
                let f = if ring == 0 { 1.0 } else { 0.84 };
                c.shade(LOG_TOP, x, y, [176.0, 141.0, 88.0], f * (0.95 + 0.1 * n));
            }

            // small holes for the alpha cutout
            let leaf_alpha = if hash(600, x, y) < 0.18 { 0 } else { 255 };
            c.put(LEAVES, x, y, [58.0, 128.0, 38.0], 0.65 + 0.5 * hash(LEAVES, x, y), leaf_alpha);

            let row = y / 4;
            if y % 4 == 3 || x == (row * 5 + 3) % 16 {
                c.shade(PLANKS, x, y, [110.0, 85.0, 50.0], 0.9 + 0.1 * n);
            } else {
                let f = if row % 2 == 0 { 1.0 } else { 0.94 };
                c.shade(PLANKS, x, y, [165.0, 132.0, 80.0], (0.88 + 0.15 * n) * f);
            }

            // glass: frame and a couple of highlights, transparent inside
            let border = x == 0 || x == 15 || y == 0 || y == 15;
            let shine = (x == y + 4 && x > 5 && x < 10) || (x == y + 6 && x > 8 && x < 12);
            if border {
                c.shade(GLASS, x, y, [210.0, 232.0, 240.0], 1.0);
            } else if shine {
                c.shade(GLASS, x, y, [240.0, 250.0, 255.0], 1.0);
            }

            c.put(WATER, x, y, [45.0, 95.0, 205.0], 0.85 + 0.2 * hash(WATER, x, y), 165);
            c.shade(BEDROCK, x, y, [100.0; 3], 0.3 + 0.75 * hash(BEDROCK, x, y));

            if y % 4 == 3 || (x + (row % 2) * 4) % 8 == 7 {
                c.shade(BRICKS, x, y, [175.0, 165.0, 155.0], 0.92 + 0.1 * n);
            } else {
                c.shade(BRICKS, x, y, [152.0, 72.0, 55.0], 0.85 + 0.2 * n2);
            }

            if hash(700, x / 2, y / 2) > 0.7 {
                c.shade(GRAVEL, x, y, [100.0, 95.0, 90.0], 0.85 + 0.2 * n);
            } else {
                c.shade(GRAVEL, x, y, [130.0, 125.0, 120.0], 0.6 + 0.6 * hash(GRAVEL, x, y));
            }

            c.shade(WHITE, x, y, [255.0; 3], 1.0);
        }
    }
    c.0
}
