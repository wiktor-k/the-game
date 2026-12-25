//! `--trace`: prints each line of the scripts as it runs, and stops before
//! one. Only in dev builds.

use embedded_graphics_simulator::sdl2::Keycode;
use game::{Game, trace::Ran};

pub struct Follow {
    paused: bool,
}

impl Follow {
    /// Follows the scripts of `game`; routines, `(on start …)`, only in
    /// `file`.
    pub fn new(game: &mut Game, file: String) -> Self {
        game.trace(file.leak());
        println!("P pauses and goes on, N goes on to the next line");
        Self { paused: false }
    }

    pub fn key(&mut self, game: &mut Game, key: Keycode) {
        let stopped = self.paused || game.stopped().is_some();
        match key {
            Keycode::P if !stopped => {
                self.paused = true;
                println!("paused");
            }
            Keycode::P | Keycode::N => {
                self.paused = false;
                game.go_on(key == Keycode::N);
            }
            _ => {}
        }
    }

    /// Prints what `game` ran, and where it's stopped if it just did.
    pub fn show(&self, game: &mut Game) {
        for ran in game.take_ran() {
            println!("  {}", said(&ran));
        }
        if let Some(next) = game.stopped() {
            println!("> {}", said(&next));
        }
    }

    /// Whether the game's not to go on now.
    pub fn holds(&self, game: &Game) -> bool {
        self.paused || game.stopped().is_some()
    }
}

/// A line for the terminal: where it is first, for an editor to open it.
fn said(Ran { who, line }: &Ran) -> String {
    format!("game/{}:{}  {who}: {}", line.file, line.line, line.text)
}
