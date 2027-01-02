//! Windows and text, in the style of Chrono Trigger's blue windows: what the
//! game draws them with, and the scripts' editor its previews.

#![no_std]

#[cfg(any(test, feature = "png"))]
extern crate std;

pub mod bars;
mod cross;
pub mod dialogue;
pub mod lineup;
mod look;
mod pad;
#[cfg(feature = "png")]
pub mod pictures;
pub mod scaled;
mod sheet;

pub use cross::{Cross, Rainbow};
pub use look::{Look, draw_line};
pub use pad::{HINT_FONT, Pad};
pub use sheet::Sheet;

use core::{
    cmp::Ordering,
    fmt::Write,
    sync::atomic::{AtomicU32, Ordering::Relaxed},
};
use defs::Dir;
use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

/// Size of a character.
pub const CHAR: Size = Size::new(6, 10);

/// Arrows pointing at everyone something is for blink on and off this
/// often, in ticks.
pub const BLINK_ARROWS: u16 = 6;

pub const WHITE: Rgb565 = Rgb565::WHITE;
pub const GREY: Rgb565 = Rgb565::new(18, 37, 22);
/// Numbers going up, like healing, and down.
pub const GREEN: Rgb565 = Rgb565::new(10, 63, 10);
pub const RED: Rgb565 = Rgb565::new(31, 16, 12);
/// Between green and red, as a health bar between a half and a quarter
/// full.
pub const YELLOW: Rgb565 = Rgb565::new(31, 52, 0);
/// Of death and curses.
pub const VIOLET: Rgb565 = Rgb565::new(22, 16, 31);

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
    /// Set by the game on a direction it presses again while held: lists
    /// don't go round from one end to the other on those.
    pub repeat: bool,
}

impl Buttons {
    /// Buttons that are down now but weren't in `before`.
    pub fn pressed_since(self, before: Buttons) -> Buttons {
        Buttons {
            up: self.up && !before.up,
            down: self.down && !before.down,
            left: self.left && !before.left,
            right: self.right && !before.right,
            center: self.center && !before.center,
            a: self.a && !before.a,
            b: self.b && !before.b,
            x: self.x && !before.x,
            y: self.y && !before.y,
            repeat: false,
        }
    }

    /// Whether any button is down.
    pub fn any(self) -> bool {
        let Buttons {
            up,
            down,
            left,
            right,
            center,
            a,
            b,
            x,
            y,
            repeat: _,
        } = self;
        up || down || left || right || center || a || b || x || y
    }
}

/// A star on something new.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Star {
    /// 0 to 3: from a single pixel to five across, the tips dim just before.
    pub size: usize,
    /// Looked at already.
    pub pale: bool,
}

/// `star`, its middle at `at`.
pub fn star<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    star: Star,
) -> Result<(), D::Error> {
    // The middle, the tips, and those dim.
    let (middle, bright, dim) = match star.pale {
        false => (WHITE, YELLOW, Rgb565::new(18, 34, 4)),
        true => (GREY, Rgb565::new(11, 23, 16), Rgb565::new(7, 15, 14)),
    };
    let (reach, tips) = match star.size {
        0 => (0, middle),
        1 => (1, bright),
        2 => (2, dim),
        _ => (2, bright),
    };
    // Dark between its rays, to stand out on an icon.
    let back = Point::new(1, 1) * reach.min(1);
    d.fill_solid(
        &Rectangle::with_corners(at - back, at + back),
        Rgb565::BLACK,
    )?;
    for ray in [Point::new(1, 0), Point::new(0, 1)] {
        for (reach, color) in [(reach, tips), (reach - 1, middle)] {
            if reach >= 0 {
                let line = Rectangle::with_corners(at - ray * reach, at + ray * reach);
                d.fill_solid(&line, color)?;
            }
        }
    }
    Ok(())
}

