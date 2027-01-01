//! The Fishing Log (the `fishing-log` item): what's been caught in each
//! water, how many and the biggest. It's kept from the first catch on,
//! whoever has the Log or not. Opened from the bag: the waters, and one's
//! page, what's been caught there swimming about, the rest only shades.

use core::fmt::Write;

use super::*;
use crate::{
    assets::{ITEMS, WATERS},
    menu::divider,
    ui::{CHAR, GREY, WHITE, YELLOW},
    unseen,
};

/// A water by the name its rectangles have on the maps, `water`.
pub struct WaterDef {
    pub name: &'static str,
    /// The items that bite there, in the order of its `catches`.
    pub kinds: &'static [u16],
    /// Under ground, or some other place without a sky: darker.
    pub dark: bool,
}

/// What's been caught of a kind in a water.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Catches {
    /// Index into [`WATERS`].
    pub water: u8,
    pub item: u16,
    pub count: u16,
    /// The biggest, in cm.
    pub biggest: u8,
    /// Its water's page has been up since the first.
    pub seen: bool,
}

/// The most kinds the Log has, each water's counted.
pub const MOST: usize = 40;

/// All that's been caught, in the order of the first of each.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Log {
    pub catches: heapless::Vec<Catches, MOST>,
}

/// How big an `item` caught is, in cm: between what its kind may be, seldom
/// near either end. On bait for `big` ones, the bigger of two goes.
pub(super) fn size(item: usize, big: bool, rng: &mut u32) -> u8 {
    let (from, to) = ITEMS[item].size.unwrap_or_default();
    let span = u32::from(to.saturating_sub(from)) + 1;
    let mut go = || (roll(rng) % span + roll(rng) % span) / 2;
    let size = go().max(if big { go() } else { 0 });
    from + size as u8
}

impl Log {
    /// An `item` so big caught in `water`: whether it's the first there.
    pub fn caught(&mut self, water: u8, item: u16, size: u8) -> bool {
        let mut all = self.catches.iter_mut();
        if let Some(had) = all.find(|c| (c.water, c.item) == (water, item)) {
            had.count = had.count.saturating_add(1);
            had.biggest = had.biggest.max(size);
            return false;
        }
        let first = Catches {
            water,
            item,
            count: 1,
            biggest: size,
            seen: false,
        };
        self.catches.push(first).is_ok()
    }

    /// What's been caught of `item` in `water`, if any.
    fn of(&self, water: u8, item: u16) -> Option<&Catches> {
        let mut all = self.catches.iter();
        all.find(|c| (c.water, c.item) == (water, item))
    }

    /// How many of `water`'s kinds have been caught there.
    fn found(&self, water: u8) -> usize {
        let kinds = WATERS[usize::from(water)].kinds.iter();
        kinds.filter(|&&k| self.of(water, k).is_some()).count()
    }

    /// Whether all there is in `water` has been caught.
    fn full(&self, water: u8) -> bool {
        self.found(water) == WATERS[usize::from(water)].kinds.len()
    }

    /// Whether there's something on `water`'s page that hasn't been seen.
    fn is_new(&self, water: u8) -> bool {
        self.catches.iter().any(|c| c.water == water && !c.seen)
    }

    /// The waters something's been caught in, in the order of the first
    /// there; those with nothing left to find, last.
    pub fn waters(&self) -> heapless::Vec<u8, { WATERS.len() }> {
        let mut waters = heapless::Vec::new();
        for full in [false, true] {
            for water in self.catches.iter().map(|c| c.water) {
                if self.full(water) == full && !waters.contains(&water) {
                    let _ = waters.push(water);
                }
            }
        }
        waters
    }

    /// `water`'s page is up: nothing new there.
    fn look(&mut self, water: u8) {
        for had in self.catches.iter_mut().filter(|c| c.water == water) {
            had.seen = true;
        }
    }
}

