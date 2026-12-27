//! Tests of the board, the opponents and the Cards kept.

use super::*;

/// A card for `side`, pointing `arrows` ways ("n", "se", …).
fn card(side: Side, strength: u8, arrows: &[&str]) -> Placed {
    let names = ["n", "ne", "e", "se", "s", "sw", "w", "nw"];
    let arrows = arrows.iter().fold(0, |bits, a| {
        bits | 1 << names.iter().position(|n| n == a).unwrap()
    });
    Placed {
        card: 0,
        side,
        owner: side,
        strength,
        arrows,
        exp: 0,
        id: Placed::NONE,
    }
}

fn side(board: &Board, at: usize) -> Option<Side> {
    board.card(at).map(|p| p.side)
}

/// Squares by (column, row).
fn sq(x: usize, y: usize) -> usize {
    y * SIDE + x
}

/// A blocker is like a rock: no one's, never taken, it takes nothing.
#[test]
fn a_blocker_is_like_a_rock() {
    let mut board = Board::new(&[]);
    let zero = card(Side::You, 0, &[]);
    assert!(board.place(zero, sq(1, 1)).is_empty());
    assert_eq!(board.count(Side::You), 0);
    let events = board.place(card(Side::Them, 9, &["e"]), sq(0, 1));
    assert!(events.is_empty());
    assert_eq!(board.0[sq(1, 1)], Square::Card(zero));
}

#[test]
fn arrows_take_cards_that_dont_point_back() {
    let mut board = Board::new(&[]);
    board.place(card(Side::Them, 9, &["e"]), sq(1, 0));
    let events = board.place(card(Side::You, 1, &["n", "w"]), sq(1, 1));
    assert_eq!(&events[..], &[Event::Flip(sq(1, 0))]);
    assert_eq!(
        side(&board, sq(1, 0)),
        Some(Side::You),
        "strength doesn't matter"
    );
    // Not pointed at: left alone.
    board.place(card(Side::Them, 1, &["s"]), sq(3, 3));
    assert_eq!(board.place(card(Side::You, 9, &["n"]), sq(2, 3)).len(), 0);
}

#[test]
fn fights_go_to_the_stronger_the_defender_on_ties() {
    for (mine, theirs, won) in [(7, 6, true), (6, 6, false), (2, 6, false)] {
        let mut board = Board::new(&[]);
        board.place(card(Side::Them, theirs, &["s"]), sq(2, 0));
        let events = board.place(card(Side::You, mine, &["n"]), sq(2, 1));
        assert_eq!(events[0], Event::Fight { at: sq(2, 0), won });
        let (loser, winner) = if won {
            (sq(2, 0), Side::You)
        } else {
            (sq(2, 1), Side::Them)
        };
        assert_eq!(side(&board, loser), Some(winner), "{mine} against {theirs}");
    }
}

#[test]
fn the_loser_takes_its_side_along() {
    // Theirs at (1,1) points back up and at two more of theirs.
    let mut board = Board::new(&[]);
    board.place(card(Side::Them, 1, &["e"]), sq(2, 1));
    board.place(card(Side::Them, 1, &["n"]), sq(1, 2));
    board.place(card(Side::You, 1, &["n"]), sq(0, 0));
    board.place(card(Side::Them, 3, &["n", "e", "s", "nw"]), sq(1, 1));
    let events = board.place(card(Side::You, 5, &["s"]), sq(1, 0));
    assert_eq!(
        events[0],
        Event::Fight {
            at: sq(1, 1),
            won: true
        }
    );
    for at in [sq(1, 1), sq(2, 1), sq(1, 2)] {
        assert_eq!(side(&board, at), Some(Side::You));
    }
    // Losing works the same the other way: the placed card, and its
    // side's cards it points at, go over.
    let mut board = Board::new(&[]);
    board.place(card(Side::You, 1, &["w"]), sq(3, 0));
    board.place(card(Side::Them, 9, &["s"]), sq(2, 0));
    let events = board.place(card(Side::You, 1, &["n", "e", "s"]), sq(2, 1));
    assert_eq!(
        events[0],
        Event::Fight {
            at: sq(2, 0),
            won: false
        }
    );
    assert_eq!(side(&board, sq(2, 1)), Some(Side::Them));
    assert_eq!(side(&board, sq(3, 0)), Some(Side::You), "not pointed at");
}

#[test]
fn a_lost_fight_takes_nothing() {
    let mut board = Board::new(&[]);
    board.place(card(Side::Them, 9, &["s"]), sq(1, 0));
    board.place(card(Side::Them, 1, &[]), sq(2, 1));
    board.place(card(Side::You, 1, &["n", "e"]), sq(1, 1));
    assert_eq!(side(&board, sq(2, 1)), Some(Side::Them));
}

