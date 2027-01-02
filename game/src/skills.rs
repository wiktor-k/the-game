//! Skills (defined in `skills.lisp`), learnt from scrolls in a weapon's
//! slots: spells to cast in battle, and stat gains for good. Battles won
//! teach the scrolls their monsters' AP; once one has had what its skill
//! needs, the character knows it and the scroll crumbles away.

mod draw;
mod laid;
mod name;
mod own;
#[cfg(test)]
mod tests;

pub use draw::*;
pub use laid::*;
pub use name::*;
pub use own::*;

pub use defs::{Duet, Kind, LEAF, Master, Meaning, Reach, Spread, Status};

use core::fmt::Write as _;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    assets::{ITEMS, OWN_SCROLL, SKILL_COUNT, SKILLS, Sheet},
    items::{Curse, Growth, Slot, Spell, Stat, Stats},
    ui::{self, CHAR, GREY},
};

/// A skill, from `skills.lisp`.
#[derive(Clone, Copy)]
pub struct SkillDef {
    pub name: Name,
    pub kind: Kind,
    /// MP to cast it, once learnt.
    pub mp: u16,
    /// AP to learn it.
    pub learn: u16,
    pub about: &'static str,
    /// How long until the caster's next turn, in thirds of their usual
    /// wait, see `battle::NORMAL_RANK`.
    pub rank: u8,
    /// A technique: how much later the next turn of whoever it hits comes,
    /// in a hundred of their usual wait, see `battle::Battle::trip`.
    pub later: u8,
    /// How it's mastered, and what for.
    pub master: Option<Master>,
    /// How it plays out in battle, see `anims.lisp`; `None` for what isn't
    /// there.
    pub anim: Option<usize>,
    /// Healing them, it cures what status they have too.
    pub cures: bool,
    /// A technique: what status it may leave, so many times in a hundred.
    pub inflicts: Option<(Status, u8)>,
    /// What it's written in, line by line: on a board's rows, or longer, and then
    /// it's only to be read.
    pub tiles: crate::tiles::Lines,
    /// What tiles say for it, if they can.
    pub written: Option<Meaning>,
    /// What ones out of tiles are called, by how strong they are, how far they
    /// reach and how soon they come; none if always as it is.
    pub names: &'static [&'static str],
}

impl SkillDef {
    /// Whether it's cast, a spell or healing, not a gain.
    pub fn cast(&self) -> bool {
        !matches!(
            self.kind,
            Kind::Gain(..)
                | Kind::Double { .. }
                | Kind::Star { own: false, .. }
                | Kind::Redeem { .. }
                | Kind::Reveal { .. }
                | Kind::Wake { .. }
        )
    }
}

/// Most scrolls a weapon holds.
pub const MAX_SLOTS: usize = 2;

/// Most skills someone can have, each learnt or being learnt.
pub const MOST_SPELLS: usize = SKILL_COUNT + MOST_OWN + MAX_SLOTS;

/// A scroll in a weapon's slot, the AP it has had, and for a gain how much
/// of it they have from it so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Socketed {
    pub scroll: u16,
    pub ap: u16,
    pub gained: u8,
}

/// An icon and a name.
pub type Shown = (&'static Sheet, Name);

/// What using a skill costs: MP, or with a Blood Scroll worn, a
/// technique's HP, which never takes the last of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Price {
    Mp(u16),
    Hp(u16),
}

impl Price {
    pub fn amount(self) -> u16 {
        match self {
            Price::Mp(n) | Price::Hp(n) => n,
        }
    }

    pub fn unit(self) -> &'static str {
        match self {
            Price::Mp(_) => "MP",
            Price::Hp(_) => "HP",
        }
    }

    /// The number and the unit to show beside a skill: neither when it
    /// costs nothing.
    pub fn shown(self) -> (heapless::String<8>, &'static str) {
        let mut number = heapless::String::new();
        if self.amount() == 0 {
            return (number, "");
        }
        let _ = write!(number, "{}", self.amount());
        (number, self.unit())
    }
}

impl core::fmt::Display for Price {
    /// The number, with "HP" after it if it's HP: MP goes without saying.
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        match self {
            Price::Mp(mp) => write!(f, "{mp}"),
            Price::Hp(hp) => write!(f, "{hp}HP"),
        }
    }
}

/// How far along learning is: AP had, of AP needed; or mastering, points
/// had of points needed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    pub ap: u32,
    pub needed: u32,
    pub mastery: bool,
}

/// With both slots learning or mastering, each gets this share of a
/// battle's AP or of a use's HP, in percent: two of the same together
/// half as fast again.
const SHARED: u32 = 75;
/// How far learning a spell moves affinity, towards its element and away
/// from the opposite one, and casting it.
const AFFINITY_STEP: i8 = 10;
pub const CAST_STEP: i8 = 1;
/// A spell being learnt, at progress p from 0 to 1: MP × (2 − p), power ×
/// (½ + ½p), success (40 + 60p)%.
const FIRST_SUCCESS: u32 = 40;

/// The skill the scroll `item` teaches.
pub fn taught(item: usize) -> Option<usize> {
    ITEMS[item].teaches.map(usize::from)
}

/// The AP purifying bad scroll `scroll` takes: as much as learning what
/// it purifies into.
pub fn purify_needed(scroll: usize) -> u32 {
    let clean = ITEMS[scroll].purifies.and_then(|c| taught(usize::from(c)));
    clean.map_or(1, |skill| u32::from(def(skill).learn))
}

