//! Sprite sheets and maps converted by `build.rs`.

use defs::TRANSPARENT;
use embedded_graphics::{
    pixelcolor::{Rgb565, raw::RawU16},
    prelude::*,
    primitives::Rectangle,
};

#[cfg(test)]
#[allow(unused_imports)] // used by the generated code
use crate::scripted::{Does, Start, Step, Target, TestDef};
use crate::{
    actor::{Dir, HITBOX, Sprite},
    anim::{Beat, Fx},
    audio::Sound,
    battle::{Affinity, MonsterDef, Status},
    birds::BirdDef,
    cards::CardDef,
    flute::{OnMap, SongDef, SongEffect},
    items::{
        Bad, Bait, Boost, CharacterDef, Curse, Gain, ItemDef, Only, Poses, Recipe, Spell, Stat,
    },
    journal::ErrandDef,
    npc::{NpcDef, Op, Plot},
    skills::SkillDef,
};

/// Image in RGB565, little endian; equal, they look the same.
#[derive(PartialEq, Eq)]
pub struct Sheet {
    width: u32,
    data: &'static [u8],
}

impl Sheet {
    pub const fn new(width: u32, data: &'static [u8]) -> Self {
        Self { width, data }
    }

    pub fn size(&self) -> Size {
        Size::new(
            self.width,
            (self.data.len() / (self.width as usize * 2)) as u32,
        )
    }

    /// Number of rows of 16×16 tiles.
    pub fn rows(&self) -> usize {
        self.size().height as usize / 16
    }

    /// Draws the whole image with its top-left corner at `dest`.
    pub fn draw_all<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        dest: Point,
    ) -> Result<(), D::Error> {
        self.draw(d, Rectangle::new(Point::zero(), self.size()), dest)
    }

    /// Draws the `src` part of the sheet with its top-left corner at `dest`.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        src: Rectangle,
        dest: Point,
    ) -> Result<(), D::Error> {
        self.draw_flipped(d, src, dest, false)
    }

    /// Like [`Sheet::draw`], mirrored left to right if `flip`.
    pub fn draw_flipped<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        src: Rectangle,
        dest: Point,
        flip: bool,
    ) -> Result<(), D::Error> {
        let pixels = src.points().filter_map(|p| {
            let mut offset = p - src.top_left;
            if flip {
                offset.x = src.size.width as i32 - 1 - offset.x;
            }
            Some(Pixel(dest + offset, self.pixel(p)?))
        });
        d.draw_iter(pixels)
    }

    /// Draws the whole image shrunk to fit in `max` if it's bigger, keeping
    /// its proportions, with its top-left corner at `dest`.
    pub fn draw_fit<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        dest: Point,
        max: Size,
    ) -> Result<(), D::Error> {
        let (size, shrunk) = (self.size(), self.fit_size(max));
        let pixels = Rectangle::new(Point::zero(), shrunk)
            .points()
            .filter_map(|p| {
                // The nearest pixel; pixel art stays crisp.
                let x = p.x as u32 * size.width / shrunk.width;
                let y = p.y as u32 * size.height / shrunk.height;
                let color = self.pixel(Point::new(x as i32, y as i32))?;
                Some(Pixel(dest + p, color))
            });
        d.draw_iter(pixels)
    }

    /// The size of the image shrunk to fit in `max`, keeping its
    /// proportions; its own size if it fits.
    pub fn fit_size(&self, max: Size) -> Size {
        fit(self.size(), max)
    }

    /// What's drawn at `p`, if anything.
    pub fn pixel(&self, p: Point) -> Option<Rgb565> {
        let i = (p.y as usize * self.width as usize + p.x as usize) * 2;
        let raw = u16::from_le_bytes([self.data[i], self.data[i + 1]]);
        (raw != TRANSPARENT).then(|| RawU16::new(raw).into())
    }

    /// Whether anything's drawn at `p`.
    fn drawn(&self, p: Point) -> bool {
        self.pixel(p).is_some()
    }

    /// The outline of what's drawn, cropped to it and shrunk to fit in
    /// `max` (16 by 16 at most) like [`Sheet::draw_fit`], mirrored left to
    /// right if `flip`: its size, and a row of pixels each, the leftmost
    /// the highest bit. A shadow, say.
    pub fn shape(&self, max: Size, flip: bool) -> (Size, heapless::Vec<u16, 16>) {
        let all = Rectangle::new(Point::zero(), self.size());
        let mut drawn = all.points().filter(|&p| self.drawn(p));
        let Some(first) = drawn.next() else {
            return (Size::zero(), heapless::Vec::new());
        };
        let (lo, hi) = drawn.fold((first, first), |(lo, hi), p| {
            (lo.component_min(p), hi.component_max(p))
        });
        let size = Size::new((hi.x - lo.x + 1) as u32, (hi.y - lo.y + 1) as u32);
        let shrunk = fit(size, max.component_min(Size::new(16, 16)));
        let rows = (0..shrunk.height).map(|y| {
            (0..shrunk.width)
                .filter(|&x| {
                    // The nearest pixel, as drawn shrunk.
                    let from = Point::new(
                        (x * size.width / shrunk.width) as i32,
                        (y * size.height / shrunk.height) as i32,
                    );
                    self.drawn(lo + from)
                })
                .fold(0, |row, x| {
                    row | 0x8000 >> if flip { shrunk.width - 1 - x } else { x }
                })
        });
        (shrunk, rows.collect())
    }

    /// The first row of `src` with anything drawn in it, counted from its
    /// top; 0 if it's empty.
    pub fn top(&self, src: Rectangle) -> i32 {
        let drawn = |y: i32| {
            (src.top_left.x..src.top_left.x + src.size.width as i32)
                .any(|x| self.drawn(Point::new(x, y)))
        };
        let rows = src.top_left.y..src.top_left.y + src.size.height as i32;
        rows.clone()
            .find(|&y| drawn(y))
            .map_or(0, |y| y - rows.start)
    }

    /// Draws a 16×16 tile given in tile coordinates of the sheet.
    pub fn draw_tile<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        (tx, ty): (i32, i32),
        dest: Point,
    ) -> Result<(), D::Error> {
        let src = Rectangle::new(Point::new(tx, ty) * 16, Size::new(16, 16));
        self.draw(d, src, dest)
    }
}

