//! Skipping a scene, one from `(lock skippable)` on: B held, a ring closes
//! round it, and the scene goes on at many times its speed, in the dark, its
//! texts by themselves, till it's over or there's something for the player to
//! do. It's played, not left out, so all it does is done.

use embedded_graphics::{
    pixelcolor::Rgb565,
    prelude::*,
    primitives::{PrimitiveStyle, Triangle},
};

use crate::{
    Buttons, Game,
    audio::AudioEvent,
    field,
    npc::Npc,
    scaled::Scaled,
    ui::{GREY, Pad, WHITE},
};

/// Ticks B is held for it, and from when on the ring's there: not for a tap.
const HOLD: u16 = 60;
const SHOWN: u16 = 8;
/// Ticks B's there from the scene's start on, or since it was pressed last,
/// to say there's that; and how many of them it takes to fade.
const SAID: u16 = 150;
const FADES: u16 = 16;
/// Ticks of the scene that go by in one.
const TIMES: u32 = 8;

/// How far a scene's skipping is.
#[derive(Default)]
pub(crate) struct Skip {
    /// Ticks B has been held.
    held: u16,
    /// Ticks B's still there.
    said: u16,
    /// Whether there was a scene to skip a tick ago.
    playing: bool,
    /// Off it goes.
    pub(crate) on: bool,
}

impl Game {
    /// Whether a scene plays by itself now, one the player may skip: nothing
    /// asked, and nothing up for them to do.
    fn plays_itself(&self) -> bool {
        let width = self.view().width;
        let asked = self.dialogue.as_ref().is_some_and(|d| d.asking(width));
        let up = self.menu.is_some()
            || self.battle.is_some()
            || self.flute.is_some()
            || self.teach.is_some()
            || self.duel.is_some()
            || self.dice.is_some()
            || self.who.is_some()
            || self.listing.is_some()
            || self.choosing.is_some()
            || self.give.is_some()
            || self.teaching.is_some()
            || self.stealing.is_some()
            || self.slots.is_some()
            || self.title.is_some();
        // On the way to another map, or asleep, in the middle of it.
        let between = self.skip.on && (self.transition.is_some() || self.sleep.is_some());
        !asked && !up && (between || self.npcs.iter().any(Npc::skippable))
    }

    /// B held through a scene, long enough, skips it.
    pub(crate) fn hold_to_skip(&mut self, input: Buttons) {
        let playing = !self.skip.on && self.plays_itself();
        let held = match input.b && playing {
            true => self.skip.held + 1,
            false => 0,
        };
        self.skip = Skip {
            held: held % HOLD,
            said: match playing {
                true if held > 0 || !self.skip.playing => SAID,
                // Later, if there's a text over it.
                true if self.covered() => self.skip.said,
                true => self.skip.said.saturating_sub(1),
                false => 0,
            },
            playing,
            on: self.skip.on || held == HOLD,
        };
    }

    /// As many ticks of the scene as go by in one, while it plays by itself,
    /// A pressed for its texts. Of its sounds only the music's heard.
    pub(crate) fn skip_on(&mut self, input: Buttons) {
        for _ in 0..TIMES {
            let text = self.dialogue.is_some() && !self.prev.a;
            self.step(Buttons {
                a: text,
                ..Buttons::default()
            });
            self.skip.on = self.plays_itself();
            if !self.skip.on {
                break;
            }
        }
        self.audio.retain(|e| !matches!(e, AudioEvent::Sfx(_)));
        // B still held isn't pressed again, on a choice say.
        self.prev = input;
    }

    /// Whether a text's over the buttons' corner.
    fn covered(&self) -> bool {
        self.dialogue.is_some() && !self.dialogue_top()
    }

    /// B where it is among the buttons, by itself, with a ring as it's held;
    /// over a text only then.
    pub(crate) fn draw_skip<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
    ) -> Result<(), D::Error> {
        let Skip { held, said, .. } = self.skip;
        let covered = self.covered();
        if said == 0 || (covered && held == 0) {
            return Ok(());
        }
        let pad = Pad {
            words: [None, None, None, Some("SKIP")],
            rings: false,
            soft: !covered && !self.dark(),
            light: (said * 8 / FADES).min(8) as u8,
            held: (held.saturating_sub(SHOWN).into(), (HOLD - SHOWN).into()),
            ..Pad::default()
        };
        pad.draw(screen, field::pad_middle(screen))
    }

    /// The dark it goes by in, and two arrows, one lit after the other.
    pub(crate) fn draw_skipping<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
    ) -> Result<(), D::Error> {
        screen.clear(Rgb565::BLACK)?;
        let size = screen.size();
        let middle = Point::new(size.width as i32, size.height as i32) / 2;
        for n in 0..2 {
            let lit = self.tick / 64 % 2 == n;
            let at = middle + Point::new(n as i32 * 9 - 9, 0);
            Triangle::new(
                at - Point::new(0, 6),
                at + Point::new(0, 6),
                at + Point::new(6, 0),
            )
            .into_styled(PrimitiveStyle::with_fill(if lit { WHITE } else { GREY }))
            .draw(screen)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::npc::Op;
    use crate::npc_tests::talking;
    use crate::tests::PRESS_A as A;

    const NONE: Buttons = Buttons { a: false, ..A };
    const B: Buttons = Buttons { b: true, ..NONE };

    /// A scene of half a minute and two texts, then a question; how long it
    /// took from B held to where it's done what it does, if it did.
    fn skipped(skippable: bool, held: u16) -> (Option<u16>, Game) {
        let scene: [Op; 9] = [
            Op::Lock(skippable),
            Op::Wait(900),
            Op::Say("A word. Then another word, and some more of them."),
            Op::Wait(900),
            Op::Say("The last word."),
            Op::Set(0),
            Op::Ask("Well?", None),
            Op::Choice("Yes", 8),
            Op::End,
        ];
        let mut game = talking(crate::fixtures::leak(scene));
        game.update(A);
        let done = (0..600).find(|&t| {
            game.update(if t < held { B } else { NONE });
            game.flags[0]
        });
        (done, game)
    }

    /// B held long enough, and a scene's over in a few seconds, all it does
    /// done, but for what it asks; held too short, or through one that isn't
    /// to be skipped, it takes its time.
    #[test]
    fn a_scene_is_skipped() {
        let (done, mut game) = skipped(true, 600);
        assert!(done.is_some_and(|t| t < 400), "{done:?}");
        for _ in 0..40 {
            game.update(B);
        }
        let asked = game.dialogue.as_ref().expect("the question's gone");
        assert!(asked.choosing(game.view().width) && !game.skip.on);
        assert_eq!(asked.answer(), None, "B answered it");
        assert!(skipped(true, HOLD - 2).0.is_none());
        assert!(skipped(false, 600).0.is_none());
    }
}