/// Gives `ap` to the scroll in `slot`, if it's a bad one: that scroll, the
/// slot empty then, once it's had all it needs.
fn worn_down(slot: &mut Option<Socketed>, ap: u32) -> Option<usize> {
    let bad = slot.as_mut().filter(|s| purifying(**s).is_some())?;
    bad.ap = (u32::from(bad.ap) + ap).min(u32::from(u16::MAX)) as u16;
    let scroll = usize::from(bad.scroll);
    if u32::from(bad.ap) < purify_needed(scroll) {
        return None;
    }
    *slot = None;
    Some(scroll)
}

/// How much is left of purifying `slot`'s scroll, if it's a bad one: AP left,
/// of all it takes.
fn purifying(slot: Socketed) -> Option<(usize, Progress)> {
    let scroll = usize::from(slot.scroll);
    ITEMS[scroll].bad?;
    let needed = purify_needed(scroll);
    let left = needed.saturating_sub(u32::from(slot.ap));
    Some((
        scroll,
        Progress {
            ap: left,
            needed,
            mastery: false,
        },
    ))
}

impl Progress {
    /// Its share of `n`, rounded down: `n` × p. Only what's learnt in full
    /// gets all of it, never 99%.
    fn of(self, n: u32) -> u32 {
        n * self.ap / self.needed.max(1)
    }
}

/// How lists of skills are sorted: by MP, cheapest first, then in their
/// order in `skills.lisp`.
pub fn by_mp(skill: usize) -> (u16, usize) {
    (def(skill).mp, skill)
}

impl Stats {
    /// How many scrolls their weapon holds.
    pub fn slots(&self) -> usize {
        self.worn(Slot::Weapon)
            .map_or(0, |weapon| usize::from(ITEMS[weapon].slots))
    }

    /// The skill the scroll in slot `n` teaches, and how far along it is;
    /// `None` if there's none, or it's a spell they know already: then it
    /// masters it, or does nothing.
    pub fn learning(&self, n: usize) -> Option<(usize, Progress)> {
        let skill = self.teaches(n)?;
        // A burned one lends its skill instead, see `lent`.
        if def(skill).cast() && self.times(skill) > 0 || self.burned(n) {
            return None;
        }
        let laid = self.laid(n).filter(|_| own(skill));
        let progress = Progress {
            ap: self.together(n, skill),
            needed: laid.map_or_else(|| self.needed(skill), Laid::learn),
            mastery: false,
        };
        Some((skill, progress))
    }

    /// The skill the scroll in slot `n` teaches, or the tiles there say, if any.
    pub fn teaches(&self, n: usize) -> Option<usize> {
        match self.laid(n) {
            Some(laid) => laid.skill(),
            None => taught(usize::from(self.scrolls[n]?.scroll)),
        }
    }

    /// How far along the scroll in slot `n` is with `skill`: with the same
    /// in the other slot, both together; a gain alone, each scroll of one
    /// learning a gain of its own.
    fn together(&self, n: usize, skill: usize) -> u32 {
        let own = |m: usize| self.scrolls[m].map_or(0, |s| u32::from(s.ap));
        match def(skill).kind {
            Kind::Gain(..) => own(n),
            _ => (0..MAX_SLOTS)
                .filter(|&m| self.teaches(m) == Some(skill) && !self.burned(m))
                .map(own)
                .sum(),
        }
    }

    /// The skill the scroll burned into their weapon's slot `n` lends them
    /// while they hold it: cast in full, never learnt from, as one learnt.
    pub fn lent(&self, n: usize) -> Option<usize> {
        let skill = self.teaches(n).filter(|_| self.burned(n))?;
        def(skill).cast().then_some(skill)
    }

    /// The skill the scroll in slot `n` masters, if it's one they know and
    /// haven't mastered, and how far along it is.
    pub fn mastering(&self, n: usize) -> Option<(usize, Progress)> {
        let skill = self.teaches(n).filter(|_| !self.burned(n))?;
        let master = def(skill).master?;
        if self.times(skill) != 1 || !def(skill).cast() {
            return None;
        }
        let progress = Progress {
            ap: self.together(n, skill),
            needed: u32::from(master.points()),
            mastery: true,
        };
        Some((skill, progress))
    }

    /// Whether they've mastered `skill`.
    pub fn mastered(&self, skill: usize) -> bool {
        def(skill).cast() && self.times(skill) > 1
    }

    /// Whether `skill` has a star after its name for them: mastered, in its
    /// place or beside it. Card's is Card★, beside it, as Scan's is Scan★
    /// and Call's Call★.
    pub fn starred(&self, skill: usize) -> bool {
        let kind = def(skill).kind;
        matches!(
            kind,
            Kind::Star { own: false, .. }
                | Kind::Redeem { .. }
                | Kind::Reveal { .. }
                | Kind::Wake { .. }
        ) || self.mastered(skill)
            && !matches!(kind, Kind::Card | Kind::Scan | Kind::Call)
            && matches!(def(skill).master, Some(Master::Better { .. }))
    }

