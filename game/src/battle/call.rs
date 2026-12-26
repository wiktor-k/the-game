//! Call: a monster out of a card in the caster's place, for the rest of the
//! battle, until it falls or is sent home. It fights as one of the party
//! does, chosen for the same way, with its own strikes and the skills its
//! script uses.

use super::*;
use crate::cards::Card;

/// What each point of its card's strength gives a monster called, over its
/// kind's own.
const CALLED_HP: u16 = 20;
const CALLED_ATTACK: u16 = 3;
/// And each of its arrows.
const CALLED_DEFENSE: u16 = 1;
const CALLED_SPEED: u16 = 1;
/// Its MP, and so many more a point.
const CALLED_MP: (u16, u16) = (4, 2);
/// How much more at home it is in its element and what it casts, a point.
const CALLED_AFFINITY: i8 = 5;

impl Stats {
    /// The monster `card` brings, if it does, in the place of `caster`:
    /// the stronger the card the harder it hits and to fell, the more
    /// arrows the quicker and better guarded. Leaf magic wakes it, so the
    /// more at home in that they are, the more life it has.
    pub fn called(caster: &Stats, card: Card) -> Option<Self> {
        let monster = CARDS[usize::from(card.card)].calls?;
        let def = kind_of(monster);
        let strength = card.strength();
        let points = u16::from(strength);
        let arrows = card.arrows.count_ones() as u16;
        let hp = u32::from(def.hp + CALLED_HP * points);
        let leaf = 100 + i32::from(caster.affinity[skills::LEAF]);
        let hp = (hp * leaf.max(0) as u32 / 100) as u16;
        let mp = CALLED_MP.0 + CALLED_MP.1 * points;
        let mut learnt = [0; SKILL_COUNT];
        for &skill in def.skills {
            learnt[usize::from(skill)] = 1;
        }
        let mut called = Self {
            character: caster.character,
            called: Some(monster),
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
            affinity: [0; 5],
        };
        // As far from the opposite element as at home in its own.
        let by = CALLED_AFFINITY.saturating_mul(strength as i8);
        for &skill in def.skills {
            called.lean_with(skill.into(), by);
        }
        if let Some((_, element)) = def.element
            && called.affinity[element as usize] == 0
        {
            called.lean(element, by);
        }
        Some(called)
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
    /// the card used up; learning Call yet, it may fizzle, the card kept.
    pub(super) fn call(
        &mut self,
        party: &mut Party,
        member: usize,
        (skill, progress): (usize, Option<Progress>),
        (cards, card): (&mut cards::Collection, usize),
    ) -> Option<Sfx> {
        let monster = Stats::called(&party[member], cards.all[card])?;
        let price = party[member].price(skill, progress);
        self.pay(party, member, price);
        if self.fizzles(skill, progress) {
            return Some(Sfx::Denied);
        }
        cards.remove(card);
        // A little more at home in leaf magic, as with any spell.
        party[member].lean_with(skill, skills::CAST_STEP);
        self.away = Some((member, monster));
        Some(self.trade(member))
    }

    /// Party member `m`, a monster called, goes home.
    pub(super) fn send_home(&mut self, m: usize) -> Sfx {
        self.message.clear();
        self.trade(m)
    }

    /// Whoever's away comes in party member `m`'s place, in smoke: see
    /// [`Impact::Trade`].
    fn trade(&mut self, m: usize) -> Sfx {
        let who = Fighter::Party(m);
        let sound = self.begin(ANIM_CALL, who, who, Impact::Trade);
        sound.unwrap_or(Sfx::Door)
    }

    /// The monster called that's to go home by itself: fallen, or with
    /// nobody left to fight.
    pub(super) fn leaving(&self, party: &Party) -> Option<usize> {
        let m = party.iter().position(|s| s.called.is_some())?;
        let over = !self.enemies.iter().any(|e| e.hp > 0 && !e.weak);
        (party[m].hp == 0 || over).then_some(m)
    }

    /// Whoever's away and whoever stands in their place trade places, now.
    /// What was cast on one isn't on the other.
    pub(super) fn trade_places(&mut self, party: &mut Party) {
        let Some((m, other)) = &mut self.away else {
            return;
        };
        let m = *m;
        core::mem::swap(&mut party[m], other);
        (self.boosts[m], self.held[m]) = (None, None);
        self.cure(Fighter::Party(m));
        (self.mirrors[m], self.hearts[m]) = (0, 0);
        self.sung &= !(1 << m);
        self.guarding &= !(1 << m);
        self.tripped &= !(1 << m);
        self.focus = self.focus.filter(|&holder| holder != m);
        // Called, it acts at once; back, they wait as long as they do.
        self.wait[m] = match party[m].called {
            Some(_) => 0,
            None => {
                self.away = None;
                self.delay(Fighter::Party(m), party)
            }
        };
    }

    /// The battle's over, however it went: whoever's away is back.
    pub(super) fn all_back(&mut self, party: &mut Party) {
        if party.iter().any(|s| s.called.is_some()) {
            self.trade_places(party);
        }
        self.away = None;
    }
}
