//! The Tile Bag, over the bag: the tiles there are; the scrolls in the bag, to
//! take apart; and the skills anyone's learnt, each with what it's written in.

use super::*;

/// A row of a list.
const ROW: i32 = 12;
/// How many rows of its list a page shows.
const VISIBLE: usize = 3;

/// A page of the Tile Bag.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum Page {
    /// The tiles there are.
    #[default]
    Tiles,
    /// The scrolls in the bag.
    Scrolls,
    /// What anyone's learnt, by the scroll that teaches it.
    Skills,
}

/// In the order they're turned.
const PAGES: [(Page, &str); 3] = [
    (Page::Tiles, "Tiles"),
    (Page::Scrolls, "Scrolls"),
    (Page::Skills, "Skills"),
];

#[derive(Default)]
pub struct Bag {
    pub open: bool,
    page: Page,
    cursor: usize,
    /// Asking whether to take the scroll with the cursor apart: the answer so
    /// far.
    apart: Option<bool>,
    /// How long the cursor's been there, for lines that scroll.
    ticks: u32,
}

impl Bag {
    /// Opened from the bag, on the page last up.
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
    /// page, B closes it; A takes a scroll apart, once it's asked. The sound of
    /// it.
    pub fn update(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &[Stats],
    ) -> Option<Sfx> {
        self.ticks = self.ticks.wrapping_add(1);
        if let Some(yes) = &mut self.apart {
            let answer = ui::answer(pressed, yes);
            return match answer {
                ui::Answer::Waiting => None,
                ui::Answer::Moved => Some(Sfx::Cursor),
                ui::Answer::No => {
                    self.apart = None;
                    Some(Sfx::Close)
                }
                ui::Answer::Yes => {
                    self.apart = None;
                    let scroll = self.rows(inventory, party).nth(self.cursor)?;
                    inventory[scroll] -= 1;
                    for tile in tiles_in(ITEMS[scroll].tiles) {
                        items::add(inventory, item_of(tile), 1);
                    }
                    Some(Sfx::Page)
                }
            };
        }
        if pressed.b {
            self.open = false;
            return Some(Sfx::Close);
        }
        let before = (self.page, self.cursor);
        if pressed.left || pressed.right {
            let n = PAGES.iter().position(|&(page, _)| page == self.page);
            let by = if pressed.right { 1 } else { PAGES.len() - 1 };
            self.page = PAGES[(n.unwrap_or(0) + by) % PAGES.len()].0;
            self.cursor = 0;
        }
        // What was there may be gone since.
        let count = self.rows(inventory, party).count();
        let cursor = self.cursor.min(count.saturating_sub(1));
        self.cursor = ui::step(cursor, pressed, count);
        if pressed.a && self.page == Page::Scrolls && count > 0 {
            self.apart = Some(false);
            return Some(Sfx::Open);
        }
        if before == (self.page, self.cursor) {
            return None;
        }
        self.ticks = 0;
        Some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with the page, and over it the question, if it's
    /// asking: with the tiles there'd be.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let Some(yes) = self.apart else {
            return self.draw_page(d, area, inventory, party);
        };
        let mut dim = Dim {
            inner: &mut *d,
            light: ui::POPUP_LIGHT,
        };
        self.draw_page(&mut dim, area, inventory, party)?;
        let scroll = self.rows(inventory, party).nth(self.cursor);
        let tiles = tiles_in(scroll.map_or(&[], |scroll| ITEMS[scroll].tiles));
        let (across, step) = (4, SIDE + 2);
        let high = (tiles.clone().count() as i32 + across - 1) / across * step + 3;
        let choices = ["Yes", "No"];
        let at = ui::ask(d, &["Take apart?"], high, choices, area.center(), yes)?;
        for (n, tile) in (0..).zip(tiles) {
            let place = at + Point::new(n % across, n / across) * step + Point::new(0, 2);
            SIGNS[usize::from(tile.0)].draw_all(d, place)?;
        }
        Ok(())
    }

    /// What the buttons do on the page in `area`, where it's more than turning
    /// it.
    pub fn draw_hints<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        area: &Rectangle,
        inventory: &[u8],
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let scrolls = self.page == Page::Scrolls && self.rows(inventory, party).next().is_some();
        if !scrolls || self.apart.is_some() {
            return Ok(());
        }
        let words = [None, None, Some("TAKE APART"), Some("BACK")];
        draw_buttons(screen, area, words)
    }

    fn draw_page<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        party: &[Stats],
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let (left, top) = (area.top_left.x + 5, area.top_left.y + 3);
        let right = area.top_left.x + area.size.width as i32 - 6;
        let title = PAGES.iter().find(|&&(page, _)| page == self.page);
        draw_title(d, area, title.map_or("", |&(_, title)| title))?;
        ui::left_arrow(d, Point::new(left + 1, top + 4))?;
        ui::arrow(d, Point::new(right, top + 4), false)?;
        divider(d, area, top + 11)?;
        match self.page {
            Page::Tiles => draw_piles(d, area, inventory),
            _ => self.draw_list(d, area, inventory, party),
        }
    }

    /// The page's list, and under it what the one with the cursor is written in
    /// and what it's about.
    fn draw_list<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let (left, list) = (area.top_left.x + 5, area.top_left.y + 16);
        let right = area.top_left.x + area.size.width as i32 - 6;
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

