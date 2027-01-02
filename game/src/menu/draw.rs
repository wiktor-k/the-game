//! How the menu is drawn: its tabs, lists and windows.

mod casting;
mod equip;
mod status;

use casting::*;
use equip::*;
use status::*;

use super::*;
use crate::{runes, scaled::Scaled};
use defs::Board;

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
            return case.draw(d, &window(d), cards, &self.unseen);
        }
        if self.log.open {
            return self.log.draw(d, &window(d));
        }
        if self.runes.open {
            return self.runes.draw(d, &window(d), inventory);
        }
        if let Some(boards) = &self.boards {
            return boards.draw(d, &window(d), inventory, (party, self.member));
        }
        // What's under a popup window is dimmed.
        let asking = self.tab == Tab::Save && self.slots.as_ref().is_some_and(Slots::asking);
        let popup = self.target.is_some()
            || (self.slot.is_some() && self.pick.is_some())
            || self.scroll_pick.is_some()
            || self.confirm.is_some()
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
            let written = (self.has_runes).then(|| runes::on_scroll(item)).flatten();
            draw_details(d, &area, (item, inventory[item], written), party, |_| false)?;
        }
        if self.details && matches!(self.tab, Tab::Skills | Tab::Equip) {
            match self.about {
                // Worn: its rings filled where scrolls are.
                About::Gear(item) => {
                    let filled = |n: usize| {
                        party.get(self.member).is_some_and(|s| {
                            let laid = |slot| s.worn(slot) == Some(item) && s.piece(slot).is_some();
                            let charm = s.worn(Slot::Accessory) == Some(item) && s.charm.is_some();
                            let charm = charm || laid(Slot::Armor) || laid(Slot::Accessory);
                            charm || s.worn(Slot::Weapon) == Some(item) && s.scrolls[n].is_some()
                        })
                    };
                    draw_details(d, &area, (item, 0, None), &[], filled)?
                }
                about => {
                    let shown = (self.member, about, self.has_runes);
                    let buttons = self.forgettable(party).is_some();
                    draw_skill_details(d, &area, party, shown, (&self.scrolled, buttons))?
                }
            }
        }
        self.draw_smithing(d, cards, area.center())?;
        match self.confirm {
            Some((Asking::Reset, yes)) => {
                let lines = [
                    "Changing the",
                    "scroll resets its",
                    "progress. Are you",
                    "sure?",
                ];
                ui::ask(d, &lines, 0, ["Yes", "No"], area.center(), yes)?;
            }
            Some((Asking::Apart, yes)) => {
                ui::ask(d, &["Take it apart?"], 0, ["Yes", "No"], area.center(), yes)?;
            }
            Some((Asking::Forget(skill), yes)) => {
                let mut question = heapless::String::<32>::new();
                let _ = write!(question, "Forget {}?", skills::def(skill).name);
                // Out of runes, it's gone.
                let then = match skills::own(skill) {
                    true => "",
                    false => "Its scroll comes back.",
                };
                let lines = [question.as_str(), then].into_iter();
                let lines: heapless::Vec<&str, 4> =
                    lines.flat_map(|text| dialogue::lines(text, 16)).collect();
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

    /// What the buttons do, in the corner, where that isn't as everywhere: over
    /// what [`Menu::draw`] drew, in the screen's own pixels.
    pub fn draw_hints<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        inventory: &[u8],
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let area = window(screen);
        // The details' window is a little in from the menu's sides.
        let details = Rectangle::new(area.top_left, area.size - Size::new(3, 0));
        match &self.boards {
            Some(boards) => boards.draw_hints(screen, &area, (party, self.member)),
            None if self.confirm.is_none() && self.comes_apart(inventory).is_some() => {
                let words = [None, None, Some("APART"), Some("BACK")];
                ui::Pad::in_corner(screen, &area, words)
            }
            None if self.confirm.is_none() && self.forgettable(party).is_some() => {
                let words = [None, Some("FORGET"), None, Some("BACK")];
                ui::Pad::in_corner(screen, &details, words)
            }
            None if self.tab == Tab::Status && party.len() > MAX_PARTY => {
                let words = [None, Some("PARTY"), None, Some("CLOSE")];
                ui::Pad::in_corner(screen, &area, words)
            }
            None => Ok(()),
        }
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
        let dish = self.dish(item).is_some();
        let title = match self.tab {
            Tab::Buy if dish => "Cook how many?",
            Tab::Buy => "Buy how many?",
            _ => "Sell how many?",
        };
        let lines = if dish { 2 } else { 3 };
        let size = Size::new(
            title.len() as u32 * CHAR.width + 16,
            lines * line as u32 + 10,
        );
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
        if dish {
            return Ok(());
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
                    let rows = (self.equip_row, &self.equip_first, self.has_runes);
                    draw_equip(d, &body, stats, rows, &page)?;
                    // What a piece or a scroll says, over the bottom.
                    if self.message_ticks > 0 {
                        self.draw_note(d, &area, &body)?;
                    }
                }
            }
            Tab::Skills => {
                let members: heapless::Vec<usize, ALONG> = skilled(party).collect();
                let at = members.iter().position(|&m| m == self.member);
                let mut page = heapless::String::<8>::new();
                if members.len() > 1 {
                    let _ = write!(page, "{}/{}", at.unwrap_or(0) + 1, members.len());
                }
                let member = at.map_or(members.first().copied(), |_| Some(self.member));
                if let Some(m) = member {
                    let ahead = |stats: &Stats, skill| self.casts_ahead(stats, skill);
                    draw_skills(d, &body, party, (m, ahead), self.skill_row, &page)?;
                }
            }
            Tab::Cast => {
                let castable = |stats: &Stats, skill| self.castable(stats, skill);
                let kind = (castable, self.sneak.is_some(), self.need);
                draw_casts(d, &body, party, kind, self.cursor)?;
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
            Tab::Use | Tab::Buy => self.title.unwrap_or(tab.name()),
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
            if let Some(star) = self.unseen.tab().filter(|_| tab == Tab::Items) {
                ui::star(d, Point::new(end + 1, top + 1), star)?;
            }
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
            Using::Item(item, _) if ITEMS[item].fits(stats) => stats.effect_of(item),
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
        // What's ahead, last, if it takes the skill.
        let healer = party.get(self.member);
        let ahead = match using {
            Using::Heal { skill, .. } => healer.is_some_and(|s| self.casts_ahead(s, skill)),
            Using::Item(..) => false,
        };
        let rows = party.len() + usize::from(ahead);
        let room = menu.size.height as i32 - 18 - 3 - header - 6 - extra;
        let visible = ((room / row).max(1) as usize).min(rows.max(1));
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
                let _ = s.push_str(&ui::count(count));
                skills::Name::Given(ITEMS[item].name)
            }
            Using::Heal { skill, mp, .. } => {
                let _ = write!(s, "MP {mp}");
                skills::def(skill).name
            }
        };
        ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        if self.message_ticks > 0 {
            let width = (right - left) as u32 - (s.len() as u32 + 1) * CHAR.width;
            let ticks = u32::from(self.message_lasts().saturating_sub(self.message_ticks));
            ui::marquee(d, &self.message, Point::new(left, top), width, ticks, WHITE)?;
        } else {
            ui::text(d, &name, Point::new(left, top), WHITE)?;
            // Mastered beside its plain one, starred.
            if let Using::Heal { skill, .. } = using
                && matches!(
                    skills::def(skill).kind,
                    Kind::Star { own: false, .. } | Kind::Redeem { .. }
                )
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
            let room = |at: Point| (at, (right - at.x) as u32);
            let below = room(text_at + Point::new(0, line));
            if let Some((label, now, after)) = effect(stats) {
                let after = match i == target || all {
                    true => After::Is(after),
                    false => After::Unsaid,
                };
                ui::change(d, below, label, now, after)?;
            } else if let Using::Item(item, _) = using
                && let Some((label, now)) =
                    stats.unsure_of(item).filter(|_| ITEMS[item].fits(stats))
            {
                ui::change(d, below, label, now, After::Unknown)?;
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
                    ui::change(d, room(at), label, now, After::Is(after))?;
                }
                y += extra;
            }
            y += row;
        }
        if ahead
            && first + visible == rows
            && let Some((mut actor, name)) = self.ahead.who
        {
            // As it looks, if it's no bigger than any of them.
            actor.pos = Point::new(left, y) * crate::actor::SUBPX;
            let size = actor.bounds_at(actor.px()).size;
            if size.width <= 16 && size.height <= 16 {
                actor.draw(d)?;
            }
            // Its name in Tiled, "bamboo shoot", as a name.
            let mut shown = heapless::String::<32>::new();
            for (i, c) in name.chars().enumerate() {
                let _ = shown.push(if i == 0 { c.to_ascii_uppercase() } else { c });
            }
            let at = Point::new(left + 20, y + line / 2);
            let room = (right - at.x) as u32;
            ui::marquee(d, &shown, at, room, self.shown_ticks, WHITE)?;
            if target == party.len() {
                ui::cursor(d, Point::new(left - 2, y + line - 1), false)?;
            }
        }
        let middle = (left + right) / 2;
        if first > 0 {
            ui::more(d, Point::new(middle, top + line + 1), true)?;
        }
        if first + visible < rows {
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
                    || item == FISHING_LOG
                    || item == COOKBOOK
                    || item == RUNES
                    || item == PAN_FLUTE
                    || (self.escape && def.effect == Effect::Flee)
                    || def.effect == Effect::Script;
                !def.usable() && !opens
            }
            Tab::Buy if self.forges().is_some() => self.lacks(item, inventory, gold).is_some(),
            Tab::Buy if self.dish(item).is_some() => self.most(item, inventory, gold) == 0,
            Tab::Buy => gold < u32::from(self.each(item).unwrap_or(0)),
            _ => false,
        };
        let color = if unusable { GREY } else { WHITE };
        // Too dear, a ware's price is grey; at a forge there's more to lack,
        // and for a dish.
        let name = match self.forges().is_some() || self.dish(item).is_some() {
            true => color,
            false => WHITE,
        };
        draw_icon(d, item, at, ROW, ICON)?;
        if let Some(star) = self.unseen.item(item).filter(|_| self.tab == Tab::Items) {
            ui::star(d, at + Point::new(16, 1), star)?;
        }
        let mut s = heapless::String::<12>::new();
        let _ = match self.tab {
            // A forge's price is with what else it takes.
            Tab::Buy if self.forges().is_some() => Ok(()),
            Tab::Buy if self.dish(item).is_some() => write!(s, "{}", inventory[item]),
            // In a shop, the price; how many there are is under the list.
            Tab::Buy => write!(s, "{}", self.each(item).unwrap_or(0)),
            Tab::Sell => write!(s, "{}", def.sell_price().unwrap_or(0)),
            _ => s.write_str(&ui::count(inventory[item])),
        };
        let name = if self.tab == Tab::Buy { name } else { color };
        // Its rings only where they don't run into that.
        let start = at + Point::new(20, 0);
        let end = right + 2 - s.len() as i32 * CHAR.width as i32;
        match start.x + name_width(item) < end {
            true => draw_name(d, item, start, name, |_| false)?,
            false => ui::text(d, def.name, start, name)?,
        }
        let color = match color == WHITE {
            true => self.bargain(item),
            false => color,
        };
        // As far right as the scrollbar allows: names are up to 12 letters.
        ui::text_right(d, &s, Point::new(right + 2, at.y), color)?;
        if n == self.cursor && (!picking || usable > 0) {
            ui::cursor(d, at + Point::new(3, 4), false)?;
        }
        Ok(())
    }

    /// The list's rows in `area`, as many as fit, and a scrollbar on its
    /// right.
    pub(super) fn draw_rows<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
        gold: u32,
    ) -> Result<(), D::Error> {
        let usable = self.usable(inventory);
        let (left, list_top) = (area.top_left.x, area.top_left.y);
        let end = area.bottom_right().unwrap_or(area.top_left);
        let (right, bottom) = (end.x, end.y);
        let visible = ((bottom - list_top) / ROW).max(1) as usize;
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
        let room = Rectangle::with_corners(Point::new(left, y), Point::new(right, bottom));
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
            ui::more(d, Point::new(middle, bottom + 2), false)?;
        }
        let height = (bottom - list_top) as u32;
        ui::scrollbar(d, right + 3, list_top, height, (first, visible, total))
    }

    /// What the item on `row` is, and under it what it does, or a message,
    /// from `at` on. Returns the item it's about: at a forge, what's made.
    fn draw_about<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        width: u32,
        row: Option<usize>,
    ) -> Result<Option<usize>, D::Error> {
        let (shop, picking) = (
            matches!(self.tab, Tab::Buy | Tab::Sell),
            self.tab == Tab::Use,
        );
        // At a forge, what it makes with the card being chosen, its name first.
        let made = self.made();
        let selected = made.or(row);
        let first_line = if self.message_ticks > 0 {
            self.message.as_str()
        } else if picking && row.is_none() {
            "Nothing here fits."
        } else if let Some(item) = made {
            ITEMS[item].name
        } else if let Some(item) = selected {
            ITEMS[item].description
        } else if let Some(Shop::Book(..)) = self.wares {
            "Nothing yet."
        } else if shop {
            "Nothing to sell."
        } else {
            "No items."
        };
        // A finer weapon than usual stands out.
        let color = if made == row {
            WHITE
        } else {
            made.map_or(WHITE, |_| YELLOW)
        };
        let below = at + Point::new(0, CHAR.height as i32);
        ui::marquee(d, first_line, at, width, self.shown_ticks, color)?;
        let mut s = heapless::String::<EFFECT>::new();
        if let Some(item) = selected {
            ITEMS[item].write_effect(&mut s);
            // A dish's boost in battle: its icon after the effect.
            let boost = ITEMS[item].boost.map(boost_icon);
            let room = width.saturating_sub(boost.map_or(0, |_| ICON + 2));
            ui::marquee(d, &s, below, room, self.shown_ticks, WHITE)?;
            if let Some(icon) = boost {
                let end = (s.len() as u32 * CHAR.width).min(room) as i32;
                icon.draw_fit(d, below + Point::new(end + 2, -1), Size::new(ICON, ICON))?;
            }
        }
        Ok(selected)
    }

    /// In a battle: the list in the window `list`, and what the item with the
    /// cursor is and does in `note`.
    pub fn draw_in_battle<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        (list, note): (&Rectangle, &Rectangle),
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        ui::window(d, list)?;
        let rows = Rectangle::new(
            list.top_left + Point::new(4, 4),
            list.size.saturating_sub(Size::new(12, 7)),
        );
        self.draw_rows(d, &rows, inventory, 0)?;
        ui::window(d, note)?;
        let fits = self.usable(inventory) > 0;
        let row = self.row(inventory, self.cursor).filter(|_| fits);
        self.draw_about(
            d,
            note.top_left + Point::new(5, 4),
            note.size.width - 10,
            row,
        )
        .map(drop)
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
        self.draw_rows(
            d,
            &Rectangle::with_corners(body.top_left, Point::new(right, bottom - 6)),
            inventory,
            gold,
        )?;
        let usable = self.usable(inventory);
        // With nothing that fits there's no cursor, so no item to describe.
        let row = self
            .row(inventory, self.cursor)
            .filter(|_| !picking || usable > 0);
        let width = (right - left) as u32;
        let selected = self.draw_about(d, at(0), width, row)?;
        if picking {
            return Ok(());
        }
        if let Some(Shop::Book(..)) = self.wares {
            return match selected.and_then(|item| self.dish(item)) {
                Some(dish) => self.draw_dish(d, dish, at(2), inventory),
                None => Ok(()),
            };
        }
        let y = at(2).y;
        let mut s = heapless::String::<12>::new();
        if let Some(recipe) = selected.filter(|_| shop && self.forges().is_some())
            && let Some(recipe) = ITEMS[recipe].forged
        {
            self.draw_recipe(d, recipe, at(2), inventory)?;
        } else if let (true, Some(item)) = (shop, selected) {
            let _ = write!(s, "Have {}", inventory[item]);
            ui::text(d, &s, at(2), GREY)?;
        }
        // The gold, or Scales: a coin and the amount, on the right; at a
        // forge, after what it asks for.
        s.clear();
        let price = (self.forges().and(row)).and_then(|item| self.each(item));
        let _ = match price {
            Some(0) => write!(s, "free"),
            Some(price) => write!(s, "{price}/{gold}"),
            None => write!(s, "{gold}"),
        };
        let short = price.is_some_and(|price| gold < u32::from(price));
        ui::text_right(
            d,
            &s,
            Point::new(right, y),
            if short { GREY } else { WHITE },
        )?;
        let money = self.money().0;
        let coin_x = right - (s.len() as u32 * CHAR.width + 2 + money.size().width) as i32;
        money.draw_all(d, Point::new(coin_x, y + 2))
    }
}

