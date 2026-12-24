//! A game of cards against someone, started by a script: picking a hand
//! from the Cards, then taking turns placing cards on the board, their
//! hand face down on top and the player's below, the score beside the
//! board. Then, unless it's friendly, the winner takes one of the loser's
//! cards it flipped: all of them after a perfect game, every card the
//! winner's.

use core::fmt::Write;

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Rectangle},
};

use crate::{
    Buttons,
    assets::{CARDS, ROCK, Sfx},
    cards::{
        self, Board, Card, Collection, Event, Events, HAND, MAX_CARDS, Placed, SIDE, SQUARES, Side,
        Skill, Square,
    },
    case::{self, Grid},
    menu::divider,
    npc::roll,
    scaled::Dim,
    ui::{self, CHAR, GREY, WHITE},
};

/// How long each flip is shown, in ticks; a fight's message; the opponent
/// thinking; who goes first.
const STEP: u16 = 15;
const FIGHT: u16 = 45;
const THINK: u16 = 30;
const FIRST: u16 = 75;

/// The board: a square's size and the top left corner.
const CELL: i32 = 20;
const BOARD: Point = Point::new(20, 20);
/// Cards in the player's hand, and the backs of theirs.
use crate::case::HELD;
const BACK: u32 = 16;

/// How far the card being played is lifted out of the hand, and its shadow.
const LIFT: i32 = 6;
const SHADOW: Rgb565 = Rgb565::new(1, 4, 6);
/// Ticks the arrow over it stays up, and down.
const BOB: u32 = 15;
/// The arrow, pointing down, from its top row: `#` ink and `o` white.
const ARROW: [&str; 5] = ["#######", "#ooooo#", ".#ooo#.", "..#o#..", "...#..."];

/// Taking a card: how light the rest is, in eighths; how long the frame
/// around the one with the cursor stays on (three of four) and off; how
/// fast the cards the player has none of twinkle.
const TAKE_LIGHT: u8 = 4;
const FRAME_BLINK: u32 = 8;
const TWINKLE: u32 = 20;
/// The twinkle, big and small (white, to show on a gold arrow): `a` its
/// tips, `g` gold, `W` white.
const STAR: [&str; 7] = [
    "...a...", "...g...", "..gWg..", "agWWWga", "..gWg..", "...g...", "...a...",
];
const STAR_SMALL: [&str; 7] = ["", "", "...W...", "..WgW..", "...W...", "", ""];
const GOLD: Rgb565 = Rgb565::new(31, 52, 8);
const STAR_EDGE: Rgb565 = Rgb565::new(31, 43, 11);

const FRAME: Rgb565 = Rgb565::new(7, 10, 3);
/// A sparkle's arms round a card that went up a level.
const SPARKLE: Rgb565 = Rgb565::new(31, 56, 8);
const MAT: Rgb565 = Rgb565::new(22, 42, 13);
const MAT_EDGE: Rgb565 = Rgb565::new(15, 26, 7);
const MAT_LINE: Rgb565 = Rgb565::new(20, 39, 11);

/// The most cards opponents keep from winning: then the oldest the player
/// still has one of goes.
pub const TAKEN: usize = 32;

/// Games the party has won against each opponent, by a hash of who: the
/// more, the better their cards, see [`bonus`] and [`window`]. Losses
/// don't count, so losing doesn't make it harder.
pub type Wins = heapless::Vec<(u32, u8), WINS>;
pub const WINS: usize = 32;

/// Wins against an opponent before their own cards get better by a step.
pub const WINS_A_STEP: u8 = 5;
/// Wins before the cards they draw from move a card up their deck.
pub const WINS_A_CARD: u8 = 3;
/// How many cards of their deck they draw a hand from at once.
pub const WINDOW: usize = 6;

/// Wins against an opponent before they play a skill better, up to the
/// most they can.
pub const WINS_A_SKILL: u8 = 15;

/// After how many of the party's wins an opponent's card `k`th weakest in
/// their deck joins the window they draw from: those of the first window
/// from the start.
pub fn joined(k: usize) -> u8 {
    (k + 1).saturating_sub(WINDOW) as u8 * WINS_A_CARD
}

/// How much better an opponent's card is, as a skill for
/// [`Card::theirs`]: a step every `WINS_A_STEP` of the party's `wins`
/// against them since it joined their window ([`joined`]), as if levelled
/// by playing, up to the `most` skill they grow to.
pub fn bonus(most: Skill, wins: u8) -> Skill {
    (wins / WINS_A_STEP).min(most)
}

/// How well an opponent plays: from `skill`, a skill better every
/// `WINS_A_SKILL` of the party's `wins` against them, up to `most`.
pub fn grown(skill: Skill, most: Skill, wins: u8) -> Skill {
    skill
        .saturating_add(wins / WINS_A_SKILL)
        .min(most.max(skill))
}

/// Where in `deck`, sorted weakest first, the `WINDOW` cards an opponent
/// draws from begin: a card further every `WINS_A_CARD` of the party's
/// `wins` against them, till the window holds their strongest.
pub fn window(deck: usize, wins: u8) -> usize {
    usize::from(wins / WINS_A_CARD).min(deck.saturating_sub(WINDOW))
}

/// The rules a game of cards is played by, any of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rules {
    /// No card changes hands, nor do the player's learn anything.
    pub friendly: bool,
    /// Both hands are shown.
    pub open: bool,
    /// After a draw it goes on, each with the cards that are theirs on the
    /// board, till someone wins.
    pub sudden_death: bool,
}

#[cfg(test)]
impl Rules {
    /// Cards change hands, nothing else.
    pub const KEEPS: Rules = Rules {
        friendly: false,
        open: false,
        sudden_death: false,
    };
}

/// Cards opponents won, to win back: by a hash of who (`save::hash`).
pub type Taken = heapless::Vec<(u32, Card), TAKEN>;