/// Where the kinds swim on a water's page, their icons' top left from the
/// water's. As many as there can be.
pub const SPOTS: [Point; 6] = [
    Point::new(44, 8),
    Point::new(26, 38),
    Point::new(72, 28),
    Point::new(12, 14),
    Point::new(84, 6),
    Point::new(52, 40),
];
/// A water on its page: its height, and how high each of its bands is, the
/// deeper the darker.
const HEIGHT: i32 = 60;
const BAND: i32 = 15;
const LIT: [Rgb565; 4] = [
    Rgb565::new(12, 50, 29),
    Rgb565::new(9, 44, 28),
    Rgb565::new(7, 37, 26),
    Rgb565::new(5, 30, 23),
];
const DARK: [Rgb565; 4] = [
    Rgb565::new(4, 24, 17),
    Rgb565::new(3, 20, 15),
    Rgb565::new(2, 16, 13),
    Rgb565::new(1, 12, 11),
];
/// What hasn't been caught: only its shade.
const SHADE: Rgb565 = Rgb565::new(1, 8, 9);
/// A row of the list.
const ROW: i32 = 13;

/// The Log in the menu, with what was in it as that opened.
#[derive(Default)]
pub struct Page {
    pub log: Log,
    /// Up, over the bag.
    pub open: bool,
    /// The water with the cursor in the list.
    cursor: usize,
    /// On its page: the kind with the cursor.
    kind: Option<usize>,
    /// Ticks since it opened, for what swims.
    tick: u32,
}

impl Page {
    pub fn new(log: Log) -> Self {
        Self {
            log,
            ..Self::default()
        }
    }

    /// Opened from the bag.
    pub fn open(&mut self) {
        (self.open, self.tick) = (true, 0);
    }

    /// A tick: in the list up and down choose a water, A opens its page, B
    /// closes the Log; on a page left and right go on to the next water, up
    /// and down from kind to kind, A or B back to the list. The sound of it.
    pub fn update(&mut self, pressed: Buttons) -> Option<Sfx> {
        self.tick = self.tick.wrapping_add(1);
        let waters = self.log.waters();
        let Some(kind) = self.kind else {
            if pressed.b {
                self.open = false;
                return Some(Sfx::Close);
            }
            if pressed.a && !waters.is_empty() {
                self.kind = Some(0);
                self.log.look(waters[self.cursor]);
                return Some(Sfx::Open);
            }
            let before = self.cursor;
            self.cursor = ui::step(self.cursor, pressed, waters.len());
            return (self.cursor != before).then_some(Sfx::Cursor);
        };
        if pressed.a || pressed.b {
            self.kind = None;
            return Some(Sfx::Close);
        }
        let on = match () {
            _ if pressed.right => 1,
            _ if pressed.left => waters.len() - 1,
            _ => 0,
        };
        let (before, water) = (self.cursor, (self.cursor + on) % waters.len());
        if water != before {
            (self.cursor, self.kind) = (water, Some(0));
            self.log.look(waters[water]);
            return Some(Sfx::Cursor);
        }
        let kinds = WATERS[usize::from(waters[water])].kinds.len();
        let next = ui::step(kind, pressed, kinds);
        self.kind = Some(next);
        (next != kind).then_some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with the list, or a water's page.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let waters = self.log.waters();
        match (self.kind, waters.get(self.cursor)) {
            (Some(kind), Some(&water)) => self.draw_water(d, area, water, kind, waters.len()),
            _ => self.draw_list(d, area, &waters),
        }
    }

