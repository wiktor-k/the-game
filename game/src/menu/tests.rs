//! Tests of the menu.

use super::*;
use crate::npc::Wares;

#[test]
fn long_lines_scroll_from_the_start_for_each_item() {
    let mut menu = Menu::new(None);
    let mut inventory = [0; ITEM_COUNT];
    (inventory[0], inventory[1]) = (1, 1);
    let mut party = [Stats::new(0)];
    let saves = core::array::from_fn(|_| None);
    let mut update = |menu: &mut Menu, pressed| {
        menu.update(pressed, &mut inventory, &mut party, &mut 0, &saves);
    };
    let none = Buttons::default();
    for _ in 0..10 {
        update(&mut menu, none);
    }
    assert_eq!(menu.shown_ticks, 10);
    update(&mut menu, Buttons { down: true, ..none });
    assert_eq!(menu.shown_ticks, 0);
}

/// Y opens an item's details, in the bag and in a shop alike; up and
/// down go through the list with them open, Y or B close them.
#[test]
fn y_shows_an_items_details() {
    let (y, b, down) = (
        Buttons {
            y: true,
            ..Buttons::default()
        },
        Buttons {
            b: true,
            ..Buttons::default()
        },
        Buttons {
            down: true,
            ..Buttons::default()
        },
    );
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let saves = core::array::from_fn(|_| None);
    // Nothing in the bag: nothing to show.
    let mut menu = Menu::new(None);
    menu.update(y, &mut inventory, &mut party, &mut 0, &saves);
    assert!(!menu.details);
    inventory[0] = 1;
    inventory[1] = 1;
    menu.update(y, &mut inventory, &mut party, &mut 0, &saves);
    assert!(menu.details);
    menu.update(down, &mut inventory, &mut party, &mut 0, &saves);
    assert_eq!((menu.cursor, menu.details), (1, true));
    // B closes them, not the menu.
    let action = menu.update(b, &mut inventory, &mut party, &mut 0, &saves);
    assert!(!menu.details && !matches!(action, Action::Close));
    static WARES: [(u16, u16); 1] = [(0, 30)];
    let mut shop = Menu::shop(Shop::Gold(Wares::new(&WARES), 0));
    shop.update(y, &mut inventory, &mut party, &mut 0, &saves);
    assert!(shop.details);
    shop.update(y, &mut inventory, &mut party, &mut 0, &saves);
    assert!(!shop.details);
}

/// By the book, as many are cooked at once as there's food for, of whichever
/// two things there are most of; only what's been cooked is in it, and from
/// the bag it's only to read.
#[test]
fn the_cookbook_cooks_what_theres_food_for() {
    let none = Buttons::default();
    let (a, up) = (Buttons { a: true, ..none }, Buttons { up: true, ..none });
    let (soup, dish) = (Dishes::all())
        .find(|(_, dish)| dish.from.len() > 1)
        .unwrap();
    let mut flags = [false; crate::assets::FLAG_COUNT];
    assert_eq!(Dishes::cooked(&flags).iter().count(), 0);
    flags[usize::from(dish.flag)] = true;
    let dishes = Dishes::cooked(&flags);
    assert!(dishes.iter().eq([soup]));

    let mut party = [Stats::new(0)];
    let saves = core::array::from_fn(|_| None);
    let [few, more] = [dish.from[0], dish.from[1]].map(|(a, b)| (usize::from(a), usize::from(b)));
    let mut inventory = [0; ITEM_COUNT];
    for (n, (a, b)) in [(1, few), (3, more)] {
        (inventory[a], inventory[b]) = (n, n);
    }
    let before = inventory;
    let mut read = Menu::book(dishes, false);
    for pressed in [a, a] {
        read.update(pressed, &mut inventory, &mut party, &mut 0, &saves);
    }
    assert!(inventory == before && read.message.contains("fire"));
    let mut book = Menu::book(dishes, true);
    for pressed in [a, up, a] {
        book.update(pressed, &mut inventory, &mut party, &mut 0, &saves);
    }
    assert_eq!(inventory[soup], 3);
    assert_eq!((inventory[more.0], inventory[more.1]), (0, 0));
    // Nothing left to make it of.
    book.update(a, &mut inventory, &mut party, &mut 0, &saves);
    assert_eq!((book.amount, inventory[soup]), (None, 3));
}

/// At a forge A goes on to the card, not without the other weapon in the
/// bag, one to spare and the gold; then asks, No to begin with.
#[test]
fn a_forge_asks_for_all_of_it() {
    let none = Buttons::default();
    let (a, up) = (Buttons { a: true, ..none }, Buttons { up: true, ..none });
    let made = (0..ITEM_COUNT)
        .find(|&i| ITEMS[i].forged.is_some())
        .unwrap();
    let recipe = ITEMS[made].forged.unwrap();
    let wares: &'static [(u16, u16)] = Box::leak(Box::new([(made as u16, 30)]));
    let mut party = [Stats::new(0)];
    let saves = core::array::from_fn(|_| None);
    for (weapons, copies, mut gold, goes) in [
        (0, 2, 30, false),
        (1, 1, 30, false),
        (1, 2, 29, false),
        (1, 2, 30, true),
    ] {
        let (mut inventory, mut cards) = ([0; ITEM_COUNT], Collection::default());
        inventory[recipe.weapon] = weapons;
        cards.set(recipe.card, copies);
        let mut menu = Menu::forge(wares, cards.counts());
        let sound = if goes { Sfx::Open } else { Sfx::Denied };
        let action = menu.update(a, &mut inventory, &mut party, &mut gold, &saves);
        assert_eq!(action, Action::Play(sound), "{weapons} {copies} {gold}");
        let mut press = |pressed| menu.forge_update(pressed, &inventory, &cards);
        if goes {
            assert_eq!(press(a), Some(Action::Play(Sfx::Open)));
            assert_eq!(press(up), Some(Action::Play(Sfx::Cursor)));
            let card = Card::plain(recipe.card);
            assert_eq!(press(a), Some(Action::Forge(made, card)));
        } else {
            assert_eq!(press(a), None);
        }
    }
}

