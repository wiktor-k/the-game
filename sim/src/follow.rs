//! `--trace`: prints each line of the scripts as it runs, and stops before
//! one. Only in dev builds.

use embedded_graphics_simulator::sdl2::Keycode;
use game::{Game, trace::Ran};

use crate::watch::Watch;

#[derive(Default)]
pub struct Follow {
    paused: bool,
}

impl Watch for Follow {
    fn key(&mut self, game: &mut Game, key: Keycode) {
        match key {
            Keycode::P if !self.holds(game) => {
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

    fn holds(&self, game: &Game) -> bool {
        self.paused || game.stopped().is_some()
    }

    fn show(&mut self, game: &mut Game) {
        for ran in game.take_ran() {
            println!("  {}", said(&ran));
        }
        if let Some(next) = game.stopped() {
            println!("> {}", said(&next));
        }
    }
}

/// A line for the terminal: where it is first, for an editor to open it.
fn said(Ran { who, line }: &Ran) -> String {
    format!("game/{}:{}  {who}: {}", line.file, line.line, line.text)
}
