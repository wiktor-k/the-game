//! Call: a monster out of a card in the caster's place, for the rest of the
//! battle, until it falls or is sent home. It fights as one of the party
//! does, chosen for the same way, with its own strikes and the skills its
//! script uses. By some cards others come along, in the others' places: they
//! go when it does. Other cards do something once, and that's it. Call★
//! wakes who's in a card there's only one of, once a day.

use super::*;
use crate::{
    cards::{Card, Does, LEVELS},
    rich,
};

/// What each point of its card's strength gives a monster called, over its
/// kind's own.
const CALLED_HP: u16 = 20;
const CALLED_ATTACK: u16 = 3;
/// And each of its arrows.
const CALLED_DEFENSE: u16 = 1;
const CALLED_SPEED: u16 = 1;
/// Of what its card's strength gives a monster, those who come along with it
/// get this part.
const ALONG: u8 = 2;

impl Stats {
    /// The monster `card` brings, if it does, in the place of `caster`:
    /// the stronger the card the harder it hits and to fell, the more
    /// arrows the quicker and better guarded. Leaf magic wakes it, so the
    /// more at home in that they are, the more life it has. It knows what
    /// its kind was `taught` too.
    pub fn called(caster: &Stats, card: Card, taught: Option<usize>) -> Option<Self> {
        let monster = *CARDS[usize::from(card.card)].calls.first()?;
        Some(Self::woken(
            caster,
            (monster, card.strength()),
            card,
            taught,
        ))
    }

    /// `monster`, woken by `caster` with `card`'s arrows and level, and so
    /// much `strength`. Of its kind's MP it has half by a card just got, up
    /// to all by one at its last level.
    fn woken(
        caster: &Stats,
        (monster, strength): (u16, u8),
        card: Card,
        taught: Option<usize>,
    ) -> Self {
        let def = kind_of(monster);
        let points = u16::from(strength);
        let arrows = card.arrows.count_ones() as u16;
        let hp = u32::from(def.hp + CALLED_HP * points);
        let hp = caster.in_leaf(hp);
        let (level, last) = (u16::from(card.level()), LEVELS.len() as u16);
        let mp = def.mp * (last + level) / (2 * last);
        let mut learnt = [0; SKILL_COUNT];
        let knows = || (def.skills.iter().map(|&s| usize::from(s))).chain(taught);
        for skill in knows() {
            learnt[skill] = 1;
        }
        // Where its kind says, or in what it casts and its own element.
        let affinity = def.affinity.unwrap_or_else(|| {
            let casts = knows().map(|s| skills::def(s).kind);
            defs::called_affinity(casts, def.element.map(|(_, element)| element), strength)
        });
        Self {
            character: caster.character,
            called: Some(monster),
            limit: None,
            name: def.name,
            hp,
            max_hp: hp,
            mp,
            max_mp: mp,
            attack: def.attack + CALLED_ATTACK * points,
            defense: def.defense + CALLED_DEFENSE * arrows,
            speed: def.speed + CALLED_SPEED * arrows,
            gear: [None; SLOTS.len()],
            scrolls: [None; MAX_SLOTS],
            charm: None,
            learnt,
            own: [None; MOST_OWN],
            laid: [None; MAX_SLOTS],
            pieces: [None; 2],
            affinity,
        }
    }

    /// `n`, the more the more they're at home in leaf magic.
    fn in_leaf(&self, n: u32) -> u16 {
        let leaf = 100 + i32::from(self.affinity[skills::LEAF]);
        (n * leaf.max(0) as u32 / 100) as u16
    }

    /// `damage` of `spell` on them, and whether it heals them instead: on a
    /// monster called its element counts, as when it's met; on anyone else
    /// what they wear.
    pub fn suffers(&self, spell: Spell, damage: u16) -> (u16, bool) {
        match self.monster() {
            Some(def) => elemental(def, spell, damage),
            None => (self.resisted(spell, damage), false),
        }
    }

    /// The monster they are, if they were called.
    pub fn monster(&self) -> Option<&'static MonsterDef> {
        Some(kind_of(self.called?))
    }

    /// How they look standing and walking.
    pub fn sprite(&self) -> Sprite {
        match self.monster() {
            Some(def) => def.sprite,
            None => Sprite::Character(CHARACTERS[usize::from(self.character)].sprite),
        }
    }
}

