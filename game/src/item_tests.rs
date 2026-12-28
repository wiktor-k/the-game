//! Tests of items, chests and the bag.

use super::*;
use crate::{
    assets::{ITEM_COUNT, ITEMS, Level, MapData},
    fixtures::{BARE, drawn, game_on, on},
    items::{Bad, Effect, Slot, Stat, known},
    npc::{NpcDef, Op},
    tests::item_index,
};

static OPEN: [u8; 64] = [0; 64];

/// A chest with two of item 0 that flag 0 remembers as open, like the
/// ones `build.rs` makes.
static CHEST_MAP: MapData = MapData {
    width: 8,
    height: 8,
    levels: &[Level {
        layers: &[],
        collision: &OPEN,
        ground: 0,
        shade: &[],
    }],
    npcs: &[NpcDef {
        name: "chest",
        sprite: Sprite::Chest { open: false },
        chest: Some(0),
        feet: Point::new(40, 30),
        ops: &[
            Op::JumpIf {
                flag: 0,
                value: true,
                target: 5,
            },
            Op::Set(0),
            Op::Give(0, 2),
            Op::Say("Got it!"),
            Op::End,
            Op::Say("It's empty."),
            Op::End,
        ],
        talk: Some(0),
        a: "TALK",
        ..NpcDef::PROBE
    }],
    ..BARE
};

/// Someone who hands over a card.
static CARD_GIVER: MapData = MapData {
    npcs: &[NpcDef {
        name: "giver",
        sprite: Sprite::Hidden(Size::new(16, 16)),
        chest: None,
        opened: None,
        plot: None,
        ops: &[Op::GiveCard(0, 2), Op::End],
        ..CHEST_MAP.npcs[0]
    }],
    ..CHEST_MAP
};

/// Without the Cards item no card comes in; with it, they do, with a
/// note.
#[test]
fn cards_need_the_case() {
    let mut game = Game::with_map(Map::new(&CARD_GIVER), Point::new(40, 38));
    game.player.dir = Dir::Up;
    tap(&mut game, A);
    assert_eq!(game.cards.count(0), 0, "got a card without the case");
    assert!(game.notes.is_empty());
    game.inventory[assets::CARD_CASE] = 1;
    tap(&mut game, A);
    assert_eq!(game.cards.count(0), 2);
    assert_eq!(game.notes.front(), Some(&Note::Got(Gain::Card(0), 2)));
}

static CARD_PLAYER: MapData = MapData {
    npcs: &[NpcDef {
        name: "mira",
        sprite: Sprite::Hidden(Size::new(16, 16)),
        chest: None,
        opened: None,
        plot: None,
        ops: &[
            Op::Cards {
                who: "mira",
                deck: &[1, 2, 3],
                skill: (0, 0),
                rules: duel::Rules::KEEPS,
            },
            Op::End,
        ],
        ..CHEST_MAP.npcs[0]
    }],
    ..CHEST_MAP
};

/// A script deals: the music changes, the game plays out, a card
/// changes hands, and the script goes on. A card they win they keep for
/// next time; the game is counted.
#[test]
fn a_game_of_cards_from_a_script() {
    let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
    game.player.dir = Dir::Up;
    game.inventory[assets::CARD_CASE] = 1;
    game.cards.set(0, 5);
    // A point short of a level each.
    for card in &mut game.cards.all {
        card.exp = cards::LEVELS[0] - 1;
    }
    tap(&mut game, A);
    assert!(game.duel.is_some());
    assert!(
        game.take_audio()
            .contains(&AudioEvent::Music(assets::CARD_MUSIC))
    );
    for _ in 0..10_000 {
        if game.duel.is_none() {
            break;
        }
        tap(&mut game, A);
    }
    assert!(game.duel.is_none(), "never ended");
    tap(&mut game, NONE);
    assert_eq!(game.fight, Fight::None, "the script went on");
    assert!(game.hand.iter().all(|&(c, _)| c == 0));
    let mira = save::hash(b"mira");
    let total = game.cards.total();
    match total {
        4 => assert!(game.taken.len() == 1 && game.taken[0].0 == mira && game.taken[0].1.card == 0),
        6 => {
            assert!(game.taken.is_empty() && game.cards.counts()[1..4].iter().sum::<u8>() == 1)
        }
        _ => assert_eq!(total, 5, "a draw"),
    }
    // Each played a game: a point each, more for each card it turned;
    // up a level, each with a note.
    let played = game.cards.all.iter().chain(game.taken.iter().map(|t| &t.1));
    assert!(played.filter(|c| c.card == 0).all(|c| c.level() == 1));
    let level = |n: &Note| matches!(n, Note::Line(text, ..) if text.contains("level 1, strength"));
    assert!(game.notes.iter().any(level), "{:?}", game.notes);
    // A win against them counted, and nothing else.
    let won = usize::from(total == 6);
    assert_eq!(
        game.wins.iter().map(|w| usize::from(w.1)).sum::<usize>(),
        won
    );
}

