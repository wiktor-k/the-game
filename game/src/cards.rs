//! The card game: cards with arrows and a strength, played on a 4×4 board.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    assets::{CARD_COUNT, CARDS, Sheet},
    npc::roll,
    ui,
};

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
    /// One of a kind: opponents don't play it once the player has one.
    pub unique: bool,
    /// The two items it's redeemed for (Card★), indices into `ITEMS`.
    pub becomes: [u16; 2],
    /// What Call brings with it, if it can.
    pub calls: Option<&'static Calls>,
}

/// Who comes when a card's called.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calls {
    /// Index into `MONSTERS`.
    pub monster: u16,
    /// The skills it knows, indices into `SKILLS`.
    pub skills: &'static [u16],
    /// Whether its plain attack heals it by half of what it does.
    pub drains: bool,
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
/// Strengths 0 to 15 in hex, 3×5 pixels a row each, bits left to right.
const DIGITS: [[u8; 5]; 16] = [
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
    [2, 5, 7, 5, 5],
    [6, 5, 6, 5, 6],
    [3, 4, 4, 4, 3],
    [6, 5, 5, 5, 6],
    [7, 4, 6, 4, 7],
    [7, 4, 6, 4, 4],
];

/// A card's face, `size` square with its top left at `at`: the picture on
/// its side's colour, an arrow on the edge or corner for each way it
/// points, its strength bottom right, and a pip for each level beside it.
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
    // A blocker is no one's: half each side's colour, split corner to
    // corner.
    if card.blocks() {
        d.fill_solid(&area.offset(-1), YOURS)?;
        for y in 1..size as i32 - 1 {
            let from = size as i32 - 1 - y;
            let row = Rectangle::new(at + Point::new(from, y), Size::new(y as u32, 1));
            d.fill_solid(&row, THEIRS)?;
        }
    }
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
    // Clear of the arrows on the right and bottom; its level a gold pip
    // each, left of it, from the bottom up.
    let digit = at + Point::new(last - 7, last - 9);
    let level = card.level() as i32;
    d.fill_solid(
        &Rectangle::new(digit - Point::new(1, 1), Size::new(5, 7)),
        INK,
    )?;
    // Behind the pips, as high as they go.
    if level > 0 {
        let top = digit + Point::new(-3, 5 - 2 * level);
        d.fill_solid(
            &Rectangle::new(top, Size::new(2, 2 * level as u32 + 1)),
            INK,
        )?;
    }
    for k in 0..level {
        let pip = digit + Point::new(-2, 4 - 2 * k);
        d.draw_iter([Pixel(pip, GOLD)])?;
    }
    let rows = DIGITS[usize::from(card.strength & 15)];
    for (y, bits) in rows.into_iter().enumerate() {
        for x in (0..3).filter(|x| bits & 4 >> x != 0) {
            d.draw_iter([Pixel(digit + Point::new(x, y as i32), ui::WHITE)])?;
        }
    }
    Ok(())
}

/// A square for card `card`, not found yet: its picture a silhouette.
pub fn draw_unknown<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    card: usize,
    at: Point,
    size: u32,
) -> Result<(), D::Error> {
    let area = Rectangle::new(at, Size::new(size, size));
    d.fill_solid(&area, INK)?;
    d.fill_solid(&area.offset(-1), UNKNOWN)?;
    let off = (size as i32 - 16) / 2;
    let shadow = &mut crate::scaled::Dim { inner: d, light: 0 };
    let sprite = crate::assets::CARDS[card].sprite;
    sprite.draw_tile(shadow, (0, 0), at + Point::new(off, off))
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
/// Squares blocked by rocks, somewhere else each game: two or three.
pub const ROCKS: core::ops::RangeInclusive<usize> = 2..=3;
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

/// Experience a card needs for each level: a game it's in, and each card
/// it turns over, a point. A level is a point more strength, to 15.
pub const LEVELS: [u8; 3] = [16, 48, 96];
/// The most cards the player keeps.
pub const MAX_CARDS: usize = 250;

/// A card of the player's, or an opponent's: which, the ways it points,
/// its own (see [`Card::new`]), and its experience.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Card {
    /// Index into `CARDS`.
    pub card: u8,
    pub arrows: u8,
    pub exp: u8,
}

