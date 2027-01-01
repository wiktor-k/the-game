//! The Pan Flute: a note on each button but B, low to high ↓ ← → ↑ A X Y
//! (G A B C D E F),
//! and the songs from `songs.lisp` once learnt, played by their notes in
//! a row; learnt by playing them after their notes shown. Any other notes
//! are a song of the player's own, over after a pause, and graded (see
//! [`melody`]); or a tune someone nearby listens for, heard as soon as
//! it's played (`(on song (notes …))`).

use defs::MAX_NOTES;
pub use defs::{OnMap, SongEffect};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::{EMOTE_SLOW, EMOTES, SLEEPY, SONGS},
    items::boost_icon,
    melody, ui,
};

/// A song for the Pan Flute, from `songs.lisp`.
pub struct SongDef {
    pub name: &'static str,
    /// Low to high, as the buttons go: see [`note`].
    pub notes: &'static [u8],
    /// How long each note lasts, played back, in tenths of a second.
    pub beats: &'static [u8],
    /// Set once it's learnt, played after `(teach-song …)`.
    pub flag: u16,
    /// What it is to NPCs nearby: their `(on song …)` section.
    pub event: &'static str,
    /// What it does played in battle, if anything.
    pub battle: Option<SongEffect>,
    /// What it does played on the map, if anything, besides what NPCs
    /// make of it.
    pub map: Option<OnMap>,
}

/// A song played: ticks before it plays back, and after it before the
/// flute's put away; a tenth of a second, what a song's beats count.
const LEAD: u16 = 24;
const AFTER: u16 = 40;
/// Taught a song, ticks a wrong note stays up, to see what went wrong.
const MISSED: u16 = 100;
/// Ticks without a note that end a song of the player's own.
const PAUSE: u16 = 2 * crate::TICKS_PER_SECOND as u16;
const TENTH: u16 = (crate::TICKS_PER_SECOND / 10) as u16;
/// How many songs under the one on top show an edge.
const STACKED: usize = 3;
/// Between the staff's lines, in pixels: a note a half of it.
const LINES: i32 = 6;
/// The flute's sheets: parchment, a brown edge, notes in ink, to look
/// like sheet music rather than a menu.
const PAPER: Rgb565 = Rgb565::new(29, 54, 22);
const PAPER_EDGE: Rgb565 = Rgb565::new(26, 46, 17);
const BROWN: Rgb565 = Rgb565::new(11, 14, 4);
const INK: Rgb565 = Rgb565::new(5, 7, 2);
/// A song's notes on its card, and the stems of the notes played.
const PENCIL: Rgb565 = Rgb565::new(17, 30, 12);
/// The staff's lines; faded, as the clef, while a song's chosen.
const LINE: Rgb565 = Rgb565::new(20, 34, 13);
const FADED: Rgb565 = Rgb565::new(24, 44, 17);
/// Lit, a note in a song played.
const LIT: Rgb565 = Rgb565::new(4, 30, 6);
/// A song's notes to play after, before they're played; one played wrong.
const FAINT: Rgb565 = Rgb565::new(23, 40, 15);
const WRONG: Rgb565 = Rgb565::new(24, 10, 4);

/// A treble clef at the staff's start, its top seven pixels over the top
/// line, its curl around G.
const CLEF: [&str; 37] = [
    "......##..",
    ".....#..#.",
    ".....#..#.",
    ".....#..#.",
    ".....#.#..",
    ".....#.#..",
    ".....##...",
    ".....#....",
    "....##....",
    "....##....",
    "...#.#....",
    "...#.#....",
    "...#.#....",
    "..#..#....",
    "..#..#....",
    ".#...#....",
    ".#...#....",
    ".#...#....",
    "#....#....",
    "#...###...",
    "#..#.#.#..",
    "#.#..#..#.",
    "#.#..#..#.",
    "#.#..#..#.",
    "#.#..#...#",
    "#..###...#",
    "#....#...#",
    ".#...#...#",
    ".#...#...#",
    ".#...#..#.",
    "..#..#.#..",
    "...####...",
    "...#.#....",
    "..#..#....",
    "..#..#....",
    "..#..#....",
    "...##.....",
];

