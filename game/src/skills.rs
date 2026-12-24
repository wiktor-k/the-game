//! Skills (defined in `skills.lisp`), learnt from scrolls in a weapon's
//! slots: spells to cast in battle, and stat gains for good. Battles won
//! teach the scrolls their monsters' AP; once one has had what its skill
//! needs, the character knows it and the scroll crumbles away.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    assets::{ITEMS, SKILL_COUNT, SKILLS, Sheet},
    items::{Boost, Curse, Growth, Slot, Spell, Stat, Stats},
    ui::{self, CHAR, GREY},
};

/// A skill, from `skills.lisp`.
pub struct SkillDef {
    pub name: &'static str,
    pub kind: Kind,
    /// MP to cast it, once learnt.
    pub mp: u16,
    /// AP to learn it.
    pub learn: u16,
    pub about: &'static str,
    /// How long until the caster's next turn, in thirds of their usual
    /// wait, see `battle::NORMAL_RANK`.
    pub rank: u8,
    /// How it's mastered, and what for.
    pub master: Option<Master>,
    /// How it plays out in battle, see `anims.lisp`; `None` for what isn't
    /// there.
    pub anim: Option<usize>,
}

/// Mastering a skill, as in Tales of Phantasia: a scroll of a skill known
/// already, in a weapon's slot, counts the HP its uses take off foes or
/// heal in battle; at `points` it's mastered, a star after its name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Master {
    /// In its place, so many in a hundred as strong, and its rank.
    Better {
        points: u16,
        power: u16,
        rank: Option<u8>,
    },
    /// Beside it, reaching more for its own MP.
    Beside {
        points: u16,
        spread: Spread,
        mp: u16,
    },
}

/// Whom a mastered skill beside its plain one reaches.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spread {
    /// Every foe round the one aimed at.
    Zone,
    /// Every foe on the line from the caster through the one aimed at.
    Line,
    /// Every foe, or for healing, the whole party.
    All,
}

impl Master {
    /// What mastering it takes: HP its uses take off foes or heal.
    pub fn points(self) -> u16 {
        match self {
            Master::Better { points, .. } | Master::Beside { points, .. } => points,
        }
    }
}

/// What a skill does, with its numbers once learnt.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// So much damage to one foe.
    Spell(Spell, u16),
    /// So much HP to one of the party.
    Heal(u16),
    /// So much more of a stat, for good, each time it's learnt.
    Gain(Growth, u16),
    /// So much MP drawn out of a foe for the caster, as monsters sap the
    /// party's. Ice magic.
    Sap(u16),
    /// A dish's boost for one of the party, for its turns.
    Boost(Boost),
    /// A technique: a strike, so many in a hundred of a plain attack's
    /// damage, each foe's defense counting; no element. At one foe, or more
    /// in a line or a zone, by how it's done.
    Tech(u16, Reach),
    /// A barrier on one of the party for so many of their turns: spells cast
    /// at them bounce back to the caster. Ice magic.
    Mirror(u8),
    /// Taking an item a foe has: Steal.
    Steal,
    /// Seeing into a foe: its HP, elements, what it has; on the map, into
    /// someone's mind. Scan.
    Scan,
    /// Turning a foe into its card, the weaker the likelier: Card.
    Card,
    /// Card skill `of` mastered, beside it: a card redeemed for its two
    /// items (Card★). Never learnt: there once `of` is mastered.
    Redeem { of: usize },
    /// Scan skill `of` mastered, beside it: on the map, what's hidden
    /// around revealed (Scan★). Never learnt: there once `of` is mastered.
    Reveal { of: usize },
    /// A double technique, as in Chrono Trigger: one does technique `tech`
    /// and another gives it spell `spell`'s element, `hit` in a hundred of
    /// a plain attack's damage. Never learnt: there whenever both know
    /// theirs, see [`pair`].
    Double { hit: u16, tech: usize, spell: usize },
    /// Spell `of` mastered, beside it: the same, reaching more, for its
    /// own MP. Never learnt: there once `of` is mastered.
    /// Mastered beside skill `of`, reaching more, `power` in a hundred as
    /// strong.
    Star {
        of: usize,
        spread: Spread,
        power: u16,
    },
}

/// How a technique is done, and so whom it reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// One foe, stepped up to.
    One,
    /// A line from the user through the foe aimed at and on: dashed along,
    /// cutting each.
    Dash,
    /// The same line, a stone skipping from foe to foe.
    Stone,
    /// A zone round the foe aimed at: a shuriken spinning round it.
    Shuriken,
    /// The same zone: the user spins through it.
    Spin,
}

impl Reach {
    /// Whether it reaches a line of foes.
    pub fn line(self) -> bool {
        matches!(self, Reach::Dash | Reach::Stone)
    }

    /// Whether it reaches a zone of foes.
    pub fn zone(self) -> bool {
        matches!(self, Reach::Shuriken | Reach::Spin)
    }
}

impl SkillDef {
    /// Whether it's cast, a spell or healing, not a gain.
    pub fn cast(&self) -> bool {
        !matches!(
            self.kind,
            Kind::Gain(..)
                | Kind::Double { .. }
                | Kind::Star { .. }
                | Kind::Redeem { .. }
                | Kind::Reveal { .. }
        )
    }

    /// The element it moves and draws on, if any.
    pub fn element(&self) -> Option<Spell> {
        match self.kind {
            Kind::Spell(spell, _) => Some(spell),
            Kind::Mirror(_) | Kind::Sap(_) => Some(Spell::Ice),
            _ => None,
        }
    }
}

/// Most scrolls a weapon holds.
pub const MAX_SLOTS: usize = 2;

