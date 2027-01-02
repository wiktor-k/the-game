//! Tiles laid on gear: in a weapon's slots, where they teach a skill of one's
//! own, or on another piece's board, where they do something by themselves.

use core::num::NonZeroU32;

use defs::{Board, Habit, Places};

use super::{own::come_to, *};
use crate::habits::{self, Worn};

/// Tiles laid on a board: which, those of them that were at home on it, and what
/// they come to, worked out once: a skill, or what gear does by itself, if they
/// say when.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    pub tiles: Board,
    pub home: u8,
    /// One more than its number, so that none takes no room.
    skill: Option<NonZeroU32>,
    worn: Option<Worn>,
}

impl Laid {
    /// These on a board with these `places`.
    pub fn new(tiles: Board, places: &Places) -> Self {
        Self::at_home(tiles, defs::at_home(&tiles, places))
    }

    /// These, `home` of them at home.
    pub fn at_home(tiles: Board, home: u8) -> Self {
        let (skill, worn) = come_to(&tiles, home);
        Self {
            tiles,
            home,
            skill: skill.and_then(|n| NonZeroU32::new(n as u32 + 1)),
            worn,
        }
    }

    /// The same tiles, those in one piece that `joined` says.
    pub(crate) fn join(self, joined: u16) -> Self {
        let tiles = crate::tiles::known_pieces(self.tiles.join(joined));
        Self::at_home(tiles, self.home)
    }

    /// The skill they come to, to learn in a weapon, if there are any: none, if
    /// they say when.
    pub fn skill(&self) -> Option<usize> {
        self.skill.map(|n| n.get() as usize - 1)
    }

    /// What they do by themselves, if they say when.
    pub fn worn(&self) -> Option<Worn> {
        self.worn
    }

    /// The skill they say besides when: done as it happens, by gear that casts.
    pub fn casts(&self) -> Option<usize> {
        habits::cast(&defs::read_tiles(&self.tiles, self.home).ok()?)
    }

    /// The MP that takes each time, if it takes any.
    pub fn costs(&self) -> Option<u16> {
        match self.worn?.def().does {
            Habit::Casts { free: false, .. } => Some(def(self.casts()?).mp),
            _ => None,
        }
    }

    /// How they're shown on the gear in `slot`: as the skill they come to in a
    /// weapon, or what they do by themselves.
    pub fn shown(&self, slot: Slot) -> Shown {
        let skill = |skill| (ITEMS[scroll_of(skill)].icon, def(skill).name);
        let worn = self.worn.map(|worn| {
            let (icon, _) = skill(own::plain(worn.def().written.root));
            (icon, Name::Given(worn.def().name))
        });
        let skill = self.skill().map(skill);
        let shown = match slot {
            Slot::Weapon => skill.or(worn),
            _ => worn.or(skill),
        };
        shown.unwrap_or((ITEMS[OWN_SCROLL].icon, Name::default()))
    }

    /// How many pieces there are: those in one piece count once.
    pub fn count(&self) -> usize {
        self.tiles.pieces().count()
    }

    /// Each back into `inventory`.
    pub(super) fn give_back(&self, inventory: &mut [u8]) {
        for (item, _) in crate::tiles::items_on(&self.tiles) {
            crate::items::add(inventory, item, 1);
        }
    }

    /// The AP it takes to learn what they say: the more there are, the more.
    pub fn learn(&self) -> u32 {
        60 + 30 * self.count() as u32
    }

    #[cfg(test)]
    pub(super) fn of_skill(skill: usize) -> Self {
        Self {
            skill: NonZeroU32::new(skill as u32 + 1),
            ..Self::default()
        }
    }
}

/// As many as [`Stats::all_laid`] has.
pub(crate) const MOST_LAID: usize = MAX_SLOTS + 2 + MOST_OWN;

impl Stats {
    /// Everywhere they have tiles laid, or keep what they've learnt out of some:
    /// their weapon's slots, their armor and accessory, then that.
    pub(crate) fn all_laid(&self) -> impl Iterator<Item = &Option<Laid>> + Clone {
        self.laid.iter().chain(&self.pieces).chain(&self.own)
    }

    /// The `n`th of those.
    pub(crate) fn nth_laid(&mut self, n: usize) -> Option<&mut Laid> {
        let gear = self.laid.iter_mut().chain(&mut self.pieces);
        gear.chain(&mut self.own).nth(n)?.as_mut()
    }
}

/// What's in a slot of a piece of gear, as its boards show it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InSlot {
    Nothing,
    /// This scroll, an item.
    Scroll(usize),
    Tiles(Laid),
}

/// The boards of what they wear: a weapon's slots; another piece's burned
/// scrolls, then the board it has for tiles, if it has one.
impl Stats {
    /// The tiles in weapon slot `n`, if that's what's in it.
    pub fn laid(&self, n: usize) -> Option<&Laid> {
        self.laid[n].as_ref()
    }

    /// The tiles on the board of the piece in `slot`, not a weapon.
    pub fn piece(&self, slot: Slot) -> Option<&Laid> {
        match slot {
            Slot::Weapon => None,
            Slot::Armor => self.pieces[0].as_ref(),
            Slot::Accessory => self.pieces[1].as_ref(),
        }
    }

