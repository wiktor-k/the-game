//! What doubles are worth: the harm of each, in the time it takes both,
//! beside what the two would do on turns of their own.

use super::*;

/// How often each blow is struck, for what's left to chance.
const TIMES: u32 = 11;

/// What `m` of `party` doing `skill`, or without one their Attack, does to
/// `foes` of `monster`: the harm, the middle one of [`TIMES`] (a rare blow
/// that fells outright would count for thousands), and how long until their
/// next turns, in thirds of a plain strike's, for all it takes; blows on
/// time `timing` times in a hundred.
fn harm(
    party: &Party,
    m: usize,
    skill: Option<usize>,
    (monster, foes): (u16, usize),
    timing: u32,
) -> (f64, u32) {
    let monsters = vec![monster; foes];
    let arena: &'static _ = crate::battle_tests::arena_of(&monsters);
    let mut all = Vec::new();
    for seed in 1..=TIMES {
        let mut game = Game::with_map(Map::new(arena), crate::Point::new(46, 46));
        (game.party, game.rng) = (party.clone(), seed.wrapping_mul(0x9e37_79b9) | 1);
        for stats in game.party.iter_mut() {
            (stats.hp, stats.max_hp, stats.mp, stats.max_mp) = (9999, 9999, 99, 99);
        }
        game.update(Buttons::default());
        while game.battle.as_ref().unwrap().choosing().is_none() {
            game.update(Buttons::default());
        }
        let battle = game.battle.as_mut().unwrap();
        for e in 0..foes {
            battle.set_enemy_most(e, 9999);
        }
        match skill {
            // Aimed where it reaches the most.
            Some(s) => {
                let reached = |e: usize| battle.would_reach(party, m, s, e).count_ones();
                let at = (0..foes).max_by_key(|&e| reached(e)).unwrap_or(0);
                battle.try_cast(&mut game.party, m, s, Fighter::Enemy(at));
                if let Kind::Charge { .. } = SKILLS[s].kind {
                    battle.try_release(&game.party, m);
                }
            }
            None => battle.try_attack(&game.party, m, 0),
        }
        // Timed as the player would.
        let mut taps = Taps::new(seed, timing);
        while game.battle.as_ref().unwrap().playing().is_some() {
            let pressed = taps
                .press(game.battle.as_ref().unwrap())
                .unwrap_or_default();
            game.update(pressed);
            taps.done(&game);
        }
        let battle = game.battle.as_ref().unwrap();
        let harm = (0..foes).map(|e| 9999 - u32::from(battle.enemy_hp(e)));
        all.push(harm.sum::<u32>());
    }
    all.sort_unstable();
    let rank = skill.map_or(3, |s| u32::from(party[m].rank(s)));
    let thirds = match skill.map(|s| SKILLS[s].kind) {
        Some(Kind::Double { .. }) => rank * 2,
        Some(Kind::Charge { .. }) => rank + 3,
        _ => rank,
    };
    (percentile(&all, 50).into(), thirds)
}

/// Each double by the parties of journeys to `BENCH_MONSTER`, everyone
/// given what it takes: its harm to one to four foes, in a hundred of what
/// its halves do apart, and of the best the two could do.
#[test]
#[ignore = "a benchmark: just doubles"]
fn doubles() {
    let names = std::env::var("BENCH_MONSTER").unwrap_or_else(|_| "Kagemaru,Yeti".into());
    for name in names.split(',') {
        let boss = (MONSTERS.iter()).position(|m| m.name.eq_ignore_ascii_case(name));
        let way = crate::world::way_to(boss.unwrap_or_else(|| panic!("no monster {name}")) as u16);
        let way = way.unwrap_or_else(|| panic!("{name} is never fought"));
        // The last met on the way that no element does more or less to.
        let plain = |m: &&u16| {
            let def = &MONSTERS[usize::from(**m)];
            def.element.is_none() && !def.boss
        };
        let foe = *(way.foes.iter().rev().flat_map(|f| &f.2))
            .find(plain)
            .unwrap();
        for player in Player::chosen(&Player::ALL[1..]) {
            println!(
                "\n{} on the way to {name}, at {}: harm to 1 to 4, % of halves apart, % of their best",
                player.name,
                MONSTERS[usize::from(foe)].name
            );
            let kits: Vec<Kit> = many(&way, player, 10).into_iter().map(|j| j.kit).collect();
            for (double, def) in SKILLS.iter().enumerate() {
                let Kind::Double { tech, spell, .. } = def.kind else {
                    continue;
                };
                if crate::skills::duet(double).is_none_or(Duet::helps) {
                    continue;
                }
                let mut row = format!("{:<12}", def.name);
                let mut parts = [String::new(), String::new()];
                for foes in 1..=crate::battle::MAX_ENEMIES {
                    let (mut both, mut apart, mut best) = (0.0, 0.0, 0.0);
                    for kit in kits.iter().filter(|kit| kit.party.len() > 1) {
                        // Whoever hits hardest does the technique, the spell
                        // whoever's most at home in it of the others.
                        let mut party = kit.party.clone();
                        let all = 0..party.len();
                        let doer = (all.clone())
                            .max_by_key(|&m| party[m].get(Stat::Attack))
                            .unwrap();
                        let giver = (all.filter(|&m| m != doer))
                            .max_by_key(|&m| party[m].power(spell, None))
                            .unwrap();
                        for (m, s) in [(doer, tech), (giver, spell)] {
                            party[m].learnt[s] = party[m].learnt[s].max(1);
                        }
                        let at = (foe, foes);
                        let rate = |m: usize, s: Option<usize>| {
                            let (harm, thirds) = harm(&party, m, s, at, player.timing);
                            harm / f64::from(thirds)
                        };
                        let (done, thirds) = harm(&party, doer, Some(double), at, player.timing);
                        both += done;
                        let (a, first) = harm(&party, doer, Some(tech), at, player.timing);
                        let (b, second) = harm(&party, giver, Some(spell), at, player.timing);
                        apart += done / f64::from(thirds) / ((a + b) / f64::from(first + second));
                        let alone = |m: usize| {
                            let single = |s: &usize| {
                                party[m].learnt[*s] > 0
                                    && matches!(
                                        SKILLS[*s].kind,
                                        Kind::Spell(..) | Kind::Tech(..) | Kind::Charge { .. }
                                    )
                            };
                            let skills = (0..SKILLS.len()).filter(single).map(Some);
                            skills.chain([None]).map(|s| rate(m, s)).fold(0.0, f64::max)
                        };
                        best += done / f64::from(thirds) * 2.0 / (alone(doer) + alone(giver));
                    }
                    let n = kits.len() as f64;
                    let _ = write!(row, "{:>6.0}", both / n);
                    let _ = write!(parts[0], "{:>5.0}%", apart * 100.0 / n);
                    let _ = write!(parts[1], "{:>5.0}%", best * 100.0 / n);
                }
                println!("{row}   {}   {}", parts[0], parts[1]);
            }
        }
    }
}
