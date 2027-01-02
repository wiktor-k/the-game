//! What the compiler warns of: scripts that compile, but do less than
//! meant, or something else, see [`Script::warnings`](crate::Script).

use std::collections::BTreeSet;

use defs::{
    ASK_LINES, CHOICE_COLUMNS, HIGHLIGHT, Kind, Num, Op, PAGE_COLUMNS, columns, left_alone, lines,
};

use super::{Compiler, keep};
use crate::{
    ops::{TOMORROW, Warning},
    read::{Expr, Pos, form, pictured, string, symbol},
};

/// The codes of a monster's own flag that's asked about and never set, which
/// is an error in the end, and of one that's set and never asked about.
pub const UNSET: &str = "unset";
pub const UNREAD: &str = "unread";

/// What takes time, or waits for the player: a loop needs one of them.
const PAUSES: &[&str] = &[
    "wait",
    "until",
    "walk",
    "run",
    "walk-to",
    "run-to",
    "hop",
    "wander",
    "doze",
    "eat",
    "dance",
    "chat",
    "say",
    "describe",
    "think",
    "page",
    "ask",
    "code",
    "ask-money",
    "ask-item",
    "simon",
    "pick-item",
    "take-spell",
    "choose-party",
    "give-cards",
    "teach-monsters",
    "steals",
    "shop",
    "shop-scales",
    "refine",
    "identify",
    "forge",
    "cook",
    "cook-book",
    "cards",
    "dice",
    "fight",
    "teach-song",
    "sleep",
    "save",
    "lead",
    "spark",
    "fade",
];

/// What gets the player out of a question asked in a loop.
const LEAVES: &[&str] = &["break", "end", "warp", "wake"];

/// What a choice that only backs out doesn't do.
const DOES: &[&str] = &[
    "take",
    "take-money",
    "fight",
    "cards",
    "dice",
    "warp",
    "wake",
    "join",
    "leave",
    "sleep",
];

/// Whether a question's `choice`, `("Text" commands…)`, does nothing much: B
/// may pick it.
pub fn backs_out(choice: &Expr) -> bool {
    !has(choice, DOES)
}

/// What a monster's turn ends with, whatever happens. The rest of what it
/// does it may not: with nobody to heal, say.
const MOVES: &[&str] = &[
    "attack", "defend", "snatch", "become", "flee", "retreat", "pass",
];

/// Small words nobody writes twice on purpose.
const SMALL: &[&str] = &[
    "a", "an", "and", "at", "for", "from", "in", "is", "it", "my", "of", "on", "the", "to", "with",
    "you", "your",
];

/// `text` with one space between words, and one after a comma or the end of
/// a sentence, none around it, and no small word twice.
pub fn tidy(text: &str) -> String {
    let mut out = String::new();
    let letters: Vec<char> = text.trim_matches(' ').chars().collect();
    for (i, &c) in letters.iter().enumerate() {
        let (last, before) = (out.chars().last(), i.checked_sub(2).map(|i| letters[i]));
        let missing = match last {
            Some(',' | ';' | ':' | '!' | '?') => c.is_alphabetic(),
            // Not in "...you", "e.g." or "S.O.S".
            Some('.') => c.is_uppercase() && before.is_some_and(char::is_lowercase),
            _ => false,
        };
        if missing {
            out.push(' ');
        }
        if c != ' ' || last != Some(' ') {
            out.push(c);
        }
    }
    let words: Vec<&str> = out.split(' ').collect();
    let twice = |i: usize| {
        i > 0 && words[i].eq_ignore_ascii_case(words[i - 1]) && {
            let word = words[i].to_ascii_lowercase();
            SMALL.contains(&word.as_str())
        }
    };
    let kept = (0..words.len()).filter(|&i| !twice(i)).map(|i| words[i]);
    kept.collect::<Vec<_>>().join(" ")
}

