//! What came into the bag, or a card into the Cards, and hasn't been looked
//! at there yet: the menu marks it with a dot, till the cursor's been on it.

use crate::{
    assets::{CARD_CASE, CARD_COUNT, ITEM_COUNT},
    items::Gain,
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

#[derive(Clone, Copy)]
pub struct Unseen {
    new: Kinds,
    /// What there was some of a tick ago, see [`Unseen::update`].
    had: Kinds,
    /// Ticks, for the dots' glint.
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
        self.clock = self.clock.wrapping_add(1);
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

    /// Whether the dots glint now, as they do every second or so.
    pub fn glints(&self) -> bool {
        self.clock % 64 < 20
    }

    /// Whether item `i` has a dot: new, or the Cards with a new one in them.
    pub fn marked(&self, i: usize) -> bool {
        self.is_new(Gain::Item(i)) || i == CARD_CASE && self.is_new(Gain::Cards)
    }

    /// Whether anything in the bag has a dot.
    pub fn any(&self) -> bool {
        self.new.items.contains(&true) || self.new.cards.contains(&true)
    }
}