/// The flute up: a song learnt chosen first, then its notes played, as
/// shown, or any other's; or one taught, played after its notes.
#[derive(Default)]
pub struct Flute {
    /// Choosing a song, the stack of them on top of the staff.
    choosing: bool,
    /// Of the songs learnt, the one on top of the stack.
    top: usize,
    /// The song whose notes are shown faintly to play: the one chosen, or
    /// the one the notes played so far begin.
    hint: Option<usize>,
    /// The notes played, oldest first.
    played: heapless::Vec<u8, MAX_NOTES>,
    /// A learnt song just played, and ticks since, as it plays back.
    song: Option<(usize, u16)>,
    /// The song being taught, its notes shown to play after.
    taught: Option<usize>,
    /// Ticks since no more notes could come: the staff full, or the song
    /// taught played, right or not; in battle, a note missed.
    over: Option<u16>,
    /// Ticks since the last note played, for a pause to end a song of
    /// the player's own.
    quiet: u16,
    /// In battle: a note that begins no song learnt misses, and the turn
    /// with it; the songs show what they do.
    battle: bool,
    /// The notes played heard as a tune: put away after a moment.
    heard: bool,
}

/// What a tick of the flute does.
#[derive(Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    /// A note sounds, low to high.
    Note(u8),
    /// It's put away: after playing a song (its effect now), or not.
    Away(Option<usize>),
    /// It's put away after the song taught: played right, or not.
    Taught(bool),
    /// In battle, put away after a note missed.
    Missed,
    /// The stack of songs moved on to another: its sheets rustle.
    Turn,
    /// Another song on top of the stack, one chosen, or back to choosing.
    Cursor,
    /// A song of the player's own over, a pause after its notes or the
    /// staff full: how it went; back to choosing.
    Free(melody::Grade),
    /// Put away after a tune someone listens for: its notes.
    Heard(heapless::Vec<u8, MAX_NOTES>),
}

/// The notes of the tune `event` is for, a digit each, if it's an
/// `(on song (notes …))`'s, "song:" and the digits; a song's isn't.
pub fn tune(event: &str) -> Option<&[u8]> {
    let digits = event.strip_prefix("song:")?.as_bytes();
    (!digits.is_empty() && digits.iter().all(u8::is_ascii_digit)).then_some(digits)
}

/// The most notes of a song [`passage`] tells.
const PASSAGE: usize = 3;

/// A few notes of a song or a tune, see [`passage`].
pub type Passage = heapless::Vec<u8, PASSAGE>;

/// How what `(on song …)`'s `event` is for goes, a song or a tune, somewhere
/// in the middle: how it begins would be too easy. Half of its notes,
/// `PASSAGE` at most, buttons as [`note`] has them; none for `(on song else
/// …)`.
pub fn passage(event: &str) -> Option<Passage> {
    let (notes, first) = match SONGS.iter().find(|song| song.event == event) {
        Some(song) => (song.notes, 0),
        None => (tune(event)?, b'0'),
    };
    let told = notes.len().div_ceil(2).min(PASSAGE);
    let from = (notes.len() - told) / 2;
    Some(notes[from..][..told].iter().map(|&n| n - first).collect())
}

/// Draws `notes` in a bubble, the tip of its tail at `tip`, as they're
/// written on the staff: the higher, the higher up.
pub fn draw_passage<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    notes: &Passage,
    tip: Point,
) -> Result<(), D::Error> {
    // A note's room, and how much higher the next one up is.
    const NOTE: Size = Size::new(10, 13);
    const HIGHER: i32 = 2;
    let low = notes.iter().copied().min().unwrap_or(0);
    let above = |n: u8| HIGHER * i32::from(n - low);
    let highest = notes.iter().map(|&n| above(n)).max().unwrap_or(0) as u32;
    let size = Size::new(
        NOTE.width * notes.len() as u32 + 7,
        NOTE.height + highest + 6,
    );
    ui::blank_bubble(d, size, tip)?;
    let first = tip + Point::new(5 - size.width as i32 / 2, -12);
    for (k, &n) in notes.iter().enumerate() {
        let at = first + Point::new(NOTE.width as i32 * k as i32, -above(n));
        eighth(d, n, at, INK, PENCIL)?;
    }
    Ok(())
}

