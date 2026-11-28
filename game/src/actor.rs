//! Characters walking around the map: the player and NPCs.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    assets::{CHEST, Sheet},
    map::Map,
};

/// Positions are stored in 1/16 px.
pub const SUBPX: i32 = 16;
/// Collision box relative to the sprite's top-left corner: the feet.
pub const HITBOX: Rectangle = Rectangle::new(Point::new(3, 9), Size::new(10, 7));
/// Props (tile sprites) block their whole tile, so nobody slips past them.
const PROP_HITBOX: Rectangle = Rectangle::new(Point::zero(), Size::new(16, 16));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

impl Dir {
    pub fn delta(self) -> Point {
        match self {
            Dir::Up => Point::new(0, -1),
            Dir::Down => Point::new(0, 1),
            Dir::Left => Point::new(-1, 0),
            Dir::Right => Point::new(1, 0),
        }
    }

    /// Direction from `from` to `to` along the longer axis.
    pub fn towards(from: Point, to: Point) -> Dir {
        let d = to - from;
        match (d.x.abs() > d.y.abs(), d.x < 0, d.y < 0) {
            (true, true, _) => Dir::Left,
            (true, false, _) => Dir::Right,
            (false, _, true) => Dir::Up,
            (false, _, false) => Dir::Down,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Sprite {
    /// Character sprite sheet: columns are directions, rows walking frames.
    Character(&'static Sheet),
    /// Animal sprite sheet: two 16×16 frames side by side, seen from the
    /// side, mirrored to face where it walks.
    Animal {
        sheet: &'static Sheet,
        faces_left: bool,
    },
    Chest {
        open: bool,
    },
    /// Nothing drawn: signs and other things drawn by the map.
    Hidden,
    /// A map tile (index into the atlas), for props like rubble.
    Tile(u16),
}

#[derive(Clone, Copy)]
pub struct Actor {
    /// Sprite top-left corner in sub-pixels.
    pub pos: Point,
    /// Height level, see [`crate::assets::MapData::levels`].
    pub level: u8,
    pub dir: Dir,
    /// Ticks spent walking, drives the animation.
    pub walk: u32,
    pub sprite: Sprite,
}

impl Actor {
    /// An actor with its feet at `feet` (in pixels), on the level of the zone
    /// it stands in or `level`.
    pub fn new(sprite: Sprite, map: &Map, feet: Point, level: u8, dir: Dir) -> Self {
        let mut actor = Actor {
            pos: (feet - Point::new(8, 14)) * SUBPX,
            level,
            dir,
            walk: 0,
            sprite,
        };
        actor.level = map.zone_level(actor.feet()).unwrap_or(level);
        actor
    }

    pub fn px(&self) -> Point {
        Point::new(self.pos.x.div_euclid(SUBPX), self.pos.y.div_euclid(SUBPX))
    }

    pub fn hitbox(&self) -> Rectangle {
        self.hitbox_at(self.pos)
    }

    fn hitbox_at(&self, pos: Point) -> Rectangle {
        let shape = match self.sprite {
            Sprite::Tile(_) => PROP_HITBOX,
            _ => HITBOX,
        };
        shape.translate(Point::new(pos.x.div_euclid(SUBPX), pos.y.div_euclid(SUBPX)))
    }

    /// Centre of the hitbox, in pixels.
    pub fn feet(&self) -> Point {
        self.hitbox().center()
    }

    /// Moves by up to `delta` sub-pixels, one at a time, stopping where
    /// `blocked` says the hitbox can't go. Then switches level if the feet
    /// are in a zone and the hitbox fits on that level. Returns how many
    /// sub-pixels it moved.
    pub fn move_by(
        &mut self,
        map: &Map,
        delta: Point,
        blocked: impl Fn(&Rectangle) -> bool,
    ) -> i32 {
        let mut moved = 0;
        for step in [
            Point::new(delta.x.signum(), 0),
            Point::new(0, delta.y.signum()),
        ] {
            let count = (delta.x * step.x + delta.y * step.y).abs();
            for _ in 0..count {
                if blocked(&self.hitbox_at(self.pos + step)) {
                    break;
                }
                self.pos += step;
                moved += 1;
            }
        }
        // Only switch where the hitbox fits on the new level, otherwise the
        // actor would be stuck inside its walls, e.g. a bridge railing when
        // stepping onto the bridge from the side. It switches a step later.
        if let Some(level) = map.zone_level(self.feet())
            && !map.is_blocked(&self.hitbox(), level)
        {
            self.level = level;
        }
        moved
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        match self.sprite {
            Sprite::Character(sheet) => {
                let column = match self.dir {
                    Dir::Down => 0,
                    Dir::Up => 1,
                    Dir::Left => 2,
                    Dir::Right => 3,
                };
                let frames = sheet.rows().clamp(1, 4) as u32;
                let frame = if self.walk == 0 {
                    0
                } else {
                    self.walk / 8 % frames
                };
                sheet.draw_tile(d, (column, frame as i32), self.px())
            }
            Sprite::Animal { sheet, faces_left } => {
                let frame = if self.walk == 0 { 0 } else { self.walk / 8 % 2 };
                let flip = match self.dir {
                    Dir::Left => !faces_left,
                    Dir::Right => faces_left,
                    Dir::Up | Dir::Down => false,
                };
                let src = Rectangle::new(Point::new(16 * frame as i32, 0), Size::new(16, 16));
                sheet.draw_flipped(d, src, self.px(), flip)
            }
            Sprite::Chest { open } => {
                // Two 16×14 frames, closed and open.
                let src = Rectangle::new(Point::new(16 * open as i32, 0), Size::new(16, 14));
                CHEST.draw(d, src, self.px() + Point::new(0, 2))
            }
            Sprite::Hidden => Ok(()),
            Sprite::Tile(n) => crate::assets::draw_tile(d, n, self.px(), 0),
        }
    }
}

pub fn overlaps(a: &Rectangle, b: &Rectangle) -> bool {
    !a.intersection(b).is_zero_sized()
}
