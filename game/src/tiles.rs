//! The tiles scrolls are written in, a colour and a sign each, and where
//! they're shown: the Tile Bag (the `tile-bag` item), opened from the bag, and
//! the boards of a weapon's slots, from the Equip tab, for who has it. A tile's
//! an item too, see `script::tiles`.

mod bag;
mod boards;
mod list;

pub use bag::Bag;
pub use boards::Boards;

use core::fmt::Write;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

use defs::{ACROSS, Board, MOST_ROWS, Places, Row, SIGNS as LETTERS, SUITS, Tile};

use crate::{
    Buttons,
    assets::{CHARACTERS, FIRST_TILE, ITEMS, SIGNS, SKILLS, Sfx},
    habits::Worn,
    items::{self, Slot, Stats},
    menu::{EFFECT, divider, owned},
    scaled::{Dim, Gray, Scaled},
    skills::{self, InSlot, Kind, Name, Price, Shown},
    ui::{self, CHAR, GREY, HINT_FONT, Pad, WHITE},
};

/// How wide and high a tile is.
const SIDE: i32 = 14;
/// Around a board or a scroll's paper, and around that again.
const EDGE: i32 = 2;
const INK: Rgb565 = Rgb565::new(2, 5, 3);
/// A board's edge, what it's covered in, and where its places are; and a
/// scroll's paper.
const CLOTH: [Rgb565; 3] = [
    Rgb565::new(15, 26, 7),
    Rgb565::new(22, 42, 13),
    Rgb565::new(19, 36, 10),
];
const PAPER: [Rgb565; 3] = [
    Rgb565::new(17, 18, 5),
    Rgb565::new(30, 49, 17),
    Rgb565::new(27, 41, 13),
];
/// Places tiles of a colour are at home on, and those colours themselves, in
/// the order of [`SUITS`].
const HOMES: [Rgb565; SUITS.len()] = [
    Rgb565::new(26, 34, 13),
    Rgb565::new(15, 38, 22),
    Rgb565::new(18, 46, 13),
    Rgb565::new(29, 48, 8),
];
const COLORS: [Rgb565; SUITS.len()] = [
    Rgb565::new(27, 16, 5),
    Rgb565::new(5, 29, 26),
    Rgb565::new(5, 36, 10),
    Rgb565::new(27, 37, 1),
];

/// `tile` as an item.
pub fn item_of(tile: Tile) -> usize {
    FIRST_TILE + usize::from(tile.0)
}

/// The tiles in `rows`, row by row.
fn tiles_in(rows: &[Row]) -> impl Iterator<Item = Tile> + Clone + '_ {
    rows.iter().flatten().flatten().copied()
}

/// How big a board or a scroll of so many `rows` is, its edge too.
fn size(rows: usize) -> Size {
    let wide = ACROSS as i32 * SIDE + 2 * EDGE;
    Size::new(wide as u32, (rows as i32 * SIDE + 2 * EDGE) as u32)
}

/// How many rows `tiles` are on, up to the last there's one on.
fn rows(tiles: &Board) -> usize {
    let last = tiles
        .iter()
        .rposition(|row| row.iter().any(Option::is_some));
    last.map_or(1, |last| last + 1)
}

/// What tiles lie on: a scroll's paper, or a slot's board.
struct Paper {
    /// Its edge, what it's covered in, and where its places are.
    colors: [Rgb565; 3],
    /// Its places that are coloured, and the tiles at home there, which are
    /// ringed: a bit for each.
    places: &'static Places,
    home: u8,
    /// Which tiles are there: the others are faint.
    there: u8,
}

impl Paper {
    fn scroll() -> Self {
        Self {
            colors: PAPER,
            places: &[],
            home: 0,
            there: u8::MAX,
        }
    }

    /// Draws it, its corner at `at`, and the tiles in `rows` on it.
    fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        rows: &[Row],
    ) -> Result<(), D::Error> {
        let [edge, cloth, line] = self.colors;
        let area = Rectangle::new(at, size(rows.len()));
        d.fill_solid(&area, INK)?;
        d.fill_solid(&area.offset(-1), edge)?;
        d.fill_solid(&area.offset(-EDGE), cloth)?;
        let mut places = self.places.iter().flatten();
        for (n, tile) in rows.iter().flatten().enumerate() {
            let at = place(at, n / ACROSS, n % ACROSS);
            let bit = |mask: u8| mask & 1 << n != 0;
            if let Some(&Some(suit)) = places.next() {
                let inside = Rectangle::new(at, Size::new_equal(SIDE as u32)).offset(-1);
                d.fill_solid(&inside, HOMES[usize::from(suit) % HOMES.len()])?;
            }
            match tile {
                Some(tile) => {
                    let sheet = &SIGNS[usize::from(tile.0)];
                    match bit(self.there) {
                        true => sheet.draw_all(d, at)?,
                        false => sheet.draw_all(&mut Dim { inner: d, light: 3 }, at)?,
                    }
                    if bit(self.home) {
                        let ring = Rectangle::new(at, Size::new_equal(SIDE as u32));
                        ring.into_styled(PrimitiveStyle::with_stroke(skills::YELLOW, 1))
                            .draw(d)?;
                    }
                }
                // Dots round it.
                None => {
                    let dots = (2..SIDE - 2).step_by(2).flat_map(|n| {
                        let far = SIDE - 2;
                        [(n, 1), (n, far), (1, n), (far, n)]
                    });
                    d.draw_iter(dots.map(|(x, y)| Pixel(at + Point::new(x, y), line)))?;
                }
            }
        }
        Ok(())
    }
}

