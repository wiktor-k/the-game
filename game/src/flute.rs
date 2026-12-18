//! The Pan Flute: a note on each button but B, low to high ↓ ← → ↑ A X Y
//! (G A B C D E F),
//! and the songs from `songs.lisp` once learnt, played by their notes in
//! a row; learnt by playing them after their notes shown.

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Buttons,
    assets::SONGS,
    ui::{self, GREY, WHITE},
};

/// A song for the Pan Flute, from `songs.lisp`.
pub struct SongDef {
    pub name: &'static str,
    /// Low to high, as the buttons go: see [`note`].
    pub notes: &'static [u8],
    /// Set once it's learnt, played after `(teach-song …)`.
    pub flag: u16,
    /// What it is to NPCs nearby: their `(on song …)` section.
    pub event: &'static str,
}

/// The most notes played before the flute's put away, the longest song's
/// (`script::SONG_NOTES`).
const MAX_NOTES: usize = 12;
/// A song played: ticks before it plays back, between its notes, and after
/// them before the flute's put away.
const LEAD: u16 = 24;
const BEAT: u16 = 14;
const AFTER: u16 = 40;
/// Between the staff's lines, in pixels: a note a half of it.
const LINES: i32 = 6;
/// Lit, a note in a song played.
const LIT: Rgb565 = Rgb565::new(31, 58, 8);
/// A song's notes to play after, before they're played; one played wrong.
const FAINT: Rgb565 = Rgb565::new(10, 22, 14);
const WRONG: Rgb565 = Rgb565::new(31, 20, 10);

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

/// The flute up, its notes played and a song.
#[derive(Default)]
pub struct Flute {
    /// The notes played, oldest first.
    played: heapless::Vec<u8, MAX_NOTES>,
    /// A learnt song just played, and ticks since.
    song: Option<(usize, u16)>,
    /// The song being taught, its notes shown to play after.
    taught: Option<usize>,
    /// Ticks since no more notes could come: the staff full, or the song
    /// taught played, right or not.
    over: Option<u16>,
    /// Which of the songs learnt is shown, with its notes.
    shown: usize,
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
    /// The next song learnt shown.
    Next,
}

impl Flute {
    /// Up to play `song` after its notes, shown faintly.
    pub fn teaching(song: usize) -> Self {
        Self {
            taught: Some(song),
            ..Self::default()
        }
    }

    /// A tick: a button `pressed` plays its note, and the last notes being
    /// a song `learnt` plays it back, a note at a time, then puts the
    /// flute away; B puts it away, as does a full staff a moment later;
    /// the joystick pressed shows the next song learnt.
    /// Taught a song, a wrong note or its last puts it away a moment
    /// later.
    pub fn update(&mut self, pressed: Buttons, learnt: impl Fn(usize) -> bool) -> Step {
        if let Some(t) = &mut self.over {
            *t += 1;
            return match (*t >= AFTER, self.taught) {
                (false, _) => Step::Nothing,
                (true, Some(song)) => Step::Taught(self.played == SONGS[song].notes),
                (true, None) => Step::Away(None),
            };
        }
        if let Some((song, t)) = &mut self.song {
            *t += 1;
            let notes = SONGS[*song].notes;
            let beat = t
                .checked_sub(LEAD)
                .filter(|b| b % BEAT == 0)
                .map(|b| b / BEAT);
            return match beat.and_then(|b| notes.get(usize::from(b))) {
                Some(&n) => Step::Note(n),
                None if *t >= LEAD + BEAT * notes.len() as u16 + AFTER => Step::Away(Some(*song)),
                None => Step::Nothing,
            };
        }
        if pressed.b {
            return match self.taught {
                Some(_) => Step::Taught(false),
                None => Step::Away(None),
            };
        }
        if pressed.center && self.taught.is_none() {
            self.shown += 1;
            return Step::Next;
        }
        let Some(n) = note(pressed) else {
            return Step::Nothing;
        };
        let _ = self.played.push(n);
        if let Some(song) = self.taught {
            let notes = SONGS[song].notes;
            if !notes.starts_with(&self.played) || self.played.len() == notes.len() {
                self.over = Some(0);
            }
            return Step::Note(n);
        }
        let song = (0..SONGS.len()).find(|&s| learnt(s) && self.played.ends_with(SONGS[s].notes));
        self.song = song.map(|s| (s, 0));
        if song.is_none() && self.played.is_full() {
            self.over = Some(0);
        }
        Step::Note(n)
    }

