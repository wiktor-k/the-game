//! The Cards (the `card-case` item), opened from the bag: every kind of card in a grid, those
//! not found yet as silhouettes, several of a kind as a pile. Under the grid, the
//! one with the cursor: its name, how many, and a line about it.

use core::fmt::Write;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

use crate::{
    Buttons,
    assets::{CARD_COUNT, CARDS, ITEMS, SCALE, Sfx},
    cards::{self, Placed, Side},
    items,
    menu::divider,
    scaled::Dim,
    ui::{self, CHAR, GREY, WHITE},
};

const COLUMNS: usize = 5;
/// A card and the gap after it.
const CELL: i32 = 20;
const CARD: u32 = 19;
/// Rows of cards shown at once, and how much of the next one shows under
/// them, faded, as in the item lists.
const ROWS: usize = 3;
const PEEK: i32 = 6;
/// The grid's height: the rows and what shows of the next.
pub const HEIGHT: i32 = ROWS as i32 * CELL + PEEK;

/// The grid of cards and its cursor, for the Cards and for picking a
/// hand.
#[derive(Default)]
pub struct Grid {
    /// Index into `CARDS`.
    pub cursor: usize,
    /// How long the card with the cursor has been, for the line about it.
    shown_ticks: u32,
}

impl Grid {
    /// Moves the cursor around the grid; whether it moved.
    pub fn update(&mut self, pressed: Buttons) -> bool {
        let before = self.cursor;
        let last = CARD_COUNT - 1;
        if pressed.left {
            self.cursor = self.cursor.saturating_sub(1);
        }
        if pressed.right {
            self.cursor = (self.cursor + 1).min(last);
        }
        if pressed.up {
            self.cursor = self.cursor.checked_sub(COLUMNS).unwrap_or(self.cursor);
        }
        if pressed.down {
            self.cursor = (self.cursor + COLUMNS).min(last);
        }
        let moved = self.cursor != before;
        self.shown_ticks = if moved {
            0
        } else {
            self.shown_ticks.wrapping_add(1)
        };
        moved
    }

    /// The rows that fit, centred in `area` from `top`: `left` of each card
    /// to use, those with none left of the `owned` dimmed. The more
    /// triangles go on `above` and on the bottom edge, returned.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        top: i32,
        above: i32,
        owned: &[u8],
        left: &[u8],
    ) -> Result<i32, D::Error> {
        let width = COLUMNS as i32 * CELL - 1;
        let grid_left = area.top_left.x + (area.size.width as i32 - width) / 2;
        let row = self.cursor / COLUMNS;
        let first = row.saturating_sub(ROWS - 1);
        let at = |i: usize| {
            let (column, row) = ((i % COLUMNS) as i32, (i / COLUMNS - first) as i32);
            Point::new(grid_left + column * CELL, top + row * CELL)
        };
        for i in (first * COLUMNS..CARD_COUNT).take(ROWS * COLUMNS) {
            draw_cell(d, i, owned[i], left[i], at(i), 8)?;
        }
        // What fits of the next row, faded.
        let below = Rectangle::new(
            Point::new(area.top_left.x, top + ROWS as i32 * CELL),
            Size::new(area.size.width, PEEK as u32),
        );
        for i in ((first + ROWS) * COLUMNS..CARD_COUNT).take(COLUMNS) {
            draw_cell(&mut d.clipped(&below), i, owned[i], left[i], at(i), 4)?;
        }
        let at = Point::new(
            grid_left + (self.cursor % COLUMNS) as i32 * CELL,
            top + (row - first) as i32 * CELL,
        );
        let cursor = Rectangle::new(at - Point::new(1, 1), Size::new(CARD + 2, CARD + 2));
        cursor
            .into_styled(PrimitiveStyle::with_stroke(WHITE, 1))
            .draw(d)?;
        let middle = area.center().x;
        let bottom = top + HEIGHT + 1;
        if first > 0 {
            ui::more(d, Point::new(middle, above), true)?;
        }
        if (first + ROWS) * COLUMNS < CARD_COUNT {
            ui::more(d, Point::new(middle, bottom), false)?;
        }
        let rows = CARD_COUNT.div_ceil(COLUMNS);
        let x = grid_left + width + 2;
        ui::scrollbar(d, x, top, (ROWS as i32 * CELL) as u32, (first, ROWS, rows))?;
        Ok(bottom)
    }

    /// A line about the card with the cursor, at `at`, scrolling if it's
    /// wider than `width`.
    pub fn draw_about<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        owned: &[u8],
        at: Point,
        width: u32,
    ) -> Result<(), D::Error> {
        let about = match owned[self.cursor] {
            0 => "Not found yet.",
            _ => CARDS[self.cursor].about,
        };
        ui::marquee(d, about, at, width, self.shown_ticks, WHITE)
    }
}

