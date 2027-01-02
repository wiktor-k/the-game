//! Saves in the format's older versions. The first grew at its end over
//! time: the older a save, the more of the end is missing. The second is as
//! now, but for flags and items, which it names by hashes.

use super::*;
use crate::assets::{OWN_IDS, SCALE};

/// What these saves say after "TG".
pub const FIRST: u8 = 1;
pub const NAMED: u8 = 2;

/// Flags the first saves have under another name, and what it was later.
const RENAMED: [(&str, &str); 4] = [
    ("snake-row-1", "snake-row-small"),
    ("snake-row-2", "snake-row-dark"),
    ("snake-row-3", "snake-row-home"),
    ("snake-row-4", "snake-row-strong"),
];

/// The names flags had in these saves, in the order of the numbers they
/// have got since (`saved.lisp`): whatever they're called now, their
/// numbers tell. It never changes: those that came later were never saved
/// by name.
const FLAGS: &str = "\
    catch:village:73 chest:bridge:3 chest:bridge:10 chest:burrow-cellar:3 chest:burrow-cellar:4 \
    chest:cave2:10 chest:cave2:11 chest:cave2:12 chest:cave2:13 chest:cave2:14 chest:cave2:15 \
    chest:cave3:6 chest:cave3:7 chest:cave-nook:3 chest:cave-nook:4 chest:cave:3 chest:cave:36 \
    chest:cave:37 chest:dojo:8 chest:forest:8 chest:forest:13 chest:forest:106 \
    chest:grod-system-domow:52 chest:home:9 chest:house-ben:5 chest:house-ben:6 \
    chest:house-elder:6 chest:shio-cabin:5 chest:shio-grotto:4 chest:shio-nook:4 \
    chest:shio-nook:5 chest:shio-passage:25 chest:shio-passage:26 chest:shio-passage:27 \
    chest:shio-passage:33 chest:shio-passage:35 chest:shio-seacave:4 chest:shio-seacave:5 \
    chest:shio-seacave:6 chest:shio-store3:3 chest:shio-store3:4 chest:shio-store3:5 \
    chest:shio-store:8 chest:shiohama:117 chest:shiohama:118 chest:shiohama:119 \
    chest:shiohama:134 chest:shiohama:143 chest:shop:5 chest:shrine-hall:3 chest:shrine:13 \
    chest:shrine:18 chest:trail:14 chest:trail:17 chest:trail:29 chest:trail:30 chest:trail:47 \
    chest:village:11 chest:village:17 chest:village:36 chest:village:67 plot:village:45 \
    plot:village:45:cabbage-seeds plot:village:45:carrot-seeds plot:village:45:idle1 \
    plot:village:45:idle2 plot:village:45:question-seed plot:village:45:ripe \
    plot:village:45:turnip-seeds plot:village:45:weeds plot:village:46 \
    plot:village:46:cabbage-seeds plot:village:46:carrot-seeds plot:village:46:idle1 \
    plot:village:46:idle2 plot:village:46:question-seed plot:village:46:ripe \
    plot:village:46:turnip-seeds plot:village:46:weeds plot:village:47 \
    plot:village:47:cabbage-seeds plot:village:47:carrot-seeds plot:village:47:idle1 \
    plot:village:47:idle2 plot:village:47:question-seed plot:village:47:ripe \
    plot:village:47:turnip-seeds plot:village:47:weeds plot:village:48 \
    plot:village:48:cabbage-seeds plot:village:48:carrot-seeds plot:village:48:idle1 \
    plot:village:48:idle2 plot:village:48:question-seed plot:village:48:ripe \
    plot:village:48:turnip-seeds plot:village:48:weeds plot:village:49:cabbage-seeds \
    plot:village:49:carrot-seeds plot:village:49:idle1 plot:village:49:idle2 \
    plot:village:49:question-seed plot:village:49:ripe plot:village:49:turnip-seeds \
    plot:village:49:weeds song:bridal song:frere song:joy song:lullaby song:mountain \
    song:raindrop song:raining song:sun song:twinkle tomorrow:egg-laid tomorrow:golden-laid \
    tomorrow:shio-cup tomorrow:shio-curry tomorrow:shio-fed tomorrow:shio-iced \
    tomorrow:stage-paid raining got-allowance asked-for-help got-amulet mom-card-found \
    mom-met-rin mom-met-hana mom-knows mom-heard got-eggs met-old-man ben-seeds ben-cabbage \
    elder-jar shop-basket dojo-jar tent-apples got-permit guard-moved well-unlocked got-steal \
    fed-fisher asked-stew errand-stew asked-carrots errand-carrots asked-takoyaki \
    errand-takoyaki met-rin dojo-blade-won got-draw-scroll egg-laid golden-laid got-lotus-charm \
    seen-rubble rubble-cleared wall-broken miner-anklet mine-power stairs-unlocked ore-1 ore-2 \
    ore-3 ore-4 ore-5 ore-6 ore-7 cyclops-beaten brought-gold-cup shop-restocked met-hunter \
    bear-beaten hunter-heard bear-away burrow-open snake-secret met-snake snake-row-small \
    snake-row-dark snake-row-home snake-row-strong snake-row-water snake-row-odd snake-row-prize \
    star-qube-given got-kappa-card got-club-card stage-paid ambush-done amulet-stolen \
    seen-master met-hana gold-cup-awake met-tetsu met-MIKSEN met-Slime-y slime stairs-unlocke \
    met-daichi soup-sent met-mizuki mizuki-asked kenji-asked sachi-asked met-tako \
    shio-fish-solved shio-iced met-ghost met-hoshi fuku-knows shio-lamp-lit shio-lamp-thanked \
    shio-spyglass shio-owes-net shio-net-hole shio-tide-at-six shio-brothers-done shio-race \
    shio-pepper shio-curry shio-fed shio-crane shio-vault-open shio-door-broken shio-seal-gone \
    shio-club-open shio-cup shio-cup-won ran-saw-herself ponta-short ponta-longer ponta-all \
    met-kiyo trail-drift trail-vine trail-camped shrine-dreamt trail-morning pass-seen \
    shrine-found shrine-open shrine-suzu shrine-daigo shrine-haru shrine-tome soup-eaten \
    shrine-sumire suzu-gave";

