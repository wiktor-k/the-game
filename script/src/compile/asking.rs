//! What scripts ask the player: a question, a code, something from the bag.

use std::collections::BTreeMap;

use defs::MAX_CHOICES;

use super::*;
use crate::songs::code;

/// Most items or branches one `(pick-item …)` has.
const MAX_PICKS: usize = 64;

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

/// `args` without the `(else commands…)` they may end with, and its commands:
/// what's done with nothing picked.
fn split_else(args: &[Expr]) -> (&[Expr], Option<&[Expr]>) {
    match args.split_last() {
        Some((Expr::List(parts, _), rest))
            if parts.first().is_some_and(|head| symbol(head) == Ok("else")) =>
        {
            (rest, Some(&parts[1..]))
        }
        _ => (args, None),
    }
}

/// Whether `guards` can go as `offered`: one that's there twice, maybe once
/// as `unless`, holds in both or in neither.
fn possible(guards: &[(&Expr, bool)], offered: &[bool]) -> bool {
    let mut held: BTreeMap<String, bool> = BTreeMap::new();
    guards.iter().zip(offered).all(|((cond, unless), offered)| {
        let holds = offered != unless;
        *held.entry(cond.to_string()).or_insert(holds) == holds
    })
}

impl<'a> Compiler<'a> {
    /// The Refiner, `(refine …)`: a piece of bad gear picked from the bag
    /// splits into its scrolls, the piece gone; `(else commands…)` if none
    /// is. As `(pick-item "Refine what?" (brawl-band (take brawl-band) (give
    /// fury-scroll) (give leak-scroll)) …)`.
    pub(super) fn refine(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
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
        Ok(())
    }

    /// Finding out what something is, `(identify …)`: unknown gear picked
    /// from the bag turns into what it is; `(else commands…)` if none is. As
    /// `(pick-item "Which one?" (unknown:dew-ring (take unknown:dew-ring)
    /// (give dew-ring)) …)`.
    pub(super) fn identify(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let sym = |s: &str| Expr::Symbol(s.to_owned(), line);
        let list = |v| Expr::List(v, line);
        let mut pick = vec![sym("pick-item"), Expr::Str("Which one?".into(), line)];
        for (item, known) in (self.items.iter()).filter_map(|i| Some((i, i.unknown.as_ref()?))) {
            let take = list(vec![sym("take"), sym(&item.id)]);
            let give = list(vec![sym("give"), sym(known)]);
            pick.push(list(vec![sym(&item.id), take, give]));
        }
        if pick.len() == 2 {
            return Err(format!(
                "line {line}: (identify) needs something given with (give-unknown …)"
            ));
        }
        pick.extend(args.iter().cloned());
        self.stmt(&list(pick))?;
        Ok(())
    }

