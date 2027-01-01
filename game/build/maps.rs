//! Maps, from Tiled's files to `MapData`, with their NPCs and scripts.

use super::*;
use script::Does;

/// How the names of tile layers begin that are the ground, or lie flat on
/// it: shadows fall on them; the rest (trees, walls, furniture) stand over shadows.
pub const GROUND_LAYERS: [&str; 4] = ["ground", "details", "rugs", "bridge"];

/// Those of them that are high over the rest, and cast shade on it.
const RAISED_LAYERS: [&str; 1] = ["bridge"];

/// A height level of a map: its tile layers, what blocks there, and which
/// layers are the ground, and which of these are raised, a bit each (see
/// [`GROUND_LAYERS`]).
#[derive(Clone)]
pub struct LevelParts {
    pub layers: Vec<Vec<u16>>,
    pub collision: Vec<u8>,
    pub ground: u16,
    pub raised: u16,
}

/// A map while it is being converted.
pub struct MapParts {
    pub width: u32,
    pub height: u32,
    /// Its height levels.
    pub levels: Vec<LevelParts>,
    pub above: Vec<Vec<u16>>,
    /// The layers that come and go: on which level, or above, which of its
    /// layers, the flag, and whether they're there while it's set.
    pub gates: Vec<(Option<u8>, usize, u16, bool)>,
    /// Which of them one sees through, a bit each, from the layer's `clear`.
    pub clear: u16,
    /// x, y, width, height and the level the area switches to.
    pub zones: Vec<(i32, i32, u32, u32, u8)>,
    /// `ambient` rectangles, their sounds, and how far they're heard.
    pub ambients: Vec<(i32, i32, u32, u32, u8, i32)>,
    /// `flowing` rectangles: water there doesn't freeze; and which way it
    /// flows, `Up` say.
    pub flowing: Vec<(i32, i32, u32, u32, &'static str)>,
    /// `plate` rectangles and the flag each sets while a block's on it.
    pub plates: Vec<(i32, i32, u32, u32, u16)>,
    /// `hint` rectangles, what to use there, a `Use`, and its name.
    pub hints: Vec<(i32, i32, u32, u32, String, String)>,
    /// `ice` rectangles: slid on.
    pub ice: Vec<(i32, i32, u32, u32)>,
    /// `gap` rectangles: jumped over.
    pub gaps: Vec<(i32, i32, u32, u32)>,
    /// `mirror` rectangles: those before them show in the glass in them.
    pub mirrors: Vec<(i32, i32, u32, u32)>,
    /// Water to fish in: x, y, width, height, what's caught there, as code,
    /// and its name, an index into the context's.
    pub fishing: Vec<(i32, i32, u32, u32, String, usize)>,
    /// What lies in the water, `catch` points: where, what as code, the
    /// flag set once it's caught, and what's said then, as code.
    pub lying: Vec<(i32, i32, String, u16, String)>,
    /// What grows or lies about, for Forage, as code.
    pub forage: String,
    /// Named point objects: position and facing, if given.
    pub points: HashMap<String, ((i32, i32), Option<String>)>,
    /// Named polylines, for `(spark …)`: their points.
    pub lines: HashMap<String, Vec<(i32, i32)>>,
    /// x, y, width, height, target map and point.
    pub warps: Vec<WarpParts>,
    /// `NpcDef` expressions.
    pub npcs: Vec<String>,
    /// The names of all objects, for tests to find NPCs by.
    pub names: Vec<String>,
    /// Those with a character's sprite: name, place in `npcs`, character.
    pub characters: Vec<(String, usize, String)>,
    /// The names of its mimics, which their scripts' fights are with.
    pub mimics: Vec<String>,
    /// `BirdDef` expressions.
    pub birds: Vec<String>,
    /// Directory of the map, for script files.
    pub dir: PathBuf,
    /// File name without extension.
    pub name: String,
    /// What the map is called in the game, like "Hinoki Village".
    pub title: String,
    /// Index into `TRACKS`; every map has one, the same as the map next
    /// door's to keep it playing.
    pub music: Option<u8>,
    /// How loud music is there, of 255.
    pub music_volume: u8,
    /// Map and point a smoke bomb takes the party to, for dungeons.
    pub exit: Option<(String, String)>,
    /// How many leaves drift down through the view.
    pub leaves: u8,
    /// How many clouds' shadows drift over it, and whether it rains there
    /// on rainy days; or it always snows, and hard on those.
    pub clouds: u8,
    pub rain: bool,
    pub snow: bool,
    /// Whether it's seen from further away, with no battles; an overworld
    /// is, and its places are entered with A.
    pub far: bool,
    pub overworld: bool,
    /// Who walks there in the party's place, their sprite as code; and
    /// whether its colours are faded, a memory's.
    pub played_as: Option<String>,
    pub faded: bool,
    /// Whether its name comes up as the party arrives.
    pub announced: bool,
    /// How dark it is, in a hundred, seen only by lights; where it's
    /// another dark of its own; its torches' points.
    pub dark: i32,
    pub patches: Vec<((i32, i32, u32, u32), i32)>,
    /// The flag that ends that, once it's set.
    pub lit: Option<u16>,
    pub torches: Vec<(i32, i32)>,
    /// Whether it's grown anew each time it's entered.
    pub grown: bool,
}

impl MapParts {
    pub fn level(&mut self, level: u8) -> &mut LevelParts {
        let empty = LevelParts {
            layers: Vec::new(),
            collision: vec![0; (self.width * self.height) as usize],
            ground: 0,
            raised: 0,
        };
        if self.levels.len() <= level.into() {
            self.levels.resize(usize::from(level) + 1, empty);
        }
        &mut self.levels[usize::from(level)]
    }

    /// Name of the generated static.
    pub fn static_name(&self) -> String {
        self.name.to_uppercase().replace(['-', ' '], "_")
    }
}

/// The `.tmx` files in `dir` and the folders in it.
/// `path` with its `..`s taken out, as written: `maps/village/../frog.lisp`
/// is `maps/frog.lisp`.
pub fn lexical(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            _ => out.push(part),
        }
    }
    out
}

/// The files in `dir`, and in folders in it, with one of these extensions.
pub fn files(dir: &Path, kinds: &[&str]) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(files(&path, kinds));
        } else if path
            .extension()
            .is_some_and(|ext| kinds.iter().any(|kind| ext == *kind))
        {
            found.push(path);
        }
    }
    found
}

pub fn parse_map(path: &Path, ctx: &mut Context) -> MapParts {
    let fail = |msg: &str| -> ! { panic!("{}: {msg}", path.display()) };
    let map = tiled::Loader::new()
        .load_tmx_map(path)
        .unwrap_or_else(|e| fail(&e.to_string()));
    if map.tile_width != TILE || map.tile_height != TILE {
        fail("tiles must be 16×16");
    }

    props::check(&map.properties, props::MAP, &[]).unwrap_or_else(|e| fail(&e));

    let mut parts = MapParts {
        width: map.width,
        height: map.height,
        levels: Vec::new(),
        above: Vec::new(),
        gates: Vec::new(),
        clear: 0,
        zones: Vec::new(),
        fishing: Vec::new(),
        lying: Vec::new(),
        ambients: Vec::new(),
        flowing: Vec::new(),
        ice: Vec::new(),
        gaps: Vec::new(),
        mirrors: Vec::new(),
        plates: Vec::new(),
        hints: Vec::new(),
        points: HashMap::new(),
        lines: HashMap::new(),
        warps: Vec::new(),
        npcs: Vec::new(),
        names: Vec::new(),
        characters: Vec::new(),
        mimics: Vec::new(),
        birds: Vec::new(),
        dir: path.parent().unwrap().to_owned(),
        name: path.file_stem().unwrap().to_string_lossy().into_owned(),
        title: match map.properties.get("name") {
            Some(tiled::PropertyValue::StringValue(name)) => name.clone(),
            None => {
                // "grod" → "Grod".
                capital(&path.file_stem().unwrap().to_string_lossy())
            }
            _ => fail("name must be a string"),
        },
        music: match map.properties.get("music") {
            Some(tiled::PropertyValue::StringValue(name)) => {
                Some(ctx.track(name).unwrap_or_else(|e| fail(&e)))
            }
            // Without it, loading a save there would play what the new
            // game starts with.
            None => fail("needs a music property"),
            _ => fail("music must be a string"),
        },
        music_volume: match map.properties.get("music-volume") {
            Some(&tiled::PropertyValue::IntValue(percent @ 0..=100)) => (percent * 255 / 100) as u8,
            None => 255,
            _ => fail("music-volume must be an int, 0 to 100"),
        },
        // What's found anywhere, where the map says nothing.
        forage: match map.properties.get("forage") {
            Some(tiled::PropertyValue::StringValue(list)) => {
                forage(list, ctx).unwrap_or_else(|e| fail(&format!("forage: {e}")))
            }
            None => forage(ctx.text("forage-anywhere"), ctx)
                .unwrap_or_else(|e| panic!("consts.lisp: forage-anywhere: {e}")),
            _ => fail("forage must be a string, like \"apple 60, egg 30\""),
        },
        exit: match map.properties.get("exit") {
            Some(tiled::PropertyValue::StringValue(exit)) => match exit.split_once(' ') {
                Some((map, point)) => Some((map.into(), point.into())),
                None => fail("exit must be a map and a point, like \"village cave-door\""),
            },
            None => None,
            _ => fail("exit must be a string"),
        },
        leaves: match map.properties.get("leaves") {
            Some(tiled::PropertyValue::IntValue(n)) if (0..=8).contains(n) => *n as u8,
            Some(tiled::PropertyValue::IntValue(_)) => fail("leaves must be 0 to 8"),
            None => 0,
            _ => fail("leaves must be an int"),
        },
        clouds: match map.properties.get("clouds") {
            Some(tiled::PropertyValue::IntValue(n)) if (0..=4).contains(n) => *n as u8,
            Some(tiled::PropertyValue::IntValue(_)) => fail("clouds must be 0 to 4"),
            None => 0,
            _ => fail("clouds must be an int"),
        },
        rain: match map.properties.get("rain") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("rain must be a bool"),
        },
        snow: match map.properties.get("snow") {
            Some(tiled::PropertyValue::BoolValue(true)) if map.properties.contains_key("rain") => {
                fail("snow falls in place of rain, not with it")
            }
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("snow must be a bool"),
        },
        far: match map.properties.get("far") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("far must be a bool"),
        },
        overworld: match map.properties.get("overworld") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("overworld must be a bool"),
        },
        played_as: match map.properties.get("as") {
            Some(tiled::PropertyValue::StringValue(who)) => {
                Some(ctx.npc_sprite(who).unwrap_or_else(|e| fail(&e)))
            }
            None => None,
            _ => fail("as must be a sprite's name"),
        },
        announced: match map.properties.get("announced") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("announced must be a bool"),
        },
        faded: match map.properties.get("faded") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("faded must be a bool"),
        },
        dark: match map.properties.get("dark") {
            Some(tiled::PropertyValue::BoolValue(b)) => 100 * i32::from(*b),
            Some(&tiled::PropertyValue::IntValue(n)) if (1..=100).contains(&n) => n,
            None => 0,
            _ => fail("dark must be a bool, or an int, 1 to 100: how dark"),
        },
        patches: Vec::new(),
        lit: match map.properties.get("lit") {
            Some(tiled::PropertyValue::StringValue(flag)) => {
                let place = format!("{}, its lit", path.display());
                ctx.uses.add(flag, Does::Asks, place);
                Some(ctx.flags.id(flag))
            }
            None => None,
            _ => fail("lit must be a string, a flag's name"),
        },
        torches: Vec::new(),
        grown: match map.properties.get("grown") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("grown must be a bool"),
        },
    };
    if parts.lit.is_some() && parts.dark == 0 {
        fail("lit is for a map that's dark till then");
    }
    parts.level(0);
    ctx.map.clone_from(&parts.name);
    ctx.place.clone_from(&parts.title);
    for layer in map.layers() {
        add_layer(&mut parts, layer, 0, ctx).unwrap_or_else(|e| fail(&e));
    }
    if parts.grown {
        grown::check(&parts).unwrap_or_else(|e| fail(&e));
    }
    // Whom scripts have do something is there, with the poses they strike
    // for it.
    for (name, posed) in std::mem::take(&mut ctx.with) {
        if !parts.names.contains(&name) {
            fail(&format!("a script's (with {name} …): no {name} here"));
        }
        if posed {
            let mut characters = parts.characters.iter();
            let Some((_, at, character)) = characters.find(|(n, ..)| *n == name) else {
                fail(&format!(
                    "(stance …) in a (with {name} …) needs a character's sprite"
                ));
            };
            let poses = poses(character, ctx).unwrap_or_else(|e| fail(&e));
            let npc = &mut parts.npcs[*at];
            *npc = npc.replacen("poses: None", &format!("poses: Some(&{poses})"), 1);
        }
    }
    for mimic in &parts.mimics {
        if parts.names.iter().filter(|name| *name == mimic).count() > 1 {
            fail(&format!("a mimic needs a name of its own, not \"{mimic}\""));
        }
    }
    // The map's own tests, in `id.test.lisp` beside it.
    let tests = path.with_file_name(format!("{}.test.lisp", parts.name));
    if let Ok(source) = fs::read_to_string(&tests) {
        let file = tests.display().to_string();
        let dir = path.parent().unwrap_or(Path::new(""));
        let defs = script::Defs {
            consts: &ctx.consts,
            characters: &ctx.characters,
            cards: &ctx.cards,
            ..script::Defs::default()
        };
        let found = script::tests(&source, Some(dir), defs).map_err(|e| format!("{file}: {e}"));
        for test in found.unwrap_or_else(|e| panic!("{e}")) {
            if test.map.as_ref().is_some_and(|map| *map != parts.name) {
                panic!(
                    "{file}: line {}: a map's own tests play on it",
                    test.line.line
                );
            }
            ctx.pending.push(Pending {
                test,
                file: file.clone(),
                me: None,
                dir: dir.to_owned(),
                props: Vec::new(),
            });
        }
    }
    for pending in std::mem::take(&mut ctx.pending) {
        let test = test_code(&pending, &parts, ctx).unwrap_or_else(|e| fail(&e));
        ctx.tests.push(test);
    }
    // The map's own script, first of all: an NPC nobody sees.
    match map.properties.get("init") {
        Some(tiled::PropertyValue::StringValue(init)) => {
            let script = ctx
                .compile(&format!("(on start {init})"), Some(&parts.dir))
                .unwrap_or_else(|e| fail(&format!("init: {e}")));
            ctx.note(&format!("{}.tmx, its init", ctx.map), &script);
            parts.npcs.insert(0, hidden_npc(":init", &script, ctx));
        }
        None => {}
        _ => fail("init must be a string, script commands"),
    }
    // One more may come: an item's script, or whoever a song brings.
    if parts.npcs.len() >= MAX_NPCS {
        fail(&format!("at most {} NPCs per map", MAX_NPCS - 1));
    }
    parts
}

