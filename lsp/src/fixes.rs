//! Quick fixes for what the compiler warns of, by the warning's code (see
//! `script/src/compile/habits.rs`): each the script as it would be then.

use std::ops::Range;
use std::path::Path;

use script::{Expr, Pos};

use crate::{close, complete, head, offset, same, symbol};

/// What a rest in a loop waits, for want of better: half a second.
const REST: &str = "(wait 30)";

/// A script's text, its lines and the edits so far.
struct Text<'a> {
    src: &'a str,
    lines: Vec<&'a str>,
    /// What goes, and what's put there instead.
    edits: Vec<(Range<usize>, String)>,
}

impl<'a> Text<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            lines: src.lines().collect(),
            edits: Vec::new(),
        }
    }

    /// Where `expr` is.
    fn span(&self, expr: &Expr) -> Range<usize> {
        let start = at(self.src, expr.pos());
        let end = match expr {
            Expr::List(..) => offset(self.src, close(&self.lines, expr.pos())),
            Expr::Str(..) => {
                let quote = |(i, c): &(usize, char)| {
                    *c == '"' && !self.src[..start + 1 + i].ends_with('\\')
                };
                let inside = &self.src[start + 1..];
                let end = inside.char_indices().find(quote);
                end.map_or(self.src.len(), |(i, _)| start + i + 2)
            }
            Expr::Symbol(..) | Expr::Int(..) => {
                let word =
                    self.src[start..].find(|c: char| c.is_whitespace() || "()\";".contains(c));
                word.map_or(self.src.len(), |n| start + n)
            }
        };
        start..end
    }

    fn text(&self, expr: &Expr) -> &str {
        &self.src[self.span(expr)]
    }

    fn put(&mut self, at: usize, text: &str) {
        self.edits.push((at..at, text.to_owned()));
    }

    /// Takes out what's in `span`, and the space before it.
    fn cut(&mut self, span: Range<usize>) {
        let start = self.src[..span.start].trim_end().len();
        self.edits.push((start..span.end, String::new()));
    }

    /// The text with the edits made, formatted.
    fn done(mut self) -> String {
        self.edits.sort_by_key(|(span, _)| span.start);
        let (mut out, mut from) = (String::new(), 0);
        for (span, text) in &self.edits {
            out += &self.src[from..span.start];
            out += text;
            from = span.end;
        }
        out += &self.src[from..];
        script::format(out.trim_start())
    }
}

/// Where the reader's `pos` is in `src`, in bytes.
fn at(src: &str, pos: Pos) -> usize {
    let line = src.split_inclusive('\n').take(pos.line - 1);
    let start: usize = line.map(str::len).sum();
    let column = src[start..].char_indices().nth(pos.column - 1);
    column.map_or(src.len(), |(i, _)| start + i)
}

/// The list what starts at `pos` is in, and which it is there.
fn siblings(list: &[Expr], pos: Pos) -> Option<(&[Expr], usize)> {
    if let Some(n) = list.iter().position(|e| e.pos() == pos) {
        return Some((list, n));
    }
    list.iter().find_map(|e| match e {
        Expr::List(inner, _) => siblings(inner, pos),
        _ => None,
    })
}

/// The fixes for the warning `code` about what's at `pos` in `src`: what
/// each does, in words, and the script after it.
pub fn fixes(code: &str, src: &str, pos: Pos) -> Vec<(String, String)> {
    let Ok(forms) = script::read(src) else {
        return Vec::new();
    };
    let Some((list, n)) = siblings(&forms, pos) else {
        return Vec::new();
    };
    let mut text = Text::new(src);
    let title = match code {
        "torn" => together(&mut text, list, n),
        "never-runs" => {
            let end = text.span(&list[list.len() - 1]).end;
            text.cut(text.span(&list[n]).start..end);
            Some("Delete what never runs".into())
        }
        "last-choice" => back_out(&mut text, list, n),
        "unasked" => ask_first(&mut text, list, n),
        "no-cards" => {
            // With the flag set just before: else it's never tried again.
            let paid = |e: &Expr| matches!(head(e), "set" | "tomorrow" | "take" | "done");
            let first = (0..n).rev().take_while(|&i| paid(&list[i])).last();
            let first = if in_order(list) { first } else { None };
            wrap(
                &mut text,
                "(has card-case)",
                list,
                first.unwrap_or(n)..n + 1,
            );
            Some("Only with the Cards: (when (has card-case) …)".into())
        }
        "no-pause" => {
            text.put(text.span(&list[n]).end - 1, &format!("\n{REST}"));
            Some(format!("Add a {REST}"))
        }
        "box-full" => say_before(&mut text, list, n),
        "no-way-out" => let_out(&mut text, &list[n]),
        "untidy" => match &list[n] {
            Expr::Str(words, pos) => {
                let tidied = Expr::Str(script::tidy(words), *pos).to_string();
                text.edits.push((text.span(&list[n]), tidied.clone()));
                Some(format!("Write {tidied}"))
            }
            _ => None,
        },
        "stays-dark" => {
            text.put(text.span(&list[list.len() - 1]).end, "\n(fade in)");
            Some("Add (fade in) at the end".into())
        }
        // Only one way it can go: that.
        "sure"
            if let Expr::List(parts, _) = &list[n]
                && matches!(symbol(parts.first()), Some("one-of" | "if")) =>
        {
            let only = text.text(&parts[parts.len() - 1]).to_owned();
            text.edits.push((text.span(&list[n]), only.clone()));
            Some(format!("Write only {only}"))
        }
        "unnamed" | "empty" => {
            text.cut(text.span(&list[n]));
            Some("Delete it".into())
        }
        "hides-at-start" => {
            let (name, flag) = hides(src, pos).unzip();
            text.cut(text.span(&list[n]));
            name.zip(flag)
                .map(|(name, flag)| format!("Give the object {name} {flag} instead"))
        }
        _ => None,
    };
    let fixed = title.map(|title| (title, text.done()));
    let once = (code == "torn").then(|| once(src, list)).flatten();
    fixed.into_iter().chain(once).collect()
}

