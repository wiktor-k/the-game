//! Text with pictures in it: a coin for $, items' and cards' icons, the
//! buttons' keys, the journal, each a character standing for it.

use defs::Picture;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

use crate::{
    assets::{
        CARD_ICON, GOLD, ITEMS, JOURNAL_ICON, KEY_A, KEY_B, KEY_DOWN, KEY_LEFT, KEY_RIGHT, KEY_UP,
        KEY_X, KEY_Y, Sheet,
    },
    items::Gain,
    scaled::Scaled,
    ui::{self, CHAR, WHITE},
};

/// The keys of [`defs::BUTTONS`].
const KEYS: [&Sheet; defs::BUTTONS.len()] = [
    &KEY_DOWN, &KEY_LEFT, &KEY_RIGHT, &KEY_UP, &KEY_A, &KEY_B, &KEY_X, &KEY_Y,
];

const CARD_GLYPH: char = '\u{F000}';
/// The journal's.
pub const JOURNAL_GLYPH: char = '\u{F001}';

/// The most an icon takes in a message: in the item list's size.
pub const ICON: Size = Size::new(16, 16);

/// A character standing for `gain`'s icon in a message.
pub fn icon_char(gain: Gain) -> char {
    match gain {
        Gain::Item(item) => Picture::Item(item).char(),
        Gain::Card(_) | Gain::Cards => CARD_GLYPH,
    }
}

/// The icon a character in a message stands for, see [`icon_char`].
fn icon_of(c: char) -> Option<&'static Sheet> {
    match c {
        CARD_GLYPH => Some(&CARD_ICON),
        JOURNAL_GLYPH => Some(&JOURNAL_ICON),
        _ => match Picture::of(c)? {
            Picture::Item(item) => ITEMS.get(item).map(|item| item.icon),
            Picture::Button(button) => Some(KEYS[button]),
        },
    }
}

/// How wide a message's character is drawn: a $ as a coin, an icon's
/// character as the icon and a gap.
fn glyph_width(c: char) -> u32 {
    match (c, icon_of(c)) {
        ('$', _) => GOLD.size().width + 1,
        (_, Some(icon)) => icon.fit_size(ICON).width + 2,
        _ => CHAR.width,
    }
}

/// Whether a message has icons in it, so rows as tall as them.
pub fn has_icons(text: &str) -> bool {
    text.chars().any(|c| icon_of(c).is_some())
}

pub fn width(text: &str) -> u32 {
    text.chars().map(glyph_width).sum()
}

/// Draws a message's `text` from `at`, in a row `height` high, everything
/// in its middle: a $ as a coin, an icon's character as the icon.
pub fn draw<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    text: &str,
    at: Point,
    height: u32,
) -> Result<(), D::Error> {
    let middle = |h: u32| (height as i32 - h as i32) / 2;
    let mut x = at.x;
    let mut rest = text;
    while !rest.is_empty() {
        let special = rest.find(|c| c == '$' || icon_of(c).is_some());
        let (plain, after) = rest.split_at(special.unwrap_or(rest.len()));
        ui::text(d, plain, Point::new(x, at.y + middle(CHAR.height)), WHITE)?;
        x += plain.len() as i32 * CHAR.width as i32;
        let Some(c) = after.chars().next() else {
            break;
        };
        match icon_of(c) {
            Some(icon) => {
                let fit = icon.fit_size(ICON);
                icon.draw_fit(d, Point::new(x, at.y + middle(fit.height)), ICON)?;
            }
            // A coin, on the text's baseline.
            None => GOLD.draw_all(d, Point::new(x, at.y + middle(CHAR.height) + 2))?,
        }
        x += glyph_width(c) as i32;
        rest = &after[c.len_utf8()..];
    }
    Ok(())
}

/// How big a picture is at most in a line of a text box, in the screen's
/// pixels, `scale` of them to one of the game's; and how wide its room is,
/// in the game's: no more than two letters'. Icons all take the same, so
/// what's after them in a list lines up.
fn line_room(picture: char, scale: u32) -> (Size, u32) {
    let most = Size::new_equal(ICON.width.min((CHAR.height - 1) * scale));
    let wide = match (Picture::of(picture), icon_of(picture)) {
        (Some(Picture::Button(_)), Some(key)) => key.fit_size(most).width,
        _ => most.width,
    };
    (most, wide.div_ceil(scale) + 1)
}

/// Draws a line of a text box from `at`, its pictures as tall as its
/// letters: in the screen's own pixels, not the game's bigger ones. One
/// takes a bit less than the two letters' room it's counted as.
pub fn draw_line<D: DrawTarget<Color = Rgb565>>(
    screen: &mut Scaled<D>,
    text: &str,
    mut at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let scale = screen.scale();
    let mut rest = text;
    while !rest.is_empty() {
        let picture = (rest.char_indices()).find_map(|(i, c)| Some((i, c, icon_of(c)?)));
        let (plain, after) = rest.split_at(picture.map_or(rest.len(), |(i, ..)| i));
        ui::text(screen, plain, at, color)?;
        at.x += plain.len() as i32 * CHAR.width as i32;
        let Some((_, c, icon)) = picture else {
            break;
        };
        // In the middle of its room, and of the capitals beside it.
        let (most, room) = line_room(c, scale);
        let size = icon.fit_size(most);
        // With no middle there, a pixel to the left, and down.
        let corner = Size::new(room, CHAR.height - 1) * scale - size + Size::new(0, 1);
        let place = at * scale as i32 + corner / 2;
        icon.draw_fit(screen.inner(), place, most)?;
        at.x += room as i32;
        rest = &after[c.len_utf8()..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In a text box's line a picture fits in the two letters' room it's
    /// counted as, whatever the screen's scale: a line never runs out of
    /// its box.
    #[test]
    fn pictures_fit_in_a_line() {
        for picture in [Picture::Item(0), Picture::Button(0)] {
            for scale in 1..=4 {
                let (most, room) = line_room(picture.char(), scale);
                assert!(most.width <= room * scale && room <= 2 * CHAR.width);
            }
        }
    }
}