    /// How many boards the piece in `slot` has, locked ones too.
    pub fn boards(&self, slot: Slot) -> usize {
        match (slot, self.worn(slot).map(|item| &ITEMS[item])) {
            (_, None) => 0,
            (Slot::Weapon, Some(def)) => def.slots.into(),
            (_, Some(def)) => def.burned.len() + def.boards.len(),
        }
    }

    /// Whether tiles can be laid on any of them.
    pub fn lays(&self, slot: Slot) -> bool {
        (0..self.boards(slot)).any(|n| !self.locked(slot, n))
    }

    /// Whether what's on the `n`th won't come off: burned in, or stuck.
    pub fn locked(&self, slot: Slot, n: usize) -> bool {
        match slot {
            Slot::Weapon => self.burned(n) || self.stuck(n),
            _ => n < self.worn(slot).map_or(0, |item| ITEMS[item].burned.len()),
        }
    }

    /// Whether an Empty Scroll's on the `n`th, waiting: nothing's laid there, but
    /// it comes off.
    pub fn waiting(&self, slot: Slot, n: usize) -> bool {
        matches!(self.in_slot(slot, n), InSlot::Scroll(scroll) if ITEMS[scroll].empty)
    }

    /// What's on the `n`th.
    pub fn in_slot(&self, slot: Slot, n: usize) -> InSlot {
        let tiles = |laid: Option<&Laid>| laid.copied().map(InSlot::Tiles);
        let (laid, scroll) = match slot {
            Slot::Weapon => (tiles(self.laid(n)), self.scrolls[n].map(|s| s.scroll)),
            _ => {
                let burned = self.worn(slot).map_or(&[][..], |item| ITEMS[item].burned);
                let board = n == burned.len();
                let laid = self.piece(slot).filter(|_| board);
                (tiles(laid), burned.get(n).copied())
            }
        };
        let scroll = scroll.map(|scroll| InSlot::Scroll(scroll.into()));
        laid.or(scroll).unwrap_or(InSlot::Nothing)
    }

    /// Its places: none if there's no such board.
    pub fn places(&self, slot: Slot, n: usize) -> &'static Places {
        let Some(def) = self.worn(slot).map(|item| &ITEMS[item]) else {
            return &[];
        };
        let n = match slot {
            Slot::Weapon => Some(n),
            _ => n.checked_sub(def.burned.len()),
        };
        n.and_then(|n| def.boards.get(n)).copied().unwrap_or(&[])
    }

    /// Lays these `tiles` on the `n`th, which takes what was there off it into
    /// `inventory`, and those out of it; what a skill there has had of AP is lost
    /// if they say something else. Nothing's left there if there are none.
    pub fn lay(&mut self, inventory: &mut [u8], (slot, n): (Slot, usize), tiles: Board) {
        let had = match self.in_slot(slot, n) {
            InSlot::Tiles(had) => Some(had),
            InSlot::Scroll(_) => {
                self.socket(inventory, n, None);
                None
            }
            InSlot::Nothing => None,
        };
        if let Some(had) = had {
            had.give_back(inventory);
        }
        for (item, _) in crate::tiles::items_on(&tiles) {
            inventory[item] -= 1;
        }
        let laid = Laid::new(tiles, self.places(slot, n));
        let laid = (laid.count() > 0).then_some(laid);
        match slot {
            Slot::Armor => self.pieces[0] = laid,
            Slot::Accessory => self.pieces[1] = laid,
            Slot::Weapon => {
                let skill = |laid: Option<Laid>| laid.and_then(|laid| laid.skill());
                if had.is_some() && skill(laid) != skill(had) {
                    self.set_ap(n, 0);
                }
                self.laid[n] = laid;
                let own = Socketed {
                    scroll: OWN_SCROLL as u16,
                    ap: 0,
                    gained: 0,
                };
                self.scrolls[n] = laid.map(|_| self.scrolls[n].unwrap_or(own));
            }
        }
        // What it gave of HP and MP may be gone.
        (self.hp, self.mp) = (self.hp.min(self.most_hp()), self.mp.min(self.most_mp()));
    }

    /// The tiles off the board of the piece in `slot`, back into `inventory`.
    pub(crate) fn clear_piece(&mut self, inventory: &mut [u8], slot: Slot) {
        if let Some(laid) = self.piece(slot).copied() {
            laid.give_back(inventory);
            self.pieces[usize::from(slot == Slot::Accessory)] = None;
        }
    }

    /// As a save's read: what scrolls are burned into their weapon may have
    /// changed since, and so which slots tiles are in.
    pub(crate) fn laid_again(&mut self) {
        let mut tiles = self.laid.into_iter().flatten();
        for (slot, laid) in self.scrolls.iter_mut().zip(&mut self.laid) {
            let here = slot.is_some_and(|slot| usize::from(slot.scroll) == OWN_SCROLL);
            *laid = if here { tiles.next() } else { None };
            slot.take_if(|_| here && laid.is_none());
        }
    }
}