/// `size` shrunk to fit in `max`, keeping its proportions; as it is if it
/// fits.
fn fit(size: Size, max: Size) -> Size {
    // The side that needs shrinking the most decides.
    let (from, to) = if size.width * max.height > max.width * size.height {
        (size.width, size.width.min(max.width))
    } else {
        (size.height, size.height.min(max.height))
    };
    Size::new(size.width * to / from, size.height * to / from)
}

/// A place on a map that says what to use there, in the corner beside Y.
pub struct Hint {
    pub area: Rectangle,
    pub what: Use,
    /// Its name, in capitals.
    pub name: &'static str,
}

/// What a [`Hint`] says to use: an item of `ITEMS`, or a spell of `SKILLS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
// Not every game's maps have both.
#[allow(dead_code)]
pub enum Use {
    Item(usize),
    Spell(usize),
}

/// A Tiled map. Tiles index [`TILES`], 0 is empty.
pub struct MapData {
    pub width: u32,
    pub height: u32,
    /// Height levels, ground first. The player is on one of them: levels up
    /// to the player's are drawn below it, higher ones above it.
    pub levels: &'static [Level],
    /// Layers always drawn above the player (names starting with "above").
    pub above: &'static [&'static [u16]],
    /// Areas that put the player on another level, e.g. ends of a bridge.
    pub zones: &'static [Zone],
    /// Water to fish in.
    pub fishing: &'static [Water],
    /// What lies in it, caught once.
    pub lying: &'static [Lying],
    /// Where water flows, a river say, and which way: Ice doesn't freeze
    /// it, glints and now and then a leaf drift along it.
    pub flowing: &'static [(Rectangle, Dir)],
    /// Plates, and the flag each sets while a block pushed is on it.
    pub plates: &'static [(Rectangle, u16)],
    /// Places where Y's hint says what to use there.
    pub hints: &'static [Hint],
    /// Ice painted on the ground, slid on like water Ice froze.
    pub ice: &'static [Rectangle],
    /// Gaps the party jumps over, see [`crate::Game`]'s leaping.
    pub gaps: &'static [Rectangle],
    /// Mirrors, from the glass down to the floor under it.
    pub mirrors: &'static [Rectangle],
    /// Doors and exits to other maps.
    pub warps: &'static [Warp],
    pub npcs: &'static [NpcDef],
    /// Where birds peck the ground.
    pub birds: &'static [BirdDef],
    /// How many leaves drift down through the view, from the map property
    /// `leaves`.
    pub leaves: u8,
    /// How many clouds' shadows drift over it, from `clouds`.
    pub clouds: u8,
    /// Whether it rains there on rainy days, from `rain`.
    pub rain: bool,
    /// Whether it snows there, hard on those, from `snow`.
    pub snow: bool,
    /// Whether it's seen from further away, drawn a scale smaller, from
    /// `far`; an overworld is.
    pub far: bool,
    /// Whether it's an overworld, from `overworld`: its warps are places,
    /// entered with A.
    pub overworld: bool,
    /// Who walks there, alone, in the party's place, from `as`: a memory's
    /// or a scene's; no menu, no spells, no battles.
    pub played_as: Option<Sprite>,
    /// Whether its colours are faded, as in a memory, from `faded`.
    pub faded: bool,
    /// Whether its name comes up as the party arrives, from `announced`:
    /// a town's, not its houses'.
    pub announced: bool,
    /// Whether it's dark, from `dark`: black but around lights, its
    /// `torches` (where their flames are) and the party.
    pub dark: bool,
    pub torches: &'static [Point],
    /// Index into [`TRACKS`]; `None` keeps the music that's playing.
    pub music: Option<u8>,
    /// Where a smoke bomb takes the party out of it, for dungeons.
    pub exit: Option<Warp>,
    /// File name, without `.tmx`: what saves call it.
    pub id: &'static str,
    /// What it's called in the game, from the map property `name`.
    pub name: &'static str,
}

