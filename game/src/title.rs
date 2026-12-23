//! The start screen: the star cube far to the left on black, turning slowly
//! to each choice's angle, and the choices bottom right with no window
//! behind them: New Game, Continue (with a save, then the first under the
//! cursor), Load and Credits. Up from the first goes round to the last.
//! What the Credits say is `start.lisp`'s.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use libm::sinf;

use crate::{
    Buttons,
    assets::Sfx,
    cube::{self, Cube, Turn},
    ui,
};

/// Each choice's angle for the cube: yaw, pitch and roll, in radians.
/// Close to each other, so the cube turns only a little from one to the
/// next; none shows a side flat on.
const NEW_GAME_TURN: [f32; 3] = [3.78, -1.13, 1.14];
const CONTINUE_TURN: [f32; 3] = [3.62, -0.89, 0.74];
const LOAD_TURN: [f32; 3] = [3.3, -0.89, 0.26];
const CREDITS_TURN: [f32; 3] = [3.54, -0.65, 0.34];
/// How fast the cube turns: at most `MAX_TURN` radians a tick, and
/// `EASE` of the way left, so it slows down as it gets there.
const MAX_TURN: f32 = 0.00225;
const EASE: f32 = 0.0075;
/// Where it starts: turned this far (radians, about the vertical) from the
/// first choice's angle, turning in.
const TURN_IN: f32 = -0.7;
/// Its middle and how big it is on a 240-pixel screen, in proportion on
/// others: far to the left, a quarter in sight.
const CUBE_X: f32 = -50.0;
const CUBE_Y: f32 = 105.0;
const CUBE_SIZE: f32 = 300.0;
/// A slight sway, this far (radians), back and forth every `SWAY_MS`
/// times 2π milliseconds.
const SWAY: f32 = 0.03;
const SWAY_MS: f32 = 1700.0;
/// The choices: a row each, this far from the bottom right, as wide as
/// the longest.
const ROW: i32 = 12;
const MARGIN: i32 = 6;
const LONGEST: i32 = 8;

/// What the start screen offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Choice {
    NewGame,
    Continue,
    Load,
    Credits,
}

impl Choice {
    fn name(self) -> &'static str {
        match self {
            Choice::NewGame => "New Game",
            Choice::Continue => "Continue",
            Choice::Load => "Load",
            Choice::Credits => "Credits",
        }
    }

    fn turn(self) -> [f32; 3] {
        match self {
            Choice::NewGame => NEW_GAME_TURN,
            Choice::Continue => CONTINUE_TURN,
            Choice::Load => LOAD_TURN,
            Choice::Credits => CREDITS_TURN,
        }
    }
}

/// What a press on the start screen does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TitleAction {
    None,
    Play(Sfx),
    Pick(Choice),
}

pub struct Title {
    cursor: usize,
    /// Whether there's a save to go on from: Continue is there then.
    saved: bool,
    /// The cube's angle now.
    turn: Turn,
    cube: Cube,
}

impl Title {
    /// The cursor on Continue if there's a save, else on New Game.
    pub fn new(saved: bool) -> Self {
        let mut title = Self {
            cursor: usize::from(saved),
            saved,
            turn: cube::euler([0.0; 3]),
            cube: Cube::new(),
        };
        title.turn = cube::then(title.target(), cube::axis([0.0, 1.0, 0.0], TURN_IN));
        title
    }

    fn choices(&self) -> heapless::Vec<Choice, 4> {
        let mut choices = heapless::Vec::new();
        let _ = choices.push(Choice::NewGame);
        if self.saved {
            let _ = choices.push(Choice::Continue);
        }
        let _ = choices.extend_from_slice(&[Choice::Load, Choice::Credits]);
        choices
    }

    /// The choice under the cursor.
    pub fn choice(&self) -> Choice {
        self.choices()[self.cursor]
    }

