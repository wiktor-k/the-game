//! Runes laid in rows, on a scroll or a slot's board, some of them joined in one
//! piece.

use core::ops::{Deref, DerefMut};

use crate::runes::{ACROSS, MOST_ROWS, Row, Rune};

/// How many places there are at most.
const PLACES: usize = MOST_ROWS * ACROSS;

/// As many rows as there can be; those that aren't there are empty. Places are
/// numbered along the rows; several at once are a bit for each.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Board {
    rows: [Row; MOST_ROWS],
    /// Which runes are in one piece: a bit for each place whose rune goes on in
    /// the next one's, then one for each that goes on in the one's under it.
    joined: u16,
}

impl Board {
    /// These `rows`, each rune on its own.
    pub fn new(rows: &[Row]) -> Self {
        Self {
            rows: core::array::from_fn(|r| rows.get(r).copied().unwrap_or_default()),
            joined: 0,
        }
    }

    /// Which runes are in one piece, as [`Board::join`] takes it.
    pub fn joined(&self) -> u16 {
        self.joined
    }

    /// The same runes, those in one piece that `joined` says, as far as there are
    /// runes there.
    pub fn join(self, joined: u16) -> Self {
        let there = |n: usize| n < PLACES && self.as_flattened()[n].is_some();
        let along = (0..PLACES).filter(|&n| n % ACROSS + 1 < ACROSS && there(n) && there(n + 1));
        let down = (0..PLACES).filter(|&n| there(n) && there(n + ACROSS));
        let all = along.chain(down.map(|n| n + PLACES));
        let can = all.fold(0, |can, bit| can | 1 << bit);
        Self {
            joined: joined & can,
            ..self
        }
    }

    /// Whether the rune in place `n` goes on in the next place's, or if `down`,
    /// in the one's under it.
    pub fn goes_on(&self, n: usize, down: bool) -> bool {
        let bit = if down { n + PLACES } else { n };
        self.joined >> bit & 1 > 0
    }

    /// The places of the piece with a rune in place `n`; none, if it's empty.
    pub fn piece(&self, n: usize) -> u8 {
        if self.as_flattened()[n].is_none() {
            return 0;
        }
        let mut piece = 1u8 << n;
        loop {
            let more = (0..PLACES).fold(piece, |piece, n| {
                [(n + 1, false), (n + ACROSS, true)]
                    .into_iter()
                    .filter(|&(_, down)| self.goes_on(n, down))
                    .map(|(next, _)| 1u8 << n | 1 << next)
                    .filter(|both| both & piece != 0)
                    .fold(piece, |piece, both| piece | both)
            });
            if more == piece {
                return piece;
            }
            piece = more;
        }
    }

    /// The pieces there are, the places of each: a rune on its own is one too.
    pub fn pieces(&self) -> impl Iterator<Item = u8> + '_ {
        let first = |&(n, piece): &(usize, u8)| piece.trailing_zeros() as usize == n;
        let all = (0..PLACES).map(|n| (n, self.piece(n)));
        all.filter(first).map(|(_, piece)| piece)
    }

    /// The runes in the places of `piece`.
    pub fn runes(&self, piece: u8) -> impl DoubleEndedIterator<Item = Rune> + Clone + '_ {
        let runes = self.as_flattened().iter().enumerate();
        runes.filter_map(move |(n, &rune)| rune.filter(|_| piece >> n & 1 > 0))
    }

    /// Takes the whole `piece` off.
    pub fn take_off(&mut self, piece: u8) {
        for n in (0..PLACES).filter(|n| piece >> n & 1 > 0) {
            self.as_flattened_mut()[n] = None;
        }
        *self = self.join(self.joined);
    }

    /// `rows` in one piece: each rune goes on in those beside and under it.
    pub fn one_piece(rows: &[Row]) -> Self {
        Self::new(rows).join(u16::MAX)
    }

    /// `runes` in one piece, down a column.
    pub fn column(runes: impl IntoIterator<Item = Rune>) -> Self {
        let mut rows = [Row::default(); MOST_ROWS];
        for (row, rune) in rows.iter_mut().zip(runes) {
            row[0] = Some(rune);
        }
        Self::one_piece(&rows)
    }

    /// As it was made, which are in one piece as [`Board::joined`] has it.
    pub const fn made(rows: [Row; MOST_ROWS], joined: u16) -> Self {
        Self { rows, joined }
    }

    /// How many rows and columns it takes, up to the last with a rune.
    pub fn size(&self) -> (usize, usize) {
        let there = || (0..PLACES).filter(|&n| self.as_flattened()[n].is_some());
        let most = |of: fn(usize) -> usize| there().map(|n| of(n) + 1).max().unwrap_or(0);
        (most(|n| n / ACROSS), most(|n| n % ACROSS))
    }

    /// Its runes, each with its row and column once it's all turned to the right
    /// by so many quarters; it may be wider than a board then.
    pub fn cells(&self, quarters: u8) -> impl Iterator<Item = (usize, usize, Rune)> + Clone {
        let (high, wide) = self.size();
        let runes = self.as_flattened().iter().enumerate();
        runes.filter_map(move |(n, &rune)| {
            let (r, c) = (n / ACROSS, n % ACROSS);
            let rune = rune?;
            Some(match quarters % 4 {
                0 => (r, c, rune),
                1 => (c, high - 1 - r, rune),
                2 => (high - 1 - r, wide - 1 - c, rune),
                _ => (wide - 1 - c, r, rune),
            })
        })
    }

    /// One piece turned to the right by so many quarters, if there's a board it
    /// fits on then.
    pub fn turned(&self, quarters: u8) -> Option<Self> {
        let mut rows = [Row::default(); MOST_ROWS];
        for (r, c, rune) in self.cells(quarters) {
            *rows.get_mut(r)?.get_mut(c)? = Some(rune);
        }
        Some(Self::one_piece(&rows))
    }

    /// The row and column of the upper left corner round `piece`.
    pub fn corner(piece: u8) -> (usize, usize) {
        let there = || (0..PLACES).filter(|n| piece >> n & 1 > 0);
        let least = |of: fn(usize) -> usize| there().map(of).min().unwrap_or(0);
        (least(|n| n / ACROSS), least(|n| n % ACROSS))
    }

    /// The `piece` by itself, its [`corner`](Self::corner) in this one's.
    pub fn cut(&self, piece: u8) -> Self {
        let (row, column) = Self::corner(piece);
        let mut rows = [Row::default(); MOST_ROWS];
        for n in (0..PLACES).filter(|n| piece >> n & 1 > 0) {
            rows[n / ACROSS - row][n % ACROSS - column] = self.as_flattened()[n];
        }
        Self::one_piece(&rows)
    }

    /// Lays all of `piece` with its upper left corner in place `at`, instead of any
    /// pieces that are in the way: whether there's room.
    pub fn lay(&mut self, piece: &Self, at: usize) -> bool {
        let (row, column) = (at / ACROSS, at % ACROSS);
        let (high, wide) = piece.size();
        if row + high > MOST_ROWS || column + wide > ACROSS {
            return false;
        }
        let places =
            || (piece.cells(0)).map(|(r, c, rune)| ((row + r) * ACROSS + column + c, rune));
        for (n, _) in places() {
            self.take_off(self.piece(n));
        }
        let mut joined = self.joined;
        for (n, rune) in places() {
            self.as_flattened_mut()[n] = Some(rune);
        }
        for down in [false, true] {
            let on = (0..PLACES).filter(|&n| piece.goes_on(n, down));
            joined |= on.fold(0, |on, n| {
                on | 1 << (at + n + if down { PLACES } else { 0 })
            });
        }
        *self = self.join(joined);
        true
    }
}

