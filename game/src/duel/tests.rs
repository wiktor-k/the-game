//! Tests of a game of cards, played with the game's own cards.

use super::*;
use crate::save::BEST;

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
const KEEPS: Rules = Rules::KEEPS;
const FRIENDLY: Rules = Rules {
    friendly: true,
    ..KEEPS
};
const B: Buttons = Buttons { b: true, ..NONE };
const RIGHT: Buttons = Buttons {
    right: true,
    ..NONE
};
const DOWN: Buttons = Buttons { down: true, ..NONE };
const X: Buttons = Buttons { x: true, ..NONE };

/// Cards as they come: `n` of each of `kinds`.
fn plain(kinds: &[usize], n: usize) -> Collection {
    let cards = kinds.iter().flat_map(|&c| [Card::plain(c)].repeat(n));
    Collection {
        all: cards.collect(),
        ..Collection::default()
    }
}

/// Two of each of the first cards.
fn owned() -> Collection {
    plain(&[0, 1, 2, 3, 4], 2)
}

/// One of each of the first cards, but the second.
fn plain_cards() -> Collection {
    plain(&[0, 2, 3, 4, 5], 1)
}

/// Plays to the end pressing A, which picks whatever comes first, and
/// right when there's none left of a card.
fn play_out(duel: &mut Duel, owned: &Collection) -> Outcome {
    for _ in 0..10_000 {
        let (outcome, sound) = duel.update(A, owned);
        if outcome != Outcome::Playing {
            return outcome;
        }
        let next = if sound == Some(Sfx::Denied) {
            RIGHT
        } else {
            NONE
        };
        duel.update(next, owned);
    }
    panic!("never ended, in {:?}", duel.phase);
}

/// Cards of a kind that differ: A first asks which, best first; left and
/// right choose, A plays it, B goes back. The same ones don't ask. Each
/// played gains a point, and one for each card it turned over.
#[test]
fn which_of_a_kind() {
    let (plain, best) = (
        Card::plain(1),
        Card {
            exp: cards::LEVELS[2],
            ..Card::plain(1)
        },
    );
    let mut owned = plain_cards();
    owned.add(plain);
    owned.add(best);
    let mut duel = Duel::new(&[5], &[], (0, 0, 0), FRIENDLY, &owned, &[], 1);
    duel.update(RIGHT, &owned);
    assert_eq!(duel.update(A, &owned).1, Some(Sfx::Open));
    assert_eq!(duel.which, Some((1, 0)));
    duel.update(B, &owned);
    assert_eq!((duel.which, duel.yours.len()), (None, 0));
    duel.update(A, &owned);
    duel.update(RIGHT, &owned);
    duel.update(A, &owned);
    assert_eq!(duel.yours[0].kept(), plain, "the one chosen");
    duel.update(A, &owned);
    assert_eq!(duel.yours[1].kept(), best, "the one left: no asking");
    // A game played, not friendly: a point each, more for what they
    // turned; the one a point short of a level up sparkles with it.
    let mut owned = owned;
    owned.all[1].exp = cards::LEVELS[0] - 1;
    let mut duel = Duel::new(&[5, 6, 7, 8, 9], &[], (0, 0, 0), KEEPS, &owned, &[], 4);
    play_out(&mut duel, &owned);
    let levelled =
        |&at: &usize| matches!(duel.shown.0[at], Square::Card(p) if p.id == 1 && p.level() == 1);
    assert!(
        duel.sparkles.len() == 1 && duel.sparkles.iter().all(levelled),
        "{:?}",
        duel.sparkles
    );
    assert_eq!(duel.gains().len(), HAND);
    assert!(duel.gains().iter().all(|&(_, exp)| exp >= 1));
    let yours = |side| {
        (0..SQUARES)
            .filter(|&at| {
                duel.board
                    .card(at)
                    .is_some_and(|p| p.owner == side && p.side != side)
            })
            .count()
    };
    let flipped = yours(Side::Them);
    let gained: usize = duel
        .gains()
        .iter()
        .map(|&(_, exp)| usize::from(exp) - 1)
        .sum();
    assert!(gained >= flipped, "{gained} for {flipped} turned");
}