/// The stars twinkle: now and then a quick glint, each of these sizes for
/// so many ticks, and a pixel for the rest of the round.
const GLINT: [usize; 6] = [1, 2, 3, 3, 2, 1];
const FRAME: u32 = 4;
const ROUND: u32 = 64;

/// How big a star is at `tick`, see [`GLINT`].
pub fn glint(tick: u32) -> usize {
    let frame = (tick % ROUND / FRAME) as usize;
    GLINT.get(frame).copied().unwrap_or(0)
}

/// A blue dot, its middle at `at`, glinting as big as `size`, 0 to 3: at
/// rest three pixels across, then white with rays, five.
pub fn dot<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    size: usize,
) -> Result<(), D::Error> {
    const DARK: Rgb565 = Rgb565::new(3, 15, 17);
    const BLUE: Rgb565 = Rgb565::new(7, 30, 29);
    const LIGHT: Rgb565 = Rgb565::new(16, 50, 31);
    let (middle, sides, tips) = match size {
        0 => (LIGHT, BLUE, None),
        1 => (WHITE, LIGHT, None),
        2 => (WHITE, LIGHT, Some(BLUE)),
        _ => (WHITE, WHITE, Some(LIGHT)),
    };
    let corner = Point::new(1, 1);
    d.fill_solid(&Rectangle::with_corners(at - corner, at + corner), DARK)?;
    for (reach, color) in [(2, tips), (1, Some(sides)), (0, Some(middle))] {
        let Some(color) = color else { continue };
        for ray in [Point::new(1, 0), Point::new(0, 1)] {
            let line = Rectangle::with_corners(at - ray * reach, at + ray * reach);
            d.fill_solid(&line, color)?;
        }
    }
    Ok(())
}

const BORDER: Rgb565 = Rgb565::new(28, 58, 31);
/// How light what's under a popup window is, in eighths.
pub const POPUP_LIGHT: u8 = 5;
const FILL: Rgb565 = Rgb565::new(3, 10, 14);
const LINES: Rgb565 = Rgb565::new(2, 8, 11);
const SHADE: Rgb565 = Rgb565::new(1, 5, 8);
/// A scrollbar's line, where it isn't lit.
const TRACK: Rgb565 = Rgb565::new(7, 17, 20);

pub fn window<D: DrawTarget<Color = Rgb565>>(d: &mut D, area: &Rectangle) -> Result<(), D::Error> {
    d.fill_solid(area, BORDER)?;
    d.fill_solid(&area.offset(-1), SHADE)?;
    backdrop(d, &area.offset(-2))
}

/// A thin line down a list that doesn't all show, `height` from `top` at
/// `x`, lit where the `visible` rows from `first` are among all `total`.
pub fn scrollbar<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    x: i32,
    top: i32,
    height: u32,
    (first, visible, total): (usize, usize, usize),
) -> Result<(), D::Error> {
    if total <= visible || height == 0 {
        return Ok(());
    }
    d.fill_solid(
        &Rectangle::new(Point::new(x, top), Size::new(1, height)),
        TRACK,
    )?;
    let lit = (height as usize * visible / total).max(4) as u32;
    let room = (height - lit.min(height)) as usize;
    let y = top + (room * first / (total - visible)) as i32;
    d.fill_solid(&Rectangle::new(Point::new(x, y), Size::new(1, lit)), WHITE)
}

/// What windows are filled with: blue, with a darker diagonal line every
/// four pixels, lined up from one window to the next.
pub fn backdrop<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
) -> Result<(), D::Error> {
    d.fill_solid(area, FILL)?;
    let lines = area.points().filter(|p| (p.x + p.y).rem_euclid(4) == 0);
    d.draw_iter(lines.map(|p| Pixel(p, LINES)))
}

/// Draws `text` with its top-left corner at `at`.
pub fn text<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    text: &str,
    at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let style = MonoTextStyle::new(&FONT_6X10, color);
    Text::with_baseline(text, at, style, Baseline::Top).draw(d)?;
    Ok(())
}

