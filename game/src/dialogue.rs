//! Text box. It doesn't stop the game: the player keeps walking while it's
//! open, and walking away closes it. A question shows its choices in a small
//! window next to it once its text is shown; then the joystick picks one.
//! For a code, a row of keys fills there, the buttons pressed.

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, PrimitiveStyleBuilder, Rectangle, RoundedRectangle},
};

use defs::{MAX_CHOICES, MAX_CODE, PAGE_LINES};

use crate::assets::{self, Sheet};
use crate::ui::{self, CHAR};

const LINES: usize = 3;
const PADDING: u32 = 4;
const MARGIN: u32 = 2;
/// Ticks a code entered stays up, its last key seen, before it's tried.
const CODE_TICKS: u8 = 20;
/// Looks of a code's keys, by [`crate::flute::note`].
pub(crate) const KEYS: [&Sheet; 7] = [
    &assets::KEY_DOWN,
    &assets::KEY_LEFT,
    &assets::KEY_RIGHT,
    &assets::KEY_UP,
    &assets::KEY_A,
    &assets::KEY_X,
    &assets::KEY_Y,
];
/// A key's size, square, and the room between two.
const KEY: u32 = 13;
const KEY_GAP: u32 = 2;

pub struct Dialogue {
    pub text: &'static str,
    /// Index of the NPC talking, if any.
    pub speaker: Option<usize>,
    page: usize,
    /// Characters of the page shown so far.
    shown: usize,
    /// For a question: the choices, the one under the cursor, the answer.
    choices: heapless::Vec<&'static str, MAX_CHOICES>,
    choice: usize,
    answer: Option<usize>,
    /// Ticks until the last choice, the one that backs out, is picked
    /// after B; 0 when B wasn't pressed.
    cancelling: u8,
    /// For a code: how long it is, the buttons pressed so far, and ticks
    /// since the last.
    code: Option<usize>,
    entered: heapless::Vec<u8, MAX_CODE>,
    entered_ticks: u8,
    /// The code's keys sound as the flute's notes.
    pub tones: bool,
    /// A thought read by Scan, `(think …)`: in a bubble, not a box.
    thought: bool,
    /// Lines on a page: a text box's few, or a big window's.
    rows: usize,
}

/// A thought bubble's paper and ink.
const PAPER: Rgb565 = Rgb565::new(30, 61, 29);
const INK: Rgb565 = Rgb565::new(4, 8, 10);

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
    for (at, size) in [(Point::new(x, near), 7), (Point::new(x - 8, far), 4)] {
        Circle::new(at, size).into_styled(style).draw(d)?;
    }
    Ok(())
}

impl Dialogue {
    pub fn new(text: &'static str, speaker: Option<usize>) -> Self {
        Self::ask(text, speaker, heapless::Vec::new())
    }

    /// A question; its answer is an index into `choices`.
    pub fn ask(
        text: &'static str,
        speaker: Option<usize>,
        choices: heapless::Vec<&'static str, MAX_CHOICES>,
    ) -> Self {
        Self {
            text,
            speaker,
            page: 0,
            shown: 0,
            choices,
            choice: 0,
            answer: None,
            cancelling: 0,
            code: None,
            entered: heapless::Vec::new(),
            entered_ticks: 0,
            tones: false,
            thought: false,
            rows: LINES,
        }
    }

    /// Asks for a code of `length` buttons.
    pub fn code(text: &'static str, speaker: Option<usize>, length: usize) -> Self {
        Self {
            code: Some(length),
            ..Self::new(text, speaker)
        }
    }

    /// Whether it's a thought, in a bubble.
    #[cfg(test)]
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
            rows: self.text.lines().count().clamp(LINES + 1, PAGE_LINES),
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
    #[cfg(test)]
    pub fn choices(&self) -> &[&'static str] {
        &self.choices
    }

