//! Bars of HP and MP, small enough to go under someone's sprite.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{GREEN, RED, WHITE, YELLOW, scaled::mix};

/// The colour of MP, and of some to come.
pub const MP: Rgb565 = Rgb565::new(5, 20, 27);
pub const COMING_MP: Rgb565 = Rgb565::new(17, 52, 31);

/// How big a bar is, its edge too: as wide as a sprite but a pixel at its
/// sides, so neighbours' don't touch.
pub const BAR: Size = Size::new(14, 4);

/// The colours of `hp` HP of `max`, and of what's to come up to `to`: green,
/// yellow below a half, red below a quarter, each as it'd be, what's to come a
/// little paler.
pub fn health_colors(hp: u16, to: u16, max: u16) -> (Rgb565, Rgb565) {
    let color = |hp: u16| match u32::from(hp) * 4 / u32::from(max.max(1)) {
        0 => RED,
        1 => YELLOW,
        _ => GREEN,
    };
    (color(hp), mix(color(to), WHITE, 5))
}

/// A health bar centred on `at`, its top.
pub fn health<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    hp: u16,
    max: u16,
) -> Result<(), D::Error> {
    bar(d, at, (hp, hp, max), health_colors(hp, hp, max))
}

/// Someone's HP and MP, of the most they have, a bar under the other, centred on
/// `at`, their top.
pub fn bars<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    (hp, most_hp): (u16, u16),
    (mp, most_mp): (u16, u16),
) -> Result<(), D::Error> {
    health(d, at, hp, most_hp)?;
    let below = at + Point::new(0, BAR.height as i32 - 1);
    bar(d, below, (mp, mp, most_mp), (MP, COMING_MP))
}

/// A bar centred on `at`, its top, filled as far as `now` in the first
/// colour, then as far as `to` in the second, a pixel at least; full, it's
/// `most`.
pub fn bar<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    filled: (u16, u16, u16),
    colors: (Rgb565, Rgb565),
) -> Result<(), D::Error> {
    bar_on(d, at, filled, colors, Rgb565::BLACK)
}

/// The same, `empty` where there's nothing in it.
pub fn bar_on<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    (now, to, most): (u16, u16, u16),
    (color, coming): (Rgb565, Rgb565),
    empty: Rgb565,
) -> Result<(), D::Error> {
    let frame = Rectangle::new(at - Point::new(BAR.width as i32 / 2, 0), BAR);
    d.fill_solid(&frame, Rgb565::BLACK)?;
    let inside = BAR - Size::new(2, 2);
    let filled = |n: u16| (u32::from(n) * inside.width).div_ceil(u32::from(most.max(1)));
    let end = filled(to).min(inside.width);
    let start = match to > now {
        true => filled(now).min(end.saturating_sub(1)),
        false => end,
    };
    let part = |from: u32, to: u32| {
        let corner = frame.top_left + Point::new(1 + from as i32, 1);
        Rectangle::new(corner, Size::new(to - from, inside.height))
    };
    d.fill_solid(&part(0, start), color)?;
    d.fill_solid(&part(start, end), coming)?;
    d.fill_solid(&part(end, inside.width), empty)
}
