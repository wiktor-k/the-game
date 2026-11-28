//! Platform-independent game logic and rendering.
//!
//! Frontends call [`Game::update`] [`TICKS_PER_SECOND`] times per second and
//! [`Game::draw`] whenever they want a frame. The game draws into any
//! `DrawTarget<Color = Rgb565>` and adapts the visible area to its size.
#![cfg_attr(not(test), no_std)]

mod map;
mod scaled;

use embedded_graphics::{
    mono_font::{MonoTextStyleBuilder, ascii::FONT_6X10},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

use map::{Map, rect, rgb};
pub use scaled::Scaled;

/// Logic updates per second.
pub const TICKS_PER_SECOND: u32 = 60;

/// Pixel scales cycled with the joystick press.
const SCALES: [u32; 3] = [1, 2, 3];
const SCALE_LABELS: [&str; 3] = ["1x", "2x", "3x"];
const DEFAULT_SCALE: usize = 1;

/// Positions are stored in 1/16 px.
const SUBPX: i32 = 16;
/// Walking speed in sub-pixels per tick (1 px per tick).
const SPEED: i32 = SUBPX;
/// Collision box relative to the sprite's top-left corner: the feet.
const HITBOX: Rectangle = Rectangle::new(Point::new(3, 9), Size::new(10, 7));

/// State of the console buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Buttons {
    pub up: bool,
    pub down: bool,
    pub left: bool,
    pub right: bool,
    /// Joystick press.
    pub center: bool,
    pub a: bool,
    pub b: bool,
    pub x: bool,
    pub y: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dir {
    Up,
    Down,
    Left,
    Right,
}

struct Player {
    /// Sprite top-left corner in sub-pixels.
    pos: Point,
    dir: Dir,
    /// Ticks spent walking, drives the animation.
    walk: u32,
}

impl Player {
    fn px(&self) -> Point {
        Point::new(self.pos.x.div_euclid(SUBPX), self.pos.y.div_euclid(SUBPX))
    }

    fn collides(map: &Map, pos: Point) -> bool {
        let px = Point::new(pos.x.div_euclid(SUBPX), pos.y.div_euclid(SUBPX));
        map.is_blocked(&HITBOX.translate(px))
    }

    /// Moves one sub-pixel at a time so the player stops flush against obstacles.
    fn move_by(&mut self, map: &Map, delta: Point) {
        for step in [
            Point::new(delta.x.signum(), 0),
            Point::new(0, delta.y.signum()),
        ] {
            let count = (delta.x * step.x + delta.y * step.y).abs();
            for _ in 0..count {
                if Self::collides(map, self.pos + step) {
                    break;
                }
                self.pos += step;
            }
        }
    }

    fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        const SKIN: Rgb565 = rgb(0xf4, 0xc8, 0x9c);
        const HAIR: Rgb565 = rgb(0x6a, 0x3c, 0x1e);
        const TUNIC: Rgb565 = rgb(0x2e, 0x5c, 0xc8);
        const BOOTS: Rgb565 = rgb(0x4a, 0x2c, 0x1a);
        const EYE: Rgb565 = rgb(0x10, 0x10, 0x18);

        let o = self.px();
        let (left_leg, right_leg) = match (self.walk / 8) % 2 {
            _ if self.walk == 0 => (0, 0),
            0 => (1, 0),
            _ => (0, 1),
        };
        rect(d, o, (5, 13 + left_leg, 2, 2), BOOTS)?;
        rect(d, o, (9, 13 + right_leg, 2, 2), BOOTS)?;
        rect(d, o, (4, 8, 8, 5), TUNIC)?;
        rect(d, o, (3, 9, 1, 3), SKIN)?;
        rect(d, o, (12, 9, 1, 3), SKIN)?;
        if self.dir == Dir::Up {
            rect(d, o, (4, 1, 8, 7), HAIR)?;
        } else {
            rect(d, o, (4, 4, 8, 4), SKIN)?;
            rect(d, o, (4, 1, 8, 3), HAIR)?;
        }
        match self.dir {
            Dir::Up => {}
            Dir::Down => {
                rect(d, o, (6, 5, 1, 2), EYE)?;
                rect(d, o, (9, 5, 1, 2), EYE)?;
            }
            Dir::Left => rect(d, o, (5, 5, 1, 2), EYE)?,
            Dir::Right => rect(d, o, (10, 5, 1, 2), EYE)?,
        }
        Ok(())
    }
}

