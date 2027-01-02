//! Completion: commands where a form starts, read from the language's
//! README (each with its section to show); the game's ids where a command
//! takes them, as the compiler says (`script::arg`).

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use lsp_types::{CompletionItem, CompletionItemKind, Documentation, MarkupContent, MarkupKind};
use script::saved::{Entry, Kind};

use crate::disk;

/// The language's README: its `## \`command\`` sections.
const README: &str = include_str!("../../script/README.md");

/// Where the cursor is, `at` bytes into `src`: the heads of the list it's
/// in and of the one around that, which argument it's at, and the word
/// it's in so far.
pub fn context(src: &str, at: usize) -> (Option<String>, usize, Option<String>, String) {
    // Each open list: its head once read, and how many arguments after.
    let mut lists: Vec<(Option<String>, usize)> = Vec::new();
    let mut word = String::new();
    let (mut string, mut comment) = (false, false);
    let end = |lists: &mut Vec<(Option<String>, usize)>, word: &mut String| {
        if let Some((head, n)) = lists.last_mut()
            && !word.is_empty()
        {
            match head {
                None => *head = Some(std::mem::take(word)),
                Some(_) => *n += 1,
            }
        }
        word.clear();
    };
    for c in src[..at.min(src.len())].chars() {
        match c {
            _ if comment => comment = c != '\n',
            '"' => {
                // A string's a word: an argument, or a head as `ask`'s.
                string = !string;
                word.push('"');
                if !string {
                    end(&mut lists, &mut word);
                }
            }
            _ if string => word.push(c),
            ';' => comment = true,
            '(' => {
                end(&mut lists, &mut word);
                lists.push((None, 0));
            }
            ')' => {
                end(&mut lists, &mut word);
                lists.pop();
                if let Some((head, n)) = lists.last_mut()
                    && head.is_some()
                {
                    *n += 1;
                }
            }
            c if c.is_whitespace() => end(&mut lists, &mut word),
            c => word.push(c),
        }
    }
    let parent = lists.iter().rev().nth(1).and_then(|(h, _)| h.clone());
    match lists.last() {
        Some((head, n)) => (head.clone(), *n, parent, word),
        None => (None, 0, None, word),
    }
}

/// The commands, by the README's headings, and each one's section.
pub fn commands() -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut sections = README.split("\n## ").skip(1);
    for section in sections.by_ref() {
        let (title, _) = section.split_once('\n').unwrap_or((section, ""));
        let names: Vec<&str> = title.split('`').skip(1).step_by(2).collect();
        found.extend(
            names
                .iter()
                .map(|n| (n.to_string(), format!("## {section}"))),
        );
    }
    // Sections, and the conditions listed under theirs.
    for section in ["on", "flag"] {
        found.push((section.to_owned(), String::new()));
    }
    for title in ["Conditions", "Numbers", "Items"] {
        let listed = README.split(&format!("\n## {title}\n")).nth(1);
        let listed = listed.and_then(|rest| rest.split("\n## ").next());
        // A line that's indented goes on with the one before.
        let listed = listed.unwrap_or("").replace("\n  ", " ");
        for line in listed.lines().filter_map(|line| line.strip_prefix("- ")) {
            for form in line.split("`(").skip(1) {
                let name: String = form
                    .chars()
                    .take_while(|c| !c.is_whitespace() && *c != ')' && *c != '`')
                    .collect();
                if !name.is_empty() && !found.iter().any(|(n, _)| *n == name) {
                    found.push((name, format!("## {title}\n\n{line}")));
                }
            }
        }
    }
    found
}

/// Command `head`'s forms, from the plain code block opening its README
/// section, `(fight npc monster)`: each, and its arguments' places in it
/// (bytes).
pub fn signatures(head: &str) -> Vec<(String, Vec<(usize, usize)>)> {
    let Some((_, section)) = commands().into_iter().find(|(n, _)| n == head) else {
        return Vec::new();
    };
    let Some(block) = section.split("\n```\n").nth(1) else {
        return Vec::new();
    };
    let form = format!("({head}");
    (block.lines())
        .filter(|l| {
            l.strip_prefix(&form)
                .is_some_and(|rest| rest.starts_with([' ', ')']))
        })
        .map(|line| (line.to_owned(), arguments(line)))
        .collect()
}

/// Where the arguments of the form `line` is are in it (bytes): each
/// after the head, a list as one.
fn arguments(line: &str) -> Vec<(usize, usize)> {
    let mut found = Vec::new();
    let (mut depth, mut start) = (0, None);
    for (i, c) in line.char_indices() {
        match c {
            '(' => {
                if depth == 1 && start.is_none() {
                    start = Some(i);
                }
                depth += 1;
            }
            ')' => {
                depth -= 1;
                if depth == 1
                    && let Some(s) = start.take()
                {
                    found.push((s, i + 1));
                }
                if depth == 0
                    && let Some(s) = start.take()
                {
                    found.push((s, i));
                }
            }
            c if c.is_whitespace() && depth == 1 => {
                if let Some(s) = start.take() {
                    found.push((s, i));
                }
            }
            _ if depth == 1 && start.is_none() => start = Some(i),
            _ => {}
        }
    }
    // The head's the first.
    found.into_iter().skip(1).collect()
}

