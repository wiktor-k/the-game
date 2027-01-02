//! `(test …)`: tests of content, as scripts have them.

use defs::{BUTTONS, Dir};

use crate::{
    cards::each_row,
    compile::compile,
    names::{Defs, fill_all, names, script_consts},
    ops::{Flags, Script},
    read::{Expr, Pos, dir, form, int, read, string, symbol},
    songs::{code, notes},
    uses::Does,
};

/// A test in an NPC's script, `(test "name" step …)`: it plays the game
/// from beside the NPC, a step at a time. See the README's Tests.
#[derive(Debug, Clone, PartialEq)]
pub struct Test {
    pub name: String,
    /// The file it's in, if it's one the script includes.
    pub file: Option<String>,
    pub line: Pos,
    /// The map it plays on, `(map id)`, for a script on more than one.
    pub map: Option<String>,
    pub steps: Vec<TestStep>,
}

/// A step of a [`Test`], where it is and as written.
#[derive(Debug, Clone, PartialEq)]
pub struct TestStep {
    pub line: Pos,
    pub source: String,
    pub does: TestDoes,
}

/// Where a test step goes: someone on the map, a named point, or a tile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Named(String),
    Tile(i32, i32),
}

/// What a test step does.
#[derive(Debug, Clone, PartialEq)]
pub enum TestDoes {
    /// Script commands as written: run by an NPC of the test's own,
    /// nowhere to be seen.
    Script(String),
    /// A script condition as written, run so too: it holds.
    Expect(String),
    /// Standing beside someone, facing them, or on a point or a tile.
    At(Place),
    /// Walking there, the way found around what's in the way.
    WalkTo(Place),
    /// A at whoever's ahead, as `(on interact …)`, then A through what's
    /// said, to the end or to a question.
    Interact,
    /// The choice so named picked, then on as `Interact`.
    Answer(String),
    /// A button, by [`BUTTONS`], held for so many ticks.
    Press(u8, u16),
    /// Walking that way till the party's on another map.
    Exit(Dir),
    /// Walking into a block that way, by [`Dir`], till it slides.
    Push(Dir),
    Wait(u16),
    /// Y, and the skill so named picked, cast; then on as `Talk`.
    Cast(String),
    /// The song so named played on the Pan Flute; then on as `Talk`.
    Play(String),
    /// These notes played on the Pan Flute, a tune; then on as `Talk`.
    Tune(Vec<u8>),
    /// These buttons pressed on the keypad up, a code.
    Enter(Vec<u8>),
    /// This much picked, as `(ask-money …)` or `(ask-item …)` asks.
    Offer(u32),
    /// A picture of the screen so named saved, when they're asked for.
    Shot(String),
    /// The skill learnt, mastered or not, by the leader or a party member.
    Learn {
        skill: String,
        mastered: bool,
        who: Option<String>,
    },
    LearnSong(String),
    /// The monsters on the map gone, for a test that's not about them.
    NoMonsters,
    /// The game's random numbers started from this, for chance to come out
    /// the same each time.
    Seed(u32),
    /// This item picked from the bag, as a script's `pick-item` asks.
    Pick(String),
    /// The leader wears this item, from the bag.
    Wear(String),
    /// Everyone's HP down to at most this.
    Wound(u16),
    /// A night's sleep where the leader stands.
    Sleep,
    /// The battle that's up fought out, the party much too strong for it
    /// (success), or too weak (failure).
    Fight(bool),
    /// Everyone in it defending till someone can do this by Left, and done.
    TakeUp(String),
    /// The game of cards that's up over, won or lost; neither, a draw.
    Cards(Option<bool>),
    /// The game of dice that's up over, won or lost.
    Dice(bool),
    /// The buttons shown by `(simon …)` repeated, right or wrong.
    Simon(bool),
    /// Everyone at full HP, or not.
    FullHp(bool),
    /// A fight's up with this many foes in it, or not.
    Foes(u8, bool),
    /// The question asked offers a choice with this in it, or not.
    Offers(String, bool),
    /// This favour's in the journal, open or, `true`, done; or it isn't.
    Errand(String, bool, bool),
    /// The journal's main goal has this title, or doesn't.
    Goal(String, bool),
    /// What was said, or thought, since the last step that wasn't an
    /// `expect`, has this in it; or, `false`, doesn't.
    Said(String, bool),
    Thought(String, bool),
    /// The map the party's on is this one, or isn't.
    OnMap(String, bool),
    /// A shop up selling this item, or not.
    Sells(String, bool),
    /// This up, or not: one of [`TEST_UPS`].
    Up(String, bool),
}

