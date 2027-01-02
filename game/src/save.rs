//! Saving: what a save holds, its bytes, and the screen to pick a slot.
//!
//! A save has a bit for each flag and a byte for each item, at the number
//! `saved.lisp` gives it for good, and names the rest, characters and the
//! map, by hashes of their names: so it still loads after `items.lisp`, the
//! scripts or the maps change; whatever is gone is left out. The platform
//! stores the bytes: flash on the device, the browser's storage, files for
//! the simulator.

use core::fmt::Write as _;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons, TICKS_PER_SECOND,
    actor::Dir,
    assets::{
        CARD_COUNT, CARD_IDS, CHARACTER_IDS, CHARACTERS, ERRANDS, FLAG_COUNT, FLAG_NUMBERS,
        FLAG_NUMBERS_END, GOLD, HELD_COUNT, HELD_START, ITEM_COUNT, ITEM_IDS, ITEM_NUMBERS,
        ITEM_NUMBERS_END, ITEMS, MAPS, OWN, OWN_NUMBERS, OWN_NUMBERS_END, SCRIPT_WARP_NAMES,
        SKILL_COUNT, SKILL_IDS, SPOT_NAMES, Sfx, WATERS,
    },
    battle::Found,
    cards::{Card, Collection, HAND},
    duel::{Taken, Wins},
    fishing::log::{Catches, Log},
    items::{self, Gain, Others, Party, Stats},
    journal::Journal,
    scaled::Dim,
    skills::{self, Laid, MOST_LAID, MOST_OWN, Socketed},
    stealing::Robbed,
    ui::{self, CHAR, GREY, WHITE},
    unseen::Unseen,
};

pub use defs::hash;
use defs::{ACROSS, Board, MOST_ROWS, Rune};

/// How many places a board has at most.
const BOARD: usize = MOST_ROWS * ACROSS;

mod old;
#[cfg(test)]
mod text;

/// Save slots.
pub const SLOTS: usize = 3;
/// Most bytes a save takes: two flash sectors.
pub const SAVE_SIZE: usize = 8192;

/// A hand's card at no level in particular: the best of its kind, see
/// [`Save::hand`].
pub const BEST: u8 = u8::MAX;
/// What a save starts with, then the version of the format: 3 has flags
/// and items by number; for those before see [`old`].
const MAGIC: [u8; 2] = *b"TG";
const VERSION: u8 = 3;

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
    /// Those who left the party, as they were, and last those who are along, but
    /// wait: so many.
    pub bench: Others,
    pub waiting: u8,
    /// Counts saves in any slot: the highest is the latest. Saves from
    /// before it was kept have 0.
    pub order: u32,
    /// What hasn't been looked at in the bag and the Cards.
    pub unseen: Unseen,
    /// How good who they play liar's dice with is, see [`crate::Game`].
    pub dice_level: u8,
    /// How many nights the party's slept.
    pub nights: u16,
    /// What the player's found out about timing blows.
    pub found: Found,
    /// Who's been stolen from.
    pub robbed: Robbed,
    /// What's been caught in each water.
    pub log: Log,
    pub spots: Spots,
    /// What names hold: saved of these are objects' own.
    pub held: Held,
    /// What they steer, if it waits for them.
    pub moored: Option<Moored>,
}

/// What the party steers, a ship, waiting on a map they've left, inside it maybe.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Moored {
    /// Index into `MAPS`, and into its NPCs.
    pub map: usize,
    pub npc: usize,
    /// Its top left corner.
    pub at: Point,
    pub dir: Dir,
}

/// The kinds of card a save lists, in its order; none for one that's gone
/// since.
type Listed = heapless::Vec<Option<u8>, 255>;

/// The slot with the latest save, if any.
pub fn latest(saves: &[Option<Save>; SLOTS]) -> Option<usize> {
    // The first of equals: the last of them backwards.
    (0..SLOTS)
        .rev()
        .filter_map(|i| Some((i, saves[i].as_ref()?.order)))
        .max_by_key(|&(_, order)| order)
        .map(|(i, _)| i)
}

/// The place each `spot:` name holds, in `SCRIPT_WARPS`, if any.
pub type Spots = [Option<u16>; SPOT_NAMES.len()];

/// Which flags were set in a save, by their numbers, those gone since too.
type Had = [bool; FLAG_NUMBERS_END];

/// Those there are now, set as they were.
fn flags_now(had: &Had) -> [bool; FLAG_COUNT] {
    FLAG_NUMBERS.map(|n| n.is_some_and(|n| had[usize::from(n)]))
}

/// What each name holds, see [`defs::Num::Held`].
pub type Held = [u32; HELD_COUNT];

/// Maps gone from the game, and the one a save made there goes on in.
const GONE: &[(&str, &str)] = &[
    ("at-sea", "shio-ship"),
    ("cabin-sea", "shio-cabin"),
    ("shio-carpenter", "shiohama"),
    ("shio-cats", "shiohama"),
    ("shio-diver", "shiohama"),
    ("shio-fuku", "shiohama"),
    ("shio-kenji", "shiohama"),
    ("shio-nori", "shiohama"),
    ("shio-priest", "shiohama"),
    ("shio-sleepers", "shiohama"),
    ("shio-stars", "shiohama"),
];
/// Where nobody can stand on any map: loaded, they're where one comes in,
/// see [`crate::Game::start`].
const NOWHERE: Point = Point::new(-64, -64);

