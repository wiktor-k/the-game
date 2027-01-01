//! Names a script uses that only other files know, so its compiler can't
//! tell: maps, the points, lines and people on them, music, favours, and
//! events, which one script triggers and another acts on.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use script::{Expr, Pos};

use crate::{complete, disk, includes, symbol, text_of};

/// A name nothing elsewhere has.
pub struct Unknown {
    pub at: Pos,
    pub what: String,
    /// The game doesn't build with it; else it just does nothing.
    pub breaks: bool,
    /// What it could have been.
    pub known: BTreeSet<String>,
}

/// The game's scripts and maps as they stand, open ones as edited.
struct Files<'a> {
    root: &'a Path,
    all: Vec<(PathBuf, String)>,
    /// What's been looked for in them, see [`Files::once`].
    found: RefCell<HashMap<&'static str, BTreeSet<String>>>,
}

impl Files<'_> {
    fn of(&self, extension: &str) -> impl Iterator<Item = &(PathBuf, String)> {
        (self.all.iter()).filter(move |(p, _)| p.extension().is_some_and(|e| e == extension))
    }

    /// What `look` finds, looked for once under the name `what`.
    fn once(&self, what: &'static str, look: impl Fn() -> BTreeSet<String>) -> BTreeSet<String> {
        let mut found = self.found.borrow_mut();
        found.entry(what).or_insert_with(look).clone()
    }

    /// The names after `head`, like `(trigger `, anywhere; for `prop:name`,
    /// what the maps' objects have as their `name`.
    fn after(&self, head: &'static str) -> BTreeSet<String> {
        self.once(head, || self.names_after(head))
    }

    fn names_after(&self, head: &str) -> BTreeSet<String> {
        (self.of("lisp").chain(self.of("tmx")))
            .flat_map(|(_, src)| {
                let names = src.split(head).skip(1);
                names.filter_map(|rest| rest.split([' ', ')', '\n']).next())
            })
            .flat_map(|name| match name.strip_prefix("prop:") {
                Some(property) => self.values(property),
                None => vec![name.to_owned()],
            })
            .collect()
    }

    /// What the maps' objects have as their property `name`.
    fn values(&self, name: &str) -> Vec<String> {
        (self.of("tmx"))
            .flat_map(|(_, src)| complete::objects(src))
            .flatten()
            .filter_map(|(its, value)| (its == name).then_some(value))
            .collect()
    }

    /// The names of what's on map `id`; `None` without such a map.
    fn on_map(&self, id: &str) -> Option<BTreeSet<String>> {
        let named = |(p, _): &&(PathBuf, String)| p.file_stem().is_some_and(|s| s == id);
        self.of("tmx").find(named).map(|(_, src)| objects(src))
    }

    /// The names of what's on the maps the script at `path` runs on, or one
    /// including it; none if it's on no map.
    fn around(&self, path: &Path) -> BTreeSet<String> {
        let folder = |path: &Path| path.parent().unwrap_or(self.root).to_path_buf();
        let mut scripts = vec![disk::clean(path)];
        let mut next = 0;
        while let Some(script) = scripts.get(next).cloned() {
            next += 1;
            let including = self.of("lisp").filter(|(p, src)| {
                includes(src).any(|file| disk::clean(&folder(p).join(file)) == script)
            });
            for p in including.map(|(p, _)| disk::clean(p)).collect::<Vec<_>>() {
                if !scripts.contains(&p) {
                    scripts.push(p);
                }
            }
        }
        (self.of("tmx"))
            .filter(|(map, src)| {
                let used = complete::script_files(&folder(map), src);
                used.iter().any(|file| scripts.contains(file))
            })
            .flat_map(|(_, src)| objects(src))
            .collect()
    }
}

/// The names of the objects on the map `src`.
fn objects(src: &str) -> BTreeSet<String> {
    (src.split("<object ").skip(1))
        .filter_map(|object| object.split('>').next())
        .filter_map(|tag| complete::attribute(tag, "name"))
        .collect()
}

/// What `src`, the script at `path`, names that isn't there.
pub fn unknown(
    root: &Path,
    path: &Path,
    src: &str,
    open: &HashMap<PathBuf, String>,
) -> Vec<Unknown> {
    let files = Files {
        root,
        all: (disk::scripts(root).into_iter())
            .filter_map(|p| text_of(&p, open).map(|text| (p, text)))
            .collect(),
        found: RefCell::default(),
    };
    let mut found = Vec::new();
    for form in script::read(src).unwrap_or_default() {
        look(&form, path, &files, &mut found);
    }
    found
}

/// Looks at `expr` and all in it.
fn look(expr: &Expr, path: &Path, files: &Files, found: &mut Vec<Unknown>) {
    let Expr::List(list, _) = expr else {
        return;
    };
    let mut miss = |at: &Expr, what: String, breaks: bool, known: BTreeSet<String>| {
        found.push(Unknown {
            at: at.pos(),
            what,
            breaks,
            known,
        });
    };
    let word = |n: usize| symbol(list.get(n)).filter(|w| !w.contains([':', '{']));
    // A place after the name that holds it, in `(set spot:pier …)` too.
    let spot = symbol(list.get(1)).is_some_and(|w| w.starts_with(script::SPOT));
    let (head, n) = match spot {
        true => ("warp", 2),
        false => (word(0).unwrap_or(""), 1),
    };
    match (head, word(n), word(n + 1)) {
        ("warp" | "wake", Some(map), Some(point)) => match files.on_map(map) {
            None => {
                let maps = files.of("tmx");
                let ids = maps.filter_map(|(p, _)| Some(p.file_stem()?.to_str()?.to_owned()));
                miss(&list[n], format!("no map {map}"), true, ids.collect());
            }
            Some(names) if !names.contains(point) => {
                miss(
                    &list[n + 1],
                    format!("{map} has no point {point}"),
                    true,
                    names,
                );
            }
            Some(_) => {}
        },
        (
            head @ ("lead" | "walk-to" | "run-to" | "spark" | "camera" | "ride" | "with"),
            Some(name),
            _,
        ) if name != "party" && (head, name) != ("ride", "off") => {
            let names = files.once("around", || files.around(path));
            if !names.is_empty() && !names.contains(name) {
                let what = format!("nothing on its map is called {name}");
                miss(&list[1], what, !matches!(head, "camera" | "ride"), names);
            }
        }
        ("done", Some(id), _) => {
            let known = files.after("(errand ");
            if !known.contains(id) {
                let what = format!("no favour {id}: no (errand {id} …) anywhere");
                miss(&list[1], what, true, known);
            }
        }
        ("trigger", Some(event), _) => {
            let known = files.after("(on event ");
            if !known.contains(event) {
                let what = format!("nobody acts on {event}: no (on event {event} …) anywhere");
                miss(&list[1], what, false, known);
            }
        }
        // The start screen's are the game's, and the last monster beaten.
        ("on", Some("event"), Some(event))
            if !path.ends_with("start.lisp")
                && ![script::CLEARED, script::VISIT].contains(&event) =>
        {
            let known = files.after("(trigger ");
            if !known.contains(event) {
                let what = format!("{event} never happens: no (trigger {event}) anywhere");
                miss(&list[2], what, false, known);
            }
        }
        _ => {}
    }
    if let [head, Expr::Str(track, _), ..] = list.as_slice()
        && symbol(Some(head)) == Some("music")
    {
        let known: BTreeSet<String> = complete::music(files.root).into_iter().collect();
        if !known.is_empty() && !known.contains(track) {
            miss(&list[1], format!("no music \"{track}\""), true, known);
        }
    }
    for e in list {
        look(e, path, files, found);
    }
}