/// How long a line too long to fit stays still at each end, and how long it
/// takes to scroll a pixel.
const MARQUEE_HOLD: u32 = 60;
const MARQUEE_TICKS: u32 = 2;

/// One line of `s` at `at`, scrolling back and forth if it's wider than
/// `width`: still for a moment at each end. `ticks`: how long it's been
/// shown.
pub fn marquee<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    s: &str,
    at: Point,
    width: u32,
    ticks: u32,
    color: Rgb565,
) -> Result<(), D::Error> {
    let offset = marquee_offset(s.len() as u32 * CHAR.width, width, ticks);
    let line = Rectangle::new(at, Size::new(width, CHAR.height));
    text(&mut d.clipped(&line), s, at - Point::new(offset, 0), color)
}

/// How long [`marquee`] takes to show all of a line `len` pixels long in
/// `width`, there and back, still at each end.
pub fn marquee_ticks(len: u32, width: u32) -> u32 {
    2 * MARQUEE_HOLD + len.saturating_sub(width) * MARQUEE_TICKS
}

/// How far [`marquee`] has scrolled a line `len` pixels long in `width`.
pub fn marquee_offset(len: u32, width: u32, ticks: u32) -> i32 {
    let over = len.saturating_sub(width);
    let period = 2 * MARQUEE_HOLD + over * MARQUEE_TICKS;
    ((ticks % period).saturating_sub(MARQUEE_HOLD) / MARQUEE_TICKS).min(over) as i32
}

/// How many there are of something, for beside its name: nothing for one,
/// which goes without saying.
pub fn count(n: u8) -> heapless::String<3> {
    let mut s = heapless::String::new();
    if n != 1 {
        let _ = write!(s, "{n}");
    }
    s
}

/// Draws `text` ending at `right`.
pub fn text_right<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    s: &str,
    right: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    text(
        d,
        s,
        right - Point::new((s.len() as u32 * CHAR.width) as i32, 0),
        color,
    )
}

/// The cursor on a list of `count` after `pressed`: up and down move it,
/// round from one end to the other, but not on a held button's repeats.
pub fn step(cursor: usize, pressed: crate::Buttons, count: usize) -> usize {
    let last = count.max(1) - 1;
    match () {
        _ if pressed.up && cursor == 0 && !pressed.repeat => last,
        _ if pressed.up => cursor.saturating_sub(1).min(last),
        _ if pressed.down && cursor >= last && !pressed.repeat => 0,
        _ if pressed.down => (cursor + 1).min(last),
        _ => cursor.min(last),
    }
}

/// What a press does to a yes-or-no question, see [`question`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Yes,
    No,
    /// The arrow moved.
    Moved,
    Waiting,
}

/// Answers a yes-or-no question with the buttons newly `pressed`: up and
/// down move the arrow, on Yes if `yes`; A answers; B says no.
pub fn answer(pressed: crate::Buttons, yes: &mut bool) -> Answer {
    if pressed.up || pressed.down {
        *yes = !*yes;
        return Answer::Moved;
    }
    match () {
        _ if pressed.a && *yes => Answer::Yes,
        _ if pressed.a || pressed.b => Answer::No,
        _ => Answer::Waiting,
    }
}

/// A yes-or-no question in a window centred on `center`, the arrow on Yes
/// if `yes`.
pub fn question<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    question: &str,
    center: Point,
    yes: bool,
) -> Result<(), D::Error> {
    ask(d, &[question], 0, ["Yes", "No"], center, yes).map(|_| ())
}

