//! Leaves drifting down through the view, swaying and turning, on maps with
//! the `leaves` property; drawn over everything, like birds in the air.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{actor::SUBPX, assets::LEAF};

/// Most leaves at once.
pub const MAX_LEAVES: usize = 8;
/// A frame of `LEAF`: frames side by side, each a turn of the leaf.
const SIZE: Size = Size::new(12, 7);
const FRAMES: u16 = 6;
/// Ticks a frame shows.
const TURN: u16 = 10;
/// How fast it falls and drifts with the wind, in subpixels a tick; how
/// far it sways to each side, in pixels, and how long a sway takes, in ticks.
const FALL: i32 = 5;
const WIND: i32 = 2;
const SWAY: i32 = 6;
const SWAY_TICKS: u16 = 160;

struct Leaf {
    /// Where it is on the map without the sway, in subpixels.
    at: Point,
    t: u16,
}

pub struct Leaves {
    leaves: heapless::Vec<Leaf, MAX_LEAVES>,
    count: usize,
    /// Their own numbers, so leaves don't change the game's.
    rng: u32,
}

impl Leaves {
    /// `count` leaves (at most `MAX_LEAVES`), scattered over the view by
    /// the first update.
    pub fn new(count: u8) -> Self {
        Self {
            leaves: heapless::Vec::new(),
            count: usize::from(count).min(MAX_LEAVES),
            rng: 0x2545_f491,
        }
    }

    /// How many leaves.
    #[cfg(test)]
    pub fn wanted(&self) -> usize {
        self.count
    }

    /// From now on `count` leaves (at most `MAX_LEAVES`).
    pub fn set(&mut self, count: u8) {
        self.count = usize::from(count).min(MAX_LEAVES);
        self.leaves.truncate(self.count);
    }

    /// A tick, with the camera showing `view` of the map: those that drift
    /// out of it start again at its top.
    pub fn update(&mut self, view: &Rectangle) {
        let (w, h) = (view.size.width as i32, view.size.height as i32);
        let top_left = view.top_left;
        // From a bit to the left of the view too, as the wind takes them right.
        let spawn = |roll: u32, y: i32| Leaf {
            at: Point::new(top_left.x - w / 4 + (roll % (w as u32 * 5 / 4)) as i32, y) * SUBPX,
            t: (roll >> 16) as u16,
        };
        while self.leaves.len() < self.count {
            let roll = self.roll();
            let y = top_left.y + ((roll >> 8) % h as u32) as i32;
            let _ = self.leaves.push(spawn(roll, y));
        }
        for i in 0..self.leaves.len() {
            let roll = self.roll();
            let leaf = &mut self.leaves[i];
            leaf.t = leaf.t.wrapping_add(1);
            leaf.at += Point::new(WIND, FALL);
            let px = leaf.at / SUBPX;
            let inside = (top_left.x - w / 4 - 2 * SWAY..top_left.x + w + 2 * SWAY).contains(&px.x)
                && (top_left.y - 3 * SIZE.height as i32..top_left.y + h).contains(&px.y);
            if !inside {
                *leaf = spawn(roll, top_left.y - SIZE.height as i32);
            }
        }
    }

    fn roll(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Draws them, `d` in map coordinates.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        (self.leaves.iter()).try_for_each(|leaf| draw_leaf(d, leaf.at / SUBPX, leaf.t))
    }
}

/// Draws a leaf at `at`, swaying and turning, `t` ticks into it.
fn draw_leaf<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point, t: u16) -> Result<(), D::Error> {
    // A triangle wave: from one side to the other and back.
    let phase = i32::from(t % SWAY_TICKS);
    let half = i32::from(SWAY_TICKS / 2);
    let sway = (half - (phase - half).abs()) * 2 * SWAY / half - SWAY;
    let frame = i32::from(t / TURN % FRAMES);
    let src = Rectangle::new(Point::new(frame * SIZE.width as i32, 0), SIZE);
    LEAF.draw(d, src, at + Point::new(sway, 0))
}

/// Leaves the party lets go of as something takes them away from leaf
/// magic, two whoever did it, one the others; or that rise to them as
/// something brings them closer.
pub struct Shed {
    who: usize,
    falls: bool,
    t: u16,
}

/// Ticks they take, and how far they fall.
const SHED_TICKS: u16 = 80;
const SHED_FALL: i32 = 20;

impl Shed {
    /// By `who` of the party.
    pub fn new(who: usize, falls: bool) -> Self {
        Self { who, falls, t: 0 }
    }

    /// A tick later, till they're down.
    pub fn update(self) -> Option<Self> {
        let t = self.t + 1;
        (t < SHED_TICKS).then_some(Self { t, ..self })
    }

    /// Draws them, `d` in map coordinates, from the party's `heads`.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        heads: impl Iterator<Item = Point>,
    ) -> Result<(), D::Error> {
        let gone = i32::from(self.t) * SHED_FALL / i32::from(SHED_TICKS);
        let down = if self.falls { gone } else { SHED_FALL - gone };
        for (m, head) in heads.enumerate() {
            let middle = head - Point::new(SIZE.width as i32 / 2, SIZE.height as i32);
            draw_leaf(d, middle + Point::new(0, down), self.t)?;
            if m == self.who {
                // The other way round, a little behind.
                let at = middle + Point::new(0, down - 6);
                draw_leaf(d, at, self.t + SWAY_TICKS / 2)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Leaves keep coming through the view, also after the camera moves on.
    #[test]
    fn leaves_keep_falling_through_the_view() {
        let mut leaves = Leaves::new(6);
        let mut view = Rectangle::new(Point::new(100, 100), Size::new(120, 120));
        let shown = |leaves: &Leaves, view: &Rectangle| {
            leaves
                .leaves
                .iter()
                .filter(|l| view.contains(l.at / SUBPX))
                .count()
        };
        for t in 0..3000 {
            match t {
                1000 => view.top_left.y += 300,
                2000 => view.top_left.y -= 200,
                _ => {}
            }
            leaves.update(&view);
            if t % 100 == 99 {
                assert!(shown(&leaves, &view) >= 2, "{t}: few in view");
            }
        }
        assert_eq!(leaves.leaves.len(), 6);
    }
}
