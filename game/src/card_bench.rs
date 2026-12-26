//! The card bench: campaigns of games of cards against each opponent the
//! world walk meets ([`crate::world::card_games`]), a bot playing for the
//! party with the cards it has by then, game after game, as a player
//! would: wins growing the opponent ([`duel::window`], [`duel::bonus`],
//! [`duel::grown`]), cards changing hands both ways, the party's levelling
//! with play. How often it wins as the campaign goes on, after how many
//! games the opponent is grown all the way, and how often the party ends
//! up with too few cards for a hand.
//!
//! ```text
//! just cards
//! ```
//!
//! - `CARDS_RUNS` (20): campaigns for each opponent and bot, each its own
//!   seed.
//! - `CARDS_GAMES` (60): games in a campaign at most.
//! - `CARDS_WHO=snake,bear`: only those opponents.
//! - `BENCH_SEED` (1): the first seed.
//!
//! The bot plays its hand as an opponent would at a skill ([`PLAYERS`]),
//! picking the strongest cards it has; given cards, those found in chests
//! and on the ground and fished are had, not monsters' cards, won by
//! chance. The boss bench's players play with it too, on their way, see
//! [`play`].

use std::string::String;
use std::vec::Vec;
use std::{format, println};

use crate::assets;
use crate::cards::{Card, Collection, HAND, Skill};
use crate::duel;
use crate::npc::Fight;
use crate::world::{self, CardGame};
use crate::{Buttons, Game};

/// The bots playing for the party: as an opponent at that skill plays, see
/// [`crate::cards::Skill`].
const PLAYERS: [(&str, Skill); 2] = [("casual", 1), ("expert", 3)];

/// The stretches of a campaign the win rate is told for: games from, to.
const STRETCHES: [(usize, usize); 3] = [(1, 10), (11, 30), (31, usize::MAX)];

/// Ticks a game may take before it's called off.
const MAX_TICKS: u32 = 20_000;

/// One campaign against an opponent.
struct Campaign {
    /// Each game: won, lost, or a draw (`None`).
    games: Vec<Option<bool>>,
    /// The game after which they were grown all the way, if ever.
    grown: Option<usize>,
    /// Whether it ended with too few cards for a hand.
    stuck: bool,
    /// Cards at the start and at the end.
    cards: (usize, usize),
}

/// Wins against `game`'s opponent before they're grown all the way:
/// drawing from their strongest cards, their last card's bonus full, and
/// playing their best.
fn grown_after(game: &CardGame) -> u32 {
    let n = game.deck.len();
    let (skill, most) = game.skill;
    let most = most.max(skill);
    let window = n.saturating_sub(duel::WINDOW) as u32 * u32::from(duel::WINS_A_CARD);
    let last = n.saturating_sub(1);
    let bonus = u32::from(duel::joined(last)) + u32::from(most) * u32::from(duel::WINS_A_STEP);
    let skill = u32::from(most - skill) * u32::from(duel::WINS_A_SKILL);
    window.max(bonus).max(skill)
}

/// The strongest hand in `cards`, the most arrows first among the same:
/// each card's kind and level, as [`duel::Duel::new`] takes the last one.
fn best_hand(cards: &Collection) -> heapless::Vec<(u8, u8), HAND> {
    let mut best: Vec<&Card> = cards.all.iter().collect();
    best.sort_by_key(|c| core::cmp::Reverse((c.strength(), c.arrows.count_ones())));
    best.iter()
        .take(HAND)
        .map(|c| (c.card, c.level()))
        .collect()
}

/// The player's `cards`, by kind, as they come: `rng` makes each its own.
pub(crate) fn collected(cards: &[u16], rng: &mut u32) -> Collection {
    let mut all = Collection::default();
    for &card in cards {
        all.add(Card::new(usize::from(card), rng));
    }
    all
}

/// Somewhere to play, with `cards` and the luck of `seed`.
pub(crate) fn table(cards: Collection, seed: u32) -> Game {
    let mut game = crate::npc_tests::open_ground();
    (game.cards, game.rng) = (cards, seed | 1);
    game.inventory[assets::CARD_CASE] = 1;
    game
}

/// Sets cards free until there are no more than the player keeps, as the
/// game asks before anything else: the worst of the kind there's most of.
/// The snake pays for them later.
pub(crate) fn set_free(cards: &mut Collection) {
    while cards.too_many() {
        let counts = cards.counts();
        let most = (0..counts.len()).max_by_key(|&card| counts[card]);
        let Some(spare) = most.and_then(|card| cards.take_worst(card)) else {
            return;
        };
        cards.freed = cards.freed.saturating_add(spare.strength());
    }
}

/// One game in `game` against `opponent`, the bot playing at `skill`, from
/// the hand it picks to the cards changing hands: won, lost or drawn
/// (`Some(None)`). `None` with too few cards for a hand.
pub(crate) fn play(game: &mut Game, opponent: &CardGame, skill: Skill) -> Option<Option<bool>> {
    if game.cards.total() < HAND {
        return None;
    }
    set_free(&mut game.cards);
    game.hand = best_hand(&game.cards);
    game.fight = Fight::Cards {
        who: opponent.who,
        deck: opponent.deck,
        skill: opponent.skill,
        rules: opponent.rules,
    };
    for tick in 0..MAX_TICKS {
        if let Some(duel) = &mut game.duel
            && duel.your_move()
        {
            duel.play_as(skill);
        }
        // A, a tick apart, to play the hand, go on from the score, and take.
        game.update(Buttons {
            a: tick % 2 == 0,
            ..Buttons::default()
        });
        if let Fight::Fought(won) = game.fight {
            return Some(won);
        }
    }
    panic!("a game of cards never ended");
}

