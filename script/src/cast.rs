//! `cast.lisp`: who's who, for whoever writes what they say. None of it
//! goes into the game.

use crate::read::{form, read, string, symbol};

/// What a form asks, in the order it's shown, and how it's shown.
const FIELDS: [(&str, &str); 10] = [
    ("talks", "Talks"),
    ("never", "Never"),
    ("wants", "Wants"),
    ("hides", "Hides"),
    ("changes", "Changes"),
    ("grew-up", "Grew up"),
    ("likes", "Likes"),
    ("hates", "Hates"),
    ("bad-at", "Bad at"),
    ("lines", "Like"),
];

/// Someone who matters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    /// As in `party.lisp`, else their object's name on the maps.
    pub id: String,
    /// As it stands before what they say.
    pub name: String,
    /// Where their form is.
    pub line: usize,
    /// What's written of each of [`FIELDS`]; empty if it's still to be.
    fields: [Vec<String>; FIELDS.len()],
}

impl Person {
    /// The fields nobody has filled in yet.
    pub fn unwritten(&self) -> Vec<&'static str> {
        (FIELDS.iter().zip(&self.fields))
            .filter(|(_, texts)| texts.is_empty())
            .map(|((field, _), _)| *field)
            .collect()
    }

    /// The form, in Markdown.
    pub fn form(&self) -> String {
        let mut form = format!("**{}**\n", self.name);
        for ((field, shown), texts) in FIELDS.iter().zip(&self.fields) {
            let texts = match (*field, texts.is_empty()) {
                (_, true) => "?".to_owned(),
                ("lines", _) => texts.join(" / "),
                _ => texts.join(" "),
            };
            form += &format!("\n- **{shown}**: {texts}");
        }
        form
    }

    /// Whether they're who `name` names: before what's said, or an object.
    pub fn is(&self, name: &str) -> bool {
        self.name == name || self.id.eq_ignore_ascii_case(name)
    }
}

/// Reads the forms.
///
/// ```text
/// (cast rin "Rin" (talks "Short.") (lines "Us? I punch wood!") …)
/// ```
pub fn cast(src: &str) -> Result<Vec<Person>, String> {
    let mut cast: Vec<Person> = Vec::new();
    for expr in read(src)? {
        let (head, args, line) = form(&expr)?;
        let ("cast", [id, name, fields @ ..]) = (head, args) else {
            return Err(format!(
                "line {line}: expected (cast id \"Name\" (field \"Text.\" …) …)"
            ));
        };
        let mut person = Person {
            id: symbol(id)?.to_owned(),
            name: string(name)?.to_owned(),
            line: line.line,
            fields: Default::default(),
        };
        if cast.iter().any(|p| p.id == person.id) {
            return Err(format!("line {line}: {} is there twice", person.id));
        }
        for field in fields {
            let (head, texts, line) = form(field)?;
            let Some(n) = FIELDS.iter().position(|(field, _)| *field == head) else {
                let known: Vec<_> = FIELDS.iter().map(|(field, _)| *field).collect();
                return Err(format!(
                    "line {line}: no field {head}, one of {}",
                    known.join(", ")
                ));
            };
            for text in texts {
                let text = string(text)?;
                if text != "?" {
                    person.fields[n].push(text.to_owned());
                }
            }
        }
        cast.push(person);
    }
    Ok(cast)
}

/// Who says `text`, an NPC's of one of these `names`: whoever it names
/// before it, "Rin: …", else the NPC.
pub fn speaker<'a>(cast: &'a [Person], text: &str, names: &[String]) -> Option<&'a Person> {
    // A name, not a sentence with a colon in it.
    let named = (text.split_once(": ").map(|(name, _)| name))
        .filter(|name| name.starts_with(['?', '{']) || !name.contains(['.', ',', '!', '?', '\n']));
    match named {
        Some(name) => cast.iter().find(|p| p.is(name)),
        None => cast.iter().find(|p| names.iter().any(|name| p.is(name))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAST: &str = "(cast rin \"Rin\" (talks \"Short.\") (hides \"?\") (lines \"Ha!\" \"No.\"))
        (cast monk \"Master\")";

    #[test]
    fn forms_are_read() {
        let cast = cast(CAST).unwrap();
        assert_eq!((cast[1].name.as_str(), cast[1].line), ("Master", 2));
        let unwritten = cast[0].unwritten();
        assert!(unwritten.contains(&"hides") && unwritten.contains(&"wants"));
        assert!(!unwritten.contains(&"talks"));
        let form = cast[0].form();
        assert!(form.contains("**Talks**: Short.") && form.contains("**Like**: Ha! / No."));
        assert!(form.contains("**Hides**: ?"));
        for (wrong, why) in [
            ("(cast rin \"Rin\" (smells \"?\"))", "no field smells"),
            ("(cast a \"A\") (cast a \"B\")", "there twice"),
            ("(character a \"A\")", "expected (cast"),
        ] {
            let e = super::cast(wrong).unwrap_err();
            assert!(e.contains(why), "{e}");
        }
    }

    /// The name before the text, else the NPC's; someone else's name isn't
    /// the NPC talking.
    #[test]
    fn who_says_it() {
        let cast = cast(CAST).unwrap();
        let who = |text, names: &[&str]| {
            let names: Vec<String> = names.iter().map(|&n| n.into()).collect();
            speaker(&cast, text, &names).map(|p| p.id.clone())
        };
        assert_eq!(who("Rin: Ha!", &["monk"]), Some("rin".into()));
        assert_eq!(who("Master: No.", &[]), Some("monk".into()));
        assert_eq!(who("Sit.", &["Monk"]), Some("monk".into()));
        assert_eq!(who("Hana: Sorry.", &["monk"]), None);
        assert_eq!(who("Sit, sit: it's cold.", &["monk"]), Some("monk".into()));
        assert_eq!(who("Sit.", &["door"]), None);
    }
}
