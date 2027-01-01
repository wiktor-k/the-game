//! Text box. It doesn't stop the game: the player keeps walking while it's
//! open, and walking away closes it. A question shows its choices below its
//! text, in the same box, once that's shown; then the joystick picks one.
//! For a code, a row of keys in it fills with the buttons pressed; for money,
//! or so many of an item, the joystick changes an amount.

use core::fmt::Write;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, PrimitiveStyleBuilder, Rectangle, RoundedRectangle},
};

use defs::{BOX_LINES, MAX_CHOICES, MAX_CODE, PAGE_COLUMNS, PAGE_LINES, highlighted, lines, pages};

use crate::{
    Buttons, CHAR, GREY, Look, WHITE, YELLOW, arrow, arrow_in, cursor, draw_line, left_arrow, pad,
    scaled::Scaled, text, window,
};

const PADDING: u32 = 4;
const MARGIN: u32 = 2;
/// How far in a question's choices are, with room for the cursor.
const INDENT: i32 = 2 * CHAR.width as i32;
/// Ticks a code entered stays up, its last key seen, before it's tried.
const CODE_TICKS: u8 = 20;
/// A key's size, square, and the room between two.
const KEY: u32 = 13;
const KEY_GAP: u32 = 2;
// The longest code fits in the box.
const _: () = assert!(MAX_CODE as u32 * KEY <= PAGE_COLUMNS as u32 * CHAR.width);

pub struct Dialogue<'a> {
    pub text: &'a str,
    /// Index of the NPC talking, if any.
    pub speaker: Option<usize>,
    page: usize,
    /// Characters of the page shown so far.
    shown: usize,
    /// For a question: the choices, the one under the cursor, the answer.
    choices: heapless::Vec<&'a str, MAX_CHOICES>,
    choice: usize,
    answer: Option<usize>,
    /// Ticks until the last choice, the one that backs out, is picked
    /// after B; 0 when B wasn't pressed.
    cancelling: u8,
    /// B picks none of the choices instead, or an amount of 0.
    closes: bool,
    /// For a code: how long it is, the buttons pressed so far, and ticks
    /// since the last.
    code: Option<usize>,
    entered: heapless::Vec<u8, MAX_CODE>,
    entered_ticks: u8,
    /// For money, or an item: the amount being picked.
    offer: Option<Offer<'a>>,
    /// A thought read by Scan, `(think …)`: in a bubble, not a box.
    thought: bool,
    /// Lines on a page: a text box's few, with a question's choices, or a
    /// big window's.
    rows: usize,
}

/// An amount being picked, so many steps from the least.
#[derive(Clone, Copy)]
struct Offer<'a> {
    least: u32,
    most: u32,
    step: u32,
    now: u32,
    /// What B does, in a word.
    back: &'a str,
    /// A was pressed: that much.
    done: bool,
    /// Of this item, and how many there are; of money without.
    item: Option<(usize, u32)>,
}

/// A thought bubble's paper and ink.
const PAPER: Rgb565 = Rgb565::new(30, 61, 29);
const INK: Rgb565 = Rgb565::new(4, 8, 10);
/// What's highlighted in one.
const RED: Rgb565 = Rgb565::new(25, 8, 4);

/// How long B shows the cursor on the last choice before picking it.
const CANCEL_TICKS: u8 = 12;

/// A thought's bubble over `area`: round, pale, with two little ones
/// trailing off towards whoever thinks it (above it at the bottom of the
/// screen, below it at the top).
fn thought_bubble<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    top: bool,
) -> Result<(), D::Error> {
    let style = PrimitiveStyleBuilder::new()
        .fill_color(PAPER)
        .stroke_color(INK)
        .stroke_width(1)
        .build();
    RoundedRectangle::with_equal_corners(*area, Size::new(8, 8))
        .into_styled(style)
        .draw(d)?;
    let x = area.top_left.x + area.size.width as i32 / 3;
    let (near, far) = match top {
        true => {
            let below = area.top_left.y + area.size.height as i32;
            (below + 1, below + 10)
        }
        false => (area.top_left.y - 8, area.top_left.y - 14),
    };
    // The smaller one toward the middle of the screen, where they likely are.
    for (at, size) in [(Point::new(x, near), 7), (Point::new(x + 11, far), 4)] {
        Circle::new(at, size).into_styled(style).draw(d)?;
    }
    Ok(())
}

