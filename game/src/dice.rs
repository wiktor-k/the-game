//! Liar's dice against someone, started by a script: a few dice each, under
//! cups, everyone seeing only their own. By turns each bids how many of all
//! the dice show a number, higher than the bid before: more dice, or as
//! many of a higher number; or calls that one a lie. Then the cups come
//! off: whoever's wrong hands a die over, and begins the next round. Out of
//! dice, they've lost. The other one never sees the player's dice: they go
//! by their own, by chance, and by what the player bid ([`Dice::decide`]).

mod draw;

use defs::{DiceLevel, MOST_DICE};

use crate::{
    Buttons,
    assets::{Sfx, Sheet},
    npc::roll,
    ui::{self, Answer},
};

/// The two playing, as places in a pair of anything.
const THEM: usize = 0;
const YOU: usize = 1;

/// All the dice there can be.
const ALL: usize = 2 * MOST_DICE as usize;
/// The most a bid can say, two digits.
const MOST: u8 = 99;

/// Ticks a round's steps take, see [`Phase`]; and a die put on a tower, and
/// a tower slid off.
const RISE: u16 = 24;
const SHAKE: u16 = 48;
const UNCOVER: u16 = 30;
const THINK: u16 = 66;
const CALL: u16 = 48;
const COUNT: u16 = 48;
const PASS: u16 = 60;
const A_DIE: u16 = 8;

/// How many dice show a number, of all there are; higher the more, and
/// of as many the higher the number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Bid {
    count: u8,
    face: u8,
}

/// The way a direction moves a bid being picked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    More,
    Fewer,
    Lower,
    Higher,
}

impl Bid {
    /// The lowest higher than `last`, or the lowest there is.
    fn over(last: Option<Bid>) -> Bid {
        match last {
            None => Bid { count: 1, face: 1 },
            Some(Bid { count, face: 6 }) => Bid {
                count: count + 1,
                face: 1,
            },
            Some(Bid { count, face }) => Bid {
                count,
                face: face + 1,
            },
        }
    }

    /// This one moved that `way`, still higher than `last`: with fewer
    /// dice, the number goes up if it has to. `None` if there's no such.
    fn moved(self, way: Way, last: Option<Bid>) -> Option<Bid> {
        let Bid { count, face } = self;
        let least = Bid::over(last);
        let to = match way {
            Way::More if count < MOST => (count + 1, face),
            Way::Fewer if count - 1 == least.count => (count - 1, face.max(least.face)),
            Way::Fewer => (count - 1, face),
            Way::Lower => (count, face - 1),
            Way::Higher if face < 6 => (count, face + 1),
            _ => return None,
        };
        let to = Bid {
            count: to.0,
            face: to.1,
        };
        (to >= least && to.face > 0).then_some(to)
    }
}

/// The chance that at least `need` of `dice` hidden ones show a number each
/// shows with a chance of `each`.
fn chance(dice: usize, need: usize, each: f32) -> f32 {
    match (need, dice) {
        (0, _) => 1.0,
        (_, 0) => 0.0,
        _ => each * chance(dice - 1, need - 1, each) + (1.0 - each) * chance(dice - 1, need, each),
    }
}

/// One's dice, the number each shows, 1 to 6.
type Hand = heapless::Vec<u8, ALL>;

/// How many of `hand` show `face`.
fn count(hand: &[u8], face: u8) -> usize {
    hand.iter().filter(|&&n| n == face).count()
}

/// A step of the game, each with its ticks but for those that wait for the
/// player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Phase {
    /// The table comes up over the map.
    Rise,
    /// Both cups shake.
    Shake,
    /// The player's cup comes off; theirs too, in a round with the cups off.
    Look,
    /// They think, then bid, their tower growing from so many; or call.
    Think,
    Bids(u8),
    /// The player picks a bid, or calls.
    Pick,
    /// One of them calls the other a liar.
    Call(usize),
    /// Their cup comes off.
    Uncover,
    /// The dice bid light up.
    Count,
    /// Whose die it costs, till A.
    Verdict,
    /// It goes over to the other side.
    Pass,
    /// Everyone's dice go under the cups.
    Gather,
    /// The table goes down again.
    Sink,
}