/// The game's data, for completing ids.
#[derive(Default)]
pub struct Data {
    pub items: Vec<script::Item>,
    pub skills: Vec<script::Skill>,
    pub cards: Vec<script::Card>,
    pub characters: Vec<script::Character>,
    pub monsters: Vec<script::Monster>,
    pub sounds: Vec<String>,
    /// Music tracks: files in the asset pack's `Audio/Musics`.
    pub music: Vec<String>,
    /// Flags as the scripts and maps use them.
    pub flags: BTreeSet<String>,
    /// Names for `{id}` in text, from `consts.lisp`.
    pub consts: Vec<(String, String)>,
    pub songs: Vec<script::Song>,
    /// Who's who, from `cast.lisp`.
    pub cast: Vec<script::Person>,
    /// The numbers of what saves keep, from `saved.lisp`.
    pub saved: Vec<Entry>,
}

/// Where `word` is in `src`, whole: line and column (bytes), from 0.
pub fn find_word(src: &str, word: &str) -> Vec<(usize, usize)> {
    let edge = |c: Option<char>| c.is_none_or(|c| !(c.is_alphanumeric() || "-:_".contains(c)));
    let mut found = Vec::new();
    for (n, line) in src.lines().enumerate() {
        for (i, _) in line.match_indices(word) {
            if edge(line[..i].chars().last()) && edge(line[i + word.len()..].chars().next()) {
                found.push((n, i));
            }
        }
    }
    found
}

/// Where `word` is defined under `root`: an id in its data file (a form
/// it names first), a flag where it's first set, a command's section in
/// the language's README: file, line and column, from 0.
pub fn definition(root: &Path, word: &str, head: bool) -> Option<(PathBuf, usize, usize)> {
    let readme = root.join("../script/README.md");
    let command = || {
        let src = disk::read(&readme)?;
        let title = format!("`{word}`");
        let n = (src.lines()).position(|l| l.starts_with("## ") && l.contains(&title))?;
        Some((readme.clone(), n, 3))
    };
    if head && let Some(found) = command() {
        return Some(found);
    }
    let data = [
        "items.lisp",
        "monsters.lisp",
        "skills.lisp",
        "anims.lisp",
        "party.lisp",
        "cards.lisp",
        "consts.lisp",
    ];
    // The data files, then what they include.
    let read = |path: &Path| disk::read(path).ok_or_else(|| "not there".to_owned());
    let included = data.iter().flat_map(|file| {
        let src = read(&root.join(file)).unwrap_or_default();
        script::include(&src, root, &read).map_or_else(|_| Vec::new(), |found| found.files)
    });
    let files: Vec<PathBuf> = data
        .iter()
        .map(|file| root.join(file))
        .chain(included)
        .collect();
    if let Some(found) = defined_in(&files, word) {
        return Some(found);
    }
    for path in disk::scripts(root) {
        let src = disk::read(&path).unwrap_or_default();
        let lines: Vec<&str> = src.lines().collect();
        let set = |&(n, i): &(usize, usize)| {
            ["(set ", "(tomorrow "]
                .iter()
                .any(|s| lines[n][..i].ends_with(s))
        };
        if let Some((n, i)) = find_word(&src, word).into_iter().find(set) {
            return Some((path, n, i));
        }
    }
    command()
}

/// Where a form in one of `files` names `word` first, as `(item apple
/// …)`: file, line and column, from 0.
fn defined_in(files: &[PathBuf], word: &str) -> Option<(PathBuf, usize, usize)> {
    for path in files {
        let src = disk::read(path).unwrap_or_default();
        for (n, line) in src.lines().enumerate() {
            let mut words = line.strip_prefix('(').unwrap_or("").split_whitespace();
            if words.nth(1) == Some(word) {
                return Some((path.clone(), n, line.find(word).unwrap_or(0)));
            }
        }
    }
    None
}

/// Whether `c` can be in an id.
pub fn id_char(c: char) -> bool {
    c.is_alphanumeric() || "-_".contains(c)
}

/// The `{name}` in text around `at` bytes into `src`: where the name
/// starts, and it.
pub fn placeholder(src: &str, at: usize) -> Option<(usize, &str)> {
    let at = at.min(src.len());
    let line = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let open = src[line..at].rfind('{')? + line;
    let close = open + src[open..].find('}')?;
    let name = &src[open + 1..close];
    (at <= close && !name.is_empty() && name.chars().all(id_char)).then_some((open + 1, name))
}

/// What a picture in text starts with, `{icon id}`.
pub const PICTURE: &str = "icon ";

/// The name begun after a `{` just before `at` bytes into `src`, if
/// there's one: what's typed of it. After `{icon `, a picture's too.
pub fn placeholder_begun(src: &str, at: usize) -> Option<&str> {
    let at = at.min(src.len());
    let line = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let open = src[line..at].rfind('{')? + line;
    let typed = &src[open + 1..at];
    let id = typed.strip_prefix(PICTURE).unwrap_or(typed);
    id.chars().all(id_char).then_some(typed)
}

/// Where the name in `{name}` is defined, as the compiler finds it:
/// `consts.lisp`, else a character in `party.lisp`.
pub fn name_definition(root: &Path, name: &str) -> Option<(PathBuf, usize, usize)> {
    defined_in(&[root.join("consts.lisp"), root.join("party.lisp")], name)
}

/// The `(const id "text")` names of the script `src`, for `{id}` in it.
pub fn own_consts(src: &str) -> Vec<(String, String)> {
    (script::read(src).ok())
        .and_then(|forms| script::local_consts(&forms).ok())
        .unwrap_or_default()
}

/// Where the script `src` defines `name` with `(const …)`: line and
/// column (bytes) of the name, from 0.
pub fn own_const_at(src: &str, name: &str) -> Option<(usize, usize)> {
    src.lines().enumerate().find_map(|(n, line)| {
        let mut words = line
            .trim_start()
            .strip_prefix("(const ")?
            .split_whitespace();
        (words.next() == Some(name)).then(|| (n, line.find("(const ").unwrap_or(0) + 7))
    })
}