impl Card {
    /// As `cards.lisp` has it.
    pub fn plain(card: usize) -> Card {
        Card {
            card: card as u8,
            arrows: CARDS[card].arrows,
            exp: 0,
        }
    }

    /// A new one, found or won: one time in two an arrow is moved to a way
    /// it doesn't point.
    pub fn new(card: usize, rng: &mut u32) -> Card {
        let mut new = Card::plain(card);
        if roll(rng).is_multiple_of(2) {
            new.arrows = moved(new.arrows, rng);
        }
        new
    }

    /// One an opponent at `skill` plays, the better they are the better it
    /// is: a level for each skill past the first, maybe one more, and from
    /// skill 2 maybe an arrow more, at 3 maybe two.
    pub fn theirs(card: usize, skill: Skill, rng: &mut u32) -> Card {
        let mut theirs = Card::new(card, rng);
        if theirs.blocks() || skill == 0 {
            return theirs;
        }
        let level = usize::from(skill - 1) + roll(rng) as usize % 2;
        theirs.exp = match level.min(LEVELS.len()) {
            0 => 0,
            level => LEVELS[level - 1],
        };
        for _ in 1..skill {
            if roll(rng).is_multiple_of(2) {
                theirs.arrows = added(theirs.arrows, rng);
            }
        }
        theirs
    }

    /// A blocker: its kind has strength 0 and no arrows.
    pub fn blocks(&self) -> bool {
        let def = &CARDS[usize::from(self.card)];
        def.strength == 0 && def.arrows == 0
    }

    pub fn level(&self) -> u8 {
        LEVELS.iter().filter(|&&exp| self.exp >= exp).count() as u8
    }

    /// Its kind's, a point more a level, to 15; a blocker's stays 0.
    pub fn strength(&self) -> u8 {
        match self.blocks() {
            true => 0,
            false => (CARDS[usize::from(self.card)].strength + self.level()).min(15),
        }
    }

    /// How it ranks among its kind: by level, then by arrows.
    pub fn rank(&self) -> (u8, u32) {
        (self.level(), self.arrows.count_ones())
    }

    /// In a hand, `side`'s; `id` its place among the player's cards, see
    /// [`Placed::id`].
    pub fn placed(&self, side: Side, id: u8) -> Placed {
        Placed {
            card: self.card,
            side,
            owner: side,
            strength: self.strength(),
            arrows: self.arrows,
            exp: self.exp,
            id,
        }
    }
}

/// `arrows` with one moved to a way it doesn't point, at random; as they
/// are if all or none point.
fn moved(arrows: u8, rng: &mut u32) -> u8 {
    match arrows {
        0 | 0xff => arrows,
        _ => added(arrows & !nth_bit(arrows, roll(rng)), rng),
    }
}

/// `arrows` and one more, a way it doesn't point, at random.
fn added(arrows: u8, rng: &mut u32) -> u8 {
    match arrows {
        0xff => arrows,
        _ => arrows | nth_bit(!arrows, roll(rng)),
    }
}

/// Of the bits set in `bits`, the `n`th, counting round: as a mask.
fn nth_bit(bits: u8, n: u32) -> u8 {
    let set = (0..8).filter(|b| bits & 1 << b != 0);
    let count = set.clone().count().max(1);
    set.map(|b| 1u8 << b).nth(n as usize % count).unwrap_or(0)
}

/// The player's cards, each its own; and whether one came with no room
/// left for it, to trap (see [`Collection::add`]).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Collection(pub heapless::Vec<Card, MAX_CARDS>, pub bool);

impl Collection {
    /// How many of `card` there are.
    pub fn count(&self, card: usize) -> u8 {
        let n = self
            .0
            .iter()
            .filter(|c| usize::from(c.card) == card)
            .count();
        n.min(usize::from(u8::MAX)) as u8
    }

