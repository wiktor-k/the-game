//! Monsters on the map, and how a battle starts: seen, sneaked up on,
//! walked into, or sprung.

use super::*;

/// Now and then a slime is a gold one, worth a lot, which runs away
/// leaving nothing.
#[test]
fn a_gold_slime_now_and_then() {
    // Golden from the start, on the map, and in battle.
    let gold = monster("Gold Slime");
    let golden = (0..400u32)
            .filter(|seed| {
                let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(46, 46));
                game.rng = seed.wrapping_mul(2_654_435_761) | 1;
                game.rare_monsters();
                let golden = game.npcs[0].monster == Some(gold);
                let looks = matches!(game.npcs[0].actor.sprite,
                    Sprite::Character(sheet) if core::ptr::eq(sheet, &assets::SPRITE_MONSTER_GOLDSLIME));
                assert_eq!(golden, looks, "golden, but not to look at");
                game.update(Buttons::default());
                let named = game.battle.as_ref().unwrap().enemy_name(0) == "Gold Slime";
                assert_eq!(golden, named, "golden on the map only");
                golden
            })
            .count();
    assert!((5..50).contains(&golden), "{golden} gold slimes in 400");
    // One that runs: nothing for it.
    let gold = kind_of(gold);
    let mut game = fight(monster("Slime"));
    let hero = &mut game.party[0];
    (hero.max_hp, hero.hp, hero.defense) = (999, 999, 999);
    let purse = game.gold;
    game.battle.as_mut().unwrap().set_def(0, gold);
    let ran = |game: &Game| {
        game.battle
            .as_ref()
            .is_some_and(|b| b.message().contains("ran away"))
    };
    fight_until(&mut game, &DEFEND, ran);
    // Nothing to tell: the battle's over without a word.
    for _ in 0..200 {
        if game.battle.is_none() {
            break;
        }
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "still fighting");
    assert_eq!(game.gold, purse);
}

/// Monsters placed at random stand somewhere else each time, on free
/// ground, away from the player.
#[test]
fn some_monsters_roam() {
    let roamer = |_| NpcDef {
        random: true,
        ..arena(monster("Flam")).npcs[0]
    };
    let row = "..#.....................";
    let map = MapData {
        npcs: Box::leak(Box::new([(); 3].map(roamer))),
        ..crate::fixtures::drawn(&[&[row; 20]])
    };
    let mut game = crate::fixtures::game_on(map, 1, 1);
    let spots = |game: &mut Game| -> std::vec::Vec<Point> {
        game.scatter_monsters();
        game.npcs.iter().map(|npc| npc.actor.feet()).collect()
    };
    let first = spots(&mut game);
    for (npc, &at) in game.npcs.iter().zip(&first) {
        assert!(!game.map.is_blocked(&npc.actor.hitbox(), 0), "{at:?}");
        let away = (at - game.player.feet()).abs();
        assert!(away.x.max(away.y) >= SCATTER_AWAY, "{at:?} by the player");
    }
    assert_ne!(spots(&mut game), first, "the same spots again");
}