/// What `{name}` says, to show: the script's `own` consts first.
pub fn describe_name(name: &str, own: &[(String, String)], data: &Data) -> Option<String> {
    if let Some((_, text)) = own.iter().find(|(id, _)| id == name) {
        return Some(format!("**{text}** (this script)"));
    }
    if let Some((_, text)) = data.consts.iter().find(|(id, _)| id == name) {
        return Some(format!("**{text}** (`consts.lisp`)"));
    }
    let c = data.characters.iter().find(|c| c.id == name)?;
    Some(format!("**{}** (a character's name)", c.name))
}

/// What could be a picture in text, `{icon …}`: a button, an item or a rune.
pub fn pictures(data: &Data) -> Vec<CompletionItem> {
    let buttons = script::BUTTONS.iter().map(|button| CompletionItem {
        label: (*button).to_owned(),
        kind: Some(CompletionItemKind::ENUM_MEMBER),
        detail: Some("button".to_owned()),
        ..CompletionItem::default()
    });
    let runes = (0..script::Rune::COUNT as u8).map(|n| CompletionItem {
        label: script::Rune(n).letters().iter().collect(),
        kind: Some(CompletionItemKind::ENUM_MEMBER),
        detail: Some("rune".to_owned()),
        ..CompletionItem::default()
    });
    (buttons.chain(candidates(script::Arg::Item, data)))
        .chain(runes)
        .collect()
}

/// What could go in `{…}` in a script: its `own` consts, the consts,
/// then the characters' names; `icon`, for a picture, and `highlight`.
pub fn names(own: &[(String, String)], data: &Data) -> Vec<CompletionItem> {
    let item = |label: &str, detail: &str, k| CompletionItem {
        label: label.to_owned(),
        kind: Some(k),
        detail: Some(detail.to_owned()),
        ..CompletionItem::default()
    };
    let consts = (own.iter().chain(&data.consts))
        .map(|(id, text)| item(id, text, CompletionItemKind::CONSTANT));
    let characters =
        (data.characters.iter()).map(|c| item(&c.id, &c.name, CompletionItemKind::CLASS));
    let more = [
        (
            PICTURE.trim_end(),
            "a button's, an item's or a rune's picture",
        ),
        ("highlight", "text that stands out"),
    ];
    let more = more.map(|(word, about)| item(word, about, CompletionItemKind::KEYWORD));
    consts.chain(characters).chain(more).collect()
}

/// The text of the string `at` bytes into `src` is in, between its
/// quotes, from and to (bytes): if it's something said or a choice, not a
/// name, a file, a test's name or just a `{name}`.
pub fn text_at(src: &str, at: usize) -> Option<(usize, usize)> {
    let (head, n, parent, word) = context(src, at);
    if !word.starts_with('"') {
        return None;
    }
    if let Some(head) = head.as_deref() {
        let named = script::arg(Some(head), n, parent.as_deref()).is_some();
        if named || matches!((head, n), ("include" | "const", _) | ("test", 0)) {
            return None;
        }
    }
    let start = at - word.len() + 1;
    let end = at + src[at..].find(['"', '\n'])?;
    let text = &src[start..end];
    let name = text.starts_with('{') && text.find('}') == Some(text.len() - 1);
    (src[end..].starts_with('"') && !text.is_empty() && !name).then_some((start, end))
}

/// An id for a const with `text`: its first words in lowercase, joined
/// with `-`, and a number after if `taken`.
pub fn const_id(text: &str, taken: impl Fn(&str) -> bool) -> String {
    let words: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .take(3)
        .map(str::to_ascii_lowercase)
        .collect();
    let id = match words.join("-") {
        id if id.is_empty() => "text".to_owned(),
        id => id,
    };
    (1..)
        .map(|n| match n {
            1 => id.clone(),
            n => format!("{id}-{n}"),
        })
        .find(|id| !taken(id))
        .unwrap_or(id)
}

/// Where a new `(const …)` line goes in the script `src`, in bytes, and
/// what to put there for it, `line`: after its consts, else after the
/// comment at its top, a blank line between it and the rest.
pub fn add_const(src: &str, line: &str) -> (usize, String) {
    let lines: Vec<&str> = src.split_inclusive('\n').collect();
    let at = |n: usize| lines[..n].iter().map(|l| l.len()).sum::<usize>();
    let blank = |n: usize| lines.get(n).is_some_and(|l| l.trim().is_empty());
    if let Some(last) = lines.iter().rposition(|l| l.starts_with("(const ")) {
        return (at(last + 1), format!("{line}\n"));
    }
    let top = lines.iter().take_while(|l| l.starts_with(';')).count();
    let before = if top > 0 { "\n" } else { "" };
    let after = if blank(top) { "" } else { "\n" };
    (at(top), format!("{before}{line}\n{after}"))
}

/// Where `{name}` is in `src`: line and column (bytes) of the name, from 0.
pub fn find_placeholder(src: &str, name: &str) -> Vec<(usize, usize)> {
    let written = format!("{{{name}}}");
    let mut found = Vec::new();
    for (n, line) in src.lines().enumerate() {
        found.extend(line.match_indices(&written).map(|(i, _)| (n, i + 1)));
    }
    found
}

