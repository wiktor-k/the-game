use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Draw target that darkens everything: `light` eighths of the colours, for
/// fading out and in.
pub struct Dim<'a, D> {
    pub inner: &'a mut D,
    pub light: u8,
}

pub(crate) fn dim(color: Rgb565, light: u8) -> Rgb565 {
    if light >= 8 {
        return color;
    }
    let part = |c: u8| (u16::from(c) * u16::from(light) / 8) as u8;
    Rgb565::new(part(color.r()), part(color.g()), part(color.b()))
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

/// Draw target that turns everything grey while `on` is, as when Scan★
/// reveals: what's revealed is drawn with it off meanwhile, in colour.
pub struct Gray<'a, D> {
    pub inner: &'a mut D,
    pub on: &'a core::cell::Cell<bool>,
}

fn gray(color: Rgb565, on: bool) -> Rgb565 {
    if !on {
        return color;
    }
    let (r, g, b) = (
        u32::from(color.r()) << 3,
        u32::from(color.g()) << 2,
        u32::from(color.b()) << 3,
    );
    let y = (77 * r + 150 * g + 29 * b) >> 8;
    Rgb565::new((y >> 3) as u8, (y >> 2) as u8, (y >> 3) as u8)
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

/// A shadow's shape, a row of 12 pixels each, the leftmost the highest bit.
const SHADOW: [u16; 7] = [0x0f0, 0x7fe, 0xfff, 0xfff, 0xfff, 0x7fe, 0x0f0];
pub const SHADOW_SIZE: Size = Size::new(12, 7);
/// How light the ground is in a shadow, in eighths.
const SHADOW_LIGHT: u8 = 5;

/// Draw target that draws only inside a shadow with its top left at `at`,
/// darker: the ground drawn again through it is the ground in the shade.
pub struct Shade<'a, D> {
    pub inner: &'a mut D,
    pub at: Point,
    /// Whether what's drawn now is darkened, or only drawn as it is: the
    /// ground is, what stands on it isn't.
    pub dark: bool,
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
        let (at, light) = (self.at, if self.dark { SHADOW_LIGHT } else { 8 });
        let inside = move |p: Point| {
            let Point { x, y } = p - at;
            (0..12).contains(&x) && (0..7).contains(&y) && SHADOW[y as usize] & (0x800 >> x) != 0
        };
        let pixels = pixels
            .into_iter()
            .filter(|&Pixel(p, _)| inside(p))
            .map(|Pixel(p, c)| Pixel(p, dim(c, light)));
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
/// the pixels next to it, up, down or to the side, it leaves empty.
pub fn ring<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: Rectangle,
    color: Rgb565,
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
        let ring = (row << 1 | row >> 1 | above | below) & !row;
        (0..64)
            .filter(move |x| ring & 1 << x != 0)
            .map(move |x| Pixel(area.top_left + Point::new(x, y as i32), color))
    });
    d.draw_iter(pixels)
}
