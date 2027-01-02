//! Skills out of tiles laid by hand on a weapon's board: one from
//! `skills.lisp`, by what they say, and changed by what else they do: stronger
//! or weaker, reaching further, quicker, or held back a turn. Each is a number
//! of its own, its changes packed into it, so that it goes wherever a skill's
//! does: [`def`] says what's in it, [`base`] which skill it is at heart. What
//! says nothing is a skill too, of sorts: see [`Noise`] and [`Clash`].

use defs::{Board, Far, Nonsense, Places, Reading, Root, SIGNS, Ways};

use super::*;

/// How many someone can know: one more, and the first they learnt is gone.
pub const MOST_OWN: usize = 16;

/// Tiles laid on a board: which, those of them that were at home on it, and what
/// they say, worked out once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Laid {
    pub tiles: Board,
    pub home: u8,
    skill: Option<u32>,
}

impl Laid {
    /// These on a board with these `places`.
    pub fn new(tiles: Board, places: &Places) -> Self {
        Self::at_home(tiles, defs::at_home(&tiles, places))
    }

    /// These, `home` of them at home.
    pub fn at_home(tiles: Board, home: u8) -> Self {
        let mut laid = Self {
            tiles,
            home,
            skill: None,
        };
        // Nothing but for none at all.
        if laid.count() > 0 {
            laid.skill = Some(laid.comes_to() as u32);
        }
        laid
    }

    /// The skill its tiles come to, if there are some.
    fn comes_to(&self) -> usize {
        let size = self.count();
        match defs::read_tiles(&self.tiles, self.home) {
            Ok(said) => meant(&said).unwrap_or_else(|| {
                // A card that's neither given nor taken.
                let blank = said.meaning.root == Root::Card && said.meaning.ways == Ways::default();
                let noise = Noise::of(&self.tiles, size);
                let sounds = if blank { 0 } else { noise.sounds };
                Made::Noise(Noise { sounds, ..noise }).skill()
            }),
            Err(Nonsense::Noise) => Made::Noise(Noise::of(&self.tiles, size)).skill(),
            Err(Nonsense::Clash(first, second)) => {
                let both = [first, second];
                Made::Clash(Clash { both, size }).skill()
            }
        }
    }

    /// The skill they come to, if there are any.
    pub fn skill(&self) -> Option<usize> {
        self.skill.map(|n| n as usize)
    }

    /// How many there are.
    pub fn count(&self) -> usize {
        self.tiles.iter().flatten().flatten().count()
    }

    /// Each back into `inventory`.
    pub(super) fn give_back(&self, inventory: &mut [u8]) {
        for tile in self.tiles.iter().flatten().flatten() {
            crate::items::add(inventory, crate::tiles::item_of(*tile), 1);
        }
    }

    /// The AP it takes to learn what they say: the more there are, the more.
    pub fn learn(&self) -> u32 {
        60 + 30 * self.count() as u32
    }
}

/// When a skill out of tiles comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pace {
    Usual,
    Quick,
    /// On whoever does it's next turn, if nothing breaks it.
    Late,
}

/// A skill out of tiles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Own {
    /// What it is at heart, an index into `SKILLS`.
    base: usize,
    /// So many in a hundred as strong, in steps of five.
    power: u32,
    mp: u32,
    far: Far,
    pace: Pace,
    /// How many times it's said to leave its status.
    stings: u32,
    cures: bool,
    /// Weaker, plain, stronger or strongest, for its name.
    grade: usize,
}

/// What tiles that say nothing come to, as in Treasure of the Rudras: a dull
/// thud of no element, the further the more colours, for a lot of MP. It's called
/// as its signs sound, read out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Noise {
    /// The first six of them, each a digit from 1 on; none for a blank card.
    sounds: usize,
    far: Far,
    /// How many tiles there are.
    size: usize,
}

/// What tiles that say two things come to, or one and its opposite: each by
/// turns, at whoever it likes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Clash {
    both: [Root; 2],
    size: usize,
}

