use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Draw target that darkens everything: `light` eighths of the colours, for
/// fading out and in.
pub struct Dim<'a, D> {
    pub inner: &'a mut D,
    pub light: u8,
}

pub fn dim(color: Rgb565, light: u8) -> Rgb565 {
    if light >= 8 {
        return color;
    }
    let part = |c: u8| (u16::from(c) * u16::from(light) / 8) as u8;
    Rgb565::new(part(color.r()), part(color.g()), part(color.b()))
}

/// `share` eighths of `a` mixed with `b`.
pub fn mix(a: Rgb565, b: Rgb565, share: u8) -> Rgb565 {
    let part = |a: u8, b: u8| {
        let share = u16::from(share);
        ((u16::from(a) * share + u16::from(b) * (8 - share)) / 8) as u8
    };
    Rgb565::new(part(a.r(), b.r()), part(a.g(), b.g()), part(a.b(), b.b()))
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Dim<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Dim<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let light = self.light;
        let pixels = pixels
            .into_iter()
            .map(|Pixel(p, c)| Pixel(p, dim(c, light)));
        self.inner.draw_iter(pixels)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.inner.fill_solid(area, dim(color, self.light))
    }
}

/// Draw target that sways everything outside a circle sideways, a row at
/// a time, as if seen through water: around Scan★, while what's inside
/// stays sharp. Where the rows leave gaps, by the circle and at the
/// screen's sides, what's there still shows, under what swayed over it.
pub struct Wave<'a, D> {
    pub inner: &'a mut D,
    /// The circle that stays still: its centre and radius; none, no wave.
    pub still: &'a core::cell::Cell<Option<(Point, i32)>>,
    /// Ticks, for the wave to roll on.
    pub tick: u32,
    /// How far rows sway at most, up to [`SWAY_MAX`]: less while the wave
    /// starts or dies down.
    pub most: i32,
}

/// How far a row moves, along the wave; the most.
const SWAY: [i8; 12] = [0, 1, 1, 2, 1, 1, 0, -1, -1, -2, -1, -1];
pub const SWAY_MAX: i32 = 2;

/// Where `p` goes on the wave at `tick`, outside the circle `still`, no
/// further than `most`.
fn swayed(p: Point, still: Option<(Point, i32)>, tick: u32, most: i32) -> Point {
    let Some((centre, radius)) = still else {
        return p;
    };
    let d = p - centre;
    if d.x * d.x + d.y * d.y <= radius * radius {
        return p;
    }
    let row = (p.y / 3 + (tick / 4) as i32).rem_euclid(SWAY.len() as i32);
    p + Point::new(i32::from(SWAY[row as usize]).clamp(-most, most), 0)
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Wave<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Wave<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (still, tick, most) = (self.still.get(), self.tick, self.most);
        let Some((centre, radius)) = still.filter(|_| most > 0) else {
            return self.inner.draw_iter(pixels);
        };
        let screen = self.inner.bounding_box();
        let (left, right) = (
            screen.top_left.x,
            screen.top_left.x + screen.size.width as i32,
        );
        let reach = radius + most;
        // Unmoved as well: by the circle, and at the sides.
        let gap = move |p: Point| {
            let d = p - centre;
            let near = d.x * d.x + d.y * d.y <= reach * reach;
            near || p.x < left + most || p.x >= right - most
        };
        let pixels = pixels.into_iter().flat_map(|Pixel(p, c)| {
            let moved = swayed(p, still, tick, most);
            let under = (moved != p && gap(p)).then_some(Pixel(p, c));
            under.into_iter().chain(core::iter::once(Pixel(moved, c)))
        });
        self.inner.draw_iter(pixels)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        match self.still.get() {
            None => self.inner.fill_solid(area, color),
            Some(_) => self.draw_iter(area.points().map(|p| Pixel(p, color))),
        }
    }
}

/// Draw target that turns everything grey, as far as `on` says, as when
/// Scan★ reveals: what's revealed is drawn with it off meanwhile, in
/// colour.
pub struct Gray<'a, D> {
    pub inner: &'a mut D,
    /// How grey, out of [`GRAY_FULL`].
    pub on: &'a core::cell::Cell<u8>,
}

/// All grey, for [`Gray`].
pub const GRAY_FULL: u8 = 16;