/// A scroll in a weapon's slot, the AP it has had, and for a gain how much
/// of it they have from it so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Socketed {
    pub scroll: u16,
    pub ap: u16,
    pub gained: u8,
}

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
/// from the opposite one, and casting it; and how far it goes.
const AFFINITY_STEP: i8 = 10;
pub const CAST_STEP: i8 = 1;
const MAX_AFFINITY: i8 = 50;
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
    clean.map_or(1, |skill| u32::from(SKILLS[skill].learn))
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
    (SKILLS[skill].mp, skill)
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
        if SKILLS[skill].cast() && self.learnt[skill] > 0 || self.burned(n) {
            return None;
        }
        let progress = Progress {
            ap: self.together(n, skill),
            needed: self.needed(skill),
            mastery: false,
        };
        Some((skill, progress))
    }

    /// The skill the scroll in slot `n` teaches, if any.
    fn teaches(&self, n: usize) -> Option<usize> {
        taught(usize::from(self.scrolls[n]?.scroll))
    }

    /// How far along the scroll in slot `n` is with `skill`: with the same
    /// in the other slot, both together; a gain alone, each scroll of one
    /// learning a gain of its own.
    fn together(&self, n: usize, skill: usize) -> u32 {
        let own = |m: usize| self.scrolls[m].map_or(0, |s| u32::from(s.ap));
        match SKILLS[skill].kind {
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
        SKILLS[skill].cast().then_some(skill)
    }

    /// The skill the scroll in slot `n` masters, if it's one they know and
    /// haven't mastered, and how far along it is.
    pub fn mastering(&self, n: usize) -> Option<(usize, Progress)> {
        let skill = self.teaches(n).filter(|_| !self.burned(n))?;
        let master = SKILLS[skill].master?;
        if self.learnt[skill] != 1 || !SKILLS[skill].cast() {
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
        SKILLS[skill].cast() && self.learnt[skill] > 1
    }

    /// Whether `skill` has a star after its name for them: mastered, in its
    /// place or beside it. Card's is Card★, beside it, as Scan's is Scan★.
    pub fn starred(&self, skill: usize) -> bool {
        let kind = SKILLS[skill].kind;
        matches!(
            kind,
            Kind::Star { .. } | Kind::Redeem { .. } | Kind::Reveal { .. }
        ) || self.mastered(skill)
            && !matches!(kind, Kind::Card | Kind::Scan)
            && matches!(SKILLS[skill].master, Some(Master::Better { .. }))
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

    /// The scroll in slot `n`, learnt or mastered with, used up: for
    /// anything but a gain, the same in the other slot too.
    fn used_up(&mut self, skill: usize, n: usize) {
        let gain = matches!(SKILLS[skill].kind, Kind::Gain(..));
        for m in 0..MAX_SLOTS {
            if m == n || !gain && !self.burned(m) && self.teaches(m) == Some(skill) {
                self.scrolls[m] = None;
            }
        }
    }

    /// Their rank with `skill`, see `battle::NORMAL_RANK`: its own, or
    /// mastered, its master's if it has one.
    pub fn rank(&self, skill: usize) -> u8 {
        match SKILLS[skill].master {
            Some(Master::Better {
                rank: Some(rank), ..
            }) if self.mastered(skill) => rank,
            _ => SKILLS[skill].rank,
        }
    }

    /// AP the skill needs to be learnt now: a gain more each time, half as
    /// much again as the first.
    pub fn needed(&self, skill: usize) -> u32 {
        let learn = u32::from(SKILLS[skill].learn);
        match SKILLS[skill].kind {
            Kind::Gain(..) => learn * (2 + u32::from(self.learnt[skill])) / 2,
            _ => learn,
        }
    }

    /// The gain the scroll in slot `n` teaches, if it's a gain, and how
    /// much of it it gives so far: the gain by its progress.
    fn gain_so_far(&self, n: usize) -> Option<(Growth, u8)> {
        let (skill, progress) = self.learning(n)?;
        let Kind::Gain(growth, gain) = SKILLS[skill].kind else {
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
            self.used_up(skill, n);
            self.learnt[skill] = self.learnt[skill].saturating_add(1);
            match SKILLS[skill].kind {
                Kind::Gain(growth, gain) => self.bump(growth, i32::from(gain) - had),
                Kind::Spell(..)
                | Kind::Heal(_)
                | Kind::Mirror(_)
                | Kind::Sap(_)
                | Kind::Boost(_) => self.lean_with(skill, AFFINITY_STEP),
                Kind::Tech(..)
                | Kind::Steal
                | Kind::Scan
                | Kind::Card
                | Kind::Redeem { .. }
                | Kind::Reveal { .. }
                | Kind::Double { .. }
                | Kind::Star { .. } => {}
            }
            let _ = learnt.push(skill);
        }
        learnt
    }

    /// Moves their affinity `by` towards `element`, and as far away from
    /// the opposite one, within `MAX_AFFINITY`.
    pub fn lean(&mut self, element: Spell, by: i8) {
        self.lean_home(element as usize, by);
        self.lean_home(element.opposite() as usize, -by);
    }

    /// Moves their affinity `by` towards what `skill` is cast in (for a
    /// mastered one, its plain one's): an element, or leaf magic, which has
    /// no opposite.
    pub fn lean_with(&mut self, skill: usize, by: i8) {
        let skill = match SKILLS[skill].kind {
            Kind::Star { of, .. } => of,
            _ => skill,
        };
        match SKILLS[skill].kind {
            Kind::Spell(spell, _) => self.lean(spell, by),
            Kind::Mirror(_) | Kind::Sap(_) => self.lean(Spell::Ice, by),
            Kind::Heal(_) | Kind::Boost(_) => self.lean_home(LEAF, by),
            _ => {}
        }
    }

    fn lean_home(&mut self, home: usize, by: i8) {
        let a = &mut self.affinity[home];
        *a = (*a + by).clamp(-MAX_AFFINITY, MAX_AFFINITY);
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

    /// Whether `scroll` may go in their weapon's free slot: a dark one in it
    /// keeps leaf scrolls out.
    pub fn takes(&self, scroll: usize) -> bool {
        !leafy(scroll) || self.curses().next().is_none()
    }

    /// Puts `scroll` in slot `n` (or nothing), taking out what was there,
    /// its progress lost, back into `inventory`. The same kind again does
    /// nothing, as does anything in a burned one's slot.
    pub fn socket(&mut self, inventory: &mut [u8], n: usize, scroll: Option<usize>) {
        debug_assert!(scroll.is_none() || n < self.slots(), "no slot {n}");
        let had = self.scrolls[n].map(|s| usize::from(s.scroll));
        if had == scroll || self.burned(n) {
            return;
        }
        if let Some(had) = had {
            self.set_ap(n, 0);
            crate::items::add(&mut inventory[had], 1);
        }
        self.scrolls[n] = scroll.map(|scroll| {
            inventory[scroll] -= 1;
            Socketed {
                scroll: scroll as u16,
                ap: 0,
                gained: 0,
            }
        });
    }

    /// Whether the Empty Scroll is in their accessory's slot, to catch a
    /// monster's skill with.
    pub fn catching(&self) -> bool {
        self.charm
            .is_some_and(|c| ITEMS[usize::from(c.scroll)].empty)
    }

    /// Whether their accessory has a slot to purify a bad scroll in (the
    /// Lotus Charm's), or for the Empty Scroll.
    pub fn purifies(&self) -> bool {
        let open = |item: usize| usize::from(ITEMS[item].slots) > ITEMS[item].burned.len();
        self.worn(Slot::Accessory).is_some_and(open)
    }

    /// Puts bad scroll `scroll` in their charm's slot (or nothing), taking
    /// out what was there, its progress lost, back into `inventory`.
    pub fn purify(&mut self, inventory: &mut [u8], scroll: Option<usize>) {
        if let Some(had) = self.charm.take() {
            crate::items::add(&mut inventory[usize::from(had.scroll)], 1);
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
        let charm = self.charm?;
        let scroll = usize::from(charm.scroll);
        ITEMS[scroll].bad?;
        let needed = purify_needed(scroll);
        let left = needed.saturating_sub(u32::from(charm.ap));
        Some((
            scroll,
            Progress {
                ap: left,
                needed,
                mastery: false,
            },
        ))
    }

    /// A battle's `ap`, all of it, for the bad scroll in their charm: the
    /// scroll it purified into, the charm empty then, once it's had all
    /// it needs. Put it in the bag.
    pub fn cleanse(&mut self, ap: u32) -> Option<usize> {
        let charm = self
            .charm
            .as_mut()
            .filter(|c| ITEMS[usize::from(c.scroll)].bad.is_some())?;
        charm.ap = (u32::from(charm.ap) + ap).min(u32::from(u16::MAX)) as u16;
        let scroll = usize::from(charm.scroll);
        if u32::from(charm.ap) < purify_needed(scroll) {
            return None;
        }
        self.charm = None;
        ITEMS[scroll].purifies.map(usize::from)
    }

    /// Takes every scroll out of their weapon, back into `inventory`; the
    /// burned ones stay with it.
    pub fn unsocket_all(&mut self, inventory: &mut [u8]) {
        for n in 0..MAX_SLOTS {
            if self.burned(n) {
                self.scrolls[n] = None;
            }
            self.socket(inventory, n, None);
        }
    }

    /// The spells they can cast, learnt, lent by their weapon or being
    /// learnt (with how far along), cheapest first; see [`by_mp`].
    pub fn spells(&self) -> heapless::Vec<(usize, Option<Progress>), { SKILL_COUNT + MAX_SLOTS }> {
        let lent = |s: usize| (0..MAX_SLOTS).any(|n| self.lent(n) == Some(s));
        let learnt = (0..SKILL_COUNT).filter(|&s| match SKILLS[s].kind {
            Kind::Star { of, .. } | Kind::Redeem { of } | Kind::Reveal { of } => self.mastered(of),
            _ => SKILLS[s].cast() && (self.learnt[s] > 0 || lent(s)),
        });
        let mut spells: heapless::Vec<_, { SKILL_COUNT + MAX_SLOTS }> =
            learnt.map(|s| (s, None)).collect();
        for n in 0..MAX_SLOTS {
            if let Some((skill, progress)) = self.learning(n)
                && SKILLS[skill].cast()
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
        match (SKILLS[skill].kind, self.blood()) {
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
        let mp = u32::from(SKILLS[skill].mp);
        match progress {
            Some(p) => (2 * mp - p.of(mp)) as u16,
            None => mp as u16,
        }
    }

    /// The scrolls in what they wear in `slot` that would lose what
    /// they've learnt, mastered or been purified, if it came off, and how
    /// far along: a weapon's, or a charm's.
    pub fn at_stake(&self, slot: Slot) -> impl Iterator<Item = (usize, Progress)> + '_ {
        let weapon = (0..MAX_SLOTS).filter(move |&n| slot == Slot::Weapon && self.begun(n));
        let weapon = weapon.filter_map(|n| {
            let (_, progress) = self.learning(n).or(self.mastering(n))?;
            Some((usize::from(self.scrolls[n]?.scroll), progress))
        });
        let begun = slot == Slot::Accessory && self.charm.is_some_and(|c| c.ap > 0);
        weapon.chain(self.purifying().filter(|_| begun))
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
        let base = match SKILLS[skill].kind {
            // As strong as its plain one, or stronger.
            Kind::Star { of, power, .. } => {
                let plain = u32::from(self.power(of, None));
                return (plain * u32::from(power) / 100).max(1) as u16;
            }
            Kind::Spell(_, n) | Kind::Heal(n) | Kind::Tech(n, _) | Kind::Sap(n) => n,
            Kind::Double { hit: n, .. } | Kind::Gain(_, n) => n,
            Kind::Steal
            | Kind::Scan
            | Kind::Card
            | Kind::Redeem { .. }
            | Kind::Reveal { .. }
            | Kind::Boost(_) => 100,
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
        let scale = match SKILLS[skill].master {
            Some(Master::Better { power, .. }) if self.mastered(skill) => {
                scale * i32::from(power) / 100
            }
            _ => scale,
        };
        (learnt as i32 * scale / 100).max(1) as u16
    }
}

/// Where leaf magic's affinity is kept, after the elements'.
pub const LEAF: usize = 4;

/// What `skill` is cast in, by its place in `Stats::affinity`: its
/// element (ice for Sap), or for healing and boosts, leaf magic.
fn home(skill: usize) -> Option<usize> {
    match SKILLS[skill].kind {
        Kind::Spell(spell, _) => Some(spell as usize),
        Kind::Heal(_) | Kind::Boost(_) => Some(LEAF),
        Kind::Sap(_) => Some(Spell::Ice as usize),
        _ => None,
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
    // A double's: its element's; a mastered one's, its plain one's.
    match SKILLS[skill].kind {
        Kind::Double { spell, .. } => return scroll_of(spell),
        Kind::Star { of, .. } | Kind::Redeem { of } | Kind::Reveal { of } => return scroll_of(of),
        _ => {}
    }
    (0..ITEMS.len())
        .find(|&i| taught(i) == Some(skill))
        .unwrap_or(0)
}

/// Whether `skill` is cast at one of the party: healing, or a Mirror.
pub fn on_party(skill: usize) -> bool {
    heals(skill) || mends(skill) || matches!(SKILLS[skill].kind, Kind::Mirror(_) | Kind::Boost(_))
}

/// Whether `skill` is a double technique healing the party, in battle.
pub fn mends(skill: usize) -> bool {
    matches!(SKILLS[skill].kind, Kind::Double { spell, .. } if matches!(SKILLS[spell].kind, Kind::Heal(_)))
}

/// What healing double `skill` heals each of the party by, done with
/// party member `m`: its `(heal n)` in a hundred of what its healing
/// heals as the one giving it casts it.
pub fn mend_hp(party: &[Stats], m: usize, skill: usize, with: Option<usize>) -> Option<u16> {
    let (Kind::Double { hit, spell, .. }, Some((_, giver))) =
        (SKILLS[skill].kind, pair(party, m, skill, with))
    else {
        return None;
    };
    let plain = u32::from(party[giver].power(spell, None));
    Some((plain * u32::from(hit) / 100).max(1) as u16)
}

/// Whether `skill` heals: one of the party, or mastered, everyone.
pub fn heals(skill: usize) -> bool {
    match SKILLS[skill].kind {
        Kind::Heal(_) => true,
        Kind::Star { of, .. } => matches!(SKILLS[of].kind, Kind::Heal(_)),
        _ => false,
    }
}

/// Whether `skill` heals everyone.
pub fn heals_all(skill: usize) -> bool {
    mends(skill)
        || heals(skill)
            && matches!(
                SKILLS[skill].kind,
                Kind::Star {
                    spread: Spread::All,
                    ..
                }
            )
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
    let Kind::Double { tech, spell, .. } = SKILLS[skill].kind else {
        return None;
    };
    let knows = |who: usize, s: usize| party[who].hp > 0 && party[who].learnt[s] > 0;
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
    let Kind::Double { tech, spell, .. } = SKILLS[skill].kind else {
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

/// A learning bar: light as far as learnt.
const BAR_FILL: Rgb565 = Rgb565::new(12, 50, 31);
const BAR_EMPTY: Rgb565 = Rgb565::new(1, 2, 4);
/// A skill that can be used right here.
pub const YELLOW: Rgb565 = Rgb565::new(31, 60, 8);

/// An icon in its own pixels, not shrunk: the middle 12×12 of `sheet`, at
/// `at`.
pub fn crisp<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    sheet: &Sheet,
    at: Point,
) -> Result<(), D::Error> {
    let size = sheet.size();
    let (w, h) = (size.width.min(12), size.height.min(12));
    let src = Rectangle::new(
        Point::new(
            ((size.width - w) / 2) as i32,
            ((size.height - h) / 2) as i32,
        ),
        Size::new(w, h),
    );
    let centred = Point::new(((12 - w) / 2) as i32, ((12 - h) / 2) as i32);
    sheet.draw(d, src, at + centred)
}

/// A skill's row from `left` to `right` at `y`: the icon of its scroll,
/// its name, `color`, or grey with a bar under it while being learnt, a
/// star after it if `starred`; and on the right, `after`, like "4 MP".
pub fn draw_row<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    (skill, progress, starred): (usize, Option<Progress>, bool),
    color: Rgb565,
    (left, right, y): (i32, i32, i32),
    after: [(&str, Rgb565); 2],
) -> Result<(), D::Error> {
    crisp(d, ITEMS[scroll_of(skill)].icon, Point::new(left, y))?;
    let name = SKILLS[skill].name;
    let at = Point::new(left + 14, y + 1);
    let [(first, first_color), (last, last_color)] = after;
    let x = right - last.len() as i32 * CHAR.width as i32;
    ui::text(d, last, Point::new(x, y + 1), last_color)?;
    ui::text_right(d, first, Point::new(x - 3, y + 1), first_color)?;
    // The name in what's left, scrolling if it doesn't fit.
    let room = (x - 3 - first.len() as i32 * CHAR.width as i32 - 2 - at.x).max(0) as u32;
    let room = room.saturating_sub(if starred { STAR_WIDTH } else { 0 });
    let ticks = ui::CLOCK.load(core::sync::atomic::Ordering::Relaxed);
    let width = (name.len() as u32 * CHAR.width).min(room);
    if starred {
        let shine = if color == GREY { GREY } else { YELLOW };
        star(d, at + Point::new(width as i32 + 1, 2), shine)?;
    }
    match progress {
        Some(p) => {
            ui::marquee(d, name, at, room, ticks, GREY)?;
            bar(d, at + Point::new(0, CHAR.height as i32), width, p)
        }
        None => ui::marquee(d, name, at, room, ticks, color),
    }
}

/// A learning bar `width` wide, yellow for mastering.
pub fn bar<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    width: u32,
    p: Progress,
) -> Result<(), D::Error> {
    d.fill_solid(&Rectangle::new(at, Size::new(width, 1)), BAR_EMPTY)?;
    let lit = (width * p.ap / p.needed.max(1)).min(width);
    let color = if p.mastery { YELLOW } else { BAR_FILL };
    d.fill_solid(&Rectangle::new(at, Size::new(lit, 1)), color)
}

/// Room for a star after a name.
const STAR_WIDTH: u32 = 7;

/// A mastered skill's star, 5×6 at `at`, in `color`.
pub fn star<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    const STAR: [&str; 6] = ["  #  ", "  #  ", "#####", " ### ", " # # ", "#   #"];
    for (y, row) in STAR.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|&(_, c)| c == b'#') {
            Pixel(at + Point::new(x as i32, y as i32), color).draw(d)?;
        }
    }
    Ok(())
}

/// A weapon's `count` slots, after its name at `at`: grey rings in the
/// middle of the line, filled where `filled` says a scroll is.
pub fn dots<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    count: usize,
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let color = GREY;
    const RING: [(i32, i32); 12] = [
        (1, 0),
        (2, 0),
        (3, 0),
        (0, 1),
        (4, 1),
        (0, 2),
        (4, 2),
        (0, 3),
        (4, 3),
        (1, 4),
        (2, 4),
        (3, 4),
    ];
    for n in 0..count {
        let at = at + Point::new(n as i32 * 7, 2);
        for (x, y) in RING {
            d.fill_solid(
                &Rectangle::new(at + Point::new(x, y), Size::new(1, 1)),
                color,
            )?;
        }
        if filled(n) {
            d.fill_solid(
                &Rectangle::new(at + Point::new(1, 1), Size::new(3, 3)),
                color,
            )?;
        }
    }
    Ok(())
}

/// An empty slot, as big as an icon: a hollow ring.
pub fn ring<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point) -> Result<(), D::Error> {
    let c = at + Point::new(5, 5);
    for (x, y) in [(-1, 3), (0, 3), (1, 3), (-2, 2), (2, 2)] {
        for (x, y) in [(x, y), (x, -y), (y, x), (-y, x)] {
            d.fill_solid(&Rectangle::new(c + Point::new(x, y), Size::new(1, 1)), GREY)?;
        }
    }
    Ok(())
}

/// The chance in a hundred that a spell being learnt, `progress` along,
/// works; a learnt one always does.
pub fn success(progress: Option<Progress>) -> u32 {
    match progress {
        Some(p) => FIRST_SUCCESS + p.of(100 - FIRST_SUCCESS),
        None => 100,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{ITEM_COUNT, ITEM_IDS, SKILL_IDS};

    fn item(id: &str) -> usize {
        ITEM_IDS.iter().position(|&i| i == id).unwrap()
    }

    fn skill(id: &str) -> usize {
        SKILL_IDS.iter().position(|&s| s == id).unwrap()
    }

    /// A hero with a two-slot weapon and these scrolls in it.
    fn hero(scrolls: &[&str]) -> (Stats, [u8; ITEM_COUNT]) {
        let mut stats = Stats::new(0);
        stats.gear[Slot::Weapon as usize] = Some(item("bo-staff") as u16);
        let mut inventory = [0; ITEM_COUNT];
        for (n, id) in scrolls.iter().enumerate() {
            inventory[item(id)] += 1;
            stats.socket(&mut inventory, n, Some(item(id)));
        }
        (stats, inventory)
    }

    /// The Night Fang: its Blood Scroll burned in, there only while worn;
    /// it won't come off, nor the scroll out; leaf scrolls stay out of the
    /// other slot; it gets no AP; techniques cost twice their MP in HP,
    /// never the last of it. Lifted, it goes in the bag, still cursed.
    #[test]
    fn the_study_tome_learns_twice_as_fast() {
        let mut inventory = [0; ITEM_COUNT];
        let (tome, sword, fire) = (item("study-tome"), item("sword"), item("fire-scroll"));
        let learnt = |weapon: usize, inventory: &mut [u8; ITEM_COUNT]| {
            let mut stats = Stats::new(0);
            (inventory[weapon], inventory[fire]) = (1, 1);
            stats.use_item(inventory, weapon);
            let slot = usize::from(stats.burned(0));
            stats.socket(inventory, slot, Some(fire));
            stats.teach(10);
            stats.scrolls[slot].map(|s| s.ap)
        };
        let plain = learnt(sword, &mut inventory).unwrap();
        assert!(plain > 0);
        assert_eq!(learnt(tome, &mut inventory), Some(2 * plain));
        // Burned in, teaching nothing, getting nothing.
        let mut stats = Stats::new(0);
        inventory[tome] = 1;
        stats.use_item(&mut inventory, tome);
        assert_eq!(stats.scrolls[0].map(|s| s.ap), Some(0));
        // Nothing to learn: never in a slot's picker.
        assert!(stats.learning(0).is_none() && taught(item("double-scroll")).is_none());
        let mut effect = heapless::String::<32>::new();
        ITEMS[item("double-scroll")].write_effect(&mut effect);
        assert_eq!(effect, "2x AP for the other slot");
    }

    #[test]
    fn the_night_fang() {
        let mut stats = Stats::new(0);
        let mut inventory = [0; ITEM_COUNT];
        let (fang, blood) = (item("night-fang"), item("blood-scroll"));
        inventory[fang] = 1;
        assert_eq!(
            stats.use_item(&mut inventory, fang).as_str(),
            "It won't let go of Hero!"
        );
        assert_eq!(stats.worn(Slot::Weapon), Some(fang));
        assert!(stats.burned(0) && !stats.burned(1));
        assert_eq!(stats.scrolls[0].map(|s| usize::from(s.scroll)), Some(blood));
        // Stuck.
        assert!(!stats.unequip(&mut inventory, Slot::Weapon));
        inventory[item("katana")] = 1;
        let message = stats.use_item(&mut inventory, item("katana"));
        assert_eq!(message.as_str(), "It won't come off!");
        assert_eq!(
            (stats.worn(Slot::Weapon), inventory[item("katana")]),
            (Some(fang), 1)
        );
        let fire = item("fire-scroll");
        inventory[fire] = 1;
        stats.socket(&mut inventory, 0, Some(fire));
        assert_eq!(stats.scrolls[0].map(|s| usize::from(s.scroll)), Some(blood));
        // No leaf in the other slot, by its look; anything else.
        for leaf in ["heal-scroll", "life-scroll"] {
            assert!(!stats.takes(item(leaf)), "{leaf}");
        }
        assert!(stats.takes(fire) && stats.takes(item("mind-scroll")));
        stats.socket(&mut inventory, 1, Some(fire));
        // No AP for it: it stays, and fire learns alone.
        stats.teach(5000);
        assert!(stats.burned(0) && stats.learnt[skill("fire")] == 1);
        // Techniques in HP, spells in MP.
        let (cut, care) = (skill("quick-draw"), skill("heal"));
        let mp = SKILLS[cut].mp;
        assert_eq!(stats.price(cut, None), Price::Hp(2 * mp));
        assert_eq!(stats.price(care, None), Price::Mp(SKILLS[care].mp));
        stats.hp = 2 * mp;
        assert!(!stats.affords(Price::Hp(2 * mp)), "the last HP");
        stats.pay(Price::Hp(2 * mp + 5));
        assert_eq!(stats.hp, 1);
        // Lifted: in the bag, the scroll gone with it, cursed again on.
        assert!(stats.lift_curse(&mut inventory));
        assert_eq!((stats.worn(Slot::Weapon), inventory[fang]), (None, 1));
        assert_eq!((stats.scrolls, inventory[blood]), ([None; MAX_SLOTS], 0));
        assert_eq!(stats.price(cut, None), Price::Mp(mp));
        assert!(!stats.lift_curse(&mut inventory));
        stats.use_item(&mut inventory, fang);
        assert!(stats.burned(0) && stats.blood() == Some(2));
    }

    /// Hana's Prayer Wand lends Care at its full MP, never learnt from;
    /// her own Care Scroll, half learnt, learns alone and crumbles alone.
    #[test]
    fn the_prayer_wand_lends_care() {
        let hana = crate::assets::CHARACTERS
            .iter()
            .position(|c| c.name == "Hana");
        let mut stats = Stats::new(hana.unwrap() as u16);
        let care = skill("heal");
        assert!(stats.burned(0) && !stats.burned(1));
        assert_eq!((stats.lent(0), stats.lent(1)), (Some(care), None));
        assert_eq!(stats.learnt[care], 0);
        let (_, progress) = stats.learning(1).unwrap();
        assert_eq!((progress.ap, stats.learning(0)), (60, None));
        assert!(stats.mastering(0).is_none());
        // Once, at its full cost.
        let spells = stats.spells();
        assert_eq!(spells.iter().filter(|&&(s, _)| s == care).count(), 1);
        assert!(spells.contains(&(care, None)));
        assert_eq!(stats.price(care, None), Price::Mp(SKILLS[care].mp));
        // Learnt: hers crumbles, the wand's stays.
        assert_eq!(stats.teach(500).as_slice(), &[care]);
        assert_eq!(stats.learnt[care], 1);
        assert!(stats.burned(0) && stats.scrolls[1].is_none());
        stats.teach(5000);
        assert!(stats.burned(0) && stats.mastering(0).is_none());
    }

    /// The Thorn Blade: its Bane Scroll sends some of every blow back.
    #[test]
    fn the_thorn_blade() {
        let mut stats = Stats::new(0);
        let mut inventory = [0; ITEM_COUNT];
        inventory[item("thorn-blade")] = 1;
        stats.use_item(&mut inventory, item("thorn-blade"));
        assert_eq!((stats.recoil(), stats.blood()), (Some(8), None));
    }

    /// A gain counts in as it's learnt, by its progress, then for good;
    /// the scroll crumbles, and the next one learns slower.
    #[test]
    fn a_gain_grows_as_it_is_learnt() {
        let (mut stats, mut inventory) = hero(&["fury-scroll"]);
        let fury = skill("fury");
        let attack = stats.attack;
        let needed = stats.needed(fury);
        assert!(stats.teach(needed / 2).is_empty());
        let Kind::Gain(_, gain) = SKILLS[fury].kind else {
            panic!("fury isn't a gain");
        };
        assert_eq!(stats.attack, attack + gain / 2, "half way, half of it");
        // A step short, short of all of it.
        assert!(stats.teach(needed - needed / 2 - 1).is_empty());
        assert!(stats.attack < attack + gain, "all of it a step short");
        assert_eq!(stats.teach(needed).as_slice(), [fury]);
        assert_eq!((stats.attack, stats.learnt[fury]), (attack + gain, 1));
        assert_eq!(stats.scrolls[0], None, "the scroll didn't crumble");
        assert!(stats.needed(fury) > needed, "no slower the second time");
        // Taken out before it's learnt, the gain so far goes with it.
        inventory[item("fury-scroll")] = 1;
        stats.socket(&mut inventory, 0, Some(item("fury-scroll")));
        stats.teach(stats.needed(fury) / 2);
        assert!(stats.attack > attack + gain);
        stats.socket(&mut inventory, 0, None);
        assert_eq!(stats.attack, attack + gain);
        assert_eq!(inventory[item("fury-scroll")], 1, "the scroll's not back");
    }

    /// A spell learns faster in an element they're at home in, and moves
    /// them towards it; once learnt, its scroll does nothing.
    #[test]
    fn a_spell_is_learnt_once() {
        let (mut stats, mut inventory) = hero(&["fire-scroll"]);
        let fire = skill("fire");
        let at_home = stats.affinity[Spell::Fire as usize];
        let needed = stats.needed(fire);
        let ap = needed * 100 / (100 + at_home.max(0) as u32) + 1;
        assert_eq!(stats.teach(ap).as_slice(), [fire]);
        assert_eq!(
            stats.affinity[Spell::Fire as usize],
            at_home + AFFINITY_STEP
        );
        assert_eq!(stats.spells().as_slice(), [(fire, None)]);
        inventory[item("fire-scroll")] = 1;
        stats.socket(&mut inventory, 0, Some(item("fire-scroll")));
        assert_eq!(stats.learning(0), None, "a known spell learnt again");
        assert!(stats.teach(9999).is_empty());
        assert!(stats.scrolls[0].is_some(), "used up for nothing");
    }

    /// The status screen's element: the one they're most at home in,
    /// both on a tie, none if none is above nothing.
    #[test]
    fn leaning_towards_an_element() {
        let mut stats = Stats::new(0);
        let lean = |stats: &Stats| leaning(stats).collect::<std::vec::Vec<_>>();
        stats.affinity = [10, -10, 0, 0, 0];
        assert_eq!(lean(&stats), [Spell::Fire as usize]);
        stats.affinity = [10, -10, 10, 0, 10];
        assert_eq!(
            lean(&stats),
            [Spell::Fire as usize, Spell::Thunder as usize, LEAF]
        );
        stats.affinity = [0, -10, 0, 0, 0];
        assert!(lean(&stats).is_empty());
    }

    /// Two scrolls share a battle's AP, three quarters each; two of the
    /// same gain each learn one of their own, that slower.
    #[test]
    fn two_slots_share() {
        let ap = |stats: &Stats| stats.scrolls.map(|s| s.map(|s| s.ap));
        let (mut two, _) = hero(&["fury-scroll", "wall-scroll"]);
        two.teach(100);
        assert_eq!(ap(&two), [Some(75), Some(75)]);
        let fury = skill("fury");
        let (mut same, _) = hero(&["fury-scroll", "fury-scroll"]);
        same.teach(40);
        assert_eq!(ap(&same), [Some(30), Some(30)]);
        assert_eq!(same.learning(0).unwrap().1.ap, 30, "a gain's alone");
        // Each its own gain: the first learnt, then the second.
        let needed = same.needed(fury);
        assert_eq!(same.teach(needed * 4 / 3).as_slice(), [fury]);
        assert_eq!(
            (same.learnt[fury], same.scrolls[0], ap(&same)[1].is_some()),
            (1, None, true)
        );
        assert_eq!(same.teach(same.needed(fury) * 4 / 3).as_slice(), [fury]);
        assert_eq!(same.learnt[fury], 2);
    }

    /// Two of the same spell learn it together, three quarters each, half
    /// as fast again as one; learnt, both crumble, the one that came later
    /// too.
    #[test]
    fn two_of_a_spell_learn_it_together() {
        let ice = skill("ice");
        let (mut stats, mut bag) = hero(&["ice-scroll"]);
        stats.affinity = [0; 5];
        stats.teach(20);
        bag[item("ice-scroll")] = 1;
        stats.socket(&mut bag, 1, Some(item("ice-scroll")));
        assert_eq!(stats.learning(1).unwrap().1.ap, 20, "theirs together");
        assert!(!stats.begun(1), "the later one has done nothing yet");
        assert_eq!(stats.needed(ice), 160);
        stats.teach(80);
        assert_eq!(stats.learning(0).unwrap().1.ap, 20 + 60 + 60);
        assert_eq!(stats.teach(20).as_slice(), [ice]);
        assert_eq!((stats.learnt[ice], stats.scrolls), (1, [None; MAX_SLOTS]));
    }

    /// Two of the same spell master it together the same way; with the
    /// other slot learning something else, three quarters still.
    #[test]
    fn two_of_a_spell_master_it_together() {
        let fire = skill("fire");
        let (mut stats, _) = hero(&["fire-scroll", "fire-scroll"]);
        stats.learnt[fire] = 1;
        stats.practise(fire, 100);
        let (_, progress) = stats.mastering(1).unwrap();
        assert_eq!(progress.ap, 150);
        stats.practise(fire, u16::MAX);
        assert_eq!(stats.master().as_slice(), [fire]);
        assert_eq!((stats.learnt[fire], stats.scrolls), (2, [None; MAX_SLOTS]));
        let (mut stats, _) = hero(&["fire-scroll", "ice-scroll"]);
        stats.learnt[fire] = 1;
        stats.practise(fire, 100);
        assert_eq!(stats.mastering(0).unwrap().1.ap, 75);
    }

    /// A use's share rounds up: a Card catch counts 1 with the other slot
    /// learning too, so twelve master it either way.
    #[test]
    fn a_shared_catch_counts_one() {
        let card = skill("card");
        let (mut stats, _) = hero(&["card-scroll", "ice-scroll"]);
        stats.learnt[card] = 1;
        for _ in 0..11 {
            stats.practise(card, 1);
        }
        assert_eq!(stats.mastering(0).unwrap().1.ap, 11);
        assert!(stats.master().is_empty());
        stats.practise(card, 1);
        assert_eq!(stats.master().as_slice(), [card]);
    }

    /// Mastering: a scroll of a spell known already counts what its uses
    /// do, up to what it needs; then, after the battle, it's mastered and
    /// the scroll crumbles. Battles' AP don't count.
    #[test]
    fn mastering_counts_uses() {
        let fire = skill("fire");
        let (mut stats, _) = hero(&["fire-scroll"]);
        assert!(stats.mastering(0).is_none(), "mastering what isn't known");
        stats.learnt[fire] = 1;
        let (mastering, progress) = stats.mastering(0).unwrap();
        assert_eq!((mastering, progress.ap, progress.mastery), (fire, 0, true));
        assert!(stats.learning(0).is_none());
        stats.teach(1000);
        stats.practise(fire, 30);
        stats.practise(skill("ice"), 30);
        assert_eq!(stats.mastering(0).unwrap().1.ap, 30);
        assert_eq!(stats.at_stake(Slot::Weapon).count(), 1, "nothing to lose");
        assert!(stats.master().is_empty());
        stats.practise(fire, u16::MAX);
        assert_eq!(stats.mastering(0).unwrap().1.ap, progress.needed);
        assert_eq!(stats.master().as_slice(), [fire]);
        assert_eq!((stats.learnt[fire], stats.scrolls[0]), (2, None));
        assert!(stats.mastered(fire));
    }

    /// Mastered in its place, a skill is better and starred; beside it, a
    /// starred one comes after the plain one.
    #[test]
    fn mastered_skills() {
        let (mut stats, _) = hero(&[]);
        let (rock, draw, fire) = (skill("rock"), skill("quick-draw"), skill("fire"));
        for s in [rock, draw, fire] {
            stats.learnt[s] = 1;
        }
        let (power, rank) = (stats.power(rock, None), stats.rank(draw));
        let known = |stats: &Stats| {
            stats
                .spells()
                .iter()
                .map(|&(s, _)| s)
                .collect::<heapless::Vec<_, 32>>()
        };
        let plain = known(&stats);
        for s in [rock, draw, fire] {
            stats.learnt[s] = 2;
        }
        assert_eq!(stats.power(rock, None), power * 3 / 2);
        assert!(stats.rank(draw) < rank);
        assert!(stats.starred(rock) && !stats.starred(fire));
        let star = skill("fire*");
        let known = known(&stats);
        assert_eq!(known.len(), plain.len() + 1);
        assert!(known.contains(&star));
        assert!(known.is_sorted_by_key(|&s| by_mp(s)), "not cheapest first");
        assert!(stats.starred(star));
        let Kind::Star { power, .. } = SKILLS[star].kind else {
            panic!("not a star");
        };
        let stronger = u32::from(stats.power(fire, None)) * u32::from(power) / 100;
        assert_eq!(u32::from(stats.power(star, None)), stronger);
    }

    /// Affinity: a spell twice as strong at home in its element, half as
    /// strong against it; its scroll in between, stronger than it with
    /// none.
    #[test]
    fn affinity_against_scrolls() {
        let (mut stats, _) = hero(&[]);
        let fire = skill("fire");
        let (Kind::Spell(_, base), crate::items::Effect::Spell(_, scroll)) =
            (SKILLS[fire].kind, ITEMS[item("fire-scroll")].effect)
        else {
            panic!("fire isn't a spell");
        };
        let mut at = |affinity: i8| {
            stats.affinity[Spell::Fire as usize] = affinity;
            stats.power(fire, None)
        };
        assert_eq!((at(50), at(-50)), (2 * base, base / 2));
        assert!(at(0) < scroll && scroll < at(25));
    }

    /// Leaf magic: Care (and Care mastered) heals as an element's spell
    /// hurts, twice as much at home in it, half against it; learning it
    /// and casting it move leaf affinity, which has no opposite.
    #[test]
    fn leaf_affinity() {
        let (care, star) = (skill("heal"), skill("heal*"));
        let (mut stats, _) = hero(&["heal-scroll"]);
        stats.affinity = [0; 5];
        let needed = stats.needed(care);
        assert_eq!(stats.teach(needed).as_slice(), [care]);
        assert_eq!(stats.affinity, [0, 0, 0, 0, 10]);
        stats.lean_with(star, CAST_STEP);
        assert_eq!(stats.affinity, [0, 0, 0, 0, 11]);
        let Kind::Heal(base) = SKILLS[care].kind else {
            panic!("Care doesn't heal");
        };
        let mut at = |leaf: i8| {
            stats.affinity[LEAF] = leaf;
            (stats.power(care, None), stats.power(star, None))
        };
        assert_eq!(at(0), (base, base));
        assert_eq!(at(50), (2 * base, 2 * base));
        assert_eq!(at(-50).0, base / 2);
        assert_eq!(leaning(&stats).collect::<heapless::Vec<_, 5>>(), []);
        stats.affinity[LEAF] = 20;
        assert_eq!(leaning(&stats).collect::<heapless::Vec<_, 5>>(), [LEAF]);
    }

    /// Being learnt, a spell costs more, hits softer and may fizzle.
    #[test]
    fn spells_being_learnt_are_weaker() {
        let (mut stats, _) = hero(&["ice-scroll"]);
        let ice = skill("ice");
        let start = stats.spells()[0].1;
        assert_eq!(stats.cost(ice, start), 2 * SKILLS[ice].mp);
        assert_eq!(success(start), FIRST_SUCCESS);
        stats.affinity = [0; 5];
        let Kind::Spell(_, power) = SKILLS[ice].kind else {
            panic!("ice isn't a spell");
        };
        assert_eq!(stats.power(ice, start), power / 2);
        assert_eq!(stats.power(ice, None), power);
        assert_eq!(success(None), 100);
        // A step short of learnt, still short of all of it.
        let nearly = Some(Progress {
            ap: 99,
            needed: 100,
            mastery: false,
        });
        assert!(stats.power(ice, nearly) < power);
        assert!(stats.cost(ice, nearly) > SKILLS[ice].mp);
        assert!(success(nearly) < 100);
    }
}
