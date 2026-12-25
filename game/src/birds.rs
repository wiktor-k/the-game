//! Birds: they peck the ground at their spots on the map, fly off when the
//! player comes near, drawn above everything, and later land on one of the
//! spots again. Their shadows stay on the ground.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{actor::SUBPX, assets::Sheet, map::TILE, scaled::Cast};

/// A spot where a bird pecks the ground, and the bird: two 16×16 frames
/// side by side, seen from the side facing right, like an animal's.
pub struct BirdDef {
    pub feet: Point,
    pub sheet: &'static Sheet,
}

/// Most birds on a map.
pub const MAX_BIRDS: usize = 8;
/// How near the player comes before a bird flies off, in pixels.
const SHY: i32 = 2 * TILE + 8;
/// How long a bird flies off for, in ticks, and how fast, in subpixels a
/// tick.
const FLIGHT: u16 = 150;
const SPEED: i32 = 24;
/// How long it's gone for at least, and at most more.
const AWAY: u32 = 300;
const AWAY_MORE: u32 = 900;
/// How long landing takes, from how far off to the side and how high, in
/// pixels; how far from the player it lands at least.
const LANDING: u16 = 100;
const FAR: i32 = 96;
const HIGH: i32 = 80;
const LAND_AWAY: i32 = 5 * TILE;
/// Its shadow from low to high up: how wide and tall, its shape (see
/// [`Cast::shape`]) and how light the ground is in it, in eighths.
const SHADOWS: [(Size, &[u16], u8); 5] = [
    (
        Size::new(12, 5),
        &[0x1f80, 0x7fe0, 0xfff0, 0x7fe0, 0x1f80],
        5,
    ),
    (Size::new(10, 4), &[0x3f00, 0xffc0, 0xffc0, 0x3f00], 5),
    (Size::new(8, 4), &[0x3c00, 0xff00, 0xff00, 0x3c00], 5),
    (Size::new(6, 3), &[0x7800, 0xfc00, 0x7800], 6),
    (Size::new(4, 2), &[0xf000, 0xf000], 6),
];
/// Ticks a peck takes, and a wing beat.
const PECK: u16 = 12;
const FLAP: u16 = 4;

#[derive(Clone, Copy)]
enum State {
    Pecking,
    /// Flying off at this speed, subpixels a tick.
    Flying(Point),
    Away,
    /// Coming down on a spot, from where it started, in subpixels.
    Landing {
        from: Point,
        to: Point,
    },
}

pub struct Bird {
    sheet: &'static Sheet,
    /// Where its feet are on the ground, in subpixels, and how high it is
    /// above them, in pixels.
    at: Point,
    height: i32,
    flip: bool,
    state: State,
    /// Ticks in the state; when the next thing happens; pecking until.
    t: u16,
    next: u16,
    peck: u16,
    /// Its own numbers, so birds don't change the game's.
    rng: u32,
}

/// A bird on each of the map's spots.
pub fn spawn(defs: &'static [BirdDef]) -> heapless::Vec<Bird, MAX_BIRDS> {
    defs.iter()
        .map(|def| Bird {
            sheet: def.sheet,
            at: def.feet * SUBPX,
            height: 0,
            flip: false,
            state: State::Pecking,
            t: 0,
            next: 0,
            peck: 0,
            rng: ((def.feet.x as u32) << 16 ^ def.feet.y as u32) | 1,
        })
        .collect()
}

/// A tick for all of them, with the player's feet at `player` and the
/// map's spots `defs`; whether one took off.
pub fn update(birds: &mut [Bird], player: Point, defs: &[BirdDef]) -> bool {
    let mut off = false;
    for i in 0..birds.len() {
        let taken: heapless::Vec<Point, MAX_BIRDS> = (birds.iter().enumerate())
            .filter(|&(other, _)| other != i)
            .filter_map(|(_, bird)| bird.spot())
            .collect();
        off |= birds[i].update(player, defs, &taken);
    }
    off
}

impl Bird {
    /// The spot it's on, or coming down to.
    fn spot(&self) -> Option<Point> {
        match self.state {
            State::Pecking => Some(self.at / SUBPX),
            State::Landing { to, .. } => Some(to / SUBPX),
            State::Flying(_) | State::Away => None,
        }
    }

    /// A tick, see [`update`]; it lands on none of the spots `taken`.
    fn update(&mut self, player: Point, defs: &[BirdDef], taken: &[Point]) -> bool {
        self.t = self.t.saturating_add(1);
        let feet = self.at / SUBPX;
        let near = (feet - player).x.abs() < SHY && (feet - player).y.abs() < SHY;
        match self.state {
            State::Pecking | State::Landing { .. } if near => {
                let away = feet - player;
                let length = (away.x * away.x + away.y * away.y).isqrt();
                let speed = match length {
                    0 => Point::new(SPEED, 0),
                    _ => away * SPEED / length,
                };
                self.flip = speed.x < 0;
                self.enter(State::Flying(speed));
                return true;
            }
            State::Pecking if self.t >= self.next => {
                match self.roll() % 3 {
                    0 => self.peck = self.t + PECK,
                    1 => self.flip = !self.flip,
                    _ => {}
                }
                self.next = self.t + 20 + (self.roll() % 70) as u16;
            }
            State::Pecking => {}
            State::Flying(speed) => {
                self.at += speed;
                self.height = (self.height + 1).min(HIGH);
                if self.t >= FLIGHT {
                    self.enter(State::Away);
                    self.next = (AWAY + self.roll() % AWAY_MORE) as u16;
                }
            }
            State::Away if self.t >= self.next && !defs.is_empty() => {
                let spot = defs[self.roll() as usize % defs.len()].feet;
                let off = spot - player;
                if off.x.abs().max(off.y.abs()) >= LAND_AWAY && !taken.contains(&spot) {
                    let side = if self.roll().is_multiple_of(2) {
                        FAR
                    } else {
                        -FAR
                    };
                    let from = (spot + Point::new(side, 0)) * SUBPX;
                    self.flip = side > 0;
                    self.enter(State::Landing {
                        from,
                        to: spot * SUBPX,
                    });
                } else {
                    // Somewhere else, in a while.
                    self.next = self.t + 60;
                }
            }
            State::Away => {}
            State::Landing { from, to } => {
                let (t, all) = (i32::from(self.t), i32::from(LANDING));
                self.at = from + (to - from) * t / all;
                self.height = HIGH * (all - t) / all;
                if self.t >= LANDING {
                    self.enter(State::Pecking);
                    self.next = 30;
                }
            }
        }
        false
    }

