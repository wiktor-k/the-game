//! Sprite sheets converted from `assets/` by `build.rs`.

use embedded_graphics::{
    pixelcolor::{Rgb565, raw::RawU16},
    prelude::*,
    primitives::Rectangle,
};

/// Colour key for transparent pixels (magenta).
const TRANSPARENT: u16 = 0xF81F;

/// Image in RGB565, little endian.
pub struct Sheet {
    width: u32,
    data: &'static [u8],
}

impl Sheet {
    pub const fn new(width: u32, data: &'static [u8]) -> Self {
        Self { width, data }
    }

    /// Draws the `src` part of the sheet with its top-left corner at `dest`.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        src: Rectangle,
        dest: Point,
    ) -> Result<(), D::Error> {
        let pixels = src.points().filter_map(|p| {
            let i = (p.y as usize * self.width as usize + p.x as usize) * 2;
            let raw = u16::from_le_bytes([self.data[i], self.data[i + 1]]);
            (raw != TRANSPARENT).then(|| Pixel(dest + (p - src.top_left), RawU16::new(raw).into()))
        });
        d.draw_iter(pixels)
    }

    /// Draws a 16×16 tile given in tile coordinates of the sheet.
    pub fn draw_tile<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        (tx, ty): (i32, i32),
        dest: Point,
    ) -> Result<(), D::Error> {
        let src = Rectangle::new(Point::new(tx, ty) * 16, Size::new(16, 16));
        self.draw(d, src, dest)
    }
}

include!(concat!(env!("OUT_DIR"), "/assets.rs"));
