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

    /// Lays `runes` as one piece from place `at` on, along the row or `down` the
    /// column, in place of any pieces there: whether there's room.
    pub fn lay(
        &mut self,
        runes: impl Iterator<Item = Rune> + Clone,
        at: usize,
        down: bool,
    ) -> bool {
        let step = if down { ACROSS } else { 1 };
        let places = || (at..).step_by(step).zip(runes.clone());
        let fits = |n: usize| n < PLACES && (down || n / ACROSS == at / ACROSS);
        if !places().all(|(n, _)| fits(n)) {
            return false;
        }
        for (n, _) in places() {
            self.take_off(self.piece(n));
        }
        let mut joined = self.joined;
        for (n, rune) in places() {
            self.as_flattened_mut()[n] = Some(rune);
            if n > at {
                let bit = n - step + if down { PLACES } else { 0 };
                joined |= 1 << bit;
            }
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

    /// Laid down a column or along a row, they're one piece, and come off as one;
    /// what was under them is gone whole.
    #[test]
    fn a_piece_goes_on_and_comes_off() {
        let mut board = Board::default();
        let fire = runes("rt rw rx");
        assert!(board.lay(fire.iter().copied(), 1, true));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b10_1010]);
        assert_eq!(board.piece(3), 0b10_1010);
        assert_eq!(board.runes(0b10_1010).collect::<Vec<_>>(), fire);
        // One by itself beside it is another.
        assert!(board.lay(runes("bo").into_iter(), 2, false));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b10_1010, 0b100]);
        // Two along the last row, over the cross: all of the three are gone.
        assert!(board.lay(runes("yo yd").into_iter(), 4, false));
        assert_eq!(board.pieces().collect::<Vec<_>>(), [0b100, 0b11_0000]);
        board.take_off(0b11_0000);
        assert_eq!((board.pieces().count(), board.joined()), (1, 0));
    }

    /// No room: nothing's changed.
    #[test]
    fn a_piece_needs_room() {
        let mut board = Board::default();
        for (at, down) in [(4, true), (1, false), (0, false)] {
            assert!(!board.lay(runes("rt rw rx").into_iter(), at, down));
            assert_eq!(board, Board::default());
        }
    }

    /// Only runes that are there can be in one piece.
    #[test]
    fn joined_only_where_there_are_runes() {
        let mut board = Board::default();
        board.lay(runes("rt rw rx").into_iter(), 0, true);
        assert_eq!(board.join(board.joined()), board);
        assert_eq!(Board::default().join(u16::MAX), Board::default());
        let all = board.join(u16::MAX);
        assert_eq!(all, board, "down the one column and no further");
    }
}