impl<'a> Dialogue<'a> {
    pub fn new(text: &'a str, speaker: Option<usize>) -> Self {
        Self {
            text,
            speaker,
            page: 0,
            shown: 0,
            choices: heapless::Vec::new(),
            choice: 0,
            answer: None,
            cancelling: 0,
            closes: false,
            code: None,
            entered: heapless::Vec::new(),
            entered_ticks: 0,
            offer: None,
            thought: false,
            rows: BOX_LINES,
        }
    }

    /// A question; its answer is an index into `choices`. It's all in one
    /// box, as tall as a text's, or as it takes (the compiler warns past
    /// [`defs::ASK_LINES`]).
    pub fn ask(
        text: &'a str,
        speaker: Option<usize>,
        choices: heapless::Vec<&'a str, MAX_CHOICES>,
    ) -> Self {
        let rows = lines(text, PAGE_COLUMNS).count() + choices.len();
        Self {
            choices,
            rows: rows.max(BOX_LINES),
            ..Self::new(text, speaker)
        }
    }

    /// The same question, B picking none of its choices: its answer is their
    /// number then; asked for an amount, that's 0.
    pub fn or_none(self) -> Self {
        Self {
            closes: true,
            ..self
        }
    }

    /// Asks for a code of `length` buttons, their keys as tall as two lines.
    pub fn code(text: &'a str, speaker: Option<usize>, length: usize) -> Self {
        let rows = lines(text, PAGE_COLUMNS).count() + 2;
        Self {
            code: Some(length),
            rows: rows.max(BOX_LINES),
            ..Self::new(text, speaker)
        }
    }

    /// Asks for money, from `least` to `most` by `step`, `usual` to begin
    /// with, or as close as that gets; `back` is what B does.
    pub fn offer(
        text: &'a str,
        speaker: Option<usize>,
        (least, usual, most, step): (u32, u32, u32, u32),
        back: &'a str,
    ) -> Self {
        let stepped = |n: u32| n - (n - least) % step;
        let most = stepped(most);
        // The amount's line, and one more for the buttons, unless they've
        // room beside it.
        let asked = lines(text, PAGE_COLUMNS).count();
        let rows = asked + 1 + usize::from(asked > 1);
        Self {
            offer: Some(Offer {
                least,
                most,
                step,
                now: stepped(usual.clamp(least, most)),
                back,
                done: false,
                item: None,
            }),
            rows: rows.max(BOX_LINES),
            ..Self::new(text, speaker)
        }
    }

    /// The same for an item instead of money; there are `have` of it.
    pub fn of(mut self, item: usize, have: u32) -> Self {
        if let Some(offer) = &mut self.offer {
            offer.item = Some((item, have));
        }
        self
    }

    /// Whether it's a thought, in a bubble.
    pub fn thinking(&self) -> bool {
        self.thought
    }

    /// The same, a thought: in a bubble.
    pub fn thought(self) -> Self {
        Self {
            thought: true,
            ..self
        }
    }

    /// The same in a big window in the middle of the screen, as tall as
    /// its lines, `(page …)`.
    pub fn page(self) -> Self {
        Self {
            rows: self.text.lines().count().clamp(BOX_LINES + 1, PAGE_LINES),
            ..self
        }
    }

    /// Identifies the text and page shown, to notice a new one.
    pub fn page_id(&self) -> (usize, usize) {
        (self.text.as_ptr() as usize, self.page)
    }

    /// The choice picked, once there is one.
    pub fn answer(&self) -> Option<usize> {
        self.answer
    }

    /// The code entered, once it's as long as it goes.
    pub fn entered(&self) -> Option<&[u8]> {
        let full = self.code == Some(self.entered.len()) && self.entered_ticks >= CODE_TICKS;
        full.then_some(&self.entered)
    }

    /// As much of the code as is entered.
    pub fn entered_so_far(&self) -> &[u8] {
        &self.entered
    }

    /// The amount picked, once it is.
    pub fn offered(&self) -> Option<u32> {
        self.offer.filter(|offer| offer.done).map(|offer| offer.now)
    }

    /// The amount it's at, not picked yet.
    pub fn offering_now(&self) -> Option<u32> {
        self.offer.map(|offer| offer.now)
    }

    /// The buttons pressed so far, once the last has been seen a moment.
    pub fn typed(&self) -> &[u8] {
        match self.entered_ticks >= CODE_TICKS {
            true => &self.entered,
            false => &[],
        }
    }

