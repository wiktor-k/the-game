//! What's read and gathered on the way, shared between maps.

use super::*;

/// What is shared between maps.
#[derive(Default)]
pub struct Context {
    pub atlas: Atlas,
    pub images: Images,
    /// Images used, by name of the generated `Sheet` static.
    pub sheets: std::collections::BTreeMap<String, PathBuf>,
    /// The colours some of them are drawn in instead, see `images::tinted`.
    pub tints: std::collections::BTreeMap<String, [u32; 3]>,
    pub flags: script::Flags,
    pub items: Vec<script::Item>,
    pub skills: Vec<script::Skill>,
    /// `anims.lisp`'s.
    pub anims: script::Anims,
    pub cards: Vec<script::Card>,
    pub characters: Vec<script::Character>,
    /// Names for `{id}` in text.
    pub consts: Vec<(String, String)>,
    pub monsters: Vec<script::Monster>,
    pub songs: Vec<script::Song>,
    /// What gear does by itself, from `habits.lisp`.
    pub habits: Vec<script::Worn>,
    /// Sound effect names for scripts.
    pub sounds: Vec<String>,
    /// Music tracks used by maps, indices into `TRACKS`.
    pub music: Vec<String>,
    /// Sounds of maps' `ambient` rectangles, indices into `AMBIENTS`.
    pub ambients: Vec<String>,
    /// Map and point of each script's `(warp …)` and `(lead …)`, see
    /// `SCRIPT_WARPS`.
    pub warps: Vec<(String, String)>,
    /// The lines scripts' `(spark …)` run along, by map and name, numbered
    /// as in `SCRIPT_LINES`.
    pub lines: Vec<(String, String)>,
    /// The map whose scripts are compiled, for `(lead …)`; and its name,
    /// for the journal.
    pub map: String,
    pub place: String,
    /// Whom the scripts of that map have do something, `(with name …)`, and
    /// whether they strike a pose for it.
    pub with: Vec<(String, bool)>,
    /// The journal's entries, numbered as in `ERRANDS`; and the favours
    /// scripts say are done, each with the map it's on.
    pub errands: Vec<Noted>,
    pub done: Vec<(String, String)>,
    /// The waters to fish in, by name, numbered as in `WATERS`.
    pub waters: Vec<Named>,
    /// Garden squares, `Plot` expressions.
    pub plots: Vec<String>,
    /// What objects' own names hold at first, by the name, as the map says:
    /// `self:crop`, for an item one more than its index.
    pub starts: std::collections::BTreeMap<String, u32>,
    /// NPCs' `away` flags, see `AWAY`.
    pub away: Vec<u16>,
    /// Partly solid collision tiles, see `SHAPES`.
    pub shapes: Vec<[u16; 16]>,
    /// Shapes of shade on a tile, see `SHADES`.
    pub shades: Vec<[u16; 16]>,
    /// The width of each collision tileset's image, and which of its
    /// pixels are drawn.
    pub solid: HashMap<PathBuf, (u32, Vec<bool>)>,
    /// Tests in NPCs' scripts on the map being read, see [`Pending`];
    /// `TestDef` expressions; and where those are written, so a script on
    /// several maps is tested once.
    pub pending: Vec<Pending>,
    pub waypoints: Vec<Waypoint>,
    pub tests: Vec<String>,
    pub tested: std::collections::HashSet<(String, usize)>,
    /// Tests naming a map other than the one being read: where they're
    /// written, the line and the map, to check they were played there.
    pub elsewhere: Vec<(String, usize, String)>,
    /// What scripts are warned of, see [`Context::note`].
    pub warned: std::collections::HashSet<String>,
    /// Where flags, and names holding something, are set and asked about.
    pub uses: script::Uses,
    /// Monsters' own flags that are set and never asked about, as warnings.
    pub unread: Vec<String>,
}

/// A water by its `water`, on however many `fishing` rectangles: what
/// bites there, as they have it, the items among it, and whether it's
/// under a roof.
pub struct Named {
    pub name: String,
    pub catches: String,
    pub kinds: Vec<usize>,
    pub dark: bool,
}

/// An entry of the journal, and who gives it where first.
pub struct Noted {
    pub errand: script::Errand,
    pub who: String,
    pub place: String,
    /// Their face's sheet, if they have one.
    pub face: Option<String>,
}