/// How it went.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Playing,
    /// Backed out while picking a hand.
    Quit,
    /// With the card taken from them, if any.
    Won(Option<Placed>),
    /// With the card they took, if any: one of the player's, see
    /// [`Placed::id`].
    Lost(Option<Placed>),
    /// A perfect game: every card on the board the player's, all of theirs
    /// taken ([`Duel::all_taken`]).
    WonAll,
    /// Every card theirs: all of the player's taken.
    LostAll,
    Draw,
}

impl Outcome {
    /// How many wins against the opponent it counts for, see [`Wins`]: as
    /// many as cards a win takes, one, or a hand for a perfect game.
    pub fn wins(self) -> u8 {
        match self {
            Outcome::Won(_) => 1,
            Outcome::WonAll => HAND as u8,
            _ => 0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// Picking a hand in the Cards' grid.
    Pick,
    /// Choosing a card from the hand, then where it goes.
    Choose,
    Place,
    /// Showing what a move did, a flip at a time.
    Show,
    /// The opponent about to move.
    Think,
    /// The score, until A.
    Over,
    /// Choosing one of theirs to take.
    Take,
    /// Saying which of the player's they took, until A.
    Taken,
}

/// What's asked while picking a hand.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ask {
    Play,
    Quit,
}

pub struct Duel {
    skill: Skill,
    /// Weighing the player's cards, against a hand stronger than their
    /// own, or at their best: see [`Skill`]. Only in an open game, where
    /// they see them.
    wary: bool,
    rules: Rules,
    phase: Phase,
    grid: Grid,
    /// Choosing which of a kind to play, those with arrows or levels of
    /// their own: the kind, and the one with the cursor, as
    /// [`Duel::unused`] has them.
    which: Option<(usize, usize)>,
    /// A question while picking, and whether Yes has the arrow.
    asking: Option<(Ask, bool)>,
    yours: heapless::Vec<Placed, HAND>,
    /// The hand picked, to start with next time: each card's kind and
    /// level, see [`Duel::new`].
    picked: heapless::Vec<(u8, u8), HAND>,
    theirs: heapless::Vec<Placed, HAND>,
    /// The experience each of the player's cards played gains, by its
    /// [`Placed::id`]: a point for playing, one for each card it turned.
    gains: heapless::Vec<(u8, u8), HAND>,
    board: Board,
    /// What's drawn: catching up with `board` an event at a time.
    shown: Board,
    events: Events,
    /// The next of `events` to show.
    next: usize,
    turn: Side,
    /// Who went first.
    first: Side,
    /// The card in the player's hand being played.
    held: usize,
    /// Where it would go, or which card to take.
    square: usize,
    /// Where the last card went.
    last: usize,
    message: heapless::String<20>,
    /// Ticks to the next step, in a phase that moves on by itself.
    ticks: u16,
    /// For what blinks.
    tick: u32,
    /// The player's cards that went up a level with the game, by square,
    /// sparkling on the board, their new pip there, once it's over.
    sparkles: heapless::Vec<usize, HAND>,
    rng: u32,
    /// How it went, once it's over.
    result: Outcome,
    done: bool,
}

impl Duel {
    /// Ends it so, for a script's test: won, lost or, with neither, drawn.
    #[cfg(test)]
    pub fn decide(&mut self, won: Option<bool>) {
        self.result = match won {
            Some(true) => Outcome::Won(None),
            Some(false) => Outcome::Lost(None),
            None => Outcome::Draw,
        };
        self.done = true;
    }

    /// Whether the copies of a kind are up, to choose which to play.
    pub fn choosing(&self) -> bool {
        self.which.is_some()
    }

    /// A game against someone whose hand is the cards they `won` from the
    /// player, newest first, so they can be won back, then cards from
    /// `deck` (by index into `CARDS`), but for one of a kind the player
    /// has: their own of each, from a window of the deck, weakest first,
    /// moving up and getting better with the party's `wins` against them
    /// (see [`window`], [`bonus`], [`Card::theirs`]); they play from
    /// `skill`, growing with them up to `most` ([`grown`]). The player's
    /// starts as `last`, the kinds played last time, the best of each
    /// `owned` still has.
    pub fn new(
        deck: &[u16],
        won: &[Card],
        (skill, most, wins): (Skill, Skill, u8),
        rules: Rules,
        owned: &Collection,
        last: &[(u8, u8)],
        mut rng: u32,
    ) -> Self {
        let mut theirs: heapless::Vec<Placed, HAND> = won
            .iter()
            .rev()
            .take(HAND)
            .map(|card| card.placed(Side::Them, Placed::NONE))
            .collect();
        // Each card of the deck at most once, unless it's too small. One of
        // a kind the player has is left out, so there's never two; unless
        // it's all there is.
        // Weakest first, as listed among the same strength.
        let mut sorted: heapless::Vec<(u8, usize, u16), 64> = (deck.iter().enumerate())
            .map(|(i, &card)| (CARDS[usize::from(card)].strength, i, card))
            .collect();
        sorted.sort_unstable();
        let start = window(sorted.len(), wins);
        // Each with where it is in the sorted deck, for how long it's
        // been played.
        let mut deck: heapless::Vec<(u16, usize), 64> = (sorted.iter().enumerate())
            .skip(start)
            .take(WINDOW)
            .map(|(k, s)| (s.2, k))
            .collect();
        let most = most.max(skill);
        let skill = grown(skill, most, wins);
        let other = |&(card, _): &(u16, usize)| {
            !(CARDS[usize::from(card)].unique && owned.count(usize::from(card)) > 0)
        };
        if deck.iter().any(other) {
            deck.retain(|card| other(card));
        }
        let mut pool = deck.clone();
        while !theirs.is_full() && !deck.is_empty() {
            if pool.is_empty() {
                pool = deck.clone();
            }
            let (card, k) = pool.swap_remove(roll(&mut rng) as usize % pool.len());
            let bonus = bonus(most, wins.saturating_sub(joined(k)));
            let card = Card::theirs(usize::from(card), bonus, &mut rng);
            let _ = theirs.push(card.placed(Side::Them, Placed::NONE));
        }
        // Not where the won ones would be every time.
        for i in (1..theirs.len()).rev() {
            theirs.swap(i, roll(&mut rng) as usize % (i + 1));
        }
        let mut duel = Duel {
            skill,
            wary: false,
            rules,
            phase: Phase::Pick,
            grid: Grid::default(),
            which: None,
            asking: None,
            yours: heapless::Vec::new(),
            picked: heapless::Vec::new(),
            theirs,
            gains: heapless::Vec::new(),
            board: Board::new(&[]),
            shown: Board::new(&[]),
            events: Events::new(),
            next: 0,
            turn: Side::You,
            first: Side::You,
            held: 0,
            square: 0,
            last: 0,
            message: heapless::String::new(),
            ticks: 0,
            tick: 0,
            sparkles: heapless::Vec::new(),
            rng,
            result: Outcome::Playing,
            done: false,
        };
        for &(card, level) in last {
            // The one at that level, if there's one left; else the best.
            let unused = duel.unused(owned, usize::from(card));
            let at_level = unused
                .iter()
                .find(|&&i| owned.0[usize::from(i)].level() == level);
            if let Some(&i) = at_level.or(unused.first()) {
                let _ = duel
                    .yours
                    .push(owned.0[usize::from(i)].placed(Side::You, i));
            }
        }
        duel
    }