    /// Reveals the next character, or picks the last choice after B.
    pub fn update(&mut self) {
        self.shown = self.shown.saturating_add(1);
        self.entered_ticks = self.entered_ticks.saturating_add(1);
        if self.cancelling > 0 {
            self.cancelling -= 1;
            if self.cancelling == 0 {
                self.answer = Some(self.choice);
            }
        }
    }

    /// For a question: the choices, and the one under the cursor.
    pub fn choices(&self) -> &[&'a str] {
        &self.choices
    }

    pub fn choice(&self) -> usize {
        self.choice
    }

    /// Whether there's something to answer it: a choice, a code or an
    /// amount.
    fn asks(&self) -> bool {
        !self.choices.is_empty() || self.code.is_some() || self.offer.is_some()
    }

    /// Whether the text's all shown.
    fn all_shown(&self, width: u32) -> bool {
        let columns = columns(width);
        self.last_page(columns) && self.shown >= self.page_len(columns)
    }

    /// Whether the choices are up, waiting for the player: the question is
    /// fully shown and not answered yet.
    pub fn choosing(&self, width: u32) -> bool {
        !self.choices.is_empty() && self.answer.is_none() && self.all_shown(width)
    }

    /// Whether the keys are up, waiting for more of a code.
    pub fn entering(&self, width: u32) -> bool {
        self.code.is_some_and(|length| self.entered.len() < length) && self.all_shown(width)
    }

    /// Whether an amount's up, waiting for the player.
    pub fn offering(&self, width: u32) -> bool {
        self.offer.is_some_and(|offer| !offer.done) && self.all_shown(width)
    }

    /// Whether the player stays put for it: a choice or an amount up, or a
    /// code asked.
    pub fn asking(&self, width: u32) -> bool {
        self.choosing(width) || self.offering(width) || self.code.is_some()
    }

