//! The boards of a piece of gear, over the Equip tab, for who has the Runes:
//! runes out of it are laid there, to say something of one's own; or in a weapon,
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
    /// The runes in the bag, one colour at a time.
    Runes,
}

/// A rune in hand, or several in one piece: which item, and by how many quarters
/// it's turned to the right.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Held {
    item: usize,
    quarters: u8,
}

impl Held {
    /// As it's first taken, as it's made.
    fn new(item: usize) -> Self {
        Self { item, quarters: 0 }
    }

    /// The `piece` of `board` that's `item`, as it lies there.
    fn off(board: &Board, item: usize, piece: u8) -> Self {
        let lies = Some(board.cut(piece));
        let quarters = (0..4).find(|&n| shape_of(item).turned(n) == lies);
        Self {
            item,
            quarters: quarters.unwrap_or(0),
        }
    }

    /// Its runes, as it's turned.
    fn shape(self) -> Board {
        shape_of(self.item)
            .turned(self.quarters)
            .unwrap_or_default()
    }

    /// How many rows and columns it takes.
    fn size(self) -> (usize, usize) {
        self.shape().size()
    }

    /// A quarter turn to the right, or on to the next a board's wide enough for.
    fn turned(self) -> Self {
        let on = (1..=4).map(|n| (self.quarters + n) % 4);
        let mut on = on.filter(|&n| shape_of(self.item).turned(n).is_some());
        Self {
            quarters: on.next().unwrap_or(self.quarters),
            ..self
        }
    }
}

/// Something to do to a slot, that what's being learnt there is lost by.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Change {
    /// The scroll out of it, into the bag.
    Out,
    /// The rune with the cursor off the board, and all in one piece with it.
    Lift,
    /// This one onto it, in place of any there.
    Lay(Held),
    /// All of these in place of what's there, those there are.
    All(Board),
}

pub struct Boards {
    /// The gear whose they are.
    gear: Slot,
    /// Whether there's one to lay runes on; or they're only to look at.
    lays: bool,
    /// Y goes from the one to the other, and nothing else does.
    at: At,
    /// The rune in hand, for the place with the cursor: out of the bag, or off
    /// the board.
    held: Option<Held>,
    /// Whether the list of what's been learnt is open.
    list: bool,
    /// The place with the cursor, or where the first of what's in hand would go:
    /// slot, row and column.
    place: (usize, usize, usize),
    /// The rune with the cursor: its colour and sign; or past the colours, which of
    /// those in one piece in the bag.
    suit: usize,
    sign: usize,
    joined: usize,
    /// Which skill has it.
    skill: usize,
    /// Asking whether to go on and lose what's been learnt: the answer so far.
    sure: Option<(Change, bool)>,
    ticks: u32,
}

impl Boards {
    /// Those of what `stats` has on in `gear`: on the first without a scroll, if
    /// there's one, and on the runes to lay there, if there are any.
    pub fn new(gear: Slot, inventory: &[u8], stats: &Stats) -> Self {
        let single = (0..Rune::COUNT as u8).map(Rune);
        let rune = single
            .into_iter()
            .find(|&rune| inventory[item_of(rune)] > 0);
        let joined = joined_in(inventory).next();
        let free = |&n: &usize| !matches!(stats.in_slot(gear, n), InSlot::Scroll(_));
        let slot = (0..stats.boards(gear)).find(free);
        Self {
            gear,
            lays: stats.lays(gear),
            at: match slot.and(rune.map(item_of).or(joined)) {
                Some(_) => At::Runes,
                None => At::Board,
            },
            held: None,
            list: false,
            place: (slot.unwrap_or(0), 0, 0),
            suit: match (rune, joined) {
                (None, Some(_)) => SUITS.len(),
                _ => rune.map_or(0, |rune| rune.suit().into()),
            },
            sign: rune.map_or(0, Rune::sign),
            joined: 0,
            skill: 0,
            sure: None,
            ticks: 0,
        }
    }