    /// How many of each kind there are.
    pub fn counts(&self) -> [u8; CARD_COUNT] {
        let mut counts = [0u8; CARD_COUNT];
        for c in &self.0 {
            let n = &mut counts[usize::from(c.card)];
            *n = n.saturating_add(1);
        }
        counts
    }

    pub fn total(&self) -> usize {
        self.0.len()
    }

    /// Adds `card`; with no room for more, it's lost, noted in `.1` for
    /// the game to trap.
    pub fn add(&mut self, card: Card) {
        if self.0.push(card).is_err() {
            self.1 = true;
        }
    }

    /// Takes away the one at `i`, the others keeping their order.
    pub fn remove(&mut self, i: usize) -> Card {
        self.0.remove(i)
    }

    /// Where the ones of `card` are, best first: by level, then arrows.
    pub fn of(&self, card: usize) -> heapless::Vec<u8, MAX_CARDS> {
        let mut found: heapless::Vec<u8, MAX_CARDS> = (0..self.0.len())
            .filter(|&i| usize::from(self.0[i].card) == card)
            .map(|i| i as u8)
            .collect();
        found.sort_unstable_by_key(|&i| (core::cmp::Reverse(self.0[usize::from(i)].rank()), i));
        found
    }

    /// The best of `card`, as [`Collection::of`] has them, if any.
    pub fn best(&self, card: usize) -> Option<Card> {
        self.of(card).first().map(|&i| self.0[usize::from(i)])
    }

    /// Takes away the worst of `card`, when giving one: the last as
    /// [`Collection::of`] has them.
    pub fn take_worst(&mut self, card: usize) -> Option<Card> {
        let worst = *self.of(card).last()?;
        Some(self.remove(usize::from(worst)))
    }
}

