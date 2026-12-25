//! How text is broken into lines and boxes: the game shows it so, and the
//! script compiler warns of what won't look good.

use crate::limits::{BOX_LINES, PAGE_COLUMNS};

/// What ends a sentence.
const SENTENCE: &[char] = &['.', '!', '?'];

/// Splits `text` into lines of at most `columns` characters, at spaces and
/// `\n`. Text is ASCII, the script compiler checks that.
pub fn lines(text: &str, columns: usize) -> impl Iterator<Item = &str> {
    let mut rest = text;
    core::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let window = &rest[..rest.len().min(columns + 1)];
        let (line, next) = if let Some(newline) = window.find('\n') {
            (&rest[..newline], newline + 1)
        } else if rest.len() <= columns {
            (rest, rest.len())
        } else if let Some(space) = window.rfind(' ') {
            (&rest[..space], space + 1)
        } else {
            (&rest[..columns], columns)
        };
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

/// Whether one of `marks`, maybe a quote closing after it, ends `before`,
/// with `after` going on. Trailing off, it goes on in small letters: that's
/// no end.
fn ended(before: &str, after: &str, marks: &[char]) -> bool {
    let before = before.trim_end().trim_end_matches(['"', '\'']);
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
