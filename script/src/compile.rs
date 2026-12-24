//! The compiler: from expressions to [`Op`]s.

use std::{collections::BTreeSet, sync::Mutex};

use defs::{Aim, Calc, Cmp, Effect, Idle, Kind, Num, Op, Pose, Rules, Spell};

use crate::{
    cards::{Card, each_row},
    items::Item,
    monsters::Monster,
    names::{Defs, EMOTES, fill, is_const, names, script_consts},
    ops::{
        CAST_EVENT, ERRAND_TITLE, Errand, Flags, MAX_CHOICES, Name, PAGE_COLUMNS, PAGE_LINES,
        Script, TOMORROW,
    },
    party::Character,
    read::{Expr, Pos, ascii, dir, form, int, read, string, symbol, wrapped},
    skills::Skill,
    songs::{HUM_TICKS, SONG_FLAG, Song, code, notes, tune_event},
};

/// Most things one `(give …)` gives.
const MAX_GIVEN: usize = 8;

/// Most items one shop sells.
pub const MAX_WARES: usize = 16;

/// Most items or branches one `(pick-item …)` has.
const MAX_PICKS: usize = 32;

/// Most guarded choices, `(when cond (choice …))`, in one question: each
/// doubles the copies of it.
const MAX_GUARDS: usize = 3;

/// What `(pick-item …)` asks for the second of a pair.
const SECOND_TITLE: &str = "And with what?";

/// What [`Compiler::guarded`] emits once for each way the guards go.
type Header<'a, 'f> = dyn FnMut(&mut Compiler<'a>, &[bool]) -> Result<(), String> + 'f;

/// The arms of a question, `(when cond arm)` and `(unless cond arm)`
/// unwrapped: each with the number of its guard, and the guards, each a
/// condition and whether it's `unless`.
#[allow(clippy::type_complexity)]
fn guarded_arms(
    args: &[Expr],
) -> Result<(Vec<(&Expr, Option<usize>)>, Vec<(&Expr, bool)>), String> {
    let (mut arms, mut guards) = (Vec::new(), Vec::new());
    for arg in args {
        match arg {
            Expr::List(parts, line)
                if matches!(parts.first().map(symbol), Some(Ok("when" | "unless"))) =>
            {
                let [head, cond, arm] = parts.as_slice() else {
                    return Err(format!("line {line}: expected (when cond (choice …))"));
                };
                arms.push((arm, Some(guards.len())));
                guards.push((cond, symbol(head) == Ok("unless")));
            }
            _ => arms.push((arg, None)),
        }
    }
    Ok((arms, guards))
}

/// Compiles a script.
pub fn compile(src: &str, flags: &mut Flags, defs: Defs) -> Result<Script, String> {
    compile_with(flags, defs, false, |c, script| {
        c.sections(script, src, defs.dir, 0)
    })
}

/// Compiles a monster's sections, `(on turn …)`, `(on attacked …)` and
/// `(on dead …)`.
pub(crate) fn compile_monster(
    sections: &[Expr],
    flags: &mut Flags,
    defs: Defs,
) -> Result<Script, String> {
    compile_with(flags, defs, true, |c, script| {
        sections
            .iter()
            .try_for_each(|expr| c.section(script, &c.named(expr)?))
    })
}

/// Compiles what `sections` puts through the compiler, a `monster`'s or an
/// NPC's, its jumps then to op numbers.
fn compile_with(
    flags: &mut Flags,
    defs: Defs,
    monster: bool,
    sections: impl FnOnce(&mut Compiler, &mut Script) -> Result<(), String>,
) -> Result<Script, String> {
    let mut c = Compiler {
        ops: Vec::new(),
        labels: Vec::new(),
        flags,
        items: defs.items,
        cards: defs.cards,
        characters: defs.characters,
        consts: defs.consts,
        names: Vec::new(),
        props: defs.props,
        sounds: defs.sounds,
        songs: defs.songs,
        monsters: defs.monsters,
        monster,
        loops: Vec::new(),
        skills: defs.skills,
        cast: None,
        cast_blocks: Vec::new(),
        self_flags: Vec::new(),
        wanted: Vec::new(),
    };
    let mut script = Script::default();
    sections(&mut c, &mut script)?;
    if !c.cast_blocks.is_empty() {
        c.cast_dispatch(&mut script)?;
    }
    if c.cast
        .is_some_and(|label| c.labels[usize::from(label)] == u16::MAX)
    {
        return Err("(take-spell) needs an (on cast spell …) section".into());
    }
    // Jump targets are label numbers until here.
    script.ops = c.ops;
    for target in script.ops.iter_mut().filter_map(Op::target) {
        *target = c.labels[usize::from(*target)];
    }
    script.names = c.wanted;
    Ok(script)
}

/// `text`, kept for good: the game's data is. The language server compiles
/// a script again and again, so each text is kept only once.
fn keep(text: &str) -> &'static str {
    static KEPT: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());
    let mut kept = KEPT.lock().unwrap();
    if let Some(same) = kept.get(text) {
        return same;
    }
    let text = Box::leak(Box::<str>::from(text));
    kept.insert(text);
    text
}

/// A list kept for good, as [`keep`] keeps text.
fn keep_all<T>(list: impl IntoIterator<Item = T>) -> &'static [T] {
    Vec::from_iter(list).leak()
}

/// `map point`, for `(warp …)`.
fn place(map: &Expr, point: &Expr) -> Result<Name, String> {
    Ok(Name::Place {
        map: symbol(map)?.to_owned(),
        point: symbol(point)?.to_owned(),
    })
}

/// A script being compiled.
struct Compiler<'a> {
    ops: Vec<Op>,
    skills: &'a [Skill],
    /// Op index of each label.
    labels: Vec<u16>,
    flags: &'a mut Flags,
    items: &'a [Item],
    cards: &'a [Card],
    characters: &'a [Character],
    consts: &'a [(String, String)],
    /// The names for `{id}` in the file being compiled, its own
    /// `(const …)` first, see [`names`].
    names: Vec<(String, String)>,
    /// The object's properties, for `prop:name`.
    props: &'a [(String, String)],
    sounds: &'a [String],
    songs: &'a [Song],
    monsters: &'a [Monster],
    /// Compiling a monster's script: battle commands only.
    monster: bool,
    /// The end of each loop the commands are in, innermost last, for
    /// `(break)`.
    loops: Vec<u16>,
    /// The `(on cast …)` sections' asking label, once `(take-spell)` or a
    /// section needs it.
    cast: Option<u16>,
    /// Each `(on cast spell …)` section, `None` for `(on cast else …)`, and
    /// its label.
    cast_blocks: Vec<(Option<u16>, u16)>,
    /// A monster's own flags, `self:name`, by number.
    self_flags: Vec<String>,
    /// See [`Script::names`].
    wanted: Vec<Name>,
}

/// Most flags of its own a monster has.
const MAX_SELF_FLAGS: usize = 8;

/// A flag: global, by number in [`Flags`], or a monster's own.
pub(crate) enum Flag {
    Global(u16),
    Own(u8),
}

/// The longest line a monster says, its battle message: the game's
/// `Message`.
const MAX_BATTLE_SAY: usize = 40;

/// What a monster's script can do.
const MONSTER_COMMANDS: &[&str] = &[
    "say",
    "if",
    "when",
    "unless",
    "do",
    "one-of",
    "attack",
    "drain",
    "steal",
    "sap",
    "fire",
    "ice",
    "thunder",
    "rock",
    "cast",
    "heal",
    "heal-all",
    "revive",
    "drop",
    "flee",
    "retreat",
    "snatch",
    "tech",
    "mirror",
    "end-battle",
    "trigger",
    "set",
    "clear",
    "pass",
    "become",
    "summon",
    "split",
    "use",
    "hurt",
];

impl<'a> Compiler<'a> {
    /// Number of the character named by `expr`.
    fn character(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.characters.iter().position(|c| c.id == id) {
            Some(n) => Ok(n as u16),
            None => {
                let known: Vec<&str> = self.characters.iter().map(|c| c.id.as_str()).collect();
                Err(format!(
                    "line {}: unknown character {id} (characters: {})",
                    expr.pos(),
                    known.join(", ")
                ))
            }
        }
    }

    /// Number of the item named by `expr`.
    /// An item, or with `food` every edible one.
    fn items_of(&self, expr: &Expr) -> Result<Vec<u16>, String> {
        if symbol(expr) != Ok("food") {
            return Ok(vec![self.item(expr)?]);
        }
        let edible = self.items.iter().enumerate();
        Ok(edible
            .filter(|(_, item)| item.effect.edible())
            .map(|(n, _)| n as u16)
            .collect())
    }

