//! How the menu is drawn: its tabs, lists and windows.

use super::*;

impl Menu {
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        inventory: &[u8],
        cards: &crate::cards::Collection,
        party: &[Stats],
        gold: u32,
        saves: &[Option<Save>; save::SLOTS],
    ) -> Result<(), D::Error> {
        if let Some(case) = &self.case {
            return case.draw(d, &window(d), cards);
        }
        // What's under a popup window is dimmed.
        let asking = self.tab == Tab::Save && self.slots.as_ref().is_some_and(Slots::asking);
        let popup = self.target.is_some()
            || (self.slot.is_some() && self.pick.is_some())
            || self.scroll_pick.is_some()
            || matches!(self.confirm, Some((Asking::Reset | Asking::Gear(_), _)))
            || self.amount.is_some()
            || self.details
            || (self.tab == Tab::Journal && self.journal.details())
            || asking;
        let (area, body) = if popup {
            let mut dim = Dim {
                inner: &mut *d,
                light: ui::POPUP_LIGHT,
            };
            self.draw_under(&mut dim, inventory, party, gold, saves)?
        } else {
            self.draw_under(d, inventory, party, gold, saves)?
        };
        if let Some(slots) = self.slots.as_ref().filter(|_| asking) {
            slots.draw_question(d, &body)?;
        }
        if self.tab == Tab::Journal && self.journal.details() {
            self.journal.draw_details(d, &area)?;
        }
        if let Some(target) = self.target {
            let healer = party.get(self.member);
            let using = match self.row(inventory, self.cursor) {
                Some(item) => Some(Using::Item(item, inventory[item])),
                None => healer.and_then(|stats| {
                    let (skill, progress) = self.skill_at(stats)?;
                    let power = stats.power(skill, progress);
                    Some(Using::Heal {
                        skill,
                        power,
                        mp: stats.mp,
                    })
                }),
            };
            if let Some(using) = using {
                self.draw_targets(d, &area, using, party, target)?;
            }
        }
        if let (Some(slot), Some(pick), Some(stats)) = (
            self.equip_slot(party),
            self.scroll_pick,
            party.get(self.member),
        ) {
            draw_scrolls(d, &area, (inventory, stats), (slot, pick), self.shown_ticks)?;
        }
        if let (Some(slot), Some(pick), Some(stats)) =
            (self.slot, self.pick, party.get(self.member))
        {
            draw_gear(
                d,
                &area,
                (inventory, stats),
                (SLOTS[slot], pick),
                self.shown_ticks,
            )?;
        }
        if let Some(n) = self.amount
            && let Some(item) = self.row(inventory, self.cursor)
        {
            self.draw_amount(d, &area, item, n, self.most(item, inventory, gold))?;
        }
        if self.details
            && let Some(item) = self.row(inventory, self.cursor)
        {
            draw_details(d, &area, item, inventory[item], party, |_| false)?;
        }
        if self.details && matches!(self.tab, Tab::Skills | Tab::Equip) {
            let scroll = (self.details_first, &self.details_most);
            match self.about {
                // Worn: its rings filled where scrolls are.
                About::Gear(item) => {
                    let filled = |n: usize| {
                        party.get(self.member).is_some_and(|s| {
                            let charm = s.worn(Slot::Accessory) == Some(item) && s.charm.is_some();
                            charm || s.worn(Slot::Weapon) == Some(item) && s.scrolls[n].is_some()
                        })
                    };
                    draw_details(d, &area, item, 0, &[], filled)?
                }
                about => draw_skill_details(d, &area, party, (self.member, about), scroll)?,
            }
        }
        match self.confirm {
            Some((Asking::Open, yes)) => ui::question(d, "Open it?", area.center(), yes)?,
            Some((Asking::Reset, yes)) => {
                let lines = [
                    "Changing the",
                    "scroll resets its",
                    "progress. Are you",
                    "sure?",
                ];
                ui::ask(d, &lines, 0, ["Yes", "No"], area.center(), yes)?;
            }
            Some((Asking::Gear(slot), yes)) => {
                let who = self.target.unwrap_or(self.member);
                if let Some(stats) = party.get(who) {
                    draw_gear_warning(d, &area, stats, slot, yes)?;
                }
            }
            None => {}
        }
        Ok(())
    }

    /// "Buy how many?", the number between arrows that nudge outwards,
    /// each gone at its end, and what that many come to.
    pub(super) fn draw_amount<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        menu: &Rectangle,
        item: usize,
        n: u8,
        most: u8,
    ) -> Result<(), D::Error> {
        let (line, char) = (CHAR.height as i32, CHAR.width as i32);
        let title = match self.tab {
            Tab::Buy => "Buy how many?",
            _ => "Sell how many?",
        };
        let size = Size::new(title.len() as u32 * CHAR.width + 16, 3 * line as u32 + 10);
        let area = Rectangle::with_center(menu.center(), size);
        ui::window(d, &area)?;
        let top = area.top_left.y + 5;
        ui::text(d, title, Point::new(area.top_left.x + 8, top), WHITE)?;
        let middle = area.center().x;
        let centred = |s: &str| middle - s.len() as i32 * char / 2;
        let mut s = heapless::String::<8>::new();
        let _ = write!(s, "{n}");
        let y = top + line;
        ui::text(d, &s, Point::new(centred(&s), y), WHITE)?;
        let nudge = (self.shown_ticks / 16 % 2) as i32;
        let reach = 2 * char + 2 + nudge;
        if n > 1 {
            ui::left_arrow(d, Point::new(middle - reach, y + 4))?;
        }
        if n < most {
            ui::arrow(d, Point::new(middle + reach - 1, y + 4), false)?;
        }
        // The total, with a coin.
        s.clear();
        let _ = write!(
            s,
            "{}",
            u32::from(self.each(item).unwrap_or(0)) * u32::from(n)
        );
        let money = self.money().0;
        let coin = money.size().width as i32 + 2;
        let x = middle - (s.len() as i32 * char + coin) / 2;
        money.draw_all(d, Point::new(x, y + line + 2))?;
        ui::text(d, &s, Point::new(x + coin, y + line), WHITE)
    }

    /// The window and the tab in it, without popups; the window and the
    /// tab's part of it.
    pub(super) fn draw_under<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        inventory: &[u8],
        party: &[Stats],
        gold: u32,
        saves: &[Option<Save>; save::SLOTS],
    ) -> Result<(Rectangle, Rectangle), D::Error> {
        let area = window(d);
        ui::window(d, &area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;

        self.draw_tabs(d, (left, right, top), party)?;
        divider(d, &area, top + 12)?;

        let body = Rectangle::with_corners(
            Point::new(left, top + 16),
            Point::new(right, area.bottom_right().unwrap().y - 4),
        );
        match self.tab {
            Tab::Save => {
                if let Some(slots) = &self.slots {
                    slots.draw_rows(d, &body, saves)?;
                }
            }
            Tab::Status => {
                if let Some(stats) = party.get(self.member) {
                    let mut page = heapless::String::<8>::new();
                    if party.len() > 1 {
                        let _ = write!(page, "{}/{}", self.member + 1, party.len());
                    }
                    draw_status(d, &body, stats, &page)?;
                }
            }
            Tab::Journal => self.journal.draw(d, &area, &body)?,
            Tab::Equip => {
                if let Some(stats) = party.get(self.member) {
                    let mut page = heapless::String::<8>::new();
                    if party.len() > 1 {
                        let _ = write!(page, "{}/{}", self.member + 1, party.len());
                    }
                    let rows = (self.equip_row, &self.equip_first);
                    draw_equip(d, &body, stats, rows, &page)?;
                    // What a piece or a scroll says, over the bottom.
                    if self.message_ticks > 0 {
                        self.draw_note(d, &area, &body)?;
                    }
                }
            }
            Tab::Skills => {
                let members: heapless::Vec<usize, MAX_PARTY> = skilled(party).collect();
                let at = members.iter().position(|&m| m == self.member);
                let mut page = heapless::String::<8>::new();
                if members.len() > 1 {
                    let _ = write!(page, "{}/{}", at.unwrap_or(0) + 1, members.len());
                }
                let member = at.map_or(members.first().copied(), |_| Some(self.member));
                if let Some(m) = member {
                    draw_skills(d, &body, party, m, self.skill_row, &page)?;
                }
            }
            Tab::Cast => {
                let castable = |stats: &Stats, skill| self.castable(stats, skill);
                let (sneak, free) = (self.sneak.is_some(), self.need == Need::Free);
                draw_casts(d, &body, party, (castable, sneak, free), self.cursor)?;
                if self.message_ticks > 0 {
                    self.draw_note(d, &area, &body)?;
                }
            }
            _ => self.draw_list(d, &area, &body, inventory, gold)?,
        }
        Ok((area, body))
    }

    /// The message, in a window over the bottom of `body` in the menu's
    /// `area`, scrolling if it doesn't fit.
    pub(super) fn draw_note<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        body: &Rectangle,
    ) -> Result<(), D::Error> {
        let height = CHAR.height + 8;
        let at = Point::new(
            area.top_left.x,
            body.bottom_right().map_or(0, |p| p.y) - height as i32 + 3,
        );
        let note = Rectangle::new(at, Size::new(area.size.width, height));
        ui::window(d, &note)?;
        let ticks = u32::from(self.message_lasts().saturating_sub(self.message_ticks));
        let width = note.size.width - 10;
        ui::marquee(d, &self.message, at + Point::new(5, 4), width, ticks, WHITE)
    }

    /// The tabs from `left` to `right` at `top`, scrolled so the open one
    /// fits: a small arrow where some are cut off on the left, and what fits
    /// of the next one, faded.
    pub(super) fn draw_tabs<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        (left, right, top): (i32, i32, i32),
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let tabs = self.tabs(party);
        let char = CHAR.width as i32;
        let name = |tab: Tab| match tab {
            // Beside casting, the items.
            Tab::Use if tabs.len() > 1 => "Items",
            Tab::Use => self.title.unwrap_or(tab.name()),
            _ => tab.name(),
        };
        let open = tabs.iter().position(|&tab| tab == self.tab).unwrap_or(0);
        let width = |tabs: &[Tab]| {
            tabs.iter()
                .map(|&t| (name(t).len() as i32 + 1) * char)
                .sum::<i32>()
                - char
        };
        let arrow = 6;
        let mut first = 0;
        while first < open && left + arrow + width(&tabs[first..=open]) > right {
            first += 1;
        }
        let mut x = left;
        if first > 0 {
            ui::left_arrow(d, Point::new(left, top + 4))?;
            x += arrow;
        }
        for &tab in &tabs[first..] {
            let (name, color) = (name(tab), if tab == self.tab { WHITE } else { GREY });
            let end = x + name.len() as i32 * char;
            if end > right + 1 {
                let room =
                    Rectangle::with_corners(Point::new(x, top), Point::new(right + 2, top + 10));
                let mut faded = Dim {
                    inner: &mut d.clipped(&room),
                    light: 4,
                };
                return ui::text(&mut faded, name, Point::new(x, top), color);
            }
            ui::text(d, name, Point::new(x, top), color)?;
            x = end + char;
        }
        Ok(())
    }

    /// The party window, stacked over the items: a row per character with
    /// their sprite, name and what `using` would change, e.g. "HP: 85 ->
    /// 95".
    pub(super) fn draw_targets<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        menu: &Rectangle,
        using: Using,
        party: &[Stats],
        target: usize,
    ) -> Result<(), D::Error> {
        let line = CHAR.height as i32;
        let row = 2 * line + 1;
        let header = line + 5;
        // The one with the cursor gets a line more for each other stat the
        // gear changes, marked with the piece's icon it comes from.
        let others = match (party.get(target), using) {
            (Some(stats), Using::Item(item, _)) => others(stats, item),
            _ => heapless::Vec::new(),
        };
        let all = match using {
            Using::Item(item, _) => ITEMS[item].for_all(),
            Using::Heal { skill, .. } => skills::heals_all(skill),
        };
        let effect = |stats: &Stats| match using {
            Using::Item(item, _) if ITEMS[item].fits(stats.character) => stats.effect_of(item),
            Using::Item(..) => None,
            Using::Heal { power, .. } => {
                let after = match stats.hp {
                    0 => 0,
                    hp => hp.saturating_add(power).min(stats.most_hp()),
                };
                Some(("HP", stats.hp, after))
            }
        };
        let extra = others.len() as i32 * EXTRA;
        let room = menu.size.height as i32 - 18 - 3 - header - 6 - extra;
        let visible = ((room / row).max(1) as usize).min(party.len().max(1));
        let area = Rectangle::new(
            menu.top_left + Point::new(3, 18),
            Size::new(
                menu.size.width.saturating_sub(6),
                (header + visible as i32 * row + extra + 6) as u32,
            ),
        );
        ui::window(d, &area)?;
        let left = area.top_left.x + 8;
        let right = area.top_left.x + area.size.width as i32 - 5;
        let top = area.top_left.y + 4;

        // The name, or for a moment what using it did; how many are left
        // on the right.
        let mut s = heapless::String::<8>::new();
        let name = match using {
            Using::Item(item, count) => {
                let _ = write!(s, "x{count}");
                ITEMS[item].name
            }
            Using::Heal { skill, mp, .. } => {
                let _ = write!(s, "MP {mp}");
                SKILLS[skill].name
            }
        };
        ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        if self.message_ticks > 0 {
            let width = (right - left) as u32 - (s.len() as u32 + 1) * CHAR.width;
            let ticks = u32::from(self.message_lasts().saturating_sub(self.message_ticks));
            ui::marquee(d, &self.message, Point::new(left, top), width, ticks, WHITE)?;
        } else {
            ui::text(d, name, Point::new(left, top), WHITE)?;
            // Mastered beside its plain one, starred.
            if let Using::Heal { skill, .. } = using
                && matches!(SKILLS[skill].kind, Kind::Star { .. } | Kind::Redeem { .. })
            {
                let after = Point::new(
                    left + (name.len() * CHAR.width as usize) as i32 + 1,
                    top + 2,
                );
                skills::star(d, after, skills::YELLOW)?;
            }
        }
        divider(d, &area, top + line + 1)?;

        let first = (target + 1).saturating_sub(visible);
        let mut y = top + header;
        for (i, stats) in party.iter().enumerate().skip(first).take(visible) {
            let sprite = CHARACTERS[usize::from(stats.character)].sprite;
            sprite.draw_tile(d, (0, 0), Point::new(left, y + 2))?;
            let text_at = Point::new(left + 20, y);
            ui::text(d, stats.name, text_at, WHITE)?;
            // Only the one with the cursor shows what it would become, or
            // everyone, for what's for everyone: they all get arrows,
            // blinking, those standing.
            if let Some((label, now, after)) = effect(stats) {
                let after = (i == target || all).then_some(after);
                ui::change(d, text_at + Point::new(0, line), label, now, after)?;
            }
            let blink = (self.shown_ticks / u32::from(ui::BLINK_ARROWS)).is_multiple_of(2);
            if all && stats.hp > 0 && blink {
                ui::cursor(d, Point::new(left - 2, y + line - 1), false)?;
            }
            if i == target && !all {
                ui::cursor(d, Point::new(left - 2, y + line - 1), false)?;
                for (n, &(piece, label, now, after)) in others.iter().enumerate() {
                    let at = Point::new(left + 20, y + row + n as i32 * EXTRA);
                    draw_icon(d, piece, Point::new(left - 4, at.y), line, ICON)?;
                    ui::change(d, at, label, now, Some(after))?;
                }
                y += extra;
            }
            y += row;
        }
        let middle = (left + right) / 2;
        if first > 0 {
            ui::more(d, Point::new(middle, top + line + 1), true)?;
        }
        if first + visible < party.len() {
            let edge = area.bottom_right().map_or(y, |p| p.y - 2);
            ui::more(d, Point::new(middle, edge), false)?;
        }
        Ok(())
    }

    /// Gold, the tab's list of items, and below it a message or what the
    /// item with the cursor is: its description, or in the shop what it
    /// sells for, or what it would do for each of the party.
    /// Row `n` of the list, its top left at `at`: icon, name, count or
    /// price, the cursor. Grey if it can't be used or bought.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_row<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        n: usize,
        at: Point,
        right: i32,
        inventory: &[u8],
        gold: u32,
        usable: usize,
    ) -> Result<(), D::Error> {
        let Some(item) = self.row(inventory, n) else {
            return Ok(());
        };
        let def = &ITEMS[item];
        let picking = self.tab == Tab::Use;
        let unusable = match self.tab {
            Tab::Use => n >= usable,
            Tab::Items => {
                let opens = item == CARD_CASE
                    || item == PAN_FLUTE
                    || (self.escape && def.effect == Effect::Flee)
                    || matches!(def.effect, Effect::Random(_));
                !def.usable() && !opens
            }
            Tab::Buy => gold < u32::from(self.each(item).unwrap_or(0)),
            _ => false,
        };
        let color = if unusable { GREY } else { WHITE };
        draw_icon(d, item, at, ROW, ICON)?;
        let mut s = heapless::String::<12>::new();
        match self.tab {
            // In a shop, the price; how many there are is under the list.
            Tab::Buy => {
                let _ = write!(s, "{}", self.each(item).unwrap_or(0));
                draw_name(d, item, at + Point::new(20, 0), WHITE, |_| false)?;
            }
            Tab::Sell => {
                let _ = write!(s, "{}", def.sell_price().unwrap_or(0));
                draw_name(d, item, at + Point::new(20, 0), color, |_| false)?;
            }
            _ => {
                let _ = write!(s, "x{}", inventory[item]);
                draw_name(d, item, at + Point::new(20, 0), color, |_| false)?;
            }
        }
        ui::text_right(d, &s, Point::new(right, at.y), color)?;
        if n == self.cursor && (!picking || usable > 0) {
            ui::cursor(d, at + Point::new(3, 4), false)?;
        }
        Ok(())
    }

    pub(super) fn draw_list<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        body: &Rectangle,
        inventory: &[u8],
        gold: u32,
    ) -> Result<(), D::Error> {
        let (left, right) = (body.top_left.x, body.bottom_right().unwrap().x);
        let line = CHAR.height as i32;
        let shop = matches!(self.tab, Tab::Buy | Tab::Sell);
        // Below the list: the description, what the item does and, unless
        // picking an item to use, how many there are in a shop and the gold.
        let picking = self.tab == Tab::Use;
        let lines = if picking { 2 } else { 3 };
        let bottom = body.bottom_right().unwrap().y - lines * line;
        divider(d, area, bottom - 4)?;
        let at = |i: i32| Point::new(left, bottom + i * line);
        let usable = self.usable(inventory);

        let list_top = body.top_left.y;
        let visible = ((bottom - 6 - list_top) / ROW).max(1) as usize;
        let first = (self.cursor + 1).saturating_sub(visible);
        for n in first..first + visible {
            let y = list_top + (n - first) as i32 * ROW;
            self.draw_row(d, n, Point::new(left, y), right, inventory, gold, usable)?;
        }

        // A triangle when there's more of the list above; below, what fits
        // of the next row, faded.
        let middle = (left + right) / 2;
        if first > 0 {
            // On the divider under the tabs.
            ui::more(d, Point::new(middle, list_top - 4), true)?;
        }
        let y = list_top + visible as i32 * ROW;
        let room = Rectangle::with_corners(Point::new(left, y), Point::new(right, bottom - 6));
        let mut faded = Dim {
            inner: &mut d.clipped(&room),
            light: 4,
        };
        let next = first + visible;
        self.draw_row(
            &mut faded,
            next,
            Point::new(left, y),
            right,
            inventory,
            gold,
            usable,
        )?;
        // And a triangle on the divider below.
        let total = self.rows(inventory);
        if next < total {
            ui::more(d, Point::new(middle, bottom - 4), false)?;
        }
        let height = (bottom - 6 - list_top) as u32;
        ui::scrollbar(d, right + 3, list_top, height, (first, visible, total))?;

        let width = (right - left) as u32;
        // With nothing that fits there's no cursor, so no item to describe.
        let selected = self
            .row(inventory, self.cursor)
            .filter(|_| !picking || usable > 0);
        let first_line = if self.message_ticks > 0 {
            self.message.as_str()
        } else if picking && usable == 0 {
            "Nothing here fits."
        } else if let Some(item) = selected {
            ITEMS[item].description
        } else if shop {
            "Nothing to sell."
        } else {
            "No items."
        };
        ui::marquee(d, first_line, at(0), width, self.shown_ticks, WHITE)?;
        let mut s = heapless::String::<EFFECT>::new();
        if let Some(item) = selected {
            ITEMS[item].write_effect(&mut s);
            // A dish's boost in battle: its icon after the effect.
            let boost = ITEMS[item].boost.map(boost_icon);
            let room = width.saturating_sub(boost.map_or(0, |_| ICON + 2));
            ui::marquee(d, &s, at(1), room, self.shown_ticks, WHITE)?;
            if let Some(icon) = boost {
                let end = (s.len() as u32 * CHAR.width).min(room) as i32;
                icon.draw_fit(d, at(1) + Point::new(end + 2, -1), Size::new(ICON, ICON))?;
            }
        }
        if picking {
            return Ok(());
        }
        let y = at(2).y;
        if let (true, Some(item)) = (shop, selected) {
            s.clear();
            let _ = write!(s, "Have {}", inventory[item]);
            ui::text(d, &s, at(2), GREY)?;
        }
        // The gold, or Scales: a coin and the amount, on the right.
        s.clear();
        let _ = write!(s, "{gold}");
        ui::text_right(d, &s, Point::new(right, y), WHITE)?;
        let money = self.money().0;
        let coin_x = right - (s.len() as u32 * CHAR.width + 2 + money.size().width) as i32;
        money.draw_all(d, Point::new(coin_x, y + 2))
    }
}

