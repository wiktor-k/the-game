//! Weather over a map: clouds' shadows drifting across it, on maps with the
//! `clouds` property, on rainy days rain on maps with `rain`, and snow on
//! those with `snow`, hard on such days.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    actor::SUBPX,
    assets::{CLOUD, CLOUD_CORE, CLOUD_SIZE, RAIN, RAIN_FLOOR, SNOW},
    dark::{DIM, Light, light_at},
    scaled::dim,
};

/// Most clouds at once.
pub const MAX_CLOUDS: usize = 4;
/// How fast clouds drift right, in subpixels a tick: across the view in
/// half a minute.
const DRIFT: i32 = 1;
/// How light it is under a cloud's edge and middle, and in the rain or hard
/// snow, in eighths.
const EDGE: u8 = 7;
const SHADE: u8 = 6;
const RAINY: u8 = 7;
/// How much a tint changes a tick, of 255: a second and a half at most.
const TINTING: u8 = 3;

/// What falls: so many at once, how fast, in subpixels a tick, and for how
/// long one shows where it landed, in ticks.
struct Falls {
    count: usize,
    fall: Point,
    landed: u16,
}

/// Rain, a little to the left; snow, slowly; and hard, on the wind.
const RAINS: Falls = Falls {
    count: 24,
    fall: Point::new(-8, 48),
    landed: 15,
};
const SNOWS: Falls = Falls {
    count: 20,
    fall: Point::new(-2, 7),
    landed: 48,
};
const SNOWS_HARD: Falls = Falls {
    count: MAX_DROPS,
    fall: Point::new(-20, 18),
    landed: 24,
};
/// Most drops or flakes at once.
const MAX_DROPS: usize = 56;
/// Flakes of `SNOW` as they fall, by size, and melting after them.
const FLAKES: u16 = 4;
const MELTING: u16 = 3;
/// A frame of `RAIN` and `RAIN_FLOOR`, three side by side, and of `SNOW`.
const FRAME: Size = Size::new(8, 8);

struct Cloud {
    /// Its top left on the map, in subpixels.
    at: Point,
    /// Mirrored, so they're not all alike.
    flip: bool,
}

struct Drop {
    /// Its top left on the map, in subpixels, and the row it lands on.
    at: Point,
    ground: i32,
    /// Ticks since it landed, while it splashes, or melts.
    splash: Option<u16>,
}

pub struct Weather {
    clouds: heapless::Vec<Cloud, MAX_CLOUDS>,
    count: usize,
    /// Whether it rains, or snows hard.
    wet: bool,
    /// Whether it snows, not rains.
    cold: bool,
    drops: heapless::Vec<Drop, MAX_DROPS>,
    /// Its colours faded, as in a memory.
    pub faded: bool,
    /// How much red, green and blue there is, of 255, and what it's going
    /// to, see [`Weather::set_tint`].
    tint: ([u8; 3], [u8; 3]),
    /// Their own numbers, so the weather doesn't change the game's.
    rng: u32,
}

impl Weather {
    /// `clouds` clouds (at most `MAX_CLOUDS`) and rain if `wet`, or where
    /// it's `cold` snow, hard if `wet`; scattered over the view by the first
    /// update.
    pub fn new(clouds: u8, wet: bool, cold: bool) -> Self {
        Self {
            clouds: heapless::Vec::new(),
            count: usize::from(clouds).min(MAX_CLOUDS),
            wet,
            cold,
            drops: heapless::Vec::new(),
            faded: false,
            tint: ([u8::MAX; 3], [u8::MAX; 3]),
            rng: 0x9e37_79b9,
        }
    }

    /// From now on `clouds` clouds (at most `MAX_CLOUDS`): more drift in
    /// from the left, those too many go.
    pub fn set_clouds(&mut self, clouds: u8) {
        self.count = usize::from(clouds).min(MAX_CLOUDS);
        self.clouds.truncate(self.count);
    }

    /// From now on this much red, green and blue, of 255: slowly, or `at_once`.
    pub fn set_tint(&mut self, tint: [u8; 3], at_once: bool) {
        self.tint.1 = tint;
        if at_once {
            self.tint.0 = tint;
        }
    }

    /// Whether it's still going to another tint.
    pub fn tinting(&self) -> bool {
        self.tint.0 != self.tint.1
    }

    /// How many clouds, and whether it rains, or snows hard.
    #[cfg(test)]
    pub fn wanted(&self) -> (usize, bool) {
        (self.count, self.wet)
    }

    /// Rain, or hard snow, from now on, or not.
    pub fn set_rain(&mut self, wet: bool) {
        self.wet = wet;
        self.drops.clear();
    }

