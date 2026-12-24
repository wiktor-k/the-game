//! Saving: what a save holds, its bytes, and the screen to pick a slot.
//!
//! A save names items, flags, characters and the map by hashes of their
//! names, so it still loads after `items.lisp`, the scripts or the maps
//! change; whatever is gone is left out. The platform stores the bytes:
//! flash on the device, the browser's storage, files for the simulator.

use core::fmt::Write as _;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons, TICKS_PER_SECOND,
    actor::Dir,
    assets::{
        CARD_COUNT, CARD_IDS, CHARACTER_IDS, CHARACTERS, ERRANDS, FLAG_COUNT, FLAG_NAMES, GOLD,
        ITEM_COUNT, ITEM_IDS, MAPS, SCALE, SKILL_COUNT, SKILL_IDS, Sfx,
    },
    cards::{Card, Collection, HAND},
    duel::{Taken, Wins},
    items::{self, Party, Stats},
    journal::Journal,
    scaled::Dim,
    skills::{self, Socketed},
    ui::{self, CHAR, GREY, WHITE},
};

/// Save slots.
pub const SLOTS: usize = 3;
/// Most bytes a save takes: a flash sector.
pub const SAVE_SIZE: usize = 4096;

/// A hand's card at no level in particular: the best of its kind, see
/// [`Save::hand`].
pub const BEST: u8 = u8::MAX;
/// "TG", then the version of the format.
const HEADER: [u8; 3] = [b'T', b'G', 1];

/// Where the game stands, to come back to.
#[derive(Clone)]
pub struct Save {
    /// Play time, in ticks.
    pub ticks: u32,
    /// Index into `MAPS`, and where on it.
    pub map: usize,
    pub feet: Point,
    pub level: u8,
    pub dir: Dir,
    pub gold: u32,
    pub flags: [bool; FLAG_COUNT],
    pub inventory: [u8; ITEM_COUNT],
    pub cards: Collection,
    /// The hand last played at cards, by index into `CARDS`, and each
    /// card's level (`BEST` in older saves: the best of the kind).
    pub hand: heapless::Vec<(u8, u8), HAND>,
    /// Cards opponents won, to win back: by a hash of who, see [`hash`].
    pub taken: Taken,
    /// Games won against each opponent, by a hash of who.
    pub wins: Wins,
    pub journal: Journal,
    pub party: Party,
    /// Those who left the party, as they were.
    pub bench: Party,
    /// Counts saves in any slot: the highest is the latest. Saves from
    /// before it was kept have 0.
    pub order: u32,
}

/// The slot with the latest save, if any.
pub fn latest(saves: &[Option<Save>; SLOTS]) -> Option<usize> {
    // The first of equals: the last of them backwards.
    (0..SLOTS)
        .rev()
        .filter_map(|i| Some((i, saves[i].as_ref()?.order)))
        .max_by_key(|&(_, order)| order)
        .map(|(i, _)| i)
}

const DIRS: [Dir; 4] = [Dir::Down, Dir::Up, Dir::Left, Dir::Right];

/// FNV-1a.
pub fn hash(bytes: &[u8]) -> u32 {
    bytes.iter().fold(0x811c_9dc5, |h, &b| {
        (h ^ u32::from(b)).wrapping_mul(0x0100_0193)
    })
}

/// Flags that older saves have under another name, and what it is now.
const RENAMED: [(&str, &str); 4] = [
    ("snake-row-1", "snake-row-small"),
    ("snake-row-2", "snake-row-dark"),
    ("snake-row-3", "snake-row-home"),
    ("snake-row-4", "snake-row-strong"),
];

/// The one of `names` that hashes to `h`.
fn find<'a>(names: impl IntoIterator<Item = &'a str>, h: u32) -> Option<usize> {
    names
        .into_iter()
        .position(|name| hash(name.as_bytes()) == h)
}

struct Writer(heapless::Vec<u8, SAVE_SIZE>);

impl Writer {
    fn put(&mut self, bytes: &[u8]) {
        let _ = self.0.extend_from_slice(bytes);
    }
    fn name(&mut self, name: &str) {
        self.put(&hash(name.as_bytes()).to_le_bytes());
    }
    /// How many, then each one's stats and gear.
    fn party(&mut self, party: &Party) {
        self.put(&[party.len() as u8]);
        for s in party {
            self.name(CHARACTER_IDS[usize::from(s.character)]);
            // Where the level was, kept for older saves.
            self.put(&[1]);
            for n in [s.hp, s.max_hp, s.mp, s.max_mp] {
                self.put(&n.to_le_bytes());
            }
            // And EXP.
            self.put(&[0; 8]);
            for n in [s.attack, s.defense, s.speed] {
                self.put(&n.to_le_bytes());
            }
            for piece in s.gear {
                match piece {
                    Some(item) => self.name(ITEM_IDS[usize::from(item)]),
                    None => self.put(&[0; 4]),
                }
            }
        }
    }