/// A skill out of tiles, whichever.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Made {
    Own(Own),
    Noise(Noise),
    Clash(Clash),
}

/// A skill out of tiles has this bit, above what's packed into it: first what it
/// is at heart, or that it's nonsense, [`BASE`] bits.
const OWN: usize = 1 << 30;
const BASE: u32 = 7;
const NOISE: usize = (1 << BASE) - 1;
const CLASH: usize = NOISE - 1;
const _: () = assert!(SKILL_COUNT <= CLASH);

/// `fields` packed after [`OWN`], so many bits for each, the first highest.
fn pack(fields: &[(usize, u32)]) -> usize {
    let bits: u32 = fields.iter().map(|&(_, bits)| bits).sum();
    let all = fields.iter().fold(1, |all, &(field, bits)| {
        all << bits | field.min((1 << bits) - 1)
    });
    all << (OWN.trailing_zeros() - bits)
}

/// The next `bits` of what [`pack`] packed, whose first are at the top of `rest`.
fn unpack(rest: &mut usize, bits: u32) -> usize {
    let top = OWN.trailing_zeros();
    let field = (*rest & (OWN - 1)) >> (top - bits);
    *rest <<= bits;
    field
}

const FARS: [Far; 4] = [Far::One, Far::Line, Far::Zone, Far::All];

impl Made {
    /// What `skill` is, if it's one out of tiles.
    fn of(skill: usize) -> Option<Self> {
        if skill & OWN == 0 {
            return None;
        }
        let mut rest = skill;
        let mut next = |bits| unpack(&mut rest, bits);
        Some(match next(BASE) {
            NOISE => Self::Noise(Noise {
                sounds: next(17),
                far: FARS[next(2)],
                size: next(3) + 1,
            }),
            CLASH => Self::Clash(Clash {
                both: [Root::ALL[next(3)], Root::ALL[next(3)]],
                size: next(3) + 1,
            }),
            base => Self::Own(Own {
                base: base.min(SKILL_COUNT - 1),
                power: next(8) as u32 * 5,
                mp: next(6) as u32,
                far: FARS[next(2)],
                pace: [Pace::Usual, Pace::Quick, Pace::Late][next(2).min(2)],
                stings: next(2) as u32,
                cures: next(1) != 0,
                grade: next(2),
            }),
        })
    }

    /// Its number.
    fn skill(self) -> usize {
        match self {
            Self::Own(own) => pack(&[
                (own.base, BASE),
                (own.power as usize / 5, 8),
                (own.mp as usize, 6),
                (own.far as usize, 2),
                (own.pace as usize, 2),
                (own.stings as usize, 2),
                (own.cures.into(), 1),
                (own.grade, 2),
            ]),
            Self::Noise(Noise { sounds, far, size }) => pack(&[
                (NOISE, BASE),
                (sounds, 17),
                (far as usize, 2),
                (size - 1, 3),
            ]),
            Self::Clash(Clash { both, size }) => pack(&[
                (CLASH, BASE),
                (both[0] as usize, 3),
                (both[1] as usize, 3),
                (size - 1, 3),
            ]),
        }
    }

    fn def(self) -> SkillDef {
        match self {
            Self::Own(own) => own.def(),
            Self::Noise(noise) => noise.def(),
            Self::Clash(clash) => clash.def(),
        }
    }
}

/// How each sign sounds, in the order of [`SIGNS`].
const SOUNDS: [&str; SIGNS.len()] = ["ra", "mi", "zo", "lo", "do", "ba"];

/// What nonsense is at heart: the spell of no element.
fn thud() -> usize {
    let void = |s: &SkillDef| matches!(s.kind, Kind::Void(_));
    SKILLS.iter().position(void).unwrap_or(0)
}

/// The skill that's `root` and nothing more; steel's for a square.
fn plain(root: Root) -> usize {
    let root = match root {
        Root::Scan | Root::Card => Root::Steel,
        root => root,
    };
    let ways = Ways::default();
    let said = Some(Meaning { root, ways });
    SKILLS.iter().position(|s| s.written == said).unwrap_or(0)
}