/// What a test's `(up what)` can see up: a shop, the menu, a battle, a
/// game of cards or of dice, the Cards to give away or to teach by,
/// someone's pockets, the flute, the save slots, a list, or who walks along to
/// choose.
pub const TEST_UPS: &[&str] = &[
    "shop", "menu", "fight", "cards", "dice", "giving", "teaching", "stealing", "flute", "save",
    "list", "party",
];

/// The tests in `src` and the files it includes (from `dir`), see
/// [`Test`]; anything but `(test …)` and `(include …)` skipped.
pub fn tests(src: &str, dir: Option<&std::path::Path>, defs: Defs) -> Result<Vec<Test>, String> {
    tests_as_in(src, dir, src, dir, defs)
}

/// The tests in `src`, a file in `dir`, and in what it includes; `{id}` in
/// them as in `script`, the whole script it's part of, in `script_dir`:
/// its own `(const …)`, those of what it includes, `consts.lisp`'s. A
/// test file included at the bottom of a script, read on its own, is
/// read as in that script.
pub fn tests_as_in(
    src: &str,
    dir: Option<&std::path::Path>,
    script: &str,
    script_dir: Option<&std::path::Path>,
    defs: Defs,
) -> Result<Vec<Test>, String> {
    let names = names(script_consts(script, script_dir, 0)?, defs)?;
    tests_named(src, dir, &names, defs)
}

/// The tests in `src`, a file in `dir`, and in what it includes, `{id}`
/// in them as `names` has them, `(each-row …)` for the rows of `cards`.
fn tests_named(
    src: &str,
    dir: Option<&std::path::Path>,
    names: &[(String, String)],
    defs: Defs,
) -> Result<Vec<Test>, String> {
    let mut tests = Vec::new();
    let forms = each_row(&read(src)?, defs.cards)?;
    for expr in forms {
        let Ok((head, ..)) = form(&expr) else {
            continue;
        };
        // `{id}` in a test's text as in the script's.
        let expr = if head == "test" {
            fill_all(&expr, names, defs.items)?
        } else {
            expr
        };
        let Ok((head, args, line)) = form(&expr) else {
            continue;
        };
        match (head, args) {
            ("include", [file]) => {
                let (file, Some(dir)) = (string(file)?, dir) else {
                    continue;
                };
                let src = std::fs::read_to_string(dir.join(file))
                    .map_err(|e| format!("line {line}: {file}: {e}"))?;
                let included = tests_named(&src, Some(dir), names, defs)
                    .map_err(|e| format!("{file}: {e}"))?;
                tests.extend(included.into_iter().map(|test| Test {
                    file: test.file.clone().or_else(|| Some(file.to_owned())),
                    ..test
                }));
            }
            ("test", [name, steps @ ..]) => tests.push(test(string(name)?, line, steps)?),
            ("test", _) => return Err(format!("line {line}: expected (test \"name\" step …)")),
            _ => {}
        }
    }
    Ok(tests)
}

