//! `saved.lisp` and the names it gives numbers: flags and items it doesn't
//! have yet, or has as removed; those it has that nothing uses any more;
//! and a new name for a flag, wherever it's named.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use lsp_types::{
    Diagnostic, DiagnosticSeverity, DiagnosticTag, Position, Range, TextEdit, Url, WorkspaceEdit,
};
use script::saved::{Entry, Kind, addition};

use crate::complete::{Named, attribute, engine_flag, id_char, named_flags, nearest};
use crate::{disk, line_column, offset, position, symbol, text_of};

/// The list's file.
pub const FILE: &str = "saved.lisp";

/// What the names of flags set tomorrow start with till then.
const TOMORROW: &str = "tomorrow:";

/// The entries of the list under `root`, as it's open if it is: none
/// without one, or while it doesn't read.
pub fn entries(root: &Path, open: &HashMap<PathBuf, String>) -> Vec<Entry> {
    let src = text_of(&root.join(FILE), open).unwrap_or_default();
    script::saved::saved(&src).unwrap_or_default()
}

/// Something about a name and its number.
pub struct Finding {
    /// Where the name is, in bytes, as it's written there.
    pub at: usize,
    pub name: String,
    pub kind: Kind,
    pub problem: Problem,
}

pub enum Problem {
    /// The list doesn't have these: what's written, and `tomorrow:` before
    /// it for what's set tomorrow.
    Unlisted(Vec<String>),
    /// It was removed.
    Removed,
    /// In the list itself: nothing in the game has that name.
    Unused,
    /// In the list itself, marked as removed: crossed out.
    Gone,
}

impl Finding {
    /// Said to whoever's writing `src`. The game doesn't build with a name
    /// that was removed.
    pub fn diagnostic(&self, src: &str) -> Diagnostic {
        let Finding { name, kind, .. } = self;
        let message = match self.problem {
            Problem::Unlisted(_) => format!("no {kind} {name} in {FILE}: it won't be saved"),
            Problem::Removed => {
                format!("{kind} {name} was removed, see {FILE}: this needs another name")
            }
            Problem::Unused => {
                format!("nothing uses {name} any more: is it removed, or has it a new name?")
            }
            Problem::Gone => format!("{kind} {name} was removed; its number stays taken"),
        };
        let (severity, struck) = match self.problem {
            Problem::Removed => (DiagnosticSeverity::ERROR, true),
            Problem::Gone => (DiagnosticSeverity::HINT, true),
            _ => (DiagnosticSeverity::WARNING, false),
        };
        Diagnostic {
            range: range(src, self.at, name.len()),
            severity: Some(severity),
            source: Some("script".into()),
            message,
            tags: struck.then(|| vec![DiagnosticTag::DEPRECATED]),
            ..Diagnostic::default()
        }
    }

    /// Whether `diagnostic` is what it says about `src`.
    pub fn is(&self, diagnostic: &Diagnostic, src: &str) -> bool {
        let own = self.diagnostic(src);
        (own.range, &own.message) == (diagnostic.range, &diagnostic.message)
    }

    /// What puts it right: each fix's title, the file it changes and how.
    /// `src` is the file at `path` it's in.
    pub fn fixes(
        &self,
        root: &Path,
        path: &Path,
        src: &str,
        open: &HashMap<PathBuf, String>,
    ) -> Vec<(String, PathBuf, TextEdit)> {
        let list = entries(root, open);
        let mut fixes = Vec::new();
        match &self.problem {
            Problem::Unlisted(names) => {
                let known = (list.iter())
                    .filter(|e| self.kind == Kind::Flag && e.kind == Kind::Flag && !e.removed);
                for meant in nearest(&self.name, known.map(|e| e.name.as_str())) {
                    fixes.push((
                        format!("Did you mean {meant}?"),
                        path.to_path_buf(),
                        TextEdit::new(range(src, self.at, self.name.len()), meant.to_owned()),
                    ));
                }
                let names = names.iter().map(String::as_str);
                let (line, lines) = addition(&list, self.kind, names);
                let at = Position::new(line as u32, 0);
                fixes.push((
                    format!("Add {} {} to {FILE}", self.kind, self.name),
                    root.join(FILE),
                    TextEdit::new(Range::new(at, at), lines),
                ));
            }
            Problem::Unused => {
                let start = src[..self.at].rfind('(').map_or(0, |i| i + 1);
                fixes.push((
                    "Mark as removed".to_owned(),
                    path.to_path_buf(),
                    TextEdit::new(range(src, start, 0), "removed ".to_owned()),
                ));
            }
            Problem::Removed | Problem::Gone => {}
        }
        fixes
    }
}