/// `color` `amount` of the way to grey, out of [`GRAY_FULL`].
fn gray(color: Rgb565, amount: u8) -> Rgb565 {
    if amount == 0 {
        return color;
    }
    let (r, g, b) = (
        u32::from(color.r()) << 3,
        u32::from(color.g()) << 2,
        u32::from(color.b()) << 3,
    );
    let y = (77 * r + 150 * g + 29 * b) >> 8;
    let (t, full) = (u32::from(amount), u32::from(GRAY_FULL));
    let mix = |c: u32| (c * (full - t) + y * t) / full;
    Rgb565::new(
        (mix(r) >> 3) as u8,
        (mix(g) >> 2) as u8,
        (mix(b) >> 3) as u8,
    )
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Gray<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Gray<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let on = self.on.get();
        let pixels = pixels.into_iter().map(|Pixel(p, c)| Pixel(p, gray(c, on)));
        self.inner.draw_iter(pixels)
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        self.inner.fill_solid(area, gray(color, self.on.get()))
    }
}

/// Someone's shadow: its shape, a row of pixels each, the leftmost the
/// highest bit; and how light the ground is in it, in eighths.
pub const SHADOW: [u16; 7] = [0x0f00, 0x7fe0, 0xfff0, 0xfff0, 0xfff0, 0x7fe0, 0x0f00];
pub const SHADOW_SIZE: Size = Size::new(12, 7);
pub const SHADOW_LIGHT: u8 = 5;

/// A shadow to draw on the ground: its top left and size, its shape, a row
/// of up to 16 pixels each, the leftmost the highest bit, and how light the
/// ground is in it, in eighths.
pub struct Cast<'a> {
    pub at: Point,
    pub size: Size,
    pub shape: &'a [u16],
    pub light: u8,
}

/// Draw target that draws darker inside a shadow with its top left at `at`,
/// and only there, unless `around`: the ground drawn again through it is the
/// ground in the shade.
pub struct Shade<'a, D> {
    pub inner: &'a mut D,
    pub at: Point,
    /// Its shape, a row of up to 16 pixels each, the leftmost the highest
    /// bit, and how light the ground is in it, in eighths.
    pub shape: &'a [u16],
    pub light: u8,
    /// Whether what's drawn now is darkened, or only drawn as it is: the
    /// ground is, what stands on it isn't.
    pub dark: bool,
    /// Whether what's around it is drawn too, as it is.
    pub around: bool,
}

impl<D: DrawTarget<Color = Rgb565>> Dimensions for Shade<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Shade<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (at, light, shape) = (self.at, if self.dark { self.light } else { 8 }, self.shape);
        let inside = move |p: Point| {
            let Point { x, y } = p - at;
            (0..16).contains(&x)
                && usize::try_from(y)
                    .is_ok_and(|y| shape.get(y).is_some_and(|row| row & (0x8000 >> x) != 0))
        };
        let around = self.around;
        let pixels = pixels
            .into_iter()
            .filter_map(|Pixel(p, c)| match inside(p) {
                true => Some(Pixel(p, dim(c, light))),
                false => around.then_some(Pixel(p, c)),
            });
        self.inner.draw_iter(pixels)
    }
}

/// Draw target that enlarges every logical pixel to `scale`×`scale` physical pixels.
///
/// Its size is the physical size divided by `scale`, so code drawing into it
/// automatically sees more or less of the world depending on screen and scale.
pub struct Scaled<'a, D> {
    inner: &'a mut D,
    scale: u32,
}

impl<'a, D: DrawTarget<Color = Rgb565>> Scaled<'a, D> {
    pub fn new(inner: &'a mut D, scale: u32) -> Self {
        assert!(scale > 0);
        Self { inner, scale }
    }

    /// How many of its pixels one of these takes, each way.
    pub fn scale(&self) -> u32 {
        self.scale
    }

    /// What it draws on.
    pub fn inner(&mut self) -> &mut D {
        self.inner
    }
}

impl<D: DrawTarget<Color = Rgb565>> OriginDimensions for Scaled<'_, D> {
    fn size(&self) -> Size {
        self.inner.bounding_box().size / self.scale
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Scaled<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(point, color) in pixels {
            self.fill_solid(&Rectangle::new(point, Size::new(1, 1)), color)?;
        }
        Ok(())
    }

    fn fill_solid(&mut self, area: &Rectangle, color: Self::Color) -> Result<(), Self::Error> {
        let scaled = Rectangle::new(area.top_left * self.scale as i32, area.size * self.scale);
        let visible = scaled.intersection(&self.inner.bounding_box());
        if visible.is_zero_sized() {
            return Ok(());
        }
        self.inner.fill_solid(&visible, color)
    }
}

/// Which pixels get drawn in its area, up to 64 wide and high: to ring
/// them, see [`ring`].
pub struct Mask {
    area: Rectangle,
    rows: [u64; 64],
}

impl Dimensions for Mask {
    fn bounding_box(&self) -> Rectangle {
        self.area
    }
}

