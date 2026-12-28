//! Flags, and `here:` names holding something, that are asked about and
//! never set, or set and never asked about, in any script or map.

use super::*;

/// What's allowed of what's found, here and by the world check.
pub const WORLD: &str = "world.lisp";

/// Fails on a flag nothing sets: a typo, or a story still to be written, for
/// `world.lisp` to allow. One nothing asks about is a warning, until the
/// game's built for release. Then the code, for the world check: what's
/// allowed, and what was found, allowed or not.
pub fn code(ctx: &Context) -> String {
    let src = fs::read_to_string(WORLD).unwrap_or_else(|e| panic!("{WORLD}: {e}"));
    let allowed = script::allowed(&src);
    let mut keys = std::collections::BTreeMap::new();
    let mut say = |found: script::Named, what: &str, why: &str| -> Vec<String> {
        let mut said = Vec::new();
        for (name, place) in found {
            let key = format!("{what} {name}");
            if !allowed.contains(&key) {
                said.push(format!("{place}: {name} {why}"));
            }
            keys.insert(key, format!("flag {name} {why}"));
        }
        said
    };
    let mut wrong = say(ctx.uses.unset(), "unset", "is never set");
    let unread = "is set, and nothing asks about it";
    let mut unread = say(ctx.uses.unread(), "unread", unread);
    unread.extend(ctx.unread.iter().cloned());
    if env::var("PROFILE").is_ok_and(|profile| profile == "release") {
        wrong.append(&mut unread);
    }
    for text in unread {
        println!("cargo:warning={text}");
    }
    if !wrong.is_empty() {
        panic!(
            "a typo, or for {WORLD} to allow, (allow unset name) or (allow unread name):\n{}",
            wrong.join("\n")
        );
    }
    let keys: Vec<(String, String)> = keys.into_iter().collect();
    format!(
        "/// What `world.lisp` allows.\n\
         #[cfg(test)]\npub static ALLOWED: &[&str] = &{allowed:?};\n\
         /// Flags never set, or never asked about: keys for `world.lisp`, and what's wrong.\n\
         #[cfg(test)]\npub static LOOSE_FLAGS: &[(&str, &str)] = &{keys:?};\n"
    )
}
