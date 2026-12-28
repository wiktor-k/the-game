//! What a battle brings: drops, thefts, cards, AP, what was practised.

use super::*;
use crate::rich;

/// What an overkill counts for, AP or HP towards mastering.
pub(super) fn overkill_bonus(n: u32) -> u32 {
    n * OVERKILL_BONUS / 100
}

/// What stealing an item there was `chance` in a hundred of counts towards
/// mastering Steal: the rarer, the more, from 1 to 10.
pub(crate) fn steal_practice(chance: u8) -> u16 {
    u16::from(100 - chance.min(100)).div_ceil(10).max(1)
}

/// What's said of something stolen, "Stole Apple", its icon before it, or a
/// coin.
pub(crate) fn stole(loot: defs::Loot) -> Line {
    use defs::Loot;
    let mut line = Line::new();
    let gain = match loot {
        Loot::Item(item) => Gain::Item(item.into()),
        Loot::Card(card) => Gain::Card(card.into()),
        Loot::Gold(gold) => {
            let _ = write!(line, "Stole ${gold}");
            return line;
        }
    };
    let name = match gain {
        Gain::Card(card) => crate::assets::CARDS[card].name,
        Gain::Item(item) => ITEMS[item].name,
        Gain::Cards => "",
    };
    let _ = write!(line, "Stole {}{name}", rich::icon_char(gain));
    line
}

/// What's said of the scrolls that taught `skill`, gone from those `left`
/// of what they `had`. Two scrolls of a spell or technique learn and master
/// it together, and crumble together, but one burned into the weapon, that
/// stays; a gain's, each its own.
fn crumble(
    skill: usize,
    had: &[Option<skills::Socketed>],
    left: &[Option<skills::Socketed>],
) -> &'static str {
    let of = |s: Option<skills::Socketed>| {
        s.and_then(|s| skills::taught(usize::from(s.scroll))) == Some(skill)
    };
    let gone = |&(had, left): &(&_, &Option<_>)| of(*had) && left.is_none();
    match had.iter().zip(left).filter(gone).count() {
        2.. if !matches!(SKILLS[skill].kind, Kind::Gain(..)) => "Both scrolls crumble away.",
        _ => "The scroll crumbles away.",
    }
}

/// Has `stats` master what they've used enough: a line for each.
pub(crate) fn mastered(stats: &mut Stats) -> heapless::Vec<Line, { skills::MAX_SLOTS }> {
    let had = stats.scrolls;
    let mastered = stats.master().into_iter();
    let line = |skill: usize| {
        let mut line = Line::new();
        let _ = write!(line, "{} mastered {}!", stats.name, SKILLS[skill].name);
        let _ = write!(line, " {}", crumble(skill, &had, &stats.scrolls));
        line
    };
    mastered.map(line).collect()
}