#[test]
fn the_card_case_opens_from_the_bag() {
    let none = Buttons::default();
    let mut inventory = [0; ITEM_COUNT];
    inventory[CARD_CASE] = 1;
    let mut party = [Stats::new(0)];
    let saves = core::array::from_fn(|_| None);
    let mut menu = Menu::new(None);
    let mut update =
        |menu: &mut Menu, pressed| menu.update(pressed, &mut inventory, &mut party, &mut 0, &saves);
    update(&mut menu, Buttons { a: true, ..none });
    assert!(menu.case.is_some());
    // Left and right move around the grid, not between tabs.
    let mut cards = crate::cards::Collection::default();
    cards.add(crate::cards::Card::plain(1));
    cards.add(crate::cards::Card::plain(1));
    let right = Buttons {
        right: true,
        ..none
    };
    assert_eq!(
        menu.case_update(right, &cards),
        Some(Action::Play(Sfx::Cursor))
    );
    assert_eq!(menu.tab, Tab::Items);
    // A kind with two: A shows them, B goes back to the grid.
    let (a, b) = (Buttons { a: true, ..none }, Buttons { b: true, ..none });
    assert_eq!(menu.case_update(a, &cards), Some(Action::Play(Sfx::Open)));
    assert!(menu.case.as_ref().unwrap().browsing());
    assert_eq!(
        menu.case_update(right, &cards),
        Some(Action::Play(Sfx::Cursor))
    );
    assert_eq!(menu.case_update(b, &cards), Some(Action::Play(Sfx::Close)));
    assert!(menu.case.is_some(), "B goes back to the grid");
    assert_eq!(menu.case_update(b, &cards), Some(Action::Play(Sfx::Close)));
    assert!(menu.case.is_none(), "B goes back to the bag");
    assert_eq!(
        update(&mut menu, Buttons { b: true, ..none }),
        Action::Close
    );
}

fn press(menu: &mut Menu, pressed: Buttons, inventory: &mut [u8], party: &mut [Stats]) -> Action {
    let saves = core::array::from_fn(|_| None);
    menu.update(pressed, inventory, party, &mut 0, &saves)
}

fn item(id: &str) -> usize {
    crate::assets::ITEM_IDS
        .iter()
        .position(|&i| i == id)
        .unwrap()
}

fn skill(id: &str) -> usize {
    crate::assets::SKILL_IDS
        .iter()
        .position(|&s| s == id)
        .unwrap()
}

const NONE: Buttons = Buttons {
    up: false,
    down: false,
    left: false,
    right: false,
    center: false,
    a: false,
    b: false,
    x: false,
    y: false,
    repeat: false,
};
const A: Buttons = Buttons { a: true, ..NONE };
const B: Buttons = Buttons { b: true, ..NONE };
const Y: Buttons = Buttons { y: true, ..NONE };
const UP: Buttons = Buttons { up: true, ..NONE };
const LEFT: Buttons = Buttons { left: true, ..NONE };
const DOWN: Buttons = Buttons { down: true, ..NONE };
const RIGHT: Buttons = Buttons {
    right: true,
    ..NONE
};

/// Card★ in the Skills tab, when there's the MP: A opens the cards to
/// redeem.
#[test]
fn redeeming_from_the_skills() {
    let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0)]);
    let star = skill("card-star");
    (party[0].learnt[skill("card")], party[0].mp) = (2, skills::def(star).mp);
    let row = party[0].spells().iter().position(|&(s, _)| s == star);
    let mut menu = Menu::new(None);
    menu.tab = Tab::Skills;
    press(&mut menu, A, &mut inventory, &mut party);
    for _ in 0..row.unwrap() {
        press(&mut menu, DOWN, &mut inventory, &mut party);
    }
    let a = press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(a, Action::Redeem(0, star));
    party[0].mp = 0;
    let a = press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(a, Action::Play(Sfx::Denied));
}

/// Scan★ on the map: beside Scan once it's mastered, and only then;
/// the picker on it, the plain Scan grey; letting it go is at 0 MP,
/// even with none left.
#[test]
fn scan_star_beside_scan() {
    let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0), Stats::new(1)]);
    let (scan, star) = (skill("scan"), skill("scan-star"));
    let spells: &'static [u16] = Box::leak(Box::new([star as u16]));
    static SCROLLS: [u16; 0] = [];
    (party[0].learnt[scan], party[1].learnt[scan]) = (1, 2);
    (party[0].mp, party[1].mp) = (99, 99);
    let knows = |stats: &Stats| stats.spells().iter().any(|&(s, _)| s == star);
    assert!(!knows(&party[0]) && knows(&party[1]));
    assert!(party[1].starred(star) && !party[1].starred(scan));
    let mut menu = Menu::cast(spells, &SCROLLS, &party, Need::Mp);
    assert_eq!(menu.tab, Tab::Cast);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Cast(1, star)
    );
    party[1].mp = 0;
    let mut menu = Menu::cast(spells, &SCROLLS, &party, Need::LetGo);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Cast(1, star)
    );
    press(&mut menu, UP, &mut inventory, &mut party);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Denied),
        "a plain Scan cast"
    );
}

