//! Fishing, with the Fishing Rod: facing water in a `fishing` rectangle, A
//! casts. The float waits; now and then a fish nibbles, and A then scares it
//! off. When one bites, a "!", A hooks it if quick enough. A before anything
//! nibbles, or B, reels in.

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{Ellipse, Line, PrimitiveStyle},
};

use crate::{
    Buttons,
    actor::{Actor, Dir},
    assets::{self, Sfx},
    items::Gain,
    map::Map,
    npc::roll,
    ui,
};

/// Ticks: the wait for a bite, at least and at most (in the rain, fish
/// bite twice as soon); a nibble; how long a bite lasts; how long the
/// catch is held up.
const WAIT: (u32, u32) = (90, 300);
const RAIN_WAIT: (u32, u32) = (45, 150);
const NIBBLE: u16 = 12;
const BITE: u16 = 30;
const HOLD: u16 = 60;
/// A nibble starts on one tick in this many, while waiting.
const NIBBLES: u32 = 100;
/// How far out the float lands, from the feet, at most.
const CAST: i32 = 22;

const ROD: Rgb565 = Rgb565::new(21, 27, 7);
const ROD_SHADE: Rgb565 = Rgb565::new(13, 16, 5);
const LINE: Rgb565 = Rgb565::new(28, 57, 28);
const RIPPLE: Rgb565 = Rgb565::new(26, 61, 31);
const INK: Rgb565 = Rgb565::new(2, 6, 3);
const RED: Rgb565 = Rgb565::new(28, 14, 9);
/// The float, top down: `#` ink, `r` red, `w` white.
const FLOAT: [&str; 4] = [".#.", "#r#", "#w#", ".#."];
/// Drops thrown up by a bite, around the float.
const SPLASH: [(i32, i32); 7] = [
    (-3, 0),
    (-2, -2),
    (0, -3),
    (2, -2),
    (3, 0),
    (-1, -1),
    (1, -1),
];

enum Phase {
    /// `left` ticks to a bite; a nibble for `nibble` more.
    Waiting {
        left: u16,
        nibble: u16,
    },
    Bite {
        left: u16,
    },
    /// Holding up what was caught.
    Caught {
        what: Gain,
        left: u16,
    },
}

pub struct Fishing {
    /// Where the float is, on the map, and what bites there.
    float: Point,
    pub catches: &'static [(Gain, u8)],
    phase: Phase,
    tick: u32,
}

/// What a tick of fishing came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Fishing(Option<Sfx>),
    /// Hooked one: see [`Fishing::hold_up`].
    Hooked,
    GotAway,
    /// Reeled in, or done holding up the catch.
    Done,
}

impl Fishing {
    /// Where the float lands and in what water, cast from `feet` facing
    /// `dir`, if there's water to fish in within reach.
    pub fn water(
        map: &Map,
        feet: Point,
        dir: Dir,
    ) -> Option<(Point, &'static crate::assets::Water)> {
        // Facing up, off to the side where the rod points, clear of the
        // bubble over the head.
        let side = if dir == Dir::Up {
            Point::new(10, 0)
        } else {
            Point::zero()
        };
        (8..=CAST)
            .rev()
            .map(|d| feet + side + dir.delta() * d)
            .find_map(|at| Some((at, map.fishing_at(at)?)))
    }

    /// Casts from `feet` facing `dir`, if there's water to fish there;
    /// `raining` on it or not.
    pub fn cast(map: &Map, feet: Point, dir: Dir, raining: bool, rng: &mut u32) -> Option<Self> {
        let (float, water) = Self::water(map, feet, dir)?;
        let (least, most) = if raining { RAIN_WAIT } else { WAIT };
        let left = (least + roll(rng) % (most - least)) as u16;
        Some(Fishing {
            float,
            catches: water.catches,
            phase: Phase::Waiting { left, nibble: 0 },
            tick: 0,
        })
    }

    /// Ticks to a bite, while waiting for one.
    #[cfg(test)]
    pub fn waiting_for(&self) -> Option<u16> {
        match self.phase {
            Phase::Waiting { left, .. } => Some(left),
            _ => None,
        }
    }

