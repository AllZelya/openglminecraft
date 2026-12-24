//! Game rules: what the player's input does to the player and the world.

use crate::blocks::{BlockType, DEFAULT_HOTBAR};
use crate::player::{Controls, Player};
use crate::raycast::{self, Hit};
use crate::world::World;

const RENDER_DISTANCE: i32 = 8; // in chunks
const REACH_DISTANCE: f32 = 6.0;
/// seconds between actions while a mouse button is held
const CLICK_REPEAT: f32 = 0.25;

/// A mouse button that acts on press and then repeats while held.
#[derive(Default)]
pub struct Button {
    held: bool,
    /// pressed since the last frame; keeps clicks shorter than a frame
    pressed: bool,
    timer: f32,
}

impl Button {
    pub fn press(&mut self) {
        self.held = true;
        self.pressed = true;
    }

    pub fn release(&mut self) {
        self.held = false;
    }

    fn fires(&mut self, dt: f32) -> bool {
        self.timer -= dt;
        let fire = self.pressed || (self.held && self.timer <= 0.0);
        self.pressed = false;
        if fire {
            self.timer = CLICK_REPEAT;
        }
        fire
    }
}

pub struct Game {
    pub seed: i32,
    pub world: World,
    pub player: Player,
    pub hotbar: [BlockType; 9],
    pub selected: usize,
    pub spawned: bool,
    pub target: Option<Hit>,
    pub controls: Controls,
    pub break_button: Button,
    pub place_button: Button,
}

impl Game {
    pub fn new(seed: i32) -> Self {
        let world = World::new(seed, RENDER_DISTANCE);
        let player = Player::new(world.generator.find_spawn());
        Self {
            seed,
            world,
            player,
            hotbar: DEFAULT_HOTBAR,
            selected: 0,
            spawned: false,
            target: None,
            controls: Controls::default(),
            break_button: Button::default(),
            place_button: Button::default(),
        }
    }

    /// Lets go of everything, for example when the window loses focus.
    pub fn release_input(&mut self) {
        self.controls = Controls::default();
        self.break_button = Button::default();
        self.place_button = Button::default();
    }

    pub fn scroll_hotbar(&mut self, steps: i32) {
        self.selected = (self.selected as i32 + steps).rem_euclid(self.hotbar.len() as i32) as usize;
    }

    pub fn spawn(&mut self) {
        self.player.place_on_surface(&self.world);
        self.spawned = true;
    }

    pub fn update(&mut self, dt: f32) {
        self.world.update(self.player.position);
        if !self.spawned {
            return;
        }
        self.player.update(dt, self.controls, &self.world);
        self.aim();

        if self.break_button.fires(dt) {
            self.break_block();
        }
        if self.place_button.fires(dt) {
            self.place_block();
        }
    }

    fn aim(&mut self) {
        self.target = raycast::cast(&self.world, self.player.eye(), self.player.front(), REACH_DISTANCE);
    }

    fn break_block(&mut self) {
        if let Some(hit) = self.target {
            if self.world.block(hit.block) != BlockType::Bedrock {
                self.world.set_block(hit.block, BlockType::Air);
                self.aim();
            }
        }
    }

    fn place_block(&mut self) {
        if let Some(hit) = self.target {
            let block = self.hotbar[self.selected];
            let free = self.world.block(hit.before).is_replaceable();
            let blocked = block.is_solid() && self.player.intersects(hit.before);
            if free && !blocked && self.world.set_block(hit.before, block) {
                self.aim();
            }
        }
    }

    /// Puts the block under the crosshair into the hotbar.
    pub fn pick_block(&mut self) {
        let Some(hit) = self.target else { return };
        let block = self.world.block(hit.block);
        if block == BlockType::Bedrock {
            return;
        }
        match self.hotbar.iter().position(|&b| b == block) {
            Some(slot) => self.selected = slot,
            None => self.hotbar[self.selected] = block,
        }
    }
}