    /// The `waters`, each with how many of its kinds have been caught; grey
    /// with nothing left to find, and a star by what hasn't been seen.
    fn draw_list<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        waters: &[u8],
    ) -> Result<(), D::Error> {
        let (left, top) = (area.top_left.x + 6, area.top_left.y + 5);
        let right = area.top_left.x + area.size.width as i32 - 6;
        ui::text(d, "Fishing Log", Point::new(left, top), WHITE)?;
        divider(d, area, top + 12)?;
        let list = top + 17;
        let room = area.top_left.y + area.size.height as i32 - 3 - list;
        let visible = (room / ROW).max(1) as usize;
        let first = (self.cursor + 1).saturating_sub(visible);
        for (n, &water) in waters.iter().enumerate().skip(first).take(visible) {
            let def = &WATERS[usize::from(water)];
            let y = list + (n - first) as i32 * ROW;
            let color = if self.log.full(water) { GREY } else { WHITE };
            let at = Point::new(left + 8, y);
            ui::text(d, def.name, at, color)?;
            if self.log.is_new(water) {
                let star = ui::Star {
                    size: unseen::glint(self.tick),
                    pale: false,
                };
                ui::star(d, at - Point::new(2, 0), star)?;
            }
            let mut found = heapless::String::<8>::new();
            let _ = write!(found, "{}/{}", self.log.found(water), def.kinds.len());
            ui::text_right(d, &found, Point::new(right, y), GREY)?;
            if n == self.cursor {
                ui::cursor(d, Point::new(left + 3, y + 4), false)?;
            }
        }
        if waters.is_empty() {
            ui::text(d, "Nothing yet.", Point::new(left, list), GREY)?;
        }
        let height = (visible as i32 * ROW) as u32;
        ui::scrollbar(d, right + 3, list, height, (first, visible, waters.len()))
    }

    /// The page of `water`, one of so `many`: its kinds in it, and about the
    /// one numbered `chosen`, how many and the biggest.
    fn draw_water<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        water: u8,
        chosen: usize,
        many: usize,
    ) -> Result<(), D::Error> {
        let def = &WATERS[usize::from(water)];
        let (left, top) = (area.top_left.x + 4, area.top_left.y + 4);
        let width = area.size.width as i32 - 8;
        let middle = left + width / 2;
        let name = Point::new(middle - def.name.len() as i32 * CHAR.width as i32 / 2, top);
        ui::text(d, def.name, name, WHITE)?;
        if many > 1 {
            ui::left_arrow(d, Point::new(left + 2, top + 4))?;
            ui::arrow(d, Point::new(left + width - 2, top + 4), false)?;
        }
        let surface = Point::new(left, top + 12);
        let bands = if def.dark { DARK } else { LIT };
        for (n, color) in bands.into_iter().enumerate() {
            let at = surface + Point::new(0, n as i32 * BAND);
            let band = Rectangle::new(at, Size::new(width as u32, BAND as u32));
            d.fill_solid(&band, color)?;
            // Light on it, drifting, slower down below.
            let glint = Rgb565::new(color.r() + 3, color.g() + 6, color.b() + 2);
            let drift = (self.tick / (6 + 3 * n as u32) % 18) as i32;
            for x in (drift - 18 + 7 * n as i32..width).step_by(18) {
                let glints = Rectangle::new(at + Point::new(x, 2), Size::new(6, 1));
                d.fill_solid(&glints.intersection(&band), glint)?;
            }
        }
        for (n, (&item, spot)) in def.kinds.iter().zip(SPOTS).enumerate() {
            let at = surface + spot + swims(self.tick, n as u32);
            let icon = ITEMS[usize::from(item)].icon;
            match self.log.of(water, item) {
                Some(_) => icon.draw_all(d, at)?,
                None => icon.draw_all(&mut Shade(&mut *d), at)?,
            }
            if n == chosen {
                let around = Rectangle::new(at, icon.size()).offset(2);
                ui::corners(d, &around, 4)?;
            }
        }
        let under = surface.y + HEIGHT + 4;
        let item = def.kinds[chosen.min(def.kinds.len() - 1)];
        let Some(had) = self.log.of(water, item) else {
            return ui::text(d, "?", Point::new(left + 2, under), GREY);
        };
        let name = ITEMS[usize::from(item)].name;
        ui::text(d, name, Point::new(left + 2, under), WHITE)?;
        let under = under + CHAR.height as i32 + 2;
        let mut count = heapless::String::<16>::new();
        let _ = write!(count, "{} caught", had.count);
        ui::text(d, &count, Point::new(left + 2, under), GREY)?;
        let mut size = heapless::String::<8>::new();
        let _ = write!(size, "{} cm", had.biggest);
        ui::text_right(d, &size, Point::new(left + width - 2, under), YELLOW)
    }
}

