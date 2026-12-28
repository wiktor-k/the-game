//! Stealing from people on the map: a window with what they have and how
//! likely each of it is to be had, a few tries at it for good, whatever
//! comes of them.

#[cfg(test)]
use std::string::String;

use core::fmt::Write as _;

use defs::{LEAF, Loot, MAX_LOOT, Pockets};
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons, Game, Note,
    assets::{CARD_CASE, CARD_ICON, CARDS, GOLD, ITEMS, SKILLS, Sfx},
    battle::spoils::{mastered, steal_practice},
    cards::Card,
    dialogue,
    items::{self, Gain},
    leaves::Shed,
    npc::{self, Op, Pick},
    skills::{self, Kind},
    ui::{self, CHAR, WHITE},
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

/// How many tries are left at `pockets`.
fn tries(robbed: &Robbed, pockets: &Pockets) -> u8 {
    match robbed.iter().find(|&&(who, ..)| who == pockets.who) {
        Some(&(_, used, _)) => pockets.tries.saturating_sub(used),
        None if robbed.is_full() => 0,
        None => pockets.tries,
    }
}

/// What's left in `pockets`, by its place there; cards only with something
/// to keep them in.
fn left(robbed: &Robbed, pockets: &Pockets, cards: bool) -> heapless::Vec<usize, MAX_LOOT> {
    let known = robbed.iter().find(|&&(who, ..)| who == pockets.who);
    let gone = known.map_or(0, |&(_, _, gone)| gone);
    let there = |&n: &usize| gone & (1 << n) == 0;
    let kept = |&n: &usize| cards || !matches!(pockets.things[n].0, Loot::Card(_));
    (0..pockets.things.len())
        .filter(there)
        .filter(kept)
        .collect()
}

/// How likely something had at this `chance` is, in a hundred, with two goes
/// at it for whoever has the `knack`, Steal mastered.
pub(crate) fn likely(chance: u8, knack: bool) -> u8 {
    let miss = u32::from(100 - chance);
    match knack {
        true => 100 - (miss * miss / 100) as u8,
        false => chance,
    }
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
    /// Who of the party does it, and whether they've mastered Steal: then
    /// they have two goes at each thing.
    thief: usize,
    knack: bool,
    row: usize,
    /// Asking whether to take what's in the row, the arrow on Yes if so.
    asking: Option<bool>,
}

impl Stealing {
    /// How likely thing `n` is to be had, in a hundred.
    fn chance(&self, n: usize) -> u8 {
        likely(self.pockets.things[n].1, self.knack)
    }

    /// A tick with the buttons newly `pressed`, `things` still there: what
    /// came of it, and a sound.
    fn update(&mut self, pressed: Buttons, things: &[usize]) -> (Theft, Option<Sfx>) {
        if let Some(yes) = &mut self.asking {
            let answer = ui::answer(pressed, yes);
            if matches!(answer, ui::Answer::Yes | ui::Answer::No) {
                self.asking = None;
            }
            return match answer {
                ui::Answer::Yes => (Theft::Tried(things[self.row]), None),
                ui::Answer::No => (Theft::Open, Some(Sfx::Close)),
                ui::Answer::Moved => (Theft::Open, Some(Sfx::Cursor)),
                ui::Answer::Waiting => (Theft::Open, None),
            };
        }
        if pressed.b {
            return (Theft::Closed, Some(Sfx::Close));
        }
        if pressed.a {
            self.asking = Some(true);
            return (Theft::Open, Some(Sfx::Open));
        }
        let before = self.row;
        self.row = ui::step(before, pressed, things.len());
        (Theft::Open, (self.row != before).then_some(Sfx::Cursor))
    }

