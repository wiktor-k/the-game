//! How opponents grow with the party's wins against them: better cards,
//! drawn from further up their deck, played better. And the cards they
//! keep.

use super::*;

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

/// Cards opponents won, to win back: by a hash of who (`save::hash`).
pub type Taken = heapless::Vec<(u32, Card), TAKEN>;