/// Casting at something that asks for Rock: on the spells when one can
/// be cast, beside the Items; only "Use what?" when nobody knows one.
#[test]
fn casting_or_a_scroll() {
    let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0), Stats::new(1)]);
    static SPELLS: [u16; 1] = [6];
    let (rock, ice) = (skill("rock"), skill("ice"));
    assert_eq!(SPELLS[0] as usize, rock, "rock isn't spell 6");
    static SCROLLS: [u16; 0] = [];
    let menu = Menu::cast(&SPELLS, &SCROLLS, &party, Need::Mp);
    assert_eq!(menu.tabs(&party).as_slice(), [Tab::Use]);
    assert_eq!(menu.tab, Tab::Use);
    // Ice, known but no use here: grey, on the Items to begin with.
    party[1].learnt[ice] = 1;
    let mut menu = Menu::cast(&SPELLS, &SCROLLS, &party, Need::Mp);
    assert_eq!(menu.tabs(&party).as_slice(), [Tab::Cast, Tab::Use]);
    assert_eq!(menu.tab, Tab::Use);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.tab, Tab::Cast);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Denied)
    );
    // Rock: there to begin with, cast for its caster's MP.
    party[0].learnt[rock] = 1;
    let mut menu = Menu::cast(&SPELLS, &SCROLLS, &party, Need::Mp);
    assert_eq!(menu.tab, Tab::Cast);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Cast(0, rock)
    );
    party[0].mp = 0;
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Denied)
    );
    assert_eq!(
        press(&mut menu, B, &mut inventory, &mut party),
        Action::Picked(None)
    );
}

/// Gear to pick from comes best first.
#[test]
fn the_best_gear_first() {
    let mut inventory = [0; ITEM_COUNT];
    for id in ["bo-staff", "sword", "katana", "ninjaku", "big-sword"] {
        inventory[item(id)] = 1;
    }
    let attack = |item: usize| match ITEMS[item].effect {
        Effect::Equip(_, _, n) => n,
        _ => 0,
    };
    let weapons: std::vec::Vec<u16> = fitting(&inventory, Slot::Weapon, &Stats::new(0))
        .map(attack)
        .collect();
    assert_eq!(weapons.len(), 5);
    assert!(weapons.is_sorted_by(|a, b| a >= b), "{weapons:?}");
}

/// In the Equip tab, under the weapon, its slots: a scroll goes in
/// one, and taking it out gives it back. The Skills tab is only for
/// spells.
#[test]
fn scrolls_go_in_weapons_in_the_equip_tab() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let mut menu = Menu::new(None);
    let (fury, staff) = (item("fury-scroll"), item("bo-staff"));
    inventory[fury] = 1;
    party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
    assert!(!menu.tabs(&party).contains(&Tab::Skills));
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.tab, Tab::Equip);
    // The slot under the weapon, then the scroll after Remove.
    press(&mut menu, A, &mut inventory, &mut party);
    press(&mut menu, DOWN, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.scroll_pick, Some(1));
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Equip)
    );
    assert_eq!(party[0].scrolls[0].map(|s| s.scroll), Some(fury as u16));
    assert_eq!(inventory[fury], 0);
    // Being learnt: asked first, no by default, and no keeps it.
    party[0].teach(10);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.confirm, Some((Asking::Reset, false)));
    press(&mut menu, B, &mut inventory, &mut party);
    assert_eq!(menu.scroll_pick, None);
    press(&mut menu, A, &mut inventory, &mut party);
    press(&mut menu, UP, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.scroll_pick, Some(0), "no other scroll to pick");
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!((party[0].scrolls[0], inventory[fury]), (None, 1));
}

