//! Chunks around the player: generated on worker threads, unloaded when far away.
//! Knows nothing about OpenGL; meshes live in `WorldRenderer`.

use crate::blocks::BlockType;
use crate::chunk::{Chunk, HEIGHT, SIZE};
use crate::mesher::Neighbourhood;
use crate::terrain::TerrainGenerator;
use glam::{IVec2, IVec3, Vec3};
use std::collections::{HashMap, HashSet};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub struct World {
    pub generator: Arc<TerrainGenerator>,
    pub render_distance: i32,
    chunks: HashMap<IVec2, Chunk>,
    /// player-modified chunks that are out of range
    stored: HashMap<IVec2, Chunk>,
    pending: HashSet<IVec2>,
    max_pending: usize,
    requests: Sender<IVec2>,
    generated: Receiver<Chunk>,
    /// sorted by distance from the centre
    offsets: Vec<IVec2>,
}

fn chunk_coord(x: i32, z: i32) -> IVec2 {
    IVec2::new(x.div_euclid(SIZE), z.div_euclid(SIZE))
}

pub fn chunk_coord_of(position: Vec3) -> IVec2 {
    let p = position.floor().as_ivec3();
    chunk_coord(p.x, p.z)
}

fn around(coord: IVec2) -> impl Iterator<Item = IVec2> {
    (-1..=1).flat_map(move |dz| (-1..=1).map(move |dx| coord + IVec2::new(dx, dz)))
}

impl World {
    pub fn new(seed: i32, render_distance: i32) -> Self {
        let generator = Arc::new(TerrainGenerator::new(seed));
        let workers = std::thread::available_parallelism().map_or(2, |n| n.get().saturating_sub(1).max(2));

        // the workers stop by themselves when the world (and its request channel) is dropped
        let (requests, request_rx) = channel::<IVec2>();
        let (generated_tx, generated) = channel();
        let request_rx = Arc::new(Mutex::new(request_rx));
        for _ in 0..workers {
            let (generator, rx, tx) = (generator.clone(), request_rx.clone(), generated_tx.clone());
            std::thread::spawn(move || loop {
                let request = rx.lock().unwrap().recv();
                let Ok(coord) = request else { break };
                let mut chunk = Chunk::new(coord);
                generator.generate(&mut chunk);
                if tx.send(chunk).is_err() {
                    break;
                }
            });
        }

        let r = render_distance + 1;
        let mut offsets: Vec<IVec2> = (-r..=r)
            .flat_map(|z| (-r..=r).map(move |x| IVec2::new(x, z)))
            .filter(|o| o.length_squared() <= r * r)
            .collect();
        offsets.sort_by_key(|o| o.length_squared());

        Self {
            generator,
            render_distance,
            chunks: HashMap::new(),
            stored: HashMap::new(),
            pending: HashSet::new(),
            max_pending: workers * 2,
            requests,
            generated,
            offsets,
        }
    }

    pub fn loaded_chunks(&self) -> usize {
        self.chunks.len()
    }

    pub fn is_loaded(&self, coord: IVec2) -> bool {
        self.chunks.contains_key(&coord)
    }

    // ---------------- block access ----------------

    fn block_if_loaded(&self, p: IVec3) -> Option<BlockType> {
        if !(0..HEIGHT).contains(&p.y) {
            return Some(BlockType::Air);
        }
        let chunk = self.chunks.get(&chunk_coord(p.x, p.z))?;
        Some(chunk.get(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE)))
    }

    pub fn block(&self, p: IVec3) -> BlockType {
        self.block_if_loaded(p).unwrap_or(BlockType::Air)
    }

    /// Unknown (not yet generated) space counts as solid so the player can't fall into it.
    pub fn is_solid(&self, p: IVec3) -> bool {
        p.y < 0 || self.block_if_loaded(p).map_or(true, BlockType::is_solid)
    }

    pub fn set_block(&mut self, p: IVec3, block: BlockType) -> bool {
        let coord = chunk_coord(p.x, p.z);
        if !(0..HEIGHT).contains(&p.y) {
            return false;
        }
        let Some(chunk) = self.chunks.get_mut(&coord) else { return false };
        chunk.set(p.x.rem_euclid(SIZE), p.y, p.z.rem_euclid(SIZE), block);
        chunk.modified = true;

        // remesh this chunk and any neighbour whose faces or shading touch the changed block
        for dz in -1..=1 {
            for dx in -1..=1 {
                if let Some(c) = self.chunks.get_mut(&chunk_coord(p.x + dx, p.z + dz)) {
                    c.dirty = true;
                }
            }
        }
        true
    }

    // ---------------- streaming ----------------

    pub fn update(&mut self, player: Vec3) {
        let centre = chunk_coord_of(player);
        let keep = self.render_distance + 3;
        let in_range = |c: IVec2| (c - centre).abs().max_element() <= keep;

        // 1. collect chunks finished by the worker threads
        while let Ok(chunk) = self.generated.try_recv() {
            self.pending.remove(&chunk.coord);
            if in_range(chunk.coord) {
                self.insert(chunk);
            }
        }

        // 2. request missing chunks, nearest first
        for i in 0..self.offsets.len() {
            if self.pending.len() >= self.max_pending {
                break;
            }
            let coord = centre + self.offsets[i];
            if self.chunks.contains_key(&coord) || self.pending.contains(&coord) {
                continue;
            }
            if let Some(saved) = self.stored.remove(&coord) {
                self.insert(saved);
            } else if self.requests.send(coord).is_ok() {
                self.pending.insert(coord);
            }
        }

        // 3. unload far chunks
        let far: Vec<IVec2> = self.chunks.keys().copied().filter(|&c| !in_range(c)).collect();
        for coord in far {
            if let Some(chunk) = self.chunks.remove(&coord).filter(|c| c.modified) {
                self.stored.insert(coord, chunk);
            }
        }
    }

    fn insert(&mut self, chunk: Chunk) {
        let coord = chunk.coord;
        self.chunks.insert(coord, chunk);
        for c in around(coord) {
            if let Some(c) = self.chunks.get_mut(&c) {
                c.dirty = true;
            }
        }
    }

    /// The chunk under the player and all its neighbours are generated.
    pub fn is_ready_around(&self, position: Vec3) -> bool {
        around(chunk_coord_of(position)).all(|c| self.is_loaded(c))
    }

    // ---------------- meshing support ----------------

    /// Nearest chunk in view that needs a new mesh and has the neighbours to build it.
    pub fn next_dirty(&self, centre: IVec2) -> Option<IVec2> {
        self.offsets
            .iter()
            .take_while(|o| o.length_squared() <= self.render_distance * self.render_distance)
            .map(|&o| centre + o)
            .find(|&c| {
                self.chunks.get(&c).is_some_and(|chunk| chunk.dirty)
                    && [IVec2::X, IVec2::NEG_X, IVec2::Y, IVec2::NEG_Y].iter().all(|&d| self.is_loaded(c + d))
            })
    }

    pub fn neighbourhood(&self, coord: IVec2) -> Neighbourhood<'_> {
        let mut chunks = around(coord).map(|c| self.chunks.get(&c));
        Neighbourhood(std::array::from_fn(|_| chunks.next().flatten()))
    }

    pub fn mark_clean(&mut self, coord: IVec2) {
        if let Some(chunk) = self.chunks.get_mut(&coord) {
            chunk.dirty = false;
        }
    }
}