pub struct Dice {
    level: DiceLevel,
    face: Option<&'static Sheet>,
    /// Both sides' dice, by [`THEM`] and [`YOU`], like all pairs here.
    hands: [Hand; 2],
    /// What each bid last this round.
    bids: [Option<Bid>; 2],
    /// Who bids next, or bid last when it's called.
    turn: usize,
    /// The numbers the player bid this round, a bit each.
    said: u8,
    /// The bid being picked.
    pick: Bid,
    /// The round is played with the cups off.
    open: bool,
    /// They sweat over their last bid.
    sweats: bool,
    /// Once it's counted: whose die goes, and which.
    lost: Option<(usize, usize)>,
    phase: Phase,
    /// Ticks into the phase; and since it began, for what blinks.
    t: u16,
    tick: u32,
    /// Asked whether to give up, and whether Yes has the arrow.
    asking: Option<bool>,
    /// Whether the player won, once it's over.
    won: bool,
}

impl Dice {
    /// A game against someone as good as `level`, who begins, so many dice
    /// `each`; the first round with the cups off in a `lesson`. Their `face`
    /// is over the table.
    pub fn new(
        level: DiceLevel,
        (each, lesson): (u8, bool),
        face: Option<&'static Sheet>,
        rng: &mut u32,
    ) -> Self {
        let mut dice = Self {
            level,
            face,
            hands: [Hand::new(), Hand::new()],
            bids: [None; 2],
            turn: THEM,
            said: 0,
            pick: Bid::over(None),
            open: lesson,
            sweats: false,
            lost: None,
            phase: Phase::Rise,
            t: 0,
            tick: 0,
            asking: None,
            won: false,
        };
        for hand in &mut dice.hands {
            let _ = hand.resize(each.into(), 1);
        }
        dice.throw(rng);
        dice
    }

    /// Ends it so, for a script's test.
    #[cfg(test)]
    pub fn decide_game(&mut self, won: bool) {
        (self.won, self.phase, self.t) = (won, Phase::Sink, RISE);
    }

    /// How far the table is up, of 64.
    pub fn up(&self) -> i32 {
        match self.phase {
            Phase::Rise => ease(self.t, RISE),
            Phase::Sink => 64 - ease(self.t, RISE),
            _ => 64,
        }
    }

    /// All the dice rolled.
    fn throw(&mut self, rng: &mut u32) {
        for die in self.hands.iter_mut().flatten() {
            *die = 1 + (roll(rng) % 6) as u8;
        }
    }

    /// The bid to beat, or call: the last one, by whoever's turn it isn't.
    fn last(&self) -> Option<Bid> {
        self.bids[1 - self.turn]
    }

    /// How many dice there are, both sides'.
    fn all(&self) -> usize {
        self.hands.iter().map(|hand| hand.len()).sum()
    }

    /// How many dice show `face`, both sides'.
    fn there(&self, face: u8) -> usize {
        self.hands.iter().map(|hand| count(hand, face)).sum()
    }

    /// What they do with the player's last bid, if any: one of their own,
    /// or `None`, call it a lie. They don't look at the player's dice: a bid
    /// is as likely as their own dice and chance make it, a number the
    /// player bid likelier by the level's `trust`. Less than `call`, it's a
    /// lie. Else they bid what's likeliest, now and then as if they'd dice
    /// they don't, `bluff`.
    fn decide(&self, rng: &mut u32) -> Option<Bid> {
        let last = self.bids[YOU];
        // To show how it goes, the cups off: one too many of what there's
        // most of, for the player to call.
        if self.open && last.is_none() {
            let face = (1..=6).max_by_key(|&face| self.there(face))?;
            let count = self.there(face) as u8 + 1;
            return Some(Bid { count, face });
        }
        let mine: [usize; 7] = core::array::from_fn(|face| count(&self.hands[THEM], face as u8));
        let hidden = self.hands[YOU].len();
        let odds = |bid: Bid, mine: &[usize; 7]| {
            let bidden = self.said >> bid.face & 1 > 0;
            let trust = if bidden { self.level.trust } else { 0 };
            let need = usize::from(bid.count).saturating_sub(mine[usize::from(bid.face)]);
            chance(hidden, need, 1.0 / 6.0 + f32::from(trust) / 100.0)
        };
        if let Some(bid) = last {
            let odds = odds(bid, &mine);
            if odds == 0.0 || odds < f32::from(self.level.call) / 100.0 {
                return None;
            }
        }
        let mut claimed = mine;
        if roll(rng) % 100 < u32::from(self.level.bluff) {
            claimed[1 + (roll(rng) % 6) as usize] += 1 + usize::from(roll(rng).is_multiple_of(3));
        }
        // The likeliest, any of the equals.
        let (mut best, mut equals) = (None, 0);
        let mut bid = Bid::over(last);
        while usize::from(bid.count) <= self.all() {
            let odds = odds(bid, &claimed);
            match best {
                Some((_, most)) if odds < most => {}
                Some((_, most)) if odds == most => {
                    equals += 1;
                    if roll(rng).is_multiple_of(equals) {
                        best = Some((bid, odds));
                    }
                }
                _ => (best, equals) = (Some((bid, odds)), 1),
            }
            bid = Bid::over(Some(bid));
        }
        best.map(|(bid, _)| bid)
    }