/// Where the menu's window goes on `d`.
pub(super) fn window<D: DrawTarget<Color = Rgb565>>(d: &D) -> Rectangle {
    let size = d.bounding_box().size;
    Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)))
}

/// All about an item, `have` of it, in a window over `area`: its icon,
/// name and how many, its rings `filled` where a weapon's are; the whole
/// description; what it does; then what it would do for each of the
/// party, gear or food, a line for each stat.
pub(super) fn draw_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    item: usize,
    have: u8,
    party: &[Stats],
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let def = &ITEMS[item];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let description = || dialogue::lines(def.description, columns);
    let mut effect = heapless::String::<EFFECT>::new();
    def.write_effect(&mut effect);
    let does = || dialogue::lines(&effect, columns);
    let effects = || {
        party
            .iter()
            .filter(|stats| def.fits(stats.character))
            .filter_map(|stats| Some((stats, stats.effect_of(item)?, others(stats, item))))
    };
    // As tall as what's in it, in the middle of the menu.
    let rows = (description().count() + does().count()) as i32;
    let changes = effects()
        .map(|(.., others)| 1 + others.len() as i32)
        .sum::<i32>();
    let height = 5 + ROW + 4 + rows * line + if changes > 0 { 4 + changes * line } else { 0 } + 3;
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    draw_icon(d, item, Point::new(left - 6, y), ROW, ICON)?;
    draw_name(d, item, Point::new(left + 14, y), WHITE, filled)?;
    if have > 0 {
        let mut s = heapless::String::<4>::new();
        let _ = write!(s, "x{have}");
        ui::text_right(d, &s, Point::new(right, y), GREY)?;
    }
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    for text in description() {
        ui::text(d, text, Point::new(left, y), WHITE)?;
        y += line;
    }
    let mut end = left;
    for text in does() {
        ui::text(d, text, Point::new(left, y), GREY)?;
        end = left + text.len() as i32 * CHAR.width as i32 + 2;
        y += line;
    }
    // A dish's boost in battle: its icon after the effect.
    if let Some(boost) = def.boost {
        let at = Point::new(end, y - line - 1);
        boost_icon(boost).draw_fit(d, at, Size::new(ICON, ICON))?;
    }
    if changes > 0 {
        divider(d, &window, y + 1)?;
        y += 4;
        for (stats, (label, now, after), others) in effects() {
            let name: heapless::String<4> = stats.name.chars().take(4).collect();
            ui::text(d, &name, Point::new(left, y), WHITE)?;
            let at = |y| Point::new(left + 5 * CHAR.width as i32, y);
            ui::change(d, at(y), label, now, Some(after))?;
            y += line;
            for (_, label, now, after) in others {
                ui::change(d, at(y), label, now, Some(after))?;
                y += line;
            }
        }
    }
    Ok(())
}

