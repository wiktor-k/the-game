//! The card game: cards with arrows and a strength, played on a 4×4 board.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{assets::Sheet, ui};

/// A card, from `cards.lisp`.
pub struct CardDef {
    pub name: &'static str,
    /// Its picture: the first frame of a character's or monster's sprite.
    pub sprite: &'static Sheet,
    /// 1 to 9: who wins when two cards point at each other.
    pub strength: u8,
    /// Which ways it points, a bit each, clockwise from up.
    pub arrows: u8,
    pub about: &'static str,
}

pub const INK: Rgb565 = Rgb565::new(2, 4, 3);
const GOLD: Rgb565 = Rgb565::new(31, 52, 8);
/// Behind a card's picture, by whose it is.
pub const YOURS: Rgb565 = Rgb565::new(8, 26, 28);
pub const THEIRS: Rgb565 = Rgb565::new(20, 10, 6);
/// A square with a card not found yet.
const UNKNOWN: Rgb565 = Rgb565::new(4, 8, 8);

/// An arrow on a card's edge, pointing up, its tip a pixel over the edge:
/// rows from the tip, `#` ink and `o` gold.
const EDGE: [&str; 5] = ["...#...", "..#o#..", ".#ooo#.", "#ooooo#", "#######"];
/// An arrow in a card's top left corner.
const CORNER: [&str; 5] = ["#####", "#oo#.", "#o#..", "##...", "#...."];
/// Digits, 3×5.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 3, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 2, 2, 2],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// A card's face, `size` square with its top left at `at`: the picture on
/// its side's colour, an arrow on the edge or corner for each way it
/// points, its strength bottom right.
pub fn draw_face<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: Placed,
    at: Point,
    size: u32,
) -> Result<(), D::Error> {
    let area = Rectangle::new(at, Size::new(size, size));
    d.fill_solid(&area, INK)?;
    let fill = if card.side == Side::You {
        YOURS
    } else {
        THEIRS
    };
    d.fill_solid(&area.offset(-1), fill)?;
    let off = (size as i32 - 16) / 2;
    let def = &crate::assets::CARDS[usize::from(card.card)];
    def.sprite.draw_tile(d, (0, 0), at + Point::new(off, off))?;
    let last = size as i32 - 1;
    let mid = last / 2;
    for dir in (0..8).filter(|&dir| card.points(dir)) {
        let rows = if dir % 2 == 0 { EDGE } else { CORNER };
        for (r, row) in rows.iter().enumerate() {
            for (c, pixel) in row.bytes().enumerate() {
                let color = match pixel {
                    b'#' => INK,
                    b'o' => GOLD,
                    _ => continue,
                };
                // The template's (column, row) on the card, turned.
                let (c, r) = (c as i32, r as i32);
                let (x, y) = match dir {
                    0 => (mid - 3 + c, r - 1),
                    2 => (last + 1 - r, mid - 3 + c),
                    4 => (mid - 3 + c, last + 1 - r),
                    6 => (r - 1, mid - 3 + c),
                    7 => (c, r),
                    1 => (last - c, r),
                    3 => (last - c, last - r),
                    _ => (c, last - r),
                };
                d.draw_iter([Pixel(at + Point::new(x, y), color)])?;
            }
        }
    }
    // Clear of the arrows on the right and bottom.
    let digit = at + Point::new(last - 7, last - 9);
    d.fill_solid(
        &Rectangle::new(digit - Point::new(1, 1), Size::new(5, 7)),
        INK,
    )?;
    let rows = DIGITS[usize::from(card.strength % 10)];
    for (y, bits) in rows.into_iter().enumerate() {
        for x in (0..3).filter(|x| bits & 4 >> x != 0) {
            d.draw_iter([Pixel(digit + Point::new(x, y as i32), ui::WHITE)])?;
        }
    }
    Ok(())
}

/// A card as small as an item's icon, 16×16 at `at`: just its picture on
/// the player's colour.
pub fn draw_small<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: usize,
    at: Point,
) -> Result<(), D::Error> {
    let area = Rectangle::new(at, Size::new(16, 16));
    d.fill_solid(&area, INK)?;
    d.fill_solid(&area.offset(-1), YOURS)?;
    crate::assets::CARDS[card].sprite.draw_tile(d, (0, 0), at)
}

/// A square for a card not found yet, with a "?".
pub fn draw_unknown<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    size: u32,
) -> Result<(), D::Error> {
    let area = Rectangle::new(at, Size::new(size, size));
    d.fill_solid(&area, INK)?;
    d.fill_solid(&area.offset(-1), UNKNOWN)?;
    let c = ui::CHAR;
    let middle = at + Point::new((size - c.width) as i32 / 2, (size - c.height) as i32 / 2);
    ui::text(d, "?", middle, ui::GREY)
}