impl Noise {
    fn of(tiles: &Board, size: usize) -> Self {
        let all = || tiles.iter().flatten().flatten();
        let signs = all().map(|tile| usize::from(tile.0) % SIGNS.len() + 1);
        let suits = all().fold(0u8, |suits, tile| suits | 1 << tile.suit());
        Self {
            sounds: signs.take(6).fold(0, |sounds, sign| sounds * 7 + sign),
            far: FARS[suits.count_ones().max(1) as usize - 1],
            size,
        }
    }

    fn name(self) -> Name {
        if self.sounds == 0 {
            return Name::Given("Blank Card");
        }
        // The first is the highest digit.
        let digits = (0..6).rev().map(|n| self.sounds / 7usize.pow(n) % 7);
        Name::made(digits.filter(|&d| d > 0).map(|d| SOUNDS[d - 1]))
    }

    /// How strong it is, in a hundred of a thud at one.
    fn power(self) -> u32 {
        reaching(self.far).0 as u32
    }

    fn def(self) -> SkillDef {
        let of = thud();
        let plain = SKILLS[of];
        let kind = spread(self.far).map(|spread| Kind::Star {
            of,
            spread,
            power: self.power() as u16,
            own: true,
        });
        SkillDef {
            name: self.name(),
            kind: kind.unwrap_or(plain.kind),
            mp: 4 + 4 * self.size as u16,
            about: match self.far {
                Far::One => "A dull thud, for all that MP.",
                Far::Line => "A dull thud in a line, for all that MP.",
                Far::Zone => "A dull thud all round, for all that MP.",
                Far::All => "A dull thud at them all, for all that MP.",
            },
            ..plain
        }
    }
}

impl Clash {
    /// The first half of the one's name, the second half of the other's, and who
    /// knows.
    fn name(self) -> Name {
        let [one, other] = self.both.map(|root| match root {
            Root::Scan => "Scan",
            Root::Card => "Card",
            root => match SKILLS[plain(root)].name {
                Name::Given(name) => name,
                Name::Made { .. } => "",
            },
        });
        let parts = [
            &one[..one.len().div_ceil(2)],
            &other[other.len() / 2..],
            "?",
        ];
        Name::made(parts.into_iter())
    }

    fn def(self) -> SkillDef {
        let [one, other] = self.both;
        SkillDef {
            name: self.name(),
            kind: Kind::Wild(plain(one), plain(other)),
            mp: self.size as u16 + 2,
            about: match one == other {
                true => "It says one thing and its opposite.",
                false => "Two spells at once. It hits whoever it likes.",
            },
            ..SKILLS[thud()]
        }
    }
}

/// How strong and for how much MP what reaches so far is, in a hundred of what's
/// at one.
fn reaching(far: Far) -> (i32, i32) {
    match far {
        Far::One => (100, 100),
        Far::Line => (80, 125),
        Far::Zone => (70, 150),
        Far::All => (55, 175),
    }
}

/// Whom that is, past one.
fn spread(far: Far) -> Option<Spread> {
    match far {
        Far::One => None,
        Far::Line => Some(Spread::Line),
        Far::Zone => Some(Spread::Zone),
        Far::All => Some(Spread::All),
    }
}