    /// The angle the cube turns to: the choice's.
    fn target(&self) -> Turn {
        cube::euler(self.choice().turn())
    }

    /// Turns the cube a little towards the choice's angle.
    pub fn turn_on(&mut self) {
        let target = self.target();
        let left = cube::angle_between(self.turn, target);
        if left > 1e-4 {
            let step = (left * EASE).min(MAX_TURN);
            self.turn = cube::slerp(self.turn, target, (step / left).min(1.0));
        }
    }

    /// Up and down choose, going round from one end to the other; A picks.
    pub fn update(&mut self, pressed: Buttons) -> TitleAction {
        if pressed.up || pressed.down {
            self.cursor = ui::step(self.cursor, pressed, self.choices().len());
            return TitleAction::Play(Sfx::Cursor);
        }
        if pressed.a {
            return TitleAction::Pick(self.choice());
        }
        TitleAction::None
    }

    /// Black, and the cube on it at the screen's own pixels, `ms` into its
    /// sway.
    pub fn draw_cube<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        ms: u32,
    ) -> Result<(), D::Error> {
        d.clear(Rgb565::BLACK)?;
        let area = d.bounding_box();
        let k = area.size.width.min(area.size.height) as f32 / 240.0;
        let sway = cube::axis([0.3, 1.0, 0.2], sinf(ms as f32 / SWAY_MS) * SWAY);
        let centre = (
            area.top_left.x as f32 + CUBE_X * k,
            area.top_left.y as f32 + CUBE_Y * k,
        );
        let turn = cube::then(self.turn, sway);
        self.cube.draw(d, centre, CUBE_SIZE * k, turn, ms)
    }

    /// The choices, bottom right on `screen`, the cursor bobbing at the
    /// chosen one.
    pub fn draw_menu<D: DrawTarget<Color = Rgb565>>(&self, screen: &mut D) -> Result<(), D::Error> {
        let size = screen.bounding_box().size;
        let choices = self.choices();
        let x = size.width as i32 - MARGIN - LONGEST * ui::CHAR.width as i32;
        let top = size.height as i32 - MARGIN - choices.len() as i32 * ROW;
        for (i, choice) in choices.iter().enumerate() {
            let at = Point::new(x, top + i as i32 * ROW);
            ui::text(screen, choice.name(), at, ui::WHITE)?;
            if i == self.cursor {
                ui::cursor(screen, at + Point::new(-3, 4), false)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(f: impl FnOnce(&mut Buttons)) -> Buttons {
        let mut b = Buttons::default();
        f(&mut b);
        b
    }

    #[test]
    fn continue_is_there_with_a_save_and_first_under_the_cursor() {
        assert_eq!(Title::new(true).choice(), Choice::Continue);
        let title = Title::new(false);
        assert_eq!(title.choice(), Choice::NewGame);
        assert!(!title.choices().contains(&Choice::Continue));
    }

    #[test]
    fn the_choices_go_round() {
        let mut title = Title::new(false);
        title.update(press(|b| b.up = true));
        assert_eq!(title.choice(), Choice::Credits, "up from the first");
        title.update(press(|b| b.down = true));
        assert_eq!(title.choice(), Choice::NewGame, "down from the last");
        title.update(press(|b| b.down = true));
        assert_eq!(
            title.update(press(|b| b.a = true)),
            TitleAction::Pick(Choice::Load)
        );
    }

    #[test]
    fn the_cube_turns_slowly_to_the_choice() {
        let mut title = Title::new(false);
        let target = title.target();
        let far = cube::angle_between(title.turn, target);
        title.turn_on();
        let step = far - cube::angle_between(title.turn, target);
        assert!(
            step > 0.0 && step <= MAX_TURN + 1e-4,
            "a little at a time: {step}"
        );
        for _ in 0..60 * 30 {
            title.turn_on();
        }
        assert!(
            cube::angle_between(title.turn, target) < 0.01,
            "there in the end"
        );
    }
}
