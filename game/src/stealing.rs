//! Stealing from people on the map: a window with what they have and how
//! likely each of it is to be had, a few tries at it for good, whatever
//! comes of them.

#[cfg(test)]
use std::string::String;

use core::fmt::Write as _;

use defs::{LEAF, Loot, MAX_LOOT, Pockets};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons, Game, Note, Opens,
    assets::{CARD_CASE, CARD_ICON, CARDS, GOLD, ITEMS, SKILLS, Sfx},
    battle::spoils::{mastered, steal_practice, stole},
    cards::Card,
    dialogue,
    items::{self, Gain},
    leaves::Shed,
    npc::{self, Op, Pick},
    scaled::Dim,
    skills::{self, Kind},
    ui::{self, CHAR, GREY, WHITE},
};

/// The most people stolen from that a game keeps: then nobody else has
/// anything.
pub const ROBBED: usize = 128;

/// Who's been stolen from, see [`Pockets::who`]: how many tries that took
/// so far, and a bit for each of their things that's gone.
pub type Robbed = heapless::Vec<(u32, u8, u16), ROBBED>;

/// How much further from leaf magic a try takes whoever tries, and the rest
/// of the party half of it.
pub(crate) const GUILT: i8 = 2;

/// Things shown at once, and how tall the row of one is.
const SHOWN: usize = 3;
const ROW: i32 = 13;

/// How someone's pockets stand.
struct Left {
    tries: u8,
    /// A bit for each thing that's gone.
    gone: u16,
    /// What's shown, by its place in them, gone or not; cards only with
    /// something to keep them in.
    shown: heapless::Vec<usize, MAX_LOOT>,
}

impl Left {
    fn of(robbed: &Robbed, pockets: &Pockets, cards: bool) -> Self {
        let kept = |&n: &usize| cards || !matches!(pockets.things[n].0, Loot::Card(_));
        let known = robbed.iter().find(|&&(who, ..)| who == pockets.who);
        let (tries, gone) = match known {
            Some(&(_, used, gone)) => (pockets.tries.saturating_sub(used), gone),
            None if robbed.is_full() => (0, 0),
            None => (pockets.tries, 0),
        };
        Self {
            tries,
            gone,
            shown: (0..pockets.things.len()).filter(kept).collect(),
        }
    }

    fn taken(&self, thing: usize) -> bool {
        self.gone & (1 << thing) != 0
    }

    /// Whether there's a try left, and `thing` to try for.
    fn open(&self, thing: usize) -> bool {
        self.tries > 0 && !self.taken(thing)
    }
}

/// How likely something had at this `chance` is, in a hundred, with so many
/// `goes` at it, see [`crate::items::Stats::goes`].
pub(crate) fn likely(chance: u8, goes: u8) -> u8 {
    let miss = u32::from(100 - chance);
    100 - (0..goes).fold(100, |missed, _| missed * miss / 100) as u8
}

/// A thing's icon and what it's called: money by how much.
pub(crate) fn named(loot: Loot) -> (&'static crate::ui::Sheet<'static>, heapless::String<20>) {
    let mut name = heapless::String::new();
    let (icon, text) = match loot {
        Loot::Item(item) => (ITEMS[usize::from(item)].icon, ITEMS[usize::from(item)].name),
        Loot::Card(card) => (&CARD_ICON, CARDS[usize::from(card)].name),
        Loot::Gold(gold) => {
            let _ = write!(name, "{gold} gold");
            (&GOLD, "")
        }
    };
    let _ = name.push_str(text);
    (icon, name)
}

/// What [`Stealing::update`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Theft {
    Open,
    Closed,
    /// A try at this thing, by its place in the pockets.
    Tried(usize),
}

/// The window up while someone's pockets are picked.
pub(crate) struct Stealing {
    pockets: &'static Pockets,
    /// Who of the party does it, and how many goes they have at each thing.
    thief: usize,
    goes: u8,
    row: usize,
    /// Asking whether to take what's in the row, the arrow on Yes if so.
    asking: Option<bool>,
    /// Whether something was stolen, since it's up.
    stole: bool,
}

impl Stealing {
    /// How likely thing `n` is to be had, in a hundred.
    fn chance(&self, n: usize) -> u8 {
        likely(self.pockets.things[n].1, self.goes)
    }