#[test]
fn rocks_and_edges_block() {
    let mut board = Board::new(&[sq(1, 0)]);
    assert_eq!(board.empty().count(), SQUARES - 1);
    let events = board.place(
        card(Side::You, 9, &["n", "ne", "e", "se", "s", "sw", "w", "nw"]),
        sq(0, 0),
    );
    assert!(events.is_empty());
    // Two rocks or three, both.
    let mut rng = 7;
    let rocks: std::vec::Vec<usize> = (0..20)
        .map(|_| {
            Board::random(&mut rng)
                .0
                .iter()
                .filter(|s| **s == Square::Rock)
                .count()
        })
        .collect();
    assert!(rocks.iter().all(|n| ROCKS.contains(n)), "{rocks:?}");
    assert!(rocks.contains(ROCKS.start()) && rocks.contains(ROCKS.end()));
}

/// New cards: the kind's arrows, some with one moved, as many as
/// ever. An opponent's: the better they are, the higher its level and
/// the more arrows; a blocker stays one. Levels by experience add
/// strength, to 15.
#[test]
fn cards_of_their_own() {
    let slime = crate::assets::CARD_IDS
        .iter()
        .position(|&c| c == "slime-card")
        .unwrap();
    let plain = Card::plain(slime);
    let mut rng = 3;
    let new: std::vec::Vec<Card> = (0..40).map(|_| Card::new(slime, &mut rng)).collect();
    assert!(
        new.iter()
            .all(|c| c.arrows.count_ones() == plain.arrows.count_ones() && c.exp == 0)
    );
    assert!(new.contains(&plain) && new.iter().any(|c| c.arrows != plain.arrows));
    for skill in 0..=3u8 {
        let theirs: std::vec::Vec<Card> = (0..40)
            .map(|_| Card::theirs(slime, skill, &mut rng))
            .collect();
        let levels = theirs.iter().map(Card::level);
        let (low, high) = (levels.clone().min().unwrap(), levels.max().unwrap());
        assert_eq!(
            (low, high),
            (skill.saturating_sub(1), skill),
            "skill {skill}"
        );
        let most = theirs.iter().map(|c| c.arrows.count_ones()).max().unwrap();
        let extra = u32::from(skill.saturating_sub(1));
        assert_eq!(most, plain.arrows.count_ones() + extra, "skill {skill}");
    }
    let zero = crate::assets::CARD_IDS
        .iter()
        .position(|&c| c == "zero-card")
        .unwrap();
    assert!(Card::theirs(zero, 3, &mut rng).blocks());
    let at = |exp| Card { exp, ..plain };
    let levels: std::vec::Vec<u8> = [0, 15, 16, 47, 48, 96, 255].map(|e| at(e).level()).to_vec();
    assert_eq!(levels, [0, 0, 1, 1, 2, 3, 3]);
    assert_eq!(at(LEVELS[2]).strength(), CARDS[slime].strength + 3);
    let strongest = (0..CARD_COUNT).max_by_key(|&c| CARDS[c].strength).unwrap();
    assert!(
        Card {
            exp: LEVELS[2],
            ..Card::plain(strongest)
        }
        .strength()
            <= 15
    );
}

/// The player's cards of a kind, best first: by level, then arrows;
/// the worst is what goes when one's given.
#[test]
fn best_first() {
    let plain = Card::plain(1);
    let (two, more, best) = (
        Card {
            exp: LEVELS[1],
            ..plain
        },
        Card {
            arrows: 0xff,
            ..plain
        },
        Card {
            exp: LEVELS[2],
            ..plain
        },
    );
    let mut cards = Collection::default();
    for card in [plain, two, Card::plain(2), more, best] {
        cards.add(card);
    }
    let order: std::vec::Vec<Card> = cards
        .of(1)
        .iter()
        .map(|&i| cards.all[usize::from(i)])
        .collect();
    assert_eq!(order, [best, two, more, plain]);
    assert_eq!(cards.best(1), Some(best));
    assert_eq!(cards.take_worst(1), Some(plain));
    assert_eq!((cards.count(1), cards.count(2), cards.total()), (3, 1, 4));
}

#[test]
fn opponents_take_what_they_can() {
    let mut board = Board::new(&[]);
    board.place(card(Side::You, 9, &[]), sq(0, 0));
    board.place(card(Side::You, 9, &[]), sq(2, 0));
    // Only a card in (1,0) pointing both ways takes both.
    let hand = [
        card(Side::Them, 1, &["w", "e"]),
        card(Side::Them, 1, &["s"]),
    ];
    for skill in [2, 3] {
        let mut rng = 12345;
        assert_eq!(
            choose(&board, &hand, &[], skill, false, &mut rng),
            (0, sq(1, 0)),
            "skill {skill}"
        );
    }
    // At random, anything goes, but always a free square.
    let mut rng = 99;
    for _ in 0..20 {
        let (i, at) = choose(&board, &hand, &[], 0, false, &mut rng);
        assert!(i < hand.len() && board.0[at] == Square::Empty);
    }
}