/// The items', the same.
const ITEMS_THEN: &str = "\
    onigiri apple egg golden-egg cookie yakitori noodles sushi honey roast-meat spring-water \
    ginseng mud-cookie grub-skewer eye-broth slime-jelly bog-water old-cheese shrimp fish \
    calamari octopus kelp wasabi curry-spice turnip-seeds carrot-seeds cabbage-seeds \
    question-seed turnip carrot cabbage gold-turnip tamago-sushi mochi takoyaki okonomiyaki \
    veggie-stew raw-meat meat-stew sashimi sea-curry kelp-roll hot-pot kelp-soba curry-udon \
    ramen gold-stew gold-sushi gold-mochi gold-tamago gold-ramen fire-scroll ice-scroll \
    thunder-scroll rock-scroll heal-scroll fury-scroll wall-scroll dash-scroll mind-scroll \
    life-scroll draw-scroll cut-scroll thief-scroll card-scroll call-scroll mirror-scroll \
    sap-scroll haste-scroll blood-scroll bane-scroll leak-scroll sloth-scroll skip-scroll \
    wheel-scroll scan-scroll petal-scroll double-scroll triple-scroll empty-scroll smoke-bomb \
    star-qube ore small-key gold-cup silver-cup soup-pot scale card-case club-card permit \
    fishing-rod pan-flute worms ninjaku katana big-sword dojo-blade sword harpoon bo-staff \
    amulet study-tome prayer-wand lotus-wand shrine-robe evening-bell night-fang thorn-blade \
    flam-katana kagutsuchi ink-harpoon akkorokamui snake-sword orochi bat-ninjaku nobusuma \
    skull-blade gashadokuro chain-mail rain-poncho sea-kimono sailor-tunic guard-ring \
    lotus-charm brawl-band iron-anklet ink-charm sprout-band dew-ring spyglass glass-charm \
    gull-feather coral-ring storm-ring ember-ring pearl-ring swift-boots cyclops-eye \
    Master-Obliterator";