/// Sneaking up and pressing A, the leader strikes first, before any
/// turn, "SNEAK" over the damage, nothing else shown; from too far, or
/// at a boss, A does nothing.
#[test]
fn a_first_strike() {
    // It's at (56, 46), facing left: behind it, facing it, `gap`
    // pixels between them.
    let behind = |monster: u16, gap: i32| {
        let feet = Point::new(56 + 10 + gap, 46);
        let mut game = Game::with_map(Map::new(arena(monster)), feet);
        game.player.dir = Dir::Left;
        game.update(Buttons::default());
        assert!(game.battle.is_none(), "touched it");
        game.update(A);
        game.update(Buttons::default());
        game
    };
    let mut game = behind(0, 12);
    let battle = game.battle.as_mut().expect("no battle");
    battle.set_steady(true);
    let full = battle.enemy_hp(0);
    for _ in 0..300 {
        let battle = game.battle.as_ref().unwrap();
        if battle.commanding() || battle.enemy_hp(0) < full {
            break;
        }
        assert!(!battle.shows_turns(), "the turns before it struck");
        assert_eq!(battle.message(), "", "a message box");
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert!(battle.enemy_hp(0) < full, "no first strike");
    assert_eq!(battle.popup_words(), ["SNEAK"]);
    // The turns show once it's over, and the battle's music starts.
    let mut music = false;
    for _ in 0..300 {
        if game.battle.as_ref().unwrap().commanding() {
            break;
        }
        game.update(Buttons::default());
        music |= (game.take_audio()).contains(&AudioEvent::Music(assets::BATTLE_MUSIC));
    }
    assert!(game.battle.as_ref().unwrap().shows_turns() && music);
    // Felled by it, or by an overkill (which says so instead): the
    // turns never show, only what it left.
    for overkill in [false, true] {
        let mut game = behind(0, 12);
        if overkill {
            game.party[0].attack = 999;
        }
        let battle = game.battle.as_mut().unwrap();
        battle.set_steady(true);
        battle.set_enemy_hp(0, 1);
        let mut words = Vec::new();
        let battle_music = AudioEvent::Music(assets::BATTLE_MUSIC);
        while let Some(battle) = &game.battle {
            assert!(!battle.shows_turns() && !battle.commanding());
            words.extend(battle.popup_words());
            game.update(A);
            game.update(Buttons::default());
            assert!(
                !game.take_audio().contains(&battle_music),
                "the music changed"
            );
        }
        words.dedup();
        assert_eq!(words, [if overkill { "OVERKILL" } else { "SNEAK" }]);
    }
    assert!(behind(0, 20).battle.is_none(), "too far");
    let boss = monster("Cyclops");
    assert!(behind(boss, 12).battle.is_none(), "a boss");
}

/// Sneaked up on, the monster has everyone turned to it and staying where
/// they spread out to, though the button to walk is still held.
#[test]
fn the_party_turns_to_what_it_struck() {
    let mut game = Game::with_map(Map::new(arena(0)), Point::new(56 + 10 + 30, 46));
    let _ = game.party.push(Stats::new(1));
    game.player.dir = Dir::Left;
    let left = Buttons {
        left: true,
        ..Buttons::default()
    };
    // The one behind comes from the right.
    while game.monster_ahead().is_none() {
        game.update(left);
    }
    game.update(Buttons { a: true, ..left });
    assert!(game.battle.is_some(), "no battle");
    let stand = |game: &Game| (game.player.px(), game.followers[0].px());
    let spread = stand(&game);
    for _ in 0..60 {
        assert_eq!(
            (game.player.dir, game.followers[0].dir),
            (Dir::Left, Dir::Left)
        );
        assert_eq!(stand(&game), spread);
        game.update(left);
    }
}

/// Sneaking up and pressing Y, a skill of anyone's strikes first,
/// chosen as casting is, time stopped meanwhile: Fire, paid for, before
/// any turn. Card is grey without the Cards, saying so; B gives up.
#[test]
fn a_skill_strikes_first() {
    let y = Buttons {
        y: true,
        ..PRESS_NONE
    };
    // It's at (56, 46), facing left: behind it, facing it.
    let sneak_up = |game: &mut Game| {
        game.player.dir = Dir::Left;
        game.update(Buttons::default());
        game.update(y);
        game.update(Buttons::default());
    };
    let new = || {
        let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(78, 46));
        let hero = &mut game.party[0];
        (
            hero.learnt[skill_index("fire")],
            hero.learnt[skill_index("heal")],
        ) = (1, 1);
        hero.learnt[skill_index("card")] = 1;
        (hero.mp, hero.max_mp) = (30, 30);
        game
    };
    // Only what goes at a monster: Fire and Card, not Care.
    let mut game = new();
    let casts = crate::menu::casts(&game.party, true);
    let names: Vec<&str> = casts.iter().map(|&(_, s)| assets::SKILLS[s].name).collect();
    let named = ["fire", "card"].map(|id| assets::SKILLS[skill_index(id)].name);
    assert_eq!(names, named);
    // Card, without the Cards: grey, and why.
    game.inventory[assets::CARD_CASE] = 0;
    sneak_up(&mut game);
    assert!(game.menu.is_some() && game.sneaking.is_some(), "no skills");
    let down = Buttons {
        down: true,
        ..PRESS_NONE
    };
    for input in [down, A] {
        game.update(input);
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none());
    assert_eq!(game.menu.as_ref().unwrap().message(), "Needs the Cards");
    // B: nothing after all, and time went on.
    game.update(Buttons {
        b: true,
        ..PRESS_NONE
    });
    game.update(Buttons::default());
    assert!(game.menu.is_none() && game.sneaking.is_none() && game.battle.is_none());
    // Fire: its MP, and it lands before any turn.
    let mut game = new();
    sneak_up(&mut game);
    game.update(A);
    game.update(Buttons::default());
    let battle = game.battle.as_mut().expect("no battle");
    battle.set_steady(true);
    battle.set_enemy_hp(0, 999);
    let full = battle.enemy_hp(0);
    assert_eq!(game.party[0].mp, 30, "paid before it's cast");
    for _ in 0..300 {
        let battle = game.battle.as_ref().unwrap();
        if battle.commanding() || battle.enemy_hp(0) < full {
            break;
        }
        assert!(!battle.shows_turns());
        game.update(Buttons::default());
    }
    let battle = game.battle.as_ref().unwrap();
    assert!(battle.enemy_hp(0) < full, "no first strike");
    assert_eq!(battle.popup_words(), ["SNEAK"]);
    let fire = skill_index("fire");
    assert_eq!(game.party[0].mp, 30 - game.party[0].cost(fire, None));
    // From the menu's Skills tab as well, where it's the third tab.
    let mut game = new();
    game.player.dir = Dir::Left;
    game.update(PRESS_NONE);
    let (x, right) = (
        Buttons {
            x: true,
            ..PRESS_NONE
        },
        Buttons {
            right: true,
            ..PRESS_NONE
        },
    );
    for input in [x, right, right, A] {
        game.update(input);
        game.update(PRESS_NONE);
    }
    let on = |game: &Game| {
        let menu = game.menu.as_ref().expect("no menu");
        menu.skill_at(&game.party[0]).map(|(skill, _)| skill)
    };
    while on(&game) != Some(fire) {
        game.update(down);
        game.update(PRESS_NONE);
    }
    game.update(A);
    game.update(PRESS_NONE);
    assert!(game.menu.is_none() && game.battle.is_some(), "no strike");
}

