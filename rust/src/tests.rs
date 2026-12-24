//! Gameplay tests: they run the real world and player code without a window.

use crate::blocks::BlockType::{self, *};
use crate::chunk::{Chunk, HEIGHT};
use crate::game::Game;
use crate::mesher;
use crate::player::Player;
use crate::raycast;
use crate::terrain::{TerrainGenerator, SEA_LEVEL};
use crate::world::{chunk_coord_of, World};
use glam::{IVec2, IVec3, Vec3};
use std::time::{Duration, Instant};

const DT: f32 = 1.0 / 60.0;

fn load(world: &mut World, position: Vec3) {
    let start = Instant::now();
    while !world.is_ready_around(position) {
        assert!(start.elapsed() < Duration::from_secs(60), "world did not load");
        world.update(position);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A flat stone floor at y = 99 with nothing above it, high over the terrain.
fn arena() -> Game {
    let mut game = Game::new(777);
    game.player = Player::new(Vec3::new(8.5, 100.0, 8.5));
    load(&mut game.world, game.player.position);
    for x in -8..24 {
        for z in -8..24 {
            for y in 99..HEIGHT {
                game.world.set_block(IVec3::new(x, y, z), if y == 99 { Stone } else { Air });
            }
        }
    }
    game.spawn();
    game
}

fn run(game: &mut Game, seconds: f32) {
    for _ in 0..(seconds / DT) as i32 {
        game.update(DT);
    }
}

/// FNV-1a over all blocks of a few chunks; the expected numbers come from the C# generator.
#[test]
fn worlds_match_the_csharp_version() {
    for (seed, expected) in CSHARP_WORLDS {
        let generator = TerrainGenerator::new(seed);
        let mut hash = 0xcbf29ce484222325u64;
        for cz in -4..4 {
            for cx in -4..4 {
                let mut chunk = Chunk::new(IVec2::new(cx * 5, cz * 5));
                generator.generate(&mut chunk);
                for &b in chunk.blocks() {
                    hash = (hash ^ b as u64).wrapping_mul(0x100000001b3);
                }
            }
        }
        assert_eq!(hash, expected, "seed {seed}: got {hash:#x}");
    }
}

const CSHARP_WORLDS: [(i32, u64); 7] = [
    (12345, 0x6957bd422b5d4910),
    (777, 0xe0ae1ebaf6a4194f),
    (4242, 0x2115a07350d3bbb7),
    (0, 0xebd41990a0ef6c9a),
    (-98765, 0x9a1099b0caa71179),
    (i32::MAX, 0xd127e133e399fcbc),
    (i32::MIN, 0x69be381a86babaae),
];

#[test]
fn player_falls_lands_and_jumps_one_block() {
    let mut game = arena();
    game.player.position.y = 120.0;
    run(&mut game, 3.0);
    assert!(game.player.on_ground);
    assert_eq!(game.player.position.y, 100.0);

    game.controls.jump = true;
    game.update(DT);
    game.controls.jump = false;
    let mut top = 0f32;
    for _ in 0..60 {
        game.update(DT);
        top = top.max(game.player.position.y);
    }
    assert!((101.05..101.5).contains(&top), "jumped to {top}");
    assert_eq!(game.player.position.y, 100.0);
}

#[test]
fn walls_stop_the_player() {
    let mut game = arena();
    for x in 0..16 {
        for y in 100..103 {
            game.world.set_block(IVec3::new(x, y, 4), Stone);
        }
    }
    game.controls.forward = true; // yaw -90: towards -Z
    run(&mut game, 0.5);
    assert!(game.player.position.z < 8.0, "the player should walk");
    run(&mut game, 3.0);
    assert!((5.3..5.31).contains(&game.player.position.z), "stopped at {}", game.player.position.z);
}

#[test]
fn flying_ignores_gravity_until_landing() {
    let mut game = arena();
    game.player.flying = true;
    game.controls.jump = true;
    run(&mut game, 0.5);
    game.controls.jump = false;
    run(&mut game, 1.0);
    let y = game.player.position.y;
    assert!(y > 103.0);
    run(&mut game, 1.0);
    assert!((game.player.position.y - y).abs() < 0.01);
    game.controls.down = true;
    run(&mut game, 2.0);
    assert!(!game.player.flying && game.player.on_ground);
}

#[test]
fn player_swims_up_and_climbs_out() {
    let mut game = arena();
    for x in 0..16 {
        for z in 0..16 {
            for y in 100..104 {
                let wall = x == 0 || z == 0 || x == 15 || z == 15;
                game.world.set_block(IVec3::new(x, y, z), if wall { Stone } else { Water });
            }
        }
    }
    run(&mut game, 0.5);
    assert!(game.player.in_water);
    game.controls.jump = true;
    game.controls.forward = true;
    let mut highest = 0f32;
    for _ in 0..600 {
        game.update(DT);
        highest = highest.max(game.player.position.y);
        if game.player.on_ground && game.player.position.y == 104.0 {
            return;
        }
    }
    panic!("never got onto the shore, highest point {highest}");
}

#[test]
fn breaking_and_placing_blocks() {
    let mut game = arena();
    game.player.pitch = -45.0;
    game.update(DT);
    let hit = game.target.expect("looking at the floor");
    assert_eq!(hit.block.y, 99);
    assert_eq!(hit.before, hit.block + IVec3::Y);

    // a click shorter than a frame places exactly one block
    game.selected = 7;
    game.place_button.press();
    game.place_button.release();
    run(&mut game, 1.0);
    assert_eq!(game.world.block(hit.before), Bricks);

    game.pick_block();
    assert_eq!(game.hotbar[game.selected], Bricks);

    game.break_button.press();
    game.break_button.release();
    run(&mut game, 1.0);
    assert_eq!(game.world.block(hit.before), Air);
    assert_eq!(game.world.block(hit.block), Stone);

    // not into the player's own body
    game.player.pitch = -89.0;
    game.update(DT);
    let below = game.target.unwrap();
    game.place_button.press();
    game.update(DT);
    assert_eq!(game.world.block(below.before), Air);
}

#[test]
fn holding_the_button_repeats() {
    let mut game = arena();
    for y in 90..99 {
        game.world.set_block(IVec3::new(8, y, 8), Stone);
    }
    game.player.pitch = -89.0;
    game.break_button.press();
    run(&mut game, 0.9);
    let broken = (90..100).filter(|&y| game.world.block(IVec3::new(8, y, 8)) == Air).count();
    assert!((3..=5).contains(&broken), "broke {broken} blocks");
}

#[test]
fn bedrock_is_unbreakable() {
    let mut game = arena();
    game.world.set_block(IVec3::new(8, 99, 8), Bedrock);
    game.player.pitch = -89.0;
    game.break_button.press();
    run(&mut game, 1.0);
    assert_eq!(game.world.block(IVec3::new(8, 99, 8)), Bedrock);
}

#[test]
fn edits_survive_unloading() {
    let mut game = arena();
    let mark = IVec3::new(-3, 110, -3);
    game.world.set_block(mark, Glass);
    let home = game.player.position;
    let far = home + Vec3::new(1000.0, 0.0, 0.0);
    load(&mut game.world, far);
    assert!(!game.world.is_loaded(chunk_coord_of(home)));
    load(&mut game.world, home);
    assert_eq!(game.world.block(mark), Glass);
}

#[test]
fn raycast_through_water_and_out_of_reach() {
    let mut game = arena();
    game.world.set_block(IVec3::new(8, 101, 6), Water);
    game.world.set_block(IVec3::new(8, 101, 4), Stone);
    let eye = game.player.eye();
    let hit = raycast::cast(&game.world, eye, Vec3::NEG_Z, 6.0).unwrap();
    assert_eq!((hit.block, hit.before), (IVec3::new(8, 101, 4), IVec3::new(8, 101, 5)));
    assert!(raycast::cast(&game.world, eye, Vec3::NEG_Z, 3.0).is_none());
}

fn mesh_faces(blocks: &[(IVec3, BlockType)]) -> (usize, usize) {
    let mut chunk = Chunk::new(IVec2::ZERO);
    for &(p, b) in blocks {
        chunk.set(p.x, p.y, p.z, b);
    }
    let (mut opaque, mut liquid) = (Vec::new(), Vec::new());
    let mut around = [None; 9];
    around[4] = Some(&chunk);
    mesher::build(&mesher::Neighbourhood(around), &mut opaque, &mut liquid);
    let per_face = mesher::FLOATS_PER_VERTEX * 6;
    (opaque.len() / per_face, liquid.len() / per_face)
}

#[test]
fn hidden_faces_are_skipped() {
    let a = IVec3::new(5, 5, 5);
    let b = a + IVec3::X;
    assert_eq!(mesh_faces(&[(a, Stone)]), (6, 0));
    assert_eq!(mesh_faces(&[(a, Stone), (b, Stone)]), (10, 0));
    assert_eq!(mesh_faces(&[(a, Glass), (b, Glass)]), (10, 0));
    assert_eq!(mesh_faces(&[(a, Leaves), (b, Leaves)]), (12, 0));
    assert_eq!(mesh_faces(&[(a, Stone), (b, Water)]), (6, 5));
}

#[test]
fn spawn_is_on_dry_land() {
    for seed in 0..20 {
        let mut game = Game::new(seed);
        load(&mut game.world, game.player.position);
        game.spawn();
        assert!(game.player.position.y > SEA_LEVEL as f32 + 1.0);
        run(&mut game, 1.0);
        assert!(!game.player.in_water, "seed {seed} spawns in water");
    }
}
