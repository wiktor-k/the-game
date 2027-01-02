//! The party lined up over the dark map, to choose who of it walks along, and
//! those waiting, in a bar over them.

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    CHAR, GREY, Pad, Sheet, Star,
    bars::{BAR, bars},
    cursor, cursor_in,
    scaled::{Dim, Scaled},
    star, text, text_right, window,
};

/// How many walk along at most.
pub const WALKING: usize = 3;
/// All of what comes on little by little, like the bar coming down.
pub const WHOLE: i32 = 64;
/// How far apart the party stands, and how far those in the bar do.
const APART: i32 = 32;
const CELL: i32 = 20;
/// How high the bar is, and how far down in it they stand.
const HIGH: i32 = 47;
const STAND: i32 = 10;
/// From someone's top left corner to the tip of an arrow at them, and to the
/// middle of their bars' top.
const TIP: Point = Point::new(7, -3);
const UNDER: Point = Point::new(8, 18);
/// How bright the leader stays, who always goes, in eighths.
const LEADER: u8 = 4;
/// Ticks a step takes of who walks on the spot.
const STEP: u32 = 8;
/// A shadow, a row of pixels each: how far in from the left, and how wide.
const SHADOW: [(i32, u32); 3] = [(4, 8), (3, 10), (4, 8)];

/// Someone in it.
#[derive(Clone, Copy)]
pub struct Someone<'a> {
    /// As they walk down, a row a step, or lie there.
    pub sprite: &'a Sheet<'a>,
    /// Whether they're up, to walk on the spot.
    pub up: bool,
    pub name: &'a str,
    /// What they have and the most they can.
    pub hp: (u16, u16),
    pub mp: (u16, u16),
    /// Only just along: with a star.
    pub new: bool,
}

/// The party, whoever waits, and what's being chosen.
pub struct Lineup<'a> {
    /// Those walking, the leader first; none where there's room.
    pub walking: [Option<Someone<'a>>; WALKING],
    /// Where they stand otherwise, their top left corners on the screen.
    pub from: [Point; WALKING],
    /// How far out of that they've stepped, of [`WHOLE`].
    pub apart: i32,
    /// Whose place the arrow's on, if it's on any.
    pub place: Option<usize>,
    pub waiting: &'a [Someone<'a>],
    /// How far the bar's down, of [`WHOLE`].
    pub down: i32,
    /// Who in it the arrow's on.
    pub pick: Option<usize>,
    /// Who in the bar swaps with whom at the place, if that's going on, and
    /// how far they've got, of [`WHOLE`].
    pub swap: Option<(usize, i32)>,
    pub tick: u32,
}

/// Goes from `a` to `b`, `n` of [`WHOLE`] of the way.
fn between(a: Point, b: Point, n: i32) -> Point {
    a + (b - a) * n / WHOLE
}

/// `t` ticks of `all` as so much of [`WHOLE`], slow at both ends.
pub fn eased(t: u16, all: u16) -> i32 {
    let p = i32::from(t.min(all)) * WHOLE / i32::from(all.max(1));
    p * p * (3 * WHOLE - 2 * p) / (WHOLE * WHOLE)
}

impl Someone<'_> {
    /// Them at `at`, walking on the spot if `walks`.
    fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        walks: bool,
        tick: u32,
    ) -> Result<(), D::Error> {
        let step = match walks && self.up {
            true => tick / STEP % 4,
            false => 0,
        };
        self.sprite.draw_tile(d, (0, step as i32), at)
    }
}