/// `(unless flag … (set flag) …)`, `list`, as `(once flag …)`, which nobody
/// walks away from: what the fix does, in words, and the script after it.
fn once(src: &str, list: &[Expr]) -> Option<(String, String)> {
    let [unless, flag, body @ ..] = list else {
        return None;
    };
    let name = symbol(Some(flag)).filter(|_| symbol(Some(unless)) == Some("unless"))?;
    let set = body.iter().find(|e| match (head(e), e) {
        ("set", Expr::List(parts, _)) => symbol(parts.get(1)) == Some(name),
        ("tomorrow", Expr::List(parts, _)) => {
            symbol(parts.get(1)) == name.strip_prefix(script::TOMORROW)
        }
        _ => false,
    })?;
    let mut text = Text::new(src);
    let word = text.span(unless);
    text.edits.push((word, "once".into()));
    text.cut(text.span(set));
    let title = format!("Make it (once {name} …): nobody walks away from it");
    Some((title, text.done()))
}

/// Whether `list` is commands done one after another, not a choice of
/// them.
fn in_order(list: &[Expr]) -> bool {
    !matches!(symbol(list.first()), Some("if" | "one-of"))
}

/// Puts `commands` of `list` in a `(when condition …)`.
fn wrap(text: &mut Text, condition: &str, list: &[Expr], commands: Range<usize>) {
    let start = text.span(&list[commands.start]).start;
    let end = text.span(&list[commands.end - 1]).end;
    text.put(start, &format!("(when {condition}\n"));
    text.put(end, ")");
}

/// What's said parts what belongs together, `list[n]` the last of it: what's
/// set or taken goes down to what's given for it, or the flag up to what
/// it keeps from being given again.
fn together(text: &mut Text, list: &[Expr], n: usize) -> Option<String> {
    let before = &list[..n];
    let last = &list[n];
    if matches!(head(last), "set" | "tomorrow") {
        let given = before
            .iter()
            .find(|e| matches!(head(e), "give" | "give-unknown" | "give-money"))?;
        let flag = text.text(last).to_owned();
        text.put(text.span(given).end, &format!("\n{flag}"));
        text.cut(text.span(last));
        return Some(format!("Move {flag} up to {}", text.text(given)));
    }
    let paid = |e: &&Expr| matches!(head(e), "take" | "take-money" | "set" | "tomorrow" | "done");
    let moved: Vec<&Expr> = before.iter().filter(paid).collect();
    let first = text.text(moved.first()?).to_owned();
    for e in &moved {
        let command = format!("{}\n", text.text(e));
        text.put(text.span(last).start, &command);
        text.cut(text.span(e));
    }
    Some(format!("Move {first} down to {}", text.text(last)))
}

/// B picks a question's last choice, `list[n]`, which does something: one
/// that doesn't goes last, or there's one more; with no room for it, B
/// closes the question.
fn back_out(text: &mut Text, list: &[Expr], n: usize) -> Option<String> {
    if symbol(list.first()) != Some("ask") {
        return None;
    }
    let plain =
        |e: &&Expr| matches!(e, Expr::List(parts, _) if matches!(parts[..], [Expr::Str(..), ..]));
    let end = text.span(&list[n]).end;
    match (list[2..n].iter().rev().filter(plain)).find(|e| script::backs_out(e)) {
        Some(choice) => {
            let moved = format!("\n{}", text.text(choice));
            text.put(end, &moved);
            text.cut(text.span(choice));
            let Expr::List(parts, _) = choice else {
                return None;
            };
            Some(format!("Move {} last", parts[0]))
        }
        None if list.len() - 2 < script::MAX_CHOICES => {
            text.put(end, "\n(\"No\")");
            Some("Add \"No\" last".into())
        }
        None => {
            text.put(end, "\n(else)");
            Some("Let B close it".into())
        }
    }
}

