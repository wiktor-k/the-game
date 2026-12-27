//! Call and Call★: the Cards opened to pick who's called.

use super::*;
use crate::{
    assets::{MONSTERS, SKILLS},
    items::Stats,
    skills,
};

/// What [`Calling::update`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pick {
    Open,
    Closed,
    /// This card was picked, its place in the [`Collection`].
    Card(usize),
}

/// The Cards opened to call a monster by one of them: A on a kind that can
/// be called shows its copies, best first, to choose which, from the
/// weakest: it's used up. Only from two of a kind up: the last is kept.
/// With Call★, one that's one of a kind, not at rest.
#[derive(Default)]
pub struct Calling {
    /// Whether it's Call★.
    star: bool,
    pub(crate) grid: Grid,
    /// Choosing which of the kind with the cursor: the copy, best first.
    which: Option<usize>,
}

impl Calling {
    /// For Call, or Call★ if it's `star`.
    pub fn new(star: bool) -> Self {
        Self {
            star,
            ..Self::default()
        }
    }

    /// Why no `card` of the player's can be called; `None` if one can.
    fn refused(&self, card: usize, owned: &Collection) -> Option<&'static str> {
        let copies = owned.count(card);
        match (CARDS[card].unique, self.star) {
            _ if copies == 0 => Some("Not found yet."),
            _ if CARDS[card].calls.is_empty() && CARDS[card].does.is_empty() => {
                Some("It won't come.")
            }
            (true, false) => Some("It's fast asleep."),
            (false, true) => Some("Call alone will do."),
            (true, true) if owned.resting.contains(&(card as u8)) => Some("Asleep till morning."),
            (false, false) if copies == 1 => Some("It takes two or more."),
            _ => None,
        }
    }

    /// The best of the copies of `card` up to be picked.
    #[cfg(test)]
    pub fn on(self, card: usize) -> Self {
        let mut calling = self;
        (calling.grid.cursor, calling.which) = (card, Some(0));
        calling
    }

    /// A tick with the buttons newly `pressed`: what was picked of
    /// `cards`, if anything yet, and a sound.
    pub fn update(&mut self, pressed: Buttons, cards: &Collection) -> (Pick, Option<Sfx>) {
        let card = self.grid.cursor;
        let copies = cards.of(card);
        if let Some(at) = self.which {
            if pressed.b {
                self.which = None;
                return (Pick::Open, Some(Sfx::Close));
            }
            if pressed.a {
                return (Pick::Card(copies[at].into()), None);
            }
            let to = match () {
                _ if pressed.left => at.saturating_sub(1),
                _ if pressed.right => (at + 1).min(copies.len() - 1),
                _ => at,
            };
            self.which = Some(to);
            self.grid.shown_ticks = match to != at {
                true => 0,
                false => self.grid.shown_ticks.wrapping_add(1),
            };
            return (Pick::Open, (to != at).then_some(Sfx::Cursor));
        }
        if pressed.b {
            return (Pick::Closed, Some(Sfx::Close));
        }
        if pressed.a {
            if self.refused(card, cards).is_some() {
                return (Pick::Open, Some(Sfx::Denied));
            }
            self.which = Some(copies.len() - 1);
            return (Pick::Open, Some(Sfx::Open));
        }
        let moved = self.grid.update(pressed);
        (Pick::Open, moved.then_some(Sfx::Cursor))
    }

    /// Fills `area`, a window: the grid, those that can't be called dimmed;
    /// the card with the cursor, and who would come for `caster`, what
    /// they're at home in and what they know, or why nobody does.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        owned: &Collection,
        caster: &Stats,
    ) -> Result<(), D::Error> {
        let cards = &owned.counts();
        ui::window(d, area)?;
        let left = area.top_left.x + 6;
        let right = area.top_left.x + area.size.width as i32 - 6;
        let top = area.top_left.y + 5;
        ui::text(d, "Call", Point::new(left, top), WHITE)?;
        if self.star {
            let after = Point::new(left + 4 * CHAR.width as i32 + 1, top);
            skills::star(d, after, skills::YELLOW)?;
        }
        divider(d, area, top + 12)?;
        divider(d, area, top + 16 + HEIGHT + 1)?;
        let spare: [u8; CARD_COUNT] =
            core::array::from_fn(|c| match self.refused(c, owned).is_some() {
                true => 0,
                false => cards[c],
            });
        let bottom = self.grid.draw(
            d,
            area,
            (top + 16, top + 12),
            owned,
            &spare,
            |_| None,
            |_| None,
        )?;
        let card = self.grid.cursor;
        let found = cards[card] > 0;
        draw_name(d, card, found, cards[card], (left, right, bottom + 3))?;
        let at = Point::new(left, bottom + 4 + CHAR.height as i32);
        let copies = owned.of(card);
        let copy = copies.get(self.which.unwrap_or(copies.len().saturating_sub(1)));
        let taught = CARDS[card].calls.first().and_then(|&m| owned.taught(m));
        let comes = copy.and_then(|&i| Stats::called(caster, owned.all[usize::from(i)], taught));
        match (self.refused(card, owned), comes) {
            (None, Some(stats)) => {
                let name = CARDS[card].name.len() as i32 + 1;
                let mut x = left + name * CHAR.width as i32;
                for home in skills::leaning(&stats) {
                    skills::crisp(d, skills::home_icon(home), Point::new(x, bottom + 1))?;
                    x += 13;
                }
                let mut s = heapless::String::<64>::new();
                // These fit; what it knows scrolls in after them.
                let _ = write!(
                    s,
                    "HP{} ATK{} SPD{}",
                    stats.max_hp, stats.attack, stats.speed
                );
                for (skill, _) in stats.spells() {
                    let _ = write!(s, " {}", SKILLS[skill].name);
                }
                // And who comes along.
                for &other in CARDS[card].calls.iter().skip(1) {
                    let _ = write!(s, " +{}", MONSTERS[usize::from(other)].name);
                }
                let (width, ticks) = ((right - left) as u32, self.grid.shown_ticks);
                ui::marquee(d, &s, at, width, ticks, WHITE)?;
            }
            // What it does is to be found out.
            (None, None) => {
                let (width, ticks) = ((right - left) as u32, self.grid.shown_ticks);
                ui::marquee(d, CARDS[card].about, at, width, ticks, WHITE)?;
            }
            (Some(why), _) => ui::text(d, why, at, GREY)?,
        }
        if let Some(which) = self.which {
            draw_copies(d, owned, card, &copies, which)?;
        }
        Ok(())
    }
}
