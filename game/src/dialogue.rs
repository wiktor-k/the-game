//! Text box. It doesn't stop the game: the player keeps walking while it's
//! open, and walking away closes it.

use embedded_graphics::{
    mono_font::{MonoTextStyle, ascii::FONT_6X10},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::Rectangle,
    text::{Baseline, Text},
};

const LINES: usize = 3;
const CHAR: Size = Size::new(6, 10);
const PADDING: u32 = 4;
const MARGIN: u32 = 2;
/// Height of the box in pixels.
const HEIGHT: u32 = LINES as u32 * CHAR.height + 2 * PADDING;

const BORDER: Rgb565 = Rgb565::new(28, 58, 31);
const FILL: Rgb565 = Rgb565::new(3, 10, 14);
const SHADE: Rgb565 = Rgb565::new(1, 5, 8);

pub struct Dialogue {
    pub text: &'static str,
    /// Index of the NPC talking, if any.
    pub speaker: Option<usize>,
    page: usize,
    /// Characters of the page shown so far.
    shown: usize,
}

impl Dialogue {
    pub fn new(text: &'static str, speaker: Option<usize>) -> Self {
        Self {
            text,
            speaker,
            page: 0,
            shown: 0,
        }
    }

    /// Reveals the next character.
    pub fn update(&mut self) {
        self.shown = self.shown.saturating_add(1);
    }

    /// Handles a press of A on a screen `width` pixels wide: shows the rest
    /// of the page or the next page. Returns `true` when the text is done.
    pub fn advance(&mut self, width: u32) -> bool {
        let columns = columns(width);
        if self.shown < self.page_len(columns) {
            self.shown = usize::MAX;
            false
        } else if lines(self.text, columns)
            .nth((self.page + 1) * LINES)
            .is_some()
        {
            self.page += 1;
            self.shown = 0;
            false
        } else {
            true
        }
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
        screen.fill_solid(&area, BORDER)?;
        screen.fill_solid(&area.offset(-1), SHADE)?;
        screen.fill_solid(&area.offset(-2), FILL)?;

        let columns = columns(size.width);
        let style = MonoTextStyle::new(&FONT_6X10, Rgb565::WHITE);
        let mut left = self.shown;
        let mut origin = area.top_left + Point::new(PADDING as i32, PADDING as i32);
        for line in self.page(columns) {
            let visible = &line[..line.len().min(left)];
            left -= visible.len();
            Text::with_baseline(visible, origin, style, Baseline::Top).draw(screen)?;
            origin.y += CHAR.height as i32;
        }

        // Blinking arrow once the page is fully shown.
        if left > 0 && (tick / 20).is_multiple_of(2) {
            let tip = area.top_left + Point::new(width as i32 - 8, HEIGHT as i32 - 7);
            for row in 0..3 {
                let line = Rectangle::new(
                    tip + Point::new(row - 2, row),
                    Size::new(5 - 2 * row as u32, 1),
                );
                screen.fill_solid(&line, Rgb565::WHITE)?;
            }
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
}