/// A face down card's back, `size` square.
pub fn draw_back<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    size: Size,
) -> Result<(), D::Error> {
    let area = Rectangle::new(at, size);
    d.fill_solid(&area, INK)?;
    d.fill_solid(&area.offset(-1), THEIRS)?;
    let stripe = Rgb565::new(14, 6, 4);
    for y in (2..size.height as i32 - 2).step_by(3) {
        let line = Rectangle::new(at + Point::new(2, y), Size::new(size.width - 4, 1));
        d.fill_solid(&line, stripe)?;
    }
    let middle = area.center();
    d.fill_solid(&Rectangle::with_center(middle, Size::new(5, 5)), INK)?;
    d.fill_solid(&Rectangle::with_center(middle, Size::new(3, 3)), GOLD)
}

/// The board's side, in squares.
pub const SIDE: usize = 4;
pub const SQUARES: usize = SIDE * SIDE;
/// Cards in a hand.
pub const HAND: usize = 5;
/// Squares blocked by rocks, somewhere else each game.
pub const ROCKS: usize = 2;
/// Arrows, clockwise from up, as (column, row) steps; bit `i` of a card's
/// arrows is `DIRS[i]`.
const DIRS: [(i32, i32); 8] = [
    (0, -1),
    (1, -1),
    (1, 0),
    (1, 1),
    (0, 1),
    (-1, 1),
    (-1, 0),
    (-1, -1),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    You,
    Them,
}

impl Side {
    pub fn other(self) -> Side {
        match self {
            Side::You => Side::Them,
            Side::Them => Side::You,
        }
    }
}

/// A card on the board, or in a hand: whose, and what it does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Placed {
    /// Index into `CARDS`.
    pub card: u8,
    /// Whose it is now, and whose hand it came from.
    pub side: Side,
    pub owner: Side,
    pub strength: u8,
    pub arrows: u8,
}

impl Placed {
    pub fn of(card: usize, side: Side) -> Placed {
        let def = &crate::assets::CARDS[card];
        Placed {
            card: card as u8,
            side,
            owner: side,
            strength: def.strength,
            arrows: def.arrows,
        }
    }

    fn points(&self, dir: usize) -> bool {
        self.arrows & 1 << dir != 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Square {
    Empty,
    Rock,
    Card(Placed),
}

/// What placing a card did, in order, to show one by one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// The card just placed fought the one at `at`, and won or lost.
    Fight { at: usize, won: bool },
    /// The card at `at` changed sides.
    Flip(usize),
}

pub type Events = heapless::Vec<Event, 24>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Board(pub [Square; SQUARES]);

/// The square a step `dir` from `at`, if on the board.
fn neighbor(at: usize, dir: usize) -> Option<usize> {
    let (dx, dy) = DIRS[dir];
    let x = (at % SIDE) as i32 + dx;
    let y = (at / SIDE) as i32 + dy;
    let on = (0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y);
    on.then(|| y as usize * SIDE + x as usize)
}

impl Board {
    /// An empty board with rocks at `rocks`.
    pub fn new(rocks: &[usize]) -> Board {
        let mut squares = [Square::Empty; SQUARES];
        for &at in rocks {
            squares[at] = Square::Rock;
        }
        Board(squares)
    }

    /// An empty board with `ROCKS` rocks at random.
    pub fn random(rng: &mut u32) -> Board {
        let mut rocks = heapless::Vec::<usize, ROCKS>::new();
        while !rocks.is_full() {
            let at = crate::npc::roll(rng) as usize % SQUARES;
            if !rocks.contains(&at) {
                let _ = rocks.push(at);
            }
        }
        Board::new(&rocks)
    }

    pub fn empty(&self) -> impl Iterator<Item = usize> + '_ {
        (0..SQUARES).filter(|&at| self.0[at] == Square::Empty)
    }

    /// How many cards on the board are `side`'s.
    pub fn count(&self, side: Side) -> usize {
        let theirs = |s: &Square| matches!(s, Square::Card(p) if p.side == side);
        self.0.iter().filter(|s| theirs(s)).count()
    }

    pub fn card(&self, at: usize) -> Option<Placed> {
        match self.0[at] {
            Square::Card(p) => Some(p),
            _ => None,
        }
    }

    /// Turns the card at `at` over to `to`, noting it in `events` if it
    /// wasn't `to`'s.
    pub fn flip(&mut self, at: usize, to: Side, events: &mut Events) {
        if let Square::Card(p) = &mut self.0[at]
            && p.side != to
        {
            p.side = to;
            let _ = events.push(Event::Flip(at));
        }
    }

