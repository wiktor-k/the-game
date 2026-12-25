//! A game of cards against someone, started by a script: picking a hand
//! from the Cards, then taking turns placing cards on the board, their
//! hand face down on top and the player's below, the score beside the
//! board. Then, unless it's friendly, the winner takes one of the loser's
//! cards it flipped: all of them after a perfect game, every card the
//! winner's.

mod draw;
#[cfg(test)]
mod tests;
mod wins;

pub use defs::Rules;
pub use wins::*;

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
    /// has; in a friendly game all from the deck, no card being at stake:
    /// their own of each, from a window of the deck, weakest first,
    /// moving up and getting better with the party's `wins` against them
    /// (see [`window`], [`bonus`], [`Card::theirs`]), from the level the
    /// `rules` say; they play from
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
            .take(if rules.friendly { 0 } else { HAND })
            .map(|card| card.placed(Side::Them, Placed::NONE))
            .collect();
        // Each card of the deck at most once, unless it's too small. One of
        // a kind the player has is left out, so there's never two; unless
        // it's friendly, or all there is.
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
        if !rules.friendly && deck.iter().any(other) {
            deck.retain(|card| other(card));
        }
        let mut pool = deck.clone();
        while !theirs.is_full() && !deck.is_empty() {
            if pool.is_empty() {
                pool = deck.clone();
            }
            let (card, k) = pool.swap_remove(roll(&mut rng) as usize % pool.len());
            let bonus = bonus(most, wins.saturating_sub(joined(k)));
            let card = Card::theirs(usize::from(card), bonus, &mut rng).raised(rules.level);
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
                .find(|&&i| owned.all[usize::from(i)].level() == level);
            if let Some(&i) = at_level.or(unused.first()) {
                let _ = duel
                    .yours
                    .push(owned.all[usize::from(i)].placed(Side::You, i));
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
        unused.first().map(|&i| owned.all[usize::from(i)])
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
                let c = &owned.all[usize::from(i)];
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
            .push(owned.all[usize::from(i)].placed(Side::You, i));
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
}
