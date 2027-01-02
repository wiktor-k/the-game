//! The tiles scrolls are written in: a colour and a sign each.

/// The colours, red, blue, green and yellow, and the signs, a triangle, waves,
/// a cross, a ring, a diamond and a plus, by the letters `items.lisp` has for
/// them, in the order of the rows and the columns of `Ui/Tiles.png`.
pub const SUITS: &str = "rbgy";
pub const SIGNS: &str = "twxodp";

/// How each sign sounds, in the order of [`SIGNS`].
pub const SOUNDS: [&str; SIGNS.len()] = ["ra", "mi", "zo", "lo", "do", "ba"];

/// A tile, by its number: a colour's all in a row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct Tile(pub u8);

/// How many tiles lie side by side on a scroll or a slot's board, and how many
/// rows of them there are at most.
pub const ACROSS: usize = 2;
pub const MOST_ROWS: usize = 4;

/// A row of them, some places empty.
pub type Row = [Option<Tile>; ACROSS];

impl Tile {
    /// How many there are.
    pub const COUNT: usize = SUITS.len() * SIGNS.len();

    /// By its colour's letter and its sign's: `rt`, a red triangle.
    pub fn named(name: &str) -> Option<Self> {
        let mut letters = name.chars();
        let suit = SUITS.find(letters.next()?)?;
        let sign = SIGNS.find(letters.next()?)?;
        (letters.next().is_none()).then_some(Self((suit * SIGNS.len() + sign) as u8))
    }

    /// Its colour's number.
    pub fn suit(self) -> u8 {
        self.0 / SIGNS.len() as u8
    }

    /// Its sign's number.
    pub fn sign(self) -> usize {
        usize::from(self.0) % SIGNS.len()
    }

    /// The letters it's [`named`](Self::named) by.
    pub fn letters(self) -> [char; 2] {
        let at = |letters: &str, n: usize| letters.as_bytes()[n % letters.len()].into();
        let n = usize::from(self.0);
        [at(SUITS, n / SIGNS.len()), at(SIGNS, n)]
    }
}

/// A board's row as `items.lisp` has it: for each place the number of the
/// colour that's at home there, by its letter, or `#` for none: `"#b"`.
pub fn places(src: &str) -> Option<[Option<u8>; ACROSS]> {
    let mut row = [None; ACROSS];
    let mut letters = src.chars();
    for place in &mut row {
        *place = match letters.next()? {
            '#' => None,
            suit => Some(SUITS.find(suit)? as u8),
        };
    }
    letters.next().is_none().then_some(row)
}

/// A line of tiles, one or `..` for none in each place: `"rd .. rx"`; `None` in
/// place of one that's neither.
pub fn line(src: &str) -> impl Iterator<Item = Option<Option<Tile>>> + '_ {
    src.split(' ').map(|name| match name {
        ".." => Some(None),
        name => Tile::named(name).map(Some),
    })
}

/// A row as `items.lisp` has it, a [`line`] as long as a board's wide: `"rd .."`.
pub fn row(src: &str) -> Option<Row> {
    let mut row = Row::default();
    let mut places = line(src);
    for place in &mut row {
        *place = places.next()??;
    }
    places.next().is_none().then_some(row)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each tile has a name of its own, and a row is two places.
    #[test]
    fn tiles_by_name() {
        for n in 0..Tile::COUNT as u8 {
            let [suit, sign] = Tile(n).letters();
            assert_eq!(Tile::named(&std::format!("{suit}{sign}")), Some(Tile(n)));
        }
        for wrong in ["", "r", "tr", "rtx", ".."] {
            assert_eq!(Tile::named(wrong), None);
        }
        assert_eq!(row("rw .."), Some([Some(Tile(1)), None]));
        for wrong in ["rw", "rw .. ..", "rw  ..", "rw rr"] {
            assert_eq!(row(wrong), None);
        }
    }
}