    /// For the card bench: whether the player's to choose a move.
    #[cfg(test)]
    pub(crate) fn your_move(&self) -> bool {
        self.phase == Phase::Choose
    }

    /// For the card bench: the player's move, as an opponent playing at
    /// `skill` would make it.
    #[cfg(test)]
    pub(crate) fn play_as(&mut self, skill: Skill) {
        let (board, (yours, theirs)) = (&self.board, (&self.yours, &self.theirs));
        let (i, at) = cards::choose(board, yours, theirs, skill, false, &mut self.rng);
        let card = self.yours.remove(i);
        self.play(card, at);
    }

    /// The player's cards of `card` not in the hand, best first, by their
    /// places in `owned`.
    fn unused(&self, owned: &Collection, card: usize) -> heapless::Vec<u8, MAX_CARDS> {
        let mut unused = owned.of(card);
        unused.retain(|i| !self.yours.iter().any(|p| p.id == *i));
        unused
    }

    /// The best of `card` the player has that isn't in the hand: what the
    /// grid shows of it while picking.
    fn best_left(&self, owned: &Collection, card: usize) -> Option<Card> {
        let unused = self.unused(owned, card);
        unused.first().map(|&i| owned.0[usize::from(i)])
    }

    /// How many of `card` the player has that aren't in the hand.
    fn left(&self, owned: &Collection, card: usize) -> u8 {
        self.unused(owned, card).len() as u8
    }

    /// The experience each of the player's cards gains: by its place in
    /// their cards, see [`Placed::id`]. None in a friendly game.
    pub fn gains(&self) -> &[(u8, u8)] {
        match self.rules.friendly {
            true => &[],
            false => &self.gains,
        }
    }

    /// The hand the player picked, once the game started: each card's
    /// kind and level.
    pub fn hand(&self) -> &[(u8, u8)] {
        &self.picked
    }

    fn say(&mut self, text: core::fmt::Arguments) {
        self.message.clear();
        let _ = self.message.write_fmt(text);
    }

    /// Handles a tick with the buttons newly `pressed`, `owned` being the
    /// player's cards.
    pub fn update(&mut self, pressed: Buttons, owned: &Collection) -> (Outcome, Option<Sfx>) {
        self.tick = self.tick.wrapping_add(1);
        let sound = match self.phase {
            Phase::Pick => self.pick(pressed, owned),
            Phase::Choose => self.choose(pressed),
            Phase::Place => self.place(pressed),
            Phase::Show => self.show(),
            Phase::Think => {
                self.ticks = self.ticks.saturating_sub(1);
                if self.ticks == 0 {
                    let (i, at) = cards::choose(
                        &self.board,
                        &self.theirs,
                        &self.yours,
                        self.skill,
                        self.wary,
                        &mut self.rng,
                    );
                    let card = self.theirs.remove(i);
                    self.play(card, at)
                } else {
                    None
                }
            }
            Phase::Over if pressed.a => self.settle(),
            Phase::Take => self.take(pressed),
            Phase::Taken if pressed.a => {
                self.done = true;
                Some(Sfx::Close)
            }
            Phase::Over | Phase::Taken => None,
        };
        (
            if self.done {
                self.result
            } else {
                Outcome::Playing
            },
            sound,
        )
    }

    /// Picking a hand: A adds the card with the cursor, and with five
    /// asks whether to play them; B takes the last one back, or with none
    /// asks whether to quit, as X does any time. With cards of the kind
    /// that differ, A first chooses which, see [`Duel::pick_which`].
    fn pick(&mut self, pressed: Buttons, owned: &Collection) -> Option<Sfx> {
        if let Some((card, at)) = self.which {
            return self.pick_which(pressed, owned, card, at);
        }
        if let Some((ask, yes)) = &mut self.asking {
            let ask = *ask;
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => Some(Sfx::Cursor),
                ui::Answer::No => {
                    self.asking = None;
                    Some(Sfx::Close)
                }
                ui::Answer::Yes => {
                    self.asking = None;
                    match ask {
                        Ask::Play => self.start(),
                        Ask::Quit => (self.result, self.done) = (Outcome::Quit, true),
                    }
                    Some(Sfx::Open)
                }
                ui::Answer::Waiting => None,
            };
        }
        if pressed.x {
            self.asking = Some((Ask::Quit, false));
            return Some(Sfx::Open);
        }
        if pressed.a && self.yours.is_full() {
            self.asking = Some((Ask::Play, true));
            return Some(Sfx::Open);
        }
        if pressed.a {
            let card = self.grid.cursor;
            let unused = self.unused(owned, card);
            let Some(&best) = unused.first() else {
                return Some(Sfx::Denied);
            };
            let looks = |&i: &u8| {
                let c = &owned.0[usize::from(i)];
                (c.arrows, c.level())
            };
            if unused.iter().any(|i| looks(i) != looks(&best)) {
                self.which = Some((card, 0));
                return Some(Sfx::Open);
            }
            return self.add(owned, best);
        }
        if pressed.b {
            if self.yours.pop().is_none() {
                self.asking = Some((Ask::Quit, false));
                return Some(Sfx::Open);
            }
            return Some(Sfx::Close);
        }
        self.grid.update(pressed).then_some(Sfx::Cursor)
    }

