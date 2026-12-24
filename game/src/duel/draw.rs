//! How a game of cards is drawn, on a screen of 120 by 120: the table,
//! the hands, the score, and what the winner takes.

use super::*;
use crate::case::HELD;

/// The board: a square's size and the top left corner.
const CELL: i32 = 20;
const BOARD: Point = Point::new(20, 20);
/// Cards in the player's hand, and the backs of theirs.
const BACK: u32 = 16;

/// How far the card being played is lifted out of the hand, and its shadow.
const LIFT: i32 = 6;
const SHADOW: Rgb565 = Rgb565::new(1, 4, 6);
/// Ticks the arrow over it stays up, and down.
const BOB: u32 = 15;
/// The arrow, pointing down, from its top row: `#` ink and `o` white.
const ARROW: [&str; 5] = ["#######", "#ooooo#", ".#ooo#.", "..#o#..", "...#..."];

/// Taking a card: how light the rest is, in eighths; how long the frame
/// around the one with the cursor stays on (three of four) and off; how
/// fast the cards the player has none of twinkle.
const TAKE_LIGHT: u8 = 4;
const FRAME_BLINK: u32 = 8;
const TWINKLE: u32 = 20;
/// The twinkle, big and small (white, to show on a gold arrow): `a` its
/// tips, `g` gold, `W` white.
const STAR: [&str; 7] = [
    "...a...", "...g...", "..gWg..", "agWWWga", "..gWg..", "...g...", "...a...",
];
const STAR_SMALL: [&str; 7] = ["", "", "...W...", "..WgW..", "...W...", "", ""];
const GOLD: Rgb565 = Rgb565::new(31, 52, 8);
const STAR_EDGE: Rgb565 = Rgb565::new(31, 43, 11);

const FRAME: Rgb565 = Rgb565::new(7, 10, 3);
/// A sparkle's arms round a card that went up a level.
const SPARKLE: Rgb565 = Rgb565::new(31, 56, 8);
const MAT: Rgb565 = Rgb565::new(22, 42, 13);
const MAT_EDGE: Rgb565 = Rgb565::new(15, 26, 7);
const MAT_LINE: Rgb565 = Rgb565::new(20, 39, 11);