    /// Whether their own `bid` is likelier false than not, as they see it.
    fn shaky(&self, bid: Bid) -> bool {
        let mine = count(&self.hands[THEM], bid.face);
        let need = usize::from(bid.count).saturating_sub(mine);
        chance(self.hands[YOU].len(), need, 1.0 / 6.0) < 0.5
    }

    /// A tick, buttons just `pressed`: whether the player won, once it's
    /// over, and what's heard.
    pub fn update(&mut self, pressed: Buttons, rng: &mut u32) -> (Option<bool>, Option<Sfx>) {
        self.tick = self.tick.wrapping_add(1);
        self.t = self.t.saturating_add(1);
        let ticks = match self.phase {
            Phase::Pick => return (None, self.choose(pressed)),
            Phase::Verdict if pressed.a => 0,
            Phase::Verdict => return (None, None),
            Phase::Rise | Phase::Sink => RISE,
            Phase::Shake => SHAKE,
            Phase::Look | Phase::Uncover | Phase::Gather => UNCOVER,
            Phase::Think => THINK,
            Phase::Bids(from) => {
                let count = self.bids[THEM].map_or(0, |bid| bid.count);
                (u16::from(count.saturating_sub(from)) + 1) * A_DIE
            }
            Phase::Call(_) => CALL,
            Phase::Count => COUNT,
            Phase::Pass => PASS,
        };
        if self.t < ticks {
            // The dice rattle; a tower goes up a die at a time.
            let sound = match self.phase {
                Phase::Shake if self.t % 16 == 1 => Some(Sfx::Page),
                Phase::Bids(_) if self.t % A_DIE == 1 => Some(Sfx::Cursor),
                _ => None,
            };
            return (None, sound);
        }
        if self.phase == Phase::Sink {
            return (Some(self.won), None);
        }
        (None, self.next(rng))
    }

    /// On to `phase`.
    fn go(&mut self, phase: Phase) {
        (self.phase, self.t) = (phase, 0);
    }

    /// The step after this one, and how it sounds.
    fn next(&mut self, rng: &mut u32) -> Option<Sfx> {
        match self.phase {
            Phase::Rise => self.go(Phase::Shake),
            Phase::Shake => self.go(Phase::Look),
            Phase::Look | Phase::Bids(_) => {
                self.pick = Bid::over(self.last());
                self.go(match self.turn {
                    THEM => Phase::Think,
                    _ => Phase::Pick,
                });
            }
            Phase::Think => {
                let Some(bid) = self.decide(rng) else {
                    return Some(self.call(THEM));
                };
                let sweats = roll(rng) % 100 < u32::from(self.level.sweat);
                self.sweats = sweats && self.shaky(bid);
                let from = self.bids[THEM].replace(bid);
                self.turn = YOU;
                // As many dice as before to start with, or none.
                self.go(Phase::Bids(from.map_or(0, |bid| bid.count)));
            }
            Phase::Call(_) if self.open => {
                self.go(Phase::Count);
                return self.count_up();
            }
            Phase::Call(_) => {
                self.go(Phase::Uncover);
                return Some(Sfx::Open);
            }
            Phase::Uncover => {
                self.go(Phase::Count);
                return self.count_up();
            }
            Phase::Count => {
                self.go(Phase::Verdict);
                return Some(match self.lost {
                    Some((THEM, _)) => Sfx::Coin,
                    _ => Sfx::Denied,
                });
            }
            Phase::Verdict => {
                self.go(Phase::Pass);
                return Some(Sfx::Slash);
            }
            Phase::Pass => {
                (self.bids, self.said, self.open) = ([None; 2], 0, false);
                let from = self.lost.map_or(YOU, |(from, _)| from);
                self.won = from == THEM;
                let over = self.hands[from].len() == 1;
                self.go(if over { Phase::Sink } else { Phase::Gather });
            }
            Phase::Gather => {
                // Under the cups, nobody sees it's among the others now.
                if let Some((from, i)) = self.lost.take() {
                    let die = self.hands[from].remove(i);
                    let _ = self.hands[1 - from].push(die);
                    self.turn = from;
                }
                self.throw(rng);
                self.go(Phase::Shake);
            }
            Phase::Pick | Phase::Sink => {}
        }
        None
    }