impl Test {
    /// Checks the skills, songs and characters it names, and compiles its
    /// script steps and expects of script conditions: the script of the
    /// test's own NPC, a section `(on event step-n …)` for step `n`. An
    /// error names the test and the step's line.
    pub fn compile(&self, flags: &mut Flags, defs: Defs) -> Result<Script, String> {
        use std::fmt::Write;
        let at = |line: Pos, e: String| format!("line {line}: test {:?}: {e}", self.name);
        let (mut probe, mut lines) = (String::new(), Vec::new());
        for (k, step) in self.steps.iter().enumerate() {
            let named = |list: Vec<&str>, what: &str, id: &str| match list.contains(&id) {
                true => Ok(()),
                false => Err(at(step.line, format!("no {what} {id}"))),
            };
            let skills = || defs.skills.iter().map(|s| s.id.as_str()).collect();
            let songs = || defs.songs.iter().map(|s| s.id.as_str()).collect();
            match &step.does {
                TestDoes::Script(src) => writeln!(probe, "(on event step-{k} {src})").unwrap(),
                // A trap saying what didn't hold, unless it does.
                TestDoes::Expect(cond) => {
                    let trap = format!("{:?}", format!("expected {cond}"));
                    writeln!(probe, "(on event step-{k} (unless {cond} (trap {trap})))").unwrap();
                }
                TestDoes::Cast(id) => named(skills(), "skill", id)?,
                TestDoes::Learn { skill, who, .. } => {
                    named(skills(), "skill", skill)?;
                    if let Some(who) = who {
                        let characters = defs.characters.iter().map(|c| c.id.as_str()).collect();
                        named(characters, "character", who)?;
                    }
                }
                TestDoes::Play(id) | TestDoes::LearnSong(id) => named(songs(), "song", id)?,
                TestDoes::Sells(id, _) | TestDoes::Pick(id) | TestDoes::Wear(id) => {
                    named(
                        defs.items.iter().map(|i| i.id.as_str()).collect(),
                        "item",
                        id,
                    )?;
                }
                _ => continue,
            }
            if matches!(step.does, TestDoes::Script(_) | TestDoes::Expect(_)) {
                lines.push(step.line);
            }
        }
        // An error's line in the probe is a step's.
        let mut script = compile(&probe, flags, defs).map_err(|e| {
            let line = e
                .strip_prefix("line ")
                .and_then(|rest| rest.split([':', ' ']).next())
                .and_then(|n| n.parse::<usize>().ok());
            match line.and_then(|n| lines.get(n - 1)) {
                Some(&line) => at(
                    line,
                    e.split_once(": ")
                        .map_or(e.clone(), |(_, rest)| rest.to_owned()),
                ),
                None => at(self.line, e),
            }
        })?;
        // So is a flag's. The game's what sets it and asks about it.
        for used in &mut script.uses {
            used.at = lines.get(used.at.line - 1).copied().unwrap_or(self.line);
            used.does = Does::Names;
        }
        Ok(script)
    }
}

