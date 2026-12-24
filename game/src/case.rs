//! The Cards (the `card-case` item), opened from the bag: every kind of card in a grid, those
//! not found yet as silhouettes, several of a kind as a pile. Under the grid, the
//! one with the cursor: its name, how many, and a line about it.

mod calling;

pub use calling::{Calling, Pick};

use core::fmt::Write;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

use crate::{
    Buttons,
    assets::{CARD_COUNT, CARD_ROW, CARDS, ITEMS, SCALE, Sfx},
    cards::{self, Card, Collection, Placed, Side},
    items,
    menu::divider,
    scaled::Dim,
    ui::{self, CHAR, GREY, WHITE},
    unseen::Unseen,
};

/// A row of `cards.lisp`.
const COLUMNS: usize = CARD_ROW;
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

    /// The rows that fit, centred in `area` from `top`, each kind shown
    /// as `best` has it, else the best `owned`: `left` of each card to
    /// use, those with none left dimmed. The more triangles go on `above`
    /// and on the bottom edge, returned.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        (top, above): (i32, i32),
        owned: &Collection,
        left: &[u8],
        best: impl Fn(usize) -> Option<Card>,
        star: impl Fn(usize) -> Option<ui::Star>,
    ) -> Result<i32, D::Error> {
        let counts = owned.counts();
        let face = |i: usize| {
            (best(i).or(owned.best(i)))
                .unwrap_or(Card::plain(i))
                .placed(Side::You, Placed::NONE)
        };
        let width = COLUMNS as i32 * CELL - 1;
        let grid_left = area.top_left.x + (area.size.width as i32 - width) / 2;
        let row = self.cursor / COLUMNS;
        let first = row.saturating_sub(ROWS - 1);
        let at = |i: usize| {
            let (column, row) = ((i % COLUMNS) as i32, (i / COLUMNS - first) as i32);
            Point::new(grid_left + column * CELL, top + row * CELL)
        };
        for i in (first * COLUMNS..CARD_COUNT).take(ROWS * COLUMNS) {
            draw_cell(d, face(i), counts[i], left[i], at(i), 8)?;
            if let Some(star) = star(i) {
                ui::star(d, at(i) + Point::new(CARD as i32 - 2, 1), star)?;
            }
        }
        // What fits of the next row, faded.
        let below = Rectangle::new(
            Point::new(area.top_left.x, top + ROWS as i32 * CELL),
            Size::new(area.size.width, PEEK as u32),
        );
        for i in ((first + ROWS) * COLUMNS..CARD_COUNT).take(COLUMNS) {
            draw_cell(
                &mut d.clipped(&below),
                face(i),
                counts[i],
                left[i],
                at(i),
                4,
            )?;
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
    /// Browsing the cards of the kind with the cursor, best first: which.
    which: Option<usize>,
}

impl Case {
    /// The Cards opened on a `card`'s kind, index into `CARDS`.
    pub fn at(card: usize) -> Self {
        let grid = Grid {
            cursor: card,
            ..Grid::default()
        };
        Self { grid, which: None }
    }

    /// The kind with the cursor, index into `CARDS`.
    pub fn card(&self) -> usize {
        self.grid.cursor
    }

    /// Whether the cards of a kind are being browsed: B goes back to the
    /// grid then, not out.
    pub fn browsing(&self) -> bool {
        self.which.is_some()
    }

    /// A tick: the cursor around the grid; A on a kind the player has
    /// more than one of shows them, best first, left and right going along
    /// them, A or B back. A sound for what happened.
    pub fn update(&mut self, pressed: Buttons, owned: &Collection) -> Option<Sfx> {
        let card = self.grid.cursor;
        let copies = owned.of(card).len();
        if let Some(at) = self.which {
            if pressed.a || pressed.b {
                self.which = None;
                return Some(Sfx::Close);
            }
            let to = match () {
                _ if pressed.left => at.saturating_sub(1),
                _ if pressed.right => (at + 1).min(copies - 1),
                _ => at,
            };
            self.which = Some(to);
            return (to != at).then_some(Sfx::Cursor);
        }
        if pressed.a && copies > 1 {
            self.which = Some(0);
            return Some(Sfx::Open);
        }
        self.grid.update(pressed).then_some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with how many of each card there are in
    /// `owned`, the best of each.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        owned: &Collection,
        unseen: &Unseen,
    ) -> Result<(), D::Error> {
        let cards = &owned.counts();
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
        let bottom = self.grid.draw(
            d,
            area,
            (top + 16, top + 12),
            owned,
            cards,
            |_| None,
            |c| unseen.card(c),
        )?;
        let card = self.grid.cursor;
        draw_name(
            d,
            card,
            cards[card] > 0,
            cards[card],
            (left, right, bottom + 3),
        )?;
        let at = Point::new(left, bottom + 3 + CHAR.height as i32);
        self.grid.draw_about(d, cards, at, (right - left) as u32)?;
        if let Some(at) = self.which {
            draw_copies(d, owned, card, &owned.of(card), at)?;
        }
        Ok(())
    }
}

/// The player's `copies` of `card` side by side, in a window over the
/// grid, best first, five at a time, the one at `at` framed and its level
/// on top; arrows for more on either side.
pub fn draw_copies<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    owned: &Collection,
    card: usize,
    copies: &[u8],
    at: usize,
) -> Result<(), D::Error> {
    const SHOWN: usize = 5;
    let first = at.saturating_sub(SHOWN - 1);
    let area = Rectangle::new(Point::new(4, 22), Size::new(112, 46));
    ui::window(d, &area)?;
    let top = area.top_left.y + 4;
    ui::text(d, CARDS[card].name, Point::new(10, top), WHITE)?;
    let shown = copies.len().min(SHOWN);
    // Side by side, a pixel apart, centred.
    let step = HELD as i32 + 1;
    let spot = |k: usize| {
        Point::new(
            60 - (shown as i32 * step - 1) / 2 + k as i32 * step,
            top + 15,
        )
    };
    for (k, &i) in copies.iter().enumerate().skip(first).take(SHOWN) {
        let spot = spot(k - first);
        let face = owned.all[usize::from(i)].placed(Side::You, i);
        cards::draw_face(d, face, spot, HELD)?;
        if k == at {
            let mut level = heapless::String::<8>::new();
            let _ = write!(level, "Lv {}", face.level());
            ui::text_right(d, &level, Point::new(110, top), GREY)?;
        }
    }
    // The frame round the one chosen, over its neighbours' edges.
    let spot = spot(at - first);
    let frame = Rectangle::new(spot - Point::new(2, 2), Size::new(HELD + 4, HELD + 4));
    frame
        .into_styled(PrimitiveStyle::with_stroke(WHITE, 1))
        .draw(d)?;
    let middle = top + 15 + HELD as i32 / 2;
    if first > 0 {
        ui::left_arrow(d, Point::new(7, middle))?;
    }
    if first + SHOWN < copies.len() {
        ui::arrow(d, Point::new(112, middle), false)?;
    }
    Ok(())
}

