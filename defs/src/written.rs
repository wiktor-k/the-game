//! What tiles say, on a scroll or on a weapon's board: words, read along the
//! rows and down the columns as in a crossword. One's what it's about, an
//! element or a square; the rest, touching it, say what becomes of it.

use crate::{
    board::Board,
    tiles::{ACROSS, MOST_ROWS, SIGNS, Tile},
};

/// The places of a slot's board, row by row, each with its colour if it's one
/// that tiles of that colour are at home on.
pub type Places = [[Option<u8>; ACROSS]];

/// Which of `board`'s tiles are at home on `places`, a bit for each, along the
/// rows.
pub fn at_home(board: &Board, places: &Places) -> u8 {
    let pairs = board.iter().flatten().zip(places.iter().flatten());
    pairs.enumerate().fold(0, |home, (n, (tile, place))| {
        let same = place.is_some() && *place == tile.map(Tile::suit);
        home | u8::from(same) << n
    })
}

/// What a skill's about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub enum Root {
    Fire,
    Ice,
    Thunder,
    Rock,
    Leaf,
    Steel,
    /// Two squares of two signs, crossed: looking, and cards.
    Scan,
    Card,
}

impl Root {
    pub const ALL: [Self; 8] = [
        Self::Fire,
        Self::Ice,
        Self::Thunder,
        Self::Rock,
        Self::Leaf,
        Self::Steel,
        Self::Scan,
        Self::Card,
    ];

    /// What each is called, in the order of [`Root::ALL`].
    const NAMES: [&str; 8] = [
        "fire", "ice", "thunder", "rock", "leaf", "steel", "scan", "card",
    ];

    /// As `habits.lisp` names it in `(written …)`.
    pub fn named(name: &str) -> Option<Self> {
        let n = Self::NAMES.iter().position(|&n| n == name)?;
        Some(Self::ALL[n])
    }
}

/// What becomes of it, in the words that make it another skill, as bits.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct Ways(pub u16);

impl Ways {
    pub const GIVE: Self = Self(1);
    pub const TAKE: Self = Self(1 << 1);
    /// Leaving a status, of leaf alone: poison.
    pub const STING: Self = Self(1 << 2);
    /// Of steel: how it's struck, and how far it reaches.
    pub const QUICK: Self = Self(1 << 3);
    pub const HELD: Self = Self(1 << 4);
    pub const LINE: Self = Self(1 << 5);
    pub const ZONE: Self = Self(1 << 6);
    pub const ALL: Self = Self(1 << 7);
    /// When it happens by itself.
    pub const STRIKE: Self = Self(1 << 8);
    pub const STRUCK: Self = Self(1 << 9);
    pub const ONCE: Self = Self(1 << 10);
    pub const ALWAYS: Self = Self(1 << 11);
    /// By itself, and only then: curing, and weaker, which guard against what
    /// it's about.
    pub const CURE: Self = Self(1 << 12);
    pub const FADE: Self = Self(1 << 13);
    /// Any of when.
    pub const WHEN: Self = Self(Self::STRIKE.0 | Self::STRUCK.0 | Self::ONCE.0 | Self::ALWAYS.0);

    /// What each is called.
    const NAMES: [(&str, Self); 14] = [
        ("give", Self::GIVE),
        ("take", Self::TAKE),
        ("sting", Self::STING),
        ("quick", Self::QUICK),
        ("held", Self::HELD),
        ("line", Self::LINE),
        ("zone", Self::ZONE),
        ("all", Self::ALL),
        ("strike", Self::STRIKE),
        ("struck", Self::STRUCK),
        ("once", Self::ONCE),
        ("always", Self::ALWAYS),
        ("cure", Self::CURE),
        ("fade", Self::FADE),
    ];

    /// As `habits.lisp` names one in `(written …)`.
    pub fn named(name: &str) -> Option<Self> {
        let named = Self::NAMES.iter().find(|(n, _)| *n == name);
        named.map(|&(_, way)| way)
    }

    pub fn with(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    pub fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }

    pub fn has(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }
}

/// What's meant, in a word or a few: `(written fire strike)` in `habits.lisp`, or
/// what a skill's own tiles say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "bake", derive(databake::Bake), databake(path = defs))]
pub struct Meaning {
    pub root: Root,
    pub ways: Ways,
}