/// `(test "name" step …)`'s steps.
pub(crate) fn test(name: &str, line: Pos, steps: &[Expr]) -> Result<Test, String> {
    let mut test = Test {
        name: name.to_owned(),
        file: None,
        line,
        map: None,
        steps: Vec::new(),
    };
    for step in steps {
        let (head, args, at) = form(step)?;
        let place = |args: &[Expr]| match args {
            [name] => Ok(Place::Named(symbol(name)?.to_owned())),
            [x, y] => Ok(Place::Tile(
                int(x, 0..=999)? as i32,
                int(y, 0..=999)? as i32,
            )),
            _ => Err(format!(
                "line {at}: expected ({head} name) or ({head} x y), a tile"
            )),
        };
        let usage = |what: &str| format!("line {at}: expected {what}");
        let does = match (head, args) {
            ("map", [id]) if test.steps.is_empty() && test.map.is_none() => {
                test.map = Some(symbol(id)?.to_owned());
                continue;
            }
            ("map", _) => return Err(usage("(map id), first")),
            ("at", _) => TestDoes::At(place(args)?),
            ("walk-to", _) => TestDoes::WalkTo(place(args)?),
            ("interact", []) => TestDoes::Interact,
            ("answer", [choice]) => TestDoes::Answer(string(choice)?.to_owned()),
            ("press", [button, ticks @ ..]) if ticks.len() <= 1 => {
                let name = symbol(button)?;
                let Some(button) = BUTTONS.iter().position(|&b| b == name) else {
                    return Err(usage(&format!("a button: {}", BUTTONS.join(", "))));
                };
                let ticks = ticks.first().map_or(Ok(1), |t| int(t, 1..=9999))?;
                TestDoes::Press(button as u8, ticks as u16)
            }
            ("exit", [way]) => TestDoes::Exit(dir(way)?),
            ("push", [way]) => TestDoes::Push(dir(way)?),
            ("wait", ticks) if ticks.len() <= 1 => {
                TestDoes::Wait(ticks.first().map_or(Ok(60), |t| int(t, 1..=9999))? as u16)
            }
            ("cast", [skill]) => TestDoes::Cast(symbol(skill)?.to_owned()),
            ("play", [Expr::List(list, at)]) => TestDoes::Tune(notes(list, *at)?),
            ("offer", [n]) => TestDoes::Offer(int(n, 1..=9999)? as u32),
            ("enter", [Expr::List(list, at)]) => TestDoes::Enter(code(list, *at)?),
            ("shot", [name]) => TestDoes::Shot(symbol(name)?.to_owned()),
            ("play", [song]) => TestDoes::Play(symbol(song)?.to_owned()),
            ("learn" | "master", [skill, who @ ..]) if who.len() <= 1 => TestDoes::Learn {
                skill: symbol(skill)?.to_owned(),
                mastered: head == "master",
                who: who.first().map(symbol).transpose()?.map(str::to_owned),
            },
            ("learn-song", [song]) => TestDoes::LearnSong(symbol(song)?.to_owned()),
            ("no-monsters", []) => TestDoes::NoMonsters,
            ("seed", [n]) => TestDoes::Seed(int(n, 1..=999_999)? as u32),
            ("pick", [item]) => TestDoes::Pick(symbol(item)?.to_owned()),
            ("wear", [item]) => TestDoes::Wear(symbol(item)?.to_owned()),
            ("wound", [hp]) => TestDoes::Wound(int(hp, 1..=999)? as u16),
            ("sleep", []) => TestDoes::Sleep,
            ("fight", [Expr::Str(word, _)]) => TestDoes::TakeUp(word.clone()),
            ("fight", [how]) => match symbol(how)? {
                "win" => TestDoes::Fight(true),
                "lose" => TestDoes::Fight(false),
                _ => return Err(usage("(fight win), (fight lose) or (fight \"TALK\")")),
            },
            ("simon", [how]) if symbol(how).is_ok() => match symbol(how)? {
                "win" => TestDoes::Simon(true),
                "lose" => TestDoes::Simon(false),
                _ => return Err(usage("(simon win) or (simon lose)")),
            },
            ("cards", [how]) => match symbol(how)? {
                "win" => TestDoes::Cards(Some(true)),
                "lose" => TestDoes::Cards(Some(false)),
                "draw" => TestDoes::Cards(None),
                _ => return Err(usage("(cards win), (cards lose) or (cards draw)")),
            },
            ("dice", [how]) if symbol(how).is_ok() => match symbol(how)? {
                "win" => TestDoes::Dice(true),
                "lose" => TestDoes::Dice(false),
                _ => return Err(usage("(dice win) or (dice lose)")),
            },
            ("expect", [cond]) => {
                expected(cond, true)?.unwrap_or(TestDoes::Expect(cond.to_string()))
            }
            (
                "interact" | "answer" | "press" | "exit" | "push" | "wait" | "cast" | "play"
                | "enter" | "offer" | "shot" | "learn" | "master" | "learn-song" | "no-monsters"
                | "seed" | "pick" | "wear" | "wound" | "sleep" | "fight" | "cards" | "expect",
                _,
            ) => return Err(usage("other arguments, see the README's Tests")),
            _ => TestDoes::Script(step.to_string()),
        };
        test.steps.push(TestStep {
            line: at,
            source: step.to_string(),
            does,
        });
    }
    Ok(test)
}

/// `(expect cond)` of what only a test sees: what was said or thought, the
/// map; `want` false under `(not …)`. `None` for script conditions.
pub(crate) fn expected(cond: &Expr, want: bool) -> Result<Option<TestDoes>, String> {
    let Ok((head, args, _)) = form(cond) else {
        return Ok(None);
    };
    Ok(Some(match (head, args) {
        ("not", [cond]) => return expected(cond, !want),
        ("said", [text]) => TestDoes::Said(string(text)?.to_owned(), want),
        ("thought", [text]) => TestDoes::Thought(string(text)?.to_owned(), want),
        ("on-map", [id]) => TestDoes::OnMap(symbol(id)?.to_owned(), want),
        ("sells", [item]) => TestDoes::Sells(symbol(item)?.to_owned(), want),
        ("full-hp", []) => TestDoes::FullHp(want),
        ("foes", [n]) => TestDoes::Foes(int(n, 1..=8)? as u8, want),
        ("offers", [text]) => TestDoes::Offers(string(text)?.to_owned(), want),
        ("errand", [id]) => TestDoes::Errand(symbol(id)?.to_owned(), false, want),
        ("done", [id]) => TestDoes::Errand(symbol(id)?.to_owned(), true, want),
        ("goal", [title]) => TestDoes::Goal(string(title)?.to_owned(), want),
        ("up", [what]) if TEST_UPS.contains(&symbol(what)?) => {
            TestDoes::Up(symbol(what)?.to_owned(), want)
        }
        ("up", _) => return Err(format!("expected (up what), what {}", TEST_UPS.join(", "))),
        _ => return Ok(None),
    }))
}
