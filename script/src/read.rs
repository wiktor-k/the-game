//! S-expression reader.

use defs::{Dir, HIGHLIGHT, Picture};

use std::{fmt, iter::Peekable, str::Chars};

/// Where an expression starts: its line and column (in characters), from
/// 1; shown `line:column`, so errors say "line 3:5: …".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pos {
    pub line: usize,
    pub column: usize,
}

impl Pos {
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

impl fmt::Display for Pos {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}

/// An expression, and where it starts.
#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Symbol(String, Pos),
    Int(i64, Pos),
    Str(String, Pos),
    List(Vec<Expr>, Pos),
}

/// As written, give or take spaces and comments.
impl std::fmt::Display for Expr {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Expr::Symbol(s, _) => f.write_str(s),
            Expr::Int(n, _) => write!(f, "{n}"),
            Expr::Str(s, _) => {
                let escaped = s
                    .replace('\\', "\\\\")
                    .replace('"', "\\\"")
                    .replace('\n', "\\n");
                write!(f, "\"{escaped}\"")
            }
            Expr::List(items, _) => {
                f.write_str("(")?;
                for (i, item) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(" ")?;
                    }
                    write!(f, "{item}")?;
                }
                f.write_str(")")
            }
        }
    }
}

impl Expr {
    /// Where the expression starts.
    pub fn pos(&self) -> Pos {
        match self {
            Expr::Symbol(_, pos) | Expr::Int(_, pos) | Expr::Str(_, pos) | Expr::List(_, pos) => {
                *pos
            }
        }
    }
}

/// Reads all expressions in `src`. `;` starts a comment.
pub fn read(src: &str) -> Result<Vec<Expr>, String> {
    let mut reader = Reader {
        chars: src.chars().peekable(),
        at: Pos::new(1, 1),
    };
    let mut exprs = Vec::new();
    while let Some(expr) = reader.expr()? {
        exprs.push(expr);
    }
    Ok(exprs)
}

/// What's left to read.
struct Reader<'a> {
    chars: Peekable<Chars<'a>>,
    /// Where the next character is.
    at: Pos,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let c = self.chars.next();
        match c {
            Some('\n') => self.at = Pos::new(self.at.line + 1, 1),
            Some(_) => self.at.column += 1,
            None => {}
        }
        c
    }

    fn skip_space(&mut self) {
        while let Some(&c) = self.chars.peek() {
            match c {
                ';' => {
                    while self.chars.peek().is_some_and(|&c| c != '\n') {
                        self.next();
                    }
                }
                c if c.is_whitespace() => {
                    self.next();
                }
                _ => break,
            }
        }
    }

    /// Next expression, `None` at the end of the input.
    fn expr(&mut self) -> Result<Option<Expr>, String> {
        self.skip_space();
        let line = self.at;
        let Some(c) = self.next() else {
            return Ok(None);
        };
        match c {
            '(' => {
                let mut items = Vec::new();
                loop {
                    self.skip_space();
                    match self.chars.peek() {
                        Some(')') => {
                            self.next();
                            return Ok(Some(Expr::List(items, line)));
                        }
                        None => return Err(format!("line {line}: missing )")),
                        Some(_) => items.extend(self.expr()?),
                    }
                }
            }
            ')' => Err(format!("line {line}: unexpected )")),
            '"' => {
                let mut s = String::new();
                loop {
                    match self.next() {
                        Some('"') => return Ok(Some(Expr::Str(s, line))),
                        Some('\\') => match self.next() {
                            Some('n') => s.push('\n'),
                            Some(c @ ('"' | '\\')) => s.push(c),
                            other => {
                                let at = Pos::new(self.at.line, self.at.column - 2);
                                let c = other.unwrap_or(' ');
                                return Err(format!("line {at}: unknown escape \\{c}"));
                            }
                        },
                        Some(c) => s.push(c),
                        None => return Err(format!("line {line}: unterminated string")),
                    }
                }
            }
            c => {
                let mut atom = String::from(c);
                while let Some(&c) = self.chars.peek() {
                    if c.is_whitespace() || "()\";".contains(c) {
                        break;
                    }
                    atom.push(c);
                    self.next();
                }
                Ok(Some(match atom.parse() {
                    Ok(n) => Expr::Int(n, line),
                    Err(_) => Expr::Symbol(atom, line),
                }))
            }
        }
    }
}

/// That none of `options`, like `(hp 5)`, is there twice, but for those
/// named in `many`.
pub fn once_each(options: &[Expr], many: &[&str]) -> Result<(), String> {
    let mut seen = Vec::new();
    for option in options {
        let (head, _, line) = form(option)?;
        if seen.contains(&head) && !many.contains(&head) {
            return Err(format!("line {line}: ({head} …) twice"));
        }
        seen.push(head);
    }
    Ok(())
}