/// The Equip tab for a character: name, `page` (like "1/3"), sprite, then
/// each piece of gear and the scrolls in the weapon on lines under it, as
/// in the Skills tab; scrolling from the row first shown, kept in
/// `rows.1`, so the cursor on `rows.0` shows.
pub(super) fn draw_equip<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    (cursor, first): (Option<usize>, &Cell<usize>),
    page: &str,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    draw_header(d, body, stats, page, Paging::Sideways(cursor.is_some()))?;
    let rows = equip_rows(stats);
    let list_top = top + HEADER;
    let visible = ((bottom + 1 - list_top) / (ROW + 1)).max(1) as usize;
    // As before, moved only as far as the cursor needs.
    let mut shown = first.get().min(rows.len().saturating_sub(visible));
    if let Some(cursor) = cursor {
        shown = shown.min(cursor).max((cursor + 1).saturating_sub(visible));
    }
    first.set(shown);
    let line = left + 5;
    for (n, &row) in rows.iter().enumerate().skip(shown).take(visible) {
        let y = list_top + (n - shown) as i32 * (ROW + 1);
        let x = match row {
            EquipRow::Gear(slot) => {
                let kind = SLOTS[slot];
                match stats.worn(kind) {
                    // Its slots' dots, filled as they are; grey, cursed,
                    // as it won't come off.
                    Some(item) => {
                        skills::crisp(d, ITEMS[item].icon, Point::new(left, y))?;
                        let color = if items::cursed(item) { GREY } else { WHITE };
                        let filled = |n: usize| match kind {
                            Slot::Weapon => stats.scrolls[n].is_some(),
                            _ => stats.charm.is_some(),
                        };
                        draw_name(d, item, Point::new(left + 14, y + 1), color, filled)?;
                    }
                    None => ui::text(d, kind.name(), Point::new(left + 14, y + 1), GREY)?,
                }
                left
            }
            // Burned into an accessory: grey, as in a weapon.
            EquipRow::Burned(slot, n) => {
                let burned = stats.worn(SLOTS[slot]).map_or(&[][..], |i| ITEMS[i].burned);
                let x = branch(d, line, y, n + 1 == burned.len())?;
                if let Some(&scroll) = burned.get(n) {
                    let scroll = &ITEMS[usize::from(scroll)];
                    skills::crisp(d, scroll.icon, Point::new(x, y))?;
                    ui::text(d, scroll.name, Point::new(x + 14, y + 1), GREY)?;
                }
                x
            }
            // The charm's, purifying: a bar draining as it goes.
            EquipRow::Charm => {
                let x = branch(d, line, y, true)?;
                match (stats.purifying(), stats.charm) {
                    (Some((scroll, left)), _) => {
                        skills::crisp(d, ITEMS[scroll].icon, Point::new(x, y))?;
                        let at = Point::new(x + 14, y + 1);
                        ui::text(d, ITEMS[scroll].name, at, WHITE)?;
                        let width = ITEMS[scroll].name.len() as u32 * CHAR.width;
                        let under = at + Point::new(0, CHAR.height as i32);
                        skills::bar(d, under, width, left)?;
                    }
                    // The Empty Scroll, waiting.
                    (None, Some(charm)) => {
                        let scroll = &ITEMS[usize::from(charm.scroll)];
                        skills::crisp(d, scroll.icon, Point::new(x, y))?;
                        ui::text(d, scroll.name, Point::new(x + 14, y + 1), WHITE)?;
                    }
                    (None, None) => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", Point::new(x + 14, y + 1), GREY)?;
                    }
                }
                x
            }
            EquipRow::Scroll(slot) => {
                let x = branch(d, line, y, slot + 1 == stats.slots())?;
                match stats.scrolls[slot] {
                    Some(socketed) => {
                        let scroll = usize::from(socketed.scroll);
                        skills::crisp(d, ITEMS[scroll].icon, Point::new(x, y))?;
                        // A spell they know already: mastering it, or
                        // doing nothing.
                        let learning = stats.learning(slot).or(stats.mastering(slot));
                        let color = if learning.is_some() { WHITE } else { GREY };
                        let at = Point::new(x + 14, y + 1);
                        ui::text(d, ITEMS[scroll].name, at, color)?;
                        if let Some((_, progress)) = learning {
                            let width = ITEMS[scroll].name.len() as u32 * CHAR.width;
                            let under = at + Point::new(0, CHAR.height as i32);
                            skills::bar(d, under, width, progress)?;
                        }
                    }
                    None => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", Point::new(x + 14, y + 1), GREY)?;
                    }
                }
                x
            }
        };
        if cursor == Some(n) {
            ui::cursor(d, Point::new(x - 2, y + 6), false)?;
        }
    }
    let height = visible as u32 * (ROW as u32 + 1);
    ui::scrollbar(d, right + 3, list_top, height, (shown, visible, rows.len()))?;
    Ok(())
}

