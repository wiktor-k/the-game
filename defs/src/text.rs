//! How text is broken into lines and boxes: the game shows it so, and the
//! script compiler warns of what won't look good. And the pictures in it,
//! and what's highlighted.

use crate::{
    limits::{BOX_LINES, PAGE_COLUMNS},
    runes::Rune,
};

/// What ends a sentence.
const SENTENCE: &[char] = &['.', '!', '?'];

/// The buttons, as scripts name them: held in tests, pictured in text.
pub const BUTTONS: [&str; 8] = ["down", "left", "right", "up", "a", "b", "x", "y"];

/// Where characters standing for pictures begin, among those no font has:
/// items' icons, by number, the keys of [`BUTTONS`], and runes.
const ITEM_PICTURES: u32 = 0xE000;
const BUTTON_PICTURES: u32 = 0xF010;
const RUNE_PICTURES: u32 = 0xF030;

/// A picture in text, written `{icon …}` in scripts: one character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Picture {
    /// An item's icon.
    Item(usize),
    /// The key of one of [`BUTTONS`].
    Button(usize),
    /// A rune, as scrolls are written in.
    Rune(Rune),
}

impl Picture {
    /// The character that stands for it.
    pub fn char(self) -> char {
        let code = match self {
            Self::Item(n) => ITEM_PICTURES + n as u32,
            Self::Button(n) => BUTTON_PICTURES + n as u32,
            Self::Rune(Rune(n)) => RUNE_PICTURES + u32::from(n),
        };
        char::from_u32(code).unwrap_or(' ')
    }

    /// The picture `c` stands for, if it's one's.
    pub fn of(c: char) -> Option<Self> {
        let from = |first: u32| (c as u32).checked_sub(first).map(|n| n as usize);
        if let Some(n) = from(RUNE_PICTURES) {
            return (n < Rune::COUNT).then_some(Self::Rune(Rune(n as u8)));
        }
        match from(BUTTON_PICTURES) {
            Some(n) => (n < BUTTONS.len()).then_some(Self::Button(n)),
            None => from(ITEM_PICTURES).map(Self::Item),
        }
    }
}

/// The characters around what's highlighted in text, `{highlight …}` in
/// scripts: they take no room, and none's drawn.
pub const HIGHLIGHT: [char; 2] = ['\u{F020}', '\u{F021}'];

/// Whether what comes after `before`, the start of a text, is highlighted.
pub fn highlighted(before: &str) -> bool {
    before
        .rfind(HIGHLIGHT)
        .is_some_and(|at| before[at..].starts_with(HIGHLIGHT[0]))
}

/// How many letters' room `c` takes: a picture two, a highlight's ends none.
fn columns_of(c: char) -> usize {
    match Picture::of(c) {
        Some(_) => 2,
        None if HIGHLIGHT.contains(&c) => 0,
        None => 1,
    }
}

/// How many letters' room `text` takes on a line.
pub fn columns(text: &str) -> usize {
    text.chars().map(columns_of).sum()
}

/// Splits `text` into lines with room for `columns` letters at most, at
/// spaces and `\n`.
pub fn lines(text: &str, columns: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        // Where the line ends, and the next one begins.
        let (mut end, mut next) = (rest.len(), rest.len());
        let (mut taken, mut space) = (0, None);
        for (at, c) in rest.char_indices() {
            taken += columns_of(c);
            if c == '\n' || c == ' ' && taken > columns {
                (end, next) = (at, at + 1);
                break;
            }
            if taken > columns {
                // At the last space, or in the middle of a long word.
                (end, next) = space.map_or((at, at), |at| (at, at + 1));
                break;
            }
            if c == ' ' {
                space = Some(at);
            }
        }
        let line = &rest[..end];
        rest = &rest[next..];
        Some(line)
    })
}

/// Splits `text` into boxes of at most `rows` lines. What doesn't fit goes on
/// in the next; a box ends with a sentence then, or at least at a comma, so
/// a last word isn't left alone, as long as that takes no more boxes.
pub fn pages(text: &str, columns: usize, rows: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        // How far a full box goes: past its last line, and what parts it
        // from the next one.
        let full = (lines(rest, columns).nth(rows)).map_or(rest.len(), |next| {
            next.as_ptr() as usize - rest.as_ptr() as usize
        });
        let boxes = |text| lines(text, columns).count().div_ceil(rows);
        let end = if full < rest.len() {
            [SENTENCE, &[',', ';']]
                .into_iter()
                .filter_map(|marks| last_after(rest, full, marks))
                .find(|&end| boxes(&rest[end..]) <= boxes(&rest[full..]))
                .unwrap_or(full)
        } else {
            full
        };
        let (page, next) = rest.split_at(end);
        rest = next;
        Some(page.trim_end())
    })
}

/// Where the last sentence, or part of one, ends in the first `full` bytes
/// of `text`: after one of `marks`, and the space.
fn last_after(text: &str, full: usize, marks: &[char]) -> Option<usize> {
    let mut starts = (text[..full].rmatch_indices(' ')).map(|(at, space)| at + space.len());
    starts.find(|&at| {
        let (before, after) = text.split_at(at);
        ended(before, after, marks)
    })
}

/// Where each sentence of `text` begins, but the first.
pub fn sentences(text: &str) -> impl Iterator<Item = usize> {
    let starts = (text.match_indices(' ')).map(|(at, space)| at + space.len());
    starts.filter(|&at| {
        let (before, after) = text.split_at(at);
        ended(before, after, SENTENCE)
    })
}