/// Splits `(head args…)`.
pub(crate) fn form(expr: &Expr) -> Result<(&str, &[Expr], Pos), String> {
    match expr {
        Expr::List(items, line) => match items.split_first() {
            Some((Expr::Symbol(head, _), args)) => Ok((head, args, *line)),
            _ => Err(format!("line {line}: expected (command …)")),
        },
        other => Err(format!("line {}: expected (command …)", other.pos())),
    }
}

/// A name.
pub(crate) fn symbol(expr: &Expr) -> Result<&str, String> {
    match expr {
        Expr::Symbol(s, _) => Ok(s),
        other => Err(format!("line {}: expected a name", other.pos())),
    }
}

/// Text in quotes.
pub(crate) fn string(expr: &Expr) -> Result<&str, String> {
    match expr {
        Expr::Str(s, _) => Ok(s),
        other => Err(format!("line {}: expected \"text\"", other.pos())),
    }
}

/// How many lines of `columns` letters `text` takes, broken at spaces, as
/// `lines` in the game's `dialogue.rs`.
pub(crate) fn wrapped(text: &str, columns: usize) -> usize {
    let (mut lines, mut width) = (1, 0);
    for word in text.split(' ') {
        if width > 0 && width + 1 + word.len() > columns {
            (lines, width) = (lines + 1, word.len());
        } else {
            width += usize::from(width > 0) + word.len();
        }
    }
    lines
}

/// `text`, if the game's font has all its letters: no pictures, nothing
/// highlighted.
pub(crate) fn ascii(text: &str, line: Pos) -> Result<&str, String> {
    match pictured(text, line)?.is_ascii() {
        true => Ok(text),
        false => Err(format!(
            "line {line}: no {{icon …}} or {{highlight …}} here, only in what's said, asked or \
             thought"
        )),
    }
}

/// `text`, if it's all letters the game's font has, pictures and highlights.
pub(crate) fn pictured(text: &str, line: Pos) -> Result<&str, String> {
    let known = |c: char| c.is_ascii() || Picture::of(c).is_some() || HIGHLIGHT.contains(&c);
    match text.chars().all(known) {
        true => Ok(text),
        false => Err(format!("line {line}: only ASCII text is supported")),
    }
}

/// A number in `range`.
pub(crate) fn int(expr: &Expr, range: std::ops::RangeInclusive<i64>) -> Result<i64, String> {
    match expr {
        Expr::Int(n, _) if range.contains(n) => Ok(*n),
        other => Err(format!(
            "line {}: expected a number in {range:?}",
            other.pos()
        )),
    }
}

/// A way to go: `up`, `down`, `left` or `right`.
pub(crate) fn dir(expr: &Expr) -> Result<Dir, String> {
    match symbol(expr)? {
        "up" => Ok(Dir::Up),
        "down" => Ok(Dir::Down),
        "left" => Ok(Dir::Left),
        "right" => Ok(Dir::Right),
        _ => Err(format!(
            "line {}: expected up, down, left or right",
            expr.pos()
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sym(s: &str, line: usize, column: usize) -> Expr {
        Expr::Symbol(s.into(), Pos::new(line, column))
    }

    #[test]
    fn reads_nested_lists() {
        let exprs = read("(walk left 2)\n; comment\n(say \"a \\\"b\\\"\\nc\")").unwrap();
        assert_eq!(
            exprs,
            [
                Expr::List(
                    vec![
                        sym("walk", 1, 2),
                        sym("left", 1, 7),
                        Expr::Int(2, Pos::new(1, 12))
                    ],
                    Pos::new(1, 1)
                ),
                Expr::List(
                    vec![
                        sym("say", 3, 2),
                        Expr::Str("a \"b\"\nc".into(), Pos::new(3, 6))
                    ],
                    Pos::new(3, 1)
                ),
            ]
        );
    }

    /// Printed, as written: read back the same.
    #[test]
    fn printed_as_written() {
        let src = "(when (has worms 2) (say \"a \\\"b\\\"\\nc\"))";
        let expr = &read(src).unwrap()[0];
        assert_eq!(expr.to_string(), src);
    }

    #[test]
    fn reports_errors_with_lines() {
        assert_eq!(read("(say\n\"x\"").unwrap_err(), "line 1:1: missing )");
        assert_eq!(read("\n  )").unwrap_err(), "line 2:3: unexpected )");
        assert_eq!(
            read("(say \"x)").unwrap_err(),
            "line 1:6: unterminated string"
        );
        assert_eq!(
            read("(say \"a\\qb\")").unwrap_err(),
            "line 1:8: unknown escape \\q"
        );
    }
}