    /// What B does while an amount's up, in a word.
    pub fn back(&self, width: u32) -> Option<&'a str> {
        self.offer.filter(|_| self.offering(width)).map(|o| o.back)
    }

    /// Changes the amount: left and right by a step, up and down by
    /// five; returns whether it did.
    pub fn move_offer(&mut self, pressed: Buttons) -> bool {
        let Some(offer) = &mut self.offer else {
            return false;
        };
        let (before, step) = (offer.now, offer.step);
        let to = match () {
            _ if pressed.right => before + step,
            _ if pressed.left => before.saturating_sub(step),
            _ if pressed.up => before + 5 * step,
            _ if pressed.down => before.saturating_sub(5 * step),
            _ => before,
        };
        offer.now = to.clamp(offer.least, offer.most);
        offer.now != before
    }

    /// The next button of the code, see the note it plays, see [`Look::note`].
    pub fn enter(&mut self, key: u8) {
        let _ = self.entered.push(key);
        self.entered_ticks = 0;
    }

    /// Moves the cursor among the choices; returns whether it moved.
    pub fn move_choice(&mut self, down: bool) -> bool {
        if self.cancelling > 0 {
            return false;
        }
        let before = self.choice;
        self.choice = if down {
            (self.choice + 1).min(self.choices.len().saturating_sub(1))
        } else {
            self.choice.saturating_sub(1)
        };
        self.choice != before
    }

    /// Shows the rest of the page, its question's choices and all.
    pub fn show_all(&mut self) {
        self.shown = usize::MAX;
    }

    /// Handles a press of A on a screen `width` pixels wide: shows the rest
    /// of the page or the next page, or picks the choice under the cursor.
    /// Returns `true` when the text is done.
    pub fn advance(&mut self, width: u32) -> bool {
        let columns = columns(width);
        if self.choosing(width) {
            self.answer = Some(self.choice);
            false
        } else if self.offering(width)
            && let Some(offer) = &mut self.offer
        {
            offer.done = true;
            false
        } else if self.shown < self.page_len(columns) {
            self.show_all();
            false
        } else if !self.last_page(columns) {
            self.page += 1;
            self.shown = 0;
            false
        } else {
            // A question stays until its NPC takes the answer, the code or
            // the amount.
            !self.asks()
        }
    }

    /// Handles a press of B: like A, but on a question it moves the cursor
    /// to the last choice, which backs out, and picks it a moment later, or
    /// picks none if it may; asked for an amount, it's 0 if it may, or
    /// closes it. Returns `true` when the text is done.
    pub fn cancel(&mut self, width: u32) -> bool {
        if self.offering(width) {
            if let Some(offer) = self.offer.as_mut().filter(|_| self.closes) {
                (offer.now, offer.done) = (0, true);
            }
            return !self.closes;
        }
        if !self.choosing(width) {
            return self.advance(width);
        }
        if self.closes {
            self.answer = Some(self.choices.len());
        } else if self.cancelling == 0 {
            self.choice = self.choices.len() - 1;
            self.cancelling = CANCEL_TICKS;
        }
        false
    }

    fn last_page(&self, columns: usize) -> bool {
        pages(self.text, columns, self.rows)
            .nth(self.page + 1)
            .is_none()
    }

    fn shown_page(&self, columns: usize) -> impl Iterator<Item = &'a str> {
        let page = pages(self.text, columns, self.rows).nth(self.page);
        lines(page.unwrap_or(""), columns)
    }

    fn page_len(&self, columns: usize) -> usize {
        (self.shown_page(columns).map(|line| line.chars().count())).sum()
    }

    /// The box's height in pixels.
    fn height(&self) -> u32 {
        self.rows as u32 * CHAR.height + 2 * PADDING
    }

    /// Where the box goes on a screen this `size`: at the bottom, or at the
    /// top if `top`; a big window in the middle.
    pub fn area(&self, size: Size, top: bool) -> Rectangle {
        let width = size.width.saturating_sub(2 * MARGIN);
        let height = self.height();
        let y = match () {
            _ if !self.asks() && self.rows > BOX_LINES => size.height.saturating_sub(height) / 2,
            _ if top => MARGIN,
            _ => size.height.saturating_sub(height + MARGIN),
        };
        Rectangle::new(
            Point::new(MARGIN as i32, y as i32),
            Size::new(width, height),
        )
    }

    /// Draws the box, see [`Dialogue::area`].
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        top: bool,
        tick: u32,
        look: &Look,
    ) -> Result<(), D::Error> {
        let size = screen.bounding_box().size;
        let area = self.area(size, top);
        let Size { width, height } = area.size;
        let (ink, lit) = match self.thought {
            true => {
                thought_bubble(screen, &area, top)?;
                (INK, RED)
            }
            false => {
                window(screen, &area)?;
                (WHITE, YELLOW)
            }
        };

        let columns = columns(size.width);
        let mut left = self.shown;
        let mut origin = area.top_left + Point::new(PADDING as i32, PADDING as i32);
        for line in self.shown_page(columns) {
            let end = line.char_indices().nth(left).map(|(i, _)| i);
            let visible = &line[..end.unwrap_or(line.len())];
            left -= visible.chars().count();
            // Highlighted since the line before, or the box before.
            let on =
                highlighted(&self.text[..line.as_ptr() as usize - self.text.as_ptr() as usize]);
            draw_line(screen, visible, origin, (ink, lit), on, look)?;
            origin.y += CHAR.height as i32;
        }

        if self.choosing(size.width) {
            self.draw_choices(screen, origin, look)?;
        } else if let Some(offer) = self.offer.filter(|_| self.all_shown(size.width)) {
            offer.draw(screen, &area, origin.y, look)?;
            // What A and B do, in the corner.
            if self.offering(size.width) {
                pad::draw_answers(screen, &area, offer.back)?;
            }
        } else if let Some(length) = self.code.filter(|_| self.all_shown(size.width)) {
            self.draw_keys(screen, length, (&area, origin.y), look)?;
        } else if left > 0 && (tick / 20).is_multiple_of(2) {
            // Blinking arrow once the page is fully shown.
            arrow_in(
                screen,
                area.top_left + Point::new(width as i32 - 7, height as i32 - 4),
                true,
                ink,
            )?;
        }
        Ok(())
    }

    /// The choices, one to a line, from the one at `line` on.
    fn draw_choices<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        line: Point,
        look: &Look,
    ) -> Result<(), D::Error> {
        let mut at = line + Point::new(INDENT, 0);
        for (i, choice) in self.choices.iter().enumerate() {
            draw_line(screen, choice, at, (WHITE, YELLOW), false, look)?;
            if i == self.choice {
                cursor(screen, at + Point::new(-3, 4), false)?;
            }
            at.y += CHAR.height as i32;
        }
        Ok(())
    }

    /// A code's keys, a row in the middle of what's left of `text_box` from
    /// `line` on: the buttons pressed, then empty ones, as many as it's long.
    fn draw_keys<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut D,
        length: usize,
        (text_box, line): (&Rectangle, i32),
        look: &Look,
    ) -> Result<(), D::Error> {
        let (count, room) = (length as u32, text_box.size.width - 2 * PADDING);
        // Closer together, a long one.
        let gap = (room.saturating_sub(count * KEY) / count).min(KEY_GAP);
        let row = Size::new(count * (KEY + gap) - gap, KEY);
        let bottom = text_box.bottom_right().map_or(line, |corner| corner.y);
        let middle = Point::new(text_box.center().x, (line + bottom) / 2);
        let first = Rectangle::with_center(middle, row).top_left;
        for i in 0..length {
            let key = match self.entered.get(i) {
                Some(&key) => look.note(key.into()),
                None => look.empty,
            };
            let at = first + Point::new(i as i32 * (KEY + gap) as i32, 0);
            key.draw_all(screen, at)?;
        }
        Ok(())
    }
}

