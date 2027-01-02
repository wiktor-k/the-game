//! Names scripts use: the lists' ([`Defs`]), constants', sounds', emotes'; and
//! what a command takes, for the language server.

use defs::{BUTTONS, HIGHLIGHT, Picture, Tile};

use crate::{
    cards::Card,
    items::Item,
    monsters::Monster,
    ops::SELF,
    party::Character,
    read::{Expr, Pos, ascii, form, read, string, symbol},
    skills::Skill,
    songs::Song,
};

/// Sound effects scripts can play, `(sound name)` in lower case: the
/// game's `Sfx` variant, and its file in the asset pack's `Audio`.
pub const SFX: &[(&str, &str)] = &[
    ("Talk", "Sounds/Menu/Move1.wav"),
    ("Cursor", "Sounds/Menu/Move2.wav"),
    ("Open", "Sounds/Menu/Menu8.wav"),
    ("Close", "Sounds/Menu/Cancel2.wav"),
    ("Item", "Jingles/Success1.wav"),
    ("Heal", "Sounds/Magic & Skill/Heal.wav"),
    ("Denied", "Sounds/Menu/Cancel.wav"),
    ("Door", "Sounds/Whoosh & Slash/Whoosh.wav"),
    ("Encounter", "Sounds/Alert/Alert3.wav"),
    ("Slash", "Sounds/Whoosh & Slash/Slash.wav"),
    ("Hit", "Sounds/Hit & Impact/Hit1.wav"),
    ("Defeat", "Sounds/Hit & Impact/Impact.wav"),
    ("Win", "Jingles/Success2.wav"),
    ("LevelUp", "Jingles/LevelUp1.wav"),
    ("GameOver", "Jingles/GameOver2.wav"),
    ("Boom", "Sounds/Elemental/Explosion2.wav"),
    ("Equip", "Sounds/Whoosh & Slash/Sword2.wav"),
    ("Coin", "Sounds/Bonus/Coin.wav"),
    ("Fire", "Sounds/Elemental/Fire.wav"),
    ("Revive", "Sounds/Magic & Skill/Spirit.wav"),
    ("Rest", "Jingles/Success3.wav"),
    ("Bird", "Sounds/Creature/Bird.wav"),
    ("Ice", "Sounds/Magic & Skill/Magic1.wav"),
    ("Thunder", "Sounds/Elemental/Explosion4.wav"),
    ("Rock", "Sounds/Hit & Impact/Impact3.wav"),
    ("Curse", "Jingles/GameOver4.wav"),
    ("Jump", "Sounds/Jump & Bounce/Jump.wav"),
    // A rustle, as the flute's sheets of songs move.
    ("Page", "Sounds/Elemental/Grass2.wav"),
    ("Ding", "Sounds/Bonus/Gold1.wav"),
    ("Parry", "Sounds/Hit & Impact/Hit9.wav"),
    // Poison, taking HP.
    ("Bubble", "Sounds/Elemental/Bubble2.wav"),
    // A hand in someone's pocket.
    ("Rustle", "Sounds/Elemental/Grass.wav"),
];

/// The names [`SFX`] gives scripts.
pub fn sounds() -> Vec<String> {
    SFX.iter().map(|(name, _)| name.to_lowercase()).collect()
}

/// What goes where a command takes something, for an editor's completion,
/// see [`arg`].
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Arg {
    Command,
    Emote,
    Item,
    Flag,
    Character,
    Monster,
    Skill,
    Sound,
    Music,
    Card,
    Song,
    /// What kind of item, for `(kind …)`.
    Kind,
    /// What `(get item …)` gets.
    Property,
}

/// What `(get item property)` gets, each with what it is.
pub const PROPERTIES: [(&str, &str); 3] = [
    ("price", "what shops ask for it"),
    ("grows", "the item that grows of it, a seed"),
    ("yield", "how many grow of it"),
];

