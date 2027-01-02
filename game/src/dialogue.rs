//! The text box, see the crate `ui`, with the game's pictures.

pub use defs::lines;
use ui::Look;

use crate::assets::{
    GOLD, ITEMS, KEY_A, KEY_B, KEY_DOWN, KEY_EMPTY, KEY_LEFT, KEY_RIGHT, KEY_UP, KEY_X, KEY_Y,
    SIGNS,
};

pub type Dialogue = ui::dialogue::Dialogue<'static>;

/// The pictures in one, and in a code's or a song's keys.
pub static LOOK: Look = Look {
    keys: [
        &KEY_DOWN, &KEY_LEFT, &KEY_RIGHT, &KEY_UP, &KEY_A, &KEY_B, &KEY_X, &KEY_Y,
    ],
    empty: &KEY_EMPTY,
    coin: &GOLD,
    item: &|item| ITEMS.get(item).map(|item| item.icon),
    tiles: &SIGNS,
};
