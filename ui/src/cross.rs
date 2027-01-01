//! What the d-pad's arms do for now, each with a word, and the rainbow through
//! the rarest of them.

use core::sync::atomic::Ordering;

use embedded_graphics::{
    mono_font::MonoTextStyle,
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle, Triangle},
    text::{Baseline, Text},
};

use crate::{
    CLOCK, HINT_FONT, WHITE,
    pad::CORNER,
    scaled::{self, Scaled},
};

/// The arms of the d-pad that do something, an arrow and a word each.
#[derive(Default)]
pub struct Cross<'a> {
    /// What Up does, in a rainbow, over what Left does.
    pub up: Option<&'a str>,
    pub left: Option<&'a str>,
    /// Whether their black outline has its corners softened, see
    /// [`crate::Pad::soft`].
    pub soft: bool,
}

/// How big an arrow is, and a row with its word, in the game's pixels.
const ARROW: i32 = 5;
const ROW: i32 = 8;

impl Cross<'_> {
    /// Draws them up from `corner`, the lower left one: the words and the
    /// outlines in the screen's own pixels, as the buttons'.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        corner: Point,
    ) -> Result<(), D::Error> {
        let scale = screen.scale() as i32;
        let corners = self.soft.then_some(CORNER);
        let letter = HINT_FONT.character_size;
        let arms = [(self.left, false), (self.up, true)];
        let arms = arms.into_iter().filter_map(|(word, up)| Some((word?, up)));
        for (row, (word, up)) in arms.enumerate() {
            let at = (corner - Point::new(0, ROW * row as i32 + ARROW)) * scale;
            // Pointing one way, flat on the other, like the pad's arm.
            let (long, half) = (ARROW * scale - 1, (ARROW * scale - 1) / 2);
            let (tip, wings, block) = match up {
                true => (
                    Point::new(half, 0),
                    [Point::new(0, half), Point::new(long, half)],
                    Rectangle::with_corners(at + Point::new(0, half), at + Point::new(long, long)),
                ),
                false => (
                    Point::new(0, half),
                    [Point::new(half, 0), Point::new(half, long)],
                    Rectangle::with_corners(at + Point::new(half, 0), at + Point::new(long, long)),
                ),
            };
            let fill = PrimitiveStyle::with_fill(WHITE);
            let head = Triangle::new(at + tip, at + wings[0], at + wings[1]).into_styled(fill);
            let block = block.into_styled(fill);
            let style = MonoTextStyle::new(&HINT_FONT, WHITE);
            let down = (ARROW * scale - letter.height as i32) / 2;
            let from = at + Point::new((ARROW + 2) * scale, down);
            let word = Text::with_baseline(word, from, style, Baseline::Top);
            let d = screen.inner();
            let area = Rectangle::new(at, Size::new_equal(ARROW as u32 * scale as u32)).offset(1);
            scaled::ring(d, area, Rgb565::BLACK, corners, |mask| {
                head.draw(mask)?;
                block.draw(mask)
            })?;
            scaled::ring(
                d,
                word.bounding_box().offset(1),
                Rgb565::BLACK,
                corners,
                |mask| word.draw(mask).map(drop),
            )?;
            if up {
                let mut d = Rainbow::new(d, 14 * scale);
                head.draw(&mut d)?;
                block.draw(&mut d)?;
                word.draw(&mut d)?;
            } else {
                head.draw(d)?;
                block.draw(d)?;
                word.draw(d)?;
            }
        }
        Ok(())
    }
}

/// How long a rainbow takes to run through once, in ticks.
const RUN: i32 = 48;

/// Draws in a rainbow running down to the right, whatever the colour: as
/// bright as that, white being the brightest, so a dark one where it's dark.
pub struct Rainbow<'a, D> {
    inner: &'a mut D,
    /// How far it is from a colour to the same again, in `inner`'s pixels.
    wide: i32,
}

impl<'a, D> Rainbow<'a, D> {
    pub fn new(inner: &'a mut D, wide: i32) -> Self {
        Self { inner, wide }
    }

    /// Its colour at `p`, for `color`.
    fn at(&self, p: Point, color: Rgb565) -> Rgb565 {
        let t = (CLOCK.load(Ordering::Relaxed) as i32).rem_euclid(RUN);
        let along = (p.x + p.y) * 256 / self.wide - t * 256 / RUN;
        // Red, green and blue in turn, each fading into the next, none all
        // gone: as pale as in the games that have them.
        let part = |from: i32| {
            let off = ((along + from).rem_euclid(256) - 128).abs();
            (off * 6 - 256).clamp(0, 256).max(112)
        };
        let light = i32::from(color.g());
        let shade = |most: i32, from| (part(from) * most * light / (256 * 63)) as u8;
        Rgb565::new(shade(31, 0), shade(63, 85), shade(31, 171))
    }
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Rainbow<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Rainbow<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            let color = self.at(p, color);
            self.inner.draw_iter([Pixel(p, color)])?;
        }
        Ok(())
    }
}