/// On a line from the icon of the piece above, at `line`, for a row at
/// `y`: ├ to the next one, └ for the `last`. Where the row's icon goes.
pub(super) fn branch<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    line: i32,
    y: i32,
    last: bool,
) -> Result<i32, D::Error> {
    let middle = y + 6;
    let end = if last { middle } else { y + ROW + 1 };
    let down = Rectangle::with_corners(Point::new(line, y - 1), Point::new(line, end));
    d.fill_solid(&down, GREY)?;
    let across = Rectangle::with_corners(Point::new(line, middle), Point::new(line + 5, middle));
    d.fill_solid(&across, GREY)?;
    Ok(line + 8)
}

/// A character: sprite, name and stats; `page` like "1/3" for which one
/// of the party it is.
/// How a tab goes through the party: down at its top, or left and right
/// in its list (`true` while the cursor is in it).
#[derive(Clone, Copy)]
pub(super) enum Paging {
    Down,
    Sideways(bool),
}

/// The top of the Status, Equip and Skills tabs: a character's sprite,
/// name and the elements they're at home in, and on the right `page`
/// (like "1/3"), always in the same place: an arrow under it, or either
/// side of it, says how to go to the others. Under the name there's room
/// for a line; the rest starts [`HEADER`] lower.
pub(super) fn draw_header<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    page: &str,
    paging: Paging,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let right = body.bottom_right().map_or(left, |p| p.x);
    let char = CHAR.width as i32;
    let sprite = CHARACTERS[usize::from(stats.character)].sprite;
    sprite.draw_tile(d, (0, 0), Point::new(left, top + 1))?;
    let side = Point::new(left + 20, top);
    ui::text(d, stats.name, side, WHITE)?;
    let mut x = side.x + (stats.name.len() as i32 + 1) * char;
    for home in skills::leaning(stats) {
        skills::crisp(d, skills::home_icon(home), Point::new(x, top - 1))?;
        x += 13;
    }
    if page.is_empty() {
        return Ok(());
    }
    // Room for an arrow on the right.
    let end = right - 5;
    ui::text_right(d, page, Point::new(end, top), GREY)?;
    let start = end - page.len() as i32 * char;
    match paging {
        Paging::Down => ui::arrow(d, Point::new((start + end) / 2, top + 13), true),
        Paging::Sideways(true) => {
            ui::left_arrow(d, Point::new(start - 5, top + 4))?;
            ui::arrow(d, Point::new(right, top + 4), false)
        }
        Paging::Sideways(false) => Ok(()),
    }
}

