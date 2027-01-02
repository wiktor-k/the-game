//! Tests of what's done on the map between battles: things looked at, cast
//! at, pushed and jumped over, and what shows in the corners.

use super::*;
use crate::{
    assets::{Hint, Level, MapData, Use},
    battle::Fighter,
    battle_tests::*,
    field::{Peek, YDoes},
    fixtures::{drawn, game_on, leak, monster, on, tile},
    npc::NpcDef,
    tests::PRESS_A,
    walking::JUMP_HEIGHT,
};

/// Scan★ with nothing ahead reveals what's hidden around: a secret
/// thing there while the leader stays near, gone once they step away;
/// a secret warp only while revealed. Its Y hint is lit only with
/// something secret around.
#[test]
fn scan_star_reveals() {
    let base = arena(monster("Slime"));
    let hidden: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "hidden",
        sprite: Sprite::Tile(1),
        monster: None,
        feet: Point::new(72, 78),
        secret: true,
        ..base.npcs[0]
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData {
        npcs: hidden,
        ..*base
    }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 46));
    game.update(Buttons::default());
    assert!(!game.npcs[0].present(), "shown unrevealed");
    let y = Buttons {
        y: true,
        ..Buttons::default()
    };
    let scan = skill_index("scan");
    (game.party[0].learnt[scan], game.party[0].mp) = (1, 99);
    game.update(y);
    game.update(Buttons::default());
    assert!(game.menu.is_none(), "unmastered, nothing to reveal");
    game.party[0].learnt[scan] = 2;
    // Its Y hint only with something secret within reach.
    assert!(game.y_hint().is_some(), "the hint's out by a secret");
    game.npcs[0].hidden = true;
    assert!(game.y_hint().is_none(), "the hint's lit with no secret");
    game.npcs[0].hidden = false;
    game.update(y);
    game.update(Buttons::default());
    assert!(game.menu.is_some(), "no picker");
    game.update(A);
    game.update(Buttons::default());
    for _ in 0..200 {
        if game.reveal.is_some() {
            break;
        }
        game.update(Buttons::default());
    }
    assert!(game.reveal.is_some(), "nothing revealed");
    game.update(Buttons::default());
    assert!(game.npcs[0].present(), "not revealed");
    // Its look comes in: the wave, then the grey.
    assert!((1..SCAN_RAMP).contains(&game.scan.1), "not coming in");
    for _ in 0..2 * SCAN_RAMP {
        game.update(Buttons::default());
    }
    assert_eq!(game.scan.1, 2 * SCAN_RAMP, "not all in");
    // Scan★ again, from Y, lets it go, for nothing.
    let mp = game.party[0].mp;
    game.update(y);
    game.update(Buttons::default());
    assert!(game.menu.is_some(), "no picker");
    game.update(A);
    for _ in 0..200 {
        if game.reveal.is_none() {
            break;
        }
        game.update(Buttons::default());
    }
    game.update(Buttons::default());
    assert!(
        game.reveal.is_none() && !game.npcs[0].present(),
        "still revealed"
    );
    assert_eq!(game.party[0].mp, mp, "paid for");
    assert!(
        (SCAN_RAMP..2 * SCAN_RAMP).contains(&game.scan.1),
        "not going out"
    );
    game.reveal = Some(game.player.feet());
    // Out of it, hidden again.
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    game.reveal = Some(game.player.feet() - Point::new(REVEAL, 0));
    for _ in 0..4 {
        game.update(right);
    }
    assert!(game.reveal.is_none() && !game.npcs[0].present());
}

/// `(think …)`: said, in a thought bubble.
#[test]
fn thoughts_in_a_bubble() {
    let base = arena(monster("Slime"));
    let ops: &'static [crate::npc::Op] = Box::leak(Box::new([
        crate::npc::Op::Think("Hm."),
        crate::npc::Op::End,
    ]));
    let thinker: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "thinker",
        monster: None,
        ops,
        talk: Some(0),
        ..base.npcs[0]
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData {
        npcs: thinker,
        ..*base
    }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 24));
    game.npcs[0].talk();
    game.update(Buttons::default());
    let dialogue = game.dialogue.as_ref().expect("nothing said");
    assert!(dialogue.thinking() && dialogue.text == "Hm.");
}

