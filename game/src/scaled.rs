use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Draw target that darkens everything: `light` eighths of the colours, for
/// fading out and in.
pub struct Dim<'a, D> {
    pub inner: &'a mut D,
    pub light: u8,
}

fn dim(color: Rgb565, light: u8) -> Rgb565 {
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