/// Adds to `items` those given unknown somewhere under `root`, and the runes, as
/// the build does: see `script::unknowns` and `script::add_runes`.
pub fn add_unknown(items: &mut Vec<script::Item>, root: &Path, open: &HashMap<PathBuf, String>) {
    let mut found = BTreeSet::new();
    for path in disk::scripts(root) {
        let src = (open.get(&path).cloned()).or_else(|| disk::read(&path));
        let src = src.unwrap_or_default();
        found.extend(script::unknown_in(&src).map(str::to_owned));
    }
    items.extend(script::unknowns(items, |id| found.contains(id)));
    script::add_runes(items);
}

/// The flags that get set somewhere under `root` (open files as they're
/// being written): by `(set …)` and `(tomorrow …)`, a script file's
/// `(set prop:name)` as the map objects using it have `name`, and maps'
/// monsters' `defeated` and `away`.
pub fn set_flags(root: &Path, open: &HashMap<PathBuf, String>) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for path in disk::scripts(root) {
        let Some(src) = open.get(&path).cloned().or_else(|| disk::read(&path)) else {
            continue;
        };
        // A song taught sets its flag, `song:` and its id.
        let heads = [
            ("(set ", ""),
            ("(tomorrow ", ""),
            ("(once tomorrow:", ""),
            ("(once ", ""),
            // A lesson at dice, once begun.
            ("(lesson ", ""),
            ("name=\"defeated\" value=\"", ""),
            ("name=\"away\" value=\"", ""),
            // A plate's, while a block's on it.
            ("name=\"flag\" value=\"", ""),
            ("(teach-song ", script::SONG_FLAG),
            // Still to be written, in world.lisp.
            ("(allow unset ", ""),
        ];
        for (head, prefix) in heads {
            found.extend(
                named_after(&src, head)
                    .iter()
                    .map(|name| format!("{prefix}{name}")),
            );
        }
        // A map object's flag its script file sets as `(set prop:name)`.
        let dir = path.parent().unwrap_or(root);
        for props in objects(&src) {
            let Some(file) = script_file(dir, &props) else {
                continue;
            };
            let Some(script) = (open.get(&file).cloned()).or_else(|| disk::read(&file)) else {
                continue;
            };
            for name in named_after(&script, "(set prop:") {
                found.extend(
                    (props.iter())
                        .filter(|(n, _)| *n == name)
                        .map(|(_, v)| v.clone()),
                );
            }
        }
    }
    found
}

/// The names right after each `head` in `src`, whole: whatever they're
/// written with, `ship+`, or `{row}`, for each row of cards.
fn named_after(src: &str, head: &str) -> Vec<String> {
    let ends = |c: char| c.is_whitespace() || "()\"&<;".contains(c);
    (src.split(head).skip(1))
        .filter_map(|rest| rest.split(ends).next())
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

/// Whether the game sets `flag` itself, or a `(cook …)` does, or it's a
/// monster's own, or a map object's property.
pub fn engine_flag(flag: &str) -> bool {
    let prefixes = ["self:", "prop:", script::COOKED];
    script::kept(flag) || prefixes.iter().any(|p| flag.starts_with(p))
}

/// A flag a script names.
#[derive(Debug, Clone, PartialEq)]
pub struct Named {
    /// Where, in bytes.
    pub at: usize,
    /// As it's written there.
    pub name: String,
    /// The command naming it.
    pub by: String,
}

impl Named {
    /// Whether that sets it, now or tomorrow.
    pub fn sets(&self) -> bool {
        ["set", "tomorrow", "once", "lesson"].contains(&self.by.as_str())
    }
}

/// The flags `src` reads (or clears) that nothing sets.
pub fn unset_flags(src: &str, set: &BTreeSet<String>) -> Vec<Named> {
    let nothing_sets = |flag: &Named| {
        let name = flag.name.strip_prefix("tomorrow:").unwrap_or(&flag.name);
        !flag.sets() && !set.contains(name) && !engine_flag(name)
    };
    named_flags(src).into_iter().filter(nothing_sets).collect()
}

/// The flags `src` names, in turn, even while it's not all written.
pub fn named_flags(src: &str) -> Vec<Named> {
    let mut found = Vec::new();
    // Each open list: its head once read, how many arguments after.
    let mut lists: Vec<(Option<String>, usize)> = Vec::new();
    let mut word = (0, String::new());
    let (mut string, mut comment) = (false, false);
    let mut end = |lists: &mut Vec<(Option<String>, usize)>, (at, word): &mut (usize, String)| {
        if word.is_empty() {
            return;
        }
        let parent = lists.iter().rev().nth(1).and_then(|(h, _)| h.clone());
        if let Some((head, n)) = lists.last_mut() {
            match head {
                None => *head = Some(std::mem::take(word)),
                Some(h) => {
                    let flag =
                        script::arg(Some(h), *n, parent.as_deref()) == Some(script::Arg::Flag);
                    // Not a number, nor a card's in an `(each-row …)`.
                    let name = word.parse::<i64>().is_err() && !word.starts_with(['"', '{']);
                    if flag && name {
                        found.push(Named {
                            at: *at,
                            name: word.clone(),
                            by: h.clone(),
                        });
                    }
                    *n += 1;
                }
            }
        }
        word.clear();
    };
    for (i, c) in src.char_indices() {
        match c {
            _ if comment => comment = c != '\n',
            '"' => {
                string = !string;
                if !string {
                    word = (i, "\"".into());
                    end(&mut lists, &mut word);
                }
            }
            _ if string => {}
            ';' => comment = true,
            '(' => {
                end(&mut lists, &mut word);
                lists.push((None, 0));
            }
            ')' => {
                end(&mut lists, &mut word);
                lists.pop();
                if let Some((Some(_), n)) = lists.last_mut() {
                    *n += 1;
                }
            }
            c if c.is_whitespace() => end(&mut lists, &mut word),
            c => {
                if word.1.is_empty() {
                    word.0 = i;
                }
                word.1.push(c);
            }
        }
    }
    found
}

/// How many single-letter changes turn `a` into `b`.
pub fn distance(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = i + 1;
        for (j, &cb) in b.iter().enumerate() {
            let next = (row[j + 1] + 1)
                .min(row[j] + 1)
                .min(diagonal + usize::from(ca != cb));
            diagonal = row[j + 1];
            row[j + 1] = next;
        }
    }
    row[b.len()]
}