/// A question, `list[n]`, that doesn't fit in its box with its choices: its
/// first sentences are said before, as few as it takes; all of them if the
/// choices fill the box.
fn say_before(text: &mut Text, list: &[Expr], n: usize) -> Option<String> {
    let Expr::List(parts, _) = &list[n] else {
        return None;
    };
    let [_, question @ Expr::Str(words, pos), choices @ ..] = &parts[..] else {
        return None;
    };
    let room = script::ASK_LINES.checked_sub(choices.len())?;
    let fits = |at: &usize| script::lines(&words[*at..], script::PAGE_COLUMNS).count() <= room;
    let all = (room == 0).then_some(words.len());
    let at = script::sentences(words).find(fits).or(all)?;
    let quoted = |words: &str| Expr::Str(words.to_owned(), *pos).to_string();
    let (before, asked) = words.split_at(at);
    let said = format!("(say {})", quoted(before.trim_end()));
    text.edits.push((text.span(question), quoted(asked)));
    let ask = text.span(&list[n]);
    match in_order(list) {
        true => text.put(ask.start, &format!("{said}\n")),
        false => {
            text.put(ask.start, &format!("(do {said}\n"));
            text.put(ask.end, ")");
        }
    }
    Some(format!("Put {said} before"))
}

/// A question asked again and again in `lap`, a loop: its last choice gets
/// a `(break)`.
fn let_out(text: &mut Text, lap: &Expr) -> Option<String> {
    let Expr::List(parts, _) = lap else {
        return None;
    };
    let ask = parts.iter().find(|e| head(e) == "ask")?;
    let Expr::List(choices, _) = ask else {
        return None;
    };
    let last = choices.last()?;
    let Expr::List(choice, _) = last else {
        return None;
    };
    let name = choice.first().filter(|e| matches!(e, Expr::Str(..)))?;
    text.put(text.span(last).end - 1, " (break)");
    Some(format!("Add a (break) to {name}"))
}

/// What's taken, `list[n]`, may not be there: all from it on only if it is.
fn ask_first(text: &mut Text, list: &[Expr], n: usize) -> Option<String> {
    let Expr::List(parts, _) = &list[n] else {
        return None;
    };
    let words: Vec<&str> = parts[1..].iter().map(|e| text.text(e)).collect();
    let condition = match head(&list[n]) {
        "take" => format!("(has {})", words.join(" ")),
        _ => format!("(>= (money) {})", words.join(" ")),
    };
    let end = if in_order(list) { list.len() } else { n + 1 };
    wrap(text, &condition, list, n..end);
    Some(format!("Only if there's enough: (when {condition} …)"))
}

/// The property `name`, `value`, on each object of the map `src`, in `dir`,
/// whose script is `file`: where it goes, among the others by name as Tiled
/// has them, and its line. `None` if one has it already, for something
/// else.
pub fn property(
    (src, dir): (&str, &Path),
    file: &Path,
    (name, value): (&str, &str),
) -> Option<Vec<(usize, String)>> {
    let mut found = Vec::new();
    for (at, _) in src.match_indices("<object ") {
        let object = &src[at..];
        let object = &object[..object.find("</object>").unwrap_or(object.len())];
        // Another object's, this one having none.
        let object = &object[..object[1..].find("<object ").map_or(object.len(), |i| i + 1)];
        if !(complete::script_files(dir, object).iter()).any(|f| same(f, file)) {
            continue;
        }
        let mut place = object.find("</properties>")?;
        for (i, tag) in object.match_indices("<property ") {
            let its = complete::attribute(&object[i + tag.len()..], "name")?;
            if its == name {
                return None;
            }
            if its.as_str() > name {
                place = i;
                break;
            }
        }
        let first = object.find("<property ")?;
        let line = |i: usize| src[..at + i].rfind('\n').map_or(0, |n| n + 1);
        let indent = &src[line(first)..at + first];
        found.push((
            line(place),
            format!("{indent}<property name=\"{name}\" value=\"{value}\"/>\n"),
        ));
    }
    Some(found)
}

/// The property that does what the start section at `pos` in `src` does,
/// `(when flag (hide))` or `(unless flag (hide))`: its name and flag.
pub fn hides(src: &str, pos: Pos) -> Option<(&'static str, String)> {
    let forms = script::read(src).ok()?;
    let Expr::List(section, _) = forms.iter().find(|e| e.pos() == pos)? else {
        return None;
    };
    let Expr::List(parts, _) = section.get(2)? else {
        return None;
    };
    let name = match symbol(parts.first())? {
        "when" => "unless",
        "unless" => "when",
        _ => return None,
    };
    Some((name, symbol(parts.get(1))?.to_owned()))
}