    /// Choosing which of `card` to play: left and right go along them, the
    /// one at `at` with the cursor; A plays it, B goes back to the kinds.
    fn pick_which(
        &mut self,
        pressed: Buttons,
        owned: &Collection,
        card: usize,
        at: usize,
    ) -> Option<Sfx> {
        let unused = self.unused(owned, card);
        if pressed.b {
            self.which = None;
            return Some(Sfx::Close);
        }
        if pressed.a {
            self.which = None;
            return self.add(owned, unused[at.min(unused.len() - 1)]);
        }
        let to = match () {
            _ if pressed.left => at.saturating_sub(1),
            _ if pressed.right => (at + 1).min(unused.len() - 1),
            _ => return None,
        };
        self.which = Some((card, to));
        (to != at).then_some(Sfx::Cursor)
    }

    /// The player's card at `i` in `owned` into the hand; with five, asks
    /// whether to play them.
    fn add(&mut self, owned: &Collection, i: u8) -> Option<Sfx> {
        let _ = self
            .yours
            .push(owned.0[usize::from(i)].placed(Side::You, i));
        if self.yours.is_full() {
            self.asking = Some((Ask::Play, true));
        }
        Some(Sfx::Cursor)
    }

    fn start(&mut self) {
        self.picked = self.yours.iter().map(|p| (p.card, p.level())).collect();
        self.gains = self.yours.iter().map(|p| (p.id, 1)).collect();
        let first = match roll(&mut self.rng).is_multiple_of(2) {
            true => Side::You,
            false => Side::Them,
        };
        match first {
            Side::You => self.say(format_args!("You go first.")),
            Side::Them => self.say(format_args!("They go first.")),
        }
        self.deal(first);
    }

    /// The hands on a new board, `first` to go once what's said was up a
    /// moment.
    fn deal(&mut self, first: Side) {
        let strength = |hand: &[Placed]| hand.iter().map(|p| u32::from(p.strength)).sum::<u32>();
        let stronger = strength(&self.yours) > strength(&self.theirs);
        self.wary = self.rules.open && (stronger || self.skill >= 3);
        self.board = Board::random(&mut self.rng);
        self.shown = self.board.clone();
        self.first = first;
        // Its turn comes after what shows.
        self.turn = first.other();
        (self.phase, self.ticks) = (Phase::Show, FIRST);
        self.events.clear();
        self.next = 0;
    }

    /// Sudden death, after a draw: each picks up the cards that are theirs
    /// on the board, whoever's they were, and whoever went second goes
    /// first. A blocker, no one's there, goes back to whoever played it.
    fn redeal(&mut self) {
        for at in 0..SQUARES {
            let Some(mut card) = self.board.card(at) else {
                continue;
            };
            if card.blocks() {
                card.side = card.owner;
            }
            // Two blockers of one side's may make that six: the other
            // side's short of one then.
            if let Err(mut card) = self.hand_of(card.side).push(card) {
                card.side = card.side.other();
                let _ = self.hand_of(card.side).push(card);
            }
        }
        (self.held, self.square, self.result) = (0, 0, Outcome::Playing);
        self.say(format_args!("Sudden death!"));
        self.deal(self.first.other());
    }

    /// The cards `side` holds.
    fn hand_of(&mut self, side: Side) -> &mut heapless::Vec<Placed, HAND> {
        match side {
            Side::You => &mut self.yours,
            Side::Them => &mut self.theirs,
        }
    }

    /// Left and right choose a card in the hand, A picks it up.
    fn choose(&mut self, pressed: Buttons) -> Option<Sfx> {
        if pressed.a {
            self.phase = Phase::Place;
            if self.board.0[self.square] != Square::Empty {
                self.square = self.board.empty().next().unwrap_or(0);
            }
            return Some(Sfx::Open);
        }
        let before = self.held;
        if pressed.left {
            self.held = self.held.saturating_sub(1);
        }
        if pressed.right {
            self.held = (self.held + 1).min(self.yours.len().saturating_sub(1));
        }
        (self.held != before).then_some(Sfx::Cursor)
    }

    /// The arrows move the card over the board, A puts it down on an empty
    /// square, B puts it back in the hand.
    fn place(&mut self, pressed: Buttons) -> Option<Sfx> {
        if pressed.b {
            self.phase = Phase::Choose;
            return Some(Sfx::Close);
        }
        if pressed.a {
            if self.board.0[self.square] != Square::Empty {
                return Some(Sfx::Denied);
            }
            let card = self.yours.remove(self.held);
            self.held = self.held.min(self.yours.len().saturating_sub(1));
            return self.play(card, self.square);
        }
        let (x, y) = (self.square % SIDE, self.square / SIDE);
        let (x, y) = match () {
            _ if pressed.left => (x.saturating_sub(1), y),
            _ if pressed.right => ((x + 1).min(SIDE - 1), y),
            _ if pressed.up => (x, y.saturating_sub(1)),
            _ if pressed.down => (x, (y + 1).min(SIDE - 1)),
            _ => return None,
        };
        let before = self.square;
        self.square = y * SIDE + x;
        (self.square != before).then_some(Sfx::Cursor)
    }

