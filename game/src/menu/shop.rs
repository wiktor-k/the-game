//! Buying and selling: prices, and how many.

use super::*;

impl Menu {
    /// What one of `item` costs in the shop's tab: the shop's price on
    /// Buy, half its own on Sell.
    pub(super) fn each(&self, item: usize) -> Option<u16> {
        match (self.tab, self.wares) {
            (Tab::Buy, Some(shop)) => {
                let ware = shop
                    .wares()
                    .iter()
                    .find(|&&(ware, _)| usize::from(ware) == item);
                ware.map(|&(_, price)| price)
            }
            (Tab::Buy, None) => ITEMS[item].price,
            _ => ITEMS[item].sell_price(),
        }
    }

    /// What the shop takes: a coin, or the snake's Scales.
    pub(super) fn money(&self) -> (&'static Sheet, &'static str) {
        match self.wares {
            Some(Shop::Scales(_)) => (ITEMS[SCALE].icon, "Scales"),
            _ => (&GOLD, "gold"),
        }
    }

    /// The most of `item` that can be bought, for the gold and the room in
    /// the bag, or sold.
    pub(super) fn most(&self, item: usize, inventory: &[u8], gold: u32) -> u8 {
        match (self.tab, self.each(item)) {
            (_, None) => 0,
            (Tab::Buy, Some(price)) => {
                let room = ITEMS[item].most.saturating_sub(inventory[item]);
                (gold / u32::from(price)).min(u32::from(room)) as u8
            }
            _ => inventory[item],
        }
    }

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

    /// Asks whether to have `item` forged, or says what's missing.
    pub(super) fn ask_forge(&mut self, item: usize, inventory: &[u8], gold: u32) -> Sfx {
        let Some(recipe) = ITEMS[item].forged else {
            return Sfx::Denied;
        };
        match self.lacks(item, inventory, gold) {
            None => {
                (self.confirm, self.message_ticks) = (Some((Asking::Forge, false)), 0);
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

    /// Asks how many of `item` to buy or sell, if any can be.
    pub(super) fn ask_amount(&mut self, item: usize, inventory: &[u8], gold: u32) -> Sfx {
        if self.most(item, inventory, gold) == 0 {
            if self.tab == Tab::Buy && inventory[item] >= ITEMS[item].most {
                self.say(format_args!("Can't carry more."));
            } else if self.tab == Tab::Buy {
                self.say(format_args!("Not enough {}.", self.money().1));
            }
            return Sfx::Denied;
        }
        (self.amount, self.message_ticks) = (Some(1), 0);
        Sfx::Open
    }

    /// How many: left and right change it by one, up and down by ten; A
    /// buys or sells that many, B backs out.
    pub(super) fn choose_amount(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        gold: &mut u32,
        n: u8,
    ) -> Action {
        let Some(item) = self.row(inventory, self.cursor) else {
            self.amount = None;
            return Action::None;
        };
        if pressed.b {
            self.amount = None;
            return Action::Play(Sfx::Close);
        }
        if pressed.a {
            self.amount = None;
            let total = u32::from(self.each(item).unwrap_or(0)) * u32::from(n);
            let done = if self.tab == Tab::Buy {
                *gold -= total;
                inventory[item] += n;
                "Bought"
            } else {
                inventory[item] -= n;
                *gold += total;
                self.cursor = self.cursor.min(self.rows(inventory).saturating_sub(1));
                "Sold"
            };
            let name = ITEMS[item].name;
            match n {
                1 => self.say(format_args!("{done} {name}.")),
                _ => self.say(format_args!("{done} {name} x{n}.")),
            }
            return Action::Play(Sfx::Coin);
        }
        let step = match () {
            _ if pressed.right => 1,
            _ if pressed.left => -1,
            _ if pressed.up => 10,
            _ if pressed.down => -10,
            _ => 0,
        };
        let most = self.most(item, inventory, *gold).max(1);
        let next = (i16::from(n) + step).clamp(1, i16::from(most)) as u8;
        self.amount = Some(next);
        match next != n {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
    }
}