    /// The scroll in slot `n`, if that's what's there, not runes.
    fn scroll(&self, stats: &Stats, n: usize) -> Option<usize> {
        match stats.in_slot(self.gear, n) {
            InSlot::Scroll(scroll) => Some(scroll),
            _ => None,
        }
    }

    /// The runes laid in slot `n`.
    fn laid(&self, stats: &Stats, n: usize) -> Board {
        match stats.in_slot(self.gear, n) {
            InSlot::Runes(laid) => laid.runes,
            _ => Board::default(),
        }
    }

    /// The rune with the cursor, as an item: none past those in one piece, if
    /// they're gone.
    fn chosen(&self, inventory: &[u8]) -> Option<usize> {
        match self.suit < SUITS.len() {
            true => Some(item_of(Rune((self.suit * LETTERS.len() + self.sign) as u8))),
            false => joined_in(inventory).nth(self.joined),
        }
    }

    /// How many rows and columns there are for the cursor in slot `n`, or for the
    /// corner of what's in hand.
    fn room_for(&self, stats: &Stats, n: usize) -> (usize, usize) {
        let (high, wide) = self.held.map_or((1, 1), Held::size);
        let rows = stats.places(self.gear, n).len();
        ((rows + 1).saturating_sub(high).max(1), ACROSS + 1 - wide)
    }

    /// Whether what's in hand could be laid in the slot with the cursor.
    fn fits(&self, stats: &Stats, held: Held) -> bool {
        let slot = self.place.0;
        let rows = stats.places(self.gear, slot).len();
        self.scroll(stats, slot).is_none() && self.place.1 + held.size().0 <= rows
    }

    /// Back onto the board, if what's in hand now would reach over its edge.
    fn settle(&mut self, stats: &Stats) {
        let (slot, row, column) = self.place;
        let (rows, columns) = self.room_for(stats, slot);
        self.place = (slot, row.min(rows - 1), column.min(columns - 1));
    }