/// What comes is marked as new, paler once the cursor's been on it, till the
/// Items are left, and as new as ever if they're only gone by; not what's there already, bought or taken off. The Cards
/// are while a card in them is.
#[test]
fn new_till_looked_at() {
    let mut game = Game::with_map(Map::new(&CHEST_MAP), Point::new(40, 38));
    game.player.dir = Dir::Up;
    let (x, b) = (Buttons { x: true, ..NONE }, Buttons { b: true, ..NONE });
    let (down, right) = (
        Buttons { down: true, ..NONE },
        Buttons {
            right: true,
            ..NONE
        },
    );
    // The items with a star, and whether it's pale.
    let new = |game: &Game| -> std::vec::Vec<(usize, bool)> {
        let star = |i| game.unseen.item(i).map(|star| (i, star.pale));
        (0..ITEM_COUNT).filter_map(star).collect()
    };
    let tab = |game: &Game| game.unseen.tab().map(|star| star.pale);
    game.inventory[1] = 1;
    tap(&mut game, NONE);
    assert_eq!(new(&game), [(1, false)]);
    // From the chest; and more of what's there is nothing new.
    tap(&mut game, A);
    game.inventory[1] = 5;
    while game.dialogue.is_some() || game.holding.is_some() {
        tap(&mut game, A);
    }
    assert_eq!(new(&game), [(0, false), (1, false)]);
    // Only going by, to another tab: they're all as new as before.
    game.recent = None;
    tap(&mut game, x);
    tap(&mut game, right);
    assert_eq!(new(&game), [(0, false), (1, false)]);
    tap(&mut game, x);
    // Paler where the cursor's been, till the menu's closed, the tab's star
    // once they all are.
    tap(&mut game, x);
    tap(&mut game, A);
    assert_eq!(new(&game), [(0, true), (1, false)]);
    assert_eq!(tab(&game), Some(false));
    while game.menu.is_some() {
        tap(&mut game, x);
    }
    assert_eq!(new(&game), [(1, false)]);
    tap(&mut game, x);
    tap(&mut game, down);
    assert_eq!(new(&game), [(1, true)]);
    assert_eq!(tab(&game), Some(true));
    // Taken off, or bought: into the bag with the menu open.
    game.inventory[2] = 1;
    tap(&mut game, NONE);
    // Or till another tab's open.
    tap(&mut game, right);
    assert!(game.menu.is_some());
    assert_eq!((new(&game), tab(&game)), (std::vec![], None));
    tap(&mut game, x);
    // Gone and back, it's new again.
    game.inventory[1] = 0;
    tap(&mut game, NONE);
    game.inventory[1] = 1;
    tap(&mut game, NONE);
    assert_eq!(new(&game), [(1, false)]);
    // Cards: in the Cards, on the bag's list too, till each is looked at.
    game.inventory = [0; ITEM_COUNT];
    game.inventory[assets::CARD_CASE] = 1;
    tap(&mut game, NONE);
    game.cards.set(0, 1);
    game.cards.set(1, 1);
    tap(&mut game, NONE);
    let pale = |game: &Game| [0, 1].map(|c| game.unseen.card(c).map(|star| star.pale));
    assert_eq!(new(&game), [(assets::CARD_CASE, false)]);
    tap(&mut game, x);
    tap(&mut game, A);
    assert!(game.menu.as_ref().is_some_and(|m| m.case.is_some()));
    assert_eq!(pale(&game), [Some(true), Some(false)]);
    assert_eq!(new(&game), [(assets::CARD_CASE, false)]);
    tap(&mut game, right);
    assert_eq!(pale(&game), [Some(true), Some(true)]);
    // Back on the bag's list, still in the Items.
    tap(&mut game, b);
    assert_eq!(new(&game), [(assets::CARD_CASE, true)]);
    tap(&mut game, x);
    assert_eq!((new(&game), pale(&game)), (std::vec![], [None, None]));
}

/// One card more than the player keeps, and one goes free before anything
/// else, no matter where it came from: not the last of a kind, and there's
/// no way out but that.
#[test]
fn too_many_cards_and_some_go_free() {
    let b = Buttons {
        b: true,
        ..Buttons::default()
    };
    let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
    for _ in 0..cards::KEPT {
        game.cards.add(cards::Card::plain(0));
    }
    tap(&mut game, Buttons::default());
    assert!(game.give.is_none());
    game.cards.add(cards::Card::plain(1));
    tap(&mut game, Buttons::default());
    // On the one that came, the only one of its kind: it stays.
    tap(&mut game, A);
    assert!(game.give.as_ref().is_some_and(|g| g.which().is_none()));
    tap(&mut game, b);
    assert!(game.give.is_some());
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    tap(&mut game, left);
    crate::shots::shot(&mut game, "cards-full");
    // The kind, which of them, then Yes instead of No.
    for button in [A, A, up] {
        tap(&mut game, button);
    }
    crate::shots::shot(&mut game, "cards-free");
    tap(&mut game, A);
    assert!(game.give.is_none());
    assert_eq!(game.cards.count(0) as usize, cards::KEPT - 1);
    assert_eq!(game.cards.count(1), 1);
    // Paid for later, see `(pay-freed)`.
    let worth = cards::Card::plain(0).strength();
    assert_eq!(
        (game.inventory[assets::SCALE], game.cards.freed),
        (0, worth)
    );
}

/// A card with no room at all for it is lost: a trap says so.
#[test]
fn no_room_for_a_card_traps() {
    let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
    for _ in 0..cards::MAX_CARDS {
        game.cards.add(cards::Card::plain(0));
    }
    game.update(Buttons::default());
    assert!(game.take_traps().is_empty());
    game.cards.add(cards::Card::plain(1));
    game.update(Buttons::default());
    assert_eq!(
        game.take_traps()[..],
        ["cards: no room for another, it's lost"]
    );
    assert_eq!(game.cards.count(1), 0);
}