/// As `habits.lisp` has it: `fire give`.
impl core::fmt::Display for Meaning {
    fn fmt(&self, f: &mut core::fmt::Formatter) -> core::fmt::Result {
        f.write_str(Root::NAMES[self.root as usize])?;
        let mut ways = Ways::NAMES.iter().filter(|&&(_, way)| self.ways.has(way));
        ways.try_for_each(|(name, _)| write!(f, " {name}"))
    }
}

/// How far what's written reaches.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Far {
    #[default]
    One,
    Line,
    Zone,
    All,
}

/// All that's read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reading {
    pub meaning: Meaning,
    pub far: Far,
    /// It comes quicker, or it's held back till the next turn.
    pub quick: bool,
    pub held: bool,
    /// How many times it's said to leave its status.
    pub stings: u8,
    pub cures: bool,
    /// How long the words are that make it stronger, all their middles; how
    /// many make it weaker, and how many draw it in.
    pub swell: u8,
    pub fades: u8,
    pub focus: u8,
    /// What it's about is there twice.
    pub twice: bool,
    /// How many pieces there are that say nothing at all, and how many tiles that
    /// say something are at home.
    pub idle: u8,
    pub home: u8,
    /// How many pieces of more than one tile say something with each, and how
    /// many tiles there are in those beyond one.
    pub whole: u8,
    pub spared: u8,
}

/// Tiles that say nothing one can do: nothing at all, or two things at once, or
/// one of them and its opposite, the same twice then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nonsense {
    Noise,
    Clash(Root, Root),
}

/// What a word says.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Word {
    Root(Root),
    Way(Ways),
    Sting,
    Cure,
    Spread,
    Focus,
    /// Stronger, by so long a middle.
    Swell(u8),
    Fade,
}

/// Three signs in a row, one of each of the first three: backwards, it's the
/// opposite.
const ELEMENTS: [(&[u8], Root); 6] = [
    (b"twx", Root::Fire),
    (b"xwt", Root::Ice),
    (b"txw", Root::Thunder),
    (b"wxt", Root::Rock),
    (b"xtw", Root::Leaf),
    (b"wtx", Root::Steel),
];

/// Two in a row. These, too, are opposites backwards.
const WORDS: [(&[u8], Word); 12] = [
    (b"od", Word::Way(Ways::GIVE)),
    (b"do", Word::Way(Ways::TAKE)),
    (b"op", Word::Sting),
    (b"po", Word::Cure),
    (b"dp", Word::Way(Ways::QUICK)),
    (b"pd", Word::Way(Ways::HELD)),
    (b"pt", Word::Way(Ways::STRIKE)),
    (b"tp", Word::Way(Ways::STRUCK)),
    (b"dx", Word::Way(Ways::ONCE)),
    (b"xd", Word::Way(Ways::ALWAYS)),
    (b"td", Word::Spread),
    (b"dt", Word::Focus),
];

/// What `signs`, side by side or one under another, say, if it's a word.
fn word(signs: &[u8]) -> Option<Word> {
    let element = ELEMENTS.iter().find(|(word, _)| *word == signs);
    let element = element.map(|&(_, root)| Word::Root(root));
    let two = WORDS.iter().find(|(word, _)| *word == signs);
    element.or(two.map(|&(_, word)| word)).or(match signs {
        // These have a middle that can be drawn out.
        [b'o', middle @ .., b'p'] if !middle.is_empty() && middle.iter().all(|&s| s == b'x') => {
            Some(Word::Swell(middle.len() as u8))
        }
        [b'p', middle @ .., b'o'] if !middle.is_empty() && middle.iter().all(|&s| s == b'x') => {
            Some(Word::Fade)
        }
        _ => None,
    })
}

/// Whether `line`, of any length, is words and nothing else, each on its own.
pub fn words_only(line: &[Option<Tile>]) -> bool {
    let mut words = line.split(Option::is_none).filter(|w| !w.is_empty());
    words.all(|tiles| {
        let signs = tiles.iter().flatten().map(|t| SIGNS.as_bytes()[t.sign()]);
        let signs: heapless::Vec<u8, LONGEST> = signs.take(LONGEST).collect();
        signs.len() == tiles.len() && word(&signs).is_some()
    })
}

/// The longest word, in tiles, on a line that's on no board.
const LONGEST: usize = 8;

