//! The boards of a weapon's slots, over the Equip tab, for who has the Tile Bag.

use super::*;

/// The boards of a weapon's slots, over the Equip tab.
pub struct Boards {
    /// The slot with the cursor.
    slot: usize,
    ticks: u32,
}

impl Boards {
    pub fn new() -> Self {
        Self { slot: 0, ticks: 0 }
    }

    /// A tick: left and right go from slot to slot of `stats`' weapon. The
    /// sound of it.
    pub fn update(&mut self, pressed: Buttons, stats: &Stats) -> Option<Sfx> {
        self.ticks = self.ticks.wrapping_add(1);
        let slots = stats.slots().max(1);
        let by = match (pressed.left, pressed.right) {
            (true, _) => slots - 1,
            (_, true) => 1,
            _ => 0,
        };
        let before = self.slot;
        self.slot = (self.slot + by) % slots;
        if self.slot == before {
            return None;
        }
        self.ticks = 0;
        Some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with the boards of `stats`' weapon, each with the
    /// scroll in it, and about the one with the cursor.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        stats: &Stats,
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let (left, top) = (area.top_left.x + 5, area.top_left.y + 3);
        let right = area.top_left.x + area.size.width as i32 - 6;
        draw_title(
            d,
            area,
            stats.worn(Slot::Weapon).map_or("", |w| ITEMS[w].name),
        )?;
        let sprite = CHARACTERS[usize::from(stats.character)].sprite;
        sprite.draw_tile(d, (0, 0), Point::new(right - 14, top))?;

        let scroll = |n: usize| stats.scrolls[n].map(|s| usize::from(s.scroll));
        let slots = stats.slots() as i32;
        let (wide, apart) = (size(1).width as i32, SIDE);
        let all = slots * wide + (slots - 1) * apart;
        let start = area.center().x - all / 2;
        for n in 0..stats.slots() {
            let (rows, cloth) = match scroll(n).map(|item| ITEMS[item].tiles) {
                Some(rows) if !rows.is_empty() => (rows, PAPER),
                _ => (BARE, CLOTH),
            };
            // In the middle of where the longest would be.
            let down = (MOST_ROWS - rows.len()) as i32 * SIDE / 2;
            let at = Point::new(start + n as i32 * (wide + apart), top + 14 + down);
            draw_rows(d, at, rows, cloth)?;
            if n == self.slot {
                ui::corners(d, &Rectangle::new(at, size(rows.len())).offset(1), 4)?;
            }
        }

        let at = Point::new(left + 1, top + 14 + size(MOST_ROWS).height as i32 + 4);
        let Some(item) = scroll(self.slot) else {
            return ui::text(d, "Empty", at, GREY);
        };
        let (about, word) = about(item);
        let name = ITEMS[item].name;
        ui::text(d, name, at, WHITE)?;
        let learning = stats.learning(self.slot).or(stats.mastering(self.slot));
        if let Some((_, progress)) = learning.or(stats.sticking(self.slot)) {
            let bar = at + Point::new(0, CHAR.height as i32);
            skills::bar(d, bar, name.len() as u32 * CHAR.width, progress)?;
        }
        let line = Point::new(0, CHAR.height as i32 + 2);
        let room = (right - at.x + 1) as u32;
        ui::marquee(d, about, at + line, room, self.ticks, WHITE)?;
        ui::marquee(d, &word, at + line * 2, room, self.ticks, GREY)
    }
}
