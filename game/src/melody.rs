//! A song played on the Pan Flute, graded on what makes a tune: its shape, how its intervals sound, and how it
//! ends, each 0 to 3, and a letter for them all.

use core::fmt;

/// Each note's pitch, G A B C D E F, in semitones above G.
const SEMITONES: [i8; 7] = [0, 2, 4, 5, 7, 9, 10];
/// The notes' names, for the log.
const NAMES: [char; 7] = ['G', 'A', 'B', 'C', 'D', 'E', 'F'];
/// How sweet a move between two notes sounds, by its size in semitones,
/// 0 to 3: steps and thirds sweetest, fourths and fifths open, sixths
/// wide, the tritone (B and F) and the seventh (G and F) harsh; the same
/// note again, plain.
const SWEET: [u8; 11] = [1, 3, 3, 3, 3, 2, 0, 2, 1, 1, 0];
/// A step: a move of one or two semitones.
const STEP: core::ops::RangeInclusive<i8> = 1..=2;
/// A leap wider than this, a fifth, should turn back with the next move.
const WIDE: i8 = 7;
/// The fewest notes that make a song to grade.
pub const FEWEST: usize = 4;
/// The most, a full staff.
const MOST: usize = 13;

/// How a free-form song went, see [`grade`].
#[derive(Debug, PartialEq, Eq)]
pub struct Grade {
    /// The notes, low to high as the flute's buttons go.
    notes: heapless::Vec<u8, MOST>,
    /// A point each: mostly steps; turning, up and down, a wide leap
    /// turning back at once; no note more than twice in a row, and three
    /// different at least.
    pub shape: u8,
    /// How sweet its moves sound, on average, see [`SWEET`].
    pub intervals: u8,
    /// Coming to its last note: where it began 3, a third or a fifth
    /// above that (in its chord) 2, else by a step 1, else 0.
    pub ending: u8,
}

impl Grade {
    /// All of it, 0 to 4: 4 for every point; a script's `(grade)`.
    pub fn points(&self) -> u8 {
        match self.shape + self.intervals + self.ending {
            9 => 4,
            7.. => 3,
            5.. => 2,
            4.. => 1,
            _ => 0,
        }
    }

    /// The same in a letter, D to S.
    pub fn letter(&self) -> char {
        ['D', 'C', 'B', 'A', 'S'][usize::from(self.points())]
    }
}

/// "free song G A B C: shape 3, intervals 3, ending 0 = B".
impl fmt::Display for Grade {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "free song")?;
        for &n in &self.notes {
            write!(f, " {}", NAMES[usize::from(n)])?;
        }
        write!(
            f,
            ": shape {}, intervals {}, ending {} = {}",
            self.shape,
            self.intervals,
            self.ending,
            self.letter()
        )
    }
}

/// Grades `notes`, low to high as the flute's buttons go, at least
/// [`FEWEST`].
pub fn grade(notes: &[u8]) -> Grade {
    let pitch = |n: u8| SEMITONES[usize::from(n)];
    let moves: heapless::Vec<i8, MOST> = notes
        .windows(2)
        .map(|w| pitch(w[1]) - pitch(w[0]))
        .collect();
    let count = moves.len().max(1);
    // Shape.
    let steps = moves.iter().filter(|m| STEP.contains(&m.abs())).count();
    let going: heapless::Vec<i8, MOST> = moves.iter().copied().filter(|&m| m != 0).collect();
    let turns = going.windows(2).any(|w| w[0] * w[1] < 0);
    let leaps_back = (moves.iter().enumerate())
        .filter(|(_, m)| m.abs() > WIDE)
        .all(|(i, &m)| moves.get(i + 1).is_some_and(|&next| next * m < 0));
    let turning = turns && leaps_back;
    let mut kinds: heapless::Vec<u8, 7> = heapless::Vec::new();
    for &n in notes {
        if !kinds.contains(&n) {
            let _ = kinds.push(n);
        }
    }
    let thrice = notes.windows(3).any(|w| w[0] == w[1] && w[1] == w[2]);
    let varied = !thrice && kinds.len() >= 3;
    let shape = u8::from(2 * steps >= moves.len()) + u8::from(turning) + u8::from(varied);
    // Intervals.
    let sweet: usize = (moves.iter())
        .map(|m| usize::from(SWEET[m.unsigned_abs() as usize]))
        .sum();
    let intervals = (sweet / count) as u8;
    // Ending: the last note, semitones above the first round the octave,
    // and the move it came by; a third minor or major, a fifth perfect (B
    // to F isn't). Never moving, it comes to nothing.
    let (first, last) = (notes.first().copied(), notes.last().copied());
    let above = first
        .zip(last)
        .map(|(f, l)| (pitch(l) - pitch(f)).rem_euclid(12));
    let ending = match (going.last(), above) {
        (None, _) => 0,
        (_, Some(0)) => 3,
        (_, Some(3 | 4 | 7)) => 2,
        (Some(m), _) if STEP.contains(&m.abs()) => 1,
        _ => 0,
    };
    Grade {
        notes: notes.iter().copied().take(MOST).collect(),
        shape,
        intervals,
        ending,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::SONGS;

    /// Notes by name, "G A B".
    fn notes(names: &str) -> std::vec::Vec<u8> {
        let note = |c: char| NAMES.iter().position(|&n| n == c).unwrap() as u8;
        names
            .split(' ')
            .map(|n| note(n.chars().next().unwrap()))
            .collect()
    }

    /// Up a step at a time and back home: every point.
    #[test]
    fn steps_home_are_best() {
        let grade = grade(&notes("G A B C B A G"));
        assert_eq!((grade.shape, grade.intervals, grade.ending), (3, 3, 3));
        assert_eq!(grade.letter(), 'S');
        assert_eq!(
            std::format!("{grade}"),
            "free song G A B C B A G: shape 3, intervals 3, ending 3 = S"
        );
    }

    /// Tritones and sevenths sound harsh, and leaping about has little
    /// shape.
    #[test]
    fn harsh_leaps_are_worst() {
        let grade = grade(&notes("B F B F G F"));
        assert_eq!((grade.shape, grade.intervals, grade.ending), (1, 0, 0));
        assert_eq!(grade.letter(), 'D');
    }

    /// A wide leap turning back is shapely; one going on isn't; nor is
    /// going one way only, or a note three times in a row.
    #[test]
    fn shape() {
        assert_eq!(grade(&notes("G A F E D")).shape, 3);
        assert_eq!(grade(&notes("B A G E")).shape, 2, "a leap at the end");
        assert_eq!(grade(&notes("G A B C")).shape, 2, "up only");
        assert_eq!(grade(&notes("G A A A G")).shape, 2, "thrice");
    }

    /// Home best, its chord next, a step into it next.
    #[test]
    fn endings() {
        assert_eq!(grade(&notes("C D E C")).ending, 3);
        assert_eq!(grade(&notes("C D F E")).ending, 2, "a third above");
        assert_eq!(grade(&notes("C D A G")).ending, 2, "a fifth above");
        assert_eq!(grade(&notes("C E C D")).ending, 1, "a step");
        assert_eq!(grade(&notes("C E C A")).ending, 0);
        assert_eq!(grade(&notes("B C D F")).ending, 0, "B to F's no fifth");
        assert_eq!(grade(&notes("C C C C")).ending, 0, "never moving");
    }

    /// The game's own songs are tunes, by these rules too.
    #[test]
    fn the_songs_grade_well() {
        for song in SONGS {
            let grade = grade(song.notes);
            assert_ne!(grade.letter(), 'D', "{}: {grade}", song.name);
        }
    }
}