    /// A tick with the buttons newly `pressed`, with this `left`: what came
    /// of it, and a sound.
    fn update(&mut self, pressed: Buttons, left: &Left) -> (Theft, Option<Sfx>) {
        let thing = left.shown[self.row];
        if let Some(yes) = &mut self.asking {
            let answer = ui::answer(pressed, yes);
            if matches!(answer, ui::Answer::Yes | ui::Answer::No) {
                self.asking = None;
            }
            return match answer {
                ui::Answer::Yes => (Theft::Tried(thing), None),
                ui::Answer::No => (Theft::Open, Some(Sfx::Close)),
                ui::Answer::Moved => (Theft::Open, Some(Sfx::Cursor)),
                ui::Answer::Waiting => (Theft::Open, None),
            };
        }
        if pressed.b {
            return (Theft::Closed, Some(Sfx::Close));
        }
        if pressed.a && !left.open(thing) {
            return (Theft::Open, Some(Sfx::Denied));
        }
        if pressed.a {
            self.asking = Some(true);
            return (Theft::Open, Some(Sfx::Open));
        }
        let before = self.row;
        self.row = ui::step(before, pressed, left.shown.len());
        (Theft::Open, (self.row != before).then_some(Sfx::Cursor))
    }

    /// Draws the window on a screen this `size`, at the bottom, or at the
    /// `top`: how many tries and what's `left`, what can't be tried for in
    /// grey, what's gone marked so; and the question.
    fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        size: Size,
        top: bool,
        left: &Left,
    ) -> Result<(), D::Error> {
        let height = CHAR.height + 11 + SHOWN as u32 * ROW as u32;
        let y = if top { 2 } else { size.height - height - 2 };
        let area = Rectangle::new(Point::new(2, y as i32), Size::new(size.width - 4, height));
        ui::window(d, &area)?;
        let right = area.size.width as i32 - 4;
        let at = |x: i32, y: i32| area.top_left + Point::new(x, y);
        ui::text(d, "Steal", at(4, 4), WHITE)?;
        let mut line = heapless::String::<20>::new();
        let word = if left.tries == 1 { "try" } else { "tries" };
        let _ = write!(line, "{} {word}", left.tries);
        ui::text_right(d, &line, at(right, 4), WHITE)?;
        let list = 7 + CHAR.height as i32;
        let first = self.row.saturating_sub(SHOWN - 1);
        for (n, &thing) in left.shown.iter().enumerate().skip(first).take(SHOWN) {
            let y = list + (n - first) as i32 * ROW;
            if n == self.row {
                ui::cursor(d, at(7, y + 5), false)?;
            }
            let (color, light) = match left.open(thing) {
                true => (WHITE, 8),
                false => (GREY, 4),
            };
            let (icon, name) = named(self.pockets.things[thing].0);
            skills::crisp(&mut Dim { inner: d, light }, icon, at(10, y - 1))?;
            ui::text(d, &name, at(24, y + 1), color)?;
            line.clear();
            let _ = match left.taken(thing) {
                true => line.push_str("Got").map_err(|_| core::fmt::Error),
                false => write!(line, "{}%", self.chance(thing)),
            };
            ui::text_right(d, &line, at(right, y + 1), color)?;
        }
        let bar = (first, SHOWN, left.shown.len());
        ui::scrollbar(d, at(right + 1, 0).x, at(0, list).y, 3 * ROW as u32, bar)?;
        let Some(yes) = self.asking else {
            return Ok(());
        };
        let mut question = heapless::String::<40>::new();
        let (_, name) = named(self.pockets.things[left.shown[self.row]].0);
        let _ = write!(question, "Steal {name}?");
        let lines: heapless::Vec<&str, 4> = dialogue::lines(&question, 16).collect();
        ui::ask(d, &lines, 0, ["Yes", "No"], area.center(), yes).map(|_| ())
    }
}

impl Game {
    /// How `pockets` stand.
    fn left(&self, pockets: &Pockets) -> Left {
        Left::of(&self.robbed, pockets, self.inventory[CARD_CASE] > 0)
    }

    /// The same, of `npc`'s, if they have any.
    fn left_of(&self, npc: usize) -> Option<Left> {
        let pockets = self.npcs[npc].def.ops.iter().find_map(|op| match op {
            Op::Steals { pockets, .. } => Some(pockets),
            _ => None,
        });
        pockets.map(|pockets| self.left(pockets))
    }

    /// Whether Steal would do something at `npc`, who does something about it:
    /// right in front, with something in their pockets, or that was, to look
    /// back on; or none at all, only what their script does.
    pub(crate) fn stealable(&self, npc: usize) -> bool {
        let has = |left: Left| !left.shown.is_empty();
        self.npc_in_front() == Some(npc) && self.left_of(npc).is_none_or(has)
    }

