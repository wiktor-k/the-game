//! How liar's dice is drawn, on 120 by 120 in the middle of the bottom of
//! the screen: the table over the map, who plays behind it, the dice and
//! the cups. A bid is a tower of dice, theirs on the left, the player's on
//! the right.

use core::fmt::Write;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use super::*;
use crate::{
    assets::DICE,
    scaled::{self, Dim, Scaled, dim},
    ui::{CHAR, Pad, WHITE},
};

/// The side it's drawn on.
const SIDE: i32 = 120;
/// Where the table begins, and the rows of its planks.
const EDGE: i32 = 37;
const ROWS: [i32; 5] = [40, 57, 77, 97, SIDE];
/// The seams of each row, where they are at its bottom: they all run to a
/// point behind who plays, so far above the screen.
const SEAMS: [&[i32]; 4] = [
    &[-2, 38, 82, 122],
    &[12, 60, 108],
    &[-14, 36, 84, 134],
    &[4, 60, 116],
];
const VANISH: i32 = 10;
const WOOD: Rgb565 = Rgb565::new(13, 15, 6);
const SEAM: Rgb565 = Rgb565::new(11, 12, 5);
/// The table's edge, from its top.
const RIM: [Rgb565; 4] = [
    Rgb565::new(31, 43, 11),
    Rgb565::new(28, 27, 7),
    Rgb565::new(18, 20, 8),
    Rgb565::new(18, 20, 8),
];

/// Pictures on the sheet: a die is one of six in a row, white, red, red
/// with another on top of it, blue and blue with another on top.
const DIE: i32 = 15;
const WHITE_DICE: i32 = 0;
const RED_DICE: i32 = 1;
const BLUE_DICE: i32 = 3;
const CUP: Rectangle = Rectangle::new(Point::new(38, 75), Size::new(25, 21));
const MINI: Rectangle = Rectangle::new(Point::new(38, 99), Size::new(7, 7));
/// Where who plays is, behind the table.
const FACE: Point = Point::new(41, -1);
/// Bubbles beside who plays: thinking, surprised, more so.
const BUBBLES: [Rectangle; 3] = [
    Rectangle::new(Point::new(66, 75), Size::new(14, 13)),
    Rectangle::new(Point::new(66, 88), Size::new(14, 13)),
    Rectangle::new(Point::new(48, 99), Size::new(14, 13)),
];

/// The middle of the row of dice and the cup's; the feet of each side's
/// dice, cup and tower.
const MIDDLE: i32 = 59;
const FEET: [i32; 2] = [55, 91];
const CUP_FEET: [i32; 2] = [53, 93];
const TOWER: [Point; 2] = [Point::new(18, 81), Point::new(102, 95)];
/// How much higher a tower gets with each die.
const STOREY: i32 = 11;
/// Where their cup's put aside, and how far down the player's goes, off the
/// screen.
const ASIDE: i32 = 103;
const DOWN: i32 = 46;
/// Where dice stand off the middle, beginning with one, two or three each:
/// a row of those, then the ones won, a row closer to the middle of the
/// table.
const PLACES: [&[(i32, i32)]; MOST_DICE as usize] = [
    &[(0, 0), (9, 1)],
    &[(-8, 0), (9, 0), (0, 1), (17, 1)],
    &[(-17, 0), (0, 0), (17, 0), (9, 1), (-8, 1), (26, 1)],
];
/// How far apart the rows are.
const ROW: i32 = 16;

/// How light dice are that weren't bid, in eighths; and shadows.
const UNLIT: u8 = 4;
const SHADE: u8 = 5;
/// The outline of dice bid, and of the one lost; each now and then paler.
const COUNTED: [Rgb565; 2] = [Rgb565::new(31, 56, 0), Rgb565::new(31, 61, 21)];
const LOST: [Rgb565; 2] = [Rgb565::new(31, 14, 8), Rgb565::new(31, 37, 17)];
const SWEAT: Rgb565 = Rgb565::new(21, 56, 31);
/// A count past what there is.
const TOO_MANY: Rgb565 = Rgb565::new(31, 32, 12);
/// Half a wave, of 64, for a tower too high to stand still.
const WAVE: [i32; 8] = [0, 24, 45, 59, 64, 59, 45, 24];