/// A monster sees ahead of it: within its reach, in the quarter of a
/// circle it faces, the battle starts; beside or behind it, only
/// touching it does.
#[test]
fn monsters_see_ahead() {
    let starts = |feet: Point| {
        let map = arena_with(monster("Slime"), &[], (2, false));
        let mut game = Game::with_map(Map::new(map), feet);
        game.update(Buttons::default());
        game.battle.is_some()
    };
    // It's at (56, 46), facing left.
    assert!(starts(Point::new(26, 46)), "ahead");
    assert!(starts(Point::new(30, 30)), "ahead, a little aside");
    assert!(!starts(Point::new(10, 46)), "out of reach");
    assert!(!starts(Point::new(86, 46)), "behind");
    assert!(!starts(Point::new(56, 16)), "beside");
    assert!(starts(Point::new(66, 46)), "touching it from behind");
}

/// A monster busy with something sees less: eating, half as far;
/// dozing, nothing, not even touched by someone sneaking (B held),
/// while anyone else within a tile wakes it, and it fights. `(doze …)`
/// is over after its ticks.
#[test]
fn busy_monsters_see_less() {
    let game_with = |feet: Point, idle: npc::Idle| {
        let mut game = Game::with_map(
            Map::new(arena_with(monster("Slime"), &[], (2, false))),
            feet,
        );
        game.npcs[0].idle = Some(idle);
        game
    };
    // It's at (56, 46), facing left: 30 pixels ahead is in its sight.
    let mut game = game_with(Point::new(26, 46), npc::Idle::Eat);
    game.update(Buttons::default());
    assert!(game.battle.is_none(), "seen eating");
    game.npcs[0].idle = None;
    game.update(Buttons::default());
    assert!(game.battle.is_some(), "not seen");
    let sneak = Buttons {
        b: true,
        ..Buttons::default()
    };
    let mut game = game_with(Point::new(66, 46), npc::Idle::Doze);
    for _ in 0..10 {
        game.update(sneak);
    }
    assert!(game.battle.is_none(), "touched dozing");
    assert_eq!(
        game.npcs[0].idle,
        Some(npc::Idle::Doze),
        "woken by sneaking"
    );
    game.update(Buttons::default());
    assert!(game.battle.is_some(), "slept on");
    // A script's doze, for so long.
    let map = arena_with(monster("Slime"), &[], (2, false));
    let ops = [npc::Op::Idle(npc::Idle::Doze, 5), npc::Op::Wait(u16::MAX)];
    let def = NpcDef {
        ops: std::vec::Vec::from(ops).leak(),
        start: Some(0),
        ..map.npcs[0]
    };
    let npcs = std::vec![def].leak();
    let map = Box::leak(Box::new(MapData { npcs, ..*map }));
    let mut game = Game::with_map(Map::new(map), Point::new(10, 10));
    game.update(Buttons::default());
    assert_eq!(game.npcs[0].idle, Some(npc::Idle::Doze));
    for _ in 0..6 {
        game.update(Buttons::default());
    }
    assert_eq!(game.npcs[0].idle, None, "still dozing");
}