/// Cards they win go on a list, oldest dropped when it's full, and
/// come off it when won back.
#[test]
fn cards_change_hands() {
    let mut game = Game::with_map(Map::new(&CARD_PLAYER), Point::new(40, 38));
    let mira = save::hash(b"mira");
    let end = |game: &mut Game, outcome| {
        game.duel = Some(Duel::new(
            &[1],
            &[],
            (0, 0, 0),
            duel::Rules::KEEPS,
            &game.cards,
            &[],
            1,
        ));
        game.fight = Fight::Cards {
            who: "mira",
            deck: &[1],
            skill: (0, 0),
            rules: duel::Rules::KEEPS,
        };
        game.end_duel(outcome);
    };
    use cards::{Card, Side};
    // The player's at `i`, lost; theirs, `card`, won.
    let lost = |game: &Game, i: usize| {
        let p = game.cards.all[i].placed(Side::You, i as u8);
        duel::Outcome::Lost(Some(p))
    };
    let won = |card: Card| duel::Outcome::Won(Some(card.placed(Side::Them, cards::Placed::NONE)));
    let (plain, levelled) = (
        Card::plain(0),
        Card {
            exp: 13,
            arrows: 0x11,
            card: 0,
        },
    );
    game.cards.set(0, 2);
    game.cards.add(levelled);
    let outcome = lost(&game, 2);
    end(&mut game, outcome);
    assert_eq!(
        (game.cards.count(0), &game.taken[..]),
        (2, &[(mira, levelled)][..])
    );
    assert_eq!(game.fight, Fight::Fought(Some(false)));
    // Won back as it was; one of the same kind but not that one isn't.
    end(&mut game, won(plain));
    assert_eq!(game.taken.len(), 1, "won back what wasn't theirs");
    end(&mut game, won(levelled));
    assert_eq!(game.cards.all.last(), Some(&levelled));
    assert!(game.taken.is_empty(), "won back");
    assert_eq!(game.notes.back(), Some(&Note::Got(Gain::Card(0), 1)));
    // Full: the oldest one the player still has goes, not the oldest.
    let (one, two) = (Card::plain(1), Card::plain(2));
    game.taken = core::iter::repeat_n((7, one), duel::TAKEN).collect();
    game.taken[0] = (7, two);
    game.cards.set(1, 1);
    game.cards.set(2, 0);
    let outcome = lost(&game, 0);
    end(&mut game, outcome);
    assert_eq!(game.taken.len(), duel::TAKEN);
    assert_eq!(game.taken[..2], [(7, two), (7, one)], "the only 2 stays");
    assert_eq!(game.taken.last(), Some(&(mira, plain)));
    // None the player has: the oldest.
    game.cards.set(1, 0);
    game.cards.set(0, 2);
    game.taken = core::iter::repeat_n((7, one), duel::TAKEN).collect();
    game.taken[0] = (7, two);
    let outcome = lost(&game, 0);
    end(&mut game, outcome);
    assert_eq!(game.taken[0], (7, one));
    // Backing out isn't losing.
    let cards = game.cards.clone();
    end(&mut game, duel::Outcome::Quit);
    assert_eq!((game.fight, game.cards), (Fight::Fought(None), cards));
}

/// Someone behind a counter is talked to across it; a chest behind a wall
/// isn't opened through it, nor is a dot picked up.
#[test]
fn no_chest_opens_through_a_wall() {
    let across = |npc: NpcDef| {
        let map = MapData {
            npcs: crate::fixtures::leak([NpcDef {
                feet: on(1, 0),
                talk: Some(0),
                ops: &[Op::End],
                ..npc
            }]),
            ..drawn(&[&["...", "###", "..."]])
        };
        let mut game = game_on(map, 1, 2);
        // Right up to it.
        game.player.pos = Actor::pos_for(on(1, 2) - Point::new(0, 6));
        game.player.dir = Dir::Up;
        game.npc_in_front().is_some()
    };
    let someone = NpcDef {
        sprite: Sprite::Character(assets::CHARACTERS[0].sprite),
        ..NpcDef::PROBE
    };
    assert!(across(someone));
    assert!(!across(NpcDef {
        chest: Some(0),
        sprite: Sprite::Chest { open: false },
        ..NpcDef::PROBE
    }));
    assert!(!across(NpcDef {
        sprite: Sprite::Dot,
        ..NpcDef::PROBE
    }));
}

/// Chests with a card on any map stay shut until there's a case to
/// keep it in: their scripts check for it before giving.
#[test]
fn card_chests_wait_for_the_case() {
    let chests = assets::MAPS
        .iter()
        .flat_map(|m| m.npcs)
        .filter(|n| n.chest.is_some() && n.ops.iter().any(|op| matches!(op, Op::GiveCard(..))));
    for chest in chests {
        let checks = chest.ops.iter().any(|op| {
                matches!(op, Op::JumpIfHas { item, .. } if usize::from(*item) == assets::CARD_CASE)
            });
        assert!(checks, "a card chest opens without the case");
    }
}

/// A mimic: its lid lifts for a moment by itself; opened, it's a battle
/// with the monster it is, and after it a chest again.
#[test]
fn a_mimic_is_a_chest_till_its_opened() {
    let monster = crate::fixtures::monster("Slime");
    let ops = crate::fixtures::leak([
        Op::Wait(20),
        Op::Open,
        Op::Wait(8),
        Op::Close,
        Op::End,
        Op::Fight {
            npc: "chest",
            monster,
            deadly: true,
        },
        Op::End,
    ]);
    let mimic = NpcDef {
        ops,
        start: Some(0),
        talk: Some(5),
        ..CHEST_MAP.npcs[0]
    };
    let map = MapData {
        npcs: crate::fixtures::leak([mimic]),
        ..CHEST_MAP
    };
    let mut game = Game::with_map(Map::new(crate::fixtures::leak(map)), Point::new(40, 38));
    game.player.dir = Dir::Up;
    let open = |game: &Game| match game.npcs[0].actor.sprite {
        Sprite::Chest { open } => open,
        _ => panic!("not a chest"),
    };
    let lifted = (0..60)
        .filter(|_| {
            game.update(NONE);
            open(&game)
        })
        .count();
    assert!((1..20).contains(&lifted) && !open(&game), "{lifted} ticks");
    tap(&mut game, A);
    for _ in 0..200 {
        game.update(NONE);
    }
    assert!(game.battle.is_some(), "no battle");
    let sprite = game.npcs[0].actor.sprite;
    assert!(!matches!(sprite, Sprite::Chest { .. }), "still a chest");
    game.party[0].attack = 999;
    // Beaten, it's still and shut before the fight's even over.
    let shut = |game: &Game| matches!(game.npcs[0].actor.sprite, Sprite::Chest { open: false });
    crate::battle_tests::fight_until(&mut game, &[A, A], shut);
    assert!(game.battle.is_some());
    crate::battle_tests::fight_until(&mut game, &[A, A], |game| game.battle.is_none());
    game.update(NONE);
    assert!(!open(&game));
}

pub(crate) fn tap(game: &mut Game, button: Buttons) {
    game.update(button);
    game.update(Buttons::default());
}

const A: Buttons = Buttons { a: true, ..NONE };
const X: Buttons = Buttons { x: true, ..NONE };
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