    /// Puts `card` down at `at`, to show what it does; one of the player's
    /// gains a point for each card it turns.
    fn play(&mut self, card: Placed, at: usize) -> Option<Sfx> {
        self.shown = self.board.clone();
        self.shown.0[at] = Square::Card(card);
        self.events = self.board.place(card, at);
        let flips = self
            .events
            .iter()
            .filter(|e| matches!(e, Event::Flip(_)))
            .count();
        if let Some((_, exp)) = self.gains.iter_mut().find(|(id, _)| *id == card.id) {
            *exp = exp.saturating_add(flips as u8);
        }
        self.last = at;
        self.next = 0;
        self.message.clear();
        (self.phase, self.ticks) = (Phase::Show, STEP);
        Some(Sfx::Talk)
    }

    /// The events of the last move, one by one, then the next turn.
    fn show(&mut self) -> Option<Sfx> {
        self.ticks = self.ticks.saturating_sub(1);
        if self.ticks > 0 {
            return None;
        }
        let Some(&event) = self.events.get(self.next) else {
            self.message.clear();
            self.shown = self.board.clone();
            self.turn = self.turn.other();
            return self.next_turn();
        };
        self.next += 1;
        match event {
            Event::Fight { at, won } => {
                let strength = |at| self.shown.card(at).map_or(0, |p| p.strength);
                let (placed, foe) = (strength(self.last), strength(at));
                if won {
                    self.say(format_args!("{placed} beats {foe}!"));
                } else {
                    self.say(format_args!("{foe} holds off {placed}!"));
                }
                self.ticks = FIGHT;
                Some(Sfx::Slash)
            }
            Event::Flip(at) => {
                if let Some(card) = self.shown.card(at) {
                    self.shown.flip(at, card.side.other(), &mut Events::new());
                }
                self.ticks = STEP;
                Some(Sfx::Hit)
            }
        }
    }

    fn next_turn(&mut self) -> Option<Sfx> {
        if self.yours.is_empty() && self.theirs.is_empty() {
            return self.finish();
        }
        match self.turn {
            Side::You => self.phase = Phase::Choose,
            Side::Them => (self.phase, self.ticks) = (Phase::Think, THINK),
        }
        None
    }

    fn finish(&mut self) -> Option<Sfx> {
        let (you, them) = (self.board.count(Side::You), self.board.count(Side::Them));
        self.phase = Phase::Over;
        // What the game taught the player's cards, on the board, once it's
        // over: a level up sparkles.
        let mut gains: heapless::Vec<(u8, u8), HAND> = self.gains().iter().copied().collect();
        if you == them && self.rules.sudden_death {
            gains.clear();
        }
        for (id, gain) in gains {
            let at =
                (0..SQUARES).find(|&at| matches!(self.shown.0[at], Square::Card(p) if p.id == id));
            if let Some(at) = at
                && let Square::Card(card) = &mut self.shown.0[at]
            {
                let before = card.level();
                card.exp = card.exp.saturating_add(gain);
                if card.level() > before {
                    let _ = self.sparkles.push(at);
                }
            }
        }
        let (outcome, sound) = match you.cmp(&them) {
            core::cmp::Ordering::Greater => {
                self.say(format_args!("You win! {you} to {them}"));
                (Outcome::Won(None), Sfx::Win)
            }
            core::cmp::Ordering::Less => {
                self.say(format_args!("You lose. {you} to {them}"));
                (Outcome::Lost(None), Sfx::Denied)
            }
            core::cmp::Ordering::Equal => {
                self.say(format_args!("A draw, {you} to {them}"));
                (Outcome::Draw, Sfx::Close)
            }
        };
        self.result = outcome;
        Some(sound)
    }

    /// The loser's cards the winner turned over: what it can take.
    /// Where the best card to take is, the cursor at first: the
    /// strongest, then with the most arrows, then the first.
    fn best_spoil(&self) -> Option<usize> {
        let worth = |at: usize| {
            let p = self.board.card(at)?;
            Some((p.strength, p.arrows.count_ones(), core::cmp::Reverse(at)))
        };
        self.spoils(Side::You).max_by_key(|&at| worth(at))
    }

