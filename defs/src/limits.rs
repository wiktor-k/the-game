//! What the script compiler checks fits, and the game makes room for.

/// Most NPCs on a map.
pub const MAX_NPCS: usize = 80;

/// Most choices a question has, and the letters of one that fit in its box,
/// on a 120-pixel screen.
pub const MAX_CHOICES: usize = 4;
pub const CHOICE_COLUMNS: usize = 16;

/// The lines a text box shows; a question's, its choices among them; and
/// the most `(page …)` shows in the big window; and the longest line in any,
/// on a 120-pixel screen.
pub const BOX_LINES: usize = 3;
pub const ASK_LINES: usize = 4;
pub const PAGE_LINES: usize = 9;
pub const PAGE_COLUMNS: usize = 18;

/// The most buttons a code has, `(code …)`.
pub const MAX_CODE: usize = 8;

/// The most notes of a song.
pub const MAX_NOTES: usize = 13;

/// The most letters of what a button does, in the corner.
pub const HINT: usize = 5;

/// The most letters of a short message: after using an item, a monster's
/// words in battle.
pub const MESSAGE: usize = 40;

/// The longest title of an entry in the journal, and the lines of its text.
pub const ERRAND_TITLE: usize = 14;
pub const ERRAND_LINES: usize = 2;

/// The most things someone has that can be stolen, and how often that can be
/// tried if their script doesn't say.
pub const MAX_LOOT: usize = 16;
pub const TRIES: u8 = 3;

/// Most a shop sells, and most it has some of, another day others.
pub const MAX_WARES: usize = 16;
pub const MAX_SOME: usize = 32;

/// Most points a monster brings into battle: with it, as many as there's
/// room for.
pub const MAX_POINTS: usize = 3;

/// Most flags of their own monsters have, all their names together.
pub const MAX_SELF_FLAGS: usize = 16;

/// The rank of a skill, how long the next turn waits, unless it says
/// otherwise, and an attack's, as in Final Fantasy X.
pub const NORMAL_RANK: u8 = 3;

/// The colour of pictures' transparent pixels.
pub const TRANSPARENT: u16 = 0xF81F;
