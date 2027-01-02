//! The boards of a weapon's slots, over the Equip tab, for who has the Tile Bag:
//! tiles out of it are laid there, to say something of one's own; or what's been
//! learnt is laid again. A scroll in a slot is there to look at, or to take out.

use super::{
    list::{self, Entry},
    *,
};

/// What the buttons are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum At {
    /// The boards: a place on them, or a scroll.
    Board,
    /// The tiles in the bag, one colour at a time.
    Tiles,
}

/// Something to do to a slot, that what's being learnt there is lost by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// The scroll out of it, into the bag.
    Out,
    /// The tile with the cursor off the board.
    Lift,
    /// This one onto it, in place of any there.
    Lay(Tile),
    /// All of these in place of what's there, those there are.
    All(Board),
}

pub struct Boards {
    /// Y goes from the one to the other, and nothing else does.
    at: At,
    /// The tile in hand, for the place with the cursor: out of the bag, or off
    /// the board.
    held: Option<Tile>,
    /// Whether the list of what's been learnt is open.
    list: bool,
    /// The place with the cursor: slot, row and column.
    place: (usize, usize, usize),
    /// The tile with the cursor.
    tile: Tile,
    /// Which skill has it.
    skill: usize,
    /// Asking whether to go on and lose what's been learnt: the answer so far.
    sure: Option<(Change, bool)>,
    ticks: u32,
}

/// Whether slot `n` of `stats`' weapon has a scroll in it, not tiles.
fn has_scroll(stats: &Stats, n: usize) -> bool {
    stats.scrolls[n].is_some() && stats.laid(n).is_none()
}

/// The tiles laid in slot `n`.
fn laid(stats: &Stats, n: usize) -> Board {
    stats.laid(n).map_or(Board::default(), |laid| laid.tiles)
}

impl Boards {
    /// On the first slot of `stats`' weapon without a scroll, if there's one,
    /// and on the tiles to lay there, if there are any.
    pub fn new(inventory: &[u8], stats: &Stats) -> Self {
        let tiles = (0..Tile::COUNT as u8).map(Tile);
        let tile = tiles.into_iter().find(|&tile| inventory[item_of(tile)] > 0);
        let slot = (0..stats.slots()).find(|&n| !has_scroll(stats, n));
        Self {
            at: match slot.and(tile) {
                Some(_) => At::Tiles,
                None => At::Board,
            },
            held: None,
            list: false,
            place: (slot.unwrap_or(0), 0, 0),
            tile: tile.unwrap_or(Tile(0)),
            skill: 0,
            sure: None,
            ticks: 0,
        }
    }

    /// A tick, for `party` member `m`'s weapon: whether it's still open, and the
    /// sound of it.
    pub fn update(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        m: usize,
    ) -> (bool, Option<Sfx>) {
        self.ticks = self.ticks.wrapping_add(1);
        let stats = &mut party[m];
        if let Some((change, yes)) = &mut self.sure {
            let change = *change;
            return match ui::answer(pressed, yes) {
                ui::Answer::Waiting => (true, None),
                ui::Answer::Moved => (true, Some(Sfx::Cursor)),
                ui::Answer::No => {
                    self.sure = None;
                    (true, Some(Sfx::Close))
                }
                ui::Answer::Yes => {
                    self.sure = None;
                    (true, Some(self.change(change, inventory, stats)))
                }
            };
        }
        let before = (self.place, self.tile, self.skill);
        let sound = match (self.held, self.at) {
            _ if self.list => self.choose_skill(pressed, inventory, party, m),
            (Some(tile), _) if pressed.a => match has_scroll(stats, self.place.0) {
                true => Some(Sfx::Denied),
                false => self.ask(Change::Lay(tile), inventory, stats),
            },
            // It's in the bag till it's laid.
            (Some(_), _) if pressed.b => {
                self.held = None;
                Some(Sfx::Cursor)
            }
            (Some(_), _) => self.walk(pressed, stats),
            _ if pressed.b => return (false, Some(Sfx::Close)),
            _ if pressed.x => {
                (self.list, self.skill, self.ticks) = (true, 0, 0);
                Some(Sfx::Open)
            }
            _ if pressed.y => {
                self.at = match self.at {
                    At::Board => At::Tiles,
                    At::Tiles => At::Board,
                };
                Some(Sfx::Cursor)
            }
            (_, At::Board) if pressed.a => match self.under(stats) {
                _ if has_scroll(stats, self.place.0) => self.ask(Change::Out, inventory, stats),
                Some(_) => self.ask(Change::Lift, inventory, stats),
                None => None,
            },
            (_, At::Board) => self.walk(pressed, stats),
            (_, At::Tiles) if pressed.a => match inventory[item_of(self.tile)] {
                0 => Some(Sfx::Denied),
                _ => {
                    self.held = Some(self.tile);
                    Some(Sfx::Cursor)
                }
            },
            (_, At::Tiles) => self.choose(pressed),
        };
        if before == (self.place, self.tile, self.skill) {
            return (true, sound);
        }
        self.ticks = 0;
        (true, sound.or(Some(Sfx::Cursor)))
    }