#[test]
fn chest_gives_its_item_once() {
    const {
        assert!(
            assets::ITEM_COUNT > 0 && assets::FLAG_COUNT > 0,
            "needs an item and a flag"
        )
    };
    let mut game = Game::with_map(Map::new(&CHEST_MAP), Point::new(40, 38));
    game.player.dir = Dir::Up;
    let does = game.a_does().expect("a chest ahead");
    tap(&mut game, A);
    let audio = game.take_audio();
    assert!(
        audio.contains(&AudioEvent::Sfx(Sfx::Item)) && audio.contains(&AudioEvent::Sfx(Sfx::Talk))
    );
    assert_eq!(game.notes.front(), Some(&Note::Got(Gain::Item(0), 2)));
    assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Got it!"));
    assert_eq!(game.inventory[0], 2);
    // Held up, gear or not.
    assert!(!matches!(assets::ITEMS[0].effect, items::Effect::Equip(..)));
    assert_eq!(game.holding.map(|(item, _)| item), Some(0));
    assert!(matches!(
        game.npcs[0].actor.sprite,
        Sprite::Chest { open: true }
    ));
    // A puts the note away first, and nothing else.
    let page = game.dialogue.as_ref().map(Dialogue::page_id);
    tap(&mut game, A);
    assert!(game.notes.is_empty());
    assert_eq!(game.dialogue.as_ref().map(Dialogue::page_id), page);
    tap(&mut game, A); // shows the rest
    tap(&mut game, A); // closes
    assert!(game.dialogue.is_none());
    // Open, there's only to look that it's empty.
    game.update(Buttons::default());
    assert_ne!(game.a_does(), Some(does));
    while game.holding.is_some() {
        game.update(Buttons::default());
    }
    tap(&mut game, A);
    assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("It's empty."));
    assert_eq!(game.inventory[0], 2);
    // Left alone, a note goes away by itself.
    let _ = game.notes.push_back(Note::Got(Gain::Item(0), 1));
    for _ in 0..NOTE_TICKS {
        game.update(Buttons::default());
    }
    assert!(game.notes.is_empty(), "the note stays up");
}

/// A shopkeeper selling the first item, with something to say before
/// and after.
static SHOP_MAP: MapData = MapData {
    npcs: &[NpcDef {
        name: "shopkeeper",
        sprite: Sprite::Character(assets::NINJA),
        chest: None,
        opened: None,
        plot: None,
        ops: &[
            Op::Say("Welcome!"),
            Op::Shop(&[(GOODS as u16, SHOP_PRICE)], defs::Num::Int(0)),
            Op::Say("Come again!"),
            Op::End,
        ],
        ..CHEST_MAP.npcs[0]
    }],
    ..CHEST_MAP
};

/// A door that wants the first key item: walking into it asks for it.
static DOOR_MAP: MapData = MapData {
    npcs: &[NpcDef {
        name: "door",
        sprite: Sprite::Tile(1),
        chest: None,
        opened: None,
        plot: None,
        ops: &[
            Op::Use {
                items: &[KEY as u16],
                title: None,
                otherwise: None,
                pairs: &[],
            },
            Op::Take(KEY as u16, 1),
            Op::Hide,
            Op::End,
        ],
        talk: None,
        touch: Some(0),
        ..CHEST_MAP.npcs[0]
    }],
    ..CHEST_MAP
};
/// The first key item but the Cards, which open by themselves.
const KEY: usize = {
    let mut i = 0;
    while i == assets::CARD_CASE || !matches!(ITEMS[i].effect, Effect::Key) {
        i += 1;
    }
    i
};
/// The first item with a price: no key.
const GOODS: usize = {
    let mut i = 0;
    while ITEMS[i].price.is_none() {
        i += 1;
    }
    i
};

#[test]
fn a_locked_door_asks_for_its_key() {
    let up = Buttons { up: true, ..NONE };
    let walk_into = |game: &mut Game| {
        for _ in 0..20 {
            game.update(up);
        }
    };
    // Without the key: everything's greyed out, A does nothing, B leaves.
    let mut game = Game::with_map(Map::new(&DOOR_MAP), Point::new(40, 46));
    game.inventory[GOODS] = 1;
    walk_into(&mut game);
    assert!(game.menu.is_some(), "no item picker");
    tap(&mut game, A);
    assert!(game.menu.is_some());
    // B while still pushing up: no new picker until the next bump.
    game.update(Buttons { b: true, ..up });
    assert!(game.menu.is_none());
    assert!(!game.npcs[0].hidden);
    walk_into(&mut game);
    assert!(game.menu.is_none(), "the picker came back by itself");
    // With the key, after stepping back: A opens the door.
    game.inventory[KEY] = 1;
    for _ in 0..10 {
        game.update(Buttons { down: true, ..NONE });
    }
    walk_into(&mut game);
    assert!(game.menu.is_some());
    tap(&mut game, A);
    tap(&mut game, NONE);
    assert!(game.menu.is_none());
    assert!(game.npcs[0].hidden, "the door is still there");
    assert_eq!(game.inventory[KEY], 0);
}

/// What the shop on [`SHOP_MAP`] asks for [`GOODS`], not their own
/// price.
const SHOP_PRICE: u16 = 7;

/// A shop sells at its prices; it buys back at half the item's own.
#[test]
fn shops_buy_and_sell() {
    let own = ITEMS[GOODS].price.unwrap();
    assert_ne!(own, SHOP_PRICE);
    let price = u32::from(SHOP_PRICE);
    let mut game = Game::with_map(Map::new(&SHOP_MAP), Point::new(40, 38));
    game.player.dir = Dir::Up;
    game.gold = 3 * price + 1;
    tap(&mut game, A);
    assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Welcome!"));
    while game.dialogue.is_some() {
        tap(&mut game, A);
    }
    let (left, right) = (
        Buttons { left: true, ..NONE },
        Buttons {
            right: true,
            ..NONE
        },
    );
    // The shop opens on Buy: A asks how many, from one up to what the
    // gold pays for, and A again buys them.
    tap(&mut game, NONE);
    assert!(game.menu.is_some(), "no shop");
    tap(&mut game, A);
    for _ in 0..4 {
        tap(&mut game, right);
    }
    tap(&mut game, left);
    tap(&mut game, A);
    assert_eq!((game.gold, game.inventory[GOODS]), (price + 1, 2));
    assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Coin)));
    // B backs out of it.
    tap(&mut game, A);
    tap(&mut game, Buttons { b: true, ..NONE });
    assert!(game.menu.is_some(), "left the shop");
    assert_eq!(game.inventory[GOODS], 2);
    tap(&mut game, A);
    tap(&mut game, A);
    // Not enough for another.
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!((game.gold, game.inventory[GOODS]), (1, 3));
    // Sell them back for half their own price.
    tap(&mut game, right);
    tap(&mut game, A);
    tap(&mut game, Buttons { up: true, ..NONE });
    tap(&mut game, A);
    assert_eq!(game.inventory[GOODS], 0);
    assert_eq!(game.gold, 1 + 3 * u32::from((own / 2).max(1)));
    // Leaving lets the shopkeeper finish.
    tap(&mut game, Buttons { b: true, ..NONE });
    assert!(game.menu.is_none());
    tap(&mut game, NONE);
    assert_eq!(game.dialogue.as_ref().map(|d| d.text), Some("Come again!"));
}