    /// A use of `skill` in battle took `hp` off a foe or healed it: towards
    /// mastering it, if a scroll of it is, its share of it.
    pub fn practise(&mut self, skill: usize, hp: u16) {
        let shares: [u32; MAX_SLOTS] = core::array::from_fn(|n| self.share(n));
        for (n, share) in shares.into_iter().enumerate() {
            if let (Some((s, progress)), Some(socketed)) = (self.mastering(n), &mut self.scrolls[n])
                && s == skill
            {
                // Rounded up: a catch counts 1, shared or not.
                let own = u32::from(socketed.ap) + (u32::from(hp) * share).div_ceil(100);
                socketed.ap = own.min(progress.needed) as u16;
            }
        }
    }

    /// What they've mastered, after a battle: skills by number, the scrolls
    /// mastered with gone, both if both were.
    pub fn master(&mut self) -> heapless::Vec<usize, MAX_SLOTS> {
        let mut mastered = heapless::Vec::new();
        for n in 0..MAX_SLOTS {
            if let Some((skill, progress)) = self.mastering(n)
                && progress.ap >= progress.needed
            {
                self.used_up(skill, n);
                self.learnt[skill] = 2;
                let _ = mastered.push(skill);
            }
        }
        mastered
    }

    /// The scroll or the tiles in slot `n`, learnt or mastered with, used up:
    /// for anything but a gain, the same in the other slot too.
    fn used_up(&mut self, skill: usize, n: usize) {
        let gain = matches!(def(skill).kind, Kind::Gain(..));
        for m in 0..MAX_SLOTS {
            if m == n || !gain && !self.burned(m) && self.teaches(m) == Some(skill) {
                (self.scrolls[m], self.laid[m]) = (None, None);
            }
        }
    }

    /// Their rank with `skill`, see `battle::NORMAL_RANK`: its own, or
    /// mastered, its master's if it has one.
    pub fn rank(&self, skill: usize) -> u8 {
        match def(skill).master {
            Some(Master::Better {
                rank: Some(rank), ..
            }) if self.mastered(skill) => rank,
            _ => def(skill).rank,
        }
    }

    /// AP the skill needs to be learnt now: a gain more each time, half as
    /// much again as the first.
    pub fn needed(&self, skill: usize) -> u32 {
        let learn = u32::from(def(skill).learn);
        match def(skill).kind {
            Kind::Gain(..) => learn * (2 + u32::from(self.learnt[skill])) / 2,
            _ => learn,
        }
    }

    /// The gain the scroll in slot `n` teaches, if it's a gain, and how
    /// much of it it gives so far: the gain by its progress.
    fn gain_so_far(&self, n: usize) -> Option<(Growth, u8)> {
        let (skill, progress) = self.learning(n)?;
        let Kind::Gain(growth, gain) = def(skill).kind else {
            return None;
        };
        Some((
            growth,
            progress.of(u32::from(gain)).min(u32::from(gain)) as u8,
        ))
    }

    /// Changes a stat by `delta`; HP and MP go with their max, and stay
    /// within it.
    fn bump(&mut self, growth: Growth, delta: i32) {
        let change = |n: u16| (i32::from(n) + delta).clamp(0, i32::from(u16::MAX)) as u16;
        match growth {
            Growth::MaxHp => {
                self.max_hp = change(self.max_hp).max(1);
                self.hp = change(self.hp).min(self.most_hp());
            }
            Growth::MaxMp => {
                self.max_mp = change(self.max_mp);
                self.mp = change(self.mp).min(self.most_mp());
            }
            Growth::Stat(Stat::Attack) => self.attack = change(self.attack),
            Growth::Stat(Stat::Defense) => self.defense = change(self.defense),
            Growth::Stat(Stat::Speed) => self.speed = change(self.speed),
            // Never a gain: it comes from accessories.
            Growth::Stat(Stat::Luck) => {}
        }
    }

    /// Sets the AP of the scroll in slot `n`, its gain so far with it.
    fn set_ap(&mut self, n: usize, ap: u16) {
        let Some(socketed) = &mut self.scrolls[n] else {
            return;
        };
        socketed.ap = ap;
        let had = socketed.gained;
        let Some((growth, gained)) = self.gain_so_far(n) else {
            return;
        };
        if let Some(socketed) = &mut self.scrolls[n] {
            socketed.gained = gained;
        }
        self.bump(growth, i32::from(gained) - i32::from(had));
    }

    /// The share of a battle's AP, or of a use's HP, for the scroll in
    /// slot `n`, in percent: all of it alone, less with the other slot
    /// learning or mastering too.
    fn share(&self, n: usize) -> u32 {
        let other = 1 - n.min(1);
        match self.learning(other).or(self.mastering(other)) {
            Some(_) => SHARED,
            None => 100,
        }
    }