    /// Cooking, `(cook "Title?" arms…)`: two things from the bag make a dish,
    /// one of items.lisp's `(cooked …)`, and it's in the cookbook from then
    /// on. As `(pick-item "Title?" ((onigiri fish) (take onigiri) (take fish)
    /// (give sushi) …) …)`, and the arms with them; but for a dish's, which is
    /// what's done the first time it's made, in place of its own text. With the
    /// cookbook in the bag, it's asked first whether by that. With an item
    /// before the title, only what's made of that, and by no book.
    pub(super) fn cook(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let sym = |s: &str| Expr::Symbol(s.to_owned(), line);
        let list = |v| Expr::List(v, line);
        let (with, args) = match args.split_first() {
            Some((item @ Expr::Symbol(..), rest)) => {
                (Some(&self.items[usize::from(self.item(item)?)].id), rest)
            }
            _ => (None, args),
        };
        let (title, args) = match args.split_first() {
            Some((title @ Expr::Str(..), rest)) => (title.clone(), rest),
            _ => (Expr::Str("Cook with what?".into(), line), args),
        };
        let dishes: Vec<&Item> = (self.items.iter())
            .filter(|item| item.cooked.is_some())
            .collect();
        let of = |arm: &Expr| match arm {
            Expr::List(parts, _) => {
                let head = parts.first().and_then(|head| symbol(head).ok());
                dishes.iter().position(|dish| Some(&*dish.id) == head)
            }
            _ => None,
        };
        let mut pick = vec![sym("pick-item"), title];
        for (n, dish) in dishes.iter().enumerate() {
            let Some(made) = &dish.cooked else { continue };
            let said = match args.iter().find(|arm| of(arm) == Some(n)) {
                Some(Expr::List(parts, _)) => parts[1..].to_vec(),
                _ => vec![list(vec![sym("say"), Expr::Str(made.text.clone(), line)])],
            };
            let flag = sym(&format!("{COOKED}{}", dish.id));
            let mut first = vec![sym("unless"), flag.clone(), list(vec![sym("set"), flag])];
            first.extend(said);
            for (a, b) in &made.from {
                if with.is_some_and(|with| with != a && with != b) {
                    continue;
                }
                let does = |does: &str, id: &str| list(vec![sym(does), sym(id)]);
                pick.push(list(vec![
                    list(vec![sym(a), sym(b)]),
                    does("take", a),
                    does("take", b),
                    does("give", &dish.id),
                    list(first.clone()),
                ]));
            }
        }
        if pick.len() == 2 {
            return Err(format!(
                "line {line}: (cook) needs something (cooked …) in items.lisp"
            ));
        }
        pick.extend(args.iter().filter(|arm| of(arm).is_none()).cloned());
        let (new, end) = (self.label(), self.label());
        if with.is_none() && self.items.iter().any(|item| item.id == COOKBOOK) {
            let (book, nothing) = (self.label(), self.label());
            let has = list(vec![sym("has"), sym(COOKBOOK)]);
            self.cond(&has, false, new)?;
            self.ops.extend([
                Op::Ask("Cook what?", None),
                Op::Choice("By the book", book),
                Op::Choice("Something new", new),
                Op::Choice("Nothing", nothing),
            ]);
            self.place(book);
            self.ops.extend([Op::Cookbook, Op::Jump(end)]);
            self.place(nothing);
            self.run(split_else(args).1.unwrap_or_default())?;
            self.ops.push(Op::Jump(end));
        }
        self.place(new);
        self.stmt(&list(pick))?;
        self.place(end);
        Ok(())
    }

    /// The forge, `(forge commands… (else commands…))`: one of the weapons
    /// that are forged picked, the commands run, then it's given and what
    /// it's made from taken, all at once, so walking away meanwhile costs
    /// nothing. `(forge free …)` asks for no gold, `(forge (free cond) …)`
    /// if `cond` holds.
    pub(super) fn forge(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let sym = |s: &str| Expr::Symbol(s.to_owned(), line);
        let (free, args) = match args.split_first() {
            Some((head, rest)) if symbol(head) == Ok("free") => (true, rest),
            Some((Expr::List(parts, _), rest))
                if let [head, cond] = parts.as_slice()
                    && symbol(head) == Ok("free") =>
            {
                let forge = |head: &[Expr]| {
                    let all = head.iter().chain(rest).cloned();
                    Expr::List(all.collect(), line)
                };
                let (gratis, paid) = (forge(&[sym("forge"), sym("free")]), forge(&[sym("forge")]));
                return self.stmt(&Expr::List(
                    vec![sym("if"), cond.clone(), gratis, paid],
                    line,
                ));
            }
            _ => (false, args),
        };
        let (body, otherwise) = split_else(args);
        let wares: Vec<(u16, u16)> = (self.items.iter().zip(0..))
            .filter_map(|(item, n)| {
                let gold = item.forged.as_ref()?.gold;
                Some((n, if free { 0 } else { gold }))
            })
            .collect();
        if wares.is_empty() {
            return Err(format!(
                "line {line}: (forge) needs something (forged …) in items.lisp"
            ));
        }
        let (none, end) = (otherwise.map(|_| self.label()), self.label());
        self.ops.push(Op::Forge {
            wares: keep_all(wares),
            otherwise: none,
        });
        self.run(body)?;
        self.ops.push(Op::Forged { free });
        self.ops.push(Op::Jump(end));
        if let (Some(none), Some(body)) = (none, otherwise) {
            self.place(none);
            self.run(body)?;
        }
        self.place(end);
        Ok(())
    }