/// A campaign against `opponent`, the bot at `skill`, from `seed`: up to
/// `most` games, or until there's no hand left to play.
fn campaign(opponent: &CardGame, skill: Skill, seed: u32, most: usize) -> Campaign {
    let mut seed = seed | 1;
    let cards = collected(&opponent.cards, &mut seed);
    let mut game = table(cards, seed);
    let start = game.cards.total();
    let key = crate::save::hash(opponent.who.as_bytes());
    let full = grown_after(opponent);
    let (mut games, mut grown, mut stuck) = (Vec::new(), None, false);
    while games.len() < most {
        let Some(won) = play(&mut game, opponent, skill) else {
            stuck = true;
            break;
        };
        games.push(won);
        let wins = game.wins.iter().find(|w| w.0 == key).map_or(0, |w| w.1);
        if grown.is_none() && u32::from(wins) >= full {
            grown = Some(games.len());
        }
    }
    Campaign {
        games,
        grown,
        stuck,
        cards: (start, game.cards.total()),
    }
}

/// A row of the report: how `campaigns` went.
fn row(name: &str, campaigns: &[Campaign]) -> String {
    let mut row = format!("  {name:8}");
    for (from, to) in STRETCHES {
        let played = campaigns
            .iter()
            .flat_map(|c| c.games.iter().enumerate())
            .filter(|&(n, _)| (from..=to).contains(&(n + 1)));
        let (won, all) = played.fold((0, 0), |(won, all), (_, &g)| {
            (won + usize::from(g == Some(true)), all + 1)
        });
        row += &match all {
            0 => format!("{:>8}", "-"),
            _ => format!("{:>7}%", won * 100 / all),
        };
    }
    let mut grown: Vec<usize> = campaigns.iter().filter_map(|c| c.grown).collect();
    grown.sort_unstable();
    row += &match grown.get(grown.len() / 2) {
        Some(game) => format!("{:>9} ({:>3}%)", game, grown.len() * 100 / campaigns.len()),
        None => format!("{:>16}", "never"),
    };
    let stuck = campaigns.iter().filter(|c| c.stuck).count();
    let n = campaigns.len().max(1);
    let (start, end) = campaigns
        .iter()
        .fold((0, 0), |(s, e), c| (s + c.cards.0, e + c.cards.1));
    row += &format!("{:>8}%{:>8} → {}", stuck * 100 / n, start / n, end / n);
    row
}

/// With more cards than the player keeps, some go free before a game.
#[test]
fn spare_cards_go_free_before_a_game() {
    let mut cards = collected(&[0; crate::cards::KEPT + 2], &mut 1);
    cards.add(Card::plain(1));
    set_free(&mut cards);
    assert_eq!(cards.total(), crate::cards::KEPT);
    assert_eq!(cards.count(1), 1);
    assert!(cards.freed > 0);
}

/// Campaigns against every opponent met, `CARDS_RUNS` of them for each
/// bot: the report, an opponent at a time.
#[test]
#[ignore = "a benchmark: just cards, see the module"]
fn card_campaigns() {
    let var = |name: &str, default: usize| {
        (std::env::var(name).ok())
            .and_then(|v| v.parse().ok())
            .unwrap_or(default)
    };
    let (runs, most) = (var("CARDS_RUNS", 20), var("CARDS_GAMES", 60));
    let seed = var("BENCH_SEED", 1) as u32;
    let who = std::env::var("CARDS_WHO").unwrap_or_default();
    let wanted = |name: &str| who.is_empty() || who.split(',').any(|w| w == name);
    println!(
        "{runs} campaigns of up to {most} games against each, the party's cards played as an \
         opponent's at skill {} (casual) or {} (expert).\n",
        PLAYERS[0].1, PLAYERS[1].1
    );
    for opponent in world::card_games().iter().filter(|g| wanted(g.who)) {
        let rules = opponent.rules;
        let kind: String = [
            (rules.friendly, "friendly, "),
            (rules.open, "open, "),
            (rules.sudden_death, "sudden death, "),
        ]
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, name)| *name)
        .collect();
        println!(
            "{}: {kind}round {}, skill {}, up to {}; a deck of {}, grown all the way after {} \
             wins; the party has {} cards; from level {}",
            opponent.who,
            opponent.round,
            opponent.skill.0,
            opponent.skill.1.max(opponent.skill.0),
            opponent.deck.len(),
            grown_after(opponent),
            opponent.cards.len(),
            rules.level,
        );
        println!(
            "  {:8}{:>8}{:>8}{:>8}{:>16}{:>9}{:>8}",
            "", "1-10", "11-30", "31-", "grown by game", "no hand", "cards"
        );
        if opponent.cards.len() < HAND {
            println!("  too few cards for a hand\n");
            continue;
        }
        for (name, skill) in PLAYERS {
            let campaigns: Vec<Campaign> = (0..runs as u32)
                .map(|r| campaign(opponent, skill, seed.wrapping_add(r), most))
                .collect();
            println!("{}", row(name, &campaigns));
        }
        println!();
    }
}
