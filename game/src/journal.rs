//! The journal: favours people asked and the main goal, noted by scripts
//! (`(errand …)`, `(done …)`, `(goal …)`), and its tab in the menu.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::{ERRAND_COUNT, ERRANDS, Sfx, Sheet},
    dialogue,
    menu::{ICON, ROW, divider, draw_icon, picker},
    scaled::Dim,
    ui::{self, CHAR, GREY, WHITE, YELLOW},
};

/// An entry a script notes.
pub struct ErrandDef {
    /// Its name in scripts, and by its hash in saves.
    pub id: &'static str,
    pub title: &'static str,
    /// The item it's about; the main goal has none.
    pub icon: Option<u16>,
    pub text: &'static str,
    /// Who gives it, and where.
    pub who: &'static str,
    pub place: &'static str,
    pub face: Option<&'static Sheet>,
}

/// What's in the journal.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct Journal {
    /// The favours, as asked, by index into [`ERRANDS`], and whether each
    /// is done.
    pub favours: heapless::Vec<(u8, bool), ERRAND_COUNT>,
    /// The main goal now, the same.
    pub goal: Option<u8>,
}

impl Journal {
    /// Notes [`ERRANDS`]`[n]`, a favour or the main goal; whether it's
    /// news.
    pub fn note(&mut self, n: u8) -> bool {
        if ERRANDS[usize::from(n)].icon.is_none() {
            return self.goal.replace(n) != Some(n);
        }
        let new = self.favours.iter().all(|&(noted, _)| noted != n);
        if new {
            let _ = self.favours.push((n, false));
        }
        new
    }

    /// The favour `ERRANDS[n]` is done, if it was asked.
    pub fn done(&mut self, n: u8) {
        for (_, done) in self.favours.iter_mut().filter(|(noted, _)| *noted == n) {
            *done = true;
        }
    }

    /// Its rows, each an entry and whether it's done: the main goal, the
    /// favours open, then those done; the newest first.
    fn rows(&self) -> impl Iterator<Item = (&'static ErrandDef, bool)> {
        let favours = |done| (self.favours.iter().rev()).filter(move |entry| entry.1 == done);
        (self.goal.iter().map(|&n| (n, false)))
            .chain(favours(false).chain(favours(true)).copied())
            .map(|(n, done)| (&ERRANDS[usize::from(n)], done))
    }
}

/// The menu's Journal tab.
#[derive(Default)]
pub struct Page {
    /// The journal, as the menu opened.
    pub journal: Journal,
    cursor: usize,
    /// All about the entry with the cursor is up.
    details: bool,
}

/// Lines under the list for an entry's text: must match the 2 the script
/// compiler checks it takes.
const LINES: i32 = 2;

impl Page {
    pub fn new(journal: Journal) -> Self {
        Self {
            journal,
            ..Self::default()
        }
    }

    /// The cursor on this entry of [`ERRANDS`].
    pub fn show(&mut self, n: u8) {
        let entry = &ERRANDS[usize::from(n)];
        let at = (self.journal.rows()).position(|(row, _)| core::ptr::eq(row, entry));
        self.cursor = at.unwrap_or(0);
    }

    /// Whether an entry's details are up, over the list.
    pub fn details(&self) -> bool {
        self.details
    }

    /// Up and down move, A opens an entry's details, A or B closes them;
    /// the sound, if any of these.
    pub fn update(&mut self, pressed: Buttons) -> Option<Sfx> {
        if self.details {
            let close = pressed.a || pressed.b;
            self.details = !close;
            return close.then_some(Sfx::Close);
        }
        let count = self.journal.rows().count();
        if pressed.a && count > 0 {
            self.details = true;
            return Some(Sfx::Open);
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, count);
        (self.cursor != before).then_some(Sfx::Cursor)
    }

