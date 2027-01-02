//! What scripts name on the maps, numbered as their commands have it, and
//! the start screen.

use super::*;

/// The start screen: a map of its own, nothing on it but its script; and
/// where a game begins.
pub fn start_screen(ctx: &mut Context) -> String {
    let mut code = String::new();
    let start = data(START_SCRIPT, |src| ctx.compile(src, Some(Path::new(""))));
    ctx.note(START_SCRIPT, &start);
    let section = |event: &str| {
        let pc = start
            .events
            .iter()
            .find(|(e, _)| e == event)
            .map(|&(_, pc)| pc);
        pc.unwrap_or_else(|| panic!("{START_SCRIPT}: no (on event {event} …)"))
    };
    section("credits");
    // Where a game begins: where new-game's wake takes the leader.
    let begins = (start.ops[section("new-game")..].iter())
        .take_while(|op| **op != script::Op::End)
        .find_map(|op| match *op {
            script::Op::WakeAt(n) => match &start.names[usize::from(n)] {
                script::Name::Place { map, point } => Some((map.clone(), point.clone())),
                _ => None,
            },
            _ => None,
        })
        .unwrap_or_else(|| {
            panic!(
                "{START_SCRIPT}: (on event new-game …) needs (wake map point), where a game begins"
            )
        });
    writeln!(
        code,
        "/// The start screen's map: nothing on it but its script, `{START_SCRIPT}`'s.\n\
         pub static TITLE: MapData = MapData {{ width: 1, height: 1, \
         levels: &[Level {{ layers: &[&[0]], collision: &[0], ground: 0, shade: &[] }}], gates: &[], above: &[], clear: 0, zones: &[], \
         fishing: &[], lying: &[], forage: &[], ambients: &[], flowing: &[], winds: &[], plates: &[], hints: &[], ice: &[], gaps: &[], mirrors: &[], warps: &[], npcs: &[{}], birds: &[], \
         leaves: 0, clouds: 0, rain: false, snow: false, far: false, overworld: false, played_as: None, faded: false, announced: false, dark: 0, patches: &[], stands: &[], lit: None, torches: &[], grown: false, music: None, music_volume: 255, \
         exit: None, id: \"\", name: \"\" }};",
        hidden_npc(":start", &start, ctx)
    )
    .unwrap();
    let new_game = ctx.warps.iter().position(|w| *w == begins).unwrap();
    writeln!(
        code,
        "/// Where a game begins, in `SCRIPT_WARPS`: where the start screen's\n\
         /// new-game wakes the leader. For tests and the world check.\n\
         #[cfg(test)]\npub const NEW_GAME: usize = {new_game};"
    )
    .unwrap();
    code
}

/// The waters to fish in by name, `WATERS`, for the Fishing Log.
pub fn waters(ctx: &Context) -> String {
    let waters: Vec<String> = (ctx.waters.iter())
        .map(|w| {
            format!(
                "WaterDef {{ name: {:?}, kinds: &{:?}, dark: {} }}",
                w.name, w.kinds, w.dark
            )
        })
        .collect();
    let count = waters.len();
    format!(
        "pub static WATERS: [WaterDef; {count}] = [{}];\n",
        waters.join(", ")
    )
}

/// What items with a script do used from the menu, `ITEM_SCRIPTS`, each as
/// of someone nobody sees, by the item's number.
pub fn item_scripts(ctx: &mut Context) -> String {
    let mut code = String::from("pub static ITEM_SCRIPTS: &[(u16, NpcDef)] = &[\n");
    for (n, item) in ctx.items.clone().iter().enumerate() {
        let defs = script::Defs {
            items: &ctx.items,
            skills: &ctx.skills,
            cards: &ctx.cards,
            characters: &ctx.characters,
            sounds: &ctx.sounds,
            songs: &ctx.songs,
            monsters: &ctx.monsters,
            consts: &ctx.consts,
            dir: None,
            object: None,
        };
        let script = script::item_script(item, &mut ctx.flags, defs);
        let script = script.unwrap_or_else(|e| panic!("items.lisp: {}: {e}", item.id));
        if let Some(script) = script {
            ctx.note(&format!("items.lisp: {}", item.id), &script);
            writeln!(code, "    ({n}, {}),", hidden_npc(":item", &script, ctx)).unwrap();
        }
    }
    code += "];\n";
    code
}