/// Whether one of `marks`, maybe a quote or a highlight closing after it,
/// ends `before`, with `after` going on. Trailing off, it goes on in small
/// letters: that's no end.
fn ended(before: &str, after: &str, marks: &[char]) -> bool {
    let before = before
        .trim_end()
        .trim_end_matches(['"', '\'', HIGHLIGHT[1]]);
    let after = after.trim_start_matches(HIGHLIGHT[0]);
    before.ends_with(marks) && !(before.ends_with("..") && after.starts_with(char::is_lowercase))
}

/// What of `text` is left alone in a text box: one or two words, the end of
/// a sentence begun in the box before. Shorter, it'd have fit there. A
/// short sentence of its own is fine: "Don't laugh."
pub fn left_alone(text: &str) -> Option<&str> {
    let boxes = || pages(text, PAGE_COLUMNS, BOX_LINES);
    (boxes().zip(boxes().skip(1)))
        .find(|(before, last)| {
            last.split_whitespace().count() <= 2 && !ended(before, last, SENTENCE)
        })
        .map(|(_, last)| last)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    /// A picture takes two letters' room, and is never broken; each is one
    /// character, and told from the rest.
    #[test]
    fn pictures_take_two_letters() {
        for picture in [Picture::Item(0), Picture::Item(700), Picture::Button(7)] {
            assert_eq!(Picture::of(picture.char()), Some(picture));
            assert_eq!(columns(&std::format!("Up {}.", picture.char())), 6);
        }
        assert_eq!((Picture::of('A'), Picture::of(' ')), (None, None));
        let key = Picture::Button(0).char();
        let keys = std::format!("abc {key}{key} d");
        let on = |columns| lines(&keys, columns).map(self::columns).collect::<Vec<_>>();
        assert_eq!(on(10), [10]);
        assert_eq!(on(8), [8, 1]);
        assert_eq!(on(7), [3, 6]);
        assert_eq!(on(3), [3, 2, 2, 1]);
    }

    /// What's highlighted takes the room of its letters, goes on in the next
    /// line, and ends a sentence as they would.
    #[test]
    fn highlights_take_no_room() {
        let [on, off] = HIGHLIGHT;
        let lit = |text: &str| {
            text.replace('<', on.encode_utf8(&mut [0; 4]))
                .replace('>', off.encode_utf8(&mut [0; 4]))
        };
        let text = lit("Dig <under the bridge>, all night.");
        assert_eq!(columns(&text), 32);
        let broken = lines(&text, 13).collect::<Vec<_>>();
        assert_eq!(
            broken,
            [lit("Dig <under the"), lit("bridge>, all"), lit("night.")]
        );
        let starts = broken
            .iter()
            .map(|l| l.as_ptr() as usize - text.as_ptr() as usize);
        let on: Vec<bool> = starts.map(|at| highlighted(&text[..at])).collect();
        assert_eq!(on, [false, true, false]);
        let plain = "Elder: Back already? And with... ho. A shrine maiden.";
        let text = lit(&plain.replace("ho.", "<ho.>"));
        let boxes = pages(&text, PAGE_COLUMNS, BOX_LINES).collect::<Vec<_>>();
        assert_eq!(boxes[1], "A shrine maiden.");
    }

    #[test]
    fn a_box_ends_with_a_sentence() {
        let boxes = |text| pages(text, PAGE_COLUMNS, BOX_LINES).collect::<Vec<_>>();
        assert_eq!(boxes("Hello. It fits."), ["Hello. It fits."]);
        assert_eq!(
            boxes("Elder: Back already? And with... ho. A shrine maiden."),
            ["Elder: Back already? And with... ho.", "A shrine maiden."]
        );
        // Without one, at a comma; without that, when it's full.
        assert_eq!(
            boxes("A smoke bomb from the bag, and we're all out of here in a puff."),
            [
                "A smoke bomb from the bag,",
                "and we're all out of here in a puff."
            ]
        );
        assert_eq!(
            boxes("One two three four five six seven eight nine ten eleven"),
            ["One two three four five six seven eight nine ten", "eleven"]
        );
        // Not if it'd take a box more.
        assert_eq!(
            boxes("Hey! One two three four five six seven eight nine ten eleven twelve thirteen"),
            [
                "Hey! One two three four five six seven eight nine",
                "ten eleven twelve thirteen"
            ]
        );
    }

    #[test]
    fn wraps_at_spaces_and_newlines() {
        let wrapped: Vec<_> = lines("That bridge is older than me.\nCareful!", 12).collect();
        assert_eq!(wrapped, ["That bridge", "is older", "than me.", "Careful!"]);
        let wrapped: Vec<_> = lines("abcdefghij", 4).collect();
        assert_eq!(wrapped, ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn a_word_or_two_left_alone() {
        assert_eq!(left_alone("Hello."), None);
        assert_eq!(
            left_alone("One two three four five six seven eight nine ten eleven"),
            Some("eleven")
        );
        assert_eq!(
            left_alone("A box behind the beds: shells, a crab's leg, nine pearls."),
            Some("nine pearls.")
        );
        // A sentence of its own, or more than two words, reads well.
        assert_eq!(
            left_alone("The bells are back. Cabbages like them. Don't laugh."),
            None
        );
        assert_eq!(
            left_alone("The bear hugs its cards and lumbers off, into the trees."),
            None
        );
    }
}