/// Leaning on a block a moment pushes it a tile, not into a wall; on a
/// plate, the plate's flag is set, and cleared once it's off.
#[test]
fn blocks_pushed_on_to_plates() {
    let base = arena(monster("Slime"));
    let flag = assets::HERE[0];
    let block: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "block",
        sprite: Sprite::Tile(1),
        monster: None,
        feet: Point::new(40, 46),
        push: true,
        ..base.npcs[0]
    }]));
    let plate = Rectangle::new(Point::new(48, 32), Size::new(16, 16));
    let plates: &'static [(Rectangle, u16)] = Box::leak(Box::new([(plate, flag)]));
    let data: &'static MapData = Box::leak(Box::new(MapData {
        npcs: block,
        plates,
        ..*base
    }));
    let mut game = Game::with_map(Map::new(data), Point::new(20, 46));
    let at = |game: &Game| game.npcs[0].actor.feet();
    let start = at(&game);
    let press = |game: &mut Game, input: Buttons, ticks: u32| {
        for _ in 0..ticks {
            game.update(input);
        }
    };
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    // A tap isn't a push.
    press(&mut game, right, 8);
    assert_eq!(at(&game), start, "moved on a tap");
    press(&mut game, right, 40);
    assert_eq!(at(&game), start + Point::new(16, 0));
    assert!(game.flags[usize::from(flag)], "plate not pressed");
    // On, to the wall at the far side, and no further.
    press(&mut game, right, 400);
    let end = at(&game);
    assert!(!game.flags[usize::from(flag)], "plate still pressed");
    assert!(
        !game.map.is_blocked(&game.npcs[0].actor.hitbox(), 0),
        "into the wall"
    );
    press(&mut game, right, 100);
    assert_eq!(at(&game), end);
}

/// Leaning over a gap a moment jumps it, up in the air on the way,
/// to the spot past it; a tap doesn't, nor does a wall that's no gap.
#[test]
fn gaps_jumped() {
    #[rustfmt::skip]
    static CHASM: [u8; 64] = [
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
        0, 0, 0, 1, 1, 0, 0, 0,
    ];
    static LEVELS: [Level; 1] = [Level {
        layers: &[],
        collision: &CHASM,
        ground: 0,
        shade: &[],
    }];
    let gap = Rectangle::new(Point::new(48, 0), Size::new(32, 64));
    let gaps: &'static [Rectangle] = Box::leak(Box::new([gap]));
    let base = arena(monster("Slime"));
    let walled = Box::leak(Box::new(MapData {
        levels: &LEVELS,
        npcs: &[],
        ..*base
    }));
    let gapped = Box::leak(Box::new(MapData { gaps, ..*walled }));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let feet = Point::new(20, 46);
    // Up to the edge, and a tap: still there.
    let mut game = Game::with_map(Map::new(gapped), feet);
    let mut edge = feet;
    while {
        game.update(right);
        game.player.feet() != core::mem::replace(&mut edge, game.player.feet())
    } {}
    assert!(edge.x < 48, "{edge:?}");
    game.update(Buttons::default());
    for _ in 0..8 {
        game.update(right);
    }
    assert_eq!(game.player.feet(), edge, "jumped on a tap");
    // Held: over, up in the air halfway.
    let mut highest = 0;
    for _ in 0..60 {
        game.update(right);
        highest = highest.max(game.airborne(&game.player).unwrap_or(0));
    }
    let landed = game.player.feet();
    assert!(landed.x > 80, "not over: {landed:?}");
    assert!(!game.map.is_blocked(&game.player.hitbox(), 0));
    assert!(highest >= JUMP_HEIGHT - 1, "{highest}");
    assert_eq!(game.airborne(&game.player), None);
    // The others jump after, landing where the leader did.
    let mut game = Game::with_map(Map::new(gapped), edge);
    let _ = game.party.push(Stats::new(1));
    game.update(Buttons::default());
    while game.jump.is_none() {
        game.update(right);
    }
    for _ in 0..60 {
        game.update(Buttons::default());
    }
    let rin = &game.followers[0];
    assert_eq!(game.airborne(rin), None, "Rin still in the air");
    assert_eq!(rin.pos, game.player.pos, "not where the leader landed");
    // No gap marked: a wall.
    let mut game = Game::with_map(Map::new(walled), feet);
    for _ in 0..100 {
        game.update(right);
    }
    assert_eq!(game.player.feet(), edge);
}