/// Rust code for a map. `maps` are all maps, for warps to other maps;
/// `shade` each level's, see [`shade::shade`].
pub fn map_code(
    parts: &MapParts,
    maps: &[MapParts],
    shade: &[Vec<u16>],
    monsters: &[script::Monster],
) -> String {
    let fail = |msg: &str| -> ! { panic!("map {}: {msg}", parts.name) };
    let layers = |layers: &[Vec<u16>]| {
        let layers: Vec<String> = layers.iter().map(|l| format!("&{l:?}")).collect();
        format!("&[{}]", layers.join(", "))
    };
    let levels: Vec<String> = parts
        .levels
        .iter()
        .zip(shade)
        .map(|(level, shade)| {
            format!(
                "Level {{ layers: {}, collision: &{:?}, ground: {}, shade: &{shade:?} }}",
                layers(&level.layers),
                level.collision,
                level.ground,
            )
        })
        .collect();
    // A bit each says which are shut.
    if parts.gates.len() > 32 {
        fail("more than 32 layers with when or unless");
    }
    let gates: Vec<String> = (parts.gates.iter())
        .map(|(level, layer, flag, set)| {
            format!("Gate {{ level: {level:?}, layer: {layer}, flag: {flag}, set: {set} }}")
        })
        .collect();
    let zones: Vec<String> = parts
        .zones
        .iter()
        .map(|(x, y, w, h, level)| {
            format!("Zone {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), level: {level} }}")
        })
        .collect();
    // What lies in the water lies in a fishing rectangle.
    let lying: Vec<String> = (parts.lying.iter())
        .map(|(x, y, catch, flag, say)| {
            let wet = (parts.fishing.iter()).any(|&(fx, fy, w, h, ..)| {
                (fx..fx + w as i32).contains(x) && (fy..fy + h as i32).contains(y)
            });
            if !wet {
                fail(&format!(
                    "the catch at ({x}, {y}) isn't in a fishing rectangle"
                ));
            }
            format!(
                "Lying {{ at: Point::new({x}, {y}), catch: {catch}, flag: {flag}, say: {say} }}"
            )
        })
        .collect();
    let fishing: Vec<String> = parts
        .fishing
        .iter()
        .map(|(x, y, w, h, catches, water)| {
            format!(
                "Water {{ water: {water}, area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), catches: {catches} }}"
            )
        })
        .collect();
    let ambients: Vec<String> = (parts.ambients.iter())
        .map(|(x, y, w, h, sound, reach)| {
            format!(
                "Ambient {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), \
                 sound: {sound}, reach: {reach} }}"
            )
        })
        .collect();
    let flowing: Vec<String> = (parts.flowing.iter())
        .map(|(x, y, w, h, flow)| {
            format!("(Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), Dir::{flow})")
        })
        .collect();
    let areas = |areas: &[(i32, i32, u32, u32)]| {
        (areas.iter())
            .map(|(x, y, w, h)| {
                format!("Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h}))")
            })
            .collect::<Vec<_>>()
            .join(", ")
    };
    let hints: Vec<String> = (parts.hints.iter())
        .map(|(x, y, w, h, what, name)| {
            format!(
                "Hint {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), \
                 what: {what}, name: {name:?} }}"
            )
        })
        .collect();
    let plates: Vec<String> = (parts.plates.iter())
        .map(|(x, y, w, h, flag)| {
            format!("(Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), {flag})")
        })
        .collect();
    let warps: Vec<String> = parts
        .warps
        .iter()
        .map(|w| {
            let warp = warp_code(w.area, &w.map, &w.to, maps).unwrap_or_else(|e| fail(&e));
            let (secret, visited) = (w.secret, w.visited);
            warp.replace(PLAIN, &format!("secret: {secret}, visited: {visited:?}"))
        })
        .collect();
    let exit = match &parts.exit {
        Some((map, point)) => {
            let warp = warp_code((0, 0, 0, 0), map, point, maps).unwrap_or_else(|e| fail(&e));
            format!("Some({warp})")
        }
        None => "None".into(),
    };
    format!(
        "pub static {}: MapData = MapData {{
    width: {},
    height: {},
    levels: &[{}],
    gates: &[{}],
    above: {},
    clear: {},
    zones: &[{}],
    fishing: &[{}],
    lying: &[{}],
    forage: {},
    ambients: &[{}],
    flowing: &[{}],
    plates: &[{}],
    hints: &[{}],
    ice: &[{}],
    gaps: &[{}],
    mirrors: &[{}],
    warps: &[{}],
    npcs: &[{}],
    birds: &[{}],
    leaves: {},
    clouds: {},
    rain: {},
    snow: {},
    far: {},
    overworld: {},
    played_as: {},
    faded: {},
    announced: {},
    dark: {},
    patches: &[{}],
    stands: &[{}],
    lit: {:?},
    torches: &[{}],
    grown: {},
    music: {:?},
    music_volume: {},
    exit: {},
    id: {:?},
    name: {:?},
}};
",
        parts.static_name(),
        parts.width,
        parts.height,
        levels.join(",\n        "),
        gates.join(", "),
        layers(&parts.above),
        parts.clear,
        zones.join(", "),
        fishing.join(", "),
        lying.join(", "),
        parts.forage,
        ambients.join(", "),
        flowing.join(", "),
        plates.join(", "),
        hints.join(", "),
        areas(&parts.ice),
        areas(&parts.gaps),
        areas(&parts.mirrors),
        warps.join(",\n        "),
        parts.npcs.join(",\n        "),
        parts.birds.join(",\n        "),
        parts.leaves,
        parts.clouds,
        parts.rain,
        parts.snow,
        parts.far || parts.overworld,
        parts.overworld,
        (parts.played_as.as_ref()).map_or("None".into(), |sprite| format!("Some({sprite})")),
        parts.faded,
        parts.announced,
        parts.dark,
        (parts.patches.iter())
            .map(|((x, y, w, h), dark)| format!(
                "Patch {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), dark: {dark} }}"
            ))
            .collect::<Vec<_>>()
            .join(", "),
        // Points by the name of a monster's: the tile's corner.
        (monsters.iter().enumerate())
            .filter_map(|(n, m)| {
                let &((x, y), _) = parts.points.get(&m.id)?;
                Some(format!("({n}, Point::new({}, {}))", x / 16 * 16, y / 16 * 16))
            })
            .collect::<Vec<_>>()
            .join(", "),
        parts.lit,
        (parts.torches.iter())
            .map(|(x, y)| format!("Point::new({x}, {y})"))
            .collect::<Vec<_>>()
            .join(", "),
        parts.grown,
        parts.music,
        parts.music_volume,
        exit,
        parts.name,
        parts.title,
    )
}