impl Own {
    fn def(self) -> SkillDef {
        let plain = SKILLS[self.base];
        let spread = spread(self.far);
        let star = |s: &SkillDef| matches!(s.kind, Kind::Star { of, .. } if of == self.base);
        let (kind, anim) = match (plain.kind, spread) {
            (Kind::Tech(n, _), Some(spread)) => {
                let reach = match spread {
                    Spread::Line => Reach::Dash,
                    _ => Reach::Shuriken,
                };
                (Kind::Tech(n, reach), plain.anim)
            }
            (_, Some(spread)) => {
                let kind = Kind::Star {
                    of: self.base,
                    spread,
                    power: self.power as u16,
                    own: true,
                };
                // As its mastered one plays out, if it has one.
                let star = SKILLS.iter().find(|s| star(s));
                (kind, star.map_or(plain.anim, |s| s.anim))
            }
            (kind, None) => (kind, plain.anim),
        };
        let named = (self.grade * 4 + self.far as usize) * 3 + self.pace as usize;
        let helps = on_party(self.base);
        SkillDef {
            name: (plain.names.get(named)).map_or(plain.name, |name| Name::Given(name)),
            kind,
            mp: self.mp as u16,
            learn: 0,
            about: match (self.pace, self.far) {
                (Pace::Late, _) => match breaks(self.base) {
                    Some(Spell::Fire) => "Comes next turn. Fire breaks it.",
                    Some(Spell::Ice) => "Comes next turn. Ice breaks it.",
                    Some(Spell::Thunder) => "Comes next turn. Lightning breaks it.",
                    Some(Spell::Rock) => "Comes next turn. Rock breaks it.",
                    None => "Comes next turn. A scratch breaks it.",
                },
                (_, Far::One) => plain.about,
                _ if helps => "The whole party.",
                (_, Far::Line) => "All along a line of foes.",
                (_, Far::Zone) => "All round the foe aimed at.",
                (_, Far::All) => "Every foe.",
            },
            rank: match self.pace {
                Pace::Quick => plain.rank.saturating_sub(1).max(1),
                _ => plain.rank,
            },
            master: None,
            anim,
            cures: self.cures,
            inflicts: self.inflicts(),
            written: None,
            names: &[],
            ..plain
        }
    }

    /// The status it may leave, and how often: a spell's, its element's, as
    /// often as ever; the rest only if they're said to, or it's what they do.
    fn inflicts(self) -> Option<(Status, u8)> {
        let plain = &SKILLS[self.base];
        let more = self.stings as u8 * 20;
        match (plain.kind, plain.inflicts) {
            (Kind::Spell(spell, _), _) => Some((spell.leaves(), 20 + more)),
            (_, Some((status, often))) => Some((status, (often + more).min(95))),
            (Kind::Tech(..), None) if more > 0 => Some((Status::Sleep, more)),
            _ => None,
        }
    }
}

/// The element that breaks a skill held back, the opposite of skill `base`'s;
/// none if it has none, and anything does.
fn breaks(base: usize) -> Option<Spell> {
    match SKILLS[base].kind {
        Kind::Spell(spell, _) => Some(spell.opposite()),
        _ => None,
    }
}

/// The skill that what's read on a board comes to, if there's one. What only is
/// or isn't, like Steal, or a stat's gain, is that skill itself, no different out
/// of tiles.
fn meant(said: &Reading) -> Option<usize> {
    let base = SKILLS
        .iter()
        .position(|s| s.written == Some(said.meaning))?;
    let plain = &SKILLS[base];
    let ways = said.meaning.ways;
    let far = match plain.kind {
        // Helping further than one's helping everyone.
        Kind::Heal(_) | Kind::Boost(_) | Kind::Mirror(_) => match said.far {
            Far::One => Far::One,
            _ => Far::All,
        },
        Kind::Spell(..) => said.far,
        Kind::Tech(_, Reach::One) => said.far.min(Far::Zone),
        Kind::Tech(..) | Kind::Charge { .. } | Kind::Sap(_) | Kind::Drain(_) => Far::One,
        _ => return Some(base),
    };
    // Only what hurts can be held back; and what Quick Draw is, it is already.
    let hurts = matches!(plain.kind, Kind::Spell(..) | Kind::Tech(..));
    let quick = said.quick && !ways.has(Ways::QUICK);
    let late = said.held && hurts && !ways.has(Ways::HELD);
    let pace = match (quick, late) {
        (true, false) => Pace::Quick,
        (false, true) => Pace::Late,
        _ => Pace::Usual,
    };
    let [swell, fades, focus] = [said.swell, said.fades, said.focus].map(i32::from);
    let [home, idle] = [said.home, said.idle].map(i32::from);
    // In a hundred of the scroll's: a little stronger as it is, for the trouble;
    // each bit adds to it, never multiplies, so that the strongest is about
    // twice as strong, for three times the MP. All chosen with bots: `just bots`.
    let longer = if swell > 0 { 10 + 30 * swell } else { 0 };
    let strength = 115 + longer + 15 * focus + 5 * home - 15 * idle - 70 * fades;
    let held = if pace == Pace::Late { 170 } else { 0 };
    let twice = if said.twice { 140 } else { 100 };
    let (less, more) = reaching(far);
    let power = (strength + held) * twice / 100 * less / 100;
    let mut mp = i32::from(plain.mp) * more / 100
        + 4 * swell
        + 2 * focus
        + i32::from(said.stings)
        + if said.twice { 4 } else { 0 };
    match pace {
        Pace::Usual => {}
        Pace::Quick => mp += 2,
        Pace::Late => mp = (mp + 2) * 3 / 2,
    }
    for _ in 0..fades {
        mp = mp * 55 / 100;
    }
    let own = Own {
        base,
        power: power.max(25) as u32,
        mp: mp.max(i32::from(plain.mp.min(1))) as u32,
        far,
        pace,
        stings: said.stings.into(),
        cures: said.cures,
        grade: match strength * twice / 100 {
            ..65 => 0,
            65..145 => 1,
            145..185 => 2,
            _ if far != Far::One => 2,
            _ => 3,
        },
    };
    Some(Made::Own(own).skill())
}