/// In a battle, shadows go where the fighters are drawn: the hero
/// steps into place over theirs, not towards it.
#[test]
fn shadows_follow_the_fighters() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(16, 46));
    let _ = game.party.push(Stats::new(1));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    while game.battle.is_none() {
        game.update(right);
    }
    let mut stepped = false;
    for _ in 0..60 {
        let battle = game.battle.as_ref().unwrap();
        let actors =
            (game.followers.iter().enumerate()).map(|(m, actor)| (Fighter::Party(m + 1), actor));
        for (fighter, actor) in actors {
            let look = battle.look(fighter, &game.party);
            let (shadow, _) = game.shadow(actor, Some(fighter)).unwrap();
            let (standing, _) = game.shadow(actor, None).unwrap();
            assert_eq!(shadow, standing + look.offset);
            stepped |= look.offset != Point::zero();
        }
        game.update(Buttons::default());
    }
    assert!(stepped, "never stepped in");
}

/// The action buttons' hint: A lit facing someone to talk to, faded
/// in; facing away, faded out.
#[test]
fn hints_light_up() {
    let first = arena(monster("Slime"));
    let talker = NpcDef {
        monster: None,
        talk: Some(0),
        ops: &[npc::Op::End],
        ..first.npcs[0]
    };
    let npcs: &'static [NpcDef] = Box::leak(Box::new([talker]));
    let map = Box::leak(Box::new(MapData { npcs, ..*first }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
    game.player.dir = Dir::Right;
    for _ in 0..HINT_FADE {
        game.update(Buttons::default());
    }
    let hints = game.hints;
    assert_eq!(
        (hints.a, hints.y, hints.fade),
        (Some("TALK"), None, HINT_FADE)
    );
    game.player.dir = Dir::Left;
    for _ in 0..HINT_FADE {
        game.update(Buttons::default());
    }
    assert_eq!((game.hints.a, game.hints.fade), (None, 0));
    // `(on interact hidden …)`: talked to all the same, but nothing says so.
    let secret = NpcDef {
        a: "",
        ops: &[npc::Op::Wait(60), npc::Op::End],
        ..npcs[0]
    };
    // Nor is it pointed at, but where casting at it does something too.
    let casts = NpcDef {
        events: &[(npc::CAST_EVENT, 1)],
        ..secret
    };
    for (npc, pointed) in [(secret, None), (casts, Some(0))] {
        let npcs: &'static [NpcDef] = Box::leak(Box::new([npc]));
        let map = Box::leak(Box::new(MapData { npcs, ..*first }));
        let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
        game.player.dir = Dir::Right;
        game.update(Buttons::default());
        assert_eq!((game.a_does(), game.actionable()), (None, pointed));
        game.update(PRESS_A);
        assert!(game.npcs[0].busy());
    }
}

/// Y lights up only at what casting would do something at: an
/// `(on cast …)` asking for a spell only while a flag's set, as a garden
/// plot's once something's planted in it.
#[test]
fn y_only_where_casting_does_something() {
    let first = arena(monster("Slime"));
    static OPS: [npc::Op; 3] = [
        npc::Op::JumpIf {
            flag: 0,
            value: false,
            target: 2,
        },
        npc::Op::AskCast {
            spells: &[],
            scrolls: &[],
            otherwise: Some(2),
        },
        npc::Op::End,
    ];
    let plot = NpcDef {
        monster: None,
        events: &[(npc::CAST_EVENT, 0)],
        ops: &OPS,
        ..first.npcs[0]
    };
    let npcs: &'static [NpcDef] = Box::leak(Box::new([plot]));
    let map = Box::leak(Box::new(MapData { npcs, ..*first }));
    let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
    game.player.dir = Dir::Right;
    game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 1;
    assert!(game.y_does().is_none(), "nothing growing");
    game.flags[0] = true;
    assert!(matches!(game.y_does(), Some(YDoes::Npc(0))));
}

/// In a locked scene, what's said stays up however far the player is
/// taken from the one saying it.
#[test]
fn a_locked_scene_is_heard_from_afar() {
    let base = arena(monster("Slime"));
    let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: "crier",
        sprite: Sprite::Hidden(Size::new(8, 8)),
        feet: Point::new(24, 24),
        ops: &[
            npc::Op::Lock(false),
            npc::Op::Say("Stay a while."),
            npc::Op::End,
        ],
        talk: Some(0),
        a: "TALK",
        ..NpcDef::PROBE
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*base }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 24));
    game.npcs[0].talk();
    game.update(Buttons::default());
    let far = Point::new(120, 120);
    game.player = Actor::new(Sprite::Character(NINJA), &game.map, far, 0, Dir::Down);
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert_eq!(
        game.dialogue.as_ref().map(|d| d.text),
        Some("Stay a while.")
    );
}

