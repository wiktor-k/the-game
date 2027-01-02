//! The tiles scrolls are written in, a colour and a sign each, and where
//! they're shown: the Tile Bag (the `tile-bag` item), opened from the bag, with
//! the scrolls in there and the skills anyone's learnt; and the boards of a
//! weapon's slots, from the Equip tab, for who has it. To look at, so far.

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use defs::{ACROSS, MOST_ROWS, Row};

use crate::{
    Buttons,
    assets::{CHARACTERS, ITEMS, SIGNS, SKILLS, Sfx},
    items::{Slot, Stats},
    menu::{EFFECT, divider, owned},
    skills::{self, Kind, Price},
    ui::{self, CHAR, GREY, WHITE},
};

/// How wide and high a tile is.
const SIDE: i32 = 14;
/// Around a board or a scroll's paper, and around that again.
const EDGE: i32 = 2;
const INK: Rgb565 = Rgb565::new(2, 5, 3);
/// A board's edge, what it's covered in, and where its places are; and a
/// scroll's paper.
const CLOTH: [Rgb565; 3] = [
    Rgb565::new(15, 26, 7),
    Rgb565::new(22, 42, 13),
    Rgb565::new(19, 36, 10),
];
const PAPER: [Rgb565; 3] = [
    Rgb565::new(17, 18, 5),
    Rgb565::new(30, 49, 17),
    Rgb565::new(27, 41, 13),
];
/// A slot's board with nothing in it.
const BARE: &[Row] = &[[None; ACROSS]; 3];
/// A row of a list.
const ROW: i32 = 12;
/// How many rows of its list a page of the Tile Bag shows.
const VISIBLE: usize = 3;

/// How big a board or a scroll of so many `rows` is, its edge too.
fn size(rows: usize) -> Size {
    let wide = ACROSS as i32 * SIDE + 2 * EDGE;
    Size::new(wide as u32, (rows as i32 * SIDE + 2 * EDGE) as u32)
}

/// A scroll's paper, or a board of `cloth`, its corner at `at`, and the tiles
/// on it.
fn draw_rows<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    rows: &[Row],
    [edge, cloth, line]: [Rgb565; 3],
) -> Result<(), D::Error> {
    let area = Rectangle::new(at, size(rows.len()));
    d.fill_solid(&area, INK)?;
    d.fill_solid(&area.offset(-1), edge)?;
    d.fill_solid(&area.offset(-EDGE), cloth)?;
    for (r, row) in rows.iter().enumerate() {
        for (c, tile) in row.iter().enumerate() {
            let place = at + Point::new_equal(EDGE) + Point::new(c as i32, r as i32) * SIDE;
            match tile {
                Some(tile) => SIGNS[usize::from(tile.0)].draw_all(d, place)?,
                // Dots round it.
                None => {
                    let dots = (2..SIDE - 2).step_by(2).flat_map(|n| {
                        let far = SIDE - 2;
                        [(n, 1), (n, far), (1, n), (far, n)]
                    });
                    d.draw_iter(dots.map(|(x, y)| Pixel(place + Point::new(x, y), line)))?;
                }
            }
        }
    }
    Ok(())
}

/// What scroll `item` is about, and in a word what its skill takes or gives.
fn about(item: usize) -> (&'static str, heapless::String<EFFECT>) {
    let mut word = heapless::String::new();
    let Some(skill) = skills::taught(item) else {
        ITEMS[item].write_effect(&mut word);
        return (ITEMS[item].description, word);
    };
    let _ = match SKILLS[skill].kind {
        Kind::Gain(growth, n) => write!(word, "+{n} {}", growth.short()),
        _ => match Price::Mp(SKILLS[skill].mp).shown() {
            (n, unit) if !n.is_empty() => write!(word, "{n} {unit}"),
            _ => Ok(()),
        },
    };
    (SKILLS[skill].about, word)
}

/// A page of the Tile Bag.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Page {
    /// The scrolls in the bag.
    #[default]
    Scrolls,
    /// What anyone's learnt, by the scroll that teaches it.
    Skills,
}

/// The Tile Bag, over the bag.
#[derive(Default)]
pub struct Bag {
    pub open: bool,
    page: Page,
    cursor: usize,
    /// How long the cursor's been there, for lines that scroll.
    ticks: u32,
}

impl Bag {
    /// Opened from the bag, on what was last looked at.
    pub fn open(&mut self) {
        (self.open, self.ticks) = (true, 0);
    }