    /// A battle's `ap` for the scrolls in their weapon: what they learnt,
    /// skills by number, the scrolls learnt from gone (both if both were).
    pub fn teach(&mut self, ap: u32) -> heapless::Vec<usize, MAX_SLOTS> {
        let shares: [u32; MAX_SLOTS] = core::array::from_fn(|n| self.share(n));
        for (n, share) in shares.into_iter().enumerate() {
            let Some((skill, _)) = self.learning(n) else {
                continue;
            };
            // Spells learn faster in what they're at home in.
            let lean = home(skill).map_or(0, |h| i32::from(self.affinity[h]));
            let ap = ap * (100 + u32::from(self.practice())) / 100;
            let gained = ap * self.ap_times() * share / 100 * (100 + lean).max(0) as u32 / 100;
            let own = self.scrolls[n].map_or(0, |s| u32::from(s.ap));
            self.set_ap(n, (own + gained).min(u32::from(u16::MAX)) as u16);
        }
        let mut learnt = heapless::Vec::new();
        for n in 0..MAX_SLOTS {
            let Some((skill, _)) = self.learning(n).filter(|(_, p)| p.ap >= p.needed) else {
                continue;
            };
            // Learnt: the whole gain for good, the scrolls used up.
            let had = self.scrolls[n].map_or(0, |s| i32::from(s.gained));
            let laid = self.laid(n).copied().filter(|_| own(skill));
            self.used_up(skill, n);
            match laid {
                Some(laid) => self.learn_own(laid),
                None => self.learnt[skill] = self.learnt[skill].saturating_add(1),
            }
            match def(base(skill)).kind {
                Kind::Gain(growth, gain) => self.bump(growth, i32::from(gain) - had),
                Kind::Spell(..)
                | Kind::Heal(_)
                | Kind::Mirror(_)
                | Kind::Sap(_)
                | Kind::Boost(_)
                | Kind::Call => self.lean_with(skill, AFFINITY_STEP),
                Kind::Tech(..)
                | Kind::Void(_)
                | Kind::Wild(..)
                | Kind::Steal
                | Kind::Drain(_)
                | Kind::Charge { .. }
                | Kind::Stance(_)
                | Kind::Recall { .. }
                | Kind::Mime { .. }
                | Kind::Cover
                | Kind::Forage
                | Kind::Scan
                | Kind::Card
                | Kind::Redeem { .. }
                | Kind::Reveal { .. }
                | Kind::Wake { .. }
                | Kind::Double { .. }
                | Kind::Star { .. } => {}
            }
            let _ = learnt.push(skill);
        }
        learnt
    }

    /// Moves their affinity `by` towards `element`, and as far away from
    /// the opposite one, within `defs::MAX_AFFINITY`.
    pub fn lean(&mut self, element: Spell, by: i8) {
        defs::lean(&mut self.affinity, element as usize, by);
    }

    /// Moves their affinity `by` towards what `skill` is cast in (for a
    /// mastered one, its plain one's): an element, or leaf magic, which has
    /// no opposite.
    pub fn lean_with(&mut self, skill: usize, by: i8) {
        let skill = match def(skill).kind {
            Kind::Star { of, .. } | Kind::Wake { of } => of,
            _ => skill,
        };
        if let Some(home) = def(skill).kind.leans() {
            defs::lean(&mut self.affinity, home, by);
        }
    }

    /// Whether the scroll in slot `n` is burned into their weapon: it
    /// never comes out.
    /// How many times a battle's AP their weapon's scrolls get: an AP x2
    /// or x3 Scroll burned into it.
    pub fn ap_times(&self) -> u32 {
        let burned = self.worn(Slot::Weapon).map_or(&[][..], |w| ITEMS[w].burned);
        burned
            .iter()
            .map(|&b| u32::from(ITEMS[usize::from(b)].ap_times))
            .product()
    }

    pub fn burned(&self, n: usize) -> bool {
        let burned = self.worn(Slot::Weapon).and_then(|w| ITEMS[w].burned.get(n));
        burned.is_some_and(|&b| self.scrolls[n].is_some_and(|s| s.scroll == b))
    }

    /// The same as an older save's read, when other scrolls may have been
    /// burned in, or none: one of theirs in the way moves to a free slot.
    pub(crate) fn burn_in_again(&mut self) {
        let burned = self.worn(Slot::Weapon).map_or(0, |w| ITEMS[w].burned.len());
        for n in 0..burned {
            let free = (burned..self.slots()).find(|&m| self.scrolls[m].is_none());
            if let (false, Some(free)) = (self.burned(n), free) {
                self.scrolls[free] = self.scrolls[n].take();
            }
        }
        self.burn_in();
    }

    /// Their weapon's burned scrolls in its first slots, as it's put on.
    pub(crate) fn burn_in(&mut self) {
        let Some(weapon) = self.worn(Slot::Weapon) else {
            return;
        };
        for (slot, &scroll) in self.scrolls.iter_mut().zip(ITEMS[weapon].burned) {
            *slot = Some(Socketed {
                scroll,
                ap: 0,
                gained: 0,
            });
        }
    }