#[test]
fn the_party_window_shows_what_an_item_would_do() {
    let (potion, heal) = ITEMS
        .iter()
        .enumerate()
        .find_map(|(i, item)| match item.effect {
            Effect::Heal(hp) => Some((i, hp)),
            _ => None,
        })
        .expect("a healing item");
    let mut stats = Stats::new(0);
    stats.hp = 1;
    assert_eq!(stats.effect_of(potion), Some(("HP", 1, 1 + heal)));
    stats.hp = stats.max_hp - 1;
    let full = stats.max_hp;
    assert_eq!(stats.effect_of(potion), Some(("HP", full - 1, full)));
}

#[test]
fn potions_heal_in_the_menu() {
    let potion = ITEMS
        .iter()
        .position(|item| matches!(item.effect, Effect::Heal(_)))
        .expect("a healing item");
    let mut game = crate::npc_tests::open_ground();
    game.inventory[potion] = 1;
    game.party[0].hp = 1;
    tap(&mut game, X);
    assert!(game.menu.is_some());
    // A picks the potion and asks who gets it, A again uses it.
    tap(&mut game, A);
    assert_eq!(game.party[0].hp, 1, "used without choosing who gets it");
    tap(&mut game, A);
    assert!(game.party[0].hp > 1, "should heal");
    assert_eq!(game.inventory[potion], 0);

    // At full HP the potion stays, and so does the party window.
    game.inventory[potion] = 1;
    game.party[0].hp = game.party[0].max_hp;
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!(game.inventory[potion], 1);
    assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Denied)));
}

/// Holding down in a list moves once, then after a moment on and on,
/// up to its end; not in a menu opened while walking, until pressed
/// again.
#[test]
fn holding_down_scrolls_lists() {
    let mut game = crate::npc_tests::open_ground();
    game.inventory[..10].fill(1);
    let down = Buttons {
        down: true,
        ..Default::default()
    };
    let moves = |game: &mut Game, input: Buttons, ticks: u16| {
        let mut n = 0;
        for _ in 0..ticks {
            game.update(input);
            let cursor = AudioEvent::Sfx(Sfx::Cursor);
            n += game.take_audio().iter().filter(|&&e| e == cursor).count();
        }
        n
    };
    tap(&mut game, X);
    assert_eq!(moves(&mut game, down, REPEAT_DELAY), 1, "before the repeat");
    assert_eq!(moves(&mut game, down, 3 * REPEAT_EVERY), 3);
    // Held, it stops at the end; pressed again, it goes round.
    let items = game.inventory.iter().filter(|&&n| n > 0).count();
    moves(&mut game, down, 20 * REPEAT_EVERY);
    assert_eq!(game.menu.as_ref().unwrap().cursor(), items - 1);
    game.update(Buttons::default());
    assert_eq!(moves(&mut game, down, 1), 1);
    assert_eq!(game.menu.as_ref().unwrap().cursor(), 0, "didn't go round");
    tap(&mut game, Buttons { b: true, ..NONE });
    assert!(game.menu.is_none());
    // Walking down, then the menu opens.
    moves(&mut game, down, 40);
    moves(&mut game, Buttons { x: true, ..down }, 1);
    assert!(game.menu.is_some());
    assert_eq!(
        moves(&mut game, down, 3 * REPEAT_DELAY),
        0,
        "scrolled by itself"
    );
}

/// Something that heals all, from the menu: everyone gets it, whoever
/// has the cursor; at full HP it stays.
#[test]
fn heal_all_in_the_menu() {
    let medipack = ITEMS
        .iter()
        .position(|item| matches!(item.effect, Effect::HealAll(_)))
        .expect("an item that heals all");
    let Effect::HealAll(heal) = ITEMS[medipack].effect else {
        unreachable!()
    };
    let mut game = crate::npc_tests::open_ground();
    let _ = game.party.push(Stats::new(1));
    game.inventory[medipack] = 2;
    game.party[0].hp = 1;
    game.party[1].hp = game.party[1].max_hp - 1;
    tap(&mut game, X);
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!(game.party[0].hp, 1 + heal);
    assert_eq!(game.party[1].hp, game.party[1].max_hp);
    assert_eq!(game.inventory[medipack], 1);
    for stats in &mut game.party {
        stats.hp = stats.max_hp;
    }
    tap(&mut game, A);
    assert_eq!(game.inventory[medipack], 1, "used at full HP");
}

/// The bag holds 99 of a kind, or as many as the item says: the snake's
/// Scales come a row of cards at a time.
#[test]
fn the_bag_holds_so_many() {
    let mut bag = [0; assets::ITEM_COUNT];
    let onigiri = item_index("onigiri");
    assert!(crate::items::add(&mut bag, onigiri, 99));
    assert!(!crate::items::add(&mut bag, onigiri, 1));
    assert!(crate::items::add(&mut bag, assets::SCALE, 90));
    assert!(crate::items::add(&mut bag, assets::SCALE, 70));
    assert!(!crate::items::add(&mut bag, assets::SCALE, 100));
    assert_eq!((bag[onigiri], bag[assets::SCALE]), (99, 250));
}

