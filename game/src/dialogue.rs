//! Text box. It doesn't stop the game: the player keeps walking while it's
//! open, and walking away closes it. A question shows its choices in a small
//! window next to it once its text is shown; then the joystick picks one.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::ui::{self, CHAR};

const LINES: usize = 3;
const PADDING: u32 = 4;
const MARGIN: u32 = 2;
/// Height of the box in pixels.
const HEIGHT: u32 = LINES as u32 * CHAR.height + 2 * PADDING;
/// Most choices in a question.
pub const MAX_CHOICES: usize = 3;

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
}

/// How long B shows the cursor on the last choice before picking it.
const CANCEL_TICKS: u8 = 12;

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

    /// Reveals the next character, or picks the last choice after B.
    pub fn update(&mut self) {
        self.shown = self.shown.saturating_add(1);
        if self.cancelling > 0 {
            self.cancelling -= 1;
            if self.cancelling == 0 {
                self.answer = Some(self.choice);
            }
        }
    }

    /// Whether the choices are up, waiting for the player: the question is
    /// fully shown and not answered yet.
    pub fn choosing(&self, width: u32) -> bool {
        let columns = columns(width);
        !self.choices.is_empty()
            && self.answer.is_none()
            && self.last_page(columns)
            && self.shown >= self.page_len(columns)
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
            // A question stays until its NPC takes the answer.
            self.choices.is_empty()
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
        lines(self.text, columns)
            .nth((self.page + 1) * LINES)
            .is_none()
    }

    fn page(&self, columns: usize) -> impl Iterator<Item = &'static str> {
        lines(self.text, columns)
            .skip(self.page * LINES)
            .take(LINES)
    }

    fn page_len(&self, columns: usize) -> usize {
        self.page(columns).map(str::len).sum()
    }

    /// Draws the box at the bottom of `screen`, or at the top if `top`.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut D,
        top: bool,
        tick: u32,
    ) -> Result<(), D::Error> {
        let size = screen.bounding_box().size;
        let width = size.width.saturating_sub(2 * MARGIN);
        let y = if top {
            MARGIN
        } else {
            size.height.saturating_sub(HEIGHT + MARGIN)
        };
        let area = Rectangle::new(
            Point::new(MARGIN as i32, y as i32),
            Size::new(width, HEIGHT),
        );
        ui::window(screen, &area)?;

        let columns = columns(size.width);
        let mut left = self.shown;
        let mut origin = area.top_left + Point::new(PADDING as i32, PADDING as i32);
        for line in self.page(columns) {
            let visible = &line[..line.len().min(left)];
            left -= visible.len();
            ui::text(screen, visible, origin, ui::WHITE)?;
            origin.y += CHAR.height as i32;
        }

        if self.choosing(size.width) {
            self.draw_choices(screen, &area, top)?;
        } else if left > 0 && (tick / 20).is_multiple_of(2) {
            // Blinking arrow once the page is fully shown.
            ui::arrow(
                screen,
                area.top_left + Point::new(width as i32 - 7, HEIGHT as i32 - 4),
                true,
            )?;
        }
        Ok(())
    }

    /// The choices in a window on the right, just above the text box (below
    /// it when the box is at the top).
    fn draw_choices<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut D,
        text_box: &Rectangle,
        top: bool,
    ) -> Result<(), D::Error> {
        let longest = self.choices.iter().map(|c| c.len()).max().unwrap_or(0) as u32;
        let size = Size::new(
            (longest * CHAR.width + 2 * PADDING + 6).min(text_box.size.width),
            self.choices.len() as u32 * CHAR.height + 2 * PADDING,
        );
        let x = text_box.top_left.x + (text_box.size.width - size.width) as i32;
        let y = if top {
            text_box.top_left.y + HEIGHT as i32 - 1
        } else {
            text_box.top_left.y - size.height as i32 + 1
        };
        let area = Rectangle::new(Point::new(x, y), size);
        ui::window(screen, &area)?;
        let mut at = area.top_left + Point::new(PADDING as i32 + 6, PADDING as i32);
        for (i, choice) in self.choices.iter().enumerate() {
            ui::text(screen, choice, at, ui::WHITE)?;
            if i == self.choice {
                ui::arrow(screen, at + Point::new(-3, 4), false)?;
            }
            at.y += CHAR.height as i32;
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
        let (line, next) = split_line(rest, columns);
        rest = next;
        Some(line)
    })
}

/// The first line of `text` as by [`lines`], and the text after it.
pub fn split_line(text: &str, columns: usize) -> (&str, &str) {
    let window = &text[..text.len().min(columns + 1)];
    let (end, next) = if let Some(newline) = window.find('\n') {
        (newline, newline + 1)
    } else if text.len() <= columns {
        (text.len(), text.len())
    } else if let Some(space) = window.rfind(' ') {
        (space, space + 1)
    } else {
        (columns, columns)
    };
    (&text[..end], &text[next..])
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