/// A question of a few `lines` in a window centred on `center`, `room`
/// pixels under them for more, then the two `choices`, the arrow on the
/// first if `yes`. Where the room is.
pub fn ask<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    lines: &[&str],
    room: i32,
    choices: [&str; 2],
    center: Point,
    yes: bool,
) -> Result<Point, D::Error> {
    let line = CHAR.height as i32;
    let widest = lines.iter().map(|l| l.len()).max().unwrap_or(0) as u32;
    let height = (lines.len() as i32 + 2) * line + room + 10;
    let area = Rectangle::with_center(center, Size::new(widest * CHAR.width + 16, height as u32));
    window(d, &area)?;
    let mut at = area.top_left + Point::new(8, 5);
    for l in lines {
        text(d, l, at, WHITE)?;
        at.y += line;
    }
    let room_at = at;
    at.y += room;
    for (i, choice) in choices.into_iter().enumerate() {
        let at = at + Point::new(6, line * i as i32);
        text(d, choice, at, WHITE)?;
        if (i == 0) == yes {
            cursor(d, at + Point::new(-3, 4), false)?;
        }
    }
    Ok(room_at)
}

/// Ticks since the game started, as of the frame being drawn: for things
/// that move on their own, like [`cursor`].
pub static CLOCK: AtomicU32 = AtomicU32::new(0);

/// Ticks a [`cursor`] stays back, then forward.
const BOB: u32 = 16;

/// The corners of `area`, as in Chrono Trigger round whoever's turn it is:
/// each an L with arms `arm` long, white with a black shadow.
pub fn corners<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    arm: u32,
) -> Result<(), D::Error> {
    let Some(far) = area.bottom_right() else {
        return Ok(());
    };
    let near = area.top_left;
    for (shadow, color) in [(Point::new(1, 1), Rgb565::BLACK), (Point::zero(), WHITE)] {
        for (x, y, dx, dy) in [
            (near.x, near.y, 1, 1),
            (far.x, near.y, -1, 1),
            (near.x, far.y, 1, -1),
            (far.x, far.y, -1, -1),
        ] {
            let corner = Point::new(x, y) + shadow;
            let left = if dx > 0 { 0 } else { 1 - arm as i32 };
            let top = if dy > 0 { 0 } else { 1 - arm as i32 };
            let across = Rectangle::new(corner + Point::new(left, 0), Size::new(arm, 1));
            let down = Rectangle::new(corner + Point::new(0, top), Size::new(1, arm));
            d.fill_solid(&across, color)?;
            d.fill_solid(&down, color)?;
        }
    }
    Ok(())
}

/// Draws bubble `sheet`, the tip of its tail at `tip`: on the head of whoever
/// it's for.
pub fn bubble<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    sheet: &Sheet,
    tip: Point,
) -> Result<(), D::Error> {
    // The tail's in the middle, at the bottom.
    let (w, h) = (sheet.size().width as i32, sheet.size().height as i32);
    sheet.draw_all(d, tip - Point::new(w / 2, h - 1))
}

/// Draws `number` in a bubble, like [`bubble`]'s, as wide as it needs.
pub fn number_bubble<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    number: u32,
    tip: Point,
) -> Result<(), D::Error> {
    const INK: Rgb565 = Rgb565::new(9, 18, 9);
    let mut digits = heapless::String::<10>::new();
    let _ = write!(digits, "{number}");
    let width = digits.len() as u32 * CHAR.width + 7;
    let left = tip.x - width as i32 / 2;
    blank_bubble(d, Size::new(width, 13), tip)?;
    text(d, &digits, Point::new(left + 4, tip.y - 12), INK)
}

/// Draws an empty bubble, `size` without its tail, like [`bubble`]'s: its
/// middle over `tip`, its bottom row two above.
pub fn blank_bubble<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    size: Size,
    tip: Point,
) -> Result<(), D::Error> {
    const PAPER: Rgb565 = Rgb565::new(31, 56, 25);
    let at = tip - Point::new(size.width as i32 / 2, size.height as i32 + 1);
    // Wider in the middle rows: round corners; then the tail.
    for (x, y) in [(2, 0), (1, 1), (0, 3)] {
        let row = Rectangle::new(
            at + Point::new(x, y),
            size - Size::new(2 * x as u32, 2 * y as u32),
        );
        d.fill_solid(&row, PAPER)?;
    }
    for (x, y, width) in [(-1, -1, 2), (0, 0, 1)] {
        d.fill_solid(
            &Rectangle::new(tip + Point::new(x, y), Size::new(width, 1)),
            PAPER,
        )?;
    }
    Ok(())
}