impl Battle {
    pub(super) fn win(&mut self, party: &mut Party, gold: &mut u32, inventory: &mut [u8]) -> Sfx {
        // Nothing for one that ran away, or was turned into its card.
        let beaten = || self.enemies.iter().filter(|e| !e.fled && !e.captured);
        let found: u32 = beaten().map(|e| u32::from(e.def.gold)).sum();
        let ap = |e: &Enemy| match e.overkilled {
            true => overkill_bonus(e.def.ap.into()),
            false => e.def.ap.into(),
        };
        let ap: u32 = beaten().map(ap).sum();
        *gold += found;
        // What was gained, if anything: no line for nothing, nor for AP
        // with no scroll to learn from.
        let learning = party.iter().any(|s| {
            let slots = (0..MAX_SLOTS).any(|n| s.learning(n).is_some() || s.stuck(n));
            s.hp > 0 && (slots || s.charm.is_some())
        });
        let ap = if learning { ap } else { 0 };
        // One line for it all, "Got Apple, 3 AP and $100" (a coin for $,
        // the apple's icon before it), and no note for what's in it.
        let mut parts: heapless::Vec<heapless::String<24>, 10> = heapless::Vec::new();
        let first = self.drops.first().map(|&(gain, _)| gain);
        for (gain, n) in core::mem::take(&mut self.drops) {
            let mut part = heapless::String::new();
            let _ = part.push(rich::icon_char(gain));
            let _ = match gain {
                Gain::Item(item) => write!(part, "{}", ITEMS[item].name),
                Gain::Card(card) => write!(part, "{} card", crate::assets::CARDS[card].name),
                Gain::Cards => write!(part, "cards"),
            };
            if n > 1 {
                let _ = write!(part, " x{n}");
            }
            let _ = parts.push(part);
        }
        if ap > 0 {
            let mut part = heapless::String::new();
            let _ = write!(part, "{ap} AP");
            let _ = parts.push(part);
        }
        if found > 0 {
            let mut part = heapless::String::new();
            let _ = write!(part, "${found}");
            let _ = parts.push(part);
        }
        if let Some((last, rest)) = parts.split_last() {
            let mut line = heapless::String::new();
            let _ = line.push_str("Got ");
            for (i, part) in rest.iter().enumerate() {
                let _ = write!(line, "{}{part}", if i > 0 { ", " } else { "" });
            }
            let _ = match rest.is_empty() {
                true => write!(line, "{last}"),
                false => write!(line, " and {last}"),
            };
            let _ = self.results.push((line, false, first));
        }
        // The standing learn from their scrolls.
        let mut sound = Sfx::Win;
        for stats in party.iter_mut().filter(|s| s.hp > 0) {
            let had = stats.scrolls;
            for skill in stats.teach(ap) {
                let def = &SKILLS[skill];
                let mut line = heapless::String::new();
                let _ = write!(line, "{} learnt {}!", stats.name, def.name);
                if let Kind::Gain(growth, n) = def.kind {
                    let _ = write!(line, " {} +{n}", growth.short());
                }
                let _ = write!(line, " {}", crumble(skill, &had, &stats.scrolls));
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
        }
        // A bad scroll in a charm, purified by all of the AP, and one stuck
        // in a weapon, worked loose by it.
        for stats in party.iter_mut().filter(|s| s.hp > 0) {
            for loose in stats.loosen(ap) {
                items::add(inventory, loose, 1);
                let mut line = heapless::String::new();
                let _ = write!(line, "{} came loose!", ITEMS[loose].name);
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
            let Some(bad) = stats.charm.map(|c| usize::from(c.scroll)) else {
                continue;
            };
            if let Some(clean) = stats.cleanse(ap) {
                items::add(inventory, clean, 1);
                let mut line = heapless::String::new();
                let _ = write!(
                    line,
                    "{} purified into {}!",
                    ITEMS[bad].name, ITEMS[clean].name
                );
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
        }
        // And master what they've used enough.
        for stats in party.iter_mut() {
            for line in mastered(stats) {
                let _ = self.results.push((line, true, None));
                sound = Sfx::LevelUp;
            }
        }
        for stats in party.iter_mut().filter(|s| s.hp == 0) {
            // Back on their feet, barely.
            stats.hp = 1;
        }
        self.message.clear();
        self.phase = Phase::Won(0);
        sound
    }

    /// Puts what fallen monsters left behind in the bag, and in
    /// [`Battle::drops`]: whether there was anything.
    pub(super) fn collect(&mut self, inventory: &mut [u8], cards: &mut cards::Collection) -> bool {
        let items = core::mem::replace(&mut self.dropped, [0; ITEM_COUNT]);
        let cards_left = core::mem::replace(&mut self.dropped_cards, [0; CARD_COUNT]);
        let mut levelled = core::mem::replace(&mut self.levelled_cards, [0; CARD_COUNT]);
        let mut any = false;
        let gains = (items.into_iter().enumerate())
            .map(|(item, n)| (Gain::Item(item), n))
            .chain((cards_left.into_iter().enumerate()).map(|(card, n)| (Gain::Card(card), n)))
            .filter(|&(_, n)| n > 0);
        for (gain, n) in gains {
            match gain {
                Gain::Item(item) => _ = items::add(inventory, item, n),
                Gain::Card(card) => {
                    for _ in 0..n {
                        let mut new = cards::Card::new(card, &mut self.rng);
                        if levelled[card] > 0 {
                            levelled[card] -= 1;
                            new.exp = cards::LEVELS[0];
                        }
                        cards.add(new);
                    }
                }
                Gain::Cards => {}
            }
            // The same from two monsters: once, how many in all.
            match self.drops.iter_mut().find(|(g, _)| *g == gain) {
                Some((_, count)) => *count = count.saturating_add(n),
                None => drop(self.drops.push((gain, n))),
            }
            any = true;
        }
        any
    }

    /// Whether a drop of `chance` in a hundred comes up, if none has yet;
    /// `twice`, with two goes, so as if the rarer of two lots were left.
    pub(super) fn drop(&mut self, dropped: &mut bool, chance: u8, twice: bool) -> bool {
        let mut roll = || self.roll() % 100 < u32::from(chance);
        let hit = !*dropped && (roll() || twice && roll());
        *dropped |= hit;
        hit
    }

    pub(super) fn steal(
        &mut self,
        who: Fighter,
        target: Fighter,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        match (who, target) {
            (Fighter::Party(m), Fighter::Enemy(e)) => {
                if self.enemies[e].steals.is_empty() {
                    self.say(format_args!("Nothing to steal."));
                    return Sfx::Denied;
                }
                let goes = (self.practising).map_or(1, |(_, s)| party[m].goes(s));
                let list = self.enemies[e].steals.clone();
                for (n, &(item, chance)) in list.iter().enumerate() {
                    if !(0..goes).any(|_| self.roll() % 100 < u32::from(chance)) {
                        continue;
                    }
                    self.enemies[e].steals.remove(n);
                    items::add(inventory, item.into(), 1);
                    self.say(format_args!("{}", stole(defs::Loot::Item(item))));
                    self.practise(party, steal_practice(chance));
                    return Sfx::Item;
                }
                self.say(format_args!("Couldn't steal."));
                Sfx::Denied
            }
            (Fighter::Enemy(e), Fighter::Party(_)) => {
                let name = self.enemies[e].def.name;
                let stealable =
                    |i: &usize| inventory[*i] > 0 && !matches!(ITEMS[*i].effect, Effect::Key);
                let count = (0..ITEM_COUNT).filter(stealable).count();
                if count == 0 || self.enemies[e].stolen.is_full() || !self.lands(who, target, party)
                {
                    self.say(format_args!("{name} couldn't steal."));
                    return Sfx::Denied;
                }
                let pick = self.roll() as usize % count;
                let Some(item) = (0..ITEM_COUNT).filter(stealable).nth(pick) else {
                    return Sfx::Denied;
                };
                inventory[item] -= 1;
                let _ = self.enemies[e].stolen.push(item as u16);
                let icon = rich::icon_char(Gain::Item(item));
                self.say(format_args!("{name} stole {icon}{}", ITEMS[item].name));
                Sfx::Item
            }
            _ => Sfx::Denied,
        }
    }

    /// What a skill being used took off a foe or healed, `hp`, towards its
    /// user mastering it.
    /// `who` tries to steal from `target`: the party from a monster, what's
    /// on its list, rarest first, each its chance (more goes at each with Steal
    /// mastered, see [`Stats::goes`]), the rarer the more towards mastering it; or a monster
    /// from the party's bag, anything but key items, if its luck lets it.
    /// What happened is said; its sound.
    /// Monster `who` takes `item` for good: from the bag, or off whoever
    /// wears it, said so.
    pub(super) fn snatch(
        &mut self,
        who: Fighter,
        item: usize,
        party: &mut Party,
        inventory: &mut [u8],
    ) -> Sfx {
        let Fighter::Enemy(e) = who else {
            return Sfx::Denied;
        };
        let name = self.enemies[e].def.name;
        if !crate::items::lose(item, party, inventory) {
            self.say(format_args!("{name} found nothing."));
            return Sfx::Denied;
        }
        self.say(format_args!("{name} took the {}!", ITEMS[item].name));
        Sfx::Item
    }

    /// Party member `m` tries to turn monster `e` into its card: the
    /// likelier the more of its HP it's lost. Taken, it's beaten, but
    /// leaves only the card.
    pub(super) fn capture(&mut self, e: usize, party: &mut Party) -> Sfx {
        let Some(card) = self.card_of(e) else {
            return Sfx::Denied;
        };
        let enemy = &self.enemies[e];
        let lost = u32::from(enemy.max_hp - enemy.hp.min(enemy.max_hp));
        let chance =
            CAPTURE_LEAST + (CAPTURE_MOST - CAPTURE_LEAST) * lost / u32::from(enemy.max_hp.max(1));
        #[cfg(test)]
        let chance = self.capture_chance.unwrap_or(chance);
        if self.roll() % 100 >= chance {
            self.say(format_args!("It slips free!"));
            return Sfx::Denied;
        }
        let enemy = &mut self.enemies[e];
        (enemy.hp, enemy.captured) = (0, true);
        self.dropped_cards[usize::from(card)] += 1;
        self.say(format_args!("Got {} card!", CARDS[usize::from(card)].name));
        self.popup(self.over(Fighter::Enemy(e)), card, Number::Card);
        // Mastered by captures.
        self.practise(party, CAPTURE_PRACTICE);
        Sfx::Item
    }

    /// Monster `e`'s card, for Card: none for a boss.
    pub(crate) fn card_of(&self, e: usize) -> Option<u16> {
        let def = self.enemies[e].def;
        def.card.filter(|_| !def.boss)
    }

    pub(super) fn practise(&self, party: &mut Party, hp: u16) {
        if let Some((m, skill)) = self.practising {
            party[m].practise(skill, hp);
        }
    }

    /// What winning brought, as lines for notes, whether each lingers, and
    /// what the "Got" one names first.
    pub fn take_results(&mut self) -> heapless::Vec<(Line, bool, Option<Gain>), 8> {
        core::mem::take(&mut self.results)
    }
}