/// A map's `init` script sets the weather before the map is shown,
/// and again after a night's sleep; any script can change it.
#[test]
fn a_map_script_sets_the_weather() {
    let base = arena(monster("Slime"));
    let npcs: &'static [NpcDef] = Box::leak(Box::new([NpcDef {
        name: ":init",
        sprite: Sprite::Hidden(Size::zero()),
        feet: Point::new(-64, -64),
        ops: &[
            npc::Op::Clouds(3),
            npc::Op::Rain(true),
            npc::Op::Leaves(5),
            npc::Op::End,
        ],
        start: Some(0),
        a: "TALK",
        ..NpcDef::PROBE
    }]));
    let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*base }));
    // Set up as the map is entered.
    let mut game = Game::with_map(Map::new(data), Point::new(24, 24));
    assert_eq!(
        (game.weather.wanted(), game.leaves.wanted()),
        ((3, true), 5)
    );
    game.weather.set_rain(false);
    assert_eq!(game.weather.wanted(), (3, false));
}

/// What a name holds lies there, by its icon, whichever item that is; and
/// nothing while it holds none, or a flag says so.
#[test]
fn what_a_name_holds_is_shown() {
    let held = NpcDef {
        sprite: Sprite::Icon(assets::ITEMS[0].icon),
        feet: fixtures::on(2, 1),
        shows: Some(0),
        ..NpcDef::PROBE
    };
    let unless = NpcDef {
        unless: Some(0),
        feet: fixtures::on(4, 1),
        ..held
    };
    let map = MapData {
        npcs: fixtures::leak([held, unless]),
        ..fixtures::drawn(&[&["=====", "=====", "=====", "====="]])
    };
    let mut game = fixtures::game_on(map, 2, 3);
    let there = |game: &mut Game, item: u32| {
        game.held[0] = item;
        game.update(Buttons::default());
        [0, 1].map(|n| match game.npcs[n].actor.sprite {
            Sprite::Icon(icon) if !game.npcs[n].hidden => Some(std::ptr::from_ref(icon)),
            _ => None,
        })
    };
    assert_eq!(there(&mut game, 0), [None, None]);
    for item in [1, 2] {
        let icon = Some(std::ptr::from_ref(assets::ITEMS[item].icon));
        assert_eq!(there(&mut game, item as u32 + 1), [icon, icon]);
    }
    assert_eq!(there(&mut game, 0), [None, None]);
    game.flags[0] = true;
    assert!(there(&mut game, 1)[1].is_none());
}

/// Someone there `when` one flag is set, `unless` another is: both count.
#[test]
fn when_and_unless_go_together() {
    let npcs = fixtures::leak([NpcDef {
        feet: fixtures::on(2, 1),
        when: Some(0),
        unless: Some(1),
        ..NpcDef::PROBE
    }]);
    let map = MapData {
        npcs,
        ..fixtures::drawn(&[&["=====", "=====", "=====", "====="]])
    };
    let mut game = fixtures::game_on(map, 2, 3);
    for (when, unless) in [(false, false), (true, false), (true, true), (false, true)] {
        (game.flags[0], game.flags[1]) = (when, unless);
        game.update(Buttons::default());
        assert_eq!(!game.npcs[0].hidden, when && !unless);
    }
}

