//! The action buttons, as on the pad, with what each does.

use core::sync::atomic::Ordering;

use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle, ascii::FONT_5X7},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, PrimitiveStyle, PrimitiveStyleBuilder, Rectangle, StrokeAlignment},
    text::{Baseline, Text},
};

use crate::{
    CLOCK, GREY, WHITE, YELLOW,
    scaled::{self, Dim, Scaled},
};

/// The words by the buttons, smaller than the buttons' letters.
pub const HINT_FONT: MonoFont = FONT_5X7;
/// The word of what can't be done yet: greyer than what can, lighter than
/// its button, to read on sand too.
const UNLIT: Rgb565 = Rgb565::new(24, 48, 25);
/// Where the outline turns a corner: half of what's usually behind it.
pub(crate) const CORNER: Rgb565 = Rgb565::new(12, 24, 12);

/// The action buttons, and what each does.
pub struct Pad<'a> {
    /// What X, Y, A and B do, in a word beside each, if anything.
    pub words: [Option<&'a str>; 4],
    /// Whether those that do nothing are there, as empty rings.
    pub rings: bool,
    /// Whether Y can't be done yet: it's grey.
    pub grey: bool,
    /// Whether their black outline has its corners softened, in grey: not in
    /// the dark, nor on a window, where that's lighter than what's behind.
    pub soft: bool,
    /// How bright they are, in eighths.
    pub light: u8,
    /// Which of them, by its place in `words`, a ring spreads from, like on
    /// water, to draw the eye, and how many ticks ago it set off; one after
    /// another by [`Pad::ripples`].
    pub ripple: Option<(usize, u32)>,
    /// How long B's been held for what it does, so many of so many ticks: a
    /// ring round it closes, from the top on.
    pub held: (u32, u32),
}

/// How often a ring spreads, how long it does, in ticks, and how far, past
/// the button's edge, in the game's pixels; and its colour, the button's too
/// as it sets off.
const RIPPLE_EVERY: u32 = 54;
const RIPPLE: u32 = 30;
const RIPPLE_FAR: u32 = 7;
const RIPPLE_COLOR: Rgb565 = Rgb565::new(31, 60, 8);

impl Default for Pad<'_> {
    fn default() -> Self {
        Self {
            words: [None; 4],
            rings: true,
            grey: false,
            soft: false,
            light: 8,
            ripple: None,
            held: (0, 1),
        }
    }
}

impl<'a> Pad<'a> {
    /// Ring after ring from the button at `n` in `words`, all the time.
    pub fn ripples(n: usize) -> Option<(usize, u32)> {
        Some((n, CLOCK.load(Ordering::Relaxed) % RIPPLE_EVERY))
    }

