//! Teaching monsters: the Cards opened to pick a kind of them, then the skill
//! it learns, for so many scrolls of it.

use super::*;
use crate::{
    assets::{ITEM_COUNT, SKILLS},
    battle::{MonsterDef, kind_of},
    dialogue,
    items::Stats,
    skills,
};

/// Skills shown at once, and how tall the row of one is.
const SHOWN: usize = 5;
const ROW: i32 = 13;

/// What [`Teaching::update`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lesson {
    Open,
    Closed,
    /// This card's kind learnt what this scroll teaches.
    Taught {
        card: usize,
        scroll: usize,
    },
}

/// The Cards opened to teach monsters: A on a card that calls one shows what
/// it could learn, by the scrolls in the bag, how many it takes of each and
/// what it'd do; A on one asks. A kind is taught one skill, whichever card
/// calls it: another goes in its place.
#[derive(Default)]
pub struct Teaching {
    grid: Grid,
    /// Choosing the skill: the row with the cursor.
    row: Option<usize>,
    /// Asking whether to teach it, the arrow on Yes if so.
    asking: Option<bool>,
    /// Why not, till the cursor moves.
    said: &'static str,
}

/// The kind of monster `card` calls, by number, if it does.
fn calls(card: usize) -> Option<(u16, &'static MonsterDef)> {
    let &kind = CARDS[card].calls.first()?;
    Some((kind, kind_of(kind)))
}

/// The scrolls in the bag that'd teach the kind `card` calls something it
/// doesn't know.
fn lessons(card: usize, owned: &Collection, inventory: &[u8]) -> heapless::Vec<u16, ITEM_COUNT> {
    let Some((kind, def)) = calls(card) else {
        return heapless::Vec::new();
    };
    let new = |scroll: usize| {
        skills::taught(scroll).is_some_and(|skill| {
            !def.skills.contains(&(skill as u16)) && owned.taught(kind) != Some(skill)
        })
    };
    (0..ITEM_COUNT)
        .filter(|&i| inventory[i] > 0 && ITEMS[i].lesson > 0 && new(i))
        .map(|i| i as u16)
        .collect()
}

/// Why `card`'s kind can't be taught by `scroll` now: too few of them, or
/// it'll never have the MP. `None` if it can.
fn lacks(card: usize, scroll: usize, inventory: &[u8]) -> Option<&'static str> {
    let mp = calls(card).map_or(0, |(_, def)| def.mp);
    let costs = skills::taught(scroll).map_or(0, |skill| SKILLS[skill].mp);
    match () {
        _ if costs > mp => Some("It hasn't the MP."),
        _ if inventory[scroll] < ITEMS[scroll].lesson => Some("It takes more."),
        _ => None,
    }
}

impl Teaching {
    /// On the first card there is that calls someone.
    pub fn new(owned: &Collection) -> Self {
        let mut teaching = Self::default();
        let first = (0..CARD_COUNT).find(|&c| calls(c).is_some() && owned.count(c) > 0);
        teaching.grid.cursor = first.unwrap_or(0);
        teaching
    }

    /// A tick with the buttons newly `pressed`: what came of it, the
    /// scrolls gone from the bag and the skill known if somebody's taught;
    /// and a sound.
    pub fn update(
        &mut self,
        pressed: Buttons,
        owned: &mut Collection,
        inventory: &mut [u8],
    ) -> (Lesson, Option<Sfx>) {
        let card = self.grid.cursor;
        let scrolls = lessons(card, owned, inventory);
        let Some(row) = self.row else {
            return self.choose_card(pressed, owned, scrolls.is_empty());
        };
        let scroll = usize::from(scrolls[row]);
        if let Some(yes) = &mut self.asking {
            return match ui::answer(pressed, yes) {
                ui::Answer::Moved => (Lesson::Open, Some(Sfx::Cursor)),
                ui::Answer::No => {
                    self.asking = None;
                    (Lesson::Open, Some(Sfx::Close))
                }
                ui::Answer::Yes => {
                    inventory[scroll] -= ITEMS[scroll].lesson;
                    if let Some(skill) = skills::taught(scroll) {
                        owned.teach(card, skill);
                    }
                    (Lesson::Taught { card, scroll }, None)
                }
                ui::Answer::Waiting => (Lesson::Open, None),
            };
        }
        if pressed.b {
            (self.row, self.said) = (None, "");
            return (Lesson::Open, Some(Sfx::Close));
        }
        if pressed.a {
            self.said = lacks(card, scroll, inventory).unwrap_or_default();
            if !self.said.is_empty() {
                return (Lesson::Open, Some(Sfx::Denied));
            }
            // Yes at first, but No if it'd forget something.
            self.asking = Some(calls(card).is_none_or(|(kind, _)| owned.taught(kind).is_none()));
            return (Lesson::Open, Some(Sfx::Open));
        }
        let to = ui::step(row, pressed, scrolls.len());
        self.row = Some(to);
        if to == row {
            return (Lesson::Open, None);
        }
        self.said = "";
        (Lesson::Open, Some(Sfx::Cursor))
    }