/// The name of the card with the cursor, "?" if none were found, and on the
/// right `count` like "x2", from `left` to `right` at `y`.
pub fn draw_name<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: usize,
    found: bool,
    count: u8,
    (left, right, y): (i32, i32, i32),
) -> Result<(), D::Error> {
    if !found {
        return ui::text(d, "?", Point::new(left, y), WHITE);
    }
    ui::text(d, CARDS[card].name, Point::new(left, y), WHITE)?;
    let mut s = heapless::String::<4>::new();
    let _ = write!(s, "x{count}");
    ui::text_right(d, &s, Point::new(right, y), WHITE)
}

/// The Cards, opened from the bag.
#[derive(Default)]
pub struct Case {
    grid: Grid,
}

impl Case {
    /// Moves the cursor around the grid; whether it moved.
    pub fn update(&mut self, pressed: Buttons) -> bool {
        self.grid.update(pressed)
    }

    /// Fills `area`, a window, with how many of each card there are in
    /// `cards`.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        cards: &[u8],
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;
        ui::text(d, "Cards", Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<12>::new();
        let found = cards.iter().filter(|&&n| n > 0).count();
        let _ = write!(s, "{found}/{CARD_COUNT}");
        ui::text_right(d, &s, Point::new(right, top), GREY)?;
        divider(d, area, top + 12)?;
        divider(d, area, top + 16 + HEIGHT + 1)?;
        let bottom = self.grid.draw(d, area, top + 16, top + 12, cards, cards)?;
        let card = self.grid.cursor;
        draw_name(
            d,
            card,
            cards[card] > 0,
            cards[card],
            (left, right, bottom + 3),
        )?;
        let at = Point::new(left, bottom + 3 + CHAR.height as i32);
        self.grid.draw_about(d, cards, at, (right - left) as u32)
    }
}

/// The Cards opened to give cards away for Scales, a card's strength each,
/// one at a time, asked first; never the last of a kind, and only while
/// the Scales fit in the bag.
#[derive(Default)]
pub struct Giving {
    pub(crate) grid: Grid,
    /// Asking whether to give the card with the cursor, the arrow on Yes
    /// if so.
    asking: Option<bool>,
    /// What was given last, or why not, under the grid until the cursor
    /// moves.
    said: heapless::String<24>,
}