/// An object that's a tile plays the tile's animation, like the map's own.
#[test]
fn a_tile_objects_animation_plays() {
    let animation = &assets::ANIMATIONS[0];
    let npcs = fixtures::leak([NpcDef {
        sprite: Sprite::Tile(animation.tile),
        feet: fixtures::on(2, 1),
        ..NpcDef::PROBE
    }]);
    let map = MapData {
        npcs,
        ..fixtures::drawn(&[&["=====", "=====", "=====", "====="]])
    };
    let mut game = fixtures::game_on(map, 2, 3);
    let mut shown = Vec::new();
    for tick in 0..120 {
        game.tick = tick;
        shown.push(shots::drawn(&mut game));
    }
    shown.dedup();
    assert!(shown.len() > 1, "it stands still");
}

/// A dot on the ground glints now and then, and A finds what's there.
#[test]
fn dots_glint_and_are_found() {
    let npcs = fixtures::leak([NpcDef {
        sprite: Sprite::Dot,
        feet: fixtures::on(2, 1),
        ops: &[npc::Op::Set(0), npc::Op::End],
        talk: Some(0),
        ..NpcDef::PROBE
    }]);
    let map = MapData {
        npcs,
        ..fixtures::drawn(&[&["=====", "=====", "=====", "====="]])
    };
    let mut game = fixtures::game_on(map, 2, 2);
    let mut shown = Vec::new();
    for tick in 0..64 {
        game.tick = tick;
        shown.push(shots::drawn(&mut game));
    }
    shown.dedup();
    assert!(shown.len() > 3, "it doesn't glint");
    // Up to it, as close as it lets them.
    let up = Buttons {
        up: true,
        ..Buttons::default()
    };
    for _ in 0..60 {
        game.update(up);
    }
    game.update(Buttons {
        a: true,
        ..Buttons::default()
    });
    game.update(Buttons::default());
    assert!(game.flags[0]);
}

/// `map` with a hint on tile (2, 1) of what to use there, the leader on it.
fn hinted(what: Use, map: MapData) -> Game {
    let area = tile(2, 1);
    let name = "THIS";
    let hints = leak([Hint { area, what, name }]);
    game_on(MapData { hints, ..map }, 2, 1)
}

/// Where a hint says to use an item, Y's hint is its name: grey without it,
/// lit with it in the bag, when Y has it: the Pan Flute up at once, the bag
/// open on anything else. Off the place, nothing.
#[test]
fn a_place_says_what_to_use() {
    let y = Buttons {
        y: true,
        ..Buttons::default()
    };
    let map = || drawn(&[&["....", "....", "...."]]);
    let flute = assets::PAN_FLUTE;
    let mut game = hinted(Use::Item(flute), map());
    assert_eq!(game.y_hint(), Some(("THIS", false)));
    game.update(y);
    assert!(game.flute.is_none() && game.menu.is_none());
    game.update(Buttons::default());
    game.inventory[flute] = 1;
    assert_eq!(game.y_hint(), Some(("THIS", true)));
    game.update(y);
    assert!(game.flute.is_some() && game.menu.is_none());

    let scroll = usize::from(assets::ICE_SCROLLS[0]);
    let mut game = hinted(Use::Item(scroll), map());
    (game.inventory[flute], game.inventory[scroll]) = (1, 1);
    game.update(y);
    let menu = game.menu.as_ref().expect("no bag");
    assert_eq!(menu.looking(&game.inventory), Some(Gain::Item(scroll)));

    game.menu = None;
    game.player.pos.x -= game.player.pos.x / 2;
    assert_eq!(game.y_hint(), None);
}