/// Rust code for a `Warp` from the area at `x, y` sized `w × h` to the point
/// named `point` in `map`.
pub fn warp_code(
    (x, y, w, h): (i32, i32, u32, u32),
    map: &str,
    point: &str,
    maps: &[MapParts],
) -> Result<String, String> {
    let target = maps
        .iter()
        .position(|m| m.name == map)
        .ok_or_else(|| format!("warp to unknown map {map}"))?;
    let ((tx, ty), facing) = maps[target]
        .points
        .get(point)
        .ok_or_else(|| format!("warp to {map}: it has no point named \"{point}\""))?;
    let facing = match facing.as_deref().map(direction) {
        Some(Ok(dir)) => format!("Some(Dir::{dir})"),
        Some(Err(e)) => return Err(format!("point {point} in {map}: {e}")),
        None => "None".into(),
    };
    Ok(format!(
        "Warp {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), map: {target}, \
         to: Point::new({tx}, {ty}), facing: {facing}, {PLAIN} }}"
    ))
}

/// A warp that's no secret, in code.
const PLAIN: &str = "secret: false, visited: None";

/// "left" → "Left".
pub fn direction(name: &str) -> Result<&'static str, String> {
    match name {
        "up" => Ok("Up"),
        "down" => Ok("Down"),
        "left" => Ok("Left"),
        "right" => Ok("Right"),
        _ => Err("facing must be up, down, left or right".into()),
    }
}

/// "level 2" → 2.
pub fn parse_level(name: &str) -> Option<u8> {
    name.trim()
        .to_lowercase()
        .strip_prefix("level")?
        .trim()
        .parse()
        .ok()
}

/// Adds a layer drawn at height `level`; group layers named "level N" hold
/// the layers of level N.
pub fn add_layer(
    parts: &mut MapParts,
    layer: tiled::Layer,
    level: u8,
    ctx: &mut Context,
) -> Result<(), String> {
    let name = layer.name.trim().to_lowercase();
    let odd = |what: String| {
        println!(
            "cargo:warning={}.tmx, layer {}: {what}",
            parts.name, layer.name
        )
    };
    if (layer.offset_x, layer.offset_y) != (0.0, 0.0) {
        odd(format!(
            "moved by ({}, {}) in Tiled, but not in the game: set its offset to 0",
            layer.offset_x, layer.offset_y
        ));
    }
    let above = name.starts_with("above");
    let mut clear = false;
    let mut gates = Vec::new();
    for (property, value) in &layer.properties {
        match (property.as_str(), value) {
            ("clear", tiled::PropertyValue::BoolValue(yes)) if above => clear = *yes,
            ("when" | "unless", tiled::PropertyValue::StringValue(flag))
                if layer.as_tile_layer().is_some() =>
            {
                if name == "collision" {
                    return Err(format!(
                        "layer \"{}\": what blocks is always there; an object with {property} \
                         can block instead",
                        layer.name
                    ));
                }
                let place = format!("{}.tmx, layer {}", parts.name, layer.name);
                ctx.uses.add(flag, Does::Asks, place);
                gates.push((ctx.flags.id(flag), property == "when"));
            }
            _ => odd(format!("property {property} does nothing on this layer")),
        }
    }
    match layer.layer_type() {
        tiled::LayerType::Tiles(tiled::TileLayer::Finite(tiles)) => {
            let (width, height) = (parts.width as i32, parts.height as i32);
            if name == "collision" {
                for y in 0..height {
                    for x in 0..width {
                        if let Some(tile) = tiles.get_tile(x, y) {
                            let code = ctx.collision_code(&tile)?;
                            parts.level(level).collision[(y * width + x) as usize] = code;
                        }
                    }
                }
                return Ok(());
            }
            let mut data = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    let tile = tiles.get_tile(x, y);
                    if tile
                        .as_ref()
                        .is_some_and(|t| t.get_tileset().name.starts_with("collision"))
                    {
                        return Err(format!(
                            "layer \"{}\" has collision tiles, name it \"collision\" to make them block",
                            layer.name
                        ));
                    }
                    data.push(tile.map_or(0, |t| {
                        let turn = Turn::from(&*t);
                        (ctx.atlas).add(t.get_tileset(), t.id(), turn, &mut ctx.images)
                    }));
                }
            }
            let of = (!above).then_some(level);
            let place = match above {
                true => parts.above.len(),
                false => parts.level(level).layers.len(),
            };
            (parts.gates).extend(gates.into_iter().map(|(flag, set)| (of, place, flag, set)));
            if above {
                parts.clear |= u16::from(clear) << parts.above.len();
                parts.above.push(data);
            } else {
                let level = parts.level(level);
                let bit = 1 << level.layers.len();
                let is = |names: &[&str]| names.iter().any(|n| name.starts_with(n));
                if is(&GROUND_LAYERS) {
                    level.ground |= bit;
                }
                if is(&RAISED_LAYERS) {
                    level.raised |= bit;
                }
                level.layers.push(data);
            }
        }
        tiled::LayerType::Tiles(tiled::TileLayer::Infinite(_)) => {
            return Err(
                "infinite maps are not supported, uncheck Map → Map Properties → Infinite".into(),
            );
        }
        // Notes for whoever paints the map (`just sketch`).
        tiled::LayerType::Objects(_) if layer.name == "sketch" => {}
        tiled::LayerType::Objects(objects) => {
            for object in objects.objects() {
                parts.names.push(object.name.clone());
                let only = |known| {
                    props::check(&object.properties, known, &[])
                        .map_err(|e| format!("object {} \"{}\": {e}", object.id(), object.name))
                };
                let has = |key: &&str| object.properties.contains_key(*key);
                // A chest that's a monster is a chest till it's opened.
                let mimic = has(&"chest") && has(&"monster");
                if mimic {
                    parts.mimics.push(object.name.clone());
                }
                if !mimic
                    && [
                        "sprite", "animal", "monster", "script", "flat", "frozen", "push",
                    ]
                    .iter()
                    .any(has)
                {
                    // Battles need the party spread out, and their windows
                    // and the world at one scale.
                    if (parts.far || parts.overworld || parts.played_as.is_some())
                        && object.properties.contains_key("monster")
                    {
                        return Err(format!(
                            "NPC \"{}\": no monsters on an overworld, where it's far or where someone else walks (as), there are no battles",
                            object.name
                        ));
                    }
                    let npc = convert_npc(&object, level, &parts.dir, ctx)
                        .map_err(|e| format!("NPC \"{}\": {e}", object.name))?;
                    if let Some(tiled::PropertyValue::StringValue(sprite)) =
                        object.properties.get("sprite")
                        && npc.contains("Sprite::Character")
                    {
                        let at = parts.npcs.len();
                        (parts.characters).push((object.name.clone(), at, sprite.clone()));
                    }
                    parts.npcs.push(npc);
                } else if ["chest", "contains"].iter().any(has) {
                    only(props::CHEST)?;
                    let chest = convert_chest(&object, level, &parts.name, ctx)
                        .map_err(|e| format!("chest \"{}\": {e}", object.name))?;
                    parts.npcs.push(chest);
                } else if object.properties.contains_key("plot") {
                    only(props::PLOT)?;
                    let plot = convert_plot(&object, level, &parts.name, ctx)
                        .map_err(|e| format!("plot \"{}\": {e}", object.name))?;
                    parts.npcs.push(plot);
                } else if let Some(tiled::PropertyValue::StringValue(name)) =
                    object.properties.get("bird")
                {
                    only(&["bird"])?;
                    let (sheet, _) = ctx.animal(name).map_err(|e| format!("bird: {e}"))?;
                    let (x, y) = (object.x as i32, object.y as i32);
                    parts.birds.push(format!(
                        "BirdDef {{ feet: Point::new({x}, {y}), sheet: &{sheet} }}"
                    ));
                } else if object.properties.contains_key("sign") {
                    only(props::SIGN)?;
                    let sign = convert_sign(&object, level, ctx)
                        .map_err(|e| format!("sign \"{}\": {e}", object.name))?;
                    parts.npcs.push(sign);
                } else if object.properties.contains_key("map") {
                    only(props::WARP)?;
                    let warp = convert_warp(&object, parts.overworld, ctx)
                        .map_err(|e| format!("warp \"{}\": {e}", object.name))?;
                    parts.warps.push(warp);
                } else if ["when", "unless", "away", "icon"]
                    .iter()
                    .any(|key| object.properties.contains_key(*key))
                {
                    // A tile there only now and then, like a plant that's
                    // picked, or an item lying there for looks: an NPC
                    // without a script.
                    let npc = convert_npc(&object, level, &parts.dir, ctx)
                        .map_err(|e| format!("object \"{}\": {e}", object.name))?;
                    parts.npcs.push(npc);
                } else if object.name == "plate" {
                    only(&["flag"])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("plate must be a rectangle".into());
                    };
                    let Some(tiled::PropertyValue::StringValue(flag)) =
                        object.properties.get("flag")
                    else {
                        return Err(
                            "plate needs flag, a string: the flag a block on it sets".into()
                        );
                    };
                    let (x, y) = (object.x as i32, object.y as i32);
                    let here = format!("{}.tmx, object {}", ctx.map, object.id());
                    ctx.uses.add(flag, Does::Sets, here);
                    let flag = ctx.flags.id(flag);
                    parts.plates.push((x, y, width as u32, height as u32, flag));
                } else if object.name == "hint" {
                    only(&["use"])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("hint must be a rectangle".into());
                    };
                    let Some(tiled::PropertyValue::StringValue(id)) = object.properties.get("use")
                    else {
                        return Err("hint needs use, an item or a spell".into());
                    };
                    let item = ctx.items.iter().position(|i| i.id == *id);
                    let cast = |s: &script::Skill| s.at_someone() || s.map.is_some();
                    let spell = (ctx.skills.iter()).position(|s| s.id == *id && cast(s));
                    let (what, name) = match (item, spell) {
                        (Some(i), _) => (format!("Use::Item({i})"), &ctx.items[i].name),
                        (_, Some(s)) => (format!("Use::Spell({s})"), &ctx.skills[s].name),
                        _ => return Err(format!("hint: no item, nor spell for the map, {id}")),
                    };
                    let (x, y) = (object.x as i32, object.y as i32);
                    let (w, h) = (width as u32, height as u32);
                    (parts.hints).push((x, y, w, h, what, name.to_uppercase()));
                } else if ["gap", "ice", "mirror"].contains(&object.name.as_str()) {
                    only(&[])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err(format!("{} must be a rectangle", object.name));
                    };
                    let area = (
                        object.x as i32,
                        object.y as i32,
                        width as u32,
                        height as u32,
                    );
                    match object.name.as_str() {
                        "gap" => parts.gaps.push(area),
                        "mirror" => parts.mirrors.push(area),
                        _ => parts.ice.push(area),
                    }
                } else if object.name == "dark" {
                    only(&["dark"])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("dark must be a rectangle".into());
                    };
                    let dark = match object.properties.get("dark") {
                        Some(&tiled::PropertyValue::IntValue(n)) if (0..=100).contains(&n) => n,
                        _ => return Err("dark needs dark, an int, 0 to 100: how dark".into()),
                    };
                    let (x, y) = (object.x as i32, object.y as i32);
                    (parts.patches).push(((x, y, width as u32, height as u32), dark));
                } else if object.name == "torch" {
                    only(&[])?;
                    let tiled::ObjectShape::Point(..) = object.shape else {
                        return Err("torch must be a point, where its flame is".into());
                    };
                    parts.torches.push((object.x as i32, object.y as i32));
                } else if object.name == "ambient" {
                    only(&["sound", "reach"])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("ambient must be a rectangle".into());
                    };
                    let sound = match object.properties.get("sound") {
                        Some(tiled::PropertyValue::StringValue(name)) => {
                            ctx.ambient(name).map_err(|e| format!("ambient: {e}"))?
                        }
                        _ => return Err("an ambient needs sound: what's heard there".into()),
                    };
                    let reach = match object.properties.get("reach") {
                        Some(&tiled::PropertyValue::IntValue(n)) if (1..=99).contains(&n) => n,
                        None => 8,
                        _ => return Err("an ambient's reach must be an int, 1 to 99 tiles".into()),
                    };
                    let (x, y) = (object.x as i32, object.y as i32);
                    let (w, h) = (width as u32, height as u32);
                    let reach = reach * TILE as i32;
                    parts.ambients.push((x, y, w, h, sound, reach));
                } else if object.name == "flowing" {
                    only(&["flow"])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("flowing must be a rectangle".into());
                    };
                    let flow = match object.properties.get("flow") {
                        Some(tiled::PropertyValue::StringValue(way)) => {
                            direction(way).map_err(|_| {
                                "a flowing's flow must be up, down, left or right".to_string()
                            })?
                        }
                        _ => return Err("a flowing needs flow: which way it flows".into()),
                    };
                    let (x, y) = (object.x as i32, object.y as i32);
                    parts
                        .flowing
                        .push((x, y, width as u32, height as u32, flow));
                } else if object.properties.contains_key("catch") {
                    only(&["catch", "say"])?;
                    let lying = convert_lying(&object, &parts.name, ctx)
                        .map_err(|e| format!("catch \"{}\": {e}", object.name))?;
                    parts.lying.push(lying);
                } else if object.name == "fishing" {
                    only(&["catches", "water"])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("fishing must be a rectangle".into());
                    };
                    // Where there's no sky, it's darker.
                    let roofed = parts.clouds == 0 && !parts.rain && !parts.snow;
                    let (catches, water) =
                        convert_water(&object, roofed, ctx).map_err(|e| format!("fishing: {e}"))?;
                    let (x, y) = (object.x as i32, object.y as i32);
                    parts
                        .fishing
                        .push((x, y, width as u32, height as u32, catches, water));
                } else if let Some(to) = parse_level(&object.name) {
                    only(&[])?;
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err(format!("object \"{}\" must be a rectangle", object.name));
                    };
                    parts.level(to);
                    parts.zones.push((
                        object.x as i32,
                        object.y as i32,
                        width as u32,
                        height as u32,
                        to,
                    ));
                } else if let tiled::ObjectShape::Polyline { points } = &object.shape
                    && !object.name.is_empty()
                {
                    only(&[])?;
                    let (x, y) = (object.x, object.y);
                    let line = points
                        .iter()
                        .map(|&(px, py)| ((x + px) as i32, (y + py) as i32));
                    if (parts.lines)
                        .insert(object.name.clone(), line.collect())
                        .is_some()
                    {
                        return Err(format!("two lines named \"{}\"", object.name));
                    }
                } else if matches!(object.shape, tiled::ObjectShape::Point(..))
                    && !object.name.is_empty()
                {
                    only(&["facing"])?;
                    let facing = match object.properties.get("facing") {
                        Some(tiled::PropertyValue::StringValue(dir)) => Some(dir.clone()),
                        None => None,
                        _ => {
                            return Err(format!(
                                "point \"{}\": facing must be a string",
                                object.name
                            ));
                        }
                    };
                    let at = (object.x as i32, object.y as i32);
                    if parts
                        .points
                        .insert(object.name.clone(), (at, facing))
                        .is_some()
                    {
                        return Err(format!("two points named \"{}\"", object.name));
                    }
                } else if !matches!(object.shape, tiled::ObjectShape::Text { .. }) {
                    let at = (object.x as i32, object.y as i32);
                    let what = format!(
                        "object {} \"{}\" at {at:?} does nothing",
                        object.id(),
                        object.name
                    );
                    if !object.name.is_empty() || !object.properties.is_empty() {
                        return Err(format!(
                            "{what}: no name the game knows, like plate, gap, ice, torch, \
                             flowing, fishing or level 1, nor a property that says what it is"
                        ));
                    }
                    println!("cargo:warning={}.tmx: {what}, delete it", parts.name);
                }
            }
        }
        tiled::LayerType::Group(group) => {
            let Some(group_level) = parse_level(&name).filter(|&l| l > 0 && level == 0) else {
                return Err(format!(
                    "group layer \"{}\": only top-level groups named \"level 1\", \"level 2\", … are supported",
                    layer.name
                ));
            };
            for child in group.layers() {
                add_layer(parts, child, group_level, ctx)?;
            }
        }
        tiled::LayerType::Image(_) => println!("cargo:warning=ignoring image layer {}", layer.name),
    }
    Ok(())
}