    #[cfg(test)]
    pub fn choice(&self) -> usize {
        self.choice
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

    /// Whether the player stays put for it: a choice up, or a code asked.
    pub fn asking(&self, width: u32) -> bool {
        self.choosing(width) || self.code.is_some()
    }

    /// The next button of the code, see [`crate::flute::note`].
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

    /// Handles a press of A on a screen `width` pixels wide: shows the rest
    /// of the page or the next page, or picks the choice under the cursor.
    /// Returns `true` when the text is done.
    pub fn advance(&mut self, width: u32) -> bool {
        let columns = columns(width);
        if self.choosing(width) {
            self.answer = Some(self.choice);
            false
        } else if self.shown < self.page_len(columns) {
            self.shown = usize::MAX;
            false
        } else if !self.last_page(columns) {
            self.page += 1;
            self.shown = 0;
            false
        } else {
            // A question stays until its NPC takes the answer, or the code.
            self.choices.is_empty() && self.code.is_none()
        }
    }

    /// Handles a press of B: like A, but on a question it moves the cursor
    /// to the last choice, which backs out, and picks it a moment later.
    /// Returns `true` when the text is done.
    pub fn cancel(&mut self, width: u32) -> bool {
        if !self.choosing(width) {
            return self.advance(width);
        }
        if self.cancelling == 0 {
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

    fn shown_page(&self, columns: usize) -> impl Iterator<Item = &'static str> {
        let page = pages(self.text, columns, self.rows).nth(self.page);
        lines(page.unwrap_or(""), columns)
    }

    fn page_len(&self, columns: usize) -> usize {
        self.shown_page(columns).map(str::len).sum()
    }

    /// The box's height in pixels.
    fn height(&self) -> u32 {
        self.rows as u32 * CHAR.height + 2 * PADDING
    }

    /// Draws the box at the bottom of `screen`, or at the top if `top`; a
    /// big window in the middle.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut D,
        top: bool,
        tick: u32,
    ) -> Result<(), D::Error> {
        let size = screen.bounding_box().size;
        let width = size.width.saturating_sub(2 * MARGIN);
        let height = self.height();
        let y = match () {
            _ if self.rows > LINES => size.height.saturating_sub(height) / 2,
            _ if top => MARGIN,
            _ => size.height.saturating_sub(height + MARGIN),
        };
        let area = Rectangle::new(
            Point::new(MARGIN as i32, y as i32),
            Size::new(width, height),
        );
        let ink = match self.thought {
            true => {
                thought_bubble(screen, &area, top)?;
                INK
            }
            false => {
                ui::window(screen, &area)?;
                ui::WHITE
            }
        };

        let columns = columns(size.width);
        let mut left = self.shown;
        let mut origin = area.top_left + Point::new(PADDING as i32, PADDING as i32);
        for line in self.shown_page(columns) {
            let visible = &line[..line.len().min(left)];
            left -= visible.len();
            ui::text(screen, visible, origin, ink)?;
            origin.y += CHAR.height as i32;
        }

        if self.choosing(size.width) {
            self.draw_choices(screen, &area, top)?;
        } else if let Some(length) = self.code.filter(|_| self.all_shown(size.width)) {
            self.draw_keys(screen, length, &area, top)?;
        } else if left > 0 && (tick / 20).is_multiple_of(2) {
            // Blinking arrow once the page is fully shown.
            ui::arrow_in(
                screen,
                area.top_left + Point::new(width as i32 - 7, height as i32 - 4),
                true,
                ink,
            )?;
        }
        Ok(())
    }

    /// A window `size` big on the right, just above the text box (below it
    /// when the box is at the top).
    fn beside(&self, size: Size, text_box: &Rectangle, top: bool) -> Rectangle {
        let size = Size::new(size.width.min(text_box.size.width), size.height);
        let x = text_box.top_left.x + (text_box.size.width - size.width) as i32;
        let y = if top {
            text_box.top_left.y + self.height() as i32 - 1
        } else {
            text_box.top_left.y - size.height as i32 + 1
        };
        Rectangle::new(Point::new(x, y), size)
    }

    /// The choices, in a window beside the text box.
    fn draw_choices<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut D,
        text_box: &Rectangle,
        top: bool,
    ) -> Result<(), D::Error> {
        let longest = self.choices.iter().map(|c| c.len()).max().unwrap_or(0) as u32;
        let size = Size::new(
            longest * CHAR.width + 2 * PADDING + 6,
            self.choices.len() as u32 * CHAR.height + 2 * PADDING,
        );
        let area = self.beside(size, text_box, top);
        ui::window(screen, &area)?;
        let mut at = area.top_left + Point::new(PADDING as i32 + 6, PADDING as i32);
        for (i, choice) in self.choices.iter().enumerate() {
            ui::text(screen, choice, at, ui::WHITE)?;
            if i == self.choice {
                ui::cursor(screen, at + Point::new(-3, 4), false)?;
            }
            at.y += CHAR.height as i32;
        }
        Ok(())
    }

