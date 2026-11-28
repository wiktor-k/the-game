//! The menu with the items and the status screen. It pauses the game, like
//! in Chrono Trigger: X opens it, left and right switch tabs, B or X closes
//! it. A on an item opens a window over it listing the party: A again uses
//! the item on (or puts the gear on) the character with the cursor, B goes
//! back. Up and down page through the party on the status screen; A there
//! moves to their gear, where A takes a piece off and B goes back.

use core::{cmp::Ordering, fmt::Write};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::{CHARACTERS, ITEMS, Sfx},
    dialogue::lines,
    items::{Effect, Message, SLOTS, Stat, Stats},
    ui::{self, CHAR, GREEN, GREY, RED, WHITE},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Items,
    Status,
}

/// Height of an item row in pixels.
const ROW: i32 = 12;
/// How long a message like "+30 HP" stays, in ticks.
const MESSAGE_TICKS: u16 = 90;

/// What the menu wants after handling input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Play(Sfx),
    /// Close the menu.
    Close,
}

pub struct Menu {
    tab: Tab,
    /// Position in the list of items the player has.
    cursor: usize,
    /// While choosing who gets the selected item: index into the party.
    target: Option<usize>,
    /// Party member on the status screen.
    member: usize,
    /// While choosing gear to take off on the status screen: the slot.
    slot: Option<usize>,
    message: Message,
    message_ticks: u16,
}

impl Menu {
    pub fn new() -> Self {
        Self {
            tab: Tab::Items,
            cursor: 0,
            target: None,
            member: 0,
            slot: None,
            message: Message::new(),
            message_ticks: 0,
        }
    }

    /// Handles a tick with the buttons newly `pressed`.
    pub fn update(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
    ) -> Action {
        self.message_ticks = self.message_ticks.saturating_sub(1);
        if pressed.x {
            return Action::Close;
        }
        if let Some(target) = self.target {
            return self.choose_target(pressed, inventory, party, target);
        }
        if let Some(slot) = self.slot {
            return self.choose_slot(pressed, inventory, party, slot);
        }
        if pressed.b {
            return Action::Close;
        }
        let mut sound = None;
        if pressed.left || pressed.right {
            self.tab = match self.tab {
                Tab::Items => Tab::Status,
                Tab::Status => Tab::Items,
            };
            sound = Some(Sfx::Cursor);
        }
        if self.tab == Tab::Status && (pressed.up || pressed.down) && party.len() > 1 {
            let n = party.len();
            self.member = (self.member + if pressed.down { 1 } else { n - 1 }) % n;
            sound = Some(Sfx::Cursor);
        }
        if self.tab == Tab::Status && pressed.a && self.member < party.len() {
            self.slot = Some(0);
            sound = Some(Sfx::Open);
        }
        if self.tab == Tab::Items {
            let count = owned(inventory).count();
            let before = self.cursor;
            if pressed.up {
                self.cursor = self.cursor.saturating_sub(1);
            }
            if pressed.down {
                self.cursor += 1;
            }
            self.cursor = self.cursor.min(count.saturating_sub(1));
            if self.cursor != before {
                sound = Some(Sfx::Cursor);
            }
            // A consumable: choose who gets it.
            if pressed.a
                && let Some(item) = owned(inventory).nth(self.cursor)
            {
                if ITEMS[item].usable() && !party.is_empty() {
                    self.target = Some(0);
                    self.message_ticks = 0;
                    sound = Some(Sfx::Open);
                } else {
                    self.message.clear();
                    let _ = self.message.push_str("Keep it for later.");
                    self.message_ticks = MESSAGE_TICKS;
                    sound = Some(Sfx::Denied);
                }
            }
        }
        sound.map_or(Action::None, Action::Play)
    }