/// A cursed weapon in the Equip tab: it won't come off, its burned
/// scroll won't come out (Y says what it does), and leaf scrolls aren't
/// offered for the other slot.
#[test]
fn cursed_in_the_equip_tab() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let mut menu = Menu::new(None);
    let (fang, fire, care) = (item("night-fang"), item("fire-scroll"), item("heal-scroll"));
    (inventory[fang], inventory[fire], inventory[care]) = (1, 1, 1);
    party[0].use_item(&mut inventory, fang);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.tab, Tab::Equip);
    press(&mut menu, A, &mut inventory, &mut party);
    let denied = Action::Play(Sfx::Denied);
    assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
    assert_eq!(
        (menu.message.as_str(), menu.pick),
        ("It won't come off!", None)
    );
    press(&mut menu, DOWN, &mut inventory, &mut party);
    assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
    assert_eq!(menu.message.as_str(), "It won't come out.");
    // Y: all about it, as for a scroll that teaches.
    press(&mut menu, Y, &mut inventory, &mut party);
    let blood = item("blood-scroll");
    assert!(menu.details && menu.about == About::Worn(blood));
    let mut does = Message::new();
    ITEMS[blood].write_effect(&mut does);
    assert_eq!(does, "Techs cost HP, not MP");
    press(&mut menu, Y, &mut inventory, &mut party);
    // The other slot: care is there, but grey, and can't go in.
    press(&mut menu, DOWN, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(scrolls(&inventory, 1).collect::<Vec<_>>(), [fire, care]);
    press(&mut menu, DOWN, &mut inventory, &mut party);
    assert_eq!(menu.scroll_pick, Some(2));
    assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
    assert_eq!((party[0].scrolls[1], menu.scroll_pick), (None, Some(2)));
    press(&mut menu, UP, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(
        party[0].scrolls[1].map(|s| usize::from(s.scroll)),
        Some(fire)
    );
}

/// The Guard Ring has Wall burned in: DEF +6 while it's worn, all its
/// own; in the Equip tab Wall's under it, and won't come out.
#[test]
fn burned_into_an_accessory() {
    let (ring, wall) = (item("guard-ring"), item("wall-scroll"));
    let mut message = Message::new();
    ITEMS[ring].write_effect(&mut message);
    assert_eq!(message, "Accessory DEF +6");
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let defense = party[0].get(Stat::Defense);
    inventory[ring] = 1;
    party[0].use_item(&mut inventory, ring);
    assert_eq!(party[0].get(Stat::Defense), defense + 6);
    let rows = equip_rows(&party[0], false);
    let under = rows.iter().position(|&r| matches!(r, EquipRow::Burned(..)));
    assert_eq!(burned_on(&party[0], rows[under.unwrap()]), Some(wall));
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    for _ in 0..under.unwrap() {
        press(&mut menu, DOWN, &mut inventory, &mut party);
    }
    let denied = Action::Play(Sfx::Denied);
    assert_eq!(press(&mut menu, A, &mut inventory, &mut party), denied);
    assert_eq!(menu.message.as_str(), "It won't come out.");
    // Y: all about Wall, as in a weapon's slot, but lent.
    press(&mut menu, Y, &mut inventory, &mut party);
    assert!(menu.details && menu.about == About::Lent(wall));
    press(&mut menu, Y, &mut inventory, &mut party);
    // On the ring itself: all about it.
    press(&mut menu, UP, &mut inventory, &mut party);
    press(&mut menu, Y, &mut inventory, &mut party);
    assert!(menu.details && menu.about == About::Gear(ring));
    press(&mut menu, B, &mut inventory, &mut party);
    // Off, it's gone.
    party[0].unequip(&mut inventory, Slot::Accessory);
    assert_eq!(party[0].get(Stat::Defense), defense);
}

/// Bad gear: the Iron Anklet's Wall and Sloth, DEF +6 and SPD -3, both
/// under it; Y on Sloth, what it does and what it purifies into.
#[test]
fn bad_gear_in_the_equip_tab() {
    let (anklet, wall, sloth) = (
        item("iron-anklet"),
        item("wall-scroll"),
        item("sloth-scroll"),
    );
    let mut message = Message::new();
    ITEMS[anklet].write_effect(&mut message);
    assert_eq!(message, "DEF +6, SPD -3");
    message.clear();
    ITEMS[sloth].write_effect(&mut message);
    assert_eq!(message, "SPD -3");
    message.clear();
    ITEMS[item("leak-scroll")].write_effect(&mut message);
    assert_eq!(message, "MP drips away");
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let (defense, speed) = (party[0].get(Stat::Defense), party[0].get(Stat::Speed));
    inventory[anklet] = 1;
    party[0].use_item(&mut inventory, anklet);
    assert_eq!(party[0].get(Stat::Defense), defense + 6);
    assert_eq!(party[0].get(Stat::Speed), speed - 3);
    assert_eq!(party[0].leak(), None);
    let rows = equip_rows(&party[0], false);
    let burned: Vec<_> = rows
        .iter()
        .filter_map(|&r| burned_on(&party[0], r))
        .collect();
    assert_eq!(burned, [wall, sloth]);
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    let under = rows
        .iter()
        .rposition(|&r| matches!(r, EquipRow::Burned(..)));
    for _ in 0..under.unwrap() {
        press(&mut menu, DOWN, &mut inventory, &mut party);
    }
    press(&mut menu, Y, &mut inventory, &mut party);
    assert!(menu.details && menu.about == About::Worn(sloth));
    assert_eq!(ITEMS[sloth].purifies, Some(item("haste-scroll") as u16));
    // The Brawl Band's Leak.
    let band = item("brawl-band");
    inventory[band] = 1;
    party[0].use_item(&mut inventory, band);
    assert_eq!(party[0].leak(), Some(3));
}

/// The Sea Kimono, for girls: not among a boy's armor to put on, and
/// he's told so from the bag; a girl wears it.
#[test]
fn gear_for_girls() {
    let kimono = item("sea-kimono");
    let mut inventory = [0; ITEM_COUNT];
    inventory[kimono] = 1;
    let mut hero = Stats::new(0);
    assert_eq!(fitting(&inventory, Slot::Armor, &Stats::new(0)).count(), 0);
    assert_eq!(
        hero.use_item(&mut inventory, kimono),
        "Only girls can wear it."
    );
    let rin = crate::assets::CHARACTER_IDS
        .iter()
        .position(|&c| c == "rin");
    let mut rin = Stats::new(rin.unwrap() as u16);
    assert_eq!(fitting(&inventory, Slot::Armor, &rin).count(), 1);
    rin.use_item(&mut inventory, kimono);
    assert_eq!(rin.worn(Slot::Armor), Some(kimono));
}

/// A picker reaches from the top of the tabs' text, where they're drawn,
/// to a little past the menu's bottom border, on the whole screen.
#[test]
fn pickers_are_tall() {
    // As `window` on the 120 by 120 screen.
    let menu = Rectangle::new(Point::new(2, 2), Size::new(116, 116));
    let area = picker(&menu);
    assert_eq!(area.top_left.y, menu.top_left.y + 5);
    let (bottom, end) = (
        menu.bottom_right().unwrap().y,
        area.bottom_right().unwrap().y,
    );
    assert_eq!((end - bottom, end), (2, 119));
}

/// The Fishing Rod, the Hero's only: worn, a slot for bait, the bait
/// in the bag to choose from, which stays in the bag but the one put
/// in; others can't put it on, nor see it among their gear.
#[test]
fn a_rod_with_a_slot_for_bait() {
    let (rod, worms, shrimp) = (item("fishing-rod"), item("worms"), item("shrimp"));
    let mut message = Message::new();
    ITEMS[rod].write_effect(&mut message);
    assert_eq!(
        message,
        format!("Bait in its slot, {} only", Stats::new(0).name).as_str()
    );
    let mut inventory = [0; ITEM_COUNT];
    (inventory[rod], inventory[worms], inventory[shrimp]) = (1, 5, 3);
    inventory[item("apple")] = 1;
    let rin = crate::assets::CHARACTER_IDS
        .iter()
        .position(|&c| c == "rin");
    let mut rin = Stats::new(rin.unwrap() as u16);
    assert!(fitting(&inventory, Slot::Accessory, &rin).all(|i| i != rod));
    let only = format!("Only {} can wear it.", Stats::new(0).name);
    assert_eq!(rin.use_item(&mut inventory, rod), only.as_str());
    assert_eq!(inventory[rod], 1);
    let mut hero = Stats::new(0);
    assert!(fitting(&inventory, Slot::Accessory, &Stats::new(0)).any(|i| i == rod));
    hero.use_item(&mut inventory, rod);
    assert_eq!(charm_slot(&hero), BAIT);
    assert_eq!(equip_rows(&hero, false).last(), Some(&EquipRow::Charm));
    let baits: Vec<usize> = scrolls(&inventory, BAIT).collect();
    assert!(baits.contains(&worms) && baits.contains(&shrimp) && baits.len() == 2);
    hero.purify(&mut inventory, Some(shrimp));
    assert_eq!(hero.charm.map(|c| usize::from(c.scroll)), Some(shrimp));
    assert_eq!(inventory[shrimp], 2, "the one in the slot");
    assert_eq!(hero.cleanse(9999), None, "bait isn't purified");
}

/// The Lotus Charm's slot, under it: A lists only bad scrolls; one in,
/// its penalty's on, its bar under it, and Y says how much is left.
/// Taking it out, or the charm off, once begun: asked first.
#[test]
fn the_charm_in_the_equip_tab() {
    let (charm, sloth, leak) = (
        item("lotus-charm"),
        item("sloth-scroll"),
        item("leak-scroll"),
    );
    let mut message = Message::new();
    ITEMS[charm].write_effect(&mut message);
    assert_eq!(message, "Purifies bad scrolls");
    let mut inventory = [0; ITEM_COUNT];
    (inventory[charm], inventory[sloth], inventory[leak]) = (1, 1, 1);
    inventory[item("fire-scroll")] = 1;
    let mut party = [Stats::new(0)];
    let speed = party[0].get(Stat::Speed);
    party[0].use_item(&mut inventory, charm);
    let rows = equip_rows(&party[0], false);
    assert_eq!(rows.last(), Some(&EquipRow::Charm));
    assert_eq!(
        scrolls(&inventory, CHARM).collect::<Vec<_>>(),
        [leak, sloth]
    );
    // The Empty Scroll goes in a weapon, not here.
    let empty = item("empty-scroll");
    inventory[empty] = 1;
    assert!(scrolls(&inventory, 0).any(|i| i == empty));
    assert!(!scrolls(&inventory, CHARM).any(|i| i == empty));
    inventory[empty] = 0;
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    for _ in 1..rows.len() {
        press(&mut menu, DOWN, &mut inventory, &mut party);
    }
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.scroll_pick, Some(1));
    press(&mut menu, DOWN, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    let had = party[0].charm.map(|c| usize::from(c.scroll));
    assert_eq!((had, inventory[sloth]), (Some(sloth), 0));
    assert_eq!(party[0].get(Stat::Speed), speed - 3);
    press(&mut menu, Y, &mut inventory, &mut party);
    assert!(menu.details && menu.about == About::Worn(sloth));
    let (_, left) = party[0].purifying().unwrap();
    assert_eq!(left.ap, skills::purify_needed(sloth));
    press(&mut menu, Y, &mut inventory, &mut party);
    // Begun: taking it out, or the charm off, asked first.
    party[0].charm.as_mut().unwrap().ap = 5;
    assert_eq!(party[0].purifying().unwrap().1.ap, left.needed - 5);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.confirm, Some((Asking::Reset, false)));
    press(&mut menu, B, &mut inventory, &mut party);
    press(&mut menu, UP, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.confirm, Some((Asking::Gear(Slot::Accessory), false)));
    // Off, the scroll's back in the bag, its penalty gone.
    party[0].unequip(&mut inventory, Slot::Accessory);
    assert_eq!((party[0].charm, inventory[sloth]), (None, 1));
    assert_eq!(party[0].get(Stat::Speed), speed);
}