/// `len` bytes from `at` in `src`.
pub fn range(src: &str, at: usize, len: usize) -> Range {
    Range::new(position(src, at), position(src, at + len))
}

/// What there's to say about names and numbers in `src`, the file at
/// `path`.
pub fn findings(
    root: &Path,
    path: &Path,
    src: &str,
    open: &HashMap<PathBuf, String>,
) -> Vec<Finding> {
    if path == root.join(FILE) {
        return unused(root, src, open);
    }
    let list = entries(root, open);
    if list.is_empty() {
        return Vec::new();
    }
    // Where each is, what it is, and whether it's new to the game there.
    let flags = named_flags(src).into_iter().filter(|flag| {
        let made = ["here:", "self:", "prop:", script::SPOT];
        !flag.name.contains('{') && !made.iter().any(|own| flag.name.starts_with(own))
    });
    let flags = flags.map(|flag| (flag.at, Kind::Flag, in_saves(&flag), flag.sets(), flag.name));
    let items = items(src).into_iter();
    let items = items.map(|(at, name)| (at, Kind::Item, vec![name.clone()], true, name));
    (flags.chain(items))
        .filter_map(|(at, kind, names, new, name)| {
            let entry = |name: &String| list.iter().find(|e| e.kind == kind && e.name == *name);
            let problem = if names.iter().filter_map(entry).any(|e| e.removed) {
                Problem::Removed
            } else {
                let missing = names.iter().filter(|name| entry(name).is_none());
                Problem::Unlisted(missing.cloned().collect())
            };
            if matches!(&problem, Problem::Unlisted(missing) if missing.is_empty() || !new) {
                return None;
            }
            Some(Finding {
                at,
                name,
                kind,
                problem,
            })
        })
        .collect()
}

/// The names saves have for `flag`: what's set tomorrow, and that it will
/// be.
fn in_saves(flag: &Named) -> Vec<String> {
    match flag.name.strip_prefix(TOMORROW) {
        Some(name) => vec![name.to_owned(), flag.name.clone()],
        None if flag.by == "tomorrow" => {
            vec![flag.name.clone(), format!("{TOMORROW}{}", flag.name)]
        }
        None => vec![flag.name.clone()],
    }
}

/// The items `src` lists, `(item id …)`, and where their ids are.
fn items(src: &str) -> Vec<(usize, String)> {
    let lines: Vec<&str> = src.lines().collect();
    let forms = script::read(src).unwrap_or_default();
    (forms.iter())
        .filter_map(|form| match form {
            script::Expr::List(parts, _) if symbol(parts.first()) == Some("item") => {
                let id = symbol(parts.get(1))?;
                let at = offset(src, line_column(&lines, parts[1].pos()));
                Some((at, id.to_owned()))
            }
            _ => None,
        })
        .collect()
}

/// The game's scripts and maps, open ones as they're being written, but
/// the list itself.
fn files(root: &Path, open: &HashMap<PathBuf, String>) -> Vec<(PathBuf, String)> {
    let paths = disk::scripts(root)
        .into_iter()
        .filter(|p| !p.ends_with(FILE));
    paths
        .filter_map(|p| text_of(&p, open).map(|text| (p, text)))
        .collect()
}

/// The flags each of `files` names, and where.
fn flags_in(files: &[(PathBuf, String)]) -> Vec<Vec<Named>> {
    let is_map = |path: &Path| path.extension().is_some_and(|e| e == "tmx");
    let mut found: Vec<Vec<Named>> = (files.iter())
        .map(|(path, src)| match is_map(path) {
            true => Vec::new(),
            false => named_flags(src),
        })
        .collect();
    // A map's and its objects' properties that hold a flag: the game's, and those a
    // script names one by.
    let named = found.iter().flatten();
    let mut holding: BTreeSet<String> = named
        .filter_map(|flag| Some(flag.name.strip_prefix("prop:")?.to_owned()))
        .collect();
    let games = ["when", "unless", "defeated", "away", "flag", "lit"];
    holding.extend(games.map(str::to_owned));
    for ((path, src), found) in files.iter().zip(&mut found) {
        if is_map(path) {
            *found = in_map(src, &holding);
        }
    }
    found
}