    /// Whether every try at `npc` is used up: only to look, Steal is free.
    pub(crate) fn no_tries(&self, npc: usize) -> bool {
        self.left_of(npc).is_some_and(|left| left.tries == 0)
    }

    /// The window a script asked for, see [`Op::Steals`], open; nothing to
    /// show, the script goes on.
    pub(crate) fn open_pockets(&mut self) {
        let Pick::Stealing(pockets, thief) = self.pick else {
            return;
        };
        if self.stealing.is_some() {
            return;
        }
        if self.left(pockets).shown.is_empty() {
            self.pick = Pick::Stolen(None);
            return;
        }
        let steal = SKILLS.iter().position(|s| s.kind == Kind::Steal);
        let thief = thief.min(self.party.len() - 1);
        self.stealing = Some(Stealing {
            pockets,
            thief,
            goes: steal.map_or(1, |steal| self.party[thief].goes(steal)),
            row: 0,
            asking: None,
            stole: false,
        });
        self.play(Sfx::Open);
    }

    /// Someone's pockets, till they're closed, or a try fails: the script
    /// that asked goes on, or on where they're caught. Every try is one
    /// less, and takes the party away from leaf magic.
    pub(crate) fn update_stealing(&mut self, pressed: Buttons) {
        let Some(stealing) = &self.stealing else {
            return;
        };
        let (pockets, thief) = (stealing.pockets, stealing.thief);
        let left = self.left(pockets);
        let Some(stealing) = &mut self.stealing else {
            return;
        };
        let (theft, sound) = stealing.update(pressed, &left);
        let thing = match theft {
            Theft::Tried(thing) => thing,
            Theft::Open | Theft::Closed => {
                if theft == Theft::Closed {
                    self.pick = Pick::Stolen(stealing.stole.then_some(true));
                    self.stealing = None;
                }
                if let Some(sfx) = sound {
                    self.play(sfx);
                }
                return;
            }
        };
        let works = npc::roll(&mut self.rng) % 100 < u32::from(stealing.chance(thing));
        let known = (self.robbed.iter()).position(|&(who, ..)| who == pockets.who);
        let at = known.unwrap_or_else(|| {
            let _ = self.robbed.push((pockets.who, 0, 0));
            self.robbed.len() - 1
        });
        self.robbed[at].1 += 1;
        skills::sway(&mut self.party, thief, LEAF, -GUILT);
        self.shed = Some(Shed::new(thief, true));
        if !works {
            (self.stealing, self.pick) = (None, Pick::Stolen(Some(false)));
            self.play(Sfx::Denied);
            return;
        }
        stealing.stole = true;
        self.robbed[at].2 |= 1 << thing;
        let (loot, chance) = pockets.things[thing];
        self.pocket(loot);
        self.play(Sfx::Item);
        if let Some(steal) = SKILLS.iter().position(|s| s.kind == Kind::Steal) {
            self.party[thief].practise(steal, steal_practice(chance));
            for line in mastered(&mut self.party[thief]) {
                let _ = self.notes.push_back(Note::Line(line, true, None));
                self.play(Sfx::LevelUp);
            }
        }
    }

    /// Puts the cursor on `item`, for a script's test.
    #[cfg(test)]
    pub(crate) fn point_at_loot(&mut self, item: usize) -> Result<(), String> {
        let pockets = self.stealing.as_ref().ok_or("no pockets to pick")?.pockets;
        let left = self.left(pockets);
        let is = |&n: &usize| left.open(n) && pockets.things[n].0 == Loot::Item(item as u16);
        let row = left.shown.iter().position(is);
        self.stealing.as_mut().ok_or("no pockets to pick")?.row =
            row.ok_or("they don't have it")?;
        Ok(())
    }

    /// Puts what was stolen away, not held up for all to see, with a note.
    fn pocket(&mut self, loot: Loot) {
        let gain = match loot {
            Loot::Item(item) => {
                items::add(&mut self.inventory, item.into(), 1);
                Some(Gain::Item(item.into()))
            }
            Loot::Card(card) => {
                self.cards.add(Card::new(card.into(), &mut self.rng));
                Some(Gain::Card(card.into()))
            }
            Loot::Gold(gold) => {
                self.gold += u32::from(gold);
                None
            }
        };
        let note = Note::Line(stole(loot), false, gain.map(Opens::Gain));
        let _ = self.notes.push_back(note);
    }

