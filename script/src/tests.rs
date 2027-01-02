//! Tests of the compiler and the lists' readers, together.

use super::*;

const ITEMS: &str = r#"
        (item potion "Potion" "Potion/LifePot.png" (heal 30) "Restores 30 HP." (kind food) (price 30))
        (item medipack "Medipack" "Potion/Medipack.png" (heal full) "Restores all HP."
          (kind food))
        (item key "Key" "Other/Key.png" key "Opens a door.")
        (item rock-scroll "Rock Scroll" "Scroll/ScrollRock.png" (rock 35) "Rocks." (teaches rock))
        (item fury-scroll "Fury Scroll" "Scroll/Scroll.png" scroll "Hot." (teaches fury))
        (item band "Band" "Gear/Ring.png" (accessory (burned fury-scroll)) "Odd." (price 9))"#;

const SKILLS: &str = r#"
        (spell rock "Rock" (rock 45) (mp 5) (learn 160) "A falling boulder.")
        (spell care "Care" (heal 30) (mp 4) (learn 120) "Leaf magic that heals.")
        (gain fury "Fury" (attack 3) (learn 100) "Hits harder, for good.")
        (steal steal "Steal" (mp 2) (learn 120) "Takes something.")
        (drain drain "Drain" (hit 50) (mp 1) "Heals the biter.")
        (tech spin "Spin" (hit 110) (zone spin) (mp 6) (learn 180) "Round and round.")
        (double wheel "Wheel" (of spin care) (heal 130) "Leaves that heal.")
        (double crash "Crash" (of spin rock) (hit 130) "Rocks that don't.")"#;

const CHARACTERS: &str = r#"
        (character hiro "Hiro" "NinjaBlue" (hp 64 100) (mp 10 10) (attack 12) (defense 8) (speed 10))
        (character rin "Rin" "Samurai" (hp 90 90) (mp 20 20) (attack 10) (defense 6) (speed 13))"#;

const CARDS: &str = r#"
        (row few (scales 14)
          (card slime-card "Slime" "Slime" (strength 1) (arrows e s) "Sticky." (becomes potion potion))
          (card rin-card "Rin" "Samurai" (strength 6) (arrows n ne e s sw w) "Rin's own card."
            unique (becomes potion potion)))"#;

const SONGS: &str = r#"
        (song lullaby "Lullaby" (notes a up right a up right) (beats 2 2 4 2 2 4) "Sleepy.")"#;

/// The test lists, leaked: tests only.
fn defs() -> Defs<'static> {
    let defs = Defs {
        items: Box::leak(items(ITEMS).unwrap().into_boxed_slice()),
        skills: Box::leak(skills(SKILLS).unwrap().into_boxed_slice()),
        cards: Box::leak(cards(CARDS).unwrap().into_boxed_slice()),
        characters: Box::leak(characters(CHARACTERS).unwrap().into_boxed_slice()),
        sounds: Box::leak(vec!["boom".to_string(), "item".to_string()].into_boxed_slice()),
        songs: Box::leak(songs(SONGS).unwrap().into_boxed_slice()),
        monsters: &[],
        consts: Box::leak(
            consts(r#"(const town "Ashby")"#)
                .unwrap()
                .into_boxed_slice(),
        ),
        dir: None,
        object: None,
    };
    let slime = r#"(monster slime "Slime" "Slime" (hp 5) (speed 3))"#;
    let monsters = monsters(slime, &mut Flags::default(), defs).unwrap();
    Defs {
        monsters: Box::leak(monsters.into_boxed_slice()),
        ..defs
    }
}

fn monsters_of(src: &str) -> Result<Vec<Monster>, String> {
    monsters(src, &mut Flags::default(), defs())
}

#[derive(Default)]
struct State {
    flags: Vec<bool>,
    items: [u8; 2],
    party: Vec<u16>,
    /// Answer to questions.
    answer: usize,
    /// The item picked when asked to.
    picked: u16,
    /// Items picked one after the other, before `picked`.
    picks: Vec<u16>,
    /// Whether fights are won, or lost.
    won: bool,
    lost: bool,
    /// Which of `(one-of …)` happens.
    one_of: usize,
    gold: u32,
    /// What names hold.
    held: [u32; 4],
    /// Whether anyone wears something cursed; what's worn.
    cursed: bool,
    worn: Vec<u16>,
}

/// What `n` comes to in `state`.
fn num(n: &Num, state: &State) -> u32 {
    let leaf = |n: Num| match n {
        Num::Int(n) => n,
        Num::Money => state.gold,
        Num::Grade | Num::Offered | Num::DiceLevel => 0,
        Num::Count(item) => u32::from(state.items[usize::from(item)]),
        Num::Held(name) => state.held[usize::from(name)],
        _ => 0,
    };
    n.value(&leaf).unwrap_or(0)
}

/// Runs a section, ignoring movement, and returns what was said.
fn run(script: &Script, entry: usize, state: &mut State) -> Vec<String> {
    let mut said = Vec::new();
    let mut pc = entry;
    for _ in 0..1000 {
        let jump = match &script.ops[pc] {
            Op::Say(text) | Op::Think(text) | Op::Page(text) => {
                said.push(text.to_string());
                None
            }
            Op::Set(f) | Op::Clear(f) => {
                state.flags[*f as usize] = matches!(script.ops[pc], Op::Set(_));
                None
            }
            Op::Hold(name, n) => {
                state.held[usize::from(*name)] = num(n, state);
                None
            }
            Op::Give(item, n) => {
                state.items[*item as usize] += num(n, state) as u8;
                None
            }
            Op::Take(item, n) => {
                state.items[*item as usize] -= num(n, state) as u8;
                None
            }
            Op::JumpIf {
                flag,
                value,
                target,
            } => (state.flags[*flag as usize] == *value).then_some(*target),
            Op::JumpIfHas {
                item,
                count,
                value,
                target,
            } => ((state.items[*item as usize] >= *count) == *value).then_some(*target),
            Op::JumpIfMember {
                member,
                value,
                target,
            } => (state.party.contains(member) == *value).then_some(*target),
            Op::JumpIfWorn {
                item,
                value,
                target,
            } => (state.worn.contains(item) == *value).then_some(*target),
            Op::JumpIfPicked {
                item,
                value,
                target,
            } => ((state.picked == *item) == *value).then_some(*target),
            Op::Warp(n) | Op::WakeAt(n) => {
                let Name::Place { map, point } = &script.names[usize::from(*n)] else {
                    panic!("{:?}", script.names);
                };
                said.push(format!("warp {map} {point}"));
                None
            }
            Op::JumpIfWon { value, target } => (state.won == *value).then_some(*target),
            Op::JumpIfLost { value, target } => (state.lost == *value).then_some(*target),
            Op::JumpIfFull { value, target } => {
                ((state.party.len() >= 3) == *value).then_some(*target)
            }
            Op::JumpIfCursed { value, target } => (state.cursed == *value).then_some(*target),
            Op::LiftCurse => {
                said.push("curse lifted".into());
                state.cursed = false;
                None
            }
            Op::OneOf(n) => Some((pc + 1 + state.one_of.min(usize::from(*n) - 1)) as u16),
            Op::TakeThing(defs::Thing::Picked, count) => {
                state.items[state.picked as usize] -= num(count, state) as u8;
                None
            }
            Op::Fight { npc, .. } => {
                said.push(format!("fight {npc}"));
                None
            }
            Op::Cards { who, .. } => {
                said.push(format!("cards {who}"));
                None
            }
            Op::GiveGold(gold) => {
                let gold = num(gold, state);
                said.push(format!("{gold} gold"));
                state.gold += gold;
                None
            }
            Op::TakeGold(gold) => {
                state.gold = state.gold.saturating_sub(num(gold, state));
                None
            }
            Op::JumpIfCompare {
                left,
                cmp,
                right,
                value,
                target,
            } => (cmp.holds(num(left, state), num(right, state)) == *value).then_some(*target),
            Op::Ask(text, otherwise) => {
                said.push(text.to_string());
                match (&script.ops[pc + 1 + state.answer], otherwise) {
                    (Op::Choice(_, target), _) | (_, Some(target)) => Some(*target),
                    (other, _) => panic!("expected a choice, got {other:?}"),
                }
            }
            Op::Join(member) => {
                state.party.push(*member);
                None
            }
            Op::Trap(text) => {
                said.push(format!("trap: {text}"));
                None
            }
            Op::Log(text) => {
                said.push(format!("log: {text}"));
                None
            }
            Op::Leave(member) => {
                state.party.retain(|m| m != member);
                None
            }
            Op::Use {
                items, otherwise, ..
            } if {
                if !state.picks.is_empty() {
                    state.picked = state.picks.remove(0);
                }
                !items.contains(&state.picked)
            } =>
            {
                match otherwise {
                    Some(target) => Some(*target),
                    None => return said,
                }
            }
            Op::Jump(target) => Some(*target),
            Op::End => return said,
            _ => None,
        };
        pc = jump.map_or(pc + 1, usize::from);
    }
    panic!("didn't end");
}

fn talk(src: &str, state: &mut State) -> Vec<String> {
    let mut names = Flags::default();
    let script = compile(src, &mut names, defs()).unwrap();
    state.flags.resize(names.names().len(), false);
    run(&script, script.talk.unwrap(), state)
}

fn err(src: &str) -> String {
    compile(src, &mut Flags::default(), defs()).unwrap_err()
}

/// `until` looks each tick till its condition holds; `(over event)` is of
/// an event the script triggers.
#[test]
fn waiting_for_something() {
    let src = "(on start (trigger go) (until (over go)) (until (calm)))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let over = |target| Op::JumpIfOver {
        event: "go",
        value: true,
        target,
    };
    assert_eq!(
        script.ops[..5],
        [
            Op::Trigger("go"),
            Op::Wait(1),
            over(4),
            Op::Jump(1),
            Op::Wait(1)
        ]
    );
    assert!(err("(on start (until (over gone)))").contains("does (trigger gone)"));
    assert!(err("(on start (until))").contains("wrong number"));
}