    /// Draws the window on a screen this `size`, at the bottom, or at the
    /// `top`: the tries left, and each of `things`; and the question.
    fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        size: Size,
        top: bool,
        tries: u8,
        things: &[usize],
    ) -> Result<(), D::Error> {
        let height = CHAR.height + 11 + SHOWN as u32 * ROW as u32;
        let y = if top { 2 } else { size.height - height - 2 };
        let area = Rectangle::new(Point::new(2, y as i32), Size::new(size.width - 4, height));
        ui::window(d, &area)?;
        let (left, right) = (4, area.size.width as i32 - 4);
        let at = |x: i32, y: i32| area.top_left + Point::new(x, y);
        ui::text(d, "Steal", at(left, 4), WHITE)?;
        let mut line = heapless::String::<20>::new();
        let _ = write!(line, "{tries} {}", if tries == 1 { "try" } else { "tries" });
        ui::text_right(d, &line, at(right, 4), WHITE)?;
        let list = 7 + CHAR.height as i32;
        let first = self.row.saturating_sub(SHOWN - 1);
        for (n, &thing) in things.iter().enumerate().skip(first).take(SHOWN) {
            let y = list + (n - first) as i32 * ROW;
            if n == self.row {
                ui::cursor(d, at(left + 3, y + 5), false)?;
            }
            let (icon, name) = named(self.pockets.things[thing].0);
            skills::crisp(d, icon, at(left + 6, y - 1))?;
            ui::text(d, &name, at(left + 20, y + 1), WHITE)?;
            line.clear();
            let _ = write!(line, "{}%", self.chance(thing));
            ui::text_right(d, &line, at(right, y + 1), WHITE)?;
        }
        let bar = (first, SHOWN, things.len());
        ui::scrollbar(d, at(right + 1, 0).x, at(0, list).y, 3 * ROW as u32, bar)?;
        let Some(yes) = self.asking else {
            return Ok(());
        };
        let mut question = heapless::String::<40>::new();
        let (_, name) = named(self.pockets.things[things[self.row]].0);
        let _ = write!(question, "Steal {name}?");
        let lines: heapless::Vec<&str, 4> = dialogue::lines(&question, 16).collect();
        ui::ask(d, &lines, 0, ["Yes", "No"], area.center(), yes).map(|_| ())
    }
}

impl Game {
    /// What's still to be stolen from `pockets`, if there's a try left.
    fn loot(&self, pockets: &Pockets) -> heapless::Vec<usize, MAX_LOOT> {
        match tries(&self.robbed, pockets) {
            0 => heapless::Vec::new(),
            _ => left(&self.robbed, pockets, self.inventory[CARD_CASE] > 0),
        }
    }

    /// Whether Steal would do something at `npc`: right in front, with
    /// something left to try for.
    pub(crate) fn stealable(&self, npc: usize) -> bool {
        let pockets = self.npcs[npc].def.ops.iter().find_map(|op| match op {
            Op::Steals { pockets, .. } => Some(pockets),
            _ => None,
        });
        self.npc_in_front() == Some(npc) && pockets.is_some_and(|p| !self.loot(p).is_empty())
    }