/// An NPC: an object with a `sprite` property. Returns a `NpcDef` expression.
pub fn convert_npc(
    object: &tiled::Object,
    level: u8,
    dir: &Path,
    ctx: &mut Context,
) -> Result<String, String> {
    use tiled::PropertyValue::{BoolValue, FileValue, IntValue, StringValue};
    let props = &object.properties;
    // A tile lying flat on the ground, walked over, like ice on a puddle;
    // and its water frozen, for ice beside grass.
    let flat = match props.get("flat") {
        Some(BoolValue(b)) if object.get_tile().is_some() => *b,
        None => false,
        _ => return Err("flat must be a bool, on a tile object".into()),
    };
    let frozen = match props.get("frozen") {
        Some(BoolValue(b)) if object.get_tile().is_some() => *b,
        None => false,
        _ => return Err("frozen must be a bool, on a tile object".into()),
    };
    let (sprite, monster) = match (
        props.get("sprite"),
        props.get("animal"),
        props.get("monster"),
    ) {
        (Some(StringValue(name)), None, None) => (ctx.npc_sprite(name)?, None),
        // A monster that looks like someone else.
        (Some(StringValue(name)), None, Some(StringValue(id))) => {
            let (monster, _) = ctx.monster(id)?;
            (ctx.npc_sprite(name)?, Some(monster))
        }
        (None, Some(StringValue(name)), None) => {
            let (sheet, feet) = ctx.animal(name)?;
            (format!("Sprite::Animal(&{sheet}, {feet})"), None)
        }
        (None, None, Some(StringValue(id))) => {
            let (monster, sprite) = ctx.monster(id)?;
            (sprite, Some(monster))
        }
        (None, None, None) => match object.get_tile() {
            // A tile object: the tile is the sprite.
            Some(tile) => {
                let sprite = tile_sprite(object, &tile, tile.id(), (flat, frozen), ctx)?;
                (sprite, None)
            }
            // An item lying about, like an egg: its icon; any will do for
            // one held by name, see `shows` in `npc_def`.
            None if let Some(StringValue(id)) = props.get("icon") => {
                let id = match ctx.items.first() {
                    Some(any) if id.starts_with(script::HERE) => &any.id,
                    _ => id,
                };
                if !ctx.items.iter().any(|item| item.id == *id) {
                    return Err(format!("icon: unknown item {id}"));
                }
                let icon = format!("ICON_{}", id.to_uppercase().replace('-', "_"));
                (format!("Sprite::Icon(&{icon})"), None)
            }
            // Just a script: something to talk to, drawn with tiles.
            None => (hidden(object).0, None),
        },
        _ => {
            return Err(
                "needs one string property: sprite (a character, or a monster's looks), animal \
                 or monster, which may take a sprite too"
                    .into(),
            );
        }
    };
    if props.contains_key("script-file") {
        return Err("script-file is now script, a file property".into());
    }
    if props.contains_key("routine") && props.contains_key("script") {
        return Err("a routine or a script, not both".into());
    }
    let (source, file) = match props.get("script") {
        // Written in the map, or a file next to it.
        Some(StringValue(code)) => (code.clone(), None),
        Some(FileValue(file)) => {
            let path = lexical(&dir.join(file));
            let code = fs::read_to_string(&path).map_err(|e| format!("{file}: {e}"))?;
            (code, Some(path))
        }
        // A monster does what its kind does, the routine named if any,
        // unless it lies in ambush.
        None => match monster {
            Some(m) if !matches!(props.get("ambush"), Some(BoolValue(true))) => {
                let name = match props.get("routine") {
                    Some(StringValue(name)) => Some(name.clone()),
                    _ => None,
                };
                let kind = &ctx.monsters[usize::from(m)];
                match kind.routines.iter().find(|(n, _)| *n == name) {
                    Some((_, source)) => (source.clone(), None),
                    None if name.is_none() => (String::new(), None),
                    None => return Err(format!("{} has no routine {name:?}", kind.id)),
                }
            }
            _ if props.contains_key("routine") => {
                return Err("a routine is for monsters not in ambush".into());
            }
            _ => (String::new(), None),
        },
        Some(_) => return Err("script must be a string or a file".into()),
    };
    let level = match props.get("level") {
        Some(IntValue(n)) => u8::try_from(*n).map_err(|_| "bad level")?,
        None => level,
        _ => return Err("level must be an int".into()),
    };
    let facing = match props.get("facing") {
        Some(StringValue(dir)) => direction(dir)?,
        None => "Down",
        _ => return Err("facing must be a string".into()),
    };
    // Its properties, as text, for prop:name in the script.
    let props: Vec<(String, String)> = (props.iter())
        .filter_map(|(name, value)| {
            let text = match value {
                StringValue(s) | FileValue(s) => s.clone(),
                IntValue(n) => n.to_string(),
                _ => return None,
            };
            Some((name.clone(), text))
        })
        .collect();
    // A file of its own includes what's beside it, wherever its map is.
    let dir = file.as_deref().and_then(Path::parent).unwrap_or(dir);
    // Errors in a file of its own name it, for editors to find.
    let named = |e: String| match &file {
        Some(path) => format!("{}: {e}", path.display()),
        None => e,
    };
    let mut script = ctx
        .compile_with(&source, Some(dir), &props)
        .map_err(named)?;
    props::check(&object.properties, props::NPC, &script.props)?;
    // Where it's written, for what's found in it.
    let here = match &file {
        Some(path) => path.display().to_string(),
        None => format!("{}.tmx, {}'s script", ctx.map, object.name),
    };
    ctx.note(&here, &script);
    script.set_files(&here, dir);
    // Its tests, each once, on its map if it names one, else the first.
    let defs = script::Defs {
        consts: &ctx.consts,
        characters: &ctx.characters,
        cards: &ctx.cards,
        ..script::Defs::default()
    };
    for test in script::tests(&source, Some(dir), defs).map_err(named)? {
        let file = match &test.file {
            Some(included) => dir.join(included).display().to_string(),
            None => here.clone(),
        };
        let on_this = test.map.as_ref().is_none_or(|map| *map == ctx.map);
        if let Some(map) = test.map.as_ref().filter(|_| !on_this) {
            ctx.elsewhere
                .push((file.clone(), test.line.line, map.clone()));
        }
        if on_this && ctx.tested.insert((file.clone(), test.line.line)) {
            ctx.pending.push(Pending {
                test,
                file,
                me: Some(object.name.clone()),
                dir: dir.to_owned(),
                props: props.clone(),
            });
        }
    }
    // Tile objects' y is their bottom edge, feet are just above it.
    let feet = match object.get_tile() {
        Some(_) => (object.x as i32 + 8, object.y as i32 - 2),
        None if sprite.starts_with("Sprite::Hidden") => hidden(object).1,
        None => (object.x as i32, object.y as i32),
    };
    // A character striking poses: theirs.
    let (stance, _) = stances(&script.ops);
    let poses = match object.properties.get("sprite") {
        Some(StringValue(name)) if stance && sprite.starts_with("Sprite::Character") => {
            Some(poses(name, ctx)?)
        }
        _ if stance => return Err("(stance …) needs a character's sprite".into()),
        _ => None,
    };
    let reflection = match object.properties.get("reflection") {
        Some(StringValue(name)) => Some(ctx.any_sprite(name)?),
        None => None,
        _ => return Err("reflection must be a string: how it looks in water and mirrors".into()),
    };
    npc_def(
        object,
        ctx,
        &sprite,
        Looks {
            poses,
            reflection,
            ..Looks::default()
        },
        None,
        None,
        monster,
        feet,
        level,
        facing,
        &script,
    )
}

