//! The Card Case, opened from the bag: every kind of card in a grid, those
//! not found yet as "?", several of a kind as a pile. Under the grid, the
//! one with the cursor: its name, how many, and a line about it.

use core::fmt::Write;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

use crate::{
    Buttons,
    assets::{CARD_COUNT, CARDS},
    cards::{self, Placed, Side},
    menu::divider,
    ui::{self, CHAR, GREY, WHITE},
};

const COLUMNS: usize = 5;
/// A card and the gap after it.
const CELL: i32 = 22;
const CARD: u32 = 21;
/// Rows of cards shown at once.
const ROWS: usize = 3;

#[derive(Default)]
pub struct Case {
    /// Index into `CARDS`.
    cursor: usize,
    /// How long the card with the cursor has been, for the line about it.
    shown_ticks: u32,
}

impl Case {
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
        ui::text(d, "Card Case", Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<12>::new();
        let found = cards.iter().filter(|&&n| n > 0).count();
        let _ = write!(s, "{found}/{CARD_COUNT}");
        ui::text_right(d, &s, Point::new(right, top), GREY)?;
        divider(d, area, top + 12)?;

        let grid_top = top + 16;
        let width = COLUMNS as i32 * CELL - 1;
        let grid_left = area.top_left.x + (area.size.width as i32 - width) / 2;
        let row = self.cursor / COLUMNS;
        let first = row.saturating_sub(ROWS - 1);
        for (i, &count) in cards
            .iter()
            .enumerate()
            .skip(first * COLUMNS)
            .take(ROWS * COLUMNS)
        {
            let (column, row) = ((i % COLUMNS) as i32, (i / COLUMNS - first) as i32);
            let at = Point::new(grid_left + column * CELL, grid_top + row * CELL);
            draw_pile(d, i, count, at)?;
        }
        let at = Point::new(
            grid_left + (self.cursor % COLUMNS) as i32 * CELL,
            grid_top + (row - first) as i32 * CELL,
        );
        let cursor = Rectangle::new(at - Point::new(1, 1), Size::new(CARD + 2, CARD + 2));
        cursor
            .into_styled(PrimitiveStyle::with_stroke(WHITE, 1))
            .draw(d)?;

        let middle = area.center().x;
        let bottom = grid_top + ROWS as i32 * CELL + 1;
        divider(d, area, bottom)?;
        if first > 0 {
            ui::more(d, Point::new(middle, top + 12), true)?;
        }
        if (first + ROWS) * COLUMNS < CARD_COUNT {
            ui::more(d, Point::new(middle, bottom), false)?;
        }
        let line = CHAR.height as i32;
        let (name, about) = match cards[self.cursor] {
            0 => ("?", "Not found yet."),
            n => {
                s.clear();
                let _ = write!(s, "x{n}");
                ui::text_right(d, &s, Point::new(right, bottom + 3), WHITE)?;
                (CARDS[self.cursor].name, CARDS[self.cursor].about)
            }
        };
        ui::text(d, name, Point::new(left, bottom + 3), WHITE)?;
        let width = (right - left) as u32;
        ui::marquee(
            d,
            about,
            Point::new(left, bottom + 3 + line),
            width,
            self.shown_ticks,
        )
    }
}

/// `count` of card `card` at `at`: one, a pile with the edge of another
/// behind, or a "?" for none.
fn draw_pile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: usize,
    count: u8,
    at: Point,
) -> Result<(), D::Error> {
    let face = Placed::of(card, Side::You);
    match count {
        0 => cards::draw_unknown(d, at, CARD),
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
