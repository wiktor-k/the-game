//! The pictures a text box has in it, and a line of its text.

use defs::{BUTTONS, HIGHLIGHT, Picture};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

use crate::{CHAR, Sheet, scaled::Scaled};

/// The most of an item's icon there is to see, square.
const ICON: u32 = 16;

/// The pictures: the game's, baked in, or read from its files.
pub struct Look<'a> {
    /// The keys of [`BUTTONS`], and one with nothing on it.
    pub keys: [&'a Sheet<'a>; BUTTONS.len()],
    pub empty: &'a Sheet<'a>,
    /// Beside an amount of money.
    pub coin: &'a Sheet<'a>,
    /// An item's icon, by the item's number.
    pub item: &'a (dyn Fn(usize) -> Option<&'a Sheet<'a>> + Sync),
    /// The tiles scrolls are written in, by number.
    pub tiles: &'a [Sheet<'a>],
}

impl<'a> Look<'a> {
    /// What `picture` in text looks like.
    fn of(&self, picture: Picture) -> Option<&'a Sheet<'a>> {
        match picture {
            Picture::Item(item) => (self.item)(item),
            Picture::Button(button) => self.keys.get(button).copied(),
            Picture::Tile(tile) => self.tiles.get(usize::from(tile.0)),
        }
    }

    /// The key that plays note `n`, or is a code's: every button but B, in
    /// [`BUTTONS`]' order.
    pub fn note(&self, n: usize) -> &'a Sheet<'a> {
        let b = 5;
        self.keys[n + usize::from(n >= b)]
    }
}

/// How big a picture is at most in a line of a text box, in the screen's
/// pixels, `scale` of them to one of the game's; and how wide its room is,
/// in the game's: no more than two letters'. Icons all take the same, so
/// what's after them in a list lines up, and don't touch it; tiles lie close,
/// as on a scroll.
fn line_room(picture: Picture, sheet: &Sheet, scale: u32) -> (Size, u32) {
    let most = Size::new_equal(ICON.min((CHAR.height - 1) * scale));
    let wide = match picture {
        Picture::Button(_) | Picture::Tile(_) => sheet.fit_size(most).width,
        Picture::Item(_) => most.width + scale,
    };
    (most, wide.div_ceil(scale) + 1)
}

/// Draws a line of a text box from `at`, in `ink`, or `lit` where it's
/// highlighted, as from the start if it's `on`. Its pictures are as tall as
/// its letters: in the screen's own pixels, not the game's bigger ones. One
/// takes a bit less than the two letters' room it's counted as.
pub fn draw_line<D: DrawTarget<Color = Rgb565>>(
    screen: &mut Scaled<D>,
    text: &str,
    mut at: Point,
    (ink, lit): (Rgb565, Rgb565),
    mut on: bool,
    look: &Look,
) -> Result<(), D::Error> {
    let scale = screen.scale();
    let mut rest = text;
    while !rest.is_empty() {
        let special = |c: char| Picture::of(c).is_some() || HIGHLIGHT.contains(&c);
        let (plain, after) = rest.split_at(rest.find(special).unwrap_or(rest.len()));
        crate::text(screen, plain, at, if on { lit } else { ink })?;
        at.x += plain.len() as i32 * CHAR.width as i32;
        let Some(c) = after.chars().next() else {
            break;
        };
        rest = &after[c.len_utf8()..];
        let Some(picture) = Picture::of(c) else {
            on = c == HIGHLIGHT[0];
            continue;
        };
        let Some(sheet) = look.of(picture) else {
            continue;
        };
        // In the middle of its room, and of the capitals beside it.
        let (most, room) = line_room(picture, sheet, scale);
        let size = sheet.fit_size(most);
        // With no middle there, a pixel to the left, and down.
        let corner = Size::new(room, CHAR.height - 1) * scale - size + Size::new(0, 1);
        let place = at * scale as i32 + corner / 2;
        sheet.draw_fit(screen.inner(), place, most)?;
        at.x += room as i32;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{GREY, YELLOW};
    use defs::Tile;
    use embedded_graphics::primitives::Rectangle;

    /// Only what's between a highlight's ends is in its colour, or up to
    /// its end if it began before; the ends take no room.
    #[test]
    fn highlights_are_in_their_colour() {
        use embedded_graphics::mock_display::MockDisplay;
        let (ink, lit) = (GREY, YELLOW);
        let [open, close] = HIGHLIGHT;
        let none = Sheet::new(1, &[]);
        let look = Look {
            keys: [&none; BUTTONS.len()],
            empty: &none,
            coin: &none,
            item: &|_| None,
            tiles: &[],
        };
        for (text, on, expected) in [
            (std::format!("I{open}I{close}I"), false, [ink, lit, ink]),
            (std::format!("II{close}I"), true, [lit, lit, ink]),
            (std::format!("I{open}II"), false, [ink, lit, lit]),
        ] {
            let mut display = MockDisplay::new();
            let mut screen = Scaled::new(&mut display, 1);
            draw_line(&mut screen, &text, Point::zero(), (ink, lit), on, &look).unwrap();
            for (n, color) in expected.into_iter().enumerate() {
                let left = n as i32 * CHAR.width as i32;
                let letter = Rectangle::new(Point::new(left, 0), CHAR);
                let drawn = letter.points().filter_map(|p| display.get_pixel(p));
                let drawn: std::vec::Vec<Rgb565> = drawn.collect();
                assert!(!drawn.is_empty() && drawn.iter().all(|&c| c == color));
            }
        }
    }

    /// In a text box's line a picture fits in the two letters' room it's
    /// counted as, whatever the screen's scale: a line never runs out of
    /// its box.
    #[test]
    fn pictures_fit_in_a_line() {
        // As big as they get.
        let sheet = Sheet::new(16, &[0; 16 * 16 * 2]);
        for picture in [Picture::Item(0), Picture::Button(0), Picture::Tile(Tile(0))] {
            for scale in 1..=4 {
                let (most, room) = line_room(picture, &sheet, scale);
                assert!(most.width <= room * scale && room <= 2 * CHAR.width);
            }
        }
    }
}
