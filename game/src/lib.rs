//! Platform-independent game logic and rendering.
//!
//! Frontends call [`Game::update`] [`TICKS_PER_SECOND`] times per second and
//! [`Game::draw`] whenever they want a frame. The game draws into any
//! `DrawTarget<Color = Rgb565>` and adapts the visible area to its size.
#![cfg_attr(not(test), no_std)]

mod assets;
mod map;
mod scaled;

use embedded_graphics::{
    mono_font::{MonoTextStyleBuilder, ascii::FONT_6X10},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

use assets::NINJA;
use map::Map;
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
    /// Height level, see [`assets::MapData::levels`].
    level: u8,
    dir: Dir,
    /// Ticks spent walking, drives the animation.
    walk: u32,
}

impl Player {
    /// Places the player with its feet at `feet` (in pixels).
    fn new(map: &Map, feet: Point) -> Self {
        let mut player = Player {
            pos: (feet - Point::new(8, 14)) * SUBPX,
            level: 0,
            dir: Dir::Down,
            walk: 0,
        };
        player.level = map.zone_level(player.feet()).unwrap_or(0);
        player
    }

    fn px(&self) -> Point {
        Point::new(self.pos.x.div_euclid(SUBPX), self.pos.y.div_euclid(SUBPX))
    }

    /// Centre of the hitbox, in pixels.
    fn feet(&self) -> Point {
        HITBOX.translate(self.px()).center()
    }

    fn collides(&self, map: &Map, pos: Point) -> bool {
        let px = Point::new(pos.x.div_euclid(SUBPX), pos.y.div_euclid(SUBPX));
        map.is_blocked(&HITBOX.translate(px), self.level)
    }

    /// Moves one sub-pixel at a time so the player stops flush against
    /// obstacles, then changes level if the feet are in a zone.
    fn move_by(&mut self, map: &Map, delta: Point) {
        for step in [
            Point::new(delta.x.signum(), 0),
            Point::new(0, delta.y.signum()),
        ] {
            let count = (delta.x * step.x + delta.y * step.y).abs();
            for _ in 0..count {
                if self.collides(map, self.pos + step) {
                    break;
                }
                self.pos += step;
            }
        }
        if let Some(level) = map.zone_level(self.feet()) {
            self.level = level;
        }
    }

    fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        // Sheet columns are directions, rows are walking frames.
        let column = match self.dir {
            Dir::Down => 0,
            Dir::Up => 1,
            Dir::Left => 2,
            Dir::Right => 3,
        };
        let frame = if self.walk == 0 {
            0
        } else {
            (self.walk / 8 % 4) as i32
        };
        NINJA.draw_tile(d, (column, frame), self.px())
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
        let map = Map::TEST;
        Self {
            player: Player::new(&map, map.spawn()),
            map,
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

        let time_ms = (u64::from(self.tick) * 1000 / u64::from(TICKS_PER_SECOND)) as u32;
        let mut world = screen.translated(-view.top_left);
        // Levels up to the player's are below it, e.g. a bridge it walks on;
        // higher ones are above it, e.g. a bridge it walks under.
        let level = usize::from(self.player.level);
        self.map.draw_levels(&mut world, ..=level, &view, time_ms)?;
        self.player.draw(&mut world)?;
        self.map
            .draw_levels(&mut world, level + 1.., &view, time_ms)?;
        self.map.draw_above(&mut world, &view, time_ms)?;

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
        assert!(!game.player.collides(&game.map, game.player.pos));
    }

    #[test]
    fn walls_stop_the_player() {
        let mut game = Game::new();
        // Walk left for a long time: the border must stop us.
        walk(
            &mut game,
            Buttons {
                left: true,
                ..Default::default()
            },
            1000,
        );
        let x = game.player.px().x;
        assert!(x + HITBOX.top_left.x >= 0, "left the map: x = {x}");
        assert!(!game.player.collides(&game.map, game.player.pos));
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

#[cfg(test)]
mod level_tests {
    use super::*;
    use crate::assets::{Level, MapData, Zone};

    // 5×5 tiles: a wall across row 2 on level 0, a bridge over it in column 2
    // on level 1 with railings in columns 1 and 3, zones at the bridge ends.
    #[rustfmt::skip]
    static GROUND: [u8; 25] = [
        0, 0, 0, 0, 0,
        0, 0, 0, 0, 0,
        1, 1, 1, 1, 1,
        0, 0, 0, 0, 0,
        0, 0, 0, 0, 0,
    ];
    #[rustfmt::skip]
    static BRIDGE: [u8; 25] = [
        0, 0, 0, 0, 0,
        0, 1, 0, 1, 0,
        0, 1, 0, 1, 0,
        0, 1, 0, 1, 0,
        0, 0, 0, 0, 0,
    ];

    const fn zone(row: i32, level: u8) -> Zone {
        let area = Rectangle::new(Point::new(32, row * 16), Size::new(16, 16));
        Zone { area, level }
    }

    static BRIDGE_MAP: MapData = MapData {
        width: 5,
        height: 5,
        levels: &[
            Level {
                layers: &[],
                collision: &GROUND,
            },
            Level {
                layers: &[],
                collision: &BRIDGE,
            },
        ],
        above: &[],
        zones: &[zone(0, 0), zone(1, 1), zone(3, 1), zone(4, 0)],
        spawn: Point::new(40, 14),
    };

    fn walk(player: &mut Player, map: &Map, delta: Point, ticks: u32) {
        for _ in 0..ticks {
            player.move_by(map, delta * SPEED);
        }
    }

    #[test]
    fn bridge_can_be_crossed_on_top() {
        let map = Map::new(&BRIDGE_MAP);
        let mut player = Player::new(&map, Point::new(40, 14));
        assert_eq!(player.level, 0);
        walk(&mut player, &map, Point::new(0, 1), 64);
        assert_eq!(player.feet().y / 16, 4, "didn't cross the bridge");
        assert_eq!(player.level, 0);
    }

    #[test]
    fn wall_blocks_next_to_the_bridge() {
        let map = Map::new(&BRIDGE_MAP);
        let mut player = Player::new(&map, Point::new(8, 14));
        walk(&mut player, &map, Point::new(0, 1), 64);
        assert!(player.feet().y < 32, "walked through the wall");
    }

    #[test]
    fn railings_block_on_the_bridge() {
        let map = Map::new(&BRIDGE_MAP);
        let mut player = Player::new(&map, Point::new(40, 14));
        walk(&mut player, &map, Point::new(0, 1), 24);
        assert_eq!(player.level, 1);
        walk(&mut player, &map, Point::new(-1, 0), 32);
        assert_eq!(player.feet().x / 16, 2, "fell off the bridge");
    }
}
