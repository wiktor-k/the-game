//! S-expression reader.

use std::{iter::Peekable, str::Chars};

#[derive(Debug, Clone, PartialEq)]
pub enum Expr {
    Symbol(String, usize),
    Int(i64, usize),
    Str(String, usize),
    List(Vec<Expr>, usize),
}

impl Expr {
    /// Line the expression starts on, from 1.
    pub fn line(&self) -> usize {
        match self {
            Expr::Symbol(_, line)
            | Expr::Int(_, line)
            | Expr::Str(_, line)
            | Expr::List(_, line) => *line,
        }
    }
}

/// Reads all expressions in `src`. `;` starts a comment.
pub fn read(src: &str) -> Result<Vec<Expr>, String> {
    let mut reader = Reader {
        chars: src.chars().peekable(),
        line: 1,
    };
    let mut exprs = Vec::new();
    while let Some(expr) = reader.expr()? {
        exprs.push(expr);
    }
    Ok(exprs)
}

struct Reader<'a> {
    chars: Peekable<Chars<'a>>,
    line: usize,
}

impl Reader<'_> {
    fn next(&mut self) -> Option<char> {
        let c = self.chars.next();
        if c == Some('\n') {
            self.line += 1;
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
        let line = self.line;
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
                                return Err(format!(
                                    "line {}: unknown escape \\{}",
                                    self.line,
                                    other.unwrap_or(' ')
                                ));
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

    fn sym(s: &str, line: usize) -> Expr {
        Expr::Symbol(s.into(), line)
    }

    #[test]
    fn reads_nested_lists() {
        let exprs = read("(walk left 2)\n; comment\n(say \"a \\\"b\\\"\\nc\")").unwrap();
        assert_eq!(
            exprs,
            [
                Expr::List(vec![sym("walk", 1), sym("left", 1), Expr::Int(2, 1)], 1),
                Expr::List(vec![sym("say", 3), Expr::Str("a \"b\"\nc".into(), 3)], 3),
            ]
        );
    }

    #[test]
    fn reports_errors_with_lines() {
        assert_eq!(read("(say\n\"x\"").unwrap_err(), "line 1: missing )");
        assert_eq!(read("\n)").unwrap_err(), "line 2: unexpected )");
        assert_eq!(
            read("(say \"x)").unwrap_err(),
            "line 1: unterminated string"
        );
    }
}
