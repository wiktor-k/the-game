//! Dark maps, the `dark` property: black but around lights, as in a cave in
//! Link to the Past. Torches on the walls light a circle round them, the
//! leader a small one; Fire cast on the map lights a wide one round the
//! party, the lantern, till the map's left.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{assets::FX_EMBER, scaled::dim};

/// How far a torch lights, and the lantern, give or take a flicker; the
/// leader's own glow without it; and the dimmer band at the edge of each.
pub const TORCH_LIGHT: i32 = 48;
pub const LANTERN: i32 = 72;
pub const GLOW: i32 = 16;
const EDGE: i32 = 6;
/// How far from a torch's flame it's brighter still.
const HALO: i32 = 13;
/// How light it is where lights reach, and at their edges, in eighths; and
/// in a halo, [`lit`]: all of it, and warm.
const LIT: u8 = 6;
pub const DIM: u8 = 2;
const BRIGHT: u8 = 8;
/// How much further than that fire lights as it flickers, one after another
/// and over again, [`FLICKER_MS`] each: a torch half of it.
const FLICKER: [i32; 8] = [0, 2, -1, 1, -2, 2, 0, -2];
const FLICKER_MS: u32 = 90;
/// Most lights counted at once: those nearest the view first.
pub const MAX_LIGHTS: usize = 12;
/// The frames of `FX_EMBER`, a flame, burning tall, and how long each shows.
const BURNING: core::ops::Range<u32> = 1..6;
const FLAME_MS: u32 = 110;
const STICK: Rgb565 = Rgb565::new(18, 30, 8);
const OUTLINE: Rgb565 = Rgb565::new(3, 6, 3);

/// A light: its middle, how far it reaches, and how far it's brighter
/// still, round a torch's flame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Light {
    at: Point,
    reach: i32,
    halo: i32,
}

impl Light {
    /// One without a halo.
    fn plain(at: Point, reach: i32) -> Self {
        Self { at, reach, halo: 0 }
    }

    /// Someone's own at `time_ms`, see [`crate::npc::NpcDef::glows`]:
    /// flickering, the `n`th out of step with the others.
    pub fn carried(at: Point, reach: i32, n: usize, time_ms: u32) -> Self {
        Self::plain(at, reach + flicker(n, time_ms) / 2)
    }
}

pub type Lights = heapless::Vec<Light, MAX_LIGHTS>;

/// How much further than usual the fire `n` lights at `time_ms`, each out of
/// step with the others.
fn flicker(n: usize, time_ms: u32) -> i32 {
    FLICKER[((time_ms / FLICKER_MS) as usize + n * 3) % FLICKER.len()]
}

/// The lights on a dark map at `time_ms`: round the `leader` the lantern
/// if it's lit, flickering, else a glow; a glow round each of `glowing` (the
/// fighters in a battle: their middle and size); those `carried`; and the
/// `torches` near `view` flickering.
pub fn lights(
    torches: &[Point],
    view: &Rectangle,
    leader: Point,
    lantern: bool,
    glowing: impl Iterator<Item = (Point, i32)>,
    carried: &[Light],
    time_ms: u32,
) -> Lights {
    let mut lights = Lights::new();
    let lit = match lantern {
        true => LANTERN + flicker(0, time_ms),
        false => GLOW,
    };
    let _ = lights.push(Light::plain(leader, lit));
    for (at, size) in glowing {
        let _ = lights.push(Light::plain(at, GLOW.max(size / 2 + 6)));
    }
    for &light in carried {
        let _ = lights.push(light);
    }
    let near = view.offset(TORCH_LIGHT + EDGE + 2);
    for (i, &at) in torches
        .iter()
        .enumerate()
        .filter(|(_, at)| near.contains(**at))
    {
        let flicker = flicker(i + 1, time_ms);
        let _ = lights.push(Light {
            at,
            reach: TORCH_LIGHT + flicker / 2,
            halo: HALO + flicker,
        });
    }
    lights
}

/// How light `p` is among `lights`: [`LIT`], [`DIM`] at an edge, [`BRIGHT`]
/// in a halo, or none.
pub fn light_at(p: Point, lights: &[Light]) -> u8 {
    let mut light = 0;
    for &Light { at, reach, halo } in lights {
        let d = p - at;
        // Most pixels are well away from most lights: no sums for those.
        if d.x.abs() > reach + EDGE || d.y.abs() > reach + EDGE {
            continue;
        }
        let far = d.x * d.x + d.y * d.y;
        if far < halo * halo {
            return BRIGHT;
        }
        if far <= reach * reach {
            light = LIT;
        } else if far <= (reach + EDGE) * (reach + EDGE) {
            light = light.max(DIM);
        }
    }
    light
}

