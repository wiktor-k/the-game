//! Garden squares as they're drawn: by what their script keeps there
//! (`garden.lisp`).

use super::*;

/// A garden square, an object with `weeds` in Tiled: the names of its own
/// that say what's on it, by number, see [`Num::Held`].
pub struct Plot {
    /// Something's in the way yet, as the object is drawn in Tiled.
    pub bush: u16,
    /// What grows there, an item, if anything.
    pub crop: u16,
    /// The day it was sown, or last left bare: what was sown before today
    /// is ripe.
    pub day: u16,
    /// How many bare days till there are weeds.
    pub weeds: u32,
}

impl Plot {
    /// How it looks as the names `held` stand `today`, if not as in Tiled.
    /// And what A does there, for the buttons in the corner.
    pub fn looks(&self, held: &[u32], today: u32) -> (Option<Sprite>, &'static str) {
        let [bush, crop, day] = [self.bush, self.crop, self.day].map(|n| held[usize::from(n)]);
        if bush > 0 {
            return (None, "LOOK");
        }
        let (growing, word) = match (crop as usize).checked_sub(1) {
            Some(_) if day == today => (Some(&SPROUT), "LOOK"),
            Some(crop) => (Some(ITEMS[crop].icon), "PICK"),
            None if today >= day + self.weeds => (Some(&WEEDS), "WEED"),
            None => (None, "SOW"),
        };
        (Some(Sprite::Soil(growing)), word)
    }
}
