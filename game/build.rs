//! Converts assets at build time:
//! - sprite sheets listed in `SPRITES` become `Sheet` statics,
//! - every Tiled map `maps/*.tmx` becomes a `MapData` static named after the
//!   file (`village.tmx` → `VILLAGE`), listed in `MAPS`. All tiles used by
//!   the maps are packed into one atlas, `TILES`, so unused parts of the
//!   tilesets cost no flash.
//!   See `maps/README.md` for how layers and objects are interpreted.
//!
//! Images are stored as RGB565 (little endian) with a colour key for
//! transparency.

use std::{
    collections::HashMap,
    env,
    fmt::Write as _,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    rc::Rc,
};

use ui::pictures::{
    self, GOLD, ITEM_ICONS, Image, KEY_ICONS, OWN, PACK, cut_out, rgb565, tinted, to_bytes, trimmed,
};

/// Character sprite sheets, by name of the folder. Paths below are in the
/// assets, see `asset`.
const CHARACTERS: &str = "Actor/Character";
const ANIMALS: &str = "Actor/Animal";
const MONSTERS: &str = "Actor/Monster";
const BOSSES: &str = "Actor/Boss";
const FX: &str = "FX";
/// A card, in notes for cards.
const CARD: &str = "Items/Object/Card.png";
/// The journal, in notes of something new in it.
const JOURNAL: &str = "Items/Object/Book.png";
/// A rock on the card game's board.
const ROCK: &str = "Items/Resource/Rock.png";
/// Liar's dice: the dice, a cup, who plays, see `src/dice/draw.rs`.
const DICE: &str = "Ui/Dice.png";
/// A weapon's board with tiles on it, small.
const BOARD: &str = "Ui/Board.png";
/// A falling leaf's turns, side by side.
const LEAF: &str = "FX/Particle/Leaf.png";
/// Weather: rain falling and splashing, three frames each; and a cloud,
/// its shape the shadow's.
const RAIN: &str = "FX/Particle/Rain.png";
const RAIN_FLOOR: &str = "FX/Particle/RainOnFloor.png";
/// Snowflakes, small to big, then melting.
const SNOW: &str = "FX/Particle/Snow.png";
const CLOUD: &str = "FX/Particle/Clouds.png";
/// Set on the days it rains, on maps with `rain`; or snows hard, on those
/// with `snow`.
const RAINING: &str = "raining";
/// The item that holds cards, by its name in `items.lisp`.
const CARD_CASE: &str = "card-case";
/// Plays songs, see `src/flute.rs`.
const PAN_FLUTE: &str = "pan-flute";
/// Fishing: the rod that lets the player fish, and the bait one cast uses
/// up. What's caught is each `fishing` rectangle's `catches`.
const FISHING_ROD: &str = "fishing-rod";
/// What shows what was caught where, the waters' `water`.
const FISHING_LOG: &str = "fishing-log";
const BAIT: &str = "worms";
/// Has what's been cooked, to cook from.
const COOKBOOK: &str = "cookbook";
/// Shows what scrolls are written in, and opens a weapon's boards.
const TILE_BAG: &str = "tile-bag";
/// What a slot has in it where tiles are laid: a scroll of one's own.
const OWN_SCROLL: &str = "own-scroll";
/// Bubbles over the player: waiting for a bite, and a bite.
const EMOTE_WAIT: &str = "Ui/Emote/emote20.png";
const EMOTE_BITE: &str = "Ui/Emote/emote22.png";
/// Over someone lost in a song.
const EMOTE_MUSIC: &str = "Ui/Emote/Music.png";
/// Bubbles in battle: someone stunned, burning, slowed, shocked, poisoned; a
/// party member eating their favorite food.
const EMOTE_BATTLE: [(&str, &str); 6] = [
    ("EMOTE_STUN", "emote3"),
    ("EMOTE_BURN", "emote19"),
    ("EMOTE_SLOW", "emote28"),
    ("EMOTE_SHOCK", "emote21"),
    ("EMOTE_POISON", "emote15"),
    ("EMOTE_HEART", "emote27"),
];
/// The start screen's script.
const START_SCRIPT: &str = "start.lisp";
const CHEST: &str = "Items/Treasure/BigTreasureChest.png";
/// The snake's money, a scale.
/// A limit break's, to ring.
const BELL: &str = "Items/Gear/Bell.png";
/// Icons for dishes' boosts in battle.
const BOOST_ICONS: [(&str, &str); 5] = [
    ("BOOST_HASTE", "Ui/Boost/Haste.png"),
    ("BOOST_GUARD", "Ui/Boost/Guard.png"),
    ("BOOST_POWER", "Ui/Boost/Power.png"),
    ("BOOST_REGEN", "Ui/Boost/Regen.png"),
    ("BOOST_FOCUS", "Ui/Boost/Focus.png"),
];
/// Garden plots: dug soil, its front edge over what grows, a sprout and
/// weeds.
const GARDEN: [(&str, &str); 4] = [
    ("HOLE", "Backgrounds/Garden/Hole.png"),
    ("HOLE_FRONT", "Backgrounds/Garden/HoleFront.png"),
    ("SPROUT", "Backgrounds/Garden/Sprout.png"),
    ("WEEDS", "Backgrounds/Garden/Weeds.png"),
];

#[path = "build/audio.rs"]
mod audio;
#[path = "build/content.rs"]
mod content;
#[path = "build/context.rs"]
mod context;
#[path = "build/grown.rs"]
mod grown;
#[path = "build/images.rs"]
mod images;
#[path = "build/look.rs"]
mod look;
#[path = "build/maps.rs"]
mod maps;
#[path = "build/props.rs"]
mod props;
#[path = "build/shade.rs"]
mod shade;
#[path = "build/uses.rs"]
mod uses;
#[path = "build/world.rs"]
mod world;

