//! Characters walking around the map: the player and NPCs.

pub use defs::Dir;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    assets::{CHEST, HOLE, HOLE_FRONT, Sheet},
    map::Map,
};

/// Positions are stored in 1/16 px.
pub const SUBPX: i32 = 16;
/// Collision box relative to the sprite's top-left corner: the feet.
pub const HITBOX: Rectangle = Rectangle::new(Point::new(3, 9), Size::new(10, 7));
/// Props (tile sprites) block their whole tile, so nobody slips past them.
const PROP_HITBOX: Rectangle = Rectangle::new(Point::zero(), Size::new(16, 16));
/// A dot's in its middle: little more than what's seen of it.
const DOT_HITBOX: Rectangle = Rectangle::new(Point::new(5, 11), Size::new(6, 5));

#[derive(Clone, Copy)]
pub enum Sprite {
    /// Character sprite sheet: four columns, one for each direction, rows
    /// walking frames, all square. Wider than the usual 16 pixels, like a
    /// ship, it's drawn as [`Sprite::Big`] is.
    Character(&'static Sheet),
    /// A character standing in a pose, see [`crate::items::Poses`]: one
    /// frame, or one for each direction.
    Posed(&'static Sheet, bool),
    /// Animal sprite sheet: two 16×16 frames side by side, seen from the
    /// side facing right, mirrored when it walks left; and the row its feet
    /// are on.
    Animal(&'static Sheet, u8),
    Chest {
        open: bool,
    },
    /// Nothing drawn: signs and other things drawn by the map. In the way
    /// and there to talk to over this size, the feet at the middle of its
    /// bottom.
    Hidden(Size),
    /// A map tile (index into the atlas), for props like rubble.
    Tile(u16),
    /// Tiles stacked upwards from the bottom one, like a tall plant.
    Tall(&'static [u16]),
    /// A map tile lying flat on the ground, walked over, like ice on a
    /// puddle: drawn with the ground, under everyone and their shadows.
    Flat(u16),
    /// Dug soil in a garden plot, and what grows there, its lower third in
    /// the ground.
    Soil(Option<&'static Sheet>),
    /// An item lying about, like an egg: its icon, small, at the bottom of
    /// its square, in the middle.
    Icon(&'static Sheet),
    /// A small blue dot on the ground, glinting now and then: something to
    /// find.
    Dot,
    /// A boss: square frames side by side, as tall as the sheet, played in
    /// a loop; drawn centred on and standing at the bottom of the usual
    /// 16×16 square.
    Big(&'static Sheet),
}

impl Sprite {
    /// Width and height of what's drawn.
    pub fn size(self) -> u32 {
        match self {
            Sprite::Big(sheet) => sheet.size().height,
            Sprite::Character(sheet) => sheet.size().width / 4,
            _ => 16,
        }
    }

    /// Whether it's a thing, not someone: a battle leaves it as it is, when
    /// whoever only looks on is grey.
    pub fn prop(self) -> bool {
        matches!(
            self,
            Sprite::Tile(_)
                | Sprite::Tall(_)
                | Sprite::Soil(_)
                | Sprite::Icon(_)
                | Sprite::Dot
                | Sprite::Hidden(_)
                | Sprite::Flat(_)
                | Sprite::Chest { .. }
        )
    }

    /// What it covers, from the usual 16×16 square: a boss has room around
    /// it in its frames, for its blades say. That's worked out by its
    /// pixels, not for every frame.
    pub fn body(self) -> Rectangle {
        let side = self.size() as i32;
        let square = Rectangle::new(Point::zero(), Size::new_equal(side as u32));
        let body = match self {
            Sprite::Big(sheet) => sheet.outline(square).unwrap_or(square),
            _ => square,
        };
        body.translate(Point::new(8 - side / 2, 16 - side))
    }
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
            pos: Self::pos_for(feet),
            level,
            dir,
            walk: 0,
            sprite,
        };
        actor.level = map.zone_level(actor.feet()).unwrap_or(level);
        actor
    }

    /// Where an actor stands, in sub-pixels, with its feet at `feet`.
    pub fn pos_for(feet: Point) -> Point {
        (feet - Point::new(8, 14)) * SUBPX
    }

    /// How long it's been walking, in ms: a tile's animation goes by it.
    fn walked_ms(&self) -> u32 {
        (u64::from(self.walk) * 1000 / u64::from(crate::TICKS_PER_SECOND)) as u32
    }

    pub fn px(&self) -> Point {
        Point::new(self.pos.x.div_euclid(SUBPX), self.pos.y.div_euclid(SUBPX))
    }

    pub fn hitbox(&self) -> Rectangle {
        self.hitbox_at(self.pos)
    }

    /// The hitbox for the sprite's top-left corner at `pos` in sub-pixels.
    pub fn hitbox_at(&self, pos: Point) -> Rectangle {
        let shape = match self.sprite {
            Sprite::Tile(_)
            | Sprite::Tall(_)
            | Sprite::Flat(_)
            | Sprite::Soil(_)
            | Sprite::Icon(_) => PROP_HITBOX,
            Sprite::Hidden(size) => Rectangle::new(
                Point::new(8 - size.width as i32 / 2, 16 - size.height as i32),
                size,
            ),
            Sprite::Dot => DOT_HITBOX,
            // The lower third of a boss, or a ship, two thirds of its width.
            Sprite::Big(_) | Sprite::Character(_) if self.sprite.size() > 16 => {
                let size = self.sprite.size() as i32;
                let (w, h) = (size * 2 / 3, size / 3);
                Rectangle::new(Point::new(8 - w / 2, 16 - h), Size::new(w as u32, h as u32))
            }
            _ => HITBOX,
        };
        shape.translate(Point::new(pos.x.div_euclid(SUBPX), pos.y.div_euclid(SUBPX)))
    }

    /// The top of what's drawn of it, or of where it's talked to if
    /// nothing is, in pixels.
    pub fn top(&self) -> i32 {
        match self.sprite {
            Sprite::Tall(tiles) => self.px().y - 16 * (tiles.len() as i32 - 1),
            Sprite::Hidden(_) => self.hitbox().top_left.y,
            _ => self.px().y,
        }
    }

    /// What's drawn of it, or where it's talked to if nothing is, in
    /// pixels, for a cursor by it.
    pub fn body(&self) -> Rectangle {
        let (at, top) = (self.px(), self.top());
        match self.sprite {
            Sprite::Hidden(_) => self.hitbox(),
            _ => Rectangle::new(
                Point::new(at.x, top),
                Size::new(16, (at.y + 16 - top) as u32),
            ),
        }
    }

    /// Where the sprite is drawn with its usual 16×16 square at `px`.
    pub fn bounds_at(&self, px: Point) -> Rectangle {
        let size = self.sprite.size() as i32;
        Rectangle::new(
            px + Point::new(8 - size / 2, 16 - size),
            Size::new(size as u32, size as u32),
        )
    }

    /// Centre of the hitbox, in pixels.
    pub fn feet(&self) -> Point {
        self.hitbox().center()
    }

    /// Looks where `delta` goes, and takes a step, or stands.
    pub fn turn(&mut self, delta: Point) {
        self.dir = match (delta.x.signum(), delta.y.signum()) {
            (-1, _) => Dir::Left,
            (1, _) => Dir::Right,
            (_, -1) => Dir::Up,
            (_, 1) => Dir::Down,
            _ => self.dir,
        };
        self.walk = match delta == Point::zero() {
            true => 0,
            false => self.walk + 1,
        };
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
                let side = self.sprite.size();
                let frames = (sheet.size().height / side).clamp(1, 4);
                let frame = if self.walk == 0 {
                    0
                } else {
                    self.walk / 8 % frames
                };
                let src = Point::new(column, frame as i32) * side as i32;
                let src = Rectangle::new(src, Size::new_equal(side));
                sheet.draw(d, src, self.bounds_at(self.px()).top_left)
            }
            Sprite::Posed(sheet, directional) => {
                let column = match (directional, self.dir) {
                    (false, _) | (true, Dir::Down) => 0,
                    (true, Dir::Up) => 1,
                    (true, Dir::Left) => 2,
                    (true, Dir::Right) => 3,
                };
                sheet.draw_tile(d, (column, 0), self.px())
            }
            Sprite::Big(sheet) => {
                let size = sheet.size().height;
                let frames = (sheet.size().width / size).max(1);
                let frame = self.walk / 8 % frames;
                let src =
                    Rectangle::new(Point::new((frame * size) as i32, 0), Size::new(size, size));
                sheet.draw(d, src, self.bounds_at(self.px()).top_left)
            }
            Sprite::Animal(sheet, _) => {
                let frame = if self.walk == 0 { 0 } else { self.walk / 8 % 2 };
                let flip = self.dir == Dir::Left;
                let src = Rectangle::new(Point::new(16 * frame as i32, 0), Size::new(16, 16));
                sheet.draw_flipped(d, src, self.px(), flip)
            }
            Sprite::Chest { open } => {
                // Two 16×14 frames, closed and open.
                let src = Rectangle::new(Point::new(16 * open as i32, 0), Size::new(16, 14));
                CHEST.draw(d, src, self.px() + Point::new(0, 2))
            }
            Sprite::Hidden(_) => Ok(()),
            Sprite::Tile(n) | Sprite::Flat(n) => {
                crate::assets::draw_tile(d, n, self.px(), self.walked_ms())
            }
            Sprite::Tall(tiles) => {
                for (up, &n) in tiles.iter().enumerate() {
                    let at = self.px() - Point::new(0, 16 * up as i32);
                    crate::assets::draw_tile(d, n, at, self.walked_ms())?;
                }
                Ok(())
            }
            Sprite::Dot => {
                let at = self.px() + DOT_HITBOX.center();
                crate::ui::dot(d, at, crate::unseen::glint(self.walk))
            }
            // Smaller than in the bag, as things lying about are.
            Sprite::Icon(sheet) => {
                let size = sheet.fit_size(Size::new(10, 10));
                let at = self.px() + Point::new(8 - size.width as i32 / 2, 15 - size.height as i32);
                sheet.draw_fit(d, at, size)
            }
            Sprite::Soil(growing) => {
                // The hole, then what grows in it, cut off where its front
                // edge goes over it, a pixel above the ground line.
                const GROUND: i32 = 13;
                let whole = |sheet: &Sheet| Rectangle::new(Point::zero(), sheet.size());
                let centred = |width: u32, y: i32| self.px() + Point::new(8 - width as i32 / 2, y);
                HOLE.draw(d, whole(&HOLE), centred(HOLE.size().width, 9))?;
                let Some(sheet) = growing else {
                    return Ok(());
                };
                let size = sheet.size();
                let shown = Size::new(size.width, size.height - size.height / 3);
                let at = centred(size.width, GROUND - shown.height as i32);
                sheet.draw(d, Rectangle::new(Point::zero(), shown), at)?;
                let front = HOLE_FRONT.size().width;
                HOLE_FRONT.draw(d, whole(&HOLE_FRONT), centred(front, GROUND - 1))
            }
        }
    }
}

pub fn overlaps(a: &Rectangle, b: &Rectangle) -> bool {
    !a.intersection(b).is_zero_sized()
}
