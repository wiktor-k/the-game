//! `saved.lisp`: the number each flag, item and name of an object's own has
//! in saves, for good. A save has a bit for each flag and a byte for each
//! item, by number, so a number is never another's, not even once what had it
//! is gone.

use std::fmt;

use crate::read::{Expr, ascii, form, int, read, string, symbol};

/// What has numbers in saves, each kind its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Flag,
    Item,
    /// What an object keeps, `self:crop`, by its map and number:
    /// `village:45:crop`.
    Own,
}

impl Kind {
    fn named(name: &str) -> Option<Self> {
        match name {
            "flag" => Some(Kind::Flag),
            "item" => Some(Kind::Item),
            "self" => Some(Kind::Own),
            _ => None,
        }
    }
}

/// As the file has it.
impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Kind::Flag => "flag",
            Kind::Item => "item",
            Kind::Own => "self",
        })
    }
}

/// A line of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub number: u16,
    pub name: String,
    /// What a flag's about, for whoever writes scripts.
    pub about: Option<String>,
    /// It's gone from the game: no one's to use the name, or the number.
    pub removed: bool,
    /// Where it is, from 1.
    pub line: usize,
}

/// What there may be of a kind at most: as many as a save has room for,
/// thrice over.
const MOST: i64 = 9999;

/// Reads the list.
///
/// ```text
/// (flag 17 bear-beaten "Won against the Bear.")
/// (item 96 katana)
/// (self 0 village:45:crop)
/// (removed flag 12 bear-met)
/// ```
pub fn saved(src: &str) -> Result<Vec<Entry>, String> {
    let mut entries: Vec<Entry> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let usage = || {
            format!(
                "line {line}: expected (flag number name \"About it.\"), (item number name), \
                 (self number map:object:name), or any after removed, as in (removed flag number name)"
            )
        };
        let (removed, kind, args) = match (head, args) {
            ("removed", [Expr::Symbol(kind, _), args @ ..]) => (true, kind.as_str(), args),
            (kind, args) => (false, kind, args),
        };
        let kind = Kind::named(kind).ok_or_else(usage)?;
        let (number, name, about) = match args {
            [number, name] => (number, name, None),
            [number, name, about] if kind == Kind::Flag => (number, name, Some(about)),
            _ => return Err(usage()),
        };
        let entry = Entry {
            kind,
            number: int(number, 0..=MOST)? as u16,
            name: symbol(name)?.to_owned(),
            about: about
                .map(|about| ascii(string(about)?, about.pos()).map(str::to_owned))
                .transpose()?,
            removed,
            line: line.line,
        };
        for other in entries.iter().filter(|other| other.kind == kind) {
            if other.number == entry.number {
                return Err(format!(
                    "line {line}: {kind} {} is {}'s already",
                    entry.number, other.name
                ));
            }
            if other.name == entry.name {
                return Err(format!("line {line}: {kind} {} is there twice", entry.name));
            }
        }
        entries.push(entry);
    }
    Ok(entries)
}

/// The number of `name`, a `kind`, if it's there and not removed.
pub fn number(entries: &[Entry], kind: Kind, name: &str) -> Option<u16> {
    (entries.iter())
        .find(|e| e.kind == kind && e.name == name && !e.removed)
        .map(|e| e.number)
}

/// The first number of `kind` past all there are, those removed too: what
/// the next one gets.
pub fn next(entries: &[Entry], kind: Kind) -> u16 {
    let numbers = entries.iter().filter(|e| e.kind == kind);
    numbers.map(|e| e.number + 1).max().unwrap_or(0)
}

/// What to add to a list for `names`, of `kind`: after which line, 0 for
/// before them all, and the lines themselves.
pub fn addition<'a>(
    entries: &[Entry],
    kind: Kind,
    names: impl IntoIterator<Item = &'a str>,
) -> (usize, String) {
    let own = entries.iter().filter(|e| e.kind == kind);
    let last = own.max_by_key(|e| e.line).or(entries.last());
    let lines = (names.into_iter())
        .zip(next(entries, kind)..)
        .map(|(name, number)| format!("({kind} {number} {name})\n"));
    (last.map_or(0, |e| e.line), lines.collect())
}

/// `src` with `names` of `kind` added, each with a number of its own.
pub fn add<'a>(
    src: &str,
    kind: Kind,
    names: impl IntoIterator<Item = &'a str>,
) -> Result<String, String> {
    let (after, lines) = addition(&saved(src)?, kind, names);
    let mut out = String::new();
    for line in src.lines().take(after) {
        out += line;
        out += "\n";
    }
    out += &lines;
    for line in src.lines().skip(after) {
        out += line;
        out += "\n";
    }
    Ok(out)
}