/// Food doesn't reach the fallen; ginseng does, and only them.
#[test]
fn reviving_the_fallen() {
    let id = |id| assets::ITEM_IDS.iter().position(|&i| i == id).unwrap();
    let (onigiri, herb) = (id("onigiri"), id("ginseng"));
    let Effect::Revive(hp) = ITEMS[herb].effect else {
        panic!("the herb doesn't revive");
    };
    let mut inventory = [0; assets::ITEM_COUNT];
    (inventory[onigiri], inventory[herb]) = (1, 2);
    let mut rin = Stats::new(1);
    rin.hp = 0;
    assert_eq!(
        rin.use_item(&mut inventory, onigiri),
        "Needs reviving first."
    );
    assert_eq!((rin.hp, inventory[onigiri]), (0, 1));
    rin.use_item(&mut inventory, herb);
    assert_eq!((rin.hp, inventory[herb]), (hp, 1));
    assert_eq!(rin.use_item(&mut inventory, herb), "Still standing.");
    assert_eq!(inventory[herb], 1);
}

/// Spring Water gives MP back, up to the most, not to the fallen.
#[test]
fn spring_water_gives_mp() {
    let water = item_index("spring-water");
    let Effect::Mp(mp) = ITEMS[water].effect else {
        panic!("it gives no MP");
    };
    let mut inventory = [0; assets::ITEM_COUNT];
    inventory[water] = 3;
    let mut rin = Stats::new(1);
    rin.mp = 1;
    assert_eq!(
        rin.use_item(&mut inventory, water),
        format!("+{mp} MP").as_str()
    );
    assert_eq!((rin.mp, inventory[water]), (1 + mp, 2));
    rin.mp = rin.max_mp;
    assert_eq!(rin.use_item(&mut inventory, water), "MP is full.");
    (rin.hp, rin.mp) = (0, 0);
    assert_eq!(rin.use_item(&mut inventory, water), "Needs reviving first.");
    assert_eq!((rin.mp, inventory[water]), (0, 2));
}

/// The items that are worn in `slot`, with what they add.
fn gear(slot: Slot) -> Vec<(usize, u16)> {
    ITEMS
        .iter()
        .enumerate()
        .filter_map(|(i, item)| match item.effect {
            Effect::Equip(s, Stat::Attack, n) if s == slot => Some((i, n)),
            _ => None,
        })
        .collect()
}

#[test]
fn gear_raises_a_stat_and_swaps_with_whats_on() {
    let weapons = gear(Slot::Weapon);
    let [(first, a), (second, b), ..] = weapons[..] else {
        panic!("needs two weapons that raise attack");
    };
    let mut inventory = [0; assets::ITEM_COUNT];
    (inventory[first], inventory[second]) = (1, 1);
    let mut stats = Stats::new(0);
    stats.unequip(&mut inventory, Slot::Weapon);
    inventory[first] = 1;
    let base = stats.get(Stat::Attack);
    assert_eq!(stats.effect_of(first), Some(("ATK", base, base + a)));
    stats.use_item(&mut inventory, first);
    assert_eq!(stats.get(Stat::Attack), base + a);
    assert_eq!(inventory[first], 0);
    // The second weapon replaces the first, which goes back in the bag.
    stats.use_item(&mut inventory, second);
    assert_eq!(stats.get(Stat::Attack), base + b);
    assert_eq!((inventory[first], inventory[second]), (1, 0));
    assert!(stats.unequip(&mut inventory, Slot::Weapon));
    assert_eq!(stats.get(Stat::Attack), base);
    assert_eq!(inventory[second], 1);
    assert!(!stats.unequip(&mut inventory, Slot::Weapon));
    assert!(
        !assets::CONSUMABLES.contains(&(first as u16)),
        "gear in battle"
    );
}

/// Besides the stat it raises, gear lists every other one that
/// changes, with the piece it comes from: its own trade-off, or what
/// comes off.
#[test]
fn swapping_gear_shows_what_else_changes() {
    let (boots, ring, mail) = (
        item_index("swift-boots"),
        item_index("guard-ring"),
        item_index("chain-mail"),
    );
    let mut inventory = [1; assets::ITEM_COUNT];
    let mut stats = Stats::new(0);
    let (def, spd) = (stats.get(Stat::Defense), stats.get(Stat::Speed));
    // What each raises, and what else it changes.
    let raises = |item: usize| match ITEMS[item].effect {
        Effect::Equip(_, _, n) => n,
        _ => panic!("not gear"),
    };
    let also = |item: usize| ITEMS[item].also.unwrap().1;
    let plus = |stat: u16, n: i16| stat.saturating_add_signed(n);
    let mut ringed = stats;
    ringed.use_item(&mut inventory, ring);
    let guard = ringed.get(Stat::Defense);
    // Chain mail: DEF up, SPD down, its own.
    let mut others = stats.side_effects(Slot::Armor, Some(mail));
    assert_eq!(
        others.pop(),
        Some((mail, "SPD", spd, plus(spd, also(mail))))
    );
    assert!(others.is_empty());
    // Boots, then a ring over them: SPD goes with the boots, and their
    // DEF down too, not listed, DEF is the ring's line.
    stats.use_item(&mut inventory, boots);
    let lower = plus(def, also(boots));
    assert_eq!(stats.get(Stat::Defense), lower);
    let mut others = stats.side_effects(Slot::Accessory, Some(ring));
    assert_eq!(others.pop(), Some((boots, "SPD", spd + raises(boots), spd)));
    assert!(others.is_empty());
    assert_eq!(stats.effect_of(ring), Some(("DEF", lower, guard)));
    // Taking them off: DEF back up too.
    let mut others = stats.side_effects(Slot::Accessory, None);
    assert_eq!(others.pop(), Some((boots, "DEF", lower, def)));
    // The same again changes nothing.
    assert!(stats.side_effects(Slot::Accessory, Some(boots)).is_empty());
    let mut effect = heapless::String::<24>::new();
    ITEMS[boots].write_effect(&mut effect);
    assert_eq!(
        effect,
        format!("SPD +{}, DEF {:+}", raises(boots), also(boots)).as_str()
    );
}