impl Duel {
    /// Draws it all on `d`, 120×120; `owned` are the player's cards.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        owned: &Collection,
    ) -> Result<(), D::Error> {
        let screen = Rectangle::new(Point::zero(), Size::new(120, 120));
        if self.phase == Phase::Pick {
            ui::backdrop(d, &screen)?;
            return self.draw_pick(d, owned);
        }
        // Taking a card, or losing one: all but the cards that can be
        // taken, or the one taken, dimmed.
        if matches!(self.phase, Phase::Take | Phase::Taken) {
            let light = TAKE_LIGHT;
            self.draw_table(&mut Dim {
                inner: &mut *d,
                light,
            })?;
            match (self.phase, self.result) {
                (Phase::Take, _) => self.draw_spoils(d, owned)?,
                // What a perfect game takes: blockers too, never flipped.
                (_, Outcome::WonAll | Outcome::LostAll) => {
                    for at in self.all_taken_at() {
                        self.draw_square(d, at)?;
                    }
                }
                (_, Outcome::Lost(None)) => {}
                _ => self.draw_square(d, self.square)?,
            }
        } else {
            self.draw_table(d)?;
        }
        if !self.message.is_empty() {
            let area = Rectangle::new(Point::zero(), Size::new(screen.size.width, 18));
            ui::window(d, &area)?;
            let width = (self.message.len() as u32 * CHAR.width) as i32;
            let x = (area.size.width as i32 - width) / 2;
            ui::text(d, &self.message, Point::new(x, 4), WHITE)?;
        }
        Ok(())
    }

    /// The board, the hands and the score, and while placing a card where
    /// it would go.
    fn draw_table<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        ui::backdrop(d, &Rectangle::new(Point::zero(), Size::new(120, 120)))?;
        self.draw_board(d)?;
        // Their hand on top, face down unless it's an open game, the
        // player's below.
        let n = self.theirs.len() as i32;
        let step = BACK as i32 + 2;
        let first = 60 - (n * step - 2) / 2;
        for (i, &card) in (0..).zip(&self.theirs) {
            let at = Point::new(first + i * step, 1);
            match self.rules.open {
                true => cards::draw_face(d, card, at, BACK)?,
                false => cards::draw_back(d, at, Size::new(BACK, BACK))?,
            }
        }
        // The card being played is lifted over its shadow; while choosing,
        // an arrow bobs over it: the player's turn.
        let choosing = matches!(self.phase, Phase::Choose | Phase::Place);
        for (i, &card) in self.yours.iter().enumerate() {
            let at = hand_spot(self.yours.len(), i, 102);
            if !(choosing && i == self.held) {
                cards::draw_face(d, card, at, HELD)?;
                continue;
            }
            let shadow = Rectangle::new(at + Point::new(1, 1), Size::new(HELD, HELD));
            d.fill_solid(&shadow, SHADOW)?;
            let lifted = at - Point::new(0, LIFT);
            cards::draw_face(d, card, lifted, HELD)?;
            if self.phase == Phase::Choose {
                let bob = (self.tick / BOB % 2) as i32;
                let tip = lifted + Point::new(HELD as i32 / 2, -2 - bob);
                draw_arrow(d, tip)?;
            }
        }
        // The score, cards on the board and in hand: theirs on the left.
        for (side, x, hand) in [
            (Side::Them, 3, self.theirs.len()),
            (Side::You, 104, self.yours.len()),
        ] {
            let badge = Rectangle::new(Point::new(x, 52), Size::new(13, 15));
            d.fill_solid(&badge, cards::INK)?;
            let color = if side == Side::You {
                cards::YOURS
            } else {
                cards::THEIRS
            };
            d.fill_solid(&badge.offset(-1), color)?;
            let mut s = heapless::String::<2>::new();
            let _ = write!(s, "{}", self.shown.count(side) + hand);
            let width = (s.len() as u32 * CHAR.width) as i32;
            ui::text(d, &s, Point::new(x + (13 - width + 1) / 2, 54), WHITE)?;
        }
        let blink = (self.tick / u32::from(ui::BLINK_ARROWS)).is_multiple_of(2);
        let outline = |d: &mut D, at: usize, grow: i32, color: Rgb565| {
            let area = square(at).offset(grow);
            area.into_styled(PrimitiveStyle::with_stroke(color, 1))
                .draw(d)
        };
        // The card where it would go, and what it would flip, blinking
        // between white and grey, so it always shows.
        if let (Phase::Place, Some(&card)) = (self.phase, self.yours.get(self.held)) {
            if self.board.0[self.square] == Square::Empty {
                cards::draw_face(d, card, square(self.square).top_left, CELL as u32)?;
                let mut after = self.board.clone();
                let color = if blink { WHITE } else { GREY };
                for event in after.place(card, self.square) {
                    if let Event::Flip(at) = event {
                        outline(d, at, 0, color)?;
                    }
                }
            }
            outline(d, self.square, 1, WHITE)?;
        }
        Ok(())
    }

    /// Whether the card on the board `at` would be new to the player's
    /// `owned`: none of its kind, or none at its level.
    pub(super) fn new_to(&self, owned: &Collection, at: usize) -> bool {
        let Some(p) = self.board.card(at) else {
            return false;
        };
        let theirs = |&i: &u8| owned.all[usize::from(i)].level() == p.level();
        !owned.of(usize::from(p.card)).iter().any(theirs)
    }

    /// The cards that can be taken, bright; the one with the cursor in a
    /// slowly blinking frame; those the player has none of yet, or none at
    /// that level, twinkling (see [`Duel::new_to`]);
    /// and below, where the hand was, a line about the one with the cursor.
    fn draw_spoils<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        collection: &Collection,
    ) -> Result<(), D::Error> {
        let owned = &collection.counts();
        for at in self.spoils(Side::You) {
            self.draw_square(d, at)?;
        }
        if self.tick / FRAME_BLINK % 4 != 3 {
            let frame = square(self.square).offset(1);
            frame
                .into_styled(PrimitiveStyle::with_stroke(WHITE, 1))
                .draw(d)?;
        }
        let card = |at| self.board.card(at).map(|p| usize::from(p.card));
        let twinkle = if (self.tick / TWINKLE).is_multiple_of(2) {
            &STAR
        } else {
            &STAR_SMALL
        };
        for at in self
            .spoils(Side::You)
            .filter(|&at| self.new_to(collection, at))
        {
            draw_pixels(
                d,
                square(at).top_left - Point::new(1, 1),
                twinkle,
                |c| match c {
                    b'a' => Some(STAR_EDGE),
                    b'g' => Some(GOLD),
                    b'W' => Some(WHITE),
                    _ => None,
                },
            )?;
        }
        let Some(card) = card(self.square) else {
            return Ok(());
        };
        let area = Rectangle::new(Point::new(0, 102), Size::new(120, 18));
        ui::window(d, &area)?;
        let name = CARDS[card].name;
        let mut rest = heapless::String::<16>::new();
        let _ = match owned[card] {
            0 => write!(rest, "new!"),
            n => write!(rest, "you have {n}"),
        };
        // "you" goes if it doesn't fit.
        let fits = |rest: &str| (name.len() + 2 + rest.len()) as u32 * CHAR.width <= 112;
        let rest = if fits(&rest) { &rest[..] } else { &rest[4..] };
        let width = (name.len() + 2 + rest.len()) as i32 * CHAR.width as i32;
        let at = Point::new((120 - width) / 2, area.top_left.y + 4);
        ui::text(d, name, at, WHITE)?;
        let at = at + Point::new(name.len() as i32 * CHAR.width as i32, 0);
        ui::text(d, ": ", at, WHITE)?;
        let color = if owned[card] == 0 { GOLD } else { WHITE };
        ui::text(d, rest, at + Point::new(2 * CHAR.width as i32, 0), color)
    }

    fn draw_board<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let side = SIDE as u32 * CELL as u32;
        let frame = Rectangle::new(BOARD - Point::new(2, 2), Size::new(side + 4, side + 4));
        d.fill_solid(&frame, FRAME)?;
        for at in 0..SQUARES {
            self.draw_square(d, at)?;
        }
        // Sparkles at a levelled card's corners, twinkling in turn.
        for &at in &self.sparkles {
            let area = square(at);
            let corners = [
                area.top_left,
                area.top_left + Point::new(CELL - 1, 0),
                area.top_left + Point::new(CELL - 1, CELL - 1),
                area.top_left + Point::new(0, CELL - 1),
            ];
            for (k, middle) in corners.into_iter().enumerate() {
                if (self.tick / 6 + k as u32).is_multiple_of(3) {
                    continue;
                }
                let plus = [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)];
                let color = |(x, y): (i32, i32)| match x == 0 && y == 0 {
                    true => WHITE,
                    false => SPARKLE,
                };
                d.draw_iter(plus.map(|p| Pixel(middle + Point::new(p.0, p.1), color(p))))?;
            }
        }
        Ok(())
    }

    /// A square of the board, the mat and what's on it.
    fn draw_square<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: usize,
    ) -> Result<(), D::Error> {
        let area = square(at);
        d.fill_solid(&area, MAT_EDGE)?;
        d.fill_solid(&area.offset(-1), MAT)?;
        for y in (3..CELL - 2).step_by(3) {
            let line = Size::new(CELL as u32 - 4, 1);
            d.fill_solid(
                &Rectangle::new(area.top_left + Point::new(2, y), line),
                MAT_LINE,
            )?;
        }
        match self.shown.0[at] {
            Square::Empty => Ok(()),
            Square::Rock => ROCK.draw_all(d, area.top_left + Point::new(2, 2)),
            Square::Card(card) => cards::draw_face(d, card, area.top_left, CELL as u32),
        }
    }

    /// Picking a hand: the Cards' grid, the cards left of each, and
    /// the hand so far below.
    fn draw_pick<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        collection: &Collection,
    ) -> Result<(), D::Error> {
        let owned = &collection.counts();
        let area = Rectangle::new(Point::zero(), Size::new(120, 101));
        ui::window(d, &area)?;
        let (left, right, top) = (6, 114, 4);
        ui::text(d, "Your hand", Point::new(left, top), WHITE)?;
        let mut s = heapless::String::<4>::new();
        let _ = write!(s, "{}/{HAND}", self.yours.len());
        ui::text_right(d, &s, Point::new(right, top), GREY)?;
        divider(d, &area, top + 11)?;
        let mut counts = [0; crate::assets::CARD_COUNT];
        for (card, count) in counts.iter_mut().enumerate() {
            *count = self.left(collection, card);
        }
        // Each kind's best not in the hand yet; the text goes clear of the
        // more triangle on the grid's bottom.
        let best = |card: usize| self.best_left(collection, card);
        let bottom = self.grid.draw(
            d,
            &area,
            (top + 14, top + 11),
            collection,
            &counts,
            best,
            |_| None,
        )? + 4;
        let card = self.grid.cursor;
        let enough = owned.iter().map(|&n| usize::from(n)).sum::<usize>() >= HAND;
        if !enough {
            ui::text(d, "Too few cards", Point::new(left, bottom), GREY)?;
        } else {
            case::draw_name(
                d,
                card,
                owned[card] > 0,
                counts[card],
                (left, right, bottom),
            )?;
        }
        for i in 0..HAND {
            let at = hand_spot(HAND, i, 102);
            match self.yours.get(i) {
                Some(&card) => cards::draw_face(d, card, at, HELD)?,
                None => {
                    let dots = Rectangle::new(at, Size::new(HELD, HELD))
                        .points()
                        .filter(|p| {
                            let edge = p.x == at.x
                                || p.y == at.y
                                || p.x == at.x + HELD as i32 - 1
                                || p.y == at.y + HELD as i32 - 1;
                            edge && (p.x + p.y) % 2 == 0
                        });
                    d.draw_iter(dots.map(|p| Pixel(p, GREY)))?;
                }
            }
        }
        if let Some((card, at)) = self.which {
            self.draw_which(d, collection, card, at)?;
        }
        // Over the grid, clear of the hand.
        if let Some((ask, yes)) = self.asking {
            let question = match ask {
                Ask::Play => "Play these?",
                Ask::Quit => "Quit?",
            };
            ui::question(d, question, area.center(), yes)?;
        }
        Ok(())
    }
}