/// The most words there can be: along four rows and down two columns, every
/// stretch of two and up, and the squares.
const MOST_WORDS: usize = MOST_ROWS + ACROSS * 6 + 3;

/// A place by its row and column, as a bit.
fn bit(row: usize, column: usize) -> u8 {
    1 << (row * ACROSS + column)
}

/// The words on `board`, and the places each is on.
fn words(board: &Board) -> heapless::Vec<(Word, u8), MOST_WORDS> {
    let mut found = heapless::Vec::new();
    let sign = |r: usize, c: usize| {
        let tile = (*board.get(r)?.get(c)?)?;
        Some(SIGNS.as_bytes()[tile.sign()])
    };
    for start in 0..MOST_ROWS * ACROSS {
        let (r, c) = (start / ACROSS, start % ACROSS);
        for (down, along) in [(0, 1), (1, 0)] {
            let mut signs = heapless::Vec::<u8, MOST_ROWS>::new();
            let mut at = 0;
            while let Some(s) = sign(r + down * signs.len(), c + along * signs.len()) {
                at |= bit(r + down * signs.len(), c + along * signs.len());
                if signs.push(s).is_err() {
                    break;
                }
                if let Some(word) = word(&signs) {
                    let _ = found.push((word, at));
                }
            }
        }
        // Two signs, crossed.
        let corners = [(r, c), (r, c + 1), (r + 1, c), (r + 1, c + 1)];
        if let [Some(a), Some(b), Some(d), Some(e)] = corners.map(|(r, c)| sign(r, c))
            && a == e
            && b == d
        {
            let square = match [a.min(b), a.max(b)] {
                [b'd', b'w'] => Root::Scan,
                [b'o', b't'] => Root::Card,
                _ => continue,
            };
            let at = corners.iter().fold(0, |at, &(r, c)| at | bit(r, c));
            let _ = found.push((Word::Root(square), at));
        }
    }
    found
}

/// The places that touch those in `at`, or are in it.
fn beside(at: u8) -> u8 {
    let left = 0b0101_0101;
    at | at << ACROSS | at >> ACROSS | (at & left) << 1 | (at & !left) >> 1
}