    /// A code's keys, in a window beside the text box: the buttons pressed,
    /// then empty ones, as many as it's long.
    fn draw_keys<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut D,
        length: usize,
        text_box: &Rectangle,
        top: bool,
    ) -> Result<(), D::Error> {
        let size = Size::new(
            length as u32 * (KEY + KEY_GAP) - KEY_GAP + 2 * PADDING,
            KEY + 2 * PADDING,
        );
        let area = self.beside(size, text_box, top);
        ui::window(screen, &area)?;
        let first = area.top_left + Point::new_equal(PADDING as i32);
        for i in 0..length {
            let look = match self.entered.get(i) {
                Some(&key) => KEYS[usize::from(key)],
                None => &assets::KEY_EMPTY,
            };
            let at = first + Point::new(i as i32 * (KEY + KEY_GAP) as i32, 0);
            look.draw_all(screen, at)?;
        }
        Ok(())
    }
}

/// Characters per line on a screen `width` pixels wide.
fn columns(width: u32) -> usize {
    (width.saturating_sub(2 * (MARGIN + PADDING)) / CHAR.width).max(1) as usize
}

/// Splits `text` into lines of at most `columns` characters, at spaces and
/// `\n`. Text is ASCII, the script compiler checks that.
pub fn lines(text: &str, columns: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let window = &rest[..rest.len().min(columns + 1)];
        let (line, next) = if let Some(newline) = window.find('\n') {
            (&rest[..newline], newline + 1)
        } else if rest.len() <= columns {
            (rest, rest.len())
        } else if let Some(space) = window.rfind(' ') {
            (&rest[..space], space + 1)
        } else {
            (&rest[..columns], columns)
        };
        rest = &rest[next..];
        Some(line)
    })
}

/// Splits `text` into boxes of at most `rows` lines. What doesn't fit goes on
/// in the next; a box ends with a sentence then, or at least at a comma, so
/// a last word isn't left alone, as long as that takes no more boxes.
fn pages(text: &str, columns: usize, rows: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        // How far a full box goes: past its last line, and what parts it
        // from the next one.
        let full = (lines(rest, columns).nth(rows)).map_or(rest.len(), |next| {
            next.as_ptr() as usize - rest.as_ptr() as usize
        });
        let boxes = |text| lines(text, columns).count().div_ceil(rows);
        let end = if full < rest.len() {
            [&['.', '!', '?'][..], &[',', ';']]
                .into_iter()
                .filter_map(|marks| last_after(rest, full, marks))
                .find(|&end| boxes(&rest[end..]) <= boxes(&rest[full..]))
                .unwrap_or(full)
        } else {
            full
        };
        let (page, next) = rest.split_at(end);
        rest = next;
        Some(page.trim_end())
    })
}

/// Where the last sentence, or part of one, ends in the first `full` bytes
/// of `text`: after one of `marks`, a quote closing it, and the space.
/// Trailing off, it goes on in small letters: that's no end.
fn last_after(text: &str, full: usize, marks: &[char]) -> Option<usize> {
    let mut starts = (text[..full].rmatch_indices(' ')).map(|(at, space)| at + space.len());
    starts.find(|&at| {
        let before = text[..at].trim_end().trim_end_matches(['"', '\'']);
        let trails = before.ends_with("..") && text[at..].starts_with(char::is_lowercase);
        before.ends_with(marks) && !trails
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_box_ends_with_a_sentence() {
        let boxes = |text| pages(text, 18, 3).collect::<Vec<_>>();
        assert_eq!(boxes("Hello. It fits."), ["Hello. It fits."]);
        assert_eq!(
            boxes("Elder: Back already? And with... ho. A shrine maiden."),
            ["Elder: Back already? And with... ho.", "A shrine maiden."]
        );
        // Without one, at a comma; without that, when it's full.
        assert_eq!(
            boxes("A smoke bomb from the bag, and we're all out of here in a puff."),
            [
                "A smoke bomb from the bag,",
                "and we're all out of here in a puff."
            ]
        );
        assert_eq!(
            boxes("One two three four five six seven eight nine ten eleven"),
            ["One two three four five six seven eight nine ten", "eleven"]
        );
        // Not if it'd take a box more.
        assert_eq!(
            boxes("Hey! One two three four five six seven eight nine ten eleven twelve thirteen"),
            [
                "Hey! One two three four five six seven eight nine",
                "ten eleven twelve thirteen"
            ]
        );
    }

    #[test]
    fn wraps_at_spaces_and_newlines() {
        let wrapped: Vec<_> = lines("That bridge is older than me.\nCareful!", 12).collect();
        assert_eq!(wrapped, ["That bridge", "is older", "than me.", "Careful!"]);
        let wrapped: Vec<_> = lines("abcdefghij", 4).collect();
        assert_eq!(wrapped, ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn pages_and_typing() {
        // 120 px wide: 18 columns.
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
