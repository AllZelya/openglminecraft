//! First-person player: walking with gravity and block collisions, swimming and flying.

use crate::blocks::BlockType;
use crate::chunk::HEIGHT as WORLD_HEIGHT;
use crate::world::World;
use glam::{IVec3, Vec3};

pub const WIDTH: f32 = 0.6;
pub const HEIGHT: f32 = 1.8;
pub const EYE_HEIGHT: f32 = 1.62;

const GRAVITY: f32 = 28.0;
const JUMP_SPEED: f32 = 8.4;
const WALK_SPEED: f32 = 4.3;
const SPRINT_SPEED: f32 = 5.6;
const FLY_SPEED: f32 = 11.0;
const MOUSE_SENSITIVITY: f32 = 0.12;

/// Movement keys held during a frame.
#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub forward: bool,
    pub back: bool,
    pub left: bool,
    pub right: bool,
    pub jump: bool,
    pub down: bool,
    pub sprint: bool,
}

pub struct Player {
    /// centre of the feet
    pub position: Vec3,
    pub velocity: Vec3,
    /// degrees, -90 looks towards -Z
    pub yaw: f32,
    pub pitch: f32,
    pub on_ground: bool,
    pub flying: bool,
    pub in_water: bool,
    hit_wall: bool,
}

impl Player {
    pub fn new(position: Vec3) -> Self {
        Self {
            position,
            velocity: Vec3::ZERO,
            yaw: -90.0,
            pitch: -15.0,
            on_ground: false,
            flying: false,
            in_water: false,
            hit_wall: false,
        }
    }

    pub fn eye(&self) -> Vec3 {
        self.position + Vec3::Y * EYE_HEIGHT
    }

    pub fn front(&self) -> Vec3 {
        let (yaw, pitch) = (self.yaw.to_radians(), self.pitch.to_radians());
        Vec3::new(pitch.cos() * yaw.cos(), pitch.sin(), pitch.cos() * yaw.sin()).normalize()
    }

    pub fn look(&mut self, dx: f32, dy: f32) {
        self.yaw = (self.yaw + dx * MOUSE_SENSITIVITY) % 360.0;
        self.pitch = (self.pitch - dy * MOUSE_SENSITIVITY).clamp(-89.9, 89.9);
    }

    pub fn update(&mut self, dt: f32, keys: Controls, world: &World) {
        let yaw = self.yaw.to_radians();
        let forward = Vec3::new(yaw.cos(), 0.0, yaw.sin());
        let right = Vec3::new(-forward.z, 0.0, forward.x);
        let axis = |plus: bool, minus: bool| plus as i32 as f32 - minus as i32 as f32;
        let wish = (forward * axis(keys.forward, keys.back) + right * axis(keys.right, keys.left)).normalize_or_zero();

        let body = (self.position + Vec3::Y * 0.4).floor().as_ivec3();
        self.in_water = world.block(body) == BlockType::Water;

        let blend = |rate: f32| 1.0 - (-rate * dt).exp();
        let v = &mut self.velocity;
        if self.flying {
            let speed = if keys.sprint { FLY_SPEED * 2.0 } else { FLY_SPEED };
            let target = (wish + Vec3::Y * axis(keys.jump, keys.down)) * speed;
            *v = v.lerp(target, blend(10.0));
        } else if self.in_water {
            let speed = if keys.sprint { 3.5 } else { 2.5 };
            v.x += (wish.x * speed - v.x) * blend(6.0);
            v.z += (wish.z * speed - v.z) * blend(6.0);
            v.y -= 9.0 * dt;
            if keys.jump {
                // next to a wall: climb out onto the shore
                v.y = if self.hit_wall { 5.5 } else { (v.y + 30.0 * dt).min(3.5) };
            }
            v.y = v.y.max(-3.5);
        } else {
            let speed = if keys.sprint { SPRINT_SPEED } else { WALK_SPEED };
            let rate = if self.on_ground { 20.0 } else { 5.0 };
            v.x += (wish.x * speed - v.x) * blend(rate);
            v.z += (wish.z * speed - v.z) * blend(rate);
            v.y = (v.y - GRAVITY * dt).max(-60.0);
            if keys.jump && self.on_ground {
                v.y = JUMP_SPEED;
            }
        }

        self.advance(self.velocity * dt, world);

        if self.on_ground {
            self.flying = false;
        }
    }

    // ---------------- collisions ----------------

    fn bounds(&self) -> (Vec3, Vec3) {
        let half = WIDTH / 2.0;
        (self.position - Vec3::new(half, 0.0, half), self.position + Vec3::new(half, HEIGHT, half))
    }

    /// Range of cells the body occupies.
    fn cells(&self) -> (IVec3, IVec3) {
        let (min, max) = self.bounds();
        (min.floor().as_ivec3(), (max - 1e-4).floor().as_ivec3())
    }

    pub fn intersects(&self, block: IVec3) -> bool {
        let (min, max) = self.bounds();
        let b = block.as_vec3();
        max.cmpgt(b).all() && min.cmplt(b + 1.0).all()
    }

    /// Lift the player out of terrain (used once the spawn area is loaded).
    pub fn place_on_surface(&mut self, world: &World) {
        for _ in 0..WORLD_HEIGHT {
            let (lo, hi) = self.cells();
            if !any_solid(world, lo, hi) {
                break;
            }
            self.position.y = self.position.y.floor() + 1.0;
        }
        self.velocity = Vec3::ZERO;
    }

    fn advance(&mut self, delta: Vec3, world: &World) {
        self.on_ground = false;
        self.hit_wall = false;

        // sub-steps so fast falls can't tunnel through a block
        let steps = (delta.abs().max_element() / 0.4).ceil().max(1.0);
        let step = delta / steps;
        for _ in 0..steps as i32 {
            for axis in [1, 0, 2] {
                self.move_axis(axis, step[axis], world);
            }
        }
    }

    fn move_axis(&mut self, axis: usize, d: f32, world: &World) {
        if d == 0.0 {
            return;
        }
        self.position[axis] += d;

        // only the leading layer of blocks in the direction of movement can be newly entered
        let (mut lo, mut hi) = self.cells();
        let layer = if d > 0.0 { hi[axis] } else { lo[axis] };
        lo[axis] = layer;
        hi[axis] = layer;
        if !any_solid(world, lo, hi) {
            return;
        }

        const EPS: f32 = 0.001;
        self.velocity[axis] = 0.0;
        if axis == 1 {
            if d > 0.0 {
                self.position.y = layer as f32 - HEIGHT - EPS;
            } else {
                self.position.y = layer as f32 + 1.0;
                self.on_ground = true;
            }
        } else {
            let half = WIDTH / 2.0 + EPS;
            self.position[axis] = if d > 0.0 { layer as f32 - half } else { layer as f32 + 1.0 + half };
            self.hit_wall = true;
        }
    }
}

fn any_solid(world: &World, lo: IVec3, hi: IVec3) -> bool {
    (lo.y..=hi.y).any(|y| (lo.z..=hi.z).any(|z| (lo.x..=hi.x).any(|x| world.is_solid(IVec3::new(x, y, z)))))
}
