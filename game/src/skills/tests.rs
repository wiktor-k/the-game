//! Tests of learning, mastering, and what weapons lend.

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
    assert_eq!(effect, "More AP for the other slot");
}

/// With a scroll of Steal burned into an accessory whoever wears it steals,
/// if they've not learnt it, and has a go more at each thing if they have.
#[test]
fn a_go_more_by_what_they_wear() {
    let steal = skill("steal");
    let gives = |&i: &usize| {
        let light = |&s: &u16| ITEMS[usize::from(s)].passive == Some(defs::Passive::Steal);
        matches!(
            ITEMS[i].effect,
            crate::items::Effect::Equip(Slot::Accessory, ..)
        ) && ITEMS[i].burned.iter().any(light)
    };
    let Some(gloves) = (0..ITEM_COUNT).find(gives) else {
        return;
    };
    let mut stats = Stats::new(0);
    assert!(!stats.knows(steal) && stats.goes(steal) == 0);
    stats.gear[Slot::Accessory as usize] = Some(gloves as u16);
    assert!(stats.spells().contains(&(steal, None)));
    assert_eq!(stats.goes(steal), 1);
    stats.learnt[steal] = 1;
    assert_eq!(stats.goes(steal), 2);
    stats.learnt[steal] = 2;
    assert_eq!(stats.goes(steal), 3);
}

#[test]
fn the_night_fang() {
    let mut stats = Stats::new(0);
    let mut inventory = [0; ITEM_COUNT];
    let (fang, blood) = (item("night-fang"), item("blood-scroll"));
    inventory[fang] = 1;
    assert_eq!(
        stats.use_item(&mut inventory, fang).as_str(),
        format!("It won't let go of {}!", Stats::new(0).name)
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
    let why = |scroll: &str| stats.keeps_out(item(scroll)).unwrap_or_default();
    for leaf in ["heal-scroll", "life-scroll"] {
        assert!(why(leaf).starts_with("Its dark scroll"), "{leaf}");
    }
    // Someone else's, dark scroll or none: that's why.
    let theirs = (0..ITEM_COUNT)
        .find(|&i| ITEMS[i].teaches.is_some() && !ITEMS[i].fits(&stats))
        .expect("a scroll only for others");
    let whom = ITEMS[theirs].only.unwrap().whom;
    for stats in [&stats, &Stats::new(0)] {
        let why = stats.keeps_out(theirs).unwrap();
        assert_eq!(why.as_str(), format!("Only {whom} can use it."));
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
    let hana = crate::assets::CHARACTER_IDS
        .iter()
        .position(|&c| c == "hana");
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
    // Each slot three quarters of it: just short of it all.
    let needed = stats.needed(ice);
    let most = (needed - 20 - 1) * 2 / 3;
    stats.teach(20);
    bag[item("ice-scroll")] = 1;
    stats.socket(&mut bag, 1, Some(item("ice-scroll")));
    assert_eq!(stats.learning(1).unwrap().1.ap, 20, "theirs together");
    assert!(!stats.begun(1), "the later one has done nothing yet");
    stats.teach(most);
    let ap = stats.learning(0).unwrap().1.ap;
    assert_eq!(ap, 20 + 2 * (most * 3 / 4));
    assert_eq!(stats.teach(needed).as_slice(), [ice]);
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
    let (rock, petals, fire) = (skill("rock"), skill("falling-petals"), skill("fire"));
    for s in [rock, petals, fire] {
        stats.learnt[s] = 1;
    }
    let (power, rank) = (stats.power(rock, None), stats.rank(petals));
    let known = |stats: &Stats| {
        stats
            .spells()
            .iter()
            .map(|&(s, _)| s)
            .collect::<heapless::Vec<_, 32>>()
    };
    let plain = known(&stats);
    for s in [rock, petals, fire] {
        stats.learnt[s] = 2;
    }
    assert_eq!(stats.power(rock, None), power * 3 / 2);
    assert!(stats.rank(petals) < rank);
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

/// Each skill has a scroll for its icon, one no scroll teaches a
/// technique's, but Mime.
#[test]
fn every_skill_looks_like_a_scroll() {
    for (s, skill) in SKILLS.iter().enumerate() {
        assert!(taught(scroll_of(s)).is_some(), "{}", skill.name);
        // Mime gives back what's done, as a Mirror does.
        if let Kind::Mime { .. } = skill.kind {
            let taught = taught(scroll_of(s)).map(|s| SKILLS[s].kind);
            assert!(matches!(taught, Some(Kind::Mirror(_))));
        }
    }
}

/// What's free says nothing beside it; the rest, how much of what.
#[test]
fn no_price_for_whats_free() {
    let shown = |price: Price| {
        let (number, unit) = price.shown();
        format!("{number}{unit}")
    };
    assert_eq!(shown(Price::Mp(0)), "");
    assert_eq!(shown(Price::Mp(4)), "4MP");
    assert_eq!(shown(Price::Hp(8)), "8HP");
}

/// What a skill does is told in words, "A strong hit": no share of a plain
/// attack to work out. The harder it hits, the stronger the word.
#[test]
fn no_percentages() {
    for skill in 0..SKILL_COUNT {
        for power in [50, 100, 150, 250, 400] {
            let mut line = heapless::String::<96>::new();
            does(&mut line, skill, power).unwrap();
            assert!(!line.contains('%'), "{line}");
        }
    }
    for word in [strength, force] {
        let mut told: Vec<_> = (0..50).map(|n| word(n * 10)).collect();
        told.dedup();
        assert_eq!(told, ["weak", "fair", "strong", "fierce", "mighty"]);
    }
}

/// A scroll looks like the skill it teaches does in lists.
#[test]
fn scrolls_look_like_their_skills() {
    let teaching = (0..ITEM_COUNT).filter_map(|i| Some((i, taught(i)?)));
    for (scroll, skill) in teaching {
        let listed = ITEMS[scroll_of(skill)].icon;
        assert!(*listed == *ITEMS[scroll].icon, "{}", ITEMS[scroll].name);
    }
}