    /// The list: up and down choose, A lays what's chosen, B or X closes it.
    fn choose_skill(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        m: usize,
    ) -> Option<Sfx> {
        if pressed.b || pressed.x {
            self.list = false;
            return Some(Sfx::Close);
        }
        if pressed.a {
            let entry = list::learnt(party).nth(self.skill);
            let stats = &mut party[m];
            let Some(entry) = entry.filter(|&entry| self.room(stats, entry)) else {
                return Some(Sfx::Denied);
            };
            self.list = false;
            return self.ask(Change::All(entry.tiles()), inventory, stats);
        }
        self.skill = ui::step(self.skill, pressed, list::learnt(party).count());
        None
    }

    /// Left and right choose a sign, up and down a colour.
    fn choose(&mut self, pressed: Buttons) -> Option<Sfx> {
        let (signs, suits) = (LETTERS.len(), SUITS.len());
        let (suit, sign) = (usize::from(self.tile.suit()), self.tile.0 as usize % signs);
        let by = |less: bool, more: bool, n: usize, count: usize| match (less, more) {
            (true, _) => (n + count - 1) % count,
            (_, true) => (n + 1) % count,
            _ => n,
        };
        let suit = by(pressed.up, pressed.down, suit, suits);
        let sign = by(pressed.left, pressed.right, sign, signs);
        self.tile = Tile((suit * signs + sign) as u8);
        None
    }

    /// The cursor goes from place to place, over the edge of a board onto the
    /// next one's; a scroll's all one place.
    fn walk(&mut self, pressed: Buttons, stats: &Stats) -> Option<Sfx> {
        let (slot, row, column) = self.place;
        let slots = stats.slots().max(1);
        let one = has_scroll(stats, slot);
        let high = stats.places(slot).len().max(1);
        let (slot, row, column) = match () {
            _ if pressed.left && (one || column == 0) => {
                ((slot + slots - 1) % slots, row, ACROSS - 1)
            }
            _ if pressed.right && (one || column == ACROSS - 1) => ((slot + 1) % slots, row, 0),
            _ if pressed.left => (slot, row, column - 1),
            _ if pressed.right => (slot, row, column + 1),
            _ if one => return None,
            _ if pressed.up => (slot, (row + high - 1) % high, column),
            _ if pressed.down => (slot, (row + 1) % high, column),
            _ => return None,
        };
        let high = stats.places(slot).len().max(1);
        self.place = (slot, row.min(high - 1), column);
        None
    }

    /// The tile with the cursor on the board.
    fn under(&self, stats: &Stats) -> Option<Tile> {
        let (slot, row, column) = self.place;
        laid(stats, slot)[row][column]
    }

    /// Whether `entry` can be laid in the slot with the cursor: what's there
    /// comes out, and the board's big enough.
    fn room(&self, stats: &Stats, entry: Entry) -> bool {
        let slot = self.place.0;
        let free = !stats.burned(slot) && !stats.stuck(slot);
        free && rows(&entry.tiles()) <= stats.places(slot).len()
    }

    /// Which of `tiles` there are, in the bag or in the slot with the cursor: a
    /// bit for each place, on where there's none to lay too.
    fn there(&self, tiles: &Board, inventory: &[u8], stats: &Stats) -> u8 {
        let slot = laid(stats, self.place.0);
        let count = |tiles: &[Option<Tile>], tile| {
            tiles.iter().filter(|&&other| other == Some(tile)).count()
        };
        let tiles = tiles.as_flattened();
        let mut there = 0;
        for (n, tile) in tiles.iter().enumerate() {
            // As many as there are, from the first on.
            let has = tile.is_none_or(|tile| {
                let all = usize::from(inventory[item_of(tile)]) + count(slot.as_flattened(), tile);
                count(&tiles[..n], tile) < all
            });
            there |= u8::from(has) << n;
        }
        there
    }