    /// The party window: up and down choose, A uses the item, B goes back.
    fn choose_target(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        target: usize,
    ) -> Action {
        let Some(item) = owned(inventory).nth(self.cursor) else {
            self.target = None;
            return Action::None;
        };
        if pressed.b {
            self.target = None;
            self.message_ticks = 0;
            return Action::Play(Sfx::Close);
        }
        let mut chosen = target;
        if pressed.up {
            chosen = chosen.saturating_sub(1);
        }
        if pressed.down {
            chosen += 1;
        }
        chosen = chosen.min(party.len().saturating_sub(1));
        self.target = Some(chosen);
        let mut sound = (chosen != target).then_some(Sfx::Cursor);
        if pressed.a {
            let left = inventory[item];
            self.message = party[chosen].use_item(inventory, item);
            self.message_ticks = MESSAGE_TICKS;
            sound = Some(match ITEMS[item].effect {
                Effect::Equip(..) => Sfx::Equip,
                _ if inventory[item] < left => Sfx::Heal,
                _ => Sfx::Denied,
            });
            // Back to the list when the last one is gone.
            if inventory[item] == 0 {
                self.target = None;
                self.cursor = self.cursor.min(owned(inventory).count().saturating_sub(1));
            }
        }
        sound.map_or(Action::None, Action::Play)
    }

    /// Gear on the status screen: up and down choose a slot, A takes off
    /// what's there, B goes back.
    fn choose_slot(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        party: &mut [Stats],
        slot: usize,
    ) -> Action {
        let Some(stats) = party.get_mut(self.member) else {
            self.slot = None;
            return Action::None;
        };
        if pressed.b {
            self.slot = None;
            return Action::Play(Sfx::Close);
        }
        let mut chosen = slot;
        if pressed.up {
            chosen = chosen.saturating_sub(1);
        }
        if pressed.down {
            chosen = (chosen + 1).min(SLOTS.len() - 1);
        }
        self.slot = Some(chosen);
        if pressed.a {
            let off = stats.unequip(inventory, SLOTS[chosen]);
            return Action::Play(if off { Sfx::Close } else { Sfx::Denied });
        }
        if chosen != slot {
            return Action::Play(Sfx::Cursor);
        }
        Action::None
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        inventory: &[u8],
        party: &[Stats],
        gold: u32,
    ) -> Result<(), D::Error> {
        let size = d.bounding_box().size;
        let area = Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
        ui::window(d, &area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;

        let color = |tab| if self.tab == tab { WHITE } else { GREY };
        ui::text(d, "Items", Point::new(left, top), color(Tab::Items))?;
        ui::text(
            d,
            "Status",
            Point::new(left + 6 * CHAR.width as i32, top),
            color(Tab::Status),
        )?;
        divider(d, &area, top + 12)?;

        let body = Rectangle::with_corners(
            Point::new(left, top + 16),
            Point::new(right, area.bottom_right().unwrap().y - 4),
        );
        match self.tab {
            Tab::Items => self.draw_items(d, &area, &body, inventory)?,
            Tab::Status => {
                if let Some(stats) = party.get(self.member) {
                    draw_status(d, &area, &body, stats, gold, self.slot)?;
                }
                if party.len() > 1 {
                    let mut page = heapless::String::<8>::new();
                    let _ = write!(page, "{}/{}", self.member + 1, party.len());
                    ui::text_right(d, &page, Point::new(right, top), GREY)?;
                }
            }
        }
        if let Some(target) = self.target
            && let Some(item) = owned(inventory).nth(self.cursor)
        {
            self.draw_targets(d, &area, item, inventory[item], party, target)?;
        }
        Ok(())
    }

    /// The party window, stacked over the items: a row per character with
    /// their sprite, name and what the item would change, e.g. "HP: 85 -> 95".
    fn draw_targets<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        menu: &Rectangle,
        item: usize,
        count: u8,
        party: &[Stats],
        target: usize,
    ) -> Result<(), D::Error> {
        let line = CHAR.height as i32;
        let row = 2 * line + 2;
        let header = line + 6;
        let room = (menu.size.height as i32 - 22 - header - 8).max(row);
        let visible = ((room / row) as usize).clamp(1, party.len().max(1));
        let area = Rectangle::new(
            menu.top_left + Point::new(3, 18),
            Size::new(
                menu.size.width.saturating_sub(6),
                (header + visible as i32 * row + 4) as u32,
            ),
        );
        ui::window(d, &area)?;
        let left = area.top_left.x + 8;
        let right = area.top_left.x + area.size.width as i32 - 5;
        let top = area.top_left.y + 4;

        if self.message_ticks > 0 {
            ui::text(d, &self.message, Point::new(left, top), WHITE)?;
        } else {
            ui::text(d, ITEMS[item].name, Point::new(left, top), WHITE)?;
            let mut s = heapless::String::<4>::new();
            let _ = write!(s, "x{count}");
            ui::text_right(d, &s, Point::new(right, top), WHITE)?;
        }
        divider(d, &area, top + line + 1)?;

        let first = (target + 1).saturating_sub(visible);
        let mut s = heapless::String::<16>::new();
        for (i, stats) in party.iter().enumerate().skip(first).take(visible) {
            let y = top + header + (i - first) as i32 * row;
            let sprite = CHARACTERS[usize::from(stats.character)].sprite;
            sprite.draw_tile(d, (0, 0), Point::new(left, y + 2))?;
            let text_at = Point::new(left + 20, y);
            ui::text(d, stats.name, text_at, WHITE)?;
            if let Some((label, now, after)) = stats.effect_of(item) {
                // "HP: 85", and for the one with the cursor " → " and the new
                // value, green if it goes up.
                let column = |n: usize| Point::new(n as i32 * CHAR.width as i32, 0);
                let at = text_at + Point::new(0, line);
                s.clear();
                let _ = write!(s, "{label}:");
                ui::text(d, &s, at, GREY)?;
                let at = at + column(s.len() + 1);
                s.clear();
                let _ = write!(s, "{now}");
                ui::text(d, &s, at, WHITE)?;
                if i == target {
                    let at = at + column(s.len() + 1);
                    ui::right_arrow(d, at, WHITE)?;
                    let at = at + column(2);
                    let color = match after.cmp(&now) {
                        Ordering::Greater => GREEN,
                        Ordering::Less => RED,
                        Ordering::Equal => WHITE,
                    };
                    s.clear();
                    let _ = write!(s, "{after}");
                    ui::text(d, &s, at, color)?;
                }
            }
            if i == target {
                ui::arrow(d, Point::new(left - 2, y + line - 1), false)?;
            }
        }
        Ok(())
    }

