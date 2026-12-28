//! The action buttons, as on the pad, with what each does.

use embedded_graphics::{
    mono_font::{MonoFont, MonoTextStyle, ascii::FONT_5X7},
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Circle, PrimitiveStyle, Rectangle},
    text::{Baseline, Text},
};

use crate::{
    GREY, WHITE,
    scaled::{Dim, Scaled},
};

/// The words by the buttons, smaller than the buttons' letters.
pub const HINT_FONT: MonoFont = FONT_5X7;
/// The word of what can't be done yet: greyer than what can, lighter than
/// its button, to read on sand too.
const UNLIT: Rgb565 = Rgb565::new(24, 48, 25);
/// The action buttons round `middle`: X, Y, A and B lit with what each does
/// beside it in a word, if anything, Y `grey` if it can't be done yet;
/// `light` eighths bright. Those that do nothing are empty `rings`, or not
/// there at all. The words are in the screen's own pixels, thinner
/// than the game's.
pub fn draw_pad<D: DrawTarget<Color = Rgb565>>(
    screen: &mut Scaled<D>,
    middle: Point,
    [x, y, a, b]: [Option<&str>; 4],
    rings: bool,
    grey: bool,
    light: u8,
) -> Result<(), D::Error> {
    let scale = screen.scale() as i32;
    let letter = HINT_FONT.character_size.width as i32;
    // As on a pad: X up, Y left, A right, B down: empty rings, but when
    // lit with their letters, three pixels by five, a row a number.
    let buttons = [
        (0, -7, x, [5, 5, 2, 5, 5]),
        (-7, 0, y, [5, 5, 2, 2, 2]),
        (7, 0, a, [2, 5, 7, 5, 5]),
        (0, 7, b, [6, 5, 6, 5, 6]),
    ];
    for (dx, dy, does, letters) in buttons {
        let centre = middle + Point::new(dx, dy);
        let mut d = Dim {
            inner: &mut *screen,
            light,
        };
        let Some(word) = does else {
            if !rings {
                continue;
            }
            Circle::with_center(centre, 7)
                .into_styled(PrimitiveStyle::with_stroke(GREY, 1))
                .draw(&mut d)?;
            continue;
        };
        let (color, said) = match grey && dx < 0 {
            true => (GREY, UNLIT),
            false => (WHITE, WHITE),
        };
        Circle::with_center(centre, 7)
            .into_styled(PrimitiveStyle::with_fill(color))
            .draw(&mut d)?;
        let pixels = (0..5).flat_map(|row| {
            (0..3)
                .filter(move |col| letters[row] & (4 >> col) != 0)
                .map(move |col| Pixel(centre + Point::new(col - 1, row as i32 - 2), Rgb565::BLACK))
        });
        d.draw_iter(pixels)?;
        // Beside it: Y's to its left, the others' to their right.
        let mut d = Dim {
            inner: screen.inner(),
            light,
        };
        let left = match dx {
            ..0 => -4 * scale - word.len() as i32 * letter,
            _ => 5 * scale + 1,
        };
        let up = (HINT_FONT.character_size.height as i32 - scale) / 2;
        let at = centre * scale + Point::new(left, -up);
        for (off, color) in [(1, Rgb565::BLACK), (0, said)] {
            let style = MonoTextStyle::new(&HINT_FONT, color);
            Text::with_baseline(word, at + Point::new_equal(off), style, Baseline::Top)
                .draw(&mut d)?;
        }
    }
    Ok(())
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
    draw_pad(
        screen,
        middle,
        [None, None, Some(""), Some(back)],
        true,
        false,
        8,
    )
}