/// Whose script it is, who gives what it notes in the journal: an NPC's
/// name on the map, and their face, its sheet's name and picture.
#[derive(Default)]
pub struct Giver {
    pub name: String,
    /// `map:object`, for what's kept of them in saves.
    pub id: String,
    pub face: Option<(String, PathBuf)>,
    /// Right in front of them.
    pub before: (i32, i32),
}

/// A place to go back to, `(waypoint)`: the map, where on it, and the flag
/// that says it's been to.
#[derive(Clone, PartialEq)]
pub struct Waypoint {
    pub map: String,
    pub at: (i32, i32),
    pub flag: u16,
}

/// A test in an NPC's script, `(test …)`, read with the NPC, made into a
/// `TestDef` once the map's names are all known.
pub struct Pending {
    pub test: script::Test,
    /// Where it's written, for errors and failures.
    pub file: String,
    /// The NPC, or none for a map's own; its script's directory and its
    /// object.
    pub me: Option<String>,
    pub dir: PathBuf,
    pub object: Option<script::Object>,
}

/// The gear a script, a map or a monster gives unknown, by id, or once did,
/// as `saved.lisp` still has it: somebody may have one in their bag. Only
/// those have an item for it.
fn unknown() -> std::collections::BTreeSet<String> {
    let maps = files(Path::new("maps"), &["tmx", "lisp"]);
    let sources = maps.into_iter().chain(["monsters.lisp".into()]);
    let sources = sources.map(|path| fs::read_to_string(path).unwrap_or_default());
    let listed = data(SAVED, script::saved::saved).into_iter();
    let listed = listed.filter(|entry| entry.kind == script::saved::Kind::Item && !entry.removed);
    let mut found: std::collections::BTreeSet<String> = listed
        .filter_map(|entry| Some(entry.name.strip_prefix(script::UNKNOWN)?.to_owned()))
        .collect();
    for src in sources {
        found.extend(script::unknown_in(&src).map(str::to_owned));
    }
    found
}