    /// What Steal can take from them, `(steals (tries n) (apple 60) (money
    /// 120 40) … (else commands…))`: each thing's chance in a hundred, a
    /// line each, two apples two; `else` when they're caught.
    pub(super) fn steals(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        if (self.ops.iter()).any(|op| matches!(op, Op::Steals { .. })) {
            return Err(format!("line {line}: (steals …) twice, once a script"));
        }
        let (args, caught) = split_else(args);
        let (mut tries, mut things) = (TRIES, Vec::new());
        for arg in args {
            let chance = |n: &Expr| int(n, 1..=100).map(|n| n as u8);
            things.push(match form(arg)? {
                ("tries", [n], _) => {
                    tries = int(n, 1..=9)? as u8;
                    continue;
                }
                ("money", [gold, n], _) => {
                    let gold = Loot::Gold(int(gold, 1..=9_999)? as u16);
                    (gold, chance(n)?)
                }
                (id, [n], line) => {
                    let id = Expr::Symbol(id.to_owned(), line);
                    let loot = match self.card(&id) {
                        Some(card) => Loot::Card(card),
                        None => Loot::Item(self.item(&id)?),
                    };
                    (loot, chance(n)?)
                }
                (.., line) => {
                    return Err(format!(
                        "line {line}: expected (item chance), (money much chance) or (tries n)"
                    ));
                }
            });
        }
        if things.is_empty() || things.len() > MAX_LOOT {
            return Err(format!(
                "line {line}: (steals …) takes 1 to {MAX_LOOT} things"
            ));
        }
        let (caught_at, end) = (self.label(), self.label());
        self.ops.push(Op::Steals {
            // Whose, the build says, see `Pockets::who`.
            pockets: Box::leak(Box::new(Pockets {
                who: 0,
                tries,
                things: keep_all(things),
            })),
            caught: caught_at,
        });
        self.ops.push(Op::Jump(end));
        self.place(caught_at);
        match caught {
            Some(body) => self.run(body)?,
            None => self.ops.push(Op::Say(keep("Couldn't steal."))),
        }
        self.place(end);
        Ok(())
    }