    fn draw_items<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        body: &Rectangle,
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        let (left, right) = (body.top_left.x, body.bottom_right().unwrap().x);
        // Two lines of description at the bottom.
        let description_top = body.bottom_right().unwrap().y - 2 * CHAR.height as i32;
        divider(d, area, description_top - 4)?;

        let visible = ((description_top - 6 - body.top_left.y) / ROW).max(1) as usize;
        let first = (self.cursor + 1).saturating_sub(visible);
        let mut selected = None;
        for (row, item) in owned(inventory).enumerate().skip(first).take(visible) {
            let y = body.top_left.y + (row - first) as i32 * ROW;
            let def = &ITEMS[item];
            let icon = def.icon.size();
            let icon_at = Point::new(
                left + 6 + (12 - icon.width as i32) / 2,
                y + (ROW - icon.height as i32) / 2 - 1,
            );
            def.icon.draw_all(d, icon_at)?;
            ui::text(d, def.name, Point::new(left + 20, y), WHITE)?;
            let mut count = heapless::String::<4>::new();
            let _ = write!(count, "x{}", inventory[item]);
            ui::text_right(d, &count, Point::new(right, y), WHITE)?;
            if row == self.cursor {
                ui::arrow(d, Point::new(left + 3, y + 4), false)?;
                selected = Some(def);
            }
        }