use context::*;
use images::*;
use maps::*;
use script::{MAX_NPCS, TRANSPARENT};

/// Longest item name: what fits next to the icon and the count in the item
/// list (only just, with ten or more), and in a "Got" note.
const MAX_ITEM_NAME: usize = 12;

const TILE: u32 = 16;

/// The numbers flags and items have in saves.
const SAVED: &str = "saved.lisp";

/// The lists of the game's content, and the start screen's script.
const LISTS: [&str; 13] = [
    "items.lisp",
    "party.lisp",
    "cast.lisp",
    "consts.lisp",
    "monsters.lisp",
    "cards.lisp",
    "skills.lisp",
    "anims.lisp",
    "songs.lisp",
    "habits.lisp",
    SAVED,
    START_SCRIPT,
    uses::WORLD,
];

fn main() {
    for file in LISTS.iter().chain(&["assets", "maps"]) {
        println!("cargo:rerun-if-changed={file}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut ctx = Context::read();

    let mut code = String::new();
    code += &content::characters(&mut ctx);
    code += &content::monsters(&mut ctx);
    let battle = ctx.track_named("battle-music");
    writeln!(code, "pub const BATTLE_MUSIC: u8 = {battle};").unwrap();
    let cards = ctx.track_named("card-music");
    writeln!(code, "pub const CARD_MUSIC: u8 = {cards};").unwrap();
    writeln!(code, "/// The player on the map: the first character.\npub const NINJA: &Sheet = CHARACTERS[0].sprite;").unwrap();
    look::pictures(&mut ctx);
    code += &look::cloud();
    code += &look::signs(&ctx, &out);
    writeln!(
        code,
        "/// Set on the days it rains, or snows hard.\npub const RAINING: u16 = {};",
        ctx.flags.id(RAINING)
    )
    .unwrap();
    code += &look::emotes(&mut ctx);
    code += &content::anims_code(&ctx.anims);
    content::effect_sheets(&mut ctx);
    code += &content::cards(&mut ctx);
    code += &content::songs(&mut ctx);
    code += &content::items(&mut ctx, &out);
    code += &content::skills(&ctx);
    code += &content::habits(&ctx);
    let ids: Vec<&str> = ctx.characters.iter().map(|c| c.id.as_str()).collect();
    writeln!(code, "pub static CHARACTER_IDS: &[&str] = &{ids:?};").unwrap();

    // Maps in folders too, one per location if you like; named by their
    // file names alone, so those are unique, and in their order, so saves
    // keep finding them when they move.
    let mut maps = files(Path::new("maps"), &["tmx"]);
    let stem = |path: &PathBuf| path.file_stem().unwrap().to_owned();
    maps.sort_by_key(stem);
    for pair in maps.windows(2) {
        if stem(&pair[0]) == stem(&pair[1]) {
            panic!(
                "{} and {}: maps need names of their own",
                pair[0].display(),
                pair[1].display()
            );
        }
    }
    let maps: Vec<MapParts> = maps.iter().map(|path| parse_map(path, &mut ctx)).collect();
    // The first shape of shade is none.
    ctx.shades.push([0; 16]);
    for map in &maps {
        let shade = shade::shade(map, &mut ctx);
        code += &map_code(map, &maps, &shade, &ctx.monsters);
    }
    code += &grown::code(&maps, &mut ctx);
    code += &world::start_screen(&mut ctx);
    code += &world::item_scripts(&mut ctx);
    let cells = maps.iter().map(|m| m.width * m.height).max().unwrap_or(0);
    writeln!(
        code,
        "/// Tiles of the biggest map.\npub const MAX_CELLS: usize = {cells};"
    )
    .unwrap();
    code += &world::warps(&ctx, &maps);
    code += &world::waypoints(&ctx, &maps);
    code += &world::errands(&ctx);
    code += &world::lines(&ctx, &maps);
    code += &world::plots(&ctx);
    code += &world::waters(&ctx);
    // Rows of 16 pixels, bit x for pixel x.
    writeln!(code, "pub static SHAPES: &[[u16; 16]] = &{:?};", ctx.shapes).unwrap();
    // Rows of 16 pixels, the highest bit the leftmost.
    writeln!(code, "pub static SHADES: &[[u16; 16]] = &{:?};", ctx.shades).unwrap();
    let names: Vec<String> = maps
        .iter()
        .map(|m| format!("&{}", m.static_name()))
        .collect();
    writeln!(
        code,
        "pub static MAPS: &[&MapData] = &[{}];",
        names.join(", ")
    )
    .unwrap();
    code += &world::tests(&ctx);
    code += &audio::sfx_code(&out);
    code += &audio::tracks_code(&ctx.music, &out);
    code += &audio::ambients_code(&ctx.ambients, &out);

    code += &images::sheets(&mut ctx, &out);
    code += &world::flags(&mut ctx);
    code += &world::numbers(&ctx);
    code += &uses::code(&ctx);
    code += &images::tiles(&ctx.atlas, &out);

    fs::write(out.join("assets.rs"), code).unwrap();
}

/// The data file `file`, its `(include "file")`s in place.
fn included(file: &str) -> script::Included {
    let src = fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let read = |path: &Path| fs::read_to_string(path).map_err(|e| e.to_string());
    let included = script::include(&src, Path::new(""), &read);
    let included = included.unwrap_or_else(|e| panic!("{file}: {e}"));
    for path in &included.files {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    included
}

/// The data file `file` read by `parse`; an error names the file it's in.
fn data<T>(file: &str, parse: impl FnOnce(&str) -> Result<T, String>) -> T {
    let included = included(file);
    parse(&included.src).unwrap_or_else(|e| panic!("{file}: {}", included.locate(e)))
}