/// How far from its spot the `n`th kind is at `tick`: to and fro, and a
/// little up and down, no two alike.
fn swims(tick: u32, n: u32) -> Point {
    let sway = |ticks: u32, reach: u32| {
        let t = (tick / ticks + n * 5) % (4 * reach);
        (if t < 2 * reach { t } else { 4 * reach - t }) as i32 - reach as i32
    };
    Point::new(sway(9 + n, 4), sway(23 + 2 * n, 1))
}

/// Draws all in one colour: what hasn't been caught.
struct Shade<'a, D>(&'a mut D);

impl<D: DrawTarget> Dimensions for Shade<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.0.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Shade<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), D::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        self.0
            .draw_iter(pixels.into_iter().map(|Pixel(at, _)| Pixel(at, SHADE)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::ITEM_COUNT;

    /// Everything caught in `water`, `but` so many of its kinds.
    fn fish_out(log: &mut Log, water: usize, but: usize) {
        let kinds = WATERS[water].kinds;
        for &item in &kinds[but..] {
            log.caught(water as u8, item, 10);
        }
    }

    /// There's room for each kind in each water, and on its page, and what's
    /// caught has a size.
    #[test]
    fn theres_room_for_all() {
        let kinds = WATERS.iter().map(|w| w.kinds.len());
        assert!(kinds.clone().sum::<usize>() <= MOST);
        assert!(kinds.max() <= Some(SPOTS.len()));
        for &item in WATERS.iter().flat_map(|w| w.kinds) {
            assert!(ITEMS[usize::from(item)].size.is_some());
        }
    }

    /// Of a kind, the count and the biggest are kept.
    #[test]
    fn the_biggest_is_kept() {
        let mut log = Log::default();
        assert!(log.caught(1, 5, 20));
        assert!(!log.caught(1, 5, 31) && !log.caught(1, 5, 9));
        assert!(log.caught(0, 5, 2), "another water's");
        let had = log.of(1, 5).unwrap();
        assert_eq!((had.count, had.biggest), (3, 31));
    }

    /// As big as its kind is; on bait for big ones, bigger on the whole.
    #[test]
    fn sizes() {
        let item = (0..ITEM_COUNT).find(|&i| ITEMS[i].size.is_some()).unwrap();
        let (from, to) = ITEMS[item].size.unwrap();
        let all = |big: bool| {
            let mut rng = 7;
            let sizes = (0..500).map(|_| size(item, big, &mut rng));
            let sizes: std::vec::Vec<u8> = sizes.collect();
            assert!(sizes.iter().all(|size| (from..=to).contains(size)));
            sizes.iter().map(|&size| u32::from(size)).sum::<u32>()
        };
        assert!(all(true) > all(false));
    }

    /// The waters in the order they were first fished, those with nothing
    /// left to find after the rest; new till their page has been up, and
    /// again with another kind caught there.
    #[test]
    fn waters_in_order() {
        let mut page = Page::default();
        fish_out(&mut page.log, 2, 0);
        fish_out(&mut page.log, 1, 1);
        fish_out(&mut page.log, 0, 1);
        assert_eq!(page.log.waters(), [1, 0, 2]);
        assert!((0..3).all(|water| page.log.is_new(water)));
        let press = |set: fn(&mut Buttons)| {
            let mut pressed = Buttons::default();
            set(&mut pressed);
            pressed
        };
        page.open();
        page.update(press(|b| b.a = true));
        assert!(!page.log.is_new(1) && page.log.is_new(0));
        // On to the next, and the one before the first is the last.
        page.update(press(|b| b.right = true));
        assert!(!page.log.is_new(0) && page.log.is_new(2));
        page.update(press(|b| b.left = true));
        page.update(press(|b| b.left = true));
        assert!(!page.log.is_new(2));
        // Back to the list, and out.
        page.update(press(|b| b.b = true));
        assert!(page.open);
        page.update(press(|b| b.b = true));
        assert!(!page.open);
        fish_out(&mut page.log, 1, 0);
        assert!(page.log.is_new(1));
        assert_eq!(page.log.waters(), [0, 2, 1]);
    }
}