#[test]
fn picking_a_hand() {
    let owned = owned();
    let mut duel = Duel::new(&[5, 6], &[], (0, 0, 0), FRIENDLY, &owned, &[], 1);
    duel.update(A, &owned);
    duel.update(A, &owned);
    assert_eq!(
        duel.update(A, &owned).1,
        Some(Sfx::Denied),
        "only two of them"
    );
    assert_eq!(duel.yours.len(), 2);
    duel.update(B, &owned);
    assert_eq!(duel.yours.len(), 1, "B takes one back");
    duel.update(B, &owned);
    // B with none asks first, No by default.
    duel.update(B, &owned);
    assert_eq!(duel.asking, Some((Ask::Quit, false)));
    assert_eq!(duel.update(A, &owned).0, Outcome::Playing, "quit on No");
    duel.update(B, &owned);
    duel.update(DOWN, &owned);
    assert_eq!(duel.update(A, &owned).0, Outcome::Quit);
    // Five asks whether to play them, Yes by default; No goes back to
    // picking, and A asks again.
    let mut duel = Duel::new(
        &[5],
        &[],
        (0, 0, 0),
        FRIENDLY,
        &owned,
        &[(0, BEST), (0, BEST), (1, BEST), (1, BEST)],
        1,
    );
    assert_eq!(duel.asking, None);
    duel.update(RIGHT, &owned);
    duel.update(RIGHT, &owned);
    duel.update(A, &owned);
    assert_eq!(duel.asking, Some((Ask::Play, true)));
    duel.update(B, &owned);
    assert_eq!((duel.asking, duel.phase), (None, Phase::Pick));
    duel.update(A, &owned);
    duel.update(A, &owned);
    assert_eq!(duel.phase, Phase::Show, "started");
    // X asks any time.
    let mut duel = Duel::new(
        &[5],
        &[],
        (0, 0, 0),
        FRIENDLY,
        &owned,
        &[(0, BEST), (0, BEST), (1, BEST)],
        1,
    );
    duel.update(X, &owned);
    assert_eq!(duel.asking, Some((Ask::Quit, false)));
    // A whole hand from last time is ready: A asks.
    let mut duel = Duel::new(
        &[5],
        &[],
        (0, 0, 0),
        FRIENDLY,
        &owned,
        &[(0, BEST), (0, BEST), (1, BEST), (1, BEST), (2, BEST)],
        1,
    );
    assert_eq!(duel.asking, None, "asked before anything's pressed");
    duel.update(A, &owned);
    assert_eq!(duel.asking, Some((Ask::Play, true)));
    // The last hand comes back, as far as the cards are still there.
    let duel = Duel::new(
        &[5],
        &[],
        (0, 0, 0),
        FRIENDLY,
        &owned,
        &[(0, BEST), (0, BEST), (0, BEST), (1, BEST), (7, BEST)],
        1,
    );
    let hand: heapless::Vec<u8, HAND> = duel.yours.iter().map(|p| p.card).collect();
    assert_eq!(&hand[..], &[0, 0, 1]);
    // Their hand, from their deck: each card once while there are
    // enough.
    let mut theirs: heapless::Vec<u8, HAND> = duel.theirs.iter().map(|p| p.card).collect();
    assert_eq!(&theirs[..], &[5; HAND], "too small a deck repeats");
    let duel = Duel::new(
        &[5, 6, 7, 8, 9, 3, 4],
        &[],
        (0, 0, 0),
        FRIENDLY,
        &owned,
        &[],
        1,
    );
    theirs = duel.theirs.iter().map(|p| p.card).collect();
    theirs.sort_unstable();
    assert!(theirs.windows(2).all(|w| w[0] != w[1]), "{theirs:?}");
    // What they won is always in it, to be won back.
    for seed in 1..20 {
        let won = [Card::plain(1), Card::plain(2)];
        let duel = Duel::new(
            &[5, 6, 7, 8, 9, 3, 4],
            &won,
            (0, 0, 0),
            KEEPS,
            &owned,
            &[],
            seed,
        );
        theirs = duel.theirs.iter().map(|p| p.card).collect();
        assert!(theirs.contains(&1) && theirs.contains(&2), "{theirs:?}");
    }
    // One of a kind the player has stays out of it, but for one won
    // from the player, or when it's all there is.
    let unique = CARDS.iter().position(|c| c.unique).unwrap() as u8;
    let mut owned = owned;
    owned.add(Card::plain(usize::from(unique)));
    let deck = [u16::from(unique), 5, 6];
    for seed in 1..20 {
        let duel = Duel::new(&deck, &[], (0, 0, 0), KEEPS, &owned, &[], seed);
        assert!(
            duel.theirs.iter().all(|p| p.card != unique),
            "played the one of a kind"
        );
    }
    let won = [Card::plain(usize::from(unique))];
    let duel = Duel::new(&deck, &won, (0, 0, 0), KEEPS, &owned, &[], 1);
    assert!(
        duel.theirs.iter().any(|p| p.card == unique),
        "can't be won back"
    );
    let duel = Duel::new(&deck[..1], &[], (0, 0, 0), KEEPS, &owned, &[], 1);
    assert!(
        duel.theirs.iter().all(|p| p.card == unique),
        "nothing to play"
    );
    // Nothing's at stake in a friendly game: all from the deck, that one
    // too, and nothing to win back.
    let (deck, won) = ([u16::from(unique), 5, 6, 7, 8], [Card::plain(9)]);
    let duel = Duel::new(&deck, &won, (0, 0, 0), FRIENDLY, &owned, &[], 1);
    let played = |card: u16| duel.theirs.iter().any(|p| u16::from(p.card) == card);
    assert!(deck.into_iter().all(played), "left one out");
    owned.all.retain(|c| c.card != unique);
    let played = (1..20).any(|seed| {
        let duel = Duel::new(&deck[..3], &[], (0, 0, 0), KEEPS, &owned, &[], seed);
        duel.theirs.iter().any(|p| p.card == unique)
    });
    assert!(played, "not played even before the player has it");
}

