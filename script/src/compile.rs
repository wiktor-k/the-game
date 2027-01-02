//! The compiler: from expressions to [`Op`]s.

mod asking;
mod deeds;
pub(crate) use deeds::for_monsters;
mod habits;
mod sure;

use std::{collections::BTreeSet, sync::Mutex};

use defs::{
    Amounts, Calc, Cmp, DiceLevel, ERRAND_LINES, ERRAND_TITLE, HIGHLIGHT, HINT, Idle, Kind, Loot,
    MAX_CODE, MAX_LOOT, MAX_NOTES, MAX_SELF_FLAGS, MAX_SOME, MAX_WARES, MESSAGE, MOST_DICE, Num,
    Op, PAGE_COLUMNS, PAGE_LINES, Pockets, Pose, Property, Rules, Spell, TRIES, Thing, columns,
};

pub use self::habits::{UNREAD, UNSET, backs_out, tidy};
use self::{deeds::DEEDS, habits::Doubt};
use crate::{
    cards::{Card, each_row},
    items::{COOKED, Item, UNKNOWN},
    monsters::Monster,
    names::{Defs, EMOTES, Object, fill, is_const, names, picture, script_consts},
    ops::{
        CAST_EVENT, Errand, Flags, HERE, Held, Line, Name, SELF, SPOT, Script, TOMORROW, Warning,
    },
    party::Character,
    read::{Expr, Pos, ascii, dir, form, int, pictured, read, string, symbol, wrapped},
    skills::Skill,
    songs::{HUM_TICKS, NOTES, SONG_FLAG, Song, buttons, notes, tune_event},
    uses::{Does, Use},
};

/// What an item may have another of, for `(get item grows)`.
const GROWS: &str = "grows";

/// The kind `expr` asks for, if it's a `(kind …)`, and where it says which.
fn kind(expr: &Expr) -> Option<(&str, Pos)> {
    match form(expr) {
        Ok(("kind", [Expr::Symbol(kind, pos)], _)) => Some((kind, *pos)),
        _ => None,
    }
}

/// Whether a name may hold something, in an NPC's script: till the party
/// leaves the map, or an object's own.
fn may_hold(name: &str) -> bool {
    name.starts_with(HERE) || name.starts_with(SELF)
}

/// Most things one `(give …)` gives.
const MAX_GIVEN: usize = 8;

/// Compiles a script.
pub fn compile(src: &str, flags: &mut Flags, defs: Defs) -> Result<Script, String> {
    compile_with(flags, defs, false, |c, script| {
        c.sections(script, src, defs.dir, 0)
    })
}

/// Compiles the script of `item`, if it has one: what it does used from the
/// menu. Taking the item itself needs no look whether there's one.
pub fn item_script(item: &Item, flags: &mut Flags, defs: Defs) -> Result<Option<Script>, String> {
    let Some(section) = &item.script else {
        return Ok(None);
    };
    let mut script = compile_with(flags, defs, false, |c, script| {
        let section = c.named(&c.owned(section)?)?;
        c.section(script, &section)
    })?;
    let own = format!("(take {}", item.id);
    (script.warnings).retain(|w| w.code != "unasked" || !w.what.contains(&own));
    Ok(Some(script))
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
        object: defs.object,
        sounds: defs.sounds,
        songs: defs.songs,
        monsters: defs.monsters,
        monster,
        loops: Vec::new(),
        with: false,
        skills: defs.skills,
        cast: None,
        cast_blocks: Vec::new(),
        wanted: Vec::new(),
        awaited: Vec::new(),
        warnings: Vec::new(),
        uses: Vec::new(),
        doubts: Vec::new(),
        sources: String::new(),
        source: String::new(),
        lines: Vec::new(),
        codes: Vec::new(),
        section: String::new(),
        locked: false,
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
    for &(event, line) in &c.awaited {
        if !c.ops.contains(&Op::Trigger(event)) {
            return Err(format!(
                "line {line}: (over {event}), but nothing here does (trigger {event})"
            ));
        }
    }
    script.warnings = c.settled();
    // A monster's may be set by what it was before, see [`crate::monsters`].
    let unset = |w: &&Warning| w.code == habits::UNSET && !monster;
    if let Some(unset) = script.warnings.iter().find(unset) {
        return Err(unset.to_string());
    }
    let names = c.props().iter().map(|(name, _)| name);
    let read = |name: &&String| c.sources.contains(&format!("prop:{name}"));
    script.props = names.filter(read).cloned().collect();
    script.uses = c.uses;
    // Jump targets are label numbers until here.
    script.ops = c.ops;
    for target in script.ops.iter_mut().filter_map(Op::target) {
        *target = c.labels[usize::from(*target)];
    }
    script.names = c.wanted;
    script.lines = c.lines;
    script.codes = c.codes;
    Ok(script)
}

