//! The menu with the items and the status screen. It pauses the game, like
//! in Chrono Trigger: X opens it, left and right switch tabs, A uses an
//! item, B or X closes it.

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::{FACE, ITEMS, Sfx},
    dialogue::lines,
    items::{Message, Stats},
    ui::{self, CHAR, GREY, WHITE},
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

pub struct Menu {
    tab: Tab,
    /// Position in the list of items the player has.
    cursor: usize,
    message: Message,
    message_ticks: u16,
}

impl Menu {
    pub fn new() -> Self {
        Self {
            tab: Tab::Items,
            cursor: 0,
            message: Message::new(),
            message_ticks: 0,
        }
    }

    /// Handles input; returns the sound to play, [`Sfx::Close`] when the menu
    /// should close.
    pub fn update(
        &mut self,
        pressed: Buttons,
        inventory: &mut [u8],
        stats: &mut Stats,
    ) -> Option<Sfx> {
        self.message_ticks = self.message_ticks.saturating_sub(1);
        if pressed.b || pressed.x {
            return Some(Sfx::Close);
        }
        let mut sound = None;
        if pressed.left || pressed.right {
            self.tab = match self.tab {
                Tab::Items => Tab::Status,
                Tab::Status => Tab::Items,
            };
            sound = Some(Sfx::Cursor);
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
            let selected = owned(inventory).nth(self.cursor);
            if pressed.a
                && let Some(item) = selected
            {
                let left = inventory[item];
                self.message = stats.use_item(inventory, item);
                self.message_ticks = MESSAGE_TICKS;
                sound = Some(if inventory[item] < left {
                    Sfx::Heal
                } else {
                    Sfx::Denied
                });
                // The last one may be gone.
                self.cursor = self.cursor.min(owned(inventory).count().saturating_sub(1));
            }
        }
        sound
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        inventory: &[u8],
        stats: &Stats,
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
            Tab::Items => self.draw_items(d, &area, &body, inventory),
            Tab::Status => draw_status(d, &body, stats),
        }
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

fn draw_status<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
) -> Result<(), D::Error> {
    let at = body.top_left;
    FACE.draw_all(d, at)?;
    let line = |n: i32| CHAR.height as i32 * n + n;
    let side = at + Point::new(FACE.size().width as i32 + 6, 2);
    let mut s = heapless::String::<24>::new();
    let mut text = |d: &mut D, at: Point, args: core::fmt::Arguments| {
        s.clear();
        let _ = s.write_fmt(args);
        ui::text(d, &s, at, WHITE)
    };
    text(d, side, format_args!("{}", stats.name))?;
    text(
        d,
        side + Point::new(0, line(1)),
        format_args!("Lv {}", stats.level),
    )?;
    text(
        d,
        side + Point::new(0, line(2)),
        format_args!("EXP {}/{}", stats.exp, stats.next),
    )?;
    let below = at + Point::new(0, FACE.size().height as i32 + 6);
    text(d, below, format_args!("HP  {}/{}", stats.hp, stats.max_hp))?;
    text(
        d,
        below + Point::new(0, line(1)),
        format_args!("MP  {}/{}", stats.mp, stats.max_mp),
    )?;
    text(
        d,
        below + Point::new(0, line(2)),
        format_args!("Atk {}  Def {}", stats.attack, stats.defense),
    )?;
    text(
        d,
        below + Point::new(0, line(3)),
        format_args!("Gold {}", stats.gold),
    )?;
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