/// A song that sets monsters dancing: those within earshot dance,
/// seeing nothing, not even touched; in battle, it slows them.
#[test]
fn a_song_sets_monsters_dancing() {
    let dance = assets::SONGS
        .iter()
        .position(|s| s.map == Some(OnMap::Dance));
    let dance = dance.expect("no song sets monsters dancing");
    let mut game = Game::with_map(
        Map::new(arena_with(monster("Slime"), &[], (2, false))),
        Point::new(66, 46),
    );
    game.sing(dance);
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "touched dancing");
    assert!(game.npcs[0].danced && game.npcs[0].idle == Some(npc::Idle::Dance));
    let mut game = fight(monster("Slime"));
    let battle = game.battle.as_mut().unwrap();
    battle.played(&flute::Step::Away(Some(dance)), &game.party);
    assert_eq!(battle.status_of(0), Some(battle::Status::Slow));
}

/// A monster in ambush is nowhere to be seen until the player comes
/// within its reach; then it jumps out.
#[test]
fn an_ambush_springs_when_passing_by() {
    let map = arena_with(monster("Slime"), &[], (1, true));
    let mut game = Game::with_map(Map::new(map), Point::new(14, 46));
    for _ in 0..30 {
        game.update(Buttons::default());
    }
    assert!(game.battle.is_none(), "sprang from afar");
    assert!(!game.npcs[0].present(), "seen before it sprang");
    for _ in 0..60 {
        if game.battle.is_some() {
            break;
        }
        game.update(Buttons {
            right: true,
            ..Buttons::default()
        });
    }
    assert!(game.battle.is_some(), "never sprang");
    assert!(game.player.feet().x < 40, "sprang only when touched");
    assert!(game.npcs[0].present());
}

/// A monster under a tree top walks out into plain view when the battle
/// starts, and nobody stands under a window.
#[test]
fn monsters_walk_into_view() {
    // Tree tops over the monster's tile, (3, 2), and the one below.
    static TOPS: [u16; 64] = {
        let mut tops = [0; 64];
        (tops[2 * 8 + 3], tops[3 * 8 + 3]) = (1, 1);
        tops
    };
    static ABOVE: [&[u16]; 1] = [&TOPS];
    let map = arena_under(monster("Slime"), &ABOVE);
    let mut game = Game::with_map(Map::new(map), Point::new(30, 46));
    let _ = game.party.push(Stats::new(1));
    game.reset_trail();
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    let start = game.npcs[0].actor.px();
    for _ in 0..60 {
        if game.battle.is_some() {
            break;
        }
        game.update(right);
    }
    assert!(game.battle.is_some(), "no battle");
    game.update(Buttons::default());
    let walking = game
        .battle
        .as_ref()
        .unwrap()
        .look(Fighter::Enemy(0), &game.party);
    assert_ne!(walking.offset, Point::zero(), "jumped there");
    gather(&mut game);
    assert!(game.battle.as_ref().unwrap().commanding());
    let at = game.npcs[0].actor.px();
    assert_ne!(at, start);
    let sprite = |at: Point| Rectangle::new(at, SPRITE);
    assert!(
        !game.map.is_covered(&sprite(at), 0),
        "still under the trees"
    );
    let view = game.view();
    let camera = game.camera(view);
    let windows = battle::windows(view, game.battle.as_ref().unwrap().panel_top);
    let fighters = [game.player.px(), game.followers[0].px(), at];
    for at in fighters {
        let on_screen = sprite(at).translate(-camera);
        assert!(
            windows.iter().all(|w| !overlaps(w, &on_screen)),
            "{at:?} is under a window"
        );
    }
}