impl Offer<'_> {
    /// The amount at `y` in the box `area`, a coin or the item before it,
    /// between arrows for as long as there's less or more; under it, how many
    /// of the item there are.
    fn draw<D: DrawTarget<Color = Rgb565>>(
        self,
        d: &mut D,
        area: &Rectangle,
        y: i32,
        look: &Look,
    ) -> Result<(), D::Error> {
        let at = Point::new(area.center().x, y);
        let mut amount = heapless::String::<12>::new();
        if let Some((_, have)) = self.item {
            let _ = write!(amount, "Have {have}");
            let under = Point::new(area.top_left.x + PADDING as i32, y + CHAR.height as i32);
            text(d, &amount, under, GREY)?;
            amount.clear();
        }
        let _ = write!(amount, "{}", self.now);
        let item = self.item.and_then(|(item, _)| (look.item)(item));
        let coin = item.unwrap_or(look.coin);
        let size = coin.size();
        let char = CHAR.width as i32;
        let room = size.width as i32 + 2;
        let left = at.x - (room + amount.len() as i32 * char) / 2;
        let middle = at.y + CHAR.height as i32 / 2 - 1;
        // A tall one down from the question's line.
        let top = (middle + 1 - size.height as i32 / 2).max(y);
        coin.draw_all(d, Point::new(left, top))?;
        text(d, &amount, Point::new(left + room, at.y), WHITE)?;
        // As far apart as the most there can be needs.
        let reach = room / 2 + 2 * char + 3;
        if self.now > self.least {
            left_arrow(d, Point::new(at.x - reach, middle))?;
        }
        if self.now < self.most {
            arrow(d, Point::new(at.x + reach, middle), false)?;
        }
        Ok(())
    }
}