/// Taking a card, one twinkles if it's new: no card of its kind, or
/// none at its level.
#[test]
fn a_new_level_twinkles() {
    let mut owned = Collection::default();
    owned.add(Card::plain(3));
    let mut duel = Duel::new(&[1], &[], (0, 0, 0), FRIENDLY, &owned, &[(3, BEST)], 1);
    let card = |exp: u8, kind: usize| {
        Card {
            exp,
            ..Card::plain(kind)
        }
        .placed(Side::You, Placed::NONE)
    };
    let _ = duel.board.place(card(0, 3), 0);
    let _ = duel.board.place(card(crate::cards::LEVELS[0], 3), 1);
    let _ = duel.board.place(card(0, 4), 2);
    assert_eq!(
        [0, 1, 2].map(|at| duel.new_to(&owned, at)),
        [false, true, true]
    );
}

/// The last hand comes back with each card at the level it was played
/// at, if there's one left at it, not just the best.
#[test]
fn the_last_hand_at_its_levels() {
    let mut owned = Collection::default();
    owned.add(Card::plain(3));
    owned.add(Card {
        exp: crate::cards::LEVELS[0],
        ..Card::plain(3)
    });
    let level = |last: u8| {
        let duel = Duel::new(&[1], &[], (0, 0, 0), FRIENDLY, &owned, &[(3, last)], 1);
        duel.yours[0].level()
    };
    assert_eq!([0, 1, BEST, 2].map(level), [0, 1, 1, 1]);
}

/// A perfect game counts as many wins as cards it takes.
#[test]
fn a_perfect_game_counts_a_hand_of_wins() {
    let wins = [
        Outcome::Won(None),
        Outcome::WonAll,
        Outcome::Draw,
        Outcome::LostAll,
    ];
    assert_eq!(wins.map(Outcome::wins), [1, HAND as u8, 0, 0]);
}

/// Taking one, the cursor starts on the strongest, then the one with
/// the most arrows.
#[test]
fn the_best_to_take_first() {
    let owned = Collection::default();
    let mut duel = Duel::new(&[1], &[], (0, 0, 0), FRIENDLY, &owned, &[], 1);
    let card = |kind: usize, arrows: u8| Placed {
        arrows,
        ..Card::plain(kind).placed(Side::Them, Placed::NONE)
    };
    let weak = card(0, 0xff);
    let few = card(15, 0b1);
    let many = card(15, 0b111);
    assert_eq!(few.strength, many.strength);
    assert!(few.strength > weak.strength);
    for (at, p) in [(0, weak), (1, few), (4, many)] {
        let _ = duel.board.place(
            Placed {
                side: Side::You,
                ..p
            },
            at,
        );
    }
    assert_eq!(duel.best_spoil(), Some(4));
}

