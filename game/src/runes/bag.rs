//! The Runes, over the bag: those there are, and those of several in one piece.

use super::{
    list::{self, Entry},
    *,
};

/// The pages, in the order they're turned: single runes, and those in one
/// piece, if there are any.
const PAGES: [&str; 2] = ["Runes", "Big runes"];

#[derive(Default)]
pub struct Bag {
    pub open: bool,
    /// On the page of those in one piece.
    joined: bool,
    cursor: usize,
    /// How long the cursor's been there, for lines that scroll.
    ticks: u32,
}

impl Bag {
    /// Opened from the bag, on the page last up.
    pub fn open(&mut self) {
        (self.open, self.ticks) = (true, 0);
    }

    /// A tick: left and right turn the page, up and down choose one in one
    /// piece, B closes it. The sound of it.
    pub fn update(&mut self, pressed: Buttons, inventory: &[u8]) -> Option<Sfx> {
        self.ticks = self.ticks.wrapping_add(1);
        if pressed.b {
            self.open = false;
            return Some(Sfx::Close);
        }
        let before = (self.joined, self.cursor);
        let count = joined_in(inventory).count();
        // What was there may be gone since.
        self.joined &= count > 0;
        if (pressed.left || pressed.right) && count > 0 {
            (self.joined, self.cursor) = (!self.joined, 0);
        }
        if self.joined {
            self.cursor = ui::step(self.cursor.min(count - 1), pressed, count);
        }
        if before == (self.joined, self.cursor) {
            return None;
        }
        self.ticks = 0;
        Some(Sfx::Cursor)
    }

    /// Fills `area`, a window, with the page.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        inventory: &[u8],
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let (left, top) = (area.top_left.x + 5, area.top_left.y + 3);
        let right = area.top_left.x + area.size.width as i32 - 6;
        draw_title(d, area, PAGES[usize::from(self.joined)])?;
        if joined_in(inventory).next().is_some() {
            ui::left_arrow(d, Point::new(left + 1, top + 4))?;
            ui::arrow(d, Point::new(right, top + 4), false)?;
        }
        divider(d, area, top + 11)?;
        if !self.joined {
            return draw_piles(d, area, inventory);
        }
        list::draw(
            d,
            area,
            joined_in(inventory).map(Entry::Joined),
            (self.cursor, self.ticks),
            (|_| u8::MAX, &[]),
            |entry| match entry {
                Entry::Joined(item) => (ui::count(inventory[item]), WHITE),
                Entry::Skill(..) => (heapless::String::new(), WHITE),
            },
        )
    }
}

/// How many there are of each rune, under the page's title: a colour a row, a
/// sign a column.
fn draw_piles<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    inventory: &[u8],
) -> Result<(), D::Error> {
    let (apart, signs) = (Point::new(18, 22), LETTERS.len() as i32);
    let wide = (signs - 1) * apart.x + SIDE;
    let corner = Point::new(area.center().x - wide / 2, area.top_left.y + 24);
    for (n, rune) in (0..).zip((0..Rune::COUNT as u8).map(Rune)) {
        let at = corner + apart.component_mul(Point::new(n % signs, n / signs));
        draw_pile(
            d,
            item_of(rune),
            at + Point::new(0, SIDE),
            inventory[item_of(rune)],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::ITEM_COUNT;

    /// The page of those in one piece is there while there are any.
    #[test]
    fn a_page_of_those_in_one_piece() {
        let right = Buttons {
            right: true,
            ..Buttons::default()
        };
        let mut inventory = [0; ITEM_COUNT];
        let mut bag = Bag::default();
        bag.open();
        assert_eq!((bag.update(right, &inventory), bag.joined), (None, false));
        inventory[FIRST_JOINED] = 1;
        bag.update(right, &inventory);
        assert!(bag.joined);
        inventory[FIRST_JOINED] = 0;
        bag.update(Buttons::default(), &inventory);
        assert!(!bag.joined);
    }
}