/// Characters per line on a screen `width` pixels wide.
fn columns(width: u32) -> usize {
    (width.saturating_sub(2 * (MARGIN + PADDING)) / CHAR.width).max(1) as usize
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pages_and_typing() {
        assert_eq!(columns(120), defs::PAGE_COLUMNS);
        let mut d = Dialogue::new(
            "one two three four five six seven eight nine ten eleven twelve thirteen",
            None,
        );
        assert!(!d.advance(120), "first press shows the whole page");
        assert!(!d.advance(120), "second press goes to page two");
        assert_eq!(d.page, 1);
        d.shown = usize::MAX;
        assert!(d.advance(120), "last page done");
    }

    /// Pictures come up like letters, each at once.
    #[test]
    fn pictures_among_the_letters() {
        use defs::Picture;
        let (key, item) = (Picture::Button(0).char(), Picture::Item(0).char());
        let text: &'static str = std::format!("Go {key}{item}.").leak();
        let mut d = Dialogue::new(text, None);
        assert_eq!(d.page_len(PAGE_COLUMNS), 6);
        for _ in 0..5 {
            assert!(!d.all_shown(120));
            d.update();
        }
        d.update();
        assert!(d.all_shown(120));
    }

    /// B reads on like A; on a question it jumps to the last choice and
    /// picks it a moment later.
    #[test]
    fn b_backs_out() {
        let mut d = Dialogue::new("Hello.", None);
        assert!(!d.cancel(120), "B shows the whole page");
        assert!(d.cancel(120), "B closes it");

        let choices = heapless::Vec::from_slice(&["Yes", "Maybe", "No"]).unwrap();
        let mut d = Dialogue::ask("Well?", None, choices);
        d.shown = usize::MAX;
        assert!(!d.cancel(120));
        assert_eq!((d.choice, d.answer), (2, None), "picked right away");
        assert!(!d.move_choice(false), "moved while backing out");
        for _ in 0..CANCEL_TICKS {
            d.update();
        }
        assert_eq!(d.answer, Some(2));

        let choices = heapless::Vec::from_slice(&["Yes", "Maybe"]).unwrap();
        let mut d = Dialogue::ask("Well?", None, choices).or_none();
        d.shown = usize::MAX;
        assert!(!d.cancel(120));
        assert_eq!(d.answer, Some(2), "none of them");
    }

    /// A question's box has room for its choices: as tall as a text's, or
    /// as it takes, always on one page.
    #[test]
    fn a_question_has_room_for_its_choices() {
        let choices = |n| heapless::Vec::from_slice(&["Yes", "Maybe", "Later", "No"][..n]);
        for (text, n, rows) in [
            ("Well?", 2, BOX_LINES),
            ("Well?", 3, 4),
            ("", 4, 4),
            ("One two three four five six seven eight nine ten", 3, 6),
        ] {
            let mut d = Dialogue::ask(text, None, choices(n).unwrap());
            assert_eq!(d.rows, rows, "{text}");
            d.shown = usize::MAX;
            assert!(d.choosing(120), "{text}");
        }
    }

    /// So has a code's, for its keys under the text.
    #[test]
    fn a_code_has_room_for_its_keys() {
        for (text, rows) in [
            ("Code?", BOX_LINES),
            ("One two three four five", BOX_LINES + 1),
        ] {
            let mut d = Dialogue::code(text, None, MAX_CODE);
            assert_eq!(d.rows, rows, "{text}");
            d.shown = usize::MAX;
            assert!(d.entering(120), "{text}");
        }
    }

    /// Money goes up and down by a step, or five, never past the most there
    /// can be; A picks it, B offers none.
    #[test]
    fn money_is_offered() {
        let press = |set: fn(&mut Buttons)| {
            let mut buttons = Buttons::default();
            set(&mut buttons);
            buttons
        };
        let mut d = Dialogue::offer("How much?", None, (10, 50, 87, 10), "NO");
        assert_eq!(d.back(120), None);
        assert!(!d.offering(120), "before it's asked");
        assert!(!d.advance(120), "A shows the whole text");
        assert!(d.offering(120));
        assert_eq!(d.back(120), Some("NO"));
        let mut at = |set| {
            d.move_offer(press(set));
            d.offering_now().unwrap()
        };
        assert_eq!(at(|b| b.right = true), 60);
        assert_eq!(at(|b| b.up = true), 80);
        assert_eq!(at(|b| b.right = true), 80);
        assert_eq!(at(|b| b.left = true), 70);
        assert_eq!(at(|b| b.down = true), 20);
        assert_eq!(at(|b| b.down = true), 10);
        assert_eq!(at(|b| b.left = true), 10);
        assert_eq!(d.offered(), None);
        assert!(!d.advance(120), "it stays till it's taken");
        assert_eq!(d.offered(), Some(10));

        // From the least by a step of its own.
        let mut d = Dialogue::offer("How much?", None, (45, 45, 61, 5), "NO");
        d.shown = usize::MAX;
        d.move_offer(press(|b| b.right = true));
        assert_eq!(d.offering_now(), Some(50));
        d.move_offer(press(|b| b.up = true));
        assert_eq!(d.offering_now(), Some(60));

        let mut d = Dialogue::offer("How much?", None, (10, 50, 30, 10), "NO");
        assert_eq!(d.offering_now(), Some(30), "no more than there is");
        d.shown = usize::MAX;
        assert!(d.cancel(120) && d.offered().is_none());
        let mut d = d.or_none();
        assert!(!d.cancel(120), "its script takes it");
        assert_eq!(d.offered(), Some(0));
    }

    /// A code's keys are taken once its text is shown, one after another,
    /// and it's tried a moment after the last.
    #[test]
    fn a_code_fills_up() {
        let mut d = Dialogue::code("Code?", None, 2);
        assert!(!d.entering(120), "before it's asked");
        assert!(!d.advance(120), "A shows the whole text");
        assert!(d.entering(120));
        d.enter(3);
        assert!(d.entering(120) && d.entered().is_none());
        d.enter(4);
        assert!(!d.entering(120), "no more go in");
        assert!(d.entered().is_none(), "before the last was seen");
        for _ in 0..CODE_TICKS {
            d.update();
        }
        assert_eq!(d.entered(), Some(&[3, 4][..]));
        assert!(!d.advance(120), "it stays till it's taken");
    }
}