/// What `skill` is, one out of tiles too.
pub fn def(skill: usize) -> SkillDef {
    Made::of(skill).map_or_else(|| SKILLS[skill], Made::def)
}

/// What `skill` is at heart: itself, or one out of tiles', the one they say; a
/// thud if that's nothing.
pub fn base(skill: usize) -> usize {
    match Made::of(skill) {
        None => skill,
        Some(Made::Own(own)) => own.base,
        Some(Made::Noise(_) | Made::Clash(_)) => thud(),
    }
}

/// How strong `skill` is, in a hundred of what it's at heart.
pub fn strength(skill: usize) -> u32 {
    match Made::of(skill) {
        Some(Made::Own(own)) => own.power,
        Some(Made::Noise(noise)) => noise.power(),
        Some(Made::Clash(_)) | None => 100,
    }
}

/// What breaks `skill`, if it's one out of tiles held back a turn: an element,
/// or a blow taking so much of their HP.
pub fn late(skill: usize) -> Option<(Option<Spell>, Option<u8>)> {
    let Some(Made::Own(own)) = Made::of(skill) else {
        return None;
    };
    let element = (own.pace == Pace::Late).then(|| breaks(own.base))?;
    Some((element, element.is_none().then_some(1)))
}

/// Whether `skill` is out of tiles that say nothing, or two things at once.
pub fn nonsense(skill: usize) -> bool {
    matches!(Made::of(skill), Some(Made::Noise(_) | Made::Clash(_)))
}

/// Whether `skill` is out of tiles.
pub fn own(skill: usize) -> bool {
    skill & OWN != 0
}

/// Whether two skills out of tiles do the same, only stronger or for more MP:
/// learning one, the other's forgotten.
fn alike(one: usize, other: usize) -> bool {
    match (Made::of(one), Made::of(other)) {
        (Some(Made::Own(a)), Some(Made::Own(b))) => {
            let what = |own: Own| (own.base, own.far, own.pace, own.grade);
            what(a) == what(b)
        }
        (Some(Made::Noise(a)), Some(Made::Noise(b))) => (a.sounds, a.far) == (b.sounds, b.far),
        (Some(Made::Clash(a)), Some(Made::Clash(b))) => a.both == b.both,
        _ => false,
    }
}

impl Stats {
    /// How many times they've learnt `skill`: for one out of tiles, once.
    pub fn times(&self, skill: usize) -> u8 {
        match own(skill) {
            true => self.own().any(|laid| laid.skill() == Some(skill)).into(),
            false => self.learnt[skill],
        }
    }

