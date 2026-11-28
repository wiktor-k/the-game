//! Compiler for NPC scripts, run by `game/build.rs`.
//!
//! Scripts are S-expressions with a section per event:
//!
//! ```text
//! (on start
//!   (loop (walk left 2) (wait 60) (walk right 2)))
//! (on talk
//!   (face player)
//!   (if met-old-man
//!     (say "Still here?")
//!     (do (say "Hello!") (set met-old-man))))
//! ```
//!
//! They compile to a flat list of [`Op`]s with jumps, which the game runs
//! without allocating. See the README for the list of commands.

mod read;

pub use read::{Expr, read};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dir {
    Up,
    Down,
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    Say(String),
    /// Direction and number of tiles.
    Walk(Dir, u8),
    Face(Dir),
    FacePlayer,
    /// Ticks.
    Wait(u16),
    Set(u16),
    Clear(u16),
    /// Jump to `target` if the flag equals `value`.
    JumpIf {
        flag: u16,
        value: bool,
        target: usize,
    },
    Jump(usize),
    End,
}

impl Op {
    /// Rust expression building the game's `script::Op`.
    pub fn to_rust(&self) -> String {
        match self {
            Op::Say(text) => format!("Op::Say({text:?})"),
            Op::Walk(dir, tiles) => format!("Op::Walk(Dir::{dir:?}, {tiles})"),
            Op::Face(dir) => format!("Op::Face(Dir::{dir:?})"),
            Op::FacePlayer => "Op::FacePlayer".into(),
            Op::Wait(ticks) => format!("Op::Wait({ticks})"),
            Op::Set(flag) => format!("Op::Set({flag})"),
            Op::Clear(flag) => format!("Op::Clear({flag})"),
            Op::JumpIf {
                flag,
                value,
                target,
            } => {
                format!("Op::JumpIf {{ flag: {flag}, value: {value}, target: {target} }}")
            }
            Op::Jump(target) => format!("Op::Jump({target})"),
            Op::End => "Op::End".into(),
        }
    }
}

/// A compiled script: ops and where its sections start.
#[derive(Debug, Default)]
pub struct Script {
    pub ops: Vec<Op>,
    pub start: Option<usize>,
    pub talk: Option<usize>,
}

/// Flag names, numbered in order of first use.
#[derive(Debug, Default)]
pub struct Flags {
    names: Vec<String>,
}

impl Flags {
    pub fn id(&mut self, name: &str) -> u16 {
        let id = match self.names.iter().position(|n| n == name) {
            Some(id) => id,
            None => {
                self.names.push(name.to_owned());
                self.names.len() - 1
            }
        };
        u16::try_from(id).expect("too many flags")
    }

    pub fn names(&self) -> &[String] {
        &self.names
    }
}

pub fn compile(src: &str, flags: &mut Flags) -> Result<Script, String> {
    let mut c = Compiler {
        ops: Vec::new(),
        labels: Vec::new(),
        flags,
    };
    let mut script = Script::default();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let section = args.first().and_then(|arg| symbol(arg).ok());
        let entry = match (head, section) {
            ("on", Some("start")) => &mut script.start,
            ("on", Some("talk")) => &mut script.talk,
            _ => return Err(format!("line {line}: expected (on start …) or (on talk …)")),
        };
        if entry.is_some() {
            return Err(format!("line {line}: section defined twice"));
        }
        *entry = Some(c.ops.len());
        for stmt in &args[1..] {
            c.stmt(stmt)?;
        }
        c.ops.push(Op::End);
    }
    // Jump targets are label numbers until here.
    script.ops = c.ops;
    for op in &mut script.ops {
        if let Op::Jump(target) | Op::JumpIf { target, .. } = op {
            *target = c.labels[*target];
        }
    }
    Ok(script)
}

struct Compiler<'f> {
    ops: Vec<Op>,
    /// Op index of each label.
    labels: Vec<usize>,
    flags: &'f mut Flags,
}