/// A warning only the rest of the script can settle, and what takes it
/// back.
pub(super) enum Doubt {
    /// A start section that hides its NPC on this flag, its `(hide)` by op:
    /// another section hides it before the flag's set, like a scene's zone.
    Hides { flag: u16, hide: usize },
    /// A card given: the script asks for the Cards somewhere.
    Card,
    /// An item taken: it asks whether there's one.
    Take(u16),
    /// Gold taken: it asks how much there is.
    Gold,
    /// A flag asked about all the time: it's this script that sets it.
    Polled(u16),
    /// A `(const …)`: its name in braces is in a text.
    Named(String),
    /// The screen's darkened: something lights it, or leaves the map.
    Dark,
    /// A monster's own flag set: it's asked about.
    Asked(u8),
    /// A monster's own flag asked about: it's set.
    SetSelf(u8),
    /// It's asked how a fight or a game went: there's one.
    Fought,
    /// It's asked whether this was picked: it's offered.
    Picked(u16),
}

/// The command of `expr`, "" if it isn't one.
fn head(expr: &Expr) -> &str {
    form(expr).map_or("", |(head, ..)| head)
}

/// Whether `expr` has one of `commands` in it, anywhere.
fn has(expr: &Expr, commands: &[&str]) -> bool {
    let Expr::List(list, _) = expr else {
        return false;
    };
    commands.contains(&head(expr)) || list.iter().any(|e| has(e, commands))
}