    /// The scrolls on the page that's open, by item: those that aren't known
    /// keep their tiles to themselves.
    fn rows<'a>(
        &self,
        inventory: &'a [u8],
        party: &'a [Stats],
    ) -> impl Iterator<Item = usize> + use<'a> {
        let page = self.page;
        let scrolls = owned(inventory).filter(move |_| page == Page::Scrolls);
        let learnt = (0..SKILLS.len()).filter(move |&skill| {
            page == Page::Skills && party.iter().any(|stats| stats.learnt[skill] > 0)
        });
        let learnt = learnt
            .filter_map(|skill| (0..ITEMS.len()).find(|&item| skills::taught(item) == Some(skill)));
        (scrolls.chain(learnt)).filter(|&item| !ITEMS[item].tiles.is_empty())
    }

    /// A tick: up and down choose a scroll or a skill, left and right turn the
    /// page, B closes it. The sound of it.
    pub fn update(&mut self, pressed: Buttons, inventory: &[u8], party: &[Stats]) -> Option<Sfx> {
        self.ticks = self.ticks.wrapping_add(1);
        if pressed.b {
            self.open = false;
            return Some(Sfx::Close);
        }
        let before = (self.page, self.cursor);
        if pressed.left || pressed.right {
            self.cursor = 0;
            self.page = match self.page {
                Page::Scrolls => Page::Skills,
                Page::Skills => Page::Scrolls,
            };
        }
        // What was there may be gone since.
        let count = self.rows(inventory, party).count();
        let cursor = self.cursor.min(count.saturating_sub(1));
        self.cursor = ui::step(cursor, pressed, count);
        if before == (self.page, self.cursor) {
            return None;
        }
        self.ticks = 0;
        Some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with the page: its list, and under it what the
    /// one with the cursor is written in and what it's about.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        party: &[Stats],
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let (left, top) = (area.top_left.x + 5, area.top_left.y + 3);
        let right = area.top_left.x + area.size.width as i32 - 6;
        let title = match self.page {
            Page::Scrolls => "Scrolls",
            Page::Skills => "Skills",
        };
        draw_title(d, area, title)?;
        ui::left_arrow(d, Point::new(left + 1, top + 4))?;
        ui::arrow(d, Point::new(right, top + 4), false)?;
        divider(d, area, top + 11)?;

        let list = top + 13;
        let first = (self.cursor + 1).saturating_sub(VISIBLE);
        let count = self.rows(inventory, party).count();
        let rows = self.rows(inventory, party).enumerate();
        for (n, item) in rows.skip(first).take(VISIBLE) {
            let y = list + (n - first) as i32 * ROW;
            skills::crisp(d, ITEMS[item].icon, Point::new(left + 7, y))?;
            let at = Point::new(left + 21, y + 1);
            match skills::taught(item).filter(|_| self.page == Page::Skills) {
                Some(skill) => ui::text(d, SKILLS[skill].name, at, WHITE)?,
                None => {
                    ui::text(d, ITEMS[item].name, at, WHITE)?;
                    let many = ui::count(inventory[item]);
                    ui::text_right(d, &many, Point::new(right - 1, y + 1), WHITE)?;
                }
            }
            if n == self.cursor {
                ui::cursor(d, Point::new(left + 3, y + 5), false)?;
            }
        }
        let height = (VISIBLE as i32 * ROW) as u32;
        ui::scrollbar(d, right + 2, list, height, (first, VISIBLE, count))?;
        let under = list + height as i32 + 1;
        divider(d, area, under)?;
        let Some(item) = self.rows(inventory, party).nth(self.cursor) else {
            return ui::text(d, "Nothing yet.", Point::new(left + 7, list + 1), GREY);
        };

        draw_rows(d, Point::new(left - 1, under + 2), ITEMS[item].tiles, PAPER)?;
        let at = Point::new(left + size(1).width as i32 + 2, under + 4);
        let line = Point::new(0, CHAR.height as i32);
        let room = (right - at.x + 1) as u32;
        let (about, word) = about(item);
        ui::marquee(d, about, at, room, self.ticks, WHITE)?;
        ui::marquee(d, &word, at + line, room, self.ticks, GREY)?;
        // Who's learnt it.
        let skill = skills::taught(item).filter(|_| self.page == Page::Skills);
        let knows = |stats: &&Stats| skill.is_some_and(|skill| stats.learnt[skill] > 0);
        for (n, stats) in party.iter().filter(knows).enumerate() {
            ui::text(d, stats.name, at + line * (n as i32 + 2), GREY)?;
        }
        Ok(())
    }
}

/// The boards of a weapon's slots, over the Equip tab.
pub struct Boards {
    /// The slot with the cursor.
    slot: usize,
    ticks: u32,
}

impl Boards {
    pub fn new() -> Self {
        Self { slot: 0, ticks: 0 }
    }