/// The flags the map `src` names: in its objects' properties `holding`
/// one, and in the scripts written into it.
fn in_map(src: &str, holding: &BTreeSet<String>) -> Vec<Named> {
    let mut found = Vec::new();
    for (start, _) in src.match_indices("<property ") {
        let tag = &src[start..];
        let end = tag.find('>').map_or(tag.len(), |i| i + 1);
        // Several lines are between the tags, else it's the value.
        let (from, close) = match tag[..end].find(" value=\"") {
            Some(i) => (i + " value=\"".len(), "\""),
            None => (end, "</property>"),
        };
        let Some(len) = tag[from..].find(close) else {
            continue;
        };
        let text = &tag[from..from + len];
        let name = attribute(tag, "name").unwrap_or_default();
        if holding.contains(&name) {
            found.push(Named {
                at: start + from,
                name: text.to_owned(),
                by: name,
            });
        } else if text.trim_start().starts_with(['(', ';']) {
            found.extend(named_flags(&unescaped(text)).into_iter().map(|flag| Named {
                at: start + from + flag.at,
                ..flag
            }));
        }
    }
    found
}

/// `text` as it reads out of the map's XML, spaces after what's escaped, so
/// that everything's still where it was.
fn unescaped(text: &str) -> String {
    let escaped = [
        ("&quot;", '"'),
        ("&#10;", '\n'),
        ("&lt;", '<'),
        ("&gt;", '>'),
        ("&amp;", '&'),
    ];
    escaped.iter().fold(text.to_owned(), |text, (from, to)| {
        text.replace(from, &format!("{to:<len$}", len = from.len()))
    })
}

/// The entries of the list `src` that nothing uses any more, and those
/// marked as removed.
fn unused(root: &Path, src: &str, open: &HashMap<PathBuf, String>) -> Vec<Finding> {
    let files = files(root, open);
    let flags = flags_in(&files).into_iter().flatten();
    let flags: BTreeSet<String> = flags.flat_map(|flag| in_saves(&flag)).collect();
    let rows: Vec<&String> = flags.iter().filter(|flag| flag.contains('{')).collect();
    let lists = files.iter().map(|(_, src)| src);
    let items: BTreeSet<String> = lists.flat_map(|src| items(src)).map(|(_, id)| id).collect();
    let crate::complete::Data {
        songs, items: all, ..
    } = crate::data(root, open);
    let cooked = |id: &str| all.iter().any(|i| i.id == id && !i.cooked.is_empty());
    let used = |entry: &Entry| {
        let name = &entry.name;
        // The map and object after `chest:` and such, or an object's own.
        let mut parts = name.split(':').skip(usize::from(entry.kind == Kind::Flag));
        let object = parts.next().zip(parts.next());
        let object = object.map(|(map, id)| (format!("{map}.tmx"), format!("<object id=\"{id}\"")));
        let there = object.is_some_and(|(map, id)| {
            files
                .iter()
                .any(|(p, src)| p.ends_with(&map) && src.contains(&id))
        });
        match entry.kind {
            Kind::Own => there,
            Kind::Item => {
                name.starts_with(script::TILE)
                    || items.contains(name.strip_prefix(script::UNKNOWN).unwrap_or(name.as_str()))
            }
            Kind::Flag => {
                name == "raining"
                    || flags.contains(name)
                    || rows.iter().any(|row| in_row(row, name))
                    || (name.strip_prefix(script::SONG_FLAG))
                        .is_some_and(|song| songs.iter().any(|s| s.id == song))
                    || name.strip_prefix(script::COOKED).is_some_and(cooked)
                    || (name.strip_prefix("visited:"))
                        .map(|map| format!("{map}.tmx"))
                        .is_some_and(|map| files.iter().any(|(p, _)| p.ends_with(&map)))
                    || there
            }
        }
    };
    let lines: Vec<&str> = src.lines().collect();
    (script::saved::saved(src).unwrap_or_default().into_iter())
        .filter(|entry| entry.removed || !used(entry))
        .filter_map(|entry| {
            let line = lines.get(entry.line - 1)?;
            let start = offset(src, Position::new(entry.line as u32 - 1, 0));
            let (marked, problem) = match entry.removed {
                true => ("removed ", Problem::Gone),
                false => ("", Problem::Unused),
            };
            let head = format!("({marked}{} {} ", entry.kind, entry.number);
            Some(Finding {
                at: start + line.find(&head)? + head.len(),
                name: entry.name,
                kind: entry.kind,
                problem,
            })
        })
        .collect()
}