/// The item `h` is hashed from the name of, by the one it has now or had.
pub(super) fn item(h: u32) -> Option<usize> {
    find(ITEM_IDS, h).or_else(|| by_name(ITEMS_THEN, h, &ITEM_NUMBERS))
}

/// Which of the game's lists `h` is, hashed from one of the names there
/// were `then`, by the `numbers` they have now.
fn by_name(then: &str, h: u32, numbers: &[Option<u16>]) -> Option<usize> {
    let number = find(then.split_whitespace(), h)? as u16;
    numbers.iter().position(|&n| n == Some(number))
}

impl Reader<'_> {
    /// The flags that are set, by the numbers they have got since.
    pub fn named_flags(&mut self) -> Option<Had> {
        let mut flags = [false; FLAG_NUMBERS_END];
        for _ in 0..self.u16()? {
            let name = self.u32()?;
            let new = RENAMED.iter().find(|(old, _)| hash(old.as_bytes()) == name);
            let name = new.map_or(name, |(_, new)| hash(new.as_bytes()));
            if let Some(n) = find(FLAGS.split_whitespace(), name) {
                flags[n] = true;
            }
        }
        Some(flags)
    }

    /// The bag: how many kinds of item, then each and how many; and the
    /// kinds as listed.
    pub fn named_bag(&mut self) -> Option<([u8; ITEM_COUNT], Listed)> {
        let (mut bag, mut listed) = ([0; ITEM_COUNT], Listed::new());
        for _ in 0..self.u8()? {
            let item = by_name(ITEMS_THEN, self.u32()?, &ITEM_NUMBERS);
            let count = self.u8()?;
            if let Some(i) = item {
                bag[i] = count.min(ITEMS[i].most);
            }
            let _ = listed.push(item.map(|i| i as u8));
        }
        Some((bag, listed))
    }

    /// Which items are new, of those the bag `listed`; none in a save that
    /// doesn't say.
    pub fn named_marks(&mut self, listed: &Listed) -> [bool; ITEM_COUNT] {
        let mut new = [false; ITEM_COUNT];
        for i in self.marks(listed).into_iter().flatten() {
            new[i] = true;
        }
        new
    }

    /// The party as it was first kept: stats, with the level and experience
    /// there once were, and gear.
    fn old_party<const N: usize>(&mut self) -> Option<heapless::Vec<Stats, N>> {
        let mut party = heapless::Vec::new();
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
    fn old_skills(&mut self, party: &mut [Stats]) -> Option<()> {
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
    fn old_leaf(&mut self, party: &mut [Stats]) -> Option<()> {
        for s in party.iter_mut() {
            s.affinity[skills::LEAF] = self.u8()? as i8;
        }
        Some(())
    }

    /// Each one's bad scroll being purified in their charm, and its AP.
    fn old_charms(&mut self, party: &mut [Stats]) -> Option<()> {
        for s in party.iter_mut() {
            let (scroll, ap) = (self.u32()?, self.u16()?);
            s.charm = item(scroll).map(|scroll| Socketed {
                scroll: scroll as u16,
                ap,
                gained: 0,
            });
        }
        Some(())
    }
}

/// An accessory had a slot for the Empty Scroll, before it went in weapons: back
/// in the bag.
pub fn empty_scrolls(mut save: Save) -> Save {
    for stats in save.party.iter_mut().chain(&mut save.bench) {
        let empty = |slot: &mut Socketed| ITEMS[usize::from(slot.scroll)].empty;
        if let Some(slot) = stats.charm.take_if(empty) {
            items::add(&mut save.inventory, slot.scroll.into(), 1);
        }
    }
    save
}

/// A save of the first version, after the length.
pub fn read(r: &mut Reader) -> Option<Save> {
    let (ticks, map, feet, level, dir, gold) = r.place()?;
    let (had, (mut inventory, _)) = (r.named_flags()?, r.named_bag()?);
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
    let mut bench: Others = r.old_party().unwrap_or_default();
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
    let mut held = HELD_START;
    garden(&had, 0, &mut held);
    let feet = grown(map, feet);
    Some(Save {
        held,
        journal,
        nights: 0,
        found: Found::default(),
        ticks,
        map,
        feet,
        level,
        dir,
        gold,
        flags: flags_now(&had),
        inventory,
        cards,
        hand,
        taken,
        wins,
        party,
        bench,
        waiting: 0,
        order,
        unseen: Unseen::default(),
        dice_level: 0,
        robbed: Robbed::new(),
        log: Log::default(),
        spots: [None; SPOT_NAMES.len()],
        moored: None,
    })
}

/// Where `feet` on `map` are now, saved before the world's map grew: what there
/// was of it is further right and down, with new lands round it.
pub fn grown(map: usize, feet: Point) -> Point {
    match MAPS[map].id {
        "overworld" => feet + Point::new(43, 48) * crate::map::TILE,
        _ => feet,
    }
}

/// The squares of the garden in the village, by their objects' numbers, and
/// the first of the flags each had till they kept what's there themselves:
/// whether what was there at first is gone, but for the last, bare from the
/// start; each seed's, sown there; two bits for how many nights it was bare;
/// whether it's ripe; and has weeds.
const SQUARES: [(&str, usize); 5] = [("45", 61), ("46", 70), ("47", 79), ("48", 88), ("49", 96)];

/// Has the garden's squares hold what the flags a save `had` said of them,
/// `nights` slept by then.
pub fn garden(had: &Had, nights: u16, held: &mut Held) {
    let today = crate::npc::today(nights);
    for (square, first) in SQUARES {
        let [
            gone,
            cabbage,
            carrot,
            idle1,
            idle2,
            question,
            ripe,
            turnip,
            weeds,
        ] = core::array::from_fn(|n| had[first + n]);
        // As it was at first, still.
        if !gone && square != "49" {
            continue;
        }
        let sown = [
            (cabbage, "cabbage-seeds"),
            (carrot, "carrot-seeds"),
            (question, "question-seed"),
            (turnip, "turnip-seeds"),
        ];
        let seed = sown.iter().find(|(sown, _)| *sown);
        let seed = seed.and_then(|(_, id)| ITEM_IDS.iter().position(|i| i == id));
        let crop = seed.and_then(|seed| ITEMS[seed].grows);
        let many = seed.map_or(0, |seed| ITEMS[seed].yields.unwrap_or(1));
        let bare = match weeds {
            true => 3,
            false => u32::from(idle1) + 2 * u32::from(idle2),
        };
        let day = match crop {
            Some(_) if ripe => 0,
            Some(_) => today,
            None => today.saturating_sub(bare),
        };
        for (name, now) in [
            ("bush", 0),
            ("bens", 0),
            ("crop", crop.map_or(0, |crop| u32::from(crop) + 1)),
            ("many", many.into()),
            ("day", day),
        ] {
            let own = OWN_IDS.iter().position(|own| {
                let own = own.strip_prefix("village:");
                own.and_then(|own| own.split_once(':')) == Some((square, name))
            });
            if let Some(own) = own {
                held[usize::from(OWN[own].held)] = now;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a flag or item, its number `n`, was called in these saves.
    fn was(then: &'static str, n: Option<u16>) -> Option<&'static str> {
        then.split_whitespace().nth(usize::from(n?))
    }

    /// The items there were.
    fn items_then() -> std::vec::Vec<usize> {
        let there = |&i: &usize| was(ITEMS_THEN, ITEM_NUMBERS[i]).is_some();
        (0..ITEM_COUNT).filter(there).collect()
    }

    /// A save of what there was: every other flag set.
    fn save() -> Save {
        let there = |f: usize| was(FLAGS, FLAG_NUMBERS[f]).is_some();
        Save {
            flags: core::array::from_fn(|f| f % 2 == 0 && there(f)),
            ..super::super::tests::save()
        }
    }

    impl Writer {
        /// The flags set and the items in the bag, by name.
        fn named(&mut self, save: &Save) {
            let flags = || (0..FLAG_COUNT).filter(|&f| save.flags[f]);
            self.put(&(flags().count() as u16).to_le_bytes());
            for f in flags() {
                self.name(was(FLAGS, FLAG_NUMBERS[f]).unwrap());
            }
            let items = || (0..ITEM_COUNT).filter(|&i| save.inventory[i] > 0);
            self.put(&[items().count() as u8]);
            for i in items() {
                self.name(was(ITEMS_THEN, ITEM_NUMBERS[i]).unwrap());
                self.put(&[save.inventory[i]]);
            }
        }

        /// How many, then each one's stats and gear.
        fn old_party(&mut self, party: &[Stats]) {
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
        fn old_skills(&mut self, party: &[Stats]) {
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
        fn old_leaf(&mut self, party: &[Stats]) {
            for s in party {
                self.put(&[s.affinity[skills::LEAF] as u8]);
            }
        }

        /// Each one's bad scroll being purified in their charm, and its AP.
        fn old_charms(&mut self, party: &[Stats]) {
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

    /// `save` as the second version wrote it: today's, but for the flags and
    /// items, and the marks of what's new, by name; and without how good
    /// the one playing dice is, that no cards rest, no monsters were taught,
    /// nobody was stolen from and no limit breaks were learnt, a byte each at
    /// the end, nor how many nights were slept, two, and that nothing was
    /// caught and no places are held, one each, nor what objects keep, nor that
    /// nobody laid any runes, three, nor what's been found out, and that the
    /// world's map has grown, and nothing waits at sea, one each.
    fn encode_named(save: &Save) -> heapless::Vec<u8, SAVE_SIZE> {
        let now = save.encode();
        let mut w = Writer(heapless::Vec::new());
        let start = 5 + 4 + 4 + 4 + 2 * 2 + 2 + 4;
        w.put(&now[..start]);
        w.0[2] = NAMED;
        w.named(save);
        let numbered = 2 + FLAG_NUMBERS_END.div_ceil(8) + 2 + ITEM_NUMBERS_END;
        let kinds = save.cards.counts().iter().filter(|&&n| n > 0).count();
        let mut kept = Writer(heapless::Vec::new());
        kept.kept(&save.held);
        let kept = kept.0.len();
        let after = kinds.div_ceil(8) + 1 + 1 + 1 + 1 + 1 + 1 + 2 + 1 + 1 + kept + 3 + 4 + 4;
        let marks = 2 + ITEM_NUMBERS_END.div_ceil(8);
        w.put(&now[start + numbered..now.len() - after - marks]);
        let items = (0..ITEM_COUNT).filter(|&i| save.inventory[i] > 0);
        w.marks(items.map(|i| save.unseen.is_new(Gain::Item(i))));
        w.put(&now[now.len() - after..now.len() - 9 - kept - 3 - 4 - 4]);
        w.seal()
    }

    /// Without runes laid, or skills out of them, nor anything found out, nor
    /// waiting at sea, or to walk along: those came later.
    fn unruned(save: &mut Save) {
        save.waiting = 0;
        save.moored = None;
        save.found = Found::default();
        let stats = &mut save.party[1];
        (stats.scrolls[0], stats.laid, stats.own) = (None, [None; _], [None; _]);
        stats.pieces = [None; _];
    }

    /// The same as it was, from the second version too: it was before dice.
    #[test]
    fn one_with_names_comes_back_as_it_was() {
        let mut save = save();
        save.dice_level = 0;
        save.nights = 0;
        save.cards.resting.clear();
        save.cards.taught.clear();
        save.robbed.clear();
        save.log.catches.clear();
        save.spots.fill(None);
        save.party[1].limit = None;
        unruned(&mut save);
        let old = encode_named(&save);
        assert_ne!(old, save.encode());
        let back = Save::decode(&old).expect("didn't load");
        assert_eq!(back.encode(), save.encode());
    }

    /// Saved before the garden's squares kept what's there themselves, they
    /// hold what their flags said, by the day it was.
    #[test]
    fn the_garden_is_as_it_was() {
        let mut save = save();
        (save.nights, save.held) = (6, HELD_START);
        unruned(&mut save);
        let was = |set: &[usize]| {
            let now = save.encode();
            let mut kept = Writer(heapless::Vec::new());
            kept.kept(&save.held);
            let mut w = Writer(heapless::Vec::new());
            w.put(&now[..now.len() - 4 - 4 - 3 - kept.0.len()]);
            // The flags' bits are after where the party stands.
            let flags = 5 + 4 + 4 + 4 + 2 * 2 + 2 + 4 + 2;
            for n in set {
                w.0[flags + n / 8] |= 1 << (n % 8);
            }
            Save::decode(&w.seal()).expect("didn't load").held
        };
        let of = |held: &Held, square: &str| {
            ["crop", "many", "day", "bush", "bens"].map(|name| {
                let id = format!("village:{square}:{name}");
                let own = OWN_IDS.iter().position(|own| *own == id).unwrap();
                held[usize::from(OWN[own].held)]
            })
        };
        let item = |id| ITEM_IDS.iter().position(|&i| i == id).unwrap() as u32 + 1;
        let start = |square| of(&HELD_START, square);
        // Nothing touched; the last one, bare from the start, counted nights.
        let held = was(&[]);
        assert_eq!(of(&held, "45"), start("45"));
        assert_eq!(of(&held, "46"), start("46"));
        assert_eq!(of(&held, "49"), [0, 0, 7, 0, 0]);
        // Turnips ripe where the cabbage was, carrots growing for the bush,
        // two bare nights, weeds, and a seed in the last.
        let held = was(&[61, 67, 68, 70, 72, 79, 83, 88, 96, 101]);
        assert_eq!(of(&held, "45"), [item("turnip"), 2, 0, 0, 0]);
        assert_eq!(of(&held, "46"), [item("carrot"), 2, 7, 0, 0]);
        assert_eq!(of(&held, "47"), [0, 0, 5, 0, 0]);
        assert_eq!(of(&held, "48"), [0, 0, 4, 0, 0]);
        assert_eq!(of(&held, "49"), [item("gold-turnip"), 1, 7, 0, 0]);
    }

    /// Saved on the world's map before it grew, the party's still at the same
    /// spot of it; saved since, or elsewhere, it stays where it was.
    #[test]
    fn the_world_grew() {
        let mut save = save();
        save.moored = None;
        let there = save.feet;
        let before = |save: &Save| {
            let now = save.encode();
            let mut w = Writer(heapless::Vec::new());
            w.put(&now[..now.len() - 4 - 3]);
            Save::decode(&w.seal()).expect("didn't load").feet
        };
        assert_eq!(before(&save), there);
        save.map = MAPS.iter().position(|map| map.id == "overworld").unwrap();
        assert_eq!(before(&save), there + Point::new(688, 768));
        let back = Save::decode(&save.encode()).expect("didn't load");
        assert_eq!(back.feet, there);
    }

    /// A flag saved under its older name is the one it's now.
    #[test]
    fn renamed_flags_are_kept() {
        for (old, new) in RENAMED {
            // Unless it's gone from the game.
            let Some(flag) = by_name(FLAGS, hash(new.as_bytes()), &FLAG_NUMBERS) else {
                continue;
            };
            let mut save = save();
            save.flags = [false; FLAG_COUNT];
            save.flags[flag] = true;
            let mut bytes = encode_named(&save);
            bytes.truncate(bytes.len() - 4);
            let name = hash(new.as_bytes()).to_le_bytes();
            let at = bytes.windows(4).position(|w| w == name).unwrap();
            bytes[at..at + 4].copy_from_slice(&hash(old.as_bytes()).to_le_bytes());
            let sum = hash(&bytes);
            let _ = bytes.extend_from_slice(&sum.to_le_bytes());
            let back = Save::decode(&bytes).expect("didn't load");
            assert_eq!(back.flags, save.flags, "{old}");
        }
    }

    /// What's new stays so by name: the game's lists put in another order,
    /// or an item gone from them, it's still the same ones. Saves from
    /// before there was any such thing load too.
    #[test]
    fn new_items_stay_new() {
        let mut save = save();
        save.cards.resting.clear();
        save.cards.taught.clear();
        save.robbed.clear();
        save.log.catches.clear();
        save.spots.fill(None);
        save.party[1].limit = None;
        unruned(&mut save);
        save.inventory = [0; ITEM_COUNT];
        let [a, b, c, other, more] = items_then()[..5].try_into().unwrap();
        (save.inventory[a], save.inventory[b], save.inventory[c]) = (1, 2, 1);
        save.unseen = Unseen::default();
        save.unseen.mark(Gain::Item(b));
        save.unseen.mark(Gain::Item(c));
        let name = |i: usize| was(ITEMS_THEN, ITEM_NUMBERS[i]).unwrap();
        // The save's bytes, `from` in them now `to`, sealed again.
        let changed = |cut: usize, from: &str, to: &str| {
            let bytes = encode_named(&save);
            let mut bytes = bytes[..bytes.len() - 4 - cut].to_vec();
            let from = hash(from.as_bytes()).to_le_bytes();
            let at = bytes.windows(4).position(|w| w == from).unwrap();
            bytes[at..at + 4].copy_from_slice(&hash(to.as_bytes()).to_le_bytes());
            let mut w = Writer(heapless::Vec::new());
            w.put(&bytes);
            Save::decode(&w.seal()).unwrap()
        };
        let new = |save: &Save| -> std::vec::Vec<usize> {
            let new = |&i: &usize| save.unseen.is_new(Gain::Item(i));
            (0..ITEM_COUNT).filter(new).collect()
        };
        // Listed by the names they had: as if one were another now.
        assert_eq!(new(&changed(0, name(a), name(other))), [b, c]);
        assert_eq!(new(&changed(0, name(b), name(more))), [c, more]);
        assert_eq!(new(&changed(0, name(b), "gone")), [c]);
        // Without what cards set free are worth, a byte; without the marks
        // before it: a byte for the items, more for the cards.
        let old = changed(1, name(a), name(a));
        assert_eq!((new(&old), old.cards.freed), (std::vec![b, c], 0));
        let kinds = (save.cards.counts().iter()).filter(|&&n| n > 0).count();
        let old = changed(2 + kinds.div_ceil(8), name(a), name(a));
        assert_eq!(new(&old), []);
        assert_eq!(old.inventory, save.inventory);
        assert_eq!(old.journal.favours, save.journal.favours);
    }

    /// `save` as the first version wrote it.
    fn encode(save: &Save) -> heapless::Vec<u8, SAVE_SIZE> {
        let mut w = Writer(heapless::Vec::new());
        w.put(&MAGIC);
        w.put(&[FIRST]);
        w.put(&[0, 0]); // the length, once known
        w.put(&save.ticks.to_le_bytes());
        w.name(MAPS[save.map].id);
        w.put(&(save.feet.x as i16).to_le_bytes());
        w.put(&(save.feet.y as i16).to_le_bytes());
        let dir = DIRS.iter().position(|&d| d == save.dir).unwrap_or(0);
        w.put(&[save.level, dir as u8]);
        w.put(&save.gold.to_le_bytes());
        w.named(save);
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
        save.dice_level = 0;
        save.nights = 0;
        save.cards.resting.clear();
        save.cards.taught.clear();
        save.robbed.clear();
        save.log.catches.clear();
        save.spots.fill(None);
        save.party[1].limit = None;
        unruned(&mut save);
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

    /// An Empty Scroll that was in an accessory's slot is in the bag; a bad one's
    /// still there.
    #[test]
    fn empty_scrolls_go_in_the_bag() {
        let index = |which: fn(&items::ItemDef) -> bool| ITEMS.iter().position(which).unwrap();
        for (scroll, left) in [(index(|i| i.empty), 1), (index(|i| i.bad.is_some()), 0)] {
            let mut save = save();
            save.inventory[scroll] = 0;
            save.party[0].charm = Some(Socketed {
                scroll: scroll as u16,
                ap: 0,
                gained: 0,
            });
            let back = Save::decode(&save.encode()).unwrap();
            assert_eq!(back.party[0].charm.is_none(), left == 1);
            assert_eq!(back.inventory[scroll], left);
        }
    }

    /// A piece worn when it was called something else is still on.
    #[test]
    fn renamed_items_are_known() {
        let mut renamed = 0;
        for i in items_then() {
            let name = was(ITEMS_THEN, ITEM_NUMBERS[i]).unwrap();
            assert_eq!(item(hash(name.as_bytes())), Some(i), "{name}");
            renamed += usize::from(name != ITEM_IDS[i]);
        }
        assert!(renamed > 0);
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
            bench: Others::new(),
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