    /// Number of the spell named by `expr`, from skills.lisp: one cast on
    /// the map, Scan too.
    fn spell(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.skills.iter().position(|s| s.id == id) {
            Some(n)
                if matches!(
                    self.skills[n].kind,
                    Kind::Spell(..)
                        | Kind::Heal(_)
                        | Kind::Mirror(_)
                        | Kind::Sap(_)
                        | Kind::Boost(_)
                        | Kind::Scan
                ) =>
            {
                Ok(n as u16)
            }
            _ => Err(format!("line {}: no spell {id}", expr.pos())),
        }
    }

    fn item(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.items.iter().position(|item| item.id == id) {
            Some(n) => Ok(n as u16),
            None => {
                let known: Vec<&str> = self.items.iter().map(|item| item.id.as_str()).collect();
                Err(format!(
                    "line {}: unknown item {id} (items: {})",
                    expr.pos(),
                    known.join(", ")
                ))
            }
        }
    }

    /// An item a shop sells: never gear with scrolls burned in, which only
    /// chests and monsters give, one at a time.
    fn ware(&self, expr: &Expr) -> Result<u16, String> {
        let item = self.item(expr)?;
        let def = &self.items[usize::from(item)];
        if !def.burned.is_empty() {
            return Err(format!(
                "line {}: {} has scrolls burned in: no shop sells such gear",
                expr.pos(),
                def.id
            ));
        }
        Ok(item)
    }

    /// Item and count of `(give item)`, `(give item 2)` and the like.
    /// Number of the card named by `expr`, if it names one.
    fn card(&self, expr: &Expr) -> Option<u16> {
        let id = symbol(expr).ok()?;
        self.cards
            .iter()
            .position(|card| card.id == id)
            .map(|n| n as u16)
    }

    fn item_count(&self, args: &[Expr]) -> Result<(u16, u8), String> {
        let count = args.get(1).map_or(Ok(1), |n| int(n, 1..=99))?;
        Ok((self.item(&args[0])?, count as u8))
    }

    /// Compiles the sections in `src` into `script`; `(include "file")`
    /// brings in the sections of a file in `dir`.
    fn sections(
        &mut self,
        script: &mut Script,
        src: &str,
        dir: Option<&std::path::Path>,
        depth: usize,
    ) -> Result<(), String> {
        let forms = each_row(&read(src)?, self.cards)?;
        let defs = Defs {
            consts: self.consts,
            characters: self.characters,
            ..Defs::default()
        };
        // `{id}` as in the whole script: its `(const …)` and those of what
        // it includes, `consts.lisp`'s.
        let outer = match depth {
            0 => Some(core::mem::replace(
                &mut self.names,
                names(script_consts(src, dir, 0)?, defs)?,
            )),
            _ => None,
        };
        for expr in forms.iter().filter(|e| !is_const(e)) {
            // Tests, see [`tests`].
            if form(expr).is_ok_and(|(head, ..)| head == "test") {
                continue;
            }
            let expr = self.named(expr)?;
            let (head, args, line) = form(&expr)?;
            if head == "include" {
                let ([file], Some(dir)) = (args, dir) else {
                    return Err(format!("line {line}: expected (include \"file\")"));
                };
                let file = string(file)?;
                if depth >= 4 {
                    return Err(format!("line {line}: {file} includes too deep"));
                }
                let src = std::fs::read_to_string(dir.join(file))
                    .map_err(|e| format!("line {line}: {file}: {e}"))?;
                self.sections(script, &src, Some(dir), depth + 1)
                    .map_err(|e| format!("{file}: {e}"))?;
                continue;
            }
            self.section(script, &expr)?;
        }
        if let Some(outer) = outer {
            self.names = outer;
        }
        Ok(())
    }

    /// Compiles one `(on name …)` section into `script`.
    fn section(&mut self, script: &mut Script, expr: &Expr) -> Result<(), String> {
        let (head, args, line) = form(expr)?;
        let section = args.first().and_then(|arg| symbol(arg).ok());
        let start = self.ops.len();
        // A named one, (on item honey …) or (on event card-game …).
        let named = |list: &mut Vec<(String, usize)>, kind: &str| {
            let name = args.get(1).map(symbol).transpose()?;
            let Some(name) = name else {
                return Err(format!("line {line}: expected (on {kind} name …)"));
            };
            if list.iter().any(|(n, _)| n == name) {
                return Err(format!("line {line}: (on {kind} {name} …) defined twice"));
            }
            list.push((name.to_owned(), start));
            Ok(2)
        };
        let body = match (head, section, self.monster) {
            ("on", Some("item"), true) => {
                let item = args.get(1).map(symbol).transpose()?.unwrap_or_default();
                if !self.items.iter().any(|i| i.id == item) {
                    let at = args.get(1).map_or(line, Expr::pos);
                    return Err(format!("line {at}: no item {item}"));
                }
                named(&mut script.items, "item")?
            }
            ("on", Some("event"), false) => named(&mut script.events, "event")?,
            // The Pan Flute playing a song nearby; `else`, any song without
            // a section of its own; or a tune of the player's own, by its
            // notes. Heard as soon as the notes end as it goes, so it's in
            // no song, else that would stop there; nor a song in it, else
            // that would play first.
            ("on", Some("song"), false) => {
                let event = match args.get(1) {
                    Some(Expr::List(list, at)) => {
                        let notes = notes(list, *at)?;
                        let within = |long: &[u8], short: &[u8]| {
                            long.windows(short.len()).any(|w| w == short)
                        };
                        let clash = (self.songs.iter())
                            .find(|s| within(&s.notes, &notes) || within(&notes, &s.notes));
                        if let Some(song) = clash {
                            return Err(format!(
                                "line {at}: the tune's notes run as {}'s",
                                song.id
                            ));
                        }
                        tune_event(&notes)
                    }
                    arg => {
                        let song = arg.map(symbol).transpose()?.unwrap_or_default();
                        if song != "else" && !self.songs.iter().any(|s| s.id == song) {
                            let at = arg.map_or(line, Expr::pos);
                            return Err(format!("line {at}: no song {song}"));
                        }
                        format!("{SONG_FLAG}{song}")
                    }
                };
                if script.events.iter().any(|(e, _)| *e == event) {
                    return Err(format!("line {line}: the same (on song …) twice"));
                }
                script.events.push((event, start));
                2
            }
            // A monster's, when the party's spell of an element hits it.
            ("on", Some("cast"), true) => {
                let element = args
                    .get(1)
                    .and_then(|a| symbol(a).ok())
                    .and_then(Spell::named);
                let Some(element) = element else {
                    return Err(format!(
                        "line {line}: expected (on cast element …): fire, ice, thunder or rock"
                    ));
                };
                let entry = &mut script.casts[element as usize];
                if entry.is_some() {
                    return Err(format!("line {line}: the same (on cast …) twice"));
                }
                *entry = Some(start);
                2
            }
            // Y on the field casting a spell at it, one section each, and
            // (on cast else …) for nothing cast.
            ("on", Some("cast"), false) if args.get(1).is_some_and(|a| symbol(a).is_ok()) => {
                let spell = match &args[1] {
                    arg if symbol(arg) == Ok("else") => None,
                    arg => Some(self.spell(arg)?),
                };
                if self.cast_blocks.iter().any(|&(s, _)| s == spell) {
                    return Err(format!("line {line}: the same (on cast …) twice"));
                }
                let label = self.label();
                self.place(label);
                self.cast_blocks.push((spell, label));
                2
            }
            // Or one section asking itself, with (take-spell (spell …) …),
            // maybe only now and then.
            ("on", Some("cast"), false) => {
                if script.events.iter().any(|(e, _)| e == CAST_EVENT) {
                    return Err(format!("line {line}: (on cast …) defined twice"));
                }
                script.events.push((CAST_EVENT.into(), start));
                let section = self.cast_section();
                self.place(section);
                1
            }
            _ => {
                let entry = match (head, section, self.monster) {
                    ("on", Some("start"), false) => &mut script.start,
                    ("on", Some("interact"), false) => &mut script.talk,
                    ("on", Some("touch"), false) => &mut script.touch,
                    ("on", Some("turn"), true) => &mut script.turn,
                    ("on", Some("attacked"), true) => &mut script.attacked,
                    ("on", Some("hit"), true) => &mut script.hit,
                    ("on", Some("hurt"), true) => &mut script.hurt,
                    ("on", Some("dead"), true) => &mut script.dead,
                    (.., true) => {
                        return Err(format!(
                            "line {line}: expected (on turn …), (on attacked …), (on hit …), \
                             (on hurt …), (on cast element …), (on dead …) or (on item id …)"
                        ));
                    }
                    _ => {
                        return Err(format!(
                            "line {line}: expected (on start …), (on interact …), (on touch …), (on cast spell …), (on event name …) or (include \"file\")"
                        ));
                    }
                };
                if entry.is_some() {
                    return Err(format!("line {line}: section defined twice"));
                }
                *entry = Some(start);
                1
            }
        };
        for stmt in &args[body..] {
            self.stmt(stmt)?;
        }
        self.ops.push(Op::End);
        // A monster leaves one thing behind, the first drop that comes up,
        // so they're listed rarest first; a sure one (100) comes on top.
        let chances = self.ops[start..].iter().filter_map(|op| match op {
            Op::Drop { chance, .. } | Op::DropCard { chance, .. } if *chance < 100 => Some(*chance),
            _ => None,
        });
        if !chances.is_sorted() {
            return Err(format!("line {line}: list drops rarest first"));
        }
        Ok(())
    }