/// What's at `p` on the table, if it's there.
fn wood(p: Point) -> Option<Rgb565> {
    if p.y < ROWS[0] {
        let row = usize::try_from(p.y - EDGE).ok()?;
        return RIM.get(row).copied();
    }
    let row = ROWS
        .iter()
        .rposition(|&top| top <= p.y)?
        .min(SEAMS.len() - 1);
    let seam = |x: &i32| at_seam(*x, row, p.y) == p.x;
    let on = (p.y == ROWS[row] && row > 0) || SEAMS[row].iter().any(seam);
    Some(if on { SEAM } else { WOOD })
}

/// Where the seam that's at `x` at the bottom of a `row` of planks is at
/// `y`.
fn at_seam(x: i32, row: usize, y: i32) -> i32 {
    60 + (x - 60) * (y + VANISH) / (ROWS[row + 1] + VANISH)
}

/// The table, `side` pixels wider on either side.
fn draw_table<D: DrawTarget<Color = Rgb565>>(d: &mut D, side: i32) -> Result<(), D::Error> {
    let band = |y: i32, height: i32| {
        let size = Size::new((SIDE + 2 * side) as u32, height as u32);
        Rectangle::new(Point::new(-side, y), size)
    };
    for (y, color) in (EDGE..).zip(RIM) {
        d.fill_solid(&band(y, 1), color)?;
    }
    d.fill_solid(&band(ROWS[0], SIDE - ROWS[0]), WOOD)?;
    for (row, seams) in SEAMS.iter().enumerate() {
        if row > 0 {
            d.fill_solid(&band(ROWS[row], 1), SEAM)?;
        }
        for &x in *seams {
            let pixels =
                (ROWS[row]..ROWS[row + 1]).map(|y| Pixel(Point::new(at_seam(x, row, y), y), SEAM));
            d.draw_iter(pixels)?;
        }
    }
    Ok(())
}

/// The table again, darker, where `at` is.
fn shade<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: impl Iterator<Item = Point>,
) -> Result<(), D::Error> {
    d.draw_iter(at.filter_map(|p| Some(Pixel(p, dim(wood(p)?, SHADE)))))
}

/// The shadow of so many `dice` on top of each other, their feet at `at`:
/// down to the right, as the map's, longer the higher they are.
fn cast<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point, dice: i32) -> Result<(), D::Error> {
    let long = 3 * dice;
    let rows = (-1..long + 2).flat_map(|row| {
        let off = row.max(0);
        let less = i32::from(row >= long);
        (off - 6 + less..=off + 7 - less).map(move |x| at + Point::new(x, row))
    });
    shade(d, rows)
}

/// One die of the sheet's `kind`, its feet at `at`.
fn draw_die<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    kind: i32,
    face: u8,
    at: Point,
) -> Result<(), D::Error> {
    let src = Rectangle::new(
        Point::new(i32::from(face) - 1, kind) * DIE,
        Size::new_equal(DIE as u32),
    );
    DICE.draw(d, src, at - Point::new(7, 14))
}

/// An outline round that die.
fn outline<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    kind: i32,
    at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let area = Rectangle::new(at - Point::new(9, 16), Size::new_equal(DIE as u32 + 4));
    scaled::ring(d, area, color, None, |mask| draw_die(mask, kind, 1, at))
}

impl Dice {
    /// Where die `i` of a side stands, `spread` of 64 on the way from the
    /// middle.
    fn spot(&self, side: usize, i: usize, spread: i32) -> Point {
        let places = PLACES[self.all() / 2 - 1];
        let (x, row) = places[i.min(places.len() - 1)];
        let y = if side == THEM { ROW } else { -ROW } * row;
        Point::new(MIDDLE, FEET[side]) + Point::new(x, y) * spread / 64
    }