/// Whether the notes `played` end with the tune `event` is for.
pub fn ends_tune(event: &str, played: &[u8]) -> bool {
    tune(event).is_some_and(|tune| {
        let end = played.len().checked_sub(tune.len());
        end.is_some_and(|end| (played[end..].iter().zip(tune)).all(|(&n, &d)| b'0' + n == d))
    })
}

/// The songs `learnt`, in `songs.lisp`'s order.
fn known(learnt: impl Fn(usize) -> bool) -> heapless::Vec<usize, 16> {
    (0..SONGS.len()).filter(|&s| learnt(s)).collect()
}

/// When note `k` of `song` sounds, played back: ticks after the first.
fn onset(song: usize, k: usize) -> u16 {
    let tenths: u16 = SONGS[song].beats[..k].iter().map(|&b| u16::from(b)).sum();
    tenths * TENTH
}

impl Flute {
    /// Up from the bag: a song to choose first, if any's learnt.
    pub fn new() -> Self {
        Self {
            choosing: true,
            ..Self::default()
        }
    }

    /// The song on top of the stack while choosing one.
    #[cfg(test)]
    pub fn choosing(&self) -> Option<usize> {
        self.choosing.then_some(self.top)
    }

    /// Up in battle, see [`Flute::battle`].
    pub fn battle() -> Self {
        Self {
            battle: true,
            ..Self::new()
        }
    }

    /// Up to play `song` after its notes, shown faintly.
    pub fn teaching(song: usize) -> Self {
        Self {
            taught: Some(song),
            hint: Some(song),
            ..Self::default()
        }
    }

    /// The notes played so far while they're the player's own: not a song
    /// played back or taught, nor in battle.
    pub fn own(&self) -> Option<&[u8]> {
        let own = !self.battle && self.taught.is_none() && self.song.is_none();
        own.then_some(&self.played)
    }

    /// The notes played heard as a tune: no more, and a moment later it's
    /// put away.
    pub fn heard(&mut self) {
        (self.heard, self.over) = (true, Some(0));
    }

    /// Back to choosing a song, the notes played gone (with a song or
    /// none learnt, back to playing).
    fn choose(&mut self) {
        (self.choosing, self.hint, self.over) = (true, None, None);
        self.played.clear();
    }

