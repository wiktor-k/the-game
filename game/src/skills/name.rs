//! What a skill's called.

use core::{fmt, ops::Deref};

/// How many letters one made up has at most.
const MOST: usize = 12;

/// A skill's name: as `skills.lisp` has it, or made up, for what nonsense runes
/// come to.
#[derive(Clone, Copy)]
pub enum Name {
    Given(&'static str),
    Made { letters: [u8; MOST], len: u8 },
}

impl Name {
    /// Made up of these `parts`, one after another, as far as there's room, and
    /// with a capital.
    pub fn made<'a>(parts: impl Iterator<Item = &'a str>) -> Self {
        let (mut letters, mut len) = ([0; MOST], 0);
        for (letter, from) in letters.iter_mut().zip(parts.flat_map(str::bytes)) {
            *letter = if len == 0 {
                from.to_ascii_uppercase()
            } else {
                from
            };
            len += 1;
        }
        Self::Made { letters, len }
    }
}

impl Deref for Name {
    type Target = str;

    fn deref(&self) -> &str {
        match self {
            Self::Given(name) => name,
            Self::Made { letters, len } => {
                core::str::from_utf8(&letters[..usize::from(*len)]).unwrap_or_default()
            }
        }
    }
}

impl Default for Name {
    fn default() -> Self {
        Self::Given("")
    }
}

impl fmt::Display for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(self)
    }
}

impl fmt::Debug for Name {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        fmt::Debug::fmt(&**self, f)
    }
}

impl PartialEq for Name {
    fn eq(&self, other: &Self) -> bool {
        **self == **other
    }
}