    /// A tick: left and right go from slot to slot of `stats`' weapon. The
    /// sound of it.
    pub fn update(&mut self, pressed: Buttons, stats: &Stats) -> Option<Sfx> {
        self.ticks = self.ticks.wrapping_add(1);
        let slots = stats.slots().max(1);
        let by = match (pressed.left, pressed.right) {
            (true, _) => slots - 1,
            (_, true) => 1,
            _ => 0,
        };
        let before = self.slot;
        self.slot = (self.slot + by) % slots;
        if self.slot == before {
            return None;
        }
        self.ticks = 0;
        Some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with the boards of `stats`' weapon, each with the
    /// scroll in it, and about the one with the cursor.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        stats: &Stats,
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let (left, top) = (area.top_left.x + 5, area.top_left.y + 3);
        let right = area.top_left.x + area.size.width as i32 - 6;
        draw_title(
            d,
            area,
            stats.worn(Slot::Weapon).map_or("", |w| ITEMS[w].name),
        )?;
        let sprite = CHARACTERS[usize::from(stats.character)].sprite;
        sprite.draw_tile(d, (0, 0), Point::new(right - 14, top))?;

        let scroll = |n: usize| stats.scrolls[n].map(|s| usize::from(s.scroll));
        let slots = stats.slots() as i32;
        let (wide, apart) = (size(1).width as i32, SIDE);
        let all = slots * wide + (slots - 1) * apart;
        let start = area.center().x - all / 2;
        for n in 0..stats.slots() {
            let (rows, cloth) = match scroll(n).map(|item| ITEMS[item].tiles) {
                Some(rows) if !rows.is_empty() => (rows, PAPER),
                _ => (BARE, CLOTH),
            };
            // In the middle of where the longest would be.
            let down = (MOST_ROWS - rows.len()) as i32 * SIDE / 2;
            let at = Point::new(start + n as i32 * (wide + apart), top + 14 + down);
            draw_rows(d, at, rows, cloth)?;
            if n == self.slot {
                ui::corners(d, &Rectangle::new(at, size(rows.len())).offset(1), 4)?;
            }
        }

        let at = Point::new(left + 1, top + 14 + size(MOST_ROWS).height as i32 + 4);
        let Some(item) = scroll(self.slot) else {
            return ui::text(d, "Empty", at, GREY);
        };
        let (about, word) = about(item);
        let name = ITEMS[item].name;
        ui::text(d, name, at, WHITE)?;
        let learning = stats.learning(self.slot).or(stats.mastering(self.slot));
        if let Some((_, progress)) = learning.or(stats.sticking(self.slot)) {
            let bar = at + Point::new(0, CHAR.height as i32);
            skills::bar(d, bar, name.len() as u32 * CHAR.width, progress)?;
        }
        let line = Point::new(0, CHAR.height as i32 + 2);
        let room = (right - at.x + 1) as u32;
        ui::marquee(d, about, at + line, room, self.ticks, WHITE)?;
        ui::marquee(d, &word, at + line * 2, room, self.ticks, GREY)
    }
}

/// `title` in the middle of the top of `area`.
fn draw_title<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    title: &str,
) -> Result<(), D::Error> {
    let wide = (title.len() as u32 * CHAR.width) as i32;
    let at = Point::new(area.center().x - wide / 2, area.top_left.y + 3);
    ui::text(d, title, at, WHITE)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::Effect;

    /// Every scroll is written in tiles, no two in the same, but the Empty
    /// Scroll and one that isn't known.
    #[test]
    fn every_scroll_has_its_tiles() {
        let blank = |item: &&crate::items::ItemDef| item.empty || item.unknown.is_some();
        let scroll =
            |item: &&crate::items::ItemDef| item.effect == Effect::Scroll || item.teaches.is_some();
        let all: Vec<_> = (ITEMS.iter().filter(scroll)).collect();
        for (n, item) in all.iter().enumerate() {
            assert_eq!(item.tiles.is_empty(), blank(item), "{}", item.name);
            let same = all[..n].iter().find(|other| other.tiles == item.tiles);
            let same = same.filter(|_| !blank(item));
            assert!(same.is_none(), "{} as {}", item.name, same.unwrap().name);
        }
    }

    /// The bag's pages: the scrolls there, then what anyone's learnt, once.
    #[test]
    fn a_page_of_scrolls_and_one_of_skills() {
        let scrolls: Vec<usize> = (0..ITEMS.len())
            .filter(|&i| !ITEMS[i].tiles.is_empty() && skills::taught(i).is_some())
            .collect();
        let mut inventory = [0; crate::assets::ITEM_COUNT];
        for &item in &scrolls[1..3] {
            inventory[item] = 2;
        }
        let mut party = [Stats::new(0), Stats::new(1)];
        let skill = skills::taught(scrolls[0]).unwrap();
        for stats in &mut party {
            stats.learnt = [0; _];
            stats.learnt[skill] = 1;
        }
        let mut bag = Bag::default();
        bag.open();
        let press = |set: fn(&mut Buttons)| {
            let mut pressed = Buttons::default();
            set(&mut pressed);
            pressed
        };
        let rows = |bag: &Bag| bag.rows(&inventory, &party).collect::<Vec<_>>();
        assert_eq!(rows(&bag), scrolls[1..3]);
        bag.update(press(|b| b.down = true), &inventory, &party);
        assert_eq!(bag.cursor, 1);
        bag.update(press(|b| b.right = true), &inventory, &party);
        assert_eq!((rows(&bag), bag.cursor), (vec![scrolls[0]], 0));
        bag.update(press(|b| b.b = true), &inventory, &party);
        assert!(!bag.open);
    }
}