/// The few of `known` nearest `word`, near enough to be what was meant.
pub fn nearest<'a>(word: &str, known: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let most = (word.chars().count() / 3).max(2);
    let mut near: Vec<(usize, &str)> = (known.map(|k| (distance(word, k), k)))
        .filter(|&(d, _)| d > 0 && d <= most)
        .collect();
    near.sort();
    near.into_iter().take(3).map(|(_, k)| k).collect()
}

/// What an error or warning `message` says is unknown, by its words: the
/// ids it could have meant.
pub fn meant<'a>(message: &str, data: &'a Data, set: &'a BTreeSet<String>) -> Vec<&'a str> {
    let has = |words: &[&str]| words.iter().any(|w| message.contains(w));
    if has(&["never set"]) {
        set.iter().map(String::as_str).collect()
    } else if has(&["unknown item", "no item"]) {
        data.items.iter().map(|i| i.id.as_str()).collect()
    } else if has(&["monster"]) {
        data.monsters.iter().map(|m| m.id.as_str()).collect()
    } else if has(&["character"]) {
        data.characters.iter().map(|c| c.id.as_str()).collect()
    } else if has(&["unknown sound"]) {
        data.sounds.iter().map(String::as_str).collect()
    } else if has(&["unknown card"]) {
        data.cards.iter().map(|c| c.id.as_str()).collect()
    } else if has(&["no spell", "no technique", "no skill"]) {
        data.skills.iter().map(|s| s.id.as_str()).collect()
    } else {
        Vec::new()
    }
}

/// The properties of the first map object whose `script` is the file
/// at `path`, for its `prop:name`s, as the build gives them.
pub fn props_for(root: &Path, path: &Path) -> Vec<(String, String)> {
    let path = disk::clean(path);
    for map in disk::scripts(root)
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "tmx"))
    {
        let Some(src) = disk::read(&map) else {
            continue;
        };
        let dir = map.parent().unwrap_or(root);
        for props in objects(&src) {
            if script_file(dir, &props).is_some_and(|f| f == path) {
                return props;
            }
        }
    }
    Vec::new()
}

/// The names of the objects that run the script at `path`, on the maps
/// under `root`.
pub fn npcs_of(root: &Path, path: &Path) -> Vec<String> {
    let path = disk::clean(path);
    let mut names = Vec::new();
    for map in disk::scripts(root) {
        let Some(src) = (map.extension().is_some_and(|e| e == "tmx"))
            .then(|| disk::read(&map))
            .flatten()
        else {
            continue;
        };
        let dir = map.parent().unwrap_or(root);
        for object in src.split("<object ").skip(1) {
            let runs = |file: &PathBuf| *file == path;
            if script_files(dir, &format!("<object {object}"))
                .iter()
                .any(runs)
            {
                names.extend(
                    object
                        .split('>')
                        .next()
                        .and_then(|tag| attribute(tag, "name")),
                );
            }
        }
    }
    names
}

/// The text the cursor's in, `at` bytes into `src`, if someone says or
/// thinks it.
pub fn said_at(src: &str, at: usize) -> Option<&str> {
    let head = context(src, at).0?;
    if !matches!(head.as_str(), "say" | "ask" | "think") {
        return None;
    }
    text_at(src, at).map(|(from, to)| &src[from..to])
}

/// What `key="…"` in `tag` says.
pub fn attribute(tag: &str, key: &str) -> Option<String> {
    let rest = format!(" {tag}");
    let rest = rest.split(&format!(" {key}=\"")).nth(1)?;
    Some(
        rest.split('"')
            .next()?
            .replace("&quot;", "\"")
            .replace("&amp;", "&"),
    )
}

/// The files the objects on the map `src`, in `dir`, have for scripts.
pub fn script_files(dir: &Path, src: &str) -> Vec<PathBuf> {
    (objects(src).iter())
        .filter_map(|props| script_file(dir, props))
        .collect()
}

/// The properties of each object in the map `src`, by name, as written
/// (one-line ones only).
pub fn objects(src: &str) -> Vec<Vec<(String, String)>> {
    (src.split("<object ").skip(1))
        .map(|object| {
            let object = object.split("</object>").next().unwrap_or("");
            (object.split("<property ").skip(1))
                .map(|tag| format!(" {tag}"))
                .filter_map(|tag| Some((attribute(&tag, "name")?, attribute(&tag, "value")?)))
                .collect()
        })
        .collect()
}

/// The file an object's `script` names, in the map's `dir`, if it's a
/// file there.
fn script_file(dir: &Path, props: &[(String, String)]) -> Option<PathBuf> {
    let (_, file) = props.iter().find(|(name, _)| name == "script")?;
    let file = disk::clean(&dir.join(file));
    (file.extension().is_some_and(|e| e == "lisp") && disk::read(&file).is_some()).then_some(file)
}