    /// What falls, if anything.
    fn falls(&self) -> Option<&'static Falls> {
        match (self.cold, self.wet) {
            (false, false) => None,
            (false, true) => Some(&RAINS),
            (true, false) => Some(&SNOWS),
            (true, true) => Some(&SNOWS_HARD),
        }
    }

    /// A tick, with the camera showing `view` of the map: clouds that drift
    /// out of it come again from its left, drops that land splash and fall
    /// again from its top. They splash only where `bare` (not on tree tops
    /// or roofs); elsewhere they just fall again.
    pub fn update(&mut self, view: &Rectangle, bare: impl Fn(Point) -> bool) {
        let (now, to) = &mut self.tint;
        for (now, to) in now.iter_mut().zip(to) {
            *now = match *now < *to {
                true => now.saturating_add(TINTING).min(*to),
                false => now.saturating_sub(TINTING).max(*to),
            };
        }
        let (w, h) = (view.size.width as i32, view.size.height as i32);
        let (cw, ch) = (CLOUD_SIZE.width as i32, CLOUD_SIZE.height as i32);
        let top_left = view.top_left;
        // Anywhere a cloud's shadow could reach the view; a new one from the
        // left of it.
        let reach = Rectangle::new(
            top_left - Point::new(cw, ch),
            Size::new((w + 2 * cw) as u32, (h + 2 * ch) as u32),
        );
        while self.clouds.len() < self.count {
            let roll = self.roll();
            let x = top_left.x - cw + (roll % (w + cw) as u32) as i32;
            let cloud = self.cloud(x, top_left.y, h);
            let _ = self.clouds.push(cloud);
        }
        for i in 0..self.clouds.len() {
            self.clouds[i].at.x += DRIFT;
            if !reach.contains(self.clouds[i].at / SUBPX) {
                self.clouds[i] = self.cloud(top_left.x - cw, top_left.y, h);
            }
        }
        let Some(falls) = self.falls() else {
            return;
        };
        while self.drops.len() < falls.count {
            let roll = self.roll();
            let y = top_left.y - FRAME.height as i32 + (roll % h as u32) as i32;
            let drop = self.drop(top_left.x, w, y, top_left.y + h);
            let _ = self.drops.push(drop);
        }
        for i in 0..self.drops.len() {
            let drop = &mut self.drops[i];
            match drop.splash {
                Some(t) if t < falls.landed => drop.splash = Some(t + 1),
                Some(_) => self.drops[i] = self.drop(top_left.x, w, top_left.y, top_left.y + h),
                None => {
                    drop.at += falls.fall;
                    let at = drop.at / SUBPX;
                    if at.y < drop.ground {
                    } else if bare(Point::new(at.x, drop.ground)) {
                        drop.splash = Some(0);
                    } else {
                        self.drops[i] = self.drop(top_left.x, w, top_left.y, top_left.y + h);
                    }
                }
            }
        }
    }

    /// A cloud with its left edge at `x`, somewhere down the `h` rows from
    /// `top` it can shade.
    fn cloud(&mut self, x: i32, top: i32, h: i32) -> Cloud {
        let roll = self.roll();
        let ch = CLOUD_SIZE.height as i32;
        let y = top - ch / 2 + ((roll >> 8) % (h + ch / 2) as u32) as i32;
        Cloud {
            at: Point::new(x, y) * SUBPX,
            flip: roll & 1 != 0,
        }
    }

    /// A drop falling from a little above `top`, somewhere along the `w`
    /// columns from `left`, landing somewhere above `bottom`.
    fn drop(&mut self, left: i32, w: i32, top: i32, bottom: i32) -> Drop {
        let roll = self.roll();
        // From a bit to the right too, as it falls to the left.
        let x = left + (roll % (w as u32 + 16)) as i32;
        let ground = top + ((roll >> 12) % (bottom - top).max(1) as u32) as i32;
        Drop {
            at: Point::new(x, top - FRAME.height as i32) * SUBPX,
            ground,
            splash: None,
        }
    }

    fn roll(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Whether it does anything to the light.
    fn shades(&self) -> bool {
        self.wet || !self.clouds.is_empty()
    }

    /// How light it is at `p` on the map, in eighths: less in the rain or
    /// hard snow and
    /// under a cloud, the most under its middle.
    fn light(&self, p: Point) -> u8 {
        let mut light = 8;
        for cloud in &self.clouds {
            let at = p - cloud.at / SUBPX;
            let (w, h) = (CLOUD_SIZE.width as i32, CLOUD_SIZE.height as i32);
            if !(0..w).contains(&at.x) || !(0..h).contains(&at.y) {
                continue;
            }
            let x = if cloud.flip { w - 1 - at.x } else { at.x };
            let bit = 1u128 << x;
            if CLOUD_CORE[at.y as usize] & bit != 0 {
                light = SHADE;
                break;
            }
            if CLOUD[at.y as usize] & bit != 0 {
                light = light.min(EDGE);
            }
        }
        if self.wet {
            light = light * RAINY / 8;
        }
        light
    }

    /// What falls, and splashes or melts, `d` in map coordinates.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let Some(falls) = self.falls() else {
            return Ok(());
        };
        for drop in &self.drops {
            // Its frame as it falls, and those it goes through landed.
            let (sheet, falling, landed, frames) = match self.cold {
                true => (&SNOW, drop.ground as u16 % FLAKES, FLAKES, MELTING),
                false => match drop.splash {
                    Some(_) => (&RAIN_FLOOR, 0, 0, 3),
                    None => (&RAIN, (drop.at.y / SUBPX % 3) as u16, 0, 3),
                },
            };
            let (frame, at) = match drop.splash {
                Some(t) => (
                    landed + (t * frames / falls.landed).min(frames - 1),
                    Point::new(drop.at.x / SUBPX, drop.ground),
                ),
                None => (falling, drop.at / SUBPX),
            };
            let src = Rectangle::new(Point::new(i32::from(frame) * 8, 0), FRAME);
            sheet.draw(d, src, at)?;
        }
        Ok(())
    }
}

