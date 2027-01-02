//! The runes scrolls are written in, a colour and a sign each, some of them several
//! in one piece, and where they're shown: the Runes (the `runes` item), opened from the bag, and
//! the boards of a weapon's slots, from the Equip tab, for who has it. A rune's
//! an item too, see `script::runes`.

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

use defs::{ACROSS, Board, MOST_ROWS, Places, Row, Rune, SIGNS as LETTERS, SUITS};

use crate::{
    Buttons,
    assets::{CHARACTERS, FIRST_RUNE, ITEMS, JOINED, SIGNS, SKILLS, Sfx},
    habits::Worn,
    items::{self, Slot, Stats},
    menu::{EFFECT, divider},
    scaled::{Dim, Gray, Scaled},
    skills::{self, InSlot, Kind, Name, Price, Shown},
    ui::{self, CHAR, GREY, HINT_FONT, Pad, WHITE},
};

/// How wide and high a rune is.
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
/// Places runes of a colour are at home on, and those colours themselves, in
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

/// A rune's edge, round its colour.
const CREAM: Rgb565 = Rgb565::new(31, 61, 27);

/// `rune` as an item.
pub fn item_of(rune: Rune) -> usize {
    FIRST_RUNE + usize::from(rune.0)
}

/// The first of those in one piece as items, in the order of [`JOINED`].
const FIRST_JOINED: usize = FIRST_RUNE + Rune::COUNT;

/// Whether `item` is several runes in one piece.
fn is_joined(item: usize) -> bool {
    item >= FIRST_JOINED
}

/// The runes of `item`, one or several in one piece, as they're made.
fn shape_of(item: usize) -> Board {
    match item.checked_sub(FIRST_JOINED) {
        Some(n) => JOINED[n],
        None => Board::column([Rune((item - FIRST_RUNE) as u8)]),
    }
}

/// The item that is this piece, whichever way it's turned, if there's one.
fn joined_item(piece: &Board) -> Option<usize> {
    let same = |shape: &Board| (0..4).any(|n| shape.turned(n).as_ref() == Some(piece));
    Some(FIRST_JOINED + JOINED.iter().position(same)?)
}

/// Those in one piece that are in the bag, by item.
fn joined_in(inventory: &[u8]) -> impl Iterator<Item = usize> + Clone + '_ {
    let all = FIRST_JOINED..FIRST_JOINED + JOINED.len();
    all.filter(|&item| inventory[item] > 0)
}

/// What's on `board`, piece by piece: the item, and its places.
pub fn items_on(board: &Board) -> impl Iterator<Item = (usize, u8)> + '_ {
    board.pieces().map(|piece| {
        let mut runes = board.runes(piece);
        let single = runes.next().map_or(FIRST_RUNE, item_of);
        let joined = (piece.count_ones() > 1).then(|| joined_item(&board.cut(piece)));
        (joined.flatten().unwrap_or(single), piece)
    })
}

/// `board`, out of a save, with the runes on their own of any piece there isn't
/// any more.
pub fn known_pieces(board: Board) -> Board {
    let gone = |piece: &u8| piece.count_ones() > 1 && joined_item(&board.cut(*piece)).is_none();
    let apart = (board.pieces().filter(gone)).fold(0, |all, piece| all | u16::from(piece));
    board.join(board.joined() & !(apart | apart << u8::BITS))
}

/// One piece, turned to the right by so many `quarters`, the corner of its upper
/// left at `at`.
fn draw_piece<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    piece: &Board,
    at: Point,
    quarters: u8,
) -> Result<(), D::Error> {
    let corner = |r: usize, c: usize| at + Point::new(c as i32, r as i32) * SIDE;
    for (r, c, rune) in piece.cells(quarters) {
        SIGNS[usize::from(rune.0)].draw_all(d, corner(r, c))?;
    }
    for (r, c, rune) in piece.cells(quarters) {
        for (next, down) in [((r, c + 1), false), ((r + 1, c), true)] {
            let other = piece.cells(quarters).find(|&(r, c, _)| (r, c) == next);
            if let Some((.., other)) = other {
                draw_join(d, corner(r, c), (rune, other), down)?;
            }
        }
    }
    Ok(())
}

/// Two runes one piece, the first's corner at `at`, the other next to it, or if
/// `down`, under it: no edge between them.
fn draw_join<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    (one, other): (Rune, Rune),
    down: bool,
) -> Result<(), D::Error> {
    // Along the seam, two pixels of each, and across it, an edge at both ends.
    let mut part = |along: i32, across: i32, size: (u32, u32), color| {
        let (x, y) = (SIDE - 2 + along, across);
        let (corner, size) = match down {
            false => (Point::new(x, y), Size::new(size.0, size.1)),
            true => (Point::new(y, x), Size::new(size.1, size.0)),
        };
        d.fill_solid(&Rectangle::new(at + corner, size), color)
    };
    for (across, color) in [(0, INK), (1, CREAM), (SIDE - 2, CREAM), (SIDE - 1, INK)] {
        part(0, across, (4, 1), color)?;
    }
    let inside = SIDE as u32 - 4;
    part(0, 2, (2, inside), COLORS[usize::from(one.suit())])?;
    part(2, 2, (2, inside), COLORS[usize::from(other.suit())])
}

