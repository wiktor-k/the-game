//! Saves in the format's first version, which grew at its end over time:
//! the older a save, the more of the end is missing.

use super::*;

/// What these saves say after "TG".
pub const VERSION: u8 = 1;

impl Reader<'_> {
    /// The party as it was first kept: stats, with the level and experience
    /// there once were, and gear.
    fn old_party(&mut self) -> Option<Party> {
        let mut party = Party::new();
        for _ in 0..self.u8()? {
            let character = find(CHARACTER_IDS.iter().copied(), self.u32()?);
            let _level = self.u8()?;
            let [hp, max_hp, mp, max_mp] = [self.u16()?, self.u16()?, self.u16()?, self.u16()?];
            let _exp = self.take::<8>()?;
            let [attack, defense, speed] = [self.u16()?, self.u16()?, self.u16()?];
            let gear = self.gear()?;
            if let Some(c) = character {
                let _ = party.push(Stats {
                    hp,
                    max_hp,
                    mp,
                    max_mp,
                    attack,
                    defense,
                    speed,
                    gear,
                    ..Stats::new(c as u16)
                });
            }
        }
        Some(party)
    }

    /// Each one's scrolls in their weapon, skills learnt and affinity but
    /// for leaf magic, into `party` as read.
    fn old_skills(&mut self, party: &mut Party) -> Option<()> {
        for s in party.iter_mut() {
            s.scrolls = [self.socketed()?, self.socketed()?];
            s.learnt = self.learnt()?;
            let elements = self.take::<{ skills::LEAF }>()?;
            for (a, &b) in s.affinity.iter_mut().zip(&elements) {
                *a = b as i8;
            }
        }
        Some(())
    }

    /// Each one's affinity for leaf magic.
    fn old_leaf(&mut self, party: &mut Party) -> Option<()> {
        for s in party.iter_mut() {
            s.affinity[skills::LEAF] = self.u8()? as i8;
        }
        Some(())
    }

    /// Each one's bad scroll being purified in their charm, and its AP.
    fn old_charms(&mut self, party: &mut Party) -> Option<()> {
        for s in party.iter_mut() {
            let (scroll, ap) = (self.u32()?, self.u16()?);
            s.charm = find(ITEM_IDS, scroll).map(|scroll| Socketed {
                scroll: scroll as u16,
                ap,
                gained: 0,
            });
        }
        Some(())
    }
}

/// A save of this version, after the length.
pub fn read(r: &mut Reader) -> Option<Save> {
    let (ticks, map, feet, level, dir, gold) = r.place()?;
    let (flags, (mut inventory, _)) = (r.flags()?, r.bag()?);
    let mut party = r.old_party()?;
    // From here on, saves older still end somewhere.
    let order = r.u32().unwrap_or(0);
    // As they come, until their own arrows and experience are read.
    let mut cards = Collection::default();
    for _ in 0..r.u8().unwrap_or(0) {
        let (card, count) = (r.u32()?, r.u8()?);
        if let Some(c) = find(CARD_IDS, card) {
            for _ in 0..count {
                cards.add(Card::plain(c));
            }
        }
    }
    let mut hand = heapless::Vec::new();
    for _ in 0..r.u8().unwrap_or(0) {
        if let Some(c) = find(CARD_IDS, r.u32()?) {
            let _ = hand.push((c as u8, BEST));
        }
    }
    let mut taken = Taken::new();
    for _ in 0..r.u8().unwrap_or(0) {
        let (who, card) = (r.u32()?, r.u32()?);
        if let Some(c) = find(CARD_IDS, card) {
            let _ = taken.push((who, Card::plain(c)));
        }
    }
    let mut bench = r.old_party().unwrap_or_default();
    // Scales from before they were an item go in the bag.
    let scales = r.u32().unwrap_or(0).min(u8::MAX.into()) as u8;
    items::add(&mut inventory, SCALE, scales);
    let _ = r
        .old_skills(&mut party)
        .and_then(|()| r.old_skills(&mut bench));
    let _ = r.old_leaf(&mut party).and_then(|()| r.old_leaf(&mut bench));
    let _ = r
        .old_charms(&mut party)
        .and_then(|()| r.old_charms(&mut bench));
    // Cards' own arrows and experience.
    if let Some((own, won, _)) = r.cards() {
        (cards, taken) = (own, won);
    }
    let wins = r.wins().unwrap_or_default();
    // The levels of the hand's cards.
    if let Some(n) = r.u8()
        && usize::from(n) == hand.len()
    {
        for (_, level) in hand.iter_mut() {
            *level = r.u8()?;
        }
    }
    let journal = r.journal().unwrap_or_default();
    Some(Save {
        journal,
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
        party,
        bench,
        order,
        unseen: Unseen::default(),
    })
}