    /// Whether they know `skill`, as it is or out of tiles: enough for a double.
    pub fn at_heart(&self, skill: usize) -> bool {
        let own = |laid: &Laid| laid.skill().is_some_and(|own| base(own) == skill);
        self.learnt[skill] > 0 || self.own().any(own)
    }

    /// What `skill` costs them, if they know it, as it is or out of tiles: the
    /// cheapest way.
    pub fn cheapest(&self, skill: usize) -> Option<u16> {
        let own = self.own().filter_map(Laid::skill);
        let own = own.filter(|&own| base(own) == skill);
        let plain = self.knows(skill).then_some(skill);
        plain
            .into_iter()
            .chain(own)
            .map(|s| self.cost(s, None))
            .min()
    }

    /// The tiles of the skills they've learnt out of some.
    pub fn own(&self) -> impl Iterator<Item = &Laid> + Clone {
        self.own.iter().flatten()
    }

    /// They've learnt what `laid` says, out of tiles.
    pub(super) fn learn_own(&mut self, laid: Laid) {
        let Some(skill) = laid.skill() else {
            return;
        };
        let same = |had: &Laid| had.skill().is_some_and(|had| alike(had, skill));
        let mut kept: heapless::Vec<Laid, MOST_OWN> =
            self.own().filter(|had| !same(had)).copied().collect();
        if kept.is_full() {
            kept.remove(0);
        }
        let _ = kept.push(laid);
        self.own = core::array::from_fn(|n| kept.get(n).copied());
    }

    /// The tiles in slot `n`, if that's what's in it.
    pub fn laid(&self, n: usize) -> Option<&Laid> {
        self.laid[n].as_ref()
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

    /// The places of slot `n`'s board: none if there's no such slot.
    pub fn places(&self, n: usize) -> &'static Places {
        let boards = self.worn(Slot::Weapon).map_or(&[][..], |w| ITEMS[w].boards);
        boards.get(n).copied().unwrap_or(&[])
    }