    /// Going round the grid, `nothing` in the bag to teach the one with the
    /// cursor.
    fn choose_card(
        &mut self,
        pressed: Buttons,
        owned: &Collection,
        nothing: bool,
    ) -> (Lesson, Option<Sfx>) {
        if pressed.b {
            return (Lesson::Closed, Some(Sfx::Close));
        }
        if pressed.a {
            let refused = self.refused(owned).is_some();
            if refused || nothing {
                self.said = if refused { "" } else { "No scroll for it." };
                return (Lesson::Open, Some(Sfx::Denied));
            }
            self.row = Some(0);
            return (Lesson::Open, Some(Sfx::Open));
        }
        if !self.grid.update(pressed) {
            return (Lesson::Open, None);
        }
        self.said = "";
        (Lesson::Open, Some(Sfx::Cursor))
    }

    /// Why the card with the cursor can't be taught by; `None` if it can.
    fn refused(&self, owned: &Collection) -> Option<&'static str> {
        match () {
            _ if owned.count(self.grid.cursor) == 0 => Some("Not found yet."),
            _ if calls(self.grid.cursor).is_none() => Some("It won't learn."),
            _ => None,
        }
    }

    /// Fills `area`, a window: the grid, those that can't be taught dimmed,
    /// and what the one with the cursor knows; or what it could learn, by
    /// how many scrolls of those there are, what that'd do for `caster` as
    /// the best of its cards calls it, and the question.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        owned: &Collection,
        inventory: &[u8],
        caster: &Stats,
    ) -> Result<(), D::Error> {
        ui::window(d, area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;
        let ticks = ui::CLOCK.load(core::sync::atomic::Ordering::Relaxed);
        let width = (right - left) as u32;
        let card = self.grid.cursor;
        divider(d, area, top + 12)?;
        let (Some(row), Some((kind, def))) = (self.row, calls(card)) else {
            ui::text(d, "Teach", Point::new(left, top), WHITE)?;
            divider(d, area, top + 16 + HEIGHT + 1)?;
            let counts = owned.counts();
            let usable: [u8; CARD_COUNT] =
                core::array::from_fn(|c| calls(c).map_or(0, |_| counts[c]));
            let tops = (top + 16, top + 12);
            let bottom = (self.grid).draw(d, area, tops, owned, &usable, |_| None, |_| None)?;
            let found = counts[card] > 0;
            draw_name(d, card, found, counts[card], (left, right, bottom + 3))?;
            let at = Point::new(left, bottom + 4 + CHAR.height as i32);
            let (Some((kind, def)), None) = (calls(card), self.refused(owned)) else {
                return ui::text(d, self.refused(owned).unwrap_or_default(), at, GREY);
            };
            if !self.said.is_empty() {
                return ui::text(d, self.said, at, GREY);
            }
            // What it knows, what it was taught last.
            let own = def.skills.iter().map(|&skill| usize::from(skill));
            let mut knows = heapless::String::<96>::new();
            let mut x = left + (CARDS[card].name.len() as i32 + 1) * CHAR.width as i32;
            for (n, skill) in own.chain(owned.taught(kind)).enumerate() {
                let and = if n == 0 { "Knows " } else { ", " };
                let _ = write!(knows, "{and}{}", SKILLS[skill].name);
                // As many icons as fit before the count.
                if x + 12 < right - 3 * CHAR.width as i32 {
                    let icon = ITEMS[skills::scroll_of(skill)].icon;
                    skills::crisp(d, icon, Point::new(x, bottom + 1))?;
                    x += 13;
                }
            }
            if knows.is_empty() {
                let _ = knows.push_str("Knows no skills");
            }
            return ui::marquee(d, &knows, at, width, ticks, WHITE);
        };

        let mut title = heapless::String::<32>::new();
        let _ = write!(title, "Teach {}", CARDS[card].name);
        ui::text(d, &title, Point::new(left, top), WHITE)?;
        let list = top + 16;
        let bottom = list + SHOWN as i32 * ROW + 2;
        divider(d, area, bottom)?;
        let scrolls = lessons(card, owned, inventory);
        let first = row.saturating_sub(SHOWN - 1);
        for (n, &scroll) in scrolls.iter().enumerate().skip(first).take(SHOWN) {
            let scroll = usize::from(scroll);
            let Some(skill) = skills::taught(scroll) else {
                continue;
            };
            let y = list + (n - first) as i32 * ROW;
            if n == row {
                ui::cursor(d, Point::new(left + 3, y + 5), false)?;
            }
            let color = match lacks(card, scroll, inventory) {
                Some(_) => GREY,
                None => WHITE,
            };
            let mut count = heapless::String::<8>::new();
            let _ = write!(count, "{}/{}", inventory[scroll], ITEMS[scroll].lesson);
            let after = [("", color), (count.as_str(), color)];
            skills::draw_row(d, (skill, None, false), color, (left + 7, right, y), after)?;
        }
        let bar = (first, SHOWN, scrolls.len());
        ui::scrollbar(d, right + 2, list, (SHOWN as i32 * ROW) as u32, bar)?;

        // What it'd do, called by the best of its cards, and what that
        // changes in what it knows already.
        let (Some(best), Some(skill)) =
            (owned.best(card), skills::taught(usize::from(scrolls[row])))
        else {
            return Ok(());
        };
        let old = owned.taught(kind);
        let mut line = heapless::String::<96>::new();
        if let (Some(now), Some(then)) = (
            Stats::called(caster, best, old),
            Stats::called(caster, best, Some(skill)),
        ) {
            let _ = skills::does(&mut line, skill, then.power(skill, None));
            ui::marquee(d, &line, Point::new(left, bottom + 4), width, ticks, WHITE)?;
            line.clear();
            let _ = match SKILLS[skill].mp {
                0 => line.push_str("No MP"),
                mp => write!(line, "{mp} of its {}-{} MP", def.mp / 2, def.mp)
                    .map_err(|_| Default::default()),
            };
            for own in def.skills.iter().map(|&own| usize::from(own)) {
                let (now, then) = (now.power(own, None), then.power(own, None));
                let how = match then.cmp(&now) {
                    core::cmp::Ordering::Less => "weaker",
                    core::cmp::Ordering::Equal => continue,
                    core::cmp::Ordering::Greater => "stronger",
                };
                let _ = write!(line, ", {} {how}", SKILLS[own].name);
            }
        }
        if !self.said.is_empty() {
            line.clear();
            let _ = line.push_str(self.said);
        }
        ui::marquee(d, &line, Point::new(left, bottom + 14), width, ticks, GREY)?;

        let Some(yes) = self.asking else {
            return Ok(());
        };
        let scroll = usize::from(scrolls[row]);
        let mut question = heapless::String::<96>::new();
        let _ = write!(
            question,
            "Teach {} for {} scrolls?",
            SKILLS[skill].name, ITEMS[scroll].lesson
        );
        if let Some(old) = old {
            let _ = write!(question, " It forgets {}.", SKILLS[old].name);
        }
        let lines: heapless::Vec<&str, 6> = dialogue::lines(&question, 16).collect();
        ui::ask(d, &lines, 0, ["Yes", "No"], area.center(), yes).map(|_| ())
    }
}