    fn spoils(&self, winner: Side) -> impl Iterator<Item = usize> + '_ {
        (0..SQUARES).filter(move |&at| {
            self.board
                .card(at)
                .is_some_and(|p| p.side == winner && p.owner != winner)
        })
    }

    /// In a perfect game, the cards the winner takes: all the loser's,
    /// blockers too.
    pub fn all_taken(&self) -> impl Iterator<Item = Placed> + '_ {
        self.all_taken_at().filter_map(|at| self.board.card(at))
    }

    /// Where the cards [`Duel::all_taken`] takes lie: the ones shown
    /// taken.
    fn all_taken_at(&self) -> impl Iterator<Item = usize> + '_ {
        let winner = match self.result {
            Outcome::WonAll => Some(Side::You),
            Outcome::LostAll => Some(Side::Them),
            _ => None,
        };
        let taken = move |p: &Placed, winner| p.owner != winner && (p.side == winner || p.blocks());
        winner.into_iter().flat_map(move |winner| {
            (0..SQUARES).filter(move |&at| self.board.card(at).is_some_and(|p| taken(&p, winner)))
        })
    }

    /// After the score: unless it's friendly or a draw, the player chooses
    /// a card to take, or the opponent takes one at random; after a perfect
    /// game the winner takes them all.
    fn settle(&mut self) -> Option<Sfx> {
        match self.result {
            Outcome::Draw if self.rules.sudden_death => {
                self.redeal();
                return Some(Sfx::Open);
            }
            _ if self.rules.friendly => self.done = true,
            Outcome::Won(_) if self.board.count(Side::Them) == 0 => {
                self.result = Outcome::WonAll;
                self.phase = Phase::Taken;
                self.say(format_args!("Perfect! All yours!"));
                return Some(Sfx::Item);
            }
            Outcome::Lost(_) if self.board.count(Side::You) == 0 => {
                self.result = Outcome::LostAll;
                self.phase = Phase::Taken;
                self.say(format_args!("They took them all."));
                return Some(Sfx::Denied);
            }
            Outcome::Won(_) => {
                self.square = self.best_spoil().unwrap_or(0);
                self.phase = Phase::Take;
                self.say(format_args!("Take one!"));
                return Some(Sfx::Open);
            }
            Outcome::Lost(_) => {
                let spoils: heapless::Vec<usize, SQUARES> = self.spoils(Side::Them).collect();
                if let Some(&at) = spoils.get(roll(&mut self.rng) as usize % spoils.len().max(1))
                    && let Some(card) = self.board.card(at)
                {
                    self.result = Outcome::Lost(Some(card));
                    self.say(format_args!("Lost {}.", CARDS[usize::from(card.card)].name));
                    self.square = at;
                }
                self.phase = Phase::Taken;
                return Some(Sfx::Denied);
            }
            _ => self.done = true,
        }
        Some(Sfx::Close)
    }

    /// The arrows go from one card the player can take to the next, A
    /// takes it.
    fn take(&mut self, pressed: Buttons) -> Option<Sfx> {
        if pressed.a {
            let card = self.board.card(self.square);
            (self.result, self.done) = (Outcome::Won(card), true);
            return Some(Sfx::Item);
        }
        let spoils: heapless::Vec<usize, SQUARES> = self.spoils(Side::You).collect();
        let n = spoils.len();
        let at = spoils.iter().position(|&s| s == self.square).unwrap_or(0);
        let at = match () {
            _ if pressed.right || pressed.down => (at + 1) % n.max(1),
            _ if pressed.left || pressed.up => (at + n.max(1) - 1) % n.max(1),
            _ => return None,
        };
        self.square = spoils.get(at).copied().unwrap_or(self.square);
        Some(Sfx::Cursor)
    }

    /// Draws it all on `d`, 120×120; `owned` are the player's cards.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        owned: &Collection,
    ) -> Result<(), D::Error> {
        let screen = Rectangle::new(Point::zero(), Size::new(120, 120));
        if self.phase == Phase::Pick {
            ui::backdrop(d, &screen)?;
            return self.draw_pick(d, owned);
        }
        // Taking a card, or losing one: all but the cards that can be
        // taken, or the one taken, dimmed.
        if matches!(self.phase, Phase::Take | Phase::Taken) {
            let light = TAKE_LIGHT;
            self.draw_table(&mut Dim {
                inner: &mut *d,
                light,
            })?;
            match (self.phase, self.result) {
                (Phase::Take, _) => self.draw_spoils(d, owned)?,
                // What a perfect game takes: blockers too, never flipped.
                (_, Outcome::WonAll | Outcome::LostAll) => {
                    for at in self.all_taken_at() {
                        self.draw_square(d, at)?;
                    }
                }
                (_, Outcome::Lost(None)) => {}
                _ => self.draw_square(d, self.square)?,
            }
        } else {
            self.draw_table(d)?;
        }
        if !self.message.is_empty() {
            let area = Rectangle::new(Point::zero(), Size::new(screen.size.width, 18));
            ui::window(d, &area)?;
            let width = (self.message.len() as u32 * CHAR.width) as i32;
            let x = (area.size.width as i32 - width) / 2;
            ui::text(d, &self.message, Point::new(x, 4), WHITE)?;
        }
        Ok(())
    }

    /// The board, the hands and the score, and while placing a card where
    /// it would go.
    fn draw_table<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        ui::backdrop(d, &Rectangle::new(Point::zero(), Size::new(120, 120)))?;
        self.draw_board(d)?;
        // Their hand on top, face down unless it's an open game, the
        // player's below.
        let n = self.theirs.len() as i32;
        let step = BACK as i32 + 2;
        let first = 60 - (n * step - 2) / 2;
        for (i, &card) in (0..).zip(&self.theirs) {
            let at = Point::new(first + i * step, 1);
            match self.rules.open {
                true => cards::draw_face(d, card, at, BACK)?,
                false => cards::draw_back(d, at, Size::new(BACK, BACK))?,
            }
        }
        // The card being played is lifted over its shadow; while choosing,
        // an arrow bobs over it: the player's turn.
        let choosing = matches!(self.phase, Phase::Choose | Phase::Place);
        for (i, &card) in self.yours.iter().enumerate() {
            let at = hand_spot(self.yours.len(), i, 102);
            if !(choosing && i == self.held) {
                cards::draw_face(d, card, at, HELD)?;
                continue;
            }
            let shadow = Rectangle::new(at + Point::new(1, 1), Size::new(HELD, HELD));
            d.fill_solid(&shadow, SHADOW)?;
            let lifted = at - Point::new(0, LIFT);
            cards::draw_face(d, card, lifted, HELD)?;
            if self.phase == Phase::Choose {
                let bob = (self.tick / BOB % 2) as i32;
                let tip = lifted + Point::new(HELD as i32 / 2, -2 - bob);
                draw_arrow(d, tip)?;
            }
        }
        // The score, cards on the board and in hand: theirs on the left.
        for (side, x, hand) in [
            (Side::Them, 3, self.theirs.len()),
            (Side::You, 104, self.yours.len()),
        ] {
            let badge = Rectangle::new(Point::new(x, 52), Size::new(13, 15));
            d.fill_solid(&badge, cards::INK)?;
            let color = if side == Side::You {
                cards::YOURS
            } else {
                cards::THEIRS
            };
            d.fill_solid(&badge.offset(-1), color)?;
            let mut s = heapless::String::<2>::new();
            let _ = write!(s, "{}", self.shown.count(side) + hand);
            let width = (s.len() as u32 * CHAR.width) as i32;
            ui::text(d, &s, Point::new(x + (13 - width + 1) / 2, 54), WHITE)?;
        }
        let blink = (self.tick / u32::from(ui::BLINK_ARROWS)).is_multiple_of(2);
        let outline = |d: &mut D, at: usize, grow: i32, color: Rgb565| {
            let area = square(at).offset(grow);
            area.into_styled(PrimitiveStyle::with_stroke(color, 1))
                .draw(d)
        };
        // The card where it would go, and what it would flip, blinking
        // between white and grey, so it always shows.
        if let (Phase::Place, Some(&card)) = (self.phase, self.yours.get(self.held)) {
            if self.board.0[self.square] == Square::Empty {
                cards::draw_face(d, card, square(self.square).top_left, CELL as u32)?;
                let mut after = self.board.clone();
                let color = if blink { WHITE } else { GREY };
                for event in after.place(card, self.square) {
                    if let Event::Flip(at) = event {
                        outline(d, at, 0, color)?;
                    }
                }
            }
            outline(d, self.square, 1, WHITE)?;
        }
        Ok(())
    }

    /// Whether the card on the board `at` would be new to the player's
    /// `owned`: none of its kind, or none at its level.
    fn new_to(&self, owned: &Collection, at: usize) -> bool {
        let Some(p) = self.board.card(at) else {
            return false;
        };
        let theirs = |&i: &u8| owned.0[usize::from(i)].level() == p.level();
        !owned.of(usize::from(p.card)).iter().any(theirs)
    }

    /// The cards that can be taken, bright; the one with the cursor in a
    /// slowly blinking frame; those the player has none of yet, or none at
    /// that level, twinkling (see [`Duel::new_to`]);
    /// and below, where the hand was, a line about the one with the cursor.
    fn draw_spoils<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        collection: &Collection,
    ) -> Result<(), D::Error> {
        let owned = &collection.counts();
        for at in self.spoils(Side::You) {
            self.draw_square(d, at)?;
        }
        if self.tick / FRAME_BLINK % 4 != 3 {
            let frame = square(self.square).offset(1);
            frame
                .into_styled(PrimitiveStyle::with_stroke(WHITE, 1))
                .draw(d)?;
        }
        let card = |at| self.board.card(at).map(|p| usize::from(p.card));
        let twinkle = if (self.tick / TWINKLE).is_multiple_of(2) {
            &STAR
        } else {
            &STAR_SMALL
        };
        for at in self
            .spoils(Side::You)
            .filter(|&at| self.new_to(collection, at))
        {
            draw_pixels(
                d,
                square(at).top_left - Point::new(1, 1),
                twinkle,
                |c| match c {
                    b'a' => Some(STAR_EDGE),
                    b'g' => Some(GOLD),
                    b'W' => Some(WHITE),
                    _ => None,
                },
            )?;
        }
        let Some(card) = card(self.square) else {
            return Ok(());
        };
        let area = Rectangle::new(Point::new(0, 102), Size::new(120, 18));
        ui::window(d, &area)?;
        let name = CARDS[card].name;
        let mut rest = heapless::String::<16>::new();
        let _ = match owned[card] {
            0 => write!(rest, "new!"),
            n => write!(rest, "you have {n}"),
        };
        // "you" goes if it doesn't fit.
        let fits = |rest: &str| (name.len() + 2 + rest.len()) as u32 * CHAR.width <= 112;
        let rest = if fits(&rest) { &rest[..] } else { &rest[4..] };
        let width = (name.len() + 2 + rest.len()) as i32 * CHAR.width as i32;
        let at = Point::new((120 - width) / 2, area.top_left.y + 4);
        ui::text(d, name, at, WHITE)?;
        let at = at + Point::new(name.len() as i32 * CHAR.width as i32, 0);
        ui::text(d, ": ", at, WHITE)?;
        let color = if owned[card] == 0 { GOLD } else { WHITE };
        ui::text(d, rest, at + Point::new(2 * CHAR.width as i32, 0), color)
    }

    fn draw_board<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let side = SIDE as u32 * CELL as u32;
        let frame = Rectangle::new(BOARD - Point::new(2, 2), Size::new(side + 4, side + 4));
        d.fill_solid(&frame, FRAME)?;
        for at in 0..SQUARES {
            self.draw_square(d, at)?;
        }
        // Sparkles at a levelled card's corners, twinkling in turn.
        for &at in &self.sparkles {
            let area = square(at);
            let corners = [
                area.top_left,
                area.top_left + Point::new(CELL - 1, 0),
                area.top_left + Point::new(CELL - 1, CELL - 1),
                area.top_left + Point::new(0, CELL - 1),
            ];
            for (k, middle) in corners.into_iter().enumerate() {
                if (self.tick / 6 + k as u32).is_multiple_of(3) {
                    continue;
                }
                let plus = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];
                let color = |(x, y): (i32, i32)| match x == 0 && y == 0 {
                    true => WHITE,
                    false => SPARKLE,
                };
                d.draw_iter(plus.map(|p| Pixel(middle + Point::new(p.0, p.1), color(p))))?;
            }
        }
        Ok(())
    }

    /// A square of the board, the mat and what's on it.
    fn draw_square<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: usize,
    ) -> Result<(), D::Error> {
        let area = square(at);
        d.fill_solid(&area, MAT_EDGE)?;
        d.fill_solid(&area.offset(-1), MAT)?;
        for y in (3..CELL - 2).step_by(3) {
            let line = Size::new(CELL as u32 - 4, 1);
            d.fill_solid(
                &Rectangle::new(area.top_left + Point::new(2, y), line),
                MAT_LINE,
            )?;
        }
        match self.shown.0[at] {
            Square::Empty => Ok(()),
            Square::Rock => ROCK.draw_all(d, area.top_left + Point::new(2, 2)),
            Square::Card(card) => cards::draw_face(d, card, area.top_left, CELL as u32),
        }
    }

    /// Picking a hand: the Cards' grid, the cards left of each, and
    /// the hand so far below.
    fn draw_pick<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        collection: &Collection,
    ) -> Result<(), D::Error> {
        let owned = &collection.counts();
        let area = Rectangle::new(Point::zero(), Size::new(120, 101));
        ui::window(d, &area)?;
        let (left, right, top) = (6, 114, 4);
        ui::text(d, "Your hand", Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<4>::new();
        let _ = write!(s, "{}/{HAND}", self.yours.len());
        ui::text_right(d, &s, Point::new(right, top), GREY)?;
        divider(d, &area, top + 11)?;
        let mut counts = [0; crate::assets::CARD_COUNT];
        for (card, count) in counts.iter_mut().enumerate() {
            *count = self.left(collection, card);
        }
        // Each kind's best not in the hand yet; the text goes clear of the
        // more triangle on the grid's bottom.
        let best = |card: usize| self.best_left(collection, card);
        let bottom = self
            .grid
            .draw(d, &area, top + 14, top + 11, collection, &counts, best)?
            + 4;
        let card = self.grid.cursor;
        let enough = owned.iter().map(|&n| usize::from(n)).sum::<usize>() >= HAND;
        if !enough {
            ui::text(d, "Too few cards", Point::new(left, bottom), GREY)?;
        } else {
            case::draw_name(
                d,
                card,
                owned[card] > 0,
                counts[card],
                (left, right, bottom),
            )?;
        }
        for i in 0..HAND {
            let at = hand_spot(HAND, i, 102);
            match self.yours.get(i) {
                Some(&card) => cards::draw_face(d, card, at, HELD)?,
                None => {
                    let dots = Rectangle::new(at, Size::new(HELD, HELD))
                        .points()
                        .filter(|p| {
                            let edge = p.x == at.x
                                || p.y == at.y
                                || p.x == at.x + HELD as i32 - 1
                                || p.y == at.y + HELD as i32 - 1;
                            edge && (p.x + p.y) % 2 == 0
                        });
                    d.draw_iter(dots.map(|p| Pixel(p, GREY)))?;
                }
            }
        }
        if let Some((card, at)) = self.which {
            self.draw_which(d, collection, card, at)?;
        }
        // Over the grid, clear of the hand.
        if let Some((ask, yes)) = self.asking {
            let question = match ask {
                Ask::Play => "Play these?",
                Ask::Quit => "Quit?",
            };
            ui::question(d, question, area.center(), yes)?;
        }
        Ok(())
    }
}