#[cfg(test)]
impl Collection {
    /// `n` of `card`, as they come, and no others of it.
    pub fn set(&mut self, card: usize, n: u8) {
        self.0.retain(|c| usize::from(c.card) != card);
        for _ in 0..n {
            self.add(Card::plain(card));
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
    /// Its experience, kept when it changes hands.
    pub exp: u8,
    /// One of the player's: its place in their [`Collection`], else
    /// [`Placed::NONE`].
    pub id: u8,
}

impl Placed {
    /// Not one of the player's cards.
    pub const NONE: u8 = u8::MAX;

    /// As `cards.lisp` has it.
    pub fn of(card: usize, side: Side) -> Placed {
        Card::plain(card).placed(side, Placed::NONE)
    }

    /// The card itself, its arrows and experience, to keep.
    pub fn kept(&self) -> Card {
        Card {
            card: self.card,
            arrows: self.arrows,
            exp: self.exp,
        }
    }

    pub fn level(&self) -> u8 {
        self.kept().level()
    }

    fn points(&self, dir: usize) -> bool {
        self.arrows & 1 << dir != 0
    }

    /// A blocker: strength 0 and no arrows. On the board it's like a rock:
    /// no one's, never flipped; only a perfect game takes it.
    pub fn blocks(&self) -> bool {
        self.strength == 0 && self.arrows == 0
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

    /// An empty board with `ROCKS` rocks at random, as many as chance has
    /// it.
    pub fn random(rng: &mut u32) -> Board {
        let (fewest, most) = (*ROCKS.start(), *ROCKS.end());
        let count = fewest + crate::npc::roll(rng) as usize % (most - fewest + 1);
        let mut rocks = heapless::Vec::<usize, { *ROCKS.end() }>::new();
        while rocks.len() < count {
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

    /// How many cards on the board are `side`'s, blockers aside.
    pub fn count(&self, side: Side) -> usize {
        let theirs = |s: &Square| matches!(s, Square::Card(p) if p.side == side && !p.blocks());
        self.0.iter().filter(|s| theirs(s)).count()
    }

    pub fn card(&self, at: usize) -> Option<Placed> {
        match self.0[at] {
            Square::Card(p) => Some(p),
            _ => None,
        }
    }

    /// Turns the card at `at` over to `to`, noting it in `events` if it
    /// wasn't `to`'s; never a blocker.
    pub fn flip(&mut self, at: usize, to: Side, events: &mut Events) {
        if let Square::Card(p) = &mut self.0[at]
            && p.side != to
            && !p.blocks()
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
            board
                .card(n)
                .filter(|p| p.side != side && !p.blocks())
                .map(|p| (n, p))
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
        (0..SQUARES)
            .filter(|&at| self.card(at).is_some_and(|p| p.side == side && !p.blocks()))
            .map(|at| self.exposed_at(at))
            .sum()
    }

    /// The empty squares next to the card at `at` it doesn't point at.
    fn exposed_at(&self, at: usize) -> usize {
        let Some(p) = self.card(at) else {
            return 0;
        };
        (0..8)
            .filter(|&d| !p.points(d))
            .filter(|&d| neighbor(at, d).is_some_and(|m| self.0[m] == Square::Empty))
            .count()
    }
}

/// How well an opponent plays, 0 to 3: at random; mostly the move that
/// flips the most; always that; that, and not leaving its cards open.
///
/// In an open game, against a hand stronger than its own, or at 3 any, it's
/// wary: from 1 up it guards its cards that are one of a kind, playing them
/// when the player has one card left to answer with (its last or second to
/// last), where they're hard to take, and taking them back before anything
/// else; at 3 it also weighs the player's best answer to each move.
pub type Skill = u8;

/// What losing a card of a kind costs, in cards' worth (eights).
const GUARD: i32 = 4 * 8;

/// How good `board` is for `side`, the higher the better.
fn worth(board: &Board, side: Side, skill: Skill, wary: bool) -> i32 {
    let mut worth = (board.count(side) as i32 - board.count(side.other()) as i32) * 8;
    if skill >= 3 {
        worth -= board.exposed(side) as i32;
    }
    if wary && skill >= 1 {
        for at in 0..SQUARES {
            let Some(p) = board.card(at) else {
                continue;
            };
            if p.owner == side && crate::assets::CARDS[usize::from(p.card)].unique {
                worth -= match p.side == side {
                    true => board.exposed_at(at) as i32 * 2,
                    false => GUARD,
                };
            }
        }
    }
    worth
}

/// The move the side of `hand` makes, `yours` being the other side's hand:
/// which card, and where; `wary` against a stronger hand (see [`Skill`]).
pub fn choose(
    board: &Board,
    hand: &[Placed],
    yours: &[Placed],
    skill: Skill,
    wary: bool,
    rng: &mut u32,
) -> (usize, usize) {
    let unique = |p: &Placed| crate::assets::CARDS[usize::from(p.card)].unique;
    // With cards of a kind and others in hand, those of a kind wait until
    // the player has one card left, then they go first.
    let mixed = hand.iter().any(unique) && !hand.iter().all(unique);
    let held = |p: &Placed| wary && skill >= 1 && mixed && unique(p) == (yours.len() > 1);
    let mut moves = heapless::Vec::<(usize, usize, i32), { HAND * SQUARES }>::new();
    for (i, card) in hand.iter().enumerate().filter(|(_, p)| !held(p)) {
        for at in board.empty() {
            let mut after = board.clone();
            after.place(*card, at);
            let side = card.side;
            // The player's best answer, the worst for this side.
            let answer = |after: &Board| {
                let mut worst = None;
                for reply in yours {
                    for at in after.empty() {
                        let mut next = after.clone();
                        next.place(*reply, at);
                        let w = worth(&next, side, skill, wary);
                        worst = Some(worst.map_or(w, |v: i32| v.min(w)));
                    }
                }
                worst
            };
            let value = match (skill, wary) {
                (3, true) => answer(&after).unwrap_or_else(|| worth(&after, side, skill, wary)),
                _ => worth(&after, side, skill, wary),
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
        let levels: std::vec::Vec<u8> =
            [0, 15, 16, 47, 48, 96, 255].map(|e| at(e).level()).to_vec();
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
            .map(|&i| cards.0[usize::from(i)])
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
}