/// Where scripts' `(warp map point)` go.
pub fn warps(ctx: &Context, maps: &[MapParts]) -> String {
    let mut code = String::new();
    let warps: Vec<String> = ctx
        .warps
        .iter()
        .map(|(map, point)| {
            warp_code((0, 0, 0, 0), map, point, maps)
                .unwrap_or_else(|e| panic!("a script's (warp {map} {point}): {e}"))
        })
        .collect();
    writeln!(
        code,
        "pub static SCRIPT_WARPS: &[Warp] = &[{}];",
        warps.join(", ")
    )
    .unwrap();
    // By name in saves, for the `spot:` names that hold one.
    let names: Vec<String> = (ctx.warps.iter())
        .map(|(map, point)| format!("{map} {point}"))
        .collect();
    let spots = ctx.flags.spots();
    writeln!(
        code,
        "/// What each of them is, its map and point.\n\
         pub static SCRIPT_WARP_NAMES: &[&str] = &{names:?};\n\
         /// The `spot:` names, which hold one of them.\n\
         pub static SPOT_NAMES: [&str; {}] = {spots:?};",
        spots.len()
    )
    .unwrap();
    code
}

/// The places to go back to, `WAYPOINTS`.
pub fn waypoints(ctx: &Context, maps: &[MapParts]) -> String {
    let mut code = String::from("pub static WAYPOINTS: &[Waypoint] = &[\n");
    for Waypoint {
        map,
        at: (x, y),
        flag,
    } in &ctx.waypoints
    {
        let map = maps.iter().position(|m| m.name == *map).unwrap();
        writeln!(
            code,
            "    Waypoint {{ flag: {flag}, warp: Warp {{ area: Rectangle::new(Point::zero(), Size::zero()), \
             map: {map}, to: Point::new({x}, {y}), facing: Some(Dir::Up), secret: false, visited: None }} }},"
        )
        .unwrap();
    }
    code += "];\n";
    code
}

/// What scripts note in the journal, and favours by name, for `(done id)`.
pub fn errands(ctx: &Context) -> String {
    let mut code = String::new();
    for (id, map) in &ctx.done {
        if !ctx.errands.iter().any(|n| n.errand.id == *id) {
            panic!("{map}: a script's (done {id}): no (errand {id} …)");
        }
    }
    let errands: Vec<String> = (ctx.errands.iter())
        .map(|noted| {
            let script::Errand {
                id,
                title,
                item,
                text,
            } = &noted.errand;
            let icon = item.as_ref().map(|id| ctx.item_index(id) as u16);
            let face = (noted.face.as_ref()).map_or("None".into(), |f| format!("Some(&{f})"));
            format!(
                "ErrandDef {{ id: {id:?}, title: {title:?}, icon: {icon:?}, text: {text:?}, \
                 who: {:?}, place: {:?}, face: {face} }}",
                noted.who, noted.place
            )
        })
        .collect();
    writeln!(
        code,
        "/// What scripts note in the journal, `(errand …)` and `(goal …)`.\n\
         pub static ERRANDS: [ErrandDef; ERRAND_COUNT] = [{}];\n\
         pub const ERRAND_COUNT: usize = {};",
        errands.join(", "),
        errands.len()
    )
    .unwrap();
    // Favours by name, for `(done id)`: some never are, but in tests.
    for (n, noted) in ctx.errands.iter().enumerate() {
        if noted.errand.item.is_some() {
            let name = errand_name(&noted.errand.id);
            writeln!(code, "#[allow(dead_code)]\npub const {name}: u8 = {n};").unwrap();
        }
    }
    code
}