pub(super) fn draw_status<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    page: &str,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let line = CHAR.height as i32 + 1;
    let mut s = heapless::String::<24>::new();
    let mut text = |d: &mut D, at: Point, color, args: core::fmt::Arguments| {
        s.clear();
        let _ = s.write_fmt(args);
        ui::text(d, &s, at, color)
    };
    let right = body.bottom_right().map_or(left, |p| p.x);
    draw_header(d, body, stats, page, Paging::Down)?;
    // Two columns: HP, MP; attack, defence, speed with gear.
    let rows = [
        (
            format_args!("HP {}/{}", stats.hp, stats.most_hp()),
            Stat::Attack,
        ),
        (
            format_args!("MP {}/{}", stats.mp, stats.most_mp()),
            Stat::Defense,
        ),
        (format_args!(""), Stat::Speed),
        (format_args!(""), Stat::Luck),
    ];
    for (n, (left_column, stat)) in rows.into_iter().enumerate() {
        let y = top + (n as i32 + 2) * line;
        text(d, Point::new(left, y), WHITE, left_column)?;
        // "HP 999/999" fits on the left; two digits after the label.
        let label = Point::new(right - 6 * CHAR.width as i32, y);
        ui::text(d, stat.label(), label, WHITE)?;
        let mut value = heapless::String::<6>::new();
        let _ = write!(value, "{}", stats.get(stat));
        ui::text_right(d, &value, Point::new(right, y), WHITE)?;
    }
    Ok(())
}

/// The window over the status screen listing what can go in `slot`:
/// Remove, then the pieces in the bag that fit, the cursor on `pick`, and
/// at the bottom, as in the item list, the piece's description and under
/// it what it would do, e.g. "ATK: 12 → 17".
pub(super) fn draw_gear<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    menu: &Rectangle,
    (inventory, stats): (&[u8], &Stats),
    (slot, pick): (Slot, usize),
    ticks: u32,
) -> Result<(), D::Error> {
    let line = CHAR.height as i32;
    let header = line + 6;
    // What the choice would do: the piece's stat, or the worn one's; and
    // if what comes off raised another stat, that too, with its icon.
    let picked = pick
        .checked_sub(1)
        .and_then(|n| fitting(inventory, slot, stats.character).nth(n));
    let change = match picked {
        Some(item) => stats.effect_of(item),
        None => stats.worn(slot).and_then(|item| {
            let Effect::Equip(_, stat, _) = ITEMS[item].effect else {
                return None;
            };
            let mut bare = *stats;
            bare.gear[slot as usize] = None;
            Some((stat.label(), stats.get(stat), bare.get(stat)))
        }),
    };
    // Then each other stat it changes, with the piece's icon it comes from.
    let others = stats.side_effects(slot, picked);
    // Under them, the piece's description.
    let footer = line + 6 + others.len() as i32 * EXTRA + if others.is_empty() { 0 } else { 2 };
    let footer = footer + line + 3;
    let entries = 1 + fitting(inventory, slot, stats.character).count();
    let area = picker(menu);
    let room = area.size.height as i32 - header - footer - 4;
    let visible = (room / ROW).max(1) as usize;
    ui::window(d, &area)?;
    let left = area.top_left.x + 9;
    let right = area.top_left.x + area.size.width as i32 - 5;
    let top = area.top_left.y + 4;
    ui::text(d, slot.name(), Point::new(left - 1, top), WHITE)?;
    divider(d, &area, top + line + 1)?;

    let first = (pick + 1).saturating_sub(visible);
    let rows = core::iter::once(None).chain(fitting(inventory, slot, stats.character).map(Some));
    for (i, item) in rows.enumerate().skip(first).take(visible) {
        let y = top + header + (i - first) as i32 * ROW;
        match item {
            None => ui::text(d, "Remove", Point::new(left + 13, y), GREY)?,
            Some(item) => {
                draw_icon(d, item, Point::new(left - 7, y), ROW, ICON)?;
                draw_name(d, item, Point::new(left + 13, y), WHITE, |_| false)?;
            }
        }
        if i == pick {
            ui::cursor(d, Point::new(left - 5, y + 4), false)?;
        }
    }

    let bottom = top + header + visible as i32 * ROW + 2;
    divider(d, &area, bottom)?;
    let middle = (left + right) / 2;
    if first > 0 {
        ui::more(d, Point::new(middle, top + line + 1), true)?;
    }
    if first + visible < entries {
        ui::more(d, Point::new(middle, bottom), false)?;
    }
    let list_top = top + header;
    let height = (bottom - 2 - list_top) as u32;
    ui::scrollbar(d, right + 2, list_top, height, (first, visible, entries))?;
    let at = Point::new(left - 1, bottom + 3);
    if let Some(item) = picked {
        let width = (right - left + 2) as u32;
        let text = ITEMS[item].description;
        ui::marquee(d, text, at, width, ticks, WHITE)?;
    }
    let at = at + Point::new(0, line + 1);
    if let Some((label, now, after)) = change {
        ui::change(d, at, label, now, Some(after))?;
    }
    // Each with the icon of the piece it comes from.
    for (n, &(piece, label, now, after)) in others.iter().enumerate() {
        let y = at.y + line + 1 + n as i32 * EXTRA;
        draw_icon(d, piece, Point::new(left - 7, y), line, ICON)?;
        ui::change(d, Point::new(left + 13, y), label, now, Some(after))?;
    }
    Ok(())
}

/// What else gear `item` would change for `stats`, see
/// [`Stats::side_effects`]; nothing for what isn't gear.
pub(super) fn others(
    stats: &Stats,
    item: usize,
) -> heapless::Vec<(usize, &'static str, u16, u16), 2> {
    match ITEMS[item].effect {
        Effect::Equip(slot, ..) => stats.side_effects(slot, Some(item)),
        _ => heapless::Vec::new(),
    }
}

/// The spells to cast, in `body`: for each one in the party who knows any,
/// a line with their name, dots, and their MP; their spells under it as in
/// battle (at 0 MP if `free`), grey where they do nothing or there isn't
/// the MP. The cursor on spell `cursor`, scrolled to show it; what fits of
/// the next row, faded.
pub(super) fn draw_casts<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    party: &[Stats],
    (castable, sneak, free): (impl Fn(&Stats, usize) -> bool, bool, bool),
    cursor: usize,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    let line = CHAR.height as i32 + 2;
    let casts = casts(party, sneak);
    // Each row's top from the list's, a character's line before their
    // first spell, a gap before the next character's.
    let mut ys: heapless::Vec<(i32, Option<usize>), { MAX_PARTY * (SKILL_COUNT + 1) }> =
        heapless::Vec::new();
    let mut y = 0;
    for (i, &(m, _)) in casts.iter().enumerate() {
        if i == 0 || casts[i - 1].0 != m {
            if i > 0 {
                y += 3;
            }
            let _ = ys.push((y, None));
            y += line;
        }
        let _ = ys.push((y, Some(i)));
        y += ROW + 1;
    }
    let height = y;
    // Scrolled so the cursor's row shows, and its character's line if it
    // can.
    let room = bottom + 1 - top;
    let at = ys.iter().position(|&(_, n)| n == Some(cursor)).unwrap_or(0);
    let row_bottom = ys.get(at).map_or(0, |&(y, _)| y + ROW);
    let mut scroll = (row_bottom - room).max(0);
    if let Some(&(y, None)) = at.checked_sub(1).and_then(|h| ys.get(h)) {
        scroll = scroll.min(y);
    }
    let clip = Rectangle::with_corners(Point::new(left - 4, top), Point::new(right + 4, bottom));
    let mut s = heapless::String::<8>::new();
    let mut header = None;
    for &(y, row) in &ys {
        let y = top + y - scroll;
        let faded = y + ROW > bottom + 1;
        let mut d = Dim {
            inner: &mut d.clipped(&clip),
            light: if faded { 4 } else { 8 },
        };
        match row {
            None => header = Some(y),
            Some(n) => {
                let (m, skill) = casts[n];
                let stats = &party[m];
                // Their line, once.
                if let Some(y) = header.take() {
                    draw_caster(&mut d, stats, (left, right, y))?;
                }
                let price = stats.price(skill, None);
                s.clear();
                let _ = write!(s, "{}", if free { 0 } else { price.amount() });
                let color = if castable(stats, skill) { WHITE } else { GREY };
                let after = [(s.as_str(), color), (price.unit(), GREY)];
                let row = (skill, None, stats.starred(skill));
                skills::draw_row(&mut d, row, color, (left + 6, right, y), after)?;
                if n == cursor {
                    ui::cursor(&mut d, Point::new(left + 4, y + 6), false)?;
                }
            }
        }
    }
    let shown = (room.max(0) as usize).min(height.max(1) as usize);
    let total = height.max(1) as usize;
    ui::scrollbar(
        d,
        right + 3,
        top,
        room.max(0) as u32,
        (scroll.max(0) as usize, shown, total),
    )
}