    /// The staff along the bottom of a `view`, its last notes (a song's lit
    /// as it plays back), and over it the songs `learnt`, for playing.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: Size,
        learnt: impl Fn(usize) -> bool,
    ) -> Result<(), D::Error> {
        let width = view.width - 4;
        // A song known, its name and notes, the joystick pressed for the
        // next (how many there are on the right); or the one taught.
        let known: heapless::Vec<usize, 16> = match self.taught {
            Some(song) => [song].into_iter().collect(),
            None => (0..SONGS.len()).filter(|&s| learnt(s)).collect(),
        };
        let card = Rectangle::new(Point::new(2, 2), Size::new(width, 32));
        ui::window(d, &card)?;
        let at = card.top_left + Point::new(5, 5);
        if known.is_empty() {
            ui::text(d, "No songs yet", at, GREY)?;
        }
        if let Some(&s) = known.get(self.shown % known.len().max(1)) {
            let playing = self.song.is_some_and(|(song, _)| song == s);
            ui::text(d, SONGS[s].name, at, if playing { LIT } else { WHITE })?;
            if known.len() > 1 {
                let mut of = heapless::String::<8>::new();
                let _ = write!(of, "{}/{}", self.shown % known.len() + 1, known.len());
                let right = Point::new(card.top_left.x + width as i32 - 5, at.y);
                ui::text_right(d, &of, right, GREY)?;
            }
            for (k, &n) in SONGS[s].notes.iter().enumerate() {
                glyph(d, n, at + Point::new(8 * k as i32, 14), GREY)?;
            }
        }
        // The staff: five lines `LINES` apart, the notes on lines and
        // between by pitch, the lowest, G, on the second line up.
        let staff = Rectangle::new(Point::new(2, view.height as i32 - 48), Size::new(width, 46));
        ui::window(d, &staff)?;
        let (left, top) = (staff.top_left.x + 4, staff.top_left.y + 10);
        let right = staff.top_left.x + width as i32 - 4;
        for line in 0..5 {
            let y = top + LINES * line;
            d.fill_solid(
                &Rectangle::with_corners(Point::new(left, y), Point::new(right - 1, y)),
                Rgb565::new(7, 17, 20),
            )?;
        }
        let clef = (CLEF.iter().enumerate()).flat_map(|(y, row)| {
            let on = row.bytes().enumerate().filter(|&(_, c)| c == b'#');
            on.map(move |(x, _)| Point::new(left + x as i32, top - 7 + y as i32))
        });
        d.draw_iter(clef.map(|at| Pixel(at, WHITE)))?;
        // A song's notes lit as they play back.
        let lit = match self.song {
            Some((song, t)) => {
                let notes = SONGS[song].notes.len();
                let heard = t.checked_sub(LEAD).map_or(0, |b| usize::from(b / BEAT) + 1);
                self.played.len() - notes..self.played.len() - notes + heard.min(notes)
            }
            None => 0..0,
        };
        // After the clef, the notes spread out to the end.
        let first = left + 13;
        let step = (right - first) / MAX_NOTES as i32;
        // A glyph's middle is 4 below where it's drawn; G on the second
        // line up.
        let g = top + 3 * LINES;
        let at =
            |k: usize, n: u8| Point::new(first + step * k as i32, g - LINES / 2 * i32::from(n) - 4);
        // A song taught: its notes faint, each lit when played after it,
        // or the wrong one played.
        if let Some(song) = self.taught {
            let notes = SONGS[song].notes;
            for (k, &n) in notes.iter().enumerate() {
                match self.played.get(k) {
                    Some(&p) if p == n => glyph(d, n, at(k, n), LIT)?,
                    Some(&p) => glyph(d, p, at(k, p), WRONG)?,
                    None => glyph(d, n, at(k, n), FAINT)?,
                }
            }
            return Ok(());
        }
        for (k, &n) in self.played.iter().enumerate() {
            glyph(d, n, at(k, n), if lit.contains(&k) { LIT } else { WHITE })?;
        }
        Ok(())
    }
}

/// The note a button plays, low to high: ↓ ← → ↑ A X Y.
fn note(pressed: Buttons) -> Option<u8> {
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

    /// Notes by button; a learnt song's notes played play it back and put
    /// the flute away with it; an unlearnt one's don't; B puts it away.
    #[test]
    fn songs_played_by_their_notes() {
        let lullaby = crate::assets::LULLABY;
        let notes = SONGS[lullaby].notes;
        let mut flute = Flute::default();
        for &n in notes {
            assert_eq!(flute.update(press(n), |_| false), Step::Note(n));
        }
        assert!(flute.song.is_none(), "not learnt");
        let mut flute = Flute::default();
        for &n in notes {
            flute.update(press(n), |s| s == lullaby);
        }
        let mut heard = Vec::new();
        let away = loop {
            match flute.update(Buttons::default(), |s| s == lullaby) {
                Step::Note(n) => heard.push(n),
                Step::Away(song) => break song,
                Step::Nothing => {}
                step => panic!("{step:?}"),
            }
        };
        assert_eq!((heard.as_slice(), away), (notes, Some(lullaby)));
        let b = Buttons {
            b: true,
            ..Buttons::default()
        };
        assert_eq!(Flute::default().update(b, |_| true), Step::Away(None));
    }

    /// Ticks until it's put away, and how.
    fn away(flute: &mut Flute) -> Step {
        for _ in 0..=AFTER {
            match flute.update(Buttons::default(), |_| false) {
                Step::Nothing => {}
                step => return step,
            }
        }
        panic!("still up");
    }

    /// Taught a song: played after its notes, learnt a moment after the
    /// last; a wrong note, or B, and not.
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

    /// Played freely, the flute's put away after `MAX_NOTES` of no song.
    #[test]
    fn a_full_staff_puts_it_away() {
        let mut flute = Flute::default();
        for _ in 0..MAX_NOTES {
            assert_eq!(flute.update(press(0), |_| false), Step::Note(0));
        }
        assert_eq!(away(&mut flute), Step::Away(None));
    }
}