/// How big a card is drawn when held, picked or browsed.
pub const HELD: u32 = 18;

/// The Cards opened to give cards away for Scales, one at a time, asked
/// first; never the last of a kind, and only while the Scales fit in the
/// bag. A card is worth its strength, its kind's and a point for each
/// level: A on a kind shows its copies, best first, to choose which goes.
///
/// Or, with more cards than the player keeps, to set some free: it won't
/// close till the rest fit. What they're worth is kept, for the snake to
/// pay (`(pay-freed)`).
#[derive(Default)]
pub struct Giving {
    pub(crate) grid: Grid,
    /// Setting them free.
    free: bool,
    /// Choosing which of the kind with the cursor to give: the copy, best
    /// first.
    which: Option<usize>,
    /// Asking whether to give the copy chosen, the arrow on Yes if so.
    asking: Option<bool>,
    /// What was given last, or why not, under the grid until the cursor
    /// moves.
    said: heapless::String<24>,
}

/// What card `i` of `cards` is worth in Scales: its strength, its kind's
/// and a point for each level.
pub fn worth(cards: &Collection, i: u8) -> u8 {
    cards.all[usize::from(i)].strength()
}

impl Giving {
    /// To set cards free, on a `card`'s kind, index into `CARDS`.
    pub fn free(card: usize) -> Self {
        let grid = Grid {
            cursor: card,
            ..Grid::default()
        };
        Self {
            grid,
            free: true,
            ..Self::default()
        }
    }