    /// Does `change`, once it's sure if something's being learnt there.
    fn ask(&mut self, change: Change, inventory: &mut [u8], stats: &mut Stats) -> Option<Sfx> {
        let slot = self.place.0;
        if stats.burned(slot) || stats.stuck(slot) {
            return Some(Sfx::Denied);
        }
        if stats.begun(slot) {
            self.sure = Some((change, false));
            return Some(Sfx::Open);
        }
        Some(self.change(change, inventory, stats))
    }

    fn change(&mut self, change: Change, inventory: &mut [u8], stats: &mut Stats) -> Sfx {
        let (slot, row, column) = self.place;
        let mut tiles = laid(stats, slot);
        let said = stats.teaches(slot);
        match change {
            Change::Out => {
                stats.socket(inventory, slot, None);
                return Sfx::Close;
            }
            Change::Lift => {
                let Some(tile) = tiles[row][column].take() else {
                    return Sfx::Denied;
                };
                (self.held, self.tile) = (Some(tile), tile);
                stats.lay(inventory, slot, tiles);
                return Sfx::Cursor;
            }
            Change::Lay(tile) => {
                tiles[row][column] = Some(tile);
                self.held = None;
            }
            Change::All(all) => {
                let there = self.there(&all, inventory, stats);
                tiles = all;
                for (n, tile) in tiles.iter_mut().flatten().enumerate() {
                    if there & 1 << n == 0 {
                        *tile = None;
                    }
                }
            }
        }
        stats.lay(inventory, slot, tiles);
        // Now it says something: a ding.
        match stats.teaches(slot).filter(|&now| !skills::nonsense(now)) {
            Some(now) if said != Some(now) => Sfx::Ding,
            _ => Sfx::Equip,
        }
    }