    /// `expr` with `{id}` in its text written out: the file's own
    /// `(const …)`, a name from `consts.lisp`, or a character's, `{rin}`
    /// for "Rin"; and each
    /// `prop:name` the object's property `name`, which must be there: one
    /// word, number or "text", not a fragment of script.
    fn named(&self, expr: &Expr) -> Result<Expr, String> {
        Ok(match expr {
            Expr::Symbol(word, line) if let Some(prop) = word.strip_prefix("prop:") => {
                let Some((_, value)) = self.props.iter().find(|(name, _)| name == prop) else {
                    return Err(format!("line {line}: {word}: no property {prop} on it"));
                };
                match read(value)?.as_slice() {
                    [Expr::Symbol(s, _)] => Expr::Symbol(s.clone(), *line),
                    [Expr::Int(n, _)] => Expr::Int(*n, *line),
                    [Expr::Str(s, _)] => self.named(&Expr::Str(s.clone(), *line))?,
                    _ => {
                        return Err(format!(
                            "line {line}: {word} is {value:?}: one word, number or \"text\""
                        ));
                    }
                }
            }
            Expr::Symbol(word, line) if word.contains('{') => {
                return Err(format!("line {line}: {word}: only in (each-row …)"));
            }
            // Outside a file's sections (a monster's), the global names.
            Expr::Str(text, line) if text.contains('{') => {
                let find = |id: &str| {
                    let own = self
                        .names
                        .iter()
                        .find(|(n, _)| n == id)
                        .map(|(_, t)| t.as_str());
                    let global = || {
                        self.consts
                            .iter()
                            .find(|(n, _)| n == id)
                            .map(|(_, t)| t.as_str())
                    };
                    let character = || {
                        (self.characters.iter())
                            .find(|c| c.id == id)
                            .map(|c| c.name.as_str())
                    };
                    own.or_else(global).or_else(character)
                };
                Expr::Str(fill(text, *line, find, false)?, *line)
            }
            Expr::List(list, line) => Expr::List(
                list.iter()
                    .map(|e| self.named(e))
                    .collect::<Result<_, _>>()?,
                *line,
            ),
            other => other.clone(),
        })
    }

    /// After the `(on cast spell …)` sections: asking which spell (or
    /// scroll), then on to its section. Y on the field starts here.
    fn cast_dispatch(&mut self, script: &mut Script) -> Result<(), String> {
        if script.events.iter().any(|(e, _)| e == CAST_EVENT) {
            return Err("(on cast spell …) and a plain (on cast …) both".into());
        }
        script.events.push((CAST_EVENT.into(), self.ops.len()));
        let section = self.cast_section();
        self.place(section);
        let blocks = std::mem::take(&mut self.cast_blocks);
        let spells: Vec<u16> = blocks.iter().filter_map(|&(s, _)| s).collect();
        if spells.is_empty() {
            return Err("(on cast else …) needs an (on cast spell …)".into());
        }
        let otherwise = blocks.iter().find(|(s, _)| s.is_none()).map(|&(_, l)| l);
        self.ops.push(Op::AskCast {
            scrolls: keep_all(self.scrolls_teaching(&spells)),
            spells: keep_all(spells),
            otherwise,
        });
        for (spell, label) in blocks {
            if let Some(spell) = spell {
                self.ops.push(Op::JumpIfPicked {
                    item: spell,
                    value: true,
                    target: label,
                });
            }
        }
        self.ops.push(Op::End);
        Ok(())
    }

    /// The scrolls that teach any of `spells`.
    fn scrolls_teaching(&self, spells: &[u16]) -> Vec<u16> {
        let teaches = |item: &Item| {
            let skill = self
                .skills
                .iter()
                .position(|s| Some(&s.id) == item.teaches.as_ref());
            skill.is_some_and(|s| spells.contains(&(s as u16)))
        };
        (self.items.iter().enumerate())
            .filter(|(_, item)| teaches(item))
            .map(|(n, _)| n as u16)
            .collect()
    }

    /// `(take-spell …)`'s branches, one for each spell: `(fire commands…)`, and
    /// `(else …)` for nothing picked. Asks for one of them, by spell or
    /// scroll, then runs its branch.
    fn cast_branches(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let (mut branches, mut otherwise) = (Vec::new(), None);
        for arg in args {
            let Expr::List(parts, line) = arg else {
                return Err(format!("line {line}: expected (spell commands…)"));
            };
            match parts.split_first() {
                Some((head, body)) if symbol(head) == Ok("else") => otherwise = Some(body),
                Some((spell, body)) => branches.push((self.spell(spell)?, body)),
                None => return Err(format!("line {line}: expected (spell commands…)")),
            }
        }
        if branches.is_empty() {
            return Err(format!("line {line}: (take-spell …) needs a spell"));
        }
        let spells: Vec<u16> = branches.iter().map(|&(spell, _)| spell).collect();
        let none = otherwise.map(|_| self.label());
        // The scrolls that teach them do too.
        self.ops.push(Op::AskCast {
            scrolls: keep_all(self.scrolls_teaching(&spells)),
            spells: keep_all(spells),
            otherwise: none,
        });
        let end = self.label();
        for (spell, body) in branches {
            let next = self.label();
            self.ops.push(Op::JumpIfPicked {
                item: spell,
                value: false,
                target: next,
            });
            for stmt in body {
                self.stmt(stmt)?;
            }
            self.ops.push(Op::Jump(end));
            self.place(next);
        }
        if let (Some(none), Some(body)) = (none, otherwise) {
            self.place(none);
            for stmt in body {
                self.stmt(stmt)?;
            }
        }
        self.place(end);
        Ok(())
    }

