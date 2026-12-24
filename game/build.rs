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

/// Our own pictures and sounds, drawn or changed for the game, at the
/// same paths as in the pack: found first.
const OWN: &str = "assets/starcube";
/// The Ninja Adventure asset pack, as it comes.
const PACK: &str = "assets/ninja-adventure";
/// Character sprite sheets, by name of the folder. Paths below are in the
/// assets, see `asset`.
const CHARACTERS: &str = "Actor/Character";
const ANIMALS: &str = "Actor/Animal";
const MONSTERS: &str = "Actor/Monster";
const BOSSES: &str = "Actor/Boss";
const FX: &str = "FX";
/// Music while fighting, in `audio::AUDIO`'s Musics.
const BATTLE_MUSIC: &str = "17 - Fight";
/// Music for the card game.
const CARD_MUSIC: &str = "27 - Chill";
/// A card, in notes for cards.
const CARD: &str = "Items/Object/Card.png";
/// A rock on the card game's board.
const ROCK: &str = "Items/Resource/Rock.png";
/// A falling leaf's turns, side by side.
const LEAF: &str = "FX/Particle/Leaf.png";
/// Weather: rain falling and splashing, three frames each; and a cloud,
/// its shape the shadow's.
const RAIN: &str = "FX/Particle/Rain.png";
const RAIN_FLOOR: &str = "FX/Particle/RainOnFloor.png";
const CLOUD: &str = "FX/Particle/Clouds.png";
/// Set on the days it rains, on maps with `rain`.
const RAINING: &str = "raining";
/// The item that holds cards, by its name in `items.lisp`.
const CARD_CASE: &str = "card-case";
/// Plays songs, see `src/flute.rs`.
const PAN_FLUTE: &str = "pan-flute";
/// Fishing: the rod that lets the player fish, the bait one cast uses up
/// and what's said without it, and the catch while the player hasn't got it
/// and what's said on landing it. The rest of what's caught is each
/// `fishing` rectangle's `catches`.
const FISHING_ROD: &str = "fishing-rod";
/// The spell that freezes water on the map.
const ICE_SPELL: &str = "ice";
/// The spell that lights a dark map round the party, cast there.
const LIGHT_SPELL: &str = "fire";
const BAIT: &str = "worms";
const NO_BAIT_SAY: &str = "No bait left. The fisher by the river sells worms.";
/// Said casting with bait in the rod's slot and none of it in the bag.
const NO_SLOTTED_BAIT_SAY: &str = "None of the rod's bait left. Change it, or buy some.";
/// Bubbles over the player: waiting for a bite, and a bite.
const EMOTE_WAIT: &str = "Ui/Emote/emote20.png";
const EMOTE_BITE: &str = "Ui/Emote/emote22.png";
/// Bubbles in battle: a monster stunned, burning, slowed, shocked; a party
/// member eating their favorite food.
const EMOTE_BATTLE: [(&str, &str); 5] = [
    ("EMOTE_STUN", "emote3"),
    ("EMOTE_BURN", "emote19"),
    ("EMOTE_SLOW", "emote28"),
    ("EMOTE_SHOCK", "emote21"),
    ("EMOTE_HEART", "emote27"),
];
/// Item icons.
const ITEM_ICONS: &str = "Items";
/// The start screen's script.
const START_SCRIPT: &str = "start.lisp";
const CHEST: &str = "Items/Treasure/BigTreasureChest.png";
const GOLD: &str = "Items/Treasure/GoldCoin.png";
/// The snake's money, a scale.
/// Icons for dishes' boosts in battle.
const BOOST_ICONS: [(&str, &str); 5] = [
    ("BOOST_HASTE", "Ui/Boost/Haste.png"),
    ("BOOST_GUARD", "Ui/Boost/Guard.png"),
    ("BOOST_POWER", "Ui/Boost/Power.png"),
    ("BOOST_REGEN", "Ui/Boost/Regen.png"),
    ("BOOST_FOCUS", "Ui/Boost/Focus.png"),
];
/// Keys on a keypad, `(code …)`, one empty.
const KEY_ICONS: [(&str, &str); 8] = [
    ("KEY_DOWN", "Ui/Input/Keyboard/KeyDown.png"),
    ("KEY_LEFT", "Ui/Input/Keyboard/KeyLeft.png"),
    ("KEY_RIGHT", "Ui/Input/Keyboard/KeyRight.png"),
    ("KEY_UP", "Ui/Input/Keyboard/KeyUp.png"),
    ("KEY_A", "Ui/Input/Keyboard/KeyA.png"),
    ("KEY_X", "Ui/Input/Keyboard/KeyX.png"),
    ("KEY_Y", "Ui/Input/Keyboard/KeyY.png"),
    ("KEY_EMPTY", "Ui/Input/Keyboard/KeyEmpty.png"),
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

/// Must match `MAX_NPCS` in `src/lib.rs`.
const MAX_NPCS: usize = 80;
/// Longest item name: what fits next to the icon and the count in the item
/// list (only just, with ten or more), and in a "Got" note.
const MAX_ITEM_NAME: usize = 12;

const TILE: u32 = 16;

/// Must match `TRANSPARENT` in `src/assets.rs`.
const TRANSPARENT: u16 = 0xF81F;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=maps");

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    println!("cargo:rerun-if-changed=items.lisp");
    println!("cargo:rerun-if-changed=party.lisp");
    println!("cargo:rerun-if-changed=consts.lisp");
    println!("cargo:rerun-if-changed=monsters.lisp");
    println!("cargo:rerun-if-changed=cards.lisp");
    println!("cargo:rerun-if-changed=skills.lisp");
    println!("cargo:rerun-if-changed=anims.lisp");
    println!("cargo:rerun-if-changed=songs.lisp");
    println!("cargo:rerun-if-changed=start.lisp");
    let mut ctx = Context {
        sounds: script::sounds(),
        ..Context::default()
    };
    ctx.items = data("items.lisp", script::items);
    ctx.skills = data("skills.lisp", script::skills);
    script::burn_in(&mut ctx.items, &ctx.skills).unwrap_or_else(|e| panic!("items.lisp: {e}"));
    for item in &ctx.items {
        assert!(
            item.name.len() <= MAX_ITEM_NAME,
            "items.lisp: {:?} is longer than {MAX_ITEM_NAME} letters, too long for the item list",
            item.name
        );
    }
    ctx.cards = data("cards.lisp", script::cards);
    for card in &ctx.cards {
        assert!(
            !ctx.items.iter().any(|item| item.id == card.id),
            "cards.lisp: {} is an item's name too",
            card.id
        );
        assert!(
            card.name.len() <= MAX_ITEM_NAME,
            "cards.lisp: {:?} is longer than {MAX_ITEM_NAME} letters",
            card.name
        );
    }
    let case = ctx.items.iter().position(|item| item.id == CARD_CASE);
    let case = case.unwrap_or_else(|| panic!("items.lisp needs the {CARD_CASE}"));
    ctx.characters = data("party.lisp", script::characters);
    ctx.consts = data("consts.lisp", script::consts);
    ctx.songs = data("songs.lisp", script::songs);
    let defs = script::Defs {
        items: &ctx.items,
        skills: &ctx.skills,
        cards: &ctx.cards,
        characters: &ctx.characters,
        sounds: &ctx.sounds,
        songs: &ctx.songs,
        monsters: &[],
        consts: &ctx.consts,
        dir: None,
        props: &[],
    };
    ctx.monsters = data("monsters.lisp", |src| {
        script::monsters(src, &mut ctx.flags, defs)
    });
    ctx.anims = data("anims.lisp", script::anims);
    (ctx.anims.check(&ctx.skills, &ctx.monsters)).unwrap_or_else(|e| panic!("{e}"));
    let mut code = String::new();
    writeln!(code, "pub static CHARACTERS: &[CharacterDef] = &[").unwrap();
    for c in ctx.characters.clone() {
        // A character's looks, or a monster's: one without poses of its own
        // strikes, falls and cheers as it stands.
        let (sprite, posed) = match ctx.sprite(&c.sprite) {
            Ok(sheet) => (sheet, true),
            Err(e) => match ctx.monster_static(&c.sprite) {
                Ok(sheet) => (sheet, false),
                Err(_) => panic!("party.lisp: {e}, nor in {MONSTERS}"),
            },
        };
        // Poses: attacking (four directions), down, cheering, jumping.
        let [attack, down, cheer, jump] = match posed {
            true => ctx
                .poses(&c.sprite)
                .unwrap_or_else(|e| panic!("party.lisp: {e}")),
            false => [(); 4].map(|_| sprite.clone()),
        };
        // What they start with on, a piece per slot.
        let mut gear = [const { None }; 3];
        for name in &c.gear {
            let found = ctx
                .items
                .iter()
                .enumerate()
                .find(|(_, item)| &item.id == name);
            let Some((
                n,
                script::Item {
                    effect: script::Effect::Equip(slot, ..),
                    ..
                },
            )) = found
            else {
                panic!(
                    "party.lisp: {}'s gear {name} isn't a weapon, armor or accessory in items.lisp",
                    c.id
                );
            };
            let worn = &mut gear[*slot as usize];
            assert!(
                worn.is_none(),
                "party.lisp: {} has two pieces of gear for one slot",
                c.id
            );
            *worn = Some(n);
        }
        let favorite = c.favorite.as_ref().map(|id| {
            let item = ctx.items.iter().position(|i| i.id == *id);
            let edible = item.filter(|&n| ctx.items[n].effect.edible());
            edible.unwrap_or_else(|| panic!("party.lisp: {}'s favorite {id} isn't food", c.id))
        });
        // Scrolls in their weapon's free slots, each one that teaches.
        let weapon = c.gear.iter().find_map(|id| {
            let item = ctx.items.iter().find(|i| i.id == *id)?;
            matches!(item.effect, script::Effect::Equip(script::Slot::Weapon, ..)).then_some(item)
        });
        let free = weapon.map_or(0, |w| usize::from(w.slots) - w.burned.len());
        if c.scrolls.len() > free {
            panic!(
                "party.lisp: {} has {} scrolls, room for {free}",
                c.id,
                c.scrolls.len()
            );
        }
        let scrolls: Vec<(u16, u16)> = (c.scrolls.iter())
            .map(|(id, ap)| {
                let item = ctx
                    .items
                    .iter()
                    .position(|i| i.id == *id && i.teaches.is_some());
                let item =
                    item.unwrap_or_else(|| panic!("party.lisp: {id} isn't a scroll that teaches"));
                (item as u16, *ap)
            })
            .collect();
        writeln!(
            code,
            "    CharacterDef {{ name: {:?}, sprite: &{sprite}, \
             poses: Poses {{ attack: &{attack}, down: &{down}, cheer: &{cheer}, jump: &{jump} }}, hp: {}, max_hp: {}, \
             mp: {}, max_mp: {}, attack: {}, defense: {}, speed: {}, luck: {}, gear: {gear:?}, favorite: {favorite:?}, \
             refuses: &{:?}, affinity: {:?}, scrolls: &{scrolls:?} }},",
            c.name, c.hp, c.max_hp, c.mp, c.max_mp, c.attack, c.defense, c.speed, c.luck, c.refuses, c.affinity
        )
        .unwrap();
    }
    writeln!(code, "];\npub static MONSTERS: &[MonsterDef] = &[").unwrap();
    for m in ctx.monsters.clone() {
        // Its looks go with its NPCs; here they only need to exist.
        ctx.monster_sheet(&m.sprite)
            .unwrap_or_else(|e| panic!("monsters.lisp: {e}"));
        let music = m.music.as_deref().map(|track| {
            ctx.track(track)
                .unwrap_or_else(|e| panic!("monsters.lisp: {e}"))
        });
        let script = &m.script;
        let ops: Vec<String> = script.ops.iter().map(script::rust).collect();
        let sprite = ctx
            .monster_sheet(&m.sprite)
            .unwrap_or_else(|e| panic!("monsters.lisp: {e}"));
        let flinch = ctx
            .monster_flinch(&m.sprite)
            .unwrap_or_else(|e| panic!("monsters.lisp: {e}"));
        let rare = m.rare.as_ref().map(|(kind, chance)| {
            let n = ctx.monsters.iter().position(|other| other.id == *kind);
            (n.expect("checked by the script crate"), *chance)
        });
        let weak_point = (m.weak_point.as_ref()).map(|kind| {
            ctx.monsters
                .iter()
                .position(|other| other.id == *kind)
                .expect("checked")
        });
        let items: Vec<(usize, usize)> = (script.items.iter())
            .map(|(item, at)| (ctx.item_index(item), *at))
            .collect();
        // What can be stolen: as it says, or what it may drop (not what
        // it always does, like a key), rarest first.
        let mut steals: Vec<(usize, u8)> = match m.steals.is_empty() {
            false => (m.steals.iter())
                .map(|(item, n)| (ctx.item_index(item), *n))
                .collect(),
            true => (script.ops.iter())
                .filter_map(|op| match *op {
                    script::Op::Drop { item, chance } if chance < 100 => {
                        Some((usize::from(item), chance))
                    }
                    _ => None,
                })
                .collect(),
        };
        steals.sort_by_key(|&(_, n)| n);
        let strike = m.anim.as_deref().unwrap_or("claw");
        // Its card, for Card: the one it may drop.
        let card = script.ops.iter().find_map(|op| match *op {
            script::Op::DropCard { card, .. } => Some(card),
            _ => None,
        });
        writeln!(
            code,
            "    MonsterDef {{ name: {:?}, hp: {}, attack: {}, \
             defense: {}, speed: {}, luck: {}, ap: {}, gold: {}, music: {music:?}, about: {:?}, boss: {}, \
             element: {}, sprite: {sprite}, flinch: {flinch}, anim: {}, drain_anim: {}, sap_anim: {}, rare: {rare:?}, weak_point: {weak_point:?}, items: &{items:?}, steals: &{steals:?}, card: {card:?}, ops: &[{}], turn: {:?}, attacked: {:?}, hit: {:?}, casts: {:?}, hurt: {:?}, dead: {:?} }},",
            m.name,
            m.hp,
            m.attack,
            m.defense,
            m.speed,
            m.luck,
            m.ap,
            m.gold,
            m.about.as_deref().unwrap_or(""),
            m.boss,
            match m.element {
                Some((affinity, spell)) =>
                    format!("Some((Affinity::{affinity:?}, Spell::{spell:?}))"),
                None => "None".into(),
            },
            ctx.anim(strike),
            ctx.anim(m.drain_anim.as_deref().unwrap_or(strike)),
            ctx.anim(m.sap_anim.as_deref().unwrap_or("ice")),
            ops.join(", "),
            script.turn,
            script.attacked,
            script.hit,
            script.casts,
            script.hurt,
            script.dead,
        )
        .unwrap();
    }
    let battle = ctx.track(BATTLE_MUSIC).unwrap();
    writeln!(code, "];\npub const BATTLE_MUSIC: u8 = {battle};").unwrap();
    let cards = ctx.track(CARD_MUSIC).unwrap();
    writeln!(code, "pub const CARD_MUSIC: u8 = {cards};").unwrap();
    writeln!(code, "/// The player on the map: the first character.\npub const NINJA: &Sheet = CHARACTERS[0].sprite;").unwrap();
    for (name, path) in [
        ("CHEST", CHEST),
        ("GOLD", GOLD),
        ("ROCK", ROCK),
        ("LEAF", LEAF),
        ("RAIN", RAIN),
        ("RAIN_FLOOR", RAIN_FLOOR),
        ("CARD_ICON", CARD),
        ("EMOTE_WAIT", EMOTE_WAIT),
        ("EMOTE_BITE", EMOTE_BITE),
    ]
    .iter()
    .chain(&GARDEN)
    .chain(&BOOST_ICONS)
    .chain(&KEY_ICONS)
    {
        ctx.sheets.insert(name.to_string(), asset(path));
    }
    // The cloud's shadow as bits, and its middle, two pixels in from the
    // edge, darker.
    let cloud = decode(&asset(CLOUD));
    let height = cloud.pixels.len() as u32 / cloud.width;
    assert!(cloud.width <= 128, "{CLOUD}: at most 128 wide");
    let inside = |x: i32, y: i32| {
        (0..cloud.width as i32).contains(&x)
            && (0..height as i32).contains(&y)
            && cloud.pixels[(y as u32 * cloud.width + x as u32) as usize] != TRANSPARENT
    };
    let rows = |core: bool| -> Vec<u128> {
        (0..height as i32)
            .map(|y| {
                (0..cloud.width as i32)
                    .filter(|&x| match core {
                        false => inside(x, y),
                        true => (-2..=2).all(|d| inside(x + d, y) && inside(x, y + d)),
                    })
                    .fold(0, |row, x| row | 1 << x)
            })
            .collect()
    };
    writeln!(
        code,
        "/// A cloud's shadow, a row of bits each, bit x for column x; and its\n\
         /// middle, darker.\npub const CLOUD_SIZE: Size = Size::new({}, {height});\n\
         pub static CLOUD: [u128; {height}] = {:?};\npub static CLOUD_CORE: [u128; {height}] = {:?};",
        cloud.width,
        rows(false),
        rows(true),
    )
    .unwrap();
    writeln!(
        code,
        "/// Set on the days it rains.\npub const RAINING: u16 = {};",
        ctx.flags.id(RAINING)
    )
    .unwrap();
    for (name, file) in EMOTE_BATTLE {
        ctx.sheets
            .insert(name.into(), asset(format!("Ui/Emote/{file}.png")));
    }
    // A script's `(emote …)`, numbered as the pack's.
    let emotes: Vec<String> = (1..=script::EMOTES.len())
        .map(|n| {
            let path = asset(format!("Ui/Emote/emote{n}.png"));
            ctx.sheets.insert(format!("EMOTE{n}"), path);
            format!("&EMOTE{n}")
        })
        .collect();
    writeln!(
        code,
        "/// Bubbles for `(emote …)`, as `script::EMOTES` names them.\npub static EMOTES: [&Sheet; {}] = [{}];",
        emotes.len(),
        emotes.join(", ")
    )
    .unwrap();
    let sleepy = script::EMOTES.iter().position(|&e| e == "sleepy").unwrap();
    writeln!(
        code,
        "/// Over monsters a Lullaby put to sleep.\npub const SLEEPY: usize = {sleepy};"
    )
    .unwrap();
    let emote = |name: &str| script::EMOTES.iter().position(|&e| e == name).unwrap();
    writeln!(
        code,
        "/// Over monsters chatting, in turn; over one woken.\npub static CHATTER: [usize; 3] = [{}, {}, {}];\npub const ALERT: usize = {};",
        emote("dots"),
        emote("question"),
        emote("content"),
        emote("alert")
    )
    .unwrap();
    code += &anims_code(&ctx.anims);
    for fx in &ctx.anims.effects {
        let path = asset(Path::new(FX).join(&fx.file));
        assert!(
            path.is_file(),
            "anims.lisp: effect {}: no {} in the assets",
            fx.name,
            fx.file
        );
        let sheet = ctx.images.get(&path).width;
        assert!(
            sheet.is_multiple_of(u32::from(fx.width)),
            "anims.lisp: effect {}: its sheet is {sheet} wide, not so many frames of {}",
            fx.name,
            fx.width
        );
        ctx.sheets.insert(fx_sheet(fx), path);
    }
    // Cards, their pictures a character's or monster's sprite, an item's
    // icon, or any picture in the assets (or in Items, as icons are named).
    writeln!(code, "pub static CARDS: &[CardDef] = &[").unwrap();
    for card in ctx.cards.clone() {
        let item = ctx.items.iter().find(|i| i.id == card.sprite);
        let picture = match item {
            Some(item) => Some(asset(Path::new(ITEM_ICONS).join(&item.icon))),
            None if card.sprite.ends_with(".png") => ["", ITEM_ICONS]
                .iter()
                .map(|dir| asset(Path::new(dir).join(&card.sprite)))
                .find(|path| path.is_file()),
            None => None,
        };
        let sprite = match (picture, ctx.sprite(&card.sprite)) {
            (Some(path), _) => {
                let name = format!("CARD_{}", card.id.to_uppercase().replace('-', "_"));
                ctx.sheets.insert(name.clone(), path);
                name
            }
            (None, Ok(sheet)) => sheet,
            (None, Err(e)) => ctx.monster_static(&card.sprite).unwrap_or_else(|_| {
                panic!(
                    "cards.lisp: {}: {e}, nor in {MONSTERS}, nor an item, nor a picture in the assets",
                    card.id
                )
            }),
        };
        writeln!(
            code,
            "    CardDef {{ name: {:?}, sprite: &{sprite}, strength: {}, arrows: {:#010b}, about: {:?}, \
             unique: {}, becomes: [{}, {}] }},",
            card.name,
            card.strength,
            card.arrows,
            card.about,
            card.unique,
            ctx.item_index(&card.becomes[0]),
            ctx.item_index(&card.becomes[1]),
        )
        .unwrap();
    }
    code += "];\n";
    writeln!(code, "pub const CARD_COUNT: usize = {};", ctx.cards.len()).unwrap();
    let row = script::CARD_ROW;
    writeln!(
        code,
        "/// Cards in a row.\npub const CARD_ROW: usize = {row};"
    )
    .unwrap();
    let ids: Vec<&str> = ctx.cards.iter().map(|c| c.id.as_str()).collect();
    writeln!(code, "pub static CARD_IDS: [&str; CARD_COUNT] = {ids:?};").unwrap();
    writeln!(
        code,
        "/// The item that holds cards: without it, none come in."
    )
    .unwrap();
    writeln!(code, "pub const CARD_CASE: usize = {case};").unwrap();
    let item = |id: &str| {
        let n = ctx.items.iter().position(|item| item.id == id);
        n.unwrap_or_else(|| panic!("items.lisp needs {id}"))
    };
    writeln!(
        code,
        "/// The snake's money, for cards given.\npub const SCALE: usize = {};",
        item("scale")
    )
    .unwrap();
    // The Pan Flute's songs, each with the flag learning it sets and the
    // event it is to those nearby; two do something of their own.
    writeln!(
        code,
        "pub const PAN_FLUTE: usize = {};\npub static SONGS: &[SongDef] = &[",
        item(PAN_FLUTE)
    )
    .unwrap();
    for song in ctx.songs.clone() {
        let event = format!("{}{}", script::SONG_FLAG, song.id);
        let flag = ctx.flags.id(&event);
        let battle = match song.battle {
            None => "None".into(),
            Some(script::SongEffect::Sleep) => "Some(SongEffect::Sleep)".into(),
            Some(script::SongEffect::Slow) => "Some(SongEffect::Slow)".into(),
            Some(script::SongEffect::Boost(boost)) => {
                format!("Some(SongEffect::Boost(Boost::{boost:?}))")
            }
        };
        let map = song
            .map
            .map_or("None".into(), |m| format!("Some(OnMap::{m:?})"));
        writeln!(
            code,
            "    SongDef {{ name: {:?}, notes: &{:?}, beats: &{:?}, flag: {flag}, event: {event:?}, battle: {battle}, map: {map} }},",
            song.name, song.notes, song.beats
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();
    // For tests.
    for (name, id) in [("SUN_SONG", "sun"), ("LULLABY", "lullaby")] {
        let n = ctx.songs.iter().position(|s| s.id == id);
        let n = n.unwrap_or_else(|| panic!("songs.lisp needs the song {id}"));
        writeln!(code, "#[cfg(test)]\npub const {name}: usize = {n};").unwrap();
    }
    writeln!(
        code,
        "#[cfg(test)]\npub const FISHING_ROD: usize = {};\npub const BAIT: usize = {};\npub const NO_BAIT_SAY: &str = {NO_BAIT_SAY:?};\n\
         pub const NO_SLOTTED_BAIT_SAY: &str = {NO_SLOTTED_BAIT_SAY:?};",
        item(FISHING_ROD),
        item(BAIT)
    )
    .unwrap();
    writeln!(code, "pub static ITEMS: &[ItemDef] = &[").unwrap();
    let mut held_code = String::new();
    for item in ctx.items.clone() {
        let icon = format!("ICON_{}", item.id.to_uppercase().replace('-', "_"));
        let icon_path = Path::new(ITEM_ICONS).join(&item.icon);
        let path = asset(&icon_path);
        ctx.sheets.insert(icon.clone(), path.clone());
        // A weapon held when striking, if there's one next to the icon.
        let held = asset(icon_path.with_file_name("SpriteInHand.png"));
        let in_hand = match item.effect {
            script::Effect::Equip(script::Slot::Weapon, ..) if held.exists() => {
                let name = format!("IN_HAND_{}", item.id.to_uppercase().replace('-', "_"));
                let image = in_hand(&ctx.images.get(&held));
                let bin = out.join(format!("{name}.bin"));
                fs::write(&bin, to_bytes(&image.pixels)).unwrap();
                writeln!(
                    held_code,
                    "pub static {name}: Sheet = Sheet::new({}, include_bytes!({bin:?}));",
                    image.width
                )
                .unwrap();
                format!("Some(&{name})")
            }
            _ => "None".into(),
        };
        let teaches = item.teaches.as_ref().map(|skill| {
            let n = ctx.skills.iter().position(|s| s.id == *skill);
            n.unwrap_or_else(|| {
                panic!(
                    "items.lisp: {} teaches {skill}, not in skills.lisp",
                    item.id
                )
            })
        });
        // What it turns into may be cards too.
        let choices: Vec<(script::Gain, u8)> = (item.gives.iter())
            .map(|(id, n)| match ctx.cards.iter().position(|c| c.id == *id) {
                Some(card) => (script::Gain::Card(card), *n),
                None => (script::Gain::Item(ctx.item_index(id)), *n),
            })
            .collect();
        let effect = match item.effect {
            script::Effect::Random(_) => script::Effect::Random(choices.leak()),
            effect => effect,
        };
        let effect = script::rust(&effect);
        // Gear only some can wear: who, and what they're called.
        let only = item.only.as_ref().map_or("None".into(), |only| {
            let fits = |(_, c): &(usize, &script::Character)| only.fits(c);
            let who: Vec<usize> = (ctx.characters.iter().enumerate().filter(fits))
                .map(|(n, _)| n)
                .collect();
            let whom = match only {
                script::Only::One(id) => match who[..] {
                    [n] => &ctx.characters[n].name,
                    _ => panic!("items.lisp: {} only for {id}, not in party.lisp", item.id),
                },
                script::Only::Girls => "girls",
                script::Only::Boys => "boys",
            };
            format!("Some(Only {{ whom: {whom:?}, who: &{who:?} }})")
        });
        let bait = item
            .bait
            .map_or("None".into(), |bait| format!("Some(Bait::{bait:?})"));
        writeln!(
            code,
            "    ItemDef {{ name: {:?}, icon: &{icon}, effect: {}, description: {:?}, in_hand: {in_hand}, \
             price: {:?}, most: {}, critical: {}, kill: {}, counter: {}, also: {}, slots: {}, teaches: {teaches:?}, \
             curse: {}, ap_times: {}, passive: {}, empty: {}, catches: {}, bait: {bait}, rod: {}, \
             only: {only}, bad: {}, purifies: {:?}, burned: &{:?}, boost: {} }},",
            item.name,
            effect,
            item.description,
            item.price,
            item.most,
            item.critical,
            item.kill,
            item.counter,
            item.also
                .map_or("None".into(), |(stat, n)| format!("Some((Stat::{stat:?}, {n}))")),
            item.slots,
            item.curse
                .map_or("None".into(), |curse| format!("Some(Curse::{curse:?})")),
            item.ap_times.unwrap_or(1),
            item.passive
                .map_or("None".into(), |p| format!("Some({})", script::rust(&p))),
            item.empty,
            item.catches,
            item.rod,
            item.bad.map_or("None".into(), |bad| match bad {
                script::Bad::Leak(n) => format!("Some(Bad::Leak({n}))"),
                script::Bad::Stat(stat, n) => format!("Some(Bad::Stat(Stat::{stat:?}, {n}))"),
            }),
            item.purifies.as_ref().map(|id| ctx.item_index(id)),
            item.burned.iter().map(|id| ctx.item_index(id)).collect::<Vec<_>>(),
            item.boost
                .map_or("None".into(), |boost| format!("Some(Boost::{boost:?})")),
        )
        .unwrap();
    }
    code += "];\n";
    code += &held_code;
    writeln!(code, "pub const ITEM_COUNT: usize = {};", ctx.items.len()).unwrap();
    // Skills, learnt from scrolls; each taught by some scroll.
    writeln!(code, "pub static SKILLS: &[SkillDef] = &[").unwrap();
    for skill in &ctx.skills {
        // Doubles aren't learnt.
        assert!(
            matches!(
                skill.kind,
                script::Kind::Double { .. }
                    | script::Kind::Star { .. }
                    | script::Kind::Redeem { .. }
                    | script::Kind::Reveal { .. }
            ) || ctx
                .items
                .iter()
                .any(|i| i.teaches.as_ref() == Some(&skill.id)),
            "skills.lisp: no scroll teaches {}",
            skill.id
        );
        writeln!(
            code,
            "    SkillDef {{ name: {:?}, kind: {}, mp: {}, learn: {}, about: {:?}, rank: {}, master: {}, anim: {:?} }},",
            skill.name,
            script::rust(&skill.kind),
            skill.mp,
            skill.learn,
            skill.about,
            skill.rank,
            script::rust(&skill.master),
            skill.anim().map(|name| ctx.anim(name)),
        )
        .unwrap();
    }
    writeln!(
        code,
        "];\npub const SKILL_COUNT: usize = {};",
        ctx.skills.len()
    )
    .unwrap();
    let ids: Vec<&str> = ctx.skills.iter().map(|s| s.id.as_str()).collect();
    writeln!(code, "pub static SKILL_IDS: [&str; SKILL_COUNT] = {ids:?};").unwrap();
    // Saves name things, so they still load after the lists change.
    let ids: Vec<&str> = ctx.items.iter().map(|i| i.id.as_str()).collect();
    writeln!(code, "pub static ITEM_IDS: [&str; ITEM_COUNT] = {ids:?};").unwrap();
    // What freezes water on the map: the Ice spell, or a scroll of it.
    let ice: Vec<usize> = (ctx.skills.iter().position(|s| s.id == ICE_SPELL))
        .into_iter()
        .collect();
    let scrolls: Vec<usize> = (ctx.items.iter().enumerate())
        .filter(|(_, item)| item.teaches.as_deref() == Some(ICE_SPELL))
        .map(|(i, _)| i)
        .collect();
    writeln!(
        code,
        "/// What freezes water on the map, see `Map::freeze`: spells, scrolls.\npub static ICE_SPELLS: &[u16] = &{ice:?};\npub static ICE_SCROLLS: &[u16] = &{scrolls:?};"
    )
    .unwrap();
    let reveal: Vec<usize> = (ctx.skills.iter().enumerate())
        .filter(|(_, s)| matches!(s.kind, script::Kind::Reveal { .. }))
        .map(|(i, _)| i)
        .collect();
    writeln!(code, "/// Scan★, which reveals what's hidden on the map.\npub static REVEAL_SPELLS: &[u16] = &{reveal:?};").unwrap();
    // What lights a dark map: Fire, or a scroll of it; with Scan★, what Y
    // offers there.
    let light: Vec<usize> = (ctx.skills.iter().position(|s| s.id == LIGHT_SPELL))
        .into_iter()
        .collect();
    let scrolls: Vec<usize> = (ctx.items.iter().enumerate())
        .filter(|(_, item)| item.teaches.as_deref() == Some(LIGHT_SPELL))
        .map(|(i, _)| i)
        .collect();
    let both: Vec<usize> = reveal.iter().chain(&light).copied().collect();
    writeln!(
        code,
        "/// What lights a dark map round the party: spells, scrolls; and with\n/// Scan★.\npub static LIGHT_SPELLS: &[u16] = &{light:?};\npub static LIGHT_SCROLLS: &[u16] = &{scrolls:?};\npub static REVEAL_LIGHT_SPELLS: &[u16] = &{both:?};"
    )
    .unwrap();
    // What can be used in battle: food, scrolls' spells and smoke bombs,
    // and whatever a monster does something with.
    let given = |id: &str| {
        let mut handled = ctx.monsters.iter().flat_map(|m| &m.script.items);
        handled.any(|(item, _)| item == id)
    };
    let consumables: Vec<usize> = (ctx.items.iter().enumerate())
        .filter(|(_, i)| {
            given(&i.id)
                || !matches!(
                    i.effect,
                    script::Effect::Key
                        | script::Effect::Equip(..)
                        | script::Effect::Seed(..)
                        | script::Effect::Random(_)
                        | script::Effect::Scroll
                )
        })
        .map(|(n, _)| n)
        .collect();
    writeln!(code, "pub static CONSUMABLES: &[u16] = &{consumables:?};").unwrap();
    let ids: Vec<&str> = ctx.characters.iter().map(|c| c.id.as_str()).collect();
    writeln!(code, "pub static CHARACTER_IDS: &[&str] = &{ids:?};").unwrap();

    // Maps in folders too, one per location if you like; named by their
    // file names alone, so those are unique, and in their order, so saves
    // keep finding them when they move.
    let mut maps = tmx_files(Path::new("maps"));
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
    for map in &maps {
        code += &map_code(map, &maps);
    }
    // The start screen: a map of its own, nothing on it but its script.
    let start = data(START_SCRIPT, |src| ctx.compile(src, Some(Path::new(""))));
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
         levels: &[Level {{ layers: &[&[0]], collision: &[0], ground: 0 }}], above: &[], zones: &[], \
         fishing: &[], lying: &[], flowing: &[], plates: &[], gaps: &[], warps: &[], npcs: &[{}], birds: &[], \
         leaves: 0, clouds: 0, rain: false, overworld: false, dark: false, torches: &[], music: None, \
         exit: None, id: \"\", name: \"\" }};",
        hidden_npc(":start", &start, &mut ctx)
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
    let cells = maps.iter().map(|m| m.width * m.height).max().unwrap_or(0);
    writeln!(
        code,
        "/// Tiles of the biggest map.\npub const MAX_CELLS: usize = {cells};"
    )
    .unwrap();
    // Where scripts' `(warp map point)` go, numbered as the ops have them.
    let warps: Vec<String> = ctx
        .warps
        .iter()
        .map(|(map, point)| {
            warp_code((0, 0, 0, 0), map, point, &maps)
                .unwrap_or_else(|e| panic!("a script's (warp {map} {point}): {e}"))
        })
        .collect();
    writeln!(
        code,
        "pub static SCRIPT_WARPS: &[Warp] = &[{}];",
        warps.join(", ")
    )
    .unwrap();
    // What scripts note in the journal, numbered as the ops have them.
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
    // Where scripts' `(spark line)` run, numbered as the ops have them.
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
    for (n, plot) in ctx.plots.iter().enumerate() {
        writeln!(code, "static PLOT_{n}: Plot = {plot};").unwrap();
    }
    let plots: Vec<String> = (0..ctx.plots.len()).map(|n| format!("&PLOT_{n}")).collect();
    writeln!(
        code,
        "/// Every garden square, to ripen overnight.\npub static PLOTS: &[&Plot] = &[{}];",
        plots.join(", ")
    )
    .unwrap();
    // Rows of 16 pixels, bit x for pixel x.
    writeln!(code, "pub static SHAPES: &[[u16; 16]] = &{:?};", ctx.shapes).unwrap();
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
    // A test naming a map its NPC isn't on would never be played.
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
    code += &audio::sfx_code(&out);
    code += &audio::tracks_code(&ctx.music, &out);

    for (name, path) in &ctx.sheets {
        if !path.exists() {
            panic!("{} not found", path.display());
        }
        let mut image = ctx.images.get(path);
        // Item icons without their empty edges, so they fit and centre by
        // what's drawn.
        if name.starts_with("ICON_") {
            image = trimmed(&image).into();
        }
        let bin = out.join(format!("{name}.bin"));
        fs::write(&bin, to_bytes(&image.pixels)).unwrap();
        writeln!(
            code,
            "pub static {name}: Sheet = Sheet::new({}, include_bytes!({bin:?}));",
            image.width
        )
        .unwrap();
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
        "pub const FLAG_COUNT: usize = {};\npub static FLAG_NAMES: [&str; FLAG_COUNT] = {:?};",
        ctx.flags.names().len(),
        ctx.flags.names()
    )
    .unwrap();

    let atlas = &ctx.atlas;
    let bin = out.join("TILES.bin");
    fs::write(&bin, to_bytes(&atlas.pixels)).unwrap();
    writeln!(
        code,
        "pub static TILES: Sheet = Sheet::new({TILE}, include_bytes!({bin:?}));"
    )
    .unwrap();
    let mut frozen = atlas.frozen.clone();
    frozen.sort();
    writeln!(
        code,
        "/// Tiles with water, by tile, and theirs with it frozen.\npub static FROZEN: &[(u16, u16)] = &{frozen:?};"
    )
    .unwrap();
    writeln!(code, "pub static ANIMATIONS: &[Animation] = &[").unwrap();
    for (tile, frames) in &atlas.animations {
        let frames: Vec<String> = frames
            .iter()
            .map(|(t, ms)| format!("({t}, {ms})"))
            .collect();
        writeln!(
            code,
            "    Animation {{ tile: {tile}, frames: &[{}] }},",
            frames.join(", ")
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();

    fs::write(out.join("assets.rs"), code).unwrap();
}

/// What is shared between maps.
#[derive(Default)]
struct Context {
    atlas: Atlas,
    images: Images,
    /// Images used, by name of the generated `Sheet` static.
    sheets: std::collections::BTreeMap<String, PathBuf>,
    flags: script::Flags,
    items: Vec<script::Item>,
    skills: Vec<script::Skill>,
    /// `anims.lisp`'s.
    anims: script::Anims,
    cards: Vec<script::Card>,
    characters: Vec<script::Character>,
    /// Names for `{id}` in text.
    consts: Vec<(String, String)>,
    monsters: Vec<script::Monster>,
    songs: Vec<script::Song>,
    /// Sound effect names for scripts.
    sounds: Vec<String>,
    /// Music tracks used by maps, indices into `TRACKS`.
    music: Vec<String>,
    /// Map and point of each script's `(warp …)` and `(lead …)`, see
    /// `SCRIPT_WARPS`.
    warps: Vec<(String, String)>,
    /// The lines scripts' `(spark …)` run along, by map and name, numbered
    /// as in `SCRIPT_LINES`.
    lines: Vec<(String, String)>,
    /// The map whose scripts are compiled, for `(lead …)`; and its name,
    /// for the journal.
    map: String,
    place: String,
    /// The journal's entries, numbered as in `ERRANDS`; and the favours
    /// scripts say are done, each with the map it's on.
    errands: Vec<Noted>,
    done: Vec<(String, String)>,
    /// Garden squares, `Plot` expressions, see `PLOTS`.
    plots: Vec<String>,
    /// NPCs' `away` flags, see `AWAY`.
    away: Vec<u16>,
    /// Partly solid collision tiles, see `SHAPES`.
    shapes: Vec<[u16; 16]>,
    /// The width of each collision tileset's image, and which of its
    /// pixels are drawn.
    solid: HashMap<PathBuf, (u32, Vec<bool>)>,
    /// Tests in NPCs' scripts on the map being read, see [`Pending`];
    /// `TestDef` expressions; and where those are written, so a script on
    /// several maps is tested once.
    pending: Vec<Pending>,
    tests: Vec<String>,
    tested: std::collections::HashSet<(String, usize)>,
    /// Tests naming a map other than the one being read: where they're
    /// written, the line and the map, to check they were played there.
    elsewhere: Vec<(String, usize, String)>,
}

/// An entry of the journal, and who gives it where first.
struct Noted {
    errand: script::Errand,
    who: String,
    place: String,
    /// Their face's sheet, if they have one.
    face: Option<String>,
}

/// Who gives what a script notes in the journal: an NPC's name on the map,
/// and their face, its sheet's name and picture.
#[derive(Default)]
struct Giver {
    name: String,
    face: Option<(String, PathBuf)>,
}

/// A test in an NPC's script, `(test …)`, read with the NPC, made into a
/// `TestDef` once the map's names are all known.
struct Pending {
    test: script::Test,
    /// Where it's written, for errors and failures.
    file: String,
    /// The NPC, or none for a map's own; its script's directory and its
    /// properties.
    me: Option<String>,
    dir: PathBuf,
    props: Vec<(String, String)>,
}

/// The static with effect `fx`'s sheet.
fn fx_sheet(fx: &script::Fx) -> String {
    format!("FX_{}_SHEET", fx.name.to_uppercase().replace('-', "_"))
}

/// The effects and animations of `anims.lisp`: a static for each effect,
/// `FX_SLASH`, all of them in `EFFECTS`; `ANIMS`, and the numbers of those
/// the game plays by itself.
fn anims_code(anims: &script::Anims) -> String {
    let mut code = String::new();
    let mut all = Vec::new();
    for fx in &anims.effects {
        let sheet = fx_sheet(fx);
        let name = sheet.trim_end_matches("_SHEET");
        writeln!(
            code,
            "pub static {name}: Fx = Fx {{ sheet: &{sheet}, width: {}, pace: {}, frame: {:?} }};",
            fx.width, fx.pace, fx.frame
        )
        .unwrap();
        all.push(format!("&{name}"));
    }
    writeln!(code, "pub static EFFECTS: &[&Fx] = &[{}];", all.join(", ")).unwrap();
    writeln!(code, "pub static ANIMS: &[&[Beat]] = &[").unwrap();
    for anim in &anims.anims {
        let steps: Vec<String> = anim.steps.iter().map(script::rust).collect();
        writeln!(code, "    // {}\n    &[{}],", anim.name, steps.join(", ")).unwrap();
    }
    code += "];\n";
    let n = |name: &str| anims.named(name).unwrap();
    for name in [
        "slash", "steal", "blast", "heal", "mirror", "boost", "revive",
    ] {
        let upper = name.to_uppercase();
        writeln!(code, "pub const ANIM_{upper}: usize = {};", n(name)).unwrap();
    }
    let spells = ["fire", "ice", "thunder", "rock"];
    writeln!(
        code,
        "/// The spells' animations, by element; and a scroll's, used by a monster.\n\
         pub const SPELL_ANIMS: [usize; 4] = {:?};\n\
         pub const SCROLL_ANIMS: [usize; 4] = {:?};",
        spells.map(n),
        spells.map(|s| n(&format!("{s}-scroll")))
    )
    .unwrap();
    code
}

impl Context {
    /// The number of the animation `name`, checked to be there.
    fn anim(&self, name: &str) -> usize {
        self.anims.named(name).unwrap()
    }

    /// Index of the item `id`; items.lisp must have it.
    fn item_index(&self, id: &str) -> usize {
        let n = self.items.iter().position(|item| item.id == id);
        n.unwrap_or_else(|| panic!("items.lisp needs {id}"))
    }

    /// What a tile on a collision layer blocks: 1 for all of it, 0 for
    /// none, or 2 and up for the part drawn on a tile from a `collision…`
    /// tileset, flipped as placed: `SHAPES[n - 2]`.
    fn collision_code(&mut self, tile: &tiled::LayerTile) -> Result<u8, String> {
        let tileset = tile.get_tileset();
        if !tileset.name.starts_with("collision") {
            return Ok(1);
        }
        let path = &tileset
            .image
            .as_ref()
            .ok_or("collision tilesets need an image")?
            .source;
        let (width, solid) = self
            .solid
            .entry(path.clone())
            .or_insert_with(|| solid_pixels(path));
        let (columns, id) = (tileset.columns, tile.id());
        let mut mask = [0u16; 16];
        for (y, row) in (0..16).zip(&mut mask) {
            for x in 0..16 {
                // Where the pixel is on the tile as drawn, before flipping.
                let (mut sx, mut sy) = (x, y);
                if tile.flip_v {
                    sy = 15 - sy;
                }
                if tile.flip_h {
                    sx = 15 - sx;
                }
                if tile.flip_d {
                    (sx, sy) = (sy, sx);
                }
                let (px, py) = (id % columns * 16 + sx, id / columns * 16 + sy);
                if solid[(py * *width + px) as usize] {
                    *row |= 1 << x;
                }
            }
        }
        if mask == [u16::MAX; 16] {
            return Ok(1);
        }
        if mask == [0; 16] {
            return Ok(0);
        }
        let n = match self.shapes.iter().position(|&s| s == mask) {
            Some(n) => n,
            None => {
                self.shapes.push(mask);
                self.shapes.len() - 1
            }
        };
        u8::try_from(n + 2).map_err(|_| "too many collision shapes".into())
    }

    /// Compiles a script against the items, characters and sounds.
    /// `(include "file")` finds files in `dir`.
    fn compile(&mut self, src: &str, dir: Option<&Path>) -> Result<script::Script, String> {
        self.compile_with(src, dir, &[])
    }

    /// [`Context::compile`] for an object with these properties, for
    /// `prop:name`.
    fn compile_with(
        &mut self,
        src: &str,
        dir: Option<&Path>,
        props: &[(String, String)],
    ) -> Result<script::Script, String> {
        let defs = script::Defs {
            items: &self.items,
            skills: &self.skills,
            cards: &self.cards,
            characters: &self.characters,
            sounds: &self.sounds,
            songs: &self.songs,
            monsters: &self.monsters,
            consts: &self.consts,
            dir,
            props,
        };
        script::compile(src, &mut self.flags, defs)
    }

    /// An entry of the journal's number, noted with who gives it the first
    /// time; the same favour anywhere else must be put the same.
    fn errand(&mut self, errand: &script::Errand, giver: &Giver) -> usize {
        if let Some(n) = (self.errands.iter()).position(|n| n.errand.id == errand.id) {
            assert!(
                self.errands[n].errand == *errand,
                "{}: {:?} is put another way elsewhere, on {}",
                self.map,
                errand.id,
                self.errands[n].place
            );
            return n;
        }
        if let Some((sheet, path)) = &giver.face {
            self.sheets.insert(sheet.clone(), path.clone());
        }
        self.errands.push(Noted {
            errand: errand.clone(),
            who: giver.name.clone(),
            place: self.place.clone(),
            face: giver.face.as_ref().map(|(sheet, _)| sheet.clone()),
        });
        self.errands.len() - 1
    }

    /// An NPC's face, if the pack has one for their looks.
    fn face(&self, object: &tiled::Object) -> Option<(String, PathBuf)> {
        let looks = |key: &str| match object.properties.get(key) {
            Some(tiled::PropertyValue::StringValue(name)) => Some(name.clone()),
            _ => None,
        };
        let (kind, name) = match (looks("sprite"), looks("animal")) {
            (Some(name), _) => (CHARACTERS, name),
            (None, Some(name)) => (ANIMALS, name),
            _ => return None,
        };
        let path = asset(Path::new(kind).join(&name).join("Faceset.png"));
        let sheet = format!("FACE_{}", name.to_uppercase().replace([' ', '-'], "_"));
        path.exists().then_some((sheet, path))
    }

    /// A test's script steps, see `script::Test::compile`.
    fn compile_test(
        &mut self,
        test: &script::Test,
        dir: &Path,
        props: &[(String, String)],
    ) -> Result<script::Script, String> {
        let defs = script::Defs {
            items: &self.items,
            skills: &self.skills,
            cards: &self.cards,
            characters: &self.characters,
            sounds: &self.sounds,
            songs: &self.songs,
            monsters: &self.monsters,
            consts: &self.consts,
            dir: Some(dir),
            props,
        };
        test.compile(&mut self.flags, defs)
    }

    /// Index of a music track in `TRACKS`.
    fn track(&mut self, name: &str) -> Result<u8, String> {
        audio::track_path(name)?;
        let i = match self.music.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                self.music.push(name.into());
                self.music.len() - 1
            }
        };
        u8::try_from(i).map_err(|_| "too many music tracks".into())
    }

    /// The sprite of monster `name`: a sheet in its folder in `MONSTERS`, or
    /// a boss's `Idle.png` in `BOSSES`. Returns the expression for it.
    fn monster_sheet(&mut self, name: &str) -> Result<String, String> {
        let static_name = format!(
            "SPRITE_MONSTER_{}",
            name.to_uppercase().replace(['-', ' '], "_")
        );
        if let Some(boss) = folder(BOSSES, name) {
            let idle = asset(boss.join("Idle.png"));
            if !idle.exists() {
                return Err(format!("no Idle.png in {}", boss.display()));
            }
            self.sheets.insert(static_name.clone(), idle);
            return Ok(format!("Sprite::Big(&{static_name})"));
        }
        let missing = || format!("no monster \"{name}\" in {MONSTERS}, {BOSSES} or {CHARACTERS}");
        let sheet = match self.monster_static(name) {
            Ok(sheet) => sheet,
            // A monster that looks like a person.
            Err(_) => self.sprite(name).map_err(|_| missing())?,
        };
        Ok(format!("Sprite::Character(&{sheet})"))
    }

    /// How monster `name` flinches when hit: a boss's `Hit.png` in
    /// `BOSSES`, frames as tall as its `Idle.png`'s, if it has one.
    /// Returns the expression for it, an `Option`.
    fn monster_flinch(&mut self, name: &str) -> Result<String, String> {
        let Some(boss) = folder(BOSSES, name) else {
            return Ok("None".into());
        };
        let hit = asset(boss.join("Hit.png"));
        if !hit.exists() {
            return Ok("None".into());
        }
        let height = |path: &Path| {
            let image = decode(path);
            image.pixels.len() as u32 / image.width.max(1)
        };
        if height(&hit) != height(&asset(boss.join("Idle.png"))) {
            return Err(format!(
                "{}: Hit.png not as tall as Idle.png",
                boss.display()
            ));
        }
        let static_name = format!(
            "SPRITE_MONSTER_{}_HIT",
            name.to_uppercase().replace(['-', ' '], "_")
        );
        self.sheets.insert(static_name.clone(), hit);
        Ok(format!("Some(&{static_name})"))
    }

    /// The static for the walking sheet in monster `name`'s folder in
    /// `MONSTERS`: the picture in it that isn't `Faceset.png`.
    fn monster_static(&mut self, name: &str) -> Result<String, String> {
        let static_name = format!(
            "SPRITE_MONSTER_{}",
            name.to_uppercase().replace(['-', ' '], "_")
        );
        let missing = || format!("no monster \"{name}\" in {MONSTERS}");
        let dir = folder(MONSTERS, name).ok_or_else(missing)?;
        let mut sheets: Vec<PathBuf> = [OWN, PACK]
            .iter()
            .filter_map(|root| fs::read_dir(Path::new(root).join(&dir)).ok())
            .flatten()
            .map(|e| e.unwrap().path())
            .filter(|p| {
                p.extension().is_some_and(|e| e == "png")
                    && p.file_name().is_some_and(|n| n != "Faceset.png")
            })
            .collect();
        sheets.sort_by_key(|p| p.file_name().map(|n| n.to_owned()));
        let sheet = sheets
            .first()
            .ok_or_else(|| format!("no sprite sheet in {}", dir.display()))?;
        self.sheets.insert(static_name.clone(), sheet.clone());
        Ok(static_name)
    }

    /// Index of a monster and its sprite.
    fn monster(&mut self, id: &str) -> Result<(u16, String), String> {
        let Some(i) = self.monsters.iter().position(|m| m.id == id) else {
            let known: Vec<&str> = self.monsters.iter().map(|m| m.id.as_str()).collect();
            return Err(format!(
                "unknown monster {id} (monsters: {})",
                known.join(", ")
            ));
        };
        let sprite = self.monster_sheet(&self.monsters[i].sprite.clone())?;
        Ok((i as u16, sprite))
    }

    /// A sprite for an NPC: a character, or else a monster or boss, for a
    /// friendly one. Returns a `Sprite`.
    fn npc_sprite(&mut self, name: &str) -> Result<String, String> {
        match self.sprite(name) {
            Ok(sheet) => Ok(format!("Sprite::Character(&{sheet})")),
            Err(e) => self.monster_sheet(name).map_err(|_| e),
        }
    }

    /// The statics for character `character`'s poses: attacking (four
    /// directions), down, cheering and jumping (four directions).
    fn poses(&mut self, character: &str) -> Result<[String; 4], String> {
        let dir = folder(CHARACTERS, character)
            .ok_or_else(|| format!("no character \"{character}\" in {CHARACTERS}"))?;
        let upper = character.to_uppercase();
        let mut pose = |name: &str, file: &str| {
            let path = asset(dir.join("SeparateAnim").join(file));
            if !path.exists() {
                return Err(format!("{} is missing", path.display()));
            }
            let name = format!("POSE_{upper}_{name}");
            self.sheets.insert(name.clone(), path);
            Ok(name)
        };
        Ok([
            pose("ATTACK", "Attack.png")?,
            pose("DOWN", "Dead.png")?,
            pose("CHEER", "Item.png")?,
            pose("JUMP", "Jump.png")?,
        ])
    }

    /// The static for character `character`'s walking sheet.
    fn sprite(&mut self, character: &str) -> Result<String, String> {
        let path = folder(CHARACTERS, character)
            .map(|dir| asset(dir.join("SpriteSheet.png")))
            .filter(|path| path.exists())
            .ok_or_else(|| format!("no character \"{character}\" in {CHARACTERS}"))?;
        let name = format!("SPRITE_{}", character.to_uppercase());
        self.sheets.insert(name.clone(), path);
        Ok(name)
    }

    /// Registers an animal sheet, "Dog" or "Chicken/White" for
    /// `Chicken/SpriteSheetWhite.png`; returns the name of its static and
    /// the row its feet are on.
    fn animal(&mut self, animal: &str) -> Result<(String, u8), String> {
        let (kind, variant) = animal.split_once('/').unwrap_or((animal, ""));
        let missing = || format!("no animal \"{animal}\" in {ANIMALS}");
        let path = asset(
            folder(ANIMALS, kind)
                .ok_or_else(missing)?
                .join(format!("SpriteSheet{variant}.png")),
        );
        File::open(&path).map_err(|_| missing())?;
        let image = self.images.get(&path);
        let (width, height) = (image.width, image.pixels.len() as u32 / image.width);
        if (width, height) != (32, 16) {
            return Err(format!(
                "animal \"{animal}\" is {width}×{height}, only 32×16 sheets (two frames) work"
            ));
        }
        // The lowest row of the first frame with anything on it.
        let opaque = |x: u32, y: u32| image.pixels[(y * width + x) as usize] != TRANSPARENT;
        let feet = (0..16).rev().find(|&y| (0..16).any(|x| opaque(x, y)));
        let name = format!("SPRITE_ANIMAL_{}", animal.to_uppercase().replace('/', "_"));
        self.sheets.insert(name.clone(), path);
        Ok((name, feet.unwrap_or(15) as u8))
    }
}

/// The spell that ripens what's planted in a garden plot at once.
const CARE: &str = "heal";

/// Tile layers that are the ground, or lie flat on it: shadows fall on
/// them; the rest (trees, walls, furniture) stand over shadows.
const GROUND_LAYERS: [&str; 4] = ["ground", "details", "rugs", "bridge"];

/// A map while it is being converted.
struct MapParts {
    width: u32,
    height: u32,
    /// Per height level: tile layers, collision, and which layers are the
    /// ground, a bit each (see `GROUND_LAYERS`).
    levels: Vec<(Vec<Vec<u16>>, Vec<u8>, u16)>,
    above: Vec<Vec<u16>>,
    /// x, y, width, height and the level the area switches to.
    zones: Vec<(i32, i32, u32, u32, u8)>,
    /// `flowing` rectangles: water there doesn't freeze; and which way it
    /// flows, `Up` say.
    flowing: Vec<(i32, i32, u32, u32, &'static str)>,
    /// `plate` rectangles and the flag each sets while a block's on it.
    plates: Vec<(i32, i32, u32, u32, u16)>,
    /// `gap` rectangles: jumped over.
    gaps: Vec<(i32, i32, u32, u32)>,
    /// Water to fish in: x, y, width, height.
    /// Area and what's caught there, as code.
    fishing: Vec<(i32, i32, u32, u32, String)>,
    /// What lies in the water, `catch` points: where, what as code, the
    /// flag set once it's caught, and what's said then, as code.
    lying: Vec<(i32, i32, String, u16, String)>,
    /// Named point objects: position and facing, if given.
    points: HashMap<String, ((i32, i32), Option<String>)>,
    /// Named polylines, for `(spark …)`: their points.
    lines: HashMap<String, Vec<(i32, i32)>>,
    /// x, y, width, height, target map and point.
    warps: Vec<WarpParts>,
    /// `NpcDef` expressions.
    npcs: Vec<String>,
    /// The names of all objects, for tests to find NPCs by.
    names: Vec<String>,
    /// `BirdDef` expressions.
    birds: Vec<String>,
    /// Directory of the map, for script files.
    dir: PathBuf,
    /// File name without extension.
    name: String,
    /// What the map is called in the game, like "Hinoki Village".
    title: String,
    flipped: bool,
    /// Index into `TRACKS`; every map has one, the same as the map next
    /// door's to keep it playing.
    music: Option<u8>,
    /// Map and point a smoke bomb takes the party to, for dungeons.
    exit: Option<(String, String)>,
    /// How many leaves drift down through the view.
    leaves: u8,
    /// How many clouds' shadows drift over it, and whether it rains there
    /// on rainy days.
    clouds: u8,
    rain: bool,
    /// Whether it's an overworld: the world from further away, no battles.
    overworld: bool,
    /// Whether it's dark, seen only by lights; its torches' points.
    dark: bool,
    torches: Vec<(i32, i32)>,
}

impl MapParts {
    fn level(&mut self, level: u8) -> &mut (Vec<Vec<u16>>, Vec<u8>, u16) {
        let empty = (Vec::new(), vec![0; (self.width * self.height) as usize], 0);
        if self.levels.len() <= level.into() {
            self.levels.resize(usize::from(level) + 1, empty);
        }
        &mut self.levels[usize::from(level)]
    }

    /// Name of the generated static.
    fn static_name(&self) -> String {
        self.name.to_uppercase().replace(['-', ' '], "_")
    }
}

/// The `.tmx` files in `dir` and the folders in it.
/// `path` with its `..`s taken out, as written: `maps/village/../frog.lisp`
/// is `maps/frog.lisp`.
fn lexical(path: &Path) -> PathBuf {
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

fn tmx_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            found.extend(tmx_files(&path));
        } else if path.extension().is_some_and(|ext| ext == "tmx") {
            found.push(path);
        }
    }
    found
}

/// The data file `file`, `(include "file")`s in place, read by `parse`;
/// an error names the file it's in.
fn data<T>(file: &str, parse: impl FnOnce(&str) -> Result<T, String>) -> T {
    let src = fs::read_to_string(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let read = |path: &Path| fs::read_to_string(path).map_err(|e| e.to_string());
    let included =
        script::include(&src, Path::new(""), &read).unwrap_or_else(|e| panic!("{file}: {e}"));
    for path in &included.files {
        println!("cargo:rerun-if-changed={}", path.display());
    }
    parse(&included.src).unwrap_or_else(|e| panic!("{file}: {}", included.locate(e)))
}

fn parse_map(path: &Path, ctx: &mut Context) -> MapParts {
    let fail = |msg: &str| -> ! { panic!("{}: {msg}", path.display()) };
    let map = tiled::Loader::new()
        .load_tmx_map(path)
        .unwrap_or_else(|e| fail(&e.to_string()));
    if map.tile_width != TILE || map.tile_height != TILE {
        fail("tiles must be 16×16");
    }

    let mut parts = MapParts {
        width: map.width,
        height: map.height,
        levels: Vec::new(),
        above: Vec::new(),
        zones: Vec::new(),
        fishing: Vec::new(),
        lying: Vec::new(),
        flowing: Vec::new(),
        gaps: Vec::new(),
        plates: Vec::new(),
        points: HashMap::new(),
        lines: HashMap::new(),
        warps: Vec::new(),
        npcs: Vec::new(),
        names: Vec::new(),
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
        flipped: false,
        music: match map.properties.get("music") {
            Some(tiled::PropertyValue::StringValue(name)) => {
                Some(ctx.track(name).unwrap_or_else(|e| fail(&e)))
            }
            // Without it, loading a save there would play what the new
            // game starts with.
            None => fail("needs a music property"),
            _ => fail("music must be a string"),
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
        overworld: match map.properties.get("overworld") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("overworld must be a bool"),
        },
        dark: match map.properties.get("dark") {
            Some(tiled::PropertyValue::BoolValue(b)) => *b,
            None => false,
            _ => fail("dark must be a bool"),
        },
        torches: Vec::new(),
    };
    parts.level(0);
    ctx.map.clone_from(&parts.name);
    ctx.place.clone_from(&parts.title);
    for layer in map.layers() {
        add_layer(&mut parts, layer, 0, ctx).unwrap_or_else(|e| fail(&e));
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
    if parts.flipped {
        println!(
            "cargo:warning={}: flipped and rotated tiles are drawn unflipped",
            path.display()
        );
    }
    // The map's own script, first of all: an NPC nobody sees.
    match map.properties.get("init") {
        Some(tiled::PropertyValue::StringValue(init)) => {
            let script = ctx
                .compile(&format!("(on start {init})"), Some(&parts.dir))
                .unwrap_or_else(|e| fail(&format!("init: {e}")));
            parts.npcs.insert(0, hidden_npc(":init", &script, ctx));
        }
        None => {}
        _ => fail("init must be a string, script commands"),
    }
    if parts.npcs.len() > MAX_NPCS {
        fail(&format!("at most {MAX_NPCS} NPCs per map"));
    }
    parts
}

/// Rust code for a map. `maps` are all maps, for warps to other maps.
fn map_code(parts: &MapParts, maps: &[MapParts]) -> String {
    let fail = |msg: &str| -> ! { panic!("map {}: {msg}", parts.name) };
    let layers = |layers: &[Vec<u16>]| {
        let layers: Vec<String> = layers.iter().map(|l| format!("&{l:?}")).collect();
        format!("&[{}]", layers.join(", "))
    };
    let levels: Vec<String> = parts
        .levels
        .iter()
        .map(|(tiles, collision, ground)| {
            format!(
                "Level {{ layers: {}, collision: &{collision:?}, ground: {ground} }}",
                layers(tiles)
            )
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
            let wet = (parts.fishing.iter()).any(|&(fx, fy, w, h, _)| {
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
        .map(|(x, y, w, h, catches)| {
            format!(
                "Water {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), catches: {catches} }}"
            )
        })
        .collect();
    let flowing: Vec<String> = (parts.flowing.iter())
        .map(|(x, y, w, h, flow)| {
            format!("(Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), Dir::{flow})")
        })
        .collect();
    let gaps: Vec<String> = (parts.gaps.iter())
        .map(|(x, y, w, h)| format!("Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h}))"))
        .collect();
    let plates: Vec<String> = (parts.plates.iter())
        .map(|(x, y, w, h, flag)| {
            format!("(Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), {flag})")
        })
        .collect();
    let warps: Vec<String> = parts
        .warps
        .iter()
        .map(|(x, y, w, h, map, point, secret)| {
            let warp = warp_code((*x, *y, *w, *h), map, point, maps).unwrap_or_else(|e| fail(&e));
            warp.replace("secret: false", &format!("secret: {secret}"))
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
    above: {},
    zones: &[{}],
    fishing: &[{}],
    lying: &[{}],
    flowing: &[{}],
    plates: &[{}],
    gaps: &[{}],
    warps: &[{}],
    npcs: &[{}],
    birds: &[{}],
    leaves: {},
    clouds: {},
    rain: {},
    overworld: {},
    dark: {},
    torches: &[{}],
    music: {:?},
    exit: {},
    id: {:?},
    name: {:?},
}};
",
        parts.static_name(),
        parts.width,
        parts.height,
        levels.join(",\n        "),
        layers(&parts.above),
        zones.join(", "),
        fishing.join(", "),
        lying.join(", "),
        flowing.join(", "),
        plates.join(", "),
        gaps.join(", "),
        warps.join(",\n        "),
        parts.npcs.join(",\n        "),
        parts.birds.join(",\n        "),
        parts.leaves,
        parts.clouds,
        parts.rain,
        parts.overworld,
        parts.dark,
        (parts.torches.iter())
            .map(|(x, y)| format!("Point::new({x}, {y})"))
            .collect::<Vec<_>>()
            .join(", "),
        parts.music,
        exit,
        parts.name,
        parts.title,
    )
}

/// Rust code for a `Warp` from the area at `x, y` sized `w × h` to the point
/// named `point` in `map`.
fn warp_code(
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
         to: Point::new({tx}, {ty}), facing: {facing}, secret: false }}"
    ))
}

/// "left" → "Left".
fn direction(name: &str) -> Result<&'static str, String> {
    match name {
        "up" => Ok("Up"),
        "down" => Ok("Down"),
        "left" => Ok("Left"),
        "right" => Ok("Right"),
        _ => Err("facing must be up, down, left or right".into()),
    }
}

/// "level 2" → 2.
fn parse_level(name: &str) -> Option<u8> {
    name.trim()
        .to_lowercase()
        .strip_prefix("level")?
        .trim()
        .parse()
        .ok()
}

/// Adds a layer drawn at height `level`; group layers named "level N" hold
/// the layers of level N.
fn add_layer(
    parts: &mut MapParts,
    layer: tiled::Layer,
    level: u8,
    ctx: &mut Context,
) -> Result<(), String> {
    let name = layer.name.trim().to_lowercase();
    match layer.layer_type() {
        tiled::LayerType::Tiles(tiled::TileLayer::Finite(tiles)) => {
            let (width, height) = (parts.width as i32, parts.height as i32);
            if name == "collision" {
                for y in 0..height {
                    for x in 0..width {
                        if let Some(tile) = tiles.get_tile(x, y) {
                            let code = ctx.collision_code(&tile)?;
                            parts.level(level).1[(y * width + x) as usize] = code;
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
                        parts.flipped |= t.flip_h || t.flip_v || t.flip_d;
                        ctx.atlas.add(t.get_tileset(), t.id(), &mut ctx.images)
                    }));
                }
            }
            if name.starts_with("above") {
                parts.above.push(data);
            } else {
                let (layers, _, ground) = parts.level(level);
                if GROUND_LAYERS.contains(&name.as_str()) {
                    *ground |= 1 << layers.len();
                }
                layers.push(data);
            }
        }
        tiled::LayerType::Tiles(tiled::TileLayer::Infinite(_)) => {
            return Err(
                "infinite maps are not supported, uncheck Map → Map Properties → Infinite".into(),
            );
        }
        tiled::LayerType::Objects(objects) => {
            for object in objects.objects() {
                parts.names.push(object.name.clone());
                if [
                    "sprite", "animal", "monster", "script", "flat", "frozen", "push",
                ]
                .iter()
                .any(|key| object.properties.contains_key(*key))
                {
                    // Battles need the party spread out, and their windows
                    // and the world at one scale.
                    if parts.overworld && object.properties.contains_key("monster") {
                        return Err(format!(
                            "NPC \"{}\": no monsters on an overworld, it has no battles",
                            object.name
                        ));
                    }
                    let npc = convert_npc(&object, level, &parts.dir, ctx)
                        .map_err(|e| format!("NPC \"{}\": {e}", object.name))?;
                    parts.npcs.push(npc);
                } else if ["chest", "contains"]
                    .iter()
                    .any(|key| object.properties.contains_key(*key))
                {
                    let chest = convert_chest(&object, level, &parts.name, ctx)
                        .map_err(|e| format!("chest \"{}\": {e}", object.name))?;
                    parts.npcs.push(chest);
                } else if object.properties.contains_key("plot") {
                    let plot = convert_plot(&object, level, &parts.name, ctx)
                        .map_err(|e| format!("plot \"{}\": {e}", object.name))?;
                    parts.npcs.push(plot);
                } else if let Some(tiled::PropertyValue::StringValue(name)) =
                    object.properties.get("bird")
                {
                    let (sheet, _) = ctx.animal(name).map_err(|e| format!("bird: {e}"))?;
                    let (x, y) = (object.x as i32, object.y as i32);
                    parts.birds.push(format!(
                        "BirdDef {{ feet: Point::new({x}, {y}), sheet: &{sheet} }}"
                    ));
                } else if object.properties.contains_key("sign") {
                    let sign = convert_sign(&object, level, ctx)
                        .map_err(|e| format!("sign \"{}\": {e}", object.name))?;
                    parts.npcs.push(sign);
                } else if object.properties.contains_key("map") {
                    let warp = convert_warp(&object)
                        .map_err(|e| format!("warp \"{}\": {e}", object.name))?;
                    parts.warps.push(warp);
                } else if ["when", "unless", "away"]
                    .iter()
                    .any(|key| object.properties.contains_key(*key))
                {
                    // A tile there only now and then, like a plant that's
                    // picked: an NPC without a script.
                    let npc = convert_npc(&object, level, &parts.dir, ctx)
                        .map_err(|e| format!("object \"{}\": {e}", object.name))?;
                    parts.npcs.push(npc);
                } else if object.name == "plate" {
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
                    let flag = ctx.flags.id(flag);
                    parts.plates.push((x, y, width as u32, height as u32, flag));
                } else if object.name == "gap" {
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("gap must be a rectangle".into());
                    };
                    let (x, y) = (object.x as i32, object.y as i32);
                    parts.gaps.push((x, y, width as u32, height as u32));
                } else if object.name == "torch" {
                    let tiled::ObjectShape::Point(..) = object.shape else {
                        return Err("torch must be a point, where its flame is".into());
                    };
                    parts.torches.push((object.x as i32, object.y as i32));
                } else if object.name == "flowing" {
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
                    let lying = convert_lying(&object, &parts.name, ctx)
                        .map_err(|e| format!("catch \"{}\": {e}", object.name))?;
                    parts.lying.push(lying);
                } else if object.name == "fishing" {
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err("fishing must be a rectangle".into());
                    };
                    let catches =
                        convert_catches(&object, ctx).map_err(|e| format!("fishing: {e}"))?;
                    let (x, y) = (object.x as i32, object.y as i32);
                    parts
                        .fishing
                        .push((x, y, width as u32, height as u32, catches));
                } else if let Some(to) = parse_level(&object.name) {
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
fn convert_npc(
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
            // An item lying about, like an egg: its icon.
            None if let Some(StringValue(id)) = props.get("icon") => {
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
    let script = ctx
        .compile_with(&source, Some(dir), &props)
        .map_err(named)?;
    // Its tests, each once, on its map if it names one, else the first.
    let defs = script::Defs {
        consts: &ctx.consts,
        characters: &ctx.characters,
        cards: &ctx.cards,
        ..script::Defs::default()
    };
    for test in script::tests(&source, Some(dir), defs).map_err(named)? {
        let file = match (&test.file, &file) {
            (Some(included), _) => dir.join(included).display().to_string(),
            (None, Some(path)) => path.display().to_string(),
            (None, None) => format!("{}.tmx, {}'s script", ctx.map, object.name),
        };
        let here = test.map.as_ref().is_none_or(|map| *map == ctx.map);
        if let Some(map) = test.map.as_ref().filter(|_| !here) {
            ctx.elsewhere
                .push((file.clone(), test.line.line, map.clone()));
        }
        if here && ctx.tested.insert((file.clone(), test.line.line)) {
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
    let stance = script
        .ops
        .iter()
        .any(|op| matches!(op, script::Op::Stance(_)));
    let poses = match object.properties.get("sprite") {
        Some(StringValue(name)) if stance && sprite.starts_with("Sprite::Character") => {
            let [attack, down, cheer, jump] = ctx.poses(name)?;
            Some(format!(
                "Poses {{ attack: &{attack}, down: &{down}, cheer: &{cheer}, jump: &{jump} }}"
            ))
        }
        _ if stance => return Err("(stance …) needs a character's sprite".into()),
        _ => None,
    };
    npc_def(
        object,
        ctx,
        &sprite,
        Looks {
            poses,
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

/// A tile object's sprite, its tile `id` in its tileset: drawn flat, or
/// with property `tall` n, with the n - 1 tiles above it in the tileset, as
/// for a plant two tiles high; its water `frozen`, see [`Atlas::add`].
fn tile_sprite(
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
    let tiles: Vec<u16> = (ids.into_iter())
        .map(|id| match frozen {
            true => ctx.atlas.add_frozen(tileset, id, &mut ctx.images),
            false => ctx.atlas.add(tileset, id, &mut ctx.images),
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
struct Looks {
    opened: Option<String>,
    gone: Option<u16>,
    /// A character's poses, `Poses { … }`, for `(stance …)`.
    poses: Option<String>,
}

/// A warp: a rectangle with properties `map` (file name without extension)
/// and `to` (a point object in that map).
/// A warp: its area (x, y, width, height), to which map and point, and
/// whether it's `secret`, there only while Scan★ reveals it.
type WarpParts = (i32, i32, u32, u32, String, String, bool);

fn convert_warp(object: &tiled::Object) -> Result<WarpParts, String> {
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
    Ok((
        object.x as i32,
        object.y as i32,
        width as u32,
        height as u32,
        map.clone(),
        to.clone(),
        secret,
    ))
}

/// Something lying in the water, caught once: a point object with a
/// `catch` property naming an item or a card, and an optional `say`, said
/// on catching it; a flag remembers it's been caught.
fn convert_lying(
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

/// A `fishing` rectangle's `catches`, e.g. "fish 50, shrimp 30, fish-card
/// 2": items or cards and how often, out of their sum; as code.
fn convert_catches(object: &tiled::Object, ctx: &Context) -> Result<String, String> {
    let Some(tiled::PropertyValue::StringValue(list)) = object.properties.get("catches") else {
        return Err("needs catches, e.g. \"fish 50, shrimp 30\"".into());
    };
    let mut catches = Vec::new();
    let mut items = 0;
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
            items += 1;
            format!("Gain::Item({item})")
        } else {
            return Err(format!("unknown item or card {id}"));
        };
        catches.push(format!("({gain}, {weight})"));
    }
    // Without the Cards, cards aren't caught.
    if items == 0 {
        return Err("catches need an item, not just cards".into());
    }
    Ok(format!("&[{}]", catches.join(", ")))
}

/// A chest: an object with a `chest` property naming the item in it, an
/// optional `count`, and an optional `say`, a line said on opening it. It's
/// an NPC that gives the item once; a flag remembers that it's open. Or a
/// tile object with `contains` instead, looking like its tile: taking what
/// it holds takes it away (a herb), or with `open`, the id of another tile
/// in its tileset, shows that.
fn convert_chest(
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
            let leave = say.unwrap_or_else(|| "\"Huh? Just a card.\"".into());
            format!("(if (has {CARD_CASE}) {take} (do (open) (say {leave})))")
        }
        false => take,
    };
    // Locked with a code, the buttons to press.
    let take = match props.get("code") {
        Some(StringValue(code)) => format!(
            "(code \"Locked. The code?\" (({code}) {take}) (else (say \"It won't open.\")))"
        ),
        None => take,
        _ => return Err("code must be buttons, as in (code …)".into()),
    };
    let source = format!("(on interact (if {flag} (say \"It's empty.\") {take}))");
    let script = ctx.compile(&source, None)?;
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
    let Some(tile) = object.get_tile() else {
        return Err("contains is for tile objects".into());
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
        None => Looks {
            gone: Some(opened),
            ..Looks::default()
        },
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
fn convert_plot(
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
            let n = ctx
                .atlas
                .add(tile.get_tileset(), tile.id(), &mut ctx.images);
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
            script::Effect::Seed(crop, n) => Some((
                item.id.clone(),
                format!("{flag}:{}", item.id),
                ctx.items[usize::from(*crop)].id.clone(),
                *n,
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
        plant += &format!(
            "({seed} (take {seed} 1) (set {planted}) (say \"Planted! It'll be ready tomorrow.\"))"
        );
    }
    // Care, cast or its scroll, ripens it at once, asked for after "Something's
    // growing", or with Y.
    let care = format!("(when (can-cast {CARE}) (take-spell))");
    let care_ask = format!(
        "(when (and (not {ripe}) (or {})) \
         (take-spell ({CARE} (set {ripe}) (say \"It shoots up, ripe already!\")) (else)))",
        growing.join(" "),
    );
    let empty = format!(
        "(if {weeds} (do (clear {weeds}) (say \"You pull out the weeds.\")) \
         (if {ripe} (do {harvest} (clear {ripe})) \
         (if (or {}) (do (say \"Something's growing. It'll be ready tomorrow.\") {care}) \
         (if (or {}) (pick-item \"Plant what?\" {plant} (else)) (say \"Soft soil, good for seeds.\")))))",
        growing.join(" "),
        have.join(" "),
    );
    let source = match start.as_str() {
        "" => format!("(on interact {empty}) (on cast {care_ask})"),
        "bush" => format!(
            "(on interact (if {flag} {empty} (do \
             (say \"A tough bush. Nothing can grow here unless something is done about it.\") \
             (take-spell)))) \
             (on cast (if {flag} {care_ask} \
             (take-spell (fire (set {flag}) (say \"The bush burns away!\") {then}) \
             (rock (set {flag}) (say \"Rocks smash the bush to bits!\") {then}) \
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

/// Something invisible to talk to, drawn by the map: a point, or a
/// rectangle that's in the way and there to talk to all over. Its sprite
/// and feet.
fn hidden(object: &tiled::Object) -> (String, (i32, i32)) {
    let (x, y) = (object.x as i32, object.y as i32);
    match object.shape {
        tiled::ObjectShape::Rect { width, height } => {
            let (w, h) = (width as i32, height as i32);
            (
                format!("Sprite::Hidden(Size::new({w}, {h}))"),
                (x + w / 2, y + h - 2),
            )
        }
        _ => ("Sprite::Hidden(HITBOX.size)".into(), (x, y)),
    }
}

/// A sign: an object with a `sign` property, the text shown when the player
/// reads it. The sign itself is drawn by the map.
fn convert_sign(object: &tiled::Object, level: u8, ctx: &mut Context) -> Result<String, String> {
    let Some(tiled::PropertyValue::StringValue(text)) = object.properties.get("sign") else {
        return Err("sign must be a string".into());
    };
    let script = ctx.compile(&format!("(on interact (say {text:?}))"), None)?;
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
fn test_code(pending: &Pending, parts: &MapParts, ctx: &mut Context) -> Result<String, String> {
    use script::{Place, TestDoes};
    let Pending { test, file, .. } = pending;
    let script = ctx
        .compile_test(test, &pending.dir, &pending.props)
        .map_err(|e| format!("{file}: {e}"))?;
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
            TestDoes::Script(_) | TestDoes::Expect(_) => Ok(format!("Does::Script(\"step-{k}\")")),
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
            TestDoes::Cards(won) => Ok(format!("Does::Cards({won:?})")),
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
fn npc_def(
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
    let mut flag = |key: &str| match object.properties.get(key) {
        Some(tiled::PropertyValue::StringValue(flag)) => Ok(Some(ctx.flags.id(flag))),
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
    // There only while Scan★ reveals it.
    let secret = match object.properties.get("secret") {
        Some(tiled::PropertyValue::BoolValue(b)) => *b,
        None => false,
        _ => return Err("secret must be a bool".into()),
    };
    // A block to push, on to plates.
    let push = match object.properties.get("push") {
        Some(tiled::PropertyValue::BoolValue(b)) if object.get_tile().is_some() => *b,
        None => false,
        _ => return Err("push must be a bool, on a tile object".into()),
    };
    let plot = plot.map_or("None".into(), |n| format!("Some(&PLOT_{n})"));
    if monster.is_none() && (defeated.is_some() || reach > 0 || ambush || random) {
        return Err("only monsters can have defeated, reach, ambush or random".into());
    }
    let giver = Giver {
        name: capital(name),
        face: ctx.face(object),
    };
    let ops = ops_code(script, ctx, &giver);
    Ok(format!(
        "NpcDef {{ name: {name:?}, sprite: {sprite}, poses: {poses}, chest: {chest:?}, opened: {opened}, plot: {plot}, monster: {monster:?}, \
         feet: Point::new({x}, {y}), level: {level}, \
         dir: Dir::{facing}, ops: &[{}], start: {:?}, talk: {:?}, touch: {:?}, events: &{:?}, \
         when: {when:?}, unless: {unless:?}, away: {away:?}, defeated: {defeated:?}, reach: {reach}, ambush: {ambush}, random: {random}, \
         push: {push}, secret: {secret} }}",
        ops.join(", "),
        script.start,
        script.talk,
        script.touch,
        script.events,
    ))
}

/// An NPC nobody sees, nowhere, running `script`: a map's `init`, the
/// start screen's.
fn hidden_npc(name: &str, script: &script::Script, ctx: &mut Context) -> String {
    let ops = ops_code(script, ctx, &Giver::default()).join(", ");
    format!(
        "NpcDef {{ name: {name:?}, sprite: Sprite::Hidden(Size::zero()), poses: None, chest: None, \
         opened: None, plot: None, monster: None, feet: Point::new(-64, -64), level: 0, dir: Dir::Down, \
         ops: &[{ops}], start: {:?}, talk: {:?}, touch: {:?}, events: &{:?}, when: None, \
         unless: None, away: None, defeated: None, reach: 0, ambush: false, random: false, \
         push: false, secret: false }}",
        script.start, script.talk, script.touch, script.events,
    )
}

/// `name` with a capital: "fisher" → "Fisher".
fn capital(name: &str) -> String {
    let mut chars = name.chars();
    chars
        .next()
        .map_or(String::new(), |c| c.to_uppercase().chain(chars).collect())
}

/// A favour's name in code, for `(done id)`.
fn errand_name(id: &str) -> String {
    format!("ERRAND_{}", id.to_uppercase().replace('-', "_"))
}

/// A script's ops as code, what they name numbered: warps, resolved once
/// all maps are read, music; what it notes in the journal is `giver`'s.
fn ops_code(script: &script::Script, ctx: &mut Context, giver: &Giver) -> Vec<String> {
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
            | script::Op::Spark(n)
            | script::Op::Music(Some(n))
            | script::Op::Errand(n) = &mut op
            {
                *n = numbers[usize::from(*n)] as u16;
            }
            script::rust(&op)
        })
        .collect()
}

/// Where `what` is in `list`, put there if it isn't.
fn position_or_push<T: PartialEq>(list: &mut Vec<T>, what: T) -> usize {
    let found = list.iter().position(|t| *t == what);
    found.unwrap_or_else(|| {
        list.push(what);
        list.len() - 1
    })
}

/// Tiles used by the maps, in order of first use. Tile `n` is at y = 16 × (n - 1),
/// 0 means no tile.
#[derive(Default)]
struct Atlas {
    /// By tileset image, tile and whether its water is frozen.
    index: HashMap<(PathBuf, u32, bool), u16>,
    pixels: Vec<u16>,
    /// Animated tile and its frames: tile and duration in ms.
    animations: Vec<(u16, Vec<(u16, u32)>)>,
    /// Each tile with water in it, and the tile with that water frozen.
    frozen: Vec<(u16, u16)>,
}

/// Water's colour in the tilesets, and the light streaks ice has over it,
/// as in the pack's snowy ice tiles: where a tile's x + y, mod 16, is one
/// of [`ICE_STREAKS`].
const WATER: u16 = rgb565(113, 221, 238);
const ICE: u16 = rgb565(212, 245, 250);
const ICE_STREAKS: [u32; 8] = [0, 1, 8, 9, 10, 11, 12, 13];

const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16) >> 3) << 11 | ((g as u16) >> 2) << 5 | (b as u16) >> 3
}

impl Atlas {
    fn add(&mut self, tileset: &tiled::Tileset, id: u32, images: &mut Images) -> u16 {
        self.add_tile(tileset, id, images, false)
    }

    /// Tile `id` with its water frozen: streaked like the pack's ice, and
    /// still, so ice can lie beside grass, where the pack has none.
    fn add_frozen(&mut self, tileset: &tiled::Tileset, id: u32, images: &mut Images) -> u16 {
        self.add_tile(tileset, id, images, true)
    }

    fn add_tile(
        &mut self,
        tileset: &tiled::Tileset,
        id: u32,
        images: &mut Images,
        frozen: bool,
    ) -> u16 {
        let image = tileset.image.as_ref().unwrap_or_else(|| {
            panic!(
                "tileset {}: image collections are not supported",
                tileset.name
            )
        });
        let key = (image.source.clone(), id, frozen);
        if let Some(&n) = self.index.get(&key) {
            return n;
        }
        if tileset.tile_width != TILE || tileset.tile_height != TILE {
            panic!("tileset {}: tiles must be 16×16", tileset.name);
        }

        let sheet = images.get(&image.source);
        let step = TILE + tileset.spacing;
        let x0 = tileset.margin + id % tileset.columns * step;
        let y0 = tileset.margin + id / tileset.columns * step;
        let mut water = false;
        for y in y0..y0 + TILE {
            for x in x0..x0 + TILE {
                let pixel = sheet.pixels[(y * sheet.width + x) as usize];
                water |= pixel == WATER;
                let streak = ICE_STREAKS.contains(&((x - x0 + y - y0) % TILE));
                self.pixels.push(match frozen && pixel == WATER && streak {
                    true => ICE,
                    false => pixel,
                });
            }
        }
        let n = u16::try_from(self.pixels.len() / (TILE * TILE) as usize).expect("too many tiles");
        self.index.insert(key, n);
        // Water an Ice spell can freeze where it lies.
        if water && !frozen {
            let ice = self.add_tile(tileset, id, images, true);
            self.frozen.push((n, ice));
        }

        let animation = tileset.get_tile(id).and_then(|tile| tile.animation.clone());
        if let Some(frames) = animation.filter(|_| !frozen) {
            let frames = frames
                .iter()
                .map(|frame| (self.add(tileset, frame.tile_id, images), frame.duration))
                .collect();
            self.animations.push((n, frames));
        }
        n
    }
}

struct Image {
    width: u32,
    pixels: Vec<u16>,
}

/// Decoded PNGs by path.
#[derive(Default)]
struct Images(HashMap<PathBuf, Rc<Image>>);

impl Images {
    fn get(&mut self, path: &Path) -> Rc<Image> {
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| decode(path).into())
            .clone()
    }
}

fn decode(path: &Path) -> Image {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => panic!("{}: unsupported color type {other:?}", path.display()),
    };
    let pixels = buf[..info.buffer_size()]
        .chunks_exact(channels)
        .map(|px| {
            let opaque = channels == 3 || px[3] >= 128;
            match (opaque, rgb565(px[0], px[1], px[2])) {
                (false, _) => TRANSPARENT,
                (true, TRANSPARENT) => TRANSPARENT ^ 1,
                (true, c) => c,
            }
        })
        .collect();
    Image {
        width: info.width,
        pixels,
    }
}

/// `path` in the assets: ours if we have it, else the pack's.
fn asset(path: impl AsRef<Path>) -> PathBuf {
    let own = Path::new(OWN).join(&path);
    if own.exists() {
        own
    } else {
        Path::new(PACK).join(path)
    }
}

/// The folder `name` in `base` in the assets, ours or the pack's, whatever
/// the case of its letters (on macOS and Windows "oldman" opens "OldMan",
/// so it should here too). Returns its path in the assets, for `asset`.
fn folder(base: &str, name: &str) -> Option<PathBuf> {
    let exact = Path::new(base).join(name);
    if asset(&exact).is_dir() {
        return Some(exact);
    }
    [OWN, PACK]
        .iter()
        .filter_map(|root| fs::read_dir(Path::new(root).join(base)).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.file_name()))
        .find(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
        .map(|n| Path::new(base).join(n))
}

/// A weapon held out, from a `SpriteInHand.png` (pointing down, the
/// handle at the top): four square frames side by side pointing down, up,
/// left and right like the columns of the character sheets, each with the
/// handle in the middle.
fn in_hand(image: &Image) -> Image {
    let w = image.width as i32;
    let h = image.pixels.len() as i32 / w;
    let frame = 2 * w.max(h) + 2;
    let mut pixels = vec![TRANSPARENT; (4 * frame * frame) as usize];
    type Turn = fn(i32, i32) -> (i32, i32);
    let turns: [Turn; 4] = [
        |x, y| (x, y),
        |x, y| (-x, -y),
        |x, y| (-y, x),
        |x, y| (y, -x),
    ];
    for (n, turn) in turns.iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let color = image.pixels[(y * w + x) as usize];
                if color == TRANSPARENT {
                    continue;
                }
                let (dx, dy) = turn(x - w / 2, y);
                let (fx, fy) = (n as i32 * frame + frame / 2 + dx, frame / 2 + dy);
                pixels[(fy * 4 * frame + fx) as usize] = color;
            }
        }
    }
    Image {
        width: (4 * frame) as u32,
        pixels,
    }
}

/// `image` cut down to what's drawn in it.
fn trimmed(image: &Image) -> Image {
    let (width, height) = (image.width, image.pixels.len() as u32 / image.width);
    let drawn = |x: u32, y: u32| image.pixels[(y * width + x) as usize] != TRANSPARENT;
    let xs: Vec<u32> = (0..width)
        .filter(|&x| (0..height).any(|y| drawn(x, y)))
        .collect();
    let ys: Vec<u32> = (0..height)
        .filter(|&y| (0..width).any(|x| drawn(x, y)))
        .collect();
    let (Some(&left), Some(&right), Some(&top), Some(&bottom)) =
        (xs.first(), xs.last(), ys.first(), ys.last())
    else {
        panic!("an empty icon");
    };
    let pixels = (top..=bottom)
        .flat_map(|y| (left..=right).map(move |x| image.pixels[(y * width + x) as usize]))
        .collect();
    Image {
        width: right - left + 1,
        pixels,
    }
}

fn to_bytes(pixels: &[u16]) -> Vec<u8> {
    pixels.iter().flat_map(|p| p.to_le_bytes()).collect()
}

/// A collision tileset image's width, and which of its pixels aren't
/// transparent.
fn solid_pixels(path: &Path) -> (u32, Vec<bool>) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let solid = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[3] > 0)
            .collect(),
        _ => vec![true; (info.width * info.height) as usize],
    };
    (info.width, solid)
}