/// The Skills tab lists the doubles too, after a section for whom
/// they're with; they're for battles, so A does nothing with them, but
/// Y shows all about them.
#[test]
fn doubles_in_the_skills_tab() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0), Stats::new(1)];
    party[0].learnt[skill("fire")] = 1;
    party[1].learnt[skill("passing-cut")] = 1;
    let lines = skill_lines(&party, 0);
    let double = |l: &SkillLine| matches!(l, SkillLine::Double(..));
    let doubles = lines.iter().filter(|l| double(l)).count();
    assert!(doubles > 0);
    assert!(matches!(lines[1], SkillLine::With(1)), "{lines:?}");
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    press(&mut menu, DOWN, &mut inventory, &mut party);
    assert_eq!(menu.skill_row, Some(1), "past the section, on the double");
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Denied)
    );
    press(&mut menu, Y, &mut inventory, &mut party);
    assert!(menu.details);
    assert!(
        matches!(menu.about, About::Double(d, _) if matches!(skills::def(d).kind, Kind::Double { .. }))
    );
}

/// A double one can do with either of two others is listed with
/// each, in the Skills tab and in battle.
#[test]
fn a_double_with_each_partner() {
    let mut party = crate::items::Party::new();
    for c in 0..3 {
        let _ = party.push(Stats::new(c));
    }
    party[0].learnt[skill("fire")] = 1;
    party[1].learnt[skill("passing-cut")] = 1;
    party[2].learnt[skill("passing-cut")] = 1;
    let lines = skill_lines(&party, 0);
    let with = |p: usize| {
        lines
            .iter()
            .any(|l| matches!(l, SkillLine::Double(_, w) if *w == p))
    };
    assert!(with(1) && with(2), "{lines:?}");
    let listed = crate::battle::skill_list(&party, 0);
    let partners: std::vec::Vec<usize> = listed.iter().filter_map(|&(.., w)| w).collect();
    assert!(partners.contains(&1) && partners.contains(&2), "{listed:?}");
}