/// An [`arrow`] for what's chosen, bobbing back and forth: a pixel back,
/// away from its tip, every other `BOB` ticks. Edged in black, to see on
/// anything.
pub fn cursor<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tip: Point,
    down: bool,
) -> Result<(), D::Error> {
    cursor_in(d, tip, down, WHITE)
}

/// Like [`cursor`], in `color`.
pub fn cursor_in<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tip: Point,
    down: bool,
    color: Rgb565,
) -> Result<(), D::Error> {
    let way = if down { Dir::Down } else { Dir::Right };
    cursor_to(d, tip, way, color)
}

/// Like [`cursor_in`], pointing any `way`.
fn cursor_to<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tip: Point,
    way: Dir,
    color: Rgb565,
) -> Result<(), D::Error> {
    let back = (CLOCK.load(Relaxed) / BOB % 2) as i32;
    let tip = tip - way.delta() * back;
    for edge in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
        arrow_to(d, tip + Point::new(edge.0, edge.1), way, Rgb565::BLACK)?;
    }
    arrow_to(d, tip, way, color)
}

/// The cursor by `body`, someone's sprite, pointing at them, in `color`: over
/// them, but where that's off `d`, on the left of them, on the right or
/// under them, whichever's the first to be all there.
pub fn cursor_by<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    color: Rgb565,
) -> Result<(), D::Error> {
    let (way, tip) = beside(body, &d.bounding_box());
    cursor_to(d, tip, way, color)
}

/// Which way [`cursor_by`]'s points and where its tip is, by `body` on
/// `screen`: by the middle of what shows of them.
fn beside(body: &Rectangle, screen: &Rectangle) -> (Dir, Point) {
    /// From the sprite to the tip.
    const GAP: i32 = 3;
    let seen = body.intersection(screen);
    let middle = if seen.is_zero_sized() { body } else { &seen }.center();
    let (first, end) = (body.top_left, body.top_left + body.size);
    let tips = [
        (Dir::Down, Point::new(middle.x, first.y - GAP)),
        (Dir::Right, Point::new(first.x - GAP, middle.y)),
        (Dir::Left, Point::new(end.x - 1 + GAP, middle.y)),
        (Dir::Up, Point::new(middle.x, end.y - 1 + GAP)),
    ];
    let shows = |&(way, tip): &(Dir, Point)| {
        // With its edge, and as far back as it bobs.
        let base = tip - way.delta() * 4;
        let across = Point::new(way.delta().y, way.delta().x) * 3;
        [tip + way.delta(), base + across, base - across]
            .iter()
            .all(|&corner| screen.contains(corner))
    };
    tips.into_iter().find(shows).unwrap_or(tips[0])
}

/// A music note, its stem's top at `top`: white, a shadow to its right.
pub fn note<D: DrawTarget<Color = Rgb565>>(d: &mut D, top: Point) -> Result<(), D::Error> {
    // Head, stem, flag; rows of pixels from the stem's top.
    const NOTE: [&str; 7] = ["..#.", "..##", "..#.", "..#.", "###.", "###.", ".#.."];
    for (shadow, color) in [(Point::new(1, 1), Rgb565::BLACK), (Point::zero(), WHITE)] {
        let pixels = NOTE.iter().enumerate().flat_map(|(y, row)| {
            (row.bytes().enumerate())
                .filter(|&(_, c)| c == b'#')
                .map(move |(x, _)| Pixel(top + shadow + Point::new(x as i32 - 2, y as i32), color))
        });
        d.draw_iter(pixels)?;
    }
    Ok(())
}

/// A small triangle pointing right (`down` false) or down, `tip` at its point.
pub fn arrow<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tip: Point,
    down: bool,
) -> Result<(), D::Error> {
    arrow_in(d, tip, down, WHITE)
}