/// How big a board or a scroll of so many `rows` is, its edge too.
fn size(rows: usize) -> Size {
    let wide = ACROSS as i32 * SIDE + 2 * EDGE;
    Size::new(wide as u32, (rows as i32 * SIDE + 2 * EDGE) as u32)
}

/// How many rows `runes` are on, up to the last there's one on.
fn rows(runes: &Board) -> usize {
    let last = runes
        .iter()
        .rposition(|row| row.iter().any(Option::is_some));
    last.map_or(1, |last| last + 1)
}

/// What runes lie on: a scroll's paper, or a slot's board.
struct Paper {
    /// Its edge, what it's covered in, and where its places are.
    colors: [Rgb565; 3],
    /// Its places that are coloured, and the runes at home there, which are
    /// ringed: a bit for each.
    places: &'static Places,
    home: u8,
    /// Which runes are there: the others are faint.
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

    /// It with nothing on it, all over `area`.
    fn sheet<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
    ) -> Result<(), D::Error> {
        let [edge, cloth, _] = self.colors;
        d.fill_solid(area, INK)?;
        d.fill_solid(&area.offset(-1), edge)?;
        d.fill_solid(&area.offset(-EDGE), cloth)
    }

    /// Draws it, its corner at `at`, so many rows `high`, and the runes of `board`
    /// on it.
    fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        (board, high): (&Board, usize),
    ) -> Result<(), D::Error> {
        let [.., line] = self.colors;
        self.sheet(d, &Rectangle::new(at, size(high)))?;
        let mut places = self.places.iter().flatten();
        let corner = |n: usize| place(at, n / ACROSS, n % ACROSS);
        let light = |n: usize| if self.there >> n & 1 > 0 { 8 } else { 3 };
        let runes = board[..high.min(MOST_ROWS)].as_flattened();
        for (n, rune) in runes.iter().enumerate() {
            let at = corner(n);
            if let Some(&Some(suit)) = places.next() {
                let inside = Rectangle::new(at, Size::new_equal(SIDE as u32)).offset(-1);
                d.fill_solid(&inside, HOMES[usize::from(suit) % HOMES.len()])?;
            }
            match rune {
                Some(rune) => {
                    let mut dim = Dim {
                        inner: d,
                        light: light(n),
                    };
                    SIGNS[usize::from(rune.0)].draw_all(&mut dim, at)?;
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
        for (n, &rune) in runes.iter().enumerate() {
            for down in [false, true]
                .into_iter()
                .filter(|&down| board.goes_on(n, down))
            {
                let next = runes.get(n + if down { ACROSS } else { 1 });
                let both = rune.zip(next.copied().flatten());
                let mut dim = Dim {
                    inner: d,
                    light: light(n),
                };
                both.map_or(Ok(()), |both| draw_join(&mut dim, corner(n), both, down))?;
            }
        }
        for n in (0..runes.len()).filter(|n| self.home >> n & 1 > 0) {
            let ring = Rectangle::new(corner(n), Size::new_equal(SIDE as u32));
            ring.into_styled(PrimitiveStyle::with_stroke(skills::YELLOW, 1))
                .draw(d)?;
        }
        Ok(())
    }
}

/// Lines of runes, as a skill's written in.
pub type Lines = &'static [&'static [Option<Rune>]];

/// `lines` as on a board, if there's one they'd fit on.
fn on_board(lines: Lines) -> Option<Board> {
    let rows = lines.iter().map(|&line| line.try_into().ok());
    let rows: heapless::Vec<Row, MOST_ROWS> = match lines.len() {
        1..=MOST_ROWS => rows.collect::<Option<_>>()?,
        _ => return None,
    };
    Some(Board::new(&rows))
}

/// What `skill` is written in, if it is, and fits on a board.
pub fn written(skill: usize) -> Option<Board> {
    on_board(SKILLS.get(skill)?.runes)
}

/// What scroll `item` is written in, if it is.
pub fn on_scroll(item: usize) -> Option<Board> {
    let rows = ITEMS[item].runes;
    (!rows.is_empty()).then(|| Board::new(rows))
}

/// What `skill` is written in as `stats` has it: one's own as they laid it, any
/// other, mastered too, as its scroll is.
pub fn skill_of(stats: &Stats, skill: usize) -> Option<Board> {
    let laid = || stats.laid.iter().flatten().chain(stats.own());
    let plain = match skills::def(skill).kind {
        Kind::Star { of, .. } | Kind::Reveal { of } | Kind::Redeem { of } | Kind::Wake { of } => of,
        _ => skill,
    };
    match skills::own(skill) {
        true => laid()
            .find(|laid| laid.skill() == Some(skill))
            .map(|laid| laid.runes),
        false => written(plain),
    }
}

/// Takes one of `scroll` in the `inventory` apart, into its runes.
pub fn take_apart(inventory: &mut [u8], scroll: usize) {
    inventory[scroll] -= 1;
    for rune in ITEMS[scroll].runes.iter().flatten().flatten() {
        items::add(inventory, item_of(*rune), 1);
    }
}

/// How big [`draw_written`] draws it.
pub fn size_of(written: &Board) -> Size {
    size(rows(written))
}

/// What something's `written` in, on its paper, its corner at `at`.
pub fn draw_written<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    written: &Board,
) -> Result<(), D::Error> {
    Paper::scroll().draw(d, at, (written, rows(written)))
}

