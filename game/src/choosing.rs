//! Choosing who of those along walks with the leader, and fights: the map goes
//! dark, the party steps apart, and A on one of them brings down a bar with those
//! waiting, to swap one in. Asked when someone joins with no room for them, by
//! `(choose-party)`, and with Y on the Status tab.

use core::mem::swap;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

use crate::{
    Buttons, Game,
    assets::{CHARACTERS, Sfx},
    items::{ALONG, MAX_PARTY, OTHERS, Others, Party, Stats},
    scaled::Scaled,
    ui::lineup::{Lineup, Someone, eased},
};

/// How long the party takes to step apart, and back; the bar to come down, and go
/// up; and two of them to swap, in ticks.
const APART: u16 = 24;
const DOWN: u16 = 14;
const SWAP: u16 = 20;
/// How much darker the map gets, in eighths.
const DARKER: u16 = 5;

/// What's being chosen.
pub(crate) struct Choosing {
    /// Who's just joined, waiting: a character; the bar's down for them.
    new: Option<u16>,
    /// The NPC they were till now, out of sight meanwhile.
    pub(crate) from: Option<usize>,
    /// Whose place in the party, never the leader's.
    place: usize,
    /// Who of those waiting, once it's chosen whose place.
    pick: Option<usize>,
    /// How far the party's stepped apart, in ticks; back again once it's `over`.
    apart: u16,
    pub(crate) over: bool,
    /// How far the bar's come down, in ticks.
    down: u16,
    /// Who of those waiting swapped with the one at the place just now, and for
    /// how many ticks.
    swap: Option<(usize, u16)>,
}

impl Choosing {
    /// For a party of so `many`: the place where there's room, or the last one's.
    /// `new` has just joined, till now the NPC `from`, if it was there.
    pub fn new(many: usize, new: Option<u16>, from: Option<usize>) -> Self {
        Self {
            new,
            from,
            place: many.min(MAX_PARTY - 1),
            pick: None,
            apart: 0,
            over: false,
            down: 0,
            swap: None,
        }
    }

    /// How bright the map is, in eighths.
    pub fn light(&self) -> u8 {
        8 - (self.apart * DARKER / APART) as u8
    }

    /// A tick with the buttons newly `pressed`; whether it's all over, everyone
    /// back where they were, and a sound.
    pub fn update(
        &mut self,
        pressed: Buttons,
        party: &mut Party,
        waiting: &mut Others,
    ) -> (bool, Option<Sfx>) {
        self.apart = match self.over {
            true => self.apart.saturating_sub(1),
            false => (self.apart + 1).min(APART),
        };
        self.swap = self.swap.map(|(k, t)| (k, t + 1)).filter(|s| s.1 < SWAP);
        let down = self.pick.or(self.swap.map(|(k, _)| k)).is_some() || self.new.is_some();
        self.down = match down && !self.over {
            true => (self.down + 1).min(DOWN),
            false => self.down.saturating_sub(1),
        };
        if self.over {
            return (self.apart == 0, None);
        }
        let Some(pick) = self.pick else {
            return (false, self.choose_place(pressed, party, waiting));
        };
        if pressed.b {
            self.pick = None;
            return (false, Some(Sfx::Close));
        }
        if pressed.a {
            match party.get_mut(self.place) {
                Some(goes) => swap(goes, &mut waiting[pick]),
                // Room for them: nobody goes.
                None => _ = party.push(waiting.remove(pick)),
            }
            (self.pick, self.new, self.swap) = (None, None, Some((pick, 0)));
            return (false, Some(Sfx::Equip));
        }
        let to = match () {
            _ if pressed.right => (pick + 1).min(waiting.len() - 1),
            _ if pressed.left => pick.saturating_sub(1),
            _ => pick,
        };
        self.pick = Some(to);
        (false, (to != pick).then_some(Sfx::Cursor))
    }

    /// The same while it's chosen whose place: left and right go to another, A
    /// takes it, B is done.
    fn choose_place(&mut self, pressed: Buttons, party: &Party, waiting: &Others) -> Option<Sfx> {
        if pressed.b {
            self.over = true;
            return Some(Sfx::Close);
        }
        if pressed.a {
            // Nobody left to, all in by now.
            if waiting.is_empty() {
                return Some(Sfx::Denied);
            }
            let new = (waiting.iter()).position(|s| Some(s.character) == self.new);
            self.pick = Some(new.unwrap_or(0));
            return Some(Sfx::Open);
        }
        // The second stands on the leader's left, the third on their right; to
        // the first empty place, not past it.
        let to = match () {
            _ if pressed.left => 1,
            _ if pressed.right => party.len().min(MAX_PARTY - 1),
            _ => self.place,
        };
        let moved = to != self.place;
        self.place = to;
        moved.then_some(Sfx::Cursor)
    }

    /// Someone, for the picture.
    fn someone(&self, stats: &Stats) -> Someone<'static> {
        let def = &CHARACTERS[usize::from(stats.character)];
        let up = stats.hp > 0;
        Someone {
            sprite: if up { def.sprite } else { def.poses.down },
            up,
            name: stats.name,
            hp: (stats.hp, stats.most_hp()),
            mp: (stats.mp, stats.most_mp()),
            new: self.new == Some(stats.character),
        }
    }
}

