//! Watching the scripts of the game as it runs, from the terminal
//! (`follow.rs`) or an editor (`debug.rs`).

use embedded_graphics_simulator::sdl2::Keycode;
use game::Game;

/// Who watches; by default no one does.
pub trait Watch {
    /// Does what's asked for since the last time.
    fn listen(&mut self, _game: &mut Game) {}

    /// A key pressed in the game's window.
    fn key(&mut self, _game: &mut Game, _key: Keycode) {}

    /// Whether the game's not to go on now.
    fn holds(&self, _game: &Game) -> bool {
        false
    }

    /// Shows what the game did in a tick: the lines run, where it stopped.
    fn show(&mut self, _game: &mut Game) {}

    /// Shows what went wrong, or was noted.
    fn tell(&mut self, text: &str) {
        eprintln!("{text}");
    }
}

/// No one.
pub struct Unwatched;

impl Watch for Unwatched {}