    /// Each one's skills: the scrolls in their weapon, the skills learnt,
    /// their affinity.
    fn skills(&mut self, party: &Party) {
        for s in party {
            for slot in s.scrolls {
                match slot {
                    Some(slot) => {
                        self.name(ITEM_IDS[usize::from(slot.scroll)]);
                        self.put(&slot.ap.to_le_bytes());
                        self.put(&[slot.gained]);
                    }
                    None => self.put(&[0; 7]),
                }
            }
            let learnt = || (0..SKILL_COUNT).filter(|&k| s.learnt[k] > 0);
            self.put(&[learnt().count() as u8]);
            for k in learnt() {
                self.name(SKILL_IDS[k]);
                self.put(&[s.learnt[k]]);
            }
            // The elements'; leaf, added later, at the end.
            for &a in &s.affinity[..skills::LEAF] {
                self.put(&[a as u8]);
            }
        }
    }

    /// Each one's affinity for leaf magic.
    fn leaf(&mut self, party: &Party) {
        for s in party {
            self.put(&[s.affinity[skills::LEAF] as u8]);
        }
    }

    /// Each one's bad scroll being purified in their charm, and its AP.
    fn charms(&mut self, party: &Party) {
        for s in party {
            match s.charm {
                Some(charm) => {
                    self.name(ITEM_IDS[usize::from(charm.scroll)]);
                    self.put(&charm.ap.to_le_bytes());
                }
                None => self.put(&[0; 6]),
            }
        }
    }
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (head, rest) = self.0.split_first_chunk::<N>()?;
        self.0 = rest;
        Some(*head)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take().map(u8::from_le_bytes)
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    /// See [`Writer::skills`], into `party` as read.
    fn skills(&mut self, party: &mut Party) -> Option<()> {
        for s in party.iter_mut() {
            for slot in &mut s.scrolls {
                let (scroll, ap, gained) = (self.u32()?, self.u16()?, self.u8()?);
                *slot = find(ITEM_IDS, scroll).map(|scroll| Socketed {
                    scroll: scroll as u16,
                    ap,
                    gained,
                });
            }
            for _ in 0..self.u8()? {
                let (skill, n) = (self.u32()?, self.u8()?);
                if let Some(k) = find(SKILL_IDS, skill) {
                    s.learnt[k] = n;
                }
            }
            let elements = self.take::<{ skills::LEAF }>()?;
            for (a, &b) in s.affinity.iter_mut().zip(&elements) {
                *a = b as i8;
            }
        }
        Some(())
    }

    /// See [`Writer::charms`].
    fn charms(&mut self, party: &mut Party) -> Option<()> {
        for s in party.iter_mut() {
            let (scroll, ap) = (self.u32()?, self.u16()?);
            s.charm = find(ITEM_IDS, scroll).map(|scroll| Socketed {
                scroll: scroll as u16,
                ap,
                gained: 0,
            });
        }
        Some(())
    }

    /// The player's cards, each with its arrows and experience, and those
    /// opponents won; see [`Save::encode`].
    fn cards(&mut self) -> Option<(Collection, Taken)> {
        let mut cards = Collection::default();
        for _ in 0..self.u8()? {
            let card = find(CARD_IDS, self.u32()?);
            for _ in 0..self.u8()? {
                let [arrows, exp] = self.take()?;
                if let Some(c) = card {
                    cards.add(Card {
                        card: c as u8,
                        arrows,
                        exp,
                    });
                }
            }
        }
        let mut taken = Taken::new();
        for _ in 0..self.u8()? {
            let (who, card, [arrows, exp]) = (self.u32()?, self.u32()?, self.take()?);
            if let Some(c) = find(CARD_IDS, card) {
                let card = c as u8;
                let _ = taken.push((who, Card { card, arrows, exp }));
            }
        }
        Some((cards, taken))
    }

    /// The journal; what's no longer in the scripts is left out.
    fn journal(&mut self) -> Option<Journal> {
        let errand = |h| find(ERRANDS.iter().map(|e| e.id), h).map(|n| n as u8);
        let mut journal = Journal {
            goal: errand(self.u32()?),
            ..Journal::default()
        };
        for _ in 0..self.u8()? {
            let (id, done) = (self.u32()?, self.u8()?);
            if let Some(n) = errand(id) {
                let _ = journal.favours.push((n, done > 0));
            }
        }
        Some(journal)
    }

    /// See [`Writer::leaf`].
    fn leaf(&mut self, party: &mut Party) -> Option<()> {
        for s in party.iter_mut() {
            s.affinity[skills::LEAF] = self.u8()? as i8;
        }
        Some(())
    }

    /// See [`Writer::party`]; characters no longer there are left out.
    fn party(&mut self) -> Option<Party> {
        let mut party = Party::new();
        for _ in 0..self.u8()? {
            let character = find(CHARACTER_IDS.iter().copied(), self.u32()?);
            let _level = self.u8()?;
            let [hp, max_hp, mp, max_mp] = [self.u16()?, self.u16()?, self.u16()?, self.u16()?];
            let _exp = self.take::<8>()?;
            let [attack, defense, speed] = [self.u16()?, self.u16()?, self.u16()?];
            let mut gear = [None; items::SLOTS.len()];
            for piece in &mut gear {
                *piece = find(ITEM_IDS, self.u32()?).map(|i| i as u16);
            }
            if let Some(c) = character {
                let _ = party.push(Stats {
                    hp,
                    max_hp,
                    mp,
                    max_mp,
                    attack,
                    defense,
                    speed,
                    gear,
                    ..Stats::new(c as u16)
                });
            }
        }
        Some(party)
    }
}