/// All about the `n`th of what party member `member` can do in battle, see
/// `battle::skill_list`, over everything.
pub(crate) fn draw_listed<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    party: &[Stats],
    (member, n, has_runes): (usize, usize, bool),
    (skill, with): (usize, Option<usize>),
    scrolled: &Scrolled,
) -> Result<(), D::Error> {
    // The doubles come after their own.
    let about = with.map_or(About::Spell(n), |with| About::Double(skill, with));
    draw_skill_details(
        d,
        &window(d),
        party,
        (member, about, has_runes),
        (scrolled, false),
    )
}

/// Where the menu's window goes on `d`.
pub(super) fn window<D: DrawTarget<Color = Rgb565>>(d: &D) -> Rectangle {
    let size = d.bounding_box().size;
    Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)))
}

/// All about an item, `have` of it, in a window over `area`: its icon,
/// name and how many, its rings `filled` where a weapon's are; the whole
/// description; what it does, beside what it's `written` in, if that's to be
/// seen; then what it would do for each of the party, gear or food, a line for
/// each stat.
pub(super) fn draw_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    (item, have, written): (usize, u8, Option<Board>),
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
    let (paper, tall) = written.as_ref().map_or((0, 0), |w| {
        let size = runes::size_of(w);
        (size.width as i32 + 6, size.height as i32 + 4)
    });
    let beside = columns - (paper as u32).div_ceil(CHAR.width) as usize;
    let does = || dialogue::lines(&effect, beside);
    // For as many of them as there's room for, those walking first.
    let lines = |others: &heapless::Vec<_, _>| 1 + others.len() as i32;
    let effects = || {
        let all = (party.iter())
            .filter(|stats| def.fits(stats))
            .filter_map(|stats| Some((stats, stats.effect_of(item)?, others(stats, item))));
        let rows = description().count() as i32;
        let under = (does().count() as i32 * line).max(tall);
        let most = area.size.height as i32 - 5 - ROW - 4 - rows * line - under - 4 - 3;
        all.scan(most, move |left, one| {
            *left -= lines(&one.2) * line;
            (*left >= 0).then_some(one)
        })
    };
    // As tall as what's in it, in the middle of the menu.
    let rows = description().count() as i32;
    let doing = (does().count() as i32 * line).max(tall);
    let changes = effects()
        .map(|(.., others)| 1 + others.len() as i32)
        .sum::<i32>();
    let changed = if changes > 0 { 4 + changes * line } else { 0 };
    let height = 5 + ROW + 4 + rows * line + doing + changed + 3;
    let over = (area.size.height as i32 - height).max(0);
    // Further down with what the buttons do in its corner, see [`Menu::draw_hints`].
    let top = area.top_left.y + if written.is_some() { over } else { over / 2 };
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
        ui::text_right(d, &ui::count(have), Point::new(right, y), GREY)?;
    }
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    for text in description() {
        ui::text(d, text, Point::new(left, y), WHITE)?;
        y += line;
    }
    if let Some(written) = &written {
        runes::draw_written(d, Point::new(left, y + 2), written)?;
    }
    let under = y + doing;
    let mut end = left;
    for text in does() {
        ui::text(d, text, Point::new(left + paper, y), GREY)?;
        end = left + paper + text.len() as i32 * CHAR.width as i32 + 2;
        y += line;
    }
    // A dish's boost in battle: its icon after the effect.
    if let Some(boost) = def.boost {
        let at = Point::new(end, y - line - 1);
        boost_icon(boost).draw_fit(d, at, Size::new(ICON, ICON))?;
    }
    y = under;
    if changes > 0 {
        divider(d, &window, y + 1)?;
        y += 4;
        for (stats, (label, now, after), others) in effects() {
            let name: heapless::String<4> = stats.name.chars().take(4).collect();
            ui::text(d, &name, Point::new(left, y), WHITE)?;
            let x = left + 5 * CHAR.width as i32;
            let at = |y| (Point::new(x, y), (right - x) as u32);
            ui::change(d, at(y), label, now, After::Is(after))?;
            y += line;
            for (_, label, now, after) in others {
                ui::change(d, at(y), label, now, After::Is(after))?;
                y += line;
            }
        }
    }
    Ok(())
}
