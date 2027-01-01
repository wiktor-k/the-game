//! `just who-said-it`: lines from the scripts without their names, to
//! guess whose they are. A line nobody can place could be anyone's.

use std::io::{BufRead, Write};
use std::path::Path;

use script::{Expr, Person};

use crate::complete;

/// Something someone of the cast says.
struct Line<'a> {
    who: &'a Person,
    text: String,
    /// Its script, under `maps`.
    file: String,
}

/// Asks about `count` lines at random, and names those not guessed.
pub fn ask(root: &Path, count: usize) -> Result<(), String> {
    let read =
        |file: &str| std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"));
    let cast = script::cast(&read("cast.lisp")?).map_err(|e| format!("cast.lisp: {e}"))?;
    let mut lines = lines(root, &cast);
    fastrand::shuffle(&mut lines);
    let mut names: Vec<&str> = lines.iter().map(|l| l.who.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    println!("Who says it? {}\n", names.join(", "));
    let mut missed = Vec::new();
    let mut answers = std::io::stdin().lock().lines();
    let asked = lines.len().min(count);
    for line in &lines[..asked] {
        print!("  {}\n> ", line.text);
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let Some(Ok(answer)) = answers.next() else {
            break;
        };
        if answer.trim().eq_ignore_ascii_case(&line.who.name) || line.who.is(answer.trim()) {
            println!("Yes.\n");
        } else {
            println!("{}, in {}.\n", line.who.name, line.file);
            missed.push(line);
        }
    }
    if !missed.is_empty() {
        println!("Could be anyone's:");
    }
    for line in missed {
        println!("- {}: {} ({})", line.who.name, line.text, line.file);
    }
    Ok(())
}

/// All that the cast says in the scripts on the maps, once each.
fn lines<'a>(root: &Path, cast: &'a [Person]) -> Vec<Line<'a>> {
    let maps = root.join("maps");
    let mut found: Vec<Line> = Vec::new();
    for path in crate::disk::scripts(&maps) {
        if path.extension().is_none_or(|e| e != "lisp") {
            continue;
        }
        let forms = (std::fs::read_to_string(&path).ok())
            .and_then(|src| script::read(&src).ok())
            .unwrap_or_default();
        let mut said = Vec::new();
        for form in &forms {
            texts(form, &mut said);
        }
        let npcs = complete::npcs_of(root, &path);
        let file = path.strip_prefix(&maps).unwrap_or(&path);
        for text in said {
            let Some(who) = script::speaker(cast, text, &npcs) else {
                continue;
            };
            let text = text
                .strip_prefix(&format!("{}: ", who.name))
                .unwrap_or(text);
            if !found.iter().any(|l| l.text == text) {
                found.push(Line {
                    who,
                    text: text.to_owned(),
                    file: file.display().to_string(),
                });
            }
        }
    }
    found
}

/// What's said, asked or thought in `expr`; not in a test.
fn texts<'a>(expr: &'a Expr, found: &mut Vec<&'a str>) {
    let Expr::List(list, _) = expr else {
        return;
    };
    let head = crate::symbol(list.first()).unwrap_or("");
    let said = list[1.min(list.len())..].iter().map_while(|e| match e {
        Expr::Str(text, _) => Some(text.as_str()),
        _ => None,
    });
    match head {
        "test" => return,
        "say" | "think" => found.extend(said),
        "ask" => found.extend(said.take(1).filter(|text| !text.is_empty())),
        _ => {}
    }
    for e in list {
        texts(e, found);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What's said by the script's own NPC, and by someone named before it;
    /// nothing out of tests, choices or people nobody wrote a form for.
    #[test]
    fn finds_who_says_what() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/game");
        let cast = std::fs::read_to_string(root.join("cast.lisp")).unwrap();
        let cast = script::cast(&cast).unwrap();
        let lines = lines(&root, &cast);
        let found: Vec<_> = (lines.iter())
            .map(|l| (l.who.id.as_str(), l.text.as_str()))
            .collect();
        assert_eq!(
            found,
            [
                ("seller", "Rin sent you?"),
                ("rin", "I did!"),
                ("seller", "Well?"),
                ("seller", "Apples!")
            ]
        );
    }
}
