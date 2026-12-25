//! Following the scripts as they run, a line at a time, and stopping before
//! one: for the simulator, `just play`. Only in dev builds: a release build
//! has neither this nor which line an op comes from.

use defs::MAX_NPCS;

use crate::Game;

/// A command in a script.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    /// The file it's in, from `game/`; a map's, with whose script it is, if
    /// it's written there.
    pub file: &'static str,
    pub line: u16,
    /// As written: the command, or as much as is on its first line.
    pub text: &'static str,
}

/// A line one of the NPCs runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ran {
    /// Their name in Tiled.
    pub who: &'static str,
    pub line: &'static Line,
}

/// Which lines run, and where to stop.
pub struct Trace {
    /// Off, nothing's kept and nothing stops.
    on: bool,
    /// The file whose NPCs' routines, `(on start …)`, are followed too, and
    /// their lines so far: only once each, routines never end.
    routines: &'static str,
    routine: heapless::Vec<&'static Line, 128>,
    /// Stop before the next line that begins.
    step: bool,
    /// The line it's stopped before; nothing begins till it goes on.
    stopped: Option<Ran>,
    /// Who was stopped, and at which op: goes on from there.
    at: Option<(usize, u16)>,
    /// Counts updates.
    tick: u32,
    /// The op each NPC was last at with a line of its own, and when: one
    /// that can't run yet is tried again every tick, no new line.
    last: [(u16, u32); MAX_NPCS],
    ran: heapless::Vec<Ran, 32>,
}

impl Trace {
    pub(crate) const OFF: Self = Self {
        on: false,
        routines: "",
        routine: heapless::Vec::new(),
        step: false,
        stopped: None,
        at: None,
        tick: 0,
        last: [(u16::MAX, 0); MAX_NPCS],
        ran: heapless::Vec::new(),
    };

    /// Another update begins.
    pub(crate) fn update(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }

    /// NPC `me`, `who`, gets to op `pc`, in a `routine` of theirs or not,
    /// `lines` those of their script. Whether to stop there.
    pub(crate) fn stops(
        &mut self,
        (me, who): (usize, &'static str),
        pc: u16,
        routine: bool,
        lines: &'static [(u16, Line)],
    ) -> bool {
        if !self.on {
            return false;
        }
        let Ok(i) = lines.binary_search_by_key(&pc, |&(op, _)| op) else {
            return false;
        };
        let line = &lines[i].1;
        let again = self.last[me] == (pc, self.tick.wrapping_sub(1));
        // It was stopped here, and goes on.
        if self.at == Some((me, pc)) && self.stopped.is_none() {
            (self.at, self.last[me]) = (None, (pc, self.tick));
            return false;
        }
        if routine {
            let seen = self.routine.iter().any(|&had| core::ptr::eq(had, line));
            if seen || !self.routines.ends_with(line.file) {
                return false;
            }
        }
        if self.stopped.is_some() {
            return true;
        }
        self.last[me] = (pc, self.tick);
        if again || routine && self.routine.push(line).is_err() {
            return false;
        }
        let ran = Ran { who, line };
        if self.step {
            (self.stopped, self.at) = (Some(ran), Some((me, pc)));
        } else {
            let _ = self.ran.push(ran);
        }
        self.step
    }
}

impl Game {
    /// Follows the scripts from now on; routines, `(on start …)`, only of
    /// those with their script in the file `routines`.
    pub fn trace(&mut self, routines: &'static str) {
        (self.trace.on, self.trace.routines) = (true, routines);
    }

    /// The lines that began since the last call.
    pub fn take_ran(&mut self) -> heapless::Vec<Ran, 32> {
        core::mem::take(&mut self.trace.ran)
    }

    /// Goes on from where it's stopped, if it is: to the next line, or till
    /// told to stop.
    pub fn go_on(&mut self, step: bool) {
        (self.trace.step, self.trace.stopped) = (step, None);
    }