    /// Fills `area`, a window, with the boards of `party` member `m`'s weapon,
    /// each with what's in it, and about the one with the cursor; the tiles to
    /// lay under them; or the list of what's been learnt.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        (party, m): (&[Stats], usize),
    ) -> Result<(), D::Error> {
        let Some((_, yes)) = self.sure else {
            return self.draw_page(d, area, inventory, (party, m));
        };
        let mut dim = Dim {
            inner: &mut *d,
            light: ui::POPUP_LIGHT,
        };
        self.draw_page(&mut dim, area, inventory, (party, m))?;
        let lines = ["It'll lose", "its progress."];
        let choices = ["Continue", "Cancel"];
        ui::ask(d, &lines, 0, choices, area.center(), yes).map(|_| ())
    }

    fn draw_page<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        (party, m): (&[Stats], usize),
    ) -> Result<(), D::Error> {
        let stats = &party[m];
        ui::window(d, area)?;
        if self.list {
            draw_title(d, area, "Skills")?;
            divider(d, area, area.top_left.y + 14)?;
            let there = |entry: Entry| self.there(&entry.tiles(), inventory, stats);
            // Grey, if they're short of its tiles, or it's too big.
            let all = |entry| self.room(stats, entry) && there(entry) == u8::MAX;
            return list::draw(
                d,
                area,
                list::learnt(party),
                (self.skill, self.ticks),
                (there, party),
                |entry| {
                    let color = if all(entry) { WHITE } else { GREY };
                    (heapless::String::new(), color)
                },
            );
        }
        let top = area.top_left.y + 3;
        let right = area.top_left.x + area.size.width as i32 - 6;
        draw_title(
            d,
            area,
            stats.worn(Slot::Weapon).map_or("", |w| ITEMS[w].name),
        )?;
        let sprite = CHARACTERS[usize::from(stats.character)].sprite;
        sprite.draw_tile(d, (0, 0), Point::new(right - 14, top))?;
        self.draw_boards(d, Point::new(area.center().x, top + 14), stats)?;
        let under = Point::new(
            area.top_left.x + 6,
            top + 14 + size(MOST_ROWS).height as i32 + 3,
        );
        match self.at {
            At::Board => self.draw_about(d, under, stats),
            At::Tiles => {
                self.draw_suits(d, Point::new(area.top_left.x + 6, top + 16))?;
                let under = under - Point::new(0, 2);
                self.draw_tiles(d, Point::new(area.center().x, under.y), inventory)?;
                let under = under + Point::new(0, SIDE + 3);
                self.draw_name(d, under, stats)?;
                let Some(skill) = stats.teaches(self.place.0) else {
                    return Ok(());
                };
                let (_, word) = about_skill(skill);
                let line = Point::new(0, CHAR.height as i32 + 1);
                ui::marquee(d, &word, under + line, NAME, self.ticks, GREY)
            }
        }
    }

    /// The slots' boards, side by side, the middle of their top at `top`, and
    /// the cursor on them, unless it's on the tiles.
    fn draw_boards<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        top: Point,
        stats: &Stats,
    ) -> Result<(), D::Error> {
        let slots = stats.slots() as i32;
        let (wide, apart) = (size(1).width as i32, SIDE);
        let start = top.x - (slots * wide + (slots - 1) * apart) / 2;
        for n in 0..stats.slots() {
            let scroll = stats.scrolls[n].filter(|_| has_scroll(stats, n));
            let scroll = scroll.map(|s| ITEMS[usize::from(s.scroll)].tiles);
            let places = stats.places(n);
            let tiles = laid(stats, n);
            let (paper, rows) = match scroll {
                Some(rows) if !rows.is_empty() => (Paper::scroll(), rows),
                // One that isn't known, or the burned AP ones: nothing to see.
                _ => {
                    let paper = Paper {
                        colors: CLOTH,
                        places,
                        home: stats.laid(n).map_or(0, |laid| laid.home),
                        ..Paper::scroll()
                    };
                    (paper, &tiles[..places.len().clamp(1, MOST_ROWS)])
                }
            };
            // In the middle of where the longest would be.
            let down = (MOST_ROWS - rows.len()) as i32 * SIDE / 2;
            let at = Point::new(start + n as i32 * (wide + apart), top.y + down);
            paper.draw(d, at, rows)?;
            let (slot, row, column) = self.place;
            if slot != n || self.at == At::Tiles && self.held.is_none() {
                continue;
            }
            if has_scroll(stats, n) {
                ui::corners(d, &Rectangle::new(at, size(rows.len())).offset(1), 4)?;
                continue;
            }
            let at = place(at, row, column);
            let mut around = Rectangle::new(at, Size::new_equal(SIDE as u32)).offset(1);
            if let Some(tile) = self.held {
                // Above where it'd go.
                let lifted = at - Point::new(0, 3);
                SIGNS[usize::from(tile.0)].draw_all(d, lifted)?;
                around.top_left.y -= 3;
            }
            ui::corners(d, &around, 4)?;
        }
        Ok(())
    }

    /// The colours, the one to choose from with a frame.
    fn draw_suits<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
    ) -> Result<(), D::Error> {
        for (n, color) in COLORS.into_iter().enumerate() {
            let at = at + Point::new(0, n as i32 * 14);
            let area = Rectangle::new(at, Size::new_equal(10));
            let chosen = n == usize::from(self.tile.suit());
            d.fill_solid(&area.offset(1), if chosen { WHITE } else { INK })?;
            d.fill_solid(&area, INK)?;
            d.fill_solid(&area.offset(-1), color)?;
        }
        Ok(())
    }

    /// How many there are of each tile of the colour chosen, but for the one
    /// held, the middle of their top at `top`.
    fn draw_tiles<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        top: Point,
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        let (signs, step) = (LETTERS.len() as u8, SIDE + 3);
        let start = top.x - (i32::from(signs) * step - 3) / 2;
        for sign in 0..signs {
            let tile = Tile(self.tile.suit() * signs + sign);
            let at = Point::new(start + i32::from(sign) * step, top.y);
            let held = self.held == Some(tile);
            let many = inventory[item_of(tile)].saturating_sub(held.into());
            draw_pile(d, tile, at, many)?;
            if self.held.is_none() && tile == self.tile {
                ui::corners(
                    d,
                    &Rectangle::new(at, Size::new_equal(SIDE as u32)).offset(1),
                    4,
                )?;
            }
        }
        Ok(())
    }

    /// The name of what's in the slot with the cursor, and how far it's learnt.
    fn draw_name<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        stats: &Stats,
    ) -> Result<(), D::Error> {
        let slot = self.place.0;
        let Some((_, name)) = stats.shown(slot) else {
            return ui::text(d, "Empty", at, GREY);
        };
        let learning = stats.learning(slot).or(stats.mastering(slot));
        let learning = learning.or(stats.sticking(slot)).map(|(_, p)| p);
        let color = if learning.is_some() { WHITE } else { GREY };
        ui::marquee(d, &name, at, NAME, self.ticks, color)?;
        if let Some(progress) = learning {
            let wide = (name.len() as u32 * CHAR.width).min(NAME);
            skills::bar(d, at + Point::new(0, CHAR.height as i32), wide, progress)?;
        }
        Ok(())
    }

    /// Whether the tiles in the slot with the cursor say nothing, but would with
    /// one more on a free place.
    fn nearly(&self, stats: &Stats) -> bool {
        let slot = self.place.0;
        let says = |tiles: &Board| defs::read_tiles(tiles, 0) != Err(defs::Nonsense::Noise);
        let mut tiles = laid(stats, slot);
        let places = stats.places(slot).len() * ACROSS;
        let free = (0..places).filter(|&n| tiles.as_flattened()[n].is_none());
        let free: heapless::Vec<usize, { MOST_ROWS * ACROSS }> = free.collect();
        // Of one sign or another; in whatever colour.
        !says(&tiles)
            && free.iter().any(|&n| {
                let more = (0..LETTERS.len() as u8).any(|sign| {
                    tiles.as_flattened_mut()[n] = Some(Tile(sign));
                    says(&tiles)
                });
                tiles.as_flattened_mut()[n] = None;
                more
            })
    }

    /// All about what's in the slot with the cursor, from `at` on.
    fn draw_about<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        stats: &Stats,
    ) -> Result<(), D::Error> {
        self.draw_name(d, at, stats)?;
        let slot = self.place.0;
        let (about, word) = match (stats.teaches(slot), stats.scrolls[slot]) {
            (Some(skill), _) => {
                let (about, word) = about_skill(skill);
                match self.nearly(stats) {
                    true => ("A dull thud. But some of them nearly spoke.", word),
                    false => (about, word),
                }
            }
            (None, Some(scroll)) => about(scroll.scroll.into()),
            (None, None) => return Ok(()),
        };
        let line = Point::new(0, CHAR.height as i32 + 2);
        ui::marquee(d, about, at + line, NAME - CHAR.width, self.ticks, WHITE)?;
        ui::marquee(d, &word, at + line * 2, NAME, self.ticks, GREY)
    }

    /// What the buttons do now, in the corner of the window `area`.
    pub fn draw_hints<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        area: &Rectangle,
        (party, m): (&[Stats], usize),
    ) -> Result<(), D::Error> {
        if self.sure.is_some() {
            return Ok(());
        }
        let stats = &party[m];
        let slot = self.place.0;
        let fixed = stats.burned(slot) || stats.stuck(slot);
        let (x, back) = (Some("SKILLS"), Some("BACK"));
        let words = match self.at {
            _ if self.list => {
                let entry = list::learnt(party).nth(self.skill);
                let lay = entry.is_some_and(|entry| self.room(stats, entry));
                [None, None, lay.then_some("LAY"), back]
            }
            _ if self.held.is_some() => [None, None, Some("LAY"), Some("PUT AWAY")],
            At::Board => {
                let a = match self.under(stats) {
                    _ if has_scroll(stats, slot) => (!fixed).then_some("OUT"),
                    Some(_) => Some("LIFT"),
                    None => None,
                };
                [x, Some("TILES"), a, back]
            }
            At::Tiles => [x, Some("BOARD"), Some("TAKE"), back],
        };
        draw_buttons(screen, area, words)
    }
}