#[cfg(test)]
mod tests {
    use super::{super::tests::save, *};

    impl Writer {
        /// How many, then each one's stats and gear.
        fn old_party(&mut self, party: &Party) {
            self.put(&[party.len() as u8]);
            for s in party {
                self.name(CHARACTER_IDS[usize::from(s.character)]);
                // Where the level was, kept for older saves.
                self.put(&[1]);
                for n in [s.hp, s.max_hp, s.mp, s.max_mp] {
                    self.put(&n.to_le_bytes());
                }
                // And EXP.
                self.put(&[0; 8]);
                for n in [s.attack, s.defense, s.speed] {
                    self.put(&n.to_le_bytes());
                }
                for piece in s.gear {
                    match piece {
                        Some(item) => self.name(ITEM_IDS[usize::from(item)]),
                        None => self.put(&[0; 4]),
                    }
                }
            }
        }

        /// Each one's skills: the scrolls in their weapon, the skills learnt,
        /// their affinity.
        fn old_skills(&mut self, party: &Party) {
            for s in party {
                for slot in s.scrolls {
                    match slot {
                        Some(slot) => {
                            self.name(ITEM_IDS[usize::from(slot.scroll)]);
                            self.put(&slot.ap.to_le_bytes());
                            self.put(&[slot.gained]);
                        }
                        None => self.put(&[0; 7]),
                    }
                }
                let learnt = || (0..SKILL_COUNT).filter(|&k| s.learnt[k] > 0);
                self.put(&[learnt().count() as u8]);
                for k in learnt() {
                    self.name(SKILL_IDS[k]);
                    self.put(&[s.learnt[k]]);
                }
                // The elements'; leaf, added later, at the end.
                for &a in &s.affinity[..skills::LEAF] {
                    self.put(&[a as u8]);
                }
            }
        }

        /// Each one's affinity for leaf magic.
        fn old_leaf(&mut self, party: &Party) {
            for s in party {
                self.put(&[s.affinity[skills::LEAF] as u8]);
            }
        }

        /// Each one's bad scroll being purified in their charm, and its AP.
        fn old_charms(&mut self, party: &Party) {
            for s in party {
                match s.charm {
                    Some(charm) => {
                        self.name(ITEM_IDS[usize::from(charm.scroll)]);
                        self.put(&charm.ap.to_le_bytes());
                    }
                    None => self.put(&[0; 6]),
                }
            }
        }
    }

