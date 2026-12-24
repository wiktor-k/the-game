//! What the compiler warns of: scripts that compile, but show or do less
//! than meant, see [`Script::warnings`].

use defs::{Op, left_alone};

use super::{Compiler, keep};
use crate::{
    ops::TOMORROW,
    read::{Expr, Pos, ascii, form, string},
};

impl Compiler<'_> {
    fn warn(&mut self, line: Pos, what: &str) {
        let warning = format!("line {line}: {what}");
        // Once, if it's written out more than once, as in (each-row …).
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// Text for a text box, with a warning if it leaves a word or two alone
    /// in the last one.
    pub(super) fn boxed(&mut self, expr: &Expr) -> Result<&'static str, String> {
        let text = keep(ascii(string(expr)?, expr.pos())?);
        if let Some(alone) = left_alone(text) {
            let alone = alone.trim_matches('"');
            let what = format!("\"{alone}\" is left alone in a text box: make the text shorter");
            self.warn(expr.pos(), &what);
        }
        Ok(text)
    }

    /// Warns of a start section, `body`, just compiled, that only hides on a
    /// flag: the object's `unless` or `when` does, whenever the flag
    /// changes. Taken back if need be, see [`Compiler::scene_zones`].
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
            "give the object the property {property}, {flag}, instead: it works at any time, not only \
             as the map's entered"
        );
        self.warn(line, &what);
        let hide = self.ops.iter().rposition(|op| *op == Op::Hide);
        self.start_hides = hide.map(|hide| StartHides {
            warning: self.warnings.len() - 1,
            flag: self.flags.id(flag),
            hide,
        });
    }

    /// Takes that warning back if a section hides the NPC before the flag's
    /// set, like a scene's zone: `unless` would show it again.
    pub(super) fn scene_zones(&mut self) {
        let Some(start) = &self.start_hides else {
            return;
        };
        let (mut set, mut early) = (false, false);
        for (at, op) in self.ops.iter().enumerate() {
            match op {
                Op::End => set = false,
                Op::Set(flag) if *flag == start.flag => set = true,
                Op::Hide | Op::Vanish if !set && at != start.hide => early = true,
                _ => {}
            }
        }
        if early {
            self.warnings.remove(start.warning);
        }
    }

    /// Warns if the last of `done`, commands one after another, sets a flag
    /// only after something's said, and something given before that:
    /// walking away from the text ends the section, so the flag that keeps
    /// it from being given again isn't set. Not if the player can't leave.
    pub(super) fn set_late(&mut self, done: &[Expr]) {
        let head = |expr| form(expr).map_or("", |(head, ..)| head);
        let given = |expr| matches!(head(expr), "give" | "give-money");
        let Some(from) = done.iter().position(given) else {
            return;
        };
        let after = &done[from..];
        if self.monster || !after.iter().any(|e| matches!(head(e), "say" | "ask")) {
            return;
        }
        let Some(Ok((head @ ("set" | "tomorrow"), [Expr::Symbol(name, _)], line))) =
            done.last().map(form)
        else {
            return;
        };
        let flag = match head {
            "set" => self.flags.id(name),
            _ => self.flags.id(&format!("{TOMORROW}{name}")),
        };
        // Asked about in the script, so it's what this hangs on.
        let asked = |op: &Op| matches!(op, Op::JumpIf { flag: f, .. } if *f == flag);
        let mut section = (self.ops.iter().rev()).take_while(|op| **op != Op::End);
        if self.ops.iter().any(asked) && !section.any(|op| *op == Op::Lock) {
            let what = format!(
                "({head} {name}) comes after text: walk away from that, and what's given can be \
                 got again; set it right after giving"
            );
            self.warn(line, &what);
        }
    }
}

/// A start section that only hides its NPC on a flag, and was warned of.
pub(super) struct StartHides {
    /// Which of the warnings.
    warning: usize,
    flag: u16,
    /// Its `(hide)`, by op.
    hide: usize,
}