    /// The curses of the dark scrolls in their weapon.
    fn curses(&self) -> impl Iterator<Item = Curse> + '_ {
        let scrolls = self.scrolls.iter().flatten();
        scrolls.filter_map(|s| ITEMS[usize::from(s.scroll)].curse)
    }

    /// With a Blood Scroll worn, how many times their MP a technique costs
    /// in HP.
    pub fn blood(&self) -> Option<u16> {
        self.curses().find_map(|c| match c {
            Curse::Blood(n) => Some(u16::from(n)),
            _ => None,
        })
    }

    /// With a Bane Scroll worn, one in how many of the HP their blows take
    /// comes back at them.
    pub fn recoil(&self) -> Option<u16> {
        self.curses().find_map(|c| match c {
            Curse::Recoil(n) => Some(u16::from(n)),
            _ => None,
        })
    }

    /// Whether the scroll in slot `n` of their weapon is a bad one: it was
    /// put in unknown, and won't come out till battles' AP have worked it loose.
    pub fn stuck(&self, n: usize) -> bool {
        self.scrolls[n].is_some_and(|s| ITEMS[usize::from(s.scroll)].bad.is_some())
    }

    /// Whether `scroll` may go in their weapon's free slot.
    pub fn takes(&self, scroll: usize) -> bool {
        self.keeps_out(scroll).is_none()
    }

    /// Why `scroll` may not go in their weapon's free slot: it's only for
    /// others, or a dark one in it keeps leaf scrolls out.
    pub fn keeps_out(&self, scroll: usize) -> Option<heapless::String<40>> {
        let mut why = heapless::String::new();
        let _ = match ITEMS[scroll].only {
            Some(only) if !ITEMS[scroll].fits(self) => only.told(&mut why, "use"),
            _ if leafy(crate::items::known(scroll)) && self.curses().next().is_some() => {
                write!(why, "Its dark scroll keeps leaf ones out.")
            }
            _ => return None,
        };
        Some(why)
    }

    /// Puts `scroll` in slot `n` (or nothing), taking out what was there,
    /// its progress lost, back into `inventory`. The same kind again does
    /// nothing, as does anything in a burned one's slot, or a bad one's. One
    /// that isn't known is what it is from then on.
    pub fn socket(&mut self, inventory: &mut [u8], n: usize, scroll: Option<usize>) {
        debug_assert!(scroll.is_none() || n < self.slots(), "no slot {n}");
        let had = self.scrolls[n].map(|s| usize::from(s.scroll));
        if had == scroll || self.burned(n) || self.stuck(n) {
            return;
        }
        if let Some(had) = had {
            self.give_back(inventory, n, had);
        }
        self.scrolls[n] = scroll.map(|scroll| {
            inventory[scroll] -= 1;
            Socketed {
                scroll: crate::items::known(scroll) as u16,
                ap: 0,
                gained: 0,
            }
        });
    }

    /// Whether an Empty Scroll's in their weapon, to catch a monster's skill with.
    pub fn catching(&self) -> bool {
        (0..MAX_SLOTS).any(|n| self.waiting(Slot::Weapon, n))
    }

    /// An Empty Scroll in their weapon turns into `scroll`, its tiles on that
    /// slot's board: the first they fit on, if nothing keeps it out of there.
    /// Whether there was one.
    pub fn catch(&mut self, scroll: usize) -> bool {
        let rows = ITEMS[scroll].tiles.len();
        let fits = |&n: &usize| {
            self.waiting(Slot::Weapon, n) && rows <= self.places(Slot::Weapon, n).len()
        };
        let Some(n) = (0..MAX_SLOTS).find(fits).filter(|_| self.takes(scroll)) else {
            return false;
        };
        self.scrolls[n] = Some(Socketed {
            scroll: scroll as u16,
            ap: 0,
            gained: 0,
        });
        true
    }

    /// Whether their accessory has a slot to purify a bad scroll in (the
    /// Lotus Charm's), or for bait.
    pub fn purifies(&self) -> bool {
        let open = |item: usize| usize::from(ITEMS[item].slots) > ITEMS[item].burned.len();
        self.worn(Slot::Accessory).is_some_and(open)
    }

    /// Puts bad scroll `scroll` in their charm's slot (or nothing), taking
    /// out what was there, its progress lost, back into `inventory`.
    pub fn purify(&mut self, inventory: &mut [u8], scroll: Option<usize>) {
        if let Some(had) = self.charm.take() {
            crate::items::add(inventory, had.scroll.into(), 1);
        }
        self.charm = scroll.map(|scroll| {
            inventory[scroll] -= 1;
            Socketed {
                scroll: scroll as u16,
                ap: 0,
                gained: 0,
            }
        });
    }

    /// The bad scroll in their charm, and how much is left of purifying
    /// it: AP left, of the AP learning what it purifies into takes.
    pub fn purifying(&self) -> Option<(usize, Progress)> {
        purifying(self.charm?)
    }

    /// The bad scroll stuck in slot `n` of their weapon, and how much is left
    /// till it comes loose: as much as purifying it takes.
    pub fn sticking(&self, n: usize) -> Option<(usize, Progress)> {
        purifying(self.scrolls[n]?)
    }

    /// A battle's `ap`, all of it, for the bad scroll in their charm: the
    /// scroll it purified into, the charm empty then, once it's had all
    /// it needs. Put it in the bag.
    pub fn cleanse(&mut self, ap: u32) -> Option<usize> {
        let bad = worn_down(&mut self.charm, ap)?;
        ITEMS[bad].purifies.map(usize::from)
    }

    /// The same for the bad scrolls stuck in their weapon: those that came
    /// loose, out of it and no better for it. Put them in the bag.
    pub fn loosen(&mut self, ap: u32) -> heapless::Vec<usize, MAX_SLOTS> {
        let slots = self.scrolls.iter_mut();
        slots.filter_map(|slot| worn_down(slot, ap)).collect()
    }

    /// Takes every scroll out of their weapon, back into `inventory`, a stuck
    /// one too; the burned ones stay with it.
    pub fn unsocket_all(&mut self, inventory: &mut [u8]) {
        for n in 0..MAX_SLOTS {
            if !self.burned(n)
                && let Some(had) = self.scrolls[n]
            {
                self.give_back(inventory, n, had.scroll.into());
            }
            self.scrolls[n] = None;
        }
    }

    /// Scroll `had`, or the tiles there are instead, back out of slot `n` into
    /// `inventory`, what it's had of AP lost.
    fn give_back(&mut self, inventory: &mut [u8], n: usize, had: usize) {
        self.set_ap(n, 0);
        match self.laid[n].take() {
            Some(laid) => laid.give_back(inventory),
            None => _ = crate::items::add(inventory, had, 1),
        }
    }

    /// Whether they have `skill` in full: learnt, or lent by their weapon,
    /// or Steal by what they wear.
    pub fn knows(&self, skill: usize) -> bool {
        self.times(skill) > 0
            || self.held(skill)
            || def(skill).kind == Kind::Steal && self.light_fingered()
    }

    /// Whether their weapon lends them `skill`.
    pub fn held(&self, skill: usize) -> bool {
        (0..MAX_SLOTS).any(|n| self.lent(n) == Some(skill))
    }

    /// Whether what they wear steals.
    fn light_fingered(&self) -> bool {
        self.passives().any(|p| p == defs::Passive::Steal)
    }

    /// How many goes they have at each thing they try to steal: one, two
    /// with `steal`, that skill, mastered, and one more by what they wear.
    pub fn goes(&self, steal: usize) -> u8 {
        self.learnt[steal].min(2) + u8::from(self.light_fingered())
    }

    /// The spells they can cast, learnt, lent by their weapon or being
    /// learnt (with how far along), cheapest first; see [`by_mp`].
    pub fn spells(&self) -> heapless::Vec<(usize, Option<Progress>), MOST_SPELLS> {
        let learnt = (0..SKILL_COUNT).filter(|&s| match SKILLS[s].kind {
            Kind::Star { of, own: false, .. }
            | Kind::Redeem { of }
            | Kind::Reveal { of }
            | Kind::Wake { of } => self.mastered(of),
            _ => def(s).cast() && self.knows(s),
        });
        let own = self.own().filter_map(Laid::skill);
        let mut spells: heapless::Vec<_, MOST_SPELLS> =
            learnt.chain(own).map(|s| (s, None)).collect();
        for n in 0..MAX_SLOTS {
            if let Some((skill, progress)) = self.learning(n)
                && def(skill).cast()
                && !spells.iter().any(|&(s, _)| s == skill)
            {
                let _ = spells.push((skill, Some(progress)));
            }
        }
        spells.sort_unstable_by_key(|&(s, _)| by_mp(s));
        spells
    }

    /// What using `skill` costs them, `progress` along: its MP, or with a
    /// Blood Scroll worn, a technique's in HP.
    pub fn price(&self, skill: usize, progress: Option<Progress>) -> Price {
        let mp = self.cost(skill, progress);
        match (def(skill).kind, self.blood()) {
            (Kind::Tech(..), Some(times)) => Price::Hp(mp.saturating_mul(times)),
            _ => Price::Mp(mp),
        }
    }

    /// Whether they can pay `price`: HP never to the last of it.
    pub fn affords(&self, price: Price) -> bool {
        match price {
            Price::Mp(mp) => self.mp >= mp,
            Price::Hp(hp) => self.hp > hp,
        }
    }

    /// Pays `price`.
    pub fn pay(&mut self, price: Price) {
        match price {
            Price::Mp(mp) => self.mp = self.mp.saturating_sub(mp),
            Price::Hp(hp) => self.hp = self.hp.saturating_sub(hp).max(1),
        }
    }

    /// What casting `skill` costs them, `progress` along if being learnt:
    /// twice its MP at first.
    pub fn cost(&self, skill: usize, progress: Option<Progress>) -> u16 {
        let mp = u32::from(def(skill).mp);
        match progress {
            Some(p) => (2 * mp - p.of(mp)) as u16,
            None => mp as u16,
        }
    }

    /// The scrolls in what they wear in `slot` that would lose what
    /// they've learnt, mastered or been purified, if it came off, and how
    /// far along: a weapon's, or a charm's.
    pub fn at_stake(&self, slot: Slot) -> impl Iterator<Item = (Shown, Progress)> + '_ {
        let weapon = (0..MAX_SLOTS).filter(move |&n| slot == Slot::Weapon && self.begun(n));
        let weapon = weapon.filter_map(|n| {
            let (_, progress) = self.learning(n).or(self.mastering(n))?;
            Some((self.shown(n)?, progress))
        });
        let begun = slot == Slot::Accessory && self.charm.is_some_and(|c| c.ap > 0);
        let charm = self.purifying().filter(|_| begun);
        let charm =
            charm.map(|(bad, left)| ((ITEMS[bad].icon, Name::Given(ITEMS[bad].name)), left));
        weapon.chain(charm)
    }

    /// How what's in slot `n` is shown.
    pub fn shown(&self, n: usize) -> Option<Shown> {
        let scroll = &ITEMS[usize::from(self.scrolls[n]?.scroll)];
        Some(match self.laid(n) {
            Some(laid) => laid.shown(Slot::Weapon),
            None => (scroll.icon, Name::Given(scroll.name)),
        })
    }

    /// Whether the scroll in slot `n` has learnt or mastered anything yet
    /// itself, to lose if it came out.
    pub fn begun(&self, n: usize) -> bool {
        self.learning(n).or(self.mastering(n)).is_some()
            && self.scrolls[n].is_some_and(|s| s.ap > 0)
    }

    /// How strong casting `skill` is for them: half at first; up to twice
    /// as strong in an element they're at home in, down to half in one
    /// they aren't.
    pub fn power(&self, skill: usize, progress: Option<Progress>) -> u16 {
        // One out of tiles: so much stronger or weaker than what it is at heart.
        if own(skill) {
            let plain = u32::from(self.power(base(skill), progress));
            return ((plain * strength(skill) + 50) / 100).max(1) as u16;
        }
        let base = match def(skill).kind {
            // As strong as its plain one, or stronger.
            Kind::Star { of, power, .. } => {
                let plain = u32::from(self.power(of, None));
                return (plain * u32::from(power) / 100).max(1) as u16;
            }
            Kind::Spell(_, n)
            | Kind::Void(n)
            | Kind::Heal(n)
            | Kind::Tech(n, _)
            | Kind::Sap(n)
            | Kind::Drain(n)
            | Kind::Stance(n)
            | Kind::Charge { hit: n, .. } => n,
            Kind::Double { hit: n, .. } | Kind::Gain(_, n) => n,
            Kind::Steal
            | Kind::Scan
            | Kind::Card
            | Kind::Call
            | Kind::Redeem { .. }
            | Kind::Reveal { .. }
            | Kind::Wake { .. }
            | Kind::Recall { .. }
            | Kind::Mime { .. }
            | Kind::Cover
            | Kind::Wild(..)
            | Kind::Forage => 100,
            // How long it lasts: no longer for who's at home in it.
            Kind::Boost(_) => return 100,
            Kind::Mirror(turns) => turns.into(),
        };
        let base = u32::from(base);
        let learnt = match progress {
            Some(p) => (base + p.of(base)) / 2,
            None => base,
        };
        let lean = home(skill).map_or(0, |h| i32::from(self.affinity[h]));
        let scale = if lean > 0 { 100 + 2 * lean } else { 100 + lean };
        // Mastered in its place, stronger still.
        let scale = match def(skill).master {
            Some(Master::Better { power, .. }) if self.mastered(skill) => {
                scale * i32::from(power) / 100
            }
            _ => scale,
        };
        (learnt as i32 * scale / 100).max(1) as u16
    }
}