impl Battle {
    /// Party member `member` calls whoever card `card` of `cards` brings,
    /// and who comes along, in the others' places. The card's used up, or
    /// rests with Call★; learning Call yet, it may fizzle, the card kept.
    pub(super) fn call(
        &mut self,
        party: &mut Party,
        member: usize,
        (skill, progress): (usize, Option<Progress>),
        (cards, card): (&mut cards::Collection, usize),
    ) -> Option<Sfx> {
        let copy = cards.all[card];
        let (kind, strength) = (copy.card, copy.strength());
        let price = party[member].price(skill, progress);
        self.pay(party, member, price);
        if self.fizzles(skill, progress) {
            return Some(Sfx::Denied);
        }
        // Whoever called first: with them, all of them come and go.
        let places = core::iter::once(member).chain((0..party.len()).filter(|&m| m != member));
        for (n, (m, &monster)) in places.zip(CARDS[usize::from(kind)].calls).enumerate() {
            let points = match n {
                0 => strength,
                _ => strength / ALONG,
            };
            let called = Stats::woken(
                &party[member],
                (monster, points),
                copy,
                cards.taught(monster),
            );
            let _ = self.away.push((m, called));
        }
        if let Kind::Wake { .. } = skills::def(skill).kind {
            let _ = cards.resting.push(kind);
        } else {
            // Towards mastering it, the more the stronger who comes.
            party[member].practise(skill, strength.into());
            cards.remove(card);
        }
        // A little more at home in leaf magic, as with any spell.
        party[member].lean_with(skill, skills::CAST_STEP);
        if !CARDS[usize::from(kind)].does.is_empty() {
            let who = Fighter::Party(member);
            return self.help(ANIM_CALL, who, 1 << member, Impact::Card(kind));
        }
        Some(self.trade(member))
    }

    /// What `card`, called by `who`, does, one of its `(does …)` at random:
    /// for everyone, foes or party, whatever it is, `who`'s place in the
    /// turns as after any skill.
    pub(super) fn does(&mut self, who: Fighter, card: u8, party: &Party) -> Option<Sfx> {
        let Fighter::Party(m) = who else {
            return None;
        };
        let all = CARDS[usize::from(card)].does;
        let does = all[self.roll() as usize % all.len()];
        let caster = &party[m];
        let (icon, name, anim, impact, boost) = match does {
            Does::Item(item) => {
                let def = &ITEMS[usize::from(item)];
                let (anim, impact) = match def.effect {
                    Effect::Blast(damage) => (
                        ANIM_BLAST,
                        Impact::Blast {
                            damage,
                            spell: None,
                        },
                    ),
                    Effect::HealAll(hp) => (
                        ANIM_HEAL,
                        Impact::Heal {
                            hp: caster.in_leaf(hp.into()),
                            cures: false,
                        },
                    ),
                    // The build lets no others.
                    _ => return None,
                };
                let name = Name::Given(def.name);
                (item.into(), name, anim, impact, def.boost)
            }
            Does::Skill(skill, percent) => {
                let skill = usize::from(skill);
                let def = skills::def(skill);
                let (plain, power) = match def.kind {
                    Kind::Star { of, power, .. } => (skills::def(of).kind, power),
                    kind => (kind, 100),
                };
                let much = |n: u16| {
                    let n = u32::from(n) * u32::from(power) / 100 * u32::from(percent) / 100;
                    caster.in_leaf(n)
                };
                let (impact, boost) = match plain {
                    Kind::Spell(spell, n) => (
                        Impact::Blast {
                            damage: much(n),
                            spell: Some(spell),
                        },
                        None,
                    ),
                    Kind::Heal(hp) => {
                        let (hp, cures) = (much(hp), def.cures);
                        (Impact::Heal { hp, cures }, None)
                    }
                    Kind::Boost(boost) => (Impact::Aid, Some(boost)),
                    _ => return None,
                };
                let anim = def.anim.unwrap_or(ANIM_HEAL);
                (skills::scroll_of(skill), def.name, anim, impact, boost)
            }
        };
        let icon = rich::icon_char(Gain::Item(icon));
        self.say(format_args!("{icon} {name}!"));
        if let Impact::Blast { .. } = impact {
            let foes = self.targets().fold(0u8, |mask, e| mask | 1 << e);
            let first = Fighter::Enemy(foes.trailing_zeros() as usize % MAX_ENEMIES);
            let (phase, sound) = self.stage_at(anim, (who, first), foes, impact);
            self.phase = phase;
            return sound;
        }
        let everyone = standing(party);
        if let Some(boost) = boost {
            for m in (0..party.len()).filter(|m| everyone & 1 << m != 0) {
                self.give_boost(Fighter::Party(m), boost, false);
            }
        }
        self.help(anim, who, everyone, impact)
    }