impl Lineup<'_> {
    /// Where the one at `place` stands on a screen so big: the leader in the
    /// middle, the others at their sides.
    fn stand(screen: Size, place: usize) -> Point {
        let middle = Point::new(screen.width as i32 / 2 - 8, screen.height as i32 / 2 - 2);
        let side = [0, -APART, APART][place.min(WALKING - 1)];
        middle + Point::new(side, 0)
    }

    /// The bar, as far down as it's come.
    fn bar(&self, screen: Size) -> Rectangle {
        let up = (HIGH + 4) * (self.down - WHOLE) / WHOLE;
        let size = Size::new(screen.width - 4, HIGH as u32);
        Rectangle::new(Point::new(2, 2 + up), size)
    }

    /// Where the `n`th of those waiting stands in it, if there's room: as many
    /// as fit, the one with the arrow among them.
    fn cell(&self, bar: &Rectangle, n: usize) -> Option<Point> {
        let fit = (bar.size.width as i32 - 8) / CELL;
        let at = self.pick.or(self.swap.map(|(k, _)| k)).unwrap_or(0) as i32;
        let column = n as i32 - (at - fit + 1).max(0);
        let at = bar.top_left + Point::new(6 + column * CELL, STAND);
        (0..fit).contains(&column).then_some(at)
    }

    /// Draws it on a screen with the map dark already.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut Scaled<D>) -> Result<(), D::Error> {
        let size = d.size();
        let at = |place: usize| between(self.from[place], Self::stand(size, place), self.apart);
        let there = self.apart == WHOLE;
        let swapped = |place: usize| self.swap.is_some() && self.place == Some(place);
        // The leader last, over the others as they come out from behind.
        for place in (0..WALKING).rev() {
            let who = self.walking[place].filter(|_| !swapped(place));
            if who.is_none() && !there {
                continue;
            }
            for (row, (left, wide)) in SHADOW.into_iter().enumerate() {
                let row = at(place) + Point::new(left, 14 + row as i32);
                d.fill_solid(&Rectangle::new(row, Size::new(wide, 1)), Rgb565::BLACK)?;
            }
            let Some(who) = who else { continue };
            let chosen = self.place == Some(place) && self.pick.is_none();
            // Dark as the map is, little by little.
            let dark = i32::from(8 - LEADER) * self.apart / WHOLE;
            let mut d = Dim {
                light: 8 - if place == 0 { dark as u8 } else { 0 },
                inner: d,
            };
            who.draw(&mut d, at(place), chosen, self.tick)?;
            if there {
                bars(&mut d, at(place) + UNDER, who.hp, who.mp)?;
            }
        }
        let bar = self.bar(size);
        if self.down > 0 {
            self.draw_bar(d, &bar)?;
        }
        if let (Some((k, n)), Some(place)) = (self.swap, self.place) {
            let cell = self.cell(&bar, k).unwrap_or(bar.top_left);
            // Whoever goes up hops, the other comes straight down.
            let hop = Point::new(0, -(n * (WHOLE - n)) * 6 / (WHOLE * WHOLE));
            if let Some(goes) = self.waiting.get(k) {
                goes.draw(d, between(at(place), cell, n) + hop, false, 0)?;
            }
            if let Some(comes) = &self.walking[place] {
                comes.draw(d, between(cell, at(place), n), false, 0)?;
            }
        } else if let Some(place) = self.place.filter(|_| there) {
            match self.pick {
                None => cursor(d, at(place) + TIP, true)?,
                Some(_) => cursor_in(d, at(place) + TIP, true, GREY)?,
            }
        }
        Ok(())
    }

    /// Those waiting, with their bars, and about the one with the arrow.
    fn draw_bar<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut Scaled<D>,
        bar: &Rectangle,
    ) -> Result<(), D::Error> {
        window(d, bar)?;
        for (n, who) in self.waiting.iter().enumerate() {
            if self.swap.is_some_and(|(k, _)| k == n) {
                continue;
            }
            let Some(at) = self.cell(bar, n) else {
                continue;
            };
            who.draw(d, at, self.pick == Some(n), self.tick)?;
            bars(d, at + UNDER - Point::new(0, 1), who.hp, who.mp)?;
            if who.new {
                let glint = Star {
                    size: crate::glint(self.tick),
                    pale: false,
                };
                star(d, at + Point::new(14, 1), glint)?;
            }
        }
        let Some((n, who)) = self.pick.and_then(|n| Some((n, self.waiting.get(n)?))) else {
            return Ok(());
        };
        if let Some(at) = self.cell(bar, n) {
            cursor(d, at + TIP, true)?;
        }
        // Their name, then from the right the most MP and HP they have.
        let y = bar.top_left.y + STAND + UNDER.y + 2 * BAR.height as i32 - 1;
        text(
            d,
            who.name,
            Point::new(bar.top_left.x + 5, y),
            Rgb565::WHITE,
        )?;
        let mut right = bar.top_left.x + bar.size.width as i32 - 4;
        for (label, most) in [("MP", who.mp.1), ("HP", who.hp.1)] {
            let mut s = heapless::String::<5>::new();
            let _ = write!(s, "{most}");
            text_right(d, &s, Point::new(right, y), Rgb565::WHITE)?;
            right -= (s.len() as u32 * CHAR.width) as i32 + 2;
            text_right(d, label, Point::new(right, y), GREY)?;
            right -= (label.len() as u32 * CHAR.width) as i32 + 4;
        }
        Ok(())
    }

    /// What the buttons do, in the corner, while something's to be chosen.
    pub fn draw_buttons<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut Scaled<D>,
    ) -> Result<(), D::Error> {
        if self.swap.is_some() || self.apart < WHOLE {
            return Ok(());
        }
        let words = match self.pick {
            None => [None, None, Some("CHANGE"), Some("DONE")],
            Some(_) => [None, None, Some("SWAP"), Some("BACK")],
        };
        let area = Rectangle::new(Point::zero(), d.size()).offset(-2);
        Pad::in_corner(d, &area, words)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_and_ends_slowly() {
        assert_eq!((eased(0, 20), eased(20, 20)), (0, WHOLE));
        assert_eq!(eased(10, 20), WHOLE / 2);
        assert!(eased(2, 20) < 3, "slow at first");
    }
}
