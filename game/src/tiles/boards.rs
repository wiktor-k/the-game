//! The boards of a piece of gear, over the Equip tab, for who has the Tile Bag:
//! tiles out of it are laid there, to say something of one's own; or in a weapon,
//! what's been learnt is laid again. A scroll in a slot is there to look at, or to
//! take out, unless it's locked: burned in, as those of other gear are.

use core::cell::Cell;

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
    /// The gear whose they are.
    gear: Slot,
    /// Whether there's one to lay tiles on; or they're only to look at.
    lays: bool,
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

impl Boards {
    /// Those of what `stats` has on in `gear`: on the first without a scroll, if
    /// there's one, and on the tiles to lay there, if there are any.
    pub fn new(gear: Slot, inventory: &[u8], stats: &Stats) -> Self {
        let tiles = (0..Tile::COUNT as u8).map(Tile);
        let tile = tiles.into_iter().find(|&tile| inventory[item_of(tile)] > 0);
        let free = |&n: &usize| !matches!(stats.in_slot(gear, n), InSlot::Scroll(_));
        let slot = (0..stats.boards(gear)).find(free);
        Self {
            gear,
            lays: stats.lays(gear),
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

    /// The scroll in slot `n`, if that's what's there, not tiles.
    fn scroll(&self, stats: &Stats, n: usize) -> Option<usize> {
        match stats.in_slot(self.gear, n) {
            InSlot::Scroll(scroll) => Some(scroll),
            _ => None,
        }
    }

    /// The tiles laid in slot `n`.
    fn laid(&self, stats: &Stats, n: usize) -> Board {
        match stats.in_slot(self.gear, n) {
            InSlot::Tiles(laid) => laid.tiles,
            _ => Board::default(),
        }
    }

    /// What's in the slot with the cursor does something: a skill to learn, in a
    /// weapon, but no nonsense, or something by itself.
    fn says(&self, stats: &Stats) -> Option<(Option<usize>, Option<Worn>)> {
        let InSlot::Tiles(laid) = stats.in_slot(self.gear, self.place.0) else {
            return None;
        };
        let skill = laid.skill().filter(|_| self.gear == Slot::Weapon);
        let says = (skill.filter(|&skill| !skills::nonsense(skill)), laid.worn());
        (says != (None, None)).then_some(says)
    }

    /// A tick, for `party` member `m`'s gear: whether it's still open, and the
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
            (Some(tile), _) if pressed.a => match self.scroll(stats, self.place.0) {
                Some(_) => Some(Sfx::Denied),
                None => self.ask(Change::Lay(tile), inventory, stats),
            },
            // It's in the bag till it's laid.
            (Some(_), _) if pressed.b => {
                self.held = None;
                Some(Sfx::Cursor)
            }
            (Some(_), _) => self.walk(pressed, stats),
            _ if pressed.b => return (false, Some(Sfx::Close)),
            // Only to look at: nothing but to go from one to the next.
            _ if !self.lays => self.walk(pressed, stats),
            // Only a weapon teaches.
            _ if pressed.x && self.gear == Slot::Weapon => {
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
                _ if self.scroll(stats, self.place.0).is_some() => {
                    self.ask(Change::Out, inventory, stats)
                }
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
        let slots = stats.boards(self.gear).max(1);
        let one = self.scroll(stats, slot).is_some();
        let high = stats.places(self.gear, slot).len().max(1);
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
        let high = stats.places(self.gear, slot).len().max(1);
        self.place = (slot, row.min(high - 1), column);
        None
    }

    /// The tile with the cursor on the board.
    fn under(&self, stats: &Stats) -> Option<Tile> {
        let (slot, row, column) = self.place;
        self.laid(stats, slot)[row][column]
    }

    /// Whether no tiles go in slot `n`: what's there won't come off, or it's an
    /// Empty Scroll, kept for a monster's.
    fn shut(&self, stats: &Stats, n: usize) -> bool {
        stats.locked(self.gear, n) || stats.waiting(self.gear, n)
    }

    /// Whether `entry` can be laid in the slot with the cursor: what's there
    /// comes out, unless it's an Empty Scroll, and the board's big enough.
    fn room(&self, stats: &Stats, entry: Entry) -> bool {
        let slot = self.place.0;
        !self.shut(stats, slot) && rows(&entry.tiles()) <= stats.places(self.gear, slot).len()
    }

    /// Which of `tiles` there are, in the bag or in the slot with the cursor: a
    /// bit for each place, on where there's none to lay too.
    fn there(&self, tiles: &Board, inventory: &[u8], stats: &Stats) -> u8 {
        let slot = self.laid(stats, self.place.0);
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
        if stats.locked(self.gear, slot) {
            return Some(Sfx::Denied);
        }
        if self.gear == Slot::Weapon && stats.begun(slot) {
            self.sure = Some((change, false));
            return Some(Sfx::Open);
        }
        Some(self.change(change, inventory, stats))
    }

    fn change(&mut self, change: Change, inventory: &mut [u8], stats: &mut Stats) -> Sfx {
        let (slot, row, column) = self.place;
        let mut tiles = self.laid(stats, slot);
        let said = self.says(stats);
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
                stats.lay(inventory, (self.gear, slot), tiles);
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
        stats.lay(inventory, (self.gear, slot), tiles);
        // Now it says something: a ding.
        match self.says(stats) {
            Some(now) if said != Some(now) => Sfx::Ding,
            _ => Sfx::Equip,
        }
    }

    /// Fills `area`, a window, with the boards of `party` member `m`'s gear,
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
        draw_title(d, area, stats.worn(self.gear).map_or("", |w| ITEMS[w].name))?;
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
                let (_, word) = self.about(stats);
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
        let slots = stats.boards(self.gear) as i32;
        let (wide, apart) = (size(1).width as i32, SIDE);
        let start = top.x - (slots * wide + (slots - 1) * apart) / 2;
        for n in 0..stats.boards(self.gear) {
            let scroll = self.scroll(stats, n).map(|scroll| ITEMS[scroll].tiles);
            let places = stats.places(self.gear, n);
            let tiles = self.laid(stats, n);
            let (paper, rows) = match scroll {
                Some(rows) if !rows.is_empty() => (Paper::scroll(), rows),
                // One that isn't known, or the Empty Scroll: how big it is.
                _ => {
                    let paper = Paper {
                        colors: CLOTH,
                        places,
                        home: defs::at_home(&tiles, places),
                        ..Paper::scroll()
                    };
                    (paper, &tiles[..places.len().clamp(1, MOST_ROWS)])
                }
            };
            // In the middle of where the longest would be.
            let down = (MOST_ROWS - rows.len()) as i32 * SIDE / 2;
            let at = Point::new(start + n as i32 * (wide + apart), top.y + down);
            if self.shut(stats, n) {
                let mut dim = Dim {
                    inner: d,
                    light: LOCKED_LIGHT,
                };
                let on = Cell::new(LOCKED_GRAY);
                paper.draw(
                    &mut Gray {
                        inner: &mut dim,
                        on: &on,
                    },
                    at,
                    rows,
                )?;
            } else {
                paper.draw(d, at, rows)?;
            }
            let (slot, row, column) = self.place;
            let here = slot == n && (self.at == At::Board || self.held.is_some());
            if here && scroll.is_some() {
                ui::corners(d, &Rectangle::new(at, size(rows.len())).offset(1), 4)?;
            }
            if self.shut(stats, n) {
                draw_lock(d, at + size(rows.len()) - Point::new(5, 5))?;
            }
            if !here || scroll.is_some() {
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
        let weapon = self.gear == Slot::Weapon;
        let (name, lit) = match stats.in_slot(self.gear, slot) {
            InSlot::Nothing => return ui::text(d, "Empty", at, GREY),
            InSlot::Scroll(scroll) => (Name::Given(ITEMS[scroll].name), false),
            // Doing something: not a skill in what's no weapon.
            InSlot::Tiles(laid) => {
                let skill = weapon && laid.skill().is_some();
                (laid.shown(self.gear).1, laid.worn().is_some() && !skill)
            }
        };
        let learning = || {
            let learning = stats.learning(slot).or(stats.mastering(slot));
            learning.or(stats.sticking(slot)).map(|(_, p)| p)
        };
        let learning = weapon.then(learning).flatten();
        let color = if lit || learning.is_some() {
            WHITE
        } else {
            GREY
        };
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
        let mut tiles = self.laid(stats, slot);
        let places = stats.places(self.gear, slot).len() * ACROSS;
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
        let (about, word) = self.about(stats);
        let line = Point::new(0, CHAR.height as i32 + 2);
        ui::marquee(d, about, at + line, NAME - CHAR.width, self.ticks, WHITE)?;
        ui::marquee(d, &word, at + line * 2, NAME, self.ticks, GREY)
    }

    /// What's in the slot with the cursor is about, and in a word what it takes or
    /// gives.
    fn about(&self, stats: &Stats) -> (&'static str, heapless::String<EFFECT>) {
        let slot = self.place.0;
        let mut word = heapless::String::new();
        let laid = match stats.in_slot(self.gear, slot) {
            InSlot::Nothing => return ("", word),
            InSlot::Scroll(scroll) if self.gear == Slot::Weapon => return about(scroll),
            InSlot::Scroll(scroll) => {
                let def = &ITEMS[scroll];
                match def.gives() {
                    true => _ = def.write_passive(&mut word),
                    false => def.write_effect(&mut word),
                }
                return (def.description, word);
            }
            InSlot::Tiles(laid) => laid,
        };
        let nearly = self.nearly(stats);
        if let (Slot::Weapon, Some(skill)) = (self.gear, laid.skill()) {
            let (about, word) = about_skill(skill);
            return match nearly {
                true => ("A dull thud. But some of them nearly spoke.", word),
                false => (about, word),
            };
        }
        let about = match laid.worn() {
            Some(worn) => {
                if let Some(mp) = laid.costs() {
                    let _ = write!(word, "{mp} MP");
                }
                worn.def().about
            }
            _ if nearly => "Nothing. But some of them nearly spoke.",
            _ if laid.skill().is_some_and(skills::nonsense) => "They say nothing.",
            // It doesn't say when.
            _ => "Only a weapon teaches it.",
        };
        (about, word)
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
        let back = Some("BACK");
        let skills = (self.gear == Slot::Weapon).then_some("SKILLS");
        let words = match self.at {
            _ if !self.lays => [None, None, None, back],
            _ if self.list => {
                let entry = list::learnt(party).nth(self.skill);
                let lay = entry.is_some_and(|entry| self.room(stats, entry));
                [None, None, lay.then_some("LAY"), back]
            }
            _ if self.held.is_some() => {
                let free = self.scroll(stats, slot).is_none();
                [None, None, free.then_some("LAY"), Some("PUT AWAY")]
            }
            At::Board => {
                let a = match self.scroll(stats, slot) {
                    Some(_) if stats.locked(self.gear, slot) => None,
                    Some(_) => Some("OUT"),
                    None => self.under(stats).map(|_| "LIFT"),
                };
                [skills, Some("TILES"), a, back]
            }
            At::Tiles => [skills, Some("BOARD"), Some("TAKE"), back],
        };
        draw_buttons(screen, area, words)
    }
}

/// How much room a name has, left of the buttons.
const NAME: u32 = 11 * CHAR.width;

/// How grey a board that's shut is, out of `GRAY_FULL`, and how light, in eighths:
/// its tiles' colours can still be told apart, to lay the same elsewhere.
const LOCKED_GRAY: u8 = 8;
const LOCKED_LIGHT: u8 = 6;

/// A little padlock, its corner at `at`: no tiles go there.
fn draw_lock<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point) -> Result<(), D::Error> {
    const LOCK: [&str; 8] = [
        " ##### ", "##...##", "#.###.#", "##.#.##", "#.....#", "#..#..#", "#.....#", "#######",
    ];
    for (y, row) in LOCK.iter().enumerate() {
        for (x, c) in row.bytes().enumerate().filter(|&(_, c)| c != b' ') {
            let color = if c == b'#' { INK } else { skills::YELLOW };
            Pixel(at + Point::new(x as i32, y as i32), color).draw(d)?;
        }
    }
    Ok(())
}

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
        let mut boards = Boards::new(Slot::Weapon, &bag, &party[0]);
        let mut press = |bag: &mut _, party: &mut _, pressed| boards.update(pressed, bag, party, 0);
        press(&mut bag, &mut party, A);
        press(&mut bag, &mut party, DOWN);
        press(&mut bag, &mut party, A);
        let first = item_of(Tile(0));
        assert_eq!(party[0].laid(0).unwrap().tiles[1][0], Some(Tile(0)));
        assert_eq!(bag[first], 0);
        // None left: no.
        let (_, sound) = press(&mut bag, &mut party, A);
        assert_eq!(sound, Some(Sfx::Denied));
        // On the boards till Y again: lifted, laid beside, lifted, put away.
        for pressed in [Y, A, LEFT, A] {
            press(&mut bag, &mut party, pressed);
        }
        assert_eq!(party[0].laid(1).unwrap().tiles[1][1], Some(Tile(0)));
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
            let mut boards = Boards::new(Slot::Weapon, &bag, &party[0]);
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

    /// Tiles are laid on another piece with a board too, and go back in the bag as
    /// it's taken off. None goes on one with only
    /// burned in scrolls: it's there to look at, and go on to the next.
    #[test]
    fn other_gear_has_boards_too() {
        let (mut party, mut bag) = someone(3);
        let wear = |party: &mut [Stats; 1], slot, which: fn(&items::ItemDef) -> bool| {
            let fits = |&i: &usize| {
                matches!(ITEMS[i].effect, items::Effect::Equip(of, ..) if of == slot)
                    && which(&ITEMS[i])
            };
            party[0].gear[slot as usize] = (0..ITEM_COUNT).find(fits).map(|i| i as u16);
        };
        wear(&mut party, Slot::Armor, |item| !item.boards.is_empty());
        let full = bag;
        let mut boards = Boards::new(Slot::Armor, &bag, &party[0]);
        boards.update(A, &mut bag, &mut party, 0);
        boards.update(A, &mut bag, &mut party, 0);
        assert!(party[0].piece(Slot::Armor).is_some());
        // Only a weapon teaches: no skills to pick from.
        boards.update(B, &mut bag, &mut party, 0);
        boards.update(X, &mut bag, &mut party, 0);
        assert!(!boards.list);
        party[0].clear_piece(&mut bag, Slot::Armor);
        assert_eq!((party[0].piece(Slot::Armor), bag), (None, full));

        wear(&mut party, Slot::Accessory, |item| item.burned.len() == 2);
        let before = bag;
        let mut boards = Boards::new(Slot::Accessory, &bag, &party[0]);
        for pressed in [A, Y, X, LEFT, A] {
            boards.update(pressed, &mut bag, &mut party, 0);
        }
        assert_eq!((boards.place.0, boards.at, bag), (1, At::Board, before));
        assert!(!boards.update(B, &mut bag, &mut party, 0).0);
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
            let mut boards = Boards::new(Slot::Weapon, &bag, &party[0]);
            for pressed in [X, A] {
                boards.update(pressed, &mut bag, &mut party, 0);
            }
            let on = boards.laid(&party[0], 0);
            match many {
                0 => assert_eq!(on.iter().flatten().flatten().collect::<Vec<_>>(), [&one]),
                _ => assert_eq!(on, tiles, "{}", SKILL_IDS[fire]),
            }
        }
    }
}