/// In the Equip tab's list left and right go to the others in the
/// party, the cursor kept on what they have; Y on a scroll shows all
/// about it, B closes that, then leaves the list.
#[test]
fn the_equip_tab_goes_through_the_party() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0), Stats::new(1)];
    let (fire, staff) = (item("fire-scroll"), item("bo-staff"));
    party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
    inventory[fire] = 1;
    party[0].socket(&mut inventory, 1, Some(fire));
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    for _ in 0..2 {
        press(&mut menu, DOWN, &mut inventory, &mut party);
    }
    assert_eq!(menu.equip_slot(&party), Some(1));
    assert_eq!(
        press(&mut menu, Y, &mut inventory, &mut party),
        Action::Play(Sfx::Open)
    );
    assert!(menu.details && menu.about == About::Slot(1));
    press(&mut menu, B, &mut inventory, &mut party);
    assert!(!menu.details);
    // Rin has no weapon with slots: gear only, the cursor on the last.
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.member, 1);
    let rows = equip_rows(&party[1], false).len();
    assert_eq!(menu.equip_row, Some(2.min(rows - 1)));
    press(&mut menu, B, &mut inventory, &mut party);
    assert_eq!((menu.equip_row, menu.tab), (None, Tab::Equip));
}

/// Changing a scroll mastering a skill asks first too, once it's
/// begun: not before its uses have done anything.
#[test]
fn changing_a_scroll_mastering_asks() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let (fire, scroll, staff) = (skill("fire"), item("fire-scroll"), item("bo-staff"));
    party[0].learnt[fire] = 1;
    party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
    inventory[scroll] = 1;
    party[0].socket(&mut inventory, 0, Some(scroll));
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.tab, Tab::Equip);
    press(&mut menu, A, &mut inventory, &mut party);
    press(&mut menu, DOWN, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(
        (menu.confirm, menu.scroll_pick.is_some()),
        (None, true),
        "not begun"
    );
    press(&mut menu, B, &mut inventory, &mut party);
    party[0].practise(fire, 5);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.confirm, Some((Asking::Reset, false)));
}

/// Y on a skill shows all about it, scrolling once that's taller than
/// the menu; B or Y closes it.
#[test]
fn skill_details() {
    use embedded_graphics::mock_display::MockDisplay;
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0), Stats::new(1)];
    party[0].learnt[skill("fire")] = 1;
    party[1].learnt[skill("passing-cut")] = 1;
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(
        press(&mut menu, Y, &mut inventory, &mut party),
        Action::Play(Sfx::Open)
    );
    // Too small a screen for all of it.
    let mut d = MockDisplay::<Rgb565>::new();
    d.set_allow_out_of_bounds_drawing(true);
    d.set_allow_overdraw(true);
    let saves = core::array::from_fn(|_| None);
    let cards = crate::cards::Collection::default();
    menu.draw(&mut d, &inventory, &cards, &party, 0, &saves)
        .unwrap();
    let most = menu.scrolled.most.get();
    assert!(most > 0);
    for _ in 0..most + 2 {
        press(&mut menu, DOWN, &mut inventory, &mut party);
    }
    assert_eq!(menu.scrolled.first, most, "no further than the last line");
    assert_eq!(
        press(&mut menu, UP, &mut inventory, &mut party),
        Action::Play(Sfx::Cursor)
    );
    assert_eq!(
        press(&mut menu, B, &mut inventory, &mut party),
        Action::Play(Sfx::Close)
    );
    assert!(!menu.details);
    assert_eq!(menu.tab, Tab::Skills);
}