#[test]
fn sharp_ones_keep_their_cards_covered() {
    // Nothing to take: a card pointing every way is safest anywhere, but
    // one pointing one way is safest in a corner, facing out.
    let board = Board::new(&[]);
    let hand = [card(Side::Them, 1, &["n", "w", "nw"])];
    let mut rng = 1;
    let (_, at) = choose(&board, &hand, &[], 3, false, &mut rng);
    assert_eq!(at, sq(3, 3), "away from where it points");
}

/// A card of a kind for `side`.
fn unique(side: Side, strength: u8, arrows: &[&str]) -> Placed {
    let kind = crate::assets::CARDS.iter().position(|c| c.unique).unwrap();
    Placed {
        card: kind as u8,
        ..card(side, strength, arrows)
    }
}

#[test]
fn cards_of_a_kind_wait_for_the_players_last_card() {
    let board = Board::new(&[]);
    let hand = [
        unique(Side::Them, 9, &["n", "e", "s", "w"]),
        card(Side::Them, 1, &[]),
        card(Side::Them, 1, &[]),
    ];
    let yours = [card(Side::You, 1, &[]); 3];
    let (mut at_random, mut unwary) = (false, false);
    for seed in 1..50 {
        let mut rng = seed;
        for skill in 1..=3 {
            assert_ne!(
                choose(&board, &hand, &yours, skill, true, &mut rng).0,
                0,
                "too early"
            );
            assert_eq!(
                choose(&board, &hand, &yours[..1], skill, true, &mut rng).0,
                0,
                "too late"
            );
        }
        at_random |= choose(&board, &hand, &yours, 0, true, &mut rng).0 == 0;
        unwary |= choose(&board, &hand, &yours, 3, false, &mut rng).0 == 0;
    }
    assert!(at_random, "skill 0 plays anything");
    assert!(unwary, "against a weaker hand, anything goes");
}

#[test]
fn a_card_of_a_kind_is_taken_back_first() {
    let mut board = Board::new(&[]);
    // Theirs, taken by the player; and two of the player's to take.
    let kind = unique(Side::Them, 1, &[]);
    board.0[sq(0, 0)] = Square::Card(Placed {
        side: Side::You,
        ..kind
    });
    board.place(card(Side::You, 1, &[]), sq(3, 1));
    board.place(card(Side::You, 1, &[]), sq(3, 3));
    let hand = [
        card(Side::Them, 1, &["w"]),
        card(Side::Them, 1, &["n", "s"]),
    ];
    for seed in 1..20 {
        let mut rng = seed;
        let (i, at) = choose(&board, &hand, &[], 2, true, &mut rng);
        let mut after = board.clone();
        after.place(hand[i], at);
        assert_eq!(
            after.card(sq(0, 0)).unwrap().side,
            Side::Them,
            "not taken back"
        );
    }
    // Just any card: the two of the player's instead.
    board.0[sq(0, 0)] = Square::Card(card(Side::You, 1, &[]));
    let mut rng = 1;
    assert_eq!(
        choose(&board, &hand, &[], 2, false, &mut rng),
        (1, sq(3, 2))
    );
}

#[test]
fn the_sharpest_look_at_the_answer() {
    // Four squares left, as open as each other, but next to the top
    // left corner the player's card can take it.
    let free = [sq(0, 0), sq(1, 0), sq(3, 2), sq(3, 3)];
    let rocks: heapless::Vec<usize, SQUARES> =
        (0..SQUARES).filter(|at| !free.contains(at)).collect();
    let board = Board::new(&rocks);
    let hand = [card(Side::Them, 1, &[])];
    let yours = [card(Side::You, 1, &["w"])];
    let (mut careless, mut unwary) = (false, false);
    for seed in 1..40 {
        let mut rng = seed;
        let (_, at) = choose(&board, &hand, &yours, 3, true, &mut rng);
        assert_ne!(at, sq(0, 0), "where the player takes it");
        careless |= choose(&board, &hand, &yours, 2, true, &mut rng).1 == sq(0, 0);
        unwary |= choose(&board, &hand, &yours, 3, false, &mut rng).1 == sq(0, 0);
    }
    assert!(careless, "skill 2 doesn't look ahead");
    assert!(unwary, "nor does 3 against a weaker hand");
}

/// No picture touches the strength: a white eye beside it would make a 5
/// a -5.
#[test]
fn a_strength_stands_clear_of_the_picture() {
    use crate::shots::Screen;
    const SIZE: i32 = 18;
    for card in 0..crate::assets::CARD_COUNT {
        let mut screen = Screen(std::vec![INK; 240 * 240]);
        let face = Placed::of(card, Side::You);
        draw_face(&mut screen, face, Point::zero(), SIZE as u32).unwrap();
        let left = SIZE - 1 - 7;
        for (x, y) in [left - 1, left - 2]
            .into_iter()
            .flat_map(|x| (8..13).map(move |y| (x, y)))
        {
            assert_eq!(screen.0[(y * 240 + x) as usize], INK, "card {card}");
        }
    }
}