/// What argument `n` (from 0) of command `head` is; with no head yet, what
/// starts a list inside one headed `parent`, like `pick-item`'s arms. Kept
/// by the compiler, and checked against it by its tests.
pub fn arg(head: Option<&str>, n: usize, parent: Option<&str>) -> Option<Arg> {
    let Some(head) = head else {
        return Some(match parent {
            Some("pick-item" | "take-items" | "cook" | "shop" | "shop-scales" | "steals") => {
                Arg::Item
            }
            Some("take-spell") => Arg::Skill,
            _ => Arg::Command,
        });
    };
    Some(match (head, n) {
        (
            "take" | "has" | "worn" | "picked" | "drop" | "steal" | "use" | "count" | "get"
            | "describe" | "ask-item",
            0,
        )
        | ("give" | "give-unknown", _)
        | ("set", 1) => Arg::Item,
        // A place's point, after the map.
        ("set", 2..) => return None,
        ("get", 1) => Arg::Property,
        ("kind", 0) => Arg::Kind,
        ("shop" | "shop-scales" | "pick-item" | "take-items" | "cook", _) => Arg::Item,
        (
            "set" | "clear" | "tomorrow" | "when" | "unless" | "if" | "not" | "and" | "or" | "flag"
            | "expect" | "until" | "free" | "off" | "<" | "<=" | ">" | ">=" | "=" | "+" | "-" | "*"
            | "/" | "%",
            _,
        ) => Arg::Flag,
        ("once" | "lesson", 0) => Arg::Flag,
        ("join" | "leave" | "in-party" | "turn-to" | "learn-limit", 0) | ("emote" | "offer", 1) => {
            Arg::Character
        }
        ("emote", 0) => Arg::Emote,
        ("fight", 1) | ("summon" | "become" | "hurt" | "point", 0) | ("offer", 2) => Arg::Monster,
        ("cast" | "can-cast" | "skill", 0) => Arg::Skill,
        ("sound", 0) => Arg::Sound,
        ("music", 0) => Arg::Music,
        ("teach-song" | "knows-song", 0) => Arg::Song,
        ("errand", 2) => Arg::Item,
        ("deck", _) => Arg::Card,
        _ => return None,
    })
}

/// What scripts can name, to check names and number them.
#[derive(Debug, Default, Clone, Copy)]
pub struct Defs<'a> {
    pub items: &'a [Item],
    /// For `(cast …)`.
    pub skills: &'a [Skill],
    pub cards: &'a [Card],
    pub characters: &'a [Character],
    /// Sound effects, as `(sound name)` names them.
    pub sounds: &'a [String],
    /// For `(teach-song …)` and `(on song …)`.
    pub songs: &'a [Song],
    pub monsters: &'a [Monster],
    /// Names for `{id}` in text, from `consts.lisp`.
    pub consts: &'a [(String, String)],
    /// Where `(include "file")` finds files.
    pub dir: Option<&'a std::path::Path>,
    /// The object on a map it's the script of, if it's one's.
    pub object: Option<&'a Object>,
}

/// An object on a map, to its script.
#[derive(Debug, Default, Clone)]
pub struct Object {
    /// Its map and number, `village:45`, for its `self:name`s; empty for any
    /// of those using a file, in an editor.
    pub id: String,
    /// Its properties, as text, for `prop:name`.
    pub props: Vec<(String, String)>,
}

impl Object {
    /// What `self:name` is among all the game's: `self:village:45:name`.
    pub fn own(&self, name: &str) -> String {
        match self.id.as_str() {
            "" => format!("{SELF}{name}"),
            id => format!("{SELF}{id}:{name}"),
        }
    }
}

/// Names written into text as `{id}`, from `(const id "text")` forms.
pub fn consts(src: &str) -> Result<Vec<(String, String)>, String> {
    let forms = read(src)?;
    if let Some(other) = forms.iter().find(|e| !is_const(e)) {
        let line = form(other).map_or(Pos::default(), |(_, _, line)| line);
        return Err(format!("line {line}: expected (const id \"text\")"));
    }
    local_consts(&forms)
}

/// Whether `expr` is a `(const …)` form.
pub(crate) fn is_const(expr: &Expr) -> bool {
    form(expr).is_ok_and(|(head, _, _)| head == "const")
}

/// The names `(const id "text")` forms among `forms` give, for `{id}` in
/// text: `consts.lisp`'s, or a script file's own, for its text and tests.
pub fn local_consts(forms: &[Expr]) -> Result<Vec<(String, String)>, String> {
    let mut list: Vec<(String, String)> = Vec::new();
    for expr in forms.iter().filter(|e| is_const(e)) {
        let (_, args, line) = form(expr)?;
        let [id, text] = args else {
            return Err(format!("line {line}: expected (const id \"text\")"));
        };
        let id = symbol(id)?;
        if list.iter().any(|(n, _)| n == id) {
            return Err(format!("line {line}: {id} twice"));
        }
        list.push((id.to_owned(), ascii(string(text)?, line)?.to_owned()));
    }
    Ok(list)
}

/// The character `{icon id}` in text is written as: a button's key, by its
/// name in [`BUTTONS`], an item's icon, or a tile, as scrolls are written in.
pub(crate) fn picture(id: &str, items: &[Item]) -> Option<String> {
    let id = id.strip_prefix("icon ")?;
    let button = || BUTTONS.iter().position(|&b| b == id).map(Picture::Button);
    let item = || items.iter().position(|i| i.id == id).map(Picture::Item);
    let tile = || Tile::named(id).map(Picture::Tile);
    Some(button().or_else(item).or_else(tile)?.char().into())
}

/// What `{highlight …}` in text starts with.
const LIT: &str = "highlight ";