/// Y in a learnt skill's details asks whether to forget it, No at first; the
/// last of all gone, so is the tab.
#[test]
fn forgetting_a_skill() {
    let (mut inventory, mut party) = ([0; ITEM_COUNT], [Stats::new(0)]);
    party[0].learnt[skill("fire")] = 1;
    let mut menu = Menu::new(None);
    menu.tab = Tab::Skills;
    for button in [A, Y, Y, A] {
        press(&mut menu, button, &mut inventory, &mut party);
    }
    assert!(menu.details && party[0].knows(skill("fire")), "not yet");
    for button in [Y, UP, A] {
        press(&mut menu, button, &mut inventory, &mut party);
    }
    assert!(!party[0].knows(skill("fire")));
    assert!(!menu.details && menu.tab == Tab::Equip && menu.skill_row.is_none());
}

/// Someone waiting, past those walking, can be healed and heal from the menu, but
/// casts nothing at what's ahead.
#[test]
fn who_waits_heals_too() {
    let mut inventory = [0; ITEM_COUNT];
    let mut all = [0, 1, 2, 3].map(Stats::new);
    let heal = skill("heal");
    (all[3].learnt[heal], all[0].hp) = (1, 1);
    let mut menu = Menu::new(None);
    let _ = menu.ahead.skills.push(heal as u16);
    menu.tab = Tab::Skills;
    menu.member = 3;
    assert!(!menu.casts_ahead(&all[3], heal));
    for button in [A, A, DOWN] {
        press(&mut menu, button, &mut inventory, &mut all);
    }
    assert_eq!(menu.target, Some(0), "round to the first");
    press(&mut menu, A, &mut inventory, &mut all);
    assert!(all[0].hp > 1 && all[3].mp < all[3].most_mp());
}

/// Heal, once known, can be used from the Skills tab.
#[test]
fn healing_from_the_skills_tab() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0), Stats::new(1)];
    let heal = skill("heal");
    party[0].learnt[heal] = 1;
    party[1].hp = 1;
    let mp = party[0].mp;
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.tab, Tab::Skills, "Skills for who knows one");
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Open)
    );
    press(&mut menu, DOWN, &mut inventory, &mut party);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Heal)
    );
    assert_eq!(party[0].mp, mp - skills::def(heal).mp);
    assert!(party[1].hp > 1);
}

/// Care mastered beside Care heals everyone from the Skills tab too,
/// those standing, for its MP once; not when everyone's HP is full.
#[test]
fn healing_everyone_from_the_skills_tab() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0), Stats::new(1)];
    let (heal, all) = (skill("heal"), skill("heal*"));
    party[0].learnt[heal] = 2;
    (party[0].mp, party[0].hp, party[1].hp) = (30, 1, 1);
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    press(&mut menu, DOWN, &mut inventory, &mut party);
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Open)
    );
    press(&mut menu, DOWN, &mut inventory, &mut party);
    assert_eq!(menu.target, Some(0), "choosing one");
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Heal)
    );
    assert_eq!(party[0].mp, 30 - skills::def(all).mp);
    assert!(party[0].hp > 1 && party[1].hp > 1, "not everyone healed");
    for stats in &mut party {
        stats.hp = stats.max_hp;
    }
    assert_eq!(
        press(&mut menu, A, &mut inventory, &mut party),
        Action::Play(Sfx::Denied)
    );
}

/// Changing a weapon with scrolls being learnt in it, in the Equip tab:
/// asked first; going on takes them out, progress lost.
#[test]
fn changing_a_weapon_with_scrolls_learning_asks() {
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    let (wall, staff) = (item("wall-scroll"), item("bo-staff"));
    party[0].gear[Slot::Weapon as usize] = Some(staff as u16);
    inventory[wall] = 1;
    party[0].socket(&mut inventory, 0, Some(wall));
    party[0].teach(20);
    let defense = party[0].defense;
    let mut menu = Menu::new(None);
    press(&mut menu, RIGHT, &mut inventory, &mut party);
    assert_eq!(menu.tab, Tab::Equip);
    press(&mut menu, A, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.confirm, Some((Asking::Gear(Slot::Weapon), false)));
    press(&mut menu, UP, &mut inventory, &mut party);
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(menu.pick, Some(0), "nothing else to wield");
    press(&mut menu, A, &mut inventory, &mut party);
    assert_eq!(
        (party[0].worn(Slot::Weapon), party[0].scrolls[0]),
        (None, None)
    );
    assert_eq!(inventory[wall], 1);
    assert!(party[0].defense < defense, "the gain so far went with it");
}

/// What's off a shop's prices is rounded up, and leaves them no less than
/// shops give for a thing, so there's nothing in buying it to sell; a price
/// lower than that to begin with stays.
#[test]
fn cheaper_but_never_for_profit() {
    let item = (0..ITEM_COUNT)
        .find(|&i| ITEMS[i].price.is_some_and(|price| price >= 15))
        .unwrap();
    let price = ITEMS[item].price.unwrap();
    let asks = |price: u16, off| {
        let wares: &'static [(u16, u16)] = Box::leak(Box::new([(item as u16, price)]));
        (
            Shop::Gold(Wares::new(wares), off).asks(item),
            Shop::Scales(Wares::new(wares), off).asks(item),
        )
    };
    assert_eq!(asks(price, 0), (Some(price), Some(price)));
    let tenth = (price * 9).div_ceil(10);
    assert_eq!(asks(price, 10), (Some(tenth), Some(tenth)));
    let least = ITEMS[item].sell_price();
    assert_eq!(asks(price, 100), (least, Some(1)));
    assert_eq!(asks(1, 50), (Some(1), Some(1)));
    // Dearer, to a thief.
    let more = (price * 5).div_ceil(4);
    assert_eq!(asks(price, -crate::npc::WARY), (Some(more), Some(more)));
    assert_eq!(Shop::Gold(Wares::new(&[]), 0).asks(item), None);
}