impl DrawTarget for Mask {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, _) in pixels {
            let at = p - self.area.top_left;
            if (0..64).contains(&at.x) && (0..64).contains(&at.y) {
                self.rows[at.y as usize] |= 1 << at.x;
            }
        }
        Ok(())
    }
}

/// A ring a pixel wide around what `draw` draws within `area`, in `color`:
/// the pixels next to it, up, down or to the side, it leaves empty; and
/// those next to it only by a corner in `corners`, if any, to smooth it.
pub fn ring<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: Rectangle,
    color: Rgb565,
    corners: Option<Rgb565>,
    draw: impl FnOnce(&mut Mask) -> Result<(), core::convert::Infallible>,
) -> Result<(), D::Error> {
    let mut mask = Mask {
        area,
        rows: [0; 64],
    };
    let _ = draw(&mut mask);
    let rows = &mask.rows;
    let pixels = (0..64).flat_map(|y| {
        let row = rows[y];
        let above = if y > 0 { rows[y - 1] } else { 0 };
        let below = rows.get(y + 1).copied().unwrap_or(0);
        let beside = |row: u64| row << 1 | row >> 1;
        let ring = (beside(row) | above | below) & !row;
        let corner = beside(above | below) & !row & !ring;
        (0..64).filter_map(move |x| {
            let color = match (ring >> x & 1, corner >> x & 1) {
                (1, _) => color,
                (_, 1) => corners?,
                _ => return None,
            };
            Some(Pixel(area.top_left + Point::new(x, y as i32), color))
        })
    });
    d.draw_iter(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Inside the circle nothing moves; outside, rows sway, by the row and
    /// the time, no further than the most allowed.
    #[test]
    fn sways_outside_the_circle() {
        let still = Some((Point::new(50, 50), 10));
        let inside =
            (0..60u32).map(|t| swayed(Point::new(50, 45 + (t % 10) as i32), still, t, SWAY_MAX));
        assert!(inside.into_iter().all(|p| p.x == 50));
        let rows = |most| -> std::vec::Vec<i32> {
            (0..36)
                .map(|y| swayed(Point::new(0, y), still, 0, most).x)
                .collect()
        };
        assert!(
            rows(2).contains(&2) && rows(2).contains(&-2),
            "{:?}",
            rows(2)
        );
        assert!(rows(1).iter().all(|x| x.abs() <= 1) && rows(1).contains(&1));
        assert!(rows(0).iter().all(|&x| x == 0));
        assert_ne!(
            swayed(Point::new(0, 0), still, 0, SWAY_MAX),
            swayed(Point::new(0, 0), still, 4, SWAY_MAX)
        );
        assert_eq!(
            swayed(Point::new(0, 0), None, 4, SWAY_MAX),
            Point::new(0, 0)
        );
    }

    /// Round a pixel: four beside it, and the four at its corners, if
    /// they're wanted.
    #[test]
    fn a_ring_and_its_corners() {
        let area = Rectangle::new(Point::new(10, 10), Size::new(3, 3));
        let dot = |mask: &mut Mask| Pixel(Point::new(11, 11), Rgb565::WHITE).draw(mask);
        let drawn = |corners| -> std::vec::Vec<[u64; 3]> {
            [Rgb565::RED, Rgb565::BLUE]
                .map(|color| {
                    let mut seen = Only {
                        color,
                        mask: Mask {
                            area,
                            rows: [0; 64],
                        },
                    };
                    ring(&mut seen, area, Rgb565::RED, corners, dot).unwrap();
                    core::array::from_fn(|y| seen.mask.rows[y])
                })
                .to_vec()
        };
        assert_eq!(drawn(None), [[0b010, 0b101, 0b010], [0; 3]]);
        assert_eq!(
            drawn(Some(Rgb565::BLUE)),
            [[0b010, 0b101, 0b010], [0b101, 0, 0b101]]
        );
    }

    /// Where something's drawn in one colour.
    struct Only {
        color: Rgb565,
        mask: Mask,
    }

    impl Dimensions for Only {
        fn bounding_box(&self) -> Rectangle {
            self.mask.area
        }
    }

    impl DrawTarget for Only {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            let color = self.color;
            let ours = pixels.into_iter().filter(|Pixel(_, c)| *c == color);
            self.mask.draw_iter(ours)
        }
    }

    /// Grey comes in by degrees: none leaves a colour be, all is grey.
    #[test]
    fn grey_by_degrees() {
        let red = Rgb565::new(31, 0, 0);
        assert_eq!(gray(red, 0), red);
        let (half, full) = (gray(red, GRAY_FULL / 2), gray(red, GRAY_FULL));
        assert!(half.r() < red.r() && half.r() > full.r() && half.g() < full.g());
    }
}