    fn enter(&mut self, state: State) {
        self.state = state;
        self.t = 0;
    }

    fn roll(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Its shadow, on the ground under it: the higher it is, the smaller and
    /// fainter.
    pub fn shadow(&self) -> Option<Cast<'static>> {
        if let State::Away = self.state {
            return None;
        }
        let n = SHADOWS.len() as i32 * self.height / (HIGH + 1);
        let (size, shape, light) = SHADOWS[n as usize];
        Some(Cast {
            // Clear of its feet, to be seen under it.
            at: self.at / SUBPX + Point::new(0, 2)
                - Point::new(size.width as i32, size.height as i32) / 2,
            size,
            shape,
            light,
        })
    }

    /// Draws it if it's on the ground (`air` false) or in the air (`air`
    /// true), `d` in map coordinates.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        air: bool,
    ) -> Result<(), D::Error> {
        let frame = match self.state {
            State::Pecking if !air => u16::from(self.t < self.peck),
            State::Flying(_) | State::Landing { .. } if air => (self.t / FLAP) % 2,
            _ => return Ok(()),
        };
        let src = Rectangle::new(Point::new(i32::from(frame) * 16, 0), Size::new(16, 16));
        let at = self.at / SUBPX - Point::new(8, 14 + self.height);
        self.sheet.draw_flipped(d, src, at, self.flip)
    }
}

#[cfg(test)]
mod tests {
    use std::vec::Vec;

    use super::*;
    use crate::{
        assets,
        fixtures::{leak, on},
    };

    /// A bird flies off when the player comes near, and lands again on the
    /// spot away from them, not the ones close by.
    #[test]
    fn birds_fly_off_and_land_again() {
        let [home, beside, away] = [on(2, 2), on(4, 2), on(12, 2)];
        let defs: &[BirdDef] = leak([home, beside, away].map(|feet| BirdDef {
            feet,
            sheet: assets::CHARACTERS[0].sprite,
        }));
        let mut birds = spawn(defs);
        let bird = &mut birds[0];
        assert!(
            !bird.update(home + Point::new(0, 3 * TILE), defs, &[]),
            "flew off from afar"
        );
        let player = home + Point::new(0, TILE);
        assert!(bird.update(player, defs, &[]), "stayed");
        for _ in 0..5000 {
            bird.update(player, defs, &[]);
            if matches!(bird.state, State::Pecking) {
                assert_eq!(bird.at / SUBPX, away, "landed by the player");
                return;
            }
        }
        panic!("never landed");
    }

    /// Its shadow's under it on the ground, stays there as it flies up,
    /// ever smaller, and is gone once it is.
    #[test]
    fn shadows_shrink_as_birds_rise() {
        let defs: &[BirdDef] = leak([BirdDef {
            feet: on(2, 2),
            sheet: assets::CHARACTERS[0].sprite,
        }]);
        let mut birds = spawn(defs);
        let bird = &mut birds[0];
        let width = |bird: &Bird| {
            let cast = bird.shadow()?;
            let middle = cast.at + Point::new(cast.size.width as i32, cast.size.height as i32) / 2;
            assert_eq!(middle, bird.at / SUBPX + Point::new(0, 2), "not under it");
            assert_eq!(cast.shape.len(), cast.size.height as usize);
            Some(cast.size.width)
        };
        let mut widths = Vec::from([width(bird)]);
        bird.update(on(2, 3), defs, &[]);
        while widths.last() != Some(&None) {
            bird.update(on(2, 3), defs, &[]);
            if widths.last() != Some(&width(bird)) {
                widths.push(width(bird));
            }
        }
        assert_eq!(
            widths,
            [Some(12), Some(10), Some(8), Some(6), Some(4), None]
        );
    }

    /// Two scared off, with one spot left away from the player: one of them
    /// lands on it, the other waits.
    #[test]
    fn a_spot_is_for_one_bird() {
        let defs: &[BirdDef] = leak([on(2, 2), on(3, 2), on(12, 2)].map(|feet| BirdDef {
            feet,
            sheet: assets::CHARACTERS[0].sprite,
        }));
        let mut birds = spawn(defs);
        birds.truncate(2);
        let player = on(2, 3);
        for tick in 0..5000 {
            update(&mut birds, player, defs);
            let spots: Vec<Point> = birds.iter().filter_map(Bird::spot).collect();
            assert!(spots.len() < 2 || tick == 0, "on one spot: {spots:?}");
        }
        assert!(birds.iter().any(|bird| bird.spot() == Some(on(12, 2))));
    }
}