/// Whether `name` is one of those `row` stands for, `{row}` in it for the
/// name of a row of cards.
fn in_row(row: &str, name: &str) -> bool {
    row.split_once('{').is_some_and(|(before, rest)| {
        let after = rest.split_once('}').map_or("", |(_, after)| after);
        name.starts_with(before) && name.ends_with(after)
    })
}

/// The flag named around `at` bytes into `src` that can have a new name,
/// and where it starts, past any `tomorrow:`.
pub fn renamable(src: &str, at: usize) -> Option<(usize, String)> {
    let around = |flag: &Named| (flag.at..=flag.at + flag.name.len()).contains(&at);
    let flag = named_flags(src).into_iter().find(around)?;
    let name = flag.name.strip_prefix(TOMORROW).unwrap_or(&flag.name);
    // The game names those itself, by their map, object or song.
    let made = name.contains(':') && !name.starts_with(script::HERE);
    if made || engine_flag(name) || name.contains('{') {
        return None;
    }
    Some((flag.at + flag.name.len() - name.len(), name.to_owned()))
}

/// The flag `old` named `new` instead, in every script and map under
/// `root` and in the list, where it keeps its number.
pub fn rename(
    root: &Path,
    old: &str,
    new: &str,
    open: &HashMap<PathBuf, String>,
) -> Result<WorkspaceEdit, String> {
    let own = new.strip_prefix(script::HERE).unwrap_or(new);
    if own.is_empty() || !own.chars().all(id_char) || own.parse::<i64>().is_ok() {
        return Err(format!("{new:?} can't be a flag's name"));
    }
    if new.starts_with(script::HERE) != old.starts_with(script::HERE) {
        return Err(
            "one that lasts while on a map, here:, and one that's saved don't change \
                    into each other by name"
                .to_owned(),
        );
    }
    let mut files = files(root, open);
    let named = flags_in(&files);
    let list = entries(root, open);
    let mut taken = (named.iter().flatten().map(|flag| &flag.name)).chain(
        list.iter()
            .filter(|e| e.kind == Kind::Flag)
            .map(|e| &e.name),
    );
    if taken.any(|name| name.strip_prefix(TOMORROW).unwrap_or(name) == new) {
        return Err(format!("there's a flag {new} already, or was"));
    }
    if let Some(row) = (named.iter().flatten()).find(|flag| in_row(&flag.name, old)) {
        return Err(format!(
            "{old} is written {} too: change it by hand",
            row.name
        ));
    }
    let mut places: Vec<BTreeSet<usize>> = (named.iter())
        .map(|flags| {
            (flags.iter())
                .filter(|flag| flag.name.strip_prefix(TOMORROW).unwrap_or(&flag.name) == old)
                .map(|flag| flag.at + flag.name.len() - old.len())
                .collect()
        })
        .collect();
    let path = root.join(FILE);
    if let Some(src) = text_of(&path, open) {
        places.push(BTreeSet::new());
        files.push((path, src));
    }
    let mut changes = HashMap::new();
    for ((path, src), mut places) in files.iter().zip(places) {
        places.extend(in_passing(path, src, old));
        let edits: Vec<TextEdit> = (places.into_iter())
            .map(|at| TextEdit::new(range(src, at, old.len()), new.to_owned()))
            .collect();
        let path = disk::clean(path);
        if let (false, Ok(uri)) = (edits.is_empty(), Url::from_file_path(path)) {
            changes.insert(uri, edits);
        }
    }
    Ok(WorkspaceEdit::new(changes))
}

