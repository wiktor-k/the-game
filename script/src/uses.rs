//! Where scripts name flags, and the `here:` names that hold something: one
//! that's asked about and never set is a slip, or a story still to be
//! written. Only `game/build.rs` sees them all, with the maps' own.

use std::collections::BTreeSet;

use crate::{
    items::COOKED,
    ops::{Script, TOMORROW},
    read::Pos,
    songs::SONG_FLAG,
};

/// What a script does with a flag or name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Does {
    /// Sets it, now or tomorrow.
    Sets,
    /// Asks whether it's set, or what it holds.
    Asks,
    /// Only names it: clears it, or it's a test.
    Names,
}

/// One place a script names a flag. A monster's own, `self:`, isn't one of
/// these: the compiler sees all there is of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub name: String,
    pub does: Does,
    /// The included file it's in; empty for the script's own.
    pub file: String,
    pub at: Pos,
}

impl std::fmt::Display for Use {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        if !self.file.is_empty() {
            write!(f, "{}: ", self.file)?;
        }
        write!(f, "line {}", self.at)
    }
}

/// Everything done with flags and names in all of the game.
#[derive(Debug, Default)]
pub struct Uses(BTreeSet<(String, Does, String)>);

/// Flags and names, each with a place where it's named.
pub type Named<'a> = Vec<(&'a str, &'a str)>;

impl Uses {
    /// Notes that `place` does this with `name`.
    pub fn add(&mut self, name: &str, does: Does, place: String) {
        self.0.insert((name.to_owned(), does, place));
    }

    /// Notes what `script`, which `file` names, does.
    pub fn note(&mut self, file: &str, script: &Script) {
        for used in &script.uses {
            self.add(&used.name, used.does, format!("{file}: {used}"));
        }
    }

    /// Those named that nothing sets, wherever they are.
    pub fn unset(&self) -> Named<'_> {
        let set = self.names(Does::Sets);
        // A night's sleep sets what's for tomorrow.
        let set = |name: &str| set.contains(name) || set.contains(&*format!("{TOMORROW}{name}"));
        self.places(|name, _| !set(name))
    }

    /// Those set that nothing asks about, wherever they are: not songs, the
    /// player's to play.
    pub fn unread(&self) -> Named<'_> {
        let asked: BTreeSet<&str> = self.names(Does::Asks).into_iter().map(day).collect();
        self.places(|name, does| {
            does == Does::Sets && !asked.contains(day(name)) && !name.starts_with(SONG_FLAG)
        })
    }

    /// The names some place does this with.
    fn names(&self, does: Does) -> BTreeSet<&str> {
        let those = self.0.iter().filter(|(_, d, _)| *d == does);
        those.map(|(name, ..)| name.as_str()).collect()
    }

    /// The places that do what `is` says with a name, not the game's own.
    fn places(&self, is: impl Fn(&str, Does) -> bool) -> Named<'_> {
        (self.0.iter())
            .filter(|(name, does, _)| !kept(day(name)) && is(name, *does))
            .map(|(name, _, place)| (name.as_str(), place.as_str()))
            .collect()
    }
}

/// The flag a night's sleep sets for `name`, if that's one for tomorrow.
fn day(name: &str) -> &str {
    name.strip_prefix(TOMORROW).unwrap_or(name)
}

/// Whether the game sets `flag` by itself, and minds it: rainy days',
/// chests', catches', the garden's, places been to, dishes cooked.
pub fn kept(flag: &str) -> bool {
    let prefixes = ["chest:", "catch:", "plot:", "visited:", COOKED];
    flag == "raining" || prefixes.iter().any(|p| flag.starts_with(p))
}

/// What `world.lisp` allows of the findings about the whole game, by their
/// keys: `(allow key)`, one a line.
pub fn allowed(src: &str) -> Vec<String> {
    src.lines()
        .filter_map(|line| line.trim().strip_prefix("(allow ")?.strip_suffix(')'))
        .map(|key| key.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Defs, Flags, compile};

    /// What's loose in these scripts together: never set, never asked about.
    fn loose(scripts: &[&str]) -> [Vec<String>; 2] {
        let (mut uses, mut flags) = (Uses::default(), Flags::default());
        for (n, src) in scripts.iter().enumerate() {
            let script = compile(src, &mut flags, Defs::default()).unwrap();
            uses.note(&format!("{n}.lisp"), &script);
        }
        [uses.unset(), uses.unread()].map(|found| {
            let texts = found.iter().map(|(name, place)| format!("{place}: {name}"));
            texts.collect()
        })
    }

    /// A slip in a name is found from both ends, and what one script sets
    /// is there for another.
    #[test]
    fn slips_are_found() {
        let none: [Vec<String>; 2] = Default::default();
        let sets = "(on interact (set met))";
        assert_eq!(loose(&[sets, "(on touch (when met (hide)))"]), none);
        let [unset, unread] = loose(&[sets, "(on touch\n  (when mett (hide)))"]);
        assert_eq!(unset, ["1.lisp: line 2:9: mett"]);
        assert_eq!(unread, ["0.lisp: line 1:19: met"]);
        // Clearing isn't asking, nor setting.
        let [unset, unread] = loose(&["(on interact (set met) (clear mett))"]);
        assert_eq!((unset.len(), unread.len()), (1, 1));
        // (once …) does both.
        assert_eq!(loose(&["(on interact (once met (hide)))"]), none);
    }

    /// Names holding numbers count as flags do; what's set for tomorrow is
    /// set, and asked about either day; the game's own are its own.
    #[test]
    fn numbers_and_tomorrow() {
        let none: [Vec<String>; 2] = Default::default();
        let counts = "(on start (set here:n 1) (when (> here:n 1) (hide)))";
        assert_eq!(loose(&[counts]), none);
        let [unset, unread] = loose(&["(on start (set here:n 1) (when (> here:m 1) (hide)))"]);
        assert_eq!(unset, ["0.lisp: line 1:35: here:m"]);
        assert_eq!(unread, ["0.lisp: line 1:16: here:n"]);
        for asks in ["egg", "tomorrow:egg"] {
            let src = format!("(on interact (unless {asks} (tomorrow egg)))");
            assert_eq!(loose(&[&src]), none, "{asks}");
        }
        let [unset, _] = loose(&["(on interact (set egg) (when tomorrow:egg (hide)))"]);
        assert_eq!(
            unset,
            ["0.lisp: line 1:30: tomorrow:egg"],
            "never for tomorrow"
        );
        assert_eq!(loose(&["(on start (when raining (hide)))"]), none);
    }

    /// Tests set and expect what the game does: they don't make up for it.
    #[test]
    fn tests_only_name() {
        let src = "(test \"a\"\n  (set met)\n  (expect mett))";
        let test = &crate::tests(src, None, Defs::default()).unwrap()[0];
        let script = test
            .compile(&mut Flags::default(), Defs::default())
            .unwrap();
        let uses: Vec<_> = (script.uses.iter())
            .map(|u| (u.name.as_str(), u.does, u.at.line))
            .collect();
        assert_eq!(uses, [("met", Does::Names, 2), ("mett", Does::Names, 3)]);
    }

    #[test]
    fn what_is_allowed() {
        let src = "; (allow a b)\n(allow unset  met) \n";
        assert_eq!(allowed(src), ["unset met"]);
    }
}