#[test]
fn the_party_spreads_out_to_fight() {
    let mut game = Game::with_map(Map::new(arena(monster("Slime"))), Point::new(14, 46));
    let _ = game.party.push(Stats::new(1));
    let right = Buttons {
        right: true,
        ..Buttons::default()
    };
    for _ in 0..60 {
        game.update(right);
        if game.battle.is_some() {
            break;
        }
    }
    let battle = game.battle.as_ref().expect("no battle");
    let (rin, hiro) = (&game.followers[0], game.player.px());
    assert_eq!(battle.spot(1), rin.px());
    assert_eq!(rin.px() - hiro, Point::new(-BACK, SPREAD), "not beside him");
    assert_eq!(rin.dir, Dir::Right);
    // She walks there from a step behind him.
    let look = battle.look(Fighter::Party(1), &game.party);
    assert_eq!(
        rin.px() + look.offset,
        hiro - Point::new(FOLLOW_GAP as i32, 0)
    );

    // Back in line after the battle, walking.
    gather(&mut game);
    for _ in 0..2000 {
        if game.battle.is_none() {
            break;
        }
        game.update(A);
        game.update(Buttons::default());
    }
    let out = game.followers[0].px();
    game.update(Buttons::default());
    assert!(game.followers[0].px() != out && game.followers[0].walk > 0);
    for _ in 0..40 {
        game.update(Buttons::default());
    }
    let rin = game.followers[0].px();
    assert!((rin - game.player.px()).x.abs() <= FOLLOW_GAP as i32 && rin.y == game.player.px().y);
}

/// Whoever isn't in it looks on, in grey: nobody steps out to where they
/// stand, and they're seen as they are again once it's over.
#[test]
fn others_look_on_in_grey() {
    use embedded_graphics::pixelcolor::{Rgb565, RgbColor};
    let arena = arena(monster("Slime"));
    // Rin would step out right there.
    let mut game = Game::with_map(Map::new(arena), Point::new(46, 46));
    let _ = game.party.push(Stats::new(1));
    game.update(PRESS_NONE);
    let there = game.followers[0].feet();
    let onlooker = crate::npc::NpcDef {
        name: "onlooker",
        monster: None,
        feet: there,
        ..arena.npcs[0]
    };
    let foe = crate::npc::NpcDef { ..arena.npcs[0] };
    let npcs = [foe, onlooker];
    let map = crate::fixtures::leak(MapData {
        npcs: crate::fixtures::leak(npcs),
        ..*arena
    });
    let mut game = Game::with_map(Map::new(map), Point::new(46, 46));
    let _ = game.party.push(Stats::new(1));
    // How much colour there is where they stand.
    let colour = |game: &Game| {
        let mut screen = crate::shots::Screen(std::vec![Rgb565::BLACK; 240 * 240]);
        game.draw(&mut screen).unwrap();
        let at = (game.npcs[1].actor.px() - game.camera(game.world_view())) * 2;
        let inside = Rectangle::new(at, Size::new(32, 32));
        let grey = |c: Rgb565| {
            (c.r() << 1)
                .abs_diff(c.g())
                .max((c.b() << 1).abs_diff(c.g()))
                < 4
        };
        (inside.points())
            .filter(|p| (0..240).contains(&p.x) && (0..240).contains(&p.y))
            .filter(|p| !grey(screen.0[(p.y * 240 + p.x) as usize]))
            .count()
    };
    assert!(colour(&game) > 50);
    game.update(PRESS_NONE);
    assert!(game.battle.is_some());
    gather(&mut game);
    let sprite = |at: Point| Rectangle::new(at, Size::new(16, 16));
    let on = sprite(game.npcs[1].actor.px());
    let rin = sprite(game.followers[0].px());
    assert!(on.intersection(&rin).is_zero_sized(), "on top of them");
    assert_eq!(colour(&game), 0);
}