impl Game {
    /// Everyone along, as they are now: those walking, then those waiting.
    pub(crate) fn along(&self) -> heapless::Vec<Stats, ALONG> {
        self.party.iter().chain(&self.waiting).copied().collect()
    }

    /// Asks who walks along, if there's anyone else; whether it did.
    pub(crate) fn choose_party(&mut self) -> bool {
        if self.waiting.is_empty() {
            return false;
        }
        self.choosing = Some(Choosing::new(self.party.len(), None, None));
        self.play(Sfx::Open);
        true
    }

    /// Who walks along being chosen, till it's over.
    pub(crate) fn update_choosing(&mut self, pressed: Buttons) {
        let Some(choosing) = &mut self.choosing else {
            return;
        };
        let (over, sound) = choosing.update(pressed, &mut self.party, &mut self.waiting);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        if over {
            self.choosing = None;
        }
        // Everyone as they look now, one more maybe.
        self.update_followers(false);
    }

    /// Draws it over the dark map, `seen` from its corner at `view`.
    pub(crate) fn draw_choosing<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut Scaled<D>,
        view: Point,
    ) -> Result<(), D::Error> {
        let Some(choosing) = &self.choosing else {
            return Ok(());
        };
        let someone = |stats| choosing.someone(stats);
        let waiting: heapless::Vec<Someone, OTHERS> = self.waiting.iter().map(someone).collect();
        let stands = |place: usize| match place.checked_sub(1).map(|n| self.followers.get(n)) {
            Some(Some(follower)) => follower.px(),
            _ => self.player.px(),
        };
        let lineup = Lineup {
            walking: core::array::from_fn(|place| self.party.get(place).map(someone)),
            from: core::array::from_fn(|place| stands(place) - view),
            apart: eased(choosing.apart, APART),
            place: (!choosing.over).then_some(choosing.place),
            waiting: &waiting,
            down: eased(choosing.down, DOWN),
            pick: choosing.pick,
            swap: choosing.swap.map(|(k, t)| (k, eased(t, SWAP))),
            tick: self.tick,
        };
        lineup.draw(d)?;
        match choosing.over {
            true => Ok(()),
            false => lineup.draw_buttons(d),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec;

    const NONE: Buttons = Buttons {
        up: false,
        down: false,
        left: false,
        right: false,
        center: false,
        a: false,
        b: false,
        x: false,
        y: false,
        repeat: false,
    };
    const A: Buttons = Buttons { a: true, ..NONE };
    const B: Buttons = Buttons { b: true, ..NONE };
    const LEFT: Buttons = Buttons { left: true, ..NONE };
    const RIGHT: Buttons = Buttons {
        right: true,
        ..NONE
    };

    /// So many of a party, and others waiting, by character.
    struct Along(Party, Others);

    impl Along {
        fn of(party: &[u16], waiting: &[u16]) -> Self {
            let all = |who: &[u16]| who.iter().map(|&c| Stats::new(c)).collect::<Others>();
            Self(all(party).into_iter().collect(), all(waiting))
        }

        /// Who walks, and who waits.
        fn who(&self) -> (std::vec::Vec<u16>, std::vec::Vec<u16>) {
            let who = |all: &[Stats]| all.iter().map(|s| s.character).collect();
            (who(&self.0), who(&self.1))
        }

        /// Chosen with these `buttons`, one a tick, then left to end; whether
        /// it did.
        fn choose(&mut self, choosing: &mut Choosing, buttons: &[Buttons]) -> bool {
            for &pressed in buttons {
                choosing.update(pressed, &mut self.0, &mut self.1);
            }
            (0..APART).any(|_| choosing.update(NONE, &mut self.0, &mut self.1).0)
        }
    }

    /// Never the leader, nor past where there's room; B without a swap leaves all
    /// as it was.
    #[test]
    fn swaps_two() {
        let mut along = Along::of(&[0, 1, 2], &[3]);
        let mut choosing = Choosing::new(3, Some(3), None);
        assert!(along.choose(&mut choosing, &[A, B, LEFT, LEFT, B]));
        assert_eq!(along.who(), (vec![0, 1, 2], vec![3]));
        let mut choosing = Choosing::new(3, Some(3), None);
        assert!(!along.choose(&mut choosing, &[LEFT, A, RIGHT, A]));
        assert_eq!(along.who(), (vec![0, 3, 2], vec![1]));
        assert!(along.choose(&mut choosing, &[RIGHT, RIGHT, A, A, B]));
        assert_eq!(along.who(), (vec![0, 3, 1], vec![2]));
    }

    /// Where there's room, someone steps in and nobody out; then there's nobody
    /// left to choose.
    #[test]
    fn fills_an_empty_place() {
        let mut along = Along::of(&[0], &[2]);
        let mut choosing = Choosing::new(1, None, None);
        assert!(along.choose(&mut choosing, &[RIGHT, A, A, A, B]));
        assert_eq!(along.who(), (vec![0, 2], vec![]));
    }
}
