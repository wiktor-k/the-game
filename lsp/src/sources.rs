//! Which version of the scripts' language this server was built with, to
//! tell when the repository has gone on since: what's new there would be
//! errors here. Used by `build.rs` too.

use std::path::{Path, PathBuf};

/// A number made from the sources of the language and the server in the
/// repository at `root`, `None` if they aren't there: another for any
/// change in them (FNV-1a).
pub fn version(root: &Path) -> Option<u64> {
    let mut files = Vec::new();
    for dir in ["script/src", "lsp/src"] {
        list(&root.join(dir), &mut files)?;
    }
    files.sort();
    let mut hash = 0xcbf2_9ce4_8422_2325;
    for file in files {
        for byte in std::fs::read(file).ok()? {
            hash = (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3);
        }
    }
    Some(hash)
}

/// The files in `dir` and the folders in it.
fn list(dir: &Path, files: &mut Vec<PathBuf>) -> Option<()> {
    for entry in std::fs::read_dir(dir).ok()?.flatten() {
        let path = entry.path();
        match path.is_dir() {
            true => list(&path, files)?,
            false => files.push(path),
        }
    }
    Some(())
}