/// Whether a script of these `ops` has its own NPC strike a pose; and whom
/// it has do something, `(with name …)`, each with whether they strike one.
fn stances(ops: &[script::Op]) -> (bool, Vec<(String, bool)>) {
    let (mut own, mut others, mut theirs) = (false, Vec::new(), 0);
    for (n, op) in ops.iter().enumerate() {
        match (op, others.last_mut()) {
            (script::Op::With { npc, end }, _) => {
                theirs = usize::from(*end);
                others.push((npc.to_string(), false));
            }
            (script::Op::Stance(_), Some((_, posed))) if n < theirs => *posed = true,
            (script::Op::Stance(_), _) => own = true,
            _ => {}
        }
    }
    (own, others)
}

/// `Poses` of `character`, as code.
fn poses(character: &str, ctx: &mut Context) -> Result<String, String> {
    let [attack, down, cheer, jump] = ctx.poses(character)?;
    Ok(format!(
        "Poses {{ attack: &{attack}, down: &{down}, cheer: &{cheer}, jump: &{jump} }}"
    ))
}

/// A tile object's sprite, its tile `id` in its tileset: drawn flat, or
/// with property `tall` n, with the n - 1 tiles above it in the tileset, as
/// for a plant two tiles high; its water `frozen`, see [`Atlas::add`].
pub fn tile_sprite(
    object: &tiled::Object,
    tile: &tiled::ObjectTile,
    id: u32,
    (flat, frozen): (bool, bool),
    ctx: &mut Context,
) -> Result<String, String> {
    let tileset = tile.get_tileset();
    let tall = match object.properties.get("tall") {
        Some(tiled::PropertyValue::IntValue(n)) if (1..=4).contains(n) && !flat => *n as u32,
        None => 1,
        _ => return Err("tall must be an int from 1 to 4, and not flat".into()),
    };
    let ids = (0..tall).map(|k| id.checked_sub(k * tileset.columns));
    let ids: Option<Vec<u32>> = ids.collect();
    let ids = ids.ok_or("tall: no tiles that high above it in the tileset")?;
    let turn = Turn::from(&**tile);
    if tall > 1 && (turn.v || turn.d) {
        return Err("tall: only mirrored left to right".into());
    }
    let tiles: Vec<u16> = (ids.into_iter())
        .map(|id| match frozen {
            true => (ctx.atlas).add_frozen(tileset, id, turn, &mut ctx.images),
            false => ctx.atlas.add(tileset, id, turn, &mut ctx.images),
        })
        .collect();
    Ok(match (tiles.as_slice(), flat) {
        ([n], true) => format!("Sprite::Flat({n})"),
        ([n], false) => format!("Sprite::Tile({n})"),
        (tiles, _) => format!("Sprite::Tall(&{tiles:?})"),
    })
}

/// How a chest-like NPC looks: [`Looks::opened`] once its flag is set
/// (`None` for a chest's), and the flag that takes it away once taken.
#[derive(Default)]
pub struct Looks {
    pub opened: Option<String>,
    pub gone: Option<u16>,
    /// A character's poses, `Poses { … }`, for `(stance …)`.
    pub poses: Option<String>,
    /// How it looks in the water and mirrors, a `Sprite`, if different.
    pub reflection: Option<String>,
}

/// A warp: a rectangle with properties `map` (file name without extension)
/// and `to` (a point object in that map); maybe `secret`.
pub struct WarpParts {
    /// x, y, width and height.
    pub area: (i32, i32, u32, u32),
    /// The map it leads to, and the point there.
    pub map: String,
    pub to: String,
    pub secret: bool,
    /// The flag that a secret place's been to, on an overworld.
    pub visited: Option<u16>,
}

pub fn convert_warp(
    object: &tiled::Object,
    overworld: bool,
    ctx: &mut Context,
) -> Result<WarpParts, String> {
    use tiled::PropertyValue::{BoolValue, StringValue};
    let secret = match object.properties.get("secret") {
        Some(BoolValue(b)) => *b,
        None => false,
        _ => return Err("secret must be a bool".into()),
    };
    let tiled::ObjectShape::Rect { width, height } = object.shape else {
        return Err("must be a rectangle".into());
    };
    let (Some(StringValue(map)), Some(StringValue(to))) =
        (object.properties.get("map"), object.properties.get("to"))
    else {
        return Err("needs string properties map and to".into());
    };
    Ok(WarpParts {
        area: (
            object.x as i32,
            object.y as i32,
            width as u32,
            height as u32,
        ),
        map: map.clone(),
        to: to.clone(),
        secret,
        visited: (secret && overworld).then(|| ctx.flags.id(&format!("visited:{map}"))),
    })
}

/// Something lying in the water, caught once: a point object with a
/// `catch` property naming an item or a card, and an optional `say`, said
/// on catching it; a flag remembers it's been caught.
pub fn convert_lying(
    object: &tiled::Object,
    map: &str,
    ctx: &mut Context,
) -> Result<(i32, i32, String, u16, String), String> {
    use tiled::PropertyValue::StringValue;
    let Some(StringValue(id)) = object.properties.get("catch") else {
        return Err("catch must name an item or a card".into());
    };
    let gain = if let Some(card) = ctx.cards.iter().position(|c| c.id == *id) {
        format!("Gain::Card({card})")
    } else if let Some(item) = ctx.items.iter().position(|i| i.id == *id) {
        format!("Gain::Item({item})")
    } else {
        return Err(format!("unknown item or card {id}"));
    };
    let say = match object.properties.get("say") {
        Some(StringValue(line)) => format!("Some({line:?})"),
        None => "None".into(),
        _ => return Err("say must be a string".into()),
    };
    let flag = ctx.flags.id(&format!("catch:{map}:{}", object.id()));
    Ok((object.x as i32, object.y as i32, gain, flag, say))
}

/// The most kinds that bite in a water: as many as its page in the Log has
/// room for, `SPOTS` in `fishing/log.rs`.
const MOST_KINDS: usize = 6;

/// A `fishing` rectangle's `catches`, e.g. "fish 50, shrimp 30, fish-card
/// 2": items or cards and how often, out of their sum, as code; and its
/// `water`, its name in the Log, as a number. Rectangles of one name are one
/// water, and the same bites in all.
fn convert_water(
    object: &tiled::Object,
    dark: bool,
    ctx: &mut Context,
) -> Result<(String, usize), String> {
    let text = |name: &str| match object.properties.get(name) {
        Some(tiled::PropertyValue::StringValue(text)) => Some(text),
        _ => None,
    };
    let list = text("catches").ok_or("needs catches, e.g. \"fish 50, shrimp 30\"")?;
    let name = text("water").ok_or("needs water, its name in the Fishing Log")?;
    if name.len() > MAX_ITEM_NAME {
        return Err(format!("{name}: {} letters at most", MAX_ITEM_NAME));
    }
    let (catches, kinds) = weighted(list, ctx)?;
    // Without the Cards, cards aren't caught.
    if kinds.is_empty() || kinds.len() > MOST_KINDS {
        return Err(format!("catches need an item, and {MOST_KINDS} at most"));
    }
    if let Some(&i) = kinds.iter().find(|&&i| ctx.items[i].size.is_none()) {
        let id = &ctx.items[i].id;
        return Err(format!("{id} is caught, so it needs a (size from to)"));
    }
    if let Some(n) = ctx.waters.iter().position(|w| w.name == *name) {
        return match ctx.waters[n].catches == catches {
            true => Ok((catches, n)),
            false => Err(format!("{name} has other catches elsewhere")),
        };
    }
    ctx.waters.push(Named {
        name: name.clone(),
        catches: catches.clone(),
        kinds,
        dark,
    });
    Ok((catches, ctx.waters.len() - 1))
}

/// What grows or lies about on a map, e.g. "apple 60, egg 30": items and how
/// often, out of their sum; as code.
fn forage(list: &str, ctx: &Context) -> Result<String, String> {
    let (found, items) = weighted(list, ctx)?;
    match items.len() == list.split(',').count() {
        true => Ok(found),
        false => Err("only items, no cards".into()),
    }
}