    /// The window a script asked for, see [`Op::Steals`], open; nothing to
    /// steal, the script goes on.
    pub(crate) fn open_pockets(&mut self) {
        let Pick::Stealing(pockets, thief) = self.pick else {
            return;
        };
        if self.stealing.is_some() {
            return;
        }
        if self.loot(pockets).is_empty() {
            self.pick = Pick::Picked(Some(0));
            return;
        }
        let steal = SKILLS.iter().position(|s| s.kind == Kind::Steal);
        let thief = thief.min(self.party.len() - 1);
        self.stealing = Some(Stealing {
            pockets,
            thief,
            knack: steal.is_some_and(|steal| self.party[thief].mastered(steal)),
            row: 0,
            asking: None,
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
        let things = self.loot(pockets);
        let Some(stealing) = &mut self.stealing else {
            return;
        };
        let (theft, sound) = stealing.update(pressed, &things);
        let thing = match theft {
            Theft::Tried(thing) => thing,
            Theft::Open | Theft::Closed => {
                if theft == Theft::Closed {
                    (self.stealing, self.pick) = (None, Pick::Picked(Some(0)));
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
            (self.stealing, self.pick) = (None, Pick::Picked(None));
            self.play(Sfx::Denied);
            return;
        }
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
        // On to the next, if there's any and a try left.
        let left = self.loot(pockets).len();
        match &mut self.stealing {
            Some(stealing) if left > 0 => stealing.row = stealing.row.min(left - 1),
            _ => (self.stealing, self.pick) = (None, Pick::Picked(Some(0))),
        }
    }

    /// Puts the cursor on `item`, for a script's test.
    #[cfg(test)]
    pub(crate) fn point_at_loot(&mut self, item: usize) -> Result<(), String> {
        let pockets = self.stealing.as_ref().ok_or("no pockets to pick")?.pockets;
        let is = |&n: &usize| pockets.things[n].0 == Loot::Item(item as u16);
        let row = self.loot(pockets).iter().position(is);
        self.stealing.as_mut().ok_or("no pockets to pick")?.row =
            row.ok_or("they don't have it")?;
        Ok(())
    }

    /// Puts what was stolen away, not held up for all to see, with a note.
    fn pocket(&mut self, loot: Loot) {
        let note = match loot {
            Loot::Item(item) => {
                items::add(&mut self.inventory, item.into(), 1);
                Note::Got(Gain::Item(item.into()), 1)
            }
            Loot::Card(card) => {
                self.cards.add(Card::new(card.into(), &mut self.rng));
                Note::Got(Gain::Card(card.into()), 1)
            }
            Loot::Gold(gold) => {
                self.gold += u32::from(gold);
                let mut line = crate::battle::Line::new();
                let _ = write!(line, "Got ${gold}");
                Note::Line(line, false, None)
            }
        };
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
        let tries = tries(&self.robbed, stealing.pockets);
        let things = self.loot(stealing.pockets);
        stealing.draw(d, size, self.dialogue_top(), tries, &things)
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
    /// who says "Hey!" when they catch them, and "Bye." else.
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
            Op::Steals { pockets, caught: 4 },
            Op::Say("Bye."),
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
        assert_eq!(game.loot(leak(pockets(&game))).len(), 4);
        take(&mut game);
        take(&mut game);
        assert_eq!(game.inventory[CARD_CASE + 1], apples + 2, "not both");
        assert!(game.stealing.is_some(), "closed with a try left");
        take(&mut game);
        assert_eq!(game.gold, gold + 30);
        assert!(game.stealing.is_none(), "a fourth try");
        assert_eq!(said(&game), Some("Bye."));
        assert_eq!(game.robbed[..], [(7, 3, 0b01011)]);
        let leaf = |m: usize| game.party[m].affinity[LEAF];
        assert_eq!((leaf(0), leaf(1)), (-3 * GUILT / 2, -3 * GUILT));
        // Not again: nothing to cast there.
        heard(&mut game);
        assert!(!game.stealable(0) && game.y_hint().is_none());
        game.save_to(0);
        game.robbed.clear();
        assert!(game.stealable(0));
        let save = game.saves[0].clone();
        game.start(save);
        assert_eq!(game.robbed[..], [(7, 3, 0b01011)]);
    }

    fn pockets(game: &Game) -> Pockets {
        let of = |op: &Op| match op {
            Op::Steals { pockets, .. } => Some(**pockets),
            _ => None,
        };
        (game.npcs[0].def.ops.iter()).find_map(of).unwrap()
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
        assert!(!game.stealable(0), "a third try");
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

    /// Mastered, it's two goes at each thing, and the window says how likely
    /// that makes it.
    #[test]
    fn mastered_its_likelier() {
        let mut stealing = Stealing {
            pockets: leak(Pockets {
                who: 0,
                tries: 3,
                things: &[(APPLE, 50), (APPLE, 100), (APPLE, 8)],
            }),
            thief: 0,
            knack: false,
            row: 0,
            asking: None,
        };
        assert_eq!([0, 1, 2].map(|n| stealing.chance(n)), [50, 100, 8]);
        stealing.knack = true;
        assert_eq!([0, 1, 2].map(|n| stealing.chance(n)), [75, 100, 16]);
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
