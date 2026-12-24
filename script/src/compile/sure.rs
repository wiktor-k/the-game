//! Conditions that come out the same whatever happens: a number that never
//! gets so high, or what's been asked just before.

use defs::Cmp;

use super::Compiler;
use crate::read::{Expr, form, symbol};

/// The parts of a condition that hold, or don't, by how they're written.
type Known = Vec<(String, bool)>;

/// Notes that `cond` holds, or doesn't, and the parts that follow from it.
fn assume(cond: &Expr, holds: bool, known: &mut Known) {
    match form(cond) {
        Ok(("not", [inner], _)) => assume(inner, !holds, known),
        Ok(("flag", [flag], _)) => assume(flag, holds, known),
        Ok(("and", parts, _)) if holds => parts.iter().for_each(|p| assume(p, true, known)),
        Ok(("or", parts, _)) if !holds => parts.iter().for_each(|p| assume(p, false, known)),
        // Another roll of the dice.
        _ if cond.to_string().contains("(chance ") => {}
        _ => known.push((cond.to_string(), holds)),
    }
}

impl Compiler<'_> {
    /// The least and the most the number `expr` comes to.
    fn reach(&self, expr: &Expr) -> (i64, i64) {
        const ANY: (i64, i64) = (0, i64::MAX);
        match (expr, form(expr)) {
            (&Expr::Int(n, _), _) => (n, n),
            (_, Ok(("count", [item], _))) => {
                let item = self.items.iter().find(|i| symbol(item) == Ok(&i.id));
                item.map_or(ANY, |item| (0, item.most.into()))
            }
            // D to S.
            (_, Ok(("grade", ..))) => (0, 4),
            (_, Ok(("turn", ..))) => (1, i64::MAX),
            _ => ANY,
        }
    }

    /// Whether `cond` holds for sure, or for sure doesn't, with what's
    /// `known`.
    fn sure(&self, cond: &Expr, known: &Known) -> Option<bool> {
        let whole = cond.to_string();
        if let Some(&(_, holds)) = known.iter().find(|(c, _)| *c == whole) {
            return Some(holds);
        }
        let (head, args, _) = form(cond).ok()?;
        let cmp = match head {
            "flag" => return self.sure(args.first()?, known),
            "chance" => return matches!(args, [Expr::Int(100, _)]).then_some(true),
            "<" => Cmp::Lt,
            "<=" => Cmp::Le,
            ">" => Cmp::Gt,
            ">=" => Cmp::Ge,
            "=" => Cmp::Eq,
            _ => return None,
        };
        let [left, right] = args else {
            return None;
        };
        let ((least, most), (low, high)) = (self.reach(left), self.reach(right));
        let (never, always) = match cmp {
            Cmp::Lt => (least >= high, most < low),
            Cmp::Le => (least > high, most <= low),
            Cmp::Gt => (most <= low, least > high),
            Cmp::Ge => (most < low, least >= high),
            Cmp::Eq => (
                most < low || least > high,
                least == most && (least, most) == (low, high),
            ),
        };
        (never || always).then_some(always)
    }

    /// Warns of the parts of `cond` that come out the same whatever
    /// happens, given what's `known` when it's asked.
    pub(super) fn asked(&mut self, cond: &Expr, known: &Known) {
        match form(cond) {
            Ok(("not", [inner], _)) => self.asked(inner, known),
            // Each part is asked only if those before it leave it open.
            Ok((head @ ("and" | "or"), parts, _)) => {
                let mut known = known.clone();
                for part in parts {
                    self.asked(part, &known);
                    assume(part, head == "and", &mut known);
                }
            }
            _ => {
                if let Some(holds) = self.sure(cond, known) {
                    let holds = if holds { "always" } else { "never" };
                    let what = format!("{cond} {holds} holds here: nothing hangs on it");
                    self.warn(cond.pos(), "sure", None, &what);
                }
            }
        }
    }

    /// Looks at the condition of `expr`, a command, if it has one, and those
    /// asked first thing in it: nothing's changed by then.
    pub(super) fn conditions(&mut self, expr: &Expr, known: &Known) {
        let Ok((head, args, _)) = form(expr) else {
            return;
        };
        let Some((first, body)) = args.split_first() else {
            return;
        };
        match head {
            "if" | "when" | "unless" | "once" => self.asked(first, known),
            // Waiting for it to change.
            "until" => return self.asked(first, &Known::new()),
            "do" => return self.conditions(first, known),
            _ => return,
        }
        // What's asked first in each branch, and how the condition came out.
        let branches: &[(Option<&Expr>, bool)] = match head {
            "if" => &[(body.first(), true), (body.get(1), false)],
            "when" => &[(body.first(), true)],
            "unless" => &[(body.first(), false)],
            // Set by then.
            "once" => &[(body.first(), true)],
            _ => &[],
        };
        for &(branch, holds) in branches {
            let Some(branch) = branch else {
                continue;
            };
            let mut known = known.clone();
            assume(first, holds, &mut known);
            self.conditions(branch, &known);
        }
    }
}