/// Items or cards and how often, out of their sum, "fish 50, shrimp 30", as
/// code; and which of them are items.
fn weighted(list: &str, ctx: &Context) -> Result<(String, Vec<usize>), String> {
    let (mut all, mut items) = (Vec::new(), Vec::new());
    for entry in list.split(',') {
        let words: Vec<&str> = entry.split_whitespace().collect();
        let [id, weight] = words[..] else {
            return Err(format!("expected \"id weight\", got {entry:?}"));
        };
        let weight: u8 = weight
            .parse()
            .ok()
            .filter(|&w| w > 0)
            .ok_or_else(|| format!("{id}: weight must be 1 to 255"))?;
        let gain = if let Some(card) = ctx.cards.iter().position(|c| c.id == id) {
            format!("Gain::Card({card})")
        } else if let Some(item) = ctx.items.iter().position(|i| i.id == id) {
            items.push(item);
            format!("Gain::Item({item})")
        } else {
            return Err(format!("unknown item or card {id}"));
        };
        all.push(format!("({gain}, {weight})"));
    }
    Ok((format!("&[{}]", all.join(", ")), items))
}

/// A chest: an object with a `chest` property naming the item in it, an
/// optional `count`, and an optional `say`, a line said on opening it. It's
/// an NPC that gives the item once; a flag remembers that it's open. Or a
/// tile object with `contains` instead, looking like its tile: taking what
/// it holds takes it away (a herb), or with `open`, the id of another tile
/// in its tileset, shows that; or a point, nothing to see there. With a `monster` it's a mimic: opened, it's
/// a battle first.
pub fn convert_chest(
    object: &tiled::Object,
    level: u8,
    map: &str,
    ctx: &mut Context,
) -> Result<String, String> {
    use tiled::PropertyValue::{IntValue, StringValue};
    let props = &object.properties;
    let (id, container) = match (props.get("chest"), props.get("contains")) {
        (Some(StringValue(id)), None) => (id, false),
        (None, Some(StringValue(id))) => (id, true),
        _ => return Err("chest or contains must name an item or a card".into()),
    };
    let count = match props.get("count") {
        Some(IntValue(n)) if (1..=99).contains(n) => *n,
        None => 1,
        _ => return Err("count must be an int from 1 to 99".into()),
    };
    let level = match props.get("level") {
        Some(IntValue(n)) => u8::try_from(*n).map_err(|_| "bad level")?,
        _ => level,
    };
    let card = ctx.cards.iter().any(|card| card.id == *id);
    if !card && !ctx.items.iter().any(|item| item.id == *id) {
        return Err(format!("unknown item or card {id}"));
    }
    // The game notes what came in ("Got 1 Potion"). A card stays put until
    // there are the Cards (`card-case`) to keep it in: it's just a card
    // till then, and the lid closes on it again.
    let flag = format!("chest:{map}:{}", object.id());
    let say = match props.get("say") {
        Some(StringValue(line)) => Some(format!("{line:?}")),
        None => None,
        _ => return Err("say must be a string".into()),
    };
    let first = say
        .as_ref()
        .map(|line| format!("(say {line})"))
        .unwrap_or_default();
    // What happens once it's taken: script commands.
    let then = match props.get("then") {
        Some(StringValue(commands)) => commands.as_str(),
        None => "",
        _ => return Err("then must be script commands".into()),
    };
    let take = format!("(do (open) {first} (set {flag}) (give ({id} {count})) {then})");
    let take = match card {
        true => {
            let leave = say.unwrap_or_else(|| "\"{chest-card}\"".into());
            format!("(if (has {CARD_CASE}) {take} (do (open) (say {leave})))")
        }
        false => take,
    };
    // Locked with a code, the buttons to press.
    let take = match props.get("code") {
        Some(StringValue(code)) => {
            format!("(code \"{{chest-code}}\" (({code}) {take}) (else (say \"{{chest-shut}}\")))")
        }
        None => take,
        _ => return Err("code must be buttons, as in (code …)".into()),
    };
    // A mimic is beaten first; its lid lifts now and then, for whoever's
    // watching, and Scan reads what it's thinking.
    let (take, more) = match props.get("monster") {
        Some(StringValue(monster)) if !container => (
            format!(
                "(do (fight {} {monster} deadly) (when (success) {take}))",
                object.name
            ),
            format!(
                "(on start (loop (when {flag} (end)) (one-of (wait 400) (wait 600) (wait 800)) \
                 (open) (wait 8) (close))) (on cast scan (think \"{{chest-mimic}}\"))"
            ),
        ),
        None => (take, String::new()),
        _ => return Err("monster must name one, on an object with chest".into()),
    };
    let source = format!("(on interact (if {flag} (say \"{{chest-empty}}\") {take})) {more}");
    let script = ctx.compile(&source, None)?;
    ctx.note(&format!("{map}.tmx, chest {}", object.id()), &script);
    let opened = ctx.flags.id(&flag);
    if !container {
        let feet = (object.x as i32, object.y as i32);
        let sprite = "Sprite::Chest { open: false }";
        let looks = Looks::default();
        return npc_def(
            object,
            ctx,
            sprite,
            looks,
            Some(opened),
            None,
            None,
            feet,
            level,
            "Down",
            &script,
        );
    }
    let gone = Looks {
        gone: Some(opened),
        ..Looks::default()
    };
    let Some(tile) = object.get_tile() else {
        let (sprite, feet) = hidden(object);
        return npc_def(
            object, ctx, &sprite, gone, None, None, None, feet, level, "Down", &script,
        );
    };
    let sprite = tile_sprite(object, &tile, tile.id(), (false, false), ctx)?;
    let looks = match props.get("open") {
        Some(IntValue(open)) if *open >= 0 => Looks {
            opened: Some(tile_sprite(
                object,
                &tile,
                *open as u32,
                (false, false),
                ctx,
            )?),
            ..Looks::default()
        },
        None => gone,
        _ => return Err("open must be an int, a tile's id in its tileset".into()),
    };
    let chest = looks.opened.is_some().then_some(opened);
    let feet = (object.x as i32 + 8, object.y as i32 - 2);
    npc_def(
        object, ctx, &sprite, looks, chest, None, None, feet, level, "Down", &script,
    )
}

/// A garden square: a tile object or a 16×16 rectangle with a `plot`
/// property saying what's on it at first: "" for nothing (a rectangle), an
/// item to pick, or "bush" to burn or smash with a scroll; both tile objects
/// showing it. And an optional `then`, commands for once it's gone. Seeds
/// planted there are ripe after a night's sleep; left bare for
/// `WEEDS_NIGHTS` nights, it grows weeds, pulled out by hand.
pub fn convert_plot(
    object: &tiled::Object,
    level: u8,
    map: &str,
    ctx: &mut Context,
) -> Result<String, String> {
    use tiled::PropertyValue::StringValue;
    let props = &object.properties;
    let Some(StringValue(start)) = props.get("plot") else {
        return Err("plot must be a string: \"\", an item or \"bush\"".into());
    };
    let then = match props.get("then") {
        Some(StringValue(commands)) => commands.as_str(),
        None => "",
        _ => return Err("then must be script commands".into()),
    };
    let (x, y) = (object.x as i32, object.y as i32);
    let (tile, feet) = match (object.get_tile(), &object.shape) {
        (Some(tile), _) if !start.is_empty() => {
            let n = ctx.atlas.add(
                tile.get_tileset(),
                tile.id(),
                Turn::from(&*tile),
                &mut ctx.images,
            );
            (Some(n), (x + 8, y - 2))
        }
        (None, tiled::ObjectShape::Rect { width, height })
            if start.is_empty() && *width == 16.0 && *height == 16.0 =>
        {
            (None, (x + 8, y + 14))
        }
        _ => return Err("an empty plot is a 16×16 rectangle, others tile objects".into()),
    };

    let flag = format!("plot:{map}:{}", object.id());
    let ripe = format!("{flag}:ripe");
    let weeds = format!("{flag}:weeds");
    let seeds: Vec<(String, String, String, u8)> = ctx
        .items
        .iter()
        .filter_map(|item| match &item.effect {
            script::Effect::Seed => Some((
                item.id.clone(),
                format!("{flag}:{}", item.id),
                item.grows.clone().unwrap_or_default(),
                item.yields.unwrap_or(1),
            )),
            _ => None,
        })
        .collect();
    let mut harvest = String::new();
    let mut growing = Vec::new();
    let mut have = Vec::new();
    let mut plant = String::new();
    for (seed, planted, crop, n) in &seeds {
        harvest += &format!("(when {planted} (clear {planted}) (give ({crop} {n})))");
        growing.push(planted.clone());
        have.push(format!("(has {seed})"));
        plant += &format!("({seed} (take {seed} 1) (set {planted}) (say \"{{soil-planted}}\"))");
    }
    // Care, cast or its scroll, ripens it at once, asked for after "Something's
    // growing", or with Y; and any other spell with `(map ripen)`.
    let (ripeners, _) = ctx.map_spells(script::OnMapSpell::Ripen);
    let ripeners = ripeners.iter().map(|&n| &ctx.skills[n].id);
    let (mut can, mut arms) = (String::new(), String::new());
    for spell in ripeners {
        can += &format!("(can-cast {spell}) ");
        arms += &format!("({spell} (set {ripe}) (say \"{{soil-ripened}}\")) ");
    }
    let care = format!("(when (or {can}) (take-spell))");
    let care_ask = format!(
        "(when (and (not {ripe}) (or {})) (take-spell {arms} (else)))",
        growing.join(" "),
    );
    let empty = format!(
        "(if {weeds} (do (clear {weeds}) (say \"{{soil-weeds}}\")) \
         (if {ripe} (do {harvest} (clear {ripe})) \
         (if (or {}) (do (say \"{{soil-growing}}\") {care}) \
         (if (or {}) (pick-item \"{{soil-ask}}\" {plant} (else)) (say \"{{soil}}\")))))",
        growing.join(" "),
        have.join(" "),
    );
    let source = match start.as_str() {
        "" => format!("(on interact {empty}) (on cast {care_ask})"),
        "bush" => format!(
            "(on interact (if {flag} {empty} (do \
             (say \"{{bush}}\") \
             (take-spell)))) \
             (on cast (if {flag} {care_ask} \
             (take-spell (fire (set {flag}) (say \"{{bush-burns}}\") {then}) \
             (rock (set {flag}) (say \"{{bush-smashed}}\") {then}) \
             (else))))"
        ),
        item => {
            if !ctx.items.iter().any(|i| i.id == item) {
                return Err(format!("unknown item {item}"));
            }
            format!(
                "(on interact (if {flag} {empty} (do (set {flag}) (give {item}) {then}))) \
                 (on cast (when {flag} {care_ask}))"
            )
        }
    };
    let script = ctx.compile(&source, None)?;
    let here = format!("{}.tmx, a plot", ctx.map);
    ctx.note(&here, &script);
    let start = tile.map(|tile| (tile, ctx.flags.id(&flag)));
    let seeds: Vec<String> = seeds
        .iter()
        .map(|(_, planted, crop, _)| {
            let icon = format!("ICON_{}", crop.to_uppercase().replace('-', "_"));
            format!("({}, &{icon})", ctx.flags.id(planted))
        })
        .collect();
    let idle = [1, 2].map(|bit| ctx.flags.id(&format!("{flag}:idle{bit}")));
    ctx.plots.push(format!(
        "Plot {{ start: {start:?}, seeds: &[{}], ripe: {}, weeds: {}, idle: {idle:?} }}",
        seeds.join(", "),
        ctx.flags.id(&ripe),
        ctx.flags.id(&weeds),
    ));
    let plot = ctx.plots.len() - 1;
    let sprite = match tile {
        Some(n) => format!("Sprite::Tile({n})"),
        None => "Sprite::Soil(None)".into(),
    };
    npc_def(
        object,
        ctx,
        &sprite,
        Looks::default(),
        None,
        Some(plot),
        None,
        feet,
        level,
        "Down",
        &script,
    )
}