    /// A tick. Choosing, up and down bring another song `learnt` on top, A
    /// plays it, B puts the flute away; with one or none learnt, there's
    /// no choosing, and B there puts it away. Playing, a button `pressed` plays
    /// its note; the notes being any song learnt, it plays back in its
    /// rhythm and the flute's put away; the notes shown are of the song
    /// they begin, if any; B goes back to choosing, and a pause after
    /// enough notes, or a full staff a moment later, too, the notes graded
    /// as a song of the player's own. Taught a song, its last note puts it away a moment later,
    /// a wrong one a longer moment later, to see it, and B at once. In
    /// battle, so does a note that begins no song: it misses.
    pub fn update(&mut self, pressed: Buttons, learnt: impl Fn(usize) -> bool) -> Step {
        let known = known(learnt);
        if let Some(t) = &mut self.over {
            *t += 1;
            let wait = match self.taught {
                Some(song) if self.played != SONGS[song].notes => MISSED,
                None if self.battle => MISSED,
                _ => AFTER,
            };
            return match (*t >= wait, self.taught) {
                (false, _) => Step::Nothing,
                (true, _) if self.heard => Step::Heard(self.played.clone()),
                (true, Some(song)) => Step::Taught(self.played == SONGS[song].notes),
                (true, None) if self.battle => Step::Missed,
                (true, None) => {
                    let grade = melody::grade(&self.played);
                    self.choose();
                    Step::Free(grade)
                }
            };
        }
        if let Some((song, t)) = &mut self.song {
            *t += 1;
            let notes = SONGS[*song].notes;
            let at = t.checked_sub(LEAD);
            let k = (0..notes.len()).find(|&k| at == Some(onset(*song, k)));
            return match k {
                Some(k) => Step::Note(notes[k]),
                None if *t >= LEAD + onset(*song, notes.len()) + AFTER => Step::Away(Some(*song)),
                None => Step::Nothing,
            };
        }
        // Nothing to choose from: the one song learnt, if any, at once.
        if self.choosing && known.len() <= 1 {
            (self.choosing, self.hint) = (false, known.first().copied());
        }
        if self.choosing {
            let top = self.top.min(known.len() - 1);
            self.top = match () {
                _ if pressed.up => top.saturating_sub(1),
                _ if pressed.down => (top + 1).min(known.len() - 1),
                _ => top,
            };
            if pressed.b {
                return Step::Away(None);
            }
            if pressed.a {
                (self.choosing, self.hint) = (false, Some(known[self.top]));
                return Step::Cursor;
            }
            return match self.top != top {
                true => Step::Turn,
                false => Step::Nothing,
            };
        }
        // A song of the player's own, over with a pause.
        self.quiet = self.quiet.saturating_add(1);
        let own = !self.battle && self.taught.is_none();
        if own && self.quiet >= PAUSE && self.played.len() >= melody::FEWEST {
            let grade = melody::grade(&self.played);
            self.choose();
            return Step::Free(grade);
        }
        if pressed.b {
            return match (self.taught, known.len()) {
                (Some(_), _) => Step::Taught(false),
                (None, 0 | 1) => Step::Away(None),
                (None, _) => {
                    self.choose();
                    Step::Cursor
                }
            };
        }
        let Some(n) = note(pressed) else {
            return Step::Nothing;
        };
        let _ = self.played.push(n);
        self.quiet = 0;
        if let Some(song) = self.taught {
            let notes = SONGS[song].notes;
            if !notes.starts_with(&self.played) || self.played.len() == notes.len() {
                self.over = Some(0);
            }
            return Step::Note(n);
        }
        // The song chosen while the notes are its; else whichever's they
        // are, on top then. In battle, notes no song's miss, the song
        // chosen still shown.
        let begun = |s: &usize| SONGS[*s].notes.starts_with(&self.played);
        let missed = self.battle && !known.iter().any(begun);
        if !self.hint.as_ref().is_some_and(begun) && !missed {
            self.hint = known.iter().copied().find(begun);
            if let Some(top) = known.iter().position(|&s| Some(s) == self.hint) {
                self.top = top;
            }
        }
        let song = (known.iter()).find(|&&s| self.played.ends_with(SONGS[s].notes));
        self.song = song.map(|&s| (s, 0));
        if missed || song.is_none() && self.played.is_full() {
            self.over = Some(0);
        }
        Step::Note(n)
    }