    /// What the buttons X, Y, A and B do, in the lower right corner of the window
    /// `area`.
    pub fn in_corner<D: DrawTarget<Color = Rgb565>>(
        screen: &mut Scaled<D>,
        area: &Rectangle,
        words: [Option<&'a str>; 4],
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
        let pad = Self {
            words,
            ..Self::default()
        };
        pad.draw(screen, corner - Point::new(most + 4, 14))
    }

    /// Draws them round `middle`: those that do something lit, with their
    /// letter. The words and the outlines, to read on anything, snow too,
    /// are in the screen's own pixels, thinner than the game's.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        middle: Point,
    ) -> Result<(), D::Error> {
        let scale = screen.scale() as i32;
        let letter = HINT_FONT.character_size;
        let light = self.light;
        let corners = self.soft.then_some(CORNER);
        let [x, y, a, b] = self.words;
        // As on a pad: X up, Y left, A right, B down: empty rings, but when
        // lit with their letters, three pixels by five, a row a number.
        let buttons = [
            (0, -7, x, [5, 5, 2, 5, 5]),
            (-7, 0, y, [5, 5, 2, 2, 2]),
            (7, 0, a, [2, 5, 7, 5, 5]),
            (0, 7, b, [6, 5, 6, 5, 6]),
        ];
        let (rings, t) = self.ripple.unzip();
        let t = t.unwrap_or(RIPPLE);
        let ringed = rings.and_then(|n| buttons.get(n).map(|&(dx, dy, ..)| (dx, dy)));
        // Under the buttons and their words, edged in black.
        if let Some(&(dx, dy, Some(_), _)) = rings.and_then(|n| buttons.get(n))
            && t < RIPPLE
        {
            let scale = screen.scale();
            let wide = 7 * scale + 2 * RIPPLE_FAR * scale * t / RIPPLE;
            let centre = (middle + Point::new(dx, dy)) * scale as i32;
            // Thinner the further it's got.
            let thick = (2 * scale * (RIPPLE - t) / RIPPLE).max(1);
            for (out, thick, color) in [(1, thick + 2, Rgb565::BLACK), (0, thick, RIPPLE_COLOR)] {
                let across = wide + 2 * out;
                let corner = centre - Point::new_equal(across as i32 / 2 - scale as i32 / 2);
                let ring = PrimitiveStyleBuilder::new()
                    .stroke_color(color)
                    .stroke_width(thick)
                    .stroke_alignment(StrokeAlignment::Inside)
                    .build();
                let mut d = Dim {
                    inner: screen.inner(),
                    light,
                };
                Circle::new(corner, across).into_styled(ring).draw(&mut d)?;
            }
        }
        for (dx, dy, does, letters) in buttons {
            let centre = middle + Point::new(dx, dy);
            // As round as the screen's own pixels make it.
            let across = 7 * scale;
            let corner = centre * scale - Point::new_equal(3 * scale);
            let button = Circle::new(corner, across as u32);
            let Some(word) = does else {
                if self.rings {
                    let mut d = Dim {
                        inner: screen.inner(),
                        light,
                    };
                    let line = PrimitiveStyleBuilder::new()
                        .stroke_color(GREY)
                        .stroke_width(scale as u32)
                        .stroke_alignment(StrokeAlignment::Inside)
                        .build();
                    button.into_styled(line).draw(&mut d)?;
                }
                continue;
            };
            let (color, said) = match self.grey && dx < 0 {
                true => (GREY, UNLIT),
                // Lit up as a ring sets off.
                false if ringed == Some((dx, dy)) && t < RIPPLE / 2 => (RIPPLE_COLOR, RIPPLE_COLOR),
                false => (WHITE, WHITE),
            };
            let (held, all) = self.held;
            if held > 0 && dy > 0 {
                // Right round the button's outline.
                let far = |p: Point| p * 2 - corner * 2 - Point::new_equal(across - 1);
                let ring = button.offset(1 + 3 * scale / 2).points();
                let closed = ring.filter(|&p| turn(far(p)) * all < 4 * QUARTER * held);
                let mut d = Dim {
                    inner: screen.inner(),
                    light,
                };
                d.draw_iter(closed.map(|p| Pixel(p, YELLOW)))?;
            }
            let button = button.into_styled(PrimitiveStyle::with_fill(color));
            // The word beside it: Y's to its left, the others' to their
            // right.
            let left = match dx {
                ..0 => -4 * scale - (word.len() as u32 * letter.width) as i32,
                _ => 5 * scale + 1,
            };
            let up = (letter.height as i32 - scale) / 2;
            let at = centre * scale + Point::new(left, -up);
            let style = MonoTextStyle::new(&HINT_FONT, said);
            let word = Text::with_baseline(word, at, style, Baseline::Top);
            let mut d = Dim {
                inner: screen.inner(),
                light,
            };
            let area = button.bounding_box().offset(1);
            scaled::ring(&mut d, area, Rgb565::BLACK, corners, |mask| {
                button.draw(mask)
            })?;
            button.draw(&mut d)?;
            let area = word.bounding_box().offset(1);
            scaled::ring(&mut d, area, Rgb565::BLACK, corners, |mask| {
                word.draw(mask).map(drop)
            })?;
            word.draw(&mut d)?;
            let mut d = Dim {
                inner: &mut *screen,
                light,
            };
            let pixels = (0..5).flat_map(|row| {
                (0..3)
                    .filter(move |col| letters[row] & (4 >> col) != 0)
                    .map(move |col| centre + Point::new(col - 1, row as i32 - 2))
            });
            d.draw_iter(pixels.map(|at| Pixel(at, Rgb565::BLACK)))?;
        }
        Ok(())
    }
}

/// The buttons in the lower right corner of a text box, `area`: A lit,
/// and B with what it does, `back`, against its edge.
pub(crate) fn draw_answers<D: DrawTarget<Color = Rgb565>>(
    screen: &mut Scaled<D>,
    area: &Rectangle,
    back: &str,
) -> Result<(), D::Error> {
    let scale = screen.scale() as i32;
    let letters = back.len() as i32 * HINT_FONT.character_size.width as i32;
    // B's word starts five pixels off its middle; A sticks out less.
    let word = 5 + (letters + scale) / scale;
    let corner = area.top_left + area.size;
    let middle = corner - Point::new(3 + word.max(11), 14);
    let pad = Pad {
        words: [None, None, Some(""), Some(back)],
        ..Pad::default()
    };
    pad.draw(screen, middle)
}

/// Parts a quarter of a turn has, see [`turn`].
const QUARTER: u32 = 256;

/// How far round `p` is from the top on, as a clock's hand goes: near enough
/// to tell where a ring's closed to, without an angle.
fn turn(p: Point) -> u32 {
    let (x, y) = (p.x.unsigned_abs(), p.y.unsigned_abs());
    let (quarter, along, across) = match () {
        _ if p.x >= 0 && p.y < 0 => (0, x, y),
        _ if p.x > 0 => (1, y, x),
        _ if p.y > 0 => (2, x, y),
        _ => (3, y, x),
    };
    quarter * QUARTER + along * QUARTER / (along + across).max(1)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Once round, a clock's hand passes each point later than the one before.
    #[test]
    fn a_ring_closes_as_a_clock_goes() {
        let round = [
            (0, -5),
            (3, -4),
            (5, 0),
            (4, 3),
            (0, 5),
            (-4, 3),
            (-5, 0),
            (-3, -4),
        ];
        let turns = round.map(|(x, y)| turn(Point::new(x, y)));
        assert!(turns.is_sorted_by(|a, b| a < b), "{turns:?}");
        assert_eq!((turns[0], turns[2], turns[4]), (0, QUARTER, 2 * QUARTER));
        assert!(turns[7] < 4 * QUARTER);
    }
}
