//! Tests of the game as a whole, and what other tests use.

use super::*;
use crate::{
    assets::MapData,
    days::SLEEP_TICKS,
    fixtures::{door, drawn, game_on, leak, on, room, tile},
    flute::OnMap,
    scene::Actors,
    walking::SPEED,
};

pub(crate) fn press(game: &mut Game, input: Buttons, ticks: u32) {
    for _ in 0..ticks {
        game.update(input);
    }
}

fn collides(game: &Game) -> bool {
    game.map
        .is_blocked(&game.player.hitbox(), game.player.level)
}

#[test]
fn start_position_is_free() {
    assert!(!collides(&Game::new()));
}

#[test]
fn walls_stop_the_player() {
    let mut game = room();
    // Walk left for a long time: the border must stop us.
    press(
        &mut game,
        Buttons {
            left: true,
            ..Default::default()
        },
        1000,
    );
    assert!(game.player.hitbox().top_left.x >= 0, "left the map");
    assert!(!collides(&game));
}

#[test]
fn holding_the_joystick_press_cycles_scale() {
    let mut game = room();
    let center = Buttons {
        center: true,
        ..Default::default()
    };
    // Short presses do nothing.
    for _ in 0..5 {
        press(&mut game, center, ZOOM_HOLD - 1);
        game.update(Buttons::default());
    }
    assert_eq!(SCALES[game.scale], 2);
    // Neither does holding it while walking.
    let walking = Buttons {
        right: true,
        ..center
    };
    press(&mut game, walking, 2 * ZOOM_HOLD);
    assert_eq!(SCALES[game.scale], 2);
    // A long press changes it once, however long it's held.
    game.update(Buttons::default());
    press(&mut game, center, 3 * ZOOM_HOLD);
    assert_eq!(SCALES[game.scale], 3);
}

/// Zoomed in as far as still shows 120 pixels each way.
#[test]
fn the_zoom_fits_the_screen() {
    let mut game = room();
    for (side, scale) in [(240, 2), (128, 1), (100, 1), (360, 3), (320, 2)] {
        game.fit(Size::new(side + 80, side));
        assert_eq!(SCALES[game.scale], scale, "{side}");
    }
}

#[test]
fn rin_is_gone_from_the_dojo_from_the_first_frame() {
    let mut game = Game::new();
    let _ = game.party.push(Stats::new(1));
    let dojo = assets::MAPS
        .iter()
        .position(|map| core::ptr::eq(*map, &assets::DOJO))
        .expect("the dojo");
    game.enter(&assets::Warp {
        area: Rectangle::zero(),
        map: dojo as u8,
        to: Point::new(7 * 16 + 8, 6 * 16),
        facing: None,
        secret: false,
    });
    // Entered half way through the fade, so it's drawn before the next
    // update runs any script.
    let rin = game
        .npcs
        .iter()
        .find(|npc| npc.def.name == "Rin")
        .expect("Rin");
    assert!(rin.hidden, "Rin is still there with Rin in the party");
}

pub(crate) fn tap(game: &mut Game, button: Buttons) {
    game.update(button);
    press(game, Buttons::default(), 2);
}

pub(crate) const PRESS_A: Buttons = Buttons {
    a: true,
    up: false,
    down: false,
    left: false,
    right: false,
    center: false,
    b: false,
    x: false,
    y: false,
    repeat: false,
};

/// Saving from the menu in the village, then loading that save in a
/// new game, comes back to the same place and everything.
#[test]
fn a_save_comes_back() {
    let (x, right, down) = (
        Buttons {
            x: true,
            ..Default::default()
        },
        Buttons {
            right: true,
            ..Default::default()
        },
        Buttons {
            down: true,
            ..Default::default()
        },
    );
    let mut game = crate::npc_tests::open_ground();
    press(&mut game, down, 20);
    (game.gold, game.inventory[1]) = (77, 3);
    let (feet, party) = (game.player.feet(), game.party.len());
    tap(&mut game, x);
    for _ in 0..4 {
        tap(&mut game, right); // to Save
    }
    tap(&mut game, PRESS_A); // the first slot
    let (slot, bytes) = game.take_save().expect("nothing to store");
    assert_eq!(slot, 0);
    assert!(game.menu.is_some(), "menu closed after saving");

    let mut game = Game::boot([&bytes, &[], &[]]);
    assert!(game.title.is_some(), "no start screen");
    tap(&mut game, PRESS_A); // Continue: that save, the latest
    assert!(game.title.is_none() && game.slots.is_none());
    assert_eq!(
        (game.player.feet(), game.gold, game.inventory[1]),
        (feet, 77, 3)
    );
    assert_eq!(game.party.len(), party);
}

/// Loading a save plays the music of the map it was made on, from
/// silence, coming up as the screen lights up from dark.
#[test]
fn loading_plays_the_maps_music() {
    // On whichever map a new game starts.
    let mut game = Game::new();
    game.save_to(0);
    let track = game.map.music();
    game.take_audio();
    game.start(game.saves[0].clone());
    let heard = game.take_audio();
    let music = heard
        .iter()
        .rposition(|e| matches!(e, AudioEvent::Music(_)));
    let music = music.expect("no music");
    assert_eq!(heard[music], AudioEvent::Music(track.unwrap()));
    let volume = |e: &AudioEvent| match *e {
        AudioEvent::MusicVolume { volume, ms } => Some((volume, ms > 0)),
        _ => None,
    };
    let volumes: std::vec::Vec<_> = heard[music..].iter().filter_map(volume).collect();
    assert_eq!(volumes, [(0, false), (255, true)], "not from silence");
    assert_eq!(game.light(), 0, "not dark");
    press(&mut game, Buttons::default(), DAWN.into());
    assert_eq!(game.light(), 8, "still dark");
}

