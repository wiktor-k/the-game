//! Sprite sheets and maps converted by `build.rs`.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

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
    fishing::log::WaterDef,
    flute::{OnMap, SongDef, SongEffect},
    grown::Look,
    habits::HabitDef,
    items::{
        Bad, Bait, Boost, CharacterDef, Curse, Dish, Gain, ItemDef, LimitDef, Only, Poses, Recipe,
        Spell, Stat,
    },
    journal::ErrandDef,
    npc::{NpcDef, Op, Own, Plot},
    skills::{Name, SkillDef},
};

/// A picture baked in.
pub type Sheet = ui::Sheet<'static>;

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

/// A place on a map as dark as it says, in a hundred, whatever the rest is,
/// changing softly at its edges: from a rectangle named `dark`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Patch {
    pub area: Rectangle,
    pub dark: u8,
}

/// A Tiled map. Tiles index [`TILES`], 0 is empty.
pub struct MapData {
    pub width: u32,
    pub height: u32,
    /// Height levels, ground first. The player is on one of them: levels up
    /// to the player's are drawn below it, higher ones above it.
    pub levels: &'static [Level],
    /// The layers that come and go by a flag, `when` or `unless` on them.
    pub gates: &'static [Gate],
    /// Layers always drawn above the player (names starting with "above").
    pub above: &'static [&'static [u16]],
    /// Which of them one sees through, like falling water, a bit each, from
    /// the layer's `clear`: whoever's behind shows as a shadow.
    pub clear: u16,
    /// Areas that put the player on another level, e.g. ends of a bridge.
    pub zones: &'static [Zone],
    /// Water to fish in.
    pub fishing: &'static [Water],
    /// What lies in it, caught once.
    pub lying: &'static [Lying],
    /// What grows or lies about, for Forage, and how often, out of their
    /// sum: items only.
    pub forage: &'static [(Gain, u8)],
    /// Where water flows, a river say, and which way: Ice doesn't freeze
    /// it, glints and now and then a leaf drift along it.
    pub flowing: &'static [(Rectangle, Dir)],
    /// Where the wind blows, and which way, see `wind.rs`.
    pub winds: &'static [(Rectangle, Dir)],
    /// Where in a battle a monster's point of this kind stands, an index into
    /// `MONSTERS`: a point object named as it is.
    pub stands: &'static [(u16, Point)],
    /// What's heard near a place, on and on.
    pub ambients: &'static [Ambient],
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
    /// How dark it is, in a hundred, from `dark`: all of it is black but
    /// around lights, its `torches` (where their flames are) and the party.
    pub dark: u8,
    /// Where it's darker or lighter than that.
    pub patches: &'static [Patch],
    /// The flag that ends that, once it's set, from `lit`.
    pub lit: Option<u16>,
    pub torches: &'static [Point],
    /// Whether it's a cave grown anew each time it's entered, from `grown`,
    /// see [`crate::grown`]: it's painted for its size, and for what's in
    /// it.
    pub grown: bool,
    /// Index into [`TRACKS`]; `None` keeps the music that's playing.
    pub music: Option<u8>,
    /// How loud music is there, of 255, from `music-volume`.
    pub music_volume: u8,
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

/// A layer there only while a flag is set, or only while it isn't.
pub struct Gate {
    /// On this level, or above everyone.
    pub level: Option<u8>,
    /// Which of its layers.
    pub layer: u8,
    pub flag: u16,
    pub set: bool,
}

/// While the player's feet are in `area`, the player is on `level`.
pub struct Zone {
    pub area: Rectangle,
    pub level: u8,
}

/// A sound heard on and on: loudest in `area`, and quieter the further from
/// it, to nothing `reach` pixels away.
pub struct Ambient {
    pub area: Rectangle,
    /// Index into [`AMBIENTS`].
    pub sound: u8,
    pub reach: i32,
}

/// Water to fish in, and what's caught there: items or cards and how often,
/// out of their sum; and what it's called, an index into [`WATERS`].
pub struct Water {
    pub area: Rectangle,
    pub water: u8,
    pub catches: &'static [(Gain, u8)],
    /// The flags it's there by: each set, or not.
    pub gates: &'static [(u16, bool)],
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

/// A place the party can go back to once its flag's set, see
/// [`crate::npc::Op::Waypoint`].
pub struct Waypoint {
    pub flag: u16,
    pub warp: Warp,
}

/// Animated tile from Tiled: frames as (tile, duration in ms).
pub struct Animation {
    pub tile: u16,
    pub frames: &'static [(u16, u32)],
}

/// Atlas tile `n` with its water or poison frozen, if it has any.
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