    /// `save` as this version wrote it.
    fn encode(save: &Save) -> heapless::Vec<u8, SAVE_SIZE> {
        let mut w = Writer(heapless::Vec::new());
        w.put(&MAGIC);
        w.put(&[VERSION]);
        w.put(&[0, 0]); // the length, once known
        w.put(&save.ticks.to_le_bytes());
        w.name(MAPS[save.map].id);
        w.put(&(save.feet.x as i16).to_le_bytes());
        w.put(&(save.feet.y as i16).to_le_bytes());
        let dir = DIRS.iter().position(|&d| d == save.dir).unwrap_or(0);
        w.put(&[save.level, dir as u8]);
        w.put(&save.gold.to_le_bytes());
        let flags = || (0..FLAG_COUNT).filter(|&f| save.flags[f]);
        w.put(&(flags().count() as u16).to_le_bytes());
        for f in flags() {
            w.name(FLAG_NAMES[f]);
        }
        let items = || (0..ITEM_COUNT).filter(|&i| save.inventory[i] > 0);
        w.put(&[items().count() as u8]);
        for i in items() {
            w.name(ITEM_IDS[i]);
            w.put(&[save.inventory[i]]);
        }
        w.old_party(&save.party);
        w.put(&save.order.to_le_bytes());
        // How many of each, as before cards had arrows of their own; those
        // and their experience after it all.
        let counts = save.cards.counts();
        let cards = || (0..CARD_COUNT).filter(|&c| counts[c] > 0);
        w.put(&[cards().count() as u8]);
        for c in cards() {
            w.name(CARD_IDS[c]);
            w.put(&[counts[c]]);
        }
        w.put(&[save.hand.len() as u8]);
        for &(c, _) in &save.hand {
            w.name(CARD_IDS[usize::from(c)]);
        }
        w.put(&[save.taken.len() as u8]);
        for &(who, c) in &save.taken {
            w.put(&who.to_le_bytes());
            w.name(CARD_IDS[usize::from(c.card)]);
        }
        w.old_party(&save.bench);
        // Where the snake's Scales were before they were an item.
        w.put(&0u32.to_le_bytes());
        w.old_skills(&save.party);
        w.old_skills(&save.bench);
        w.old_leaf(&save.party);
        w.old_leaf(&save.bench);
        w.old_charms(&save.party);
        w.old_charms(&save.bench);
        // Each card's own arrows and experience, by kind; those opponents
        // won, with who.
        w.put(&[cards().count() as u8]);
        for c in cards() {
            w.name(CARD_IDS[c]);
            let of = save.cards.of(c);
            w.put(&[of.len() as u8]);
            for &i in &of {
                let card = &save.cards.all[usize::from(i)];
                w.put(&[card.arrows, card.exp]);
            }
        }
        w.put(&[save.taken.len() as u8]);
        for &(who, c) in &save.taken {
            w.put(&who.to_le_bytes());
            w.name(CARD_IDS[usize::from(c.card)]);
            w.put(&[c.arrows, c.exp]);
        }
        // Games won against each opponent.
        w.put(&[save.wins.len() as u8]);
        for &(who, games) in &save.wins {
            w.put(&who.to_le_bytes());
            w.put(&[games]);
        }
        // The levels of the hand's cards.
        w.put(&[save.hand.len() as u8]);
        for &(_, level) in &save.hand {
            w.put(&[level]);
        }
        // The journal: the main goal, or 0; the favours and whether each is
        // done.
        match save.journal.goal {
            Some(n) => w.name(ERRANDS[usize::from(n)].id),
            None => w.put(&[0; 4]),
        }
        w.put(&[save.journal.favours.len() as u8]);
        for &(n, done) in &save.journal.favours {
            w.name(ERRANDS[usize::from(n)].id);
            w.put(&[u8::from(done)]);
        }
        w.seal()
    }

    /// All of it, read back, is as it was; nothing's new and no cards were
    /// set free, they didn't say.
    #[test]
    fn a_whole_one_comes_back_as_it_was() {
        let mut save = save();
        (save.unseen, save.cards.freed) = (Unseen::default(), 0);
        let back = Save::decode(&encode(&save)).expect("didn't load");
        assert_eq!(back.encode(), save.encode());
    }

    /// A charm's bad scroll and AP.
    const CHARM: usize = 6;

    /// `save` from before its last `cut` bytes were kept, loaded.
    fn older(save: &Save, cut: usize) -> Save {
        let mut old = encode(save);
        old.truncate(old.len() - 4 - cut);
        let len = (old.len() + 4) as u16;
        old[3..5].copy_from_slice(&len.to_le_bytes());
        let sum = hash(&old);
        let _ = old.extend_from_slice(&sum.to_le_bytes());
        Save::decode(&old).expect("didn't load")
    }

    /// The bytes the cards' own arrows and experience take, and what comes
    /// after them.
    fn tail(save: &Save) -> usize {
        let kinds = save.cards.counts().iter().filter(|&&n| n > 0).count();
        1 + 5 * kinds + 2 * save.cards.total() + 1 + 10 * save.taken.len() + wins(save)
    }