/// Where scripts' `(spark line)` run.
pub fn lines(ctx: &Context, maps: &[MapParts]) -> String {
    let mut code = String::new();
    let lines: Vec<String> = (ctx.lines.iter())
        .map(|(map, name)| {
            let parts = maps.iter().find(|m| m.name == *map).unwrap();
            let Some(line) = parts.lines.get(name) else {
                panic!("{map}: a script's (spark {name}): no polyline named \"{name}\"");
            };
            let points: Vec<String> = (line.iter())
                .map(|(x, y)| format!("Point::new({x}, {y})"))
                .collect();
            format!("&[{}]", points.join(", "))
        })
        .collect();
    writeln!(
        code,
        "pub static SCRIPT_LINES: &[&[Point]] = &[{}];",
        lines.join(", ")
    )
    .unwrap();
    code
}

/// Every garden square.
pub fn plots(ctx: &Context) -> String {
    let plots = ctx.plots.iter().enumerate();
    plots
        .map(|(n, plot)| format!("static PLOT_{n}: Plot = {plot};\n"))
        .collect()
}

/// Tests in scripts; one naming a map its NPC isn't on would never be
/// played.
pub fn tests(ctx: &Context) -> String {
    let mut code = String::new();
    for (file, line, map) in &ctx.elsewhere {
        if !ctx.tested.contains(&(file.clone(), *line)) {
            panic!(
                "{file}: line {line}: the test plays on {map}, where its NPC isn't; \
                 a map's own tests go in {map}.test.lisp beside it"
            );
        }
    }
    writeln!(
        code,
        "/// Tests in scripts, `(test …)`: NPCs' and maps' own.\n#[cfg(test)]\npub static TESTS: &[TestDef] = &[{}];",
        ctx.tests.join(", ")
    )
    .unwrap();
    code
}

/// The flags, and those a night's sleep or entering a map changes.
pub fn flags(ctx: &mut Context) -> String {
    let mut code = String::new();
    let flag = |name: &&str| ctx.flags.names().iter().any(|flag| flag == name);
    if let Some(both) = ctx.flags.all_held().find(flag) {
        panic!("{both} holds something in one script, and is only set or not in another");
    }
    // `(tomorrow flag)`'s flags and the ones a night's sleep sets for them.
    let names = ctx.flags.names().to_vec();
    let tomorrow: Vec<(u16, u16)> = names
        .iter()
        .enumerate()
        .filter_map(|(n, name)| Some((n as u16, name.strip_prefix(script::TOMORROW)?)))
        .map(|(n, flag)| (n, ctx.flags.id(flag)))
        .collect();
    writeln!(
        code,
        "/// `(tomorrow …)`'s flags, and what a night's sleep turns each into.\npub static TOMORROW: &[(u16, u16)] = &{tomorrow:?};"
    )
    .unwrap();
    let here: Vec<u16> = (names.iter().enumerate())
        .filter(|(_, name)| name.starts_with(script::HERE))
        .map(|(n, _)| n as u16)
        .collect();
    writeln!(
        code,
        "/// `here:` flags, cleared when a map is entered.\npub static HERE: &[u16] = &{here:?};"
    )
    .unwrap();
    writeln!(
        code,
        "/// NPCs' `away` flags, cleared by a night's sleep.\npub static AWAY: &[u16] = &{:?};",
        ctx.away
    )
    .unwrap();
    writeln!(
        code,
        "pub const FLAG_COUNT: usize = {};\n\
         pub static FLAG_NAMES: [&str; FLAG_COUNT] = {:?};",
        ctx.flags.names().len(),
        ctx.flags.names()
    )
    .unwrap();
    code += &held(ctx);
    code
}

