//! `(include "file")` in the data files: the file's forms in its place,
//! and errors about them pointing into it.

use std::path::{Path, PathBuf};

use crate::{
    ops::Warning,
    read::{Expr, read},
};

/// How deep includes may nest, so a file including itself stops.
const DEPTH: usize = 4;

/// A data file with its includes in place, see [`include`].
#[derive(Debug, Default)]
pub struct Included {
    /// The forms, the included files' among them.
    pub src: String,
    /// The files brought in, as found.
    pub files: Vec<PathBuf>,
    /// Where lines come from: from this line of `src` (from 1) on, this
    /// file (none for the one including) from this line of its.
    runs: Vec<(usize, Option<String>, usize)>,
}

impl Included {
    /// The file line `line` of `src` is from, none for the one including,
    /// and which line it is there.
    fn place(&self, line: usize) -> Option<(Option<&str>, usize)> {
        let (start, file, from) = self.runs.iter().rev().find(|run| run.0 <= line)?;
        Some((file.as_deref(), from + line - start))
    }

    /// `warning` about `src`, as about the file it's in.
    pub fn warning(&self, warning: &Warning) -> Warning {
        let mut warning = warning.clone();
        if let Some((file, line)) = self.place(warning.at.line) {
            warning.file = file.unwrap_or_default().to_owned();
            warning.at.line = line;
        }
        warning
    }

    /// `error` about `src`, as about the file it's in: "slime: line 7:3:
    /// …" in an included file becomes "cave.lisp: slime: line 2:3: …".
    pub fn locate(&self, error: String) -> String {
        let Some(at) = error.find("line ") else {
            return error;
        };
        let digits = error[at + 5..].find(|c: char| !c.is_ascii_digit());
        let end = at + 5 + digits.unwrap_or(error.len() - at - 5);
        let Ok(line) = error[at + 5..end].parse::<usize>() else {
            return error;
        };
        let Some((file, line)) = self.place(line) else {
            return error;
        };
        let file = file.map_or(String::new(), |f| format!("{f}: "));
        format!("{file}{}line {line}{}", &error[..at], &error[end..])
    }
}

/// `src` with each `(include "file")` in it, at the top, replaced by that
/// file's forms, the file found in `dir` by `read`; included files may
/// include others, from their own folders.
pub fn include(
    src: &str,
    dir: &Path,
    read_file: &dyn Fn(&Path) -> Result<String, String>,
) -> Result<Included, String> {
    let mut included = Included::default();
    expand(src, dir, None, read_file, 0, &mut included)?;
    Ok(included)
}

/// Appends `src`, a file named `name` (none for the first) in `dir`, to
/// `out`, its includes expanded.
fn expand(
    src: &str,
    dir: &Path,
    name: Option<&Path>,
    read_file: &dyn Fn(&Path) -> Result<String, String>,
    depth: usize,
    out: &mut Included,
) -> Result<(), String> {
    let label = name.map(|n| n.display().to_string());
    let lines: Vec<&str> = src.split_inclusive('\n').collect();
    // Copies `src`'s lines `from..to` (from 0), as theirs.
    let copy = |out: &mut Included, from: usize, to: usize| {
        if from < to {
            let line = out.src.matches('\n').count() + 1;
            out.runs.push((line, label.clone(), from + 1));
            for text in &lines[from..to.min(lines.len())] {
                out.src += text;
            }
            if !out.src.ends_with('\n') {
                out.src.push('\n');
            }
        }
    };
    let mut next = 0;
    for expr in read(src)? {
        let Expr::List(parts, pos) = &expr else {
            continue;
        };
        let [Expr::Symbol(head, _), rest @ ..] = parts.as_slice() else {
            continue;
        };
        if head != "include" {
            continue;
        }
        let [Expr::Str(file, _)] = rest else {
            return Err(format!("line {pos}: expected (include \"file\")"));
        };
        if depth >= DEPTH {
            return Err(format!("line {pos}: {file} includes too deep"));
        }
        // The lines before it, and none of its own: on lines of its own,
        // as the formatter puts it.
        let (last, after) = end_line(&lines[pos.line - 1..], pos.column - 1);
        let before = lines[pos.line - 1].chars().take(pos.column - 1);
        if !before.collect::<String>().trim().is_empty() || !after {
            return Err(format!("line {pos}: (include …) goes on a line of its own"));
        }
        copy(out, next, pos.line - 1);
        next = pos.line + last;
        let path = dir.join(file);
        let text = read_file(&path).map_err(|e| format!("line {pos}: {file}: {e}"))?;
        let inner = name.map_or(PathBuf::from(file), |n| n.with_file_name(file));
        let folder = path.parent().unwrap_or(dir).to_path_buf();
        out.files.push(path);
        expand(&text, &folder, Some(&inner), read_file, depth + 1, out)?;
    }
    copy(out, next, lines.len());
    Ok(())
}