    /// Along the top of a `view`, the songs `learnt` stacked, the one on
    /// top with its notes; while choosing, arrows saying there are more
    /// above or below, and the staff below dark. Playing, the song shown or
    /// taught alone. Along the bottom, the staff: the notes played over
    /// the song's, faint (a song's lit as it plays back).
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: Size,
        learnt: impl Fn(usize) -> bool,
    ) -> Result<(), D::Error> {
        let width = view.width - 4;
        let known = known(learnt);
        let card = Rectangle::new(Point::new(2, 2), Size::new(width, 32));
        let (shown, below) = match (self.taught, self.choosing) {
            (Some(song), _) => (Some(song), 0),
            (None, true) => {
                let top = self.top.min(known.len().saturating_sub(1));
                (known.get(top).copied(), known.len().saturating_sub(top + 1))
            }
            (None, false) => (self.hint, 0),
        };
        // The songs under the top one, an edge of each showing.
        for i in (1..=below.min(STACKED) as i32).rev() {
            let at = Point::new(card.top_left.x + 2 * i, card.top_left.y + 3 * i);
            let edge = Size::new(card.size.width - 4 * i as u32, card.size.height);
            sheet(d, &Rectangle::new(at, edge))?;
        }
        if shown.is_some() || known.is_empty() {
            sheet(d, &card)?;
        }
        let at = card.top_left + Point::new(5, 5);
        if known.is_empty() && self.taught.is_none() {
            ui::text(d, "No songs yet", at, PENCIL)?;
        }
        if let Some(s) = shown {
            let playing = self.song.is_some_and(|(song, _)| song == s);
            ui::text(d, SONGS[s].name, at, if playing { LIT } else { INK })?;
            // In battle, what it does, at the right.
            let icon = match SONGS[s].battle.filter(|_| self.battle) {
                Some(SongEffect::Boost(boost)) => Some(boost_icon(boost)),
                Some(SongEffect::Sleep) => Some(EMOTES[SLEEPY]),
                Some(SongEffect::Slow) => Some(&EMOTE_SLOW),
                None => None,
            };
            if let Some(icon) = icon {
                let right = card.top_left.x + width as i32 - 4;
                let at = Point::new(right - icon.size().width as i32, card.top_left.y + 4);
                icon.draw_all(d, at)?;
            }
            for (k, &n) in SONGS[s].notes.iter().enumerate() {
                glyph(d, n, at + Point::new(8 * k as i32, 14), PENCIL)?;
            }
        }
        if self.choosing {
            let middle = card.top_left.x + width as i32 / 2;
            if self.top > 0 {
                more(d, Point::new(middle, card.top_left.y + 1), true)?;
            }
            if below > 0 {
                let under =
                    card.top_left.y + card.size.height as i32 + 3 * below.min(STACKED) as i32;
                more(d, Point::new(middle, under + 2), false)?;
            }
        }
        self.draw_staff(d, view)
    }

    /// The staff along the bottom of a `view`, faded while a song's
    /// chosen: see [`Flute::draw`].
    fn draw_staff<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: Size,
    ) -> Result<(), D::Error> {
        let width = view.width - 4;
        // Five lines `LINES` apart, the notes on lines and between by
        // pitch, the lowest, G, on the second line up.
        let staff = Rectangle::new(Point::new(2, view.height as i32 - 48), Size::new(width, 46));
        sheet(d, &staff)?;
        let ink = if self.choosing { FADED } else { INK };
        let (left, top) = (staff.top_left.x + 4, staff.top_left.y + 10);
        let right = staff.top_left.x + width as i32 - 4;
        for line in 0..5 {
            let y = top + LINES * line;
            d.fill_solid(
                &Rectangle::with_corners(Point::new(left, y), Point::new(right - 1, y)),
                if self.choosing { FADED } else { LINE },
            )?;
        }
        let clef = (CLEF.iter().enumerate()).flat_map(|(y, row)| {
            let on = row.bytes().enumerate().filter(|&(_, c)| c == b'#');
            on.map(move |(x, _)| Point::new(left + x as i32, top - 7 + y as i32))
        });
        d.draw_iter(clef.map(|at| Pixel(at, ink)))?;
        // After the clef, the notes spread out to the end. A glyph's
        // middle is 4 below where it's drawn; G on the second line up.
        let first = left + 13;
        let step = (right - first) / MAX_NOTES as i32;
        let g = top + 3 * LINES;
        let at =
            |k: usize, n: u8| Point::new(first + step * k as i32, g - LINES / 2 * i32::from(n) - 4);
        // A song's notes lit as they play back.
        let lit = match self.song {
            Some((song, t)) => {
                let notes = SONGS[song].notes.len();
                let heard = (0..notes).filter(|&k| t >= LEAD + onset(song, k)).count();
                self.played.len() - notes..self.played.len() - notes + heard
            }
            None => 0..0,
        };
        // The song shown: its notes faint till played; taught, right ones
        // lit and a wrong one red.
        if let Some(song) = self.hint.filter(|_| !self.choosing) {
            for (k, &n) in SONGS[song].notes.iter().enumerate().skip(self.played.len()) {
                eighth(d, n, at(k, n), FAINT, FAINT)?;
            }
        }
        // In battle, the note that missed.
        let missed = self.battle && self.over.is_some();
        for (k, &n) in self.played.iter().enumerate() {
            let taught = self.taught.map(|s| SONGS[s].notes.get(k) == Some(&n));
            let taught = taught.or((missed && k + 1 == self.played.len()).then_some(false));
            let color = match taught {
                Some(true) => LIT,
                Some(false) => WRONG,
                None if lit.contains(&k) => LIT,
                None => INK,
            };
            eighth(d, n, at(k, n), color, PENCIL)?;
        }
        Ok(())
    }
}