/// Where the script `src` at `path` has the flag `name` besides its
/// commands: in the lists that name flags, `saved.lisp` and `world.lisp`,
/// and in comments, if it has a `-`: others are words as well.
fn in_passing(path: &Path, src: &str, name: &str) -> Vec<usize> {
    if path.extension().is_none_or(|e| e != "lisp") {
        return Vec::new();
    }
    let list = [FILE, "world.lisp"].iter().any(|file| path.ends_with(file));
    let whole = |&at: &usize| {
        let (before, after) = (&src[..at], &src[at + name.len()..]);
        let line = &before[before.rfind('\n').map_or(0, |i| i + 1)..];
        let before = before.strip_suffix(TOMORROW).unwrap_or(before);
        let part = |c: char| id_char(c) || c == ':';
        // A colon may come after it, as in any sentence.
        let after = after.strip_prefix(": ").map_or(after, |_| "");
        !before.ends_with(part)
            && !after.starts_with(part)
            && (list || line.contains(';') && name.contains('-'))
    };
    src.match_indices(name)
        .map(|(at, _)| at)
        .filter(whole)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The small game made for these tests.
    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/game")
    }

    /// The first game's list, `from` in it now `to`, as it's being written.
    fn with(from: &str, to: &str) -> HashMap<PathBuf, String> {
        let path = root().join(FILE);
        let src = std::fs::read_to_string(&path).unwrap();
        assert!(src.contains(from), "{from}");
        HashMap::from([(path, src.replace(from, to))])
    }

    /// What's said about `src` in a script, and the titles of the fixes.
    fn said(src: &str, open: &HashMap<PathBuf, String>) -> Vec<(String, Vec<String>)> {
        let path = root().join("maps/new.lisp");
        (findings(&root(), &path, src, open).iter())
            .map(|f| {
                let fixes = f.fixes(&root(), &path, src, open).into_iter();
                let titles = fixes.map(|(title, ..)| title).collect();
                (f.diagnostic(src).message, titles)
            })
            .collect()
    }

    /// A flag that's set and not in the list: a slip, or to be added, with
    /// the next number, those removed counting. Only where it's set; not
    /// one that isn't saved.
    #[test]
    fn flags_not_listed() {
        let none = HashMap::new();
        let found = said("(on touch (set guard-move))", &none);
        let [(what, fixes)] = found.as_slice() else {
            panic!("{found:?}");
        };
        assert!(what.starts_with("no flag guard-move in saved.lisp"));
        let add = "Add flag guard-move to saved.lisp";
        assert_eq!(fixes, &["Did you mean guard-moved?", add]);
        for fine in [
            "(set guard-moved)",
            "(when other (say \"a\"))",
            "(set here:x)",
        ] {
            assert_eq!(said(&format!("(on touch {fine})"), &none), []);
        }
        // Till tomorrow and from then on: two flags.
        let (path, src) = (root().join("maps/new.lisp"), "(on touch (tomorrow fed))");
        let found = findings(&root(), &path, src, &none);
        let (_, file, edit) = found[0].fixes(&root(), &path, src, &none).pop().unwrap();
        assert_eq!(edit.new_text, "(flag 4 fed)\n(flag 5 tomorrow:fed)\n");
        assert!(file.ends_with(FILE));
        assert_eq!(edit.range.start, Position::new(5, 0));
    }

    /// One that was removed isn't to be used again, not even asked about.
    #[test]
    fn removed_ones() {
        let found = said("(on touch (when met-hana (say \"a\")))", &HashMap::new());
        assert_eq!(found.len(), 1);
        assert!(found[0].0.starts_with("flag met-hana was removed"));
    }

    /// An item the game has and the list doesn't.
    #[test]
    fn items_not_listed() {
        let path = root().join("items.lisp");
        let src = std::fs::read_to_string(&path).unwrap();
        assert!(findings(&root(), &path, &src, &HashMap::new()).is_empty());
        let open = with("(item 4 card-case)\n", "");
        let found = findings(&root(), &path, &src, &open);
        assert_eq!(found.len(), 1);
        assert_eq!(&src[found[0].at..][..9], "card-case");
        let fixes = found[0].fixes(&root(), &path, &src, &open);
        assert_eq!(fixes.len(), 1);
        assert_eq!(fixes[0].2.new_text, "(item 4 card-case)\n");
    }

    /// Those in the list that the game doesn't have: maybe removed.
    #[test]
    fn ones_nothing_uses() {
        let path = root().join(FILE);
        let src = std::fs::read_to_string(&path).unwrap();
        // The one marked as removed is only crossed out.
        let gone = findings(&root(), &path, &src, &HashMap::new());
        assert_eq!(gone.len(), 1);
        let gone = gone[0].diagnostic(&src);
        assert_eq!(gone.severity, Some(DiagnosticSeverity::HINT));
        assert_eq!(gone.tags, Some(vec![DiagnosticTag::DEPRECATED]));
        assert!(gone.message.starts_with("flag met-hana was removed"));
        let more = "(flag 4 met-cat \"Met it.\")\n(item 5 egg)\n(flag 6 chest:meadow:3)\n\
                    (flag 7 chest:meadow:9)\n(flag 8 visited:meadow)\n(flag 9 visited:moon)\n";
        let src = format!("{src}{more}");
        let mut found = findings(&root(), &path, &src, &HashMap::new());
        found.retain(|f| matches!(f.problem, Problem::Unused));
        let names: Vec<&str> = found.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["met-cat", "egg", "chest:meadow:9", "visited:moon"]);
        let (title, _, edit) = found[0]
            .fixes(&root(), &path, &src, &HashMap::new())
            .remove(0);
        assert_eq!(
            (title.as_str(), edit.new_text.as_str()),
            ("Mark as removed", "removed ")
        );
        let line = src.lines().position(|l| l.contains("met-cat")).unwrap();
        assert_eq!(edit.range.start, Position::new(line as u32, 1));
    }

    /// A new name for a flag goes in the scripts, the maps, those scripts
    /// inside them and the list, and in comments; not in what's said, nor
    /// in what isn't the flag.
    #[test]
    fn a_new_name() {
        let script = root().join("maps/meadow/guard.lisp");
        let map = root().join("maps/meadow/meadow.tmx");
        let text = |path: &Path| std::fs::read_to_string(path).unwrap();
        let open = HashMap::from([
            (
                script.clone(),
                text(&script).replace("steps aside, once.", "steps aside (guard-moved: once).")
                    + "(on event guard-moved (say \"No guard-moved!\") (tomorrow guard-moved))\n",
            ),
            (
                map.clone(),
                text(&map).replace(
                    "(say &quot;Hm.&quot;)",
                    "(when guard-moved (say &quot;Hm; guard-moved.&quot;))&#10;(set guard-moved)",
                ),
            ),
        ]);
        let edit = rename(&root(), "guard-moved", "guard-gone", &open).unwrap();
        let after = |path: &Path| {
            let uri = Url::from_file_path(path.canonicalize().unwrap()).unwrap();
            let src = text_of(path, &open).unwrap();
            let mut edits = edit.changes.as_ref().unwrap()[&uri].clone();
            edits.sort_by_key(|e| std::cmp::Reverse(e.range.start));
            edits.iter().fold(src, |mut src, e| {
                let (from, to) = (offset(&src, e.range.start), offset(&src, e.range.end));
                src.replace_range(from..to, &e.new_text);
                src
            })
        };
        let now = after(&script);
        assert!(
            now.contains("; A guard who steps aside (guard-gone: once)."),
            "{now}"
        );
        assert!(now.contains("(unless guard-gone\n") && now.contains("(set guard-gone)"));
        let last = "(on event guard-moved (say \"No guard-moved!\") (tomorrow guard-gone))\n";
        assert!(now.ends_with(last), "{now}");
        let now = after(&map);
        let inside = "(when guard-gone (say &quot;Hm; guard-moved.&quot;))&#10;(set guard-gone)";
        assert!(now.contains(inside), "{now}");
        assert!(now.contains("name=\"unless\" value=\"guard-gone\""));
        assert!(after(&root().join(FILE)).contains("(flag 0 guard-gone \""));
    }

    /// What can't have a new name, or not that one.
    #[test]
    fn names_that_wont_do() {
        let at = |src: &str| renamable(&src.replace('|', ""), src.find('|').unwrap());
        assert_eq!(at("(set tomorrow:f|ed)"), Some((14, "fed".into())));
        assert_eq!(
            at("(flag 0 guard|-moved \"Gone.\")"),
            Some((8, "guard-moved".into()))
        );
        for not in [
            "(set chest:shop|:5)",
            "(when rain|ing)",
            "(give app|le)",
            "(s|et fed)",
        ] {
            assert_eq!(at(not), None, "{not}");
        }
        let to = |new: &str| rename(&root(), "guard-moved", new, &HashMap::new()).is_ok();
        assert!(to("guard-gone"));
        for not in [
            "met-rin",
            "met-hana",
            "guard gone",
            "",
            "12",
            "here:guard-gone",
        ] {
            assert!(!to(not), "{not}");
        }
        // One of several a script names at once.
        let rows = "(on touch (set guard-{row}))".to_owned();
        let open = HashMap::from([(root().join("maps/meadow/seller.lisp"), rows)]);
        assert!(rename(&root(), "guard-moved", "guard-gone", &open).is_err());
    }
}
