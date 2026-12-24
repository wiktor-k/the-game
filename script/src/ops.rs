//! What a script compiles to: its commands, [`Op`], and what they're made
//! of.

use defs::Op;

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
    /// …)`, and when each element's spell does, `(on cast fire …)`, by
    /// [`Spell`]: instead of `(on attacked …)`.
    pub hit: Option<usize>,
    pub casts: [Option<usize>; 4],
    /// A monster's: what it does at once whenever a blow hurts it, any
    /// blow, `(on hurt …)`; no actions, those are its answers' sections'.
    pub hurt: Option<usize>,
    /// A monster's: deciding its turn, what it does when attacked, and as
    /// it falls.
    pub turn: Option<usize>,
    pub attacked: Option<usize>,
    pub dead: Option<usize>,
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

/// The longest title of an entry in the journal.
pub const ERRAND_TITLE: usize = 14;

/// Flag names, numbered in order of first use.
#[derive(Debug, Default)]
pub struct Flags {
    names: Vec<String>,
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
}

/// What `(tomorrow flag)` sets instead, `flag` with this before it; a
/// night's sleep sets `flag` then.
pub const TOMORROW: &str = "tomorrow:";

/// A flag starting with this is cleared when a map is entered: it lasts
/// only while the player stays on the map, like ice that thaws.
pub const HERE: &str = "here:";

/// Most choices a question has, as many as the game's text box shows.
pub const MAX_CHOICES: usize = 4;

/// The most lines `(page …)` shows: what fits in the game's big window
/// (`PAGE_LINES` in its `dialogue.rs`).
pub const PAGE_LINES: usize = 9;

/// The longest of them, on its 120-pixel screen.
pub const PAGE_COLUMNS: usize = 18;