#[test]
fn saving_from_the_menu_only_where_there_are_no_monsters() {
    assert!(room().map.safe());
    assert!(!Map::new(crate::battle_tests::arena(0)).safe());
}

/// Y deletes a save, after asking; No is the answer at first.
#[test]
fn a_save_is_deleted_after_asking() {
    let mut game = Game::new();
    game.save_to(1);
    let (_, bytes) = game.take_save().unwrap();
    let mut game = Game::boot([&[], &bytes, &[]]);
    let (down, y) = (
        Buttons {
            down: true,
            ..Default::default()
        },
        Buttons {
            y: true,
            ..Default::default()
        },
    );
    // Load, from Continue on the start screen; the cursor is on the
    // second slot, the latest save.
    tap(&mut game, down);
    tap(&mut game, PRESS_A);
    tap(&mut game, y);
    tap(&mut game, PRESS_A); // No
    assert!(game.saves[1].is_some() && game.take_save().is_none());
    tap(&mut game, y);
    tap(&mut game, down); // Yes
    tap(&mut game, PRESS_A);
    assert!(game.saves[1].is_none());
    assert_eq!(
        game.take_save().map(|(slot, b)| (slot, b.len())),
        Some((1, 0))
    );
}

/// The start screen comes first: New Game under the cursor without a
/// save, starting where `spawn` is.
#[test]
fn a_new_game_from_the_start_screen() {
    let mut game = Game::boot([&[], &[], &[]]);
    assert!(game.title.is_some() && game.slots.is_none());
    tap(&mut game, PRESS_A);
    through_the_start(&mut game);
    assert_eq!(game.player.feet(), Game::new().player.feet());
}

/// The start screen plays its script's music, not that of where the
/// game begins.
#[test]
fn the_start_screen_has_music_of_its_own() {
    let mut game = Game::boot([&[], &[], &[]]);
    let played: Vec<u8> = (game.take_audio().into_iter())
        .filter_map(|e| match e {
            AudioEvent::Music(track) => Some(track),
            _ => None,
        })
        .collect();
    let begins = &assets::SCRIPT_WARPS[assets::NEW_GAME];
    let home = Map::new(assets::MAPS[usize::from(begins.map)]).music();
    assert!(!played.is_empty(), "quiet");
    assert!(
        home.is_none_or(|home| !played.contains(&home)),
        "{played:?}"
    );
}

/// Load opens the slots without New Game, and B goes back; Credits
/// shows `start.lisp`'s page, and A goes back.
#[test]
fn load_and_credits_go_back_to_the_start_screen() {
    let mut game = Game::new();
    game.save_to(0);
    let (_, bytes) = game.take_save().unwrap();
    let mut game = Game::boot([&bytes, &[], &[]]);
    let (down, b) = (
        Buttons {
            down: true,
            ..Default::default()
        },
        Buttons {
            b: true,
            ..Default::default()
        },
    );
    tap(&mut game, down); // Load
    tap(&mut game, PRESS_A);
    assert!(game.slots.is_some(), "no load screen");
    tap(&mut game, b);
    assert!(game.slots.is_none() && game.title.is_some(), "not back");

    tap(&mut game, down); // Credits
    tap(&mut game, PRESS_A);
    press(&mut game, Buttons::default(), 2);
    let said = game.dialogue.as_ref().map(|d| d.text).unwrap_or_default();
    assert!(said.contains("Ninja Adventure"), "credits: {said:?}");
    tap(&mut game, PRESS_A); // all of it
    tap(&mut game, PRESS_A); // closed
    press(&mut game, Buttons::default(), 2);
    assert!(game.dialogue.is_none() && !game.npcs.iter().any(Npc::busy));
    assert!(game.title.is_some(), "left the start screen");
}

/// Up to `n` taps of A until the dialogue offers its choices.
fn until_choosing(game: &mut Game, n: usize) {
    for _ in 0..n {
        if game
            .dialogue
            .as_ref()
            .is_some_and(|d| d.choosing(game.view().width))
        {
            return;
        }
        tap(game, PRESS_A);
    }
    panic!("no choices");
}

/// A new game: the start screen fades out, the hero joins, the good
/// morning's said in the dark; then the Hero wakes in bed where the
/// game begins, its music silent till then, and gets up beside it; not
/// again on coming back in.
#[test]
fn a_new_game_starts_with_a_good_morning() {
    let mut game = Game::boot([&[], &[], &[]]);
    assert!(game.party.is_empty(), "someone there before the start");
    tap(&mut game, PRESS_A); // New Game
    press(&mut game, Buttons::default(), 120);
    assert_eq!(game.light(), 0, "not dark");
    assert_eq!(game.party.len(), 1);
    assert_eq!(
        game.dialogue.as_ref().map(|d| d.text),
        Some("Good morning, Hero!")
    );
    game.take_audio();
    assert!(said(&mut game, 5).contains("elder is waiting"));
    assert!(game.title.is_none() && game.in_bed(), "not in bed");
    assert_eq!(assets::MAPS[game.map.index()].id, "home");
    let heard = game.take_audio();
    let music = heard.iter().position(|e| matches!(e, AudioEvent::Music(_)));
    let silent = AudioEvent::MusicVolume { volume: 0, ms: 0 };
    assert_eq!(heard.get(music.expect("no music") + 1), Some(&silent));
    press(&mut game, Buttons::default(), SLEEP_TICKS.into());
    assert!(game.sleep.is_none() && game.light() == 8, "still in bed");
    assert_eq!(game.player.pos, Game::new().player.pos);
    game.enter(&assets::SCRIPT_WARPS[assets::NEW_GAME]);
    assert!(
        game.sleep.is_none() && game.dialogue.is_none(),
        "morning again"
    );
}