impl Deref for Board {
    type Target = [Row; MOST_ROWS];

    fn deref(&self) -> &Self::Target {
        &self.rows
    }
}

impl DerefMut for Board {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.rows
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::vec::Vec;

    fn runes(names: &str) -> Vec<Rune> {
        names.split(' ').map(|n| Rune::named(n).unwrap()).collect()
    }

    fn along(names: &str) -> Board {
        Board::one_piece(&[crate::runes::row(names).unwrap()])
    }

    /// Laid down a column or along a row, they're one piece, and come off as one;
    /// what was under them is gone whole.
    #[test]
    fn a_piece_goes_on_and_comes_off() {
        let mut board = Board::default();
        let fire = runes("rt rw rx");
        assert!(board.lay(&Board::column(fire.iter().copied()), 1));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b10_1010]);
        assert_eq!(board.piece(3), 0b10_1010);
        assert_eq!(board.runes(0b10_1010).collect::<Vec<_>>(), fire);
        // One by itself beside it is another.
        assert!(board.lay(&Board::column(runes("bo")), 2));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b10_1010, 0b100]);
        // Two along the last row, over the cross: all of the three are gone.
        assert!(board.lay(&along("yo yd"), 4));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b100, 0b11_0000]);
        board.take_off(0b11_0000);
        assert_eq!((board.pieces().count(), board.joined()), (1, 0));
    }

    /// No room: nothing's changed.
    #[test]
    fn a_piece_needs_room() {
        let mut board = Board::default();
        assert!(!board.lay(&Board::column(runes("rt rw rx")), 4));
        assert!(!board.lay(&along("rt rw"), 1));
        assert_eq!(board, Board::default());
    }

    /// A bent one lies any way that fits, round others in its corner, and comes off
    /// as it is.
    #[test]
    fn bent_ones_turn() {
        let rows = ["rt ..", "rw rx"].map(|row| crate::runes::row(row).unwrap());
        let bent = Board::one_piece(&rows);
        let mut all = Vec::new();
        for quarters in 0..4 {
            let turned = bent.turned(quarters).unwrap();
            assert_eq!(turned.size(), (2, 2));
            assert!(!all.contains(&turned));
            let mut board = Board::default();
            assert!(board.lay(&turned, 2));
            let piece = board.pieces().next().unwrap();
            assert_eq!((board.pieces().count(), board.cut(piece)), (1, turned));
            all.push(turned);
        }
        assert_eq!(bent.turned(4), Some(bent));
        // One by itself fits in its corner.
        let mut board = Board::default();
        board.lay(&Board::column(runes("bo")), 1);
        assert!(board.lay(&bent, 0));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b1101, 0b10]);
        // Three in a line stand up only, a T too.
        let tall = ["yw ..", "yx yd", "yt .."].map(|row| crate::runes::row(row).unwrap());
        let tall = Board::one_piece(&tall);
        assert_eq!((tall.size(), tall.turned(1)), ((3, 2), None));
        assert_eq!(tall.turned(2).unwrap().size(), (3, 2));
    }

    /// Only runes that are there can be in one piece.
    #[test]
    fn joined_only_where_there_are_runes() {
        let mut board = Board::default();
        board.lay(&Board::column(runes("rt rw rx")), 0);
        assert_eq!(board.join(board.joined()), board);
        assert_eq!(Board::default().join(u16::MAX), Board::default());
        let all = board.join(u16::MAX);
        assert_eq!(all, board, "down the one column and no further");
    }
}