        let description = match selected {
            _ if self.message_ticks > 0 => self.message.as_str(),
            Some(def) => def.description,
            None => "No items.",
        };
        let columns = ((right - left) / CHAR.width as i32).max(1) as usize;
        for (i, line) in lines(description, columns).take(2).enumerate() {
            ui::text(
                d,
                line,
                Point::new(left, description_top + i as i32 * CHAR.height as i32),
                WHITE,
            )?;
        }
        Ok(())
    }
}

/// A character: sprite, name, level, stats, and their gear below, with the
/// cursor on the `slot` being chosen.
fn draw_status<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    body: &Rectangle,
    stats: &Stats,
    gold: u32,
    slot: Option<usize>,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let line = CHAR.height as i32 + 1;
    let mut s = heapless::String::<24>::new();
    let mut text = |d: &mut D, at: Point, color, args: core::fmt::Arguments| {
        s.clear();
        let _ = s.write_fmt(args);
        ui::text(d, &s, at, color)
    };
    let sprite = CHARACTERS[usize::from(stats.character)].sprite;
    sprite.draw_tile(d, (0, 0), Point::new(left, top + 1))?;
    let side = Point::new(left + 20, top);
    text(
        d,
        side,
        WHITE,
        format_args!("{}  Lv {}", stats.name, stats.level),
    )?;
    let exp = side + Point::new(0, line);
    text(
        d,
        exp,
        WHITE,
        format_args!("EXP {}/{}", stats.exp, stats.next),
    )?;
    // Two columns: HP, MP, gold; attack, defence, speed with gear.
    let rows = [
        (
            format_args!("HP {}/{}", stats.hp, stats.max_hp),
            Stat::Attack,
        ),
        (
            format_args!("MP {}/{}", stats.mp, stats.max_mp),
            Stat::Defense,
        ),
        (format_args!("Gold {gold}"), Stat::Speed),
    ];
    let right = body.bottom_right().map_or(left, |p| p.x);
    for (n, (left_column, stat)) in rows.into_iter().enumerate() {
        let y = top + (n as i32 + 2) * line;
        text(d, Point::new(left, y), WHITE, left_column)?;
        let label = Point::new(right - 7 * CHAR.width as i32, y);
        ui::text(d, stat.label(), label, WHITE)?;
        let mut value = heapless::String::<6>::new();
        let _ = write!(value, "{}", stats.get(stat));
        ui::text_right(d, &value, Point::new(right, y), WHITE)?;
    }
    let gear_top = top + 5 * line + 4;
    divider(d, area, gear_top - 3)?;
    for (n, &kind) in SLOTS.iter().enumerate() {
        let y = gear_top + n as i32 * line;
        match stats.worn(kind) {
            Some(item) => {
                let def = &ITEMS[item];
                let icon = def.icon.size();
                let icon_at = Point::new(
                    left + 6 + (12 - icon.width as i32) / 2,
                    y + (line - icon.height as i32) / 2 - 1,
                );
                def.icon.draw_all(d, icon_at)?;
                text(
                    d,
                    Point::new(left + 20, y),
                    WHITE,
                    format_args!("{}", def.name),
                )?;
            }
            None => text(
                d,
                Point::new(left + 20, y),
                GREY,
                format_args!("{}", kind.name()),
            )?,
        }
        if slot == Some(n) {
            ui::arrow(d, Point::new(left + 3, y + 4), false)?;
        }
    }
    Ok(())
}

fn divider<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    y: i32,
) -> Result<(), D::Error> {
    let line = Rectangle::new(
        Point::new(area.top_left.x + 3, y),
        Size::new(area.size.width.saturating_sub(6), 1),
    );
    d.fill_solid(&line, GREY)
}

/// Items the player has at least one of.
fn owned(inventory: &[u8]) -> impl Iterator<Item = usize> + '_ {
    inventory
        .iter()
        .enumerate()
        .filter(|(_, n)| **n > 0)
        .map(|(item, _)| item)
}