/// While picking, a kind shows its best not in the hand yet.
#[test]
fn the_grid_shows_the_best_not_in_the_hand() {
    let mut owned = Collection::default();
    owned.add(Card::plain(3));
    owned.add(Card {
        exp: crate::cards::LEVELS[1],
        ..Card::plain(3)
    });
    let best = owned.best(3).unwrap();
    let duel = Duel::new(&[1], &[], (0, 0, 0), FRIENDLY, &owned, &[(3, BEST)], 1);
    assert_eq!(duel.yours[0].strength, best.strength());
    let shown = duel.best_left(&owned, 3).unwrap();
    assert!(
        shown.strength() < best.strength(),
        "shows the one in the hand"
    );
}

/// Someone's cards may start some levels up, whatever their skill, wins
/// against them on top, never past the last level.
#[test]
fn cards_from_a_level_up() {
    let deck = [0, 1, 2, 3, 4, 5];
    let levels = |level: u8, skill: Skill, wins: u8| -> Vec<u8> {
        let rules = Rules { level, ..FRIENDLY };
        let games = (1..20).flat_map(|seed| {
            let skill = (skill, skill, wins);
            Duel::new(&deck, &[], skill, rules, &Collection::default(), &[], seed).theirs
        });
        games.map(|card| card.level()).collect()
    };
    for level in 0..=3 {
        assert!(levels(level, 0, 0).iter().all(|&l| l == level));
        let grown = levels(level, 3, 99);
        assert!(grown.iter().all(|&l| (level.max(2)..=3).contains(&l)));
    }
}

/// Opponents' cards get better a step every five wins against them,
/// up to their skill; and they draw from a window of their deck,
/// weakest first, a card further up every three, till it holds their
/// strongest.
#[test]
fn better_cards_with_wins() {
    assert_eq!(
        [0, 4, 5, 14, 15, 99].map(|n| bonus(3, n)),
        [0, 0, 1, 2, 3, 3]
    );
    assert_eq!(bonus(1, 50), 1);
    assert_eq!(bonus(0, 50), 0);
    assert_eq!(
        [0, 2, 3, 9, 12, 99].map(|n| window(10, n)),
        [0, 0, 1, 3, 4, 4]
    );
    assert_eq!(window(5, 30), 0);
    // A card's bonus counts from when it joined the window: the first
    // six from the start, the 7th after one step of it, and so on.
    assert_eq!(
        [0, 5, 6, 9].map(joined),
        [0, 0, WINS_A_CARD, 4 * WINS_A_CARD]
    );
    let step = WINS_A_SKILL;
    let wins = [0, step - 1, step, 2 * step + 5, 99];
    assert_eq!(wins.map(|n| grown(0, 2, n)), [0, 0, 1, 2, 2]);
    assert_eq!(grown(2, 2, 99), 2);
    // Listed strongest first, they're drawn weakest first.
    let owned = Collection::default();
    let mut deck: std::vec::Vec<u16> = (0..crate::assets::CARD_COUNT as u16)
        .filter(|&c| !CARDS[usize::from(c)].unique && CARDS[usize::from(c)].strength > 0)
        .take(9)
        .collect();
    deck.sort_by_key(|&c| core::cmp::Reverse(CARDS[usize::from(c)].strength));
    let strongest = |wins: u8| {
        let duel = Duel::new(&deck, &[], (0, 0, wins), FRIENDLY, &owned, &[], 1);
        (duel.theirs.iter())
            .map(|p| CARDS[usize::from(p.card)].strength)
            .max()
    };
    let mut strengths: std::vec::Vec<u8> = deck
        .iter()
        .map(|&c| CARDS[usize::from(c)].strength)
        .collect();
    strengths.sort_unstable();
    assert!(strongest(0) <= Some(strengths[WINDOW - 1]));
    assert_eq!(strongest(99), strengths.last().copied());
}