/// The note a button plays, low to high: ↓ ← → ↑ A X Y.
pub fn note(pressed: Buttons) -> Option<u8> {
    let buttons = [
        pressed.down,
        pressed.left,
        pressed.right,
        pressed.up,
        pressed.a,
        pressed.x,
        pressed.y,
    ];
    let held = pressed.repeat;
    (!held)
        .then(|| buttons.iter().position(|&b| b))?
        .map(|n| n as u8)
}

/// A sheet of parchment over `area`: a brown edge, darker at the rim.
fn sheet<D: DrawTarget<Color = Rgb565>>(d: &mut D, area: &Rectangle) -> Result<(), D::Error> {
    d.fill_solid(area, BROWN)?;
    d.fill_solid(&area.offset(-1), PAPER_EDGE)?;
    d.fill_solid(&area.offset(-3), PAPER)
}

/// A small tab with an arrow, at the middle of `at`'s row: more songs
/// above, or below.
fn more<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point, up: bool) -> Result<(), D::Error> {
    d.fill_solid(
        &Rectangle::new(at - Point::new(5, 2), Size::new(11, 6)),
        BROWN,
    )?;
    for row in 0..4 {
        let width = if up { 2 * row + 1 } else { 7 - 2 * row };
        let start = at + Point::new(-(width / 2), row - 1);
        d.fill_solid(&Rectangle::new(start, Size::new(width as u32, 1)), PAPER)?;
    }
    Ok(())
}

/// Note `n` on the staff as an eighth note: its button the head, in
/// `color`, with a stem and a flag, in `stem`'s.
fn eighth<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    n: u8,
    at: Point,
    color: Rgb565,
    stem: Rgb565,
) -> Result<(), D::Error> {
    // Up from the head's right edge, the flag to the right at its top.
    let x = at.x + 5;
    let (bottom, top) = (at.y + 4, at.y - 5);
    d.fill_solid(
        &Rectangle::with_corners(Point::new(x, top), Point::new(x, bottom)),
        stem,
    )?;
    let flag = [(1, 1), (2, 2), (2, 3)].map(|(dx, dy)| Pixel(Point::new(x + dx, top + dy), stem));
    d.draw_iter(flag)?;
    glyph(d, n, at, color)
}