    /// Draws the window, if it's up, away from the leader.
    pub(crate) fn draw_stealing<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        size: Size,
    ) -> Result<(), D::Error> {
        let Some(stealing) = &self.stealing else {
            return Ok(());
        };
        let left = self.left(stealing.pockets);
        stealing.draw(d, size, self.dialogue_top(), &left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fixtures::leak,
        npc::NpcDef,
        npc_tests::{NPC_MAP, alone_with},
        skills::MAX_SLOTS,
        tests::{PRESS_A, tap, until_cast},
    };

    const B: Buttons = button(1);
    const DOWN: Buttons = button(2);
    const Y: Buttons = button(3);

    const fn button(n: u8) -> Buttons {
        Buttons {
            up: false,
            down: n == 2,
            left: false,
            right: false,
            center: false,
            a: false,
            b: n == 1,
            x: false,
            y: n == 3,
            repeat: false,
        }
    }

    fn steal() -> usize {
        let steal = SKILLS.iter().position(|s| s.kind == Kind::Steal);
        steal.expect("no Steal")
    }

    /// Two people, the second a thief, before someone with these `things`,
    /// who says "Hey!" when they catch them, "Mine?" when something's gone,
    /// and "Bye." when nothing was tried.
    fn before(things: &'static [(Loot, u8)], tries: u8) -> Game {
        let pockets = leak(Pockets {
            who: 7,
            tries,
            things,
        });
        let ops = leak([
            Op::AskCast {
                spells: leak([steal() as u16]),
                scrolls: &[],
                otherwise: None,
            },
            Op::Steals { pockets, caught: 7 },
            Op::JumpIfWon {
                value: true,
                target: 5,
            },
            Op::Say("Bye."),
            Op::End,
            Op::Say("Mine?"),
            Op::End,
            Op::Say("Hey!"),
            Op::End,
        ]);
        let mut game = alone_with(NpcDef {
            ops,
            talk: None,
            events: &[(npc::CAST_EVENT, 0)],
            ..NPC_MAP.npcs[0]
        });
        let _ = game.party.push(crate::items::Stats::new(1));
        for stats in &mut game.party {
            stats.affinity = [0; 5];
            stats.scrolls = [None; MAX_SLOTS];
        }
        game.party[1].learnt[steal()] = 1;
        game.party[1].mp = 20;
        game
    }

    fn cast(game: &mut Game) {
        tap(game, Y);
        assert!(game.menu.is_some(), "Y did nothing");
        tap(game, PRESS_A);
        until_cast(game);
        assert!(game.stealing.is_some(), "no window");
    }

    /// The thing with the cursor, and Yes.
    fn take(game: &mut Game) {
        tap(game, PRESS_A);
        tap(game, PRESS_A);
    }

    /// A till what's said is over.
    fn heard(game: &mut Game) {
        for _ in 0..4 {
            tap(game, PRESS_A);
        }
        assert!(game.dialogue.is_none(), "still talking");
    }

    fn said(game: &Game) -> Option<&'static str> {
        game.dialogue.as_ref().map(|d| d.text)
    }

    /// Something but the Cards.
    const APPLE: Loot = Loot::Item(CARD_CASE as u16 + 1);

    /// Each try is one less, for good, whatever comes of it, saved too; what
    /// they had two of is two things. It takes the thief away from leaf
    /// magic, and the others half as far.
    #[test]
    fn a_few_tries_ever() {
        const THINGS: [(Loot, u8); 5] = [
            (APPLE, 100),
            (APPLE, 100),
            (Loot::Card(0), 100),
            (Loot::Gold(30), 100),
            (Loot::Item(CARD_CASE as u16 + 2), 100),
        ];
        let mut game = before(&THINGS, 3);
        let (gold, apples) = (game.gold, game.inventory[CARD_CASE + 1]);
        cast(&mut game);
        // Asked first; without the Cards, no cards.
        tap(&mut game, PRESS_A);
        tap(&mut game, B);
        assert!(game.robbed.is_empty() && game.stealing.is_some());
        assert_eq!(game.left_of(0).unwrap().shown.len(), 4);
        take(&mut game);
        let told = |note: &Note| matches!(note, Note::Line(line, ..) if *line == stole(APPLE));
        assert!(game.notes.iter().any(told) && stole(APPLE).starts_with("Stole "));
        // Gone, it stays where it was, not to be had again.
        take(&mut game);
        assert_eq!(game.inventory[CARD_CASE + 1], apples + 1);
        for _ in 0..2 {
            tap(&mut game, DOWN);
            take(&mut game);
        }
        assert_eq!(game.inventory[CARD_CASE + 1], apples + 2, "not both");
        assert_eq!(game.gold, gold + 30);
        tap(&mut game, DOWN);
        take(&mut game);
        assert!(game.stealing.is_some(), "closed by itself");
        tap(&mut game, B);
        assert_eq!(said(&game), Some("Mine?"));
        assert_eq!(game.robbed[..], [(7, 3, 0b01011)]);
        let leaf = |m: usize| game.party[m].affinity[LEAF];
        assert_eq!((leaf(0), leaf(1)), (-3 * GUILT / 2, -3 * GUILT));
        // Not again, only to look, for nothing.
        heard(&mut game);
        game.party[1].mp = 0;
        cast(&mut game);
        take(&mut game);
        assert!(game.stealing.is_some());
        assert_eq!((game.robbed[0].1, game.party[1].mp), (3, 0));
        tap(&mut game, B);
        assert_eq!(said(&game), Some("Bye."));
        game.save_to(0);
        game.robbed.clear();
        let save = game.saves[0].clone();
        game.start(save);
        assert_eq!(game.robbed[..], [(7, 3, 0b01011)]);
    }

    /// Caught, the window closes and they say so; the next time there's a
    /// try less. Backed out of, nothing's lost.
    #[test]
    fn caught_it_closes() {
        const THINGS: [(Loot, u8); 2] = [(APPLE, 1), (APPLE, 1)];
        let mut game = before(&THINGS, 2);
        cast(&mut game);
        tap(&mut game, B);
        assert_eq!(said(&game), Some("Bye."));
        assert!(game.robbed.is_empty());
        heard(&mut game);
        let apples = game.inventory[CARD_CASE + 1];
        for used in 1..=2 {
            cast(&mut game);
            // The next roll's no luck.
            game.rng = 1;
            tap(&mut game, DOWN);
            take(&mut game);
            assert!(game.stealing.is_none(), "still at it");
            assert_eq!(said(&game), Some("Hey!"));
            assert_eq!(game.robbed[..], [(7, used, 0)]);
            heard(&mut game);
        }
        assert_eq!(game.inventory[CARD_CASE + 1], apples);
        assert!(game.no_tries(0), "a third try");
    }

    /// Only from right in front, and only by who's learnt it: its scroll
    /// isn't used up for a try.
    #[test]
    fn it_takes_a_thief_up_close() {
        let mut game = before(&[(APPLE, 50)], 3);
        assert!(game.stealable(0) && game.y_does().is_some());
        let feet = game.player.pos;
        game.player.pos.y += 12 * crate::actor::SUBPX;
        assert!(!game.stealable(0) && game.y_does().is_none(), "from afar");
        game.player.pos = feet;
        game.party[1].learnt[steal()] = 0;
        let scroll = (0..ITEMS.len()).find(|&i| skills::taught(i) == Some(steal()));
        game.inventory[scroll.expect("no scroll")] = 1;
        assert!(game.y_does().is_none(), "with the scroll");
    }

    /// Mastered, it's two goes at each thing, or three with something worn
    /// that steals, and the window says how likely that makes it.
    #[test]
    fn mastered_its_likelier() {
        let mut stealing = Stealing {
            pockets: leak(Pockets {
                who: 0,
                tries: 3,
                things: &[(APPLE, 50), (APPLE, 100), (APPLE, 8)],
            }),
            thief: 0,
            goes: 1,
            row: 0,
            asking: None,
            stole: false,
        };
        assert_eq!([0, 1, 2].map(|n| stealing.chance(n)), [50, 100, 8]);
        stealing.goes = 2;
        assert_eq!([0, 1, 2].map(|n| stealing.chance(n)), [75, 100, 16]);
        stealing.goes = 3;
        assert_eq!([0, 1, 2].map(|n| stealing.chance(n)), [88, 100, 23]);
    }

    /// `(affinity …)`: the leader's moved, the others half as far, both
    /// away from the opposite element; leaves rise or fall with leaf magic.
    #[test]
    fn a_script_moves_affinities() {
        use defs::Spell;
        let (fire, ice) = (Spell::Fire as usize, Spell::Ice as usize);
        static OPS: [Op; 3] = [
            Op::Sway {
                home: LEAF as u8,
                by: 5,
            },
            Op::Sway { home: 0, by: -4 },
            Op::End,
        ];
        assert_eq!(fire, 0);
        let mut game = crate::npc_tests::talking(&OPS);
        let _ = game.party.push(crate::items::Stats::new(1));
        for stats in &mut game.party {
            stats.affinity = [0; 5];
        }
        tap(&mut game, PRESS_A);
        let of = |m: usize| [LEAF, fire, ice].map(|home| game.party[m].affinity[home]);
        assert_eq!((of(0), of(1)), ([5, -4, 4], [2, -2, 2]));
        assert!(game.shed.is_some(), "no leaves");
    }
}