    /// Emits `header` once for each way `guards` can go, under nested ifs:
    /// `offered[n]` says whether guard `n` holds there. A header doesn't
    /// fall through to the next.
    fn guarded(
        &mut self,
        guards: &[(&Expr, bool)],
        header: &mut Header<'a, '_>,
    ) -> Result<(), String> {
        fn go<'c>(
            c: &mut Compiler<'c>,
            guards: &[(&Expr, bool)],
            offered: &mut Vec<bool>,
            header: &mut Header<'c, '_>,
        ) -> Result<(), String> {
            let Some(&(cond, unless)) = guards.get(offered.len()) else {
                return header(c, offered);
            };
            let not = c.label();
            c.cond(cond, unless, not)?;
            offered.push(true);
            go(c, guards, offered, header)?;
            offered.pop();
            c.place(not);
            offered.push(false);
            go(c, guards, offered, header)?;
            offered.pop();
            Ok(())
        }
        if guards.len() > MAX_GUARDS {
            return Err(format!(
                "at most {MAX_GUARDS} (when …) choices in one question"
            ));
        }
        go(self, guards, &mut Vec::new(), header)
    }

    /// The label of the `(on cast …)` sections' asking.
    fn cast_section(&mut self) -> u16 {
        if self.cast.is_none() {
            self.cast = Some(self.label());
        }
        self.cast.unwrap_or_default()
    }

    /// The number of a name only the build knows more of, see
    /// [`Script::names`].
    fn wants(&mut self, name: Name) -> u16 {
        self.wanted.push(name);
        (self.wanted.len() - 1) as u16
    }

    fn label(&mut self) -> u16 {
        self.labels.push(u16::MAX);
        (self.labels.len() - 1) as u16
    }

    fn place(&mut self, label: u16) {
        self.labels[usize::from(label)] = self.ops.len() as u16;
    }

    fn stmt(&mut self, expr: &Expr) -> Result<(), String> {
        let (head, args, line) = form(expr)?;
        // A monster's action at someone in particular: its last word.
        let aimed = [
            "attack", "drain", "steal", "sap", "fire", "ice", "thunder", "rock", "cast", "heal",
            "use",
        ];
        let args = match args.split_last() {
            Some((last, rest)) if self.monster && aimed.contains(&head) => {
                match symbol(last).ok().and_then(Aim::named) {
                    Some(aim) => {
                        self.ops.push(Op::Aim(aim));
                        rest
                    }
                    None => args,
                }
            }
            _ => args,
        };
        let arity = |range: std::ops::RangeInclusive<usize>| {
            if range.contains(&args.len()) {
                Ok(())
            } else {
                Err(format!("line {line}: wrong number of arguments for {head}"))
            }
        };
        let for_monsters = MONSTER_COMMANDS.contains(&head);
        if self.monster && !for_monsters {
            return Err(format!("line {line}: monsters can't ({head} …)"));
        }
        let battle = [
            "attack", "drain", "steal", "sap", "fire", "ice", "thunder", "rock", "heal-all",
            "revive", "drop", "flee", "pass", "become", "summon", "split", "use", "snatch",
            "retreat", "tech", "mirror", "hurt",
        ]
        .contains(&head);
        if !self.monster && battle {
            return Err(format!("line {line}: ({head} …) is for monsters"));
        }
        match head {
            "attack" | "drain" | "steal" | "revive" | "flee" | "pass" | "retreat" => {
                arity(0..=0)?;
                self.ops.push(match head {
                    "attack" => Op::Attack,
                    "drain" => Op::Drain,
                    "steal" => Op::Steal,
                    "flee" => Op::Flee,
                    "pass" => Op::Pass,
                    "retreat" => Op::Retreat,
                    _ => Op::Revive,
                });
            }
            "snatch" => {
                arity(1..=1)?;
                self.ops.push(Op::Snatch(self.item(&args[0])?));
            }
            "tech" => {
                arity(1..=1)?;
                let id = symbol(&args[0])?;
                let tech = self.skills.iter().position(|s| s.id == id);
                match tech.filter(|&n| matches!(self.skills[n].kind, Kind::Tech(..))) {
                    Some(n) => self.ops.push(Op::Tech(n as u16)),
                    None => return Err(format!("line {}: no technique {id}", args[0].pos())),
                }
            }
            "mirror" => {
                arity(1..=1)?;
                self.ops.push(Op::Mirror(int(&args[0], 1..=9)? as u8));
            }
            "sap" => {
                arity(1..=1)?;
                self.ops.push(Op::Sap(int(&args[0], 1..=999)? as u16));
            }
            _ if let Some(spell) = Spell::named(head) => {
                arity(1..=1)?;
                self.ops
                    .push(Op::Spell(spell, int(&args[0], 1..=9999)? as u16));
            }
            // (hurt id n): HP off another in the battle.
            "hurt" => {
                arity(2..=2)?;
                let id = symbol(&args[0])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[0].pos()));
                };
                let damage = self.num(&args[1])?;
                self.ops.push(Op::Hurt {
                    monster: monster as u16,
                    damage,
                });
            }
            // (become id), (summon id), (split): another kind in its place,
            // or another beside it.
            "become" | "summon" => {
                arity(1..=2)?;
                let id = symbol(&args[0])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[0].pos()));
                };
                let monster = monster as u16;
                self.ops.push(match (head, &args[1..]) {
                    ("become", []) => Op::Become {
                        monster,
                        full: false,
                    },
                    ("become", [full]) if symbol(full) == Ok("full") => Op::Become {
                        monster,
                        full: true,
                    },
                    ("summon", []) => Op::Summon(monster),
                    _ => {
                        return Err(format!(
                            "line {line}: expected (become id), (become id full) or (summon id)"
                        ));
                    }
                });
            }
            "split" => {
                arity(0..=1)?;
                let full = match args {
                    [] => false,
                    [full] if symbol(full) == Ok("full") => true,
                    _ => return Err(format!("line {line}: expected (split) or (split full)")),
                };
                self.ops.push(Op::Split { full });
            }
            // (use apple): an item, as the party would; food heals its side.
            "use" => {
                arity(1..=1)?;
                let item = self.item(&args[0])?;
                if !matches!(
                    self.items[usize::from(item)].effect,
                    Effect::Heal(_)
                        | Effect::HealFull
                        | Effect::HealAll(_)
                        | Effect::Revive(_)
                        | Effect::Spell(..)
                ) {
                    return Err(format!(
                        "line {line}: a monster can (use …) food, a revive or a scroll"
                    ));
                }
                self.ops.push(Op::UseOwn(item));
            }
            // (cast fire-scroll): a scroll's spell, the scroll shown.
            "cast" if self.monster => {
                arity(1..=1)?;
                let item = self.item(&args[0])?;
                if !matches!(self.items[usize::from(item)].effect, Effect::Spell(..)) {
                    return Err(format!(
                        "line {line}: (cast …) needs a scroll, a spell item"
                    ));
                }
                self.ops.push(Op::Cast(item));
            }
            // A monster heals one of its side; an NPC, the party.
            "heal" if self.monster => {
                arity(1..=1)?;
                self.ops.push(Op::HealAlly(int(&args[0], 1..=9999)? as u16));
            }
            "heal-all" => {
                arity(1..=1)?;
                self.ops
                    .push(Op::HealAllies(int(&args[0], 1..=9999)? as u16));
            }
            "drop" => {
                arity(2..=2)?;
                let chance = int(&args[1], 1..=100)? as u8;
                self.ops.push(match self.card(&args[0]) {
                    Some(card) => Op::DropCard { card, chance },
                    None => Op::Drop {
                        item: self.item(&args[0])?,
                        chance,
                    },
                });
            }
            "think" if !self.monster => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = ascii(string(arg)?, arg.pos())?;
                    self.ops.push(Op::Think(keep(text)));
                }
            }
            "page" if !self.monster => {
                arity(1..=PAGE_LINES)?;
                let mut lines = Vec::new();
                for arg in args {
                    let line = ascii(string(arg)?, arg.pos())?;
                    if line.len() > PAGE_COLUMNS {
                        return Err(format!(
                            "line {}: a page's line is {PAGE_COLUMNS} letters at most, this is {}",
                            arg.pos(),
                            line.len()
                        ));
                    }
                    lines.push(line);
                }
                self.ops.push(Op::Page(keep(&lines.join("\n"))));
            }
            "say" => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = ascii(string(arg)?, arg.pos())?;
                    // A battle's message is short.
                    if self.monster && text.len() > MAX_BATTLE_SAY {
                        return Err(format!(
                            "line {}: a monster says {MAX_BATTLE_SAY} letters at most",
                            arg.pos()
                        ));
                    }
                    self.ops.push(Op::Say(keep(text)));
                }
            }
            "walk" | "run" => {
                arity(1..=2)?;
                let tiles = args.get(1).map_or(Ok(1), |n| int(n, 1..=255))? as u8;
                let dir = dir(&args[0])?;
                self.ops.push(match head {
                    "walk" => Op::Walk(dir, tiles),
                    _ => Op::Run(dir, tiles),
                });
            }
            "stance" => {
                arity(1..=1)?;
                let pose = match symbol(&args[0])? {
                    "stand" => None,
                    "attack" => Some(Pose::Attack),
                    "down" => Some(Pose::Down),
                    "cheer" => Some(Pose::Cheer),
                    _ => {
                        return Err(format!(
                            "line {line}: expected stand, attack, down or cheer"
                        ));
                    }
                };
                self.ops.push(Op::Stance(pose));
            }
            "music" => {
                arity(0..=1)?;
                let track = args.first().map(string).transpose()?;
                let track = track.map(|t| self.wants(Name::Track(t.to_owned())));
                self.ops.push(Op::Music(track));
            }
            "camera" => {
                arity(1..=1)?;
                self.ops.push(Op::Camera(match symbol(&args[0])? {
                    "party" => None,
                    npc => Some(keep(npc)),
                }));
            }
            "face" => {
                arity(1..=1)?;
                self.ops.push(match symbol(&args[0])? {
                    "player" => Op::FacePlayer,
                    _ => Op::Face(dir(&args[0])?),
                });
            }
            "wait" => {
                arity(1..=1)?;
                self.ops
                    .push(Op::Wait(int(&args[0], 0..=u16::MAX.into())? as u16));
            }
            "tomorrow" => {
                arity(1..=1)?;
                let flag = self.flags.id(&format!("{TOMORROW}{}", symbol(&args[0])?));
                self.ops.push(Op::Set(flag));
            }
            "set" | "clear" => {
                arity(1..=1)?;
                let set = head == "set";
                let flag = self.flag(&args[0])?;
                self.ops.push(match flag {
                    Flag::Global(flag) if set => Op::Set(flag),
                    Flag::Global(flag) => Op::Clear(flag),
                    Flag::Own(flag) if set => Op::SetSelf(flag),
                    Flag::Own(flag) => Op::ClearSelf(flag),
                });
            }
            "take" if args.len() == 1 && symbol(&args[0]) == Ok("picked") => {
                self.ops.push(Op::TakePicked);
            }
            "give-money" | "take-money" => {
                arity(1..=1)?;
                let gold = self.num(&args[0])?;
                self.ops.push(if head == "give-money" {
                    Op::GiveGold(gold)
                } else {
                    Op::TakeGold(gold)
                });
            }
            "give" => {
                if let [_, Expr::Int(n, _)] = args {
                    return Err(format!(
                        "line {line}: (give item {n}) is now (give (item {n}))"
                    ));
                }
                arity(1..=MAX_GIVEN)?;
                // Items first, then cards: the Cards given with them hold
                // them.
                let (mut items, mut cards) = (Vec::new(), Vec::new());
                for arg in args {
                    let (id, count) = match arg {
                        Expr::List(pair, _) if let [id, n] = pair.as_slice() => {
                            (id, int(n, 1..=99)? as u8)
                        }
                        _ => (arg, 1),
                    };
                    match self.card(id) {
                        Some(card) => cards.push(Op::GiveCard(card, count)),
                        None => items.push(Op::Give(self.item(id)?, count)),
                    }
                }
                self.ops.extend(items.into_iter().chain(cards));
            }
            "take" => {
                arity(1..=2)?;
                let (item, count) = self.item_count(args)?;
                self.ops.push(Op::Take(item, count));
            }
            "end" => {
                arity(0..=0)?;
                self.ops.push(Op::End);
            }
            "join" | "leave" | "turn-to" => {
                arity(1..=1)?;
                let member = self.character(&args[0])?;
                self.ops.push(match head {
                    "join" => Op::Join(member),
                    "turn-to" => Op::TurnTo(member),
                    _ => Op::Leave(member),
                });
            }
            "spread" => {
                arity(0..=0)?;
                self.ops.push(Op::Spread);
            }
            // The flute's notes come after the other sounds, see `SFX_ALL`.
            "hum" if !self.monster => {
                arity(1..=1)?;
                let Expr::List(list, at) = &args[0] else {
                    return Err(format!("line {line}: expected (hum (left up …))"));
                };
                for note in notes(list, *at)? {
                    let sound = self.sounds.len() + usize::from(note);
                    self.ops.push(Op::Sound(sound as u16));
                    self.ops.push(Op::Wait(HUM_TICKS));
                }
            }
            "notes" if !self.monster => {
                arity(0..=0)?;
                self.ops.push(Op::Notes);
            }
            "emote" => {
                arity(1..=2)?;
                let name = symbol(&args[0])?;
                let Some(n) = EMOTES.iter().position(|&e| e == name) else {
                    return Err(format!(
                        "line {}: unknown emote {name} (emotes: {})",
                        args[0].pos(),
                        EMOTES.join(", ")
                    ));
                };
                let who = args.get(1).map(|c| self.character(c)).transpose()?;
                self.ops.push(Op::Emote(n as u8, who));
            }
            "vanish" => {
                arity(0..=0)?;
                self.ops.push(Op::Vanish);
            }
            "trap" | "log" => {
                arity(1..=1)?;
                let text = keep(ascii(string(&args[0])?, line)?);
                self.ops.push(match head {
                    "trap" => Op::Trap(text),
                    _ => Op::Log(text),
                });
            }
            // A trap naming the condition, unless it holds.
            "expect" => {
                arity(1..=1)?;
                let end = self.label();
                self.cond(&args[0], true, end)?;
                self.ops.push(Op::Trap(keep(&format!(
                    "line {line}: expected {}",
                    args[0]
                ))));
                self.place(end);
            }
            "hide" | "show" => {
                arity(0..=0)?;
                self.ops
                    .push(if head == "hide" { Op::Hide } else { Op::Show });
            }
            "heal" => {
                arity(0..=0)?;
                self.ops.push(Op::Heal);
            }
            "lift-curse" => {
                arity(0..=0)?;
                self.ops.push(Op::LiftCurse);
            }
            "fade" => {
                arity(1..=1)?;
                self.ops.push(Op::Fade(match symbol(&args[0])? {
                    "out" => 0,
                    "in" => 8,
                    other => {
                        return Err(format!(
                            "line {}: (fade out) or (fade in), not {other}",
                            args[0].pos()
                        ));
                    }
                }));
            }
            "darken" => {
                arity(1..=1)?;
                self.ops.push(Op::Fade(int(&args[0], 0..=8)? as u8));
            }
            "flash" => {
                arity(0..=0)?;
                self.ops.push(Op::Flash);
            }
            "save" => {
                arity(0..=0)?;
                self.ops.push(Op::Save);
            }
            "give-cards" => {
                arity(0..=0)?;
                self.ops.push(Op::GiveCards);
            }
            "clouds" => {
                arity(1..=1)?;
                self.ops.push(Op::Clouds(int(&args[0], 0..=4)? as u8));
            }
            "leaves" => {
                arity(1..=1)?;
                self.ops.push(Op::Leaves(int(&args[0], 0..=8)? as u8));
            }
            "rain" => {
                arity(0..=1)?;
                let on = match args.first().map(symbol).transpose()? {
                    None | Some("on") => true,
                    Some("off") => false,
                    _ => return Err(format!("line {line}: expected (rain) or (rain off)")),
                };
                self.ops.push(Op::Rain(on));
            }
            "pose" => {
                arity(1..=1)?;
                let pose = match symbol(&args[0])? {
                    "stand" => None,
                    "attack" => Some(Pose::Attack),
                    "cheer" => Some(Pose::Cheer),
                    _ => return Err(format!("line {line}: expected stand, attack or cheer")),
                };
                self.ops.push(Op::Pose(pose));
            }
            "sleep" => {
                arity(0..=0)?;
                self.ops.push(Op::Sleep);
            }
            // In this bed, or taken to one in another map.
            "wake" => {
                arity(0..=2)?;
                let op = match args {
                    [] => Op::Wake,
                    [map, point] => Op::WakeAt(self.wants(place(map, point)?)),
                    _ => return Err(format!("line {line}: (wake) or (wake map point)")),
                };
                self.ops.push(op);
            }
            // Asks which spell, as Y does, and goes on to its (on cast …)
            // section; the script ends there. With branches, asks for one of
            // them: (take-spell (fire commands…) (else …)).
            "take-spell" if args.is_empty() => {
                let section = self.cast_section();
                self.ops.push(Op::Jump(section));
            }
            "take-spell" => self.cast_branches(args, line)?,
            // The Refiner: a piece of bad gear picked from the bag splits
            // into its scrolls, the piece gone; (else commands…) if none
            // is. As (pick-item "Refine what?" (brawl-band (take
            // brawl-band) (give fury-scroll) (give leak-scroll)) …).
            "refine" => {
                let sym = |s: &str| Expr::Symbol(s.to_owned(), line);
                let list = |v| Expr::List(v, line);
                let bad = |id: &String| self.items.iter().any(|i| i.id == *id && i.bad.is_some());
                let mut pick = vec![sym("pick-item"), Expr::Str("Refine what?".into(), line)];
                for gear in self.items.iter().filter(|i| i.burned.iter().any(bad)) {
                    let mut arm = vec![sym(&gear.id), list(vec![sym("take"), sym(&gear.id)])];
                    let scrolls = gear.burned.iter();
                    arm.extend(scrolls.map(|s| list(vec![sym("give"), sym(s)])));
                    pick.push(list(arm));
                }
                if pick.len() == 2 {
                    return Err(format!(
                        "line {line}: (refine) needs bad gear in items.lisp"
                    ));
                }
                pick.extend(args.iter().cloned());
                self.stmt(&list(pick))?;
            }
            "pick-item" | "take-items" => {
                let take = head == "take-items";
                // A title first, like "Give what?", instead of "Use what?".
                let (title, args) = match args.split_first() {
                    Some((Expr::Str(title, _), rest)) => (Some(keep(title)), rest),
                    _ => (None, args),
                };
                if args.is_empty() || args.len() > MAX_PICKS {
                    return Err(format!(
                        "line {line}: ({head} …) takes 1 to {MAX_PICKS} items"
                    ));
                }
                // The items, for (picked …) to check after, or a branch for
                // each: (pick-item (apple commands…) (cookie commands…)).
                // `food` is anything edible. take-items takes what's picked
                // from the bag first.
                if !args.iter().all(|arg| matches!(arg, Expr::List(..))) {
                    let mut items = Vec::new();
                    for arg in args {
                        items.extend(self.items_of(arg)?);
                    }
                    self.ops.push(Op::Use {
                        items: keep_all(items),
                        title,
                        otherwise: None,
                        pairs: &[],
                    });
                    if take {
                        self.ops.push(Op::TakePicked);
                    }
                    return Ok(());
                }
                // (else commands…) runs if nothing is picked. A branch is
                // for one item, or a pair, picked one after the other in
                // either order: ((onigiri fish) commands…).
                // A branch may be offered only (when …) or (unless …).
                let (arms, guards) = guarded_arms(args)?;
                let (mut branches, mut pairs, mut otherwise) = (Vec::new(), Vec::new(), None);
                let mut guard_of = Vec::new();
                for (arg, guard) in arms {
                    let Expr::List(parts, line) = arg else {
                        return Err(format!("line {}: expected (item commands…)", arg.pos()));
                    };
                    match parts.split_first() {
                        Some((head, _)) if guard.is_some() && symbol(head) == Ok("else") => {
                            return Err(format!("line {line}: (else …) can't be guarded"));
                        }
                        Some((Expr::List(..), _)) if guard.is_some() => {
                            return Err(format!("line {line}: a pair can't be guarded"));
                        }
                        Some((head, body)) if symbol(head) == Ok("else") => otherwise = Some(body),
                        Some((Expr::List(pair, _), body)) => {
                            let [a, b] = pair.as_slice() else {
                                return Err(format!("line {line}: a pair is two items"));
                            };
                            let (a, b) = (self.item(a)?, self.item(b)?);
                            if a == b {
                                return Err(format!("line {line}: a pair is two different items"));
                            }
                            pairs.push(((a, b), body));
                        }
                        Some((items, body)) => {
                            branches.push((self.items_of(items)?, body));
                            guard_of.push(guard);
                        }
                        None => return Err(format!("line {line}: expected (item commands…)")),
                    }
                }
                if branches.is_empty() && pairs.is_empty() {
                    return Err(format!("line {line}: (pick-item …) needs an item"));
                }
                // Each item means one thing when picked first.
                let items: Vec<u16> = branches
                    .iter()
                    .flat_map(|(items, _)| items.clone())
                    .collect();
                let mut paired: Vec<u16> = Vec::new();
                for (n, &((a, b), _)) in pairs.iter().enumerate() {
                    if pairs[..n]
                        .iter()
                        .any(|&((c, d), _)| (c, d) == (a, b) || (c, d) == (b, a))
                    {
                        return Err(format!("line {line}: a pair twice"));
                    }
                    for item in [a, b] {
                        if items.contains(&item) {
                            let id = &self.items[usize::from(item)].id;
                            return Err(format!("line {line}: {id} is both alone and in a pair"));
                        }
                        if !paired.contains(&item) {
                            paired.push(item);
                        }
                    }
                }
                let none = otherwise.map(|_| self.label());
                // The items offered, one copy for each way the guards can
                // go, then on to what was picked.
                let picked = self.label();
                let both = keep_all(pairs.iter().map(|&(pair, _)| pair));
                self.guarded(&guards, &mut |c, offered| {
                    let alone = (branches.iter().zip(&guard_of))
                        .filter(|(_, guard)| guard.is_none_or(|g| offered[g]))
                        .flat_map(|((items, _), _)| items.clone());
                    c.ops.push(Op::Use {
                        items: keep_all(alone.chain(paired.iter().copied())),
                        title,
                        otherwise: none,
                        pairs: both,
                    });
                    c.ops.push(Op::Jump(picked));
                    Ok(())
                })?;
                self.place(picked);
                let end = self.label();
                for (items, body) in branches {
                    let (next, run) = (self.label(), self.label());
                    let (last, others) = items.split_last().expect("at least one item");
                    for &item in others {
                        self.ops.push(Op::JumpIfPicked {
                            item,
                            value: true,
                            target: run,
                        });
                    }
                    self.ops.push(Op::JumpIfPicked {
                        item: *last,
                        value: false,
                        target: next,
                    });
                    self.place(run);
                    if take {
                        self.ops.push(Op::TakePicked);
                    }
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                    self.place(next);
                }
                // The first of a pair asks for the second, among those that
                // go with it.
                let runs: Vec<u16> = pairs.iter().map(|_| self.label()).collect();
                for &first in &paired {
                    let next = self.label();
                    self.ops.push(Op::JumpIfPicked {
                        item: first,
                        value: false,
                        target: next,
                    });
                    let with: Vec<(u16, u16)> = pairs
                        .iter()
                        .zip(&runs)
                        .filter_map(|(&((a, b), _), &run)| match first {
                            _ if a == first => Some((b, run)),
                            _ if b == first => Some((a, run)),
                            _ => None,
                        })
                        .collect();
                    self.ops.push(Op::Use {
                        items: keep_all(with.iter().map(|&(item, _)| item)),
                        title: Some(SECOND_TITLE),
                        otherwise: none,
                        pairs: &[],
                    });
                    for (item, run) in with {
                        self.ops.push(Op::JumpIfPicked {
                            item,
                            value: true,
                            target: run,
                        });
                    }
                    self.ops.push(Op::Jump(end));
                    self.place(next);
                }
                if !pairs.is_empty() {
                    self.ops.push(Op::Jump(end));
                }
                for (((a, b), body), run) in pairs.into_iter().zip(runs) {
                    self.place(run);
                    if take {
                        self.ops.push(Op::Take(a, 1));
                        self.ops.push(Op::Take(b, 1));
                    }
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                }
                if let (Some(none), Some(body)) = (none, otherwise) {
                    self.place(none);
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                }
                self.place(end);
            }
            "fight" => {
                arity(2..=3)?;
                let id = symbol(&args[1])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[1].pos()));
                };
                let deadly = match args.get(2).map(symbol).transpose()? {
                    None => false,
                    Some("deadly") => true,
                    Some(_) => {
                        return Err(format!("line {line}: expected (fight npc monster deadly)"));
                    }
                };
                self.ops.push(Op::Fight {
                    npc: keep(symbol(&args[0])?),
                    monster: monster as u16,
                    deadly,
                });
            }
            // (cards who (deck card…) (skill n) friendly)
            "cards" => {
                arity(2..=6)?;
                let who = keep(symbol(&args[0])?);
                let (mut deck, mut skill) = (Vec::new(), (0, 0));
                let mut rules = Rules::default();
                for arg in &args[1..] {
                    match arg {
                        Expr::Symbol(s, _) if s == "friendly" => rules.friendly = true,
                        Expr::Symbol(s, _) if s == "open" => rules.open = true,
                        Expr::Symbol(s, _) if s == "sudden-death" => rules.sudden_death = true,
                        Expr::List(parts, line) => match parts.split_first() {
                            Some((head, cards)) if symbol(head) == Ok("deck") => {
                                for card in cards {
                                    let Some(n) = self.card(card) else {
                                        let name = symbol(card).unwrap_or_default();
                                        return Err(format!(
                                            "line {}: unknown card {name}",
                                            card.pos()
                                        ));
                                    };
                                    let card = n;
                                    deck.push(card);
                                }
                            }
                            Some((head, [n])) if symbol(head) == Ok("skill") => {
                                let n = int(n, 0..=3)? as u8;
                                skill = (n, n);
                            }
                            // Growing with wins, up to the most.
                            Some((head, [n, most])) if symbol(head) == Ok("skill") => {
                                let n = int(n, 0..=3)? as u8;
                                skill = (n, int(most, i64::from(n)..=3)? as u8);
                            }
                            _ => {
                                return Err(format!(
                                    "line {line}: expected (deck …) or (skill n [most])"
                                ));
                            }
                        },
                        other => {
                            return Err(format!(
                                "line {}: expected (deck …), (skill n), friendly, open or \
                                 sudden-death",
                                other.pos()
                            ));
                        }
                    }
                }
                if deck.is_empty() {
                    return Err(format!("line {line}: (cards …) needs a (deck …)"));
                }
                self.ops.push(Op::Cards {
                    who,
                    deck: keep_all(deck),
                    skill,
                    rules,
                });
            }
            "open" | "lock" => {
                arity(0..=0)?;
                self.ops
                    .push(if head == "open" { Op::Open } else { Op::Lock });
            }
            "wander" => {
                arity(1..=1)?;
                self.ops.push(Op::Wander(int(&args[0], 1..=16)? as u8));
            }
            "doze" | "eat" | "dance" | "chat" => {
                arity(1..=1)?;
                let idle = match head {
                    "doze" => Idle::Doze,
                    "eat" => Idle::Eat,
                    "dance" => Idle::Dance,
                    _ => Idle::Chat,
                };
                let ticks = int(&args[0], 1..=u16::MAX.into())? as u16;
                self.ops.push(Op::Idle(idle, ticks));
            }
            "one-of" => {
                arity(1..=255)?;
                let end = self.label();
                self.ops.push(Op::OneOf(args.len() as u16));
                let labels: Vec<u16> = args.iter().map(|_| self.label()).collect();
                for &label in &labels {
                    self.ops.push(Op::Jump(label));
                }
                for (label, stmt) in labels.into_iter().zip(args) {
                    self.place(label);
                    self.stmt(stmt)?;
                    self.ops.push(Op::Jump(end));
                }
                self.place(end);
            }
            "lead" => {
                arity(1..=1)?;
                let point = self.wants(Name::Point(symbol(&args[0])?.to_owned()));
                self.ops.push(Op::Lead(point));
            }
            "spark" if !self.monster => {
                arity(1..=1)?;
                let line = self.wants(Name::Line(symbol(&args[0])?.to_owned()));
                self.ops.push(Op::Spark(line));
            }
            "warp" => {
                arity(2..=2)?;
                let place = self.wants(place(&args[0], &args[1])?);
                self.ops.push(Op::Warp(place));
            }
            "shop" => {
                arity(1..=MAX_WARES)?;
                // An item at its own price, or (item price) at this one,
                // even one with none.
                let mut wares = Vec::new();
                for ware in args {
                    if let Expr::List(parts, line) = ware {
                        let [item, price] = parts.as_slice() else {
                            return Err(format!("line {line}: expected item or (item price)"));
                        };
                        wares.push((self.ware(item)?, int(price, 1..=9999)? as u16));
                        continue;
                    }
                    let item = self.ware(ware)?;
                    let def = &self.items[usize::from(item)];
                    let Some(price) = def.price else {
                        return Err(format!(
                            "line {}: {} has no (price n) in items.lisp: give it one, \
                             ({} price)",
                            ware.pos(),
                            def.id,
                            def.id
                        ));
                    };
                    wares.push((item, price));
                }
                self.ops.push(Op::Shop(keep_all(wares)));
            }
            "shop-scales" => {
                arity(1..=MAX_WARES)?;
                let mut wares = Vec::new();
                for ware in args {
                    let Expr::List(parts, line) = ware else {
                        return Err(format!("line {}: expected (item price)", ware.pos()));
                    };
                    let [item, price] = parts.as_slice() else {
                        return Err(format!("line {line}: expected (item price)"));
                    };
                    wares.push((self.ware(item)?, int(price, 1..=999)? as u16));
                }
                self.ops.push(Op::ScaleShop(keep_all(wares)));
            }
            // Its notes shown, played after them: learnt if right.
            "teach-song" if !self.monster => {
                arity(1..=1)?;
                let (song, flag) = self.song(&args[0])?;
                self.ops.push(Op::Teach { song, flag });
            }
            "sound" => {
                arity(1..=1)?;
                let name = symbol(&args[0])?;
                let Some(n) = self.sounds.iter().position(|s| s == name) else {
                    return Err(format!(
                        "line {}: unknown sound {name} (sounds: {})",
                        args[0].pos(),
                        self.sounds.join(", ")
                    ));
                };
                self.ops.push(Op::Sound(n as u16));
            }
            "ask" => {
                arity(3..=usize::MAX)?;
                let question = keep(ascii(string(&args[0])?, args[0].pos())?);
                // Each choice, maybe offered only (when …) or (unless …).
                let (arms, guards) = guarded_arms(&args[1..])?;
                let end = self.label();
                let mut branches = Vec::new();
                for &(option, _) in &arms {
                    let Expr::List(parts, line) = option else {
                        return Err(format!(
                            "line {}: expected (\"Option\" commands…)",
                            option.pos()
                        ));
                    };
                    let Some((text, body)) = parts.split_first() else {
                        return Err(format!("line {line}: expected (\"Option\" commands…)"));
                    };
                    let text = keep(ascii(string(text)?, *line)?);
                    branches.push((text, self.label(), body));
                }
                // The question and the choices offered right after it, one
                // copy for each way the guards can go, then the branches.
                self.guarded(&guards, &mut |c, offered| {
                    let choices = (arms.iter().zip(&branches))
                        .filter(|((_, guard), _)| guard.is_none_or(|g| offered[g]));
                    let choices: Vec<_> = choices
                        .map(|(_, &(text, label, _))| (text, label))
                        .collect();
                    if choices.is_empty() || choices.len() > MAX_CHOICES {
                        return Err(format!("line {line}: asks with 1 to {MAX_CHOICES} choices"));
                    }
                    c.ops.push(Op::Ask(question));
                    for (text, label) in choices {
                        c.ops.push(Op::Choice(text, label));
                    }
                    Ok(())
                })?;
                for (_, label, body) in branches {
                    self.place(label);
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                }
                self.place(end);
            }
            "errand" | "goal" if !self.monster => {
                let favour = head == "errand";
                let (id, title, item, text) = match args {
                    [id, title, item, text] if favour => {
                        let name = symbol(item)?;
                        self.item(item)?;
                        (symbol(id)?, title, Some(name.to_owned()), text)
                    }
                    [title, text] if !favour => (string(title)?, title, None, text),
                    _ => {
                        return Err(format!(
                            "line {line}: expected (errand id \"Title\" item \"Text.\") or \
                             (goal \"Title\" \"Text.\")"
                        ));
                    }
                };
                let (at, text) = (text.pos(), ascii(string(text)?, text.pos())?);
                let name = ascii(string(title)?, title.pos())?;
                if name.len() > ERRAND_TITLE {
                    return Err(format!(
                        "line {}: a title is {ERRAND_TITLE} letters at most, this is {}",
                        title.pos(),
                        name.len()
                    ));
                }
                if wrapped(text, PAGE_COLUMNS) > 2 {
                    return Err(format!(
                        "line {at}: more than two lines of {PAGE_COLUMNS} letters"
                    ));
                }
                let errand = self.wants(Name::Errand(Errand {
                    id: id.to_owned(),
                    title: name.to_owned(),
                    item,
                    text: text.to_owned(),
                }));
                self.ops.push(Op::Errand(errand));
            }
            "done" if !self.monster => {
                arity(1..=1)?;
                let done = self.wants(Name::Done(symbol(&args[0])?.to_owned()));
                self.ops.push(Op::Done(done));
            }
            "code" => {
                arity(2..=usize::MAX)?;
                let prompt = keep(ascii(string(&args[0])?, args[0].pos())?);
                let usage = |at| format!("line {at}: expected ((up down …) commands…)");
                let mut branches: Vec<(Vec<u8>, u16, &[Expr])> = Vec::new();
                let mut otherwise: &[Expr] = &[];
                for (i, arm) in args[1..].iter().enumerate() {
                    let Expr::List(parts, at) = arm else {
                        return Err(usage(arm.pos()));
                    };
                    match parts.split_first() {
                        Some((Expr::List(list, at), body)) => {
                            let code = code(list, *at)?;
                            if let Some((other, ..)) = branches.first()
                                && other.len() != code.len()
                            {
                                return Err(format!("line {at}: codes here must be as long"));
                            }
                            if branches.iter().any(|(other, ..)| *other == code) {
                                return Err(format!("line {at}: the same code twice"));
                            }
                            branches.push((code, self.label(), body));
                        }
                        Some((head, body)) if symbol(head) == Ok("else") && i + 2 == args.len() => {
                            otherwise = body;
                        }
                        _ => return Err(usage(*at)),
                    }
                }
                let Some((first, ..)) = branches.first() else {
                    return Err(format!("line {line}: a code to enter"));
                };
                let end = self.label();
                self.ops.push(Op::Code(prompt, first.len() as u8));
                for (code, label, _) in &branches {
                    self.ops
                        .push(Op::Key(keep_all(code.iter().copied()), *label));
                }
                for stmt in otherwise {
                    self.stmt(stmt)?;
                }
                self.ops.push(Op::Jump(end));
                for (_, label, body) in branches {
                    self.place(label);
                    for stmt in body {
                        self.stmt(stmt)?;
                    }
                    self.ops.push(Op::Jump(end));
                }
                self.place(end);
            }
            "do" => {
                for stmt in args {
                    self.stmt(stmt)?;
                }
            }
            "loop" => {
                let (top, end) = (self.label(), self.label());
                self.place(top);
                self.loops.push(end);
                for stmt in args {
                    self.stmt(stmt)?;
                }
                self.loops.pop();
                self.ops.push(Op::Jump(top));
                self.place(end);
            }
            "end-battle" if !self.monster => {
                return Err(format!("line {line}: {head} is for monsters' scripts"));
            }
            "end-battle" => {
                arity(0..=0)?;
                self.ops.push(Op::EndBattle);
            }
            "trigger" => {
                arity(1..=1)?;
                self.ops.push(Op::Trigger(keep(symbol(&args[0])?)));
            }
            "break" => {
                arity(0..=0)?;
                let Some(&end) = self.loops.last() else {
                    return Err(format!("line {line}: break outside a loop"));
                };
                self.ops.push(Op::Jump(end));
            }
            "if" => {
                arity(2..=3)?;
                let otherwise = self.label();
                self.cond(&args[0], false, otherwise)?;
                self.stmt(&args[1])?;
                if let Some(else_branch) = args.get(2) {
                    let end = self.label();
                    self.ops.push(Op::Jump(end));
                    self.place(otherwise);
                    self.stmt(else_branch)?;
                    self.place(end);
                } else {
                    self.place(otherwise);
                }
            }
            "when" | "unless" => {
                arity(1..=usize::MAX)?;
                let end = self.label();
                self.cond(&args[0], head == "unless", end)?;
                for stmt in &args[1..] {
                    self.stmt(stmt)?;
                }
                self.place(end);
            }
            _ => return Err(format!("line {line}: unknown command {head}")),
        }
        Ok(())
    }

    /// The flag `expr` names: a global one, or in a monster's script, one
    /// of its own, `self:name`, and only that, as battles don't see the
    /// others.
    fn flag(&mut self, expr: &Expr) -> Result<Flag, String> {
        let name = symbol(expr)?;
        let line = expr.pos();
        match (name.strip_prefix("self:"), self.monster) {
            (None, false) => Ok(Flag::Global(self.flags.id(name))),
            (Some(_), false) => Err(format!(
                "line {line}: {name}: self: flags are a monster's own"
            )),
            (None, true) => Err(format!(
                "line {line}: {name}: a monster's flags are its own, self:{name}"
            )),
            (Some(_), true) => {
                let n = match self.self_flags.iter().position(|f| f == name) {
                    Some(n) => n,
                    None => {
                        self.self_flags.push(name.to_owned());
                        self.self_flags.len() - 1
                    }
                };
                if n >= MAX_SELF_FLAGS {
                    return Err(format!(
                        "line {line}: more than {MAX_SELF_FLAGS} self: flags"
                    ));
                }
                Ok(Flag::Own(n as u8))
            }
        }
    }

    /// A number: `5`, `(money)`, `(count item)`, or `+`, `-`, `*` or `/`
    /// of two or more of them, from the left: `(- (money) 5)`. In a
    /// monster's script, `(turn)` and no money or items.
    fn num(&self, expr: &Expr) -> Result<Num, String> {
        if let Expr::Int(..) = expr {
            return Ok(Num::Int(int(expr, 0..=i64::from(u32::MAX))? as u32));
        }
        let calc = |op: &str| match op {
            "+" => Some(Calc::Add),
            "-" => Some(Calc::Sub),
            "*" => Some(Calc::Mul),
            "/" => Some(Calc::Div),
            "%" => Some(Calc::Rem),
            _ => None,
        };
        match form(expr)? {
            ("turn", [], _) if self.monster => Ok(Num::Turn),
            ("damage", [], _) if self.monster => Ok(Num::Damage),
            ("damage", [], line) => Err(format!("line {line}: (damage) is a monster's")),
            (head @ ("money" | "count" | "grade"), _, line) if self.monster => {
                Err(format!("line {line}: battles don't see ({head} …)"))
            }
            ("turn", [], line) => Err(format!("line {line}: (turn) is a monster's")),
            ("money", [], _) => Ok(Num::Money),
            ("grade", [], _) => Ok(Num::Grade),
            ("count", [item], _) => Ok(Num::Count(self.item(item)?)),
            (op, [first, rest @ ..], _)
                if !rest.is_empty()
                    && let Some(calc) = calc(op) =>
            {
                rest.iter().try_fold(self.num(first)?, |a, b| {
                    let [a, b] = keep_all([a, self.num(b)?]) else {
                        unreachable!()
                    };
                    Ok(Num::Calc(calc, a, b))
                })
            }
            (_, _, line) => Err(format!(
                "line {line}: expected a number, (money), (count item), (grade), or \
                 (+ a b), (- a b), (* a b), (/ a b) or (% a b)"
            )),
        }
    }

    /// Emits jumps to `target`, taken when `cond` evaluates to `when`.
    /// Song `id`, by its place in `songs.lisp`, and its flag.
    fn song(&mut self, id: &Expr) -> Result<(u16, u16), String> {
        let name = symbol(id)?;
        let Some(song) = self.songs.iter().position(|s| s.id == name) else {
            return Err(format!("line {}: no song {name}", id.pos()));
        };
        Ok((song as u16, self.flags.id(&format!("{SONG_FLAG}{name}"))))
    }

    fn cond(&mut self, cond: &Expr, when: bool, target: u16) -> Result<(), String> {
        if let Expr::Symbol(..) = cond {
            let flag = self.flag(cond)?;
            self.ops.push(match flag {
                Flag::Global(flag) => Op::JumpIf {
                    flag,
                    value: when,
                    target,
                },
                Flag::Own(flag) => Op::JumpIfSelf {
                    flag,
                    value: when,
                    target,
                },
            });
            return Ok(());
        }
        let (head, args, line) = form(cond)?;
        match (head, args) {
            ("flag", [flag]) => self.cond(flag, when, target),
            ("<" | "<=" | ">" | ">=" | "=", [left, right]) => {
                let cmp = match head {
                    "<" => Cmp::Lt,
                    "<=" => Cmp::Le,
                    ">" => Cmp::Gt,
                    ">=" => Cmp::Ge,
                    _ => Cmp::Eq,
                };
                let (left, right) = (self.num(left)?, self.num(right)?);
                self.ops.push(Op::JumpIfCompare {
                    left,
                    cmp,
                    right,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("has", [_] | [_, _]) => {
                let (item, count) = self.item_count(args)?;
                self.ops.push(Op::JumpIfHas {
                    item,
                    count,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("worn", [item]) => {
                let item = self.item(item)?;
                self.ops.push(Op::JumpIfWorn {
                    item,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("in-party", [member]) => {
                let member = self.character(member)?;
                self.ops.push(Op::JumpIfMember {
                    member,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("chance", [n]) => {
                self.ops.push(Op::JumpIfChance {
                    percent: int(n, 1..=100)? as u8,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("alone", [] | [_]) if self.monster => {
                let turns = match args {
                    [n] => int(n, 1..=99)? as u8,
                    _ => 0,
                };
                self.ops.push(Op::JumpIfAlone {
                    turns,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("hp-below", [n]) if self.monster => {
                self.ops.push(Op::JumpIfHpBelow {
                    percent: int(n, 1..=100)? as u8,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("knows-song", [song]) if !self.monster => {
                let (_, flag) = self.song(song)?;
                self.ops.push(Op::JumpIf {
                    flag,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("player-on", []) if !self.monster => {
                self.ops.push(Op::JumpIfOn {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("party-full", []) => {
                self.ops.push(Op::JumpIfFull {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("cursed", []) => {
                self.ops.push(Op::JumpIfCursed {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("can-cast", [spell]) => {
                let spell = self.spell(spell)?;
                self.ops.push(Op::JumpIfCanCast {
                    spell,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("enough-cards", []) => {
                self.ops.push(Op::JumpIfCards {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("all-cards", []) => {
                self.ops.push(Op::JumpIfAllCards {
                    card: None,
                    value: when,
                    target,
                });
                Ok(())
            }
            // Several: all of them.
            ("has-card", [_, _, ..]) => {
                let word = |word: &str| Expr::Symbol(word.into(), line);
                let one = |card: &Expr| Expr::List(vec![word(head), card.clone()], line);
                let all = [word("and")].into_iter().chain(args.iter().map(one));
                self.cond(&Expr::List(all.collect(), line), when, target)
            }
            ("has-card", [card]) => {
                let Some(card) = self.card(card) else {
                    let name = symbol(card).unwrap_or_default();
                    return Err(format!("line {}: unknown card {name}", card.pos()));
                };
                self.ops.push(Op::JumpIfAllCards {
                    card: Some(card),
                    value: when,
                    target,
                });
                Ok(())
            }
            ("won", []) => {
                self.ops.push(Op::JumpIfWon {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("lost", []) => {
                self.ops.push(Op::JumpIfLost {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("picked", [item]) => {
                let item = self.item(item)?;
                self.ops.push(Op::JumpIfPicked {
                    item,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("not", [inner]) => self.cond(inner, !when, target),
            ("and" | "or", [init @ .., last]) => {
                // `and` is decided early by a false part, `or` by a true one.
                if when == (head == "or") {
                    for part in args {
                        self.cond(part, when, target)?;
                    }
                } else {
                    let skip = self.label();
                    for part in init {
                        self.cond(part, !when, skip)?;
                    }
                    self.cond(last, when, target)?;
                    self.place(skip);
                }
                Ok(())
            }
            _ => Err(format!(
                "line {line}: expected a flag, (has …), (in-party …), (picked …), (won), (party-full), (chance n), for monsters (alone), (alone n) and (hp-below n), (not …), (and …) or (or …)"
            )),
        }
    }
}
