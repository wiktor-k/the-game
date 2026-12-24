//! What came into the bag, or a card into the Cards, and hasn't been looked
//! at there yet: the menu marks it with a star, pale once the cursor's been on it, till the Items
//! are left.

use crate::{
    assets::{CARD_CASE, CARD_COUNT, ITEM_COUNT},
    items::Gain,
    ui::{STAR_SIZES, Star},
};

/// A yes or no for each kind of item and of card.
#[derive(Clone, Copy)]
struct Kinds {
    items: [bool; ITEM_COUNT],
    cards: [bool; CARD_COUNT],
}

impl Kinds {
    const NONE: Self = Self {
        items: [false; ITEM_COUNT],
        cards: [false; CARD_COUNT],
    };

    fn has(&self, gain: Gain) -> bool {
        match gain {
            Gain::Item(i) => self.items[i],
            Gain::Card(c) => self.cards[c],
            Gain::Cards => false,
        }
    }

    fn set(&mut self, gain: Gain, to: bool) {
        match gain {
            Gain::Item(i) => self.items[i] = to,
            Gain::Card(c) => self.cards[c] = to,
            Gain::Cards => {}
        }
    }
}

/// How long the stars take to shrink and grow again, in ticks.
const BREATH: u8 = 96;

#[derive(Clone, Copy)]
pub struct Unseen {
    new: Kinds,
    /// What the cursor's been on since the Items were opened.
    looked: Kinds,
    /// What there was some of a tick ago, see [`Unseen::update`].
    had: Kinds,
    /// Ticks into the stars' breath, out of [`BREATH`].
    clock: u8,
}

impl Default for Unseen {
    fn default() -> Self {
        Self {
            new: Kinds::NONE,
            looked: Kinds::NONE,
            had: Kinds::NONE,
            clock: 0,
        }
    }
}

impl Unseen {
    /// Every tick: what there was none of till now is new, if it `came` from
    /// somewhere, not from a shop or off someone's back.
    pub fn update(&mut self, items: &[u8; ITEM_COUNT], cards: &[u8; CARD_COUNT], came: bool) {
        self.clock = (self.clock + 1) % BREATH;
        let look = |new: &mut [bool], had: &mut [bool], now: &[u8]| {
            for ((new, had), &now) in new.iter_mut().zip(had).zip(now) {
                *new = now > 0 && (*new || came && !*had);
                *had = now > 0;
            }
        };
        look(&mut self.new.items, &mut self.had.items, items);
        look(&mut self.new.cards, &mut self.had.cards, cards);
    }

    /// `gain` came, out of something opened in the menu; new if there was
    /// none.
    pub fn came(&mut self, gain: Gain) {
        if !self.had.has(gain) {
            self.mark(gain);
        }
    }

    pub fn mark(&mut self, gain: Gain) {
        self.new.set(gain, true);
        self.looked.set(gain, false);
    }

    /// The cursor's on it: its star pales, till [`Unseen::leave`].
    pub fn look(&mut self, gain: Gain) {
        self.looked.set(gain, true);
    }

    /// Out of the Items, or the menu: what's been looked at is new no more.
    pub fn leave(&mut self) {
        let forget = |new: &mut [bool], looked: &mut [bool]| {
            for (new, looked) in new.iter_mut().zip(looked) {
                *new &= !core::mem::take(looked);
            }
        };
        forget(&mut self.new.items, &mut self.looked.items);
        forget(&mut self.new.cards, &mut self.looked.cards);
    }

    pub fn is_new(&self, gain: Gain) -> bool {
        self.new.has(gain)
    }

    /// How big the stars are now, out of [`STAR_SIZES`]: they breathe, from
    /// big to a pixel and back, resting a little at either end.
    fn breath(&self) -> usize {
        // How far from the biggest, either way.
        match self.clock.min(BREATH - self.clock) {
            0..=14 => STAR_SIZES - 1,
            15..=22 => 2,
            23..=32 => 1,
            _ => 0,
        }
    }

    /// The star for any of `gains` that's new, if one is; pale once they've
    /// all been looked at.
    fn star(&self, gains: impl Iterator<Item = Gain>) -> Option<Star> {
        let mut new = gains.filter(|&gain| self.is_new(gain)).peekable();
        new.peek()?;
        Some(Star {
            size: self.breath(),
            pale: new.all(|gain| self.looked.has(gain)),
        })
    }

    /// Item `i`'s star, if it's new; the Cards', if one in them is.
    pub fn item(&self, i: usize) -> Option<Star> {
        let cards = (0..CARD_COUNT).filter(|_| i == CARD_CASE);
        self.star([Gain::Item(i)].into_iter().chain(cards.map(Gain::Card)))
    }

    /// Card `c`'s star, if it's new.
    pub fn card(&self, c: usize) -> Option<Star> {
        self.star([Gain::Card(c)].into_iter())
    }

    /// The Items tab's star, if anything in the bag has one.
    pub fn tab(&self) -> Option<Star> {
        let items = (0..ITEM_COUNT).map(Gain::Item);
        self.star(items.chain((0..CARD_COUNT).map(Gain::Card)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The stars go through every size and back, one at a time, and on
    /// without a jump.
    #[test]
    fn stars_breathe() {
        let mut unseen = Unseen::default();
        let mut sizes = std::vec::Vec::new();
        for _ in 0..2 * u16::from(BREATH) {
            sizes.push(unseen.breath());
            unseen.update(&[0; ITEM_COUNT], &[0; CARD_COUNT], true);
        }
        assert!(sizes.windows(2).all(|two| two[0].abs_diff(two[1]) <= 1));
        assert!((0..STAR_SIZES).all(|size| sizes.contains(&size)));
    }
}