impl Compiler<'_> {
    fn label(&mut self) -> usize {
        self.labels.push(usize::MAX);
        self.labels.len() - 1
    }

    fn place(&mut self, label: usize) {
        self.labels[label] = self.ops.len();
    }

    fn stmt(&mut self, expr: &Expr) -> Result<(), String> {
        let (head, args, line) = form(expr)?;
        let arity = |range: std::ops::RangeInclusive<usize>| {
            if range.contains(&args.len()) {
                Ok(())
            } else {
                Err(format!("line {line}: wrong number of arguments for {head}"))
            }
        };
        match head {
            "say" => {
                arity(1..=usize::MAX)?;
                for arg in args {
                    let text = string(arg)?;
                    if !text.is_ascii() {
                        return Err(format!("line {}: only ASCII text is supported", arg.line()));
                    }
                    self.ops.push(Op::Say(text.to_owned()));
                }
            }
            "walk" => {
                arity(1..=2)?;
                let tiles = args.get(1).map_or(Ok(1), |n| int(n, 1..=255))?;
                self.ops.push(Op::Walk(dir(&args[0])?, tiles as u8));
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
            "set" | "clear" => {
                arity(1..=1)?;
                let flag = self.flags.id(symbol(&args[0])?);
                self.ops.push(if head == "set" {
                    Op::Set(flag)
                } else {
                    Op::Clear(flag)
                });
            }
            "end" => {
                arity(0..=0)?;
                self.ops.push(Op::End);
            }
            "do" => {
                for stmt in args {
                    self.stmt(stmt)?;
                }
            }
            "loop" => {
                let top = self.label();
                self.place(top);
                for stmt in args {
                    self.stmt(stmt)?;
                }
                self.ops.push(Op::Jump(top));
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

    /// Emits jumps to `target`, taken when `cond` evaluates to `when`.
    fn cond(&mut self, cond: &Expr, when: bool, target: usize) -> Result<(), String> {
        if let Expr::Symbol(name, _) = cond {
            let flag = self.flags.id(name);
            self.ops.push(Op::JumpIf {
                flag,
                value: when,
                target,
            });
            return Ok(());
        }
        let (head, args, line) = form(cond)?;
        match (head, args) {
            ("flag", [flag]) => self.cond(flag, when, target),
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
                "line {line}: expected a flag, (not …), (and …) or (or …)"
            )),
        }
    }
}

/// Splits `(head args…)`.
fn form(expr: &Expr) -> Result<(&str, &[Expr], usize), String> {
    match expr {
        Expr::List(items, line) => match items.split_first() {
            Some((Expr::Symbol(head, _), args)) => Ok((head, args, *line)),
            _ => Err(format!("line {line}: expected (command …)")),
        },
        other => Err(format!("line {}: expected (command …)", other.line())),
    }
}

fn symbol(expr: &Expr) -> Result<&str, String> {
    match expr {
        Expr::Symbol(s, _) => Ok(s),
        other => Err(format!("line {}: expected a name", other.line())),
    }
}

fn string(expr: &Expr) -> Result<&str, String> {
    match expr {
        Expr::Str(s, _) => Ok(s),
        other => Err(format!("line {}: expected \"text\"", other.line())),
    }
}

fn int(expr: &Expr, range: std::ops::RangeInclusive<i64>) -> Result<i64, String> {
    match expr {
        Expr::Int(n, _) if range.contains(n) => Ok(*n),
        other => Err(format!(
            "line {}: expected a number in {range:?}",
            other.line()
        )),
    }
}

fn dir(expr: &Expr) -> Result<Dir, String> {
    match symbol(expr)? {
        "up" => Ok(Dir::Up),
        "down" => Ok(Dir::Down),
        "left" => Ok(Dir::Left),
        "right" => Ok(Dir::Right),
        _ => Err(format!(
            "line {}: expected up, down, left or right",
            expr.line()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs a section, ignoring movement, and returns what was said.
    fn run(script: &Script, entry: usize, flags: &mut [bool]) -> Vec<String> {
        let mut said = Vec::new();
        let mut pc = entry;
        for _ in 0..1000 {
            match &script.ops[pc] {
                Op::Say(text) => said.push(text.clone()),
                Op::Set(f) => flags[*f as usize] = true,
                Op::Clear(f) => flags[*f as usize] = false,
                Op::JumpIf {
                    flag,
                    value,
                    target,
                } if flags[*flag as usize] == *value => {
                    pc = *target;
                    continue;
                }
                Op::Jump(target) => {
                    pc = *target;
                    continue;
                }
                Op::End => return said,
                _ => {}
            }
            pc += 1;
        }
        panic!("didn't end");
    }

    fn talk(src: &str, flags: &mut Vec<bool>) -> Vec<String> {
        let mut names = Flags::default();
        let script = compile(src, &mut names).unwrap();
        flags.resize(names.names().len(), false);
        run(&script, script.talk.unwrap(), flags)
    }

    #[test]
    fn if_with_flags() {
        let src = r#"(on talk (if met (say "again") (do (say "hello") (set met))))"#;
        let mut flags = Vec::new();
        assert_eq!(talk(src, &mut flags), ["hello"]);
        assert_eq!(talk(src, &mut flags), ["again"]);
    }

    #[test]
    fn and_or_not() {
        let src = r#"(on talk
            (when (and a (not b)) (say "and"))
            (when (or a b) (say "or"))
            (unless (or a b) (say "neither")))"#;
        for (a, b, expected) in [
            (false, false, &["neither"][..]),
            (true, false, &["and", "or"]),
            (false, true, &["or"]),
            (true, true, &["or"]),
        ] {
            assert_eq!(talk(src, &mut vec![a, b]), expected, "a = {a}, b = {b}");
        }
    }

    #[test]
    fn sections_and_movement() {
        let script = compile(
            "(on start (loop (walk left 2) (wait 60)))",
            &mut Flags::default(),
        )
        .unwrap();
        assert_eq!(script.start, Some(0));
        assert_eq!(script.talk, None);
        assert_eq!(
            script.ops,
            [Op::Walk(Dir::Left, 2), Op::Wait(60), Op::Jump(0), Op::End]
        );
        assert_eq!(script.ops[0].to_rust(), "Op::Walk(Dir::Left, 2)");
    }

    #[test]
    fn errors() {
        let err = |src| compile(src, &mut Flags::default()).unwrap_err();
        assert_eq!(err("(on talk\n (dance))"), "line 2: unknown command dance");
        assert_eq!(
            err("(on talk (walk sideways))"),
            "line 1: expected up, down, left or right"
        );
        assert_eq!(
            err("(say \"hi\")"),
            "line 1: expected (on start …) or (on talk …)"
        );
        assert_eq!(
            err("(on talk (wait))"),
            "line 1: wrong number of arguments for wait"
        );
    }
}