/// The flags the game's scripts and maps use, found by how they're written.
pub fn flags(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for path in disk::scripts(root) {
        let Some(src) = disk::read(&path) else {
            continue;
        };
        let heads = [
            "(set ",
            "(clear ",
            "(tomorrow ",
            "(once ",
            "name=\"when\" value=\"",
            "name=\"unless\" value=\"",
        ];
        for head in heads {
            for rest in src.split(head).skip(1) {
                let name: String = (rest.chars())
                    .take_while(|c| c.is_alphanumeric() || "-:_".contains(*c))
                    .collect();
                if !name.is_empty() {
                    found.insert(name);
                }
            }
        }
    }
    found
}

/// The music tracks under `root`'s assets, ours and the pack's.
pub fn music(root: &Path) -> Vec<String> {
    let dirs =
        ["assets/starcube", "assets/ninja-adventure"].map(|a| root.join(a).join("Audio/Musics"));
    let mut found: Vec<String> = (dirs.iter())
        .flat_map(|dir| std::fs::read_dir(dir).into_iter().flatten().flatten())
        .filter_map(|e| Some(e.path().file_stem()?.to_str()?.to_owned()))
        .collect();
    found.sort();
    found.dedup();
    found
}

/// What could go where `kind` goes: label, what it is, and more to show.
pub fn candidates(kind: script::Arg, data: &Data) -> Vec<CompletionItem> {
    let item = |label: &str, detail: &str, doc: &str, k: CompletionItemKind| CompletionItem {
        label: label.to_owned(),
        kind: Some(k),
        detail: (!detail.is_empty()).then(|| detail.to_owned()),
        documentation: (!doc.is_empty()).then(|| {
            Documentation::MarkupContent(MarkupContent {
                kind: MarkupKind::Markdown,
                value: doc.to_owned(),
            })
        }),
        ..CompletionItem::default()
    };
    use CompletionItemKind as K;
    match kind {
        script::Arg::Command => (commands().iter())
            .map(|(n, doc)| item(n, "", doc, K::KEYWORD))
            .collect(),
        script::Arg::Item => (data.items.iter())
            .filter(|i| i.unknown.is_none())
            .map(|i| item(&i.id, &i.name, &i.description, K::CONSTANT))
            .collect(),
        script::Arg::Kind => (data.items.iter().flat_map(script::Item::all_kinds))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .map(|kind| item(kind, "kind of item", "", K::ENUM_MEMBER))
            .collect(),
        script::Arg::Property => (script::PROPERTIES.iter())
            .map(|(name, doc)| item(name, "of an item", doc, K::PROPERTY))
            .collect(),
        script::Arg::Flag => (data.flags.iter())
            .map(|f| item(f, "flag", about_flag(f, data).unwrap_or(""), K::VARIABLE))
            .collect(),
        script::Arg::Character => (data.characters.iter())
            .map(|c| item(&c.id, &c.name, "", K::CLASS))
            .collect(),
        script::Arg::Monster => (data.monsters.iter())
            .map(|m| item(&m.id, &m.name, "", K::STRUCT))
            .collect(),
        script::Arg::Skill => (data.skills.iter())
            .map(|s| item(&s.id, &s.name, "", K::FUNCTION))
            .collect(),
        script::Arg::Card => (data.cards.iter())
            .map(|c| item(&c.id, &c.name, "", K::CONSTANT))
            .collect(),
        script::Arg::Song => (data.songs.iter())
            .map(|s| item(&s.id, &s.name, &s.about, K::CONSTANT))
            .collect(),
        script::Arg::Emote => (script::EMOTES.iter())
            .map(|e| item(e, "emote", "", K::ENUM_MEMBER))
            .collect(),
        script::Arg::Sound => (data.sounds.iter())
            .map(|s| item(s, "sound", "", K::EVENT))
            .collect(),
        script::Arg::Music => (data.music.iter())
            .map(|m| CompletionItem {
                insert_text: Some(format!("\"{m}\"")),
                ..item(m, "music", "", K::FILE)
            })
            .collect(),
    }
}

/// What `flag` means when it's set, as `saved.lisp` says.
fn about_flag<'a>(flag: &str, data: &'a Data) -> Option<&'a str> {
    let entry = (data.saved.iter()).find(|e| e.kind == Kind::Flag && e.name == flag)?;
    entry.about.as_deref()
}

/// The word around `at` bytes into `src`, and where it starts.
pub fn word_at(src: &str, at: usize) -> Option<(usize, &str)> {
    let at = at.min(src.len());
    let edge = |c: char| c.is_whitespace() || "()\";".contains(c);
    let start = src[..at].rfind(edge).map_or(0, |i| i + 1);
    let end = src[at..].find(edge).map_or(src.len(), |i| at + i);
    (start < end).then(|| (start, &src[start..end]))
}

/// How at home `monster` is in each element, called by a card just got and
/// one at its last level; nothing for one no card calls.
fn called(monster: &script::Monster, data: &Data) -> Option<String> {
    let card = (data.cards.iter()).find(|c| c.calls.first() == Some(&monster.id))?;
    let at = |level: usize| {
        monster.affinity.unwrap_or_else(|| {
            let skills = monster.skills(&data.skills);
            let casts = skills.into_iter().map(|n| data.skills[usize::from(n)].kind);
            let element = monster.element.map(|(_, element)| element);
            let strength = script::card_strength(card.strength, level as u8);
            script::called_affinity(casts, element, strength)
        })
    };
    let names = script::Spell::ALL.map(script::Spell::name);
    let names = names.into_iter().chain(["leaf"]);
    let homes: Vec<String> = names
        .zip(at(0).into_iter().zip(at(script::CARD_LEVELS.len())))
        .filter(|&(_, both)| both != (0, 0))
        .map(|(name, (new, full))| match new == full {
            true => format!("{name} {new:+}"),
            false => format!("{name} {new:+} to {full:+}"),
        })
        .collect();
    Some(match homes.is_empty() {
        true => "Called: at home in nothing".into(),
        false => format!("Called, by a new card to a full one: {}", homes.join(", ")),
    })
}

