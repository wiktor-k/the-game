//! What properties maps, and each kind of object on them, may have. A slip,
//! `unles` for `unless`, would do nothing, and nobody would know.

/// A map's.
pub const MAP: &[&str] = &[
    "name",
    "music",
    "music-volume",
    "forage",
    "exit",
    "leaves",
    "clouds",
    "rain",
    "snow",
    "far",
    "overworld",
    "as",
    "announced",
    "faded",
    "dark",
    "lit",
    "grown",
    "init",
];

/// An NPC's, a thing's with a script, a monster's; and what its script reads
/// as `prop:name`.
pub const NPC: &[&str] = &[
    "sprite",
    "animal",
    "monster",
    "icon",
    "script",
    "routine",
    "facing",
    "level",
    "flat",
    "frozen",
    "tall",
    "push",
    "defeated",
    "reach",
    "ambush",
    "brave",
    "random",
    "when",
    "unless",
    "away",
    "secret",
    "reflection",
    "twinkle",
    "glows",
];

/// A chest's, or a thing's with something in it.
pub const CHEST: &[&str] = &[
    "chest", "contains", "count", "say", "then", "code", "open", "tall", "level", "when", "unless",
    "away", "secret", "monster", "twinkle",
];

/// A garden square's.
pub const PLOT: &[&str] = &["plot", "then", "when", "unless", "away", "secret"];

/// A sign's.
pub const SIGN: &[&str] = &["sign", "when", "unless", "away", "secret"];

/// A warp's.
pub const WARP: &[&str] = &["map", "to", "secret"];

/// That `props` are all among `known`, or `more`.
pub fn check(props: &tiled::Properties, known: &[&str], more: &[String]) -> Result<(), String> {
    let mut names: Vec<&String> = props.keys().collect();
    names.sort();
    let odd =
        (names.into_iter()).find(|name| !known.contains(&name.as_str()) && !more.contains(name));
    match (odd, known) {
        (None, _) => Ok(()),
        (Some(name), []) => Err(format!("property {name} does nothing here, nor any other")),
        (Some(name), _) => Err(format!(
            "property {name} does nothing here, only {}",
            known.join(", ")
        )),
    }
}