const DIRS: [Dir; 4] = [Dir::Down, Dir::Up, Dir::Left, Dir::Right];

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
    /// How many bytes, then a bit for each number up to `end`, on for
    /// `numbers`.
    fn bits<const END: usize>(&mut self, numbers: impl Iterator<Item = u16>) {
        let mut on = [false; END];
        for n in numbers {
            on[usize::from(n)] = true;
        }
        self.put(&(END.div_ceil(8) as u16).to_le_bytes());
        self.marks(on.into_iter());
    }
    /// A bit for each, eight to a byte, the first lowest.
    fn marks(&mut self, marks: impl Iterator<Item = bool>) {
        let (mut bits, mut n) = (0, 0);
        for mark in marks {
            bits |= u8::from(mark) << n;
            n += 1;
            if n == 8 {
                self.put(&[bits]);
                (bits, n) = (0, 0);
            }
        }
        if n > 0 {
            self.put(&[bits]);
        }
    }
    /// A number, mostly a small one: seven bits to a byte, the lowest first,
    /// the eighth set but for the last.
    fn small(&mut self, mut n: u32) {
        while n > 0x7f {
            self.put(&[n as u8 | 0x80]);
            n >>= 7;
        }
        self.put(&[n as u8]);
    }
    /// A scroll in a slot, its AP and what it's gained; or none.
    fn socketed(&mut self, slot: Option<Socketed>) {
        match slot {
            Some(slot) => {
                self.name(ITEM_IDS[usize::from(slot.scroll)]);
                self.put(&slot.ap.to_le_bytes());
                self.put(&[slot.gained]);
            }
            None => self.put(&[0; 7]),
        }
    }
    /// Runes laid on a board: a bit for each place, on where there's one, then
    /// those, then those at home; only the bits for none.
    fn laid(&mut self, laid: Option<&Laid>) {
        let runes = || {
            laid.into_iter()
                .flat_map(|laid| laid.runes.iter().flatten())
        };
        self.marks((0..BOARD).map(|n| runes().nth(n).is_some_and(|rune| rune.is_some())));
        for rune in runes().flatten() {
            self.put(&[rune.0]);
        }
        if let Some(laid) = laid {
            self.put(&[laid.home]);
        }
    }
    /// How many, then each one: stats, gear, the scrolls in their weapon,
    /// a bad one being purified in their charm, the skills learnt and
    /// their affinities.
    fn party(&mut self, party: &[Stats]) {
        self.put(&[party.len() as u8]);
        for s in party {
            self.name(CHARACTER_IDS[usize::from(s.character)]);
            for n in [s.hp, s.max_hp, s.mp, s.max_mp, s.attack, s.defense, s.speed] {
                self.put(&n.to_le_bytes());
            }
            for piece in s.gear {
                match piece {
                    Some(item) => self.name(ITEM_IDS[usize::from(item)]),
                    None => self.put(&[0; 4]),
                }
            }
            for slot in s.scrolls {
                self.socketed(slot);
            }
            self.socketed(s.charm);
            let learnt = || (0..SKILL_COUNT).filter(|&k| s.learnt[k] > 0);
            self.put(&[learnt().count() as u8]);
            for k in learnt() {
                self.name(SKILL_IDS[k]);
                self.put(&[s.learnt[k]]);
            }
            self.put(&s.affinity.map(|a| a as u8));
        }
    }
    /// What objects keep of `all` names hold: how many, then each at its
    /// number, an item by its own.
    fn kept(&mut self, all: &Held) {
        let mut kept = [0; OWN_NUMBERS_END];
        for (own, number) in OWN.iter().zip(OWN_NUMBERS) {
            let held = all[usize::from(own.held)];
            let held = match (own.item, (held as usize).checked_sub(1)) {
                (true, Some(item)) => ITEM_NUMBERS[item].map_or(0, |n| u32::from(n) + 1),
                _ => held,
            };
            if let Some(number) = number {
                kept[usize::from(number)] = held;
            }
        }
        self.put(&(OWN_NUMBERS_END as u16).to_le_bytes());
        for held in kept {
            self.small(held);
        }
    }
    /// The bytes, their length and checksum in place.
    fn seal(mut self) -> heapless::Vec<u8, SAVE_SIZE> {
        let len = (self.0.len() + 4) as u16;
        self.0[3..5].copy_from_slice(&len.to_le_bytes());
        let sum = hash(&self.0);
        self.put(&sum.to_le_bytes());
        self.0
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
    /// See [`Writer::small`].
    fn small(&mut self) -> Option<u32> {
        let mut n = 0;
        for byte in 0..5 {
            let bits = self.u8()?;
            n |= u32::from(bits & 0x7f) << (7 * byte);
            if bits < 0x80 {
                return Some(n);
            }
        }
        None
    }
    /// See [`Writer::kept`]: into `all`; those a save doesn't have hold what
    /// they do at first.
    fn kept(&mut self, all: &mut Held) -> Option<()> {
        let mut kept = [None; OWN_NUMBERS_END];
        for n in 0..usize::from(self.u16()?) {
            let held = self.small()?;
            if let Some(kept) = kept.get_mut(n) {
                *kept = Some(held);
            }
        }
        for (own, number) in OWN.iter().zip(OWN_NUMBERS) {
            let Some(now) = number.and_then(|n| kept[usize::from(n)]) else {
                continue;
            };
            let item = |&n: &Option<u16>| n.is_some_and(|n| u32::from(n) + 1 == now);
            all[usize::from(own.held)] = match own.item {
                true => ITEM_NUMBERS
                    .iter()
                    .position(item)
                    .map_or(0, |i| i as u32 + 1),
                false => now,
            };
        }
        Some(())
    }

    /// See [`Writer::socketed`].
    fn socketed(&mut self) -> Option<Option<Socketed>> {
        let (scroll, ap, gained) = (self.u32()?, self.u16()?, self.u8()?);
        Some(old::item(scroll).map(|scroll| Socketed {
            scroll: scroll as u16,
            ap,
            gained,
        }))
    }

    /// See [`Writer::laid`].
    fn laid(&mut self) -> Option<Option<Laid>> {
        let there = self.u8()?;
        if there == 0 {
            return Some(None);
        }
        let mut runes = Board::default();
        for (n, rune) in runes.iter_mut().flatten().enumerate() {
            if there >> n & 1 > 0 {
                *rune = Some(Rune(self.u8()? % Rune::COUNT as u8));
            }
        }
        Some(Some(Laid::at_home(runes, self.u8()?)))
    }

    /// Skills learnt: how many, then each and how far.
    fn learnt(&mut self) -> Option<[u8; SKILL_COUNT]> {
        let mut learnt = [0; SKILL_COUNT];
        for _ in 0..self.u8()? {
            let (skill, n) = (self.u32()?, self.u8()?);
            if let Some(k) = find(SKILL_IDS, skill) {
                learnt[k] = n;
            }
        }
        Some(learnt)
    }

    /// What someone has on, an item per slot.
    fn gear(&mut self) -> Option<[Option<u16>; items::SLOTS.len()]> {
        let mut gear = [None; items::SLOTS.len()];
        for piece in &mut gear {
            *piece = old::item(self.u32()?).map(|i| i as u16);
        }
        Some(gear)
    }

    /// See [`Writer::party`]; characters no longer there are left out.
    fn party<const N: usize>(&mut self) -> Option<heapless::Vec<Stats, N>> {
        let mut party = heapless::Vec::new();
        for _ in 0..self.u8()? {
            let character = find(CHARACTER_IDS.iter().copied(), self.u32()?);
            // Someone gone is read as anyone, then dropped.
            let mut stats = Stats {
                hp: self.u16()?,
                max_hp: self.u16()?,
                mp: self.u16()?,
                max_mp: self.u16()?,
                attack: self.u16()?,
                defense: self.u16()?,
                speed: self.u16()?,
                gear: self.gear()?,
                scrolls: [self.socketed()?, self.socketed()?],
                charm: self.socketed()?,
                learnt: self.learnt()?,
                affinity: self.take()?.map(|a: u8| a as i8),
                ..Stats::new(character.unwrap_or(0) as u16)
            };
            stats.burn_in_again();
            if character.is_some() {
                let _ = party.push(stats);
            }
        }
        Some(party)
    }

    /// The play time, the map, where on it and the gold.
    fn place(&mut self) -> Option<(u32, usize, Point, u8, Dir, u32)> {
        let ticks = self.u32()?;
        let id = self.u32()?;
        let (x, y) = (self.u16()? as i16, self.u16()? as i16);
        let place = |name| MAPS.iter().position(|m| m.id == name);
        let (map, feet) = match find(MAPS.iter().map(|m| m.id), id) {
            Some(map) => (map, Point::new(x.into(), y.into())),
            None => {
                let gone = find(GONE.iter().map(|&(gone, _)| gone), id)?;
                (place(GONE[gone].1)?, NOWHERE)
            }
        };
        let (level, dir) = (self.u8()?, self.u8()?);
        let dir = *DIRS.get(usize::from(dir))?;
        Some((ticks, map, feet, level, dir, self.u32()?))
    }

    /// What waits for them, if it's still there by that name.
    fn moored(&mut self) -> Option<Option<Moored>> {
        let (map, name) = (self.u32()?, self.u32()?);
        let (x, y) = (self.u16()? as i16, self.u16()? as i16);
        let dir = *DIRS.get(usize::from(self.u8()?))?;
        Some(find(MAPS.iter().map(|m| m.id), map).and_then(|map| {
            Some(Moored {
                map,
                npc: find(MAPS[map].npcs.iter().map(|npc| npc.name), name)?,
                at: Point::new(x.into(), y.into()),
                dir,
            })
        }))
    }

    /// See [`Writer::bits`]: whether each of `numbers` is on; those past
    /// the end, listed since, aren't.
    fn bits<const N: usize>(&mut self, numbers: &[Option<u16>; N]) -> Option<[bool; N]> {
        let bytes = self.bytes()?;
        Some(numbers.map(|number| {
            let byte = number.and_then(|n| bytes.get(usize::from(n / 8)));
            byte.is_some_and(|byte| byte >> (number.unwrap_or(0) % 8) & 1 > 0)
        }))
    }

    /// The flags that were set, by their numbers.
    fn numbered_flags(&mut self) -> Option<Had> {
        self.bits(&core::array::from_fn(|n| Some(n as u16)))
    }

    /// How many bytes, then those.
    fn bytes(&mut self) -> Option<&[u8]> {
        let len = usize::from(self.u16()?);
        let (bytes, rest) = self.0.split_at_checked(len)?;
        self.0 = rest;
        Some(bytes)
    }

    /// The bag: a byte for each number, how many.
    fn bag(&mut self) -> Option<[u8; ITEM_COUNT]> {
        let bytes = self.bytes()?;
        Some(core::array::from_fn(|i| {
            let count = ITEM_NUMBERS[i].and_then(|n| bytes.get(usize::from(n)));
            count.map_or(0, |&count| count.min(ITEMS[i].most))
        }))
    }

    /// See [`Writer::marks`]: the kinds of those `listed` that are marked.
    /// By their place in the list, so it's no matter where they are in the
    /// game's lists now, or if they're gone.
    fn marks(&mut self, listed: &Listed) -> Option<impl Iterator<Item = usize>> {
        let mut marked = Listed::new();
        for eight in listed.chunks(8) {
            let bits = self.u8()?;
            let set = eight.iter().enumerate().filter(|(n, _)| bits >> n & 1 > 0);
            marked.extend(set.map(|(_, &kind)| kind));
        }
        Some(marked.into_iter().flatten().map(usize::from))
    }

    /// Games won against each opponent.
    fn wins(&mut self) -> Option<Wins> {
        let mut wins = Wins::new();
        for _ in 0..self.u8()? {
            let _ = wins.push((self.u32()?, self.u8()?));
        }
        Some(wins)
    }

    /// The player's cards, each with its arrows and experience, those
    /// opponents won, and the kinds as listed; see [`Save::encode`].
    fn cards(&mut self) -> Option<(Collection, Taken, Listed)> {
        let (mut cards, mut listed) = (Collection::default(), Listed::new());
        for _ in 0..self.u8()? {
            let card = find(CARD_IDS, self.u32()?);
            let _ = listed.push(card.map(|c| c as u8));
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
        Some((cards, taken, listed))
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
}

impl Save {
    /// The bytes to store: header, length, the save, a checksum. What comes
    /// later goes at the end, so that saves without it still load.
    pub fn encode(&self) -> heapless::Vec<u8, SAVE_SIZE> {
        let mut w = Writer(heapless::Vec::new());
        w.put(&MAGIC);
        w.put(&[VERSION]);
        w.put(&[0, 0]); // the length, once known
        w.put(&self.order.to_le_bytes());
        w.put(&self.ticks.to_le_bytes());
        w.name(MAPS[self.map].id);
        w.put(&(self.feet.x as i16).to_le_bytes());
        w.put(&(self.feet.y as i16).to_le_bytes());
        let dir = DIRS.iter().position(|&d| d == self.dir).unwrap_or(0);
        w.put(&[self.level, dir as u8]);
        w.put(&self.gold.to_le_bytes());
        let flags = (0..FLAG_COUNT).filter(|&f| self.flags[f]);
        w.bits::<FLAG_NUMBERS_END>(flags.filter_map(|f| FLAG_NUMBERS[f]));
        let mut bag = [0; ITEM_NUMBERS_END];
        for (number, &count) in ITEM_NUMBERS.iter().zip(&self.inventory) {
            if let Some(n) = number {
                bag[usize::from(*n)] = count;
            }
        }
        w.put(&(bag.len() as u16).to_le_bytes());
        w.put(&bag);
        w.party(&self.party);
        w.party(&self.bench);
        // Each card's own arrows and experience, by kind; those opponents
        // won, with who.
        let counts = self.cards.counts();
        let cards = || (0..CARD_COUNT).filter(|&c| counts[c] > 0);
        w.put(&[cards().count() as u8]);
        for c in cards() {
            w.name(CARD_IDS[c]);
            let of = self.cards.of(c);
            w.put(&[of.len() as u8]);
            for &i in &of {
                let card = &self.cards.all[usize::from(i)];
                w.put(&[card.arrows, card.exp]);
            }
        }
        w.put(&[self.taken.len() as u8]);
        for &(who, c) in &self.taken {
            w.put(&who.to_le_bytes());
            w.name(CARD_IDS[usize::from(c.card)]);
            w.put(&[c.arrows, c.exp]);
        }
        w.put(&[self.hand.len() as u8]);
        for &(c, level) in &self.hand {
            w.name(CARD_IDS[usize::from(c)]);
            w.put(&[level]);
        }
        // Games won against each opponent.
        w.put(&[self.wins.len() as u8]);
        for &(who, games) in &self.wins {
            w.put(&who.to_le_bytes());
            w.put(&[games]);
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
        // What's new in the bag and the Cards.
        let new = (0..ITEM_COUNT).filter(|&i| self.unseen.is_new(Gain::Item(i)));
        w.bits::<ITEM_NUMBERS_END>(new.filter_map(|i| ITEM_NUMBERS[i]));
        w.marks(cards().map(|c| self.unseen.is_new(Gain::Card(c))));
        w.put(&[self.cards.freed]);
        w.put(&[self.dice_level]);
        // The cards at rest, till a night's sleep.
        w.put(&[self.cards.resting.len() as u8]);
        for &c in &self.cards.resting {
            w.name(CARD_IDS[usize::from(c)]);
        }
        // What monsters were taught.
        w.put(&[self.cards.taught.len() as u8]);
        for &(c, skill) in &self.cards.taught {
            w.name(CARD_IDS[usize::from(c)]);
            w.name(SKILL_IDS[usize::from(skill)]);
        }
        // Who's been stolen from.
        w.put(&[self.robbed.len() as u8]);
        for &(who, used, gone) in &self.robbed {
            w.put(&who.to_le_bytes());
            w.put(&[used]);
            w.put(&gone.to_le_bytes());
        }
        // Who's learnt their limit break, and how full its gauge is.
        let learnt = || (self.party.iter().chain(&self.bench)).filter(|s| s.limit.is_some());
        w.put(&[learnt().count() as u8]);
        for stats in learnt() {
            w.name(CHARACTER_IDS[usize::from(stats.character)]);
            w.put(&[stats.limit.unwrap_or(0)]);
        }
        w.put(&self.nights.to_le_bytes());
        // What's been caught, in the order of the first of each.
        w.put(&[self.log.catches.len() as u8]);
        for had in &self.log.catches {
            w.name(WATERS[usize::from(had.water)].name);
            let item = ITEM_NUMBERS[usize::from(had.item)].unwrap_or(u16::MAX);
            w.put(&item.to_le_bytes());
            w.put(&had.count.to_le_bytes());
            w.put(&[had.biggest, u8::from(had.seen)]);
        }
        // The places held by name, each by its own.
        let spots = || (SPOT_NAMES.iter().zip(self.spots)).filter_map(|(s, at)| Some((s, at?)));
        w.put(&[spots().count() as u8]);
        for (spot, place) in spots() {
            w.name(spot);
            w.name(SCRIPT_WARP_NAMES[usize::from(place)]);
        }
        w.kept(&self.held);
        // Who's laid runes, or learnt skills out of some: their slots', then
        // how many they know, and those.
        let all = || self.party.iter().chain(&self.bench);
        let runed = || all().filter(|s| s.laid.iter().flatten().chain(s.own()).next().is_some());
        w.put(&[runed().count() as u8]);
        for stats in runed() {
            w.name(CHARACTER_IDS[usize::from(stats.character)]);
            for laid in &stats.laid {
                w.laid(laid.as_ref());
            }
            w.put(&[stats.own().count() as u8]);
            for laid in stats.own() {
                w.laid(Some(laid));
            }
        }
        // Whose armor or accessory has runes on it.
        let pieced = || all().filter(|s| s.pieces.iter().any(Option::is_some));
        w.put(&[pieced().count() as u8]);
        for stats in pieced() {
            w.name(CHARACTER_IDS[usize::from(stats.character)]);
            for laid in &stats.pieces {
                w.laid(laid.as_ref());
            }
        }
        // Which of all those runes are in one piece: whose, then how many boards,
        // which, and how.
        let joined = |s: &Stats| {
            let all = s.all_laid().enumerate();
            let all = all.filter_map(|(n, laid)| Some((n as u8, laid.as_ref()?.runes.joined())));
            let all: heapless::Vec<(u8, u16), MOST_LAID> = all.filter(|&(_, j)| j != 0).collect();
            all
        };
        w.put(&[all().filter(|s| !joined(s).is_empty()).count() as u8]);
        for stats in all().filter(|s| !joined(s).is_empty()) {
            w.name(CHARACTER_IDS[usize::from(stats.character)]);
            w.put(&[joined(stats).len() as u8]);
            for (n, joined) in joined(stats) {
                w.put(&[n]);
                w.put(&joined.to_le_bytes());
            }
        }
        w.put(&[u8::from(self.found.hit) | u8::from(self.found.block) << 1]);
        // That it's since the world's map grew, see `old::grown`.
        w.put(&[1]);
        w.put(&[u8::from(self.moored.is_some())]);
        if let Some(moored) = self.moored {
            let map = MAPS[moored.map];
            w.name(map.id);
            w.name(map.npcs[moored.npc].name);
            for n in [moored.at.x, moored.at.y] {
                w.put(&(n as i16).to_le_bytes());
            }
            w.put(&[DIRS.iter().position(|&d| d == moored.dir).unwrap_or(0) as u8]);
        }
        w.put(&[self.waiting]);
        w.seal()
    }

    /// The save in `bytes`; `None` if there's none, it's damaged or its map
    /// is gone. Anything after it, like the rest of an erased flash sector,
    /// is ignored.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let len = usize::from(u16::from_le_bytes([*bytes.get(3)?, *bytes.get(4)?]));
        let (body, sum) = bytes.get(..len)?.split_last_chunk::<4>()?;
        if !body.starts_with(&MAGIC) || hash(body) != u32::from_le_bytes(*sum) {
            return None;
        }
        let mut r = Reader(body.get(5..)?);
        let save = match body[2] {
            old::FIRST => old::read(&mut r),
            old::NAMED => Self::read(&mut r, true),
            VERSION => Self::read(&mut r, false),
            _ => None,
        };
        let save = save.filter(|save| !save.party.is_empty());
        save.map(old::empty_scrolls)
    }

    /// See [`Save::encode`], after the length. In the version before this,
    /// flags and items were `named`, all else the same.
    fn read(r: &mut Reader, named: bool) -> Option<Self> {
        let order = r.u32()?;
        let (ticks, map, feet, level, dir, gold) = r.place()?;
        let (flags, (inventory, listed)) = match named {
            true => (r.named_flags()?, r.named_bag()?),
            false => (r.numbered_flags()?, (r.bag()?, Listed::new())),
        };
        let (had, flags) = (flags, flags_now(&flags));
        let (mut party, mut bench): (Party, Others) = (r.party()?, r.party()?);
        let (mut cards, taken, kinds) = r.cards()?;
        let mut hand = heapless::Vec::new();
        for _ in 0..r.u8()? {
            let (card, level) = (r.u32()?, r.u8()?);
            if let Some(c) = find(CARD_IDS, card) {
                let _ = hand.push((c as u8, level));
            }
        }
        let (wins, journal) = (r.wins()?, r.journal()?);
        // Some with names end here, or after what's new: nothing's new, and
        // no cards were set free.
        let new = match named {
            true => r.named_marks(&listed),
            false => r.bits(&ITEM_NUMBERS)?,
        };
        let mut unseen = Unseen::default();
        for i in (0..ITEM_COUNT).filter(|&i| new[i]) {
            unseen.mark(Gain::Item(i));
        }
        for c in r.marks(&kinds).into_iter().flatten() {
            unseen.mark(Gain::Card(c));
        }
        cards.freed = r.u8().unwrap_or(0);
        let dice_level = r.u8().unwrap_or(0);
        for _ in 0..r.u8().unwrap_or(0) {
            if let Some(c) = find(CARD_IDS, r.u32()?) {
                let _ = cards.resting.push(c as u8);
            }
        }
        for _ in 0..r.u8().unwrap_or(0) {
            let (card, skill) = (find(CARD_IDS, r.u32()?), find(SKILL_IDS, r.u32()?));
            if let (Some(card), Some(skill)) = (card, skill) {
                cards.teach(card, skill);
            }
        }
        let mut robbed = Robbed::new();
        for _ in 0..r.u8().unwrap_or(0) {
            let _ = robbed.push((r.u32()?, r.u8()?, r.u16()?));
        }
        for _ in 0..r.u8().unwrap_or(0) {
            let (who, full) = (find(CHARACTER_IDS.iter().copied(), r.u32()?), r.u8()?);
            let mut all = party.iter_mut().chain(&mut bench);
            if let Some(stats) = all.find(|s| who == Some(s.character.into())) {
                stats.limit = Some(full.min(items::LIMIT_FULL));
            }
        }
        let nights = r.u16().unwrap_or(0);
        let mut log = Log::default();
        for _ in 0..r.u8().unwrap_or(0) {
            let (water, item, count) = (r.u32()?, r.u16()?, r.u16()?);
            let (biggest, seen) = (r.u8()?, r.u8()? > 0);
            // A water of another name now, or an item gone, is forgotten.
            let water = find(WATERS.iter().map(|w| w.name), water);
            let item = ITEM_NUMBERS.iter().position(|&n| n == Some(item));
            if let (Some(water), Some(item)) = (water, item) {
                let _ = log.catches.push(Catches {
                    water: water as u8,
                    item: item as u16,
                    count,
                    biggest,
                    seen,
                });
            }
        }
        let mut spots = [None; SPOT_NAMES.len()];
        for _ in 0..r.u8().unwrap_or(0) {
            let spot = find(SPOT_NAMES.iter().copied(), r.u32()?);
            // A place of another name now is forgotten.
            let place = find(SCRIPT_WARP_NAMES.iter().copied(), r.u32()?);
            if let Some(spot) = spot {
                spots[spot] = place.map(|place| place as u16);
            }
        }
        let mut held = HELD_START;
        if r.kept(&mut held).is_none() {
            old::garden(&had, nights, &mut held);
        }
        for _ in 0..r.u8().unwrap_or(0) {
            let who = find(CHARACTER_IDS.iter().copied(), r.u32()?);
            let laid = [r.laid()?, r.laid()?];
            let mut own = [None; MOST_OWN];
            for n in 0..usize::from(r.u8()?) {
                let laid = r.laid()?;
                if let Some(own) = own.get_mut(n) {
                    *own = laid;
                }
            }
            let mut all = party.iter_mut().chain(&mut bench);
            if let Some(stats) = all.find(|s| who == Some(s.character.into())) {
                (stats.laid, stats.own) = (laid, own);
            }
        }
        for _ in 0..r.u8().unwrap_or(0) {
            let who = find(CHARACTER_IDS.iter().copied(), r.u32()?);
            let pieces = [r.laid()?, r.laid()?];
            let mut all = party.iter_mut().chain(&mut bench);
            if let Some(stats) = all.find(|s| who == Some(s.character.into())) {
                stats.pieces = pieces;
            }
        }
        for _ in 0..r.u8().unwrap_or(0) {
            let who = find(CHARACTER_IDS.iter().copied(), r.u32()?);
            for _ in 0..r.u8()? {
                let (n, joined) = (r.u8()?, r.u16()?);
                let mut all = party.iter_mut().chain(&mut bench);
                if let Some(stats) = all.find(|s| who == Some(s.character.into()))
                    && let Some(laid) = stats.nth_laid(n.into())
                {
                    *laid = laid.join(joined);
                }
            }
        }
        for stats in party.iter_mut().chain(&mut bench) {
            stats.laid_again();
        }
        let found = r.u8().unwrap_or(0);
        let found = Found {
            hit: found & 1 > 0,
            block: found & 2 > 0,
        };
        let feet = match r.u8() {
            Some(_) => feet,
            None => old::grown(map, feet),
        };
        let moored = match r.u8() {
            Some(1) => r.moored()?,
            _ => None,
        };
        // No more than there are, someone gone from the game maybe.
        let waiting = r.u8().unwrap_or(0).min(bench.len() as u8);
        Some(Self {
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
            journal,
            party,
            bench,
            waiting,
            order,
            unseen,
            dice_level,
            nights,
            found,
            robbed,
            log,
            spots,
            held,
            moored,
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
pub(super) mod tests {
    use super::*;

    /// The item of the lowest number: every save knows it.
    fn oldest_item() -> usize {
        let number = |&i: &usize| ITEM_NUMBERS[i].unwrap_or(u16::MAX);
        (0..ITEM_COUNT).min_by_key(number).unwrap()
    }

    /// A save with something of everything in it.
    pub(in crate::save) fn save() -> Save {
        let mut party = Party::new();
        let _ = party.push(Stats::new(0));
        let mut scrolls = (0..ITEM_COUNT as u16)
            .filter(|&i| ITEMS[usize::from(i)].effect == items::Effect::Scroll);
        let mut learnt = [0; SKILL_COUNT];
        learnt[SKILL_COUNT - 1] = 3;
        let row = |n| [Some(Rune(n)), None];
        let laid = |n| Laid::at_home(Board::new(&[row(n), row(n + 1), row(0), row(2)]), n & 3);
        let mut joined = Board::default();
        joined.lay(&crate::assets::JOINED[0], 1);
        let _ = party.push(Stats {
            limit: Some(42),
            hp: 33,
            gear: [None; items::SLOTS.len()],
            scrolls: [
                Some(Socketed {
                    scroll: crate::assets::OWN_SCROLL as u16,
                    ap: 12,
                    gained: 1,
                }),
                Some(Socketed {
                    scroll: scrolls.next().unwrap(),
                    ap: 77,
                    gained: 2,
                }),
            ],
            charm: Some(Socketed {
                scroll: scrolls.next().unwrap(),
                ap: 40,
                gained: 0,
            }),
            learnt,
            own: core::array::from_fn(|n| (n < 2).then_some(laid(n as u8))),
            laid: [Some(laid(7)), None],
            pieces: [Some(Laid::at_home(joined, 1)), Some(laid(3))],
            affinity: [-20, 0, 30, 0, 15],
            ..Stats::new(1)
        });
        let mut inventory = [0; ITEM_COUNT];
        inventory[oldest_item()] = 4;
        let mut flags = [false; FLAG_COUNT];
        flags[(0..FLAG_COUNT)
            .rfind(|&f| FLAG_NUMBERS[f].is_some())
            .unwrap()] = true;
        // Its one item new, and the first and last card there's one of.
        let mut unseen = Unseen::default();
        unseen.mark(Gain::Item(oldest_item()));
        unseen.mark(Gain::Card(1));
        unseen.mark(Gain::Card((0..CARD_COUNT).rfind(|c| c % 3 > 0).unwrap()));
        Save {
            unseen,
            robbed: Robbed::from_slice(&[(1234, 2, 0b101), (5, 1, 0)]).unwrap(),
            log: Log {
                catches: [(1, 300, 41, true), (0, 1, 9, false)]
                    .map(|(water, count, biggest, seen)| Catches {
                        water,
                        item: oldest_item() as u16,
                        count,
                        biggest,
                        seen,
                    })
                    .into_iter()
                    .collect(),
            },
            spots: [Some(1); SPOT_NAMES.len()],
            held: HELD_START,
            moored: MAPS
                .iter()
                .position(|map| !map.npcs.is_empty())
                .map(|map| Moored {
                    map,
                    npc: 0,
                    at: Point::new(300, -7),
                    dir: Dir::Up,
                }),
            dice_level: 2,
            nights: 300,
            found: Found {
                hit: false,
                block: true,
            },
            ticks: 12345,
            map: 2,
            feet: Point::new(100, -3),
            level: 1,
            dir: Dir::Left,
            gold: 99,
            flags,
            inventory,
            cards: Collection {
                all: (0..CARD_COUNT)
                    .flat_map(|c| (0..c % 3).map(move |k| (c, k)))
                    .map(|(c, k)| Card {
                        exp: (5 * k) as u8,
                        arrows: Card::plain(c).arrows ^ k as u8,
                        ..Card::plain(c)
                    })
                    .collect(),
                lost: false,
                freed: 7,
                resting: heapless::Vec::from_slice(&[3, 1]).unwrap(),
                taught: heapless::Vec::from_slice(&[(2, 5), (0, 1)]).unwrap(),
            },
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
            bench: Others::from_slice(&[
                Stats {
                    attack: 5,
                    ..Stats::new(1)
                },
                Stats {
                    attack: 6,
                    ..Stats::new(2)
                },
            ])
            .unwrap(),
            waiting: 1,
            order: 7,
        }
    }

    /// A weapon that had another scroll in when it was saved, or none burned
    /// in: what's burned in now, not one to take out; theirs beside it, if
    /// there's room.
    #[test]
    fn whats_burned_in_is_as_it_is_now() {
        let mut save = save();
        let weapon = |i: &usize| {
            let item = &ITEMS[*i];
            matches!(item.effect, items::Effect::Equip(items::Slot::Weapon, ..))
                && item.burned.len() < item.slots.into()
                && !item.burned.is_empty()
        };
        let weapon = (0..ITEM_COUNT).find(weapon).unwrap();
        let burned = ITEMS[weapon].burned[0];
        let other = save.party[1].scrolls[1].unwrap();
        assert_ne!(other.scroll, burned);
        save.party[1].gear[items::Slot::Weapon as usize] = Some(weapon as u16);
        save.party[1].scrolls = [Some(other), None];
        let back = Save::decode(&save.encode()).unwrap();
        assert!(back.party[1].burned(0));
        assert_eq!(back.party[1].scrolls[0].unwrap().scroll, burned);
        assert_eq!(back.party[1].scrolls[1], Some(other));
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
        assert_eq!(
            (back.party[1].hp, back.dice_level, back.nights),
            (33, 2, 300)
        );
        assert_eq!((back.party[0].limit, back.party[1].limit), (None, Some(42)));
        assert_eq!((back.robbed, back.log), (save.robbed, save.log));
        assert_eq!(back.found, save.found);
        assert_eq!((back.spots, back.moored), (save.spots, save.moored));
        assert!(back.unseen.is_new(Gain::Item(oldest_item())) && back.unseen.is_new(Gain::Card(1)));
        assert!(!back.unseen.is_new(Gain::Card(2)));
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
            let mut own: std::vec::Vec<Card> = cards.all.to_vec();
            own.sort_unstable_by_key(|c| (c.card, c.arrows, c.exp));
            own
        };
        assert_eq!(own(&back.cards), own(&save.cards));
        assert_eq!(back.cards.resting, save.cards.resting);
        assert_eq!(back.cards.taught, save.cards.taught);
        assert_eq!((back.hand, back.taken), (save.hand, save.taken));
        assert_eq!((back.bench[0].attack, back.bench[1].attack), (5, 6));
        assert_eq!(back.waiting, 1);
    }

    /// On the latest save, or saving, on the one played from.
    /// Saved on a map that's gone since, it goes on in another.
    #[test]
    fn saves_from_maps_that_are_gone_load() {
        for &(gone, instead) in GONE {
            assert!(MAPS.iter().all(|m| m.id != gone), "{gone} is there");
            let save = save();
            let mut bytes = save.encode();
            bytes.truncate(bytes.len() - 4);
            // After the header, the order and the ticks.
            bytes[13..17].copy_from_slice(&hash(gone.as_bytes()).to_le_bytes());
            let sum = hash(&bytes);
            let _ = bytes.extend_from_slice(&sum.to_le_bytes());
            let back = Save::decode(&bytes).expect("didn't load");
            assert_eq!((MAPS[back.map].id, back.feet), (instead, NOWHERE));
            assert_eq!((back.ticks, back.gold), (save.ticks, save.gold));
        }
    }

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

    /// Flags and items keep their numbers, whatever order the game's lists
    /// are in, and those listed since a save was made aren't in it.
    #[test]
    fn flags_and_items_go_by_number() {
        let mut w = Writer(heapless::Vec::new());
        w.bits::<20>([0, 9, 17].into_iter());
        assert_eq!(w.0[..], [3, 0, 1, 2, 2], "three bytes, then a bit each");
        let numbers = [Some(17), None, Some(1), Some(0), Some(24), Some(9)];
        let on = Reader(&w.0).bits(&numbers).unwrap();
        assert_eq!(on, [true, false, false, true, false, true]);
        let save = save();
        let back = Save::decode(&save.encode()).unwrap();
        assert_eq!((back.flags, back.inventory), (save.flags, save.inventory));
    }

    /// What names hold, each of an object's own something else.
    pub(super) fn kept() -> Held {
        let mut held = HELD_START;
        for (n, own) in OWN.iter().enumerate() {
            held[usize::from(own.held)] = if own.item { 1 } else { 99 * n as u32 };
        }
        held
    }

    /// What objects keep comes back, big numbers too; not what's held only
    /// on the map.
    #[test]
    fn what_objects_keep() {
        let mut save = save();
        save.held = kept();
        for &here in crate::assets::HELD_HERE {
            save.held[usize::from(here)] = 7;
        }
        let back = Save::decode(&save.encode()).unwrap();
        assert_eq!(back.held, kept());
    }

    /// Everything saved has a number, and keeps the one it had in the last
    /// commit: saves would mean something else by it.
    #[test]
    fn numbers_are_listed_and_stay() {
        use script::saved::{keeps, saved};
        let missing = crate::assets::UNLISTED.concat();
        assert!(
            missing.is_empty(),
            "not in saved.lisp: {missing:?}; just fix"
        );
        let now = std::fs::read_to_string("saved.lisp").unwrap();
        let now = saved(&now).unwrap();
        // The one before it too: it may be the last commit that's checked.
        for commit in ["HEAD", "HEAD~1"] {
            let git = std::process::Command::new("git")
                .args(["show", &std::format!("{commit}:./saved.lisp")])
                .output();
            if let Some(shown) = git.ok().filter(|shown| shown.status.success()) {
                let was = std::string::String::from_utf8(shown.stdout).unwrap();
                keeps(&saved(&was).unwrap(), &now).unwrap_or_else(|e| panic!("saved.lisp: {e}"));
            }
        }
    }

    /// Unknown gear there's a number for is still an item, though nothing
    /// may give it any more: it's in someone's bag.
    #[test]
    fn unknown_gear_stays() {
        use script::saved::{Kind, saved};
        let listed = saved(&std::fs::read_to_string("saved.lisp").unwrap()).unwrap();
        for entry in listed {
            if entry.kind == Kind::Item && !entry.removed && entry.name.starts_with(script::UNKNOWN)
            {
                let there = ITEM_IDS.contains(&entry.name.as_str());
                assert!(there, "{} is lost from bags", entry.name);
            }
        }
    }

    /// `just fix`: adds what `saved.lisp` doesn't have yet.
    #[test]
    #[ignore = "it changes saved.lisp: just fix"]
    fn fix() {
        use script::saved::{Kind, add};
        let mut list = std::fs::read_to_string("saved.lisp").unwrap();
        for (kind, names) in [Kind::Flag, Kind::Item, Kind::Own]
            .into_iter()
            .zip(crate::assets::UNLISTED)
        {
            list = add(&list, kind, names.iter().copied()).unwrap();
            for name in names {
                std::println!("saved.lisp: new {kind} {name}");
            }
        }
        std::fs::write("saved.lisp", list).unwrap();
    }

    #[test]
    fn everything_fits() {
        let mut save = save();
        save.flags = [true; FLAG_COUNT];
        save.inventory = [99; ITEM_COUNT];
        // As many cards as the player keeps, each of its own: a few more,
        // for a moment, find room too.
        save.cards.all = (0..crate::cards::KEPT)
            .map(|i| Card {
                exp: i as u8,
                ..Card::plain(i % CARD_COUNT)
            })
            .collect();
        save.hand = heapless::Vec::from_slice(&[(0, 0); HAND]).unwrap();
        let won = (0, Card::plain(0));
        save.taken = core::iter::repeat_n(won, crate::duel::TAKEN).collect();
        save.wins = core::iter::repeat_n((0, 99), crate::duel::WINS).collect();
        save.cards.taught = (0..CARD_COUNT as u8).map(|card| (card, 0)).collect();
        save.robbed = core::iter::repeat_n((0, 0, 0), crate::stealing::ROBBED).collect();
        let had = save.log.catches[0];
        save.log.catches = core::iter::repeat_n(had, crate::fishing::log::MOST).collect();
        // Everyone with as many skills of their own as they can have.
        let mut full = Board::default();
        let two = crate::assets::JOINED
            .iter()
            .find(|piece| piece.size() == (ACROSS, 1))
            .and_then(|piece| piece.turned(1))
            .unwrap();
        for row in 0..MOST_ROWS {
            full.lay(&two, row * ACROSS);
        }
        let laid = Laid::at_home(full, 0);
        assert!(laid.runes.joined() > 0);
        let knowing = Stats {
            own: [Some(laid); MOST_OWN],
            laid: [Some(laid); _],
            pieces: [Some(laid); _],
            ..Stats::new(0)
        };
        while save.party.push(knowing).is_ok() {}
        // The rest as well: everyone there is.
        let rest = CHARACTERS.len() - save.party.len();
        save.bench = core::iter::repeat_n(knowing, rest).collect();
        // Room for many more items, a byte each, and eight times as many
        // flags.
        let len = save.encode().len();
        assert!(len + 500 < SAVE_SIZE, "{len} of {SAVE_SIZE} bytes");
    }
}