/// Through a new game's scene, reading on, till it's begun.
pub(crate) fn through_the_start(game: &mut Game) {
    for _ in 0..1000 {
        if game.title.is_none() && game.sleep.is_none() {
            return;
        }
        tap(game, PRESS_A);
    }
    panic!("the game didn't begin");
}

/// The Sun Song on a rainy day, where it rains: dry for the day.
#[test]
fn sun_song_clears_the_rain() {
    let wet = assets::MAPS
        .iter()
        .find(|m| m.rain)
        .expect("a map with rain");
    let mut game = Game::with_map(Map::new(wet), wet.npcs[0].feet);
    let raining = usize::from(assets::RAINING);
    game.flags[raining] = true;
    game.weather = game.weather_here();
    game.sing(assets::LULLABY);
    assert!(game.flags[raining], "the Lullaby's no Sun Song");
    game.sing(assets::SUN_SONG);
    assert!(!game.flags[raining] && game.flash > 0);
}

/// A rain song on a dry day, where it rains: rain for the day; where it
/// doesn't, nothing.
#[test]
fn rain_songs_bring_rain() {
    let rainy: Vec<usize> = (0..assets::SONGS.len())
        .filter(|&s| assets::SONGS[s].map == Some(OnMap::Rain))
        .collect();
    assert!(!rainy.is_empty(), "no rain song");
    let raining = usize::from(assets::RAINING);
    for song in rainy {
        let kinds: [fn(&MapData) -> bool; 2] = [|m| m.rain, |m| !m.rain && !m.snow];
        for kind in kinds {
            let map = assets::MAPS.iter().copied().find(|m| kind(m));
            let map = map.expect("maps with rain and without");
            let mut game = Game::with_map(Map::new(map), map.npcs[0].feet);
            game.flags[raining] = false;
            game.sing(song);
            assert_eq!(
                game.flags[raining],
                map.rain,
                "{} on {}",
                assets::SONGS[song].name,
                map.id
            );
            assert_eq!(game.weather.wanted().1, map.rain);
        }
    }
}

/// Where it snows, a rain song has it snow hard, and the Sun Song ends
/// that; what falls there wets nothing.
#[test]
fn rain_songs_bring_snow_where_its_cold() {
    let snowy = leak(MapData {
        snow: true,
        ..drawn(&[&["...", "...", "..."]])
    });
    let mut game = Game::with_map(Map::new(snowy), on(1, 1));
    let raining = usize::from(assets::RAINING);
    let rain = (0..assets::SONGS.len())
        .find(|&s| assets::SONGS[s].map == Some(OnMap::Rain))
        .expect("a rain song");
    game.sing(rain);
    assert!(game.flags[raining] && game.weather.wanted().1);
    assert!(!game.raining_here());
    game.sing(assets::SUN_SONG);
    assert!(!game.flags[raining] && !game.weather.wanted().1);
}

/// Ice at still water freezes the 3×3 tiles around the one ahead; on it
/// the leader slides till something's in the way, then may turn, and
/// slides off it square on a tile. Where the water flows, it doesn't
/// freeze.
#[test]
fn ice_freezes_water_to_slide_on() {
    let go = |dir: fn(&mut Buttons)| {
        let mut b = Buttons::default();
        dir(&mut b);
        b
    };
    let (up, down, y) = (
        go(|b| b.up = true),
        go(|b| b.down = true),
        go(|b| b.y = true),
    );
    let map = || MapData {
        flowing: leak([(tile(6, 0), Dir::Right)]),
        ..drawn(&[&["~~~~~~~", "~~~~~~~", "~~~~~~~", ".......", "......."]])
    };
    let mut game = game_on(map(), 2, 3);
    game.player.dir = Dir::Up;
    let water = map::tile_of(game.player.feet()) - Point::new(0, 1);
    assert!(game.map.freezable(water.x, water.y), "no water at {water}");
    tap(&mut game, y);
    assert!(game.menu.is_none(), "cast without Ice");
    let ice = assets::SKILL_IDS.iter().position(|&s| s == "ice").unwrap();
    game.party[0].learnt[ice] = 1;
    tap(&mut game, y);
    assert!(game.menu.is_some(), "no picker");
    tap(&mut game, PRESS_A);
    until_cast(&mut game);
    assert!(game.pick == Pick::None);
    let iced = |game: &Game| {
        (water.y - 2..=water.y + 2)
            .flat_map(|y| (water.x - 2..=water.x + 2).map(move |x| (x, y)))
            .filter(|&(x, y)| game.map.iced(x, y))
            .count()
    };
    // Two rows of water; the land doesn't freeze, nor the row beyond.
    assert_eq!(iced(&game), 6);
    assert!(
        !game
            .map
            .is_blocked(&game.player.hitbox().translate(Point::new(0, -16)), 0)
    );
    // Up it slides, to the water still open, up held or not.
    press(&mut game, up, 11);
    assert!(game.slide.is_some(), "not sliding");
    press(&mut game, Buttons::default(), 30);
    assert!(game.slide.is_none() && game.on_ice());
    assert_eq!(map::tile_of(game.player.feet()), water - Point::new(0, 1));
    // Down, off it, square on the land.
    tap(&mut game, down);
    press(&mut game, Buttons::default(), 30);
    assert!(game.slide.is_none() && !game.on_ice());
    assert_eq!(game.player.px(), (water + Point::new(0, 1)) * map::TILE);
    // A new map, no ice.
    game.map = Map::new(leak(map()));
    assert_eq!(iced(&game), 0);
    game.map.freeze(5, 1);
    assert!(game.map.iced(5, 0) && game.map.iced(6, 1));
    assert!(!game.map.iced(6, 0), "flowing water froze");
}