/// `c` as light as `light` says: warmer in a halo.
fn lit(c: Rgb565, light: u8) -> Rgb565 {
    if light < BRIGHT {
        return dim(c, light);
    }
    let up = |c: u8, max: u8, by: u8| c + (max - c) / by;
    Rgb565::new(up(c.r(), 31, 3), up(c.g(), 63, 5), c.b())
}

/// Draw target that blacks out what's away from `lights`, when `on`.
pub struct Dark<'a, D> {
    pub inner: &'a mut D,
    pub on: bool,
    pub lights: &'a [Light],
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Dark<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        if !self.on {
            return self.inner.draw_iter(pixels);
        }
        let lights = self.lights;
        let pixels = (pixels.into_iter()).map(|Pixel(p, c)| Pixel(p, lit(c, light_at(p, lights))));
        self.inner.draw_iter(pixels)
    }
}

impl<D: Dimensions> Dimensions for Dark<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

/// A torch on a wall, its flame's middle at `at`: a stick, and the flame
/// burning on it, the `n`th torch out of step with the others.
pub fn draw_torch<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    n: usize,
    time_ms: u32,
) -> Result<(), D::Error> {
    d.fill_solid(
        &Rectangle::new(at + Point::new(-2, 2), Size::new(4, 8)),
        OUTLINE,
    )?;
    d.fill_solid(
        &Rectangle::new(at + Point::new(-1, 3), Size::new(2, 6)),
        STICK,
    )?;
    let frames = BURNING.end - BURNING.start;
    let frame = BURNING.start + (time_ms / FLAME_MS + n as u32 * 3) % frames;
    FX_EMBER.draw_frame(d, at - Point::new(0, 2), frame as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A lantern someone carries lights as far as they say, and no torch is
    /// left out for it.
    #[test]
    fn carried_ones_light_too() {
        let view = Rectangle::new(Point::zero(), Size::new(240, 240));
        let lamp = Light::carried(Point::new(200, 200), 20, 0, 0);
        let none = core::iter::empty;
        let all = lights(
            &[Point::new(50, 50)],
            &view,
            Point::zero(),
            false,
            none(),
            &[lamp],
            0,
        );
        assert_eq!(all.len(), 3);
        assert_eq!(light_at(Point::new(210, 200), &all), LIT);
        assert_eq!(light_at(Point::new(200, 240), &all), 0);
    }

    /// Lit near a light, dimmer at its edge, black beyond; the lantern
    /// reaches further than the glow; torches far off don't count.
    #[test]
    fn light_falls_off() {
        let one = [Light::plain(Point::new(100, 100), 20)];
        assert_eq!(light_at(Point::new(110, 100), &one), LIT);
        assert_eq!(light_at(Point::new(123, 100), &one), DIM);
        assert_eq!(light_at(Point::new(140, 100), &one), 0);
        let view = Rectangle::new(Point::zero(), Size::new(240, 240));
        let torches = [Point::new(50, 50), Point::new(900, 50)];
        let none = core::iter::empty;
        let lit = lights(&torches, &view, Point::new(120, 120), false, none(), &[], 0);
        assert_eq!(lit.len(), 2, "the far torch counted");
        assert_eq!(lit[0], Light::plain(Point::new(120, 120), GLOW));
        // Brighter by the flame, and it wins where lights meet.
        assert_eq!(light_at(Point::new(52, 50), &lit), BRIGHT);
        assert_eq!(light_at(Point::new(80, 50), &lit), LIT);
        let over = [Light::plain(Point::new(50, 50), 40), lit[1]];
        assert_eq!(light_at(Point::new(52, 50), &over), BRIGHT);
        let lantern = lights(&[], &view, Point::new(120, 120), true, none(), &[], 0);
        assert_eq!(lantern[0].reach, LANTERN);
        // Its edge flickers, a little either way; the glow's is still.
        let reach =
            |lantern, ms| lights(&[], &view, Point::zero(), lantern, none(), &[], ms)[0].reach;
        let over_time = |lantern| (0..20).map(move |n| reach(lantern, n * FLICKER_MS));
        assert_eq!(over_time(true).max(), Some(LANTERN + 2));
        assert_eq!(over_time(true).min(), Some(LANTERN - 2));
        assert!(over_time(false).all(|reach| reach == GLOW));
        // In a battle each fighter glows, a big one wider.
        let fighters = [(Point::new(10, 10), 16), (Point::new(60, 10), 48)].into_iter();
        let lit = lights(&[], &view, Point::new(120, 120), false, fighters, &[], 0);
        assert_eq!(
            &lit[1..],
            [
                Light::plain(Point::new(10, 10), GLOW),
                Light::plain(Point::new(60, 10), 30)
            ]
        );
    }
}