/// How much room a name has, left of the buttons.
const NAME: u32 = 11 * CHAR.width;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::{ITEM_COUNT, SKILL_IDS},
        skills::MAX_SLOTS,
    };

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
    const B: Buttons = Buttons { b: true, ..NONE };
    const X: Buttons = Buttons { x: true, ..NONE };
    const Y: Buttons = Buttons { y: true, ..NONE };
    const UP: Buttons = Buttons { up: true, ..NONE };
    const DOWN: Buttons = Buttons { down: true, ..NONE };
    const LEFT: Buttons = Buttons { left: true, ..NONE };

    /// Someone with a weapon of two slots, and a bag with this many of each
    /// tile.
    fn someone(many: u8) -> ([Stats; 1], [u8; ITEM_COUNT]) {
        let staff = (0..ITEM_COUNT).find(|&i| ITEMS[i].slots == 2 && ITEMS[i].burned.is_empty());
        let mut stats = Stats::new(0);
        stats.gear[Slot::Weapon as usize] = Some(staff.unwrap() as u16);
        (stats.scrolls, stats.learnt) = ([None; MAX_SLOTS], [0; _]);
        let mut bag = [0; ITEM_COUNT];
        for tile in 0..Tile::COUNT as u8 {
            bag[item_of(Tile(tile))] = many;
        }
        ([stats], bag)
    }

    fn fire_scroll() -> usize {
        let fire = SKILLS.iter().position(|s| {
            let written = s.written;
            written.is_some_and(|w| w.root == defs::Root::Fire && w.ways == Default::default())
        });
        let teaches = |&i: &usize| skills::taught(i) == fire;
        (0..ITEM_COUNT).find(teaches).unwrap()
    }

    /// A tile out of the bag onto a place, off it again, and back in the bag.
    #[test]
    fn a_tile_goes_and_comes_back() {
        let (mut party, mut bag) = someone(1);
        let mut boards = Boards::new(&bag, &party[0]);
        let mut press = |bag: &mut _, party: &mut _, pressed| boards.update(pressed, bag, party, 0);
        press(&mut bag, &mut party, A);
        press(&mut bag, &mut party, DOWN);
        press(&mut bag, &mut party, A);
        let first = item_of(Tile(0));
        assert_eq!(laid(&party[0], 0)[1][0], Some(Tile(0)));
        assert_eq!(bag[first], 0);
        // None left: no.
        let (_, sound) = press(&mut bag, &mut party, A);
        assert_eq!(sound, Some(Sfx::Denied));
        // On the boards till Y again: lifted, laid beside, lifted, put away.
        for pressed in [Y, A, LEFT, A] {
            press(&mut bag, &mut party, pressed);
        }
        assert_eq!(laid(&party[0], 1)[1][1], Some(Tile(0)));
        press(&mut bag, &mut party, A);
        assert_eq!((party[0].laid(1), bag[first]), (None, 1));
        assert!(press(&mut bag, &mut party, B).0);
        // An empty place: nothing. Then off it all.
        let (open, sound) = press(&mut bag, &mut party, A);
        assert_eq!((open, sound, boards.at), (true, None, At::Board));
        assert!(!boards.update(B, &mut bag, &mut party, 0).0);
    }

    /// A scroll's taken out at once, or once it's sure if it's learnt from.
    #[test]
    fn a_scroll_comes_out() {
        let scroll = fire_scroll();
        for ap in [0, 5] {
            let (mut party, mut bag) = someone(0);
            bag[scroll] = 1;
            party[0].socket(&mut bag, 0, Some(scroll));
            party[0].teach(ap);
            let mut boards = Boards::new(&bag, &party[0]);
            // No tiles: on the boards, the empty one.
            for pressed in [LEFT, A] {
                boards.update(pressed, &mut bag, &mut party, 0);
            }
            assert_eq!(boards.sure.is_some(), ap > 0);
            if ap > 0 {
                for pressed in [UP, A] {
                    boards.update(pressed, &mut bag, &mut party, 0);
                }
            }
            assert_eq!((party[0].scrolls[0], bag[scroll]), (None, 1));
        }
    }

    /// What anyone's learnt is laid as it's written, those tiles there are.
    #[test]
    fn a_skill_is_laid_again() {
        let fire = skills::taught(fire_scroll()).unwrap();
        for many in [3, 0] {
            let (mut party, mut bag) = someone(many);
            party[0].learnt[fire] = 1;
            let tiles = defs::board(ITEMS[fire_scroll()].tiles);
            // One there, at least.
            let one = tiles.iter().flatten().flatten().next().copied().unwrap();
            bag[item_of(one)] = bag[item_of(one)].max(1);
            let mut boards = Boards::new(&bag, &party[0]);
            for pressed in [X, A] {
                boards.update(pressed, &mut bag, &mut party, 0);
            }
            let on = laid(&party[0], 0);
            match many {
                0 => assert_eq!(on.iter().flatten().flatten().collect::<Vec<_>>(), [&one]),
                _ => assert_eq!(on, tiles, "{}", SKILL_IDS[fire]),
            }
        }
    }
}