    pub fn update(&mut self, pressed: Buttons, rng: &mut u32) -> Step {
        self.tick = self.tick.wrapping_add(1);
        match &mut self.phase {
            Phase::Caught { left, .. } => {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    Step::Done
                } else {
                    Step::Fishing(None)
                }
            }
            _ if pressed.b => Step::Done,
            Phase::Waiting { nibble, .. } if pressed.a => {
                if *nibble > 0 {
                    Step::GotAway
                } else {
                    Step::Done
                }
            }
            Phase::Waiting { left, nibble } => {
                *left = left.saturating_sub(1);
                *nibble = nibble.saturating_sub(1);
                if *left == 0 {
                    self.phase = Phase::Bite { left: BITE };
                    return Step::Fishing(Some(Sfx::Hit));
                }
                if *nibble == 0 && *left > 2 * NIBBLE && roll(rng).is_multiple_of(NIBBLES) {
                    *nibble = NIBBLE;
                    return Step::Fishing(Some(Sfx::Talk));
                }
                Step::Fishing(None)
            }
            Phase::Bite { .. } if pressed.a => Step::Hooked,
            Phase::Bite { left } => {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    Step::GotAway
                } else {
                    Step::Fishing(None)
                }
            }
        }
    }

    /// Whether a fish is biting, for tests.
    #[cfg(test)]
    pub fn biting(&self) -> bool {
        matches!(self.phase, Phase::Bite { .. })
    }

    /// Holds up `what`, just caught, for a moment.
    pub fn hold_up(&mut self, what: Gain) {
        self.phase = Phase::Caught { what, left: HOLD };
    }

    /// Holding up the catch, see [`Fishing::hold_up`].
    pub fn holding_up(&self) -> bool {
        matches!(self.phase, Phase::Caught { .. })
    }

    /// The rod in `hero`'s hands, the line and the float, a bubble over the
    /// head while waiting or at a bite; or the catch held up. On the map.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        hero: &Actor,
    ) -> Result<(), D::Error> {
        let px = hero.px();
        let over_head =
            |size: Size| px + Point::new(8 - size.width as i32 / 2, -(size.height as i32));
        if let Phase::Caught { what, .. } = self.phase {
            let icon = match what {
                Gain::Item(item) => assets::ITEMS[item].icon,
                Gain::Card(_) | Gain::Cards => &assets::CARD_ICON,
            };
            return icon.draw_all(d, over_head(icon.size()) + Point::new(0, 2));
        }
        // The hand, and the tip of the rod over the water.
        let (hand, tip) = match hero.dir {
            Dir::Up => (Point::new(12, 9), Point::new(15, -5)),
            Dir::Down => (Point::new(11, 11), Point::new(14, 22)),
            Dir::Left => (Point::new(3, 10), Point::new(-9, 3)),
            Dir::Right => (Point::new(12, 10), Point::new(24, 3)),
        };
        let (hand, tip) = (px + hand, px + tip);
        Line::new(hand, tip)
            .into_styled(PrimitiveStyle::with_stroke(ROD, 1))
            .draw(d)?;
        let shade = Point::new(1, 0);
        Line::new(hand + shade, tip + shade)
            .into_styled(PrimitiveStyle::with_stroke(ROD_SHADE, 1))
            .draw(d)?;
        // Under a little when a fish nibbles, mostly under at a bite.
        let (sunk, ripple, bubble) = match self.phase {
            Phase::Waiting { nibble: 0, .. } => (0, 4, Some(&assets::EMOTE_WAIT)),
            Phase::Waiting { .. } => ((self.tick / 3 % 2) as i32, 2, None),
            _ => (3, 5, Some(&assets::EMOTE_BITE)),
        };
        let float = self.float - Point::new(1, 2);
        Line::new(tip, float + Point::new(1, sunk))
            .into_styled(PrimitiveStyle::with_stroke(LINE, 1))
            .draw(d)?;
        let water = float + Point::new(1, 3);
        Ellipse::with_center(water, Size::new(2 * ripple + 1, 3))
            .into_styled(PrimitiveStyle::with_stroke(RIPPLE, 1))
            .draw(d)?;
        let rows = FLOAT.iter().take(4 - sunk as usize).enumerate();
        let pixels = rows.flat_map(|(y, row)| {
            row.bytes().enumerate().filter_map(move |(x, c)| {
                let color = match c {
                    b'#' => INK,
                    b'r' => RED,
                    b'w' => ui::WHITE,
                    _ => return None,
                };
                Some(Pixel(float + Point::new(x as i32, y as i32 + sunk), color))
            })
        });
        d.draw_iter(pixels)?;
        if matches!(self.phase, Phase::Bite { .. }) {
            let drops = SPLASH
                .iter()
                .map(|&(x, y)| Pixel(water + Point::new(x, y - 1), ui::WHITE));
            d.draw_iter(drops)?;
        }
        if let Some(bubble) = bubble {
            bubble.draw_all(d, over_head(bubble.size()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Buttons = Buttons {
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        a: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };
    const A: Buttons = Buttons { a: true, ..NONE };

    fn waiting(left: u16, nibble: u16) -> Fishing {
        Fishing {
            float: Point::zero(),
            catches: &[],
            phase: Phase::Waiting { left, nibble },
            tick: 0,
        }
    }

    #[test]
    fn a_bite_is_hooked_with_a_quick_a() {
        let mut rng = 1;
        let mut fishing = waiting(1, 0);
        assert_eq!(
            fishing.update(NONE, &mut rng),
            Step::Fishing(Some(Sfx::Hit))
        );
        assert_eq!(fishing.update(A, &mut rng), Step::Hooked);
        // Too slow.
        let mut fishing = waiting(1, 0);
        fishing.update(NONE, &mut rng);
        let steps: Vec<Step> = (0..BITE).map(|_| fishing.update(NONE, &mut rng)).collect();
        assert_eq!(steps.last(), Some(&Step::GotAway));
    }

    #[test]
    fn a_too_soon_reels_in_or_scares_a_nibbler() {
        let mut rng = 1;
        assert_eq!(
            waiting(100, 0).update(A, &mut rng),
            Step::Done,
            "nothing there yet"
        );
        assert_eq!(
            waiting(100, 5).update(A, &mut rng),
            Step::GotAway,
            "scared it off"
        );
        let mut fishing = waiting(100, 0);
        assert_eq!(
            fishing.update(Buttons { b: true, ..NONE }, &mut rng),
            Step::Done
        );
    }

    #[test]
    fn the_catch_is_held_up_a_while() {
        let mut rng = 1;
        let mut fishing = waiting(100, 0);
        fishing.hold_up(Gain::Item(0));
        assert_eq!(
            fishing.update(A, &mut rng),
            Step::Fishing(None),
            "A doesn't stop it"
        );
        let steps: Vec<Step> = (1..HOLD).map(|_| fishing.update(NONE, &mut rng)).collect();
        assert_eq!(steps.last(), Some(&Step::Done));
    }
}
