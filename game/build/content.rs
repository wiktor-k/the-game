//! What `*.lisp` lists, as the game's tables: characters, monsters, cards,
//! songs, items, skills and animations.

use super::*;
use script::{Effect, Kind};

/// The characters, `CHARACTERS`.
pub fn characters(ctx: &mut Context) -> String {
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
            let edible = item.filter(|&n| ctx.items[n].is("food"));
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
        let limit = c.limit.as_ref().map_or("None".into(), |l| {
            format!(
                "Some(LimitDef {{ name: {:?}, input: {}, power: {}, by: {} }})",
                l.name,
                script::rust(&l.input),
                l.power,
                script::rust(&l.by)
            )
        });
        writeln!(
            code,
            "    CharacterDef {{ name: {:?}, sprite: &{sprite}, \
             poses: Poses {{ attack: &{attack}, down: &{down}, cheer: &{cheer}, jump: &{jump} }}, hp: {}, max_hp: {}, \
             mp: {}, max_mp: {}, attack: {}, defense: {}, speed: {}, luck: {}, gear: {gear:?}, favorite: {favorite:?}, \
             refuses: &{:?}, affinity: {:?}, scrolls: &{scrolls:?}, limit: {limit} }},",
            c.name, c.hp, c.max_hp, c.mp, c.max_mp, c.attack, c.defense, c.speed, c.luck, c.refuses, c.affinity
        )
        .unwrap();
    }
    code += "];\n";
    code
}

/// The monsters, `MONSTERS`.
pub fn monsters(ctx: &mut Context) -> String {
    let mut code = String::new();
    writeln!(code, "pub static MONSTERS: &[MonsterDef] = &[").unwrap();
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
        let [flinch, raise, strike_with] = ["Hit", "Charge", "Attack"].map(|act| {
            ctx.monster_act(&m.sprite, act)
                .unwrap_or_else(|e| panic!("monsters.lisp: {e}"))
        });
        let rare = m.rare.as_ref().map(|(kind, chance)| {
            let n = ctx.monsters.iter().position(|other| other.id == *kind);
            (n.expect("checked by the script crate"), *chance)
        });
        let points: Vec<(usize, bool)> = (m.points.iter())
            .map(|(kind, secret)| {
                let n = ctx.monsters.iter().position(|other| other.id == *kind);
                (n.expect("checked"), *secret)
            })
            .collect();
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
            "    MonsterDef {{ name: {:?}, hp: {}, mp: {}, attack: {}, \
             defense: {}, speed: {}, luck: {}, ap: {}, gold: {}, music: {music:?}, about: {:?}, boss: {}, no_status: {}, \
             element: {}, affinity: {:?}, inflicts: {}, timed: {}, sprite: {sprite}, flinch: {flinch}, raise: {raise}, strike: {strike_with}, anim: {}, drain_anim: {}, sap_anim: {}, rare: {rare:?}, points: &{points:?}, items: &{items:?}, steals: &{steals:?}, card: {card:?}, skills: &{:?}, ops: &[{}], turn: {:?}, attacked: {:?}, hit: {:?}, elements: {:?}, hurt: {:?}, dead: {:?} }},",
            m.name,
            m.hp,
            m.mp,
            m.attack,
            m.defense,
            m.speed,
            m.luck,
            m.ap,
            m.gold,
            m.about.as_deref().unwrap_or(""),
            m.boss,
            m.no_status,
            match m.element {
                Some((affinity, spell)) =>
                    format!("Some((Affinity::{affinity:?}, Spell::{spell:?}))"),
                None => "None".into(),
            },
            m.affinity,
            match m.inflicts {
                Some((status, n)) => format!("Some((Status::{status:?}, {n}))"),
                None => "None".into(),
            },
            m.timed,
            ctx.anim(strike),
            ctx.anim(m.drain_anim.as_deref().unwrap_or(strike)),
            ctx.anim(m.sap_anim.as_deref().unwrap_or("ice")),
            m.skills(&ctx.skills),
            ops.join(", "),
            script.turn,
            script.attacked,
            script.hit,
            script.elements,
            script.hurt,
            script.dead,
        )
        .unwrap();
    }
    code += "];\n";
    code
}