/// A spell's name is lit where Y would cast it at something, with someone to
/// cast it and the MP, or a scroll; Y's choice of spells opens on it.
#[test]
fn a_place_says_what_to_cast() {
    let [fire, ice] = ["fire", "ice"].map(skill_index);
    let ops = leak([
        npc::Op::AskCast {
            spells: leak([fire as u16, ice as u16]),
            scrolls: &[],
            otherwise: None,
        },
        npc::Op::End,
    ]);
    let npcs = leak([NpcDef {
        sprite: Sprite::Hidden(Size::new(16, 16)),
        feet: on(3, 1),
        events: &[(npc::CAST_EVENT, 0)],
        ops,
        ..NpcDef::PROBE
    }]);
    let map = MapData {
        npcs,
        ..drawn(&[&["....", "....", "...."]])
    };
    let mut game = hinted(Use::Spell(ice), map);
    game.player.dir = Dir::Right;
    let lit = |game: &Game| game.y_hint() == Some(("THIS", true));
    assert!(!lit(&game), "nobody knows it");
    for spell in [fire, ice] {
        game.party[0].learnt[spell] = 1;
    }
    game.party[0].mp = 0;
    assert!(!lit(&game), "no MP");
    game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 1;
    assert!(lit(&game), "a scroll will do");
    game.inventory[usize::from(assets::ICE_SCROLLS[0])] = 0;
    game.party[0].mp = 99;
    assert!(lit(&game));
    game.player.dir = Dir::Left;
    assert!(!lit(&game), "nothing ahead");
    game.player.dir = Dir::Right;
    let y = Buttons {
        y: true,
        ..Buttons::default()
    };
    game.update(y);
    for _ in 0..10 {
        game.update(Buttons::default());
    }
    assert!(game.menu.is_some(), "no choice of spells");
    game.update(PRESS_A);
    let cast = game.spell_fx.map(|(skill, ..)| skill);
    assert_eq!(cast, Some(ice));
}

/// Scan★, its look all in, shows what's in a chest till it's opened, even
/// what isn't known; and over whoever listens for a song, how it begins,
/// never all of it.
#[test]
fn scan_star_peeks() {
    let unknown = (0..assets::ITEM_COUNT).find(|&i| items::known(i) != i);
    let unknown = unknown.unwrap();
    let data = arena(monster("Slime"));
    let give: &'static [npc::Op] = Box::leak(Box::new([
        npc::Op::Give(unknown as u16, npc::Num::Int(1)),
        npc::Op::End,
    ]));
    let base = NpcDef {
        monster: None,
        ops: give,
        ..data.npcs[0]
    };
    let song = &assets::SONGS[0];
    let events: &'static [(&str, u16)] = Box::leak(Box::new([(song.event, 0)]));
    let tune: &'static [(&str, u16)] = &[("song:012", 0), ("song:else", 0)];
    let npcs: &'static [NpcDef] = Box::leak(Box::new([
        NpcDef {
            chest: Some(1),
            ..base
        },
        NpcDef { events, ..base },
        NpcDef {
            events: tune,
            ..base
        },
        NpcDef {
            events: &[("song:else", 0)],
            ..base
        },
    ]));
    let data: &'static MapData = Box::leak(Box::new(MapData { npcs, ..*data }));
    let mut game = Game::with_map(Map::new(data), Point::new(40, 46));
    // What's shown over each in ten seconds.
    let seen = |game: &mut Game, n: usize| {
        let mut seen = std::vec::Vec::new();
        for tick in 0..600 {
            game.tick = tick;
            if let Some(peek) = game.peek(&game.npcs[n])
                && !seen.contains(&peek)
            {
                seen.push(peek);
            }
        }
        seen
    };
    assert!(seen(&mut game, 0).is_empty(), "shown without Scan★");
    game.reveal = Some(game.npcs[0].actor.feet());
    assert!(seen(&mut game, 0).is_empty(), "shown before its look");
    game.scan.1 = 2 * SCAN_RAMP;
    let icon = assets::ITEMS[items::known(unknown)].icon;
    assert!(seen(&mut game, 0) == [Peek::Holds(icon)]);
    game.flags[1] = true;
    assert!(seen(&mut game, 0).is_empty(), "shown of an open one");
    let goes = |notes: &[u8]| Peek::Listens(notes.iter().copied().collect());
    let middle = (song.notes.len() - 3) / 2;
    assert!(seen(&mut game, 1) == [goes(&song.notes[middle..][..3])]);
    assert!(seen(&mut game, 2) == [goes(&[0, 1])], "half of a short one");
    assert!(seen(&mut game, 3).is_empty(), "a note for any song");
}

/// A number over someone, a bid say, is in place of what was over them.
#[test]
fn a_number_hides_an_emote() {
    use crate::npc::Bubbler;
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(40, 46));
    let (one, other) = (Bubbler::Npc(0), Bubbler::Npc(1));
    let _ = game.emotes.extend_from_slice(&[(one, 2, 0), (other, 3, 0)]);
    assert_eq!(game.emoting().count(), 2);
    game.bubble = Some((one, 120, 0));
    assert!(game.emoting().eq([(other, 3)]));
}
