//! Script formatter: keeps the line breaks, fixes the rest.
//!
//! A line already aligned with the first argument of the innermost list
//! still open stays so (`(say "…"` with its next string under the first);
//! any other goes two spaces past that list's paren. A line of only `)`
//! joins the one before; trailing spaces and runs of blank lines go.
//! Comments stay, and lines inside a string are left be.

/// `src`, formatted.
pub fn format(src: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut state = State::default();
    for line in src.lines() {
        if state.in_str {
            out.push(line.to_string());
            state.scan(line, 0, 0);
            continue;
        }
        let text = line.trim();
        if text.is_empty() {
            if out.last().is_some_and(|l| !l.is_empty()) {
                out.push(String::new());
            }
            continue;
        }
        // Closing parens alone go up a line, unless it ends in a comment.
        if text.chars().all(|c| c == ')') && !state.comment {
            while out.last().is_some_and(String::is_empty) {
                out.pop();
            }
            if let Some(last) = out.last_mut() {
                state.scan(text, last.chars().count(), 0);
                last.push_str(text);
                continue;
            }
        }
        let was = line.chars().take_while(|c| c.is_whitespace()).count();
        let indent = match state.open.last() {
            Some(&List {
                arg: Some((col, orig)),
                ..
            }) if orig == was => col,
            Some(list) => list.col + 2,
            None => 0,
        };
        state.scan(text, indent, was);
        out.push(format!("{:indent$}{text}", ""));
    }
    while out.last().is_some_and(String::is_empty) {
        out.pop();
    }
    let mut formatted = out.join("\n");
    if src.ends_with('\n') {
        formatted.push('\n');
    }
    formatted
}

/// The scripts in a Tiled map, `<property name="script">` ones, formatted.
/// One-line ones, `value="…"`, stay as they are.
pub fn format_tmx(src: &str) -> String {
    const OPEN: &str = "<property name=\"script\">";
    let mut out = String::new();
    let mut rest = src;
    while let Some(at) = rest.find(OPEN) {
        let start = at + OPEN.len();
        let Some(len) = rest[start..].find("</property>") else {
            break;
        };
        out.push_str(&rest[..start]);
        let script = &rest[start..start + len];
        out.push_str(&escape(
            &format(&unescape(script)),
            script.contains("&quot;"),
        ));
        rest = &rest[start + len..];
    }
    out.push_str(rest);
    out
}

/// Text as it was before a map file escaped it.
fn unescape(xml: &str) -> String {
    xml.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

/// As Tiled writes it, `'` left be; `"` too unless `quotes`, for one
/// written by hand.
fn escape(text: &str, quotes: bool) -> String {
    let text = text
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    match quotes {
        true => text.replace('"', "&quot;"),
        false => text,
    }
}

/// A list still open.
struct List {
    /// The column of its paren.
    col: usize,
    /// Of its first argument, formatted and as it was, if on its first line.
    arg: Option<(usize, usize)>,
    /// What it has so far on its first line, while that's being scanned.
    items: Option<u8>,
}

/// Where the scan has got to.
#[derive(Default)]
struct State {
    open: Vec<List>,
    in_str: bool,
    /// Whether the last line scanned ended in a comment.
    comment: bool,
}

impl State {
    /// Scans `text`, its first character at column `col`, and at `was` as
    /// it was.
    fn scan(&mut self, text: &str, col: usize, was: usize) {
        self.comment = false;
        for list in &mut self.open {
            list.items = None;
        }
        let mut atom = false;
        let mut chars = text.chars().enumerate();
        while let Some((i, c)) = chars.next() {
            let starts = match c {
                _ if self.in_str => false,
                '(' | '"' => true,
                _ => !atom && !c.is_whitespace() && c != ')' && c != ';',
            };
            if starts && let Some(list) = self.open.last_mut() {
                // On its first line, its second item is its first argument.
                if let Some(items) = &mut list.items {
                    *items += 1;
                    if *items == 2 {
                        list.arg = Some((col + i, was + i));
                    }
                }
            }
            atom = !self.in_str && !c.is_whitespace() && !"()\";".contains(c);
            match c {
                '\\' if self.in_str => _ = chars.next(),
                '"' => self.in_str = !self.in_str,
                _ if self.in_str => {}
                ';' => {
                    self.comment = true;
                    return;
                }
                '(' => self.open.push(List {
                    col: col + i,
                    arg: None,
                    items: Some(0),
                }),
                ')' => _ = self.open.pop(),
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indents_past_the_open_paren() {
        let src =
            "(on interact\n(ask \"Well?\"\n        (\"Yes\" (say \"(Good.)\"))\n (\"No\")))\n";
        let want =
            "(on interact\n  (ask \"Well?\"\n    (\"Yes\" (say \"(Good.)\"))\n    (\"No\")))\n";
        assert_eq!(format(src), want);
        assert_eq!(format(want), want);
    }

    #[test]
    fn aligned_with_the_first_argument_stays() {
        let src = "(on start\n  (say \"One\"\n       \"Two\")\n  (do (wait 1)\n      (wait 2))\n  (say \"Three\"\n      \"Four\"))\n";
        let want = "(on start\n  (say \"One\"\n       \"Two\")\n  (do (wait 1)\n      (wait 2))\n  (say \"Three\"\n    \"Four\"))\n";
        assert_eq!(format(src), want);
        // Moved, it's still aligned.
        let moved = "(on start\n(say \"One\"\n     \"Two\"))";
        assert_eq!(format(moved), "(on start\n  (say \"One\"\n       \"Two\"))");
    }

    #[test]
    fn lone_parens_join_the_line_before() {
        let src = "(on start\n  (do\n    (wait 1)\n\n    )\n  )  \n";
        assert_eq!(format(src), "(on start\n  (do\n    (wait 1)))\n");
    }

    #[test]
    fn comments_and_blank_lines() {
        let src = "; (a comment\n\n\n(on start ; (not code\n)\n\n";
        assert_eq!(format(src), "; (a comment\n\n(on start ; (not code\n  )\n");
    }

    #[test]
    fn unicode_counts_as_one_column() {
        let src = "(spell \"★\" (a\nb))";
        assert_eq!(format(src), "(spell \"★\" (a\n             b))");
    }

    #[test]
    fn scripts_in_a_map() {
        let src = "<property name=\"script\">(on interact\n      (say &quot;A &amp; B&quot;)\n  )</property>\n<property name=\"script\" value=\"(on start  )\"/>";
        let want = "<property name=\"script\">(on interact\n  (say &quot;A &amp; B&quot;))</property>\n<property name=\"script\" value=\"(on start  )\"/>";
        assert_eq!(format_tmx(src), want);
        // Written by hand, quotes as they are.
        let src = "<property name=\"script\">(say \"&lt;3\"\n )</property>";
        let want = "<property name=\"script\">(say \"&lt;3\")</property>";
        assert_eq!(format_tmx(src), want);
    }
}