pub struct Game {
    map: Map,
    player: Player,
    /// Index into [`SCALES`].
    scale: usize,
    prev: Buttons,
    tick: u32,
    /// Show the scale label until this tick.
    label_until: u32,
}

impl Default for Game {
    fn default() -> Self {
        Self::new()
    }
}

impl Game {
    pub fn new() -> Self {
        Self {
            map: Map::TEST,
            player: Player {
                // In front of the house door.
                pos: Point::new(5 * 16, 6 * 16) * SUBPX,
                dir: Dir::Down,
                walk: 0,
            },
            scale: DEFAULT_SCALE,
            prev: Buttons::default(),
            tick: 0,
            label_until: 0,
        }
    }

    pub fn update(&mut self, input: Buttons) {
        self.tick = self.tick.wrapping_add(1);

        if input.center && !self.prev.center {
            self.scale = (self.scale + 1) % SCALES.len();
            self.label_until = self.tick + TICKS_PER_SECOND;
        }
        self.prev = input;

        let delta = Point::new(
            input.right as i32 - input.left as i32,
            input.down as i32 - input.up as i32,
        ) * SPEED;
        let p = &mut self.player;
        p.dir = match (delta.x.signum(), delta.y.signum()) {
            (-1, _) => Dir::Left,
            (1, _) => Dir::Right,
            (_, -1) => Dir::Up,
            (_, 1) => Dir::Down,
            _ => p.dir,
        };
        p.walk = if delta == Point::zero() {
            0
        } else {
            p.walk + 1
        };
        p.move_by(&self.map, delta);
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, target: &mut D) -> Result<(), D::Error> {
        let scale = SCALES[self.scale];
        let mut screen = Scaled::new(target, scale);
        let view = Rectangle::new(self.camera(screen.size()), screen.size());

        let mut world = screen.translated(-view.top_left);
        self.map.draw(&mut world, &view, self.tick)?;
        self.player.draw(&mut world)?;

        if self.tick < self.label_until {
            let style = MonoTextStyleBuilder::new()
                .font(&FONT_6X10)
                .text_color(Rgb565::WHITE)
                .background_color(Rgb565::BLACK)
                .build();
            Text::with_baseline(
                SCALE_LABELS[self.scale],
                Point::new(2, 2),
                style,
                Baseline::Top,
            )
            .draw(&mut screen)?;
        }
        Ok(())
    }

    /// Top-left corner of the view: follows the player, stays within the map,
    /// centres the map when it is smaller than the view.
    fn camera(&self, view: Size) -> Point {
        let map = self.map.size_px();
        let center = self.player.px() + Point::new(8, 8);
        let axis = |c: i32, v: u32, m: u32| {
            let (v, m) = (v as i32, m as i32);
            if v >= m {
                (m - v) / 2
            } else {
                (c - v / 2).clamp(0, m - v)
            }
        };
        Point::new(
            axis(center.x, view.width, map.width),
            axis(center.y, view.height, map.height),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(game: &mut Game, input: Buttons, ticks: u32) {
        for _ in 0..ticks {
            game.update(input);
        }
    }

    #[test]
    fn start_position_is_free() {
        let game = Game::new();
        assert!(!Player::collides(&game.map, game.player.pos));
    }

    #[test]
    fn walls_stop_the_player() {
        let mut game = Game::new();
        // Walk left for a long time: the forest border must stop us.
        walk(
            &mut game,
            Buttons {
                left: true,
                ..Default::default()
            },
            1000,
        );
        let x = game.player.px().x;
        assert!(
            x + HITBOX.top_left.x >= 16,
            "walked into the border: x = {x}"
        );
        assert!(!Player::collides(&game.map, game.player.pos));
    }

    #[test]
    fn joystick_press_cycles_scale() {
        let mut game = Game::new();
        let press = Buttons {
            center: true,
            ..Default::default()
        };
        game.update(press);
        game.update(press); // held: no repeat
        assert_eq!(SCALES[game.scale], 3);
        game.update(Buttons::default());
        game.update(press);
        assert_eq!(SCALES[game.scale], 1);
    }

    #[test]
    fn camera_stays_inside_map() {
        let game = Game::new();
        let cam = game.camera(Size::new(120, 120));
        assert!(cam.x >= 0 && cam.y >= 0);
        // A view larger than the map is centred.
        let cam = game.camera(Size::new(1000, 1000));
        assert!(cam.x < 0 && cam.y < 0);
    }
}