impl Duel {
    /// Which of a kind to play: those left, see [`case::draw_copies`].
    fn draw_which<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        owned: &Collection,
        card: usize,
        at: usize,
    ) -> Result<(), D::Error> {
        case::draw_copies(d, owned, card, &self.unused(owned, card), at)
    }
}

/// The arrow over the card being played, its tip at `tip`.
fn draw_arrow<D: DrawTarget<Color = Rgb565>>(d: &mut D, tip: Point) -> Result<(), D::Error> {
    let top_left = tip - Point::new(3, ARROW.len() as i32 - 1);
    draw_pixels(d, top_left, &ARROW, |c| match c {
        b'#' => Some(cards::INK),
        b'o' => Some(WHITE),
        _ => None,
    })
}

/// A little picture from rows of letters, from `top_left`; `color` says
/// what each letter is, `None` for nothing.
fn draw_pixels<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    top_left: Point,
    rows: &[&str],
    color: impl Fn(u8) -> Option<Rgb565>,
) -> Result<(), D::Error> {
    let pixels = rows.iter().enumerate().flat_map(|(y, row)| {
        let color = &color;
        row.bytes().enumerate().filter_map(move |(x, c)| {
            Some(Pixel(top_left + Point::new(x as i32, y as i32), color(c)?))
        })
    });
    d.draw_iter(pixels)
}