/// How many lines after the first of `lines` a form starting on it, at
/// character `column`, ends; and whether nothing but a comment follows.
fn end_line(lines: &[&str], column: usize) -> (usize, bool) {
    let (mut depth, mut string, mut escaped) = (0, false, false);
    for (n, line) in lines.iter().enumerate() {
        let skip = if n == 0 { column } else { 0 };
        for (i, c) in line.char_indices().skip(skip) {
            match c {
                _ if escaped => escaped = false,
                '\\' if string => escaped = true,
                '"' => string = !string,
                _ if string => {}
                ';' => break,
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        let rest = line[i + 1..].trim();
                        return (n, rest.is_empty() || rest.starts_with(';'));
                    }
                }
                _ => {}
            }
        }
    }
    (lines.len(), true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn includes_files_and_finds_errors_in_them() {
        let files = |path: &Path| match path.to_str() {
            Some("data/bats.lisp") => Ok("(item b)\n(item c)\n".into()),
            Some("data/more/deep.lisp") => Ok("; deep\n(item d)\n".into()),
            Some("data/more.lisp") => Ok("(include \"more/deep.lisp\")\n".into()),
            Some("data/loop.lisp") => Ok("(include \"loop.lisp\")\n".into()),
            _ => Err("no such file".to_owned()),
        };
        let src = "(item a)\n(include \"bats.lisp\")\n(item e\n  x)\n(include \"more.lisp\")\n";
        let found = include(src, Path::new("data"), &files).unwrap();
        assert_eq!(
            found.src,
            "(item a)\n(item b)\n(item c)\n(item e\n  x)\n; deep\n(item d)\n"
        );
        assert_eq!(found.files.len(), 3);
        let at = |line: usize| found.locate(format!("line {line}:2: bad"));
        assert_eq!(at(1), "line 1:2: bad");
        assert_eq!(at(3), "bats.lisp: line 2:2: bad");
        assert_eq!(at(5), "line 4:2: bad");
        assert_eq!(at(7), "more/deep.lisp: line 2:2: bad");
        assert_eq!(found.locate("no line".into()), "no line");
        let named = found.locate("b: line 3:1: bad".into());
        assert_eq!(named, "bats.lisp: b: line 2:1: bad");
        let wrong = |src: &str| include(src, Path::new("data"), &files).unwrap_err();
        assert!(wrong("(include \"nope.lisp\")").contains("nope.lisp: no such file"));
        assert!(wrong("(include \"loop.lisp\")").contains("too deep"));
        assert!(wrong("(include nope)").contains("expected (include"));
        assert!(wrong("(include \"bats.lisp\") (item x)").contains("line of its own"));
        assert!(wrong("(item x) (include \"bats.lisp\")").contains("line of its own"));
        assert!(include("(include \"bats.lisp\") ; bats", Path::new("data"), &files).is_ok());
    }
}