    /// `who` calls the other's last bid a lie.
    fn call(&mut self, who: usize) -> Sfx {
        self.sweats = false;
        self.turn = who;
        self.go(Phase::Call(who));
        Sfx::Encounter
    }

    /// The bid called, and who made it: whoever's turn it isn't.
    fn called(&self) -> Option<(usize, Bid)> {
        let by = 1 - self.turn;
        Some((by, self.bids[by]?))
    }

    /// Counts the dice bid: whoever's wrong loses one, one that wasn't
    /// counted if there is.
    fn count_up(&mut self) -> Option<Sfx> {
        let (by, bid) = self.called()?;
        let held = self.there(bid.face) >= usize::from(bid.count);
        let loser = if held { 1 - by } else { by };
        let hand = &self.hands[loser];
        let other = hand.iter().rposition(|&n| n != bid.face);
        self.lost = Some((loser, other.unwrap_or(hand.len() - 1)));
        Some(Sfx::Heal)
    }

    /// The player's turn: up and down put dice on the tower and take them
    /// off, left and right change the number, A bids it, Y calls the bid
    /// before a lie; B asks whether to give up, which loses.
    fn choose(&mut self, pressed: Buttons) -> Option<Sfx> {
        if let Some(yes) = &mut self.asking {
            match ui::answer(pressed, yes) {
                Answer::Yes => {
                    self.won = false;
                    self.go(Phase::Sink);
                }
                Answer::No => {}
                Answer::Moved => return Some(Sfx::Cursor),
                Answer::Waiting => return None,
            }
            self.asking = None;
            return Some(Sfx::Close);
        }
        let last = self.last();
        let way = match () {
            _ if pressed.b => {
                self.asking = Some(false);
                return Some(Sfx::Open);
            }
            _ if pressed.y && last.is_some() => return Some(self.call(YOU)),
            _ if pressed.a => {
                self.bids[YOU] = Some(self.pick);
                self.said |= 1 << self.pick.face;
                (self.turn, self.sweats) = (THEM, false);
                self.go(Phase::Think);
                return Some(Sfx::Talk);
            }
            _ if pressed.up => Way::More,
            _ if pressed.down => Way::Fewer,
            _ if pressed.left => Way::Lower,
            _ if pressed.right => Way::Higher,
            _ => return None,
        };
        self.pick = self.pick.moved(way, last)?;
        Some(Sfx::Cursor)
    }
}