/// The party faces the monster where it fights, not where it walked there
/// from, whichever side it came from.
#[test]
fn the_party_faces_where_it_fights() {
    let mut turned = 0;
    for x in (16..112).step_by(6) {
        for y in (22..120).step_by(6) {
            let slime = monster("Slime");
            let mut game = Game::with_map(Map::new(arena(slime)), Point::new(x, y));
            let was = game.npcs[0].actor.feet();
            game.start_battle(0, slime);
            let (feet, now) = (game.player.feet(), game.npcs[0].actor.feet());
            let facing = Dir::towards(feet, now);
            assert_eq!(game.player.dir, facing, "from {feet:?} at {now:?}");
            assert!(game.followers.iter().all(|f| f.dir == facing));
            turned += usize::from(facing != Dir::towards(feet, was));
        }
    }
    assert!(turned > 0, "it never walked to another side");
}

/// A monster the leader fells in one blow for sure doesn't attack: it runs,
/// and is no faster than they are. Caught, it falls on the spot, no turns
/// taken; not one that's brave, in ambush, or stands the blow.
#[test]
fn weak_monsters_run_off() {
    const LEFT: Buttons = Buttons {
        left: true,
        ..PRESS_NONE
    };
    let foe = |def: NpcDef| {
        let row = "............................";
        let map = MapData {
            npcs: Box::leak(Box::new([NpcDef { reach: 2, ..def }])),
            ..crate::fixtures::drawn(&[&[row; 9]])
        };
        crate::fixtures::game_on(map, 20, 4)
    };
    let slime = || NpcDef {
        feet: crate::fixtures::on(17, 4),
        dir: Dir::Right,
        ..arena(monster("Slime")).npcs[0]
    };
    let needed = {
        let kind = kind_of(monster("Slime"));
        kind.hp + kind.defense / 2 + kind.defense % 2
    };
    let strong = |game: &mut Game, attack: u16| {
        let hero = &mut game.party[0];
        (hero.gear, hero.attack) = ([None; 3], attack);
    };
    // Not quite a blow for sure: it's for them.
    let mut game = foe(slime());
    strong(&mut game, needed - 1);
    for _ in 0..60 {
        game.update(LEFT);
        if game.battle.is_some() {
            break;
        }
    }
    assert!(
        game.battle
            .as_ref()
            .is_some_and(|b| b.first_strike.is_none())
    );
    // That much, and it's off, till it's caught.
    let mut game = foe(slime());
    strong(&mut game, needed);
    let gold = game.gold;
    let at = game.npcs[0].actor.feet();
    let mut alarmed = false;
    for _ in 0..600 {
        game.update(LEFT);
        alarmed |= !game.emotes.is_empty();
        if game.battle.is_some() {
            break;
        }
    }
    assert!(alarmed, "no alarm");
    assert!(
        game.npcs[0].actor.feet().x < at.x - 2 * map::TILE,
        "never ran"
    );
    let battle = game.battle.as_ref().expect("never caught");
    assert_eq!(battle.first_strike, Some(battle::Strike::Attack));
    for _ in 0..600 {
        game.update(Buttons::default());
    }
    assert!(
        game.battle.is_none() && game.npcs[0].hidden,
        "still standing"
    );
    assert!(game.gold > gold, "nothing for it");
    // Left alone, it's over its fright.
    let mut game = foe(slime());
    strong(&mut game, 999);
    for _ in 0..8 {
        game.update(LEFT);
    }
    assert!(game.npcs[0].scared > 0);
    game.player.pos += Point::new(7, 4) * map::TILE * crate::actor::SUBPX;
    for _ in 0..120 {
        game.update(Buttons::default());
    }
    assert_eq!(game.npcs[0].scared, 0);
    // Those that stand their ground.
    for def in [
        NpcDef {
            brave: true,
            ..slime()
        },
        NpcDef {
            ambush: true,
            ..slime()
        },
    ] {
        let mut game = foe(def);
        strong(&mut game, 999);
        assert!(!game.weak(&game.npcs[0]));
    }
}

/// A weak one joins the fight of another near it, as any does.
#[test]
fn a_weak_one_joins_too() {
    let mut game = Game::with_map(
        Map::new(arena_of(&[monster("Cyclops"), monster("Slime")])),
        Point::new(46, 46),
    );
    game.party[0].attack = 100;
    assert!(game.weak(&game.npcs[1]));
    game.update(Buttons::default());
    assert_eq!(game.battle.as_ref().unwrap().foes().count(), 2);
}