/// On a dark map, Y with nothing ahead offers Fire: cast, it lights
/// the party's way, for its MP, till the map's left.
#[test]
fn fire_lights_the_dark() {
    let map = MapData {
        dark: true,
        warps: leak([door(0, 0)]),
        ..drawn(&[&["......"; 6]])
    };
    let mut game = game_on(map, 3, 3);
    let y = Buttons {
        y: true,
        ..Buttons::default()
    };
    tap(&mut game, y);
    assert!(game.menu.is_none(), "cast without Fire");
    let fire = assets::SKILL_IDS.iter().position(|&s| s == "fire").unwrap();
    game.party[0].learnt[fire] = 1;
    assert!(game.y_hint().is_some(), "Y not lit for Fire");
    let mp = game.party[0].mp;
    tap(&mut game, y);
    assert!(game.menu.is_some(), "no picker");
    tap(&mut game, PRESS_A);
    until_cast(&mut game);
    assert!(game.lantern, "no light");
    assert_eq!(game.party[0].mp, mp - assets::SKILLS[fire].mp);
    assert!(!game.y_hint().is_some(), "Y lit, the light on");
    let out = &game.map.warps()[0];
    game.enter(out);
    assert!(!game.lantern, "still lit on another map");
}

/// Only whoever stands under a bridge goes under it; beside it, it
/// doesn't cut anyone in half. A tree top is over those with their feet
/// under it, not those in front of it.
#[test]
fn only_those_under_a_bridge_go_under_it() {
    let ground: [&str; 5] = [".........."; 5];
    let bridge = [
        "..==......",
        "..==......",
        "..==......",
        "..==......",
        "..==......",
    ];
    let mut tree: Vec<u16> = vec![0; 50];
    tree[2 * 10 + 7] = 1;
    let map = || MapData {
        above: leak([&*tree.clone().leak()]),
        ..drawn(&[&ground, &bridge])
    };
    let under = |feet: Point| {
        let game = Game::with_map(Map::new(leak(map())), feet);
        game.stands_under(&game.player)
    };
    let edge = on(2, 2) - Point::new(8, 0);
    assert!(under(on(2, 2)), "under the bridge");
    assert!(
        under(edge - Point::new(7, 0)),
        "beside, its sprite under it"
    );
    assert!(!under(edge - Point::new(8, 0)), "clear of the bridge");
    assert!(under(on(7, 2)), "under the tree");
    assert!(!under(on(7, 3)), "in front of the tree");
    // Under it, the top of the head too.
    let game = Game::with_map(Map::new(leak(map())), on(2, 2));
    let head = Rectangle::new(game.player.px(), Size::new(16, 1));
    assert!(game.map.is_covered(&head, 0), "the head pokes out");
}

/// Someone in front of a chest, their feet under a bush, goes under the
/// bush, and the chest behind them with them, drawn first.
#[test]
fn whoever_is_behind_someone_under_goes_under_too() {
    // The bush over the bottom of the tile the chest is on, and below.
    let mut bush: Vec<u16> = vec![0; 25];
    bush[3 * 5 + 2] = 1;
    let map = MapData {
        above: leak([&*bush.leak()]),
        ..drawn(&[&["....."; 5]])
    };
    let game = game_on(map, 0, 0);
    let actor = |feet| Actor::new(Sprite::Character(NINJA), &game.map, feet, 0, Dir::Up);
    let chest = actor(on(2, 2));
    let rin = actor(on(2, 2) + Point::new(0, 6));
    assert!(game.stands_under(&rin), "not under the bush");
    assert!(!game.stands_under(&chest), "under it by itself");
    let actors: Actors = [(&rin, None), (&chest, None)].into_iter().collect();
    let (under, front) = game.layered(actors);
    assert!(front.is_empty(), "the chest stayed in front");
    assert!(core::ptr::eq(under[0].0, &chest), "the chest not first");
}

/// A golden dish raises a stat for good, shown before like gear.
#[test]
fn golden_dishes_raise_stats_for_good() {
    let (tamago, stew) = (item_index("gold-tamago"), item_index("gold-stew"));
    let mut hero = Stats::new(0);
    let (speed, max_hp, hp) = (hero.get(items::Stat::Speed), hero.max_hp, hero.hp);
    assert_eq!(hero.effect_of(tamago), Some(("SPD", speed, speed + 1)));
    let mut inventory = [0; assets::ITEM_COUNT];
    (inventory[tamago], inventory[stew]) = (1, 1);
    let said = hero.use_item(&mut inventory, tamago);
    assert_eq!(said.as_str(), "SPD +1 for good!");
    assert_eq!(
        (hero.get(items::Stat::Speed), inventory[tamago]),
        (speed + 1, 0)
    );
    hero.use_item(&mut inventory, stew);
    assert_eq!((hero.max_hp, hero.hp), (max_hp + 10, hp + 10));
}

