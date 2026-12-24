//! Call: a monster out of a card in the caster's place, for the rest of the
//! battle, until it falls or is sent home. It fights as one of the party
//! does, chosen for the same way, with its own strikes and what its card
//! says it knows.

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
/// How much more at home it is in all it casts, a point.
const CALLED_AFFINITY: i8 = 5;

impl Stats {
    /// The monster `card` brings, if it does, in the place of `character`:
    /// the stronger the card the harder it hits and to fell, the more
    /// arrows the quicker and better guarded.
    pub fn called(character: u16, card: Card) -> Option<Self> {
        let calls = CARDS[usize::from(card.card)].calls?;
        let def = kind_of(calls.monster);
        let strength = card.strength();
        let points = u16::from(strength);
        let arrows = card.arrows.count_ones() as u16;
        let hp = def.hp + CALLED_HP * points;
        let mp = CALLED_MP.0 + CALLED_MP.1 * points;
        let mut learnt = [0; SKILL_COUNT];
        for &skill in calls.skills {
            learnt[usize::from(skill)] = 1;
        }
        Some(Self {
            character,
            called: Some(calls),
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
            affinity: [(CALLED_AFFINITY * strength as i8).min(skills::MAX_AFFINITY); 5],
        })
    }

    /// The monster they are, if they were called.
    pub fn monster(&self) -> Option<&'static MonsterDef> {
        Some(kind_of(self.called?.monster))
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
        let monster = Stats::called(party[member].character, cards.0[card])?;
        let price = party[member].price(skill, progress);
        self.pay(party, member, price);
        if self.fizzles(skill, progress) {
            return Some(Sfx::Denied);
        }
        cards.remove(card);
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
        self.boosts[m] = None;
        self.cure(Fighter::Party(m));
        (self.mirrors[m], self.hearts[m]) = (0, 0);
        self.sung &= !(1 << m);
        self.guarding &= !(1 << m);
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
