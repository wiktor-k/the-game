//! What came into the bag, or a card into the Cards, and hasn't been looked
//! at there yet: the menu marks it with a star, till the cursor's been on it.

use crate::{
    assets::{CARD_CASE, CARD_COUNT, ITEM_COUNT},
    items::Gain,
    ui::STAR_SIZES,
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
}

/// How long the stars take to shrink and grow again, in ticks.
const BREATH: u8 = 96;

#[derive(Clone, Copy)]
pub struct Unseen {
    new: Kinds,
    /// What there was some of a tick ago, see [`Unseen::update`].
    had: Kinds,
    /// Ticks into the stars' breath, out of [`BREATH`].
    clock: u8,
}

impl Default for Unseen {
    fn default() -> Self {
        Self {
            new: Kinds::NONE,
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
        let had = match gain {
            Gain::Item(i) => self.had.items[i],
            Gain::Card(c) => self.had.cards[c],
            Gain::Cards => true,
        };
        if !had {
            self.mark(gain);
        }
    }

    pub fn mark(&mut self, gain: Gain) {
        self.set(gain, true);
    }

    /// It's been looked at.
    pub fn seen(&mut self, gain: Gain) {
        self.set(gain, false);
    }

    fn set(&mut self, gain: Gain, new: bool) {
        match gain {
            Gain::Item(i) => self.new.items[i] = new,
            Gain::Card(c) => self.new.cards[c] = new,
            Gain::Cards => {}
        }
    }

    pub fn is_new(&self, gain: Gain) -> bool {
        match gain {
            Gain::Item(i) => self.new.items[i],
            Gain::Card(c) => self.new.cards[c],
            Gain::Cards => self.new.cards.contains(&true),
        }
    }

    /// How big the stars are now, out of [`STAR_SIZES`]: they breathe, from
    /// big to a pixel and back, resting a little at either end.
    pub fn breath(&self) -> usize {
        // How far from the biggest, either way.
        match self.clock.min(BREATH - self.clock) {
            0..=14 => STAR_SIZES - 1,
            15..=22 => 2,
            23..=32 => 1,
            _ => 0,
        }
    }

    /// Whether item `i` has a star: new, or the Cards with a new one in them.
    pub fn marked(&self, i: usize) -> bool {
        self.is_new(Gain::Item(i)) || i == CARD_CASE && self.is_new(Gain::Cards)
    }

    /// Whether anything in the bag has a star.
    pub fn any(&self) -> bool {
        self.new.items.contains(&true) || self.new.cards.contains(&true)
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