    /// Which of a kind's copies has the cursor, while they're up to
    /// choose which to give.
    pub fn which(&self) -> Option<usize> {
        self.which
    }

    /// A tick with the buttons newly `pressed`, giving from `cards` for
    /// `scales`: whether it's closed now, and a sound.
    pub fn update(
        &mut self,
        pressed: Buttons,
        cards: &mut Collection,
        scales: &mut u8,
    ) -> (bool, Option<Sfx>) {
        let card = self.grid.cursor;
        let copies = cards.of(card);
        if let Some(yes) = &mut self.asking {
            let at = self.which.unwrap_or(0).min(copies.len().saturating_sub(1));
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => (false, Some(Sfx::Cursor)),
                ui::Answer::No => {
                    self.asking = None;
                    (false, Some(Sfx::Close))
                }
                ui::Answer::Yes => {
                    let i = copies[at];
                    let gain = worth(cards, i);
                    cards.remove(usize::from(i));
                    if self.free {
                        cards.freed = cards.freed.saturating_add(gain);
                        (self.asking, self.which) = (None, None);
                        return (!cards.too_many(), Some(Sfx::Bird));
                    }
                    // It was checked that they fit.
                    *scales = scales.saturating_add(gain);
                    (self.asking, self.which) = (None, None);
                    self.said.clear();
                    let _ = write!(self.said, "Got {gain} Scales.");
                    (false, Some(Sfx::Coin))
                }
                ui::Answer::Waiting => (false, None),
            };
        }
        if let Some(at) = self.which {
            if pressed.b {
                self.which = None;
                return (false, Some(Sfx::Close));
            }
            if pressed.a {
                let gain = worth(cards, copies[at]);
                if !self.free && gain > ITEMS[SCALE].most.saturating_sub(*scales) {
                    self.said.clear();
                    let _ = self.said.push_str("No room for more.");
                    self.which = None;
                    return (false, Some(Sfx::Denied));
                }
                self.asking = Some(false);
                return (false, Some(Sfx::Open));
            }
            let to = match () {
                _ if pressed.left => at.saturating_sub(1),
                _ if pressed.right => (at + 1).min(copies.len() - 1),
                _ => at,
            };
            self.which = Some(to);
            return (false, (to != at).then_some(Sfx::Cursor));
        }
        if pressed.b {
            return match self.free {
                true => (false, Some(Sfx::Denied)),
                false => (true, Some(Sfx::Close)),
            };
        }
        if pressed.a {
            // The last one, or worth nothing.
            let why = match copies.len() {
                0 => "",
                1 => "Keep the last one.",
                _ if !self.free && worth(cards, copies[copies.len() - 1]) == 0 => "",
                // The worst first: what's given most often.
                n => {
                    self.which = Some(n - 1);
                    self.said.clear();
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

    /// Fills `area`, a window: the Scales on top, or how many cards there
    /// are of those the player keeps, the grid, the card with the cursor,
    /// the copies to choose from, and the question.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        owned: &Collection,
        scales: u8,
    ) -> Result<(), D::Error> {
        let counts = &owned.counts();
        ui::window(d, area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;
        let title = if self.free {
            "Cards full"
        } else {
            "Give cards"
        };
        ui::text(d, title, Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<12>::new();
        let _ = match self.free {
            true => write!(s, "{}/{}", owned.total(), cards::KEPT),
            false => write!(s, "{scales}"),
        };
        ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        if !self.free {
            let icon = ITEMS[SCALE].icon;
            let icon_x = right - (s.len() as u32 * CHAR.width + 2 + icon.size().width) as i32;
            icon.draw_all(d, Point::new(icon_x, top + 2))?;
        }
        divider(d, area, top + 12)?;
        divider(d, area, top + 16 + HEIGHT + 1)?;
        // The last of a kind is kept: dimmed.
        let spare: [u8; CARD_COUNT] = core::array::from_fn(|c| counts[c].saturating_sub(1));
        let bottom = self.grid.draw(
            d,
            area,
            (top + 16, top + 12),
            owned,
            &spare,
            |_| None,
            |_| None,
        )?;
        let card = self.grid.cursor;
        let found = counts[card] > 0;
        draw_name(d, card, found, counts[card], (left, right, bottom + 3))?;
        let at = Point::new(left, bottom + 3 + CHAR.height as i32);
        let copies = owned.of(card);
        let shown = self.which.unwrap_or(copies.len().saturating_sub(1));
        if !self.said.is_empty() {
            ui::text(d, &self.said, at, WHITE)?;
        } else if counts[card] == 1 {
            ui::text(d, "The last one", at, GREY)?;
        } else if self.free {
            ui::text(d, "Set one free", at, GREY)?;
        } else if let Some(&i) = copies.get(shown) {
            s.clear();
            let _ = write!(s, "Worth {}", worth(owned, i));
            ui::text(d, &s, at, GREY)?;
        }
        if let Some(which) = self.which {
            draw_copies(d, owned, card, &copies, which)?;
        }
        if let Some(yes) = self.asking {
            let mut question = heapless::String::<32>::new();
            let name = CARDS[card].name;
            let _ = match self.free {
                true => write!(question, "Set {name} free?"),
                false => write!(question, "Give {name} for {}?", worth(owned, copies[shown])),
            };
            ui::question(d, &question, area.center(), yes)?;
        }
        Ok(())
    }
}

/// What [`Redeeming::update`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Open,
    Closed,
    /// This card was redeemed: its price is to be paid.
    Redeemed(usize),
}

/// Card★: cards redeemed for their two items, one at a time, asked first:
/// Yes the answer at first, No for a card that's one of a kind.
#[derive(Default)]
pub struct Redeeming {
    pub(crate) grid: Grid,
    /// Asking whether to redeem the card with the cursor, the arrow on
    /// Yes if so.
    asking: Option<bool>,
    /// What was got last, or why not, under the grid until the cursor
    /// moves.
    said: heapless::String<40>,
}

impl Redeeming {
    /// A tick with the buttons newly `pressed`, redeeming from `cards`
    /// into `inventory` if the caster `affords` it.
    pub fn update(
        &mut self,
        pressed: Buttons,
        cards: &mut Collection,
        inventory: &mut [u8],
        affords: bool,
    ) -> (Step, Option<Sfx>) {
        let card = self.grid.cursor;
        if let Some(yes) = &mut self.asking {
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => (Step::Open, Some(Sfx::Cursor)),
                ui::Answer::No => {
                    self.asking = None;
                    (Step::Open, Some(Sfx::Close))
                }
                ui::Answer::Yes => {
                    self.asking = None;
                    cards.take_worst(card);
                    for item in CARDS[card].becomes {
                        items::add(inventory, item.into(), 1);
                    }
                    self.said.clear();
                    let _ = write!(self.said, "Got {}.", yields(card));
                    self.grid.shown_ticks = 0;
                    (Step::Redeemed(card), Some(Sfx::Item))
                }
                ui::Answer::Waiting => (Step::Open, None),
            };
        }
        if pressed.b {
            return (Step::Closed, Some(Sfx::Close));
        }
        if pressed.a {
            let becomes = CARDS[card].becomes;
            let fits = |&item: &u16| {
                let n = becomes.iter().filter(|&&i| i == item).count() as u8;
                let item = usize::from(item);
                n <= ITEMS[item].most.saturating_sub(inventory[item])
            };
            let why = match () {
                _ if cards.count(card) == 0 => "",
                _ if !affords => "Not enough MP.",
                _ if !becomes.iter().all(fits) => "No room for more.",
                _ => {
                    self.asking = Some(!CARDS[card].unique);
                    return (Step::Open, Some(Sfx::Open));
                }
            };
            self.said.clear();
            let _ = self.said.push_str(why);
            self.grid.shown_ticks = 0;
            return (Step::Open, Some(Sfx::Denied));
        }
        if self.grid.update(pressed) {
            self.said.clear();
            return (Step::Open, Some(Sfx::Cursor));
        }
        (Step::Open, None)
    }

    /// Fills `area`, a window: the caster's `mp` on top, the grid, the card
    /// with the cursor and what it's redeemed for, and the question.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        owned: &Collection,
        mp: u16,
    ) -> Result<(), D::Error> {
        let cards = &owned.counts();
        ui::window(d, area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;
        ui::text(d, "Redeem", Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<12>::new();
        let _ = write!(s, "{mp} MP");
        ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        divider(d, area, top + 12)?;
        divider(d, area, top + 16 + HEIGHT + 1)?;
        let bottom = self.grid.draw(
            d,
            area,
            (top + 16, top + 12),
            owned,
            cards,
            |_| None,
            |_| None,
        )?;
        let card = self.grid.cursor;
        let found = cards[card] > 0;
        draw_name(d, card, found, cards[card], (left, right, bottom + 3))?;
        let at = Point::new(left, bottom + 3 + CHAR.height as i32);
        let (width, ticks) = ((right - left) as u32, self.grid.shown_ticks);
        if !self.said.is_empty() {
            ui::marquee(d, &self.said, at, width, ticks, WHITE)?;
        } else if found {
            ui::marquee(d, &yields(card), at, width, ticks, GREY)?;
        }
        if let Some(yes) = self.asking {
            // "Redeem Slime / for Onigiri / and Apple?", narrow enough for
            // the screen: "Redeem it" for a long name.
            let [a, b] = CARDS[card]
                .becomes
                .map(|item| ITEMS[usize::from(item)].name);
            let name = CARDS[card].name;
            let mut lines: [heapless::String<24>; 3] = Default::default();
            let _ = match name.len() <= 10 {
                true => write!(lines[0], "Redeem {name}"),
                false => write!(lines[0], "Redeem it"),
            };
            let _ = match a == b {
                true => write!(lines[1], "for {a} x2?"),
                false => write!(lines[1], "for {a}").and(write!(lines[2], "and {b}?")),
            };
            let mut asked: heapless::Vec<&str, 7> = lines
                .iter()
                .map(|line| line.as_str())
                .filter(|line| !line.is_empty())
                .collect();
            if CARDS[card].unique {
                let _ =
                    asked.extend_from_slice(&["", "One of a kind:", "it may be gone", "for good."]);
            }
            ui::ask(d, &asked, 0, ["Yes", "No"], area.center(), yes)?;
        }
        Ok(())
    }
}

/// What card `card` is redeemed for: "Apple x2", or "Onigiri and Apple".
pub fn yields(card: usize) -> heapless::String<40> {
    let [a, b] = CARDS[card]
        .becomes
        .map(|item| ITEMS[usize::from(item)].name);
    let mut s = heapless::String::new();
    let _ = match a == b {
        true => write!(s, "{a} x2"),
        false => write!(s, "{a} and {b}"),
    };
    s
}

/// A card, `face`, in the grid at `at`, `light` eighths bright: `left` of the
/// `owned`, dimmed with none left.
fn draw_cell<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    face: Placed,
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
    draw_pile(&mut Dim { inner: d, light }, face, count, at)
}

/// `count` of a card, `face`, at `at`: one, a pile with the edge of another
/// behind, or its silhouette for none.
fn draw_pile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    face: Placed,
    count: u8,
    at: Point,
) -> Result<(), D::Error> {
    match count {
        0 => cards::draw_unknown(d, usize::from(face.card), at, CARD),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{CARD_IDS, ITEM_COUNT, ITEM_IDS};

    fn card(id: &str) -> usize {
        let id = format!("{id}-card");
        CARD_IDS.iter().position(|&c| c == id).unwrap()
    }

    fn item(id: &str) -> usize {
        ITEM_IDS.iter().position(|&i| i == id).unwrap()
    }

    const A: Buttons = Buttons { a: true, ..NONE };
    const DOWN: Buttons = Buttons { down: true, ..NONE };
    const NONE: Buttons = crate::battle_tests::PRESS_NONE;

    /// Two of the same folded: "Apple x2".
    #[test]
    fn what_cards_yield() {
        let is_twice = |c: &usize| CARDS[*c].becomes[0] == CARDS[*c].becomes[1];
        let (twice, two): (Vec<_>, Vec<_>) = (0..CARD_COUNT).partition(is_twice);
        let names = |c: usize| CARDS[c].becomes.map(|i| ITEMS[usize::from(i)].name);
        let [a, _] = names(twice[0]);
        assert_eq!(yields(twice[0]), format!("{a} x2").as_str());
        let [a, b] = names(two[0]);
        assert_eq!(yields(two[0]), format!("{a} and {b}").as_str());
    }

    /// A asks, Yes to begin with; Yes takes the card for its two items.
    /// One of a kind: No to begin with. Not without the MP, nor with no
    /// room in the bag.
    #[test]
    fn redeeming() {
        let (mut cards, mut inventory) = (Collection::default(), [0; ITEM_COUNT]);
        let (slime, rin) = (card("slime"), card("rin"));
        cards.add(Card::plain(slime));
        cards.add(Card::plain(rin));
        let mut redeeming = Redeeming::default();
        let mut press = |r: &mut Redeeming, pressed, cards: &mut Collection, affords| {
            r.update(pressed, cards, &mut inventory, affords).0
        };
        redeeming.grid.cursor = slime;
        press(&mut redeeming, A, &mut cards, false);
        assert_eq!(redeeming.said, "Not enough MP.");
        press(&mut redeeming, A, &mut cards, true);
        assert_eq!(redeeming.asking, Some(true));
        assert_eq!(
            press(&mut redeeming, A, &mut cards, true),
            Step::Redeemed(slime)
        );
        assert_eq!(cards.count(slime), 0);
        assert_eq!(redeeming.said, format!("Got {}.", yields(slime)).as_str());
        // Rin: A twice only says No.
        redeeming.grid.cursor = rin;
        press(&mut redeeming, A, &mut cards, true);
        assert_eq!(redeeming.asking, Some(false));
        assert_eq!(press(&mut redeeming, A, &mut cards, true), Step::Open);
        assert_eq!(cards.count(rin), 1);
        press(&mut redeeming, A, &mut cards, true);
        press(&mut redeeming, DOWN, &mut cards, true);
        assert_eq!(
            press(&mut redeeming, A, &mut cards, true),
            Step::Redeemed(rin)
        );
        drop(press);
        let (onigiri, fang) = (item("onigiri"), item("night-fang"));
        assert_eq!((inventory[onigiri], inventory[fang]), (1, 1));
        // A full bag.
        cards.add(Card::plain(slime));
        inventory[onigiri] = ITEMS[onigiri].most;
        redeeming.grid.cursor = slime;
        redeeming.update(A, &mut cards, &mut inventory, true);
        assert_eq!(redeeming.said, "No room for more.");
    }
}
