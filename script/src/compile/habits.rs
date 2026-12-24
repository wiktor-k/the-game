//! What the compiler warns of: scripts that compile, but do less than
//! meant, or something else, see [`Script::warnings`](crate::Script).

use std::collections::BTreeSet;

use defs::{CHOICE_COLUMNS, Num, Op, left_alone};

use super::{Compiler, keep};
use crate::{
    ops::{TOMORROW, Warning},
    read::{Expr, Pos, ascii, form, string},
};

/// What takes time, or waits for the player: a loop needs one of them.
const PAUSES: &[&str] = &[
    "wait",
    "until",
    "walk",
    "run",
    "wander",
    "doze",
    "eat",
    "dance",
    "chat",
    "say",
    "think",
    "page",
    "ask",
    "code",
    "simon",
    "pick-item",
    "take-spell",
    "give-cards",
    "shop",
    "shop-scales",
    "refine",
    "cards",
    "fight",
    "teach-song",
    "sleep",
    "save",
    "lead",
    "spark",
    "fade",
];

/// What a choice that only backs out doesn't do.
const DOES: &[&str] = &[
    "take",
    "take-money",
    "fight",
    "cards",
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
    fn warn(&mut self, at: Pos, code: &'static str, doubt: Option<Doubt>, what: &str) {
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

    /// Text for a text box, with a warning if it leaves a word or two alone
    /// in the last one.
    pub(super) fn boxed(&mut self, expr: &Expr) -> Result<&'static str, String> {
        let text = keep(ascii(string(expr)?, expr.pos())?);
        if let Some(alone) = left_alone(text) {
            let alone = alone.trim_matches('"');
            let what = format!("\"{alone}\" is left alone in a text box: make the text shorter");
            self.warn(expr.pos(), "left-alone", None, &what);
        }
        Ok(text)
    }

    /// A question's choices, their texts and what they do: one that doesn't
    /// fit, and a last one, which B picks to back out, that does something.
    pub(super) fn choices(&mut self, choices: &[(&'static str, Pos, &[Expr])]) {
        for &(text, line, _) in choices {
            if text.len() > CHOICE_COLUMNS {
                let what = format!(
                    "\"{text}\" is cut off: a choice shows {CHOICE_COLUMNS} letters, this is {}",
                    text.len()
                );
                self.warn(line, "cut-off", None, &what);
            }
        }
        if let Some(&(text, line, body)) = choices.last()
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
        if self.props.iter().any(|(name, _)| name == property) {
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

    /// Looks at commands one after another, `body`: what comes after one
    /// the script, or the loop, ends at never runs.
    pub(super) fn never_runs(&mut self, body: &[Expr]) {
        let end = |e: &Expr| matches!(head(e), "end" | "break" | "warp");
        if let Some(at) = body.iter().position(end)
            && let Some(next) = body.get(at + 1)
        {
            let what = format!("never runs: {} ends it before", body[at]);
            self.warn(next.pos(), "never-runs", None, &what);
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
            _ => {}
        }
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
        let given = |e: &Expr| matches!(head(e), "give" | "give-money");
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
                 say it first, then both",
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
                     first, then both",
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
                _ => false,
            }),
            Doubt::Gold => any(
                &|op| matches!(op, Op::JumpIfCompare { left, right, .. } if asks_gold(left) || asks_gold(right)),
            ),
            Doubt::Polled(flag) => any(&|op| matches!(op, Op::Set(f) | Op::Clear(f) if f == flag)),
            Doubt::Named(name) => self.sources.contains(name),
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
