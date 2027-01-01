//! What a script compiles to: its commands, [`Op`], and what they're made
//! of.

use std::path::Path;

use defs::Op;

use crate::{read::Pos, uses::Use};

/// The event an `(on cast …)` section is: what spells cast from the field
/// do to the NPC.
pub const CAST_EVENT: &str = ":cast";

/// A compiled script: ops and where its sections start.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Script {
    pub ops: Vec<Op>,
    /// What some ops name that takes more than the script to number: they
    /// have its place in here until `build.rs` knows better.
    pub names: Vec<Name>,
    /// What's likely a slip, but compiles.
    pub warnings: Vec<Warning>,
    /// The flags, and names holding something, it sets and asks about.
    pub uses: Vec<Use>,
    /// Which command begins at which op, for tracing it as it runs; in
    /// order.
    pub lines: Vec<Line>,
    /// The object's properties it reads, `prop:name`.
    pub props: Vec<String>,
    pub start: Option<usize>,
    pub talk: Option<usize>,
    /// Runs when the player walks into it.
    pub touch: Option<usize>,
    /// An NPC's: what it does on an event a monster's script triggers,
    /// `(on event name …)`.
    pub events: Vec<(String, usize)>,
    /// A monster's: what it does with an item the party gives it in
    /// battle, `(on item id …)`.
    pub items: Vec<(String, usize)>,
    /// A monster's: what it does when a plain strike lands on it, `(on hit
    /// …)`, and when anything of an element does, `(on element fire …)`, by
    /// [`Spell`]: instead of `(on attacked …)`.
    pub hit: Option<usize>,
    pub elements: [Option<usize>; 4],
    /// A monster's: what it does at once whenever a blow hurts it, any
    /// blow, `(on hurt …)`; no actions, those are its answers' sections'.
    pub hurt: Option<usize>,
    /// A monster's: deciding its turn, what it does when attacked, and as
    /// it falls.
    pub turn: Option<usize>,
    pub attacked: Option<usize>,
    pub dead: Option<usize>,
    /// What A does at it, by the buttons in the corner, if it says,
    /// `(on interact "rest" …)`; empty for `(on interact hidden …)`, where
    /// nothing tells there's something.
    pub hint: Option<String>,
    /// Codes told, `(hint code up down a)`: the last op of what tells one,
    /// and its buttons, as [`Op::Key`]'s. Nothing in the game: for the
    /// world check.
    pub codes: Vec<(usize, &'static [u8])>,
}

impl Script {
    /// Names the files its lines are in in full: its own is `file`, those it
    /// includes are in `dir`.
    pub fn set_files(&mut self, file: &str, dir: &Path) {
        for line in &mut self.lines {
            line.file = match line.file.as_str() {
                "" => file.to_owned(),
                included => dir.join(included).display().to_string(),
            };
        }
    }
}

/// Where a command is in the scripts, and its first op.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub op: usize,
    /// The included file it's in; empty for the script's own.
    pub file: String,
    pub at: Pos,
    /// As written: the command, or as much as is on its first line.
    pub text: String,
}

/// What an op names, see [`Script::names`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Name {
    /// A point on a map (its file name without `.tmx`), a warp's or where
    /// the leader wakes.
    Place { map: String, point: String },
    /// A point on the script's own map, to be led to.
    Point(String),
    /// A line, a polyline, on the script's own map.
    Line(String),
    /// A music track.
    Track(String),
    /// A favour, or the main goal, for the journal.
    Errand(Errand),
    /// A favour done, by id.
    Done(String),
}

/// An entry for the journal, `(errand id "Title" item "Text.")`, or the
/// main goal, `(goal "Title" "Text.")`: its id its title, no item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Errand {
    pub id: String,
    pub title: String,
    /// The item it's about, its icon in the journal.
    pub item: Option<String>,
    pub text: String,
}

/// What the compiler warns of, see `compile/habits.rs`; shown as errors are
/// worded, "line 3:5: …", the file first if it's an included one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    /// The included file it's in; empty for the script's own.
    pub file: String,
    pub at: Pos,
    /// Which habit it is, for the language server's quick fixes.
    pub code: &'static str,
    pub what: String,
}

impl std::fmt::Display for Warning {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if !self.file.is_empty() {
            write!(f, "{}: ", self.file)?;
        }
        write!(f, "line {}: {}", self.at, self.what)
    }
}

/// What a name holds, one that's more than set or not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Number,
    Item,
}

impl std::fmt::Display for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(match self {
            Held::Number => "a number",
            Held::Item => "an item",
        })
    }
}

/// Flag names, numbered in order of first use; and those that hold
/// something, numbered on their own.
#[derive(Debug, Default)]
pub struct Flags {
    names: Vec<String>,
    held: Vec<(String, Held)>,
    /// The `spot:` names.
    spots: Vec<String>,
    /// Monsters' own, `self:name`: numbered for all of them, as one turned
    /// into another keeps them.
    pub own: Vec<String>,
}

impl Flags {
    pub fn id(&mut self, name: &str) -> u16 {
        let id = match self.names.iter().position(|n| n == name) {
            Some(id) => id,
            None => {
                self.names.push(name.to_owned());
                self.names.len() - 1
            }
        };
        u16::try_from(id).expect("too many flags")
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// The number of `name`, which holds `what`: one kind of thing all over,
    /// and it isn't a flag.
    pub fn held(&mut self, name: &str, what: Held) -> Result<u16, String> {
        if self.names.iter().any(|n| n == name) {
            return Err(format!(
                "{name} is set or not elsewhere, it doesn't hold {what}"
            ));
        }
        let at = match self.held.iter().position(|(n, _)| n == name) {
            Some(at) if self.held[at].1 != what => {
                return Err(format!("{name} holds {}, not {what}", self.held[at].1));
            }
            Some(at) => at,
            None => {
                self.held.push((name.to_owned(), what));
                self.held.len() - 1
            }
        };
        Ok(u16::try_from(at).expect("too many names"))
    }

    /// What `name` holds, if it's one that does.
    pub fn holds(&self, name: &str) -> Option<Held> {
        let held = self.held.iter().find(|(n, _)| n == name)?;
        Some(held.1)
    }

    /// The number of `name`, one that holds a place.
    pub fn spot(&mut self, name: &str) -> u16 {
        let found = self.spots.iter().position(|n| n == name);
        let at = found.unwrap_or_else(|| {
            self.spots.push(name.to_owned());
            self.spots.len() - 1
        });
        u16::try_from(at).expect("too many names")
    }

    /// The names that hold a place, in the order of their numbers.
    pub fn spots(&self) -> &[String] {
        &self.spots
    }

    /// The names that hold something, in the order of their numbers.
    pub fn all_held(&self) -> impl ExactSizeIterator<Item = &str> {
        self.held.iter().map(|(name, _)| name.as_str())
    }
}

/// What `(tomorrow flag)` sets instead, `flag` with this before it; a
/// night's sleep sets `flag` then.
pub const TOMORROW: &str = "tomorrow:";

/// A flag starting with this is cleared when a map is entered: it lasts
/// only while the player stays on the map, like ice that thaws.
pub const HERE: &str = "here:";

/// A name starting with this is an object's own, saved: a number, an item,
/// or 1 for set; each object using the same script has one of its own. Among
/// the game's they have the object in them, `self:village:45:crop`. In a
/// monster's script it's a flag of the monster's, for a fight.
pub const SELF: &str = "self:";

/// A name starting with this holds a place, wherever the party is, and it's
/// saved: `(set spot:pier kurogane pier)`.
pub const SPOT: &str = "spot:";