    /// How far each side's cup is off, of 64.
    fn off(&self, side: usize) -> i32 {
        let seen = side == YOU || self.open;
        let k = ease(self.t, UNCOVER);
        match self.phase {
            Phase::Rise | Phase::Shake => 0,
            Phase::Look if seen => k,
            Phase::Uncover if side == THEM => k,
            Phase::Count | Phase::Verdict | Phase::Pass => 64,
            Phase::Gather => 64 - k,
            // As it was when the player gave up, or all over.
            Phase::Sink if self.lost.is_some() => 64,
            _ if seen => 64,
            _ => 0,
        }
    }

    /// The table and all on it, up from below as far as it's come, the
    /// screen's own pixels for the buttons' words.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
    ) -> Result<(), D::Error> {
        let size = screen.size();
        let side = (size.width as i32 - SIDE + 1) / 2;
        let below = size.height as i32 * (64 - self.up()) / 64;
        let corner = Point::new(side, size.height as i32 - SIDE + below);
        let d = &mut screen.translated(corner);
        if let Some(face) = self.face {
            face.draw(d, Rectangle::new(Point::zero(), face.size()), FACE)?;
        }
        self.draw_sweat(d)?;
        draw_table(d, side)?;

        // Shadows first: everything stands over them.
        let towers = [THEM, YOU].map(|side| self.tower(side));
        for (_, count, at) in towers.into_iter().flatten() {
            cast(d, at, i32::from(count))?;
        }
        for side in [THEM, YOU] {
            for (i, _) in self.standing(side) {
                cast(d, self.spot(side, i, self.off(side)), 1)?;
            }
            let cup = self.cup(side);
            let under = Rectangle::new(cup + Point::new(-10, -1), Size::new(24, 4));
            shade(d, under.points())?;
        }
        let passing = self.passing();
        if let Some((_, at)) = passing {
            cast(d, at, 1)?;
        }

        self.draw_hand(d, THEM)?;
        self.draw_cups(d)?;
        if let Some((face, at)) = passing {
            outline(d, WHITE_DICE, at, self.glow(LOST))?;
            let light = self.relit();
            draw_die(&mut Dim { inner: d, light }, WHITE_DICE, face, at)?;
        }
        self.draw_hand(d, YOU)?;
        DICE.draw(d, CUP, self.cup(YOU) - Point::new(12, 19))?;
        for (side, tower) in towers.into_iter().enumerate() {
            if let Some((face, count, at)) = tower {
                self.draw_tower(d, side, (face, count), at)?;
            }
        }
        if self.phase == Phase::Pick {
            self.draw_arrows(d)?;
        }
        if let Some(bubble) = self.bubble() {
            DICE.draw(d, BUBBLES[bubble], Point::new(29, 7))?;
        }
        if let Phase::Call(who) = self.phase {
            let area = Rectangle::new(Point::new(41, [40, 61][who]), Size::new(38, 16));
            ui::window(d, &area)?;
            ui::text(d, "Liar!", area.top_left + Point::new(4, 3), WHITE)?;
        }
        let words = match self.phase {
            Phase::Pick => match self.last() {
                Some(_) => [None, Some("LIAR"), Some("RAISE"), Some("GIVE UP")],
                None => [None, None, Some("BID"), Some("GIVE UP")],
            },
            Phase::Verdict => [None, None, Some("NEXT"), None],
            _ => return Ok(()),
        };
        if let Some(yes) = self.asking {
            return ui::question(d, "Give up?", Point::new(60, 60), yes);
        }
        let pad = Pad {
            words,
            ..Pad::default()
        };
        pad.draw(screen, corner + Point::new(60, 108))
    }

    /// One of two colours, the second now and then.
    fn glow(&self, colors: [Rgb565; 2]) -> Rgb565 {
        colors[usize::from((self.tick / 10).is_multiple_of(4))]
    }

    /// The die going over to the other side, once the rest is as it was:
    /// what it shows, and where it is.
    fn passing(&self) -> Option<(u8, Point)> {
        let (from, i) = self.lost.filter(|_| self.phase == Phase::Pass)?;
        let to = 1 - from;
        let k = ease(self.t.saturating_sub(PASS / 4), PASS / 2);
        let (a, b) = (
            self.spot(from, i, 64),
            self.spot(to, self.hands[to].len(), 64),
        );
        Some((self.hands[from][i], a + (b - a) * k / 64))
    }

    /// How light dice that were dark are again, the counting over.
    fn relit(&self) -> u8 {
        UNLIT + (self.t / 3).min(4) as u8
    }

    /// The dice standing on `side`, where in the row and what they show:
    /// not the one going over, but with the one that came.
    fn standing(&self, side: usize) -> impl Iterator<Item = (usize, u8)> {
        let there = matches!(self.phase, Phase::Count | Phase::Verdict);
        let gone = self.lost.filter(|&(from, _)| from == side && !there);
        let came = (self.lost)
            .filter(|&(from, _)| from != side && !there && self.phase != Phase::Pass)
            .map(|(from, i)| (self.hands[side].len(), self.hands[from][i]));
        (self.hands[side].iter().copied().enumerate())
            .filter(move |&(i, _)| gone.is_none_or(|(_, g)| g != i))
            .chain(came)
    }

    /// The dice of `side`: lit, or dark but for those bid once they're
    /// counted, the one lost outlined.
    fn draw_hand<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        side: usize,
    ) -> Result<(), D::Error> {
        let spread = self.off(side);
        if spread == 0 {
            return Ok(());
        }
        let bid = self.called().map(|(_, bid)| bid.face);
        let counting = matches!(self.phase, Phase::Count | Phase::Verdict);
        // Those bid hop once, as they light up.
        let hop = match self.phase {
            Phase::Count if self.t < 24 => {
                let t = i32::from(self.t);
                6 * 4 * t * (24 - t) / (24 * 24)
            }
            _ => 0,
        };
        for (i, face) in self.standing(side) {
            let at = self.spot(side, i, spread);
            let lost = self.phase == Phase::Verdict && self.lost == Some((side, i));
            let bidden = counting && bid == Some(face);
            // Dark, and light again as the lost one goes.
            let light = match self.phase {
                _ if bidden => 8,
                Phase::Count => 8 - (self.t / 3).min(4) as u8,
                Phase::Verdict => UNLIT,
                Phase::Pass if bid.is_some_and(|bid| bid != face) => self.relit(),
                _ => 8,
            };
            let at = if bidden { at - Point::new(0, hop) } else { at };
            if bidden || lost {
                let colors = if lost { LOST } else { COUNTED };
                outline(d, WHITE_DICE, at, self.glow(colors))?;
            }
            draw_die(&mut Dim { inner: d, light }, WHITE_DICE, face, at)?;
        }
        Ok(())
    }

    /// Where the feet of `side`'s cup are: shaking, over the dice, aside.
    fn cup(&self, side: usize) -> Point {
        let off = self.off(side);
        let shaking = match self.phase {
            Phase::Shake if (self.t / 4).is_multiple_of(2) => 1,
            Phase::Shake => -1,
            _ => 0,
        };
        let at = Point::new(60, CUP_FEET[side]);
        at + match side {
            THEM => Point::new((ASIDE - 60) * off / 64 + shaking, 0),
            _ => Point::new(-shaking, DOWN * off / 64),
        }
    }

    /// Their cup, and the dice under it peeking out from below.
    fn draw_cups<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let (off, cup) = (self.off(THEM), self.cup(THEM));
        let peek = match self.phase {
            Phase::Rise => 0,
            // Out as the shaking starts.
            Phase::Shake => i32::from(self.t.min(5)),
            _ if off == 0 => 5,
            _ => (5 - off).max(0),
        };
        let n = self.hands[THEM].len() as i32;
        // Closer the more there are, half a step either side.
        let step = (32 / n.max(1)).min(8);
        let minis = |d: &mut D| {
            (0..n).try_for_each(|i| {
                let at = cup + Point::new(step * (2 * i - n + 1) / 2, peek);
                DICE.draw(d, MINI, at - Point::new(3, 6))
            })
        };
        if peek < 5 && peek > 0 {
            minis(d)?;
        }
        // Lifted a little as it's moved.
        let lift = off * (64 - off) * 6 / (32 * 32);
        DICE.draw(d, CUP, cup - Point::new(12, 19 + lift))?;
        if peek == 5 {
            minis(d)?;
        }
        Ok(())
    }

    /// The bid of `side` as a tower: the number, how many, and where its
    /// feet are; slid off once it's no longer it.
    fn tower(&self, side: usize) -> Option<(u8, u8, Point)> {
        let bid = match self.phase {
            Phase::Pick | Phase::Call(YOU) if side == YOU => self.pick,
            // Given up picking.
            Phase::Sink if side == YOU && self.lost.is_none() => self.pick,
            _ => self.bids[side]?,
        };
        let count = match self.phase {
            Phase::Bids(from) if side == THEM => bid.count.min(from + 1 + (self.t / A_DIE) as u8),
            _ => bid.count,
        };
        let away = match self.phase {
            // The caller's own, no longer it.
            Phase::Call(who) if who == side => ease(self.t, 18),
            Phase::Uncover | Phase::Count | Phase::Verdict | Phase::Pass if self.turn == side => {
                return None;
            }
            Phase::Pass => ease(self.t, 18),
            _ => 0,
        };
        let out = if side == THEM { -40 } else { 40 };
        Some((
            bid.face,
            count,
            TOWER[side] + Point::new(out * away / 64, 0),
        ))
    }

    /// A tower, how many it is below; the true part of it outlined once
    /// it's counted, the rest dark. More dice than there are won't stand
    /// still.
    fn draw_tower<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        side: usize,
        (face, count): (u8, u8),
        at: Point,
    ) -> Result<(), D::Error> {
        let kind = [RED_DICE, BLUE_DICE][side];
        let counted = matches!(self.phase, Phase::Count | Phase::Verdict | Phase::Pass);
        let there = if counted {
            self.there(face)
        } else {
            count.into()
        };
        let over = i32::from(count) - self.all() as i32;
        let floor = |i: i32| {
            let step = self.tick as i32 * 9 / 16 + i * 27 / 32;
            let wave = WAVE[step as usize % 8] * if step / 8 % 2 == 0 { 1 } else { -1 };
            let far = if over > 0 { over.min(10) * 7 } else { 0 };
            Point::new(at.x + wave * far * i * i / (64 * 360), at.y - i * STOREY)
        };
        // No higher than the screen.
        let shown = i32::from(count).min((at.y + DIE) / STOREY + 1);
        // All the outlines, then the dice over them: one round them all.
        if counted && self.phase != Phase::Pass {
            for i in 0..shown.min(there as i32) {
                outline(d, kind, floor(i), self.glow(COUNTED))?;
            }
        }
        for i in 0..shown {
            // The top of the dice below doesn't show.
            let kind = if i + 1 < shown { kind + 1 } else { kind };
            let light = if i < there as i32 { 8 } else { UNLIT };
            draw_die(&mut Dim { inner: d, light }, kind, face, floor(i))?;
        }
        let mut label = heapless::String::<4>::new();
        let _ = write!(label, "x{count}");
        let left = at.x - label.len() as i32 * CHAR.width as i32 / 2 + 1;
        let color = if over > 0 { TOO_MANY } else { WHITE };
        for (off, color) in [(1, Rgb565::BLACK), (0, color)] {
            ui::text(
                d,
                &label,
                Point::new(left, at.y + 3) + Point::new_equal(off),
                color,
            )?;
        }
        Ok(())
    }

    /// Round the tower being picked, where it can go, bobbing.
    fn draw_arrows<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let bob = (self.tick / 16 % 2) as i32;
        let at = TOWER[YOU];
        let top = (at.y - i32::from(self.pick.count - 1) * STOREY - 21).max(2);
        let arrows = [
            (Way::More, Point::new(at.x + 1, top - bob), Point::new(0, 1)),
            (
                Way::Fewer,
                Point::new(at.x + 1, at.y + 19 + bob),
                Point::new(0, -1),
            ),
            (
                Way::Lower,
                Point::new(at.x - 15 - bob, at.y - 6),
                Point::new(1, 0),
            ),
            (
                Way::Higher,
                Point::new(at.x + 16 + bob, at.y - 6),
                Point::new(-1, 0),
            ),
        ];
        for (way, tip, back) in arrows {
            if self.pick.moved(way, self.last()).is_none() {
                continue;
            }
            // A triangle, wider the farther from its tip.
            let across = Point::new(back.y.abs(), back.x.abs());
            for i in 0..3 {
                let middle = tip + back * i;
                let row = Rectangle::with_corners(middle - across * i, middle + across * i);
                d.fill_solid(&row, WHITE)?;
            }
        }
        Ok(())
    }

    /// What bubble they've over them, one of [`BUBBLES`].
    fn bubble(&self) -> Option<usize> {
        match self.phase {
            Phase::Think if self.t > THINK / 4 => Some(0),
            Phase::Pick if usize::from(self.pick.count) >= 2 * self.all() => Some(2),
            Phase::Pick if usize::from(self.pick.count) > self.all() + 1 => Some(1),
            _ => None,
        }
    }

    /// A drop running down their cheek.
    fn draw_sweat<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let t = match self.phase {
            _ if !self.sweats => return Ok(()),
            Phase::Bids(_) => i32::from(self.t).min(30),
            _ => 30,
        };
        let at = Point::new(67, 20 + t / 5);
        for (row, half) in [(0, 0), (1, 1), (2, 1), (3, 0)] {
            let row = at + Point::new(0, row);
            let area =
                Rectangle::with_corners(row - Point::new(half, 0), row + Point::new(half, 0));
            d.fill_solid(&area, SWEAT)?;
        }
        d.draw_iter([Pixel(at + Point::new(0, 1), WHITE)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shots::Screen;

    fn screen() -> Screen {
        Screen(std::vec![Rgb565::BLACK; 240 * 240])
    }

    /// Shadows are the table, darker: it's the same where they fall as
    /// where it's drawn.
    #[test]
    fn shadows_fall_on_the_table_drawn() {
        let mut d = screen();
        draw_table(&mut d, 0).unwrap();
        for p in Rectangle::new(Point::zero(), Size::new_equal(SIDE as u32)).points() {
            let drawn = d.0[(p.y * 240 + p.x) as usize];
            assert_eq!(wood(p).unwrap_or(Rgb565::BLACK), drawn, "at {p}");
        }
    }

    /// Whole games drawn, bids gone silly and all, on a screen as small as
    /// they come and on the console's.
    #[test]
    fn every_step_draws() {
        let level = DiceLevel {
            bluff: 50,
            trust: 10,
            call: 40,
            sweat: 100,
        };
        for (each, scale) in [(1, 1), (2, 2), (3, 2)] {
            let (mut rng, mut won) = (each.into(), None);
            let mut dice = Dice::new(level, (each, true), None, &mut rng);
            for t in 0..60 * 600 {
                let press = Buttons {
                    up: t % 5 == 1,
                    a: t % 40 == 0,
                    y: t % 90 == 0,
                    ..Default::default()
                };
                won = dice.update(press, &mut rng).0;
                if t % 7 == 0 {
                    dice.draw(&mut Scaled::new(&mut screen(), scale)).unwrap();
                }
                if won.is_some() {
                    break;
                }
            }
            assert!(won.is_some(), "it never ends");
        }
    }
}