#[test]
fn a_whole_game() {
    let owned = owned();
    for (seed, skill) in [(1, 0), (2, 1), (3, 2), (4, 3)] {
        let mut duel = Duel::new(
            &[5, 6, 7, 8, 9],
            &[],
            (skill, skill, skill),
            FRIENDLY,
            &owned,
            &[],
            seed,
        );
        let outcome = play_out(&mut duel, &owned);
        let rocks = duel.board.0.iter().filter(|s| **s == Square::Rock).count();
        assert_eq!(duel.board.empty().count(), SQUARES - rocks - 2 * HAND);
        let (you, them) = (duel.board.count(Side::You), duel.board.count(Side::Them));
        let expected = match you.cmp(&them) {
            core::cmp::Ordering::Greater => Outcome::Won(None),
            core::cmp::Ordering::Less => Outcome::Lost(None),
            core::cmp::Ordering::Equal => Outcome::Draw,
        };
        assert_eq!(outcome, expected, "friendly: nothing taken");
        assert!(duel.gains().is_empty(), "friendly: nothing learnt");
        assert_eq!(duel.shown, duel.board, "everything shown");
        assert_eq!(
            duel.hand()
                .iter()
                .map(|h| h.0)
                .collect::<std::vec::Vec<_>>(),
            [0, 0, 1, 1, 2]
        );
    }
}

/// In an open game, against a stronger hand than their own they're
/// wary, else only the best of them; not seeing the player's cards,
/// never.
#[test]
fn wary_of_a_stronger_hand() {
    // The player has five skulls, strength 4.
    let owned = plain(&[9], 5);
    let wary = |deck: &[u16], skill: Skill, open: bool| {
        let skill = (skill, skill, 2);
        let rules = Rules { open, ..KEEPS };
        let mut duel = Duel::new(deck, &[], skill, rules, &owned, &[], 1);
        for _ in 0..100 {
            if duel.phase != Phase::Pick {
                break;
            }
            let (_, sound) = duel.update(A, &owned);
            let next = if sound == Some(Sfx::Denied) {
                RIGHT
            } else {
                NONE
            };
            duel.update(next, &owned);
        }
        assert_ne!(duel.phase, Phase::Pick, "still picking");
        duel.wary
    };
    assert!(wary(&[0, 1, 2], 2, true), "against mice and slimes");
    assert!(!wary(&[9, 10], 2, true), "against skulls and flams");
    assert!(wary(&[9, 10], 3, true), "the best of them");
    assert!(!wary(&[0, 1, 2], 3, false), "seeing the player's cards");
}

/// A finished game, `you` of the board's cards the player's.
fn over(you: usize) -> Duel {
    let owned = owned();
    let mut duel = Duel::new(&[5], &[], (2, 2, 2), KEEPS, &owned, &[], 9);
    duel.board = Board::new(&[]);
    for (at, square) in duel.board.0.iter_mut().enumerate().take(2 * HAND) {
        let owner = if at % 2 == 0 { Side::You } else { Side::Them };
        let mut card = Placed::of(at % 5, owner);
        card.side = if at < you { Side::You } else { Side::Them };
        *square = Square::Card(card);
    }
    duel.shown = duel.board.clone();
    duel.finish();
    duel
}

/// Sudden death: a draw's no end. Each plays on with the cards that are
/// theirs on the board, the other side first, till someone wins; what's
/// won in the end are cards that weren't the winner's to begin with.
#[test]
fn a_draw_goes_on_in_sudden_death() {
    let owned = owned();
    let sudden = |friendly: bool| {
        let mut duel = over(HAND);
        assert_eq!(duel.result, Outcome::Draw);
        duel.rules = Rules {
            friendly,
            sudden_death: true,
            ..KEEPS
        };
        duel.yours.clear();
        duel.theirs.clear();
        duel.first = Side::Them;
        assert_eq!(duel.update(A, &owned).0, Outcome::Playing);
        duel
    };
    let mut duel = sudden(false);
    assert_eq!(duel.message, "Sudden death!");
    // The first five squares are the player's, two of them once theirs.
    let hand = |cards: &[Placed]| cards.iter().map(|p| p.card).collect::<std::vec::Vec<_>>();
    assert_eq!(hand(&duel.yours), [0, 1, 2, 3, 4]);
    assert_eq!(hand(&duel.theirs), [0, 1, 2, 3, 4]);
    assert!(duel.yours.iter().all(|p| p.side == Side::You));
    assert!(duel.theirs.iter().all(|p| p.side == Side::Them));
    let taken = duel.yours.iter().filter(|p| p.owner == Side::Them);
    assert_eq!(taken.count(), 2);
    assert_eq!(
        duel.board.count(Side::You) + duel.board.count(Side::Them),
        0
    );
    // The player goes first now; played on, someone wins.
    let mut outcome = Outcome::Playing;
    for _ in 0..20_000 {
        if duel.phase == Phase::Choose {
            assert!(!duel.yours.is_empty());
            duel.play_as(1);
        }
        outcome = duel.update(A, &owned).0;
        if outcome != Outcome::Playing {
            break;
        }
    }
    assert!(
        !matches!(outcome, Outcome::Playing | Outcome::Draw),
        "{outcome:?}"
    );
    assert_eq!(sudden(true).message, "Sudden death!", "friendly too");
    // A blocker goes back to who played it.
    let mut duel = over(HAND);
    duel.yours.clear();
    duel.theirs.clear();
    let rock = CARDS.iter().position(|c| c.strength == 0).unwrap();
    for at in [0, 9] {
        let owner = if at == 0 { Side::Them } else { Side::You };
        duel.board.0[at] = Square::Card(Placed::of(rock, owner));
    }
    duel.redeal();
    assert_eq!((duel.yours.len(), duel.theirs.len()), (HAND, HAND));
    let blocks = |hand: &[Placed]| hand.iter().filter(|p| p.blocks()).count();
    assert_eq!((blocks(&duel.yours), blocks(&duel.theirs)), (1, 1));
}

