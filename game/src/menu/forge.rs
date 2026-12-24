//! A forge: a list of weapons, then which copy of a card goes into one.

use super::*;
use crate::{case, items::makes};

/// Choosing the card for a weapon, once there's all it takes.
#[derive(Clone, Copy, Debug)]
pub(super) struct Smithing {
    /// Which of the copies, best first; the worst to begin with, the one
    /// least missed.
    which: usize,
    /// What it'd make, index into `ITEMS`.
    makes: usize,
    /// Asking whether to have it forged, the arrow on Yes if so.
    asking: Option<bool>,
}

impl Menu {
    /// The weapons to have forged, if it's a forge.
    pub(super) fn forges(&self) -> Option<&'static [(u16, u16)]> {
        match self.wares {
            Some(Shop::Forge(wares)) => Some(wares),
            _ => None,
        }
    }

    #[cfg(test)]
    pub(crate) fn is_forge(&self) -> bool {
        self.forges().is_some()
    }

    /// What there isn't enough of to have `item` forged here, if it's a
    /// forge.
    pub(super) fn lacks(&self, item: usize, inventory: &[u8], gold: u32) -> Option<Lack> {
        self.forges()?;
        let price = u32::from(self.each(item)?);
        (ITEMS[item].forged?).lacks(inventory, &self.cards, gold, price)
    }

    /// What it'd make with the card chosen, while one's being chosen.
    pub(super) fn made(&self) -> Option<usize> {
        self.smithing.map(|smithing| smithing.makes)
    }

    /// Goes on to choosing a card for `item`, or says what's missing.
    pub(super) fn choose_card(&mut self, item: usize, inventory: &[u8], gold: u32) -> Sfx {
        let Some(recipe) = ITEMS[item].forged else {
            return Sfx::Denied;
        };
        match self.lacks(item, inventory, gold) {
            None => {
                self.message_ticks = 0;
                self.smithing = Some(Smithing {
                    which: usize::from(self.cards[recipe.card]) - 1,
                    makes: item,
                    asking: None,
                });
                return Sfx::Open;
            }
            Some(Lack::Weapon) => {
                self.say(format_args!("No {} in the bag.", ITEMS[recipe.weapon].name));
            }
            Some(Lack::Card) => {
                self.say(format_args!("No spare {} Card.", CARDS[recipe.card].name));
            }
            Some(Lack::Gold) => self.say(format_args!("Not enough gold.")),
        }
        Sfx::Denied
    }

    /// A tick of choosing the card, one of the player's `cards`: left and
    /// right along its copies, A to have it forged, asked first, B back to
    /// the list. None if none's being chosen.
    pub fn forge_update(
        &mut self,
        pressed: Buttons,
        inventory: &[u8],
        cards: &Collection,
    ) -> Option<Action> {
        self.smithing?;
        let item = self.row(inventory, self.cursor)?;
        let copies = cards.of(ITEMS[item].forged?.card);
        let last = copies.len().checked_sub(1)?;
        let card = |which: usize| cards.all[usize::from(copies[which.min(last)])];
        let smithing = self.smithing.as_mut()?;
        smithing.makes = makes(item, card(smithing.which));
        if let Some(yes) = &mut smithing.asking {
            return Some(match ui::answer(pressed, yes) {
                ui::Answer::Moved => Action::Play(Sfx::Cursor),
                ui::Answer::No => {
                    smithing.asking = None;
                    Action::Play(Sfx::Close)
                }
                ui::Answer::Yes => Action::Forge(smithing.makes, card(smithing.which)),
                ui::Answer::Waiting => Action::None,
            });
        }
        if pressed.b {
            self.smithing = None;
            return Some(Action::Play(Sfx::Close));
        }
        if pressed.a {
            smithing.asking = Some(false);
            return Some(Action::Play(Sfx::Open));
        }
        let was = smithing.which;
        smithing.which = match () {
            _ if pressed.left => was.saturating_sub(1),
            _ if pressed.right => (was + 1).min(last),
            _ => was,
        };
        smithing.makes = makes(item, card(smithing.which));
        Some(match smithing.which != was {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        })
    }

    /// The copies to choose from, over the list, and the question.
    pub(super) fn draw_smithing<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        cards: &Collection,
        center: Point,
    ) -> Result<(), D::Error> {
        let Some(smithing) = self.smithing else {
            return Ok(());
        };
        let Some(recipe) = ITEMS[smithing.makes].forged else {
            return Ok(());
        };
        let copies = cards.of(recipe.card);
        case::draw_copies(d, cards, recipe.card, &copies, smithing.which)?;
        match smithing.asking {
            Some(yes) => ui::question(d, "Forge it?", center, yes),
            None => Ok(()),
        }
    }

    /// What a weapon's forged from, at `at`: the other weapon and the card,
    /// each faded without one to use up.
    pub(super) fn draw_recipe<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        recipe: Recipe,
        at: Point,
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        let light = |there: bool| if there { 8 } else { 3 };
        let mut weapon = Dim {
            inner: d,
            light: light(inventory[recipe.weapon] > 0),
        };
        draw_icon(&mut weapon, recipe.weapon, at - Point::new(3, 0), ROW, ICON)?;
        ui::text(d, "+", at + Point::new(12, 0), GREY)?;
        let mut card = Dim {
            inner: d,
            light: light(self.cards[recipe.card] > 1),
        };
        cards::draw_small(&mut card, recipe.card, at + Point::new(21, -1), ICON)
    }
}
