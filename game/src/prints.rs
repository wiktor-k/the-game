//! Footprints in the snow, on maps with the `snow` property: the leader's,
//! one foot then the other, where the ground shows snow; the falling snow
//! fills them up again.

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

use crate::{
    TICKS_PER_SECOND,
    actor::{Actor, Dir},
    map::Map,
};

/// Most prints at once: a few screens' worth, then the oldest go.
const MAX_PRINTS: usize = 128;
/// Pixels from one print to the next.
const STRIDE: i32 = 6;
/// How far each foot is off the line walked along, in pixels: walking up or
/// down, and to the side.
const APART: (i32, i32) = (2, 1);
/// Ticks till a print's half filled, and till it's gone.
const HALF: u16 = 9 * TICKS_PER_SECOND as u16;
const GONE: u16 = 15 * TICKS_PER_SECOND as u16;
/// The pack's snow, trodden and not, which takes prints.
const SNOW: [Rgb565; 2] = [Rgb565::WHITE, Rgb565::new(30, 58, 30)];
/// A print, as the pack's own marks in the snow, and one half filled.
const FRESH: Rgb565 = Rgb565::new(26, 50, 25);
const FILLED: Rgb565 = Rgb565::new(28, 54, 28);

struct Print {
    /// Its middle, on the map in pixels.
    at: Point,
    /// Whether made walking to a side: wider than high.
    sideways: bool,
    level: u8,
    /// Ticks since.
    age: u16,
}

#[derive(Default)]
pub struct Prints {
    /// Newest last.
    prints: heapless::Deque<Print, MAX_PRINTS>,
    /// Where the last step was, and whether the left foot's.
    last: Option<(Point, bool)>,
}

impl Prints {
    /// `walker` where they've got to: a step further on, a print, if that's
    /// snow.
    pub fn tread(&mut self, map: &Map, walker: &Actor) {
        let feet = walker.feet();
        let (from, left) = *self.last.get_or_insert((feet, false));
        let gone = feet - from;
        if gone.x.abs().max(gone.y.abs()) < STRIDE {
            return;
        }
        self.last = Some((feet, !left));
        let foot = if left { 1 } else { -1 };
        let sideways = matches!(walker.dir, Dir::Left | Dir::Right);
        let at = feet
            + match sideways {
                true => Point::new(0, foot * APART.1),
                false => Point::new(foot * APART.0, 0),
            };
        if !map
            .colour(at, walker.level)
            .is_some_and(|c| SNOW.contains(&c))
        {
            return;
        }
        if self.prints.is_full() {
            self.prints.pop_front();
        }
        let _ = self.prints.push_back(Print {
            at,
            sideways,
            level: walker.level,
            age: 0,
        });
    }

    /// A tick: the snow falls on.
    pub fn update(&mut self) {
        for print in &mut self.prints {
            print.age += 1;
        }
        while self.prints.front().is_some_and(|p| p.age >= GONE) {
            self.prints.pop_front();
        }
    }

    /// Draws those on `level`, `d` in map coordinates.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        level: usize,
    ) -> Result<(), D::Error> {
        for print in (self.prints.iter()).filter(|p| usize::from(p.level) == level) {
            let color = if print.age < HALF { FRESH } else { FILLED };
            let size = match print.sideways {
                true => Size::new(3, 2),
                false => Size::new(2, 3),
            };
            Rectangle::with_center(print.at, size)
                .into_styled(PrimitiveStyle::with_fill(color))
                .draw(d)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Buttons, Game,
        assets::{Level, MapData},
        fixtures::{BARE, leak, on},
    };

    /// A row of `width` tiles, snow but for the last three, not painted.
    fn row(width: usize, snow: bool) -> Map {
        let snowy = (1..)
            .find(|&n| {
                let one = MapData {
                    width: 1,
                    height: 1,
                    levels: leak([ground(leak([n]))]),
                    ..BARE
                };
                let map = Map::new(leak(one));
                (0..256).all(|i| map.colour(Point::new(i % 16, i / 16), 0) == Some(SNOW[1]))
            })
            .expect("no snow in the tiles");
        let mut layer = std::vec![snowy; width];
        layer[width - 3..].fill(0);
        Map::new(leak(MapData {
            width: width as u32,
            height: 1,
            levels: leak([ground(layer.leak())]),
            snow,
            ..BARE
        }))
    }

    fn ground(layer: &'static [u16]) -> Level {
        Level {
            layers: leak([layer]),
            collision: std::vec![0; layer.len()].leak(),
            ground: 1,
            shade: &[],
        }
    }

    /// Walking on snow leaves prints, one foot then the other, not on what
    /// isn't snow, nor on maps where it doesn't snow; they fill up again.
    #[test]
    fn steps_in_the_snow_leave_prints() {
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        for snows in [true, false] {
            let mut game = Game::with_map(row(12, snows), on(0, 0));
            for _ in 0..200 {
                game.update(right);
            }
            let prints: std::vec::Vec<Point> = game.prints.prints.iter().map(|p| p.at).collect();
            assert_eq!(prints.is_empty(), !snows);
            assert!(prints.iter().all(|p| p.x < 9 * 16), "{prints:?}");
            for two in prints.windows(2) {
                assert_ne!(two[0].y, two[1].y, "the other foot's");
            }
            for _ in 0..GONE {
                game.update(Buttons::default());
            }
            assert!(game.prints.prints.is_empty());
        }
    }
}