/// `text`, kept for good: the game's data is. The language server compiles
/// a script again and again, so each text is kept only once.
pub(crate) fn keep(text: &str) -> &'static str {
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
    /// The object it's for, with its `prop:name`s and `self:name`s.
    object: Option<&'a Object>,
    sounds: &'a [String],
    songs: &'a [Song],
    monsters: &'a [Monster],
    /// Compiling a monster's script: battle commands only.
    monster: bool,
    /// The end of each loop the commands are in, innermost last, for
    /// `(break)`.
    loops: Vec<(u16, bool)>,
    /// Whether they're someone else's to do, in a `(with …)`.
    with: bool,
    /// The `(on cast …)` sections' asking label, once `(take-spell)` or a
    /// section needs it.
    cast: Option<u16>,
    /// Each `(on cast spell …)` section, `None` for `(on cast else …)`, and
    /// its label.
    cast_blocks: Vec<(Option<u16>, u16)>,
    /// See [`Script::names`].
    wanted: Vec<Name>,
    /// Events `(over …)` asks about, and where: what this script triggers.
    awaited: Vec<(&'static str, Pos)>,
    /// See [`Script::warnings`].
    warnings: Vec<Warning>,
    /// See [`Script::uses`].
    uses: Vec<Use>,
    /// What may take a warning back, by its number, in the end.
    doubts: Vec<(usize, Doubt)>,
    /// The script's text, its includes' too, and the one's being compiled.
    sources: String,
    source: String,
    /// See [`Script::lines`].
    lines: Vec<Line>,
    /// See [`Script::codes`].
    codes: Vec<(usize, &'static [u8])>,
    /// The section being compiled, `start`, `event`, and whether the
    /// player's locked just here, see [`Compiler::lock`].
    section: String,
    locked: bool,
}

/// A flag: global, by number in [`Flags`], or a monster's own.
pub(crate) enum Flag {
    Global(u16),
    Own(u8),
}

/// What a monster's script can do.
const MONSTER_COMMANDS: &[&str] = &[
    "say",
    "if",
    "when",
    "unless",
    "do",
    "one-of",
    "attack",
    "skill",
    "defend",
    "drop",
    "flee",
    "retreat",
    "snatch",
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
    "emote",
    "heal",
    "dispel",
    "boost",
    "offer",
];

/// That `head` has as many arguments as it takes.
fn arity(
    head: &str,
    args: &[Expr],
    line: Pos,
    range: std::ops::RangeInclusive<usize>,
) -> Result<(), String> {
    match range.contains(&args.len()) {
        true => Ok(()),
        false => Err(format!("line {line}: wrong number of arguments for {head}")),
    }
}

/// What a button does, `word`, as it's shown beside it.
fn button_word(word: &str, at: Pos) -> Result<String, String> {
    match word.is_empty() || ascii(word, at)?.len() > HINT {
        true => Err(format!(
            "line {at}: what the button does, a word of {HINT} letters at most"
        )),
        false => Ok(word.to_uppercase()),
    }
}

/// Red, green and blue of a colour written `rrggbb`.
pub(crate) fn rgb(hex: &str) -> Option<[u8; 3]> {
    let colour = u32::from_str_radix(hex, 16)
        .ok()
        .filter(|_| hex.len() == 6)?;
    let [_, r, g, b] = colour.to_be_bytes();
    Some([r, g, b])
}

/// How long `(shake)` shakes, in ticks.
const SHAKE: i64 = 30;

impl<'a> Compiler<'a> {
    /// How much red, green and blue a `(tint …)` leaves: of a colour,
    /// "rrggbb", or one named in `consts.lisp`; all, for `off`.
    fn colour(&self, expr: &Expr) -> Result<[u8; 3], String> {
        let named = |id: &str| self.consts.iter().find(|(name, _)| name == id);
        let hex = match expr {
            Expr::Symbol(off, _) if off == "off" => return Ok([255; 3]),
            Expr::Symbol(id, _) => named(id).map(|(_, colour)| colour.as_str()),
            Expr::Str(hex, _) => Some(hex.as_str()),
            _ => None,
        };
        hex.and_then(rgb).ok_or_else(|| {
            format!(
                "line {}: a colour, \"rrggbb\", one named in consts.lisp, or off, not {expr}",
                expr.pos()
            )
        })
    }

    /// A kind of monster, by its id.
    fn monster_kind(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.monsters.iter().position(|m| m.id == id) {
            Some(n) => Ok(n as u16),
            None => Err(format!("line {}: unknown monster {id}", expr.pos())),
        }
    }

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

    /// An item, or every one of a kind, `(kind food)`.
    fn items_of(&self, expr: &Expr) -> Result<Vec<u16>, String> {
        let Some((kind, pos)) = kind(expr) else {
            return Ok(vec![self.item(expr)?]);
        };
        let items = self.items.iter().zip(0..);
        let of: Vec<u16> = items
            .filter(|(item, _)| item.is(kind))
            .map(|(_, n)| n)
            .collect();
        if of.is_empty() {
            let kinds = self.items.iter().flat_map(|item| item.all_kinds());
            let kinds: BTreeSet<&str> = kinds.collect();
            let kinds: Vec<&str> = kinds.into_iter().collect();
            return Err(format!(
                "line {pos}: no item is of the kind {kind} (kinds: {})",
                kinds.join(", ")
            ));
        }
        Ok(of)
    }

    /// The item `expr` is, if it's one only known as it's played: what a
    /// name holds, `(picked)`, or what grows of one; else the number of the
    /// one it names.
    fn thing(&mut self, expr: &Expr) -> Result<Thing, String> {
        if let Some(name) = self.item_held(expr)? {
            return Ok(Thing::Held(name));
        }
        let Ok((head, args, line)) = form(expr) else {
            return Ok(Thing::Item(self.item(expr)?));
        };
        match (head, args) {
            ("picked", []) if !self.monster => Ok(Thing::Picked),
            ("get", [item, of, default @ ..]) if symbol(of) == Ok(GROWS) && default.len() < 2 => {
                let default = default.first().map(|d| self.item(d)).transpose()?;
                Ok(match self.thing(item)? {
                    Thing::Item(item) => {
                        let grown = self.items[usize::from(item)].grows.as_ref();
                        let grown =
                            grown.and_then(|id| self.items.iter().position(|i| i.id == *id));
                        match grown.map(|n| n as u16).or(default) {
                            Some(item) => Thing::Item(item),
                            None => return Err(format!("line {line}: nothing {GROWS} of it")),
                        }
                    }
                    item => Thing::Grows(&keep_all([item])[0], default),
                })
            }
            _ => Err(format!(
                "line {line}: expected an item, a name holding one, (picked) or (get item {GROWS})"
            )),
        }
    }

    /// Whether `expr` says an item, not a number.
    fn says_item(&self, expr: &Expr) -> bool {
        match form(expr) {
            Ok(("picked", ..)) => true,
            Ok(("get", [_, of, ..], _)) => symbol(of) == Ok(GROWS),
            Ok(_) => false,
            Err(_) => {
                let held = symbol(expr).ok().and_then(|name| self.flags.holds(name));
                held == Some(Held::Item) || self.item(expr).is_ok()
            }
        }
    }

    /// Number of the spell named by `expr`, from skills.lisp: one cast on
    /// the map, Scan too.
    fn spell(&self, expr: &Expr) -> Result<u16, String> {
        let id = symbol(expr)?;
        match self.skills.iter().position(|s| s.id == id) {
            Some(n) if self.skills[n].at_someone() => Ok(n as u16),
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

    /// An item a shop sells as a matter of course: never gear with scrolls
    /// burned in, which chests and monsters give, one at a time.
    fn ware(&self, expr: &Expr) -> Result<u16, String> {
        let item = self.item(expr)?;
        let def = &self.items[usize::from(item)];
        if !def.burned.is_empty() {
            return Err(format!(
                "line {}: {id} has scrolls burned in: no shop sells such gear, but at a price \
                 of its own, ({id} price)",
                expr.pos(),
                id = def.id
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
        let item = self.item(&args[0])?;
        self.fits(item, count as u8, args[0].pos())?;
        Ok((item, count as u8))
    }

    /// How many of something are given or taken: one if it's left out.
    fn how_many(&mut self, count: Option<&Expr>) -> Result<Num, String> {
        match count {
            None => Ok(Num::Int(1)),
            Some(n @ Expr::Int(..)) => Ok(Num::Int(int(n, 1..=99)? as u32)),
            Some(n) => self.num(n),
        }
    }

    /// An item and how many of it are given or taken, no more than the bag
    /// holds.
    fn some_of(&mut self, id: &Expr, count: Option<&Expr>) -> Result<(Thing, Num), String> {
        let (count, item) = (self.how_many(count)?, self.thing(id)?);
        if let (Num::Int(n), Thing::Item(item)) = (count, item) {
            self.fits(item, n as u8, id.pos())?;
        }
        Ok((item, count))
    }

    /// That the bag holds `count` of `item`.
    fn fits(&self, item: u16, count: u8, at: Pos) -> Result<(), String> {
        let def = &self.items[usize::from(item)];
        match count <= def.most {
            true => Ok(()),
            false => Err(format!(
                "line {at}: the bag holds {} of {} at most, not {count}",
                def.most, def.id
            )),
        }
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
        let forms = forms.iter().map(|form| self.owned(form));
        let forms = forms.collect::<Result<Vec<_>, _>>()?;
        forms.iter().try_for_each(|form| self.items_held(form))?;
        self.sources += src;
        let including = core::mem::replace(&mut self.source, src.to_owned());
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
        for expr in &forms {
            if is_const(expr) {
                self.named_somewhere(expr);
                continue;
            }
            // Tests, see [`tests`].
            if form(expr).is_ok_and(|(head, ..)| head == "test") {
                self.expects(expr);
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
                let (warned, compiled) = (self.warnings.len(), self.lines.len());
                let used = self.uses.len();
                self.sections(script, &src, Some(dir), depth + 1)
                    .map_err(|e| format!("{file}: {e}"))?;
                for warning in &mut self.warnings[warned..] {
                    warning.file = match warning.file.as_str() {
                        "" => file.to_owned(),
                        inner => format!("{file}: {inner}"),
                    };
                }
                for used in &mut self.uses[used..] {
                    used.file = match used.file.as_str() {
                        "" => file.to_owned(),
                        inner => format!("{file}: {inner}"),
                    };
                }
                for line in &mut self.lines[compiled..] {
                    if line.file.is_empty() {
                        line.file = file.to_owned();
                    }
                }
                continue;
            }
            self.section(script, &expr)?;
        }
        if let Some(outer) = outer {
            self.names = outer;
        }
        self.source = including;
        Ok(())
    }

    /// The object's properties.
    fn props(&self) -> &'a [(String, String)] {
        self.object.map_or(&[], |object| &object.props)
    }

    /// `expr` with each `self:name` the object's own, `self:village:45:name`.
    fn owned(&self, expr: &Expr) -> Result<Expr, String> {
        Ok(match expr {
            Expr::Symbol(word, at) if let Some(name) = word.strip_prefix(SELF) => {
                let Some(object) = self.object else {
                    return Err(format!(
                        "line {at}: {word}: only an object on a map has its own"
                    ));
                };
                Expr::Symbol(object.own(name), *at)
            }
            Expr::List(list, at) => {
                let list = list.iter().map(|e| self.owned(e));
                Expr::List(list.collect::<Result<_, _>>()?, *at)
            }
            _ => expr.clone(),
        })
    }

    /// Notes the names in `expr` that hold an item: `(clear …)` doesn't say,
    /// and may come first.
    fn items_held(&mut self, expr: &Expr) -> Result<(), String> {
        let Expr::List(list, _) = expr else {
            return Ok(());
        };
        if let [Expr::Symbol(head, _), Expr::Symbol(name, at), rest @ ..] = list.as_slice()
            && may_hold(name)
        {
            let item = match (head.as_str(), rest) {
                ("set", [value]) => self.says_item(value),
                ("give" | "take" | "describe" | "get", _) => true,
                _ => false,
            };
            if item {
                self.held(name, Held::Item, *at)?;
            }
        }
        // So many of one, `(give (here:lot 2))`.
        if let [Expr::Symbol(head, _), given @ ..] = list.as_slice()
            && head == "give"
        {
            for arg in given {
                if let Expr::List(pair, _) = arg
                    && let [Expr::Symbol(name, at), _] = pair.as_slice()
                    && may_hold(name)
                {
                    self.held(name, Held::Item, *at)?;
                }
            }
        }
        list.iter().try_for_each(|e| self.items_held(e))
    }

    /// The number of the name `name`, at `at`, holding `what`.
    fn held(&mut self, name: &str, what: Held, at: Pos) -> Result<u16, String> {
        if !may_hold(name) || self.monster {
            return Err(format!(
                "line {at}: {name}: only a here: or self: name of an NPC's script holds {what}"
            ));
        }
        let held = self.flags.held(name, what);
        held.map_err(|e| format!("line {at}: {e}"))
    }

    /// The `spot:` name `expr` is, if it's one: its number. It's set or
    /// asked about, as `does` says.
    fn spot(&mut self, expr: &Expr, does: Does) -> Result<Option<u16>, String> {
        match expr {
            Expr::Symbol(name, at) if name.starts_with(SPOT) => {
                if self.monster {
                    return Err(format!("line {at}: battles don't see {name}"));
                }
                self.used(name, *at, does);
                Ok(Some(self.flags.spot(name)))
            }
            _ => Ok(None),
        }
    }

    /// Notes what's done with the flag or name `name` at `at`: an object's
    /// own by what it's called in the script, which others use too.
    fn used(&mut self, name: &str, at: Pos, does: Does) {
        let own = self.object.and_then(|me| name.strip_prefix(&me.own("")));
        self.uses.push(Use {
            name: own.map_or(name.to_owned(), |own| format!("{SELF}{own}")),
            does,
            file: String::new(),
            at,
        });
    }

    /// The name `expr` is, if it holds something, whatever that is: all of an
    /// object's own do.
    fn holding(&mut self, expr: &Expr) -> Result<Option<u16>, String> {
        let Expr::Symbol(name, at) = expr else {
            return Ok(None);
        };
        let own = name.starts_with(SELF).then_some(Held::Number);
        match self.flags.holds(name).or(own) {
            Some(what) if !self.monster => self.held(name, what, *at).map(Some),
            _ => Ok(None),
        }
    }

    /// The name `expr` is, if it's one holding an item, asked about.
    fn item_held(&mut self, expr: &Expr) -> Result<Option<u16>, String> {
        match expr {
            Expr::Symbol(name, at) if may_hold(name) => {
                self.used(name, *at, Does::Asks);
                self.held(name, Held::Item, *at).map(Some)
            }
            _ => Ok(None),
        }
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
            // A monster's, when anything of an element hits it.
            ("on", Some("element"), true) => {
                let element = args
                    .get(1)
                    .and_then(|a| symbol(a).ok())
                    .and_then(Spell::named);
                let Some(element) = element else {
                    return Err(format!(
                        "line {line}: expected (on element fire …), or ice, thunder or rock"
                    ));
                };
                let entry = &mut script.elements[element as usize];
                if entry.is_some() {
                    return Err(format!("line {line}: the same (on element …) twice"));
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
                             (on hurt …), (on element fire …), (on dead …) or (on item id …)"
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
        // What A does there, in a word: (on interact "rest" …); or nothing
        // that says so: (on interact hidden …).
        let body = match (section, args.get(body)) {
            (Some("interact"), Some(Expr::Symbol(word, _))) if word == "hidden" => {
                script.hint = Some(String::new());
                body + 1
            }
            (Some("interact"), Some(Expr::Str(word, at))) => {
                script.hint = Some(button_word(word, *at)?);
                body + 1
            }
            _ => body,
        };
        self.section = section.unwrap_or_default().to_owned();
        self.locked = false;
        // Nothing cast, and nothing said about it.
        if !(section == Some("cast") && args.get(1).map(symbol) == Some(Ok("else"))) {
            self.filled(&args[body..], line);
        }
        // Over at its end, and with it what's locked.
        self.commands(&args[body..])?;
        self.ops.push(Op::End);
        if section == Some("start") {
            self.hides_at_start(&args[body..], line);
        }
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
                let Some((_, value)) = self.props().iter().find(|(name, _)| name == prop) else {
                    return Err(format!("line {line}: {word}: no property {prop} on it"));
                };
                match read(value)?.as_slice() {
                    [Expr::Symbol(s, _)] => self.owned(&Expr::Symbol(s.clone(), *line))?,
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
                    let named = |names: &[(String, String)]| {
                        let name = names.iter().find(|(n, _)| n == id);
                        name.map(|(_, text)| text.clone())
                    };
                    let character = || {
                        let character = self.characters.iter().find(|c| c.id == id);
                        character.map(|c| c.name.clone())
                    };
                    named(&self.names)
                        .or_else(|| named(self.consts))
                        .or_else(character)
                        .or_else(|| picture(id, self.items))
                };
                Expr::Str(fill(text, *line, find)?, *line)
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

    /// The scrolls that teach any of `spells`; but Steal's isn't used up for
    /// a try: it takes someone who's learnt it.
    fn scrolls_teaching(&self, spells: &[u16]) -> Vec<u16> {
        let teaches = |item: &Item| {
            let skill = self
                .skills
                .iter()
                .position(|s| Some(&s.id) == item.teaches.as_ref() && s.kind != Kind::Steal);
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
            self.run(body)?;
            self.ops.push(Op::Jump(end));
            self.place(next);
        }
        if let (Some(none), Some(body)) = (none, otherwise) {
            self.place(none);
            self.run(body)?;
        }
        self.place(end);
        Ok(())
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

    /// Compiles a command, and notes where it begins: with what's in it, if
    /// it has no op of its own before that.
    fn stmt(&mut self, expr: &Expr) -> Result<(), String> {
        let op = self.ops.len();
        self.command(expr)?;
        let i = self.lines.partition_point(|line| line.op < op);
        if self.ops.len() > op && self.lines.get(i).is_none_or(|line| line.op != op) {
            let at = expr.pos();
            let row = self.source.lines().nth(at.line.saturating_sub(1));
            let rest = row.unwrap_or_default().chars();
            let rest: String = rest.skip(at.column.saturating_sub(1)).collect();
            // Only the command, if it ends there.
            let text = Some(expr.to_string()).filter(|whole| rest.starts_with(whole));
            let line = Line {
                op,
                file: String::new(),
                at,
                text: text.unwrap_or(rest),
            };
            self.lines.insert(i, line);
        }
        Ok(())
    }

    fn command(&mut self, expr: &Expr) -> Result<(), String> {
        let (head, args, line) = form(expr)?;
        if self.monster && !MONSTER_COMMANDS.contains(&head) {
            return Err(format!("line {line}: monsters can't ({head} …)"));
        }
        if DEEDS.contains(&head) {
            return self.deed(head, args, line);
        }
        let arity = |range| arity(head, args, line, range);
        match head {
            "think" if !self.monster => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = self.boxed(arg)?;
                    self.ops.push(Op::Think(text));
                }
            }
            "page" if !self.monster => {
                arity(1..=PAGE_LINES)?;
                let mut lines = Vec::new();
                for arg in args {
                    let line = pictured(string(arg)?, arg.pos())?;
                    let long = columns(line);
                    if long > PAGE_COLUMNS {
                        return Err(format!(
                            "line {}: a page's line is {PAGE_COLUMNS} letters at most, this is {long}",
                            arg.pos(),
                        ));
                    }
                    lines.push(line);
                }
                self.ops.push(Op::Page(keep(&lines.join("\n"))));
            }
            "say" => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = self.boxed(arg)?;
                    if self.monster && text.contains(HIGHLIGHT) {
                        return Err(format!(
                            "line {}: no {{highlight …}} in a battle",
                            arg.pos()
                        ));
                    }
                    // A battle's message is short.
                    if self.monster && columns(text) > MESSAGE {
                        return Err(format!(
                            "line {}: a monster says {MESSAGE} letters at most",
                            arg.pos()
                        ));
                    }
                    self.ops.push(Op::Say(text));
                }
            }
            "walk" | "run" => {
                arity(1..=3)?;
                let tiles = args.get(1).map_or(Ok(1), |n| int(n, 1..=255))? as u8;
                let look = args.get(2).map(dir).transpose()?;
                let dir = dir(&args[0])?;
                self.ops.push(match (head, look) {
                    (_, Some(look)) => Op::Sidle {
                        dir,
                        look,
                        tiles,
                        run: head == "run",
                    },
                    ("walk", None) => Op::Walk(dir, tiles),
                    (_, None) => Op::Run(dir, tiles),
                });
            }
            "walk-to" | "run-to" if !self.monster => {
                arity(1..=1)?;
                let point = self.wants(Name::Point(symbol(&args[0])?.to_owned()));
                self.ops.push(match head {
                    "run-to" => Op::RunTo(point),
                    _ => Op::WalkTo(point),
                });
            }
            "hop" if !self.monster => {
                arity(0..=1)?;
                let who = args.first().map(|c| self.character(c)).transpose()?;
                self.ops.push(Op::Hop(who));
            }
            "shake" if !self.monster => {
                arity(0..=1)?;
                let ticks = args.first().map_or(Ok(SHAKE), |n| int(n, 1..=600))?;
                self.ops.push(Op::Shake(ticks as u16));
            }
            "tint" if !self.monster => {
                arity(1..=1)?;
                self.ops.push(Op::Tint(self.colour(&args[0])?));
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
            "ride" => {
                arity(1..=2)?;
                let npc = Some(symbol(&args[0])?).filter(|&npc| npc != "off");
                let steered = match args.get(1).map(symbol).transpose()? {
                    None => false,
                    Some("steered") if npc.is_some() => true,
                    Some(_) => return Err(format!("line {line}: (ride npc steered)")),
                };
                self.ops.push(Op::Ride(npc.map(keep), steered));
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
                // Says why it can't be one that holds something.
                if self.holding(&args[0])?.is_some() {
                    self.flag(&args[0])?;
                }
                let name = format!("{TOMORROW}{}", symbol(&args[0])?);
                self.used(&name, args[0].pos(), Does::Sets);
                self.ops.push(Op::Set(self.flags.id(&name)));
            }
            // A place for a `spot:` name to hold.
            "set"
                if args.len() > 1
                    && let Some(spot) = self.spot(&args[0], Does::Sets)? =>
            {
                let [_, map, point] = args else {
                    return Err(format!("line {line}: expected (set spot:name map point)"));
                };
                let place = self.wants(place(map, point)?);
                self.ops.push(Op::SetSpot { spot, place });
            }
            // A number or an item for a `here:` name to hold.
            "set" if args.len() == 2 => {
                let (name, at) = (symbol(&args[0])?, args[0].pos());
                self.used(name, at, Does::Sets);
                let op = match self.says_item(&args[1]) {
                    true => {
                        let item = self.thing(&args[1])?;
                        Op::HoldItem(self.held(name, Held::Item, at)?, item)
                    }
                    false => {
                        let number = self.num(&args[1])?;
                        Op::Hold(self.held(name, Held::Number, at)?, number)
                    }
                };
                self.ops.push(op);
            }
            "describe" if !self.monster => {
                arity(1..=1)?;
                let op = match self.item_held(&args[0])? {
                    Some(name) => Op::Describe(name),
                    None => {
                        let item = self.item(&args[0])?;
                        Op::Say(keep(&self.items[usize::from(item)].description))
                    }
                };
                self.ops.push(op);
            }
            "set" | "clear" => {
                arity(1..=1)?;
                let op = self.turned(&args[0], head == "set")?;
                self.ops.push(op);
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
                        _ if self.says_item(arg) => (arg, None),
                        Expr::List(pair, _) if let [id, n] = pair.as_slice() => (id, Some(n)),
                        _ => (arg, None),
                    };
                    match self.card(id) {
                        Some(card) => cards.push(Op::GiveCard(card, self.how_many(count)?)),
                        None => {
                            let (item, count) = self.some_of(id, count)?;
                            items.push(match item {
                                Thing::Item(item) => Op::Give(item, count),
                                item => Op::GiveThing(item, count),
                            });
                        }
                    }
                }
                self.ops.extend(items.into_iter().chain(cards));
            }
            "give-unknown" => {
                arity(1..=MAX_GIVEN)?;
                for arg in args {
                    let item = self.item(arg)?;
                    let def = &self.items[usize::from(item)];
                    let id = &def.id;
                    if crate::unknowns(std::slice::from_ref(def), |_| true).is_empty() {
                        return Err(format!(
                            "line {}: {id} isn't gear, nor a scroll for a slot: only those can \
                             be unknown",
                            arg.pos()
                        ));
                    }
                    let unknown = Expr::Symbol(format!("{UNKNOWN}{id}"), arg.pos());
                    let unknown = self.item(&unknown)?;
                    self.ops.push(Op::Give(unknown, Num::Int(1)));
                }
            }
            "snatch" => {
                arity(1..=1)?;
                self.ops.push(Op::Snatch(self.item(&args[0])?));
            }
            "take" => {
                arity(1..=2)?;
                let (item, count) = self.some_of(&args[0], args.get(1))?;
                self.ops.push(match item {
                    Thing::Item(item) => Op::Take(item, count),
                    item => Op::TakeThing(item, count),
                });
            }
            // Someone else on the map does it; it's a script of its own to
            // them, so nothing in it leaves it.
            "with" if !self.monster => {
                arity(2..=usize::MAX)?;
                if self.with {
                    return Err(format!("line {line}: a (with …) in another"));
                }
                let end = self.label();
                let npc = keep(symbol(&args[0])?);
                self.ops.push(Op::With { npc, end });
                let loops = std::mem::take(&mut self.loops);
                let locked = std::mem::replace(&mut self.locked, false);
                self.with = true;
                self.commands(&args[1..])?;
                (self.loops, self.locked, self.with) = (loops, locked, false);
                self.ops.push(Op::End);
                self.place(end);
            }
            "end" if self.with => {
                return Err(format!("line {line}: (end) in a (with …) ends only that"));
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
                let notes = buttons(list, "note")?;
                if !(1..=MAX_NOTES).contains(&notes.len()) {
                    return Err(format!("line {at}: hum 1 to {MAX_NOTES} notes"));
                }
                for note in notes {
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
                // A monster's is over itself.
                arity(1..=if self.monster { 1 } else { 2 })?;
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
            "bubble" if !self.monster => {
                arity(0..=2)?;
                let number = args.first().map(|n| self.num(n)).transpose()?;
                let leader = match args.get(1) {
                    None => false,
                    Some(who) if symbol(who) == Ok("party") => true,
                    Some(who) => {
                        let at = who.pos();
                        return Err(format!(
                            "line {at}: expected (bubble n) or (bubble n party)"
                        ));
                    }
                };
                self.ops.push(Op::Bubble { number, leader });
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
            "learn-limit" if !self.monster => {
                arity(1..=1)?;
                let who = self.character(&args[0])?;
                if self.characters[usize::from(who)].limit.is_none() {
                    return Err(format!(
                        "line {line}: {} has no (limit …) in party.lisp",
                        args[0]
                    ));
                }
                self.ops.push(Op::LearnLimit(who));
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
            "waypoint" | "travel" | "flags" => {
                arity(0..=0)?;
                self.ops.push(match head {
                    "waypoint" => Op::Waypoint(0),
                    "travel" => Op::Travel,
                    _ => Op::Flags,
                });
            }
            "give-cards" => {
                arity(0..=0)?;
                self.ops.push(Op::GiveCards);
            }
            "teach-monsters" => {
                arity(0..=0)?;
                self.ops.push(Op::TeachMonsters);
            }
            "pay-freed" => {
                arity(0..=0)?;
                self.ops.push(Op::PayFreed);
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
            "steals" if !self.monster => self.steals(args, line)?,
            // How at home whoever casts it, or the leader, is in elements and
            // leaf magic, moved; the others half as far.
            "affinity" if !self.monster => {
                arity(1..=5)?;
                let moved = crate::party::affinity(args)?;
                let moved = moved.into_iter().zip(0..).filter(|&(by, _)| by != 0);
                (self.ops).extend(moved.map(|(by, home)| Op::Sway { home, by }));
            }
            "refine" => self.refine(args, line)?,
            "identify" => self.identify(args, line)?,
            "forge" => self.forge(args, line)?,
            "cook" => self.cook(args, line)?,
            "cook-book" => {
                arity(0..=0)?;
                self.ops.push(Op::Cookbook);
            }
            "pick-item" | "take-items" => self.pick(head, args, line)?,
            "fight" => {
                arity(2..=5)?;
                let id = symbol(&args[1])?;
                let Some(monster) = self.monsters.iter().position(|m| m.id == id) else {
                    return Err(format!("line {}: unknown monster {id}", args[1].pos()));
                };
                let (mut deadly, mut one, mut practice) = (false, false, false);
                for arg in &args[2..] {
                    match symbol(arg)? {
                        "deadly" => deadly = true,
                        "one" => one = true,
                        "practice" => practice = true,
                        _ => {
                            return Err(format!(
                                "line {line}: expected (fight npc monster), and deadly, one or \
                                 practice"
                            ));
                        }
                    }
                }
                self.ops.push(Op::Fight {
                    npc: keep(symbol(&args[0])?),
                    monster: monster as u16,
                    deadly,
                    one,
                    practice,
                });
            }
            "cards" => self.cards(args, line)?,
            "dice" => self.dice(args, line)?,
            // (simon "Your turn!" 4 arrows): so many to repeat, any of the
            // flute's buttons, or the arrows only.
            "simon" => {
                arity(2..=3)?;
                let keys = match args.get(2).map(symbol).transpose()? {
                    None => NOTES.len(),
                    Some("arrows") => 4,
                    Some(_) => {
                        return Err(format!("line {line}: expected (simon \"text\" n arrows)"));
                    }
                };
                self.ops.push(Op::Simon {
                    text: keep(ascii(string(&args[0])?, args[0].pos())?),
                    count: int(&args[1], 1..=MAX_CODE as i64)? as u8,
                    keys: keys as u8,
                });
            }
            "open" | "close" => {
                arity(0..=0)?;
                self.ops.push(match head {
                    "open" => Op::Open,
                    _ => Op::Close,
                });
            }
            "lock" => {
                let skippable = match args {
                    [] => false,
                    [Expr::Symbol(how, _)] if how == "skippable" => true,
                    _ => return Err(format!("line {line}: (lock) or (lock skippable)")),
                };
                self.lock(skippable);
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
                // Each, and how many times as often it comes up: as many
                // jumps to it.
                let mut ways = Vec::new();
                for arg in args {
                    let (times, body) = match form(arg) {
                        Ok(("weight", [times, body @ ..], line)) => {
                            if body.is_empty() {
                                return Err(format!("line {line}: (weight n command …)"));
                            }
                            (int(times, 1..=99)?, body)
                        }
                        _ => (1, std::slice::from_ref(arg)),
                    };
                    ways.push((times as u16, self.label(), body));
                }
                let all: u16 = ways.iter().map(|&(times, ..)| times).sum();
                if all > 255 {
                    return Err(format!("line {line}: the weights come to more than 255"));
                }
                self.ops.push(Op::OneOf(all));
                for &(times, label, _) in &ways {
                    self.ops.extend((0..times).map(|_| Op::Jump(label)));
                }
                for (_, label, body) in ways {
                    self.place(label);
                    self.run(body)?;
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
                arity(2..=3)?;
                let spot = args.first().map(|arg| self.spot(arg, Does::Asks));
                let op = match (spot.transpose()?.flatten(), args) {
                    (None, [map, point]) => Op::Warp(self.wants(place(map, point)?)),
                    (Some(spot), [_, map, point]) => Op::WarpSpot {
                        spot,
                        otherwise: self.wants(place(map, point)?),
                    },
                    _ => {
                        return Err(format!(
                            "line {line}: (warp map point) or (warp spot:name map point)"
                        ));
                    }
                };
                self.ops.push(op);
            }
            "shop" => self.shop(args, line)?,
            "shop-scales" => self.shop_scales(args, line)?,
            // Its notes shown, played after them: learnt if right.
            "teach-song" if !self.monster => {
                arity(1..=1)?;
                let (song, flag) = self.song(&args[0], Does::Sets)?;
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
            "ask" => self.ask(args, line)?,
            "errand" | "goal" if !self.monster => self.errand(head, args, line)?,
            "done" if !self.monster => {
                arity(1..=1)?;
                let done = self.wants(Name::Done(symbol(&args[0])?.to_owned()));
                self.ops.push(Op::Done(done));
            }
            "code" => self.code(args, line)?,
            "hint" => {
                return Err(format!(
                    "line {line}: (hint …) goes right after the text that tells it"
                ));
            }
            "ask-money" | "ask-item" => self.ask_amount(head == "ask-item", args, line)?,
            "do" => {
                self.run(args)?;
            }
            "loop" => {
                let (top, end) = (self.label(), self.label());
                self.place(top);
                self.loops.push((end, self.locked));
                self.run(args)?;
                self.loops.pop();
                self.ops.push(Op::Jump(top));
                self.place(end);
            }
            // A look each tick; the first a tick on, once what's just been
            // set off is under way.
            "until" => {
                arity(1..=1)?;
                if self.section == "start" {
                    self.polled(&args[0]);
                }
                let (top, end) = (self.label(), self.label());
                self.place(top);
                self.ops.push(Op::Wait(1));
                self.cond(&args[0], true, end)?;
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
                let Some(&(end, locked)) = self.loops.last() else {
                    return Err(format!("line {line}: break outside a loop"));
                };
                // Out of what's locked in the loop, too.
                if self.locked && !locked {
                    self.ops.push(Op::Unlock);
                }
                self.ops.push(Op::Jump(end));
            }
            "if" => {
                arity(2..=3)?;
                if self.section == "start" && !self.loops.is_empty() {
                    self.polled(&args[0]);
                }
                let otherwise = self.label();
                self.cond(&args[0], false, otherwise)?;
                self.run(&args[1..2])?;
                if args.len() > 2 {
                    let end = self.label();
                    self.ops.push(Op::Jump(end));
                    self.place(otherwise);
                    self.run(&args[2..])?;
                    self.place(end);
                } else {
                    self.place(otherwise);
                }
            }
            // Set first, so nothing in it, not an (end) either, leaves it
            // to be done again; nobody walks away in the middle: as `(unless
            // flag (set flag) (lock) …)`.
            "once" if !self.monster => {
                arity(2..=usize::MAX)?;
                let end = self.label();
                self.cond(&args[0], true, end)?;
                let set = self.turned(&args[0], true)?;
                self.ops.push(set);
                let locked = self.locked;
                self.lock(false);
                self.commands(&args[1..])?;
                self.unlock_to(locked);
                self.place(end);
            }
            "when" | "unless" => {
                arity(1..=usize::MAX)?;
                if self.section == "start" && !self.loops.is_empty() {
                    self.polled(&args[0]);
                }
                let end = self.label();
                self.cond(&args[0], head == "unless", end)?;
                self.run(&args[1..])?;
                self.place(end);
            }
            _ => return Err(format!("line {line}: unknown command {head}")),
        }
        self.alone(expr);
        Ok(())
    }

    /// `(lock)`, until the end of the block it's in; nothing where it's
    /// locked already.
    fn lock(&mut self, skippable: bool) {
        if !self.locked {
            self.ops.push(Op::Lock(skippable));
        }
        self.locked = true;
    }

    /// The end of a block: as `locked` as it was before it.
    fn unlock_to(&mut self, locked: bool) {
        if self.locked && !locked {
            self.ops.push(Op::Unlock);
        }
        self.locked = locked;
    }

    /// A block: commands one after another, what's locked in it unlocked at
    /// its end.
    fn run(&mut self, body: &[Expr]) -> Result<(), String> {
        let locked = self.locked;
        self.commands(body)?;
        self.unlock_to(locked);
        Ok(())
    }

    /// Commands one after another.
    fn commands(&mut self, body: &[Expr]) -> Result<(), String> {
        for (i, stmt) in body.iter().enumerate() {
            match form(stmt) {
                // About what's just before it: nothing of its own.
                Ok(("hint", args, line)) if i > 0 => self.hint(args, line)?,
                _ => self.stmt(stmt)?,
            }
            self.torn(&body[..=i]);
        }
        self.never_runs(body);
        Ok(())
    }

    /// `(cards who (deck card…) (skill n [most]) (level n) friendly open
    /// sudden-death)`.
    fn cards(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        arity("cards", args, line, 2..=7)?;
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
                                return Err(format!("line {}: unknown card {name}", card.pos()));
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
                    Some((head, [n])) if symbol(head) == Ok("level") => {
                        rules.level = int(n, 0..=3)? as u8;
                    }
                    _ => {
                        return Err(format!(
                            "line {line}: expected (deck …), (skill n [most]) or (level n)"
                        ));
                    }
                },
                other => {
                    return Err(format!(
                        "line {}: expected (deck …), (skill n), (level n), friendly, open \
                         or sudden-death",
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
        Ok(())
    }

    /// `(dice (each n) (lesson flag) (level (bluff n) (trust n) (call n) (sweat n))
    /// …)`: a level's numbers in any order, 0 left out. With a lesson, two
    /// ways: a game that begins with it, setting the flag, or one without.
    fn dice(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let (mut levels, mut lesson, mut each) = (Vec::new(), None, MOST_DICE);
        for arg in args {
            match arg {
                Expr::List(parts, _) if parts.len() == 2 && symbol(&parts[0]) == Ok("lesson") => {
                    lesson = Some(&parts[1]);
                }
                Expr::List(parts, _) if parts.len() == 2 && symbol(&parts[0]) == Ok("each") => {
                    each = int(&parts[1], 1..=i64::from(MOST_DICE))? as u8;
                }
                Expr::List(parts, _) if parts.first().map(symbol) == Some(Ok("level")) => {
                    let mut level = DiceLevel::default();
                    for part in &parts[1..] {
                        let (name, n) = match part {
                            Expr::List(pair, _) if pair.len() == 2 => (symbol(&pair[0])?, &pair[1]),
                            _ => ("", part),
                        };
                        let place = match name {
                            "bluff" => &mut level.bluff,
                            "trust" => &mut level.trust,
                            "call" => &mut level.call,
                            "sweat" => &mut level.sweat,
                            _ => {
                                return Err(format!(
                                    "line {}: expected (bluff n), (trust n), (call n) or (sweat n)",
                                    part.pos()
                                ));
                            }
                        };
                        *place = int(n, 0..=100)? as u8;
                    }
                    levels.push(level);
                }
                other => {
                    let at = other.pos();
                    return Err(format!(
                        "line {at}: expected (level …), (each n) or (lesson flag)"
                    ));
                }
            }
        }
        if levels.is_empty() {
            return Err(format!("line {line}: (dice …) needs a (level …)"));
        }
        let levels = keep_all(levels);
        let game = |lesson| Op::Dice {
            levels,
            each,
            lesson,
        };
        let (taught, end) = (self.label(), self.label());
        if let Some(flag) = lesson {
            self.cond(flag, true, taught)?;
            let set = self.turned(flag, true)?;
            self.ops.extend([set, game(true), Op::Jump(end)]);
        }
        self.place(taught);
        self.ops.push(game(false));
        self.place(end);
        Ok(())
    }

    /// `(shop item… (item price)…)`: each at its own price, or at this one,
    /// even one with none, or one no shop would sell: it's meant, then.
    fn shop(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let (off, args) = self.off(args)?;
        // `(some n item …)` at the end: so many of these, others each day.
        let (some, listed) = match args.split_last() {
            Some((last, listed)) if matches!(form(last), Ok(("some", ..))) => (Some(last), listed),
            _ => (None, args),
        };
        let mut wares = Vec::new();
        for ware in listed {
            wares.push(self.priced(ware)?);
        }
        let Some(some) = some else {
            arity("shop", args, line, 1..=MAX_WARES)?;
            self.sold_once(&wares, args)?;
            self.ops.push(Op::Shop(keep_all(wares), off));
            return Ok(());
        };
        let (_, parts, at) = form(some)?;
        let [n, more @ ..] = parts else {
            return Err(format!("line {at}: expected (some n item …)"));
        };
        let n = int(n, 1..=MAX_WARES as i64)? as usize;
        if more.len() <= n {
            return Err(format!("line {at}: {n} of {} is all of them", more.len()));
        }
        if more.len() > MAX_SOME || wares.len() + n > MAX_WARES {
            return Err(format!(
                "line {at}: {MAX_WARES} sold at once at most, out of {MAX_SOME}"
            ));
        }
        let mut of = Vec::new();
        for ware in more {
            of.push(self.priced(ware)?);
        }
        let all: Vec<Expr> = listed.iter().chain(more).cloned().collect();
        self.sold_once(&[&wares[..], &of].concat(), &all)?;
        self.ops.push(Op::ShopSome {
            wares: keep_all(wares),
            some: n as u8,
            of: keep_all(of),
            off,
        });
        Ok(())
    }

    /// A shop's ware and what's asked for it: an item at its own price, or
    /// `(item price)` at this one, even one with none.
    fn priced(&self, ware: &Expr) -> Result<(u16, u16), String> {
        if let Expr::List(parts, line) = ware {
            let [item, price] = parts.as_slice() else {
                return Err(format!("line {line}: expected item or (item price)"));
            };
            return Ok((self.item(item)?, int(price, 1..=9999)? as u16));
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
        Ok((item, price))
    }

    /// A shop's `(off n)` before its wares, how many in a hundred its prices
    /// are down, 0 without one; and the wares.
    fn off<'e>(&mut self, args: &'e [Expr]) -> Result<(Num, &'e [Expr]), String> {
        if let Some((Expr::List(parts, _), wares)) = args.split_first()
            && let [head, n] = parts.as_slice()
            && symbol(head) == Ok("off")
        {
            if let Expr::Int(..) = n {
                int(n, 1..=99)?;
            }
            return Ok((self.num(n)?, wares));
        }
        Ok((Num::Int(0), args))
    }

    /// That a shop, of `wares` as in `args`, lists each once.
    fn sold_once(&self, wares: &[(u16, u16)], args: &[Expr]) -> Result<(), String> {
        for (n, (item, _)) in wares.iter().enumerate() {
            if wares[..n].iter().any(|(other, _)| other == item) {
                let id = &self.items[usize::from(*item)].id;
                return Err(format!(
                    "line {}: {id} is sold there already",
                    args[n].pos()
                ));
            }
        }
        Ok(())
    }

    /// `(shop-scales (item price)…)`.
    fn shop_scales(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let (off, args) = self.off(args)?;
        arity("shop-scales", args, line, 1..=MAX_WARES)?;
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
        self.sold_once(&wares, args)?;
        self.ops.push(Op::ScaleShop(keep_all(wares), off));
        Ok(())
    }

    /// `(errand id "Title" item "Text.")`, or the main goal, `(goal "Title"
    /// "Text.")`: in the journal.
    fn errand(&mut self, head: &str, args: &[Expr], line: Pos) -> Result<(), String> {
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
        if wrapped(text, PAGE_COLUMNS) > ERRAND_LINES {
            return Err(format!(
                "line {at}: more than {ERRAND_LINES} lines of {PAGE_COLUMNS} letters"
            ));
        }
        let errand = self.wants(Name::Errand(Errand {
            id: id.to_owned(),
            title: name.to_owned(),
            item,
            text: text.to_owned(),
        }));
        self.ops.push(Op::Errand(errand));
        Ok(())
    }

    /// What sets the flag or name `expr`, or clears it: one that holds
    /// something holds 1 then, or nothing.
    fn turned(&mut self, expr: &Expr, set: bool) -> Result<Op, String> {
        let (name, at) = (symbol(expr)?, expr.pos());
        let does = if set { Does::Sets } else { Does::Names };
        if (!set || name.starts_with(SELF) && self.flags.holds(name) != Some(Held::Item))
            && let Some(held) = self.holding(expr)?
        {
            self.used(name, at, does);
            return Ok(Op::Hold(held, Num::Int(set.into())));
        }
        let flag = self.flag(expr)?;
        match flag {
            Flag::Own(own) if set => self.own_flag(expr, own, true),
            Flag::Own(_) => {}
            Flag::Global(_) => self.used(name, at, does),
        }
        Ok(match flag {
            Flag::Global(flag) if set => Op::Set(flag),
            Flag::Global(flag) => Op::Clear(flag),
            Flag::Own(flag) if set => Op::SetSelf(flag),
            Flag::Own(flag) => Op::ClearSelf(flag),
        })
    }

    /// The flag `expr` names: a global one, or in a monster's script, one
    /// of its own, `self:name`, and only that, as battles don't see the
    /// others.
    fn flag(&mut self, expr: &Expr) -> Result<Flag, String> {
        let name = symbol(expr)?;
        let line = expr.pos();
        if let Some(held) = self.flags.holds(name) {
            return Err(format!(
                "line {line}: {name} holds {held}, it isn't set or not"
            ));
        }
        if name.starts_with(SPOT) {
            return Err(format!(
                "line {line}: {name} holds a place: (set {name} map point), (warp {name} map point)"
            ));
        }
        match (name.strip_prefix("self:"), self.monster) {
            (None, false) => Ok(Flag::Global(self.flags.id(name))),
            (Some(_), false) => Err(format!("line {line}: {name} holds something, it's no flag")),
            (None, true) => Err(format!(
                "line {line}: {name}: a monster's flags are its own, self:{name}"
            )),
            (Some(_), true) => {
                let own = &mut self.flags.own;
                let n = match own.iter().position(|f| f == name) {
                    Some(n) => n,
                    None => {
                        own.push(name.to_owned());
                        own.len() - 1
                    }
                };
                if n >= MAX_SELF_FLAGS {
                    return Err(format!(
                        "line {line}: more than {MAX_SELF_FLAGS} self: flags among all monsters"
                    ));
                }
                Ok(Flag::Own(n as u8))
            }
        }
    }

    /// A number: `5`, `here:bid`, `(money)`, `(offered-amount)`,
    /// `(dice-level)`, `(count item)`, `(get item property)`, or `+`, `-`, `*` or `/` of two or more of
    /// them, from the left: `(- (money) 5)`. In a monster's script, `(turn)`
    /// and no money or items.
    fn num(&mut self, expr: &Expr) -> Result<Num, String> {
        match expr {
            Expr::Int(..) => return Ok(Num::Int(int(expr, 0..=i64::from(u32::MAX))? as u32)),
            Expr::Symbol(name, at) if may_hold(name) => {
                self.used(name, *at, Does::Asks);
                return Ok(Num::Held(self.held(name, Held::Number, *at)?));
            }
            _ => {}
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
            ("day", [], _) if !self.monster => Ok(Num::Day),
            ("damage", [], _) if self.monster => Ok(Num::Damage),
            ("damage", [], line) => Err(format!("line {line}: (damage) is a monster's")),
            (
                head @ ("money" | "offered-amount" | "dice-level" | "count" | "grade" | "get"),
                _,
                line,
            ) if self.monster => Err(format!("line {line}: battles don't see ({head} …)")),
            ("turn", [], line) => Err(format!("line {line}: (turn) is a monster's")),
            ("money", [], _) => Ok(Num::Money),
            ("offered-amount", [], _) => Ok(Num::Offered),
            ("dice-level", [], _) => Ok(Num::DiceLevel),
            ("grade", [], _) => Ok(Num::Grade),
            ("count", [item], _) => Ok(Num::Count(self.item(item)?)),
            ("get", [item, of, default @ ..], line) if default.len() < 2 => {
                let default = default.first().map(|n| int(n, 0..=9999));
                let default = default.transpose()?.unwrap_or(0) as u32;
                let item = self.thing(item)?;
                let property = match symbol(of)? {
                    "price" => Property::Price,
                    "yield" => Property::Yield,
                    GROWS => return Err(format!("line {line}: (get item {GROWS}) is an item")),
                    other => {
                        let known = crate::PROPERTIES.map(|(name, _)| name).join(", ");
                        let at = of.pos();
                        return Err(format!("line {at}: no property {other} ({known})"));
                    }
                };
                Ok(match item {
                    Thing::Item(item) => {
                        let item = &self.items[usize::from(item)];
                        let number = match property {
                            Property::Price => item.price.map(u32::from),
                            Property::Yield => item.yields.map(u32::from),
                        };
                        Num::Int(number.unwrap_or(default))
                    }
                    item => Num::Of(property, item, default),
                })
            }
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
                "line {line}: expected a number, a here: name holding one, (money), \
                 (offered-amount), (dice-level), (count item), (get item property), (grade), or \
                 (+ a b), (- a b), (* a b), (/ a b) or (% a b)"
            )),
        }
    }

    /// Emits jumps to `target`, taken when `cond` evaluates to `when`.
    /// Song `id`, by its place in `songs.lisp`, and its flag, set once it's
    /// taught: what's done with that.
    fn song(&mut self, id: &Expr, does: Does) -> Result<(u16, u16), String> {
        let name = symbol(id)?;
        let Some(song) = self.songs.iter().position(|s| s.id == name) else {
            return Err(format!("line {}: no song {name}", id.pos()));
        };
        let flag = format!("{SONG_FLAG}{name}");
        self.used(&flag, id.pos(), does);
        Ok((song as u16, self.flags.id(&flag)))
    }

    fn cond(&mut self, cond: &Expr, when: bool, target: u16) -> Result<(), String> {
        if let Expr::Symbol(name, at) = cond {
            // Whether it holds anything.
            if let Some(held) = self.holding(cond)? {
                self.used(name, *at, Does::Asks);
                self.ops.push(Op::JumpIfCompare {
                    left: Num::Held(held),
                    cmp: Cmp::Gt,
                    right: Num::Int(0),
                    value: when,
                    target,
                });
                return Ok(());
            }
            let flag = self.flag(cond)?;
            match flag {
                Flag::Own(own) => self.own_flag(cond, own, false),
                Flag::Global(_) => self.used(symbol(cond)?, cond.pos(), Does::Asks),
            }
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
            // One of a kind: any of those.
            ("has", [of]) if kind(of).is_some() => {
                let word = |word: &str| Expr::Symbol(word.into(), line);
                let one = |n| {
                    let id = word(&self.items[usize::from(n)].id);
                    Expr::List(vec![word(head), id], line)
                };
                let any = self.items_of(of)?.into_iter().map(one);
                let any = [word("or")].into_iter().chain(any).collect();
                self.cond(&Expr::List(any, line), when, target)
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
            // A point of its own, still there.
            ("point", [id]) if self.monster => {
                let monster = self.monster_kind(id)?;
                self.ops.push(Op::JumpIfPoint {
                    monster,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("knows-song", [song]) if !self.monster => {
                let (_, flag) = self.song(song, Does::Asks)?;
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
            ("over", [event]) if !self.monster => {
                let event = keep(symbol(event)?);
                self.awaited.push((event, line));
                self.ops.push(Op::JumpIfOver {
                    event,
                    value: when,
                    target,
                });
                Ok(())
            }
            ("calm", []) if !self.monster => {
                self.ops.push(Op::JumpIfCalm {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("quiet", []) if !self.monster => {
                self.ops.push(Op::JumpIfQuiet {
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
            // Any skill: what isn't cast here may be of use elsewhere.
            ("can-cast", [skill]) => {
                let id = symbol(skill)?;
                let Some(n) = self.skills.iter().position(|s| s.id == id) else {
                    return Err(format!("line {}: no skill {id}", skill.pos()));
                };
                self.ops.push(Op::JumpIfCanCast {
                    spell: n as u16,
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
            ("freed-cards", []) => {
                self.ops.push(Op::JumpIfFreed {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("caught", [item]) => {
                let item = self.item(item)?;
                self.ops.push(Op::JumpIfCaught {
                    item,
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
            ("won" | "lost", []) => {
                let now = if head == "won" { "success" } else { "failure" };
                Err(format!("line {line}: ({head}) is now ({now})"))
            }
            ("success", []) => {
                self.done_here(cond, None);
                self.ops.push(Op::JumpIfWon {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("failure", []) => {
                self.done_here(cond, None);
                self.ops.push(Op::JumpIfLost {
                    value: when,
                    target,
                });
                Ok(())
            }
            ("picked", [item]) => {
                let item = self.item(item)?;
                self.done_here(cond, Some(item));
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
                "line {line}: expected a flag, (has …), (in-party …), (picked …), (success), (party-full), (chance n), for monsters (alone), (alone n), (hp-below n) and (point id), (not …), (and …) or (or …)"
            )),
        }
    }
}