    /// The line it's stopped before, if it is: no more updates then, till
    /// [`Game::go_on`].
    pub fn stopped(&self) -> Option<Ran> {
        self.trace.stopped
    }
}

#[cfg(test)]
mod tests {
    use std::vec::Vec;

    use embedded_graphics::prelude::Point;

    use super::*;
    use crate::{
        Buttons,
        actor::{Dir, Sprite},
        assets::MapData,
        fixtures,
        map::Map,
        npc::{NpcDef, Op},
    };

    /// Lines 1, 2 and so on, a line an op.
    fn lines(count: u16) -> &'static [(u16, Line)] {
        let line = |n| Line {
            file: "maps/here.lisp",
            line: n + 1,
            text: "",
        };
        fixtures::leak((0..count).map(|n| (n, line(n))).collect::<Vec<_>>())
    }

    /// Someone who does `ops` when talked to or, a `routine`, by themselves,
    /// followed; the leader before them.
    fn game(ops: &'static [Op], routine: bool) -> Game {
        let npcs = fixtures::leak([NpcDef {
            name: "someone",
            sprite: Sprite::Chest { open: false },
            feet: fixtures::on(2, 1),
            ops,
            lines: lines(ops.len() as u16),
            start: routine.then_some(0),
            talk: (!routine).then_some(0),
            ..NpcDef::PROBE
        }]);
        let map = MapData {
            npcs,
            ..fixtures::drawn(&[&["=====", "=====", "=====", "====="]])
        };
        let before = fixtures::on(2, 1) + Point::new(0, 8);
        let mut game = Game::with_map(Map::new(fixtures::leak(map)), before);
        game.player.dir = Dir::Up;
        game.trace("game/maps/here.lisp");
        game
    }

    fn ran(game: &mut Game) -> Vec<u16> {
        game.take_ran().iter().map(|ran| ran.line.line).collect()
    }

    fn update(game: &mut Game, ticks: usize) {
        for _ in 0..ticks {
            game.update(Buttons::default());
        }
    }

    fn talk(game: &mut Game) {
        game.update(Buttons {
            a: true,
            ..Buttons::default()
        });
    }

    #[test]
    fn follows_each_line_once_as_it_begins() {
        let mut game = game(&[Op::Wait(5), Op::Set(0), Op::Wait(5), Op::End], false);
        talk(&mut game);
        update(&mut game, 2);
        assert_eq!(ran(&mut game), [1]);
        update(&mut game, 20);
        assert_eq!(ran(&mut game), [2, 3, 4]);
    }

    /// Stepping stops before each line, nothing of it done yet.
    #[test]
    fn stops_before_a_line() {
        let mut game = game(&[Op::Wait(5), Op::Set(0), Op::Set(1), Op::End], false);
        let at = |game: &Game| game.stopped().map(|ran| ran.line.line);
        game.go_on(true);
        talk(&mut game);
        update(&mut game, 1);
        assert_eq!(at(&game), Some(1));
        game.go_on(true);
        update(&mut game, 20);
        assert_eq!((at(&game), game.flags[0]), (Some(2), false));
        game.go_on(true);
        update(&mut game, 20);
        assert_eq!(
            (at(&game), game.flags[0], game.flags[1]),
            (Some(3), true, false)
        );
        game.go_on(false);
        update(&mut game, 20);
        assert_eq!((at(&game), game.flags[1]), (None, true));
        assert_eq!(ran(&mut game), [4]);
    }

    /// What goes round and round is followed once, and only in the file
    /// asked for.
    #[test]
    fn routines_once() {
        let ops = &[Op::Wait(2), Op::Wait(3), Op::Jump(0)];
        let mut ours = game(ops, true);
        update(&mut ours, 60);
        let mut once = ran(&mut ours);
        once.sort_unstable();
        assert_eq!(once, [1, 2, 3]);
        let mut others = game(ops, true);
        others.trace("game/maps/elsewhere.lisp");
        update(&mut others, 60);
        assert_eq!(ran(&mut others), []);
    }
}