/// Square `at` of the board on the screen.
fn square(at: usize) -> Rectangle {
    let (x, y) = ((at % SIDE) as i32, (at / SIDE) as i32);
    Rectangle::new(
        BOARD + Point::new(x, y) * CELL,
        Size::new(CELL as u32, CELL as u32),
    )
}

/// Where card `i` of a hand of `n` goes, side by side in the middle, its
/// top at `y`.
fn hand_spot(n: usize, i: usize, y: i32) -> Point {
    let step = HELD as i32 + 1;
    let first = 60 - (n as i32 * step - 1) / 2;
    Point::new(first + i as i32 * step, y)
}

#[cfg(test)]
mod tests {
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
        Collection(cards.collect(), false)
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
        owned.0[1].exp = cards::LEVELS[0] - 1;
        let mut duel = Duel::new(&[5, 6, 7, 8, 9], &[], (0, 0, 0), KEEPS, &owned, &[], 4);
        play_out(&mut duel, &owned);
        let levelled = |&at: &usize| matches!(duel.shown.0[at], Square::Card(p) if p.id == 1 && p.level() == 1);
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
                FRIENDLY,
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
            let duel = Duel::new(&deck, &[], (0, 0, 0), FRIENDLY, &owned, &[], seed);
            assert!(
                duel.theirs.iter().all(|p| p.card != unique),
                "played the one of a kind"
            );
        }
        let won = [Card::plain(usize::from(unique))];
        let duel = Duel::new(&deck, &won, (0, 0, 0), FRIENDLY, &owned, &[], 1);
        assert!(
            duel.theirs.iter().any(|p| p.card == unique),
            "can't be won back"
        );
        let duel = Duel::new(&deck[..1], &[], (0, 0, 0), FRIENDLY, &owned, &[], 1);
        assert!(
            duel.theirs.iter().all(|p| p.card == unique),
            "nothing to play"
        );
        owned.0.retain(|c| c.card != unique);
        let played = (1..20).any(|seed| {
            let duel = Duel::new(&deck, &[], (0, 0, 0), FRIENDLY, &owned, &[], seed);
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
}
