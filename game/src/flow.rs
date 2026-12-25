//! Flowing water, a map's `flowing` rectangles: light glints drifting along
//! it, and now and then a leaf floating by, so it's seen which way it goes.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{actor::Dir, assets::LEAF};

/// The water's plain colour in the tiles, as the build knows it: glints
/// light only that, not the foam or the banks.
pub const WATER: Rgb565 = Rgb565::new(113 >> 3, 221 >> 2, 238 >> 3);
const GLINT: Rgb565 = Rgb565::new(200 >> 3, 244 >> 2, 250 >> 3);
/// Milliseconds a glint or leaf takes to move a pixel downstream.
const MS_A_PIXEL: u32 = 32;
/// Glints run in rows this far apart across the flow, one in each stretch
/// of `STRETCH` pixels along it now and then, up to `GLINT_MOST` long.
const ROWS: i32 = 3;
const STRETCH: i32 = 32;
const GLINT_MOST: i32 = 4;
/// A leaf's size, its first frame of `LEAF` lying flat; how long after one
/// has gone by the next comes, in milliseconds.
const LEAF_SIZE: Size = Size::new(12, 7);
const LEAF_PAUSE: u32 = 5000;

/// Where `p` is along a flow going `dir` (growing downstream) and across it.
fn along_across(p: Point, dir: Dir) -> (i32, i32) {
    match dir {
        Dir::Right => (p.x, p.y),
        Dir::Left => (-p.x, p.y),
        Dir::Down => (p.y, p.x),
        Dir::Up => (-p.y, p.x),
    }
}

/// A number from `n`, spread out, for where glints and leaves go.
fn spread(n: i32) -> u32 {
    (n as u32).wrapping_mul(2_654_435_761).rotate_right(13)
}

/// Whether a glint is at `p`, on water flowing `dir`, at `time_ms`.
fn glint(p: Point, dir: Dir, time_ms: u32) -> bool {
    let (along, across) = along_across(p, dir);
    if across.rem_euclid(ROWS) != 0 {
        return false;
    }
    let row = across.div_euclid(ROWS);
    let u = along - (time_ms / MS_A_PIXEL) as i32 + (spread(row) % STRETCH as u32) as i32;
    let n = spread(row.wrapping_mul(977) ^ u.div_euclid(STRETCH));
    !n.is_multiple_of(3) && u.rem_euclid(STRETCH) < 2 + (n / 3 % (GLINT_MOST as u32 - 1)) as i32
}

/// Draw target that lights the water in glints drifting along each flow.
pub struct Glints<'a, D> {
    pub inner: &'a mut D,
    pub flows: &'static [(Rectangle, Dir)],
    pub time_ms: u32,
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Glints<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (flows, time_ms) = (self.flows, self.time_ms);
        let lit = |Pixel(p, color): Pixel<Rgb565>| {
            let flow = flows
                .iter()
                .find(|(area, _)| color == WATER && area.contains(p));
            match flow {
                Some(&(_, dir)) if glint(p, dir, time_ms) => Pixel(p, GLINT),
                _ => Pixel(p, color),
            }
        };
        self.inner.draw_iter(pixels.into_iter().map(lit))
    }
}

impl<D: Dimensions> Dimensions for Glints<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

/// Where the leaf on the flow `area` going `dir` is at `time_ms`, its top
/// left, if one's going by: into the area at one end, out at the other,
/// somewhere along the middle, bobbing.
fn leaf_at(area: &Rectangle, dir: Dir, time_ms: u32) -> Option<Point> {
    let (length, breadth) = match dir {
        Dir::Left | Dir::Right => (area.size.width, area.size.height),
        Dir::Up | Dir::Down => (area.size.height, area.size.width),
    };
    let leaf = LEAF_SIZE.width.max(LEAF_SIZE.height);
    let travel = (length + leaf) * MS_A_PIXEL;
    let (round, t) = (
        time_ms / (travel + LEAF_PAUSE),
        time_ms % (travel + LEAF_PAUSE),
    );
    if t >= travel {
        return None;
    }
    // Downstream from the upstream end; across, in the middle third.
    let gone = (t / MS_A_PIXEL) as i32 - leaf as i32;
    let third = (breadth / 3).max(1);
    let bob = (time_ms / 600 % 2) as i32;
    let across = (breadth / 3 + spread(round as i32) % third) as i32 + bob - 3;
    let (left, top) = (area.top_left.x, area.top_left.y);
    let (right, bottom) = (left + area.size.width as i32, top + area.size.height as i32);
    Some(match dir {
        Dir::Right => Point::new(left + gone, top + across),
        Dir::Left => Point::new(right - gone - leaf as i32, top + across),
        Dir::Down => Point::new(left + across, top + gone),
        Dir::Up => Point::new(left + across, bottom - gone - leaf as i32),
    })
}

/// Draws the leaves floating along `flows` at `time_ms`, over the water.
pub fn draw_leaves<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    flows: &[(Rectangle, Dir)],
    time_ms: u32,
) -> Result<(), D::Error> {
    for (area, dir) in flows {
        if let Some(at) = leaf_at(area, *dir, time_ms) {
            LEAF.draw(d, Rectangle::new(Point::zero(), LEAF_SIZE), at)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Glints move downstream: the same glint a few pixels on later, and
    /// there are some, not too many.
    #[test]
    fn glints_drift_downstream() {
        let lit = |t: u32, dir| {
            (0..400)
                .flat_map(|x| (0..48).map(move |y| Point::new(x, y)))
                .filter(|&p| glint(p, dir, t))
                .collect::<std::vec::Vec<_>>()
        };
        let now = lit(0, Dir::Right);
        assert!((150..1000).contains(&now.len()), "{} lit", now.len());
        let later = lit(5 * MS_A_PIXEL, Dir::Right);
        let moved: std::vec::Vec<_> = now.iter().map(|&p| p + Point::new(5, 0)).collect();
        assert!(moved.iter().filter(|p| later.contains(p)).count() > now.len() * 9 / 10);
        let left = lit(5 * MS_A_PIXEL, Dir::Left);
        let back: std::vec::Vec<_> = lit(0, Dir::Left)
            .iter()
            .map(|&p| p - Point::new(5, 0))
            .collect();
        assert!(back.iter().filter(|p| left.contains(p)).count() > left.len() * 9 / 10);
    }

    /// A leaf comes in at the upstream end, goes out at the other, then
    /// none for a while.
    #[test]
    fn a_leaf_floats_by() {
        let area = Rectangle::new(Point::new(0, 100), Size::new(480, 48));
        let start = leaf_at(&area, Dir::Right, 0).unwrap();
        let later = leaf_at(&area, Dir::Right, 100 * MS_A_PIXEL).unwrap();
        assert_eq!(later.x - start.x, 100);
        assert!(start.x < 0 && area.contains(later + Point::new(0, 3)));
        let travel = (480 + 12) * MS_A_PIXEL;
        assert!(leaf_at(&area, Dir::Right, travel + 10).is_none());
        let up = leaf_at(&area, Dir::Left, 0).unwrap();
        assert!(up.x >= 480 - 12, "not from the right: {up}");
    }
}