#[test]
fn gear_goes_on_from_items_and_off_from_status() {
    let (weapon, _) = gear(Slot::Weapon)[0];
    let mut game = crate::npc_tests::open_ground();
    game.party[0].unequip(&mut [0; assets::ITEM_COUNT], Slot::Weapon);
    game.inventory[weapon] = 1;
    tap(&mut game, X);
    // The weapon is the only item: A picks it, A again puts it on.
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!(game.party[0].worn(Slot::Weapon), Some(weapon));
    assert_eq!(game.inventory[weapon], 0);
    assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Equip)));
    // Status: A moves to the gear, A on the weapon (first) lists what
    // fits; nothing's in the bag, so the cursor is on Remove: A.
    let right = Buttons {
        right: true,
        ..NONE
    };
    tap(&mut game, right);
    tap(&mut game, A);
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!(game.party[0].worn(Slot::Weapon), None);
    assert_eq!(game.inventory[weapon], 1);
    // Now it's in the bag: the cursor starts on it, A puts it back on.
    tap(&mut game, A);
    tap(&mut game, A);
    assert_eq!(game.party[0].worn(Slot::Weapon), Some(weapon));
    assert_eq!(game.inventory[weapon], 0);
    // Remove on an empty slot does nothing; B leaves the list.
    let (b, down, up) = (
        Buttons { b: true, ..NONE },
        Buttons { down: true, ..NONE },
        Buttons { up: true, ..NONE },
    );
    tap(&mut game, down);
    tap(&mut game, A);
    tap(&mut game, up);
    game.take_audio();
    tap(&mut game, A);
    assert!(game.take_audio().contains(&AudioEvent::Sfx(Sfx::Denied)));
    assert_eq!(game.party[0].worn(Slot::Armor), None);
    tap(&mut game, b);
    // B goes back to paging the party, another B closes.
    tap(&mut game, b);
    assert!(game.menu.is_some());
    tap(&mut game, b);
    assert!(game.menu.is_none());
}

#[test]
fn b_backs_out_of_the_party_window() {
    let mut game = crate::npc_tests::open_ground();
    game.inventory[0] = 1;
    game.party[0].hp = 1;
    tap(&mut game, X);
    tap(&mut game, A);
    let b = Buttons { b: true, ..NONE };
    tap(&mut game, b);
    assert!(game.menu.is_some(), "B should only close the party window");
    assert_eq!(
        (game.inventory[0], game.party[0].hp),
        (1, 1),
        "used the item"
    );
    tap(&mut game, b);
    assert!(game.menu.is_none());
}

#[test]
fn menu_pauses_the_game() {
    let mut game = crate::npc_tests::open_ground();
    tap(&mut game, X);
    let before = game.player.pos;
    for _ in 0..30 {
        game.update(Buttons { down: true, ..NONE });
    }
    assert_eq!(game.player.pos, before);
    tap(&mut game, Buttons { b: true, ..NONE });
    assert!(game.menu.is_none());
}
/// A Gold Turnip opens from the menu into honey, a scroll or its card,
/// the card only with the Cards.
#[test]
fn a_gold_turnip_opens_into_something() {
    use crate::tests::{PRESS_A, tap};
    let mut game = Game::with_map(Map::new(&CHEST_MAP), Point::new(40, 70));
    let turnip = item_index("gold-turnip");
    let card = assets::CARD_IDS
        .iter()
        .position(|&c| c == "gold-turnip-card")
        .unwrap();
    let items::Effect::Random(choices) = assets::ITEMS[turnip].effect else {
        panic!("not something to open");
    };
    let what: std::vec::Vec<Gain> = choices.iter().map(|&(g, _)| g).collect();
    game.inventory[turnip] = 200;
    for _ in 0..100 {
        game.open(turnip);
    }
    assert_eq!(game.inventory[turnip], 100);
    assert_eq!(game.cards.count(card), 0, "a card without the Cards");
    game.inventory[assets::CARD_CASE] = 1;
    for _ in 0..100 {
        game.open(turnip);
    }
    assert!(game.cards.count(card) > 0, "never the card");
    let got: u32 = (0..assets::ITEM_COUNT)
        .filter(|&i| i != turnip && i != assets::CARD_CASE)
        .map(|i| u32::from(game.inventory[i]))
        .sum();
    assert_eq!(got + u32::from(game.cards.count(card)), 200);
    assert!(what.contains(&Gain::Item(item_index("honey"))));
    // From the menu: A on it.
    game.inventory[turnip] = 2;
    game.menu = Some(Menu::new(None));
    let left = game.inventory[turnip];
    let at = (0..assets::ITEM_COUNT)
        .filter(|&i| game.inventory[i] > 0)
        .position(|i| i == turnip);
    for _ in 0..at.unwrap() {
        tap(
            &mut game,
            Buttons {
                down: true,
                ..Buttons::default()
            },
        );
    }
    game.notes.clear();
    // Asked first, no to begin with: that leaves it; yes opens it.
    tap(&mut game, PRESS_A);
    tap(&mut game, PRESS_A);
    assert_eq!(game.inventory[turnip], left, "opened without asking");
    assert!(game.menu.is_some(), "the menu closed");
    tap(&mut game, PRESS_A);
    tap(
        &mut game,
        Buttons {
            up: true,
            ..Buttons::default()
        },
    );
    tap(&mut game, PRESS_A);
    assert_eq!(game.inventory[turnip], left - 1);
    assert_eq!(game.notes.len(), 1, "no note of what came out");
    assert!(game.menu.is_some(), "the menu closed");
}