/// Whether what `entries` say now is still so for saves from when they were
/// `before`: every number there was is there, and what's gone from the game
/// stays so. A new name is fine, that's a rename.
pub fn keeps(before: &[Entry], now: &[Entry]) -> Result<(), String> {
    for was in before {
        let Entry {
            kind, number, name, ..
        } = was;
        let same = |e: &&Entry| e.kind == *kind && e.number == *number;
        let Some(is) = now.iter().find(same) else {
            return Err(format!(
                "{kind} {number}, {name}, is gone: (removed {kind} {number} {name}) keeps its \
                 number from being another's"
            ));
        };
        // Its own name on another number: the two were swapped, or it was
        // given a new one.
        let moved = (now.iter()).find(|e| e.kind == *kind && e.name == *name);
        if let Some(moved) = moved.filter(|e| e.number != *number) {
            return Err(format!(
                "{kind} {name} was {number} and is {} now: saves have it as {number}",
                moved.number
            ));
        }
        if was.removed && !is.removed && is.name != *name {
            return Err(format!(
                "{kind} {number} was {name}'s, removed: {} needs one of its own",
                is.name
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"; Numbers.
(flag 0 met-snake "Met the snake.")
(flag 2 chest:shop:5)
(removed flag 1 met-frog "Met the frog.")
(item 0 apple)
"#;

    #[test]
    fn reading_the_list() {
        let list = saved(LIST).unwrap();
        assert_eq!(list.len(), 4);
        assert_eq!(list[0].about.as_deref(), Some("Met the snake."));
        assert_eq!((list[1].line, list[1].about.as_ref()), (3, None));
        assert!(list[2].removed && !list[0].removed);
        assert_eq!(number(&list, Kind::Flag, "chest:shop:5"), Some(2));
        assert_eq!(number(&list, Kind::Flag, "met-frog"), None, "removed");
        assert_eq!(number(&list, Kind::Item, "met-snake"), None);
        let err = |more: &str| saved(&format!("{LIST}{more}")).unwrap_err();
        assert!(err("(flag 1 met-cat)").contains("flag 1 is met-frog's already"));
        assert!(err("(flag 9 met-frog)").contains("there twice"));
        assert!(err("(item 1 egg \"Laid.\")").contains("expected"));
        assert!(err("(monster 1 snake)").contains("expected"));
        assert!(saved("(flag 0 apple) (item 0 apple) (self 0 apple)").is_ok());
    }

    /// New ones go after the last of their kind, numbered on past those
    /// removed.
    #[test]
    fn adding_to_the_list() {
        let more = add(LIST, Kind::Flag, ["met-cat", "met-dog"]).unwrap();
        assert!(more.contains("frog.\")\n(flag 3 met-cat)\n(flag 4 met-dog)\n(item 0"));
        let more = add(&more, Kind::Item, ["egg"]).unwrap();
        assert!(more.ends_with("(item 0 apple)\n(item 1 egg)\n"));
        assert!(more.starts_with("; Numbers.\n"));
        assert_eq!(add("", Kind::Item, ["egg"]).unwrap(), "(item 0 egg)\n");
        assert_eq!(add(LIST, Kind::Item, []).unwrap(), LIST);
    }

    /// Numbers stay whose they were.
    #[test]
    fn numbers_are_for_good() {
        let list = saved(LIST).unwrap();
        let after = |from: &str, to: &str| {
            assert!(LIST.contains(from));
            keeps(&list, &saved(&LIST.replace(from, to)).unwrap())
        };
        assert_eq!(after("met-snake", "met-orochi"), Ok(()), "a new name");
        assert_eq!(after("(item 0", "(removed item 0"), Ok(()));
        assert_eq!(after("(removed flag", "(flag"), Ok(()), "back again");
        assert!(after("(item 0 apple)", "").unwrap_err().contains("is gone"));
        let moved = after("(flag 0", "(flag 7").unwrap_err();
        assert!(moved.contains("is gone"), "{moved}");
        let moved = after("(flag 2 chest:shop:5)", "(flag 2 x) (flag 3 chest:shop:5)");
        assert!(moved.unwrap_err().contains("was 2 and is 3 now"));
        let other = after("(removed flag 1 met-frog", "(flag 1 met-cat");
        assert!(other.unwrap_err().contains("needs one of its own"));
    }
}