    /// Places `card` at `at`, an empty square. Each enemy card it points at
    /// is fought if it points back, else flipped. A fight goes to the
    /// stronger, the defender on a tie; the loser flips, and so do the cards
    /// of its side it points at: a combo. A card that loses a fight fights
    /// no more and takes nothing.
    pub fn place(&mut self, card: Placed, at: usize) -> Events {
        let mut events = Events::new();
        self.0[at] = Square::Card(card);
        let side = card.side;
        let foes = |board: &Board, dir: usize| {
            let n = neighbor(at, dir)?;
            board.card(n).filter(|p| p.side != side).map(|p| (n, p))
        };
        // Those that point back fight first, clockwise from up.
        for dir in (0..8).filter(|&d| card.points(d)) {
            let Some((n, foe)) = foes(self, dir) else {
                continue;
            };
            if !foe.points((dir + 4) % 8) {
                continue;
            }
            let won = card.strength > foe.strength;
            let _ = events.push(Event::Fight { at: n, won });
            let (loser, winner) = if won { (n, side) } else { (at, side.other()) };
            self.flip(loser, winner, &mut events);
            self.combo(loser, winner, &mut events);
            if !won {
                return events;
            }
        }
        // Then those that don't, taken.
        for dir in (0..8).filter(|&d| card.points(d)) {
            if let Some((n, _)) = foes(self, dir) {
                self.flip(n, side, &mut events);
            }
        }
        events
    }

    /// The card at `at` lost to `winner`: the cards it points at that were
    /// on its side go over too.
    fn combo(&mut self, at: usize, winner: Side, events: &mut Events) {
        let Some(loser) = self.card(at) else {
            return;
        };
        for dir in (0..8).filter(|&d| loser.points(d)) {
            if let Some(n) = neighbor(at, dir)
                && self.card(n).is_some_and(|p| p.side != winner)
            {
                self.flip(n, winner, events);
            }
        }
    }

    /// Of `side`'s own cards, how many an enemy could take without a fight:
    /// for each, the empty squares next to it it doesn't point at.
    fn exposed(&self, side: Side) -> usize {
        let mut n = 0;
        for at in 0..SQUARES {
            if let Some(p) = self.card(at).filter(|p| p.side == side) {
                n += (0..8)
                    .filter(|&d| !p.points(d))
                    .filter(|&d| neighbor(at, d).is_some_and(|m| self.0[m] == Square::Empty))
                    .count();
            }
        }
        n
    }
}

/// How well an opponent plays, 0 to 3: at random; mostly the move that
/// flips the most; always that; that, and not leaving its cards open.
pub type Skill = u8;

/// The move `side` makes with `hand`: which card, and where.
pub fn choose(board: &Board, hand: &[Placed], skill: Skill, rng: &mut u32) -> (usize, usize) {
    let mut moves = heapless::Vec::<(usize, usize, i32), { HAND * SQUARES }>::new();
    for (i, card) in hand.iter().enumerate() {
        for at in board.empty() {
            let mut after = board.clone();
            after.place(*card, at);
            let side = card.side;
            let gain = after.count(side) as i32 - after.count(side.other()) as i32;
            let value = match skill {
                3 => gain * 8 - after.exposed(side) as i32,
                _ => gain,
            };
            let _ = moves.push((i, at, value));
        }
    }
    let careless = skill == 0 || (skill == 1 && crate::npc::roll(rng).is_multiple_of(3));
    let best = moves.iter().map(|m| m.2).max().unwrap_or(0);
    let pool: heapless::Vec<(usize, usize, i32), { HAND * SQUARES }> = moves
        .iter()
        .copied()
        .filter(|m| careless || m.2 == best)
        .collect();
    let pick = pool[crate::npc::roll(rng) as usize % pool.len().max(1)];
    (pick.0, pick.1)
}

#[cfg(test)]
mod tests {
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
        }
    }

    fn side(board: &Board, at: usize) -> Option<Side> {
        board.card(at).map(|p| p.side)
    }

    /// Squares by (column, row).
    fn sq(x: usize, y: usize) -> usize {
        y * SIDE + x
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
        let mut rng = 7;
        let board = Board::random(&mut rng);
        assert_eq!(
            board.0.iter().filter(|s| **s == Square::Rock).count(),
            ROCKS
        );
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
                choose(&board, &hand, skill, &mut rng),
                (0, sq(1, 0)),
                "skill {skill}"
            );
        }
        // At random, anything goes, but always a free square.
        let mut rng = 99;
        for _ in 0..20 {
            let (i, at) = choose(&board, &hand, 0, &mut rng);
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
        let (_, at) = choose(&board, &hand, 3, &mut rng);
        assert_eq!(at, sq(3, 3), "away from where it points");
    }
}