impl Save {
    /// The bytes to store: header, length, the save, a checksum.
    pub fn encode(&self) -> heapless::Vec<u8, SAVE_SIZE> {
        let mut w = Writer(heapless::Vec::new());
        w.put(&HEADER);
        w.put(&[0, 0]); // the length, once known
        w.put(&self.ticks.to_le_bytes());
        w.name(MAPS[self.map].id);
        w.put(&(self.feet.x as i16).to_le_bytes());
        w.put(&(self.feet.y as i16).to_le_bytes());
        let dir = DIRS.iter().position(|&d| d == self.dir).unwrap_or(0);
        w.put(&[self.level, dir as u8]);
        w.put(&self.gold.to_le_bytes());
        let flags = || (0..FLAG_COUNT).filter(|&f| self.flags[f]);
        w.put(&(flags().count() as u16).to_le_bytes());
        for f in flags() {
            w.name(FLAG_NAMES[f]);
        }
        let items = || (0..ITEM_COUNT).filter(|&i| self.inventory[i] > 0);
        w.put(&[items().count() as u8]);
        for i in items() {
            w.name(ITEM_IDS[i]);
            w.put(&[self.inventory[i]]);
        }
        w.party(&self.party);
        w.put(&self.order.to_le_bytes());
        // How many of each, as before cards had arrows of their own; those
        // and their experience after it all.
        let counts = self.cards.counts();
        let cards = || (0..CARD_COUNT).filter(|&c| counts[c] > 0);
        w.put(&[cards().count() as u8]);
        for c in cards() {
            w.name(CARD_IDS[c]);
            w.put(&[counts[c]]);
        }
        w.put(&[self.hand.len() as u8]);
        for &(c, _) in &self.hand {
            w.name(CARD_IDS[usize::from(c)]);
        }
        w.put(&[self.taken.len() as u8]);
        for &(who, c) in &self.taken {
            w.put(&who.to_le_bytes());
            w.name(CARD_IDS[usize::from(c.card)]);
        }
        w.party(&self.bench);
        // Where the snake's Scales were before they were an item.
        w.put(&0u32.to_le_bytes());
        w.skills(&self.party);
        w.skills(&self.bench);
        w.leaf(&self.party);
        w.leaf(&self.bench);
        w.charms(&self.party);
        w.charms(&self.bench);
        // Each card's own arrows and experience, by kind; those opponents
        // won, with who.
        w.put(&[cards().count() as u8]);
        for c in cards() {
            w.name(CARD_IDS[c]);
            let of = self.cards.of(c);
            w.put(&[of.len() as u8]);
            for &i in &of {
                let card = &self.cards.0[usize::from(i)];
                w.put(&[card.arrows, card.exp]);
            }
        }
        w.put(&[self.taken.len() as u8]);
        for &(who, c) in &self.taken {
            w.put(&who.to_le_bytes());
            w.name(CARD_IDS[usize::from(c.card)]);
            w.put(&[c.arrows, c.exp]);
        }
        // Games won against each opponent.
        w.put(&[self.wins.len() as u8]);
        for &(who, games) in &self.wins {
            w.put(&who.to_le_bytes());
            w.put(&[games]);
        }
        // The levels of the hand's cards.
        w.put(&[self.hand.len() as u8]);
        for &(_, level) in &self.hand {
            w.put(&[level]);
        }
        // The journal: the main goal, or 0; the favours and whether each is
        // done.
        match self.journal.goal {
            Some(n) => w.name(ERRANDS[usize::from(n)].id),
            None => w.put(&[0; 4]),
        }
        w.put(&[self.journal.favours.len() as u8]);
        for &(n, done) in &self.journal.favours {
            w.name(ERRANDS[usize::from(n)].id);
            w.put(&[u8::from(done)]);
        }
        let len = (w.0.len() + 4) as u16;
        w.0[3..5].copy_from_slice(&len.to_le_bytes());
        let sum = hash(&w.0);
        w.put(&sum.to_le_bytes());
        w.0
    }