    /// Lays these `tiles` in slot `n`, which takes what was there out of it into
    /// `inventory`, and those out of it; what it's had of AP is lost if they say
    /// something else. Nothing's left in the slot if there are none.
    pub fn lay(&mut self, inventory: &mut [u8], n: usize, tiles: Board) {
        let had = self.laid(n).copied();
        if had.is_none() {
            self.socket(inventory, n, None);
        }
        debug_assert!(self.scrolls[n].is_none() || had.is_some(), "a stuck one");
        if let Some(had) = had {
            had.give_back(inventory);
        }
        for tile in tiles.iter().flatten().flatten() {
            inventory[crate::tiles::item_of(*tile)] -= 1;
        }
        let laid = Laid::new(tiles, self.places(n));
        if laid.skill() != had.and_then(|had| had.skill()) && had.is_some() {
            self.set_ap(n, 0);
        }
        let none = laid.count() == 0;
        self.laid[n] = (!none).then_some(laid);
        if none {
            self.scrolls[n] = None;
        } else if self.scrolls[n].is_none() {
            self.scrolls[n] = Some(Socketed {
                scroll: OWN_SCROLL as u16,
                ap: 0,
                gained: 0,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{ITEM_COUNT, SKILL_IDS};
    use defs::Tile;
    use std::vec::Vec;

    fn skill_of(id: &str) -> usize {
        SKILL_IDS.iter().position(|&s| s == id).unwrap()
    }

    fn board(rows: &[&str]) -> Board {
        let rows: Vec<defs::Row> = rows.iter().map(|r| defs::row(r).unwrap()).collect();
        defs::board(&rows)
    }

    /// What these rows say, `home` of them at home.
    fn said(rows: &[&str], home: u8) -> Option<usize> {
        Laid::at_home(board(rows), home).skill()
    }

    /// Every one out of tiles is what it was packed from.
    #[test]
    fn packed_and_back() {
        for (base, pace) in [(0, Pace::Usual), (SKILL_COUNT - 1, Pace::Late)] {
            for far in [Far::One, Far::Line, Far::Zone, Far::All] {
                let it = Own {
                    base,
                    power: 285,
                    mp: 17,
                    far,
                    pace,
                    stings: 2,
                    cures: true,
                    grade: 3,
                };
                let made = Made::Own(it);
                assert_eq!(Made::of(made.skill()), Some(made));
                assert!(own(made.skill()) && !own(base));
            }
        }
        let far = Far::Zone;
        for (sounds, size) in [(0, 1), (7usize.pow(6) - 1, 8)] {
            let made = Made::Noise(Noise { sounds, far, size });
            assert_eq!(Made::of(made.skill()), Some(made));
            let both = [Root::Card, Root::Fire];
            let made = Made::Clash(Clash { both, size });
            assert_eq!(Made::of(made.skill()), Some(made));
        }
        assert!((0..SKILL_COUNT).all(|s| !own(s) && self::base(s) == s));
    }

    /// Fire, and what becomes of it: each word and colour more changes what it
    /// does, and its name.
    #[test]
    fn fire_and_more() {
        let is = |rows: &[&str]| {
            let skill = said(rows, 0).unwrap();
            assert_eq!(base(skill), skill_of("fire"));
            skill
        };
        let plain = is(&["rt ..", "rw ..", "rx .."]);
        let more = is(&["rt ro", "rw rx", "rx rp"]);
        assert!(strength(more) > strength(plain) && def(more).mp > def(plain).mp);
        assert!(strength(plain) > 100, "a bit better than the scroll's");
        assert_ne!(def(more).name, def(plain).name);
        let line = is(&["rt ..", "bw ..", "rx .."]);
        assert!(strength(line) < strength(plain));
        let spread = |skill| match def(skill).kind {
            Kind::Star { spread, .. } => Some(spread),
            _ => None,
        };
        assert_eq!((spread(plain), spread(line)), (None, Some(Spread::Line)));
        assert!(def(line).name.ends_with(" Line"));
        let quick = is(&[".. rt", ".. rw", ".. rx", "rd rp"]);
        assert!(def(quick).rank < def(plain).rank);
        let late = is(&[".. rt", ".. rw", "rp rx", "rd .."]);
        assert!(strength(late) > 2 * strength(plain));
        assert_eq!(super::late(late), Some((Some(Spell::Ice), None)));
        assert_eq!(super::late(plain), None);
        let stings = is(&["rt ..", "rw ro", "rx rp"]);
        let often = |skill| def(skill).inflicts.unwrap().1;
        assert!(often(stings) > often(plain));
    }

    /// What only is or isn't is the same skill a scroll teaches, and two
    /// elements at once are none.
    #[test]
    fn steal_is_steal() {
        let steal = ["rw rd", "rt ro", "rx .."];
        assert_eq!(said(&steal, 0), Some(skill_of("steal")));
        assert!(nonsense(said(&["rt bx", "rw bw", "rx bt"], 0).unwrap()));
    }

    /// What says nothing is called as it sounds: a thud, the more MP the more
    /// tiles, the further the more colours. Two things at once are half of each.
    #[test]
    fn nonsense_has_a_name() {
        let is = |rows: &[&str]| def(said(rows, 0).unwrap());
        let one = is(&["ro .."]);
        assert_eq!((&*one.name, one.kind), ("Lo", SKILLS[thud()].kind));
        let many = is(&["rt bt", "gt yt", "rt rt", "rt rd"]);
        assert_eq!(&*many.name, "Rararararara", "the first six");
        assert!(many.mp > one.mp);
        let all = matches!(many.kind, Kind::Star { spread, .. } if spread == Spread::All);
        assert!(all);
        assert_eq!(&*is(&["gt go", "go gt"]).name, "Blank Card");
        let both = is(&["rt bx", "rw bw", "rx bt"]);
        assert_eq!(&*both.name, "Fice?");
        let spells = Kind::Wild(skill_of("fire"), skill_of("ice"));
        assert_eq!(both.kind, spells);
        assert_eq!(&*is(&["rt ro", "rw rd", "rx ro"]).name, "Fire?");
        // None at all is none.
        assert_eq!(said(&[".. .."], 0), None);
    }

    /// Laid, learnt and known: the tiles out of the bag and onto the board, used
    /// up once it's learnt; another as strong of the same takes its place.
    #[test]
    fn laid_and_learnt() {
        let staff = (0..ITEM_COUNT).find(|&i| ITEMS[i].slots == 2 && ITEMS[i].burned.is_empty());
        let mut stats = Stats::new(0);
        stats.gear[Slot::Weapon as usize] = Some(staff.unwrap() as u16);
        (stats.scrolls, stats.learnt) = ([None; _], [0; _]);
        let mut bag = [0; ITEM_COUNT];
        for tile in 0..Tile::COUNT as u8 {
            bag[crate::tiles::item_of(Tile(tile))] = 2;
        }
        let had = bag;
        let fire = board(&["rt ..", "rw ..", "rx .."]);
        stats.lay(&mut bag, 1, fire);
        assert_eq!(bag.iter().sum::<u8>(), had.iter().sum::<u8>() - 3);
        let (skill, progress) = stats.learning(1).unwrap();
        assert_eq!((base(skill), progress.ap), (skill_of("fire"), 0));
        assert!(stats.spells().iter().any(|&(s, _)| s == skill), "already");
        // A tile more, and it's something else: from the start again.
        stats.teach(progress.needed / 2);
        assert!(stats.learning(1).unwrap().1.ap > 0);
        stats.lay(&mut bag, 1, board(&["rt ..", "rw ro", "rx rp"]));
        assert_eq!(stats.learning(1).unwrap().1.ap, 0);
        // Taken out, all there again.
        stats.socket(&mut bag, 1, None);
        assert_eq!((bag, stats.laid(1)), (had, None));
        stats.lay(&mut bag, 1, fire);
        assert_eq!(stats.teach(9999).as_slice(), [skill]);
        assert_eq!((stats.scrolls[1], stats.laid(1)), (None, None));
        assert!(stats.knows(skill) && stats.at_heart(skill_of("fire")));
        assert!(!stats.knows(skill_of("fire")), "not as the scroll has it");
        // Known, it teaches nothing more; one much the same replaces it.
        stats.lay(&mut bag, 1, fire);
        assert_eq!(stats.learning(1), None);
        stats.lay(&mut bag, 1, board(&["rt ..", "rw ..", "rx ..", ".. gx"]));
        let idle = stats.teaches(1).unwrap();
        assert!(alike(idle, skill) && idle != skill);
        stats.teach(9999);
        assert_eq!(
            stats.own().filter_map(Laid::skill).collect::<Vec<_>>(),
            [idle]
        );
        // As many as there's room for, the first gone.
        for n in 0..=MOST_OWN {
            let laid = Laid {
                skill: Some((OWN | n << 23) as u32),
                ..Laid::default()
            };
            stats.learn_own(laid);
        }
        assert_eq!(stats.own().count(), MOST_OWN);
    }

    /// Another weapon: its tiles are back in the bag.
    #[test]
    fn tiles_come_out_with_the_weapon() {
        let staff = (0..ITEM_COUNT).find(|&i| ITEMS[i].slots == 2 && ITEMS[i].burned.is_empty());
        let mut stats = Stats::new(0);
        stats.gear[Slot::Weapon as usize] = Some(staff.unwrap() as u16);
        stats.scrolls = [None; _];
        let mut bag = [0; ITEM_COUNT];
        let tiles = [0, 1, 2].map(|n| crate::tiles::item_of(Tile(n)));
        tiles.iter().for_each(|&tile| bag[tile] = 1);
        stats.lay(&mut bag, 0, board(&["rt ..", "rw ..", "rx .."]));
        assert!(tiles.iter().all(|&tile| bag[tile] == 0));
        stats.unequip(&mut bag, Slot::Weapon);
        assert!(tiles.iter().all(|&tile| bag[tile] == 1));
        assert_eq!((stats.scrolls, stats.laid), ([None; _], [None; _]));
    }
}