/// The id of what's defined, `at` over its name: `flam` over the "Flam" of
/// `(monster flam "Flam" …)`.
pub fn named_at(src: &str, at: usize) -> Option<&str> {
    let line = src[..at].rfind('\n').map_or(0, |i| i + 1);
    let (before, name) = src[line..at].split_once('"')?;
    let mut words = before.trim_start().strip_prefix('(')?.split_whitespace();
    let (_, id) = (words.next()?, words.next()?);
    (words.next().is_none() && !name.contains('"')).then_some(id)
}

/// What `word` is, to show: a command where a form starts (its section of
/// the README), else one of the game's ids.
pub fn describe(word: &str, head: bool, data: &Data) -> Option<String> {
    let command = || {
        commands()
            .into_iter()
            .find(|(n, _)| n == word)
            .map(|(_, doc)| doc)
    };
    if head && let Some(doc) = command().filter(|d| !d.is_empty()) {
        return Some(doc);
    }
    if let Some(i) = data.items.iter().find(|i| i.id == word) {
        let mut text = format!("**{}** (item)\n\n{}", i.name, i.description);
        if let Some(price) = i.price {
            text += &format!("\n\nPrice: {price}");
        }
        if let Some(skill) = &i.teaches {
            text += &format!("\n\nTeaches: {skill}");
        }
        return Some(text);
    }
    if let Some(m) = data.monsters.iter().find(|m| m.id == word) {
        let boss = if m.boss { ", a boss" } else { "" };
        let mut text = format!(
            "**{}** (monster{boss})\n\nHP {}, MP {}, ATK {}, DEF {}, SPD {}; AP {}, gold {}",
            m.name, m.hp, m.mp, m.attack, m.defense, m.speed, m.ap, m.gold
        );
        if let Some(called) = called(m, data) {
            text += &format!("\n\n{called}");
        }
        return Some(text);
    }
    if let Some(s) = data.skills.iter().find(|s| s.id == word) {
        let mut text = format!(
            "**{}** (skill)\n\n{}\n\nMP {}, learnt in {} AP",
            s.name, s.about, s.mp, s.learn
        );
        text += &match &s.written {
            Some(said) => format!("\n\nIts runes say: {said}"),
            None => String::new(),
        };
        return Some(text);
    }
    if let Some(c) = data.characters.iter().find(|c| c.id == word) {
        return Some(format!(
            "**{}** (character)\n\nHP {}, MP {}, ATK {}, DEF {}, SPD {}",
            c.name, c.max_hp, c.max_mp, c.attack, c.defense, c.speed
        ));
    }
    if let Some(c) = data.cards.iter().find(|c| c.id == word) {
        return Some(format!(
            "**{}** (card, strength {})\n\n{}",
            c.name, c.strength, c.about
        ));
    }
    let about = about_flag(word, data);
    if about.is_some() || data.flags.contains(word) {
        return Some(format!("`{word}` (flag)\n\n{}", about.unwrap_or_default()));
    }
    command().filter(|d| !d.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(src: &str) -> (Option<String>, usize, Option<String>, String) {
        context(src, src.len())
    }

    #[test]
    fn where_the_cursor_is() {
        assert_eq!(
            at("(on touch (gi"),
            (None, 0, Some("on".into()), "gi".into())
        );
        assert_eq!(
            at("(on touch (give ap"),
            (Some("give".into()), 0, Some("on".into()), "ap".into())
        );
        assert_eq!(
            at("(say \"a (b\" \"c\") (fight villain ka"),
            (Some("fight".into()), 1, None, "ka".into())
        );
        assert_eq!(
            at("(pick-item \"What?\" (ap"),
            (None, 0, Some("pick-item".into()), "ap".into())
        );
        assert_eq!(
            at("; (give\n(set "),
            (Some("set".into()), 0, None, String::new())
        );
    }

    #[test]
    fn placeholders() {
        let src = "(say \"Hey, {rin}!\")";
        assert_eq!(placeholder(src, 13), Some((12, "rin")));
        assert_eq!(placeholder(src, 15), Some((12, "rin")));
        assert_eq!(placeholder(src, 18), None);
        assert_eq!(placeholder_begun("(say \"Hey, {ri", 15), Some("ri"));
        assert_eq!(placeholder_begun("(say \"Hey, {rin} y", 18), None);
        let begun = |src: &'static str| placeholder_begun(src, src.len());
        assert_eq!(begun("(say \"Press {icon ri"), Some("icon ri"));
        assert_eq!(begun("(say \"Press {ico ri"), None);
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/game");
        let (path, ..) = name_definition(&root, "rin").unwrap();
        assert!(path.ends_with("party.lisp"));
    }

    /// Something said or a choice is text to make a const of; a name, a
    /// file, a test's name, a `{name}` or what's outside a string isn't.
    #[test]
    fn texts_to_make_consts_of() {
        let text = |src: &str| {
            let at = src.find('|').unwrap();
            let src = src.replace('|', "");
            text_at(&src, at).map(|(from, to)| src[from..to].to_owned())
        };
        assert_eq!(text("(say \"Hel|lo\" \"x\")"), Some("Hello".into()));
        assert_eq!(text("(say \"x\" \"|Bye\")"), Some("Bye".into()));
        assert_eq!(
            text("(ask \"?\" (\"Le|ave\" (break)))"),
            Some("Leave".into())
        );
        assert_eq!(text("(answer \"Hi, {rin}|\")"), Some("Hi, {rin}".into()));
        for src in [
            "(music \"22 - Dr|eam\")",
            "(include \"a.l|isp\")",
            "(test \"na|me\" (answer \"x\"))",
            "(answer \"{le|ave}\")",
            "(say \"x\") |",
        ] {
            assert_eq!(text(src), None, "{src}");
        }
    }

    /// A const's id: the text's first words; numbered if taken.
    #[test]
    fn const_ids() {
        assert_eq!(const_id("Give cards", |_| false), "give-cards");
        assert_eq!(
            const_id("Cards, wares, or a game?", |_| false),
            "cards-wares-or"
        );
        assert_eq!(const_id("Yes!", |id| id == "yes"), "yes-2");
        assert_eq!(const_id("...", |_| false), "text");
    }

    /// A new const goes after the others, else after the comment at the
    /// top, with a blank line before the rest.
    #[test]
    fn where_consts_go() {
        let add = |src: &str| {
            let (at, text) = add_const(src, "(const b \"B\")");
            format!("{}{text}{}", &src[..at], &src[at..])
        };
        assert_eq!(
            add("(const a \"A\")\n\n(on start)\n"),
            "(const a \"A\")\n(const b \"B\")\n\n(on start)\n"
        );
        assert_eq!(
            add("; Hi.\n(on start)\n"),
            "; Hi.\n\n(const b \"B\")\n\n(on start)\n"
        );
        assert_eq!(
            add("; Hi.\n\n(on start)\n"),
            "; Hi.\n\n(const b \"B\")\n\n(on start)\n"
        );
        assert_eq!(add("(on start)\n"), "(const b \"B\")\n\n(on start)\n");
    }

    /// A flag read that nothing sets; not one that's set, nor the game's.
    #[test]
    fn unset_flags_found() {
        let set = BTreeSet::from(["met-rin".to_owned()]);
        let src = "(on interact (when met-rinn (say \"a\")) (unless met-rin (set x)) (if raining (say \"b\") (say \"c\")))";
        let found = |src: &str| -> Vec<(usize, String)> {
            let found = unset_flags(src, &set).into_iter();
            found.map(|flag| (flag.at, flag.name)).collect()
        };
        assert_eq!(found(src), [(19, "met-rinn".to_owned())]);
        assert_eq!(
            found("(when (and (not a-b) (has key)) (say \"x\"))"),
            [(16, "a-b".to_owned())]
        );
        assert_eq!(found("(expect tomorrow:a-b)"), [(8, "tomorrow:a-b".into())]);
    }

    /// Names whole, in a script or in a map's.
    #[test]
    fn names_end_where_they_do() {
        let found = |src| named_after(src, "(set ");
        assert_eq!(
            found("(set ship+)(set snake-row-{row} )"),
            ["ship+", "snake-row-{row}"]
        );
        assert_eq!(found("value=\"(set a&#10;)\" (set b\n"), ["a", "b"]);
        assert!(found("(set )").is_empty());
    }

    #[test]
    fn nearest_ids() {
        assert_eq!(distance("aple", "apple"), 1);
        assert_eq!(
            nearest("aple", ["apple", "egg", "maple-leaf"].into_iter()),
            ["apple"]
        );
        assert!(nearest("zzz", ["apple"].into_iter()).is_empty());
    }

    #[test]
    fn signatures_from_the_readme() {
        let found = signatures("fight");
        assert_eq!(found[0].0, "(fight npc monster)");
        let args: Vec<&str> = found[0].1.iter().map(|&(a, b)| &found[0].0[a..b]).collect();
        assert_eq!(args, ["npc", "monster"]);
        let give = signatures("take");
        assert!(give.iter().any(|(l, _)| l == "(take item n)"), "{give:?}");
        let (line, args) = &signatures("take-spell")[1];
        assert_eq!(&line[args[0].0..args[0].1], "(spell …)", "{line}");
    }

    #[test]
    fn words() {
        assert_eq!(word_at("(give apple)", 8), Some((6, "apple")));
        assert_eq!(word_at("(give apple)", 1), Some((1, "give")));
        assert_eq!(word_at("( )", 1), None);
    }

    #[test]
    fn definitions() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/game");
        let line = |path: &Path, n: usize| {
            std::fs::read_to_string(path)
                .unwrap()
                .lines()
                .nth(n)
                .unwrap()
                .to_owned()
        };
        let (path, n, i) = definition(&root, "apple", false).unwrap();
        assert!(path.ends_with("items.lisp") && line(&path, n)[i..].starts_with("apple "));
        let (path, ..) = definition(&root, "guard-moved", false).unwrap();
        assert!(path.ends_with("guard.lisp"));
        // Beside the real game.
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game");
        let (path, n, _) = definition(&root, "say", true).unwrap();
        assert_eq!(line(&path, n), "## `say`");
    }

    /// Every command the README names, and its conditions.
    #[test]
    fn commands_from_the_readme() {
        let names: Vec<String> = commands().into_iter().map(|(n, _)| n).collect();
        for name in [
            "say", "give", "take", "fight", "music", "snatch", "if", "has", "in-party", "can-cast",
            "get", "kind", "picked", "day",
        ] {
            assert!(names.contains(&name.to_owned()), "{name}");
        }
    }
}