/// What the tiles on `board` say, one thing about one element or a square; or
/// what nonsense it is. Those in `home` are [`at_home`].
pub fn read_tiles(board: &Board, home: u8) -> Result<Reading, Nonsense> {
    let tile = |n: usize| board[n / ACROSS][n % ACROSS];
    let there = (0..MOST_ROWS * ACROSS).filter(|&n| tile(n).is_some());
    let lying = there.clone().fold(0u8, |at, n| at | 1 << n);
    let words = words(board);

    // What it's about: one thing, maybe twice over.
    let roots = || {
        words.iter().filter_map(|&(word, at)| match word {
            Word::Root(root) => Some((root, at)),
            _ => None,
        })
    };
    let (root, first) = roots().next().ok_or(Nonsense::Noise)?;
    if let Some((other, _)) = roots().find(|&(other, _)| other != root) {
        return Err(Nonsense::Clash(root, other));
    }
    let twice = roots().any(|(_, at)| at & first == 0);

    // What's heard: words all of tiles that hang together with those.
    let mut heard = roots().fold(0, |all, (_, at)| all | at);
    loop {
        let more = beside(heard) & lying;
        if more == heard {
            break;
        }
        heard = more;
    }
    let said = || words.iter().filter(|&&(_, at)| at & !heard == 0);
    let count = |what: Word| said().filter(|&&(word, _)| word == what).count() as u8;
    let has = |way: Ways| count(Word::Way(way)) > 0;
    let both = |a: Ways, b: Ways| has(a) && has(b);
    let (spread, focus) = (count(Word::Spread), count(Word::Focus));
    if both(Ways::GIVE, Ways::TAKE)
        || both(Ways::STRIKE, Ways::STRUCK)
        || both(Ways::ONCE, Ways::ALWAYS)
        || spread > 0 && focus > 0
    {
        return Err(Nonsense::Clash(root, root));
    }

    let used = said().fold(0, |all, &(_, at)| all | at);
    // Each colour more reaches further, and each word for it.
    let away = there.filter(|&n| used & !home & 1 << n != 0);
    let colours = (away.filter_map(tile))
        .fold(0u8, |all, tile| all | 1 << tile.suit())
        .count_ones() as i32;
    let steps = (colours - 1).max(0) + i32::from(spread) - i32::from(focus);
    let far = match steps {
        ..=0 => Far::One,
        1 => Far::Line,
        2 => Far::Zone,
        _ => Far::All,
    };

    let (quick, held) = (has(Ways::QUICK), has(Ways::HELD));
    let stings = count(Word::Sting);
    let way = |way: Ways| if has(way) { way } else { Ways::default() };
    let mut ways = [Ways::GIVE, Ways::TAKE]
        .into_iter()
        .chain([Ways::STRIKE, Ways::STRUCK, Ways::ONCE, Ways::ALWAYS])
        .fold(Ways::default(), |all, w| all.with(way(w)));
    if ways == Ways::default() {
        ways = match root {
            Root::Leaf if stings > 0 => Ways::STING,
            Root::Steel if held => Ways::HELD,
            Root::Steel => match far {
                Far::One if quick => Ways::QUICK,
                Far::One => ways,
                Far::Line => Ways::LINE,
                Far::Zone => Ways::ZONE,
                Far::All => Ways::ALL,
            },
            _ => ways,
        };
    }
    // What guards, and what strikes sting with.
    if ways.has(Ways::WHEN) && !ways.has(Ways::GIVE.with(Ways::TAKE)) {
        let struck = ways.has(Ways::STRUCK);
        ways = match () {
            _ if struck && count(Word::Cure) > 0 => ways.with(Ways::CURE),
            _ if struck && count(Word::Fade) > 0 => ways.with(Ways::FADE),
            _ if stings > 0 => ways.with(Ways::STING),
            _ => ways,
        };
    }
    let swell = said().map(|&(word, _)| match word {
        Word::Swell(middle) => middle,
        _ => 0,
    });
    let whole = || {
        board
            .pieces()
            .filter(|p| p.count_ones() > 1 && p & !used == 0)
    };
    Ok(Reading {
        meaning: Meaning { root, ways },
        far,
        quick,
        held,
        stings,
        cures: count(Word::Cure) > 0,
        swell: swell.sum(),
        fades: count(Word::Fade),
        focus,
        twice,
        idle: board.pieces().filter(|piece| piece & used == 0).count() as u8,
        home: (used & home).count_ones() as u8,
        whole: whole().count() as u8,
        spared: whole().map(|piece| piece.count_ones() as u8 - 1).sum(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::{Row, places, row};

    /// What these rows say on a plain board.
    fn said(rows: &[&str]) -> Result<Reading, Nonsense> {
        said_on(rows, &[])
    }

    /// What they say on a board with these coloured places.
    fn said_on(rows: &[&str], on: &[&str]) -> Result<Reading, Nonsense> {
        let rows: std::vec::Vec<Row> = rows.iter().map(|r| row(r).unwrap()).collect();
        let on: std::vec::Vec<_> = on.iter().map(|r| places(r).unwrap()).collect();
        let board = Board::new(&rows);
        read_tiles(&board, at_home(&board, &on))
    }

    /// The element's read down a column, backwards it's the opposite; another
    /// word touching it says what becomes of it, one on its own nothing.
    #[test]
    fn words_say_what() {
        let fire = said(&["rt ..", "rw ..", "rx .."]).unwrap();
        assert_eq!(fire.meaning.root, Root::Fire);
        assert_eq!((fire.meaning.ways, fire.far), (Ways::default(), Far::One));
        assert_eq!((fire.idle, fire.whole), (0, 0));
        let ice = said(&["bx ..", "bw ..", "bt .."]).unwrap();
        assert_eq!(ice.meaning.root, Root::Ice);
        let give = said(&["rt ro", "rw rd", "rx .."]).unwrap();
        assert_eq!(give.meaning.ways, Ways::GIVE);
        let none = said(&["rt ..", "rw ..", "ro rd"]);
        assert_eq!(none, Err(Nonsense::Noise), "no element");
        let two = said(&["rt bx", "rw bw", "rx bt"]);
        assert_eq!(two, Err(Nonsense::Clash(Root::Fire, Root::Ice)));
        let both = ["rt ro", "rw rd", "rx ro"];
        let clash = Nonsense::Clash(Root::Fire, Root::Fire);
        assert_eq!(said(&both), Err(clash), "give, and take");
    }

    /// Colours reach further, but not on places of their own; so do words for
    /// it, and there are some for the opposite.
    #[test]
    fn colours_reach() {
        let far = |rows: &[&str]| said(rows).unwrap().far;
        assert_eq!(far(&["rt ..", "bw ..", "rx .."]), Far::Line);
        assert_eq!(far(&["rt ..", "bw ..", "gx .."]), Far::Zone);
        assert_eq!(far(&["rt rd", "bw ..", "gx .."]), Far::All, "td");
        assert_eq!(far(&["rx ..", "rw ..", "rt bd"]), Far::Zone, "ice, td");
        let home = said_on(&["rt ..", "bw ..", "rx .."], &["##", "b#", "##"]).unwrap();
        assert_eq!((home.far, home.home), (Far::One, 1));
    }

    /// Of steel alone, how it's struck and how far are what it is; of leaf, a
    /// status is.
    #[test]
    fn steel_and_leaf() {
        let ways = |rows: &[&str]| said(rows).unwrap().meaning.ways;
        assert_eq!(ways(&["rw ..", "rt ..", "rx .."]), Ways::default());
        assert_eq!(ways(&[".. bw", ".. bt", "bw bx", "bd bp"]), Ways::QUICK);
        assert_eq!(ways(&["yp ..", "yd yw", ".. yt", "yx yx"]), Ways::HELD);
        assert_eq!(ways(&["rw ..", "rt rd", "rx .."]), Ways::LINE);
        assert_eq!(ways(&["gx ..", "gt ..", "gw go", ".. gp"]), Ways::STING);
    }

    /// When it happens, and then a few words more count.
    #[test]
    fn by_itself() {
        let ways = |rows: &[&str]| said(rows).unwrap().meaning.ways;
        let strike = ways(&["rx ..", "rt ..", "rw ..", "rp rt"]);
        assert_eq!(strike, Ways::STRIKE);
        let proof = ways(&["rt rp", "rw ro", "rx .."]);
        assert_eq!(proof, Ways::STRUCK.with(Ways::CURE));
        let burns = ways(&["rt ..", "rw ro", "rx rp", ".. rt"]);
        assert_eq!(burns, Ways::STRIKE.with(Ways::STING));
        assert!(burns.without(Ways::STING) == Ways::STRIKE);
    }

    /// Two signs crossed are Scan or Card, whichever way round.
    #[test]
    fn squares() {
        let root = |rows: &[&str]| said(rows).unwrap().meaning.root;
        assert_eq!(root(&["bd bw", "bw bd"]), Root::Scan);
        assert_eq!(root(&["gt go", "go gt"]), Root::Card);
        assert_eq!(said(&["gt gw", "gw gt"]), Err(Nonsense::Noise));
    }

    /// In one piece, and it's all said: whole, and so many tiles spared; if some
    /// of it says nothing, neither; and if none of it does, it's one idle.
    #[test]
    fn in_one_piece() {
        let tiles = |names: &str| -> std::vec::Vec<Tile> {
            names.split(' ').map(|n| Tile::named(n).unwrap()).collect()
        };
        let mut board = Board::default();
        board.lay(tiles("rt rw rx").into_iter(), 0, true);
        let read = |board: &Board| {
            let said = read_tiles(board, 0).unwrap();
            (said.whole, said.spared, said.idle)
        };
        assert_eq!(read(&board), (1, 2, 0));
        let fire = read_tiles(&board, 0).unwrap();
        assert_eq!(fire.meaning.root, Root::Fire);
        // A triangle and waves beside it say nothing.
        let mut idle = board;
        idle.lay(tiles("rt rw").into_iter(), 1, true);
        assert_eq!(read(&idle), (1, 2, 1));
        // A ring and a plus do, the waves that go on from there don't.
        let mut part = board;
        part.lay(tiles("ro rp rw").into_iter(), 1, true);
        assert_eq!(read(&part), (1, 2, 0));
    }

    /// A stronger word's middle can be drawn out; what says nothing is idle.
    #[test]
    fn stronger() {
        let strong = said(&["rt ro", "rw rx", "rx rx", ".. rp"]).unwrap();
        assert_eq!((strong.swell, strong.idle), (2, 0));
        let weak = said(&["rt rp", "rw rx", "rx ro", "ro .."]).unwrap();
        assert_eq!((weak.fades, weak.swell, weak.idle), (1, 0, 1));
    }
}
