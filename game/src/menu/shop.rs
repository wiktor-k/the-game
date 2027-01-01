//! Buying and selling: prices, and how many; and cooking, as many as
//! there's food for.

use super::*;

impl Menu {
    /// What `item` is made of, if this is the cookbook.
    pub(super) fn dish(&self, item: usize) -> Option<Dish> {
        match self.wares {
            Some(Shop::Book(..)) => ITEMS[item].cooked,
            _ => None,
        }
    }

    /// What one of `item` costs in the shop's tab: what the shop asks on
    /// Buy, half its own price on Sell.
    pub(super) fn each(&self, item: usize) -> Option<u16> {
        match (self.tab, self.wares) {
            (Tab::Buy, Some(shop)) => shop.asks(item),
            (Tab::Buy, None) => ITEMS[item].price,
            _ => ITEMS[item].sell_price(),
        }
    }

    /// The colour of what the shop asks for `item`: whether that's less than
    /// with nothing off, or more.
    pub(super) fn bargain(&self, item: usize) -> Rgb565 {
        let wares = self.wares.as_ref().map_or(&[][..], Shop::wares);
        let usual = wares.iter().find(|&&(ware, _)| usize::from(ware) == item);
        match (self.tab, self.each(item), usual) {
            (Tab::Buy, Some(asked), Some(&(_, price))) if asked < price => YELLOW,
            (Tab::Buy, Some(asked), Some(&(_, price))) if asked > price => ui::RED,
            _ => WHITE,
        }
    }

    /// What the shop takes: a coin, or the snake's Scales.
    pub(super) fn money(&self) -> (&'static Sheet, &'static str) {
        match self.wares {
            Some(Shop::Scales(..)) => (ITEMS[SCALE].icon, "Scales"),
            _ => (&GOLD, "gold"),
        }
    }

    /// The most of `item` that can be bought, for the gold and the room in
    /// the bag, or sold; or cooked, of what's in it.
    pub(super) fn most(&self, item: usize, inventory: &[u8], gold: u32) -> u8 {
        let room = ITEMS[item].most.saturating_sub(inventory[item]);
        if let Some(dish) = self.dish(item) {
            return dish.best(inventory).1.min(room);
        }
        match (self.tab, self.each(item)) {
            (_, None) => 0,
            (Tab::Buy, Some(price)) => (gold / u32::from(price)).min(u32::from(room)) as u8,
            _ => inventory[item],
        }
    }

    /// Asks how many of `item` to buy, sell or cook, if any can be.
    pub(super) fn ask_amount(&mut self, item: usize, inventory: &[u8], gold: u32) -> Sfx {
        if self.reading() {
            self.say(format_args!("Needs a fire."));
            return Sfx::Denied;
        }
        if let Some(dish) = self.dish(item) {
            let ((a, b), _) = dish.best(inventory);
            if let Some(none) = [a, b].into_iter().find(|&i| inventory[i] == 0) {
                self.say(format_args!("No {} in the bag.", ITEMS[none].name));
                return Sfx::Denied;
            }
        }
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
    /// buys, sells or cooks that many, B backs out.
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
            if let Some(dish) = self.dish(item) {
                let ((a, b), _) = dish.best(inventory);
                inventory[a] -= n;
                inventory[b] -= n;
                inventory[item] += n;
                self.did("Cooked", item, n);
                return Action::Play(Sfx::Item);
            }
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
            self.did(done, item, n);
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

    /// Says so many of `item` were bought, sold or cooked.
    fn did(&mut self, done: &str, item: usize, n: u8) {
        let name = ITEMS[item].name;
        match n {
            1 => self.say(format_args!("{done} {name}.")),
            _ => self.say(format_args!("{done} {name} x{n}.")),
        }
    }

    /// What's in a dish, at `at`: two things, each with how many of it there
    /// are, faded without one.
    pub(super) fn draw_dish<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        dish: Dish,
        at: Point,
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        let ((a, b), _) = dish.best(inventory);
        for (n, item) in [a, b].into_iter().enumerate() {
            let have = inventory[item];
            let at = at + Point::new(n as i32 * 44, 0);
            let mut icon = Dim {
                inner: d,
                light: if have > 0 { 8 } else { 3 },
            };
            draw_icon(&mut icon, item, at - Point::new(6, 0), ROW, ICON)?;
            let mut s = heapless::String::<4>::new();
            let _ = write!(s, "{have}");
            let color = if have > 0 { WHITE } else { GREY };
            ui::text(d, &s, at + Point::new(14, 0), color)?;
        }
        Ok(())
    }
}