impl Duel {
    /// Which of a kind to play: those left, see [`case::draw_copies`].
    fn draw_which<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        owned: &Collection,
        card: usize,
        at: usize,
    ) -> Result<(), D::Error> {
        case::draw_copies(d, owned, card, &self.unused(owned, card), at)
    }
}

/// The arrow over the card being played, its tip at `tip`.
fn draw_arrow<D: DrawTarget<Color = Rgb565>>(d: &mut D, tip: Point) -> Result<(), D::Error> {
    let top_left = tip - Point::new(3, ARROW.len() as i32 - 1);
    draw_pixels(d, top_left, &ARROW, |c| match c {
        b'#' => Some(cards::INK),
        b'o' => Some(WHITE),
        _ => None,
    })
}

/// A little picture from rows of letters, from `top_left`; `color` says
/// what each letter is, `None` for nothing.
fn draw_pixels<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    top_left: Point,
    rows: &[&str],
    color: impl Fn(u8) -> Option<Rgb565>,
) -> Result<(), D::Error> {
    let pixels = rows.iter().enumerate().flat_map(|(y, row)| {
        let color = &color;
        row.bytes().enumerate().filter_map(move |(x, c)| {
            Some(Pixel(top_left + Point::new(x as i32, y as i32), color(c)?))
        })
    });
    d.draw_iter(pixels)
}

/// Square `at` of the board on the screen.
fn square(at: usize) -> Rectangle {
    let (x, y) = ((at % SIDE) as i32, (at / SIDE) as i32);
    Rectangle::new(
        BOARD + Point::new(x, y) * CELL,
        Size::new(CELL as u32, CELL as u32),
    )
}

/// Where card `i` of a hand of `n` goes, side by side in the middle, its
/// top at `y`.
fn hand_spot(n: usize, i: usize, y: i32) -> Point {
    let step = HELD as i32 + 1;
    let first = 60 - (n as i32 * step - 1) / 2;
    Point::new(first + i as i32 * step, y)
}