impl Giving {
    /// A tick with the buttons newly `pressed`, giving from `cards` for
    /// `scales`: whether it's closed now, and a sound.
    pub fn update(
        &mut self,
        pressed: Buttons,
        cards: &mut [u8],
        scales: &mut u8,
    ) -> (bool, Option<Sfx>) {
        let card = self.grid.cursor;
        if let Some(yes) = &mut self.asking {
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => (false, Some(Sfx::Cursor)),
                ui::Answer::No => {
                    self.asking = None;
                    (false, Some(Sfx::Close))
                }
                ui::Answer::Yes => {
                    self.asking = None;
                    let strength = CARDS[card].strength;
                    cards[card] -= 1;
                    items::add(scales, strength);
                    self.said.clear();
                    let _ = write!(self.said, "Got {strength} Scales.");
                    (false, Some(Sfx::Coin))
                }
                ui::Answer::Waiting => (false, None),
            };
        }
        if pressed.b {
            return (true, Some(Sfx::Close));
        }
        if pressed.a {
            // The last one, or worth nothing, or more Scales than fit.
            let why = match cards[card] {
                0 => "",
                1 => "Keep the last one.",
                _ if CARDS[card].strength == 0 => "",
                _ if *scales + CARDS[card].strength > items::MAX_COUNT => "No room for more.",
                _ => {
                    self.asking = Some(false);
                    return (false, Some(Sfx::Open));
                }
            };
            self.said.clear();
            let _ = self.said.push_str(why);
            return (false, Some(Sfx::Denied));
        }
        if self.grid.update(pressed) {
            self.said.clear();
            return (false, Some(Sfx::Cursor));
        }
        (false, None)
    }

    /// Fills `area`, a window: the Scales on top, the grid, the card with
    /// the cursor, and the question.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        cards: &[u8],
        scales: u8,
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;
        ui::text(d, "Give cards", Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<12>::new();
        let _ = write!(s, "{scales}");
        ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        let icon = ITEMS[SCALE].icon;
        let icon_x = right - (s.len() as u32 * CHAR.width + 2 + icon.size().width) as i32;
        icon.draw_all(d, Point::new(icon_x, top + 2))?;
        divider(d, area, top + 12)?;
        divider(d, area, top + 16 + HEIGHT + 1)?;
        // The last of a kind is kept: dimmed.
        let spare: [u8; CARD_COUNT] = core::array::from_fn(|c| cards[c].saturating_sub(1));
        let bottom = self.grid.draw(d, area, top + 16, top + 12, cards, &spare)?;
        let card = self.grid.cursor;
        let found = cards[card] > 0;
        draw_name(d, card, found, cards[card], (left, right, bottom + 3))?;
        let at = Point::new(left, bottom + 3 + CHAR.height as i32);
        if !self.said.is_empty() {
            ui::text(d, &self.said, at, WHITE)?;
        } else if cards[card] == 1 {
            ui::text(d, "The last one", at, GREY)?;
        } else if found {
            s.clear();
            let _ = write!(s, "Worth {}", CARDS[card].strength);
            ui::text(d, &s, at, GREY)?;
        }
        if let Some(yes) = self.asking {
            let mut question = heapless::String::<24>::new();
            let _ = write!(question, "Give {}?", CARDS[card].name);
            ui::question(d, &question, area.center(), yes)?;
        }
        Ok(())
    }
}

/// Card `card` in the grid at `at`, `light` eighths bright: `left` of the
/// `owned`, dimmed with none left.
fn draw_cell<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: usize,
    owned: u8,
    left: u8,
    at: Point,
    light: u8,
) -> Result<(), D::Error> {
    let (count, light) = match (owned, left) {
        (0, _) => (0, light),
        (_, 0) => (1, light.min(ui::POPUP_LIGHT)),
        (_, n) => (n, light),
    };
    draw_pile(&mut Dim { inner: d, light }, card, count, at)
}

/// `count` of card `card` at `at`: one, a pile with the edge of another
/// behind, or its silhouette for none.
fn draw_pile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: usize,
    count: u8,
    at: Point,
) -> Result<(), D::Error> {
    let face = Placed::of(card, Side::You);
    match count {
        0 => cards::draw_unknown(d, card, at, CARD),
        1 => cards::draw_face(d, face, at, CARD),
        _ => {
            let behind = Rectangle::new(at + Point::new(2, 2), Size::new(CARD - 1, CARD - 1));
            d.fill_solid(&behind, cards::INK)?;
            let edge = CARD as i32 - 1;
            let side = Size::new(1, CARD - 4);
            d.fill_solid(
                &Rectangle::new(at + Point::new(edge, 3), side),
                cards::YOURS,
            )?;
            let bottom = Size::new(CARD - 4, 1);
            d.fill_solid(
                &Rectangle::new(at + Point::new(3, edge), bottom),
                cards::YOURS,
            )?;
            cards::draw_face(d, face, at, CARD - 1)
        }
    }
}