/// `c` as in an old picture: half of it, half brown by how light it is.
fn faded(c: Rgb565) -> Rgb565 {
    let (r, g, b) = (u16::from(c.r()), u16::from(c.g()), u16::from(c.b()));
    let light = lightness(c);
    let mix = |c: u16, brown: u16| ((c + brown) / 2) as u8;
    Rgb565::new(
        mix(r, light / 2),
        mix(g, light * 15 / 16),
        mix(b, light * 3 / 8),
    )
}

/// `c` with so much of its red, green and blue, of 255.
fn tinted(c: Rgb565, [r, g, b]: [u8; 3]) -> Rgb565 {
    let part = |c: u8, of: u8| (u16::from(c) * (u16::from(of) + 1) / 256) as u8;
    Rgb565::new(part(c.r(), r), part(c.g(), g), part(c.b(), b))
}

/// The colour of a lantern's light: a tint, warm and a little dim.
const LAMPLIGHT: [u8; 3] = [255, 214, 140];

/// `tint` where a light someone carries is so bright, see [`light_at`]:
/// lamplight, half of it at its edge, and never darker than it was.
fn by_light(tint: [u8; 3], light: u8) -> [u8; 3] {
    if light == 0 {
        return tint;
    }
    core::array::from_fn(|i| {
        let lit = tint[i].max(LAMPLIGHT[i]);
        match light {
            DIM => tint[i].midpoint(lit),
            _ => lit,
        }
    })
}

/// How far a [`Wash`] goes, of 12: a fifth or so of the field's own colours
/// left, to tell things apart.
pub const WASHED: u16 = 10;

/// The field turning to shades of a colour: red, green and blue, of 255, and
/// how far it's got, up to [`WASHED`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wash {
    pub colour: [u8; 3],
    pub by: u16,
}

impl Wash {
    /// `c` so far on the way to the colour, as light as `c` is.
    fn on(self, c: Rgb565) -> Rgb565 {
        let (light, by) = (u32::from(lightness(c)), u32::from(self.by));
        let part = |c: u8, most: u32, of: u8| {
            let washed = light * most * u32::from(of) / 64 / 255;
            ((u32::from(c) * (12 - by) + washed * by) / 12) as u8
        };
        let [r, g, b] = self.colour;
        Rgb565::new(part(c.r(), 32, r), part(c.g(), 64, g), part(c.b(), 32, b))
    }
}

/// How light `c` is, of 64, the eye taking green for lightest.
fn lightness(c: Rgb565) -> u16 {
    (u16::from(c.r()) * 6 + u16::from(c.g()) * 6 + u16::from(c.b()) * 2) / 10
}