/// What `skill` is as strong by, by its place in `Stats::affinity`: its
/// element (ice for Sap), or for healing, boosts and Call, leaf magic.
fn home(skill: usize) -> Option<usize> {
    match def(base(skill)).kind {
        Kind::Spell(spell, _) => Some(spell as usize),
        Kind::Heal(_) | Kind::Boost(_) | Kind::Call => Some(LEAF),
        Kind::Sap(_) => Some(Spell::Ice as usize),
        _ => None,
    }
}

/// What `who` of the `party` did moves them `by` towards what's at `home` in
/// `Stats::affinity`, and the others half as far.
pub fn sway(party: &mut [Stats], who: usize, home: usize, by: i8) {
    for (m, stats) in party.iter_mut().enumerate() {
        let by = if m == who { by } else { by / 2 };
        defs::lean(&mut stats.affinity, home, by);
    }
}

/// What they're most at home in, if above none, all of them on a tie: by
/// place in `Stats::affinity`, elements then leaf.
pub fn leaning(stats: &Stats) -> impl Iterator<Item = usize> + '_ {
    let most = stats.affinity.iter().copied().max().unwrap_or(0);
    (0..stats.affinity.len()).filter(move |&h| most > 0 && stats.affinity[h] == most)
}

/// The icon of what's at place `home` in `Stats::affinity`: that of the
/// scroll teaching its spell, Care's for leaf.
pub fn home_icon(home: usize) -> &'static Sheet {
    let skill = (0..SKILL_COUNT).find(|&s| self::home(s) == Some(home));
    ITEMS[skill.map_or(0, scroll_of)].icon
}