/// The names that hold a number or an item, by their number: what each holds
/// at first, which are for a stay on a map, and which objects keep.
fn held(ctx: &Context) -> String {
    let names: Vec<&str> = ctx.flags.all_held().collect();
    let mut starts: Vec<u32> = (names.iter())
        .map(|&name| ctx.starts.get(name).copied().unwrap_or(0))
        .collect();
    // One at least, for tests.
    starts.resize(names.len().max(1), 0);
    let (own, here): (Vec<_>, Vec<_>) = (0u16..)
        .zip(&names)
        .partition(|(_, name)| name.starts_with(script::SELF));
    let here: Vec<u16> = here.into_iter().map(|(n, _)| n).collect();
    let own = own.into_iter().map(|(n, name)| {
        let item = ctx.flags.holds(name) == Some(script::Held::Item);
        format!("Own {{ held: {n}, item: {item} }}")
    });
    let own: Vec<String> = own.collect();
    format!(
        "/// How many names hold something, a number or an item.\n\
         pub const HELD_COUNT: usize = {};\n\
         /// What each holds at first.\n\
         pub static HELD_START: [u32; HELD_COUNT] = {starts:?};\n\
         /// The `here:` ones, holding nothing again when a map is entered.\n\
         pub static HELD_HERE: &[u16] = &{here:?};\n\
         /// Objects' own, `self:`, which are saved.\n\
         pub const OWN_COUNT: usize = {};\n\
         pub static OWN: [Own; OWN_COUNT] = [{}];\n",
        starts.len(),
        own.len(),
        own.join(", "),
    )
}

/// The numbers flags, items and objects' own names have in saves, by `saved.lisp`. One that's
/// not there yet works all the same, but isn't saved; one that was removed
/// isn't to be used again. `here:` flags are never saved.
pub fn numbers(ctx: &Context) -> String {
    use script::saved::{Entry, Kind, next, number};
    let list: Vec<Entry> = data(SAVED, script::saved::saved);
    let flags: Vec<&str> = ctx.flags.names().iter().map(String::as_str).collect();
    let items: Vec<&str> = ctx.items.iter().map(|i| i.id.as_str()).collect();
    let own = ctx.flags.all_held();
    let own: Vec<&str> = own.filter_map(|n| n.strip_prefix(script::SELF)).collect();
    let mut code =
        format!("/// Without the `self:`.\npub static OWN_IDS: [&str; OWN_COUNT] = {own:?};\n");
    let mut unlisted = Vec::new();
    for (kind, names, all) in [
        (Kind::Flag, flags, "FLAG"),
        (Kind::Item, items, "ITEM"),
        (Kind::Own, own, "OWN"),
    ] {
        let removed =
            |name: &str| (list.iter()).find(|e| e.removed && e.kind == kind && e.name == name);
        if let Some(entry) = names.iter().find_map(|name| removed(name)) {
            panic!(
                "{SAVED}: line {}: {kind} {} was removed, but it's used: give what uses it \
                 another name, or take (removed …) back",
                entry.line, entry.name
            );
        }
        let numbers: Vec<Option<u16>> = names.iter().map(|n| number(&list, kind, n)).collect();
        writeln!(
            code,
            "/// The number each has in saves, if any, from `{SAVED}`; and one past the last.\n\
             pub static {all}_NUMBERS: [Option<u16>; {all}_COUNT] = {numbers:?};\n\
             pub const {all}_NUMBERS_END: usize = {};",
            next(&list, kind)
        )
        .unwrap();
        let missing: Vec<&str> = (names.iter().zip(&numbers))
            .filter(|(name, number)| number.is_none() && !name.starts_with(script::HERE))
            .map(|(&name, _)| name)
            .collect();
        if !missing.is_empty() {
            println!(
                "cargo:warning={SAVED}: no {kind} {}: saves won't have it till `just fix` adds it",
                missing.join(", ")
            );
        }
        unlisted.push(missing);
    }
    writeln!(
        code,
        "/// Flags, items and objects' own `{SAVED}` doesn't have yet.\n\
         #[cfg(test)]\npub static UNLISTED: [&[&str]; 3] = [&{:?}, &{:?}, &{:?}];",
        unlisted[0], unlisted[1], unlisted[2]
    )
    .unwrap();
    code
}