/// Where the place in row `r`, column `c` is on a board with its corner at `at`.
fn place(at: Point, r: usize, c: usize) -> Point {
    at + Point::new_equal(EDGE) + Point::new(c as i32, r as i32) * SIDE
}

/// A number's digits, three pixels by five, each row an octal digit.
const DIGITS: [u16; 10] = [
    0o75557, 0o26227, 0o71747, 0o71717, 0o55711, 0o74717, 0o74757, 0o71111, 0o75757, 0o75717,
];

/// A tile at `at`, and in its corner how many there are of it, unless it's one;
/// faint if there are none.
fn draw_pile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tile: Tile,
    at: Point,
    many: u8,
) -> Result<(), D::Error> {
    let sheet = &SIGNS[usize::from(tile.0)];
    if many == 0 {
        return sheet.draw_all(&mut Dim { inner: d, light: 2 }, at);
    }
    sheet.draw_all(d, at)?;
    // Nothing for one.
    let count = ui::count(many);
    if count.is_empty() {
        return Ok(());
    }
    let size = Size::new(4 * count.len() as u32 + 1, 7);
    let corner = at + Point::new_equal(SIDE) - size;
    d.fill_solid(&Rectangle::new(corner, size), INK)?;
    for (n, digit) in count.bytes().enumerate() {
        let digit = DIGITS[usize::from(digit - b'0') % DIGITS.len()];
        let lit = (0..15).filter(|k| digit >> (14 - k) & 1 != 0);
        let at = corner + Point::new(4 * n as i32 + 1, 1);
        d.draw_iter(lit.map(|k| Pixel(at + Point::new(k % 3, k / 3), WHITE)))?;
    }
    Ok(())
}

/// What the buttons X, Y, A and B do, in the lower right corner of the window
/// `area`.
fn draw_buttons<D: DrawTarget<Color = Rgb565>>(
    screen: &mut Scaled<D>,
    area: &Rectangle,
    words: [Option<&str>; 4],
) -> Result<(), D::Error> {
    let scale = screen.scale();
    // How far right of the middle each reaches: X's and B's words begin five
    // pixels off it, A's twelve.
    let far = |n: usize, from: i32| {
        let letters = words[n].map_or(0, str::len) as u32;
        from + (letters * HINT_FONT.character_size.width).div_ceil(scale) as i32
    };
    let most = far(0, 5).max(far(2, 12)).max(far(3, 5));
    let corner = area.top_left + area.size;
    let pad = Pad {
        words,
        ..Pad::default()
    };
    pad.draw(screen, corner - Point::new(most + 4, 14))
}

/// What scroll `item` is about, and in a word what its skill takes or gives.
fn about(item: usize) -> (&'static str, heapless::String<EFFECT>) {
    let mut word = heapless::String::new();
    match skills::taught(item) {
        Some(skill) => about_skill(skill),
        None => {
            ITEMS[item].write_effect(&mut word);
            (ITEMS[item].description, word)
        }
    }
}

/// What `skill` is about, and in a word what it takes or gives.
fn about_skill(skill: usize) -> (&'static str, heapless::String<EFFECT>) {
    let mut word = heapless::String::new();
    let _ = match skills::def(skill).kind {
        Kind::Gain(growth, n) => write!(word, "+{n} {}", growth.short()),
        _ => match Price::Mp(skills::def(skill).mp).shown() {
            (n, unit) if !n.is_empty() => write!(word, "{n} {unit}"),
            _ => Ok(()),
        },
    };
    (skills::def(skill).about, word)
}

/// `title` in the middle of the top of `area`.
fn draw_title<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    title: &str,
) -> Result<(), D::Error> {
    let wide = (title.len() as u32 * CHAR.width) as i32;
    let at = Point::new(area.center().x - wide / 2, area.top_left.y + 3);
    ui::text(d, title, at, WHITE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{Effect, ItemDef};

    /// Every scroll is written in tiles, no two in the same, but the Empty
    /// Scroll and one that isn't known.
    #[test]
    fn every_scroll_has_its_tiles() {
        let blank = |item: &ItemDef| item.empty || item.unknown.is_some();
        let scroll = |item: &&ItemDef| item.effect == Effect::Scroll || item.teaches.is_some();
        let all: Vec<_> = (ITEMS.iter().filter(scroll)).collect();
        for (n, item) in all.iter().enumerate() {
            assert_eq!(item.tiles.is_empty(), blank(item), "{}", item.name);
            let same = all[..n].iter().find(|other| other.tiles == item.tiles);
            let same = same.filter(|_| !blank(item));
            assert!(same.is_none(), "{} as {}", item.name, same.unwrap().name);
        }
    }
}