/// A caster's line: their name, a dotted line, and the MP they have.
pub(super) fn draw_caster<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    stats: &Stats,
    (left, right, y): (i32, i32, i32),
) -> Result<(), D::Error> {
    let char = CHAR.width as i32;
    ui::text(d, stats.name, Point::new(left, y), WHITE)?;
    let label = right - 2 * char;
    ui::text(d, "MP", Point::new(label, y), GREY)?;
    let mut s = heapless::String::<8>::new();
    let _ = write!(s, "{}", stats.mp);
    ui::text_right(d, &s, Point::new(label - 3, y), WHITE)?;
    let from = left + (stats.name.len() as i32 + 1) * char;
    let to = label - 3 - (s.len() as i32 + 1) * char;
    for x in (from..=to).step_by(2) {
        d.fill_solid(&Rectangle::new(Point::new(x, y + 4), Size::new(1, 1)), GREY)?;
    }
    Ok(())
}

/// Item `item`'s name at `at`, `color`, and if it's a weapon with slots,
/// them after it, filled where `filled` says.
pub(super) fn draw_name<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    item: usize,
    at: Point,
    color: Rgb565,
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let def = &ITEMS[item];
    ui::text(d, def.name, at, color)?;
    let after = at + Point::new(def.name.len() as i32 * CHAR.width as i32 + 3, 0);
    // A burned-in scroll's always filled.
    let burned = def.burned.len();
    skills::dots(d, after, usize::from(def.slots), |n| {
        n < burned || filled(n)
    })
}

/// The Skills tab for party member `m`: the [`draw_header`], their MP
/// under the name; then their spells and the doubles they'd do with each of
/// the others, the cursor on `row` (not counting sections).
pub(super) fn draw_skills<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    party: &[Stats],
    m: usize,
    row: Option<usize>,
    page: &str,
) -> Result<(), D::Error> {
    let Some(stats) = party.get(m) else {
        return Ok(());
    };
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    let char = CHAR.width as i32;
    draw_header(d, body, stats, page, Paging::Sideways(row.is_some()))?;
    let mut s = heapless::String::<12>::new();
    let at = Point::new(left + 20, top + 10);
    ui::text(d, "MP", at, GREY)?;
    let _ = write!(s, "{}/{}", stats.mp, stats.most_mp());
    ui::text(d, &s, at + Point::new(3 * char, 0), WHITE)?;

    let lines = skill_lines(party, m);
    let list_top = top + HEADER;
    let room = bottom + 1 - list_top;
    // The line with the cursor, and as many before it as fit with it.
    let at = row.and_then(|row| {
        let mut rows = lines.iter().enumerate().filter(|(_, l)| l.row());
        rows.nth(row).map(|(n, _)| n)
    });
    let mut first = 0;
    if let Some(at) = at {
        first = at;
        let mut used = lines[at].height();
        while first > 0 && used + lines[first - 1].height() <= room {
            first -= 1;
            used += lines[first].height();
        }
    }
    let mut y = list_top;
    let mut shown = 0;
    for (n, &line) in lines.iter().enumerate().skip(first) {
        if y + line.height() > bottom + 1 {
            break;
        }
        s.clear();
        match line {
            SkillLine::Spell(skill, progress) => {
                let price = stats.price(skill, progress);
                let _ = write!(s, "{}", price.amount());
                // Grey without the MP (or HP) for it.
                let short = !stats.affords(price);
                let after = [
                    (s.as_str(), if short { GREY } else { WHITE }),
                    (price.unit(), GREY),
                ];
                let color = match () {
                    _ if short => GREY,
                    _ if usable_here(stats, skill, progress) => YELLOW,
                    _ => WHITE,
                };
                let row = (skill, progress, stats.starred(skill));
                skills::draw_row(d, row, color, (left + 6, right, y), after)?;
            }
            // "with Rin", dotted out to the right.
            SkillLine::With(partner) => {
                let _ = write!(s, "with {}", party[partner].name);
                ui::text(d, &s, Point::new(left, y + 1), GREY)?;
                let from = left + (s.len() as i32 + 1) * char;
                for x in (from..=right).step_by(2) {
                    d.fill_solid(&Rectangle::new(Point::new(x, y + 6), Size::new(1, 1)), GREY)?;
                }
            }
            // Both their MP, grey if either is short.
            SkillLine::Double(double, with) => {
                let Some((own, partner, theirs)) = skills::shares(party, m, double, Some(with))
                else {
                    continue;
                };
                let _ = write!(s, "{own}+{theirs}");
                let short = !stats.affords(own) || !party[partner].affords(theirs);
                let color = if short { GREY } else { WHITE };
                let after = [(s.as_str(), color), ("MP", GREY)];
                skills::draw_row(d, (double, None, false), color, (left + 6, right, y), after)?;
            }
        }
        if at == Some(n) {
            ui::cursor(d, Point::new(left + 4, y + 6), false)?;
        }
        y += line.height();
        shown += 1;
    }
    let height = (bottom - list_top) as u32;
    ui::scrollbar(d, right + 3, list_top, height, (first, shown, lines.len()))
}

/// All about a scroll for what it does to whoever wears it, dark, bad or
/// an accessory's, in a window over `area` as [`draw_skill_details`] has it: its icon and name, its
/// description, what it does to whoever wears it, and where a skill's says
/// how far it's learnt, "Cursed", or what it purifies into; in a charm,
/// the AP left to purify it, `purifying`, a bar draining as it goes.
pub(super) fn draw_worn_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    scroll: usize,
    purifying: Option<Progress>,
) -> Result<(), D::Error> {
    let def = &ITEMS[scroll];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let mut effect = heapless::String::<32>::new();
    match def.gives() {
        true => _ = def.write_passive(&mut effect),
        false => def.write_effect(&mut effect),
    }
    let mut status = heapless::String::<32>::new();
    let color = match def.purifies {
        Some(clean) => {
            let verb = if purifying.is_some() {
                "Purifying"
            } else {
                "Purifies"
            };
            let _ = write!(status, "{verb} into {}", ITEMS[usize::from(clean)].name);
            WHITE
        }
        None if def.curse.is_some() => {
            let _ = status.push_str("Cursed");
            ui::VIOLET
        }
        None => {
            let _ = status.push_str("Burned in");
            WHITE
        }
    };
    let lines = || {
        let about = dialogue::lines(def.description, columns).map(|t| (t, WHITE));
        let effect = dialogue::lines(&effect, columns).map(|t| (t, GREY));
        let status = dialogue::lines(&status, columns).map(move |t| (t, color));
        about.chain(effect).chain(status)
    };
    let rows = lines().count() + usize::from(purifying.is_some());
    let height = 5 + ROW + 4 + rows as i32 * line + 3;
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    skills::crisp(d, def.icon, Point::new(left, y))?;
    ui::text(d, def.name, Point::new(left + 14, y + 1), WHITE)?;
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    for (text, color) in lines() {
        ui::text(d, text, Point::new(left, y), color)?;
        y += line;
    }
    // The AP left, counting down, beside the bar.
    if let Some(p) = purifying {
        let mut numbers = heapless::String::<16>::new();
        let _ = write!(numbers, "{} AP", p.ap);
        ui::text_right(d, &numbers, Point::new(right, y), WHITE)?;
        let width = (right - left - numbers.len() as i32 * CHAR.width as i32 - 4).max(0);
        skills::bar(
            d,
            Point::new(left, y + CHAR.height as i32 / 2),
            width as u32,
            p,
        )?;
    }
    Ok(())
}

