//! Wind, a map's `wind` rectangles: it blows the party back, unless one of them
//! is heavy enough to hold on to; streaks in the air show which way.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{Game, actor::Dir};

/// How fast it blows whoever's in it, in sub-pixels a tick: a bit faster than
/// they run.
const BLOWS: i32 = 28;
/// Streaks at once in the view, how far one goes in a tick, in pixels, and how
/// long the longest is.
const STREAKS: i32 = 14;
const RUSH: i32 = 5;
const LONGEST: i32 = 26;
const STREAK: Rgb565 = Rgb565::new(29, 60, 31);

impl Game {
    /// The wind takes the party along where the leader stands, still looking
    /// where they did, if nobody's heavy.
    pub(crate) fn blow(&mut self) {
        let feet = self.player.feet();
        let winds = self.map.winds();
        let wind = winds.iter().find(|(area, _)| area.contains(feet));
        let Some(&(_, way)) = wind.filter(|_| !self.party.iter().any(|s| s.heavy())) else {
            return;
        };
        let (from, dir) = (self.player.pos, self.player.dir);
        self.walk_player(way.delta() * BLOWS);
        self.player.dir = dir;
        if self.player.pos != from {
            self.record_step();
        }
    }
}

/// The streaks over `view`, `tick` ticks on, `d` in map coordinates.
pub fn draw<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    view: &Rectangle,
    winds: &[(Rectangle, Dir)],
    tick: u32,
) -> Result<(), D::Error> {
    for (area, way) in winds {
        let seen = view.intersection(area);
        if seen.is_zero_sized() {
            continue;
        }
        let d = &mut d.clipped(&seen);
        let (w, h) = (view.size.width as i32, view.size.height as i32);
        let upright = matches!(way, Dir::Up | Dir::Down);
        let (along, across) = if upright { (h, w) } else { (w, h) };
        for n in 0..STREAKS {
            // Each in a lane of its own, another every time round.
            let long = LONGEST - n * 7 % 16;
            let round = along + 2 * LONGEST;
            let gone = tick as i32 * (RUSH + n % 3) + n * 97;
            let spread = (gone / round * 53 + n * 131).rem_euclid(across);
            let far = gone % round - LONGEST;
            // From where the view is, but still in the air as it moves on.
            let (far, spread) = match way {
                Dir::Down | Dir::Right => (far, spread),
                Dir::Up | Dir::Left => (along - far - long, spread),
            };
            let (at, size) = match upright {
                true => (Point::new(spread, far), Size::new(1, long as u32)),
                false => (Point::new(far, spread), Size::new(long as u32, 1)),
            };
            d.fill_solid(&Rectangle::new(view.top_left + at, size), STREAK)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Buttons,
        assets::{ITEMS, MapData},
        fixtures::{door, drawn, leak, on, tile},
        items::Slot,
        map::Map,
        skills::Laid,
    };

    /// The wind has whoever walks into it back out of it, still facing it; but
    /// not with one of them heavy, whoever that is.
    #[test]
    fn blown_back_unless_heavy() {
        let mut game = crate::fixtures::room();
        let slope = MapData {
            winds: leak([(
                Rectangle::with_corners(tile(0, 1).top_left, Point::new(63, 63)),
                Dir::Down,
            )]),
            ..drawn(&[&["....", "....", "....", "....", "....", "....", "####"]])
        };
        let way_in = crate::assets::Warp {
            to: on(1, 5),
            ..door(0, 0)
        };
        game.arrive(Map::new(leak(slope)), &way_in);
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        let climb = |game: &mut Game| {
            for _ in 0..200 {
                game.update(up);
            }
            (crate::map::tile_of(game.player.feet()).y, game.player.dir)
        };
        let (row, dir) = climb(&mut game);
        assert!(row >= 3 && dir == Dir::Up, "{row}");
        // Rock, always, on a weapon's first board.
        let rows = ["yw ..", "yx rd", "yt .."].map(|row| defs::row(row).unwrap());
        let heavy = Laid::new(defs::Board::new(&rows), &[]);
        let weapon = ITEMS.iter().position(|item| item.slots > 0).unwrap();
        let last = game.party.len() - 1;
        game.party[last].gear[Slot::Weapon as usize] = Some(weapon as u16);
        game.party[last].laid[0] = Some(heavy);
        assert_eq!(climb(&mut game).0, 0);
    }
}