/// How far a scroll's unrolled, all the way, for [`draw_scroll`].
pub const UNROLLED: u8 = 10;

/// The scroll `lines` are written on, its corner at `at`, `open` so far out of
/// [`UNROLLED`], up and down from its middle. What fits on no board is on paper
/// as wide as its longest line.
pub fn draw_scroll<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    lines: Lines,
    open: u8,
) -> Result<(), D::Error> {
    let wide = lines.iter().map(|line| line.len()).max().unwrap_or(0);
    let size = Size::new(
        (wide as i32 * SIDE + 2 * EDGE) as u32,
        size(lines.len()).height,
    );
    let high = size.height * u32::from(open.min(UNROLLED)) / u32::from(UNROLLED);
    let top = (size.height - high) / 2;
    let seen = Rectangle::new(at + Point::new(0, top as i32), Size::new(size.width, high));
    let d = &mut d.clipped(&seen);
    let paper = Paper::scroll();
    if let Some(board) = on_board(lines) {
        return paper.draw(d, at, (&board, lines.len()));
    }
    paper.sheet(d, &Rectangle::new(at, size))?;
    for (row, line) in lines.iter().enumerate() {
        for (column, rune) in line.iter().enumerate() {
            if let Some(rune) = rune {
                SIGNS[usize::from(rune.0)].draw_all(d, place(at, row, column))?;
            }
        }
    }
    Ok(())
}

/// Where the place in row `r`, column `c` is on a board with its corner at `at`.
fn place(at: Point, r: usize, c: usize) -> Point {
    at + Point::new_equal(EDGE) + Point::new(c as i32, r as i32) * SIDE
}

/// A number's digits, three pixels by five, each row an octal digit.
const DIGITS: [u16; 10] = [
    0o75557, 0o26227, 0o71747, 0o71717, 0o55711, 0o74717, 0o74757, 0o71111, 0o75757, 0o75717,
];

/// How `item` lies among the others in the bag: flat, its top to the left, and
/// how many rows and columns that takes.
fn flat(item: usize) -> (u8, (usize, usize)) {
    match shape_of(item).size() {
        (high, wide) if high > wide => (3, (wide, high)),
        size => (0, size),
    }
}

/// Runes in one piece as they lie [`flat`], or one on its own, their lower left
/// corner at `at`, and in the lower right how many there are of that, unless it's
/// one; faint if there are none.
fn draw_pile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    item: usize,
    at: Point,
    many: u8,
) -> Result<(), D::Error> {
    let (piece, (quarters, (high, wide))) = (shape_of(item), flat(item));
    let top = at - Point::new(0, high as i32 * SIDE);
    if many == 0 {
        let mut dim = Dim { inner: d, light: 2 };
        return draw_piece(&mut dim, &piece, top, quarters);
    }
    draw_piece(d, &piece, top, quarters)?;
    // Nothing for one.
    let count = ui::count(many);
    if count.is_empty() {
        return Ok(());
    }
    let size = Size::new(4 * count.len() as u32 + 1, 7);
    let corner = at + Point::new(wide as i32 * SIDE, 0) - size;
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
pub fn draw_buttons<D: DrawTarget<Color = Rgb565>>(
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

    /// Every scroll is written in runes, no two in the same, but the Empty
    /// Scroll and one that isn't known.
    #[test]
    fn every_scroll_has_its_runes() {
        let blank = |item: &ItemDef| item.empty || item.unknown.is_some();
        let scroll = |item: &&ItemDef| item.effect == Effect::Scroll || item.teaches.is_some();
        let all: Vec<_> = (ITEMS.iter().filter(scroll)).collect();
        for (n, item) in all.iter().enumerate() {
            assert_eq!(item.runes.is_empty(), blank(item), "{}", item.name);
            let same = all[..n].iter().find(|other| other.runes == item.runes);
            let same = same.filter(|_| !blank(item));
            assert!(same.is_none(), "{} as {}", item.name, same.unwrap().name);
        }
    }
}