/// The static with effect `fx`'s sheet.
pub fn fx_sheet(fx: &script::Fx) -> String {
    format!("FX_{}_SHEET", fx.name.to_uppercase().replace('-', "_"))
}

/// The static `name` for effect `fx`, its sheet `name` and `_SHEET`.
fn effect(name: &str, fx: &script::Fx) -> String {
    format!(
        "pub static {name}: Fx = Fx {{ sheet: &{name}_SHEET, width: {}, pace: {}, frame: {:?} }};\n",
        fx.width, fx.pace, fx.frame
    )
}

/// The effects and animations of `anims.lisp`: a static for each effect,
/// `FX_SLASH`, all of them in `EFFECTS`; `ANIMS`, and the numbers of those
/// the game plays by itself.
pub fn anims_code(anims: &script::Anims) -> String {
    let mut code = String::new();
    let mut all = Vec::new();
    for fx in &anims.effects {
        let sheet = fx_sheet(fx);
        let name = sheet.trim_end_matches("_SHEET");
        code += &effect(name, fx);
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
        "slash", "steal", "blast", "heal", "boost", "revive", "reflect", "vanish", "appear",
        "call", "stare", "charge", "rise", "bounce", "limit", "fist", "step", "bell",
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

/// Notes the effects' sheets, checked to be whole frames.
pub fn effect_sheets(ctx: &mut Context) {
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
}

/// What one of a card's `(does …)` is: a skill, so much in a `percent` as
/// strong, or an item; only what can be for everyone.
fn does(ctx: &Context, id: &str, percent: Option<u16>) -> Result<String, String> {
    if let Some(n) = ctx.skills.iter().position(|s| s.id == id) {
        return match ctx.skills[n].kind {
            Kind::Spell(..) | Kind::Star { .. } | Kind::Heal(_) | Kind::Boost(_) => {
                let percent = percent.unwrap_or(100);
                Ok(format!("crate::cards::Does::Skill({n}, {percent}), "))
            }
            _ => Err(format!("(does {id}): only a spell, healing or a boost")),
        };
    }
    let Some(n) = ctx.items.iter().position(|i| i.id == id) else {
        return Err(format!("(does {id}): no such skill or item"));
    };
    match ctx.items[n].effect {
        Effect::HealAll(_) | Effect::Blast(_) if percent.is_none() => {
            Ok(format!("crate::cards::Does::Item({n}), "))
        }
        _ => Err(format!(
            "(does {id}): only an item for everyone, or a bomb, as it is"
        )),
    }
}

/// The cards, `CARDS`, and the item that holds them.
pub fn cards(ctx: &mut Context) -> String {
    let mut code = String::new();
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
        let does: String = (card.does.iter())
            .map(|(id, percent)| {
                does(ctx, id, *percent).unwrap_or_else(|e| panic!("cards.lisp: {}: {e}", card.id))
            })
            .collect();
        let calls: Vec<usize> = (card.calls.iter())
            .map(|id| {
                let monster = ctx.monsters.iter().position(|m| m.id == *id);
                monster.unwrap_or_else(|| {
                    panic!("cards.lisp: {} calls {id}, not in monsters.lisp", card.id)
                })
            })
            .collect();
        writeln!(
            code,
            "    CardDef {{ name: {:?}, sprite: &{sprite}, strength: {}, arrows: {:#010b}, about: {:?}, \
             unique: {}, becomes: [{}, {}], calls: &{calls:?}, does: &[{does}] }},",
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
    // Scripts have it written out, see `script::each_row`; the bench asks.
    let scales: Vec<u8> = ctx.cards.chunks(row).map(|r| r[0].scales).collect();
    writeln!(
        code,
        "/// What the snake gives for all of each row, in Scales.\n#[cfg(test)]\n\
         pub const ROW_SCALES: [u8; {}] = {scales:?};",
        scales.len()
    )
    .unwrap();
    let ids: Vec<&str> = ctx.cards.iter().map(|c| c.id.as_str()).collect();
    writeln!(code, "pub static CARD_IDS: [&str; CARD_COUNT] = {ids:?};").unwrap();
    writeln!(
        code,
        "/// The item that holds cards: without it, none come in."
    )
    .unwrap();
    writeln!(
        code,
        "pub const CARD_CASE: usize = {};\n/// The snake's money, for cards given.\npub const SCALE: usize = {};",
        ctx.item_index(CARD_CASE),
        ctx.item_index("scale")
    )
    .unwrap();
    code
}

/// The Pan Flute and its songs, `SONGS`, each with the flag learning it sets
/// and the event it is to those nearby; two do something of their own.
pub fn songs(ctx: &mut Context) -> String {
    let mut code = String::new();
    writeln!(
        code,
        "pub const PAN_FLUTE: usize = {};\npub static SONGS: &[SongDef] = &[",
        ctx.item_index(PAN_FLUTE)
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
        "#[cfg(test)]\npub const FISHING_ROD: usize = {};\npub const BAIT: usize = {};\npub const FISHING_LOG: usize = {};\npub const COOKBOOK: usize = {};\npub const TILE_BAG: usize = {};\npub const OWN_SCROLL: usize = {};\n\
         pub const NO_BAIT_SAY: &str = {:?};\npub const NO_SLOTTED_BAIT_SAY: &str = {:?};",
        ctx.item_index(FISHING_ROD),
        ctx.item_index(BAIT),
        ctx.item_index(FISHING_LOG),
        ctx.item_index(COOKBOOK),
        ctx.item_index(TILE_BAG),
        ctx.item_index(OWN_SCROLL),
        ctx.text("no-bait"),
        ctx.text("no-slotted-bait")
    )
    .unwrap();
    code
}

/// The boards of gear `item`: a weapon's slots', those it has and plain ones;
/// another piece's, if it has one.
fn boards(item: &script::Item) -> String {
    let plain = vec![[None; script::ACROSS]; 3];
    let weapon = matches!(item.effect, script::Effect::Equip(script::Slot::Weapon, ..));
    // Nothing's laid where a scroll's burned in: those come first.
    let free = |n: usize| item.boards.get(n.checked_sub(item.burned.len())?);
    let slots = (0..usize::from(item.slots)).map(|n| free(n).unwrap_or(&plain));
    let boards: Vec<_> = match weapon {
        true => slots.collect(),
        false => item.boards.iter().collect(),
    };
    let boards: Vec<String> = boards.iter().map(|rows| format!("&{rows:?}")).collect();
    format!("[{}]", boards.join(", "))
}

/// What gear does by itself, `HABITS`.
pub fn habits(ctx: &Context) -> String {
    let mut code = "pub static HABITS: &[HabitDef] = &[\n".to_owned();
    for habit in &ctx.habits {
        writeln!(
            code,
            "    HabitDef {{ name: {:?}, written: {}, does: {}, about: {:?} }},",
            habit.name,
            script::rust(&habit.written),
            script::rust(&habit.does),
            habit.about,
        )
        .unwrap();
    }
    code + "];\n"
}

/// What a scroll's tiles say has to be what it teaches, if that's written in
/// tiles at all.
fn check_written(ctx: &Context, item: &script::Item, skill: usize) {
    let Some(written) = ctx.skills[skill].written else {
        return;
    };
    let said = script::read_tiles(&script::Board::new(&item.tiles), 0);
    assert!(
        said.is_ok_and(|said| said.meaning == written),
        "items.lisp: {}'s tiles don't say {}, (written …) in skills.lisp: {:?}, not {written:?}",
        item.id,
        ctx.skills[skill].id,
        said.map(|said| said.meaning)
    );
}

/// The items, `ITEMS`, and which of them are of use in battle.
pub fn items(ctx: &mut Context, out: &Path) -> String {
    let mut code = String::new();
    writeln!(code, "pub static ITEMS: &[ItemDef] = &[").unwrap();
    let mut held_code = String::new();
    for item in ctx.items.clone() {
        // One for all unknown gear of a kind.
        let icon = match item.unknown {
            Some(_) => format!("UNKNOWN_{}", item.name),
            None => item.id.replace('-', "_"),
        };
        let icon_path = Path::new(ITEM_ICONS).join(&item.icon);
        let icon = match item.tile {
            Some(script::Tile(n)) => format!("SIGNS[{n}]"),
            None if !item.joined.is_empty() => look::strip_name(&item.id),
            None => {
                let icon = format!("ICON_{}", icon.to_uppercase());
                ctx.sheets.insert(icon.clone(), asset(&icon_path));
                icon
            }
        };
        // Its strike in its colours: the slash's sheet again.
        let slash = item.tint.map(|tint| {
            ctx.tints.insert(icon.clone(), tint);
            let fx = (ctx.anims.effects.iter().find(|fx| fx.name == "slash")).cloned();
            let fx = fx.expect("anims.lisp needs the effect slash");
            let name = format!("FX_SLASH_{}", item.id.to_uppercase().replace('-', "_"));
            let sheet = format!("{name}_SHEET");
            (ctx.sheets).insert(sheet.clone(), asset(Path::new(FX).join(&fx.file)));
            ctx.tints.insert(sheet, tint);
            held_code += &effect(&name, &fx);
            name
        });
        // A weapon held when striking, if there's one next to the icon.
        let held = asset(icon_path.with_file_name("SpriteInHand.png"));
        let in_hand = match item.effect {
            script::Effect::Equip(script::Slot::Weapon, ..) if held.exists() => {
                let name = format!("IN_HAND_{}", item.id.to_uppercase().replace('-', "_"));
                let mut image = ctx.images.get(&held);
                if let Some(tint) = item.tint {
                    image = tinted(&image, tint, true).into();
                }
                let image = in_hand(&image);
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
        if let Some(n) = teaches.filter(|_| !item.tiles.is_empty()) {
            check_written(ctx, &item, n);
        }
        if let (Some(_), Some(n)) = (item.lesson, teaches) {
            assert!(
                ctx.skills[n].for_monsters(&ctx.skills),
                "items.lisp: {} has a (lesson …), but no monster can do {}",
                item.id,
                ctx.skills[n].id
            );
        }
        let effect = script::rust(&item.effect);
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
                script::Only::Home(Some(spell), _) => spell.name(),
                script::Only::Home(None, _) => "leaf",
            };
            // By its place in `Stats::affinity`, leaf magic after the
            // elements.
            let home = match only {
                script::Only::Home(spell, n) => Some((spell.map_or(4, |s| s as u8), *n)),
                _ => None,
            };
            format!("Some(Only {{ whom: {whom:?}, who: &{who:?}, home: {home:?} }})")
        });
        // A finer one's is that of the one it's finer than.
        let base = item.finer.as_ref().map(|(than, _)| ctx.item_index(than));
        let made = base.map_or(&item, |base| &ctx.items[base]);
        let finer = ctx.items.iter().zip(0u16..).find_map(|(other, n)| {
            let (than, level) = other.finer.as_ref()?;
            (*than == item.id).then(|| format!("Some(({n}, {level}))"))
        });
        let finer = finer.unwrap_or("None".into());
        let forged = made.forged.as_ref().map_or("None".into(), |recipe| {
            let card = ctx.cards.iter().position(|c| c.id == recipe.card);
            let card = card.unwrap_or_else(|| {
                panic!(
                    "items.lisp: {} forged with {}, not in cards.lisp",
                    item.id, recipe.card
                )
            });
            let (weapon, gold) = (ctx.item_index(&recipe.weapon), recipe.gold);
            format!("Some(Recipe {{ weapon: {weapon}, card: {card}, gold: {gold} }})")
        });
        let grows = item.grows.as_ref().map(|id| ctx.item_index(id));
        let cooked = (!item.cooked.is_empty()).then(|| {
            let pairs = item.cooked.iter();
            let pairs: Vec<(usize, usize)> = pairs
                .map(|(a, b)| (ctx.item_index(a), ctx.item_index(b)))
                .collect();
            // The cookbook asks: someone has to cook it.
            let flag = format!("{}{}", script::COOKED, item.id);
            let place = format!("items.lisp: {}", item.id);
            ctx.uses.add(&flag, script::Does::Asks, place);
            let flag = ctx.flags.id(&flag);
            format!("Some(Dish {{ from: &{pairs:?}, flag: {flag} }})")
        });
        let cooked = cooked.unwrap_or("None".into());
        let bait = item
            .bait
            .map_or("None".into(), |bait| format!("Some(Bait::{bait:?})"));
        writeln!(
            code,
            "    ItemDef {{ name: {:?}, icon: &{icon}, effect: {}, description: {:?}, in_hand: {in_hand}, \
             price: {:?}, most: {}, critical: {}, kill: {}, element: {}, inflicts: {}, drains: {}, anim: {}, slash: {}, forged: {forged}, finer: {finer}, grows: {grows:?}, yields: {:?}, cooked: {cooked}, \
             counter: {}, parry: {}, also: {}, slots: {}, teaches: {teaches:?}, \
             curse: {}, ap_times: {}, lesson: {}, passive: {}, empty: {}, #[cfg(test)] food: {}, size: {:?}, bait: {bait}, rod: {}, \
             only: {only}, bad: {}, purifies: {:?}, burned: &{:?}, boost: {}, tiles: {}, boards: &{}, unknown: {:?} }},",
            item.name,
            effect,
            item.description,
            item.price,
            item.most,
            item.critical,
            item.kill,
            item.element
                .map_or("None".into(), |spell| format!("Some(Spell::{spell:?})")),
            item.inflicts
                .map_or("None".into(), |(status, n)| format!("Some((Status::{status:?}, {n}))")),
            item.drains,
            item.anim
                .as_ref()
                .and_then(|name| ctx.anims.named(name))
                .map_or("None".into(), |n| format!("Some({n})")),
            slash.map_or("None".into(), |fx| format!("Some(&{fx})")),
            item.yields,
            item.counter,
            item.parry,
            item.also
                .map_or("None".into(), |(stat, n)| format!("Some((Stat::{stat:?}, {n}))")),
            item.slots,
            item.curse
                .map_or("None".into(), |curse| format!("Some(Curse::{curse:?})")),
            item.ap_times.unwrap_or(1),
            item.lesson.unwrap_or(0),
            item.passive
                .map_or("None".into(), |p| format!("Some({})", script::rust(&p))),
            item.empty,
            item.is("food"),
            item.size,
            item.rod,
            item.bad.map_or("None".into(), |bad| match bad {
                script::Bad::Leak(n) => format!("Some(Bad::Leak({n}))"),
                script::Bad::Stat(stat, n) => format!("Some(Bad::Stat(Stat::{stat:?}, {n}))"),
            }),
            item.purifies.as_ref().map(|id| ctx.item_index(id)),
            item.burned.iter().map(|id| ctx.item_index(id)).collect::<Vec<_>>(),
            item.boost
                .map_or("None".into(), |boost| format!("Some(Boost::{boost:?})")),
            script::rust(&item.tiles.as_slice()),
            boards(&item),
            item.unknown.as_ref().map(|id| ctx.item_index(id)),
        )
        .unwrap();
    }
    code += "];\n";
    code += &held_code;
    writeln!(code, "pub const ITEM_COUNT: usize = {};", ctx.items.len()).unwrap();
    let first = ctx.items.iter().position(|i| i.tile.is_some());
    let first = first.expect("there are tiles");
    writeln!(
        code,
        "/// The first of the tiles, the rest after it by their numbers, then those in one\n/// piece.\npub const FIRST_TILE: usize = {first};"
    )
    .unwrap();
    // Saves name things, so they still load after the lists change.
    let ids: Vec<&str> = ctx.items.iter().map(|i| i.id.as_str()).collect();
    writeln!(code, "pub static ITEM_IDS: [&str; ITEM_COUNT] = {ids:?};").unwrap();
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
                        | script::Effect::Seed
                        | script::Effect::Script
                        | script::Effect::Scroll
                )
        })
        .map(|(n, _)| n)
        .collect();
    writeln!(code, "pub static CONSUMABLES: &[u16] = &{consumables:?};").unwrap();
    code
}

