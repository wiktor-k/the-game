use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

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
