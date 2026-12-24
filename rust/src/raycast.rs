//! Finds the block under the crosshair.

use crate::world::World;
use glam::{IVec3, Vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub block: IVec3,
    /// the free cell in front of it, where a new block would be placed
    pub before: IVec3,
}

/// Walks the voxel grid along the ray (Amanatides & Woo).
pub fn cast(world: &World, origin: Vec3, direction: Vec3, max_distance: f32) -> Option<Hit> {
    let mut cell = origin.floor().as_ivec3();
    let mut before = cell;

    let mut step = IVec3::ZERO;
    let mut t_delta = Vec3::INFINITY;
    let mut t_max = Vec3::INFINITY;
    for a in 0..3 {
        let d = direction[a];
        if d != 0.0 {
            step[a] = if d > 0.0 { 1 } else { -1 };
            t_delta[a] = (1.0 / d).abs();
            let to_border = if d > 0.0 { cell[a] as f32 + 1.0 - origin[a] } else { origin[a] - cell[a] as f32 };
            t_max[a] = to_border * t_delta[a];
        }
    }

    let mut t = 0.0;
    while t <= max_distance {
        if !world.block(cell).is_replaceable() {
            return Some(Hit { block: cell, before });
        }
        before = cell;
        let axis = if t_max.x < t_max.y && t_max.x < t_max.z {
            0
        } else if t_max.y < t_max.z {
            1
        } else {
            2
        };
        cell[axis] += step[axis];
        t = t_max[axis];
        t_max[axis] += t_delta[axis];
    }
    None
}
