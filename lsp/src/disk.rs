//! The game's files as they are on the disk, each read once and kept a
//! while. What's wrong in a script can be in any of them, so all are gone
//! through at each pause in the typing; asking the disk again each time
//! took seconds, above all on Windows.

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Component, Path, PathBuf};
use std::time::{Duration, Instant};

/// How long they're kept, for editors that don't say what changed on disk.
const KEPT: Duration = Duration::from_secs(10);

#[derive(Default)]
struct Kept {
    since: Option<Instant>,
    texts: HashMap<PathBuf, Option<String>>,
    /// The scripts and maps under a folder, see [`scripts`].
    lists: HashMap<PathBuf, Vec<PathBuf>>,
}

thread_local! {
    static DISK: RefCell<Kept> = RefCell::default();
}

/// Reads them anew from here on: something changed.
pub fn forget() {
    DISK.with_borrow_mut(|disk| *disk = Kept::default());
}

/// The same once they've been kept long enough. Called between requests, so
/// that one sees the files as they were all through.
pub fn refresh() {
    DISK.with_borrow_mut(|disk| {
        if disk.since.is_none_or(|since| since.elapsed() > KEPT) {
            *disk = Kept {
                since: Some(Instant::now()),
                ..Kept::default()
            };
        }
    });
}

/// The text of the file at `path`, if there is one.
pub fn read(path: &Path) -> Option<String> {
    DISK.with_borrow_mut(|disk| {
        if let Some(kept) = disk.texts.get(path) {
            return kept.clone();
        }
        let text = std::fs::read_to_string(path).ok().map(unix);
        disk.texts.insert(path.to_path_buf(), text.clone());
        text
    })
}

/// `text` with lines ending as they do everywhere but on Windows: names and
/// lines are looked for that way.
pub fn unix(text: String) -> String {
    match text.contains('\r') {
        true => text.replace("\r\n", "\n"),
        false => text,
    }
}

/// The game's scripts and maps, all `.lisp` and `.tmx` files under `root`,
/// sorted; not those of its Rust tests, in `src`.
pub fn scripts(root: &Path) -> Vec<PathBuf> {
    DISK.with_borrow_mut(|disk| {
        let list = disk.lists.entry(root.to_path_buf());
        list.or_insert_with(|| list_scripts(root)).clone()
    })
}

fn list_scripts(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                if !path.ends_with("assets") && !path.ends_with("src") {
                    stack.push(path);
                }
            } else if matches!(
                path.extension().and_then(|e| e.to_str()),
                Some("lisp" | "tmx")
            ) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// `path` without the `.` and `..` in it, so the same file has the same
/// path however it's been named. By the letters alone: the disk would know
/// links too, but there are none, and asking it is slow.
pub fn clean(path: &Path) -> PathBuf {
    let mut clean = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if clean.file_name().is_some() => {
                clean.pop();
            }
            part => clean.push(part),
        }
    }
    clean
}

/// Whether `a` and `b` are the same file.
pub fn same(a: &Path, b: &Path) -> bool {
    a == b || clean(a) == clean(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_named_differently() {
        let clean = |path: &str| clean(Path::new(path));
        assert_eq!(
            clean("/game/maps/shio/../frog.lisp"),
            Path::new("/game/maps/frog.lisp")
        );
        assert_eq!(clean("./a/./b"), Path::new("a/b"));
        assert_eq!(clean("../a"), Path::new("../a"), "nothing to go up from");
        assert!(same(Path::new("/a/b/../c"), Path::new("/a/c")));
    }

    /// Lines from Windows are like any other, and a file read stays as it
    /// was till it's forgotten.
    #[test]
    fn kept_till_forgotten() {
        let path = std::env::temp_dir().join(format!("script-lsp-{}.lisp", std::process::id()));
        std::fs::write(&path, "(on event go\r\n  (wait 1))\r\n").unwrap();
        assert_eq!(read(&path).unwrap(), "(on event go\n  (wait 1))\n");
        std::fs::write(&path, "new").unwrap();
        assert!(read(&path).unwrap().starts_with("(on"));
        forget();
        assert_eq!(read(&path).unwrap(), "new");
        std::fs::remove_file(&path).unwrap();
    }
}