/// How many there are of each tile, under the page's title: a colour a row, a
/// sign a column.
fn draw_piles<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    inventory: &[u8],
) -> Result<(), D::Error> {
    let (apart, signs) = (Point::new(18, 22), LETTERS.len() as i32);
    let wide = (signs - 1) * apart.x + SIDE;
    let corner = Point::new(area.center().x - wide / 2, area.top_left.y + 24);
    for (n, tile) in (0..).zip((0..Tile::COUNT as u8).map(Tile)) {
        let at = corner + apart.component_mul(Point::new(n % signs, n / signs));
        draw_pile(d, tile, at, inventory[item_of(tile)])?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::ITEM_COUNT;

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

    /// The pages: the scrolls there, then what anyone's learnt, once.
    #[test]
    fn a_page_of_scrolls_and_one_of_skills() {
        let scrolls: Vec<usize> = (0..ITEMS.len())
            .filter(|&i| !ITEMS[i].tiles.is_empty() && skills::taught(i).is_some())
            .collect();
        let mut inventory = [0; ITEM_COUNT];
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
        let right = Buttons {
            right: true,
            ..NONE
        };
        let down = Buttons { down: true, ..NONE };
        let rows = |bag: &Bag, bagged: &[u8]| bag.rows(bagged, &party).collect::<Vec<_>>();
        assert_eq!(rows(&bag, &inventory), []);
        bag.update(right, &mut inventory, &party);
        assert_eq!(rows(&bag, &inventory), scrolls[1..3]);
        bag.update(down, &mut inventory, &party);
        assert_eq!(bag.cursor, 1);
        bag.update(right, &mut inventory, &party);
        assert_eq!(rows(&bag, &inventory), scrolls[..1]);
        assert_eq!(bag.cursor, 0);
        bag.update(Buttons { b: true, ..NONE }, &mut inventory, &party);
        assert!(!bag.open);
    }

    /// A scroll's taken apart once it's asked: it's gone, its tiles there.
    #[test]
    fn a_scroll_comes_apart() {
        let scroll = (0..ITEMS.len()).find(|&i| !ITEMS[i].tiles.is_empty());
        let scroll = scroll.unwrap();
        let mut inventory = [0; ITEM_COUNT];
        inventory[scroll] = 1;
        let party = [Stats::new(0)];
        let mut bag = Bag {
            page: Page::Scrolls,
            ..Bag::default()
        };
        // No, unless it's said.
        bag.update(A, &mut inventory, &party);
        bag.update(A, &mut inventory, &party);
        assert_eq!((inventory[scroll], bag.apart), (1, None));
        for pressed in [A, Buttons { up: true, ..NONE }, A] {
            bag.update(pressed, &mut inventory, &party);
        }
        assert_eq!(inventory[scroll], 0);
        let tiles = || tiles_in(ITEMS[scroll].tiles);
        for tile in tiles() {
            let many = tiles().filter(|&t| t == tile).count();
            assert_eq!(usize::from(inventory[item_of(tile)]), many);
        }
    }
}