pub struct Level {
    /// Tile layers, bottom first.
    pub layers: &'static [&'static [u16]],
    /// 1 for tiles that block the player while on this level.
    pub collision: &'static [u8],
    /// Which layers are the ground, a bit each: shadows fall on them.
    pub ground: u16,
    /// The shade on them of what stands there, for each tile: its shape in
    /// [`SHADES`], 0 for none. Empty if there's none at all.
    pub shade: &'static [u16],
}

/// While the player's feet are in `area`, the player is on `level`.
pub struct Zone {
    pub area: Rectangle,
    pub level: u8,
}

/// Water to fish in, and what's caught there: items or cards and how often,
/// out of their sum.
pub struct Water {
    pub area: Rectangle,
    pub catches: &'static [(Gain, u8)],
}

/// Something lying in the water at `at`, caught once: what it is, the flag
/// set once it's caught, and what's said then.
#[derive(Debug, PartialEq, Eq)]
pub struct Lying {
    pub at: Point,
    pub catch: Gain,
    pub flag: u16,
    pub say: Option<&'static str>,
}

/// When the player's feet enter `area`, the game moves them to `to` (feet,
/// in pixels) in `MAPS[map]`; on an overworld it's a place, entered with A,
/// see [`crate::Game::place_near`].
#[derive(Clone, Copy)]
pub struct Warp {
    pub area: Rectangle,
    pub map: u8,
    pub to: Point,
    pub facing: Option<Dir>,
    /// There only while Scan★ reveals it; on an overworld there, but
    /// nothing says so till it's been to.
    pub secret: bool,
    /// The flag of a secret place on an overworld: it's been to.
    pub visited: Option<u16>,
}

/// Animated tile from Tiled: frames as (tile, duration in ms).
pub struct Animation {
    pub tile: u16,
    pub frames: &'static [(u16, u32)],
}

/// Atlas tile `n` with its water frozen, if it has any water.
pub fn frozen(n: u16) -> Option<u16> {
    let at = FROZEN.binary_search_by_key(&n, |&(tile, _)| tile).ok()?;
    Some(FROZEN[at].1)
}

/// The atlas tile that atlas tile `n` shows at `time_ms`: itself, or a frame
/// of its animation.
fn frame(n: u16, time_ms: u32) -> u16 {
    let Some(animation) = ANIMATIONS.iter().find(|a| a.tile == n) else {
        return n;
    };
    let total: u32 = animation.frames.iter().map(|&(_, ms)| ms).sum();
    let mut t = time_ms % total.max(1);
    for &(tile, ms) in animation.frames {
        if t < ms {
            return tile;
        }
        t -= ms;
    }
    n
}

/// What atlas tile `n` shows `at` a pixel of it at `time_ms`, if anything.
pub fn tile_pixel(n: u16, at: Point, time_ms: u32) -> Option<Rgb565> {
    let row = i32::from(frame(n, time_ms)) - 1;
    (n != 0).then(|| TILES.pixel(at + Point::new(0, row * 16)))?
}

/// Draws atlas tile `n` (0 draws nothing), picking the animation frame for `time_ms`.
pub fn draw_tile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    n: u16,
    dest: Point,
    time_ms: u32,
) -> Result<(), D::Error> {
    if n == 0 {
        return Ok(());
    }
    TILES.draw_tile(d, (0, i32::from(frame(n, time_ms)) - 1), dest)
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shrinks_to_fit_keeping_proportions() {
        static DATA: [u8; 16 * 12 * 2] = [0; 16 * 12 * 2];
        let sheet = Sheet::new(16, &DATA);
        assert_eq!(sheet.fit_size(Size::new(12, 12)), Size::new(12, 9));
        assert_eq!(sheet.fit_size(Size::new(16, 6)), Size::new(8, 6));
        assert_eq!(sheet.fit_size(Size::new(20, 20)), Size::new(16, 12));
    }
}