/// A line of [`draw_skill_details`]: text, a learning or mastering bar, a
/// divider, or a double and whom it's done with.
pub(super) enum Detail<'a> {
    Text(&'a str, Rgb565),
    Bar(Progress),
    Divider,
    Double(usize, usize),
}

/// All about what party member `member`'s Skills or Equip tab `shown`, in
/// a window over `area`: a scroll in a slot, a skill they can cast, a
/// double, or a scroll lent by what they wear ("DEF +6", where a slot's
/// says "Learn DEF +6"). Its
/// icon, name and MP; the description; what it does for them, by their
/// affinity, and its rank; how far it's learnt or mastered, in numbers;
/// and the doubles they can do with it in this party, whatever the MP.
/// What mastering it brings stays a surprise. What's under the name
/// scrolls from line `scroll.0`, and sets `scroll.1` to the furthest it
/// can.
pub(super) fn draw_skill_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    party: &[Stats],
    (member, shown): (usize, About),
    scroll: (usize, &Cell<usize>),
) -> Result<(), D::Error> {
    let Some(stats) = party.get(member) else {
        return Ok(());
    };
    let (skill, progress, with) = match shown {
        About::Slot(n) => {
            let Some(skill) = stats.scrolls[n].and_then(|s| skills::taught(usize::from(s.scroll)))
            else {
                return Ok(());
            };
            (skill, stats.learning(n).or(stats.mastering(n)), None)
        }
        // A skill: being learnt, or mastered by a scroll in a slot.
        About::Spell(n) => match stats.spells().get(n) {
            Some(&(skill, progress)) => {
                let mastering = (0..stats.slots())
                    .find_map(|n| stats.mastering(n).filter(|&(s, _)| s == skill));
                (skill, progress.map(|p| (skill, p)).or(mastering), None)
            }
            None => return Ok(()),
        },
        About::Double(double, with) => (double, None, Some(with)),
        About::Lent(scroll) => match skills::taught(scroll) {
            Some(skill) => (skill, None, None),
            None => return Ok(()),
        },
        About::Gear(_) => return Ok(()),
        About::Worn(scroll) => return draw_worn_details(d, area, scroll, None),
        About::Charm => {
            return match stats.purifying() {
                Some((scroll, left)) => draw_worn_details(d, area, scroll, Some(left)),
                None => Ok(()),
            };
        }
    };
    // A double: with whom, and both their MP.
    let shares = skills::shares(party, member, skill, with);
    let progress = progress.map(|(_, p)| p);
    let def = &SKILLS[skill];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let about = || dialogue::lines(def.about, columns);
    // What it does for them, then its rank: none for a gain.
    let mut does = heapless::String::<32>::new();
    let learning = progress.filter(|p| !p.mastery);
    let power = stats.power(skill, learning);
    let rank = stats.rank(skill);
    let _ = match def.kind {
        Kind::Spell(spell, _) => write!(does, "{power} {} damage, rank {rank}", spell.name()),
        Kind::Heal(_) => write!(does, "Heals {power} HP, rank {rank}"),
        Kind::Mirror(_) => write!(does, "Reflects spells {power} turns"),
        Kind::Sap(_) => write!(does, "Draws {power} MP, rank {rank}"),
        Kind::Boost(boost) => write!(
            does,
            "{} for {} turns",
            boost.name(),
            crate::battle::BOOST_TURNS
        ),
        Kind::Steal if stats.mastered(skill) => write!(does, "Two goes at the rarest"),
        Kind::Steal => write!(does, "Takes an item a foe has"),
        Kind::Card => write!(does, "A foe's card, likelier weak"),
        Kind::Call => write!(does, "A monster by its card"),
        Kind::Scan => write!(does, "Sees into a foe, a mind"),
        Kind::Redeem { .. } => write!(does, "A card for its two items"),
        Kind::Reveal { .. } => write!(does, "Shows what's hidden"),
        Kind::Tech(_, reach) => {
            let reach = match () {
                _ if reach.line() => ", a line",
                _ if reach.zone() => ", a zone",
                _ => "",
            };
            write!(does, "{power}% of a hit{reach}, rank {rank}")
        }
        Kind::Star { .. } if skills::heals(skill) => {
            write!(does, "Heals {power} HP each, rank {rank}")
        }
        Kind::Star { of, .. } => {
            let element = SKILLS[of].element().map_or("", items::Spell::name);
            write!(does, "{power} {element} damage each, rank {rank}")
        }
        // Learnt, it's for good; lent, while it's worn.
        Kind::Gain(growth, n) if matches!(shown, About::Lent(_)) => {
            write!(does, "{} +{n}", growth.short())
        }
        Kind::Gain(growth, n) => write!(does, "Learn {} +{n}", growth.short()),
        // Healing everyone: how much, as their partner heals.
        Kind::Double { .. } if skills::mends(skill) => match shares {
            Some((_, partner, _)) => {
                let hp = skills::mend_hp(party, member, skill, with).unwrap_or(power);
                write!(does, "Heals {hp} HP each, with {}", party[partner].name)
            }
            None => write!(does, "Heals each, rank {rank}"),
        },
        Kind::Double { spell, .. } => {
            let element = SKILLS[spell].element().map_or("", items::Spell::name);
            match shares {
                Some((_, partner, _)) => write!(
                    does,
                    "{power}% {element}, rank {rank}, with {}",
                    party[partner].name
                ),
                None => write!(does, "{power}% {element}, rank {rank}"),
            }
        }
    };
    let does = || dialogue::lines(&does, columns);
    // How far along: learning or mastering, the numbers beside the bar;
    // or mastered.
    let along = match progress {
        Some(p) if p.mastery => "Mastering",
        Some(_) => "Learning",
        None if stats.mastered(skill) => "Mastered",
        // Lent by a weapon, not learnt.
        None if stats.learnt[skill] == 0
            && (0..skills::MAX_SLOTS).any(|n| stats.lent(n) == Some(skill)) =>
        {
            "Lent while held"
        }
        None => "",
    };

    // The doubles they can do with it, and with whom.
    let doubles: heapless::Vec<(usize, usize), 8> = (0..crate::assets::SKILL_COUNT)
        .filter(|&double| {
            matches!(SKILLS[double].kind, Kind::Double { tech, spell, .. } if skill == tech || skill == spell)
        })
        .flat_map(|double| skills::partners(party, member, double).map(move |p| (double, p)))
        .collect();
    // Under the name, a line at a time, to scroll through.
    let mut body: heapless::Vec<Detail, 48> = heapless::Vec::new();
    let texts = about().map(|t| (t, WHITE)).chain(does().map(|t| (t, GREY)));
    body.extend(texts.map(|(text, color)| Detail::Text(text, color)));
    match progress {
        Some(p) => {
            let _ = body.push(Detail::Text(along, WHITE));
            let _ = body.push(Detail::Bar(p));
        }
        // Mastered in yellow; lent in white, as for one being learnt.
        None if along == "Mastered" => {
            let _ = body.push(Detail::Text(along, YELLOW));
        }
        None if !along.is_empty() => {
            let _ = body.push(Detail::Text(along, WHITE));
        }
        None => {}
    }
    if !doubles.is_empty() {
        let _ = body.push(Detail::Divider);
        let _ = body.push(Detail::Text("Doubles with", GREY));
        body.extend(
            doubles
                .iter()
                .map(|&(double, partner)| Detail::Double(double, partner)),
        );
    }
    let tall = |detail: &Detail| match detail {
        Detail::Divider => 4,
        Detail::Double(..) => ROW,
        Detail::Text(..) | Detail::Bar(_) => line,
    };
    // As tall as what's in it, up to the menu's height: then it scrolls,
    // up to where the last line shows.
    let head = 5 + ROW + 4;
    let all: i32 = body.iter().map(tall).sum();
    let height = (head + all + 3).min(area.size.height as i32 - 4);
    let room = height - head - 3;
    let (mut most, mut fits) = (body.len(), 0);
    while most > 0 && fits + tall(&body[most - 1]) <= room {
        most -= 1;
        fits += tall(&body[most]);
    }
    scroll.1.set(most);
    let first = scroll.0.min(most);
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    let mut s = heapless::String::<8>::new();
    match (def.kind, shares) {
        (Kind::Gain(..), _) => {}
        (Kind::Double { .. }, Some((own, _, theirs))) => {
            let _ = write!(s, "{own}+{theirs} MP");
        }
        _ => {
            let price = stats.price(skill, learning);
            let _ = write!(s, "{} {}", price.amount(), price.unit());
        }
    }
    let row = (skill, None, stats.starred(skill));
    skills::draw_row(d, row, WHITE, (left, right, y), [("", GREY), (&s, GREY)])?;
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    let (body_top, mut shown) = (y, 0);
    for detail in body.iter().skip(first) {
        if y + tall(detail) > body_top + room {
            break;
        }
        match *detail {
            Detail::Text(text, color) => ui::text(d, text, Point::new(left, y), color)?,
            // The numbers beside the bar.
            Detail::Bar(p) => {
                let mut numbers = heapless::String::<16>::new();
                let unit = if p.mastery { "" } else { " AP" };
                let _ = write!(numbers, "{}/{}{unit}", p.ap, p.needed);
                ui::text_right(d, &numbers, Point::new(right, y), WHITE)?;
                let width = (right - left - numbers.len() as i32 * CHAR.width as i32 - 4).max(0);
                let at = Point::new(left, y + CHAR.height as i32 / 2);
                skills::bar(d, at, width as u32, p)?;
            }
            Detail::Divider => divider(d, &window, y + 1)?,
            // With whom, on the right.
            Detail::Double(double, partner) => {
                let with = [("", GREY), (party[partner].name, GREY)];
                skills::draw_row(d, (double, None, false), WHITE, (left, right, y), with)?;
            }
        }
        y += tall(detail);
        shown += 1;
    }
    ui::scrollbar(
        d,
        right + 3,
        body_top,
        room as u32,
        (first, shown, body.len()),
    )?;
    Ok(())
}