/// Every card but those one of a kind can be had again and again:
/// dropped by a monster on a map, won in a game that isn't friendly,
/// fished, or opened from an item. Chests and gifts are once only.
#[test]
fn every_card_comes_again() {
    use crate::{
        items::{Effect, Gain},
        npc::Op,
    };
    let cards = |gains: &'static [(Gain, u8)]| {
        gains.iter().filter_map(|&(gain, _)| match gain {
            Gain::Card(card) => Some(card),
            _ => None,
        })
    };
    let mut again = [false; assets::CARD_COUNT];
    let opened = assets::ITEMS.iter().filter_map(|item| match item.effect {
        Effect::Random(gains) => Some(gains),
        _ => None,
    });
    let fished = assets::MAPS
        .iter()
        .flat_map(|map| map.fishing.iter().map(|w| w.catches));
    for card in opened.chain(fished).flat_map(cards) {
        again[card] = true;
    }
    for npc in assets::MAPS.iter().flat_map(|map| map.npcs) {
        let monster = npc.monster.map(|m| assets::MONSTERS[usize::from(m)].ops);
        for op in npc.ops.iter().chain(monster.unwrap_or_default()) {
            match *op {
                Op::Cards {
                    deck,
                    rules:
                        crate::duel::Rules {
                            friendly: false, ..
                        },
                    ..
                } => deck
                    .iter()
                    .for_each(|&card| again[usize::from(card)] = true),
                Op::DropCard { card, .. } => again[usize::from(card)] = true,
                _ => {}
            }
        }
    }
    let once: Vec<&str> = (assets::CARDS.iter().zip(again))
        .filter(|&(card, again)| !again && !card.unique)
        .map(|(card, _)| card.name)
        .collect();
    assert!(once.is_empty(), "not unique, but only so many of: {once:?}");
}

/// It rains one day in about four, a night's sleep deciding.
#[test]
fn it_rains_some_days() {
    let mut game = crate::npc_tests::open_ground();
    let mut rainy = 0;
    for _ in 0..100 {
        game.sleep = Some(Sleep {
            pillow: game.player.px(),
            from: game.player.pos,
            dir: Dir::Down,
            ticks: 0,
        });
        press(&mut game, Buttons::default(), u32::from(SLEEP_TICKS) + 1);
        rainy += u32::from(game.flags[usize::from(assets::RAINING)]);
    }
    assert!((10..=45).contains(&rainy), "{rainy} rainy days in 100");
}

/// The river and the pond each have something the other hasn't.
#[test]
fn each_water_has_its_own_catch() {
    let waters = assets::VILLAGE.fishing;
    assert_eq!(waters.len(), 2);
    for (i, water) in waters.iter().enumerate() {
        let other = waters[1 - i].catches;
        let own = |&&(gain, _): &&(Gain, u8)| !other.iter().any(|&(g, _)| g == gain);
        assert!(water.catches.iter().any(|c| own(&c)), "water {i}");
    }
}

/// X while a note like "Got Big Sword" is up, or a moment after, lit
/// in the action buttons' hint from the start, the item still held
/// up, opens the bag on that item, the note gone; later, on the
/// first.
#[test]
fn x_after_got_opens_the_bag_on_it() {
    let (apple, sword) = (item_index("apple"), item_index("big-sword"));
    let x = Buttons {
        x: true,
        ..Buttons::default()
    };
    // The bag's cursor after X, `after` ticks after the note's gone,
    // and whether X was lit.
    let open_after = |after: u16| {
        let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
        (game.inventory[apple], game.inventory[sword]) = (1, 1);
        // As when it comes in: its note, and held up.
        let _ = game.notes.push_back(Note::Got(Gain::Item(sword), 1));
        game.holding = Some((sword, 0));
        tap(&mut game, Buttons::default());
        if after > 0 {
            while !game.notes.is_empty() {
                tap(&mut game, Buttons::default());
            }
            press(&mut game, Buttons::default(), after.into());
        }
        let lit = game.hints.x.is_some();
        tap(&mut game, x);
        assert!(game.notes.is_empty(), "the note's gone");
        let menu = game.menu.as_ref().unwrap();
        let at = menu::owned(&game.inventory).position(|i| i == sword);
        (menu.cursor(), at, lit)
    };
    let (cursor, at, lit) = open_after(0);
    assert!(at > Some(0), "the sword first");
    assert_eq!((Some(cursor), lit), (at, true), "while it's up");
    let (cursor, at, lit) = open_after(RECENT_TICKS - 10);
    assert_eq!((Some(cursor), lit), (at, true), "a moment after");
    let (cursor, _, lit) = open_after(RECENT_TICKS + 10);
    assert_eq!((cursor, lit), (0, false), "long after");
}

/// A song of the player's own on the flute, a pause after it: its
/// grade logged, the flute still up.
#[test]
fn a_song_of_ones_own_is_graded() {
    let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
    game.flute_up(flute::Flute::new());
    let none = Buttons::default();
    // G A B A G.
    for b in [
        Buttons { down: true, ..none },
        Buttons { left: true, ..none },
        Buttons {
            right: true,
            ..none
        },
        Buttons { left: true, ..none },
        Buttons { down: true, ..none },
    ] {
        tap(&mut game, b);
    }
    game.take_logs();
    press(&mut game, none, 3 * TICKS_PER_SECOND);
    let logs = game.take_logs();
    let logs: Vec<&str> = logs.iter().map(|l| l.as_str()).collect();
    assert_eq!(
        logs,
        ["free song G A B A G: shape 3, intervals 3, ending 3 = S"]
    );
    assert!(game.flute.is_some(), "put away");
}