/// Draw target that darkens what's drawn through it where the weather
/// does: under clouds, in the rain; and tints it. In map coordinates.
pub struct Shaded<'a, D> {
    pub inner: &'a mut D,
    pub weather: &'a Weather,
    /// Lights that keep a tint off, see [`by_light`].
    pub carried: &'a [Light],
    /// Over all that, a spell's colour.
    pub wash: Option<Wash>,
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Shaded<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Shaded<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let weather = self.weather;
        let (tint, _) = weather.tint;
        let carried = self.carried;
        if let Some(wash) = self.wash {
            let pixels = pixels.into_iter().map(|Pixel(p, c)| {
                let c = if weather.faded { faded(c) } else { c };
                let tint = by_light(tint, light_at(p, carried));
                Pixel(p, wash.on(tinted(dim(c, weather.light(p)), tint)))
            });
            return self.inner.draw_iter(pixels);
        }
        if tint != [u8::MAX; 3] {
            let pixels = pixels.into_iter().map(|Pixel(p, c)| {
                let c = if weather.faded { faded(c) } else { c };
                let tint = by_light(tint, light_at(p, carried));
                Pixel(p, tinted(dim(c, weather.light(p)), tint))
            });
            return self.inner.draw_iter(pixels);
        }
        if weather.faded {
            let pixels = pixels.into_iter().map(|Pixel(p, c)| Pixel(p, faded(c)));
            return self.inner.draw_iter(pixels);
        }
        if !weather.shades() {
            return self.inner.draw_iter(pixels);
        }
        let pixels = pixels
            .into_iter()
            .map(|Pixel(p, c)| Pixel(p, dim(c, weather.light(p))));
        self.inner.draw_iter(pixels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Washed red, white is nearly red and grass too, each as light as it
    /// was; not begun, it's as it is.
    #[test]
    fn a_wash_keeps_what_is_light() {
        let red = |by| Wash {
            colour: [255, 0, 0],
            by,
        };
        let (white, grass) = (Rgb565::WHITE, Rgb565::new(14, 40, 6));
        assert_eq!([red(0).on(white), red(0).on(grass)], [white, grass]);
        let [white, grass] = [white, grass].map(|c| red(WASHED).on(c));
        for c in [white, grass] {
            assert!(c.r() * 2 > c.g() && c.r() > c.b(), "{c:?}");
        }
        assert!(white.r() > grass.r());
    }

    /// Clouds keep drifting over the view, darkening what's under them;
    /// the rain keeps falling and splashing.
    #[test]
    fn clouds_drift_over_and_rain_keeps_falling() {
        let mut weather = Weather::new(2, true, false);
        let view = Rectangle::new(Point::new(100, 100), Size::new(120, 120));
        let mut shaded = 0;
        let mut splashes = 0;
        for t in 0..20_000 {
            weather.update(&view, |_| true);
            if t % 100 == 0 {
                let under = view
                    .points()
                    .step_by(7)
                    .filter(|&p| weather.light(p) < RAINY);
                shaded += under.count();
            }
            splashes += weather.drops.iter().filter(|d| d.splash == Some(0)).count();
        }
        assert_eq!(weather.clouds.len(), 2);
        assert!(shaded > 0, "never a cloud over the view");
        assert!(splashes > 1000, "{splashes} splashes");
        // No clouds, no rain: the same light everywhere.
        let mut clear = Weather::new(0, false, false);
        clear.update(&view, |_| true);
        assert!(!clear.shades());
    }

    /// Drops splash only on bare ground, not on tree tops or roofs: under
    /// those they fall again.
    #[test]
    fn rain_splashes_only_on_bare_ground() {
        let mut weather = Weather::new(0, true, false);
        let view = Rectangle::new(Point::zero(), Size::new(120, 120));
        let bare = |p: Point| p.x < 60;
        for _ in 0..5_000 {
            weather.update(&view, bare);
            for drop in weather.drops.iter().filter(|d| d.splash.is_some()) {
                assert!(bare(Point::new(drop.at.x / SUBPX, drop.ground)));
            }
        }
        assert_eq!(weather.drops.len(), RAINS.count, "they keep falling");
    }

    /// Where it's cold it snows, hard in place of rain, and never clears
    /// up altogether.
    #[test]
    fn it_snows_where_its_cold() {
        let mut weather = Weather::new(0, false, true);
        let view = Rectangle::new(Point::zero(), Size::new(120, 120));
        weather.update(&view, |_| true);
        assert_eq!(weather.drops.len(), SNOWS.count);
        assert!(!weather.shades());
        weather.set_rain(true);
        weather.update(&view, |_| true);
        assert_eq!(weather.drops.len(), SNOWS_HARD.count);
        assert!(weather.shades());
        weather.set_rain(false);
        for _ in 0..5_000 {
            weather.update(&view, |_| true);
        }
        assert_eq!(weather.drops.len(), SNOWS.count, "it keeps falling");
    }
}