    /// The list in the `body` of the menu's window, `area`, and under it
    /// the text of the entry with the cursor.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
        body: &Rectangle,
    ) -> Result<(), D::Error> {
        let (left, top) = (body.top_left.x, body.top_left.y);
        let corner = body.bottom_right().unwrap_or(body.top_left);
        let bottom = corner.y - LINES * CHAR.height as i32;
        divider(d, area, bottom - 4)?;
        let total = self.journal.rows().count();
        let visible = ((bottom - 6 - top) / ROW).max(1) as usize;
        let first = (self.cursor + 1).saturating_sub(visible);
        let shown = self.journal.rows().enumerate().skip(first).take(visible);
        for (n, (entry, done)) in shown {
            let at = Point::new(left, top + (n - first) as i32 * ROW);
            draw_entry(d, entry, done, at)?;
            if n == self.cursor {
                ui::cursor(d, at + Point::new(3, 4), false)?;
            }
        }
        let middle = (left + corner.x) / 2;
        if first > 0 {
            ui::more(d, Point::new(middle, top - 4), true)?;
        }
        if first + visible < total {
            ui::more(d, Point::new(middle, bottom - 4), false)?;
        }
        let height = (bottom - 6 - top) as u32;
        ui::scrollbar(d, corner.x + 3, top, height, (first, visible, total))?;
        let text = match self.journal.rows().nth(self.cursor) {
            Some((entry, _)) => entry.text,
            None => "Nothing yet.",
        };
        let columns = (area.size.width - 8) as usize / CHAR.width as usize;
        let mut at = Point::new(left, bottom);
        for line in dialogue::lines(text, columns) {
            ui::text(d, line, at, WHITE)?;
            at.y += CHAR.height as i32;
        }
        Ok(())
    }

    /// All about the entry with the cursor, in a window over the menu's
    /// `area`: who asked, their face if they have one, and where; then the
    /// entry.
    pub fn draw_details<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        area: &Rectangle,
    ) -> Result<(), D::Error> {
        let Some((entry, done)) = self.journal.rows().nth(self.cursor) else {
            return Ok(());
        };
        let window = picker(area);
        ui::window(d, &window)?;
        let line = CHAR.height as i32 + 1;
        let left = window.top_left.x + 5;
        let mut at = window.top_left + Point::new(5, 5);
        let mut under = at.y;
        if let Some(face) = entry.face {
            face.draw_all(d, at)?;
            under += face.size().height as i32;
            at.x += face.size().width as i32 + 5;
        }
        let right = window.top_left.x + window.size.width as i32 - 4;
        let columns = ((right - at.x) / CHAR.width as i32).max(1) as usize;
        for (text, color) in [(entry.who, WHITE), (entry.place, GREY)] {
            for text in dialogue::lines(text, columns) {
                ui::text(d, text, at, color)?;
                at.y += line;
            }
        }
        let y = under.max(at.y) + 3;
        divider(d, &window, y)?;
        draw_entry(d, entry, done, Point::new(left - 5, y + 5))?;
        let columns = (window.size.width - 8) as usize / CHAR.width as usize;
        let mut at = Point::new(left, y + 5 + ROW + 2);
        for text in dialogue::lines(entry.text, columns) {
            ui::text(d, text, at, WHITE)?;
            at.y += line;
        }
        if done {
            ui::text(d, "Done.", at + Point::new(0, 3), GREY)?;
        }
        Ok(())
    }
}

/// An entry's row: the icon of what it's about and its title, done grey;
/// the main goal yellow, with an exclamation mark.
fn draw_entry<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    entry: &ErrandDef,
    done: bool,
    at: Point,
) -> Result<(), D::Error> {
    let title = at + Point::new(20, 0);
    let Some(item) = entry.icon else {
        ui::text(d, "!", at + Point::new(10, 0), YELLOW)?;
        return ui::text(d, entry.title, title, YELLOW);
    };
    let mut icon = Dim {
        inner: &mut *d,
        light: if done { 4 } else { 8 },
    };
    draw_icon(&mut icon, usize::from(item), at, ROW, ICON)?;
    ui::text(d, entry.title, title, if done { GREY } else { WHITE })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A favour's noted once, done only if it was; the main goal is on top,
    /// then the favours open, the newest first, then those done.
    #[test]
    fn rows_in_order() {
        let favours: std::vec::Vec<u8> = (0..ERRAND_COUNT as u8)
            .filter(|&n| ERRANDS[usize::from(n)].icon.is_some())
            .collect();
        let goal = (0..ERRAND_COUNT as u8)
            .find(|n| !favours.contains(n))
            .unwrap();
        let mut journal = Journal::default();
        journal.done(favours[0]);
        assert_eq!(journal, Journal::default(), "done unasked");
        for &n in &favours[..3] {
            assert!(journal.note(n));
        }
        assert!(!journal.note(favours[0]), "noted twice");
        assert!(journal.note(goal) && !journal.note(goal));
        journal.done(favours[2]);
        assert!(!journal.note(favours[2]), "asked again once done");
        let rows: std::vec::Vec<(&str, bool)> = journal
            .rows()
            .map(|(entry, done)| (entry.id, done))
            .collect();
        let id = |n: u8| ERRANDS[usize::from(n)].id;
        assert_eq!(
            rows,
            [
                (id(goal), false),
                (id(favours[1]), false),
                (id(favours[0]), false),
                (id(favours[2]), true)
            ]
        );
        let mut page = Page::new(journal);
        page.show(favours[0]);
        assert_eq!(page.cursor, 2);
    }
}