/// `text` with each `{id}` written out as `find` names it; one it doesn't
/// name is an error. In `{highlight …}` there may be more of them.
pub(crate) fn fill(
    text: &str,
    line: Pos,
    find: impl Fn(&str) -> Option<String> + Copy,
) -> Result<String, String> {
    let mut out = String::new();
    let mut rest = text;
    while let Some(open) = rest.find('{') {
        // To the brace that closes this one.
        let mut depth = 0;
        let close = rest[open..].find(|c| {
            depth += i32::from(c == '{') - i32::from(c == '}');
            depth == 0
        });
        let Some(close) = close else {
            return Err(format!("line {line}: a {{ without a }}"));
        };
        let id = &rest[open + 1..open + close];
        out += &rest[..open];
        if let Some(lit) = id.strip_prefix(LIT) {
            if lit.trim().is_empty() || lit.contains(&format!("{{{LIT}")) {
                return Err(format!(
                    "line {line}: expected {{highlight text}}, not one in another"
                ));
            }
            out.push(HIGHLIGHT[0]);
            out += &fill(lit, line, find)?;
            out.push(HIGHLIGHT[1]);
        } else {
            let name = find(id).ok_or(format!("line {line}: unknown name {{{id}}}"))?;
            out += &name;
        }
        rest = &rest[open + close + 1..];
    }
    out += rest;
    Ok(out)
}

/// The `(const id "text")` of the script `src`, in `dir`, and of what it
/// includes: one script, its tests in a file included at the bottom
/// naming the consts at its top.
pub(crate) fn script_consts(
    src: &str,
    dir: Option<&std::path::Path>,
    depth: usize,
) -> Result<Vec<(String, String)>, String> {
    let forms = read(src)?;
    let mut consts = local_consts(&forms)?;
    let includes = forms.iter().filter_map(|e| match form(e) {
        Ok(("include", [file], _)) => string(file).ok(),
        _ => None,
    });
    for file in includes {
        // The compiler says what's wrong with an include.
        let (Some(dir), true) = (dir, depth < 4) else {
            continue;
        };
        let Ok(src) = std::fs::read_to_string(dir.join(file)) else {
            continue;
        };
        let theirs =
            script_consts(&src, Some(dir), depth + 1).map_err(|e| format!("{file}: {e}"))?;
        for (id, text) in theirs {
            if consts.iter().any(|(n, _)| *n == id) {
                return Err(format!("{file}: {id} twice"));
            }
            consts.push((id, text));
        }
    }
    Ok(consts)
}

/// The names for `{id}` in a script's text, from its `consts`: its own
/// `(const …)` (their text may name the rest), `consts.lisp`'s, with pictures
/// in them, and the characters'.
pub fn names(consts: Vec<(String, String)>, defs: Defs) -> Result<Vec<(String, String)>, String> {
    let mut globals: Vec<(String, String)> = Vec::new();
    for (id, text) in defs.consts {
        let text = fill(text, Pos::default(), |id| picture(id, defs.items))?;
        globals.push((id.clone(), text));
    }
    globals.extend((defs.characters.iter()).map(|c| (c.id.clone(), c.name.clone())));
    let mut names = Vec::new();
    for (id, text) in consts {
        let find = |id: &str| {
            globals
                .iter()
                .find(|(n, _)| n == id)
                .map(|(_, t)| t.clone())
                .or_else(|| picture(id, defs.items))
        };
        names.push((id, fill(&text, Pos::default(), find)?));
    }
    names.extend(globals);
    Ok(names)
}

/// `expr` with `{id}` in its text written out as `names` has it, `{icon id}`
/// as the picture it is, and `{highlight …}`.
pub fn fill_all(expr: &Expr, names: &[(String, String)], items: &[Item]) -> Result<Expr, String> {
    let find = |id: &str| {
        let name = names.iter().find(|(n, _)| n == id);
        name.map(|(_, t)| t.clone()).or_else(|| picture(id, items))
    };
    Ok(match expr {
        Expr::Str(text, line) => Expr::Str(fill(text, *line, find)?, *line),
        Expr::List(list, line) => Expr::List(
            list.iter()
                .map(|e| fill_all(e, names, items))
                .collect::<Result<_, _>>()?,
            *line,
        ),
        other => other.clone(),
    })
}

/// The bubbles of `(emote …)`, in the order of the asset pack's
/// `Ui/Emote/emote1.png` to `emote30.png`.
pub const EMOTES: [&str; 30] = [
    "gasp",
    "nervous",
    "dizzy",
    "angry",
    "blank",
    "grin",
    "suspicious",
    "wink",
    "smug",
    "annoyed",
    "smile",
    "worried",
    "sad",
    "bored",
    "scared",
    "crying",
    "upset",
    "content",
    "frustrated",
    "dots",
    "alert",
    "alarm",
    "question",
    "figure",
    "puzzled",
    "heartbreak",
    "love",
    "sleepy",
    "star",
    "cross",
];
