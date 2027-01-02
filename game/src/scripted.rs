//! Tests written beside NPCs' scripts, `(test …)` (see the script README's
//! Tests): the build makes them [`crate::assets::TESTS`], and
//! [`tests_in_scripts`] plays each on its map from beside its NPC.

use embedded_graphics::{prelude::*, primitives::Rectangle};

use crate::{
    Buttons, Game, actor::Actor, actor::Dir, assets, flute, map, map::Map, menu, npc::Npc,
    npc::NpcDef, npc::Shop, shots::shot, way,
};

/// A test from an NPC's script.
pub struct TestDef {
    pub name: &'static str,
    /// Where it's written, and the line.
    pub file: &'static str,
    pub line: u16,
    /// The map it plays on, by id, and where it starts.
    pub map: &'static str,
    pub start: Start,
    /// The test's own NPC, nowhere to be seen: its `(on event step-n …)`
    /// run its script steps.
    pub probe: NpcDef,
    pub steps: &'static [Step],
}

/// Where a test starts.
pub enum Start {
    /// Beside the NPC with this name, whose script it's in.
    Beside(&'static str),
    /// At this point (feet): a map's own tests start at its `entrance`.
    At(Point),
}

/// A step of a test, its line and as written.
pub struct Step {
    pub line: u16,
    pub source: &'static str,
    pub does: Does,
}

/// Someone on the map, by name, or where the leader's feet go.
#[allow(dead_code)] // made by the build, from what the tests say
pub enum Target {
    Npc(&'static str),
    Point(Point),
}

/// What a step does, see `script::TestDoes`.
#[allow(dead_code)] // made by the build, from what the tests say
pub enum Does {
    /// The probe's section for this event.
    Script(&'static str),
    /// The same, an `expect` of a script condition: it traps till it holds.
    Holds(&'static str),
    At(Target),
    WalkTo(Target),
    Interact,
    Answer(&'static str),
    /// A button, by `defs::BUTTONS`, held for so many ticks.
    Press(u8, u16),
    /// Walking that way till the party's on another map.
    Exit(Dir),
    Push(Dir),
    Wait(u16),
    Cast(usize),
    Play(usize),
    /// These notes played on the Pan Flute, a tune.
    Tune(&'static [u8]),
    /// These buttons on the keypad up, a code.
    Enter(&'static [u8]),
    /// This much money picked.
    Offer(u32),
    /// The screen saved, see [`crate::shots`].
    Shot(&'static str),
    Learn {
        skill: usize,
        mastered: bool,
        who: Option<u16>,
    },
    LearnSong(usize),
    NoMonsters,
    Seed(u32),
    /// An item, by index.
    Pick(usize),
    Wear(usize),
    Wound(u16),
    Sleep,
    Fight(bool),
    /// Defending till someone can do this by Left, and done.
    TakeUp(&'static str),
    /// The game of cards up is over so; `None`, a draw.
    Cards(Option<bool>),
    /// The game of dice up is over so.
    Dice(bool),
    /// What Simon showed, repeated right, or not.
    Simon(bool),
    FullHp(bool),
    Foes(u8, bool),
    Offers(&'static str, bool),
    /// This one of `ERRANDS`, open or done.
    Errand(u8, bool, bool),
    Goal(&'static str, bool),
    Said(&'static str, bool),
    Thought(&'static str, bool),
    OnMap(&'static str, bool),
    /// An item, by index.
    Sells(usize, bool),
    Up(&'static str, bool),
}

/// How long a step may take, in ticks, before the test fails.
const PATIENCE: usize = 3000;
/// A picture's taken this long after the step before it.
const SHOT_TICKS: usize = 90;
/// Before what a script trapped while an `expect` was looked at: no use
/// waiting for that to pass.
const TRAPPED: &str = "trapped: ";
/// Tiles to walk on from a place beside someone, for it not to be a
/// corner shut in, see [`Play::at`].
const ROOM: usize = 8;

/// Every test in the scripts: all run, the failures listed. Or only a
/// file's, `SCRIPT_TEST_FILE` (its path, or the end of it), and of those
/// only `SCRIPT_TEST_NAME` if it's set: see `just script-test`.
#[test]
fn tests_in_scripts() {
    let failures: Vec<String> = (chosen().into_iter())
        .filter_map(|test| run(test, |_| true).err())
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
}

/// An environment variable, unless it's empty.
fn var(name: &str) -> Option<String> {
    std::env::var(name).ok().filter(|v| !v.is_empty())
}

/// The tests asked for, at least one, see [`tests_in_scripts`].
fn chosen() -> Vec<&'static TestDef> {
    let (file, name) = (var("SCRIPT_TEST_FILE"), var("SCRIPT_TEST_NAME"));
    let chosen: Vec<&TestDef> = (assets::TESTS.iter())
        .filter(|test| {
            file.as_ref()
                .is_none_or(|f| std::path::Path::new(f).ends_with(test.file))
                && name.as_ref().is_none_or(|n| n == test.name)
        })
        .collect();
    assert!(!chosen.is_empty(), "no test {file:?} {name:?}");
    chosen
}

/// Plays `test` while its steps are `wanted`; the game then, or what
/// failed, and where.
fn run(test: &'static TestDef, wanted: impl Fn(&Step) -> bool) -> Result<Game, String> {
    let failed = |why| {
        format!(
            "{}: line {}: test {:?}: {why}",
            test.file, test.line, test.name
        )
    };
    let mut play = Play::new(test).map_err(failed)?;
    for step in test.steps.iter().take_while(|step| wanted(step)) {
        let failed = |why| {
            format!(
                "{}: line {}: test {:?}, {}: {why}",
                test.file, step.line, test.name, step.source
            )
        };
        play.step(step).map_err(failed)?;
        let traps = play.game.take_traps();
        if !traps.is_empty() {
            return Err(failed(traps.join("; ")));
        }
    }
    Ok(play.game)
}

/// Whether a step only sets a test up: nobody plays yet, nothing's looked
/// for.
fn sets_up(step: &Step) -> bool {
    matches!(
        step.does,
        Does::Script(_)
            | Does::At(_)
            | Does::Learn { .. }
            | Does::LearnSong(_)
            | Does::NoMonsters
            | Does::Seed(_)
            | Does::Wear(_)
            | Does::Wound(_)
            | Does::Sleep
    )
}

/// Saves the game as the first test chosen sets it up, or as it plays up to
/// the line `PLAY_LINE`, in `PLAY_SAVE`, for the simulator to go on from:
/// see `just play`. As a save has it, so without the `here:` flags.
#[test]
#[ignore = "it writes a save: just play"]
fn scene() {
    let line: Option<u16> = var("PLAY_LINE").map(|line| line.parse().expect("a line's number"));
    let wanted = |step: &Step| line.map_or_else(|| sets_up(step), |line| step.line < line);
    let test = chosen()[0];
    let mut game = run(test, wanted).unwrap_or_else(|e| panic!("{e}"));
    game.save_to(0);
    let (_, bytes) = game.take_save().unwrap();
    std::fs::write(var("PLAY_SAVE").expect("PLAY_SAVE"), bytes).unwrap();
    std::println!("{}: {:?}", test.file, test.name);
}

/// Played up to where its steps play, a test's scene is the test's, saved
/// and resumed.
#[test]
fn a_test_sets_a_scene() {
    let sets = |test: &&TestDef| {
        let up = test.steps.iter().take_while(|step| sets_up(step)).count();
        up > 1 && up < test.steps.len()
    };
    let test = assets::TESTS.iter().find(sets).unwrap();
    let mut game = run(test, sets_up).unwrap();
    game.save_to(0);
    let (_, bytes) = game.take_save().unwrap();
    let resumed = Game::resume(&bytes).unwrap();
    assert_eq!(resumed.map.index(), game.map.index());
    assert_eq!(resumed.player.feet(), game.player.feet());
    assert_eq!(resumed.inventory, game.inventory);
    assert!(resumed.title.is_none());
    assert!(Game::resume(b"no save").is_none());
}

/// A test being played.
struct Play {
    game: Game,
    /// The test's own NPC, put back on each map the party comes to.
    probe: &'static NpcDef,
    /// What was said since the last step but an `expect`, and whether as
    /// a thought.
    heard: Vec<(&'static str, bool)>,
}

/// Buttons with those `set` pressed.
fn buttons(set: impl FnOnce(&mut Buttons)) -> Buttons {
    let mut b = Buttons::default();
    set(&mut b);
    b
}

/// The button `defs::BUTTONS[n]`.
fn button(n: u8) -> Buttons {
    buttons(|b| {
        *[
            &mut b.down,
            &mut b.left,
            &mut b.right,
            &mut b.up,
            &mut b.a,
            &mut b.b,
            &mut b.x,
            &mut b.y,
        ][usize::from(n)] = true
    })
}

/// The button of note `n`, or a code's: in `defs::BUTTONS`'s order, but B.
fn note_button(n: u8) -> Buttons {
    button(if n < B { n } else { n + 1 })
}

/// Walking that way, B held.
fn walk(dir: Dir) -> Buttons {
    buttons(|b| {
        b.b = true;
        match dir {
            Dir::Up => b.up = true,
            Dir::Down => b.down = true,
            Dir::Left => b.left = true,
            Dir::Right => b.right = true,
        }
    })
}

const LEFT: u8 = 1;
const UP: u8 = 3;
const A: u8 = 4;
const B: u8 = 5;

impl Play {
    /// On the test's map, beside its NPC, facing them, or where the map's
    /// own tests start; what's said on coming in gone, and the probe there.
    fn new(test: &'static TestDef) -> Result<Self, String> {
        let data = (assets::MAPS.iter())
            .find(|m| m.id == test.map)
            .ok_or("no such map")?;
        let (feet, me) = match test.start {
            Start::Beside(me) => {
                let def = (data.npcs.iter())
                    .find(|n| n.name == me)
                    .ok_or("its NPC isn't on the map")?;
                (def.feet, Some(me))
            }
            Start::At(at) => (at, None),
        };
        let mut play = Play {
            game: Game::with_map(Map::new(data), feet),
            probe: &test.probe,
            heard: Vec::new(),
        };
        let game = &mut play.game;
        for _ in 0..4 {
            (game.sleep, game.dialogue) = (None, None);
            game.update_npcs();
        }
        (game.sleep, game.dialogue) = (None, None);
        let mut probe = Npc::new(&test.probe, &game.map);
        probe.hidden = true;
        game.npcs
            .push(probe)
            .map_err(|_| "no room on the map for the test's NPC")?;
        // Beside them, unless they're not there yet: then where they'd be.
        if let Some(me) = me
            && (play.game.npcs.iter()).any(|n| n.def.name == me && n.present())
        {
            play.at(&Target::Npc(me))?;
        }
        Ok(play)
    }

    fn step(&mut self, step: &Step) -> Result<(), String> {
        // An `expect` holds now or in a while: nobody counts ticks.
        if let Some(mut seen) = self.look(step) {
            for _ in 0..PATIENCE {
                match seen {
                    Err(ref why) if !why.starts_with(TRAPPED) => {}
                    _ => break,
                }
                self.tick(Buttons::default());
                seen = self.look(step).unwrap_or(Ok(()));
            }
            return seen;
        }
        if !matches!(step.does, Does::Shot(_)) {
            self.settle();
            self.heard.clear();
            self.hear();
        }
        match step.does {
            Does::Script(event) => self.script(event),
            Does::Exit(dir) => self.exit(dir),
            Does::At(ref target) => {
                self.at(target)?;
                self.game.reset_trail();
                Ok(())
            }
            Does::WalkTo(ref target) => self.walk_to(target),
            // On with what's being said, if anything, else A to talk.
            Does::Interact => {
                if self.game.dialogue.is_none() {
                    self.tap(button(A));
                }
                self.read_on()
            }
            Does::Answer(choice) => self.answer(choice),
            Does::Press(n, ticks) => {
                for _ in 0..ticks {
                    self.tick(button(n));
                }
                self.tick(Buttons::default());
                Ok(())
            }
            Does::Push(dir) => self.push(dir),
            Does::Wait(ticks) => {
                for _ in 0..ticks {
                    self.tick(Buttons::default());
                }
                Ok(())
            }
            Does::Cast(skill) => self.cast(skill),
            Does::Play(song) => self.play(Some(song), assets::SONGS[song].notes),
            Does::Tune(notes) => self.play(None, notes),
            Does::Enter(code) => self.enter(code),
            Does::Offer(n) => self.offer(n),
            // Once what moves, fades or spells itself out has.
            Does::Shot(name) => {
                for _ in 0..SHOT_TICKS {
                    self.tick(Buttons::default());
                }
                shot(&mut self.game, name);
                Ok(())
            }
            Does::Learn {
                skill,
                mastered,
                who,
            } => {
                let party = &mut self.game.party;
                let m = match who {
                    Some(c) => (party.iter().position(|s| s.character == c))
                        .ok_or("they're not in the party")?,
                    None => 0,
                };
                party[m].learnt[skill] = if mastered { 2 } else { 1 };
                Ok(())
            }
            Does::LearnSong(song) => {
                self.game.flags[usize::from(assets::SONGS[song].flag)] = true;
                Ok(())
            }
            Does::NoMonsters => {
                self.game.npcs.retain(|n| n.monster.is_none());
                Ok(())
            }
            Does::Seed(n) => {
                self.game.rng = n;
                Ok(())
            }
            Does::Wear(item) => {
                let game = &mut self.game;
                if game.inventory[item] == 0 {
                    return Err("not in the bag".into());
                }
                game.party[0].use_item(&mut game.inventory, item);
                Ok(())
            }
            Does::Fight(win) => {
                if self.game.battle.is_none() {
                    return Err("no fight".into());
                }
                for stats in self.game.party.iter_mut() {
                    (stats.attack, stats.defense, stats.max_hp, stats.hp) = match win {
                        true => (999, 999, 9999, 9999),
                        false => (1, 0, stats.max_hp, 1),
                    };
                }
                for _ in 0..PATIENCE * 10 {
                    if self.game.battle.is_none() {
                        return self.read_on();
                    }
                    self.tap(button(A));
                }
                Err("the fight never ended".into())
            }
            Does::TakeUp(word) => {
                for _ in 0..PATIENCE {
                    let battle = self.game.battle.as_ref().ok_or("no fight")?;
                    if battle.offers(&self.game.party) == Some(word) {
                        self.tap(button(LEFT));
                        self.tap(button(A));
                        return Ok(());
                    }
                    // Too sturdy to fall meanwhile.
                    for stats in self.game.party.iter_mut() {
                        stats.hp = stats.most_hp();
                    }
                    // Defend, and that it's so.
                    let commanding = battle.commanding();
                    self.tap(button(if commanding { B } else { A }));
                }
                Err(format!("nobody could {word}"))
            }
            Does::Simon(win) => self.simon(win),
            Does::Cards(won) => {
                let duel = self.game.duel.as_mut().ok_or("no game of cards")?;
                duel.decide(won);
                self.tick(Buttons::default());
                self.read_on()
            }
            Does::Dice(won) => {
                let dice = self.game.dice.as_mut().ok_or("no game of dice")?;
                dice.decide_game(won);
                self.tick(Buttons::default());
                self.read_on()
            }
            Does::Sleep => {
                let player = &self.game.player;
                self.game.sleep = Some(crate::npc::Sleep {
                    pillow: player.px(),
                    from: player.pos,
                    dir: player.dir,
                    ticks: 0,
                });
                for _ in 0..crate::days::SLEEP_TICKS + 2 {
                    self.tick(Buttons::default());
                }
                Ok(())
            }
            Does::Wound(hp) => {
                for stats in self.game.party.iter_mut() {
                    stats.hp = stats.hp.min(hp);
                }
                Ok(())
            }
            Does::Pick(item) if self.game.stealing.is_some() => {
                self.game.point_at_loot(item)?;
                // It, and Yes.
                self.tap(button(A));
                self.tap(button(A));
                while self.game.reaching() {
                    self.tick(Buttons::default());
                }
                self.read_on()
            }
            Does::Pick(item) => {
                let inventory = &self.game.inventory;
                let menu = self.game.menu.as_mut().ok_or("nothing to pick from")?;
                let (forge, book) = (menu.is_forge(), menu.is_book());
                if inventory[item] == 0 && !forge && !book {
                    return Err("not in the bag".into());
                }
                menu.point_at(item, inventory);
                self.tap(button(A));
                if book {
                    // One of it, and out of the book.
                    self.tap(button(A));
                    self.tap(button(B));
                }
                if forge {
                    // The card it's on, and Yes, not No.
                    self.tap(button(A));
                    self.tap(button(UP));
                    self.tap(button(A));
                }
                self.read_on()
            }
            _ => unreachable!("an expect, looked at above"),
        }
    }

    /// How things are, for an `expect`: whether it holds, or what's there
    /// instead; `None` for any other step.
    fn look(&mut self, step: &Step) -> Option<Result<(), String>> {
        Some(match step.does {
            Does::Holds(event) => self.holds(event),
            Does::Offers(text, want) => {
                let width = self.game.view().width;
                let asked = (self.game.dialogue.as_ref()).filter(|d| d.choosing(width));
                let choices = asked.map(|d| d.choices().to_vec()).unwrap_or_default();
                match choices.iter().any(|c| c.contains(text)) == want {
                    true => Ok(()),
                    false => Err(format!("choices {choices:?}")),
                }
            }
            Does::Errand(n, done, want) => {
                let favours = &self.game.journal.favours;
                match favours.contains(&(n, done)) == want {
                    true => Ok(()),
                    false => Err(format!("in the journal {favours:?}")),
                }
            }
            Does::Goal(title, want) => {
                let goal = self.game.journal.goal;
                let goal = goal.map(|n| assets::ERRANDS[usize::from(n)].title);
                match (goal == Some(title)) == want {
                    true => Ok(()),
                    false => Err(format!("goal {goal:?}")),
                }
            }
            Does::Foes(n, want) => {
                let foes = self.game.battle.as_ref().map(|b| b.foes().count());
                match (foes == Some(usize::from(n))) == want {
                    true => Ok(()),
                    false => Err(format!("foes {foes:?}")),
                }
            }
            Does::FullHp(want) => {
                let hp: Vec<(u16, u16)> = self
                    .game
                    .party
                    .iter()
                    .map(|s| (s.hp, s.most_hp()))
                    .collect();
                match hp.iter().all(|&(hp, max)| hp == max) == want {
                    true => Ok(()),
                    false => Err(format!("HP {hp:?}")),
                }
            }
            Does::Said(text, want) | Does::Thought(text, want) => {
                let thought = matches!(step.does, Does::Thought(..));
                // Highlighted or not.
                let plain = |text: &str| text.replace(defs::HIGHLIGHT, "");
                let found = (self.heard.iter())
                    .any(|&(t, th)| th == thought && plain(t).contains(&plain(text)));
                match found == want {
                    true => Ok(()),
                    false => Err(format!("heard {:?}", self.heard)),
                }
            }
            Does::Sells(item, want) => {
                let wares = self.game.shop.as_ref().map(Shop::wares).unwrap_or_default();
                match wares.iter().any(|&(i, _)| usize::from(i) == item) == want {
                    true => Ok(()),
                    false => Err(format!("wares {wares:?}")),
                }
            }
            Does::Up(what, want) => {
                let game = &self.game;
                let up = match what {
                    "shop" => game.shop.is_some(),
                    "menu" => game.menu.is_some(),
                    "fight" => game.battle.is_some(),
                    "cards" => game.duel.is_some(),
                    "dice" => game.dice.is_some(),
                    "giving" => game.give.is_some(),
                    "teaching" => game.teaching.is_some(),
                    "stealing" => game.stealing.is_some(),
                    "list" => game.listing.is_some(),
                    "party" => game.choosing.is_some(),
                    "save" => game.slots.is_some(),
                    _ => game.flute.is_some(),
                };
                match up == want {
                    true => Ok(()),
                    false => Err(format!("{what} up: {up}")),
                }
            }
            Does::OnMap(id, want) => {
                let here = match self.game.transition {
                    Some(_) => "the way",
                    None => assets::MAPS[self.game.map.index()].id,
                };
                match (here == id) == want {
                    true => Ok(()),
                    false => Err(format!("on {here}")),
                }
            }
            _ => return None,
        })
    }

    /// Whether the probe's section `event`, an `expect`, runs without a
    /// trap.
    fn holds(&mut self, event: &str) -> Result<(), String> {
        let probe = self.probe()?;
        self.game.npcs[probe].trigger(event);
        for _ in 0..PATIENCE {
            if !self.game.npcs[probe].busy() {
                let traps = self.game.take_traps();
                return match traps.iter().find(|t| !t.starts_with("expected ")) {
                    Some(trap) => Err(format!("{TRAPPED}{trap}")),
                    None if traps.is_empty() => Ok(()),
                    None => Err(traps.join("; ")),
                };
            }
            self.tick(Buttons::default());
        }
        Err(format!(
            "{TRAPPED}never looked: something's up over the map"
        ))
    }

    /// Till the leader's free to act: on a map, holding nothing up, the
    /// notes of what came in put away.
    fn settle(&mut self) {
        for _ in 0..PATIENCE {
            let game = &mut self.game;
            game.notes.clear();
            if game.transition.is_none() && game.holding.is_none() {
                return;
            }
            self.tick(Buttons::default());
        }
    }

    /// A tick, and what's said heard.
    fn tick(&mut self, input: Buttons) {
        self.game.update(input);
        self.hear();
    }

    /// What's being said now, if it's new.
    fn hear(&mut self) {
        if let Some(d) = &self.game.dialogue {
            let said = (d.text, d.thinking());
            if self.heard.last() != Some(&said) {
                self.heard.push(said);
            }
        }
        if let Some(battle) = &self.game.battle {
            let said = battle.message();
            let last = self.heard.last().map(|&(text, _)| text);
            if !said.is_empty() && last != Some(said) {
                self.heard.push((said.to_owned().leak(), false));
            }
        }
    }

    /// Pressed for a tick, then let go.
    fn tap(&mut self, input: Buttons) {
        self.tick(input);
        self.tick(Buttons::default());
    }

    /// A through what's said, to its end or a question; or till something
    /// else wants the buttons: the flute, a menu, a fight, a shop.
    fn read_on(&mut self) -> Result<(), String> {
        let mut idle = 0;
        for _ in 0..PATIENCE {
            let width = self.game.view().width;
            match &self.game.dialogue {
                Some(d) if d.choosing(width) || d.entering(width) || d.offering(width) => {
                    return Ok(());
                }
                // The Cards up to give from, over what's said.
                _ if self.game.give.is_some() || self.game.teaching.is_some() => return Ok(()),
                Some(_) => {
                    idle = 0;
                    self.tap(button(A));
                }
                // Holding up something given, the talk goes on after.
                None if self.game.holding.is_some() => {
                    idle = 0;
                    self.tick(Buttons::default());
                }
                None => {
                    let game = &self.game;
                    let busy = game.flute.is_some()
                        || game.stealing.is_some()
                        || game.listing.is_some()
                        || game
                            .choosing
                            .as_ref()
                            .is_some_and(|choosing| !choosing.over)
                        || game.who.is_some()
                        || game.menu.is_some()
                        || game.battle.is_some()
                        || game.duel.is_some()
                        || game.dice.is_some()
                        || game.shop.is_some()
                        || game.slots.is_some();
                    if busy || idle > 30 {
                        return Ok(());
                    }
                    // Someone still at it, waiting a while say: not idle.
                    if !game.npcs.iter().any(|npc| npc.busy() || npc.locks()) {
                        idle += 1;
                    }
                    self.tick(Buttons::default());
                }
            }
        }
        Err("still talking".into())
    }

    /// Where the probe is among the NPCs, put on another map too.
    fn probe(&mut self) -> Result<usize, String> {
        let here = (self.game.npcs.iter()).position(|n| n.def.name == NpcDef::PROBE.name);
        if let Some(probe) = here {
            return Ok(probe);
        }
        let mut probe = Npc::new(self.probe, &self.game.map);
        probe.hidden = true;
        (self.game.npcs.push(probe)).map_err(|_| "no room on the map for the test's NPC")?;
        Ok(self.game.npcs.len() - 1)
    }

    /// The probe's section `event` run to its end, or till who walks along is to
    /// be chosen.
    fn script(&mut self, event: &str) -> Result<(), String> {
        let probe = self.probe()?;
        self.game.npcs[probe].trigger(event);
        for _ in 0..PATIENCE {
            if !self.game.npcs[probe].busy() || self.game.choosing.is_some() {
                return Ok(());
            }
            match self.game.dialogue.is_some() {
                true => self.tap(button(A)),
                false => self.tick(Buttons::default()),
            }
        }
        match self.game.flute.is_some() || self.game.menu.is_some() {
            true => Err("never run: the flute or a menu is up".into()),
            false => Err("never done".into()),
        }
    }

    /// Where `target` is, its index if it's someone.
    fn find(&self, target: &Target) -> Result<(Point, Option<usize>), String> {
        match *target {
            Target::Point(at) => Ok((at, None)),
            Target::Npc(name) => {
                let i = (self.game.npcs.iter())
                    .position(|n| n.def.name == name && n.present())
                    .ok_or_else(|| format!("{name} isn't there"))?;
                Ok((self.game.npcs[i].actor.feet(), Some(i)))
            }
        }
    }

    /// Whether the leader could stand with their feet at `feet` on
    /// `level`: the map, and anyone in the way but `but`.
    fn free(&self, feet: Point, level: u8, but: Option<usize>) -> bool {
        let game = &self.game;
        let mut leader = game.player;
        leader.pos = Actor::pos_for(feet);
        let area = leader.hitbox();
        let someone = (game.npcs.iter().enumerate())
            .filter(|&(i, n)| Some(i) != but && n.present() && n.solid() && n.actor.level == level)
            .any(|(_, n)| area.intersection(&n.actor.hitbox()).size != Size::zero());
        let inside = Rectangle::new(Point::zero(), game.map.size_px()).contains(feet);
        inside && !someone && !game.map.is_blocked(&area, level)
    }

    /// Beside someone, facing them, or across a counter from them: where
    /// there's room, and the most room to walk on from; or on a point.
    fn at(&mut self, target: &Target) -> Result<(), String> {
        let (feet, who) = self.find(target)?;
        let level = self.game.player.level;
        let Some(who) = who else {
            self.game.player.pos = Actor::pos_for(feet);
            return Ok(());
        };
        let room = |at: Point| {
            let mut seen = std::collections::HashSet::from([map::tile_of(at)]);
            let mut todo = vec![map::tile_of(at)];
            while let Some(t) = todo.pop().filter(|_| seen.len() < 1000) {
                for d in [Dir::Up, Dir::Down, Dir::Left, Dir::Right] {
                    let next = t + d.delta();
                    let middle = next * map::TILE + Point::new(8, 14);
                    if self.free(middle, level, Some(who)) && seen.insert(next) {
                        todo.push(next);
                    }
                }
            }
            seen.len()
        };
        // Nearest first, but not shut in a corner, like behind a counter.
        let far = if self.game.npcs[who].def.across() {
            2
        } else {
            1
        };
        let sides: Vec<Point> = (1..=far)
            .flat_map(|n| {
                [Dir::Down, Dir::Right, Dir::Left, Dir::Up].map(|d| d.delta() * n * map::TILE)
            })
            .map(|off| feet + off)
            .filter(|&at| self.free(at, level, Some(who)))
            .collect();
        let beside = (sides.iter().copied())
            .find(|&at| room(at) >= ROOM)
            .or_else(|| sides.iter().copied().max_by_key(|&at| room(at)))
            .ok_or("no room beside them")?;
        // A couple of pixels nearer than a tile, so one on the move is
        // still in reach; up against the counter if there's one between.
        let dir = Dir::towards(beside, feet);
        let nearer = |n: i32| beside + dir.delta() * n;
        let near = match (beside - feet).abs() {
            Point { x, y } if x + y > map::TILE => (1..map::TILE)
                .take_while(|&n| self.free(nearer(n), level, Some(who)))
                .last()
                .unwrap_or(0),
            _ => 2,
        };
        self.game.player.pos = Actor::pos_for(nearer(near));
        self.game.player.dir = dir;
        Ok(())
    }

    /// Walking there, tile by tile, the way found around what's in the
    /// way and off warps but the one there; beside someone, facing them.
    fn walk_to(&mut self, target: &Target) -> Result<(), String> {
        let (feet, who) = self.find(target)?;
        let tile = |p: Point| map::tile_of(p);
        let middle = way::middle;
        // Beside them, or else across a counter.
        let around = |n: i32| {
            [Dir::Down, Dir::Right, Dir::Left, Dir::Up].map(|d| tile(feet) + d.delta() * n)
        };
        let goals: Vec<Vec<Point>> = match who {
            Some(_) => vec![around(1).to_vec(), around(2).to_vec()],
            None => vec![vec![tile(feet)]],
        };
        // On the level its zone takes them to, if it has one, as the game
        // does: over a bridge, up a ladder.
        let open = |goals: &[Point], level: u8, t: Point| {
            let level = self.game.map.zone_level(middle(t)).unwrap_or(level);
            let goal = goals.contains(&t);
            let warp = self.game.map.warp_at(middle(t)).is_some();
            (self.free(middle(t), level, who) && (goal || !warp)).then_some(level)
        };
        let from = tile(self.game.player.feet());
        let level = self.game.player.level;
        let columns = self.game.map.size_px().width as i32 / map::TILE;
        let path = (goals.iter())
            .find_map(|goals| way::way(columns, (from, level), goals, |l, t| open(goals, l, t)))
            .ok_or_else(|| format!("no way there from {:?}", self.game.player.feet()))?;
        // From the middle of a tile, not clipping a corner on the way.
        for t in [from].into_iter().chain(path) {
            self.go(middle(t))?;
        }
        if who.is_some() {
            self.up_to(feet);
        }
        Ok(())
    }

    /// Facing `feet`, someone's, and a step or two on, till they're in the
    /// way: close enough to talk to across a counter, not leaning so long
    /// as to push.
    fn up_to(&mut self, feet: Point) {
        let dir = Dir::towards(self.game.player.feet(), feet);
        for _ in 0..6 {
            let was = self.game.player.pos;
            self.tick(walk(dir));
            if self.game.player.pos == was {
                break;
            }
        }
        self.game.player.dir = dir;
    }

    /// Walking straight to `feet`, across, then along.
    fn go(&mut self, feet: Point) -> Result<(), String> {
        let to = Actor::pos_for(feet);
        let mut last = (self.game.player.pos, 0);
        for _ in 0..PATIENCE {
            let d = (to - self.game.player.pos) / crate::walking::SPEED;
            let dir = match (d.x.signum(), d.y.signum()) {
                (1, _) => Dir::Right,
                (-1, _) => Dir::Left,
                (_, 1) => Dir::Down,
                (_, -1) => Dir::Up,
                _ => return Ok(()),
            };
            self.tick(walk(dir));
            last = match self.game.player.pos == last.0 {
                true if last.1 > 20 => {
                    let near = self.game.player.hitbox().offset(2);
                    let by = (self.game.npcs.iter())
                        .filter(|n| n.present() && n.solid())
                        .find(|n| near.intersection(&n.actor.hitbox()).size != Size::zero())
                        .map(|n| n.def.name);
                    let by = match self.game.battle {
                        Some(_) => Some("a fight"),
                        None => by,
                    };
                    let at = self.game.player.feet();
                    return Err(format!("stuck at {at:?}, by {}", by.unwrap_or("the map")));
                }
                true => (last.0, last.1 + 1),
                false => (self.game.player.pos, 0),
            };
        }
        Err("never got there".into())
    }

    /// Out that way: walking till it's another map, all of the way there.
    fn exit(&mut self, dir: Dir) -> Result<(), String> {
        let mut still = 0;
        while self.game.transition.is_none() {
            let was = self.game.player.pos;
            self.tick(walk(dir));
            still = if self.game.player.pos == was {
                still + 1
            } else {
                0
            };
            if still > 60 {
                return Err(format!(
                    "no way out there, from {:?}",
                    self.game.player.feet()
                ));
            }
        }
        self.settle();
        Ok(())
    }

    /// Into a block that way till it slides, and on till it's still.
    fn push(&mut self, dir: Dir) -> Result<(), String> {
        for _ in 0..80 {
            if self.game.pushing.is_some() {
                break;
            }
            self.tick(walk(dir));
        }
        if self.game.pushing.is_none() {
            return Err("nothing pushed".into());
        }
        while self.game.pushing.is_some() {
            self.tick(Buttons::default());
        }
        Ok(())
    }

    /// The choice so named in the question up, then on.
    fn answer(&mut self, choice: &str) -> Result<(), String> {
        // Through what's still said, to the question.
        let width = self.game.view().width;
        if !self
            .game
            .dialogue
            .as_ref()
            .is_some_and(|d| d.choosing(width))
        {
            self.read_on()?;
        }
        if let Some(who) = self.game.who {
            let to = (self.game.party.iter())
                .position(|stats| stats.name.contains(choice))
                .ok_or_else(|| format!("no {choice:?} to fight"))?;
            for _ in 0..who.at().abs_diff(to) {
                self.tap(buttons(|b| match to > who.at() {
                    true => b.right = true,
                    false => b.left = true,
                }));
            }
            self.tap(button(A));
            return self.read_on();
        }
        let d = self.game.dialogue.as_ref().ok_or("nothing asked")?;
        let to = (d.choices().iter())
            .position(|c| c.contains(choice))
            .ok_or_else(|| format!("no choice {choice:?}: {:?}", d.choices()))?;
        let from = d.choice();
        for _ in 0..from.abs_diff(to) {
            self.tap(buttons(|b| {
                if to > from {
                    b.down = true
                } else {
                    b.up = true
                }
            }));
        }
        self.tap(button(A));
        self.read_on()
    }

    /// The code on the keypad up, then on.
    fn enter(&mut self, code: &[u8]) -> Result<(), String> {
        let width = self.game.view().width;
        let up = |game: &Game| (game.dialogue.as_ref()).is_some_and(|d| d.entering(width));
        if !up(&self.game) {
            self.read_on()?;
        }
        for &key in code {
            if !up(&self.game) {
                return Err("no code asked for, or a shorter one".into());
            }
            self.tap(note_button(key));
        }
        match up(&self.game) {
            true => Err("the code's longer".into()),
            false => self.read_on(),
        }
    }

    /// The amount of money asked for moved to `n`, and picked.
    fn offer(&mut self, n: u32) -> Result<(), String> {
        let width = self.game.view().width;
        let now = |game: &Game| {
            let asked = game.dialogue.as_ref().filter(|d| d.offering(width));
            asked.and_then(crate::Dialogue::offering_now)
        };
        if now(&self.game).is_none() {
            self.read_on()?;
        }
        loop {
            let at = now(&self.game).ok_or("no money asked for")?;
            match at.cmp(&n) {
                core::cmp::Ordering::Equal => break,
                core::cmp::Ordering::Less => self.tap(buttons(|b| b.right = true)),
                core::cmp::Ordering::Greater => self.tap(buttons(|b| b.left = true)),
            }
            let to = now(&self.game);
            if to == Some(at) || to.is_some_and(|to| (to < n) != (at < n) && to != n) {
                return Err(format!("it goes to {at}, not {n}"));
            }
        }
        self.tap(button(A));
        self.read_on()
    }

    /// The buttons someone shows, watched, and repeated, or the first one
    /// wrong; then on.
    fn simon(&mut self, win: bool) -> Result<(), String> {
        let width = self.game.view().width;
        for _ in 0..PATIENCE {
            let up = (self.game.dialogue.as_ref()).is_some_and(|d| d.entering(width));
            if up && let Some(signals) = self.game.npcs.iter().find_map(Npc::signals) {
                for n in 0..if win { signals.count } else { 1 } {
                    let key = signals.key(n);
                    self.tap(note_button(if win { key } else { (key + 1) % 7 }));
                }
                while self.game.npcs.iter().any(|n| n.signals().is_some()) {
                    self.tick(Buttons::default());
                }
                return self.read_on();
            }
            match self.game.dialogue.is_some() && !up {
                true => self.tap(button(A)),
                false => self.tick(Buttons::default()),
            }
        }
        Err("nothing to repeat".into())
    }

    /// Y, the skill picked and cast, then on.
    fn cast(&mut self, skill: usize) -> Result<(), String> {
        self.tap(buttons(|b| b.y = true));
        for _ in 0..PATIENCE {
            if self.game.menu.is_some() {
                break;
            }
            match self.game.dialogue.is_some() {
                true => self.tap(button(A)),
                false => self.tick(Buttons::default()),
            }
        }
        let menu = self
            .game
            .menu
            .as_ref()
            .ok_or("Y brought up nothing to cast")?;
        let casts = menu::casts(&self.game.party, false);
        let to = (casts.iter())
            .position(|&(_, s)| s == skill)
            .ok_or("nobody knows it")?;
        let from = menu.cursor();
        for _ in 0..from.abs_diff(to) {
            self.tap(buttons(|b| {
                if to > from {
                    b.down = true
                } else {
                    b.up = true
                }
            }));
        }
        self.tap(button(A));
        for _ in 0..PATIENCE {
            if self.game.spell_fx.is_none() && self.game.menu.is_none() {
                break;
            }
            self.tick(Buttons::default());
        }
        self.read_on()
    }

    /// The song played on the Pan Flute, up from the bag if it isn't;
    /// chosen if it's to be; till it's put away, then on.
    fn play(&mut self, song: Option<usize>, notes: &[u8]) -> Result<(), String> {
        if self.game.flute.is_none() {
            self.game.flute_up(flute::Flute::new());
        }
        self.tick(Buttons::default());
        let flags = &self.game.flags;
        let learnt = |s: usize| flags[usize::from(assets::SONGS[s].flag)];
        let known: Vec<usize> = (0..assets::SONGS.len()).filter(|&s| learnt(s)).collect();
        // The song chosen; for a tune, any, to play on.
        if let Some(top) = self.game.flute.as_ref().and_then(flute::Flute::choosing) {
            let to = match song {
                Some(song) => known.iter().position(|&s| s == song).ok_or("not learnt")?,
                None => top,
            };
            for _ in 0..top.abs_diff(to) {
                self.tap(buttons(
                    |b| if to > top { b.down = true } else { b.up = true },
                ));
            }
            self.tap(button(A));
        }
        for &n in notes {
            self.tap(note_button(n));
        }
        for _ in 0..PATIENCE {
            if self.game.flute.is_none() {
                return self.read_on();
            }
            self.tick(Buttons::default());
        }
        Err("the flute's still up".into())
    }
}