impl Compiler<'_> {
    /// Warns of something at `at`, unless `doubt`, looked at in the end,
    /// takes it back; see [`Warning`] for the rest.
    pub(super) fn warn(&mut self, at: Pos, code: &'static str, doubt: Option<Doubt>, what: &str) {
        // Once, if it's written out more than once, as in (each-row …).
        if (self.warnings.iter()).any(|w| w.file.is_empty() && (w.at, w.code) == (at, code)) {
            return;
        }
        self.warnings.push(Warning {
            file: String::new(),
            at,
            code,
            what: what.to_owned(),
        });
        let number = self.warnings.len() - 1;
        self.doubts.extend(doubt.map(|doubt| (number, doubt)));
    }

    /// Text the player reads, not empty, with a warning if it isn't tidy.
    pub(super) fn text(&mut self, expr: &Expr) -> Result<&'static str, String> {
        let text = keep(pictured(string(expr)?, expr.pos())?);
        if text.trim().is_empty() {
            return Err(format!("line {}: an empty text", expr.pos()));
        }
        let tidied = tidy(text);
        if tidied != text {
            let what = format!("a space or a word too many, or a space missing: \"{tidied}\"");
            self.warn(expr.pos(), "untidy", None, &what);
        }
        Ok(text)
    }

    /// Text for a text box, with a warning if it leaves a word or two alone
    /// in the last one.
    pub(super) fn boxed(&mut self, expr: &Expr) -> Result<&'static str, String> {
        let text = self.text(expr)?;
        if let Some(alone) = left_alone(text) {
            let alone = alone.replace(HIGHLIGHT, "");
            let alone = alone.trim_matches('"');
            let what = format!("\"{alone}\" is left alone in a text box: make the text shorter");
            self.warn(expr.pos(), "left-alone", None, &what);
        }
        Ok(text)
    }

    /// A question's text; empty if it was all said before.
    pub(super) fn question(&mut self, expr: &Expr) -> Result<&'static str, String> {
        match string(expr)? {
            "" => Ok(""),
            _ => self.text(expr),
        }
    }

    /// Warns of a question that doesn't fit in its box with the `choices` at
    /// most there under it.
    pub(super) fn box_full(&mut self, question: &str, choices: usize, line: Pos) {
        let asked = lines(question, PAGE_COLUMNS).count();
        if asked + choices > ASK_LINES {
            let what = format!(
                "the question takes {asked} of its box's {ASK_LINES} lines, and its choices \
                 {choices}: ask shorter, or say some of it before"
            );
            self.warn(line, "box-full", None, &what);
        }
    }

    /// A question's choices, their texts and what they do, and the number of
    /// the guard on each: one that doesn't fit, one that's there twice, and
    /// a last one, which B picks to back out unless it `closes` the question
    /// itself, that does something.
    pub(super) fn choices(
        &mut self,
        choices: &[(&'static str, Pos, &[Expr])],
        guards: &[Option<usize>],
        closes: bool,
    ) {
        for (i, &(text, line, _)) in choices.iter().enumerate() {
            // Behind guards of their own, maybe only one at a time.
            let same = |j: usize| {
                choices[j].0 == text
                    && (guards[j] == guards[i] || guards[i].is_none() || guards[j].is_none())
            };
            if (0..i).any(same) {
                let what = format!("\"{text}\" is there already: nobody can tell them apart");
                self.warn(line, "same-choice", None, &what);
            }
            let long = columns(text);
            if long > CHOICE_COLUMNS {
                let what = format!(
                    "\"{text}\" is cut off: a choice shows {CHOICE_COLUMNS} letters, this is {long}"
                );
                self.warn(line, "cut-off", None, &what);
            }
        }
        if let Some(&(text, line, body)) = choices.last().filter(|_| !closes)
            && let Some(does) = body.iter().find(|e| has(e, DOES))
        {
            let what = format!(
                "B picks the last choice to back out, but \"{text}\" does something, {does}: put \
                 one that doesn't last"
            );
            self.warn(line, "last-choice", None, &what);
        }
    }

    /// Warns of a start section, `body`, just compiled, that only hides on a
    /// flag: the object's `unless` or `when` does, whenever the flag
    /// changes.
    pub(super) fn hides_at_start(&mut self, body: &[Expr], line: Pos) {
        let [only] = body else {
            return;
        };
        let Ok((head @ ("when" | "unless"), [Expr::Symbol(flag, _), hide], _)) = form(only) else {
            return;
        };
        if !matches!(form(hide), Ok(("hide", [], _))) {
            return;
        }
        let property = if head == "when" { "unless" } else { "when" };
        // There already, for another flag.
        if self.props().iter().any(|(name, _)| name == property) {
            return;
        }
        let what = format!(
            "give the object the property {property}, {flag}, instead: it works at any time, not \
             only as the map's entered"
        );
        let hide = self.ops.iter().rposition(|op| *op == Op::Hide);
        let doubt = hide.map(|hide| Doubt::Hides {
            flag: self.flags.id(flag),
            hide,
        });
        self.warn(line, "hides-at-start", doubt, &what);
    }

    /// Whether a monster's `(skill id)` always happens: help it may not,
    /// with nobody to help.
    fn always(&self, id: &Expr) -> bool {
        let skill = symbol(id)
            .ok()
            .and_then(|id| self.skills.iter().find(|s| s.id == id));
        let helps = |kind| {
            matches!(
                kind,
                Kind::Heal(_) | Kind::Boost(_) | Kind::Mirror(_) | Kind::Double { .. }
            )
        };
        skill.is_some_and(|s| !helps(s.kind))
    }

    /// Whether nothing after `expr`, a command, runs: the script, or the
    /// loop, ends at it, whichever way it goes, or it goes on for good.
    fn ends(&self, expr: &Expr) -> bool {
        let Ok((head, args, _)) = form(expr) else {
            return false;
        };
        match head {
            "end" | "break" | "warp" => true,
            "do" => args.iter().any(|e| self.ends(e)),
            "if" => args.len() == 3 && args[1..].iter().all(|e| self.ends(e)),
            "one-of" => args.iter().all(|e| self.ends(e)),
            "loop" => !has(expr, &["break"]),
            "skill" => self.monster && args.first().is_some_and(|id| self.always(id)),
            _ => self.monster && MOVES.contains(&head),
        }
    }

    /// Looks at commands one after another, `body`: what comes after one
    /// it ends at never runs.
    pub(super) fn never_runs(&mut self, body: &[Expr]) {
        if let Some(at) = body.iter().position(|e| self.ends(e))
            && let Some(next) = body.get(at + 1)
        {
            let what = match head(&body[at]) {
                "loop" => "never runs: the loop before has no (break)".to_owned(),
                head @ ("do" | "if" | "one-of") => {
                    format!("never runs: the ({head} …) ends it before, whichever way it goes")
                }
                _ => format!("never runs: {} ends it before", body[at]),
            };
            self.warn(next.pos(), "never-runs", None, &what);
        }
    }

    /// A section, `body`: warned of if there's nothing in it.
    pub(super) fn filled(&mut self, body: &[Expr], line: Pos) {
        if body.is_empty() {
            self.warn(line, "empty", None, "nothing in it: it does nothing");
        }
    }

    /// Looks at one command, just compiled.
    pub(super) fn alone(&mut self, expr: &Expr) {
        let Ok((head, args, line)) = form(expr) else {
            return;
        };
        match (head, args) {
            ("take", [Expr::Symbol(id, _), ..]) => {
                if let Some(item) = self.items.iter().position(|item| item.id == *id) {
                    let what = format!("takes nothing if there's no {id}: ask (has {id}) before");
                    self.warn(line, "unasked", Some(Doubt::Take(item as u16)), &what);
                }
            }
            ("take-money", _) => {
                let what = "takes less if there isn't enough: ask (>= (money) …) before";
                self.warn(line, "unasked", Some(Doubt::Gold), what);
            }
            ("give", _) => {
                let id = |e: &Expr| match e {
                    Expr::List(pair, _) => pair.first().cloned(),
                    _ => Some(e.clone()),
                };
                let card = (args.iter().filter_map(id)).find(|id| self.card(id).is_some());
                // An event's sender may have asked.
                if let Some(card) = card.filter(|_| self.section != "event") {
                    let what = format!(
                        "{card} is lost on a player without the Cards: ask (has card-case) before"
                    );
                    self.warn(line, "no-cards", Some(Doubt::Card), &what);
                }
            }
            ("loop", _) if !has(expr, PAUSES) => {
                let what = "runs all the time: a loop needs a (wait …), or something that takes \
                            time";
                self.warn(line, "no-pause", None, what);
            }
            ("loop", _) if has(expr, &["ask"]) && !has(expr, LEAVES) => {
                let what = "asks again and again: a choice needs a (break)";
                self.warn(line, "no-way-out", None, what);
            }
            ("when" | "unless", [_]) | ("do", []) => self.filled(&[], line),
            ("if", [_, one, other]) if one.to_string() == other.to_string() => {
                let what = format!("does the same either way, {one}");
                self.warn(line, "sure", None, &what);
            }
            ("one-of", [only]) => {
                let what = format!("only one to pick from, {only}");
                self.warn(line, "sure", None, &what);
            }
            // Lit again by whoever triggered it, maybe.
            ("fade" | "darken", [light])
                if !matches!(light, Expr::Int(8, _))
                    && symbol(light) != Ok("in")
                    && self.section != "event" =>
            {
                let what = "the screen stays dark: (fade in) after it";
                self.warn(line, "stays-dark", Some(Doubt::Dark), what);
            }
            _ => {}
        }
        self.conditions(expr, &Vec::new());
    }

    /// Warns of a monster's own flag, `name`, `set` or asked about, unless
    /// it's the other somewhere too: see [`UNSET`].
    pub(super) fn own_flag(&mut self, name: &Expr, flag: u8, set: bool) {
        let (code, doubt, what) = match set {
            true => (
                UNREAD,
                Doubt::Asked(flag),
                "is set, and nothing asks about it",
            ),
            false => (UNSET, Doubt::SetSelf(flag), "is never set"),
        };
        let what = format!("{name} {what}");
        self.warn(name.pos(), code, Some(doubt), &what);
    }

    /// Warns of a question about something this script does, unless it does
    /// it: a fight, for `(success)`, or `item` offered, for `(picked item)`.
    pub(super) fn done_here(&mut self, cond: &Expr, item: Option<u16>) {
        let (doubt, what) = match item {
            Some(item) => (Doubt::Picked(item), "no (pick-item …) here offers it"),
            None => (
                Doubt::Fought,
                "no (fight …), (cards …), (dice …), (simon …) or (steals …) in this script",
            ),
        };
        let what = format!("{cond} never holds: {what}");
        self.warn(cond.pos(), "sure", Some(doubt), &what);
    }

    /// Warns if text before the last of `done`, commands one after another,
    /// tears apart what belongs together: walking
    /// away from a text ends the section. A thing taken or a flag set, then
    /// text, then what's given for it, which never comes; or something given,
    /// then text, then the flag that keeps it from being given again. Not if
    /// the player can't leave.
    pub(super) fn torn(&mut self, done: &[Expr]) {
        let Some((last, before)) = done.split_last() else {
            return;
        };
        let given = |e: &Expr| matches!(head(e), "give" | "give-unknown" | "give-money");
        let paid = |e: &Expr| matches!(head(e), "take" | "take-money" | "set" | "tomorrow");
        let (gives, sets) = (given(last), matches!(head(last), "set" | "tomorrow"));
        let first = match (gives, sets) {
            (true, _) => before.iter().position(paid),
            (_, true) => before.iter().position(given),
            _ => None,
        };
        let Some(first) = first else {
            return;
        };
        if self.locked || !before[first..].iter().any(|e| has(e, &["say", "ask"])) {
            return;
        }
        if gives {
            let what = format!(
                "walk away from the text before {last}, and it never comes, though {} is done: \
                 say it first, then both, or do it all in a (once …)",
                before[first]
            );
            self.warn(last.pos(), "torn", None, &what);
        } else if let Ok((head, [Expr::Symbol(name, _)], line)) = form(last) {
            let flag = match head {
                "tomorrow" => self.flags.id(&format!("{TOMORROW}{name}")),
                _ => self.flags.id(name),
            };
            // Asked about in the script, so it's what this hangs on.
            let asked = |op: &Op| matches!(op, Op::JumpIf { flag: f, .. } if *f == flag);
            if self.ops.iter().any(asked) {
                let what = format!(
                    "walk away from the text before {last}, and {} can be got again: say it \
                     first, then both, or do it all in a (once …)",
                    before[first]
                );
                self.warn(line, "torn", None, &what);
            }
        }
    }

    /// Warns of a flag in `condition` asked about all the time, in a loop at
    /// the start, that something else sets: an event says so at once.
    pub(super) fn polled(&mut self, condition: &Expr) {
        match condition {
            Expr::Symbol(name, line) if name != "raining" => {
                let what = format!(
                    "{name} is asked about all the time: whoever sets it can (trigger …) an \
                     event, for an (on event …) here"
                );
                let flag = self.flags.id(name);
                self.warn(*line, "polled", Some(Doubt::Polled(flag)), &what);
            }
            Expr::List(list, _) if matches!(head(condition), "and" | "or" | "not") => {
                list[1..].iter().for_each(|e| self.polled(e));
            }
            _ => {}
        }
    }

    /// A `(const id "text")`: warned of if nothing names it.
    pub(super) fn named_somewhere(&mut self, expr: &Expr) {
        if let Ok((_, [Expr::Symbol(id, _), ..], line)) = form(expr) {
            let what = format!("no text here names {{{id}}}");
            let doubt = Doubt::Named(format!("{{{id}}}"));
            self.warn(line, "unnamed", Some(doubt), &what);
        }
    }

    /// A `(test …)`: warned of if it expects nothing.
    pub(super) fn expects(&mut self, expr: &Expr) {
        // Getting there is something to expect too.
        if !has(expr, &["expect", "shot", "walk-to", "exit"]) {
            let what = "a test that expects nothing: (expect …) what should have happened";
            self.warn(expr.pos(), "expects-nothing", None, what);
        }
    }

    /// The warnings left once the whole script is known.
    pub(super) fn settled(&mut self) -> Vec<Warning> {
        let ops = &self.ops;
        let any = |is: &dyn Fn(&Op) -> bool| ops.iter().any(is);
        let case = self.items.iter().position(|item| item.id == "card-case");
        let is_case = |item: u16| Some(usize::from(item)) == case;
        let back = |doubt: &Doubt| match doubt {
            Doubt::Hides { flag, hide } => hides_early(ops, *flag, *hide),
            Doubt::Card => any(&|op| match *op {
                Op::JumpIfCards { .. } | Op::JumpIfAllCards { .. } | Op::Cards { .. } => true,
                Op::JumpIfHas { item, .. } | Op::Give(item, _) => is_case(item),
                _ => false,
            }),
            Doubt::Take(taken) => any(&|op| match *op {
                Op::JumpIfHas { item, .. } | Op::JumpIfPicked { item, .. } | Op::Give(item, _) => {
                    item == *taken
                }
                Op::Use { items, .. } => items.contains(taken),
                // It's never more than there is.
                Op::AskAmount { amounts, .. } => amounts.item == Some(*taken),
                _ => false,
            }),
            Doubt::Gold => any(&|op| match op {
                Op::JumpIfCompare { left, right, .. } => asks_gold(left) || asks_gold(right),
                Op::AskAmount { amounts, .. } => amounts.item.is_none(),
                _ => false,
            }),
            Doubt::Polled(flag) => any(&|op| matches!(op, Op::Set(f) | Op::Clear(f) if f == flag)),
            Doubt::Named(name) => self.sources.contains(name),
            Doubt::Dark => any(&|op| {
                matches!(
                    op,
                    Op::Fade(8)
                        | Op::Warp(_)
                        | Op::WarpSpot { .. }
                        | Op::Wake
                        | Op::WakeAt(_)
                        | Op::Sleep
                        | Op::Trigger(_)
                )
            }),
            Doubt::Asked(own) => {
                any(&|op| matches!(op, Op::JumpIfSelf { flag, .. } if flag == own))
            }
            Doubt::SetSelf(own) => any(&|op| matches!(op, Op::SetSelf(flag) if flag == own)),
            Doubt::Fought => any(&|op| {
                matches!(
                    op,
                    Op::Fight { .. }
                        | Op::Cards { .. }
                        | Op::Dice { .. }
                        | Op::Simon { .. }
                        | Op::Steals { .. }
                )
            }),
            Doubt::Picked(item) => any(&|op| match op {
                Op::Use { items, pairs, .. } => {
                    items.contains(item) || pairs.iter().any(|(a, b)| a == item || b == item)
                }
                _ => false,
            }),
        };
        let wrong: BTreeSet<usize> = (self.doubts.iter())
            .filter(|(_, doubt)| back(doubt))
            .map(|&(warning, _)| warning)
            .collect();
        (self.warnings.iter().enumerate())
            .filter(|(n, _)| !wrong.contains(n))
            .map(|(_, warning)| warning.clone())
            .collect()
    }
}

/// Whether a section hides its NPC, not by the `(hide)` at `start`, before
/// `flag` is set there, like a scene's zone: `unless` would show it again.
fn hides_early(ops: &[Op], flag: u16, start: usize) -> bool {
    let mut set = false;
    ops.iter().enumerate().any(|(at, op)| {
        match op {
            Op::End => set = false,
            Op::Set(f) if *f == flag => set = true,
            _ => {}
        }
        matches!(op, Op::Hide | Op::Vanish) && !set && at != start
    })
}

/// Whether `n` has the player's gold in it.
fn asks_gold(n: &Num) -> bool {
    match n {
        Num::Money => true,
        Num::Calc(_, a, b) => asks_gold(a) || asks_gold(b),
        _ => false,
    }
}