/// Whether a point is a small dot that glints, something to find there.
fn twinkles(object: &tiled::Object) -> bool {
    let on = tiled::PropertyValue::BoolValue(true);
    object.properties.get("twinkle") == Some(&on)
}

/// Something invisible to talk to, drawn by the map: a point, or a
/// rectangle that's in the way and there to talk to all over; or a point
/// that twinkles. Its sprite and feet.
pub fn hidden(object: &tiled::Object) -> (String, (i32, i32)) {
    let (x, y) = (object.x as i32, object.y as i32);
    match object.shape {
        tiled::ObjectShape::Rect { width, height } => {
            let (w, h) = (width as i32, height as i32);
            (
                format!("Sprite::Hidden(Size::new({w}, {h}))"),
                (x + w / 2, y + h - 2),
            )
        }
        _ if twinkles(object) => ("Sprite::Dot".into(), (x, y)),
        _ => ("Sprite::Hidden(HITBOX.size)".into(), (x, y)),
    }
}

/// A sign: an object with a `sign` property, the text shown when the player
/// reads it. The sign itself is drawn by the map.
pub fn convert_sign(
    object: &tiled::Object,
    level: u8,
    ctx: &mut Context,
) -> Result<String, String> {
    let Some(tiled::PropertyValue::StringValue(text)) = object.properties.get("sign") else {
        return Err("sign must be a string".into());
    };
    let script = ctx.compile(&format!("(on interact (say {text:?}))"), None)?;
    let here = format!("{}.tmx, a sign", ctx.map);
    ctx.note(&here, &script);
    let (sprite, feet) = hidden(object);
    npc_def(
        object,
        ctx,
        &sprite,
        Looks::default(),
        None,
        None,
        None,
        feet,
        level,
        "Down",
        &script,
    )
}

/// A test as a `TestDef` expression: its script steps (and expects of
/// script conditions) an NPC of its own's `(on event step-n …)`, see
/// `script::Test::compile`; the rest steps the game plays, the places,
/// skills and songs they name found.
pub fn test_code(pending: &Pending, parts: &MapParts, ctx: &mut Context) -> Result<String, String> {
    use script::{Place, TestDoes};
    let Pending { test, file, .. } = pending;
    let script = ctx
        .compile_test(test, &pending.dir, &pending.props)
        .map_err(|e| format!("{file}: {e}"))?;
    ctx.uses.note(file, &script);
    let place = |place: &Place| match place {
        Place::Tile(x, y) => Ok(format!(
            "Target::Point(Point::new({}, {}))",
            x * 16 + 8,
            y * 16 + 14
        )),
        Place::Named(name) => match parts.points.get(name) {
            Some(((x, y), _)) => Ok(format!("Target::Point(Point::new({x}, {y}))")),
            None if parts.names.contains(name) => Ok(format!("Target::Npc({name:?})")),
            None => Err(format!("{}: no one or point named {name}", parts.name)),
        },
    };
    // Checked by compiling.
    let skill = |id: &str| ctx.skills.iter().position(|s| s.id == id).unwrap();
    let song = |id: &str| ctx.songs.iter().position(|s| s.id == id).unwrap();
    let mut steps = Vec::new();
    for (k, step) in test.steps.iter().enumerate() {
        let does = match &step.does {
            TestDoes::Script(_) => Ok(format!("Does::Script(\"step-{k}\")")),
            TestDoes::Expect(_) => Ok(format!("Does::Holds(\"step-{k}\")")),
            TestDoes::Exit(dir) => Ok(format!("Does::Exit(Dir::{dir:?})")),
            TestDoes::At(p) => place(p).map(|t| format!("Does::At({t})")),
            TestDoes::WalkTo(p) => place(p).map(|t| format!("Does::WalkTo({t})")),
            TestDoes::Interact => Ok("Does::Interact".into()),
            TestDoes::Answer(choice) => Ok(format!("Does::Answer({choice:?})")),
            TestDoes::Press(button, ticks) => Ok(format!("Does::Press({button}, {ticks})")),
            TestDoes::Push(dir) => Ok(format!("Does::Push(Dir::{dir:?})")),
            TestDoes::Wait(ticks) => Ok(format!("Does::Wait({ticks})")),
            TestDoes::Cast(id) => Ok(format!("Does::Cast({})", skill(id))),
            TestDoes::Play(id) => Ok(format!("Does::Play({})", song(id))),
            TestDoes::Tune(notes) => Ok(format!("Does::Tune(&{notes:?})")),
            TestDoes::Offer(n) => Ok(format!("Does::Offer({n})")),
            TestDoes::Enter(code) => Ok(format!("Does::Enter(&{code:?})")),
            TestDoes::Errand(id, done, want) => {
                ctx.done.push((id.clone(), file.clone()));
                Ok(format!("Does::Errand({}, {done}, {want})", errand_name(id)))
            }
            TestDoes::Goal(title, want) => Ok(format!("Does::Goal({title:?}, {want})")),
            TestDoes::Shot(name) => Ok(format!("Does::Shot({name:?})")),
            TestDoes::Learn {
                skill: id,
                mastered,
                who,
            } => {
                let who = who
                    .as_ref()
                    .map(|who| ctx.characters.iter().position(|c| c.id == *who).unwrap());
                Ok(format!(
                    "Does::Learn {{ skill: {}, mastered: {mastered}, who: {who:?} }}",
                    skill(id)
                ))
            }
            TestDoes::LearnSong(id) => Ok(format!("Does::LearnSong({})", song(id))),
            TestDoes::NoMonsters => Ok("Does::NoMonsters".into()),
            TestDoes::Seed(n) => Ok(format!("Does::Seed({n})")),
            TestDoes::Pick(id) => Ok(format!("Does::Pick({})", ctx.item_index(id))),
            TestDoes::Wear(id) => Ok(format!("Does::Wear({})", ctx.item_index(id))),
            TestDoes::Wound(hp) => Ok(format!("Does::Wound({hp})")),
            TestDoes::Sleep => Ok("Does::Sleep".into()),
            TestDoes::Fight(win) => Ok(format!("Does::Fight({win})")),
            TestDoes::TakeUp(word) => Ok(format!("Does::TakeUp({word:?})")),
            TestDoes::Simon(win) => Ok(format!("Does::Simon({win})")),
            TestDoes::Cards(won) => Ok(format!("Does::Cards({won:?})")),
            TestDoes::Dice(won) => Ok(format!("Does::Dice({won})")),
            TestDoes::FullHp(want) => Ok(format!("Does::FullHp({want})")),
            TestDoes::Foes(n, want) => Ok(format!("Does::Foes({n}, {want})")),
            TestDoes::Offers(text, want) => Ok(format!("Does::Offers({text:?}, {want})")),
            TestDoes::Said(text, want) => Ok(format!("Does::Said({text:?}, {want})")),
            TestDoes::Thought(text, want) => Ok(format!("Does::Thought({text:?}, {want})")),
            TestDoes::OnMap(id, want) => Ok(format!("Does::OnMap({id:?}, {want})")),
            TestDoes::Sells(id, want) => Ok(format!("Does::Sells({}, {want})", ctx.item_index(id))),
            TestDoes::Up(what, want) => Ok(format!("Does::Up({what:?}, {want})")),
        };
        let does =
            does.map_err(|e| format!("{file}: line {}: test {:?}: {e}", step.line, test.name))?;
        steps.push(format!(
            "Step {{ line: {}, source: {:?}, does: {does} }}",
            step.line.line, step.source
        ));
    }
    let ops = ops_code(&script, ctx, &Giver::default()).join(", ");
    // Beside its NPC, or at the map's entrance for a map's own.
    let start = match &pending.me {
        Some(me) => format!("Start::Beside({me:?})"),
        None => match parts.points.get("entrance") {
            Some(((x, y), _)) => format!("Start::At(Point::new({x}, {y}))"),
            None => return Err(format!("{file}: a map's own tests start at its entrance")),
        },
    };
    Ok(format!(
        "TestDef {{ name: {:?}, file: {file:?}, line: {}, map: {:?}, start: {start}, \
         probe: NpcDef {{ ops: &[{ops}], start: {:?}, talk: {:?}, touch: {:?}, events: &{:?}, ..NpcDef::PROBE }}, \
         steps: &[{}] }}",
        test.name,
        test.line.line,
        parts.name,
        script.start,
        script.talk,
        script.touch,
        script.events,
        steps.join(", ")
    ))
}