/// Like [`arrow`], in `color`.
pub fn arrow_in<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tip: Point,
    down: bool,
    color: Rgb565,
) -> Result<(), D::Error> {
    let way = if down { Dir::Down } else { Dir::Right };
    arrow_to(d, tip, way, color)
}

/// Like [`arrow`], pointing left.
pub fn left_arrow<D: DrawTarget<Color = Rgb565>>(d: &mut D, tip: Point) -> Result<(), D::Error> {
    arrow_to(d, tip, Dir::Left, WHITE)
}

/// Like [`arrow_in`], pointing any `way`: a line across at the tip, and two
/// longer ones behind it.
fn arrow_to<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tip: Point,
    way: Dir,
    color: Rgb565,
) -> Result<(), D::Error> {
    for i in 0..3 {
        let (middle, long) = (tip - way.delta() * i, 2 * i as u32 + 1);
        let (across, size) = match way {
            Dir::Up | Dir::Down => (Point::new(i, 0), Size::new(long, 1)),
            Dir::Left | Dir::Right => (Point::new(0, i), Size::new(1, long)),
        };
        d.fill_solid(&Rectangle::new(middle - across, size), color)?;
    }
    Ok(())
}

/// "→" in the space of one character at text position `at`; the font has
/// no arrows.
pub fn right_arrow<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let mid = at + Point::new(0, 5);
    d.fill_solid(&Rectangle::new(mid, Size::new(5, 1)), color)?;
    for i in 1..3 {
        d.fill_solid(
            &Rectangle::new(mid + Point::new(4 - i, -i), Size::new(1, 1)),
            color,
        )?;
        d.fill_solid(
            &Rectangle::new(mid + Point::new(4 - i, i), Size::new(1, 1)),
            color,
        )?;
    }
    Ok(())
}

/// A small triangle centred on `at` saying there's more of a list above
/// (`up`) or below, on a patch of window so it shows on a divider too.
pub fn more<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point, up: bool) -> Result<(), D::Error> {
    d.fill_solid(
        &Rectangle::new(at - Point::new(5, 2), Size::new(11, 6)),
        FILL,
    )?;
    for row in 0..4 {
        let width = if up { 2 * row + 1 } else { 7 - 2 * row };
        let start = at + Point::new(-(width / 2), row - 1);
        d.fill_solid(&Rectangle::new(start, Size::new(width as u32, 1)), WHITE)?;
    }
    Ok(())
}

/// What a number turns into, see [`change`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum After {
    /// Nothing's said about it.
    Unsaid,
    /// This.
    Is(u16),
    /// Nobody knows: "?".
    Unknown,
}

/// "HP: 85", and what it'll be, "HP: 85 → 95", the new value green if it goes
/// up and red if down. In `width` pixels: without the space before the arrow
/// if there's no room for both, or without either.
pub fn change<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    (at, width): (Point, u32),
    label: &str,
    now: u16,
    after: After,
) -> Result<(), D::Error> {
    let column = |n: usize| Point::new(n as i32 * CHAR.width as i32, 0);
    let mut s = heapless::String::<8>::new();
    let mut n = 0;
    if !label.is_empty() {
        let _ = write!(s, "{label}:");
        text(d, &s, at, GREY)?;
        n = s.len() + 1;
        s.clear();
    }
    let _ = write!(s, "{now}");
    text(d, &s, at + column(n), WHITE)?;
    n += s.len();
    s.clear();
    let color = match after {
        After::Unsaid => return Ok(()),
        After::Is(after) => {
            let _ = write!(s, "{after}");
            match after.cmp(&now) {
                Ordering::Greater => GREEN,
                Ordering::Less => RED,
                Ordering::Equal => WHITE,
            }
        }
        After::Unknown => {
            let _ = s.push('?');
            WHITE
        }
    };
    let (before, behind) = spaces((width / CHAR.width) as usize, n + 1 + s.len());
    n += before;
    right_arrow(d, at + column(n), WHITE)?;
    text(d, &s, at + column(n + 1 + behind), color)
}