impl Context {
    /// Reads the lists, `*.lisp`, and checks that they fit together.
    pub fn read() -> Self {
        let mut ctx = Context {
            sounds: script::sounds(),
            ..Context::default()
        };
        ctx.items = data("items.lisp", script::items);
        ctx.skills = data("skills.lisp", script::skills);
        script::burn_in(&mut ctx.items, &ctx.skills).unwrap_or_else(|e| panic!("items.lisp: {e}"));
        // Last, so they're at the bottom of the bag.
        let unknown = unknown();
        let unknown = script::unknowns(&ctx.items, |id| unknown.contains(id));
        ctx.items.extend(unknown);
        script::add_runes(&mut ctx.items);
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
        case.unwrap_or_else(|| panic!("items.lisp needs the {CARD_CASE}"));
        ctx.characters = data("party.lisp", script::characters);
        unwritten(&ctx.characters);
        ctx.consts = data("consts.lisp", script::consts);
        ctx.songs = data("songs.lisp", script::songs);
        ctx.habits = data("habits.lisp", script::habits);
        for habit in &ctx.habits {
            assert!(
                habit.name.len() <= MAX_ITEM_NAME,
                "habits.lisp: {:?} is longer than {MAX_ITEM_NAME} letters",
                habit.name
            );
        }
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
            object: None,
        };
        ctx.monsters = data("monsters.lisp", |src| {
            script::monsters(src, &mut ctx.flags, defs)
        });
        let places = included("monsters.lisp");
        for monster in &ctx.monsters {
            let here = |what: String| {
                let what = places.locate(format!("{}: {what}", monster.id));
                format!("monsters.lisp: {what}")
            };
            for warning in &monster.script.warnings {
                let text = here(warning.to_string());
                match warning.code {
                    script::UNREAD => ctx.unread.push(text),
                    _ => println!("cargo:warning={text}"),
                }
            }
            for used in &monster.script.uses {
                ctx.uses.add(&used.name, used.does, here(used.to_string()));
            }
        }
        ctx.anims = data("anims.lisp", script::anims);
        (ctx.anims.check(&ctx.items, &ctx.skills, &ctx.monsters)).unwrap_or_else(|e| panic!("{e}"));
        ctx
    }

    /// The number of the animation `name`, checked to be there.
    pub fn anim(&self, name: &str) -> usize {
        self.anims.named(name).unwrap()
    }

    /// What `consts.lisp` has the game itself say or play, `(const id …)`.
    pub fn text(&self, id: &str) -> &str {
        let text = self.consts.iter().find(|(name, _)| name == id);
        text.map(|(_, text)| text.as_str())
            .unwrap_or_else(|| panic!("consts.lisp needs {id}"))
    }

    /// The track such a const names.
    pub fn track_named(&mut self, id: &str) -> u8 {
        let name = self.text(id).to_owned();
        self.track(&name)
            .unwrap_or_else(|e| panic!("consts.lisp: {id}: {e}"))
    }

    /// The spells, by number, which do `what` cast on the map, and the
    /// scrolls of them, by item.
    pub fn map_spells(&self, what: script::OnMapSpell) -> (Vec<usize>, Vec<usize>) {
        let does = |s: &script::Skill| s.map == Some(what);
        let spells = (self.skills.iter().enumerate()).filter(|(_, s)| does(s));
        let scrolls = (self.items.iter().enumerate()).filter(|(_, item)| {
            let mut taught = self.skills.iter().filter(|s| does(s));
            taught.any(|s| item.teaches.as_deref() == Some(&s.id))
        });
        (
            spells.map(|(n, _)| n).collect(),
            scrolls.map(|(n, _)| n).collect(),
        )
    }

    /// Index of the item `id`; items.lisp must have it.
    pub fn item_index(&self, id: &str) -> usize {
        let n = self.items.iter().position(|item| item.id == id);
        n.unwrap_or_else(|| panic!("items.lisp needs {id}"))
    }

    /// What a tile on a collision layer blocks: 1 for all of it, 0 for
    /// none, or 2 and up for the part drawn on a tile from a `collision…`
    /// tileset, flipped as placed: `SHAPES[n - 2]`.
    pub fn collision_code(&mut self, tile: &tiled::LayerTile) -> Result<u8, String> {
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
        let turn = Turn::from(&**tile);
        let mut mask = [0u16; 16];
        for (y, row) in (0..16).zip(&mut mask) {
            for x in 0..16 {
                let (sx, sy) = turn.source((x, y));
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
    pub fn compile(&mut self, src: &str, dir: Option<&Path>) -> Result<script::Script, String> {
        self.compile_with(src, dir, None)
    }

    /// [`Context::compile`] for an object on a map.
    pub fn compile_with(
        &mut self,
        src: &str,
        dir: Option<&Path>,
        object: Option<&script::Object>,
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
            object,
        };
        script::compile(src, &mut self.flags, defs)
    }

    /// Notes where `script`, which `file` names, uses flags, and prints what
    /// the compiler warns of in it; once, however many objects share it.
    pub fn note(&mut self, file: &str, script: &script::Script) {
        self.uses.note(file, script);
        for warning in &script.warnings {
            let warning = format!("{file}: {warning}");
            if self.warned.insert(warning.clone()) {
                println!("cargo:warning={warning}");
            }
        }
    }

    /// An entry of the journal's number, noted with who gives it the first
    /// time; the same favour anywhere else must be put the same.
    pub fn errand(&mut self, errand: &script::Errand, giver: &Giver) -> usize {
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
    pub fn face(&self, object: &tiled::Object) -> Option<(String, PathBuf)> {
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
    pub fn compile_test(
        &mut self,
        test: &script::Test,
        dir: &Path,
        object: Option<&script::Object>,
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
            object,
        };
        test.compile(&mut self.flags, defs)
    }

    /// Index of a music track in `TRACKS`.
    pub fn track(&mut self, name: &str) -> Result<u8, String> {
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

    /// The number of `shape` in `shades`.
    pub fn shade(&mut self, shape: [u16; 16]) -> u16 {
        let number = self.shades.iter().position(|s| *s == shape);
        let number = number.unwrap_or_else(|| {
            self.shades.push(shape);
            self.shades.len() - 1
        });
        u16::try_from(number).expect("too many shapes of shade")
    }

    /// Index of an ambient sound in `AMBIENTS`.
    pub fn ambient(&mut self, name: &str) -> Result<u8, String> {
        audio::ambient_path(name)?;
        let i = self.ambients.iter().position(|n| n == name);
        let i = i.unwrap_or_else(|| {
            self.ambients.push(name.into());
            self.ambients.len() - 1
        });
        u8::try_from(i).map_err(|_| "too many ambient sounds".into())
    }

    /// The sprite of monster `name`: a sheet in its folder in `MONSTERS`, or
    /// a boss's `Idle.png` in `BOSSES`. Returns the expression for it.
    pub fn monster_sheet(&mut self, name: &str) -> Result<String, String> {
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

    /// Monster `name` doing something: a boss's `file` in `BOSSES`, frames
    /// as tall as its `Idle.png`'s, if it has one: `Hit` as it flinches,
    /// `Charge` raising what it strikes with, or `Attack`. Returns the
    /// expression for it, an `Option`.
    pub fn monster_act(&mut self, name: &str, file: &str) -> Result<String, String> {
        let Some(boss) = folder(BOSSES, name) else {
            return Ok("None".into());
        };
        let act = asset(boss.join(file).with_extension("png"));
        if !act.exists() {
            return Ok("None".into());
        }
        let height = |path: &Path| {
            let image = decode(path);
            image.pixels.len() as u32 / image.width.max(1)
        };
        if height(&act) != height(&asset(boss.join("Idle.png"))) {
            return Err(format!(
                "{}: {file}.png not as tall as Idle.png",
                boss.display()
            ));
        }
        let static_name = format!(
            "SPRITE_MONSTER_{}_{}",
            name.to_uppercase().replace(['-', ' '], "_"),
            file.to_uppercase()
        );
        self.sheets.insert(static_name.clone(), act);
        Ok(format!("Some(&{static_name})"))
    }

    /// The static for the walking sheet in monster `name`'s folder in
    /// `MONSTERS`: the picture in it that isn't `Faceset.png`.
    pub fn monster_static(&mut self, name: &str) -> Result<String, String> {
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
    pub fn monster(&mut self, id: &str) -> Result<(u16, String), String> {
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
    pub fn npc_sprite(&mut self, name: &str) -> Result<String, String> {
        match self.sprite(name) {
            Ok(sheet) => Ok(format!("Sprite::Character(&{sheet})")),
            Err(e) => self.monster_sheet(name).map_err(|_| e),
        }
    }

    /// A sprite for a character, a monster or an animal, whichever has that
    /// name. Returns a `Sprite`.
    pub fn any_sprite(&mut self, name: &str) -> Result<String, String> {
        self.npc_sprite(name).or_else(|_| {
            let (sheet, feet) = self
                .animal(name)
                .map_err(|_| format!("no character, monster or animal \"{name}\""))?;
            Ok(format!("Sprite::Animal(&{sheet}, {feet})"))
        })
    }

    /// The statics for character `character`'s poses: attacking (four
    /// directions), down, cheering and jumping (four directions).
    pub fn poses(&mut self, character: &str) -> Result<[String; 4], String> {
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
    pub fn sprite(&mut self, character: &str) -> Result<String, String> {
        let path = folder(CHARACTERS, character)
            .map(|dir| asset(dir.join("SpriteSheet.png")))
            .filter(|path| path.exists())
            .ok_or_else(|| format!("no character \"{character}\" in {CHARACTERS}"))?;
        let image = self.images.get(&path);
        let side = image.width / 4;
        if !image.width.is_multiple_of(64) || (image.pixels.len() as u32 / image.width) < side {
            return Err(format!(
                "character \"{character}\" isn't four columns of 16, 32, … pixels"
            ));
        }
        let name = format!("SPRITE_{}", character.to_uppercase());
        self.sheets.insert(name.clone(), path);
        Ok(name)
    }

    /// Registers an animal sheet, "Dog" or "Chicken/White" for
    /// `Chicken/SpriteSheetWhite.png`; returns the name of its static and
    /// the row its feet are on.
    pub fn animal(&mut self, animal: &str) -> Result<(String, u8), String> {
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

/// Says what's still to be written of who's who, `cast.lisp`, in one line.
fn unwritten(characters: &[script::Character]) {
    let cast = data("cast.lisp", script::cast);
    let nobody = (characters.iter())
        .filter(|c| cast.iter().all(|p| p.id != c.id))
        .map(|c| format!("{} (all of it)", c.id));
    let unwritten: Vec<String> = (cast.iter())
        .filter(|p| !p.unwritten().is_empty())
        .map(|p| format!("{} ({})", p.id, p.unwritten().join(", ")))
        .chain(nobody)
        .collect();
    if !unwritten.is_empty() {
        println!(
            "cargo:warning=cast.lisp: still to be written: {}",
            unwritten.join("; ")
        );
    }
}
