//! Text with pictures in it: a coin for $, items' and cards' icons, the
//! buttons' keys, scrolls' runes, the journal, each a character standing for it.

use defs::Picture;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

use crate::{
    assets::{CARD_ICON, GOLD, ITEMS, JOURNAL_ICON, SIGNS, Sheet},
    dialogue::LOOK,
    items::Gain,
    ui::{self, CHAR, WHITE},
};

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
            Picture::Button(button) => Some(LOOK.keys[button]),
            Picture::Rune(rune) => SIGNS.get(usize::from(rune.0)),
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