/// Whether `scroll` is a leaf one, by its look: Care's, as leaf magic's
/// is shown (Life's too, say).
pub fn leafy(scroll: usize) -> bool {
    taught(scroll).is_some() && *ITEMS[scroll].icon == *home_icon(LEAF)
}

/// The scroll that teaches `skill`, for its icon.
pub fn scroll_of(skill: usize) -> usize {
    let skill = base(skill);
    // A double's: its element's; a mastered one's, its plain one's. None
    // teaches Drain: it looks like Sap, which draws something out too; nor
    // Mime: like a Mirror, giving back what's done.
    match def(skill).kind {
        Kind::Double { spell, .. } => return scroll_of(spell),
        Kind::Star { of, .. }
        | Kind::Redeem { of }
        | Kind::Reveal { of }
        | Kind::Wake { of }
        | Kind::Recall { of } => {
            return scroll_of(of);
        }
        Kind::Drain(_) => {
            let sap = (0..SKILL_COUNT).find(|&s| matches!(SKILLS[s].kind, Kind::Sap(_)));
            return sap.map_or(0, scroll_of);
        }
        Kind::Mime { .. } => {
            let mirror = (0..SKILL_COUNT).find(|&s| matches!(SKILLS[s].kind, Kind::Mirror(_)));
            return mirror.map_or(0, scroll_of);
        }
        _ => {}
    }
    let first = |of: &dyn Fn(usize) -> bool| (0..ITEMS.len()).find(|&i| taught(i).is_some_and(of));
    // Monsters' own have none: a spell's, its element's; a technique's, a
    // written one.
    let alike = |s: usize| match (def(s).kind, def(skill).kind) {
        (Kind::Spell(a, _), Kind::Spell(b, _)) => a == b,
        _ => s == skill,
    };
    // Only out of tiles: its element's.
    let root = SKILLS[skill].written.map(|written| written.root);
    let plain = |s: usize| {
        let written = SKILLS[s].written;
        written.is_some_and(|w| Some(w.root) == root && w.ways == Default::default())
    };
    first(&|s| s == skill)
        .or_else(|| first(&plain))
        .or_else(|| first(&alike))
        .or_else(|| first(&|s| matches!(SKILLS[s].kind, Kind::Tech(..))))
        .unwrap_or(0)
}