    /// How long the games won against opponents are, and the hand's levels
    /// and the journal after them.
    fn wins(save: &Save) -> usize {
        1 + 5 * save.wins.len() + 1 + save.hand.len() + journal(save)
    }

    /// How long the journal is, last.
    fn journal(save: &Save) -> usize {
        4 + 1 + 5 * save.journal.favours.len()
    }

    /// Saves from before the journal load with nothing in it.
    #[test]
    fn older_saves_have_no_journal() {
        let save = save();
        let back = older(&save, journal(&save));
        assert_eq!(back.journal, Journal::default());
        assert_eq!(back.wins, save.wins);
    }

    /// Saves from before the games won against opponents were kept load
    /// with none won.
    #[test]
    fn older_saves_have_no_wins() {
        let save = save();
        let back = older(&save, wins(&save));
        assert!(back.wins.is_empty());
        assert!(back.hand.iter().all(|&(_, level)| level == BEST));
        assert_eq!(back.taken.len(), 2);
    }

    /// Saves from before cards had arrows of their own load them as they
    /// come, those opponents won too.
    #[test]
    fn older_cards_come_plain() {
        let save = save();
        let back = older(&save, tail(&save));
        assert_eq!(back.cards.counts(), save.cards.counts());
        let plain = |c: &Card| *c == Card::plain(usize::from(c.card));
        assert!(back.cards.all.iter().all(plain));
        assert!(back.taken.iter().all(|(_, c)| plain(c)) && back.taken.len() == 2);
    }

    /// Saves from before leaf affinity (and charms) load, with what the
    /// characters start with.
    #[test]
    fn older_saves_have_no_leaf() {
        let save = save();
        let leaf = (save.party.len() + save.bench.len()) * (1 + CHARM) + tail(&save);
        let back = older(&save, leaf);
        let (was, rin) = (save.party[1].affinity, back.party[1].affinity);
        assert_eq!(rin[..skills::LEAF], was[..skills::LEAF]);
        assert_eq!(rin[skills::LEAF], Stats::new(1).affinity[skills::LEAF]);
        assert_eq!(back.party[1].charm, None);
    }

    /// Scales saved before they were an item come back in the bag.
    #[test]
    fn scales_from_older_saves_go_in_the_bag() {
        let save = save();
        let mut bytes = encode(&save);
        let len = usize::from(u16::from_le_bytes([bytes[3], bytes[4]]));
        let skills: usize = (save.party.iter().chain(&save.bench))
            .map(|s| 2 * 7 + 1 + 5 * s.learnt.iter().filter(|&&n| n > 0).count() + 4)
            .sum();
        let leaf = (save.party.len() + save.bench.len()) * (1 + CHARM) + tail(&save);
        let at = len - 4 - leaf - skills - 4;
        bytes[at..at + 4].copy_from_slice(&21u32.to_le_bytes());
        let sum = hash(&bytes[..len - 4]);
        bytes[len - 4..len].copy_from_slice(&sum.to_le_bytes());
        let back = Save::decode(&bytes).expect("didn't load");
        assert_eq!(back.inventory[SCALE], 21);
    }

    /// Saves from before cards (and the bench) still load, without any.
    #[test]
    fn older_saves_have_no_cards() {
        let save = Save {
            bench: Party::new(),
            ..save()
        };
        // Cut off after the order: the cards, the hand, the cards taken and
        // the bench go, each a count and entries (none on the bench), and
        // the Scales.
        let cards = save.cards.counts().iter().filter(|&&n| n > 0).count();
        let skills: usize = (save.party.iter())
            .map(|s| 2 * 7 + 1 + 5 * s.learnt.iter().filter(|&&n| n > 0).count() + 4)
            .sum();
        let after = 1 + 5 * cards + 1 + 4 * save.hand.len() + 1 + 8 * save.taken.len() + 1 + 4;
        let after = after + skills + save.party.len() * (1 + CHARM) + tail(&save);
        let back = older(&save, after);
        assert_eq!(back.cards.total(), 0);
        assert!(back.hand.is_empty() && back.taken.is_empty() && back.bench.is_empty());
        assert_eq!((back.order, back.inventory[SCALE]), (7, 0));
    }
}