/// Gear that isn't known gives nothing away: not what it does, what it'd
/// change, nor its price; and it's the last of what fits.
#[test]
fn unknown_gear_tells_nothing() {
    let who = Stats::new(0);
    let unknown = || (0..ITEM_COUNT).filter(|&item| ITEMS[item].unknown.is_some());
    assert!(unknown().next().is_some());
    let says = |item: usize| {
        let mut effect = heapless::String::<64>::new();
        ITEMS[item].write_effect(&mut effect);
        let end = effect.find(", ").unwrap_or(effect.len());
        effect[..end].to_owned()
    };
    for item in unknown() {
        assert_eq!(who.effect_of(item), None);
        for other in unknown().filter(|&other| ITEMS[other].name == ITEMS[item].name) {
            assert_eq!(says(item), says(other));
            assert_eq!(who.unsure_of(item), who.unsure_of(other));
            assert_eq!(ITEMS[item].price, ITEMS[other].price);
        }
        let bag = [1; ITEM_COUNT];
        let fits: Vec<usize> = match ITEMS[item].effect {
            Effect::Equip(slot, ..) => {
                assert!(who.side_effects(slot, Some(item)).is_empty());
                equip::fitting(&bag, slot, &who).collect()
            }
            Effect::Scroll => scrolls(&bag, 0).collect(),
            _ => panic!("{} isn't worn", ITEMS[item].name),
        };
        assert!(fits.contains(&item) || !ITEMS[item].fits(&who));
        assert!(fits.is_sorted_by_key(|&item| ITEMS[item].unknown.is_some()));
    }
}

/// In the bag key items come after the rest, the Runes and the Cards last of
/// all: up from the top gets to those.
#[test]
fn key_items_last() {
    let mut inventory = [1; ITEM_COUNT];
    let listed: Vec<usize> = owned(&inventory).collect();
    let key = |&item: &usize| ITEMS[item].effect == Effect::Key;
    assert!(listed.is_sorted_by_key(key) && listed.iter().any(|item| !key(item)));
    assert!(listed.ends_with(&[RUNES, CARD_CASE]));
    let mut menu = Menu::new(None);
    press(&mut menu, UP, &mut inventory, &mut [Stats::new(0)]);
    assert_eq!(menu.cursor(), listed.len() - 1);
}

/// The boards of a weapon's slots, a row under them in the Equip tab, only
/// for who has the Runes: A opens them, left and right go from one to the
/// other, B goes back to the row.
#[test]
fn a_weapons_boards() {
    let weapon = ITEMS
        .iter()
        .position(|i| i.slots == 2 && i.burned.is_empty());
    let mut inventory = [0; ITEM_COUNT];
    let mut party = [Stats::new(0)];
    inventory[weapon.unwrap()] = 1;
    party[0].use_item(&mut inventory, weapon.unwrap());
    let mut menu = Menu::new(None);
    for button in [RIGHT, A, DOWN, DOWN, DOWN] {
        press(&mut menu, button, &mut inventory, &mut party);
    }
    let on = |menu: &Menu, party: &[Stats]| equip_rows(&party[0], menu.has_runes)[3];
    assert!(matches!(on(&menu, &party), EquipRow::Gear(_)));
    inventory[RUNES] = 1;
    press(&mut menu, NONE, &mut inventory, &mut party);
    assert_eq!(on(&menu, &party), EquipRow::Board(0));
    press(&mut menu, A, &mut inventory, &mut party);
    assert!(menu.boards.is_some());
    let moved = Action::Play(Sfx::Cursor);
    for button in [RIGHT, RIGHT, LEFT] {
        assert_eq!(press(&mut menu, button, &mut inventory, &mut party), moved);
    }
    press(&mut menu, B, &mut inventory, &mut party);
    assert!(menu.boards.is_none() && menu.equip_row == Some(3));
}

/// Any other gear's boards have a row too: to look at, or with what's on the one
/// to lay runes on first.
#[test]
fn other_gears_boards() {
    let wears = |slot: Slot, which: fn(&items::ItemDef) -> bool| {
        let fits = |i: &items::ItemDef| matches!(i.effect, Effect::Equip(of, ..) if of == slot);
        let item = ITEMS.iter().position(|i| fits(i) && which(i));
        let mut stats = Stats::new(0);
        stats.gear = [None; _];
        stats.gear[slot as usize] = Some(item.unwrap() as u16);
        equip_rows(&stats, true)[slot as usize + 1..].to_vec()
    };
    let n = Slot::Accessory as usize;
    assert_eq!(
        wears(Slot::Accessory, |i| i.burned.len() == 1),
        [EquipRow::Burned(n, 0), EquipRow::Board(n)]
    );
    assert_eq!(
        wears(Slot::Accessory, |i| !i.boards.is_empty()),
        [EquipRow::Runes(n), EquipRow::Board(n)]
    );
    let none = |i: &items::ItemDef| i.dots() == 0;
    assert_eq!(wears(Slot::Accessory, none), []);
}
