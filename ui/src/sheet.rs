//! Pictures, in the pixels the screen takes.

use defs::TRANSPARENT;
use embedded_graphics::{
    pixelcolor::{Rgb565, raw::RawU16},
    prelude::*,
    primitives::Rectangle,
};

/// Image in RGB565, little endian; equal, they look the same.
#[derive(PartialEq, Eq)]
pub struct Sheet<'a> {
    width: u32,
    data: &'a [u8],
}

impl<'a> Sheet<'a> {
    pub const fn new(width: u32, data: &'a [u8]) -> Self {
        Self { width, data }
    }

    pub fn size(&self) -> Size {
        Size::new(
            self.width,
            (self.data.len() / (self.width as usize * 2)) as u32,
        )
    }

    /// Number of rows of 16×16 tiles.
    pub fn rows(&self) -> usize {
        self.size().height as usize / 16
    }

    /// Draws the whole image with its top-left corner at `dest`.
    pub fn draw_all<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        dest: Point,
    ) -> Result<(), D::Error> {
        self.draw(d, Rectangle::new(Point::zero(), self.size()), dest)
    }

    /// Draws the `src` part of the sheet with its top-left corner at `dest`.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        src: Rectangle,
        dest: Point,
    ) -> Result<(), D::Error> {
        self.draw_flipped(d, src, dest, false)
    }

    /// Like [`Sheet::draw`], mirrored left to right if `flip`.
    pub fn draw_flipped<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        src: Rectangle,
        dest: Point,
        flip: bool,
    ) -> Result<(), D::Error> {
        let pixels = src.points().filter_map(|p| {
            let mut offset = p - src.top_left;
            if flip {
                offset.x = src.size.width as i32 - 1 - offset.x;
            }
            Some(Pixel(dest + offset, self.pixel(p)?))
        });
        d.draw_iter(pixels)
    }

    /// Draws the whole image shrunk to fit in `max` if it's bigger, keeping
    /// its proportions, with its top-left corner at `dest`.
    pub fn draw_fit<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        dest: Point,
        max: Size,
    ) -> Result<(), D::Error> {
        let (size, shrunk) = (self.size(), self.fit_size(max));
        let pixels = Rectangle::new(Point::zero(), shrunk)
            .points()
            .filter_map(|p| {
                // The nearest pixel; pixel art stays crisp.
                let x = p.x as u32 * size.width / shrunk.width;
                let y = p.y as u32 * size.height / shrunk.height;
                let color = self.pixel(Point::new(x as i32, y as i32))?;
                Some(Pixel(dest + p, color))
            });
        d.draw_iter(pixels)
    }

    /// The size of the image shrunk to fit in `max`, keeping its
    /// proportions; its own size if it fits.
    pub fn fit_size(&self, max: Size) -> Size {
        fit(self.size(), max)
    }

    /// What's drawn at `p`, if anything.
    pub fn pixel(&self, p: Point) -> Option<Rgb565> {
        let i = (p.y as usize * self.width as usize + p.x as usize) * 2;
        let raw = u16::from_le_bytes([self.data[i], self.data[i + 1]]);
        (raw != TRANSPARENT).then(|| RawU16::new(raw).into())
    }

    /// Whether anything's drawn at `p`.
    fn drawn(&self, p: Point) -> bool {
        self.pixel(p).is_some()
    }

    /// The smallest part of `within` with all that's drawn there, if anything
    /// is.
    pub fn outline(&self, within: Rectangle) -> Option<Rectangle> {
        let mut drawn = within.points().filter(|&p| self.drawn(p));
        let first = drawn.next()?;
        let (lo, hi) = drawn.fold((first, first), |(lo, hi), p| {
            (lo.component_min(p), hi.component_max(p))
        });
        Some(Rectangle::with_corners(lo, hi))
    }

    /// The outline of what's drawn, cropped to it and shrunk to fit in
    /// `max` (16 by 16 at most) like [`Sheet::draw_fit`], mirrored left to
    /// right if `flip`: its size, and a row of pixels each, the leftmost
    /// the highest bit. A shadow, say.
    pub fn shape(&self, max: Size, flip: bool) -> (Size, heapless::Vec<u16, 16>) {
        let all = Rectangle::new(Point::zero(), self.size());
        let Some(Rectangle { top_left: lo, size }) = self.outline(all) else {
            return (Size::zero(), heapless::Vec::new());
        };
        let shrunk = fit(size, max.component_min(Size::new(16, 16)));
        let rows = (0..shrunk.height).map(|y| {
            (0..shrunk.width)
                .filter(|&x| {
                    // The nearest pixel, as drawn shrunk.
                    let from = Point::new(
                        (x * size.width / shrunk.width) as i32,
                        (y * size.height / shrunk.height) as i32,
                    );
                    self.drawn(lo + from)
                })
                .fold(0, |row, x| {
                    row | 0x8000 >> if flip { shrunk.width - 1 - x } else { x }
                })
        });
        (shrunk, rows.collect())
    }

    /// The first row of `src` with anything drawn in it, counted from its
    /// top; 0 if it's empty.
    pub fn top(&self, src: Rectangle) -> i32 {
        let drawn = |y: i32| {
            (src.top_left.x..src.top_left.x + src.size.width as i32)
                .any(|x| self.drawn(Point::new(x, y)))
        };
        let rows = src.top_left.y..src.top_left.y + src.size.height as i32;
        rows.clone()
            .find(|&y| drawn(y))
            .map_or(0, |y| y - rows.start)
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

/// `size` shrunk to fit in `max`, keeping its proportions; as it is if it
/// fits.
fn fit(size: Size, max: Size) -> Size {
    // The side that needs shrinking the most decides.
    let (from, to) = if size.width * max.height > max.width * size.height {
        (size.width, size.width.min(max.width))
    } else {
        (size.height, size.height.min(max.height))
    };
    Size::new(size.width * to / from, size.height * to / from)
}