/// X on a note like "Got Slime card": the Cards open on its kind, B
/// back to the bag on the Cards.
#[test]
fn x_after_a_card_opens_the_cards_on_it() {
    let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
    (
        game.inventory[item_index("apple")],
        game.inventory[assets::CARD_CASE],
    ) = (1, 1);
    game.cards.add(cards::Card::plain(3));
    let _ = game.notes.push_back(Note::Got(Gain::Card(3), 1));
    tap(&mut game, Buttons::default());
    assert!(game.hints.x.is_some(), "X not lit");
    tap(
        &mut game,
        Buttons {
            x: true,
            ..Buttons::default()
        },
    );
    let menu = game.menu.as_ref().expect("no bag");
    assert_eq!(menu.case.as_ref().map(case::Case::card), Some(3));
    let at = menu::owned(&game.inventory).position(|i| i == assets::CARD_CASE);
    assert_eq!(Some(menu.cursor()), at);
    assert!(game.notes.is_empty(), "the note's still up");
}

/// Left held along a kind's copies, given away, moves on by itself
/// after a moment, as up and down do in lists.
#[test]
fn left_held_along_the_copies() {
    let mut game = Game::with_map(Map::new(battle_tests::arena(0)), Point::new(40, 46));
    for exp in [0, 16, 48, 96, 0] {
        game.cards.add(cards::Card {
            exp,
            ..cards::Card::plain(1)
        });
    }
    game.giving = true;
    tap(&mut game, Buttons::default());
    game.give.as_mut().unwrap().grid.cursor = 1;
    tap(&mut game, PRESS_A);
    let which = |game: &Game| game.give.as_ref().unwrap().which();
    assert_eq!(which(&game), Some(4), "the worst first");
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    press(&mut game, left, (REPEAT_DELAY + REPEAT_EVERY + 1).into());
    assert_eq!(which(&game), Some(1), "pressed, then twice by itself");
}

/// Standing below the stone frog of `map`, facing it.
fn at_the_frog(map: &'static assets::MapData) -> Game {
    let frog = map.npcs.iter().find(|n| n.name == "frog").unwrap();
    let below = Point::new(frog.feet.x, frog.feet.y + 10);
    let mut game = Game::with_map(Map::new(map), below);
    game.player.dir = Dir::Up;
    game
}

/// The stone frog by the stairs to the boss saves, after a word.
#[test]
fn the_frog_saves() {
    let mut game = at_the_frog(&assets::CAVE2);
    until_choosing(&mut game, 20);
    tap(&mut game, PRESS_A); // Save
    assert!(game.slots.is_some(), "no save screen");
    tap(&mut game, PRESS_A); // the first slot, empty
    assert!(game.slots.is_some(), "closed after saving");
    let (slot, bytes) = game.take_save().expect("nothing to store");
    assert_eq!(slot, 0);
    assert_eq!(Save::decode(&bytes).map(|s| s.map), Some(game.map.index()));
    let b = Buttons {
        b: true,
        ..Default::default()
    };
    tap(&mut game, b);
    assert!(game.slots.is_none(), "didn't close");

    // Loading it, A still held from choosing the slot doesn't talk to
    // the frog again.
    let mut game = Game::boot([&bytes, &[], &[]]);
    for _ in 0..10 {
        game.update(PRESS_A);
    }
    assert!(game.slots.is_none(), "the save screen came up again");
    assert!(game.dialogue.is_none(), "talking to the frog again");
}

/// On ice painted on the map the leader slides till a rock's in the way,
/// or off it.
#[test]
fn painted_ice_is_slid_on() {
    let map = || MapData {
        ice: leak([Rectangle::new(Point::new(16, 0), Size::new(64, 32))]),
        ..drawn(&[&["....#..", "......."]])
    };
    let right = Buttons {
        right: true,
        ..Default::default()
    };
    for (row, stops) in [(0, 3), (1, 5)] {
        let mut game = game_on(map(), 0, row);
        press(&mut game, right, 20);
        press(&mut game, Buttons::default(), 60);
        assert_eq!(map::tile_of(game.player.feet()), Point::new(stops, row));
        assert!(game.slide.is_none());
    }
}

/// A place's name comes up as the party arrives, once: not again out of a
/// house there, but again after an overworld.
#[test]
fn a_places_name_comes_up_on_arriving() {
    let place = |m: &&MapData| m.announced;
    let town = assets::MAPS.iter().position(place).expect("no place") as u8;
    let house = door(0, 0).map;
    let world = assets::MAPS.iter().position(|m| m.overworld).unwrap() as u8;
    let mut game = room();
    let mut shown = |map: u8| {
        game.enter(&Warp { map, ..door(0, 0) });
        let new = game.place == Some((map, 0));
        press(&mut game, Buttons::default(), 5);
        new
    };
    assert!(shown(town), "not on arriving");
    assert!(!shown(house) && !shown(town), "again, out of a house");
    assert!(!shown(world) && shown(town), "not after the overworld");
}

/// Where someone else walks in the party's place they walk alone, with no
/// menu to open and nothing to cast; on the next map all's as it was.
#[test]
fn someone_else_is_walked_alone() {
    let hana = assets::CHARACTERS
        .iter()
        .position(|c| c.name == "Hana")
        .expect("no Hana") as u16;
    let map = MapData {
        played_as: Some(Sprite::Character(
            assets::CHARACTERS[usize::from(hana)].sprite,
        )),
        faded: true,
        ..drawn(&[&["...", "...", "..."]])
    };
    let mut game = game_on(map, 1, 1);
    let _ = game.party.push(Stats::new(1));
    game.weather = game.weather_here();
    game.update(Buttons::default());
    let looks = |game: &Game, c: u16| match game.player.sprite {
        Sprite::Character(sheet) => core::ptr::eq(sheet, assets::CHARACTERS[usize::from(c)].sprite),
        _ => false,
    };
    assert!(game.weather.faded && game.followers.is_empty());
    assert!(looks(&game, hana));
    for open in [
        Buttons {
            x: true,
            ..Default::default()
        },
        Buttons {
            y: true,
            ..Default::default()
        },
    ] {
        tap(&mut game, open);
        assert!(game.menu.is_none());
    }
    game.enter(&door(0, 0));
    game.update(Buttons::default());
    assert!(!game.weather.faded);
    assert!(looks(&game, game.party[0].character));
}