/// A `NpcDef` expression. Also reads the object's optional `when` (a flag:
/// only there while it's set), `away` (a flag: gone while it's set, until a
/// night's sleep clears it) and, for monsters, `defeated` (a flag set when
/// it's beaten; gone for good then, unless it has `away`, set too).
#[allow(clippy::too_many_arguments)] // one per field
pub fn npc_def(
    object: &tiled::Object,
    ctx: &mut Context,
    sprite: &str,
    looks: Looks,
    chest: Option<u16>,
    plot: Option<usize>,
    monster: Option<u16>,
    (x, y): (i32, i32),
    level: u8,
    facing: &str,
    script: &script::Script,
) -> Result<String, String> {
    let name = &object.name;
    // Others strike theirs once the whole map's read.
    ctx.with.extend(stances(&script.ops).1);
    let place = format!("{}.tmx, object {}", ctx.map, object.id());
    let mut flag = |key: &str| match object.properties.get(key) {
        Some(tiled::PropertyValue::StringValue(flag)) => {
            ctx.uses.add(flag, Does::Asks, place.clone());
            if matches!(key, "defeated" | "away") {
                ctx.uses.add(flag, Does::Sets, place.clone());
            }
            Ok(Some(ctx.flags.id(flag)))
        }
        None => Ok(None),
        _ => Err(format!("{key} must be a string, a flag's name")),
    };
    let when = flag("when")?;
    let unless = match (flag("unless")?, looks.gone) {
        (Some(_), Some(_)) => return Err("contains without open has its own unless".into()),
        (unless, gone) => unless.or(gone),
    };
    let opened = looks.opened.map_or("None".into(), |s| format!("Some({s})"));
    let poses = looks.poses.map_or("None".into(), |p| format!("Some(&{p})"));
    let reflection = (looks.reflection).map_or("None".into(), |s| format!("Some({s})"));
    let defeated = flag("defeated")?;
    let away = flag("away")?;
    if let Some(away) = away
        && !ctx.away.contains(&away)
    {
        ctx.away.push(away);
    }
    let reach = match object.properties.get("reach") {
        Some(tiled::PropertyValue::IntValue(n)) => u8::try_from(*n).map_err(|_| "bad reach")?,
        // Monsters see as far as their kind.
        None if let Some(m) = monster => ctx.monsters[usize::from(m)].sight,
        None => 0,
        _ => return Err("reach must be an int, in tiles".into()),
    };
    let ambush = match object.properties.get("ambush") {
        Some(tiled::PropertyValue::BoolValue(b)) => *b,
        None => false,
        _ => return Err("ambush must be a bool".into()),
    };
    let random = match object.properties.get("random") {
        Some(tiled::PropertyValue::BoolValue(b)) => *b,
        None => false,
        _ => return Err("random must be a bool".into()),
    };
    let brave = match object.properties.get("brave") {
        Some(tiled::PropertyValue::BoolValue(b)) => *b,
        None => false,
        _ => return Err("brave must be a bool".into()),
    };
    let glows = match object.properties.get("glows") {
        Some(tiled::PropertyValue::IntValue(n @ 1..=99)) => *n,
        None => 0,
        _ => return Err("glows must be an int, 1 to 99 pixels".into()),
    };
    // There only while Scan★ reveals it.
    let secret = match object.properties.get("secret") {
        Some(tiled::PropertyValue::BoolValue(b)) => *b,
        None => false,
        _ => return Err("secret must be a bool".into()),
    };
    if object.properties.contains_key("twinkle") && sprite != "Sprite::Dot" {
        return Err("twinkle is for a point, a bool, true".into());
    }
    // A block to push, on to plates.
    let push = match object.properties.get("push") {
        Some(tiled::PropertyValue::BoolValue(b)) if object.get_tile().is_some() => *b,
        None => false,
        _ => return Err("push must be a bool, on a tile object".into()),
    };
    // The item a name holds.
    let shows = match object.properties.get("icon") {
        Some(tiled::PropertyValue::StringValue(name)) if name.starts_with(script::HERE) => {
            ctx.uses.add(name, Does::Asks, place);
            Some(ctx.flags.held(name, script::Held::Item)?)
        }
        _ => None,
    };
    let plot = plot.map_or("None".into(), |n| format!("Some(&PLOT_{n})"));
    if monster.is_none() && (defeated.is_some() || reach > 0 || ambush || random || brave) {
        return Err("only monsters can have defeated, reach, ambush, brave or random".into());
    }
    let giver = Giver {
        name: capital(name),
        id: format!("{}:{}", ctx.map, object.id()),
        face: ctx.face(object),
        // Where whoever talks to them stands.
        before: (x, y + TILE as i32),
    };
    let ops = ops_code(script, ctx, &giver);
    let lines = lines_code(script, &format!("{}.tmx, {name}", ctx.map));
    // Across the table, in a game of dice.
    let plays = (script.ops.iter()).any(|op| matches!(op, script::Op::Dice { .. }));
    let bust = match ctx.face(object).filter(|_| plays) {
        Some((sheet, path)) => {
            let sheet = sheet.replace("FACE_", "BUST_");
            ctx.sheets.insert(sheet.clone(), path);
            format!("Some(&{sheet})")
        }
        None => "None".into(),
    };
    // What A does at it, unless its script says.
    let has = |keys: &[&str]| keys.iter().any(|&key| object.properties.contains_key(key));
    let does = |op: script::Op| script.ops.contains(&op);
    let interact = match &script.hint {
        Some(word) => word.as_str(),
        None if chest.is_some() && !has(&["contains"]) => "OPEN",
        None if has(&["sprite", "animal", "monster"]) => "TALK",
        None if has(&["sign"]) => "READ",
        None if has(&["icon", "twinkle"]) => "TAKE",
        None if does(script::Op::Sleep) => "REST",
        None if does(script::Op::Save) => "SAVE",
        None => "LOOK",
    };
    Ok(format!(
        "NpcDef {{ name: {name:?}, sprite: {sprite}, poses: {poses}, reflection: {reflection}, chest: {chest:?}, opened: {opened}, plot: {plot}, monster: {monster:?}, \
         feet: Point::new({x}, {y}), level: {level}, \
         dir: Dir::{facing}, ops: &[{}], {lines} start: {:?}, talk: {:?}, touch: {:?}, events: &{:?}, \
         when: {when:?}, unless: {unless:?}, away: {away:?}, defeated: {defeated:?}, reach: {reach}, ambush: {ambush}, brave: {brave}, random: {random}, \
         push: {push}, secret: {secret}, glows: {glows}, shows: {shows:?}, bust: {bust}, a: {interact:?} }}",
        ops.join(", "),
        script.start,
        script.talk,
        script.touch,
        script.events,
    ))
}

/// An NPC nobody sees, nowhere, running `script`: a map's `init`, the
/// start screen's.
pub fn hidden_npc(name: &str, script: &script::Script, ctx: &mut Context) -> String {
    let ops = ops_code(script, ctx, &Giver::default()).join(", ");
    let lines = lines_code(script, &format!("{}.tmx, {name}", ctx.map));
    format!(
        "NpcDef {{ name: {name:?}, sprite: Sprite::Hidden(Size::zero()), poses: None, reflection: None, chest: None, \
         opened: None, plot: None, monster: None, feet: Point::new(-64, -64), level: 0, dir: Dir::Down, \
         ops: &[{ops}], {lines} start: {:?}, talk: {:?}, touch: {:?}, events: &{:?}, when: None, \
         unless: None, away: None, defeated: None, reach: 0, ambush: false, brave: false, random: false, \
         push: false, secret: false, glows: 0, shows: None, bust: None, a: \"\" }}",
        script.start, script.talk, script.touch, script.events,
    )
}

/// `name` with a capital: "fisher" → "Fisher".
pub fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// A favour's name in code, for `(done id)`.
pub fn errand_name(id: &str) -> String {
    format!("ERRAND_{}", id.to_uppercase().replace('-', "_"))
}

/// Which line of a script begins at which op, as `NpcDef`'s field for dev
/// builds: the script's own are in `file`, or the one it was written in.
/// And the codes it tells, for tests.
pub fn lines_code(script: &script::Script, file: &str) -> String {
    let lines: Vec<String> = (script.lines.iter())
        .map(|line| {
            let file = Some(line.file.as_str())
                .filter(|f| !f.is_empty())
                .unwrap_or(file)
                .replace('\\', "/");
            format!(
                "({}, crate::trace::Line {{ file: {file:?}, line: {}, column: {}, text: {:?} }})",
                line.op, line.at.line, line.at.column, line.text
            )
        })
        .collect();
    let codes: Vec<String> = (script.codes.iter())
        .map(|(op, code)| format!("({op}, &{code:?})"))
        .collect();
    format!(
        "#[cfg(debug_assertions)] lines: &[{}], #[cfg(test)] codes: &[{}],",
        lines.join(", "),
        codes.join(", ")
    )
}

/// A script's ops as code, what they name numbered: warps, resolved once
/// all maps are read, music; what it notes in the journal is `giver`'s.
pub fn ops_code(script: &script::Script, ctx: &mut Context, giver: &Giver) -> Vec<String> {
    let numbers: Vec<usize> = (script.names.iter())
        .map(|name| match name {
            script::Name::Place { map, point } => {
                position_or_push(&mut ctx.warps, (map.clone(), point.clone()))
            }
            script::Name::Point(point) => {
                position_or_push(&mut ctx.warps, (ctx.map.clone(), point.clone()))
            }
            script::Name::Line(line) => {
                position_or_push(&mut ctx.lines, (ctx.map.clone(), line.clone()))
            }
            script::Name::Track(name) => {
                let track = ctx.track(name);
                track
                    .unwrap_or_else(|e| panic!("(music {name:?}): {e}"))
                    .into()
            }
            script::Name::Errand(errand) => ctx.errand(errand, giver),
            script::Name::Done(id) => {
                position_or_push(&mut ctx.done, (id.clone(), ctx.map.clone()))
            }
        })
        .collect();
    (script.ops.iter())
        .map(|&(mut op)| {
            // Favours done are numbered in the end, by the name of their const.
            if let script::Op::Done(n) = op {
                let (id, _) = &ctx.done[numbers[usize::from(n)]];
                return format!("Op::Done({} as u16)", errand_name(id));
            }
            if let script::Op::Warp(n)
            | script::Op::WakeAt(n)
            | script::Op::Lead(n)
            | script::Op::WalkTo(n)
            | script::Op::RunTo(n)
            | script::Op::Spark(n)
            | script::Op::Music(Some(n))
            | script::Op::Errand(n) = &mut op
            {
                *n = numbers[usize::from(*n)] as u16;
            }
            if let script::Op::SetSpot { place, .. }
            | script::Op::WarpSpot {
                otherwise: place, ..
            } = &mut op
            {
                *place = numbers[usize::from(*place)] as u16;
            }
            if let script::Op::Waypoint(n) = &mut op {
                assert!(!giver.id.is_empty(), "(waypoint) is for somebody on a map");
                let waypoint = Waypoint {
                    map: ctx.map.clone(),
                    at: giver.before,
                    flag: ctx.flags.id(&format!("place:{}", giver.id)),
                };
                *n = position_or_push(&mut ctx.waypoints, waypoint) as u16;
            }
            if let script::Op::Steals { pockets, .. } = &mut op {
                let who = script::hash(giver.id.as_bytes());
                *pockets = Box::leak(Box::new(script::Pockets { who, ..**pockets }));
            }
            script::rust(&op)
        })
        .collect()
}

/// Where `what` is in `list`, put there if it isn't.
pub fn position_or_push<T: PartialEq>(list: &mut Vec<T>, what: T) -> usize {
    let found = list.iter().position(|t| *t == what);
    found.unwrap_or_else(|| {
        list.push(what);
        list.len() - 1
    })
}