/// A code told, for the world check: by the last op of the text before it,
/// and nothing of its own.
#[test]
fn a_code_told() {
    let told = |src| compile(src, &mut Flags::default(), defs());
    let plain = told(r#"(on interact (say "Up, down."))"#).unwrap();
    let hinted = told(r#"(on interact (say "Up, down.") (hint code up down))"#).unwrap();
    assert_eq!(hinted.ops, plain.ops);
    assert_eq!(hinted.codes, [(0, &[3, 0][..])]);
    let first = told(r#"(on interact (hint code up down) (say "Up, down."))"#).unwrap_err();
    assert!(first.contains("right after the text"), "{first}");
    assert!(told(r#"(on interact (say "Up.") (hint code north))"#).is_err());
}

/// `(weight n …)`: a part of a `one-of` that comes up so many times as often.
#[test]
fn one_of_by_weight() {
    let script = compile(
        "(on touch (one-of (weight 2 (give potion)) (hide)))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    let to = |n: usize| match script.ops[n] {
        Op::Jump(to) => usize::from(to),
        op => panic!("{op:?}"),
    };
    assert_eq!(script.ops[0], Op::OneOf(3));
    assert!(matches!(script.ops[to(1)], Op::Give(..)));
    assert!((to(1), script.ops[to(3)]) == (to(2), Op::Hide));
    assert!(err("(on touch (one-of (weight 2)))").contains("weight n"));
    assert!(
        err("(on touch (one-of (weight 99 (hide)) (weight 99 (hide)) (weight 99 (hide))))")
            .contains("255")
    );
}

/// An item with a script, what it does used from the menu; taking itself
/// is no warning.
#[test]
fn an_item_has_a_script() {
    let src = r#"(item box "Box" "a.png" (on interact (take box) (give (box 2))) "It rattles.")"#;
    let items = items(src).unwrap();
    assert_eq!(items[0].effect, Effect::Script);
    let defs = Defs {
        items: &items,
        ..Defs::default()
    };
    let script = item_script(&items[0], &mut Flags::default(), defs).unwrap();
    let script = script.unwrap();
    assert!(script.talk.is_some() && script.warnings.is_empty());
    assert!(matches!(
        script.ops[..],
        [Op::Take(0, Num::Int(1)), Op::Give(0, Num::Int(2)), Op::End]
    ));
}

/// What A does at it, a word after the section's name; Y's is always the
/// same.
#[test]
fn what_a_does() {
    let hint = |src| compile(src, &mut Flags::default(), defs()).unwrap().hint;
    let rest = r#"(on interact "rest" (say "A bed."))"#;
    assert_eq!(hint(rest), Some("REST".into()));
    assert_eq!(hint(r#"(on interact (say "A bed."))"#), None);
    let hidden = r#"(on interact hidden (say "A loose brick."))"#;
    assert_eq!(hint(hidden), Some(String::new()));
    assert!(err(r#"(on interact secret (say "A bed."))"#).contains("line 1"));
    assert!(
        compile(
            r#"(on cast care "water" (say "Hm."))"#,
            &mut Flags::default(),
            defs()
        )
        .is_err()
    );
    assert!(err(r#"(on interact "slumber" (say "A bed."))"#).contains("5 letters"));
}

/// `(page …)`: its lines in one big window, each checked to fit.
#[test]
fn a_page_is_lines_that_fit() {
    let mut state = State::default();
    let said = talk(
        r#"(on interact (page "Credits" "" "Art: someone"))"#,
        &mut state,
    );
    assert_eq!(said, ["Credits\n\nArt: someone"]);
    let long = err(r#"(on interact (page "Nineteen letters!!!"))"#);
    assert!(long.contains("18 letters at most"), "{long}");
    let lines = (0..=PAGE_LINES)
        .map(|_| r#""a""#)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(err(&format!("(on interact (page {lines}))")).contains("arguments"));
}

/// A script and what it includes name each other's `(const …)`: a
/// test file at the bottom the script's, its tests those of what it
/// includes; the test file read on its own, as in the script.
#[test]
fn tests_name_the_whole_scripts_consts() {
    let dir = std::env::temp_dir().join(format!("script-consts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let talk = "(const no \"Not now\")\n(on interact (say \"{yes}\"))";
    std::fs::write(dir.join("talk.lisp"), talk).unwrap();
    let test = r#"(test "both" (answer "{no}") (answer "{yes}"))"#;
    std::fs::write(dir.join("x.test.lisp"), test).unwrap();
    let script = r#"(const yes "Sure")
(include "talk.lisp")
(test "mine" (answer "{no}"))
(include "x.test.lisp")"#;
    let answers = |tests: Vec<Test>| -> Vec<Vec<TestDoes>> {
        tests
            .into_iter()
            .map(|t| t.steps.into_iter().map(|s| s.does).collect())
            .collect()
    };
    let in_dir = Defs {
        dir: Some(&dir),
        ..defs()
    };
    assert!(compile(script, &mut Flags::default(), in_dir).is_ok());
    let (no, yes) = (
        TestDoes::Answer("Not now".into()),
        TestDoes::Answer("Sure".into()),
    );
    let found = super::tests(script, Some(&dir), Defs::default()).unwrap();
    assert_eq!(
        answers(found),
        [vec![no.clone()], vec![no.clone(), yes.clone()]]
    );
    let alone = super::tests(test, Some(&dir), Defs::default());
    assert!(alone.is_err_and(|e| e.contains("{no}")));
    let as_in = tests_as_in(test, Some(&dir), script, Some(&dir), Defs::default()).unwrap();
    assert_eq!(answers(as_in), [vec![no, yes]]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// `(test …)`: skipped compiling; read by [`tests`], its steps the
/// game plays or a script's, an `(expect …)` of what was said one of
/// the game's.
#[test]
fn tests_beside_the_script() {
    let src = r#"(on interact (say "Hi"))
(test "says hi"
  (map village)
  (give potion)
  (walk-to 3 4)
  (interact)
  (expect (not (said "Bye")))
  (expect (has potion))
  (press a 2))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert!(script.talk.is_some());
    let test = &super::tests(src, None, Defs::default()).unwrap()[0];
    assert_eq!(
        (test.name.as_str(), test.map.as_deref()),
        ("says hi", Some("village"))
    );
    let does: Vec<&TestDoes> = test.steps.iter().map(|s| &s.does).collect();
    assert_eq!(
        does,
        [
            &TestDoes::Script("(give potion)".into()),
            &TestDoes::WalkTo(Place::Tile(3, 4)),
            &TestDoes::Interact,
            &TestDoes::Said("Bye".into(), false),
            &TestDoes::Expect("(has potion)".into()),
            &TestDoes::Press(4, 2),
        ]
    );
    assert_eq!(test.steps[1].line, Pos::new(5, 3));
    let err = |src: &str| super::tests(src, None, Defs::default()).unwrap_err();
    assert!(err(r#"(test "t" (interact) (map village))"#).contains("first"));
    assert!(err(r#"(test "t" (press z))"#).contains("a button"));
    assert!(err(r#"(test "t" (interact 2))"#).contains("other arguments"));
}

/// `(expect cond)`: a trap naming the condition and its line, unless
/// it holds.
#[test]
fn expect_traps_unless() {
    let src = "(on interact\n  (expect (has potion 2)) (say \"Ok\"))";
    let mut state = State::default();
    assert_eq!(
        talk(src, &mut state),
        ["trap: line 2:3: expected (has potion 2)", "Ok"]
    );
    state.items[0] = 2;
    assert_eq!(talk(src, &mut state), ["Ok"]);
}

/// A thought, as said, names in it; not in a battle.
#[test]
fn thoughts() {
    let script = compile(
        r#"(on cast rock (think "Heavy, in {town}."))"#,
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    assert!(script.ops.contains(&Op::Think("Heavy, in Ashby.")));
    let wrong = monsters_of(
        r#"(monster m "M" "Slime" (hp 1) (attack 1) (defense 1) (speed 1) (ap 1) (gold 1) (on turn (think "Hm")))"#,
    );
    assert!(wrong.is_err());
}

/// Songs: their notes by button; taught, played after their notes,
/// `(knows-song …)` reads the song's flag; `(on song …)` an event of
/// its own.
#[test]
fn songs_taught_and_heard() {
    let lullaby = &defs().songs[0];
    assert_eq!(lullaby.notes, [4, 3, 2, 4, 3, 2]);
    assert_eq!(lullaby.beats, [2, 2, 4, 2, 2, 4]);
    let both = format!(
        "{SONGS} (song other \"Other\" (notes down a up right a up right) (beats 1 1 1 1 1 1 1) \"No.\")"
    );
    assert!(songs(&both).unwrap_err().contains("ends as lullaby"));
    assert!(songs(r#"(song s "S" (notes a b) (beats 1 1) "Two.")"#).is_err());
    let beats = r#"(song s "S" (notes a up x) (beats 1 1) "Short.")"#;
    assert!(songs(beats).unwrap_err().contains("a beat for each"));
    // In battle: a boost, or sleep.
    let song = |battle: &str| {
        songs(&format!(
            "(song s \"S\" (notes a up x) (beats 1 1 1) \"S.\" {battle})"
        ))
    };
    assert_eq!(song("").unwrap()[0].battle, None);
    let power = Some(SongEffect::Boost(Boost::Power));
    assert_eq!(song("(battle power)").unwrap()[0].battle, power);
    assert_eq!(
        song("(battle sleep)").unwrap()[0].battle,
        Some(SongEffect::Sleep)
    );
    assert!(song("(battle zoom)").is_err());
    let both = song("(map dance) (battle slow)").unwrap();
    assert_eq!(
        (both[0].map, both[0].battle),
        (Some(OnMap::Dance), Some(SongEffect::Slow))
    );
    assert!(song("(map dance) (map sleep)").is_err());
    let mut flags = Flags::default();
    let script = compile(
        "(on interact (teach-song lullaby) (when (knows-song lullaby) (say \"Yes\")))
             (on song lullaby (say \"Zzz\"))",
        &mut flags,
        defs(),
    )
    .unwrap();
    let flag = flags.id("song:lullaby");
    assert_eq!(script.ops[0], Op::Teach { song: 0, flag });
    assert!(matches!(script.ops[1], Op::JumpIf { flag: f, value: false, .. } if f == flag));
    assert_eq!(script.events[0].0, "song:lullaby");
    assert!(err("(on song nope (say \"a\"))").contains("no song nope"));
}

/// `(on song (notes …) …)`: a tune of the player's own heard, an event
/// by its notes; as many as a song has, in no song, no song in it.
/// Played in a test by its notes.
#[test]
fn tunes_heard() {
    let mut flags = Flags::default();
    let src = "(on song (left up up down right right) (say \"Open!\"))";
    let script = compile(src, &mut flags, defs()).unwrap();
    assert_eq!(script.events[0].0, "song:133022");
    assert!(err("(on song (left up) (say \"a\"))").contains("3 to 13 notes"));
    assert!(err("(on song (left b up) (say \"a\"))").contains("no note b"));
    // Lullaby: a up right a up right.
    for notes in [
        "up right a up right",
        "right a up",
        "down a up right a up right x",
    ] {
        let src = format!("(on song ({notes}) (say \"a\"))");
        assert!(err(&src).contains("run as lullaby's"), "{notes}");
    }
    let twice = "(on song (left up up) (say \"a\")) (on song (left up up) (say \"b\"))";
    assert!(err(twice).contains("twice"));
    let test = r#"(test "t" (play (left up up down)))"#;
    let test = &super::tests(test, None, Defs::default()).unwrap()[0];
    assert_eq!(test.steps[0].does, TestDoes::Tune(vec![1, 3, 3, 0]));
}

/// What `arg` says goes where is what the compiler takes there: an
/// unknown one's an error naming it, a known one isn't.
#[test]
fn args_are_what_the_compiler_takes() {
    let cases = [
        ((Some("give"), 0, None), Arg::Item, "(give {})", "potion"),
        ((Some("take"), 0, None), Arg::Item, "(take {})", "potion"),
        (
            (Some("ask-item"), 0, None),
            Arg::Item,
            "(ask-item {} \"?\" 1 2 3)",
            "potion",
        ),
        (
            (Some("describe"), 0, None),
            Arg::Item,
            "(describe {})",
            "potion",
        ),
        (
            (Some("get"), 0, None),
            Arg::Item,
            "(give-money (get {} price))",
            "potion",
        ),
        (
            (Some("get"), 1, None),
            Arg::Property,
            "(give-money (get potion {}))",
            "price",
        ),
        (
            (Some("kind"), 0, None),
            Arg::Kind,
            "(when (has (kind {})) (say \"a\"))",
            "food",
        ),
        (
            (Some("has"), 0, None),
            Arg::Item,
            "(when (has {}) (say \"a\"))",
            "potion",
        ),
        (
            (None, 0, Some("pick-item")),
            Arg::Item,
            "(pick-item \"What?\" ({} (say \"a\")))",
            "potion",
        ),
        ((Some("join"), 0, None), Arg::Character, "(join {})", "rin"),
        (
            (Some("in-party"), 0, None),
            Arg::Character,
            "(when (in-party {}) (say \"a\"))",
            "rin",
        ),
        (
            (Some("fight"), 1, None),
            Arg::Monster,
            "(fight foe {})",
            "slime",
        ),
        ((Some("sound"), 0, None), Arg::Sound, "(sound {})", "boom"),
        ((Some("emote"), 0, None), Arg::Emote, "(emote {})", "alert"),
        (
            (Some("emote"), 1, None),
            Arg::Character,
            "(emote love {})",
            "rin",
        ),
        (
            (Some("can-cast"), 0, None),
            Arg::Skill,
            "(when (can-cast {}) (say \"a\"))",
            "rock",
        ),
        (
            (Some("teach-song"), 0, None),
            Arg::Song,
            "(teach-song {})",
            "lullaby",
        ),
    ];
    for ((head, n, parent), kind, form, good) in cases {
        assert_eq!(arg(head, n, parent), Some(kind), "{form}");
        let src = |id: &str| format!("(on interact {})", form.replace("{}", id));
        // An unknown one: an error naming it, where it is.
        let wrong = src("nope-xyz");
        let at = format!("line 1:{}: ", wrong.find("nope-xyz").unwrap() + 1);
        let bad = compile(&wrong, &mut Flags::default(), defs()).unwrap_err();
        assert!(
            bad.contains("nope-xyz") && bad.starts_with(&at),
            "{form}: {bad}"
        );
        let fine = compile(&src(good), &mut Flags::default(), defs());
        assert!(fine.is_ok(), "{form}: {fine:?}");
    }
}

#[test]
fn ask_branches_and_join() {
    let src = r#"(on interact
            (when (in-party rin) (say "Let's go!") (end))
            (ask "Join?"
              ("Yes" (join rin) (say "Great."))
              ("No" (say "Shame.")))
            (say "Bye."))"#;
    let mut state = State {
        answer: 1,
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["Join?", "Shame.", "Bye."]);
    state.answer = 0;
    assert_eq!(talk(src, &mut state), ["Join?", "Great.", "Bye."]);
    assert_eq!(state.party, [1]);
    assert_eq!(talk(src, &mut state), ["Let's go!"]);
    talk("(on interact (leave rin))", &mut state);
    assert!(state.party.is_empty());
    let full = r#"(on interact (if (party-full) (say "No room.") (join rin)))"#;
    state.party = vec![0, 2, 3];
    assert_eq!(talk(full, &mut state), ["No room."]);
    assert_eq!(state.party, [0, 2, 3]);
}

/// A question's `else` is what B does, picking none of the choices; what
/// they do is fine then, the last one's too.
#[test]
fn ask_closed_by_b() {
    let src = r#"(on interact
            (ask "Pay?" ("Yes" (say "Paid.")) ("Half" (give key)) (else (say "Hm.")))
            (say "Bye."))"#;
    let mut state = State {
        answer: 2,
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["Pay?", "Hm.", "Bye."]);
    state.answer = 0;
    assert_eq!(talk(src, &mut state), ["Pay?", "Paid.", "Bye."]);
}

/// Money given and taken, and compared, as are items' counts.
#[test]
fn money_and_comparisons() {
    let src = r#"(on interact
            (if (>= (money) 5) (do (take-money 5) (say "paid")) (say "too poor"))
            (when (< (count potion) 1) (say "no potion")))"#;
    let mut state = State {
        gold: 6,
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["paid", "no potion"]);
    assert_eq!(state.gold, 1);
    state.items = [2, 0];
    assert_eq!(talk(src, &mut state), ["too poor"]);
    let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
    assert!(err("(on interact (when (> (gold) 1) (end)))").contains("expected a number"));
    assert!(err("(on interact (when (> (+ 1) 1) (end)))").contains("expected a number"));
}

/// `(cursed)` and `(lift-curse)`, for the frog.
/// A `here:` name holds a number, worked out and compared as any other, or
/// an item; one kind of thing, in every script there is.
#[test]
fn names_that_hold_something() {
    let src = r#"(on interact
            (set here:bid 20)
            (set here:bid (+ here:bid 5))
            (when (= here:bid 25) (say "More."))
            (give-money here:bid))"#;
    let mut state = State::default();
    assert_eq!(talk(src, &mut state), ["More.", "25 gold"]);

    let mut flags = Flags::default();
    let mut ops = |src: &str| compile(src, &mut flags, defs()).map(|script| script.ops);
    let lot = r#"(on interact (clear here:lot) (set here:lot key) (describe here:lot)
            (give here:lot) (give-money (get here:lot price)))"#;
    let held = [
        Op::Hold(0, Num::Int(0)),
        Op::HoldItem(0, Thing::Item(2)),
        Op::Describe(0),
        Op::GiveThing(Thing::Held(0), Num::Int(1)),
        Op::GiveGold(Num::Of(defs::Property::Price, Thing::Held(0), 0)),
        Op::End,
    ];
    assert_eq!(ops(lot).unwrap(), held);
    // One written out is known already; without a price it's 0.
    let known = ops(
        "(on interact (describe key) (give-money (get potion price)) (give-money (get key price)))",
    );
    let known = known.unwrap();
    assert_eq!(known[0], Op::Say("Opens a door."));
    assert_eq!(known[1..3], [30, 0].map(|n| Op::GiveGold(Num::Int(n))));
    // One kind of thing.
    let mut wrong = |src: &str| ops(src).unwrap_err();
    assert!(wrong("(on interact (set here:lot 5))").contains("holds an item, not a number"));
    assert!(wrong("(on interact (set here:lot))").contains("holds an item, it isn't set or not"));
    assert!(
        wrong("(on interact (set here:on) (set here:on 5))").contains("is set or not elsewhere")
    );
    assert!(wrong("(on interact (set bid 5))").contains("only a here: or self: name"));
    assert!(wrong("(on interact (set here:bid ham))").contains("expected"));
}

/// An object's own, `self:name`, each object its own: set or not, a number
/// or an item, and asked whether it holds anything; so may be a `here:` name
/// that holds something. On no map, nobody has any.
#[test]
fn names_of_an_object() {
    let on = |id: &str| Object {
        id: id.to_string(),
        ..Object::default()
    };
    let (one, other) = (on("village:45"), on("village:46"));
    let mut flags = Flags::default();
    let mut ops = |src: &str, object| {
        let defs = Defs { object, ..defs() };
        compile(src, &mut flags, defs).map(|script| script.ops)
    };
    let src =
        "(on interact (when self:met (clear self:met) (end)) (set self:met) (set self:day (day)))";
    let met = |held: u16, day: u16| {
        vec![
            Op::JumpIfCompare {
                left: Num::Held(held),
                cmp: Cmp::Gt,
                right: Num::Int(0),
                value: false,
                target: 3,
            },
            Op::Hold(held, Num::Int(0)),
            Op::End,
            Op::Hold(held, Num::Int(1)),
            Op::Hold(day, Num::Day),
            Op::End,
        ]
    };
    assert_eq!(ops(src, Some(&one)).unwrap(), met(0, 1));
    assert_eq!(ops(src, Some(&other)).unwrap(), met(2, 3));
    let once = ops(r#"(on interact (once self:met (say "Hi.")))"#, Some(&one)).unwrap();
    assert!(once.contains(&Op::Hold(0, Num::Int(1))), "{once:?}");
    // One that holds an item, whatever asks about it first.
    let item =
        "(on interact (when self:lot (give (self:lot 2)) (clear self:lot)) (set self:lot key))";
    let held = ops(item, Some(&one)).unwrap();
    assert!(
        held.contains(&Op::GiveThing(Thing::Held(4), Num::Int(2))),
        "{held:?}"
    );
    assert!(
        ops(
            "(on interact (when here:lot (describe here:lot)) (set here:lot key))",
            None
        )
        .is_ok()
    );
    let wrong = ops("(on interact (set self:lot))", Some(&one)).unwrap_err();
    assert!(
        wrong.contains("holds an item, it isn't set or not"),
        "{wrong}"
    );
    let wrong = ops("(on interact (tomorrow self:met))", Some(&one)).unwrap_err();
    assert!(wrong.contains("it isn't set or not"), "{wrong}");
    let wrong = ops("(on interact (set self:met))", None).unwrap_err();
    assert!(
        wrong.contains("only an object on a map has its own"),
        "{wrong}"
    );
    assert!(err("(on interact (wait (day 3)))").contains("expected"));
}

/// Someone else's to do, up to its end, then the script goes on; nothing in
/// it leaves it.
#[test]
fn with_someone_else() {
    let src = "(on interact (loop (with Frog (hop) (stance down)) (break)) (hide))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let ops = [
        Op::With {
            npc: "Frog",
            end: 4,
        },
        Op::Hop(None),
        Op::Stance(Some(Pose::Down)),
        Op::End,
        Op::Jump(6),
        Op::Jump(0),
        Op::Hide,
        Op::End,
    ];
    assert_eq!(script.ops, ops);
    let wrong = |body: &str| err(&format!("(on interact (loop {body} (wait 5)))"));
    assert!(wrong("(with Frog (break))").contains("break outside a loop"));
    assert!(wrong("(with Frog (end))").contains("ends only that"));
    assert!(wrong("(with Frog (with Owl (hop)))").contains("in another"));
    assert!(wrong("(with Frog)").contains("wrong number of arguments"));
}

/// A number in a bubble, over the NPC or the leader, or none.
#[test]
fn numbers_in_bubbles() {
    let src = "(on interact (bubble (money)) (bubble 5 party) (bubble))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let bubble = |number, leader| Op::Bubble { number, leader };
    let ops = [
        bubble(Some(Num::Money), false),
        bubble(Some(Num::Int(5)), true),
        bubble(None, false),
        Op::End,
    ];
    assert_eq!(script.ops, ops);
    assert!(err("(on interact (bubble 5 rin))").contains("(bubble n party)"));
}

#[test]
fn curses() {
    let src = r#"(on interact (if (cursed) (do (lift-curse) (say "lifted")) (say "clean")))"#;
    let mut state = State {
        cursed: true,
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["curse lifted", "lifted"]);
    assert_eq!(talk(src, &mut state), ["clean"]);
    let monster = r#"(monster g "G" "G" (hp 1) (speed 1) (on turn (lift-curse)))"#;
    assert!(monsters_of(monster).is_err());
}

/// A monster's routines: the unnamed one and named ones, each name
/// once, each starting a random while in.
#[test]
fn routines_by_name() {
    let kind = |routines: &str| {
        monsters_of(&format!(
            r#"(monster g "G" "G" (hp 1) (speed 1) {routines})"#
        ))
    };
    let g = kind("(routine (wander 2)) (routine sleepy (doze 600))").unwrap();
    let names: Vec<_> = g[0].routines.iter().map(|(n, _)| n.as_deref()).collect();
    assert_eq!(names, [None, Some("sleepy")]);
    assert!(g[0].routines[1].1.contains("(one-of (wait 1)"));
    assert!(kind("(routine a (wander 2)) (routine a (wait 1))").is_err());
    assert!(kind("(routine a (fly 2))").is_err());
}

/// Arithmetic: from the left, never below 0; dividing by 0 is a
/// mistake.
#[test]
fn arithmetic() {
    let src = r#"(on interact
            (take-money (- (money) 5))
            (give-money (* (count potion) 10 2))
            (when (= (money) (+ 5 40)) (say "right"))
            (when (> (- 1 2 3) 0) (say "below 0"))
            (when (= (/ 7 2) 3) (say "rounds down"))
            (when (= (% 7 5) 2) (say "what's left")))"#;
    let mut state = State {
        gold: 12,
        items: [2, 0],
        ..State::default()
    };
    assert_eq!(
        talk(src, &mut state),
        ["40 gold", "right", "rounds down", "what's left"]
    );
    let by_0 = Num::Calc(Calc::Div, &Num::Int(1), &Num::Int(0));
    assert_eq!(by_0.value(&|n| num(&n, &state)), None);
    let script = compile(
        "(on interact (give-money (- (money) 5)))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    assert_eq!(
        script.ops[script.talk.unwrap()],
        Op::GiveGold(Num::Calc(Calc::Sub, &Num::Money, &Num::Int(5)))
    );
}

/// Runes in one piece are items after the single ones, wherever they're written,
/// called as they sound; turned round they're the same.
#[test]
fn runes_in_one_piece() {
    let ring = r#"(item ring "Ring" "r.png" (accessory (defense 1)) "")"#;
    let mut all = items(&format!("(joined rt rw bx) {ring} (joined yo yd)")).unwrap();
    add_runes(&mut all);
    let ids: Vec<&str> = all.iter().map(|item| item.id.as_str()).collect();
    assert_eq!(ids[..2], ["ring", "rune-rt"]);
    assert_eq!(ids[1 + Rune::COUNT..], ["rune-rt-rw-bx", "rune-yo-yd"]);
    let fire = &all[1 + Rune::COUNT];
    assert_eq!((fire.name.as_str(), fire.joined.len()), ("Ramizo", 3));
    let wrong = |src: &str| items(src).unwrap_err();
    assert!(wrong("(joined rt)").contains("joined"));
    assert!(wrong("(joined rt qq)").contains("sign's"));
    assert!(wrong("(joined rt rw rx ro rd)").contains("two runes to 4"));
    assert!(wrong("(joined rt rw) (joined rw rt)").contains("already"));
    // A bent one's rows.
    let bent = items(r#"(joined "rt .." "rw rx") (joined ".. rt" "rw rx")"#).unwrap();
    let ids = bent.iter().map(|item| item.id.as_str());
    assert_eq!(ids.collect::<Vec<_>>(), ["rune-rt-rwrx", "rune-_rt-rwrx"]);
    assert_eq!(bent[0].name, "Ramizo");
    for apart in [
        r#""rt .." ".. rx""#,
        r#"".. rt" ".. rx""#,
        r#""rt ..""#,
        r#"".. .." "rt rw""#,
    ] {
        assert!(
            wrong(&format!("(joined {apart})")).contains("bent piece"),
            "{apart}"
        );
    }
    let turned = r#"(joined "rt .." "rw rx") (joined "rw rt" "rx ..")"#;
    assert!(wrong(turned).contains("already"));
}

/// A weapon has a board for each slot nothing's burned into, other gear one if it's
/// given: three rows or four, of two places.
#[test]
fn boards_for_runes() {
    let gear = |gear: &str| {
        let items = items(&format!(r#"(item g "G" "g.png" {gear} "")"#))?;
        Ok::<_, String>(items[0].boards.len())
    };
    let board = r###"(board "#b" "##" "y#")"###;
    assert_eq!(gear(&format!("(armor (defense 1) {board})")), Ok(1));
    assert_eq!(gear(&format!("(accessory {board})")), Ok(1));
    assert_eq!(gear("(accessory (defense 1))"), Ok(0));
    let two = |kind| gear(&format!("({kind} {board} {board})"));
    assert_eq!(two("weapon (attack 1) (slots 2)"), Ok(2));
    assert!(two("weapon (attack 1) (slots 1)").is_err() && two("accessory").is_err());
    let short = gear(r###"(accessory (board "#b" "##"))"###).unwrap_err();
    assert!(short.contains("three rows"), "{short}");
}

/// A skill's runes are its scroll's too, and what they say is what's laid by hand
/// to come to it, the first that says it. What nobody's to copy fits on no board,
/// and no scroll teaches it.
#[test]
fn skills_in_runes() {
    let read = |runes: &str| {
        let src = format!(
            r#"(tech cut "Cut" (hit 130) (mp 2) (runes "yw .." "yt .." "yx ..") "")
               (tech slash "Slash" (hit 90) (mp 2) {runes} "")"#
        );
        skills(&src).map(|skills| skills[1].clone())
    };
    let said = |runes: &str| read(runes).unwrap().written.map(|said| said.to_string());
    let give = r#"(runes "rt ro" "rw rd" "rx")"#;
    assert_eq!(said(give).as_deref(), Some("fire give"));
    assert_eq!(said(r#"(runes "bw" "bt" "bx")"#), None, "as Cut is");
    assert_eq!(said(r#"(runes "rt rp" "rw" "rx")"#), None, "by itself");
    let long = r#"(uncopyable) (runes "rt rw rx" "rp rd" "ro rx rp")"#;
    let skill = read(long).unwrap();
    assert!(skill.uncopyable && skill.written.is_none() && skill.runes.len() == 3);
    let wrong = |runes: &str| read(runes).unwrap_err();
    assert!(wrong(r#"(runes "rt rw rx")"#).contains("fit on no board"));
    assert!(wrong(r#"(runes "rt rw")"#).contains("don't say one thing"));
    assert!(wrong(&format!("(uncopyable) {give}")).contains("fit on a board"));
    assert!(wrong(r#"(uncopyable) (runes "rt rw rw")"#).contains("aren't all words"));
    assert!(wrong(r#"(runes "rt rz")"#).contains("expected (runes"));
    let learnt = long.replace("(runes", "(learn 9) (runes");
    assert!(wrong(&learnt).contains("nobody learns"));

    let scroll = || items(r#"(item a "A" "a.png" scroll "" (teaches slash))"#).unwrap();
    let mut written = scroll();
    burn_in(&mut written, &[read(give).unwrap()]).unwrap();
    assert_eq!(written[0].runes.len(), 3);
    let wrong = burn_in(&mut scroll(), &[skill]).unwrap_err();
    assert!(wrong.contains("which is (uncopyable)"), "{wrong}");
}

/// Scrolls burned into an accessory are its stats: alone, with its own,
/// or as its second; only gains to attack, defense or speed, two stats
/// at most, and only dark scrolls in weapons.
#[test]
fn burned_into_accessories() {
    let skills = skills(
            r#"(gain fury "Fury" (attack 3) (learn 1) "") (gain wall "Wall" (defense 6) (learn 1) "")
               (gain life "Life" (max-hp 15) (learn 1) "") (spell rock "Rock" (rock 9) (mp 1) (learn 1) "")"#,
        )
        .unwrap();
    let scrolls = r#"(item fury-scroll "F" "f.png" scroll "" (teaches fury))
            (item wall-scroll "W" "w.png" scroll "" (teaches wall))
            (item life-scroll "L" "l.png" scroll "" (teaches life))
            (item rock-scroll "R" "r.png" scroll "" (teaches rock))
            (item dark-scroll "D" "d.png" scroll "" (curse (blood 2)))
            (item twice-scroll "T" "t.png" scroll "" (ap-times 2))
            (item heal-scroll "H" "h.png" (heal 40) "" (teaches rock) (passive (hp 10)))
            (item leak-scroll "Lk" "l.png" scroll "" (bad (leak 3)) (purifies rock-scroll))
            (item sloth-scroll "S" "s.png" scroll "" (bad (speed -3)) (purifies rock-scroll))"#;
    let gear = |gear: &str| {
        let mut items = items(&format!(r#"{scrolls} (item g "G" "g.png" {gear} "")"#))?;
        burn_in(&mut items, &skills)?;
        let g = items.pop().unwrap();
        Ok::<_, String>((g.effect, g.also, g.slots))
    };
    let ring = |stat, n, also| Ok((Effect::Equip(Slot::Accessory, stat, n), also, 1));
    assert_eq!(
        gear("(accessory (burned wall-scroll))"),
        ring(Stat::Defense, 6, None)
    );
    assert_eq!(
        gear("(accessory (defense 2) (burned wall-scroll))"),
        ring(Stat::Defense, 8, None)
    );
    let speedy = gear("(accessory (speed 1) (burned wall-scroll))");
    assert_eq!(speedy, ring(Stat::Speed, 1, Some((Stat::Defense, 6))));
    let two = gear("(accessory (burned fury-scroll wall-scroll))").unwrap();
    let twice = (
        Effect::Equip(Slot::Accessory, Stat::Attack, 3),
        Some((Stat::Defense, 6)),
        2,
    );
    assert_eq!(two, twice);
    let err = |g| gear(g).unwrap_err();
    assert!(err("(accessory (speed 1) (defense 1) (burned fury-scroll))").contains("two stats"));
    // HP, a passive: nothing of theirs is a stat.
    for good in ["life-scroll", "heal-scroll"] {
        let worn = gear(&format!("(accessory (burned {good}))"));
        assert_eq!(worn, ring(Stat::Defense, 0, None), "{good}");
    }
    assert!(err("(accessory (burned rock-scroll))").contains("can't be burned in"));
    assert!(err("(accessory (burned fury-scroll fury-scroll wall-scroll))").contains("2 at most"));
    assert!(err("(accessory (burned fury-scroll) (speed 1))").contains("expected"));
    assert!(err("(armor (burned fury-scroll))").contains("expected"));
    assert!(err("(weapon (attack 1) (slots 1) (burned fury-scroll))").contains("can't be"));
    assert!(gear("(weapon (attack 1) (slots 1) (burned dark-scroll))").is_ok());
    // More AP: weapons only, and only scrolls.
    assert!(gear("(weapon (attack 1) (slots 2) (burned twice-scroll))").is_ok());
    assert!(err("(accessory (burned twice-scroll))").contains("can't be burned in"));
    let wrong = items(r#"(item a "A" "a.png" (heal 1) "" (ap-times 2))"#).unwrap_err();
    assert!(wrong.contains("only a scroll"), "{wrong}");
    // How many teach a monster: only of what teaches.
    let lesson = items(r#"(item a "A" "a.png" scroll "" (teaches x) (lesson 8))"#);
    assert_eq!(lesson.unwrap()[0].lesson, Some(8));
    let wrong = items(r#"(item a "A" "a.png" (heal 1) "" (lesson 8))"#).unwrap_err();
    assert!(wrong.contains("only a scroll that teaches"), "{wrong}");
    // The runes it's written in, only a scroll's, and if it teaches, the skill's.
    let runes = items(r#"(item a "A" "a.png" scroll "" (ap-times 2) (runes "rt .." ".. yp"))"#);
    let [red, yellow] = ["rt", "yp"].map(defs::Rune::named);
    assert_eq!(runes.unwrap()[0].runes, [[red, None], [None, yellow]]);
    let wrong = items(r#"(item a "A" "a.png" scroll "" (ap-times 2) (runes "rt"))"#).unwrap_err();
    assert!(wrong.contains("two places"), "{wrong}");
    for wrong in ["(heal 1) \"\"", "scroll \"\" (teaches x)"] {
        let src = format!(r#"(item a "A" "a.png" {wrong} (runes "rt .."))"#);
        let wrong = items(&src).unwrap_err();
        assert!(wrong.contains("teaches nothing has (runes"), "{wrong}");
    }
    // One with a passive makes up for a bad one.
    assert!(gear("(accessory (burned heal-scroll leak-scroll))").is_ok());
    let passive = |what: &str| {
        let src = format!(r#"(item a "A" "a.png" scroll "" (teaches x) (passive {what}))"#);
        items(&src).map(|items| items[0].passive.unwrap())
    };
    assert_eq!(passive("(resist fire)"), Ok(Passive::Resist(Spell::Fire)));
    assert_eq!(passive("(boost haste)"), Ok(Passive::Boost(Boost::Haste)));
    assert_eq!(passive("(mirror 25)"), Ok(Passive::Mirror(25)));
    assert_eq!(passive("(scan)"), Ok(Passive::Scan));
    assert_eq!(passive("(steal)"), Ok(Passive::Steal));
    assert!(passive("(resist leaf)").is_err() && passive("(luck 2)").is_err());
    let alone = items(r#"(item a "A" "a.png" scroll "" (passive (hp 10)))"#);
    assert!(alone.is_err(), "teaches nothing");
    // Bad gear: the good scroll's gain, a bad one's penalty besides,
    // whichever is first; a Leak is the game's.
    let anklet = (
        Effect::Equip(Slot::Accessory, Stat::Defense, 6),
        Some((Stat::Speed, -3)),
        2,
    );
    assert_eq!(
        gear("(accessory (burned sloth-scroll wall-scroll))"),
        Ok(anklet)
    );
    let band = (Effect::Equip(Slot::Accessory, Stat::Attack, 3), None, 2);
    assert_eq!(
        gear("(accessory (burned fury-scroll leak-scroll))"),
        Ok(band)
    );
    assert!(err("(accessory (burned leak-scroll))").contains("a good one beside it"));
    assert!(err("(accessory (speed 2) (burned sloth-scroll))").contains("lowers what"));
    assert!(err("(weapon (attack 1) (slots 1) (burned leak-scroll))").contains("can't be"));
    // The Lotus Charm's: a slot, nothing burned.
    let charm = (Effect::Equip(Slot::Accessory, Stat::Defense, 0), None, 1);
    assert_eq!(gear("(accessory (slots 1))"), Ok(charm));
    assert!(err("(accessory (slots 2))").contains("1..=1"));
    assert!(err("(accessory (slots 1) (burned wall-scroll))").contains("not both"));
    assert!(err("(accessory (burned wall-scroll) (slots 1))").contains("expected"));
}

/// A bad scroll: a penalty, attack, defense or speed down or a Leak, and
/// a scroll that teaches to purify into; only a scroll, unsold.
#[test]
fn bad_scrolls() {
    let rock = r#"(item rock-scroll "R" "r.png" scroll "" (teaches rock))"#;
    let bad = |src: &str| items(&format!("{rock} {src}"));
    let leak = bad(r#"(item l "L" "l.png" scroll "" (bad (leak 3)) (purifies rock-scroll))"#);
    let leak = leak.unwrap().pop().unwrap();
    assert_eq!(leak.bad, Some(Bad::Leak(3)));
    assert_eq!(leak.purifies.as_deref(), Some("rock-scroll"));
    let slow = bad(r#"(item s "S" "s.png" scroll "" (bad (speed -3)) (purifies rock-scroll))"#);
    assert_eq!(slow.unwrap()[1].bad, Some(Bad::Stat(Stat::Speed, -3)));
    let err = |src| bad(src).unwrap_err();
    assert!(err(r#"(item l "L" "l.png" scroll "" (bad (leak 3)))"#).contains("(purifies"));
    assert!(
        err(r#"(item l "L" "l.png" scroll "" (bad (luck -1)) (purifies rock-scroll))"#)
            .contains("expected")
    );
    assert!(
        err(r#"(item l "L" "l.png" scroll "" (bad (speed 2)) (purifies rock-scroll))"#)
            .contains("-99..=-1")
    );
    assert!(
        err(r#"(item l "L" "l.png" (heal 1) "" (bad (leak 3)) (purifies rock-scroll))"#)
            .contains("only a scroll")
    );
    assert!(
        err(r#"(item l "L" "l.png" scroll "" (bad (leak 3)) (purifies l))"#)
            .contains("isn't a scroll that teaches")
    );
    assert!(
        err(
            r#"(item l "L" "l.png" scroll "" (teaches rock) (bad (leak 3)) (purifies rock-scroll))"#
        )
        .contains("(bad …)")
    );
}

/// Call, and Call★ once it's mastered; who comes by a card, and who along;
/// and a scroll only some learn from, or whoever's at home in something.
#[test]
fn calling_monsters() {
    let list = skills(
        r#"(call c "Call" (mp 0) (learn 9) (master 40) "C.")
        (wake w "Call" (of c) (mp 0) "W.")"#,
    )
    .unwrap();
    assert_eq!(
        (list[0].kind, list[0].mp, list[0].anim()),
        (Kind::Call, 0, Some("call"))
    );
    assert_eq!(list[0].master.map(|m| m.points()), Some(40));
    assert_eq!(
        (list[1].kind, list[1].anim()),
        (Kind::Wake { of: 0 }, Some("call"))
    );
    let card = |rest: &str| {
        let card = format!(r#"(card a "A" "S" (strength 3) (arrows n) "x" (becomes a b) {rest})"#);
        cards(&format!("(row r (scales 9) {card})"))
    };
    let calls = |rest: &str| card(rest).unwrap()[0].calls.clone();
    assert!(calls("").is_empty());
    assert_eq!(calls("(calls flam)"), ["flam"]);
    assert_eq!(calls("(calls cyclops flam flam) unique").len(), 3);
    assert!(card("(calls cyclops flam flam flam)").is_err());
    // Or what it does, and nobody comes.
    let does = card("(does stew (fire* 300))").unwrap()[0].does.clone();
    assert_eq!(does, [("stew".into(), None), ("fire*".into(), Some(300))]);
    assert!(card("(does)").is_err());
    assert!(card("(calls flam) (does stew)").is_err());
    let only = |effect: &str| {
        items(&format!(
            r#"(item a "A" "a.png" {effect} "x" (teaches c) (only hana))"#
        ))
    };
    assert_eq!(
        only("scroll").unwrap()[0].only,
        Some(Only::One("hana".into()))
    );
    assert!(only("(heal 5)").unwrap_err().contains("only a scroll"));
    let home = |home: &str| {
        let src = format!(r#"(item a "A" "a.png" scroll "x" (teaches c) (only ({home} 30)))"#);
        items(&src).map(|items| items[0].only.clone())
    };
    assert_eq!(home("leaf").unwrap(), Some(Only::Home(None, 30)));
    let fire = Some(Only::Home(Some(Spell::Fire), 30));
    assert_eq!(home("fire").unwrap(), fire);
    assert!(home("sea").unwrap_err().contains("or leaf"));
}

/// Card, mastered by points, and its redeeming star: of a Card skill
/// before it that can be mastered.
#[test]
fn card_and_redeeming() {
    let card = r#"(card c "C" (mp 4) (learn 9) (master 12) "C.")"#;
    let list = skills(&format!(
        r#"{card} (redeem r "C" (of c) (mp 1) (rank 2) "R.")"#
    ));
    let list = list.unwrap();
    assert_eq!(
        (list[0].kind, list[1].kind),
        (Kind::Card, Kind::Redeem { of: 0 })
    );
    assert_eq!((list[1].mp, list[1].rank, list[1].learn), (1, 2, 0));
    let err = |src: &str| skills(src).unwrap_err();
    assert!(err(r#"(redeem r "C" (of c) (mp 1) "R.")"#).contains("isn't a card skill"));
    let unmastered = r#"(card c "C" (mp 4) (learn 9) "C.") (redeem r "C" (of c) (mp 1) "R.")"#;
    assert!(err(unmastered).contains("(master n)"));
    assert!(err(&format!(r#"{card} (redeem r "C" (mp 1) "R.")"#)).contains("(of card)"));
    // Scan★ the same, beside Scan.
    let scan = r#"(scan s "S" (mp 1) (learn 9) (master 6) "S.")"#;
    let list = skills(&format!(r#"{scan} (reveal r "S" (of s) (mp 1) "R.")"#)).unwrap();
    assert_eq!(list[1].kind, Kind::Reveal { of: 0 });
    assert!(
        err(&format!(r#"{card} (reveal r "S" (of c) (mp 1) "R.")"#)).contains("isn't a scan skill")
    );
}

/// Stealing: a skill mastered by points alone; a monster's own steal
/// list; a monster stealing, which an NPC can't.
#[test]
fn stealing() {
    let list = skills(r#"(steal s "S" (mp 2) (learn 9) (master 99) "S.")"#).unwrap();
    assert_eq!(list[0].kind, Kind::Steal);
    let better = Master::Better {
        points: 99,
        power: 100,
        rank: None,
    };
    assert_eq!(list[0].master, Some(better));
    let src = r#"(monster t "T" "T" (hp 1) (mp 9) (speed 1) (steal potion 20) (steal medipack 5)
                 (on turn (skill steal)))"#;
    let thief = &monsters_of(src).unwrap()[0];
    let steals = [("potion".to_owned(), 20), ("medipack".to_owned(), 5)];
    assert_eq!(thief.steals, steals);
    assert!(thief.script.ops.contains(&Op::Skill(3)));
    let err = compile("(on interact (skill steal))", &mut Flags::default(), defs()).unwrap_err();
    assert!(err.contains("monsters"), "{err}");
}

/// The skills a monster's script uses, each once, wherever: what it knows
/// called. Those that make no sense for one, refused, as unknown ones; and
/// Drain, a skill nobody learns.
#[test]
fn monsters_skills() {
    let monster = |script: &str| {
        monsters_of(&format!(
            r#"(monster m "M" "S" (hp 1) (mp 9) (speed 1) {script})"#
        ))
    };
    let both = "(on hit (skill drain last)) (on turn (when (alone) (skill rock)) (skill drain))";
    let all = skills(SKILLS).unwrap();
    let mut known = monster(both).unwrap()[0].skills(&all);
    known.sort();
    assert_eq!(known, [0, 4]);
    assert_eq!(monster("(on turn (attack))").unwrap()[0].skills(&all), []);
    // With the MP for each.
    let dry = r#"(monster m "M" "S" (hp 1) (mp 4) (speed 1) (on turn (skill rock)))"#;
    assert!(
        monsters_of(dry)
            .unwrap_err()
            .contains("(mp n) of 5 or more, for its rock")
    );
    // A double that heals, with another: not a skill of its own.
    let wheel = monster("(on turn (skill wheel) (skill spin))").unwrap();
    assert_eq!(wheel[0].skills(&all), [5]);
    let err = |script: &str| monster(script).unwrap_err();
    assert!(err("(on turn (skill fury))").contains("can't use fury"));
    assert!(err("(on turn (skill crash))").contains("can't use crash"));
    assert!(err("(on turn (skill bite))").contains("no skill bite"));
    assert!(err("(on turn (skill))").contains("wrong number"));
    assert!(err("(on turn (skill rock 60))").contains("wrong number"));
    assert_eq!(monster("(timed 70)").unwrap()[0].timed, 70);
    assert!(monster("(timed 0)").is_err());
    // Those it knows besides, for when it's called.
    let mut known = monster("(knows care spin) (on turn (skill rock))").unwrap()[0].skills(&all);
    known.sort();
    assert_eq!(known, [0, 1, 5]);
    assert!(err("(knows fury)").contains("no skill fury"));
    assert!(err("(knows bite)").contains("no skill bite"));
    let cover = &skills(r#"(cover c "C" (mp 8) "C.")"#).unwrap()[0];
    assert_eq!((cover.kind, cover.mp, cover.learn), (Kind::Cover, 8, 0));
    let forage = &skills(r#"(forage f "F" (mp 2) "F.")"#).unwrap()[0];
    assert_eq!((forage.kind, forage.mp, forage.learn), (Kind::Forage, 2, 0));
    for (who, allies) in [("anyone", false), ("allies", true)] {
        let mime = &skills(&format!(r#"(mime m "M" (of {who}) (mp 0) "M.")"#)).unwrap()[0];
        assert_eq!((mime.kind, mime.learn), (Kind::Mime { allies }, 0));
    }
    assert!(skills(r#"(mime m "M" (of nobody) (mp 0) "M.")"#).is_err());
    let spell = &skills(r#"(spell s "S" (rock 9) (mp 8) "S.")"#).unwrap()[0];
    assert_eq!((spell.kind, spell.learn), (Kind::Spell(Spell::Rock, 9), 0));
    let recall = |of: &str| skills(&format!(r#"{SKILLS} (recall r "R" (of {of}) (mp 8) "R.")"#));
    let last = recall("rock").unwrap().pop().unwrap();
    assert_eq!((last.kind, last.learn), (Kind::Recall { of: 0 }, 0));
    assert_eq!(last.anim(), Some("call"));
    assert!(recall("care").unwrap_err().contains("isn't a spell"));
    let drain = &all[4];
    assert_eq!((drain.kind, drain.mp, drain.learn), (Kind::Drain(50), 1, 0));
    assert_eq!(drain.anim(), Some("claw"));
    assert!(skills(r#"(drain d "D" (mp 1) "D.")"#).is_err());
}

/// A blow held back: what breaks it, an element, a blow or both; learnt or,
/// without (learn n), a monster's.
#[test]
fn charges() {
    let charge = |broken: &str, learn: &str| {
        skills(&format!(
            r#"(charge c "C" (hit 250) (broken {broken}) (mp 5) {learn} (rank 4) "C.")"#
        ))
        .map(|list| (list[0].kind, list[0].learn))
    };
    let kind = |element, blow| Kind::Charge {
        hit: 250,
        element,
        blow,
    };
    let rock = Some(Spell::Rock);
    assert_eq!(charge("rock 8", ""), Ok((kind(rock, Some(8)), 0)));
    assert_eq!(charge("rock", ""), Ok((kind(rock, None), 0)));
    assert_eq!(charge("1", "(learn 9)"), Ok((kind(None, Some(1)), 9)));
    assert_eq!(charge("", ""), Ok((kind(None, None), 0)));
    for wrong in ["rock fire", "8 9", "mud", "0"] {
        assert!(charge(wrong, "").is_err(), "{wrong}");
    }
    let coil = r#"(stance s "S" (answer 150) (mp 3) (rank 2) "S.")"#;
    assert_eq!(skills(coil).unwrap()[0].kind, Kind::Stance(150));
    assert!(skills(r#"(stance s "S" (hit 150) (mp 3) "S.")"#).is_err());
    let strike = r#"(tech t "T" (hit 1) (mp 1) "T.")"#;
    // One nobody learns: a weapon's own.
    assert_eq!(skills(strike).unwrap()[0].learn, 0);
}

/// How a monster strikes, bites and saps, each its own anim.
#[test]
fn monsters_anims() {
    let monster = |anims: &str| {
        let stats = "(hp 1) (attack 1) (defense 1) (speed 1) (ap 1) (gold 1)";
        monsters_of(&format!(r#"(monster m "M" "S" {stats} {anims})"#))
    };
    let own = &monster("(anim arms) (anim sap ink) (anim drain bite)").unwrap()[0];
    let named = [&own.anim, &own.sap_anim, &own.drain_anim];
    assert_eq!(
        named.map(|n| n.as_deref().unwrap()),
        ["arms", "ink", "bite"]
    );
    assert!(
        monster("(anim heal ink)")
            .unwrap_err()
            .contains("(anim sap")
    );
}

/// A monster's own flags, its turn, passing, and sections for being
/// hit and for each element cast at it.
#[test]
fn monster_flags_turns_and_reactions() {
    let src = r#"(monster g "G" "G" (hp 1) (mp 9) (speed 1)
            (on turn
              (when self:charging (clear self:charging) (skill rock))
              (when (= (turn) 3) (set self:charging) (say "Gathering...") (pass))
              (attack))
            (on hit (when (chance 50) (set self:angry)))
            (on element ice (when self:charging (clear self:charging) (say "Broken!"))))"#;
    let m = &monsters_of(src).unwrap()[0];
    let ops = &m.script.ops;
    assert!(ops.contains(&Op::SetSelf(0)) && ops.contains(&Op::ClearSelf(0)));
    assert!(ops.contains(&Op::SetSelf(1)) && ops.contains(&Op::Pass));
    assert!(ops.iter().any(|op| matches!(
        op,
        Op::JumpIfCompare {
            left: Num::Turn,
            ..
        }
    )));
    // Its own flags' jumps land on ops, not labels.
    let self_jump = ops.iter().find_map(|op| match op {
        Op::JumpIfSelf { target, .. } => Some(*target),
        _ => None,
    });
    let after = ops.iter().position(|op| *op == Op::Skill(0)).unwrap() + 1;
    assert_eq!(self_jump.map(usize::from), Some(after), "to after the when");
    assert!(m.script.hit.is_some());
    assert!(m.script.elements[Spell::Ice as usize].is_some());
    assert!(m.script.elements[Spell::Fire as usize].is_none());
    let err = |src: &str| monsters_of(src).unwrap_err();
    let monster = |body: &str| format!(r#"(monster g "G" "G" (hp 1) (mp 9) (speed 1) {body})"#);
    assert!(err(&monster("(on turn (set charging))")).contains("self:charging"));
    assert!(err(&monster("(on turn (when (> (money) 1) (pass)))")).contains("(money"));
    assert!(err(&monster("(on element heal (pass))")).contains("fire …), or ice"));
    assert!(err(&monster("(on cast ice (pass))")).contains("(on element fire …)"));
    // Aimed: the last word.
    let aimed =
        monster("(on item potion (skill care giver)) (on turn (skill rock random) (attack last))");
    let ops = &monsters_of(&aimed).unwrap()[0].script.ops;
    for pair in [
        [Op::Aim(Aim::Giver), Op::Skill(1)],
        [Op::Aim(Aim::Random), Op::Skill(0)],
        [Op::Aim(Aim::Last), Op::Attack(100)],
    ] {
        assert!(ops.windows(2).any(|w| w == pair), "{pair:?}");
    }
    assert!(monsters_of(&monster("(on turn (defend giver))")).is_err());
    // A harder strike, and a bubble, over itself only.
    let warned = monster("(on turn (when self:up (attack 250 last)) (set self:up) (emote alarm))");
    let ops = &monsters_of(&warned).unwrap()[0].script.ops;
    let strike = [Op::Aim(Aim::Last), Op::Attack(250)];
    assert!(ops.windows(2).any(|w| w == strike), "{ops:?}");
    assert!(ops.iter().any(|op| matches!(op, Op::Emote(_, None))));
    assert!(err(&monster("(on turn (emote alarm rin))")).contains("wrong number"));
    // Becoming, summoning and splitting, any monster, defined later too.
    let src = r#"(monster a "A" "A" (hp 1) (speed 1)
              (on turn (become b) (become b full) (summon b) (split) (split full)))
            (monster b "B" "B" (hp 1) (speed 1))"#;
    let ops = &monsters_of(src).unwrap()[0].script.ops;
    for op in [
        Op::Become {
            monster: 1,
            full: false,
        },
        Op::Become {
            monster: 1,
            full: true,
        },
        Op::Summon(1),
        Op::Split { full: false },
        Op::Split { full: true },
    ] {
        assert!(ops.contains(&op), "{op:?}");
    }
    assert!(monsters_of(&monster("(on turn (become nobody))")).is_err());
    let used = monster("(on turn (use potion) (use potion last))");
    let ops = &monsters_of(&used).unwrap()[0].script.ops;
    assert!(
        ops.windows(2)
            .any(|w| w == [Op::Aim(Aim::Last), Op::UseOwn(0)])
    );
    assert!(
        monsters_of(&monster("(on turn (use key))"))
            .unwrap_err()
            .contains("(use")
    );
    assert!(monsters_of(&monster("(on turn (summon g full))")).is_err());
    let compile = |src: &str| compile(src, &mut Flags::default(), defs());
    assert!(
        compile("(on interact (set self:x))")
            .unwrap_err()
            .contains("only an object")
    );
    assert!(compile("(on interact (when (= (turn) 1) (end)))").is_err());
    assert!(compile("(on interact (pass))").is_err());
}

/// `{icon id}` in what's said, asked, answered or on a page is a button's
/// key or an item's icon, a character each that takes two letters' room;
/// anywhere else it's refused, as is what there's none of.
#[test]
fn pictures_in_text() {
    let compiled = |src: &str| compile(src, &mut Flags::default(), defs());
    let x = defs::BUTTONS.iter().position(|&b| b == "x").unwrap();
    let key = Picture::Button(x).char();
    let first = &defs().items[0].id;
    let item = Picture::Item(0).char();
    let src = format!(
        r#"(const go "{{icon x}} Go")
        (on interact
          (say "Press {{icon x}}, or {{icon {first}}}.")
          (page "{{icon x}}")
          (ask "{{icon x}}?" ("{{go}}") ("No")))"#
    );
    let ops = compiled(&src).unwrap().ops;
    let said = |op: &Op| match op {
        Op::Say(text) | Op::Page(text) | Op::Ask(text, _) | Op::Choice(text, _) => Some(*text),
        _ => None,
    };
    let texts: Vec<&str> = ops.iter().filter_map(said).collect();
    let expected = [
        format!("Press {key}, or {item}."),
        key.to_string(),
        format!("{key}?"),
        format!("{key} Go"),
        "No".to_owned(),
    ];
    assert_eq!(texts, expected);
    // As tests read it.
    let test = r#"(test "a" (interact) (answer "{icon x} Go"))"#;
    let steps = &tests(test, None, defs()).unwrap()[0].steps;
    assert!(format!("{steps:?}").contains(&format!("{:?}", format!("{key} Go"))));
    // Two letters' room: 18 of them fill a page's line.
    let page = |n: usize| {
        compiled(&format!(
            r#"(on interact (page "{}"))"#,
            "{icon x}".repeat(n)
        ))
    };
    assert!(page(9).is_ok());
    assert!(page(10).unwrap_err().contains("this is 20"));
    // A rune's, by its letters.
    let rune = compiled(r#"(on interact (say "{icon rt}{icon yp}"))"#).unwrap();
    let [red, yellow] = ["rt", "yp"].map(|id| Picture::Rune(defs::Rune::named(id).unwrap()).char());
    assert_eq!(said(&rune.ops[0]), Some(&*format!("{red}{yellow}")));
    let none = compiled(r#"(on interact (say "{icon nope}"))"#);
    assert!(none.unwrap_err().contains("unknown name {icon nope}"));
    let goal = compiled(r#"(on interact (goal "Go" "Press {icon x}."))"#);
    assert!(goal.unwrap_err().contains("only in what's said"));
}

/// `{highlight …}` in text is between two characters that take no room,
/// names and pictures in it written out; on a map only.
#[test]
fn highlights_in_text() {
    let compiled = |src: &str| compile(src, &mut Flags::default(), defs());
    let said = |text: &str| compiled(&format!(r#"(on interact (say "{text}"))"#));
    let [on, off] = HIGHLIGHT;
    let up = Picture::Button(3).char();
    let ops = said("To {highlight {town}, {icon up}}, {rin}.")
        .unwrap()
        .ops;
    let expected = format!("To {on}Ashby, {up}{off}, Rin.");
    assert!(matches!(ops[0], Op::Say(text) if text == expected));
    let full = format!("{{highlight {}}}", "a".repeat(18));
    assert!(compiled(&format!(r#"(on interact (page "{full}"))"#)).is_ok());
    let err = |text: &str| said(text).unwrap_err();
    assert!(err("{highlight }").contains("expected {highlight"));
    assert!(err("{highlight a {highlight b}}").contains("not one in another"));
    assert!(err("{highlight a {nobody}}").contains("unknown name {nobody}"));
    assert!(err("{highlight a {rin}").contains("without"));
    let goal = compiled(r#"(on interact (goal "Go" "{highlight Up}."))"#);
    assert!(goal.unwrap_err().contains("only in what's said"));
    let battle = r#"(monster m "M" "S" (hp 1) (speed 1) (on turn (say "{highlight Up}.")))"#;
    let refused = monsters_of(battle).unwrap_err();
    assert!(refused.contains("in a battle"), "{refused}");
}

/// `{id}` in text: a name from `consts.lisp`, or a character's.
#[test]
fn names_in_text() {
    let src = r#"(on interact (say "Hi from {town}, {rin}!"))"#;
    assert_eq!(talk(src, &mut State::default()), ["Hi from Ashby, Rin!"]);
    let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
    assert!(err(r#"(on interact (say "{nobody}"))"#).contains("unknown name {nobody}"));
    assert!(err(r#"(on interact (say "{town"))"#).contains("without"));
    assert!(consts(r#"(const a "A") (const a "B")"#).is_err());
    assert!(consts(r#"(const a "A") (on talk)"#).is_err());
}

/// A script's own `(const …)`: for its text, before `consts.lisp`'s,
/// and its tests' text; not for another file's.
#[test]
fn a_scripts_own_names() {
    let src = r#"(const hello "Hello from {town}?")
            (const town "Here")
            (on interact (say "{hello}"))
            (test "greets" (talk) (expect (said "{hello}")) (expect (said "{rin}")))"#;
    assert_eq!(talk(src, &mut State::default()), ["Hello from Ashby?"]);
    let test = &tests(src, None, defs()).unwrap()[0];
    assert_eq!(
        test.steps[1].does,
        TestDoes::Said("Hello from Ashby?".into(), true)
    );
    assert_eq!(test.steps[2].does, TestDoes::Said("Rin".into(), true));
    let other = r#"(on interact (say "{hello}"))"#;
    let err = compile(other, &mut Flags::default(), defs()).unwrap_err();
    assert!(err.contains("unknown name {hello}"));
}

/// `(worn item)`: someone wears it.
#[test]
fn worn_gear() {
    let src = r#"(on interact (if (worn potion) (say "Worn") (say "Not")))"#;
    let mut state = State::default();
    assert_eq!(talk(src, &mut state), ["Not"]);
    state.worn = vec![0];
    assert_eq!(talk(src, &mut state), ["Worn"]);
}

/// A choice offered only (when …) or (unless …): the question once for
/// each way the guards go.
#[test]
fn guarded_choices() {
    let src = r#"(on interact
            (ask "Play?"
              (when (party-full) ("Full" (say "full")))
              (unless (in-party rin) ("Alone" (say "alone")))
              ("Leave" (say "bye"))))"#;
    let mut state = State::default();
    assert_eq!(talk(src, &mut state), ["Play?", "alone"]);
    state.party = vec![1];
    assert_eq!(talk(src, &mut state), ["Play?", "bye"]);
    state.party = vec![0, 2, 3];
    assert_eq!(talk(src, &mut state), ["Play?", "full"]);
    state.answer = 1;
    assert_eq!(talk(src, &mut state), ["Play?", "alone"]);
    let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
    let only = r#"(on interact (ask "?" (when a ("A")) (when b ("B"))))"#;
    assert!(err(only).contains("1 to"));
    let many = r#"(on interact (ask "?" (when a ("A")) (when b ("B")) (when c ("C")) (when d ("D")) ("E")))"#;
    assert!(err(many).contains("at most"));
    // Items to pick the same way.
    let src = r#"(on interact (pick-item (when ready (potion (say "p"))) (medipack (say "m"))))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let offered: Vec<&[u16]> = (script.ops.iter())
        .filter_map(|op| match *op {
            Op::Use { items, .. } => Some(items),
            _ => None,
        })
        .collect();
    assert_eq!(offered, [&[0, 1][..], &[1]]);
    let pair = r#"(on interact (pick-item (when ready ((potion medipack) (say "p")))))"#;
    assert!(err(pair).contains("pair"));
}

#[test]
fn character_list() {
    let list = characters(CHARACTERS).unwrap();
    assert_eq!(
        (list[1].name.as_str(), list[1].hp, list[1].max_mp),
        ("Rin", 90, 20)
    );
    assert!(
        characters(r#"(character x "X" "Y" (hp 5 1))"#)
            .unwrap_err()
            .contains("hp")
    );
    assert!(characters("").is_err());
    assert!(
        characters(r#"(character x "X" "Y" (hp 1 1))"#)
            .unwrap_err()
            .contains("speed")
    );
    let slime =
        &monsters_of(r#"(monster slime "Slime" "Slime" (hp 30) (speed 6) (ap 6))"#).unwrap()[0];
    assert_eq!((slime.hp, slime.speed, slime.ap, slime.gold), (30, 6, 6, 0));
    assert_eq!(slime.luck, LUCK);
    let lucky = monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (luck 3))"#).unwrap();
    assert_eq!(lucky[0].luck, 3);
    assert!(
        monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (lucky 3))"#)
            .unwrap_err()
            .contains("lucky")
    );
    let snake = monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (inflicts poison 25))"#);
    let snake_of_it = &snake.unwrap()[0];
    assert_eq!(snake_of_it.inflicts, Some((Status::Poison, 25)));
    let tough = r#"(monster x "X" "X" (hp 1) (speed 1) (immune ice) (immune status))"#;
    let tough = &monsters_of(tough).unwrap()[0];
    assert!(tough.no_status && !snake_of_it.no_status);
    assert_eq!(tough.element, Some((Affinity::Immune, Spell::Ice)));
    let mud = monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (immune mud))"#);
    assert!(mud.unwrap_err().contains("fire, ice"));
    let odd = monsters_of(r#"(monster x "X" "X" (hp 1) (speed 1) (inflicts envy 25))"#);
    assert!(odd.unwrap_err().contains("poison"));
    let src = r#"(monster b "B" "B" (hp 9) (mp 9) (speed 1) (music "Fight") (boss)
                 (on turn (when (alone 5) (say "Rise!") (pass)) (if (chance 40) (skill drain) (attack)))
                 (on attacked (unless (alone) (skill rock)) (when (chance 50) (skill care)) (when (chance 5) (use rock-scroll)) (defend))
                 (on dead (drop potion 100) (when (hp-below 50) (attack))))"#;
    let boss = &monsters_of(src).unwrap()[0];
    assert_eq!((boss.music.as_deref(), boss.boss), (Some("Fight"), true));
    let script = &boss.script;
    assert!(script.turn.is_some() && script.attacked.is_some() && script.dead.is_some());
    assert!(script.ops.contains(&Op::Drop {
        item: 0,
        chance: 100
    }));
    for op in [Op::Skill(0), Op::Skill(1), Op::UseOwn(3), Op::Defend] {
        assert!(script.ops.contains(&op), "{op:?}");
    }
    assert_eq!((slime.music.as_deref(), slime.boss), (None, false));
    // What it makes of an element: one at most, a scroll to use.
    let src = r#"(monster f "F" "F" (hp 9) (speed 1) (absorb fire))"#;
    let flam = &monsters_of(src).unwrap()[0];
    assert_eq!(flam.element, Some((Affinity::Absorb, Spell::Fire)));
    let home = |says: &str| {
        let src = format!(r#"(monster f "F" "F" (hp 9) (speed 1) {says})"#);
        monsters_of(&src).map(|m| m[0].affinity)
    };
    assert_eq!(home("").unwrap(), None);
    assert_eq!(home("(affinity)").unwrap(), Some([0; 5]));
    let mut cold = [0; 5];
    (cold[Spell::Ice as usize], cold[4]) = (20, -5);
    assert_eq!(home("(affinity (ice 20) (leaf -5))").unwrap(), Some(cold));
    assert!(
        home("(affinity (mud 3))")
            .unwrap_err()
            .contains("no element mud")
    );
    let twice = r#"(monster f "F" "F" (hp 9) (speed 1) (immune ice) (absorb fire))"#;
    assert!(monsters_of(twice).unwrap_err().contains("element already"));
    let src = r#"(monster f "F" "F" (hp 9) (speed 1) (on turn (use key)))"#;
    assert!(monsters_of(src).unwrap_err().contains("or a scroll"));
    assert_eq!(slime.script, Script::default());
    let monster_err = |script: &str| {
        let src = format!(r#"(monster b "B" "B" (hp 9) (speed 1) {script})"#);
        monsters_of(&src).unwrap_err()
    };
    assert!(monster_err("(on turn (walk up 1))").contains("monsters can't (walk"));
    let long = format!("(on turn (say \"{}\") (attack))", "a".repeat(41));
    assert!(monster_err(&long).contains("40 letters"));
    // A theft, and getting away.
    let src =
        r#"(monster b "B" "B" (hp 9) (speed 1) (on turn (snatch potion)) (on dead (retreat)))"#;
    let ops = &monsters_of(src).unwrap()[0].script.ops;
    assert!(ops.contains(&Op::Snatch(0)) && ops.contains(&Op::Retreat));
    assert!(err("(on interact (retreat))").contains("is for monsters"));
    // Running away is a monster's; a rare kind must be one.
    assert!(err("(on interact (flee))").contains("is for monsters"));
    let rare =
        r#"(monster a "A" "A" (hp 9) (speed 1) (rare b 5)) (monster b "B" "B" (hp 9) (speed 1))"#;
    assert_eq!(monsters_of(rare).unwrap()[0].rare, Some(("b".into(), 5)));
    let rare = r#"(monster a "A" "A" (hp 9) (speed 1) (rare zz 5))"#;
    assert!(monsters_of(rare).unwrap_err().contains("no monster zz"));
    // What it does with an item given it, once each item: ending the
    // battle and triggering an event, only a monster's.
    let sweet = r#"(monster a "A" "A" (hp 9) (speed 1)
            (on item medipack (end-battle) (trigger yum)) (on item potion (attack)))"#;
    let script = &monsters_of(sweet).unwrap()[0].script;
    let starts: Vec<&str> = script.items.iter().map(|(i, _)| i.as_str()).collect();
    assert_eq!(starts, ["medipack", "potion"]);
    let at = script.items[0].1;
    assert_eq!(script.ops[at..at + 2], [Op::EndBattle, Op::Trigger("yum")]);
    let twice = r#"(monster a "A" "A" (hp 9) (speed 1) (on item potion) (on item potion))"#;
    assert!(monsters_of(twice).unwrap_err().contains("defined twice"));
    let sweet = r#"(monster a "A" "A" (hp 9) (speed 1) (on item cake))"#;
    assert!(monsters_of(sweet).unwrap_err().contains("no item cake"));
    assert!(err("(on interact (end-battle))").contains("is for monsters"));
    // One drop each, so the rarest come first; sure ones go anywhere.
    let drops = "(on dead (drop key 100) (drop slime-card 2) (drop potion 30) (drop medipack 100))";
    assert!(monsters_of(&format!(r#"(monster b "B" "B" (hp 9) (speed 1) {drops})"#)).is_ok());
    assert!(
        monster_err("(on dead (drop potion 30) (drop slime-card 2))")
            .contains("list drops rarest first")
    );
    assert!(monster_err("(on interact (say \"Hi\"))").contains("expected (on turn"));
    assert!(err("(on interact (attack))").contains("is for monsters"));
    assert!(err("(on interact (skill rock))").contains("is for monsters"));
    assert!(monster_err("(on turn (sleep))").contains("monsters can't (sleep"));
    // What it offers the party to do: once, out of the way of the rest.
    let offers = r#"(monster b "B" "B" (hp 9) (speed 1) (point c) (point d secret)
            (on turn (offer "talk" party (dispel) (boost guard 9) (heal)) (when (point c) (attack)) (defend)))
        (monster c "C" "C" (hp 9) (speed 1)) (monster d "D" "D" (hp 9) (speed 1))"#;
    let b = &monsters_of(offers).unwrap()[0];
    assert_eq!(b.points, [("c".into(), false), ("d".into(), true)]);
    let offer = Op::Offer {
        word: "TALK",
        who: None,
        at: defs::Offered::Party,
        end: 5,
    };
    let boost = Op::Boost {
        boost: Boost::Guard,
        turns: 9,
    };
    assert_eq!(
        b.script.ops[..5],
        [offer, Op::Dispel, boost, Op::Heal, Op::End]
    );
    let unless = Op::JumpIfPoint {
        monster: 1,
        value: false,
        target: 7,
    };
    assert_eq!(
        b.script.ops[5..],
        [unless, Op::Attack(100), Op::Defend, Op::End]
    );
    assert!(monster_err("(point zz)").contains("no monster zz"));
    assert!(monster_err("(on turn (offer \"TALK\" party))").contains("does nothing"));
    assert!(monster_err("(on turn (offer \"TALK\" zz (heal)))").contains("monster zz"));
    assert!(err("(on interact (offer \"TALK\" party (heal)))").contains("is for monsters"));
    assert!(err("(on interact (when (alone) (say \"x\")))").contains("expected a flag"));
    assert!(
        err("(on interact (join kai))").contains("unknown character kai (characters: hiro, rin)")
    );
    assert!(err(r#"(on interact (ask "Q?" ("Only one")))"#).contains("wrong number"));
    assert!(err("(on interact (sound bang))").contains("unknown sound bang (sounds: boom, item)"));
    let errand = |args: &str| err(&format!("(on interact (errand x {args}))"));
    assert!(errand("\"Hi\" potion").contains("expected (errand id"));
    assert!(errand("\"Hi\" rope \"Get it.\"").contains("unknown item rope"));
    assert!(errand("\"Fifteen letters\" potion \"Hi.\"").contains("14 letters at most"));
    let long = "\"Hi\" potion \"One two three four five six seven eight nine ten.\"";
    assert!(errand(long).contains("more than 2 lines"));
    assert!(err("(on interact (hum (a b c)))").contains("no note b"));
    let code = |arms: &str| err(&format!("(on interact (code \"?\" {arms}))"));
    assert!(code("((up b) (end))").contains("no button b"));
    assert!(code("((up a) (end)) ((up) (end))").contains("must be as long"));
    assert!(code("((up a) (end)) ((up a) (end))").contains("the same code twice"));
    assert!(code("((a a a a a a a a a) (end))").contains("1 to 8 buttons"));
    assert!(code("(else (end))").contains("a code to enter"));
    assert!(code("(else (end)) ((up) (end))").contains("expected ((up down"));
    assert!(err("(on interact (hum a))").contains("expected (hum"));
    let rude =
        r#"(character x "Long Name" "Y" (refuses "Not this one, not in a thousand years!"))"#;
    assert!(characters(rude).unwrap_err().contains("40 at most"));
    let geared =
        &characters(r#"(character x "X" "Y" (hp 1 1) (speed 1) (gear sai gi))"#).unwrap()[0];
    assert_eq!(geared.gear, ["sai", "gi"]);
    let key = &super::items(r#"(item rope "Rope" "x.png" key "A rope.")"#).unwrap()[0];
    assert_eq!(key.effect, Effect::Key);
    // A golden dish: a stat for good.
    let gold = r#"(item g "G" "x.png" (grow speed 1) "Gold.")"#;
    assert_eq!(
        super::items(gold).unwrap()[0].effect,
        Effect::Grow(Growth::Stat(Stat::Speed), 1)
    );
    assert!(
        super::items(r#"(item g "G" "x.png" (grow luck 1) "G.")"#)
            .unwrap_err()
            .contains("(grow")
    );
    // A dish's boost, after its price or before.
    let dish = r#"(item sushi "Sushi" "x.png" (heal 80) "Fresh." (boost haste) (price 90))"#;
    let dish = &super::items(dish).unwrap()[0];
    assert_eq!((dish.boost, dish.price), (Some(Boost::Haste), Some(90)));
    let whole = r#"(item ramen "Ramen" "x.png" (heal full) "All." (boost guard))"#;
    assert_eq!(super::items(whole).unwrap()[0].boost, Some(Boost::Guard));
    let mind = r#"(item g "G" "x.png" (grow max-mp 5) "")"#;
    assert_eq!(
        super::items(mind).unwrap()[0].effect,
        Effect::Grow(Growth::MaxMp, 5)
    );
    let boost_err = |item: &str| super::items(item).unwrap_err();
    assert!(
        boost_err(r#"(item r "R" "x.png" key "R." (boost haste))"#).contains("only what heals")
    );
    assert!(
        boost_err(r#"(item r "R" "x.png" (heal 1) "R." (boost zoom))"#).contains("(boost haste")
    );
    let fond = r#"(character x "X" "Y" (hp 1 1) (speed 1) (favorite sushi))"#;
    assert_eq!(
        characters(fond).unwrap()[0].favorite.as_deref(),
        Some("sushi")
    );
}

/// (take-spell …) asks for spells, their scrolls with them; a branch
/// each.
#[test]
fn casting_spells() {
    let mut flags = Flags::default();
    let src = r#"(on interact (when (can-cast rock) (take-spell)))
            (on cast (take-spell (rock (say "smash")) (care (say "grow")) (else (say "no"))))"#;
    let script = compile(src, &mut flags, defs()).unwrap();
    assert!(matches!(
        script.ops[0],
        Op::JumpIfCanCast {
            spell: 0,
            value: false,
            ..
        }
    ));
    // (take-spell) goes on to the (on cast …) section, an event.
    assert_eq!(script.ops[1], Op::Jump(3));
    assert_eq!(script.events, [(CAST_EVENT.to_owned(), 3)]);
    let Op::AskCast {
        spells,
        scrolls,
        otherwise,
    } = &script.ops[3]
    else {
        panic!("{:?}", script.ops[3]);
    };
    assert_eq!((*spells, *scrolls), (&[0, 1][..], &[3][..]));
    assert!(otherwise.is_some());
    let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
    assert!(err("(on interact (take-spell (fury)))").contains("no spell fury"));
    assert!(err("(on interact (take-spell (else)))").contains("needs a spell"));
    assert!(err("(on interact (take-spell))").contains("needs an (on cast"));
    assert!(err("(on cast (end)) (on cast (end))").contains("twice"));
}

/// (steals …) in (on cast steal …): what they have, each with its chance,
/// a line each, and what they do when they catch someone at it. Its scroll
/// isn't asked for.
#[test]
fn stealing_from_people() {
    let src = r#"(on cast steal (steals (tries 2) (potion 60) (potion 60) (slime-card 5) (money 120 40)
            (else (say "Hey!"))) (say "Bye."))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let Op::Steals { pockets, caught } = script.ops[0] else {
        panic!("{:?}", script.ops);
    };
    let things = [
        (Loot::Item(0), 60),
        (Loot::Item(0), 60),
        (Loot::Card(0), 5),
        (Loot::Gold(120), 40),
    ];
    assert_eq!((pockets.tries, pockets.things), (2, &things[..]));
    assert_eq!(script.ops[usize::from(caught)], Op::Say("Hey!"));
    assert_eq!(script.ops[1], Op::Jump(3));
    assert_eq!(script.ops[3], Op::Say("Bye."));
    let steal = |op: &Op| match *op {
        Op::AskCast {
            spells, scrolls, ..
        } => (spells, scrolls) == (&[3], &[]),
        _ => false,
    };
    assert!(script.ops.iter().any(steal), "{:?}", script.ops);
    // Three tries, and a word for it, unless it says.
    let script = compile(
        "(on cast steal (steals (potion 1)))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    assert!(matches!(script.ops[0], Op::Steals { pockets, .. } if pockets.tries == TRIES));
    assert_eq!(script.ops[2], Op::Say("Couldn't steal."));
    let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
    assert!(err("(on cast steal (steals))").contains("1 to 16 things"));
    assert!(err("(on cast steal (steals (potion 0)))").contains("line 1"));
    assert!(err("(on cast steal (steals (potion 9)) (steals (potion 9)))").contains("twice"));
    assert!(err("(on cast steal (steals (hat 9)))").contains("unknown item hat"));
}

/// How something went was `(won)` or `(lost)` once.
#[test]
fn won_is_now_success() {
    let won = err("(on interact (fight foo slime) (when (won) (say \"Ha!\")))");
    assert!(won.contains("(won) is now (success)"), "{won}");
    let lost = err("(on interact (fight foo slime) (unless (lost) (say \"Ha!\")))");
    assert!(lost.contains("(lost) is now (failure)"), "{lost}");
}

/// (affinity …) moves how at home whoever does it is, as in party.lisp.
#[test]
fn moving_affinities() {
    let src = "(on interact (affinity (leaf -5) (ice 3)))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let sways: Vec<Op> = (script.ops.into_iter())
        .filter(|op| matches!(op, Op::Sway { .. }))
        .collect();
    let ice = Spell::Ice as u8;
    assert_eq!(
        sways,
        [
            Op::Sway { home: ice, by: 3 },
            Op::Sway {
                home: LEAF as u8,
                by: -5
            }
        ]
    );
}

/// (on cast spell …) sections, one per spell: one question for them
/// all, Y's too, then on to the spell's section.
#[test]
fn a_section_per_spell() {
    let mut flags = Flags::default();
    let src = r#"(on interact (take-spell))
            (on cast rock (say "smash"))
            (on cast care (say "grow"))
            (on cast else (say "no"))"#;
    let script = compile(src, &mut flags, defs()).unwrap();
    let (_, ask) = script.events[0];
    assert_eq!(script.events[0].0, CAST_EVENT);
    assert_eq!(script.ops[0], Op::Jump(ask as u16));
    let Op::AskCast {
        spells,
        scrolls,
        otherwise: Some(otherwise),
    } = &script.ops[ask]
    else {
        panic!("{:?}", script.ops[ask]);
    };
    assert_eq!((*spells, *scrolls), (&[0, 1][..], &[3][..]));
    assert_eq!(script.ops[usize::from(*otherwise)], Op::Say("no"));
    let Op::JumpIfPicked {
        item: 1,
        value: true,
        target,
    } = script.ops[ask + 2]
    else {
        panic!("{:?}", script.ops[ask + 2]);
    };
    assert_eq!(script.ops[usize::from(target)], Op::Say("grow"));
    let err = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap_err();
    assert!(err("(on cast rock) (on cast rock)").contains("twice"));
    assert!(err("(on cast else)").contains("needs an (on cast spell"));
    assert!(err("(on cast rock) (on cast (end))").contains("both"));
}

/// An NPC's (on event name …) sections, each once.
#[test]
fn events() {
    let mut flags = Flags::default();
    let src = r#"(on event yum (when (enough-cards) (say "cards"))) (on event yuck)"#;
    let script = compile(src, &mut flags, defs()).unwrap();
    let events: Vec<_> = script
        .events
        .iter()
        .map(|(e, at)| (e.as_str(), *at))
        .collect();
    assert_eq!(events, [("yum", 0), ("yuck", 3)]);
    assert!(matches!(
        script.ops[0],
        Op::JumpIfCards { value: false, .. }
    ));
    let all = compile("(on interact (when (all-cards) (end)))", &mut flags, defs()).unwrap();
    assert!(matches!(
        all.ops[0],
        Op::JumpIfAllCards {
            card: None,
            value: false,
            ..
        }
    ));
    let one = compile(
        "(on interact (when (has-card slime-card) (end)))",
        &mut flags,
        defs(),
    );
    assert!(matches!(
        one.unwrap().ops[0],
        Op::JumpIfAllCards {
            card: Some(_),
            value: false,
            ..
        }
    ));
    let twice = compile("(on event a) (on event a)", &mut flags, defs());
    assert!(twice.unwrap_err().contains("defined twice"));
}

/// (break) leaves the loop it's in, going on after it.
#[test]
fn break_leaves_a_loop() {
    let src = r#"(on interact
            (loop (say "again") (when done (break)) (set done))
            (say "out"))"#;
    assert_eq!(talk(src, &mut State::default()), ["again", "again", "out"]);
    let mut flags = Flags::default();
    let err = compile("(on interact (break))", &mut flags, defs()).unwrap_err();
    assert!(err.contains("break outside a loop"), "{err}");
}

#[test]
fn if_with_flags() {
    let src = r#"(on interact (if met (say "again") (do (say "hello") (set met))))"#;
    let mut state = State::default();
    assert_eq!(talk(src, &mut state), ["hello"]);
    assert_eq!(talk(src, &mut state), ["again"]);
}

/// prop:name is the object's property name, one word, number or
/// "text"; one that isn't there, or a fragment, fails.
#[test]
fn props_are_words() {
    let props = [
        ("own".to_string(), "here:a-dry".to_string()),
        ("other".to_string(), "here:b-dry".to_string()),
        ("n".to_string(), "3".to_string()),
        ("line".to_string(), "\"Hi from {town}\"".to_string()),
        ("both".to_string(), "(set a)".to_string()),
    ];
    let object = Object {
        props: props.to_vec(),
        ..Object::default()
    };
    let defs = Defs {
        object: Some(&object),
        ..defs()
    };
    let src = "(on interact (set prop:own) (when prop:other (say prop:line)) (wait prop:n))";
    let mut flags = Flags::default();
    let script = compile(src, &mut flags, defs).unwrap();
    assert_eq!(flags.names(), ["here:a-dry", "here:b-dry"]);
    assert!(script.ops.contains(&Op::Say("Hi from Ashby")));
    assert!(script.ops.contains(&Op::Wait(3)));
    // A code's branches come after what's run if it's wrong.
    let code = "(on interact (code \"?\" ((up a) (set b)) (else (set c))))";
    let code = compile(code, &mut Flags::default(), defs).unwrap();
    assert_eq!(
        code.ops,
        [
            Op::Code("?", 2),
            Op::Key(&[3, 4], 4),
            Op::Set(0),
            Op::Jump(6),
            Op::Set(1),
            Op::Jump(6),
            Op::End
        ]
    );
    // Two sounds before the flute's notes: up is its fourth.
    let hum = compile("(on interact (hum (up a down)))", &mut flags, defs).unwrap();
    assert_eq!(
        hum.ops[..4],
        [Op::Sound(5), Op::Wait(30), Op::Sound(6), Op::Wait(30)]
    );
    let err = |src| compile(src, &mut Flags::default(), defs).unwrap_err();
    assert_eq!(
        err("(on interact\n  (set prop:mine))"),
        "line 2:8: prop:mine: no property mine on it"
    );
    assert!(err("(on interact (prop:both))").contains("one word, number or"));
}

/// (tomorrow egg) sets a flag of its own, for a night's sleep to turn
/// into egg.
#[test]
fn tomorrow_sets_its_own_flag() {
    let mut flags = Flags::default();
    let script = compile("(on interact (tomorrow egg))", &mut flags, defs()).unwrap();
    let id = flags.id("tomorrow:egg");
    assert_eq!(script.ops[0], Op::Set(id));
    assert_eq!(
        flags.names(),
        ["tomorrow:egg"],
        "egg itself is the build's to add"
    );
}

#[test]
fn and_or_not() {
    let src = r#"(on interact
            (when (and a (not b)) (say "and"))
            (when (or a b) (say "or"))
            (unless (or a b) (say "neither")))"#;
    for (a, b, expected) in [
        (false, false, &["neither"][..]),
        (true, false, &["and", "or"]),
        (false, true, &["or"]),
        (true, true, &["or"]),
    ] {
        let mut state = State {
            flags: vec![a, b],
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), expected, "a = {a}, b = {b}");
    }
}

#[test]
fn items_are_numbered_and_counted() {
    let src = r#"(on interact
            (if (has medipack 2)
              (do (take medipack 2) (say "traded"))
              (do (give potion) (say "have a potion"))))"#;
    let mut state = State::default();
    assert_eq!(talk(src, &mut state), ["have a potion"]);
    assert_eq!(state.items, [1, 0]);
    state.items[1] = 2;
    assert_eq!(talk(src, &mut state), ["traded"]);
    assert_eq!(state.items, [1, 0]);
}

#[test]
fn doors_ask_for_an_item_when_walked_into() {
    let script = compile(
        "(on touch (pick-item potion) (take potion))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    assert_eq!(script.touch, Some(0));
    let only = Op::Use {
        items: &[0],
        title: None,
        otherwise: None,
        pairs: &[],
    };
    assert_eq!(script.ops[0], only);
    assert!(err("(on bump (say \"Hi\"))").contains("(on touch …)"));
}

#[test]
fn offering_an_item_branches_on_which() {
    let src = r#"(on interact
            (pick-item potion medipack)
            (if (picked potion) (do (take potion) (say "Yum.")) (warp grod entrance)))"#;
    let mut state = State {
        items: [1, 1],
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["Yum."]);
    assert_eq!(state.items, [0, 1]);
    state.picked = 1;
    assert_eq!(talk(src, &mut state), ["warp grod entrance"]);
    assert!(err("(on interact (warp grod))").contains("wrong number of arguments"));
}

/// Spells cost MP, gains none; both take AP to learn. Scrolls teach
/// them, weapons hold scrolls, characters lean to elements.
#[test]
fn skills_scrolls_slots_and_affinity() {
    let list = skills(
        r#"(spell fire "Fire" (fire 40) (mp 6) (learn 150) "Burns.")
               (spell heal "Heal" (heal 30) (mp 5) (learn 120) (rank 2) "Heals.")
               (gain life "Life" (max-hp 15) (learn 100) "Tougher.")"#,
    )
    .unwrap();
    // Ranks: normal unless given, 1 to 8, for spells.
    assert_eq!((list[0].rank, list[1].rank), (NORMAL_RANK, 2));
    assert!(skills(r#"(spell x "X" (fire 1) (mp 1) (learn 1) (rank 9) "")"#).is_err());
    assert!(skills(r#"(gain x "X" (attack 1) (learn 1) (rank 2) "")"#).is_err());
    assert_eq!(list[0].kind, Kind::Spell(Spell::Fire, 40));
    let tech = skills(r#"(tech cut "Cut" (hit 150) (mp 3) (learn 120) (rank 2) "Swift.")"#);
    let tech = &tech.unwrap()[0];
    assert_eq!(
        (tech.kind, tech.mp, tech.rank),
        (Kind::Tech(150, Reach::One), 3, 2)
    );
    // A line or a zone, and how.
    let wide = skills(r#"(tech w "W" (hit 110) (zone spin) (mp 6) (learn 1) "")"#);
    assert_eq!(wide.unwrap()[0].kind, Kind::Tech(110, Reach::Spin));
    assert!(skills(r#"(tech w "W" (hit 1) (zone dash) (mp 1) (learn 1) "")"#).is_err());
    assert!(skills(r#"(spell w "W" (fire 1) (line dash) (mp 1) (learn 1) "")"#).is_err());
    // A double: a technique reaching more than one, and a spell.
    let src = r#"(spell f "F" (fire 1) (mp 1) (learn 1) "")
            (tech c "C" (hit 1) (line dash) (mp 1) (learn 1) "")
            (tech q "Q" (hit 1) (mp 1) (learn 1) "")"#;
    let with = |double: &str| skills(&format!("{src} {double}"));
    let doubles = with(r#"(double fc "FC" (of c f) (hit 150) (rank 5) "")"#).unwrap();
    let expected = Kind::Double {
        hit: 150,
        tech: 1,
        spell: 0,
    };
    assert_eq!((doubles[3].kind, doubles[3].rank), (expected, 5));
    assert!(with(r#"(double fq "FQ" (of q f) (hit 150) "")"#).is_err());
    assert!(with(r#"(double ff "FF" (of c c) (hit 150) "")"#).is_err());
    assert!(with(r#"(double fx "FX" (of c x) (hit 150) "")"#).is_err());
    // Healing, with (heal n); not the other way round.
    let heal = r#"(spell h "H" (heal 30) (mp 4) (learn 1) "")"#;
    let with_heal = |double: &str| skills(&format!("{src} {heal} {double}"));
    assert!(with_heal(r#"(double ch "CH" (of c h) (heal 130) "")"#).is_ok());
    assert!(with_heal(r#"(double ch "CH" (of c h) (hit 130) "")"#).is_err());
    assert!(with_heal(r#"(double cf "CF" (of c f) (heal 130) "")"#).is_err());
    // And what else goes together, one way round, each (hit n) or (heal n).
    let more = r#"(spell i "I" (ice 1) (mp 1) (learn 1) "")
                  (spell m "M" (mirror 3) (mp 1) (learn 1) "")
                  (spell g "G" (boost guard) (mp 1) (learn 1) "")
                  (spell s "S" (boost haste) (mp 1) (learn 1) "")
                  (charge b "B" (hit 1) (broken 1) (mp 1) (learn 1) "")"#;
    let of = |both: &str, how: &str| {
        let double = format!(r#"(double x "X" (of {both}) ({how} 90) "")"#);
        skills(&format!("{src} {heal} {more} {double}")).is_ok()
    };
    for both in ["f i", "b s", "m f"] {
        assert!(of(both, "hit") && !of(both, "heal"), "{both}");
    }
    assert!(of("h m", "heal") && !of("h m", "hit"));
    for both in ["f f", "b g", "f m", "m h", "q h"] {
        assert!(!of(both, "hit") && !of(both, "heal"), "{both}");
    }
    // A technique may put a turn off, nothing else does.
    let trips = |what: &str| skills(&format!(r#"({what} (later 50) (mp 1) (learn 1) "")"#));
    assert_eq!(trips(r#"tech t "T" (hit 80)"#).unwrap()[0].later, 50);
    assert!(trips(r#"spell t "T" (fire 80)"#).is_err());
    // Mastering: in its place, or beside it.
    let master = |src: &str| skills(src).map(|list| list[0].master);
    let better = master(r#"(tech c "C" (hit 1) (mp 1) (learn 1) (master 4000 (power 150)) "")"#);
    let expected = Master::Better {
        points: 4000,
        power: 150,
        rank: None,
    };
    assert_eq!(better, Ok(Some(expected)));
    let beside = master(r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8)) "")"#);
    let expected = Master::Beside {
        points: 9,
        spread: Spread::Zone,
        mp: 8,
        power: 100,
    };
    assert_eq!(beside, Ok(Some(expected)));
    let stronger = master(
        r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8) (power 120)) "")"#,
    );
    assert!(matches!(
        stronger,
        Ok(Some(Master::Beside { power: 120, .. }))
    ));
    let all = master(r#"(spell h "H" (heal 1) (mp 1) (learn 1) (master 9 (all) (mp 8)) "")"#);
    assert!(matches!(
        all,
        Ok(Some(Master::Beside {
            spread: Spread::All,
            ..
        }))
    ));
    // How the one beside it plays out, only its own.
    let shown = |form: &str| skills(form).map(|s| s[1].anim().map(str::to_owned));
    let own = r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8) (anim x)) "")"#;
    assert_eq!(shown(own), Ok(Some("x".into())));
    assert_eq!(skills(own).unwrap()[0].anim(), Some("fire"));
    let stronger = r#"(tech c "C" (hit 1) (mp 1) (learn 1) (master 9 (power 150) (anim x)) "")"#;
    assert!(skills(stronger).unwrap_err().contains("anim of its own"));
    // Beside it, a skill of its own right after it.
    let stars = skills(r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone) (mp 8)) "")"#);
    let star = &stars.unwrap()[1];
    assert_eq!(
        (star.id.as_str(), star.name.as_str(), star.mp),
        ("f*", "F", 8)
    );
    assert_eq!(
        star.kind,
        Kind::Star {
            of: 0,
            spread: Spread::Zone,
            power: 100,
            own: false,
        }
    );
    // Or one of its own, by any name.
    let of = |form: &str| {
        let spells = r#"(spell h "H" (heal 9) (mp 1) "") (spell f "F" (fire 9) (mp 1) "")"#;
        skills(&format!("{spells} {form}"))
    };
    let all = of(r#"(spread t "T" (of h) (all) (power 50) (mp 5) (cures) "")"#).unwrap();
    assert_eq!(
        (all[2].mp, all[2].cures, all[2].anim()),
        (5, true, Some("heal"))
    );
    assert!(matches!(
        all[2].kind,
        Kind::Star {
            of: 0,
            power: 50,
            own: true,
            ..
        }
    ));
    for wrong in [
        r#"(spread t "T" (of h) (zone) (power 50) (mp 5) "")"#,
        r#"(spread t "T" (of nothing) (all) (power 50) (mp 5) "")"#,
        r#"(spread f "T" (of h) (all) (power 50) (mp 5) "")"#,
        r#"(spread t "T" (of f) (line) (power 50) (mp 5) (cures) "")"#,
    ] {
        assert!(of(wrong).is_err(), "{wrong}");
    }
    for wrong in [
        r#"(spell h "H" (heal 1) (mp 1) (learn 1) (master 9 (zone) (mp 8)) "")"#,
        r#"(tech c "C" (hit 1) (mp 1) (learn 1) (master 9 (line) (mp 8)) "")"#,
        r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (zone)) "")"#,
        r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9 (power 150) (mp 8)) "")"#,
        r#"(spell f "F" (fire 1) (mp 1) (learn 1) (master 9) "")"#,
        r#"(gain g "G" (attack 1) (learn 1) (master 9 (power 150)) "")"#,
    ] {
        assert!(master(wrong).is_err(), "{wrong}");
    }
    assert_eq!((list[0].mp, list[0].learn), (6, 150));
    assert_eq!(list[1].kind, Kind::Heal(30));
    assert_eq!(list[2].kind, Kind::Gain(Growth::MaxHp, 15));
    assert!(skills(r#"(gain x "X" (luck 1) (learn 1) "")"#).is_err());
    assert!(skills(r#"(spell x "X" (fire 1) (learn 1) "")"#).is_err());
    // What it does on the map, not its star's.
    let ice =
        skills(r#"(spell x "X" (ice 1) (mp 1) (learn 1) (master 9 (all) (mp 2)) (map freeze) "")"#);
    let maps: Vec<_> = ice.unwrap().iter().map(|s| s.map).collect();
    assert_eq!(maps, [Some(OnMapSpell::Freeze), None]);
    let tech = skills(r#"(tech x "X" (hit 1) (mp 1) (learn 1) (map freeze) "")"#);
    assert!(tech.unwrap_err().contains("only a spell does something"));
    let scroll = items(r#"(item p "Power Scroll" "s.png" scroll "" (teaches power))"#).unwrap();
    assert_eq!(
        (scroll[0].effect, scroll[0].teaches.as_deref()),
        (Effect::Scroll, Some("power"))
    );
    assert!(
        items(r#"(item p "P" "s.png" scroll "")"#).is_err(),
        "teaches nothing"
    );
    assert!(
        items(r#"(item p "P" "s.png" scroll "" (teaches x) (price 5))"#).is_err(),
        "sold"
    );
    let qube = items(r#"(item q "Star Qube" "q.png" (blast 999) "")"#).unwrap();
    assert_eq!(qube[0].effect, Effect::Blast(999));
    let staff = items(r#"(item b "Bo Staff" "b.png" (weapon (attack 2) (slots 2)) "")"#);
    assert_eq!(staff.unwrap()[0].slots, 2);
    assert!(items(r#"(item b "B" "b.png" (armor (defense 2) (slots 1)) "")"#).is_err());
    let hero = characters(
        r#"(character h "H" "Boy" (hp 1 1) (mp 0 0) (speed 1) (affinity (fire 10) (ice -10)))"#,
    )
    .unwrap();
    assert_eq!(hero[0].affinity, [10, -10, 0, 0, 0]);
    let healer =
        characters(r#"(character h "H" "Boy" (hp 1 1) (mp 0 0) (speed 1) (affinity (leaf 20)))"#);
    assert_eq!(healer.unwrap()[0].affinity, [0, 0, 0, 0, 20]);
}

#[test]
fn cards_and_giving_them() {
    let all = cards(CARDS).unwrap();
    assert_eq!(all[0].arrows, 0b0001_0100, "e and s");
    assert_eq!((all[1].strength, all[1].arrows.count_ones()), (6, 6));
    assert_eq!(all[0].becomes, ["potion", "potion"]);
    let cards = |src: &str| cards(&format!("(row r (scales 1) {src})"));
    let err = |src: &str| cards(&format!("{src} (becomes a b))")).unwrap_err();
    assert!(err(r#"(card a "A" "S" (strength 16) (arrows n) "x""#).contains("0..=15"));
    assert!(err(r#"(card a "A" "S" (strength 0) (arrows n) "x""#).contains("strength 0"));
    assert!(err(r#"(card a "A" "S" (strength 3) (arrows up) "x""#).contains("isn't an arrow"));
    assert!(err(r#"(card a "A" "S" (strength 3) (arrows) "x""#).contains("needs an arrow"));
    let blocker = r#"(card a "A" "S" (strength 0) (arrows) "x" (becomes a b))"#;
    let blocker = cards(blocker).unwrap();
    assert_eq!((blocker[0].strength, blocker[0].arrows), (0, 0));
    assert!(!all[0].unique && all[1].unique);
    let one = r#"(card a "A" "S" (strength 3) (arrows n) "x" (becomes a b) unique)"#;
    assert!(cards(one).unwrap()[0].unique);
    assert!(err(r#"(card a "A" "S" (strength 3) (arrows n) "x" rare"#).contains("unique"));
    // Two items, always.
    let no_items = cards(r#"(card a "A" "S" (strength 3) (arrows n) "x")"#);
    assert!(no_items.unwrap_err().contains("becomes"));
    assert!(err(r#"(card a "A" "S" (strength 3) (arrows n) "x" (becomes a)"#).contains("becomes"));
    let script = compile(
        "(on interact (give rin-card (slime-card 2) potion))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    assert_eq!(
        &script.ops[..3],
        &[
            Op::Give(0, Num::Int(1)),
            Op::GiveCard(1, Num::Int(1)),
            Op::GiveCard(0, Num::Int(2))
        ]
    );
    let slime =
        monsters_of(r#"(monster s "S" "Slime" (hp 5) (speed 3) (on dead (drop slime-card 5)))"#);
    let ops = &slime.unwrap()[0].script.ops;
    assert!(ops.contains(&Op::DropCard { card: 0, chance: 5 }));
}

/// Five cards a row, but the last.
#[test]
fn cards_in_rows() {
    let row = |id: &str, from: usize, n: usize| {
        let card = |i| format!(r#"(card c{i} "C" "S" (strength 1) (arrows n) "x" (becomes a b))"#);
        let all: String = (from..from + n).map(card).collect();
        format!("(row {id} (scales {}) {all})", 10 + n)
    };
    let two = cards(&(row("one", 0, 5) + &row("two", 5, 2))).unwrap();
    assert_eq!((two.len(), &two[4].row[..], two[4].scales), (7, "one", 15));
    assert_eq!((&two[5].row[..], two[5].scales), ("two", 12));
    let err = |src: String| cards(&src).unwrap_err();
    assert!(err(row("one", 0, 4) + &row("two", 5, 5)).contains("has 4 cards"));
    assert!(err(row("one", 0, 6)).contains("has 6 cards"));
    assert!(err(row("one", 0, 5) + &row("one", 5, 5)).contains("row one twice"));
    assert!(err(row("one", 0, 5) + &row("two", 4, 5)).contains("c4 defined twice"));
    assert!(err(row("one", 0, 5) + "(card a)").contains("expected (row"));
}

/// `(each-row …)` is as if written out for each row, in scripts and
/// tests alike; what it fills in isn't to be used outside it.
#[test]
fn each_row_written_out() {
    let ops = |src: &str| compile(src, &mut Flags::default(), defs());
    let each = ops(
        r#"(on interact (each-row (when (and (has-card {cards}) (not got-{row}))
                 (set got-{row}) (say "{scales} it is.") (give (potion {scales})))))"#,
    );
    let by_hand = ops(
        r#"(on interact (when (and (and (has-card slime-card) (has-card rin-card)) (not got-few))
                 (set got-few) (say "14 it is.") (give (potion 14))))"#,
    );
    assert_eq!(each.unwrap().ops, by_hand.unwrap().ops);
    let outside = ops("(on interact (set got-{row}))").unwrap_err();
    assert!(outside.contains("only in (each-row"), "{outside}");
    let src = r#"(test "t" (each-row (give {cards}) (expect got-{row})))"#;
    assert!(tests(src, None, Defs::default()).is_err(), "no cards");
    let test = &tests(src, None, defs()).unwrap()[0];
    assert_eq!(test.steps.len(), 2);
    test.compile(&mut Flags::default(), defs()).unwrap();
}

#[test]
fn playing_cards() {
    let script = compile(
        "(on interact (cards mira (deck slime-card rin-card slime-card) (skill 2) friendly open))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    let game = Op::Cards {
        who: "mira",
        deck: &[0, 1, 0],
        skill: (2, 2),
        rules: Rules {
            friendly: true,
            open: true,
            sudden_death: false,
            level: 0,
        },
    };
    assert_eq!(script.ops[0], game);
    let script = compile(
        "(on interact (cards ben (deck slime-card) (level 2) sudden-death))",
        &mut Flags::default(),
        defs(),
    );
    assert!(matches!(
        &script.unwrap().ops[0],
        Op::Cards {
            skill: (0, 0),
            rules: Rules {
                friendly: false,
                open: false,
                sudden_death: true,
                level: 2,
            },
            ..
        }
    ));
    assert!(err("(on interact (cards ben (skill 1)))").contains("needs a (deck"));
    assert!(err("(on interact (cards ben (deck potion)))").contains("unknown card"));
    assert!(err("(on interact (cards ben (deck slime-card) (skill 4)))").contains("0..=3"));
    assert!(err("(on interact (cards ben (deck slime-card) (level 4)))").contains("0..=3"));
    // Won, lost, or neither: backed out, or a draw.
    let src = r#"(on interact
            (cards ben (deck slime-card))
            (if (success) (say "Well played.") (if (failure) (say "Mine now.") (say "Another time."))))"#;
    for (won, lost, said) in [
        (true, false, "Well played."),
        (false, true, "Mine now."),
        (false, false, "Another time."),
    ] {
        let mut state = State {
            won,
            lost,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), ["cards ben", said]);
    }
}

#[test]
fn allowance_once_and_waking_up() {
    let src = r#"(on interact (unless paid (set paid) (give-money 200)) (say "Be good."))"#;
    let mut state = State::default();
    assert_eq!(talk(src, &mut state), ["200 gold", "Be good."]);
    assert_eq!(talk(src, &mut state), ["Be good."]);
    let script = compile("(on start (wake))", &mut Flags::default(), defs()).unwrap();
    assert_eq!(script.ops[0], Op::Wake);
    assert!(err("(on interact (give gold))").contains("unknown item gold"));
}

/// (take-items …) is (pick-item …) taking what's picked first.
#[test]
fn taking_an_item_runs_its_branch() {
    let src = r#"(on interact (take-items (potion (say "Yum.")) (medipack (say "Ouch."))))"#;
    let mut state = State {
        items: [1, 1],
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["Yum."]);
    assert_eq!(state.items, [0, 1]);
}

#[test]
fn offering_an_item_runs_its_branch() {
    let src = r#"(on interact
            (pick-item (potion (take potion) (say "Yum.")) (medipack (say "Ouch.")))
            (say "Bye."))"#;
    let mut state = State {
        items: [1, 1],
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["Yum.", "Bye."]);
    assert_eq!(state.items, [0, 1]);
    state.picked = 1;
    assert_eq!(talk(src, &mut state), ["Ouch.", "Bye."]);
    // Nothing picked: the talk stops.
    state.picked = 2;
    assert_eq!(talk(src, &mut state), Vec::<String>::new());
    assert!(err("(on interact (pick-item (potion) medipack))").contains("expected a name"));
    assert!(err("(on interact (pick-item ()))").contains("expected (item commands…)"));
}

/// A title instead of "Use what?", and a kind of item for anything that is.
#[test]
fn offering_food_by_another_name() {
    let src = r#"(on interact (pick-item "Give what?" ((kind food) (say "Yum."))) (say "Bye."))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert_eq!(
        script.ops[0],
        Op::Use {
            items: &[0, 1],
            title: Some("Give what?"),
            otherwise: None,
            pairs: &[]
        }
    );
    for (picked, said) in [
        (0, vec!["Yum.", "Bye."]),
        (1, vec!["Yum.", "Bye."]),
        (2, vec![]),
    ] {
        let mut state = State {
            items: [1, 1],
            picked,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), said, "picked {picked}");
    }
    let script = compile(
        "(on interact (pick-item (kind food)))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    assert_eq!(
        script.ops[0],
        Op::Use {
            items: &[0, 1],
            title: None,
            otherwise: None,
            pairs: &[]
        }
    );
    assert!(err(r#"(on interact (pick-item "Give what?"))"#).contains("takes 1 to"));
    assert!(err(r#"(on interact (pick-item (else (say "No?"))))"#).contains("needs an item"));
    // A pair: either item first, then the other; one alone, at once.
    let src = r#"(on interact
            (pick-item ((potion medipack) (say "Mixed.")) (key (say "Locked.")) (else (say "None?")))
            (say "Bye."))"#;
    for (picks, said) in [
        (vec![0, 1], vec!["Mixed.", "Bye."]),
        (vec![1, 0], vec!["Mixed.", "Bye."]),
        (vec![2], vec!["Locked.", "Bye."]),
        (vec![0, 9], vec!["None?", "Bye."]),
    ] {
        let mut state = State {
            items: [1, 1],
            picks: picks.clone(),
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), said, "picked {picks:?}");
    }
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert!(matches!(&script.ops[0], Op::Use { items, pairs, .. }
            if *items == [2, 0, 1] && *pairs == [(0, 1)]));
    let use_err = |branches: &str| err(&format!("(on interact (pick-item {branches}))"));
    assert!(use_err("((potion potion) (say \"x\"))").contains("two different items"));
    assert!(use_err("((potion) (say \"x\"))").contains("a pair is two items"));
    assert!(use_err("((potion key)) ((key potion))").contains("a pair twice"));
    assert!(use_err("((potion key)) (key)").contains("key is both alone and in a pair"));
    // Nothing picked runs (else …) instead of stopping.
    let src =
        r#"(on interact (pick-item (potion (say "Thanks.")) (else (say "None?"))) (say "Bye."))"#;
    for (picked, said) in [(0, vec!["Thanks.", "Bye."]), (2, vec!["None?", "Bye."])] {
        let mut state = State {
            items: [1, 1],
            picked,
            ..State::default()
        };
        assert_eq!(talk(src, &mut state), said, "picked {picked}");
    }
}

#[test]
fn fights_one_of_and_taking_what_was_picked() {
    let src = r#"(on interact
            (pick-item potion medipack)
            (take (picked))
            (fight sensei slime)
            (if (success) (say "You win.") (one-of (say "Ha!") (say "Weak!"))))"#;
    let mut state = State {
        items: [1, 1],
        picked: 1,
        won: true,
        ..State::default()
    };
    assert_eq!(talk(src, &mut state), ["fight sensei", "You win."]);
    assert_eq!(state.items, [1, 0]);
    (state.won, state.one_of, state.items) = (false, 1, [1, 1]);
    assert_eq!(talk(src, &mut state), ["fight sensei", "Weak!"]);
    assert_eq!(
        err("(on interact (fight sensei dragon))"),
        "line 1:28: unknown monster dragon"
    );
    assert!(err("(include \"x.lisp\")").contains("expected (include"));
}

#[test]
fn include_brings_in_a_files_sections() {
    let dir = std::env::temp_dir().join(format!("script-include-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("talk.lisp"), r#"(on interact (say "Hi"))"#).unwrap();
    let defs = Defs {
        dir: Some(&dir),
        ..defs()
    };
    let src = r#"(on start (wait 1)) (include "talk.lisp")"#;
    let mut script = compile(src, &mut Flags::default(), defs).unwrap();
    assert!(script.start.is_some() && script.talk.is_some());
    script.set_files("a.lisp", std::path::Path::new("maps"));
    let files: Vec<&str> = script.lines.iter().map(|l| l.file.as_str()).collect();
    assert_eq!(files, ["a.lisp", "maps/talk.lisp"]);
    let twice = r#"(include "talk.lisp") (include "talk.lisp")"#;
    assert!(compile(twice, &mut Flags::default(), defs).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// A command's line is where its first op is, one with commands in it only
/// if it does something before them.
#[test]
fn lines_of_commands() {
    let src = "(on interact
  (if met
    (say \"Hi\")
    (do (set met) (say \"Hello\")))
  (loop (wait 5)
    (break)))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let lines: Vec<(usize, &str)> = (script.lines.iter())
        .map(|line| (line.at.line, line.text.as_str()))
        .collect();
    assert_eq!(
        lines,
        [
            (2, "(if met"),
            (3, "(say \"Hi\")"),
            (4, "(set met)"),
            (4, "(say \"Hello\")"),
            (5, "(wait 5)"),
            (6, "(break)"),
        ]
    );
    let says = &script.ops[script.lines[1].op];
    assert!(
        matches!(says, Op::Say(text) if text.contains("Hi")),
        "{says:?}"
    );
}

/// A scene's commands: running, a pose of the NPC's own, the camera on
/// someone and back, a ride on them, music and the map's own again, an
/// event for the others, a fight to the death, and one for one of them alone.
#[test]
fn scene_commands() {
    let src = "(on start (run left 3) (stance down) (stance stand) (camera girl) \
                   (camera party) (ride girl) (ride girl steered) (ride off) (music \"28 - Tension\") (music) (trigger chase) \
                   (fight villain slime deadly) (fight villain slime) (fight villain slime one) \
                   (fight villain slime practice))";
    let ops = compile(src, &mut Flags::default(), defs()).unwrap().ops;
    let fight = |deadly, one, practice| Op::Fight {
        npc: "villain",
        monster: 0,
        deadly,
        one,
        practice,
    };
    assert_eq!(
        ops[..15],
        [
            Op::Run(Dir::Left, 3),
            Op::Stance(Some(Pose::Down)),
            Op::Stance(None),
            Op::Camera(Some("girl")),
            Op::Camera(None),
            Op::Ride(Some("girl"), false),
            Op::Ride(Some("girl"), true),
            Op::Ride(None, false),
            Op::Music(Some(0)),
            Op::Music(None),
            Op::Trigger("chase"),
            fight(true, false, false),
            fight(false, false, false),
            fight(false, true, false),
            fight(false, false, true),
        ]
    );
    // The party stood for a scene.
    let ops = compile(
        "(on start (spread) (turn-to rin))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap()
    .ops;
    assert_eq!(ops[..2], [Op::Spread, Op::TurnTo(1)]);
    assert!(err("(on start (stance sit))").contains("stand, attack, down or cheer"));
    assert!(err("(on start (fight villain slime softly))").contains("deadly"));
}

/// More of a scene's: looking another way while walking, to a point, a hop,
/// a shake, a colour by its name or its numbers; till it's quiet.
#[test]
fn acting() {
    let consts = [("dusk".to_owned(), "ff8000".to_owned())];
    let defs = || Defs {
        consts: &consts,
        ..defs()
    };
    let ops = |src: &str| compile(src, &mut Flags::default(), defs()).map(|s| s.ops);
    let sidle = |tiles, run| Op::Sidle {
        dir: Dir::Left,
        look: Dir::Right,
        tiles,
        run,
    };
    assert_eq!(
        ops(
            "(on start (walk left 2 right) (run left 1 right) (walk-to stove) (run-to stove) (hop) (hop rin) \
             (shake) (shake 5) (tint dusk) (tint \"0000ff\") (tint off))"
        )
        .unwrap()[..11],
        [
            sidle(2, false),
            sidle(1, true),
            Op::WalkTo(0),
            Op::RunTo(1),
            Op::Hop(None),
            Op::Hop(Some(1)),
            Op::Shake(30),
            Op::Shake(5),
            Op::Tint([255, 128, 0]),
            Op::Tint([0, 0, 255]),
            Op::Tint([255; 3]),
        ]
    );
    let waits = ops("(on start (until (quiet)))").unwrap();
    assert!(waits.iter().any(|op| matches!(op, Op::JumpIfQuiet { .. })));
    for colour in ["dawn", "\"ff80\"", "\"reddish\"", "3"] {
        let error = ops(&format!("(on start (tint {colour}))")).unwrap_err();
        assert!(error.contains("a colour, \"rrggbb\""), "{error}");
    }
}

/// The snake's shop sells for Scales, at its own prices, anything;
/// cards go for Scales; the party strikes poses.
#[test]
fn scales_cards_and_poses() {
    let src = "(on interact (pose attack) (give-cards) (teach-monsters) (shop-scales (medipack 8) (key 40)) (pose stand))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert!(
        script
            .ops
            .contains(&Op::ScaleShop(&[(1, 8), (2, 40)], Num::Int(0)))
    );
    assert!(script.ops.contains(&Op::GiveCards));
    assert!(script.ops.contains(&Op::TeachMonsters));
    assert!(script.ops.contains(&Op::Pose(Some(Pose::Attack))));
    assert!(err("(on interact (shop-scales medipack))").contains("(item price)"));
    assert!(err("(on interact (shop-scales (band 1)))").contains("no shop sells"));
    assert!(err("(on interact (pose dance))").contains("stand, attack or cheer"));
}

/// The Refiner: bad gear picked from the bag splits into its scrolls;
/// good gear isn't offered.
#[test]
fn refining_bad_gear() {
    let more = r#"(item leak-scroll "Leak Scroll" "Scroll/Scroll.png" scroll "Damp."
                (bad (leak 3)) (purifies fury-scroll))
            (item bad-band "Bad Band" "Gear/Ring.png" (accessory (burned fury-scroll leak-scroll)) "Ugh.")"#;
    let items = Box::leak(
        items(&format!("{ITEMS} {more}"))
            .unwrap()
            .into_boxed_slice(),
    );
    let defs = Defs { items, ..defs() };
    let src = r#"(on interact (refine (else (say "Nothing odd."))) (say "Done."))"#;
    let ops = compile(src, &mut Flags::default(), defs).unwrap().ops;
    let (fury, leak, bad) = (4, 6, 7);
    assert!(
        ops.iter()
            .any(|op| matches!(op, Op::Use { items, title: Some(t), .. }
            if *items == [bad] && *t == "Refine what?"))
    );
    for op in [
        Op::Take(bad, Num::Int(1)),
        Op::Give(fury, Num::Int(1)),
        Op::Give(leak, Num::Int(1)),
    ] {
        assert!(ops.contains(&op), "{op:?} in {ops:?}");
    }
}

/// Gear given unknown is an item of its own, what's left of the piece only
/// where it's worn and by whom; identified, it's taken for the piece.
#[test]
fn unknown_gear() {
    let gear = r#"(item fang "Fang" "Fang.png" (weapon (attack 9) (slots 1) (only rin)) "Sharp." (price 900))"#;
    let mut items = items(&format!("{ITEMS} {gear}")).unwrap();
    let real = items.len() as u16 - 1;
    let used: Vec<&str> =
        super::unknown_in("(when a (give-unknown fang)) (has unknown:band)").collect();
    assert_eq!(used, ["fang", "band"]);
    items.extend(super::unknowns(&items, |id| id == "fang"));
    let unknown = real + 1;
    let made = &items[usize::from(unknown)];
    assert_eq!(
        (made.id.as_str(), made.name.as_str()),
        ("unknown:fang", "Weapon")
    );
    assert_eq!(made.effect, Effect::Equip(Slot::Weapon, Stat::Attack, 0));
    assert_eq!(
        (made.slots, &made.only),
        (0, &items[usize::from(real)].only)
    );
    assert_ne!(made.price, Some(900), "its price would tell");

    let items: &'static [Item] = Box::leak(items.into_boxed_slice());
    let defs = Defs { items, ..defs() };
    let ops = |src: &str| compile(src, &mut Flags::default(), defs).map(|script| script.ops);
    let given = ops("(on interact (give-unknown fang))").unwrap();
    assert_eq!(given, [Op::Give(unknown, Num::Int(1)), Op::End]);
    let named = ops("(on interact (identify) (say \"There.\"))").unwrap();
    for op in [Op::Take(unknown, Num::Int(1)), Op::Give(real, Num::Int(1))] {
        assert!(named.contains(&op), "{op:?} in {named:?}");
    }
    let e = ops("(on interact (give-unknown potion))").unwrap_err();
    assert!(e.contains("potion isn't gear"), "{e}");
    // A scroll that teaches as well.
    let scroll = &super::unknowns(items, |id| id == "fury-scroll")[0];
    assert_eq!(
        (scroll.name.as_str(), scroll.effect),
        ("Scroll", Effect::Scroll)
    );
    assert_eq!(scroll.teaches, None);
    assert!(err("(on interact (identify))").contains("give-unknown"));
}

/// A dish is made of two other things, and two things make one dish.
#[test]
fn cooked() {
    let wrong = |soup: &str| cooking(soup).unwrap_err();
    assert!(wrong("(cooked (rice beans))").contains("isn't another item"));
    assert!(wrong("(cooked (rice soup))").contains("isn't another item"));
    assert!(wrong("(cooked (rice fish) (fish rice))").contains("a dish already"));
    assert!(wrong("(cooked rice fish)").contains("expected (item"));
    let soup = cooking("(cooked (rice fish) (rice egg))").unwrap();
    let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
    let soup = soup.iter().find(|item| item.id == "soup").unwrap();
    assert_eq!(soup.cooked, [pair("rice", "fish"), pair("rice", "egg")]);
}

/// Rice, fish and eggs, a soup with `soup` to it, and bread of two of them.
fn cooking(soup: &str) -> Result<Vec<Item>, String> {
    let food =
        |id: &str, more: &str| format!(r#"(item {id} "{id}" "x.png" (heal 1) "Food." {more})"#);
    let all = ["rice", "fish", "egg"].map(|id| food(id, "")).concat();
    items(&(all + &food("soup", soup) + &food("bread", "(cooked (fish egg))")))
}

/// Cooking is a `pick-item` with what makes each dish named, what's said of
/// one only the first time; anything else in it is as it is there.
#[test]
fn cook() {
    let food = cooking("(cooked (rice fish) (rice egg))").unwrap();
    let compiled = |src: &str| {
        let defs = Defs {
            items: &food,
            ..Defs::default()
        };
        compile(src, &mut Flags::default(), defs).map(|script| script.ops)
    };
    let ops = |src: &str| compiled(src).unwrap();
    let pair = |other: &str, first: &str| {
        let give = format!("(take rice) (take {other}) (give soup)");
        let first = format!("(unless cooked:soup (set cooked:soup) {first})");
        format!("((rice {other}) {give} {first})")
    };
    let pick = |title: &str, first: &str, more: &str| {
        let pairs = pair("fish", first) + &pair("egg", first);
        format!(r#"(on interact (pick-item "{title}" {pairs} {more}))"#)
    };
    assert_eq!(
        ops("(on interact (cook soup))"),
        ops(&pick("Cook with what?", "", ""))
    );
    let (said, other) = (r#"(say "Hot!")"#, r#"(else (say "No?"))"#);
    assert_eq!(
        ops(&format!(
            r#"(on interact (cook "What?" (soup {said}) {other}))"#
        )),
        ops(&pick("What?", said, other))
    );
    let wrong = |src: &str| compiled(src).unwrap_err();
    assert!(wrong("(on interact (cook fish))").contains("fish isn't (cooked"));
    assert!(wrong(r#"(on interact (cook "What?"))"#).contains("needs a dish"));
    assert!(wrong("(on interact (cook bread (when got (soup))))").contains("can't be guarded"));
    assert_eq!(ops("(on interact (cook-book))"), [Op::Cookbook, Op::End]);
}

/// A forge: what's forged from other weapons, at its price or for free;
/// the commands before it's given.
#[test]
fn forging() {
    let weapon = |id: &str, more: &str| {
        format!(r#"(item {id} "{id}" "Sword.png" (weapon (attack 3)) "Sharp." {more})"#)
    };
    let more = weapon("dull", "") + &weapon("keen", "(forged dull slime-card 50)");
    let items = Box::leak(
        items(&format!("{ITEMS} {more}"))
            .unwrap()
            .into_boxed_slice(),
    );
    let defs = || Defs { items, ..defs() };
    let ops = |src: &str| compile(src, &mut Flags::default(), defs()).unwrap().ops;
    let keen = 7;
    let made = ops("(on interact (forge (flash) (else (say \"No?\"))) (flash))");
    assert!(
        matches!(made[..], [
            Op::Forge { wares: &[(k, 50)], otherwise: Some(4) },
            Op::Flash,
            Op::Forged { free: false },
            Op::Jump(5),
            Op::Say("No?"),
            Op::Flash,
            Op::End,
        ] if k == keen),
        "{made:?}"
    );
    let either = ops("(on interact (forge (free (success)) (flash)))");
    for (free, price) in [(false, 50), (true, 0)] {
        assert!(either.contains(&Op::Forged { free }));
        assert!(either.iter().any(|op| match op {
            Op::Forge { wares, .. } => **wares == [(keen, price)],
            _ => false,
        }));
    }
    assert!(err("(on interact (forge))").contains("something (forged"));
    let wrong = |more: &str| crate::items(&format!("{ITEMS} {more}")).unwrap_err();
    assert!(wrong(&weapon("keen", "(forged potion slime-card 5)")).contains("another weapon"));
    let keen = weapon("dull", "") + &weapon("keen", "(forged dull slime-card 5)");
    let finer = |id: &str, than: &str| weapon(id, &format!("(finer {than} 2)"));
    assert!(crate::items(&(keen.clone() + &finer("keenest", "keen"))).is_ok());
    let wrong_after = |more: &str| wrong(&(keen.clone() + more));
    assert!(wrong_after(&finer("odd", "dull")).contains("isn't forged"));
    let twice = finer("keenest", "keen") + &finer("sharpest", "keen");
    assert!(wrong_after(&twice).contains("already"));
    let tint = r#"(tint "ffecaa" "f68c42" "red")"#;
    assert!(wrong(&weapon("keen", tint)).contains("tint"));
    assert!(
        wrong(r#"(item hat "Hat" "Hat.png" key "A hat." (tint "ffffff" "888888" "000000"))"#)
            .contains("only a weapon")
    );
}

/// A shop sells items at their prices, or (item price) at its own,
/// even one with none; with so many in a hundred off, a number.
#[test]
fn shops_sell_priced_items() {
    let script = compile("(on interact (shop potion))", &mut Flags::default(), defs()).unwrap();
    assert!(script.ops.contains(&Op::Shop(&[(0, 30)], Num::Int(0))));
    let src = "(on interact (shop (medipack 5) potion))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert!(
        script
            .ops
            .contains(&Op::Shop(&[(1, 5), (0, 30)], Num::Int(0)))
    );
    let src = "(on song else (set here:less 20)) \
        (on interact (shop (off here:less) potion) (shop-scales (off 10) (potion 8)))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let held = |op: &Op| matches!(op, Op::Shop([(0, 30)], Num::Held(_)));
    assert!(script.ops.iter().any(held));
    let some_off = Op::ScaleShop(&[(0, 8)], Num::Int(10));
    assert!(script.ops.contains(&some_off));
    assert!(err("(on interact (shop (off 100) potion))").contains("99"));
    assert!(err("(on interact (shop (off 10)))").contains("shop"));
    for twice in [
        "shop (potion 1) potion",
        "shop-scales (potion 1) (potion 2)",
    ] {
        let e = err(&format!("(on interact ({twice}))"));
        assert!(e.contains("potion is sold there already"), "{e}");
    }
    assert!(err("(on interact (shop (medipack)))").contains("(item price)"));
    // Some of a longer list, others each day.
    let src = "(on interact (shop potion (some 1 (medipack 5) (band 9))))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let some = |op: &Op| match *op {
        Op::ShopSome {
            wares, some, of, ..
        } => (wares, some) == (&[(0, 30)], 1) && matches!(of, [(1, 5), (_, 9)]),
        _ => false,
    };
    assert!(script.ops.iter().any(some));
    for (wares, why) in [
        ("potion (some 1 potion (medipack 5))", "sold there already"),
        ("(some 1 potion)", "is all of them"),
        ("(some potion medipack)", "number"),
    ] {
        let e = err(&format!("(on interact (shop {wares}))"));
        assert!(e.contains(why), "{wares}: {e}");
    }
    assert!(err("(on interact (refine))").contains("needs bad gear"));
    assert!(err("(on interact (shop band))").contains("no shop sells"));
    // At a price of its own, it's meant; not for Scales.
    assert!(
        compile(
            "(on interact (shop (band 5)))",
            &mut Flags::default(),
            defs()
        )
        .is_ok()
    );
    assert!(err("(on interact (shop-scales (band 5)))").contains("no shop sells"));
    assert!(err("(on interact (shop (medipack 0)))").contains("1..=9999"));
    assert_eq!(
        err("(on interact (shop medipack))"),
        "line 1:20: medipack has no (price n) in items.lisp: give it one, (medipack price)"
    );
    let items = items(ITEMS).unwrap();
    assert_eq!((items[0].price, items[1].price), (Some(30), None));
    assert_eq!(items[0].most, 99);
    let many = super::items(r#"(item s "S" "s.png" key "" (most 250))"#);
    assert_eq!(many.unwrap()[0].most, 250);
    assert!(super::items(r#"(item x "X" "x.png" key "" (cost 3))"#).is_err());
}

#[test]
fn item_list() {
    let items = items(ITEMS).unwrap();
    assert_eq!(items[1].effect, Effect::HealFull);
    let all = super::items(r#"(item tea "Tea" "t.png" (heal-all 20) "Warm.")"#).unwrap();
    assert_eq!(all[0].effect, Effect::HealAll(20));
    let up = super::items(r#"(item herb "Herb" "h.png" (revive 30) "Wakes.")"#).unwrap();
    assert_eq!(up[0].effect, Effect::Revive(30));
    assert_eq!(items[0].effect, Effect::Heal(30));
    assert!(
        super::items(r#"(item x "X" "x.png" (fly) "")"#)
            .unwrap_err()
            .starts_with("line 1:21: expected (heal hp), (heal full), (heal-all hp)")
    );
    let bomb = super::items(r#"(item bomb "Bomb" "b.png" flee "Poof.")"#).unwrap();
    assert_eq!(bomb[0].effect, Effect::Flee);
    let scroll = super::items(r#"(item s "Scroll" "s.png" (thunder 50) "Zap.")"#).unwrap();
    assert_eq!(scroll[0].effect, Effect::Spell(Spell::Thunder, 50));
    let katana = &super::items(
        r#"(item katana "Katana" "k.png" (weapon (attack 4)) "Sharp.")
               (item boots "Boots" "b.png" (accessory (speed 2)) "Fast.")"#,
    )
    .unwrap();
    assert_eq!(
        katana[0].effect,
        Effect::Equip(Slot::Weapon, Stat::Attack, 4)
    );
    assert_eq!(
        katana[1].effect,
        Effect::Equip(Slot::Accessory, Stat::Speed, 2)
    );
    // Luck from an accessory only.
    assert!(super::items(r#"(item x "X" "x.png" (armor (luck 2)) "")"#).is_err());
    let lucky = super::items(r#"(item x "X" "x.png" (accessory (luck 2)) "")"#).unwrap();
    assert_eq!(
        lucky[0].effect,
        Effect::Equip(Slot::Accessory, Stat::Luck, 2)
    );
    let also = super::items(r#"(item x "X" "x.png" (accessory (speed 1) (luck 3)) "")"#);
    assert_eq!(also.unwrap()[0].also, Some((Stat::Luck, 3)));
    let sharp = super::items(r#"(item k "K" "k.png" (weapon (attack 4) (critical 15)) "")"#);
    assert_eq!(sharp.unwrap()[0].critical, 15);
    let deadly = super::items(r#"(item k "K" "k.png" (weapon (attack 4) (kill 5)) "")"#);
    assert_eq!(deadly.unwrap()[0].kill, 5);
    let charm = super::items(r#"(item c "C" "c.png" (accessory (defense 2) (counter 25)) "")"#);
    assert_eq!(charm.unwrap()[0].counter, 25);
    let guard = super::items(r#"(item g "G" "g.png" (accessory (defense 1) (parry 3)) "")"#);
    assert_eq!(guard.unwrap()[0].parry, 3);
    let heavy = super::items(r#"(item m "M" "m.png" (armor (defense 4) (speed -1)) "")"#);
    assert_eq!(heavy.unwrap()[0].also, Some((Stat::Speed, -1)));
    // Not the stat it raises, nor two more.
    assert!(super::items(r#"(item m "M" "m.png" (armor (defense 4) (defense -1)) "")"#).is_err());
    let two = r#"(item m "M" "m.png" (armor (defense 4) (speed -1) (attack 1)) "")"#;
    assert!(super::items(two).is_err());
    assert!(super::items(r#"(item r "R" "r.png" (armor (defense 2) (critical 5)) "")"#).is_err());
}

/// Bait, for any fish or big ones; a rod, an accessory with a slot for
/// it, that only one character wears.
#[test]
fn bait_and_rods() {
    let items = super::items(
        r#"(item worms "Worms" "w.png" (heal 1) "Wriggly." (bait))
               (item shrimp "Shrimp" "s.png" (heal 12) "Fresh." (bait big))
               (item rod "Rod" "r.png" (accessory (bait) (only hiro)) "Long.")"#,
    )
    .unwrap();
    assert_eq!(
        (items[0].bait, items[1].bait),
        (Some(Bait::Any), Some(Bait::Big))
    );
    assert!(items[2].rod && items[2].slots == 1 && items[2].bait.is_none());
    assert_eq!(items[2].only, Some(Only::One("hiro".into())));
    assert!(super::items(r#"(item w "W" "w.png" key "" (bait small))"#).is_err());
    let both = r#"(item r "R" "r.png" (accessory (bait) (slots 1)) "")"#;
    assert!(super::items(both).is_err(), "two slots");
}

/// Gear for one, for girls or for boys: whom it fits.
#[test]
fn whom_gear_fits() {
    let party = super::characters(
        r#"(character a "A" "a" (hp 1 1) (mp 0 0) (speed 1) (girl))
               (character b "B" "b" (hp 1 1) (mp 0 0) (speed 1) (boy))
               (character c "C" "c" (hp 1 1) (mp 0 0) (speed 1))"#,
    )
    .unwrap();
    let fits = |only: &str| {
        let item = format!(r#"(item i "I" "i.png" (armor (defense 1) (only {only})) "")"#);
        let only = super::items(&item).unwrap()[0].only.clone().unwrap();
        party.iter().map(|c| only.fits(c)).collect::<Vec<_>>()
    };
    assert_eq!(fits("girls"), [true, false, false]);
    assert_eq!(fits("boys"), [false, true, false]);
    assert_eq!(fits("c"), [false, false, true]);
}

#[test]
fn sections_and_movement() {
    let script = compile(
        "(on start (loop (walk left 2) (wait 60)))",
        &mut Flags::default(),
        Defs::default(),
    )
    .unwrap();
    assert_eq!(script.start, Some(0));
    assert_eq!(script.talk, None);
    assert_eq!(
        script.ops,
        [Op::Walk(Dir::Left, 2), Op::Wait(60), Op::Jump(0), Op::End]
    );
}

/// What a script's warned of.
fn warnings(src: &str) -> Vec<String> {
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    (script.warnings.iter()).map(Warning::to_string).collect()
}

/// A start section that only hides on a flag: a property does that. Not on
/// something else, nor if it's hidden before the flag's set too.
#[test]
fn warns_of_hiding_at_start() {
    let set = "(on touch (set open) (hide) (say \"Click.\"))";
    let found = warnings(&format!("\n(on start (when open (hide)))\n{set}"));
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("line 2:1: give the object the property unless, open,"),
        "{found:?}"
    );
    let found = warnings("(on start (unless open (hide)))");
    assert!(found[0].contains("property when, open,"), "{found:?}");
    for fine in [
        "(on start (when open (hide))) (on touch (hide) (wait 9) (set open))",
        "(on start (when open (hide))) (on touch (hide))",
        "(on start (when (in-party rin) (hide)))",
        "(on start (when open (hide)) (wait 9))",
        "(on start (hide))",
    ] {
        assert_eq!(warnings(fine), Vec::<String>::new(), "{fine}");
    }
    let object = Object {
        props: vec![("unless".to_string(), "shut".to_string())],
        ..Object::default()
    };
    let defs = Defs {
        object: Some(&object),
        ..defs()
    };
    let start = "(on start (when open (hide)))";
    let script = compile(start, &mut Flags::default(), defs).unwrap();
    assert!(script.warnings.is_empty(), "it has another flag's");
}

/// `(once flag …)`: only while the flag's unset, set first; the player
/// can't leave till its end, or that of the scene it's in.
#[test]
fn once() {
    let src = "(on interact (once got (say \"Here.\") (give potion)) (say \"Bye.\"))";
    let mut flags = Flags::default();
    let script = compile(src, &mut flags, defs()).unwrap();
    assert_eq!(
        script.ops,
        [
            Op::JumpIf {
                flag: 0,
                value: true,
                target: 6
            },
            Op::Set(0),
            Op::Lock(false),
            Op::Say("Here."),
            Op::Give(0, Num::Int(1)),
            Op::Unlock,
            Op::Say("Bye."),
            Op::End
        ]
    );
    assert_eq!(script.warnings, []);
    let locks = |src: &str| {
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        let count = |op: Op| script.ops.iter().filter(|&o| *o == op).count();
        (count(Op::Lock(false)), count(Op::Unlock))
    };
    assert_eq!(
        locks("(on touch (lock) (once a (hide)) (say \"Hi\"))"),
        (1, 0)
    );
    assert_eq!(locks("(on touch (once a (once b (hide)) (hide)))"), (1, 1));
    // Once a day: what (tomorrow a) sets.
    let mut flags = Flags::default();
    compile("(on touch (once tomorrow:a (hide)))", &mut flags, defs()).unwrap();
    assert_eq!(flags.names(), ["tomorrow:a"]);
    assert!(err("(on touch (once a))").contains("wrong number"));
}

/// A scene that may be skipped says so.
#[test]
fn lock_skippable() {
    let ops = |src: &str| {
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        script.ops
    };
    assert_eq!(ops("(on touch (lock))")[0], Op::Lock(false));
    assert_eq!(ops("(on touch (lock skippable))")[0], Op::Lock(true));
    assert!(err("(on touch (lock down))").contains("(lock skippable)"));
}

/// What's locked is so to the end of the block it's in, or till it's left by
/// a `(break)`; once more in there does nothing. A section's end needs none,
/// nor does `(end)`: with that it's over.
#[test]
fn lock_in_a_block() {
    let locks = |src: &str| {
        let script = compile(src, &mut Flags::default(), defs()).unwrap();
        let said = |op: &Op| match op {
            Op::Lock(true) => Some("skip"),
            Op::Lock(false) => Some("lock"),
            Op::Unlock => Some("unlock"),
            Op::Say(text) => Some(*text),
            _ => None,
        };
        script
            .ops
            .iter()
            .filter_map(said)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let a = "(say \"a\")";
    assert_eq!(locks(&format!("(on touch (lock) {a})")), "lock a");
    for block in ["(when got (lock) {a})", "(do (lock) {a})", "(once got {a})"] {
        let block = block.replace("{a}", a);
        let inside = format!("(on touch {block} {a})");
        assert_eq!(locks(&inside), "lock a unlock a", "{inside}");
        let locked = format!("(on touch (lock skippable) {block} {a})");
        assert_eq!(locks(&locked), "skip a a", "{locked}");
    }
    let branches = format!("(on touch (if got (do (lock) {a}) {a}) {a})");
    assert_eq!(locks(&branches), "lock a unlock a a");
    let asked = format!("(on interact (ask \"?\" (\"Yes\" (lock) {a}) (\"No\" {a})))");
    assert_eq!(locks(&asked), "lock a unlock a");
    let left = format!("(on touch (loop (when got (lock) {a} (break))) {a})");
    assert_eq!(locks(&left), "lock a unlock unlock a");
    let kept = format!("(on touch (lock) (loop (when got (lock) {a} (break))) {a})");
    assert_eq!(locks(&kept), "lock a a");
    // Someone else's is their own.
    let other = format!("(on touch (lock) (with Cat (lock) {a}) {a})");
    assert_eq!(locks(&other), "lock lock a a");
}

/// Text between a flag set, or something taken, and what's given for it,
/// or the other way round: whoever walks away from it gets nothing, or
/// everything again.
#[test]
fn warns_of_text_in_the_middle_of_a_deal() {
    let gives = |body: &str| warnings(&format!("(on interact (unless got {body}))"));
    let found = gives("(give potion) (say \"Plant it.\") (set got)");
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].starts_with("line 1:58: walk away from the text before (set got), and"),
        "{found:?}"
    );
    for lost in [
        "(set got) (say \"Here.\") (give potion)",
        "(set got) (when open (say \"Here.\")) (give-money 5)",
        "(tomorrow got) (say \"Here.\") (give potion)",
        "(when (has key) (take key) (say \"Thanks!\") (give potion))",
    ] {
        let found = gives(lost);
        assert!(found[0].contains("never comes"), "{lost}: {found:?}");
    }
    for fine in [
        "(say \"Here.\") (give potion) (set got)",
        "(say \"Here.\") (set got) (give potion) (say \"Plant it.\")",
        "(give potion) (say \"Hi\") (set other)",
        "(lock) (give potion) (say \"Hi\") (set got)",
        "(set got) (emote star) (wait 20) (give potion)",
    ] {
        assert_eq!(gives(fine), Vec::<String>::new(), "{fine}");
    }
}

/// The rest of the habits: one script with each, and one that's fine.
#[test]
fn warns_of_habits() {
    for (what, src, fine) in [
        (
            "never runs: (end) ends it before",
            "(on interact (when met (end) (say \"Hi\")))",
            "(on interact (when met (say \"Hi\") (end)) (say \"Who?\"))",
        ),
        (
            "never runs: (warp cave door) ends it before",
            "(on touch (warp cave door) (set seen))",
            "(on touch (set seen) (warp cave door))",
        ),
        (
            "never runs: (break) ends it before",
            "(on start (loop (wait 5) (break) (hide)))",
            "(on start (loop (wait 5) (when (in-party rin) (break))) (hide))",
        ),
        (
            "runs all the time",
            "(on start (loop (face left) (face right)))",
            "(on start (loop (face left) (one-of (wait 9) (wander 2))))",
        ),
        (
            "met is asked about all the time",
            "(on start (loop (wait 5) (when (and met (in-party rin)) (emote star))))",
            "(on start (loop (wait 5) (when met (break)))) (on interact (set met))",
        ),
        (
            "met is asked about all the time",
            "(on start (until met) (emote star))",
            "(on start (when met (emote star)) (loop (when raining (hide)) (wait 5)))",
        ),
        (
            "B picks the last choice to back out, but \"Pay\" does something, (when",
            "(on interact (ask \"Well?\" (\"No\") (\"Pay\" (when (>= (money) 5) (take-money 5)))))",
            "(on interact (ask \"Well?\" (\"No\") (\"Yes\" (join rin)) (else (say \"Oh.\"))))",
        ),
        (
            "is cut off: a choice shows 16 letters, this is 17",
            "(on interact (ask \"Well?\" (\"Seventeen letter!\") (\"No\")))",
            "(on interact (ask \"Well?\" (\"Sixteen letters!\") (\"No\")))",
        ),
        (
            "the question takes 2 of its box's 4 lines, and its choices 3",
            "(on interact (ask \"What shall we eat today?\" (when met (\"Rice\")) (\"Fish\") (\"Nothing\")))",
            "(on interact (ask \"What shall we eat today?\" (when met (\"Rice\")) (unless met (\"Fish\")) (\"Nothing\")))",
        ),
        (
            "the question takes 1 of its box's 4 lines, and its choices 4",
            "(on interact (ask \"Well?\" (\"A\") (\"B\") (\"C\") (\"No\")))",
            "(on interact (say \"Well?\") (ask \"\" (\"A\") (\"B\") (\"C\") (\"No\")))",
        ),
        (
            "takes nothing if there's no key",
            "(on interact (take key) (say \"Click.\"))",
            "(on interact (when (has key) (take key)))",
        ),
        (
            "takes nothing if there's no key",
            "(on interact (take key 2))",
            "(on touch (pick-item key) (take key))",
        ),
        (
            "takes less if there isn't enough",
            "(on interact (take-money 5))",
            "(on interact (if (< (money) 5) (say \"Poor.\") (take-money 5)))",
        ),
        (
            "slime-card is lost on a player without the Cards",
            "(on interact (one-of (give potion slime-card) (wait 5)))",
            "(on interact (when (enough-cards) (give slime-card)))",
        ),
        (
            "no text here names {yes}",
            "(const yes \"Yes\") (on interact (say \"Yes\"))",
            "(const yes \"Yes\") (on interact (hide)) (test \"t\" (expect (said \"{yes}\")))",
        ),
        (
            "never runs: the loop before has no (break)",
            "(on start (loop (wait 5)) (hide))",
            "(on start (loop (wait 5) (one-of (break) (wait 2))) (hide))",
        ),
        (
            "never runs: the (if …) ends it before, whichever way it goes",
            "(on interact (if met (do (hide) (end)) (warp cave door)) (say \"Hi.\"))",
            "(on interact (if met (end) (hide)) (say \"Hi.\"))",
        ),
        (
            "nothing in it",
            "(on interact (say \"Hi.\")) (on touch)",
            "(on cast rock (hide)) (on cast else)",
        ),
        (
            "nothing in it",
            "(on interact (when met) (say \"Hi.\"))",
            "(on interact (ask \"Hm?\" (\"Yes\" (hide)) (\"No\")))",
        ),
        (
            "\"Yes\" is there already",
            "(on interact (ask \"Hm?\" (\"Yes\" (hide)) (when met (\"Yes\" (show))) (\"No\")))",
            "(on interact (ask \"Hm?\" (when met (\"Yes\" (hide))) (unless met (\"Yes\" (show))) (\"No\")))",
        ),
        (
            "a space missing: \"Hello, you. What?\"",
            "(on interact (say \"Hello,you.What?\"))",
            "(on interact (say \"Well...what, 9.30? S.O.S! Bye bye.\"))",
        ),
        (
            "a word too many, or a space missing: \"To the sea.\"",
            "(on interact (ask \"Where?\" (\"To the  the sea.\" (hide)) (\"No\")))",
            "(on interact (ask \"Where?\" (\"To the sea.\" (hide)) (\"No\")))",
        ),
        (
            "asks again and again",
            "(on interact (loop (ask \"Hm?\" (\"Yes\" (emote star)) (\"No\"))))",
            "(on interact (loop (ask \"Hm?\" (\"Yes\" (emote star)) (\"No\" (break)))))",
        ),
        (
            "the screen stays dark",
            "(on interact (fade out) (say \"Hm.\"))",
            "(on interact (darken 4) (say \"Hm.\") (darken 8))",
        ),
        (
            "(success) never holds: no (fight …)",
            "(on interact (when (success) (say \"Ha!\")))",
            "(on interact (fight foo slime) (when (success) (say \"Ha!\")))",
        ),
        (
            "(failure) never holds: no (fight …)",
            "(on cast steal (when (failure) (say \"Ha!\")))",
            "(on cast steal (steals (potion 50)) (when (failure) (say \"Ha!\")))",
        ),
        (
            "(picked key) never holds",
            "(on interact (pick-item potion) (when (picked key) (hide)))",
            "(on interact (pick-item potion key) (when (picked key) (hide)))",
        ),
        (
            "a test that expects nothing",
            "(on interact (hide)) (test \"t\" (interact))",
            "(on interact (hide)) (test \"t\" (interact) (shot here))",
        ),
    ] {
        let found = warnings(src);
        assert_eq!(found.len(), 1, "{src}: {found:?}");
        assert!(found[0].contains(what), "{src}: {found:?}");
        assert_eq!(warnings(fine), Vec::<String>::new(), "{fine}");
    }
}

/// Conditions that come out the same whatever happens.
#[test]
fn warns_of_what_is_sure() {
    for (what, cond) in [
        ("(chance 100) always holds", "(chance 100)"),
        ("(>= (money) 0) always holds", "(and met (>= (money) 0))"),
        ("(> (count potion) 99) never holds", "(> (count potion) 99)"),
        ("(< 5 4) never holds", "(not (< 5 4))"),
        ("met always holds", "(and met (or met seen))"),
        ("met never holds", "(or met (and seen met))"),
    ] {
        let found = warnings(&format!("(on interact (when {cond} (hide)))"));
        assert!(
            found.len() == 1 && found[0].contains(what),
            "{cond}: {found:?}"
        );
    }
    for (what, src) in [
        (
            "1:32: met always holds",
            "(when met (do (if met (hide) (show))))",
        ),
        (
            "met never holds",
            "(unless met (when (and seen met) (hide)))",
        ),
        (
            "seen never holds",
            "(if (or met seen) (hide) (unless seen (show)))",
        ),
        ("met always holds", "(once met (when met (hide)))"),
        ("the same either way, (hide)", "(if met (hide) (hide))"),
        ("only one to pick from, (hide)", "(one-of (hide))"),
    ] {
        let found = warnings(&format!("(on interact {src})"));
        assert!(found[0].contains(what), "{src}: {found:?}");
    }
    for fine in [
        "(when (chance 50) (when (chance 50) (hide)))",
        "(when met (clear met) (unless met (hide)))",
        "(when met (until (not met)) (hide))",
        "(when (and (>= (money) 5) (< (money) 9) (= (count key) 99)) (hide))",
        "(if (and met seen) (hide) (when met (show)))",
    ] {
        let found = warnings(&format!("(on interact {fine})"));
        assert_eq!(found, Vec::<String>::new(), "{fine}");
    }
}

/// A monster's: what comes after its move, and its own flags; and what it
/// can't do when it's only hurt.
#[test]
fn warns_of_monsters_habits() {
    let of = |sections: &str| {
        let src = format!(r#"(monster a "A" "A" (hp 5) (mp 9) (speed 3) {sections})"#);
        monsters_of(&src).map(|m| {
            m[0].script
                .warnings
                .iter()
                .map(Warning::to_string)
                .collect()
        })
    };
    let warned = |sections: &str| -> Vec<String> { of(sections).unwrap() };
    for (what, sections) in [
        (
            "never runs: (attack) ends it",
            "(on turn (attack) (say \"Ha!\"))",
        ),
        ("self:up is set, and nothing", "(on turn (set self:up))"),
        (
            "never runs: (skill rock) ends it",
            "(on turn (skill rock) (attack))",
        ),
    ] {
        let found = warned(sections);
        assert!(
            found.len() == 1 && found[0].contains(what),
            "{sections}: {found:?}"
        );
    }
    let fine = "(on turn (skill care) (when self:up (skill rock)) (attack)) (on hit (set self:up))";
    assert_eq!(warned(fine), Vec::<String>::new());
    let e = of("(on turn (when self:up (pass)) (clear self:up))").unwrap_err();
    assert!(e.contains("self:up is never set"), "{e}");
    let e = of("(on hurt (attack))").unwrap_err();
    assert!(e.contains("(attack …) does nothing in (on hurt …)"), "{e}");
    assert!(of("(hp 9)").unwrap_err().contains("(hp …) twice"));
}

/// Things that can't be meant: a text with nothing in it, more than the bag
/// holds, the same twice.
#[test]
fn refuses_what_cannot_be_meant() {
    let item = |id: &str, name: &str, rest: &str| {
        format!(r#"(item {id} "{name}" "i.png" (weapon (attack 3) {rest}) "It.")"#)
    };
    assert!(items(&item("a", "A", "(critical 4)")).is_ok());
    for (what, e) in [
        ("an empty text", err("(on interact (say \"\"))")),
        (
            "an empty text",
            err("(on interact (ask \"Hm?\" (\" \" (hide)) (\"No\")))"),
        ),
        (
            "potion is there already",
            err("(on interact (pick-item (potion (hide)) (potion (show))))"),
        ),
        (
            "(critical …) twice",
            items(&item("a", "A", "(critical 4) (critical 5)")).unwrap_err(),
        ),
        (
            "b is called as a is",
            items(&(item("a", "A", "") + &item("b", "A", ""))).unwrap_err(),
        ),
        (
            "the arrow e twice",
            cards(&CARDS.replace("arrows e s", "arrows e e")).unwrap_err(),
        ),
    ] {
        assert!(e.contains(what), "{what}: {e}");
    }
    // One of the same offered only when the other isn't is fine.
    let src = "(on interact (pick-item (when met (potion (hide))) (potion (show))))";
    assert!(compile(src, &mut Flags::default(), defs()).is_ok());
    let few = ITEMS.replace("(price 30)", "(price 30) (most 5)");
    let few = Defs {
        items: Box::leak(items(&few).unwrap().into_boxed_slice()),
        ..defs()
    };
    for does in ["(give (potion 6))", "(when (has potion 6) (hide))"] {
        let e = compile(&format!("(on interact {does})"), &mut Flags::default(), few).unwrap_err();
        assert!(
            e.contains("the bag holds 5 of potion at most, not 6"),
            "{e}"
        );
    }
}

#[test]
fn errors() {
    assert_eq!(
        err("(on interact\n (twirl))"),
        "line 2:2: unknown command twirl"
    );
    assert_eq!(
        err("(on interact (walk sideways))"),
        "line 1:20: expected up, down, left or right"
    );
    assert_eq!(
        err("(say \"hi\")"),
        "line 1:1: expected (on start …), (on interact …), (on touch …), (on cast spell …), (on event name …) or (include \"file\")"
    );
    assert_eq!(
        err("(on interact (wait))"),
        "line 1:14: wrong number of arguments for wait"
    );
    assert_eq!(
        err("(on interact (give porion))"),
        "line 1:20: unknown item porion (items: potion, medipack, key, rock-scroll, fury-scroll, band)"
    );
}

/// Dice: the levels' numbers, in any order; with a lesson, a game that
/// begins with one the first time, and one that doesn't after.
#[test]
fn playing_dice() {
    let script = compile(
        "(on interact (dice (level (call 40) (bluff 60)) (level (trust 25) (sweat 30))))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    let level = |bluff, trust, call, sweat| DiceLevel {
        bluff,
        trust,
        call,
        sweat,
    };
    let levels = [level(60, 0, 40, 0), level(0, 25, 0, 30)];
    let Op::Dice {
        levels: read,
        each: MOST_DICE,
        lesson: false,
    } = script.ops[0]
    else {
        panic!("{:?}", script.ops[0]);
    };
    assert_eq!(read, levels);
    let script = compile(
        "(on interact (dice (each 2) (lesson taught) (level)) (if (success) (say \"You.\")))",
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    let lessons: Vec<bool> = (script.ops.iter())
        .filter_map(|op| match op {
            Op::Dice {
                each: 2, lesson, ..
            } => Some(*lesson),
            _ => None,
        })
        .collect();
    assert_eq!(lessons, [true, false]);
    assert!(matches!(script.ops[0], Op::JumpIf { value: true, .. }));
    assert!(matches!(script.ops[1], Op::Set(_)));
    assert!(err("(on interact (dice))").contains("needs a (level"));
    assert!(err("(on interact (dice (level (luck 3))))").contains("(bluff n)"));
    assert!(err("(on interact (dice (level (bluff 101))))").contains("0..=100"));
    assert!(err("(on interact (dice (each 4) (level)))").contains("1..=3"));
    assert!(err("(on interact (dice friendly (level)))").contains("(lesson flag)"));
    // How well they play, a number.
    let src = "(on interact (give-money (dice-level)))";
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert_eq!(script.ops[0], Op::GiveGold(Num::DiceLevel));
}

/// Money's asked for from the least, a usual to begin with, to the most;
/// what's picked is a number.
#[test]
fn asking_for_money() {
    let script = compile(
        r#"(on interact (ask-money "How much?" 10 50 100) (take-money (offered-amount)))"#,
        &mut Flags::default(),
        defs(),
    )
    .unwrap();
    let asked = Op::AskAmount {
        text: "How much?",
        amounts: &Amounts {
            item: None,
            least: Num::Int(10),
            usual: Num::Int(50),
            most: Num::Int(100),
            step: None,
            back: "NO",
        },
        otherwise: None,
    };
    assert_eq!(script.ops[..2], [asked, Op::TakeGold(Num::Offered)]);
    // Worked out, by a step of its own, and a word for B.
    let src = r#"(on interact (ask-money "Your bid?" (+ here:bid 5) here:bid (money)
        (step 5) (else "pass" (hide))))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let Op::AskAmount { amounts, .. } = script.ops[0] else {
        panic!("{:?}", script.ops);
    };
    assert_eq!(amounts.usual, Num::Held(0));
    assert_eq!(amounts.most, Num::Money);
    assert_eq!((amounts.step, amounts.back), (Some(Num::Int(5)), "PASS"));
    assert!(err(r#"(on interact (ask-money "?" 1 2 3 (else "withdraw")))"#).contains("5 letters"));
    // B's, past what's done with it.
    let src = r#"(on interact (ask-money "How much?" 10 50 100 (else (say "Pity."))) (end))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    let Op::AskAmount {
        otherwise: Some(none),
        ..
    } = script.ops[0]
    else {
        panic!("{:?}", script.ops);
    };
    assert_eq!(script.ops[usize::from(none)], Op::Say("Pity."));
    assert_eq!(script.ops[1], Op::Jump(none + 1));
    assert!(script.warnings.is_empty(), "{:?}", script.warnings);
    assert!(err(r#"(on interact (ask-money "How much?" 10 100))"#).contains("least usual most"));
    assert!(err(r#"(on interact (ask-money "How much?" 50 10 100))"#).contains("1..=10"));
    assert!(err(r#"(on interact (ask-money "How much?" 10 200 100))"#).contains("1..=100"));
}

/// A `spot:` name holds a place, and is the party's way there; it's nothing
/// to ask about, nor a battle's.
#[test]
fn places_to_remember() {
    let src = "(on touch (set spot:pier grod entrance) (warp spot:pier cave door))";
    let mut flags = Flags::default();
    let script = compile(src, &mut flags, defs()).unwrap();
    let places: Vec<&Name> = (script.ops.iter())
        .filter_map(|op| match *op {
            Op::SetSpot { spot: 0, place } => Some(place),
            Op::WarpSpot { spot: 0, otherwise } => Some(otherwise),
            _ => None,
        })
        .map(|n| &script.names[usize::from(n)])
        .collect();
    let place = |map: &str, point: &str| Name::Place {
        map: map.into(),
        point: point.into(),
    };
    assert_eq!(places, [&place("grod", "entrance"), &place("cave", "door")]);
    assert_eq!(flags.spots(), ["spot:pier"]);
    let does: Vec<Does> = script.uses.iter().map(|u| u.does).collect();
    assert_eq!(does, [Does::Sets, Does::Asks]);
    assert!(err("(on touch (warp spot:pier grod))").contains("(warp spot:name map point)"));
    assert!(err("(on touch (set spot:pier grod))").contains("(set spot:name map point)"));
    assert!(err("(on touch (set spot:pier))").contains("holds a place"));
    assert!(err("(on touch (when spot:pier (hide)))").contains("holds a place"));
}

/// An item's asked for like money, no more than the bag holds of it; how
/// many were picked is a number, to take or give, worked out too.
#[test]
fn asking_for_items() {
    let src = r#"(on interact (ask-item potion "Your bet?" 1 2 10)
        (take potion (offered-amount)) (give (potion (* 2 (offered-amount)))))"#;
    let script = compile(src, &mut Flags::default(), defs()).unwrap();
    assert!(script.warnings.is_empty(), "{:?}", script.warnings);
    let Op::AskAmount { amounts, .. } = script.ops[0] else {
        panic!("{:?}", script.ops);
    };
    assert_eq!((amounts.item, amounts.most), (Some(0), Num::Int(10)));
    let twice = Num::Calc(Calc::Mul, &Num::Int(2), &Num::Offered);
    assert_eq!(script.ops[1], Op::Take(0, Num::Offered));
    assert_eq!(script.ops[2], Op::Give(0, twice));
    assert!(err(r#"(on interact (ask-item potion "?" 1 2 100))"#).contains("1..=99"));
    assert!(err(r#"(on interact (ask-item nothing "?" 1 2 3))"#).contains("nothing"));
    assert!(err(r#"(on interact (ask-item potion 1 2 3))"#).contains("ask-item item"));
}

/// An item's of the kinds it says, and of the one it's by what it does:
/// healing alone makes no food. A kind nothing's of is an error.
#[test]
fn kinds_of_items() {
    let kinds = |rest: &str| {
        let item = items(&format!(r#"(item care "Care" "c.png" {rest})"#)).unwrap();
        let kinds: Vec<_> = item[0].all_kinds().map(str::to_owned).collect();
        kinds.join(" ")
    };
    assert_eq!(kinds(r#"(heal 9) "Rice." (kind food)"#), "food");
    assert_eq!(kinds(r#"(heal 9) "A scroll." (teaches care)"#), "");
    assert_eq!(kinds(r#"key "A key.""#), "key");
    assert_eq!(
        kinds(r#"(armor (defense 1)) "Silk." (kind gift) (kind old)"#),
        "armor gift old"
    );
    // Any of a kind, asked after.
    let any = r#"(on interact (when (has (kind food)) (say "Yum!")))"#;
    for (items, said) in [([0, 0], None), ([0, 1], Some("Yum!"))] {
        let mut state = State {
            items,
            ..State::default()
        };
        assert_eq!(talk(any, &mut state).first().map(String::as_str), said);
    }
    assert!(err("(on interact (pick-item (kind hat)))").contains("no item is of the kind hat"));
}

/// What an item's own line says, for one written out and one only known
/// later: what was picked, or what a name holds.
#[test]
fn what_an_item_has() {
    let seeds = r#"
        (item potion "Potion" "a.png" (heal 30) "Restores 30 HP." (price 30))
        (item bean "Bean" "a.png" seed "Plant it." (price 2) (grows potion) (yield 3))
        (item pip "Pip" "a.png" seed "Odd." (grows bean))"#;
    let items_of = items(seeds).unwrap();
    let defs = Defs {
        items: &items_of,
        ..defs()
    };
    let ops = |src: &str| compile(src, &mut Flags::default(), defs).map(|script| script.ops);
    let held = ops(
        "(on interact (pick-item (kind seed)) (take (picked)) (set here:crop (get (picked) grows))
           (set here:many (get (picked) yield 1)) (give (here:crop here:many)))",
    );
    let grown = Thing::Grows(&Thing::Picked, None);
    assert_eq!(
        held.unwrap()[1..],
        [
            Op::TakeThing(Thing::Picked, Num::Int(1)),
            Op::HoldItem(0, grown),
            Op::Hold(1, Num::Of(defs::Property::Yield, Thing::Picked, 1)),
            Op::GiveThing(Thing::Held(0), Num::Held(1)),
            Op::End
        ]
    );
    // Written out, it's known: the default's for what isn't said.
    let known = ops(
        "(on interact (give ((get bean grows) (get bean yield))) (give (potion (get potion yield 1))))",
    );
    assert_eq!(
        known.unwrap()[..2],
        [Op::Give(0, Num::Int(3)), Op::Give(0, Num::Int(1))]
    );
    let wrong = |src: &str| ops(src).unwrap_err();
    assert!(wrong("(on interact (give (get potion grows)))").contains("nothing grows of it"));
    assert!(wrong("(on interact (give-money (get bean grows)))").contains("is an item"));
    assert!(wrong("(on interact (give-money (get bean colour)))").contains("price, grows, yield"));
    let item = |rest: &str| items(&format!(r#"(item a "A" "a.png" {rest})"#)).unwrap_err();
    assert!(item(r#"seed "A seed.""#).contains("a seed, and only one, (grows item)"));
    assert!(item(r#"key "A key." (grows a)"#).contains("a seed, and only one"));
    assert!(item(r#"seed "A seed." (grows b)"#).contains("isn't an item"));
}