    /// What's in the slot with the cursor does something: a skill to learn, in a
    /// weapon, but no nonsense, or something by itself.
    fn says(&self, stats: &Stats) -> Option<(Option<usize>, Option<Worn>)> {
        let InSlot::Runes(laid) = stats.in_slot(self.gear, self.place.0) else {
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
        let cursor = |boards: &Self| {
            let rune = (boards.suit, boards.sign, boards.joined);
            (boards.place, rune, boards.skill)
        };
        let before = cursor(self);
        let sound = match (self.held, self.at) {
            _ if self.list => self.choose_skill(pressed, inventory, party, m),
            (Some(held), _) if pressed.a => match self.fits(stats, held) {
                false => Some(Sfx::Denied),
                true => self.ask(Change::Lay(held), inventory, stats),
            },
            // One rune's the same whichever way.
            (Some(held), _) if pressed.y && is_joined(held.item) => {
                self.held = Some(held.turned());
                self.settle(stats);
                Some(Sfx::Cursor)
            }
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
                    At::Board => At::Runes,
                    At::Runes => At::Board,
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
            (_, At::Runes) if pressed.a => {
                match self.chosen(inventory).filter(|&item| inventory[item] > 0) {
                    None => Some(Sfx::Denied),
                    Some(item) => {
                        self.held = Some(Held::new(item));
                        self.settle(stats);
                        Some(Sfx::Cursor)
                    }
                }
            }
            (_, At::Runes) => self.choose(pressed, inventory),
        };
        if before == cursor(self) {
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
            return self.ask(Change::All(entry.runes()), inventory, stats);
        }
        self.skill = ui::step(self.skill, pressed, list::learnt(party).count());
        None
    }

    /// Left and right choose a sign, up and down a colour; or past them, if there
    /// are any, one of those in one piece.
    fn choose(&mut self, pressed: Buttons, inventory: &[u8]) -> Option<Sfx> {
        let joined = joined_in(inventory).count();
        let suits = SUITS.len() + usize::from(joined > 0);
        let by = |less: bool, more: bool, n: usize, count: usize| match (less, more) {
            (true, _) => (n + count - 1) % count,
            (_, true) => (n + 1) % count,
            _ => n,
        };
        // The last of those may have been laid.
        self.suit = by(pressed.up, pressed.down, self.suit.min(suits - 1), suits);
        match self.suit < SUITS.len() {
            true => self.sign = by(pressed.left, pressed.right, self.sign, LETTERS.len()),
            false => {
                let at = self.joined.min(joined - 1);
                self.joined = by(pressed.left, pressed.right, at, joined);
            }
        }
        None
    }

    /// The cursor goes from place to place, over the edge of a board onto the
    /// next one's; a scroll's all one place.
    fn walk(&mut self, pressed: Buttons, stats: &Stats) -> Option<Sfx> {
        let (slot, row, column) = self.place;
        let slots = stats.boards(self.gear).max(1);
        let one = self.scroll(stats, slot).is_some();
        let (high, wide) = self.room_for(stats, slot);
        self.place = match () {
            _ if pressed.left && (one || column == 0) => {
                ((slot + slots - 1) % slots, row, usize::MAX)
            }
            _ if pressed.right && (one || column + 1 >= wide) => ((slot + 1) % slots, row, 0),
            _ if pressed.left => (slot, row, column - 1),
            _ if pressed.right => (slot, row, column + 1),
            _ if one => return None,
            _ if pressed.up => (slot, (row + high - 1) % high, column),
            _ if pressed.down => (slot, (row + 1) % high, column),
            _ => return None,
        };
        self.settle(stats);
        None
    }

    /// The rune with the cursor on the board.
    fn under(&self, stats: &Stats) -> Option<Rune> {
        let (slot, row, column) = self.place;
        self.laid(stats, slot)[row][column]
    }

    /// Whether no runes go in slot `n`: what's there won't come off, or it's an
    /// Empty Scroll, kept for a monster's.
    fn shut(&self, stats: &Stats, n: usize) -> bool {
        stats.locked(self.gear, n) || stats.waiting(self.gear, n)
    }

    /// Whether `entry` can be laid in the slot with the cursor: what's there
    /// comes out, unless it's an Empty Scroll, and the board's big enough.
    fn room(&self, stats: &Stats, entry: Entry) -> bool {
        let slot = self.place.0;
        !self.shut(stats, slot) && rows(&entry.runes()) <= stats.places(self.gear, slot).len()
    }

    /// Which of `runes` there are, in the bag or in the slot with the cursor: a
    /// bit for each place, on where there's none to lay too.
    fn there(&self, runes: &Board, inventory: &[u8], stats: &Stats) -> u8 {
        let laid = self.laid(stats, self.place.0);
        let mut there = u8::MAX;
        for (n, (item, piece)) in items_on(runes).enumerate() {
            // As many as there are, from the first on.
            let same = |&(other, _): &(usize, u8)| other == item;
            let all = usize::from(inventory[item]) + items_on(&laid).filter(same).count();
            if items_on(runes).take(n).filter(same).count() >= all {
                there &= !piece;
            }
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
        let mut runes = self.laid(stats, slot);
        let said = self.says(stats);
        match change {
            Change::Out => {
                stats.socket(inventory, slot, None);
                return Sfx::Close;
            }
            Change::Lift => {
                let piece = runes.piece(row * ACROSS + column);
                let Some((item, _)) = items_on(&runes).find(|&(_, other)| other == piece) else {
                    return Sfx::Denied;
                };
                self.held = Some(Held::off(&runes, item, piece));
                let (row, column) = Board::corner(piece);
                self.place = (slot, row, column);
                runes.take_off(piece);
                stats.lay(inventory, (self.gear, slot), runes);
                self.find(item, inventory);
                return Sfx::Cursor;
            }
            Change::Lay(held) => {
                runes.lay(&held.shape(), row * ACROSS + column);
                self.held = None;
            }
            Change::All(all) => {
                let there = self.there(&all, inventory, stats);
                runes = all;
                runes.take_off(!there);
            }
        }
        stats.lay(inventory, (self.gear, slot), runes);
        // Now it says something: a ding.
        match self.says(stats) {
            Some(now) if said != Some(now) => Sfx::Ding,
            _ => Sfx::Equip,
        }
    }

    /// The cursor on `item` among the runes in the bag.
    fn find(&mut self, item: usize, inventory: &[u8]) {
        match joined_in(inventory).position(|other| other == item) {
            Some(n) => (self.suit, self.joined) = (SUITS.len(), n),
            None => {
                let rune = Rune((item - FIRST_RUNE) as u8);
                (self.suit, self.sign) = (rune.suit().into(), rune.sign());
            }
        }
    }

    /// Fills `area`, a window, with the boards of `party` member `m`'s gear,
    /// each with what's in it, and about the one with the cursor; the runes to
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
            let there = |entry: Entry| self.there(&entry.runes(), inventory, stats);
            // Grey, if they're short of its runes, or it's too big.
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
        // Bent ones in the bag reach up over the boards, unless it's them one's
        // busy with.
        let boards = Point::new(area.center().x, top + 14);
        let choosing = self.at == At::Runes && self.held.is_none();
        if choosing || self.at == At::Board {
            self.draw_boards(d, boards, stats)?;
        }
        let under = Point::new(
            area.top_left.x + 6,
            top + 14 + size(MOST_ROWS).height as i32 + 3,
        );
        match self.at {
            At::Board => self.draw_about(d, under, stats),
            At::Runes => {
                let any = joined_in(inventory).next().is_some();
                self.draw_suits(d, Point::new(area.top_left.x + 6, top + 16), any)?;
                let under = under - Point::new(0, 2);
                self.draw_runes(d, Point::new(area.center().x, under.y), inventory)?;
                if !choosing {
                    self.draw_boards(d, boards, stats)?;
                }
                let under = under + Point::new(0, SIDE + 3);
                self.draw_name(d, under, stats)?;
                let (_, word) = self.about(stats);
                let line = Point::new(0, CHAR.height as i32 + 1);
                ui::marquee(d, &word, under + line, NAME, self.ticks, GREY)
            }
        }
    }

    /// The slots' boards, side by side, the middle of their top at `top`, and
    /// the cursor on them, unless it's on the runes.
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
            let scroll = self.scroll(stats, n).map(|scroll| ITEMS[scroll].runes);
            let places = stats.places(self.gear, n);
            let runes = match scroll {
                Some(rows) => Board::new(rows),
                None => self.laid(stats, n),
            };
            let (paper, high) = match scroll {
                Some(rows) if !rows.is_empty() => (Paper::scroll(), rows.len()),
                // One that isn't known, or the Empty Scroll: how big it is.
                _ => {
                    let paper = Paper {
                        colors: CLOTH,
                        places,
                        home: defs::at_home(&runes, places),
                        ..Paper::scroll()
                    };
                    (paper, places.len().clamp(1, MOST_ROWS))
                }
            };
            let at = Point::new(start + n as i32 * (wide + apart), top.y);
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
                    (&runes, high),
                )?;
            } else {
                paper.draw(d, at, (&runes, high))?;
            }
            let (slot, row, column) = self.place;
            let here = slot == n && (self.at == At::Board || self.held.is_some());
            if here && scroll.is_some() {
                ui::corners(d, &Rectangle::new(at, size(high)).offset(1), 4)?;
            }
            if self.shut(stats, n) {
                draw_lock(d, at + size(high) - Point::new(5, 5))?;
            }
            if !here || scroll.is_some() {
                continue;
            }
            let at = place(at, row, column);
            let (high, wide) = self.held.map_or((1, 1), Held::size);
            let size = Size::new(wide as u32, high as u32) * SIDE as u32;
            let mut around = Rectangle::new(at, size).offset(1);
            if let Some(held) = self.held {
                // Above where it'd go.
                let lifted = at - Point::new(0, 3);
                draw_piece(d, &held.shape(), lifted, 0)?;
                around.top_left.y -= 3;
            }
            ui::corners(d, &around, 4)?;
        }
        Ok(())
    }

    /// The colours, the one to choose from with a frame; and under them all four at
    /// once, for those in one piece, if there are `any`.
    fn draw_suits<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        any: bool,
    ) -> Result<(), D::Error> {
        let apart = if any { 12 } else { 14 };
        for n in 0..COLORS.len() + usize::from(any) {
            let at = at + Point::new(0, n as i32 * apart);
            let area = Rectangle::new(at, Size::new_equal(10));
            d.fill_solid(&area.offset(1), INK)?;
            if n == self.suit {
                d.fill_solid(&area.offset(1), WHITE)?;
                d.fill_solid(&area, INK)?;
            }
            let inside = area.offset(-1);
            match COLORS.get(n) {
                Some(&color) => d.fill_solid(&inside, color)?,
                None => {
                    for (n, color) in (0..).zip(COLORS) {
                        let corner = inside.top_left + Point::new(n % 2, n / 2) * 4;
                        d.fill_solid(&Rectangle::new(corner, Size::new_equal(4)), color)?;
                    }
                }
            }
        }
        Ok(())
    }

    /// How many there are of each rune of the colour chosen, or of those in one
    /// piece, but for the one held, the middle of their top at `top`.
    fn draw_runes<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        top: Point,
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        const APART: i32 = 3;
        let room = LETTERS.len() as i32 * (SIDE + APART) - APART;
        let left = top.x - room / 2;
        let first = item_of(Rune((self.suit.min(SUITS.len() - 1) * LETTERS.len()) as u8));
        let joined = self.suit >= SUITS.len();
        let single = (first..first + LETTERS.len()).filter(|_| !joined);
        let all = single.chain(joined_in(inventory).filter(|_| joined));
        let wide = |item: usize| flat(item).1.1 as i32 * SIDE;
        let chosen = self.chosen(inventory);
        // Those past the edge, with the one chosen on it, are off to the left.
        let before = all.clone().take_while(|&item| Some(item) != chosen);
        let before: i32 = before.map(|item| wide(item) + APART).sum();
        let off = (before + chosen.map_or(0, wide) - room).max(0);
        let mut x = -off;
        for item in all {
            let (at, width) = (Point::new(left + x, top.y), wide(item));
            let seen = x >= 0 && x + width <= room;
            x += width + APART;
            if !seen {
                continue;
            }
            let held = self.held.is_some_and(|held| held.item == item);
            let many = inventory[item].saturating_sub(held.into());
            draw_pile(d, item, at + Point::new(0, SIDE), many)?;
            if self.held.is_none() && Some(item) == chosen {
                let high = flat(item).1.0 as i32;
                let corner = at - Point::new(0, (high - 1) * SIDE);
                let around = Rectangle::new(corner, Size::new(width as u32, (high * SIDE) as u32));
                ui::corners(d, &around.offset(1), 4)?;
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
            InSlot::Runes(laid) => {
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

    /// Whether the runes in the slot with the cursor say nothing, but would with
    /// one more on a free place.
    fn nearly(&self, stats: &Stats) -> bool {
        let slot = self.place.0;
        let says = |runes: &Board| defs::read_runes(runes, 0) != Err(defs::Nonsense::Noise);
        let mut runes = self.laid(stats, slot);
        let places = stats.places(self.gear, slot).len() * ACROSS;
        let free = (0..places).filter(|&n| runes.as_flattened()[n].is_none());
        let free: heapless::Vec<usize, { MOST_ROWS * ACROSS }> = free.collect();
        // Of one sign or another; in whatever colour.
        !says(&runes)
            && free.iter().any(|&n| {
                let more = (0..LETTERS.len() as u8).any(|sign| {
                    runes.as_flattened_mut()[n] = Some(Rune(sign));
                    says(&runes)
                });
                runes.as_flattened_mut()[n] = None;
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
            InSlot::Runes(laid) => laid,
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
            _ if let Some(held) = self.held => {
                let turns = is_joined(held.item);
                let lay = self.fits(stats, held).then_some("LAY");
                [None, turns.then_some("TURN"), lay, Some("PUT AWAY")]
            }
            At::Board => {
                let a = match self.scroll(stats, slot) {
                    Some(_) if stats.locked(self.gear, slot) => None,
                    Some(_) => Some("OUT"),
                    None => self.under(stats).map(|_| "LIFT"),
                };
                [skills, Some("RUNES"), a, back]
            }
            At::Runes => [skills, Some("BOARD"), Some("TAKE"), back],
        };
        ui::Pad::in_corner(screen, area, words)
    }
}

/// How much room a name has, left of the buttons.
const NAME: u32 = 11 * CHAR.width;

/// How grey a board that's shut is, out of `GRAY_FULL`, and how light, in eighths:
/// its runes' colours can still be told apart, to lay the same elsewhere.
const LOCKED_GRAY: u8 = 8;
const LOCKED_LIGHT: u8 = 6;

/// A little padlock, its corner at `at`: no runes go there.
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
        assets::{ITEM_COUNT, JOINED, SKILL_IDS},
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
    const RIGHT: Buttons = Buttons {
        right: true,
        ..NONE
    };

    /// Someone with a weapon of two slots, and a bag with this many of each
    /// rune.
    fn someone(many: u8) -> ([Stats; 1], [u8; ITEM_COUNT]) {
        let staff = (0..ITEM_COUNT).find(|&i| ITEMS[i].slots == 2 && ITEMS[i].burned.is_empty());
        let mut stats = Stats::new(0);
        stats.gear[Slot::Weapon as usize] = Some(staff.unwrap() as u16);
        (stats.scrolls, stats.learnt) = ([None; MAX_SLOTS], [0; _]);
        let mut bag = [0; ITEM_COUNT];
        for rune in 0..Rune::COUNT as u8 {
            bag[item_of(Rune(rune))] = many;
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

    /// A rune out of the bag onto a place, off it again, and back in the bag.
    #[test]
    fn a_rune_goes_and_comes_back() {
        let (mut party, mut bag) = someone(1);
        let mut boards = Boards::new(Slot::Weapon, &bag, &party[0]);
        let mut press = |bag: &mut _, party: &mut _, pressed| boards.update(pressed, bag, party, 0);
        press(&mut bag, &mut party, A);
        press(&mut bag, &mut party, DOWN);
        press(&mut bag, &mut party, A);
        let first = item_of(Rune(0));
        assert_eq!(party[0].laid(0).unwrap().runes[1][0], Some(Rune(0)));
        assert_eq!(bag[first], 0);
        // None left: no.
        let (_, sound) = press(&mut bag, &mut party, A);
        assert_eq!(sound, Some(Sfx::Denied));
        // On the boards till Y again: lifted, laid beside, lifted, put away.
        for pressed in [Y, A, LEFT, A] {
            press(&mut bag, &mut party, pressed);
        }
        assert_eq!(party[0].laid(1).unwrap().runes[1][1], Some(Rune(0)));
        press(&mut bag, &mut party, A);
        assert_eq!((party[0].laid(1), bag[first]), (None, 1));
        assert!(press(&mut bag, &mut party, B).0);
        // An empty place: nothing. Then off it all.
        let (open, sound) = press(&mut bag, &mut party, A);
        assert_eq!((open, sound, boards.at), (true, None, At::Board));
        assert!(!boards.update(B, &mut bag, &mut party, 0).0);
    }

    /// Several in one piece, out of the bag past the colours: down a column, turned
    /// along a row if it's short enough, upside down if not; over another, that's
    /// back in the bag whole; and off again as it lay.
    #[test]
    fn a_piece_goes_as_one() {
        let (mut party, mut bag) = someone(0);
        let index = |long| JOINED.iter().position(|piece| piece.size() == (long, 1));
        let [two, three] = [index(2), index(3)].map(|n| FIRST_JOINED + n.unwrap());
        (bag[two], bag[three]) = (1, 1);
        let mut boards = Boards::new(Slot::Weapon, &bag, &party[0]);
        assert_eq!((boards.at, boards.suit), (At::Runes, SUITS.len()));
        boards.find(three, &bag);
        let runes = |item: usize| shape_of(item).runes(u8::MAX).collect::<Vec<Rune>>();
        let on = |party: &[Stats]| {
            let board = party[0].laid(0).map(|laid| laid.runes).unwrap_or_default();
            let pieces: Vec<Vec<Rune>> = board.pieces().map(|p| board.runes(p).collect()).collect();
            pieces
        };
        let press = |boards: &mut Boards, bag: &mut _, party: &mut _, all: &[Buttons]| {
            for &pressed in all {
                boards.update(pressed, bag, party, 0);
            }
        };
        press(&mut boards, &mut bag, &mut party, &[A, Y, A]);
        let mut back = runes(three);
        back.reverse();
        assert_eq!((on(&party), bag[three]), (vec![back.clone()], 0));
        // The one left is the one there is now, whatever had the cursor.
        press(&mut boards, &mut bag, &mut party, &[LEFT, A, Y]);
        let held = boards.held.unwrap();
        assert_eq!((held.item, held.size()), (two, (1, 2)));
        press(&mut boards, &mut bag, &mut party, &[DOWN, A]);
        assert_eq!((bag[two], bag[three]), (0, 1), "the other's back whole");
        assert_eq!(on(&party).len(), 1);
        // Off it again: turned as it was, and where.
        press(&mut boards, &mut bag, &mut party, &[Y, RIGHT, A]);
        assert_eq!((boards.held, boards.place), (Some(held), (0, 1, 0)));
        assert_eq!((on(&party).len(), bag[two]), (0, 1));
    }

    /// Turned all the way round, a piece is as it was, whether it's in a line or
    /// bent, and laid any way it's known again.
    #[test]
    fn a_piece_turns_round() {
        assert!(JOINED.iter().any(|piece| piece.size().1 > 1), "none bent");
        for (n, piece) in JOINED.iter().enumerate() {
            let held = Held::new(FIRST_JOINED + n);
            let mut turned = held;
            let turns = if piece.size().0 > ACROSS { 2 } else { 4 };
            for turn in 0..turns {
                assert!(turn == 0 || turned != held, "{piece:?}");
                let mut board = Board::default();
                assert!(board.lay(&turned.shape(), 0));
                let piece = board.pieces().next().unwrap();
                assert_eq!(items_on(&board).next(), Some((held.item, piece)));
                assert_eq!(Held::off(&board, held.item, piece), turned);
                turned = turned.turned();
            }
            assert_eq!(turned, held);
        }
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
            // No runes: on the boards, the empty one.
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

    /// Runes are laid on another piece with a board too, and go back in the bag as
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

    /// What anyone's learnt is laid as it's written, those runes there are.
    #[test]
    fn a_skill_is_laid_again() {
        let fire = skills::taught(fire_scroll()).unwrap();
        for many in [3, 0] {
            let (mut party, mut bag) = someone(many);
            party[0].learnt[fire] = 1;
            let runes = Board::new(ITEMS[fire_scroll()].runes);
            // One there, at least.
            let one = runes.iter().flatten().flatten().next().copied().unwrap();
            bag[item_of(one)] = bag[item_of(one)].max(1);
            let mut boards = Boards::new(Slot::Weapon, &bag, &party[0]);
            for pressed in [X, A] {
                boards.update(pressed, &mut bag, &mut party, 0);
            }
            let on = boards.laid(&party[0], 0);
            match many {
                0 => assert_eq!(on.iter().flatten().flatten().collect::<Vec<_>>(), [&one]),
                _ => assert_eq!(on, runes, "{}", SKILL_IDS[fire]),
            }
        }
    }
}