/// Note `n`'s button, an arrow or a letter, in the space of a character
/// at text position `at`.
fn glyph<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    n: u8,
    at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let middle = at + Point::new(2, 4);
    // A triangle pointing `dir` (a unit step), its tip at `tip`.
    let mut triangle = |tip: Point, dir: Point| -> Result<(), D::Error> {
        let across = Point::new(dir.y.abs(), dir.x.abs());
        for i in 0..4 {
            let row = tip - dir * i;
            let line = Rectangle::with_corners(row - across * i, row + across * i);
            d.fill_solid(&line, color)?;
        }
        Ok(())
    };
    match n {
        0 => triangle(middle + Point::new(0, 2), Point::new(0, 1)),
        1 => triangle(middle - Point::new(1, 0), Point::new(-1, 0)),
        2 => triangle(middle + Point::new(2, 0), Point::new(1, 0)),
        3 => triangle(middle - Point::new(0, 1), Point::new(0, -1)),
        _ => {
            let letter = ["A", "X", "Y"][usize::from(n - 4).min(2)];
            ui::text(d, letter, at - Point::new(0, 1), color)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(n: u8) -> Buttons {
        let mut b = Buttons::default();
        *[
            &mut b.down,
            &mut b.left,
            &mut b.right,
            &mut b.up,
            &mut b.a,
            &mut b.x,
            &mut b.y,
        ][usize::from(n)] = true;
        b
    }

    /// Buttons with one pressed, as `b` sets.
    fn only(b: impl FnOnce(&mut Buttons)) -> Buttons {
        let mut buttons = Buttons::default();
        b(&mut buttons);
        buttons
    }

    /// Notes by button; a learnt song's notes played play it back in its
    /// rhythm and put the flute away with it; an unlearnt one's don't.
    /// With one song learnt or none there's nothing to choose: B puts it
    /// away.
    #[test]
    fn songs_played_by_their_notes() {
        let lullaby = crate::assets::LULLABY;
        let notes = SONGS[lullaby].notes;
        let mut flute = Flute::new();
        for &n in notes {
            assert_eq!(flute.update(press(n), |_| false), Step::Note(n));
        }
        assert!(flute.song.is_none(), "not learnt");
        // The one song learnt: on top at once, no choosing.
        let mut flute = Flute::new();
        for &n in notes {
            flute.update(press(n), |s| s == lullaby);
        }
        assert_eq!(flute.hint, Some(lullaby));
        let (mut heard, mut at) = (Vec::new(), Vec::new());
        let away = (1..).find_map(
            |t| match flute.update(Buttons::default(), |s| s == lullaby) {
                Step::Note(n) => {
                    heard.push(n);
                    at.push(t);
                    None
                }
                Step::Away(song) => Some(song),
                Step::Nothing => None,
                step => panic!("{step:?}"),
            },
        );
        assert_eq!((heard.as_slice(), away.flatten()), (notes, Some(lullaby)));
        // In its rhythm: each note as long as its beat says.
        let gaps: Vec<u16> = at.windows(2).map(|w| w[1] - w[0]).collect();
        let beats: Vec<u16> = SONGS[lullaby].beats[..notes.len() - 1]
            .iter()
            .map(|&b| u16::from(b) * TENTH)
            .collect();
        assert_eq!(gaps, beats);
        let b = only(|b| b.b = true);
        assert_eq!(Flute::new().update(b, |_| false), Step::Away(None));
        assert_eq!(Flute::new().update(b, |s| s == lullaby), Step::Away(None));
    }

    /// Up, songs learnt to choose from: up and down bring another on top, B
    /// puts the flute away, A plays the one on top, its notes shown; B
    /// then goes back to choosing. Notes of another song learnt show that
    /// one instead, and play it.
    #[test]
    fn a_song_chosen_then_played() {
        let (lullaby, sun) = (crate::assets::LULLABY, crate::assets::SUN_SONG);
        let learnt = |s| s == lullaby || s == sun;
        let (top, other) = match lullaby < sun {
            true => (lullaby, sun),
            false => (sun, lullaby),
        };
        let mut flute = Flute::new();
        assert_eq!(flute.update(only(|b| b.up = true), learnt), Step::Nothing);
        assert_eq!(flute.update(only(|b| b.down = true), learnt), Step::Turn);
        assert_eq!(flute.update(only(|b| b.down = true), learnt), Step::Nothing);
        assert_eq!(flute.update(only(|b| b.up = true), learnt), Step::Turn);
        assert_eq!(flute.update(only(|b| b.a = true), learnt), Step::Cursor);
        assert_eq!((flute.choosing, flute.hint), (false, Some(top)));
        assert_eq!(flute.update(only(|b| b.b = true), learnt), Step::Cursor);
        assert!(flute.choosing);
        assert_eq!(flute.update(only(|b| b.b = true), learnt), Step::Away(None));
        // The other's notes: shown on top instead, and played.
        let mut flute = Flute::new();
        flute.update(only(|b| b.a = true), learnt);
        let notes = SONGS[other].notes;
        flute.update(press(notes[0]), learnt);
        assert_eq!(flute.hint, Some(other));
        for &n in &notes[1..] {
            flute.update(press(n), learnt);
        }
        assert_eq!(flute.song.map(|(s, _)| s), Some(other));
    }

    /// Ticks until it's put away, and how.
    fn away(flute: &mut Flute) -> Step {
        for _ in 0..=MISSED {
            match flute.update(Buttons::default(), |_| false) {
                Step::Nothing => {}
                step => return step,
            }
        }
        panic!("still up");
    }

    /// Taught a song: played after its notes, learnt a moment after the
    /// last; a wrong note, a longer moment after, or B, and not.
    #[test]
    fn songs_taught_by_playing_after() {
        let lullaby = crate::assets::LULLABY;
        let notes = SONGS[lullaby].notes;
        let mut flute = Flute::teaching(lullaby);
        for &n in notes {
            assert_eq!(flute.update(press(n), |_| false), Step::Note(n));
        }
        assert_eq!(away(&mut flute), Step::Taught(true));
        let mut flute = Flute::teaching(lullaby);
        flute.update(press(notes[0]), |_| false);
        let wrong = (notes[1] + 1) % 7;
        assert_eq!(flute.update(press(wrong), |_| false), Step::Note(wrong));
        assert_eq!(
            flute.update(press(notes[1]), |_| false),
            Step::Nothing,
            "played on"
        );
        // Up longer after a wrong note, to see it.
        for _ in 0..AFTER {
            assert_eq!(flute.update(Buttons::default(), |_| false), Step::Nothing);
        }
        assert_eq!(away(&mut flute), Step::Taught(false));
        let b = Buttons {
            b: true,
            ..Buttons::default()
        };
        assert_eq!(
            Flute::teaching(lullaby).update(b, |_| false),
            Step::Taught(false)
        );
    }

    /// Played freely, `MAX_NOTES` of no song go back to choosing a moment
    /// later, graded.
    #[test]
    fn a_full_staff_goes_back_to_choosing() {
        let (lullaby, sun) = (crate::assets::LULLABY, crate::assets::SUN_SONG);
        let learnt = |s| s == lullaby || s == sun;
        let mut flute = Flute::new();
        flute.update(only(|b| b.a = true), learnt);
        for _ in 0..MAX_NOTES {
            assert_eq!(flute.update(press(0), learnt), Step::Note(0));
        }
        assert!(matches!(away(&mut flute), Step::Free(g) if g.letter() == 'D'));
        assert!(flute.choosing && flute.played.is_empty());
    }

    /// A song of the player's own: over with a pause after enough notes,
    /// graded, back to choosing; not after too few, nor in battle, nor
    /// taught.
    #[test]
    fn a_pause_ends_a_song_of_ones_own() {
        let (lullaby, sun) = (crate::assets::LULLABY, crate::assets::SUN_SONG);
        let learnt = |s| s == lullaby || s == sun;
        // Ticks till something happens, at most a while.
        let wait = |flute: &mut Flute| {
            (0..3 * PAUSE).find_map(|t| match flute.update(Buttons::default(), learnt) {
                Step::Nothing => None,
                step => Some((t + 1, step)),
            })
        };
        let play = |flute: &mut Flute, notes: &[u8]| {
            for &n in notes {
                flute.update(press(n), learnt);
            }
        };
        let mut flute = Flute::new();
        flute.update(only(|b| b.a = true), learnt);
        play(&mut flute, &[0, 1, 2]);
        assert_eq!(wait(&mut flute), None, "three notes ended");
        play(&mut flute, &[1, 0]);
        let Some((t, Step::Free(grade))) = wait(&mut flute) else {
            panic!("not over");
        };
        assert_eq!((t, grade.ending, grade.letter()), (PAUSE, 3, 'S'));
        assert!(flute.choosing && flute.played.is_empty());
        for mut flute in [Flute::battle(), Flute::teaching(lullaby)] {
            flute.update(only(|b| b.a = true), learnt);
            play(&mut flute, &[3, 3, 3, 3]);
            assert!(!matches!(wait(&mut flute), Some((_, Step::Free(_)))));
        }
    }

    /// A tune, by its event's digits, at the end of the notes played;
    /// heard, no more notes, and put away a moment later with them. Not in
    /// battle nor while being taught.
    #[test]
    fn a_tune_heard() {
        assert_eq!(tune("song:133"), Some(&b"133"[..]));
        assert_eq!((tune("song:else"), tune("song:")), (None, None));
        let mut flute = Flute::new();
        for n in [0, 1, 3, 3] {
            assert_eq!(flute.update(press(n), |_| false), Step::Note(n));
        }
        let own = flute.own().unwrap();
        assert!(ends_tune("song:133", own) && ends_tune("song:0133", own));
        assert!(!ends_tune("song:13", own) && !ends_tune("song:00133", own));
        flute.heard();
        assert_eq!(
            flute.update(press(2), |_| false),
            Step::Nothing,
            "played on"
        );
        let heard =
            (0..2 * AFTER).find_map(|_| match flute.update(Buttons::default(), |_| false) {
                Step::Nothing => None,
                step => Some(step),
            });
        assert_eq!(heard, Some(Step::Heard(flute.played.clone())));
        assert_eq!(flute.played, [0, 1, 3, 3]);
        for flute in [Flute::battle(), Flute::teaching(crate::assets::LULLABY)] {
            assert!(flute.own().is_none());
        }
    }
}