#[test]
fn the_winner_takes_a_card_it_flipped() {
    let owned = owned();
    // Theirs at 1, 3 and 5 are now the player's: one of those.
    let mut duel = over(6);
    assert_eq!(duel.result, Outcome::Won(None));
    duel.update(A, &owned);
    // On the best of them first: 3, the strongest.
    assert_eq!((duel.phase, duel.square), (Phase::Take, 3));
    duel.update(RIGHT, &owned);
    assert_eq!(duel.square, 5);
    duel.update(RIGHT, &owned);
    assert_eq!(duel.square, 1, "round again");
    let Outcome::Won(Some(won)) = duel.update(A, &owned).0 else {
        panic!("took nothing");
    };
    assert_eq!(won.card, 1);
    // Losing: they take one of the player's they flipped, at 4, 6 or 8.
    let mut duel = over(4);
    duel.update(A, &owned);
    let Outcome::Lost(Some(card)) = duel.result else {
        panic!("took nothing: {:?}", duel.result);
    };
    assert!([4, 1, 3].contains(&card.card), "the cards at 4, 6 and 8");
    assert_eq!(duel.phase, Phase::Taken, "says which");
    assert_eq!(duel.board.card(duel.square), Some(card), "and shows it");
    assert_eq!(duel.update(A, &owned).0, Outcome::Lost(Some(card)));
    // A draw: nothing.
    let mut duel = over(5);
    assert_eq!(duel.update(A, &owned).0, Outcome::Draw);
}

/// A perfect game, every card the winner's: it takes all the loser's.
#[test]
fn a_perfect_game_takes_them_all() {
    let owned = owned();
    let mut duel = over(10);
    duel.update(A, &owned);
    assert_eq!(duel.phase, Phase::Taken, "nothing to choose");
    let taken: Vec<u8> = duel.all_taken().map(|p| p.card).collect();
    assert_eq!(taken, [1, 3, 0, 2, 4], "theirs at 1, 3, 5, 7 and 9");
    assert_eq!(duel.update(A, &owned).0, Outcome::WonAll);
    let mut duel = over(0);
    duel.update(A, &owned);
    assert_eq!(duel.all_taken().count(), 5, "all the player's");
    assert_eq!(duel.update(A, &owned).0, Outcome::LostAll);
}

/// A blocker never changes sides, so it's never taken; but a perfect
/// game takes it too, and shows it taken.
#[test]
fn only_a_perfect_game_takes_a_blocker() {
    let owned = owned();
    let ids = crate::assets::CARD_IDS;
    let zero = ids.iter().position(|&c| c == "zero-card").unwrap();
    let blocker = Square::Card(Placed::of(zero, Side::You));
    let mut duel = over(4);
    duel.board.0[10] = blocker;
    duel.update(A, &owned);
    assert!(matches!(duel.result, Outcome::Lost(Some(card)) if usize::from(card.card) != zero));
    let mut duel = over(0);
    duel.board.0[10] = blocker;
    duel.update(A, &owned);
    assert!(duel.all_taken().any(|card| usize::from(card.card) == zero));
    assert!(duel.all_taken_at().any(|at| at == 10), "not shown taken");
    assert_eq!(duel.all_taken_at().count(), duel.all_taken().count());
}
