//! A list over the map to pick from, opened by a script: the places the
//! party can go back to, `(travel)`; or all the game's flags, to set and
//! clear while trying things out, `(flags)`.

use core::fmt::Write as _;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::{FLAG_COUNT, FLAG_NAMES, FLAG_NUMBERS, MAPS, Sfx, WAYPOINTS, Warp},
    ui::{self, CHAR, GREY, WHITE},
};

/// How tall a row is.
const ROW: i32 = 12;
/// Rows left and right go on by.
const PAGE: usize = 7;
/// The most places there are.
const PLACES: usize = 64;
const _: () = assert!(WAYPOINTS.len() <= PLACES);

/// What's listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listed {
    Places,
    Flags,
}

/// What a press did.
#[derive(Clone, Copy)]
pub enum Done {
    /// Still up.
    Open,
    Closed,
    /// Off to this place.
    Go(&'static Warp),
}

/// The list while it's up.
pub struct Listing {
    what: Listed,
    cursor: usize,
    /// Ticks since the cursor moved, for a name that scrolls.
    still: u32,
}

/// The flags there are numbers for, in their order: as `saved.lisp` has
/// them, what came later further down.
fn flags() -> heapless::Vec<u16, FLAG_COUNT> {
    let saved = (0..FLAG_COUNT as u16).filter(|&f| FLAG_NUMBERS[usize::from(f)].is_some());
    let mut flags: heapless::Vec<u16, FLAG_COUNT> = saved.collect();
    flags.sort_unstable_by_key(|&f| FLAG_NUMBERS[usize::from(f)]);
    flags
}

/// The places been to, as the `set` flags say.
fn places(set: &[bool]) -> heapless::Vec<u16, PLACES> {
    let been = |n: &usize| set[usize::from(WAYPOINTS[*n].flag)];
    (0..WAYPOINTS.len())
        .filter(been)
        .map(|n| n as u16)
        .collect()
}

impl Listing {
    pub fn new(what: Listed) -> Self {
        Self {
            what,
            cursor: 0,
            still: 0,
        }
    }

    /// How many rows there are.
    fn rows(&self, set: &[bool]) -> usize {
        match self.what {
            Listed::Places => places(set).len(),
            Listed::Flags => flags().len(),
        }
    }

    /// Up and down go a row on, round at the ends; left and right a page. A
    /// goes to the place, or turns the flag over; B closes it.
    pub fn update(&mut self, pressed: Buttons, set: &mut [bool]) -> (Done, Option<Sfx>) {
        self.still += 1;
        let rows = self.rows(set);
        if pressed.b || rows == 0 && pressed.a {
            return (Done::Closed, Some(Sfx::Close));
        }
        let before = self.cursor;
        self.cursor = match () {
            _ if rows == 0 => 0,
            _ if pressed.left => before.saturating_sub(PAGE),
            _ if pressed.right => (before + PAGE).min(rows - 1),
            _ => ui::step(before, pressed, rows),
        };
        if self.cursor != before {
            self.still = 0;
            return (Done::Open, Some(Sfx::Cursor));
        }
        if !pressed.a {
            return (Done::Open, None);
        }
        match self.what {
            Listed::Places => {
                let place = &WAYPOINTS[usize::from(places(set)[self.cursor])];
                (Done::Go(&place.warp), Some(Sfx::Door))
            }
            Listed::Flags => {
                let flag = &mut set[usize::from(flags()[self.cursor])];
                *flag = !*flag;
                (Done::Open, Some(Sfx::Cursor))
            }
        }
    }

    /// The list in a window over `area`: what it is and where in it the
    /// cursor is, and its rows, a flag's white if it's set.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        set: &[bool],
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let (left, top) = (area.top_left.x + 6, area.top_left.y + 4);
        let right = area.top_left.x + area.size.width as i32 - 8;
        let rows = self.rows(set);
        let title = match self.what {
            Listed::Places if rows == 0 => "Nowhere yet",
            Listed::Places => "Where to?",
            Listed::Flags => "Flags",
        };
        ui::text(d, title, Point::new(left, top), WHITE)?;
        let line = CHAR.height as i32;
        let rule = Rectangle::new(
            Point::new(area.top_left.x + 3, top + line + 1),
            Size::new(area.size.width - 6, 1),
        );
        d.fill_solid(&rule, GREY)?;
        let list = top + line + 4;
        let fits = ((area.size.height as i32 - (list - area.top_left.y) - 3) / ROW).max(1) as usize;
        let first = (self.cursor + 1).saturating_sub(fits);
        let (flags, places) = match self.what {
            Listed::Flags => (flags(), heapless::Vec::new()),
            Listed::Places => (heapless::Vec::new(), places(set)),
        };
        if let Some(&flag) = flags.get(self.cursor) {
            let mut number = heapless::String::<8>::new();
            let _ = write!(number, "{}", FLAG_NUMBERS[usize::from(flag)].unwrap_or(0));
            ui::text_right(d, &number, Point::new(right, top), GREY)?;
        }
        for row in first..rows.min(first + fits) {
            let (name, color) = match self.what {
                Listed::Flags => {
                    let flag = usize::from(flags[row]);
                    (FLAG_NAMES[flag], if set[flag] { WHITE } else { GREY })
                }
                Listed::Places => {
                    let map = WAYPOINTS[usize::from(places[row])].warp.map;
                    (MAPS[usize::from(map)].name, WHITE)
                }
            };
            let at = Point::new(left + 7, list + (row - first) as i32 * ROW);
            let here = row == self.cursor;
            let ticks = if here { self.still } else { 0 };
            ui::marquee(d, name, at, (right - at.x) as u32, ticks, color)?;
            if here {
                ui::cursor(d, Point::new(left + 3, at.y + 4), false)?;
            }
        }
        let height = (fits as i32 * ROW) as u32;
        ui::scrollbar(d, right + 2, list, height, (first, fits, rows))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::tests::PRESS_A as A;

    /// Any flag's turned over, and back.
    #[test]
    fn flags_are_set_and_cleared() {
        let mut set = std::vec![false; FLAG_COUNT];
        let mut list = Listing::new(Listed::Flags);
        let down = Buttons {
            down: true,
            ..Buttons::default()
        };
        list.update(down, &mut set);
        let second = usize::from(flags()[1]);
        assert_eq!(FLAG_NUMBERS[flags()[0] as usize], Some(0));
        list.update(A, &mut set);
        assert!(set[second]);
        list.update(A, &mut set);
        assert!(set.iter().all(|set| !set));
    }

    /// Only where they've been, and each is a place to stand.
    #[test]
    fn back_to_where_they_have_been() {
        let mut set = std::vec![false; FLAG_COUNT];
        let mut list = Listing::new(Listed::Places);
        assert!(matches!(list.update(A, &mut set).0, Done::Closed));
        for waypoint in WAYPOINTS {
            set.fill(false);
            set[usize::from(waypoint.flag)] = true;
            let Done::Go(warp) = Listing::new(Listed::Places).update(A, &mut set).0 else {
                panic!("nowhere to go");
            };
            let map = crate::map::Map::new(MAPS[usize::from(warp.map)]);
            let feet = Rectangle::with_center(warp.to - Point::new(0, 3), Size::new(8, 6));
            let free = (0..3).any(|level| !map.is_blocked(&feet, level));
            assert!(free, "{} at {}", map.data().id, warp.to);
        }
    }
}