/// How far something is, `t` of `all` ticks on its way, of 64: slow to
/// start and to stop.
fn ease(t: u16, all: u16) -> i32 {
    let k = 64 * i32::from(t.min(all)) / i32::from(all);
    k * k * (192 - 2 * k) / 4096
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Game, npc::Fight};
    use std::vec::Vec;

    /// Someone who bids and calls by the odds alone.
    const PLAIN: DiceLevel = DiceLevel {
        bluff: 0,
        trust: 0,
        call: 40,
        sweat: 100,
    };

    fn bid(count: u8, face: u8) -> Bid {
        Bid { count, face }
    }

    fn game(level: DiceLevel, theirs: &[u8], yours: &[u8]) -> Dice {
        let mut game = Dice::new(level, (MOST_DICE, false), None, &mut 1);
        game.hands = [theirs, yours].map(|hand| Hand::from_slice(hand).unwrap());
        game
    }

    fn press(set: impl Fn(&mut Buttons)) -> Buttons {
        let mut buttons = Buttons::default();
        set(&mut buttons);
        buttons
    }

    /// On till `phase`, A at a verdict before it.
    fn until(game: &mut Dice, phase: Phase, rng: &mut u32) {
        for _ in 0..2000 {
            if game.phase == phase {
                return;
            }
            game.update(press(|b| b.a = game.phase == Phase::Verdict), rng);
        }
        panic!("stuck in {:?}", game.phase);
    }

    /// Higher is more dice, or as many of a higher number.
    #[test]
    fn bids_go_up() {
        assert!(bid(2, 5) > bid(2, 4) && bid(3, 1) > bid(2, 6));
        assert_eq!(Bid::over(None), bid(1, 1));
        assert_eq!(Bid::over(Some(bid(2, 4))), bid(2, 5));
        assert_eq!(Bid::over(Some(bid(2, 6))), bid(3, 1));
    }

    /// Picking never goes down to a bid that isn't higher, and as high as
    /// the player likes.
    #[test]
    fn picking_stays_higher() {
        let last = Some(bid(2, 4));
        assert_eq!(bid(2, 5).moved(Way::Lower, last), None);
        assert_eq!(bid(2, 5).moved(Way::Fewer, last), None);
        assert_eq!(bid(2, 6).moved(Way::Higher, last), None);
        assert_eq!(bid(3, 1).moved(Way::Lower, last), None);
        assert_eq!(bid(3, 1).moved(Way::Fewer, last), Some(bid(2, 5)));
        assert_eq!(bid(3, 6).moved(Way::Fewer, last), Some(bid(2, 6)));
        assert_eq!(bid(1, 1).moved(Way::Fewer, None), None);
        assert_eq!(bid(20, 3).moved(Way::More, last), Some(bid(21, 3)));
        assert_eq!(bid(MOST, 3).moved(Way::More, last), None);
    }

    #[test]
    fn chances_add_up() {
        assert_eq!(chance(3, 0, 0.5), 1.0);
        assert_eq!(chance(2, 3, 0.5), 0.0);
        assert!((chance(3, 1, 1.0 / 6.0) - 0.4213).abs() < 0.001);
        assert!((chance(3, 2, 0.5) - 0.5).abs() < 0.001);
    }

    /// Their turn's the same whatever the player holds.
    #[test]
    fn they_never_look() {
        let turn = |yours: &[u8], seed: u32| {
            let mut game = game(PLAIN, &[2, 5, 5], yours);
            game.bids[YOU] = Some(bid(2, 3));
            game.said = 1 << 3;
            game.decide(&mut seed.clone())
        };
        for seed in 1..200 {
            assert_eq!(turn(&[3, 3, 3], seed), turn(&[1, 4, 6], seed));
        }
    }

    /// What can't be is a lie to anyone; what they hold themselves isn't;
    /// and a number the player bid is likelier to who trusts them.
    #[test]
    fn they_call_what_they_doubt() {
        let calls = |level: DiceLevel, last: Bid| {
            let mut game = game(level, &[4, 4, 1], &[1, 1, 1]);
            game.bids[YOU] = Some(last);
            game.said = 1 << last.face;
            game.decide(&mut 7).is_none()
        };
        let never = DiceLevel { call: 0, ..PLAIN };
        assert!(calls(never, bid(6, 4)) && !calls(never, bid(5, 4)));
        assert!(!calls(PLAIN, bid(2, 4)) && calls(PLAIN, bid(2, 6)));
        let trusts = DiceLevel { trust: 40, ..PLAIN };
        assert!(!calls(trusts, bid(2, 6)));
    }

    /// Without bluffing, the first bid's something they hold.
    #[test]
    fn honest_bids_are_held() {
        for seed in 1..200 {
            let first = game(PLAIN, &[2, 5, 5], &[1, 1, 1]).decide(&mut seed.clone());
            assert!([bid(1, 2), bid(1, 5), bid(2, 5)].contains(&first.unwrap()));
        }
    }

    /// With the cups off, the first bid's false, for all to see.
    #[test]
    fn a_lesson_begins_with_a_lie() {
        for seed in 1..200 {
            let game = Dice::new(PLAIN, (2, true), None, &mut seed.clone());
            let first = game.decide(&mut 1).unwrap();
            assert_eq!(usize::from(first.count), game.there(first.face) + 1);
        }
    }

    /// Whoever's wrong hands over a die, one that wasn't counted, and begins
    /// the next round.
    #[test]
    fn the_wrong_one_loses_a_die() {
        // The bid's there: three fives, and a call that costs the caller;
        // or four, and it costs the liar.
        for (count, loser) in [(3, YOU), (4, THEM)] {
            let (mut game, mut rng) = (game(PLAIN, &[5, 1, 4], &[5, 5, 2]), 1);
            game.bids[THEM] = Some(bid(count, 5));
            game.turn = YOU;
            game.go(Phase::Pick);
            game.update(press(|b| b.y = true), &mut rng);
            until(&mut game, Phase::Verdict, &mut rng);
            assert_eq!(game.lost, Some((loser, 2)), "{count} fives");
            until(&mut game, Phase::Shake, &mut rng);
            assert_eq!(game.hands[loser].len(), 2);
            assert_eq!(game.hands[1 - loser].len(), 4);
            assert_eq!(game.turn, loser);
        }
    }

    /// Out of dice, it's lost; giving up loses too.
    #[test]
    fn out_of_dice_is_over() {
        let ends = |game: &mut Dice, rng: &mut u32| {
            (0..2000).find_map(|_| {
                let a = press(|b| b.a = game.phase == Phase::Verdict);
                game.update(a, rng).0
            })
        };
        let (mut last, mut rng) = (game(PLAIN, &[1], &[2, 2, 3, 3, 4]), 1);
        last.bids[THEM] = Some(bid(2, 1));
        last.turn = YOU;
        last.go(Phase::Pick);
        last.update(press(|b| b.y = true), &mut rng);
        assert_eq!(ends(&mut last, &mut rng), Some(true));

        let mut given = game(PLAIN, &[1, 1, 1], &[2, 2, 2]);
        given.go(Phase::Pick);
        for buttons in [press(|b| b.b = true), press(|b| b.up = true)] {
            given.update(buttons, &mut rng);
        }
        given.update(press(|b| b.a = true), &mut rng);
        assert_eq!(ends(&mut given, &mut rng), Some(false));
    }

    /// Whole games of `one` against `other`: how many in a hundred the
    /// first wins.
    fn wins(one: DiceLevel, other: DiceLevel) -> usize {
        const GAMES: usize = 1000;
        let mut rng = 1;
        let won = (0..GAMES).filter(|_| {
            let (levels, mut sizes) = ([one, other], [3; 2]);
            let mut turn = (roll(&mut rng) % 2) as usize;
            while sizes[0] > 0 && sizes[1] > 0 {
                let mut hands: Vec<Hand> = Vec::new();
                for &n in &sizes {
                    let die = |_| 1 + (roll(&mut rng) % 6) as u8;
                    hands.push((0..n).map(die).collect());
                }
                let (mut last, mut said) = (None::<Bid>, [0, 0]);
                // Each decides as the one across the table.
                loop {
                    let mut seat = game(levels[turn], &hands[turn], &hands[1 - turn]);
                    (seat.bids[YOU], seat.said) = (last, said[1 - turn]);
                    let Some(bid) = seat.decide(&mut rng) else {
                        break;
                    };
                    said[turn] |= 1 << bid.face;
                    (last, turn) = (Some(bid), 1 - turn);
                }
                let bid = last.unwrap();
                let held = hands.iter().map(|h| count(h, bid.face)).sum::<usize>();
                let loser = if held >= usize::from(bid.count) {
                    turn
                } else {
                    1 - turn
                };
                sizes[loser] -= 1;
                sizes[1 - loser] += 1;
                turn = loser;
            }
            sizes[0] > 0
        });
        won.count() * 100 / GAMES
    }

    /// Beaten, they play a level better next time, and winning a level
    /// worse; never past the levels there are.
    #[test]
    fn they_grow_with_the_player() {
        static LEVELS: [DiceLevel; 3] = [PLAIN; 3];
        let mut game = Game::new();
        let mut play = |won| {
            game.fight = Fight::Dice {
                levels: &LEVELS,
                each: 2,
                lesson: false,
                who: 0,
            };
            for _ in 0..3 {
                game.update(Buttons::default());
                if let Some(dice) = &mut game.dice {
                    dice.decide_game(won);
                }
            }
            assert!(game.dice.is_none() && game.fight == Fight::Fought(Some(won)));
            game.dice_level
        };
        let levels = [true, true, true, false, false, false].map(&mut play);
        assert_eq!(levels, [1, 2, 2, 1, 0, 0]);
    }

    /// Listening to what's bid pays; bluffing all the time and calling
    /// everything doesn't.
    #[test]
    fn who_listens_wins_more() {
        let listens = DiceLevel { trust: 25, ..PLAIN };
        assert!(wins(listens, PLAIN) > 60, "{}", wins(listens, PLAIN));
        let wild = DiceLevel {
            bluff: 100,
            ..PLAIN
        };
        assert!(wins(wild, PLAIN) < 40, "{}", wins(wild, PLAIN));
        let doubts = DiceLevel { call: 70, ..PLAIN };
        assert!(wins(doubts, PLAIN) < 40, "{}", wins(doubts, PLAIN));
    }
}
