//! What a monster's doing, named as it does it, and read, by who has the Rune
//! Bag: its scroll unrolls on X, and the fight waits till it's put away.

use super::*;
use crate::runes::{Lines, UNROLLED};

/// How long what a monster does is named, at least: a second, to read it.
const NAMED: u16 = crate::TICKS_PER_SECOND as u16;

/// A skill a monster's doing, or has just done.
pub(super) struct Doing {
    pub(super) who: usize,
    pub(super) skill: usize,
    /// What it's written in: copying, what's copied.
    runes: Lines,
    /// The battle's tick it began in.
    since: u16,
}

/// A scroll being read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Scroll {
    pub(super) runes: Lines,
    /// How far it's unrolled.
    pub(super) open: u8,
    /// Put away: it's rolling up.
    shut: bool,
}

impl Battle {
    /// Monster `who` does `skill`, copying `copied` maybe.
    pub(super) fn do_named(&mut self, who: usize, skill: usize, copied: Option<usize>) {
        self.doing = Some(Doing {
            who,
            skill,
            runes: skills::def(copied.unwrap_or(skill)).runes,
            since: self.tick,
        });
    }

    /// Whether what a monster did is still to be named for a while.
    pub(super) fn names(&self) -> bool {
        let since = |doing: &Doing| self.tick.wrapping_sub(doing.since);
        self.doing.as_ref().is_some_and(|d| since(d) < NAMED)
    }

    /// What a monster's doing is written in, if it can be read: with the Runes,
    /// while it's named.
    pub(super) fn readable(&self) -> Option<Lines> {
        let doing = self
            .doing
            .as_ref()
            .filter(|_| self.has_runes && self.busy())?;
        Some(doing.runes).filter(|runes| !runes.is_empty())
    }

    /// Whether a scroll's out, the fight waiting.
    pub(super) fn reads(&self) -> bool {
        self.scroll.is_some_and(|scroll| !scroll.shut)
    }

    /// A tick of reading, before the battle's own: X takes the scroll out, and it
    /// stays till any of A, B and X puts it away. Whether the fight waits for it.
    pub fn read(&mut self, pressed: Buttons) -> bool {
        let Some(scroll) = &mut self.scroll else {
            if let Some(runes) = self.readable().filter(|_| pressed.x) {
                self.scroll = Some(Scroll {
                    runes,
                    open: 0,
                    shut: false,
                });
            }
            return self.reads();
        };
        if scroll.shut {
            scroll.open = scroll.open.saturating_sub(1);
            self.scroll = self.scroll.filter(|scroll| scroll.open > 0);
            return false;
        }
        scroll.open = (scroll.open + 1).min(UNROLLED);
        scroll.shut = pressed.a || pressed.b || pressed.x;
        true
    }
}