/// How many spaces go before and behind an arrow in a line of `room` letters,
/// all but them taking `taken`.
fn spaces(room: usize, taken: usize) -> (usize, usize) {
    match room.saturating_sub(taken) {
        0 => (0, 0),
        1 => (0, 1),
        _ => (1, 1),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use embedded_graphics::mock_display::MockDisplay;

    /// The cursor's over whoever it's by, if there's room on the screen, else
    /// on another side of them; by the part of them that shows.
    #[test]
    fn the_cursor_stays_on_screen() {
        let screen = Rectangle::new(Point::new(100, 200), Size::new(120, 120));
        let by = |x, y, side| {
            let body = Rectangle::new(screen.top_left + Point::new(x, y), Size::new_equal(side));
            let (way, tip) = beside(&body, &screen);
            (way, tip - screen.top_left)
        };
        assert_eq!(by(40, 40, 16), (Dir::Down, Point::new(47, 37)));
        assert_eq!(by(40, 7, 16).0, Dir::Down, "just");
        assert_eq!(by(40, 6, 16), (Dir::Right, Point::new(37, 13)));
        assert_eq!(by(0, 0, 16), (Dir::Left, Point::new(18, 7)));
        // A boss as wide as the screen; one half over its top.
        assert_eq!(by(2, 0, 116).0, Dir::Down, "nowhere: where it always is");
        assert_eq!(by(2, 0, 100), (Dir::Left, Point::new(104, 49)));
        assert_eq!(by(40, -20, 40), (Dir::Right, Point::new(37, 9)));
        let wide = Rectangle::new(screen.top_left, Size::new(120, 40));
        assert_eq!(beside(&wide, &screen).0, Dir::Up);
    }

    /// An arrow has a space on both sides, or only behind it, or none, as
    /// there's room.
    #[test]
    fn an_arrow_has_room() {
        // "HP: 85" and "→95".
        assert_eq!(spaces(20, 9), (1, 1));
        assert_eq!(spaces(11, 9), (1, 1));
        assert_eq!(spaces(10, 9), (0, 1));
        assert_eq!(spaces(9, 9), (0, 0));
        assert_eq!(spaces(5, 9), (0, 0));
    }

    /// How many there are is only said if it isn't one.
    #[test]
    fn one_goes_without_saying() {
        for (n, said) in [(0, "0"), (1, ""), (12, "12")] {
            assert_eq!(count(n), said);
        }
    }

    /// Lists go round from one end to the other, but not when the button
    /// is held down.
    #[test]
    fn lists_go_round() {
        let (up, down) = (
            crate::Buttons {
                up: true,
                ..Default::default()
            },
            crate::Buttons {
                down: true,
                ..Default::default()
            },
        );
        let held = |b: crate::Buttons| crate::Buttons { repeat: true, ..b };
        assert_eq!((step(0, up, 3), step(2, down, 3)), (2, 0));
        assert_eq!((step(0, held(up), 3), step(2, held(down), 3)), (0, 2));
        assert_eq!((step(1, up, 3), step(1, held(down), 3)), (0, 2));
        assert_eq!(step(0, down, 0), 0, "nothing in it");
    }

    /// Lit at the top of the list, at the bottom at its end; nothing for a
    /// list that all shows.
    #[test]
    fn a_scrollbar_follows_the_list() {
        let lit = |first, visible, total| {
            let mut d = MockDisplay::<Rgb565>::new();
            d.set_allow_overdraw(true);
            scrollbar(&mut d, 0, 0, 20, (first, visible, total)).unwrap();
            [0, 19].map(|y| d.get_pixel(Point::new(0, y)))
        };
        assert_eq!(lit(0, 4, 10), [Some(WHITE), Some(TRACK)]);
        assert_eq!(lit(6, 4, 10), [Some(TRACK), Some(WHITE)]);
        assert_eq!(lit(0, 4, 4), [None, None]);
    }
}