/// The skills, `SKILLS`, learnt from scrolls, each taught by some scroll;
/// and those of use on the map.
pub fn skills(ctx: &Context) -> String {
    let mut code = String::new();
    writeln!(code, "pub static SKILLS: &[SkillDef] = &[").unwrap();
    for skill in &ctx.skills {
        // What's learnt, a scroll teaches; nothing else: doubles, what's
        // mastered beside another, and what only monsters do.
        let mut scrolls = (ctx.items.iter()).filter(|i| i.teaches.as_ref() == Some(&skill.id));
        let taught = scrolls.clone().next().is_some();
        // But a weapon's own, only ever burned in, is never learnt.
        let burned = |id: &String| ctx.items.iter().any(|i| i.burned.contains(id));
        let own = scrolls.all(|scroll| burned(&scroll.id) && scroll.price.is_none());
        assert!(
            taught || skill.learn == 0,
            "skills.lisp: no scroll teaches {}",
            skill.id
        );
        assert!(
            own || skill.learn > 0,
            "skills.lisp: {} needs (learn n), a scroll teaches it that isn't only burned in",
            skill.id
        );
        writeln!(
            code,
            "    SkillDef {{ name: Name::Given({:?}), kind: {}, mp: {}, learn: {}, about: {:?}, rank: {}, later: {}, master: {}, anim: {:?}, cures: {}, inflicts: {}, written: {}, names: &{:?} }},",
            skill.name,
            script::rust(&skill.kind),
            skill.mp,
            skill.learn,
            skill.about,
            skill.rank,
            skill.later,
            script::rust(&skill.master),
            skill.anim().map(|name| ctx.anim(name)),
            skill.cures,
            script::rust(&skill.inflicts),
            script::rust(&skill.written),
            skill.names(),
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
    // What freezes water on the map, and what lights a dark one round the
    // party; with Scan★, what Y offers there.
    let (ice, ice_scrolls) = ctx.map_spells(script::OnMapSpell::Freeze);
    let (light, light_scrolls) = ctx.map_spells(script::OnMapSpell::Light);
    let reveal: Vec<usize> = (ctx.skills.iter().enumerate())
        .filter(|(_, s)| matches!(s.kind, script::Kind::Reveal { .. }))
        .map(|(i, _)| i)
        .collect();
    let both: Vec<usize> = reveal.iter().chain(&light).copied().collect();
    writeln!(
        code,
        "/// What freezes water on the map, see `Map::freeze`: spells, scrolls.\n\
         pub static ICE_SPELLS: &[u16] = &{ice:?};\n\
         pub static ICE_SCROLLS: &[u16] = &{ice_scrolls:?};\n\
         /// Scan★, which reveals what's hidden on the map.\n\
         pub static REVEAL_SPELLS: &[u16] = &{reveal:?};\n\
         /// What lights a dark map round the party: spells, scrolls; and with\n\
         /// Scan★.\n\
         pub static LIGHT_SPELLS: &[u16] = &{light:?};\n\
         pub static LIGHT_SCROLLS: &[u16] = &{light_scrolls:?};\n\
         pub static REVEAL_LIGHT_SPELLS: &[u16] = &{both:?};"
    )
    .unwrap();
    code
}