    /// `(pick-item …)` and `(take-items …)`, which `take`s what's picked.
    pub(super) fn pick(&mut self, head: &str, args: &[Expr], line: Pos) -> Result<(), String> {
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
        // What's always offered further up is picked there.
        for (n, (items, _)) in branches.iter().enumerate() {
            let above = |item| {
                (0..n).any(|above| guard_of[above].is_none() && branches[above].0.contains(item))
            };
            if items.iter().all(above) {
                let ids = items
                    .iter()
                    .map(|&i| self.items[usize::from(i)].id.as_str());
                let ids: Vec<&str> = ids.collect();
                return Err(format!("line {line}: {} is there already", ids.join(", ")));
            }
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
            self.run(body)?;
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
                self.ops.push(Op::Take(a, Num::Int(1)));
                self.ops.push(Op::Take(b, Num::Int(1)));
            }
            self.run(body)?;
            self.ops.push(Op::Jump(end));
        }
        if let (Some(none), Some(body)) = (none, otherwise) {
            self.place(none);
            self.run(body)?;
        }
        self.place(end);
        Ok(())
    }

    /// `(ask "Question?" ("Choice" commands…) … (else commands…))`.
    pub(super) fn ask(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        arity("ask", args, line, 3..=usize::MAX)?;
        let question = self.question(&args[0])?;
        // What B does, if it doesn't pick the last choice.
        let (choices, otherwise) = split_else(&args[1..]);
        let none = otherwise.map(|_| self.label());
        // Each choice, maybe offered only (when …) or (unless …).
        let (arms, guards) = guarded_arms(choices)?;
        let end = self.label();
        let (mut branches, mut choices) = (Vec::new(), Vec::new());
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
            let text = self.text(text)?;
            choices.push((text, *line, body));
            branches.push((text, self.label(), body));
        }
        let guard_of: Vec<_> = arms.iter().map(|&(_, guard)| guard).collect();
        self.choices(&choices, &guard_of, otherwise.is_some());
        // The question and the choices offered right after it, one
        // copy for each way the guards can go, then the branches.
        let mut most = 0;
        self.guarded(&guards, &mut |c, offered| {
            let choices = (arms.iter().zip(&branches))
                .filter(|((_, guard), _)| guard.is_none_or(|g| offered[g]));
            let choices: Vec<_> = choices
                .map(|(_, &(text, label, _))| (text, label))
                .collect();
            if choices.is_empty() || choices.len() > MAX_CHOICES {
                return Err(format!("line {line}: asks with 1 to {MAX_CHOICES} choices"));
            }
            if possible(&guards, offered) {
                most = most.max(choices.len());
            }
            c.ops.push(Op::Ask(question, none));
            for (text, label) in choices {
                c.ops.push(Op::Choice(text, label));
            }
            Ok(())
        })?;
        self.box_full(question, most, line);
        for (_, label, body) in branches {
            self.place(label);
            self.run(body)?;
            self.ops.push(Op::Jump(end));
        }
        if let (Some(none), Some(body)) = (none, otherwise) {
            self.place(none);
            self.run(body)?;
        }
        self.place(end);
        Ok(())
    }

    /// `(ask-money "Question?" least usual most (step n) (else "word"
    /// commands…))`, the last two maybe; `(ask-item item "Question?" …)` the
    /// same, `of_item`.
    pub(super) fn ask_amount(
        &mut self,
        of_item: bool,
        args: &[Expr],
        line: Pos,
    ) -> Result<(), String> {
        let (args, otherwise) = split_else(args);
        let (item, amounts) = match args.split_first() {
            Some((item, rest)) if of_item => (Some(self.item(item)?), rest),
            _ => (None, args),
        };
        let (amounts, step) = match amounts.split_last() {
            Some((last, rest)) if let Ok(("step", [step], _)) = form(last) => (rest, Some(step)),
            _ => (amounts, None),
        };
        let [text, least, usual, most] = amounts else {
            let what = if of_item { "item item" } else { "money" };
            return Err(format!(
                "line {line}: expected (ask-{what} \"text\" least usual most)"
            ));
        };
        let prompt = self.boxed(text)?;
        // Under it, the amount and the buttons.
        self.box_full(prompt, 2, line);
        // Those written out are checked now.
        let mut up_to = match item {
            Some(item) => self.items[usize::from(item)].most.into(),
            None => 9999,
        };
        let mut amount = |c: &mut Self, expr: &Expr| match expr {
            Expr::Int(..) => {
                up_to = int(expr, 1..=up_to)?;
                Ok(Num::Int(up_to as u32))
            }
            _ => c.num(expr),
        };
        let most = amount(self, most)?;
        let (usual, least) = (amount(self, usual)?, amount(self, least)?);
        let step = match step {
            Some(Expr::Int(0, at)) => return Err(format!("line {at}: a step of 0")),
            step => step.map(|step| self.num(step)).transpose()?,
        };
        // What B does, in a word first.
        let (back, otherwise) = match otherwise {
            Some([Expr::Str(word, at), body @ ..]) => (button_word(word, *at)?, Some(body)),
            _ => ("NO".into(), otherwise),
        };
        let none = otherwise.map(|_| self.label());
        self.ops.push(Op::AskAmount {
            text: prompt,
            amounts: &keep_all([Amounts {
                item,
                least,
                usual,
                most,
                step,
                back: keep(&back),
            }])[0],
            otherwise: none,
        });
        if let (Some(none), Some(body)) = (none, otherwise) {
            let end = self.label();
            self.ops.push(Op::Jump(end));
            self.place(none);
            self.run(body)?;
            self.place(end);
        }
        Ok(())
    }

    /// `(code "Question?" ((up down …) commands…) … (else commands…))`.
    pub(super) fn code(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        arity("code", args, line, 2..=usize::MAX)?;
        let prompt = self.boxed(&args[0])?;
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
        self.run(otherwise)?;
        self.ops.push(Op::Jump(end));
        for (_, label, body) in branches {
            self.place(label);
            self.run(body)?;
            self.ops.push(Op::Jump(end));
        }
        self.place(end);
        Ok(())
    }

    /// `(hint code up down …)`: that the text before it tells a code, however
    /// it's worded. Nothing in the game, see [`Script::codes`].
    pub(super) fn hint(&mut self, args: &[Expr], line: Pos) -> Result<(), String> {
        let Some((what, buttons)) = args.split_first() else {
            return Err(format!("line {line}: expected (hint code up down …)"));
        };
        if self.monster || symbol(what) != Ok("code") {
            return Err(format!("line {line}: expected (hint code up down …)"));
        }
        let code = code(buttons, line)?;
        let told = self.ops.len().saturating_sub(1);
        self.codes.push((told, keep_all(code)));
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
        for (cond, _) in guards {
            self.asked(cond, &Vec::new());
        }
        if guards.len() > MAX_GUARDS {
            return Err(format!(
                "at most {MAX_GUARDS} (when …) choices in one question"
            ));
        }
        go(self, guards, &mut Vec::new(), header)
    }
}