    /// Party member `m`, a monster called, goes home, and those who came
    /// along with it.
    pub(super) fn send_home(&mut self, m: usize) -> Sfx {
        self.message.clear();
        self.trade(m)
    }

    /// Party member `m` has whoever's away come, each in their place, in
    /// smoke: see [`Impact::Trade`].
    fn trade(&mut self, m: usize) -> Sfx {
        let at = self.away.iter().fold(0, |mask, &(m, _)| mask | 1 << m);
        let sound = self.help(ANIM_CALL, Fighter::Party(m), at, Impact::Trade);
        sound.unwrap_or(Sfx::Door)
    }

    /// The monster called that's to go home by itself: fallen, or with
    /// nobody left to fight. Those who came along may fall before it.
    pub(super) fn leaving(&self, party: &Party) -> Option<usize> {
        let &(m, _) = self.away.first()?;
        let over = !self.enemies.iter().any(|e| e.hp > 0 && e.of.is_none());
        (party[m].hp == 0 || over).then_some(m)
    }

    /// Everyone away and whoever stands in their places trade places, now.
    /// What was cast on one isn't on the other.
    pub(super) fn trade_places(&mut self, party: &mut Party) {
        self.step_back();
        let mut away = core::mem::take(&mut self.away);
        let first = away.first().map_or(0, |&(m, _)| m);
        for (n, (m, other)) in away.iter_mut().enumerate() {
            let m = *m;
            core::mem::swap(&mut party[m], other);
            (self.boosts[m], self.held[m]) = (None, None);
            self.cure(Fighter::Party(m));
            (self.mirrors[m], self.hearts[m]) = (0, 0);
            self.gauges[m] = gauges::Gauge::NEW;
            self.deeds[m] = None;
            let off = !(1 << m);
            self.sung &= off;
            self.guarding &= off;
            self.covering &= off;
            self.tripped &= off;
            self.gone &= off;
            self.focus = self.focus.filter(|&holder| holder != m);
            self.bodies[m] = party[m].sprite().body();
            self.shift[m] = match party[m].called {
                Some(_) if n > 0 => self.before(first),
                _ => Point::zero(),
            };
            // Called, it acts at once; who comes along, and who's back,
            // waits as long as they do.
            self.wait[m] = match party[m].called {
                Some(_) if n == 0 => 0,
                _ => self.delay(Fighter::Party(m), party),
            };
        }
        // Not once they're back.
        if away.iter().any(|(_, other)| other.called.is_none()) {
            self.away = away;
        }
    }

    /// How far those who came along with the big one in party member `m`'s
    /// place stand before it, not to be hidden behind it: half its size
    /// towards the foes.
    fn before(&self, m: usize) -> Point {
        let foes = || self.targets().map(|e| self.at(Fighter::Enemy(e)));
        let sum = foes().fold(Point::zero(), |sum, at| sum + at);
        let way = sum / foes().count().max(1) as i32 - self.spots[m];
        let far = match self.bodies[m].size.height {
            ..=16 => 0,
            size => size as i32 / 2,
        };
        match way.x.abs() >= way.y.abs() {
            true => Point::new(way.x.signum() * far, 0),
            false => Point::new(0, way.y.signum() * far),
        }
    }

    /// The battle's over, however it went: whoever's away is back.
    pub(super) fn all_back(&mut self, party: &mut Party) {
        if party.iter().any(|s| s.called.is_some()) {
            self.trade_places(party);
        }
        self.away.clear();
    }
}