    /// The save in `bytes`; `None` if there's none, it's damaged or its map
    /// is gone. Anything after it, like the rest of an erased flash sector,
    /// is ignored.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let len = usize::from(u16::from_le_bytes([*bytes.get(3)?, *bytes.get(4)?]));
        let (body, sum) = bytes.get(..len)?.split_last_chunk::<4>()?;
        if body.get(..3)? != HEADER || hash(body) != u32::from_le_bytes(*sum) {
            return None;
        }
        let mut r = Reader(&body[5..]);
        let ticks = r.u32()?;
        let map = find(MAPS.iter().map(|m| m.id), r.u32()?)?;
        let feet = Point::new(i32::from(r.u16()? as i16), i32::from(r.u16()? as i16));
        let level = r.u8()?;
        let dir = *DIRS.get(usize::from(r.u8()?))?;
        let gold = r.u32()?;
        let mut flags = [false; FLAG_COUNT];
        for _ in 0..r.u16()? {
            let name = r.u32()?;
            let new = RENAMED.iter().find(|(old, _)| hash(old.as_bytes()) == name);
            let name = new.map_or(name, |(_, new)| hash(new.as_bytes()));
            if let Some(f) = find(FLAG_NAMES, name) {
                flags[f] = true;
            }
        }
        let mut inventory = [0; ITEM_COUNT];
        for _ in 0..r.u8()? {
            let (item, count) = (r.u32()?, r.u8()?);
            if let Some(i) = find(ITEM_IDS, item) {
                inventory[i] = count.min(items::MAX_COUNT);
            }
        }
        let party = r.party()?;
        // Last, so older saves without them still load.
        let order = r.u32().unwrap_or(0);
        // As they come, until their own arrows and experience are read.
        let mut cards = Collection::default();
        for _ in 0..r.u8().unwrap_or(0) {
            let (card, count) = (r.u32()?, r.u8()?);
            if let Some(c) = find(CARD_IDS, card) {
                for _ in 0..count {
                    cards.add(Card::plain(c));
                }
            }
        }
        let mut hand = heapless::Vec::new();
        for _ in 0..r.u8().unwrap_or(0) {
            if let Some(c) = find(CARD_IDS, r.u32()?) {
                let _ = hand.push((c as u8, BEST));
            }
        }
        let mut taken = Taken::new();
        for _ in 0..r.u8().unwrap_or(0) {
            let (who, card) = (r.u32()?, r.u32()?);
            if let Some(c) = find(CARD_IDS, card) {
                let _ = taken.push((who, Card::plain(c)));
            }
        }
        let mut bench = r.party().unwrap_or_default();
        // Scales from before they were an item go in the bag.
        let scales = r.u32().unwrap_or(0).min(u32::from(items::MAX_COUNT)) as u8;
        items::add(&mut inventory[SCALE], scales);
        let mut party = party;
        // Skills last, after the bench, for older saves.
        let _ = r.skills(&mut party).and_then(|()| r.skills(&mut bench));
        // Leaf affinity after that, for older saves still.
        let _ = r.leaf(&mut party).and_then(|()| r.leaf(&mut bench));
        // Charms after that.
        let _ = r.charms(&mut party).and_then(|()| r.charms(&mut bench));
        // Cards' own arrows and experience after that, in older saves as
        // they come.
        if let Some((own, won)) = r.cards() {
            (cards, taken) = (own, won);
        }
        // Games won against each opponent after that; none in older saves.
        let mut wins = Wins::new();
        if let Some(n) = r.u8() {
            for _ in 0..n {
                let (Some(who), Some(games)) = (r.u32(), r.u8()) else {
                    break;
                };
                let _ = wins.push((who, games));
            }
        }
        // The levels of the hand's cards after that.
        if let Some(n) = r.u8()
            && usize::from(n) == hand.len()
        {
            for (_, level) in hand.iter_mut() {
                *level = r.u8()?;
            }
        }
        // The journal after that: empty in older saves.
        let journal = r.journal().unwrap_or_default();
        (!party.is_empty()).then_some(Self {
            journal,
            ticks,
            map,
            feet,
            level,
            dir,
            gold,
            flags,
            inventory,
            cards,
            hand,
            taken,
            wins,
            party,
            bench,
            order,
        })
    }
}

/// What the slot screen is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    /// New Game, or a save to go on from: when the game is lost.
    Load,
    /// A save to go on from, from the start screen: B goes back to it.
    Pick,
    Save,
}

/// What the slot screen wants done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotAction {
    None,
    Play(Sfx),
    NewGame,
    Load(usize),
    Save(usize),
    Delete(usize),
    Close,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Delete(usize),
    Overwrite(usize),
}

/// The save slots: up and down choose, A loads or saves, Y deletes, after
/// asking. Each shows the party, the play time, the place and the gold;
/// the party of the slot with the cursor jumps for joy, and a slot just
/// saved in says so.
pub struct Slots {
    mode: Mode,
    /// Row with the cursor: New Game first when loading, then the slots.
    cursor: usize,
    /// A question about a slot, and whether Yes has the cursor.
    asking: Option<(Ask, bool)>,
    /// Ticks since it opened, for the jumping.
    ticks: u32,
    /// The slot last saved in, and when.
    saved: Option<(usize, u32)>,
}

/// A slot's height: the party, then the place.
const ROW: i32 = 30;
/// New Game's height.
const NEW_GAME: i32 = 14;
/// How long "Saved!" shows.
const SAVED: u32 = 2 * TICKS_PER_SECOND;
/// How long a jump takes, in ticks, and how high it goes.
const JUMP: u32 = 24;
const HOP: u32 = 3;

impl Slots {
    /// To load a save or start a new game, the cursor on the latest save.
    pub fn load(saves: &[Option<Save>; SLOTS]) -> Self {
        Self::new(Mode::Load, saves)
    }

    /// To load a save from the start screen: no New Game, and B closes
    /// it. The cursor on the latest save.
    pub fn pick(saves: &[Option<Save>; SLOTS]) -> Self {
        Self::new(Mode::Pick, saves)
    }

