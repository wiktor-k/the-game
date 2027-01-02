//! What tests look at, and set, in a battle.

#[cfg(test)]
use super::*;

impl Battle {
    /// The skill a monster is doing, by name.
    #[cfg(test)]
    pub fn doing(&self) -> Option<skills::Name> {
        Some(skills::def(self.doing.as_ref()?.skill).name)
    }

    /// What A does now, in a word, as the corner shows it.
    #[cfg(test)]
    pub fn a_word(&self, party: &Party) -> Option<&'static str> {
        self.buttons(party)?[2]
    }

    /// How long ago a ring set off from A for a blow to be on time for, in ticks.
    #[cfg(test)]
    pub fn a_ring(&self) -> Option<u32> {
        self.timed_ring()
    }

    /// Whether what a monster's doing can be read now; and what is, as it's
    /// written, and how far its scroll's unrolled.
    #[cfg(test)]
    pub fn read_now(&self) -> (bool, Option<(crate::runes::Lines, u8)>) {
        let scroll = self.scroll.map(|scroll| (scroll.runes, scroll.open));
        (self.readable().is_some(), scroll)
    }

    /// How many ticks in what's playing is, and when the first of it lands,
    /// if any does.
    #[cfg(test)]
    pub fn playing(&self) -> Option<(u16, Option<u16>)> {
        let Phase::Act(played, ticks) = &self.phase else {
            return None;
        };
        let play = self.play(played);
        Some((*ticks, play.hits().map(|(when, _)| when).min()))
    }

    /// Monster `i`'s HP.
    #[cfg(test)]
    pub fn reseed(&mut self, seed: u32) {
        self.rng = seed | 1;
    }

    #[cfg(test)]
    pub fn enemy_hp(&self, i: usize) -> u16 {
        self.enemies[i].hp
    }

    /// Whether a monster's Mirror is turning a spell back now.
    #[cfg(test)]
    pub fn reflecting(&self) -> bool {
        matches!(self.phase, Phase::Act(play, _) if matches!(play.impact, Impact::Reflect { .. }))
    }

    /// Whether one of the party strikes back on a monster's turn.
    #[cfg(test)]
    pub fn countering(&self) -> bool {
        matches!(
            (self.turn, self.phase),
            (
                Fighter::Enemy(_),
                Phase::Act(
                    Played {
                        who: Fighter::Party(_),
                        impact: Impact::Strike { .. },
                        ..
                    },
                    _
                )
            )
        )
    }

    /// The monster Scan shows now, if it does.
    #[cfg(test)]
    pub fn scanning(&self) -> Option<usize> {
        match self.phase {
            Phase::Scan(e) => Some(e),
            _ => None,
        }
    }

    /// What a blow takes, see [`Battle::damage`].
    #[cfg(test)]
    pub fn blow(&mut self, attack: u16, defense: u16) -> u16 {
        self.damage(attack, defense)
    }

    /// Puts a Mirror on monster `i` for so many of its turns.
    #[cfg(test)]
    pub fn set_enemy_mirror(&mut self, i: usize, turns: u8) {
        self.enemies[i].mirror = turns;
    }

    #[cfg(test)]
    pub fn choosing_skill(&self) -> bool {
        matches!(self.phase, Phase::Skill(_))
    }

    /// Whether all about the skill with the cursor is up, over the list.
    #[cfg(test)]
    pub fn reading_up(&self) -> bool {
        self.details.is_some()
    }

    /// Whether someone is choosing an item.
    #[cfg(test)]
    pub fn in_items(&self) -> bool {
        self.phase == Phase::Item
    }

    /// Party member `m`'s attack now, a boost counted.
    #[cfg(test)]
    pub fn attack_now(&self, m: usize, party: &Party) -> u16 {
        self.attack(m, party)
    }

    /// Party member `m`'s defense now, a boost and a status counted.
    #[cfg(test)]
    pub fn defense_now(&self, m: usize, party: &Party) -> u16 {
        self.party_defense(m, party)
    }

    /// Whether someone is choosing who gets an item, or confirming one
    /// for everyone.
    #[cfg(test)]
    pub fn choosing_item(&self) -> bool {
        matches!(self.phase, Phase::ItemTarget { .. })
    }

    /// The monsters (a bit mask) being aimed at.
    #[cfg(test)]
    pub fn aimed_now(&self, party: &Party) -> u8 {
        self.aimed(party)
    }

    #[cfg(test)]
    pub fn is_boss(&self, e: usize) -> bool {
        self.enemies[e].def.boss
    }

    /// Whose turn it is, and how long until party member `m`'s next.
    #[cfg(test)]
    pub fn turn_and_wait(&self, m: usize) -> (Fighter, u32) {
        (self.turn, self.wait[m])
    }

    #[cfg(test)]
    pub fn set_enemy_hp(&mut self, i: usize, hp: u16) {
        self.enemies[i].hp = hp;
    }

    /// Monster `i` at its most HP, `hp`.
    #[cfg(test)]
    pub fn set_enemy_most(&mut self, i: usize, hp: u16) {
        (self.enemies[i].hp, self.enemies[i].max_hp) = (hp, hp);
    }

    /// What monster `e` still has to steal.
    #[cfg(test)]
    pub fn steal_list(&self, e: usize) -> &[(u16, u8)] {
        &self.enemies[e].steals
    }

    /// What Scan says of monster `e`'s things, see [`Battle::loot`].
    #[cfg(test)]
    pub fn scan_loot(&self, e: usize) -> [heapless::String<96>; 2] {
        self.loot(e)
    }

    /// `who` tries to steal from `target` there and then.
    #[cfg(test)]
    pub fn try_steal(
        &mut self,
        who: Fighter,
        target: Fighter,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        self.steal(who, target, party, inventory)
    }

    /// Party member `member` gives monster `e` `item` there and then.
    #[cfg(test)]
    pub fn try_give(
        &mut self,
        (e, item, member): (usize, usize, usize),
        party: &Party,
        inventory: &mut [u8],
        npcs: &mut [Npc],
    ) {
        self.phase = self.give(e, item, member, (party, inventory, npcs)).0;
    }

    /// Monster `e`'s turns so far.
    #[cfg(test)]
    pub fn enemy_turns(&self, e: usize) -> u16 {
        self.enemies[e].turns
    }

    /// Whether monster `e` was tripped, and hasn't had the turn that put off.
    #[cfg(test)]
    pub fn tripped(&self, e: usize) -> bool {
        self.tripped & 1 << Self::slot(Fighter::Enemy(e)) != 0
    }

    /// Turns party member `m` has left behind a Mirror.
    #[cfg(test)]
    pub fn mirror(&self, m: usize) -> u8 {
        self.mirrors[m]
    }

    /// Party member `member` casts `skill` at `target` there and then.
    #[cfg(test)]
    pub fn try_cast(
        &mut self,
        party: &mut Party,
        member: usize,
        skill: usize,
        target: Fighter,
    ) -> Option<Sfx> {
        self.cast(party, member, skill, target)
    }

    /// Party member `member` strikes monster `e` there and then.
    #[cfg(test)]
    pub fn try_attack(&mut self, party: &Party, member: usize, e: usize) {
        (self.phase, _) = self.plain_attack(member, e, party);
    }

    /// Party member `member` lets the blow they hold back land there and
    /// then.
    #[cfg(test)]
    pub fn try_release(&mut self, party: &mut Party, member: usize) {
        self.release(Fighter::Party(member), party);
    }

    /// What monster `e` has on it, stolen or found.
    #[cfg(test)]
    pub fn on_it(&self, e: usize) -> &[u16] {
        &self.enemies[e].stolen
    }

    /// Marks monster `i` as felled by an overkill.
    #[cfg(test)]
    pub fn set_overkilled(&mut self, i: usize) {
        self.enemies[i].overkilled = true;
    }

    /// Whether monster `i` was felled by an overkill.
    #[cfg(test)]
    pub fn overkilled(&self, i: usize) -> bool {
        self.enemies[i].overkilled
    }

    /// Makes monster `i` another kind, for trying out scripts.
    #[cfg(test)]
    pub fn set_def(&mut self, i: usize, def: &'static MonsterDef) {
        (self.enemies[i].def, self.enemies[i].mp) = (def, def.mp);
    }

    #[cfg(test)]
    pub fn set_enemy_mp(&mut self, e: usize, mp: u16) {
        self.enemies[e].mp = mp;
    }

    /// Monster `e`'s MP.
    #[cfg(test)]
    pub fn enemy_mp(&self, e: usize) -> u16 {
        self.enemies[e].mp
    }

    /// What a scroll left on monster `e`.
    #[cfg(test)]
    pub fn status_of(&self, e: usize) -> Option<Status> {
        self.status(Fighter::Enemy(e))
    }

    /// What party member `m` has.
    #[cfg(test)]
    pub fn party_status(&self, m: usize) -> Option<Status> {
        self.status(Fighter::Party(m))
    }

    /// Whether party member `m` may be left with `status` this time.
    #[cfg(test)]
    pub fn try_catch(&mut self, m: usize, status: Status, party: &Party) -> bool {
        self.catches(Fighter::Party(m), status, party)
    }

    /// Gives party member `m` `status`.
    #[cfg(test)]
    pub fn give_status(&mut self, m: usize, status: Status) {
        self.afflict(Fighter::Party(m), status);
    }

    /// What monster `e` has over its head, one of `EMOTES`.
    #[cfg(test)]
    pub fn emote_of(&self, e: usize) -> Option<u8> {
        self.enemies[e].emote
    }

    /// The scroll a monster is casting, while it plays.
    #[cfg(test)]
    pub fn casting(&self) -> Option<usize> {
        match self.phase {
            Phase::Act(play, _) => play.scroll(),
            _ => None,
        }
    }

    /// The item a monster is using on its side, while it plays.
    #[cfg(test)]
    pub fn using(&self) -> Option<usize> {
        self.using
    }

    /// What was left goes in the bag and the Cards.
    #[cfg(test)]
    pub fn take_drops(&mut self, inventory: &mut [u8], cards: &mut cards::Collection) {
        self.collect(inventory, cards);
    }

    /// What monster `e` leaves behind as it falls, alone: items, cards.
    #[cfg(test)]
    pub fn leaves(&mut self, e: usize) -> (u32, u32) {
        (self.dropped, self.dropped_cards) = ([0; ITEM_COUNT], [0; CARD_COUNT]);
        self.levelled_cards = [0; CARD_COUNT];
        self.decide(e, self.enemies[e].def.dead);
        let sum = |counts: &[u8]| counts.iter().map(|&n| u32::from(n)).sum();
        (sum(&self.dropped), sum(&self.dropped_cards))
    }

    /// The numbers rising over heads: HP back, damage, MP back and taken.
    #[cfg(test)]
    pub fn numbers(&self) -> [std::vec::Vec<u16>; 4] {
        // An overkill's is damage too.
        let of = |kind: Number| {
            let as_damage = |n| {
                if matches!(n, Number::Overkill | Number::Sneak) {
                    Number::Damage
                } else {
                    n
                }
            };
            let numbers = self
                .popups
                .iter()
                .filter(move |p| as_damage(p.kind) == kind);
            numbers.map(|p| p.value).collect()
        };
        [
            of(Number::Hp),
            of(Number::Damage),
            of(Number::Mp),
            of(Number::MpLost),
        ]
    }

    /// What Left does for whoever's turn it is, if anything.
    #[cfg(test)]
    pub fn offers(&self, party: &Party) -> Option<&'static str> {
        let (e, n) = (self.phase == Phase::Command).then(|| self.offered(party))??;
        Some(self.enemies[e].offers[n].word)
    }

    /// What whoever's turn it is can do by Left: which foe's, and which of
    /// its offers.
    #[cfg(test)]
    pub fn offer(&self, party: &Party) -> Option<(usize, usize)> {
        self.offered(party)
    }

    /// What taking up foe `e`'s offer `n` runs.
    #[cfg(test)]
    pub fn offer_ops(&self, (e, n): (usize, usize)) -> &[Op] {
        let offer = &self.enemies[e].offers[n];
        let ops = &offer.ops[usize::from(offer.start)..];
        let end = ops.iter().position(|op| *op == Op::End);
        &ops[..end.unwrap_or(ops.len())]
    }

    #[cfg(test)]
    pub fn enemy_name(&self, i: usize) -> &str {
        self.enemies[i].def.name
    }

    /// Battle time between `who`'s turns.
    #[cfg(test)]
    pub fn delay_of(&self, who: Fighter, party: &Party) -> u32 {
        self.delay(who, party)
    }

    #[cfg(test)]
    pub fn enemy_count(&self) -> usize {
        self.enemies.len()
    }

    #[cfg(test)]
    pub fn message(&self) -> &str {
        &self.message
    }

    /// What winning brought, once it's won, a line after another.
    #[cfg(test)]
    pub fn result(&self) -> Option<std::string::String> {
        let lines = self.results.iter().map(|(line, ..)| line.as_str());
        let lines: Vec<&str> = lines.collect();
        matches!(self.phase, Phase::Won(_)).then(|| lines.join(" "))
    }

    /// The party member choosing what to do: a bot's cue, see
    /// [`Battle::choose`].
    #[cfg(test)]
    pub fn choosing(&self) -> Option<usize> {
        match (self.phase, self.turn) {
            (Phase::Command, Fighter::Party(m)) => Some(m),
            _ => None,
        }
    }

    /// The monsters (a bit mask) party member `m` doing `skill` at monster
    /// `target` would reach, for a bot.
    #[cfg(test)]
    pub fn would_reach(&self, party: &Party, m: usize, skill: usize, target: usize) -> u8 {
        match self.aim_of(party, m, skill) {
            Aim::One => 1 << target,
            Aim::All => self.targets().fold(0, |mask, e| mask | 1 << e),
            Aim::Reach(doer, reach) => self.reached(doer, reach, target),
        }
    }

    /// The foes standing: which, their HP and most HP, and whether a
    /// mirror would turn a spell back; no points but secret ones seen.
    #[cfg(test)]
    pub fn foes(&self) -> impl Iterator<Item = (usize, u16, u16, bool)> + '_ {
        let foes = self.targets().filter(|&e| {
            let enemy = &self.enemies[e];
            enemy.of.is_none() || enemy.secret
        });
        foes.map(|e| {
            let enemy = &self.enemies[e];
            (e, enemy.hp, enemy.max_hp, enemy.mirror > 0)
        })
    }

    /// Puts the menus on `choice`, for a bot: the next A does it, as a
    /// player's would.
    #[cfg(test)]
    pub fn choose(&mut self, choice: Choice) {
        if !matches!(self.turn, Fighter::Party(_)) {
            return;
        }
        self.with = None;
        self.phase = match choice {
            Choice::Attack(enemy) => Phase::Target {
                enemy,
                item: None,
                skill: None,
            },
            Choice::Skill(skill, Fighter::Enemy(enemy)) => Phase::Target {
                enemy,
                item: None,
                skill: Some(skill),
            },
            Choice::Skill(skill, Fighter::Party(member)) => Phase::SkillTarget { skill, member },
            Choice::Item(item, who) => Phase::ItemTarget { item, who },
            Choice::Call(skill, card) => {
                let star = skills::def(skill).kind != Kind::Call;
                self.calling = Some(case::Calling::new(star).on(card));
                Phase::Call(skill)
            }
            Choice::Song(_) => Phase::Flute,
            Choice::Limit(foe) => Phase::LimitTarget(foe),
            Choice::Offer(e, n) => Phase::Offer(e, n),
            Choice::Defend => Phase::Confirm(Sure::Defend),
        };
    }

    /// Where party member `i` stands.
    #[cfg(test)]
    pub fn spot(&self, i: usize) -> Point {
        self.at(Fighter::Party(i))
    }

    /// Party member `m` stands so far from the first monster.
    #[cfg(test)]
    pub fn stand(&mut self, m: usize, from: Point) {
        self.spots[m] = self.enemies[0].at + from;
    }

    /// Battle time until `who`'s next turn.
    #[cfg(test)]
    pub fn wait_of(&self, who: Fighter) -> u32 {
        self.wait[Self::slot(who)]
    }

    /// `who`'s next turn this far away from now on.
    #[cfg(test)]
    pub fn set_wait(&mut self, who: Fighter, wait: u32) {
        self.wait[Self::slot(who)] = wait;
    }

    /// The skill of the blow `who` holds back, if they do.
    #[cfg(test)]
    pub fn holding(&self, who: Fighter) -> Option<usize> {
        self.held[Self::slot(who)].map(|held| held.skill)
    }

    /// Whether a party member is choosing what to do.
    #[cfg(test)]
    pub fn commanding(&self) -> bool {
        self.phase == Phase::Command
    }

    /// Whether HP and damage vary by [`SPREAD`] from now on.
    #[cfg(test)]
    pub fn set_steady(&mut self, steady: bool) {
        self.steady = steady;
    }

    /// The small words over numbers rising over heads.
    #[cfg(test)]
    pub fn popup_words(&self) -> Vec<&'static str> {
        let word = |p: &Popup| match p.kind {
            Number::Overkill => Some("OVERKILL"),
            Number::Sneak => Some("SNEAK"),
            Number::Immune => Some("IMMUNE"),
            Number::Resist => Some("RESIST"),
            Number::Weak => Some("WEAK"),
            _ => None,
        };
        self.popups.iter().filter_map(word).collect()
    }

    /// What the numbers rising over heads say.
    #[cfg(test)]
    pub fn popup_texts(&self) -> Vec<String> {
        self.popups
            .iter()
            .map(|p| p.text().as_str().into())
            .collect()
    }

    /// Where on `screen` those numbers are drawn, the oldest first.
    #[cfg(test)]
    pub fn popup_areas(&self, screen: Rectangle) -> Vec<Rectangle> {
        let area = |(i, p): (usize, &Popup)| {
            let size = Size::new(p.span().len() as u32, CHAR.height);
            Rectangle::new(self.popup_at(i, screen), size)
        };
        self.popups.iter().enumerate().map(area).collect()
    }

    /// How far up those numbers are, the oldest first.
    #[cfg(test)]
    pub fn popup_rises(&self) -> Vec<i32> {
        self.popups.iter().map(Popup::rise).collect()
    }

    /// How often Card takes a monster from now on.
    #[cfg(test)]
    pub fn set_capture_chance(&mut self, chance: u32) {
        self.capture_chance = Some(chance);
    }

    /// How often every weapon kills outright from now on.
    #[cfg(test)]
    pub fn set_kill_chance(&mut self, chance: u32) {
        self.kill_chance = Some(chance);
    }

    /// Monster `e` up again, and if `fresh`, as if it had never been asleep.
    #[cfg(test)]
    pub fn wake(&mut self, e: usize, fresh: bool) {
        self.cure(Fighter::Enemy(e));
        if fresh {
            self.enemies[e].lulled = 0;
        }
    }

    /// Whether statuses always stick from now on.
    #[cfg(test)]
    pub fn set_sure_statuses(&mut self, sure: bool) {
        self.sure_statuses = sure;
    }

    /// Whoever's turn it is does nothing.
    #[cfg(test)]
    pub fn skip(&mut self) {
        self.phase = Phase::Show(0);
    }

    /// Foe 0's done its attack, as far as copying goes.
    #[cfg(test)]
    pub fn foe_attacked(&mut self) {
        self.did(Fighter::Enemy(0), Did::Attack);
    }

    /// What party member `m` would copy, doing `mime`.
    #[cfg(test)]
    pub fn would_mime(&self, m: usize, mime: usize) -> Option<Name> {
        self.mimed(Fighter::Party(m), mime).map(Did::name)
    }

    /// The cursor on `skill` in party member `m`'s list.
    #[cfg(test)]
    pub fn pick(&mut self, party: &Party, m: usize, skill: usize) {
        self.phase = Phase::Skill(self.skill_cursor(party, m, skill));
    }

    /// The element of the spell a monster's casting at the party now.
    #[cfg(test)]
    pub fn spell_at_party(&self) -> Option<Spell> {
        match self.phase {
            Phase::Act(
                Played {
                    impact: Impact::Spell { spell, .. },
                    target: Fighter::Party(_),
                    ..
                },
                _,
            ) => Some(spell),
            _ => None,
        }
    }

    /// Whether the Cards are open to call from.
    #[cfg(test)]
    pub fn calling(&self) -> bool {
        matches!(self.phase, Phase::Call(_))
    }

    /// Puts the cursor there on `card`.
    #[cfg(test)]
    pub fn call_from(&mut self, card: usize) {
        self.calling.as_mut().unwrap().grid.cursor = card;
    }

    /// The battle's over, nobody having won.
    #[cfg(test)]
    pub fn break_off(&mut self) {
        self.phase = Phase::Ending(0);
    }
}
