//! Garden squares: what's planted in them, ripe after a night or in the
//! rain, and the weeds that come.

use super::*;

/// A garden square, a `plot` object in Tiled; its script plants and
/// harvests, flags say what's on it.
pub struct Plot {
    /// What's on it at first, a tile, until this flag is set.
    pub start: Option<(u16, u16)>,
    /// A flag for each seed, set while it grows here, and its crop's looks.
    pub seeds: &'static [(u16, &'static Sheet)],
    /// Set by a night's sleep when something's planted.
    pub ripe: u16,
    /// Set by a night's sleep after `WEEDS_NIGHTS` bare ones.
    pub weeds: u16,
    /// How many bare nights in a row so far, a bit each.
    pub idle: [u16; 2],
}

/// Bare nights before a cleared plot grows weeds.
pub const WEEDS_NIGHTS: u8 = 3;
/// Ticks of rain on what's planted before it's ripe, as after a night.
pub const RAIN_RIPENS: u16 = 10 * crate::TICKS_PER_SECOND as u16;
// Counted in `Plot::idle`'s two bits.
const _: () = assert!(WEEDS_NIGHTS <= 4);

impl Plot {
    pub fn sprite(&self, flags: &[bool]) -> Sprite {
        let set = |flag: u16| flags[usize::from(flag)];
        if let Some((tile, gone)) = self.start
            && !set(gone)
        {
            return Sprite::Tile(tile);
        }
        match self.seeds.iter().find(|&&(flag, _)| set(flag)) {
            Some(&(_, crop)) if set(self.ripe) => Sprite::Soil(Some(crop)),
            Some(_) => Sprite::Soil(Some(&SPROUT)),
            None if set(self.weeds) => Sprite::Soil(Some(&WEEDS)),
            None => Sprite::Soil(None),
        }
    }

    /// What A does there, for the buttons in the corner.
    pub fn a(&self, flags: &[bool]) -> &'static str {
        let set = |flag: u16| flags[usize::from(flag)];
        match self.sprite(flags) {
            Sprite::Soil(None) => "SOW",
            Sprite::Soil(_) if set(self.ripe) => "PICK",
            Sprite::Soil(_) if set(self.weeds) => "WEED",
            _ => "LOOK",
        }
    }

    /// Whether something's planted and not ripe yet.
    pub fn growing(&self, flags: &[bool]) -> bool {
        let set = |flag: u16| flags[usize::from(flag)];
        self.seeds.iter().any(|&(flag, _)| set(flag)) && !set(self.ripe)
    }

    /// A night passes: what's planted ripens; bare soil left long enough
    /// grows weeds.
    pub fn grow(&self, flags: &mut [bool]) {
        let set = |flag: u16| flags[usize::from(flag)];
        let planted = self.seeds.iter().any(|&(flag, _)| set(flag));
        let covered = self.start.is_some_and(|(_, gone)| !set(gone));
        let bare = !planted && !covered && !set(self.weeds);
        let nights = if bare {
            self.idle
                .iter()
                .rev()
                .fold(0, |n, &bit| n << 1 | u8::from(set(bit)))
                + 1
        } else {
            0
        };
        if planted {
            flags[usize::from(self.ripe)] = true;
        }
        if nights >= WEEDS_NIGHTS {
            flags[usize::from(self.weeds)] = true;
        }
        let nights = nights % WEEDS_NIGHTS;
        for (n, &bit) in self.idle.iter().enumerate() {
            flags[usize::from(bit)] = nights >> n & 1 != 0;
        }
    }
}