/// Whether `skill` is cast at the party: healing, a Mirror, or what someone
/// does for the others.
pub fn on_party(skill: usize) -> bool {
    heals(skill)
        || at_all(skill)
        || matches!(
            def(skill).kind,
            Kind::Mirror(_)
                | Kind::Boost(_)
                | Kind::Stance(_)
                | Kind::Recall { .. }
                | Kind::Cover
                | Kind::Forage
        )
}

/// What `skill` does, if it's a double technique.
pub fn duet(skill: usize) -> Option<Duet> {
    let Kind::Double { tech, spell, .. } = def(skill).kind else {
        return None;
    };
    Duet::of(def(tech).kind, def(spell).kind)
}

/// Whether `skill` is a double technique healing the party, in battle.
pub fn mends(skill: usize) -> bool {
    duet(skill) == Some(Duet::Heal)
}

/// How much double `skill` does, done with party member `m`: the damage of
/// its spells, or the HP of its healing, as those giving them cast them; or
/// so many in a hundred of a plain attack, or of the doer's.
pub fn duet_power(party: &[Stats], m: usize, skill: usize, with: Option<usize>) -> Option<u16> {
    let Kind::Double { hit, tech, spell } = def(skill).kind else {
        return None;
    };
    let (doer, giver) = pair(party, m, skill, with)?;
    let (one, other) = (
        party[doer].power(tech, None),
        party[giver].power(spell, None),
    );
    let of = match duet(skill)? {
        Duet::Element(..) | Duet::Hurry => return Some(hit),
        Duet::Heal | Duet::Bounce(_) => other,
        Duet::Wind => one,
        Duet::Steam(_) => one + other,
    };
    Some((u32::from(of) * u32::from(hit) / 100).max(1) as u16)
}

/// Whether `skill` heals: one of the party, or mastered, everyone.
pub fn heals(skill: usize) -> bool {
    match def(skill).kind {
        Kind::Heal(_) => true,
        Kind::Star { of, .. } => matches!(def(of).kind, Kind::Heal(_)),
        _ => false,
    }
}

/// Whether `skill` heals everyone.
pub fn heals_all(skill: usize) -> bool {
    mends(skill)
        || heals(skill)
            && matches!(
                def(skill).kind,
                Kind::Star {
                    spread: Spread::All,
                    ..
                }
            )
}

/// Whether `skill` is at the whole party.
pub fn at_all(skill: usize) -> bool {
    heals_all(skill)
        || duet(skill).is_some_and(Duet::helps)
        || matches!(def(skill).kind, Kind::Star { of, .. } if on_party(of))
}

/// Who does double technique `skill` with party member `m`: the one doing
/// its technique and the one giving its element, `m` and another standing,
/// each knowing theirs; that other `with`, if given, else the first who
/// can.
pub fn pair(
    party: &[Stats],
    m: usize,
    skill: usize,
    with: Option<usize>,
) -> Option<(usize, usize)> {
    let Kind::Double { tech, spell, .. } = def(skill).kind else {
        return None;
    };
    let knows = |who: usize, s: usize| party[who].hp > 0 && party[who].at_heart(s);
    let others = (0..party.len()).filter(|&p| p != m && with.is_none_or(|w| w == p));
    others.into_iter().find_map(|p| {
        if knows(m, tech) && knows(p, spell) {
            Some((m, p))
        } else if knows(p, tech) && knows(m, spell) {
            Some((p, m))
        } else {
            None
        }
    })
}

/// Those who can do double technique `skill` with party member `m`, each
/// a way of doing it.
pub fn partners(party: &[Stats], m: usize, skill: usize) -> impl Iterator<Item = usize> + '_ {
    (0..party.len()).filter(move |&p| p != m && pair(party, m, skill, Some(p)).is_some())
}

/// What double technique `skill` costs party member `m`, who does it with
/// them (`with`, if given) and what it costs them: the price of what each
/// does, see [`Stats::price`].
pub fn shares(
    party: &[Stats],
    m: usize,
    skill: usize,
    with: Option<usize>,
) -> Option<(Price, usize, Price)> {
    let (doer, giver) = pair(party, m, skill, with)?;
    let Kind::Double { tech, spell, .. } = def(skill).kind else {
        return None;
    };
    let (tech, spell) = (
        party[doer].price(tech, None),
        party[giver].price(spell, None),
    );
    Some(match doer == m {
        true => (tech, giver, spell),
        false => (spell, doer, tech),
    })
}

/// The chance in a hundred that a spell being learnt, `progress` along,
/// works; a learnt one always does.
pub fn success(progress: Option<Progress>) -> u32 {
    match progress {
        Some(p) => FIRST_SUCCESS + p.of(100 - FIRST_SUCCESS),
        None => 100,
    }
}
