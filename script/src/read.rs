//! S-expression reader.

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