/// On the overworld the leader walks alone, the world drawn a scale
/// smaller, the text not; back on a map, the others follow again.
#[test]
fn the_overworld_is_walked_alone() {
    let map = Box::leak(Box::new(assets::MapData {
        overworld: true,
        ..crate::npc_tests::open_map()
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(64, 70));
    let _ = game.party.push(Stats::new(1));
    game.update(Buttons::default());
    assert!(game.followers.is_empty(), "followed onto the overworld");
    assert_eq!(game.view(), Size::new(120, 120), "text got smaller");
    assert_eq!(game.world_view(), Size::new(240, 240));
    let village = assets::MAPS.iter().position(|m| m.id == "village");
    game.enter(&assets::Warp {
        area: Rectangle::zero(),
        map: village.unwrap() as u8,
        to: Point::new(72, 110),
        facing: None,
        secret: false,
    });
    game.update(Buttons::default());
    assert_eq!(game.followers.len(), 1, "left behind");
    assert_eq!(game.world_view(), game.view());
}

/// A door whooshes, and the music playing keeps on, not started again,
/// where it's the same; the leader arrives facing the way they went.
#[test]
fn doors_whoosh_and_keep_the_music() {
    let house = assets::MAPS.iter().position(|m| m.id == "house-ben");
    let door = assets::Warp {
        area: Rectangle::new(Point::new(32, 16), Size::new(16, 16)),
        map: house.unwrap() as u8,
        to: Point::new(72, 110),
        facing: None,
        secret: false,
    };
    let map = Box::leak(Box::new(assets::MapData {
        music: assets::HOUSE_BEN.music,
        warps: Box::leak(Box::new([door])),
        ..crate::npc_tests::open_map()
    }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
    assert!(
        matches!(game.take_audio()[..], [AudioEvent::Music(_)]),
        "no music"
    );
    let up = Buttons {
        up: true,
        ..Default::default()
    };
    press(&mut game, up, 30);
    press(&mut game, Buttons::default(), TRANSITION.into());
    assert_eq!(assets::MAPS[game.map.index()].id, "house-ben");
    assert_eq!(game.take_audio()[..], [AudioEvent::Sfx(Sfx::Door)]);
    assert_eq!(game.player.dir, Dir::Up);
}

/// Until a spell cast on the map has played out.
pub(crate) fn until_cast(game: &mut Game) {
    for _ in 0..120 {
        if game.spell_fx.is_none() {
            break;
        }
        game.update(Buttons::default());
    }
    assert!(game.spell_fx.is_none(), "still casting");
    game.update(Buttons::default());
}

pub(crate) fn item_index(id: &str) -> usize {
    assets::ITEM_IDS.iter().position(|&i| i == id).unwrap()
}

/// Everything said until the dialogue closes, A going on, at most `n`
/// taps.
pub(crate) fn said(game: &mut Game, n: usize) -> std::string::String {
    let mut said = std::string::String::new();
    for _ in 0..n {
        let Some(dialogue) = &game.dialogue else {
            break;
        };
        said += dialogue.text;
        tap(game, PRESS_A);
    }
    said
}

/// Walking onto the bridge high up or low down, the ambush leads the
/// party to its middle first, facing the way Hana comes from.
#[test]
fn the_ambush_leads_to_the_middle_of_the_bridge() {
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    for y in [94, 126, 140] {
        let mut game = Game::with_map(Map::new(&assets::BRIDGE), Point::new(600, y));
        let _ = game.party.push(Stats::new(1));
        for _ in 0..300 {
            if game.dialogue.is_some() {
                break;
            }
            game.update(left);
        }
        assert!(game.dialogue.is_some(), "no scene from y {y}");
        let spot = Actor::pos_for(Point::new(536, 126));
        assert_eq!(game.player.pos, spot, "from y {y}");
        assert_eq!(game.player.dir, Dir::Left);
        // Rin, alert: `alert` is the 21st bubble.
        let alert = (npc::Bubbler::Member(1), 20);
        assert!(
            game.emotes.iter().any(|&(w, e, _)| (w, e) == alert),
            "{:?}",
            game.emotes
        );
    }
}

/// The rubble blocks its whole tile: no slipping past along the top of
/// it to the stairs (a tester did).
#[test]
fn no_sneaking_past_the_rubble() {
    let go = |dir: fn(&mut Buttons)| {
        let mut b = Buttons::default();
        dir(&mut b);
        b
    };
    let (up, left, right) = (
        go(|b| b.up = true),
        go(|b| b.left = true),
        go(|b| b.right = true),
    );
    // Up under the rocks beside the stairs, sideways some, up again.
    for (start, side) in [(26, right), (28, left)] {
        for steps in 0..=24 {
            let mut game = Game::with_map(
                Map::new(&assets::CAVE),
                Point::new(start * 16 + 8, 7 * 16 + 14),
            );
            let cave = game.map.size_px();
            press(&mut game, up, 30);
            press(&mut game, side, steps);
            press(&mut game, up, 30);
            press(&mut game, Buttons::default(), TRANSITION.into());
            assert_eq!(
                game.map.size_px(),
                cave,
                "got past the rubble from x {start}, {steps} steps"
            );
        }
    }
}

/// Railings keep the player on a bridge, though what's under it is open.
#[test]
fn a_bridge_has_railings() {
    let ground: [&str; 5] = ["......"; 5];
    let bridge: [&str; 5] = [".#==#."; 5];
    let map = Map::new(leak(drawn(&[&ground, &bridge])));
    for dx in [-1, 1] {
        let mut player = Actor::new(Sprite::Character(NINJA), &map, on(2, 2), 1, Dir::Down);
        for _ in 0..64 {
            player.move_by(&map, Point::new(dx, 0) * SPEED, |area| {
                map.is_blocked(area, 1)
            });
        }
        assert!(
            (2..=3).contains(&(player.feet().x / 16)),
            "walked off the bridge"
        );
    }
}

/// Money compared and taken: all there is if there isn't enough, a
/// trap then.
#[test]
fn money_is_compared_and_taken() {
    static OPS: [npc::Op; 4] = [
        npc::Op::JumpIfCompare {
            left: npc::Num::Money,
            cmp: defs::Cmp::Lt,
            right: npc::Num::Int(5),
            value: true,
            target: 2,
        },
        npc::Op::Set(0),
        npc::Op::TakeGold(npc::Num::Int(5)),
        npc::Op::End,
    ];
    let mut game = crate::npc_tests::starting(&OPS);
    (game.gold, game.flags[0]) = (3, false);
    game.take_traps();
    game.npcs[0].restart();
    game.update(Buttons::default());
    assert!(!game.flags[0], "3 < 5 should jump past the set");
    assert_eq!(game.gold, 0);
    assert_eq!(game.take_traps()[..], ["take-money: not that much money"]);
}

/// Money worked out: half of it given; a division by 0 is a trap and
/// 0.
#[test]
fn money_worked_out() {
    use defs::{Calc, Num};
    static OPS: [npc::Op; 3] = [
        npc::Op::GiveGold(Num::Calc(Calc::Div, &Num::Money, &Num::Int(2))),
        npc::Op::TakeGold(Num::Calc(Calc::Div, &Num::Money, &Num::Int(0))),
        npc::Op::End,
    ];
    let mut game = crate::npc_tests::starting(&OPS);
    game.gold = 10;
    game.take_traps();
    game.npcs[0].restart();
    game.update(Buttons::default());
    assert_eq!(game.gold, 15);
    assert_eq!(game.take_traps()[..], ["division by 0"]);
}

/// `(trap "text")` tells the console, as does joining a full party;
/// `(log "text")` notes something, apart from them.
#[test]
fn traps_tell_the_console() {
    static OPS: [npc::Op; 4] = [
        npc::Op::Trap("here"),
        npc::Op::Log("fine"),
        npc::Op::Join(1),
        npc::Op::End,
    ];
    let mut game = crate::npc_tests::starting(&OPS);
    while !game.party.is_full() {
        let _ = game.party.push(Stats::new(0));
    }
    game.take_traps();
    game.take_logs();
    game.npcs[0].restart();
    game.update(Buttons::default());
    assert_eq!(game.take_traps()[..], ["here", "join: the party is full"]);
    assert_eq!(game.take_logs()[..], ["fine"]);
    assert!(game.take_traps().is_empty() && game.take_logs().is_empty());
}

/// Those following keep their distance, walking or running.
#[test]
fn the_party_follows_in_the_players_steps() {
    // A door above where they start, to another map.
    let map = MapData {
        warps: leak([door(1, 0)]),
        ..drawn(&[&["........"; 5]])
    };
    let mut game = game_on(map, 1, 1);
    let _ = game.party.push(Stats::new(1));
    game.update(Buttons::default());
    assert_eq!(
        game.followers[0].pos, game.player.pos,
        "should start on the player"
    );
    // Down onto the lane, walking with B held, then running along it,
    // half as far again a tick: she keeps her distance.
    press(
        &mut game,
        Buttons {
            down: true,
            b: true,
            ..Default::default()
        },
        16,
    );
    let x = game.player.px().x;
    press(
        &mut game,
        Buttons {
            right: true,
            ..Default::default()
        },
        32,
    );
    let (rin, hiro) = (game.followers[0].px(), game.player.px());
    assert_eq!(hiro.x, x + 48, "ran a pixel a step, one and a half a tick");
    assert_eq!((rin.x, rin.y), (hiro.x - FOLLOW_GAP as i32, hiro.y));
    assert!(game.followers[0].walk > 0);
    // Standing still: so does she.
    press(&mut game, Buttons::default(), 30);
    assert_eq!(game.followers[0].px(), rin);
    assert_eq!(game.followers[0].walk, 0);
    // Back the way they came, then through a door: everyone arrives
    // together.
    press(
        &mut game,
        Buttons {
            left: true,
            b: true,
            ..Default::default()
        },
        48,
    );
    press(
        &mut game,
        Buttons {
            up: true,
            b: true,
            ..Default::default()
        },
        30,
    );
    press(&mut game, Buttons::default(), TRANSITION.into());
    let out = assets::MAPS[usize::from(door(1, 0).map)];
    assert_eq!(game.map.size_px(), Map::new(out).size_px());
    assert_eq!(game.followers[0].pos, game.player.pos);
}

#[test]
fn camera_stays_inside_map() {
    let game = room();
    let cam = game.camera(Size::new(120, 120));
    assert!(cam.x >= 0 && cam.y >= 0);
    // A view larger than the map is centred.
    let cam = game.camera(Size::new(1000, 1000));
    assert!(cam.x < 0 && cam.y < 0);
}