/// The window over the Skills tab listing what can go in weapon slot
/// `slot`: Remove, then the scrolls in the bag, the cursor on `pick`; and
/// at the bottom the skill it teaches.
pub(super) fn draw_scrolls<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    menu: &Rectangle,
    (inventory, stats): (&[u8], &Stats),
    (slot, pick): (usize, usize),
    ticks: u32,
) -> Result<(), D::Error> {
    let line = CHAR.height as i32;
    let header = line + 6;
    let footer = ROW + 6;
    let entries = 1 + scrolls(inventory, slot).count();
    let area = picker(menu);
    let room = area.size.height as i32 - header - footer - 4;
    let visible = (room / ROW).max(1) as usize;
    ui::window(d, &area)?;
    let left = area.top_left.x + 9;
    let right = area.top_left.x + area.size.width as i32 - 5;
    let top = area.top_left.y + 4;
    let mut s = heapless::String::<16>::new();
    let _ = match stats.worn(Slot::Accessory).filter(|_| slot >= CHARM) {
        Some(charm) => s.push_str(ITEMS[charm].name).map_err(|_| core::fmt::Error),
        None => write!(s, "Weapon slot #{}", slot + 1),
    };
    ui::text(d, &s, Point::new(left - 1, top), WHITE)?;
    divider(d, &area, top + line + 1)?;

    let first = (pick + 1).saturating_sub(visible);
    let rows = core::iter::once(None).chain(scrolls(inventory, slot).map(Some));
    let takes = |item| slot >= CHARM || stats.takes(item);
    for (i, item) in rows.enumerate().skip(first).take(visible) {
        let y = top + header + (i - first) as i32 * ROW;
        match item {
            None => ui::text(d, "Remove", Point::new(left + 13, y), GREY)?,
            // Grey where it can't go.
            Some(item) => {
                let color = if takes(item) { WHITE } else { GREY };
                skills::crisp(d, ITEMS[item].icon, Point::new(left - 1, y - 1))?;
                s.clear();
                let _ = write!(s, "x{}", inventory[item]);
                ui::text_right(d, &s, Point::new(right, y), color)?;
                // A long name scrolls, at the cursor, before its count.
                let room = right - (s.len() as i32 + 1) * CHAR.width as i32 - (left + 13);
                let shown = if i == pick { ticks } else { 0 };
                let at = Point::new(left + 13, y);
                ui::marquee(d, ITEMS[item].name, at, room.max(0) as u32, shown, color)?;
            }
        }
        if i == pick {
            ui::cursor(d, Point::new(left - 5, y + 4), false)?;
        }
    }
    let bottom = top + header + visible as i32 * ROW + 2;
    divider(d, &area, bottom)?;
    let middle = (left + right) / 2;
    if first > 0 {
        ui::more(d, Point::new(middle, top + line + 1), true)?;
    }
    if first + visible < entries {
        ui::more(d, Point::new(middle, bottom), false)?;
    }
    let list_top = top + header;
    let height = (bottom - 2 - list_top) as u32;
    ui::scrollbar(d, right + 2, list_top, height, (first, visible, entries))?;

    // What the scroll teaches, as in the list; a spell they know, grey,
    // or to master.
    let picked = pick
        .checked_sub(1)
        .and_then(|n| scrolls(inventory, slot).nth(n));
    // One that can't go there: why.
    if picked.is_some_and(|item| !takes(item)) {
        let at = Point::new(left - 1, bottom + 4);
        let width = (right - left + 1) as u32;
        return ui::marquee(
            d,
            "Its dark scroll keeps leaf ones out.",
            at,
            width,
            ticks,
            GREY,
        );
    }
    let Some(skill) = picked.and_then(skills::taught) else {
        return Ok(());
    };
    s.clear();
    let (after, color) = match SKILLS[skill].kind {
        _ if SKILLS[skill].master.is_some() && SKILLS[skill].cast() && stats.learnt[skill] == 1 => {
            ([("", GREY), ("Master", skills::YELLOW)], WHITE)
        }
        _ if SKILLS[skill].cast() && stats.learnt[skill] > 0 => {
            ([("", GREY), ("Known", GREY)], GREY)
        }
        Kind::Gain(growth, gain) => {
            let _ = write!(s, "+{gain}");
            ([(growth.short(), GREY), (s.as_str(), WHITE)], WHITE)
        }
        _ => {
            let _ = write!(s, "{}", SKILLS[skill].mp);
            ([(s.as_str(), WHITE), ("MP", GREY)], WHITE)
        }
    };
    skills::draw_row(
        d,
        (skill, None, stats.starred(skill)),
        color,
        (left - 1, right, bottom + 3),
        after,
    )
}

/// Before changing the piece of `stats` in `slot` with scrolls being
/// learnt or purified in it: those scrolls, with how far along, and
/// whether to go on.
pub(super) fn draw_gear_warning<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    stats: &Stats,
    slot: Slot,
    yes: bool,
) -> Result<(), D::Error> {
    let lines = ["Scrolls will lose", "their progress:"];
    let rows = stats.at_stake(slot).count() as i32;
    let choices = ["Continue", "Cancel"];
    let mut at = ui::ask(d, &lines, rows * (ROW + 1) + 2, choices, area.center(), yes)?;
    at.y += 1;
    for (scroll, progress) in stats.at_stake(slot) {
        skills::crisp(d, ITEMS[scroll].icon, at)?;
        let name = ITEMS[scroll].name;
        let text_at = at + Point::new(14, 0);
        ui::text(d, name, text_at, WHITE)?;
        let width = name.len() as u32 * CHAR.width;
        skills::bar(
            d,
            text_at + Point::new(0, CHAR.height as i32),
            width,
            progress,
        )?;
        at.y += ROW + 1;
    }
    Ok(())
}