    /// To save, the cursor on `slot`, the one loaded or saved in last, or
    /// else the latest save.
    pub fn save(saves: &[Option<Save>; SLOTS], slot: Option<usize>) -> Self {
        let mut slots = Self::new(Mode::Save, saves);
        if let Some(slot) = slot.filter(|&s| saves[s].is_some()) {
            slots.cursor = slots.first() + slot;
        }
        slots
    }

    fn new(mode: Mode, saves: &[Option<Save>; SLOTS]) -> Self {
        let mut slots = Self {
            mode,
            cursor: 0,
            asking: None,
            ticks: 0,
            saved: None,
        };
        slots.cursor = latest(saves).map_or(0, |slot| slots.first() + slot);
        slots
    }

    /// Rows before the slots.
    fn first(&self) -> usize {
        usize::from(self.mode == Mode::Load)
    }

    /// The slot with the cursor, if it's on one.
    fn slot(&self) -> Option<usize> {
        self.cursor.checked_sub(self.first())
    }

    /// Whether it's asking about a slot.
    pub fn asking(&self) -> bool {
        self.asking.is_some()
    }

    pub fn update(&mut self, pressed: Buttons, saves: &[Option<Save>; SLOTS]) -> SlotAction {
        self.ticks = self.ticks.wrapping_add(1);
        if let Some((ask, yes)) = &mut self.asking {
            let ask = *ask;
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => SlotAction::Play(Sfx::Cursor),
                ui::Answer::No => {
                    self.asking = None;
                    SlotAction::Play(Sfx::Close)
                }
                ui::Answer::Yes => {
                    self.asking = None;
                    match ask {
                        Ask::Delete(slot) => SlotAction::Delete(slot),
                        Ask::Overwrite(slot) => self.saved_in(slot),
                    }
                }
                ui::Answer::Waiting => SlotAction::None,
            };
        }
        if pressed.up || pressed.down {
            let rows = self.first() + SLOTS;
            self.cursor = ui::step(self.cursor, pressed, rows);
            return SlotAction::Play(Sfx::Cursor);
        }
        let filled = self.slot().filter(|&slot| saves[slot].is_some());
        if pressed.y
            && let Some(slot) = filled
        {
            self.asking = Some((Ask::Delete(slot), false));
            return SlotAction::Play(Sfx::Open);
        }
        if pressed.a {
            return match (self.mode, self.slot(), filled) {
                (Mode::Load, None, _) => SlotAction::NewGame,
                (Mode::Load | Mode::Pick, _, Some(slot)) => SlotAction::Load(slot),
                (Mode::Save, _, Some(slot)) => {
                    self.asking = Some((Ask::Overwrite(slot), false));
                    SlotAction::Play(Sfx::Open)
                }
                (Mode::Save, Some(slot), None) => self.saved_in(slot),
                _ => SlotAction::Play(Sfx::Denied),
            };
        }
        if pressed.b && matches!(self.mode, Mode::Save | Mode::Pick) {
            return SlotAction::Close;
        }
        SlotAction::None
    }

    /// Saves in `slot`, remembering it to say so.
    fn saved_in(&mut self, slot: usize) -> SlotAction {
        self.saved = Some((slot, self.ticks));
        SlotAction::Save(slot)
    }

    /// The whole screen: the slots in a window, under "Save where?" when
    /// saving; dimmed under a question.
    pub fn draw_screen<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        saves: &[Option<Save>; SLOTS],
    ) -> Result<(), D::Error> {
        let body = if self.asking() {
            let mut dim = Dim {
                inner: &mut *d,
                light: ui::POPUP_LIGHT,
            };
            self.draw_window(&mut dim, saves)?
        } else {
            self.draw_window(d, saves)?
        };
        self.draw_question(d, &body)
    }

    /// The window with the slots; where they are.
    fn draw_window<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        saves: &[Option<Save>; SLOTS],
    ) -> Result<Rectangle, D::Error> {
        let size = d.bounding_box().size;
        d.clear(Rgb565::BLACK)?;
        let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
        ui::window(d, &area)?;
        let mut top = area.top_left.y + 4;
        if self.mode == Mode::Save {
            ui::text(d, "Save where?", area.top_left + Point::new(6, 5), WHITE)?;
            crate::menu::divider(d, &area, top + 13)?;
            top += 16;
        }
        let body = Rectangle::with_corners(
            Point::new(area.top_left.x + 6, top),
            area.bottom_right().unwrap_or_default() - Point::new(6, 4),
        );
        self.draw_rows(d, &body, saves)?;
        Ok(body)
    }

    /// The rows, in `body`.
    pub fn draw_rows<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        body: &Rectangle,
        saves: &[Option<Save>; SLOTS],
    ) -> Result<(), D::Error> {
        let left = body.top_left.x + 4;
        let right = body.top_left.x + body.size.width as i32;
        let mut y = body.top_left.y;
        if self.mode == Mode::Load {
            ui::text(d, "New Game", Point::new(left, y + 2), WHITE)?;
            if self.cursor == 0 {
                ui::cursor(d, Point::new(left - 3, y + 6), false)?;
            }
            y += NEW_GAME;
        }
        for (slot, save) in saves.iter().enumerate() {
            let chosen = self.slot() == Some(slot);
            match save {
                Some(save) => {
                    for (k, stats) in save.party.iter().enumerate() {
                        let character = &CHARACTERS[usize::from(stats.character)];
                        let at = Point::new(left + k as i32 * 18, y + HOP as i32);
                        if chosen {
                            // Each a little after the one before.
                            let t = (self.ticks + k as u32 * JUMP / 3) % JUMP;
                            let up = 4 * HOP * t * (JUMP - t) / (JUMP * JUMP);
                            let at = at - Point::new(0, up as i32);
                            character.poses.cheer.draw_tile(d, (0, 0), at)?;
                        } else {
                            character.sprite.draw_tile(d, (0, 0), at)?;
                        }
                    }
                    let mut time = heapless::String::<8>::new();
                    let minutes = save.ticks / TICKS_PER_SECOND / 60;
                    let _ = write!(time, "{}:{:02}", minutes / 60, minutes % 60);
                    ui::text_right(d, &time, Point::new(right, y + 6), WHITE)?;
                    // Under it the gold, with a coin; the place in the room
                    // left, scrolling if it doesn't fit, or "Saved!" for a
                    // moment.
                    let line = y + 19;
                    let mut gold = heapless::String::<10>::new();
                    let _ = write!(gold, "{}", save.gold);
                    ui::text_right(d, &gold, Point::new(right, line), WHITE)?;
                    let coin = right - (gold.len() as u32 * CHAR.width + 2) as i32;
                    let coin = coin - GOLD.size().width as i32;
                    GOLD.draw_all(d, Point::new(coin, line + 2))?;
                    let room = (coin - 4 - left).max(0) as u32;
                    match self.saved {
                        Some((at, when)) if at == slot && self.ticks - when < SAVED => {
                            ui::text(d, "Saved!", Point::new(left, line), WHITE)?;
                        }
                        _ => {
                            let place = MAPS[save.map].name;
                            ui::marquee(d, place, Point::new(left, line), room, self.ticks, GREY)?;
                        }
                    }
                }
                None => ui::text(d, "Empty", Point::new(left, y + 10), GREY)?,
            }
            if chosen {
                ui::cursor(d, Point::new(left - 3, y + 14), false)?;
            }
            y += ROW;
        }
        Ok(())
    }

    /// The question, if asking, over the rows in `body`.
    pub fn draw_question<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        body: &Rectangle,
    ) -> Result<(), D::Error> {
        if let Some((ask, yes)) = self.asking {
            let question = match ask {
                Ask::Delete(_) => "Delete it?",
                Ask::Overwrite(_) => "Save over it?",
            };
            ui::question(d, question, body.center(), yes)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save() -> Save {
        let mut party = Party::new();
        let _ = party.push(Stats::new(0));
        let mut learnt = [0; SKILL_COUNT];
        learnt[SKILL_COUNT - 1] = 3;
        let _ = party.push(Stats {
            hp: 33,
            gear: [None; items::SLOTS.len()],
            scrolls: [
                None,
                Some(Socketed {
                    scroll: 1,
                    ap: 77,
                    gained: 2,
                }),
            ],
            charm: Some(Socketed {
                scroll: 2,
                ap: 40,
                gained: 0,
            }),
            learnt,
            affinity: [-20, 0, 30, 0, 15],
            ..Stats::new(1)
        });
        let mut inventory = [0; ITEM_COUNT];
        inventory[1] = 4;
        let mut flags = [false; FLAG_COUNT];
        flags[FLAG_COUNT - 1] = true;
        Save {
            ticks: 12345,
            map: 2,
            feet: Point::new(100, -3),
            level: 1,
            dir: Dir::Left,
            gold: 99,
            flags,
            inventory,
            cards: Collection(
                (0..CARD_COUNT)
                    .flat_map(|c| (0..c % 3).map(move |k| (c, k)))
                    .map(|(c, k)| Card {
                        exp: (5 * k) as u8,
                        arrows: Card::plain(c).arrows ^ k as u8,
                        ..Card::plain(c)
                    })
                    .collect(),
                false,
            ),
            hand: heapless::Vec::from_slice(&[(1, 0), (2, 1), (1, 2), (4, 0), (5, 0)]).unwrap(),
            taken: Taken::from_slice(&[
                (
                    hash(b"mira"),
                    Card {
                        exp: 9,
                        ..Card::plain(3)
                    },
                ),
                (hash(b"guard"), Card::plain(0)),
            ])
            .unwrap(),
            wins: Wins::from_slice(&[(hash(b"mira"), 7), (hash(b"guard"), 1)]).unwrap(),
            journal: Journal {
                favours: heapless::Vec::from_slice(&[(2, true), (0, false)]).unwrap(),
                goal: Some(1),
            },
            party,
            bench: Party::from_slice(&[Stats {
                attack: 5,
                ..Stats::new(1)
            }])
            .unwrap(),
            order: 7,
        }
    }

    #[test]
    fn a_save_comes_back_as_it_was() {
        let save = save();
        let mut bytes = save.encode();
        // As erased flash after it.
        let _ = bytes.extend_from_slice(&[0xff; 100]);
        let back = Save::decode(&bytes).expect("didn't load");
        assert_eq!(back.encode(), save.encode());
        assert_eq!(
            (back.map, back.feet, back.dir),
            (2, Point::new(100, -3), Dir::Left)
        );
        assert_eq!(back.party[1].hp, 33);
        let rin = (
            back.party[1].scrolls,
            back.party[1].charm,
            back.party[1].learnt,
            back.party[1].affinity,
        );
        let was = &save.party[1];
        assert_eq!(rin, (was.scrolls, was.charm, was.learnt, was.affinity));
        assert_eq!(back.party[1].gear, [None; items::SLOTS.len()]);
        assert_eq!(back.party[0].gear, save.party[0].gear);
        assert_eq!(back.order, 7);
        assert_eq!(back.journal, save.journal);
        // In an order of their own: best first in each kind.
        let own = |cards: &Collection| {
            let mut own: std::vec::Vec<Card> = cards.0.to_vec();
            own.sort_unstable_by_key(|c| (c.card, c.arrows, c.exp));
            own
        };
        assert_eq!(own(&back.cards), own(&save.cards));
        assert_eq!((back.hand, back.taken), (save.hand, save.taken));
        assert_eq!(back.bench[0].attack, 5);
    }

    /// A charm's bad scroll and AP.
    const CHARM: usize = 6;

    /// `save` from before its last `cut` bytes were kept, loaded.
    fn older(save: &Save, cut: usize) -> Save {
        let mut old = save.encode();
        old.truncate(old.len() - 4 - cut);
        let len = (old.len() + 4) as u16;
        old[3..5].copy_from_slice(&len.to_le_bytes());
        let sum = hash(&old);
        let _ = old.extend_from_slice(&sum.to_le_bytes());
        Save::decode(&old).expect("didn't load")
    }

    /// The bytes the cards' own arrows and experience take, and what comes
    /// after them.
    fn tail(save: &Save) -> usize {
        let kinds = save.cards.counts().iter().filter(|&&n| n > 0).count();
        1 + 5 * kinds + 2 * save.cards.total() + 1 + 10 * save.taken.len() + wins(save)
    }

    /// How long the games won against opponents are, and the hand's levels
    /// and the journal after them.
    fn wins(save: &Save) -> usize {
        1 + 5 * save.wins.len() + 1 + save.hand.len() + journal(save)
    }

    /// How long the journal is, last.
    fn journal(save: &Save) -> usize {
        4 + 1 + 5 * save.journal.favours.len()
    }

    /// Saves from before the journal load with nothing in it.
    #[test]
    fn older_saves_have_no_journal() {
        let save = save();
        let back = older(&save, journal(&save));
        assert_eq!(back.journal, Journal::default());
        assert_eq!(back.wins, save.wins);
    }

    /// A flag saved under its older name is the one it's now.
    #[test]
    fn renamed_flags_are_kept() {
        for (old, new) in RENAMED {
            let flag = FLAG_NAMES.iter().position(|&n| n == new);
            let flag = flag.unwrap_or_else(|| panic!("no flag {new}"));
            let mut save = save();
            save.flags = [false; FLAG_COUNT];
            save.flags[flag] = true;
            let mut bytes = save.encode();
            bytes.truncate(bytes.len() - 4);
            let name = hash(new.as_bytes()).to_le_bytes();
            let at = bytes.windows(4).position(|w| w == name).unwrap();
            bytes[at..at + 4].copy_from_slice(&hash(old.as_bytes()).to_le_bytes());
            let sum = hash(&bytes);
            let _ = bytes.extend_from_slice(&sum.to_le_bytes());
            let back = Save::decode(&bytes).expect("didn't load");
            assert_eq!(back.flags, save.flags, "{old}");
        }
    }

    /// Saves from before the games won against opponents were kept load
    /// with none won.
    #[test]
    fn older_saves_have_no_wins() {
        let save = save();
        let back = older(&save, wins(&save));
        assert!(back.wins.is_empty());
        assert!(back.hand.iter().all(|&(_, level)| level == BEST));
        assert_eq!(back.taken.len(), 2);
    }

    /// Saves from before cards had arrows of their own load them as they
    /// come, those opponents won too.
    #[test]
    fn older_cards_come_plain() {
        let save = save();
        let back = older(&save, tail(&save));
        assert_eq!(back.cards.counts(), save.cards.counts());
        let plain = |c: &Card| *c == Card::plain(usize::from(c.card));
        assert!(back.cards.0.iter().all(plain));
        assert!(back.taken.iter().all(|(_, c)| plain(c)) && back.taken.len() == 2);
    }

    /// Saves from before leaf affinity (and charms) load, with what the
    /// characters start with.
    #[test]
    fn older_saves_have_no_leaf() {
        let save = save();
        let leaf = (save.party.len() + save.bench.len()) * (1 + CHARM) + tail(&save);
        let back = older(&save, leaf);
        let (was, rin) = (save.party[1].affinity, back.party[1].affinity);
        assert_eq!(rin[..skills::LEAF], was[..skills::LEAF]);
        assert_eq!(rin[skills::LEAF], Stats::new(1).affinity[skills::LEAF]);
        assert_eq!(back.party[1].charm, None);
    }

    /// Scales saved before they were an item come back in the bag.
    #[test]
    fn scales_from_older_saves_go_in_the_bag() {
        let save = save();
        let mut bytes = save.encode();
        let len = usize::from(u16::from_le_bytes([bytes[3], bytes[4]]));
        let skills: usize = (save.party.iter().chain(&save.bench))
            .map(|s| 2 * 7 + 1 + 5 * s.learnt.iter().filter(|&&n| n > 0).count() + 4)
            .sum();
        let leaf = (save.party.len() + save.bench.len()) * (1 + CHARM) + tail(&save);
        let at = len - 4 - leaf - skills - 4;
        bytes[at..at + 4].copy_from_slice(&21u32.to_le_bytes());
        let sum = hash(&bytes[..len - 4]);
        bytes[len - 4..len].copy_from_slice(&sum.to_le_bytes());
        let back = Save::decode(&bytes).expect("didn't load");
        assert_eq!(back.inventory[SCALE], 21);
    }

    /// Saves from before cards (and the bench) still load, without any.
    #[test]
    fn older_saves_have_no_cards() {
        let save = Save {
            bench: Party::new(),
            ..save()
        };
        // Cut off after the order: the cards, the hand, the cards taken and
        // the bench go, each a count and entries (none on the bench), and
        // the Scales.
        let cards = save.cards.counts().iter().filter(|&&n| n > 0).count();
        let skills: usize = (save.party.iter())
            .map(|s| 2 * 7 + 1 + 5 * s.learnt.iter().filter(|&&n| n > 0).count() + 4)
            .sum();
        let after = 1 + 5 * cards + 1 + 4 * save.hand.len() + 1 + 8 * save.taken.len() + 1 + 4;
        let after = after + skills + save.party.len() * (1 + CHARM) + tail(&save);
        let back = older(&save, after);
        assert_eq!(back.cards.total(), 0);
        assert!(back.hand.is_empty() && back.taken.is_empty() && back.bench.is_empty());
        assert_eq!((back.order, back.inventory[SCALE]), (7, 0));
    }

    /// On the latest save, or saving, on the one played from.
    #[test]
    fn the_cursor_starts_on_the_latest_save() {
        let at = |order| Some(Save { order, ..save() });
        let mut saves = [None, None, None];
        assert_eq!(Slots::load(&saves).cursor, 0, "on New Game");
        assert_eq!(Slots::save(&saves, None).cursor, 0);
        saves = [at(1), None, at(2)];
        assert_eq!(Slots::load(&saves).slot(), Some(2));
        assert_eq!(Slots::save(&saves, None).slot(), Some(2));
        assert_eq!(
            Slots::save(&saves, Some(0)).slot(),
            Some(0),
            "the one loaded"
        );
        assert_eq!(
            Slots::save(&saves, Some(1)).slot(),
            Some(2),
            "deleted since"
        );
        // Older saves don't count: the first of them.
        saves = [None, at(0), at(0)];
        assert_eq!(Slots::save(&saves, None).slot(), Some(1));
    }

    /// Saving, in an empty slot or over one, says so for a moment.
    #[test]
    fn a_slot_just_saved_in_says_so() {
        let a = Buttons {
            a: true,
            ..Buttons::default()
        };
        let mut slots = Slots::save(&[None, None, None], None);
        assert_eq!(slots.update(a, &[None, None, None]), SlotAction::Save(0));
        assert_eq!(slots.saved, Some((0, 1)));
        let saves = [Some(save()), None, None];
        assert_eq!(slots.update(a, &saves), SlotAction::Play(Sfx::Open));
        let up = Buttons {
            up: true,
            ..Buttons::default()
        };
        slots.update(up, &saves); // Yes
        slots.saved = None;
        assert_eq!(slots.update(a, &saves), SlotAction::Save(0));
        assert!(slots.saved.is_some());
    }

    #[test]
    fn damaged_or_missing_saves_are_empty() {
        let mut bytes = save().encode();
        assert!(Save::decode(&[]).is_none());
        assert!(Save::decode(&[0xff; SAVE_SIZE]).is_none());
        bytes[10] ^= 1;
        assert!(Save::decode(&bytes).is_none());
    }

    #[test]
    fn everything_fits() {
        let mut save = save();
        save.flags = [true; FLAG_COUNT];
        save.inventory = [99; ITEM_COUNT];
        // As many cards as there's room for, each of its own.
        save.cards = Collection(
            (0..crate::cards::MAX_CARDS)
                .map(|i| Card {
                    exp: i as u8,
                    ..Card::plain(i % CARD_COUNT)
                })
                .collect(),
            false,
        );
        save.hand = heapless::Vec::from_slice(&[(0, 0); HAND]).unwrap();
        let won = (0, Card::plain(0));
        save.taken = core::iter::repeat_n(won, crate::duel::TAKEN).collect();
        save.wins = core::iter::repeat_n((0, 99), crate::duel::WINS).collect();
        while save.party.push(Stats::new(0)).is_ok() {}
        save.bench = save.party.clone();
        // Room for many more flags than there are now.
        assert!(save.encode().len() + 4 * 150 < SAVE_SIZE);
    }
}