/// Most at home in leaf magic, they won't put on a cursed weapon: it stays
/// in the bag, with a line of theirs or what they do; other gear, and a
/// cursed accessory, they do. On already, it stays on.
#[test]
fn leaf_refuses_cursed_weapons() {
    let (fang, band, sword) = (
        item_index("night-fang"),
        item_index("brawl-band"),
        item_index("sword"),
    );
    let mut bag = [0; assets::ITEM_COUNT];
    (bag[fang], bag[band], bag[sword]) = (2, 1, 1);
    let hana = crate::assets::CHARACTER_IDS
        .iter()
        .position(|&c| c == "hana");
    let mut hana = Stats::new(hana.unwrap() as u16);
    let worn = hana.worn(Slot::Weapon);
    let said = hana.use_item(&mut bag, fang);
    assert!(said.starts_with(&format!("{}: ", hana.name)), "{said}");
    assert_eq!((bag[fang], hana.worn(Slot::Weapon)), (2, worn));
    let lines: std::collections::BTreeSet<_> = (0..9).map(|dice| hana.refusal(dice)).collect();
    assert!(lines.len() > 1, "always the same line");
    hana.use_item(&mut bag, sword);
    assert_eq!(hana.worn(Slot::Weapon), Some(sword));
    hana.use_item(&mut bag, band);
    assert_eq!(hana.worn(Slot::Accessory), Some(band));
    // The Hero turns to leaf with one on already: on it stays.
    let mut hero = Stats::new(0);
    hero.use_item(&mut bag, fang);
    assert_eq!(hero.worn(Slot::Weapon), Some(fang));
    hero.affinity = [10, 0, 0, 0, 10];
    assert!(hero.refuses(fang), "as much leaf as fire");
    assert_eq!(hero.worn(Slot::Weapon), Some(fang));
    let refusal = format!("{} refuses to equip it.", hero.name);
    assert_eq!(hero.refusal(3), refusal.as_str());
}

/// A Life or Mind Scroll burned into an accessory: more HP or MP to have
/// while it's worn, gone with it.
#[test]
fn worn_scrolls_give_more_hp_and_mp() {
    let mut hero = Stats::new(0);
    let mut bag = [0; ITEM_COUNT];
    let (coral, pearl) = (item_index("coral-ring"), item_index("pearl-ring"));
    (bag[coral], bag[pearl]) = (1, 1);
    let (hp, mp) = (hero.max_hp, hero.max_mp);
    hero.use_item(&mut bag, coral);
    assert_eq!((hero.most_hp(), hero.most_mp()), (hp + 15, mp));
    hero.hp = hp;
    let honey = item_index("honey");
    bag[honey] = 1;
    hero.use_item(&mut bag, honey);
    assert_eq!(hero.hp, hp + 15, "all of it");
    hero.use_item(&mut bag, pearl);
    assert_eq!((hero.hp, hero.most_hp()), (hp, hp));
    assert_eq!(hero.most_mp(), mp + 5);
}

/// What accessories say they do: their stats, then what their scrolls
/// give; all of it fits.
#[test]
fn accessories_say_what_they_give() {
    let says = |id: &str| {
        let mut s = heapless::String::<48>::new();
        ITEMS[item_index(id)].write_effect(&mut s);
        s.as_str().to_owned()
    };
    assert_eq!(says("spyglass"), "foes' HP bars");
    assert_eq!(says("storm-ring"), "SPD +2, half thunder damage");
    assert_eq!(says("coral-ring"), "half ice damage, HP +15");
    assert_eq!(says("pearl-ring"), "MP +5, MP comes back");
    assert_eq!(says("guard-ring"), "Accessory DEF +6");
    assert_eq!(says("iron-anklet"), "DEF +6, SPD -3");
    assert_eq!(says("lotus-charm"), "Purifies bad scrolls");
    for item in ITEMS {
        let mut s = heapless::String::<256>::new();
        item.write_effect(&mut s);
        assert!(s.len() <= 48, "{}: {s}", item.name);
    }
}

/// A bad scroll put in a weapon before anyone knew what it was: stuck there,
/// its penalty on, and the weapon stuck with it, till a curse is lifted or
/// battles have worked it loose. Who can't stand a cursed weapon won't put it in.
#[test]
fn a_bad_scroll_is_stuck_in_a_weapon() {
    let unknown = |what: &dyn Fn(usize) -> bool| {
        let mut items = (0..ITEM_COUNT).filter(|&i| ITEMS[i].effect == Effect::Scroll);
        items.find(|&i| known(i) != i && what(known(i))).unwrap()
    };
    let slows = |i: usize| matches!(ITEMS[i].bad, Some(Bad::Stat(Stat::Speed, _)));
    let (bad, good) = (
        unknown(&slows),
        unknown(&|i| crate::skills::taught(i).is_some()),
    );
    let (staff, sword) = (item_index("bo-staff"), item_index("sword"));
    let mut bag = [0; ITEM_COUNT];
    (bag[staff], bag[sword], bag[bad], bag[good]) = (1, 1, 2, 1);
    let mut hero = Stats::new(0);
    hero.use_item(&mut bag, staff);
    let speed = hero.get(Stat::Speed);
    hero.socket(&mut bag, 0, Some(bad));
    hero.socket(&mut bag, 1, Some(good));
    let holds = |hero: &Stats, n: usize| hero.scrolls[n].map(|s| usize::from(s.scroll));
    assert_eq!(holds(&hero, 0), Some(known(bad)));
    assert_eq!(holds(&hero, 1), Some(known(good)));
    assert_eq!((bag[bad], bag[good]), (1, 0));
    assert!(hero.get(Stat::Speed) < speed);
    // Nothing takes it out, nor the weapon off; the other comes out.
    hero.socket(&mut bag, 0, None);
    hero.socket(&mut bag, 1, None);
    assert_eq!(holds(&hero, 0), Some(known(bad)));
    assert_eq!((holds(&hero, 1), bag[known(good)]), (None, 1));
    assert!(!hero.unequip(&mut bag, Slot::Weapon));
    hero.use_item(&mut bag, sword);
    assert_eq!(hero.worn(Slot::Weapon), Some(staff));
    // The curse lifted: in the bag, the weapon still on.
    assert!(hero.lift_curse(&mut bag));
    assert_eq!((holds(&hero, 0), bag[known(bad)]), (None, 1));
    assert_eq!(hero.worn(Slot::Weapon), Some(staff));
    assert!(!hero.lift_curse(&mut bag));
    // Or worked loose, by all of the AP: out, and as bad as ever.
    hero.socket(&mut bag, 0, Some(bad));
    let needed = crate::skills::purify_needed(known(bad));
    assert!(hero.loosen(needed - 1).is_empty());
    assert_eq!(hero.loosen(1), [known(bad)]);
    assert_eq!((holds(&hero, 0), hero.get(Stat::Speed)), (None, speed));
    hero.affinity = [0, 0, 0, 0, 10];
    assert!(hero.refuses(bad) && !hero.refuses(good));
}
