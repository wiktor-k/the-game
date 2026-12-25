//! How fishing is drawn: the rod, the line, the float, the bar under the
//! leader.

use super::*;

const ROD: Rgb565 = Rgb565::new(21, 27, 7);
const ROD_SHADE: Rgb565 = Rgb565::new(13, 16, 5);
const LINE: Rgb565 = Rgb565::new(28, 57, 28);
const RIPPLE: Rgb565 = Rgb565::new(26, 61, 31);
const INK: Rgb565 = Rgb565::new(2, 6, 3);
const RED: Rgb565 = Rgb565::new(28, 14, 9);
/// The float, top down: `#` ink, `r` red, `w` white.
const FLOAT: [&str; 4] = [".#.", "#r#", "#w#", ".#."];
/// Drops thrown up by a bite, around the float.
const SPLASH: [(i32, i32); 7] = [
    (-3, 0),
    (-2, -2),
    (0, -3),
    (2, -2),
    (3, 0),
    (-1, -1),
    (1, -1),
];
impl Fishing {
    /// The rod in `hero`'s hands, the line and the float, a bubble over the
    /// head while waiting or at a bite, a bar under the hero charging a
    /// cast or straining in a fight; or the catch held up. On the map.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        hero: &Actor,
    ) -> Result<(), D::Error> {
        let px = hero.px();
        let over_head =
            |size: Size| px + Point::new(8 - size.width as i32 / 2, -(size.height as i32));
        // A bar under the hero, as the party's HP bars in battle.
        let bar = |d: &mut D, filled: u32, color: Rgb565| {
            let frame = Rectangle::new(px + Point::new(1, 17), Size::new(14, 4));
            d.fill_solid(&frame, Rgb565::BLACK)?;
            let inside = Size::new(filled.min(12), 2);
            d.fill_solid(
                &Rectangle::new(frame.top_left + Point::new(1, 1), inside),
                color,
            )
        };
        let (hand, tip) = match hero.dir {
            Dir::Up => (Point::new(12, 9), Point::new(15, -5)),
            Dir::Down => (Point::new(11, 11), Point::new(14, 22)),
            Dir::Left => (Point::new(3, 10), Point::new(-9, 3)),
            Dir::Right => (Point::new(12, 10), Point::new(24, 3)),
        };
        let (hand, mut tip) = (px + hand, px + tip);
        let mut float = self.float() - Point::new(1, 2);
        let (mut sunk, mut ripple, mut bubble, mut splash) = (0, 4, None, false);
        let (mut line, mut slack) = (LINE, false);
        match self.phase {
            Phase::Caught { what, .. } => {
                let icon = match what {
                    Gain::Item(item) => assets::ITEMS[item].icon,
                    Gain::Card(_) | Gain::Cards => &assets::CARD_ICON,
                };
                return icon.draw_all(d, over_head(icon.size()) + Point::new(0, 2));
            }
            Phase::Charging(t) => {
                rod(d, hand, tip)?;
                let filled = u32::from(Self::power(t)) * 12 / u32::from(CHARGE);
                return bar(d, filled, ui::WHITE);
            }
            Phase::Flying(t) => {
                // Out from the tip in an arc.
                let (t, fly) = (i32::from(t), i32::from(FLY));
                let lift = 40 * t * (fly - t) / (fly * fly);
                float = tip + (float - tip) * t / fly - Point::new(0, lift);
                ripple = 0;
            }
            Phase::Waiting { nibble, biting, .. } => {
                bubble = Some(if biting {
                    &assets::EMOTE_BITE
                } else {
                    &assets::EMOTE_WAIT
                });
                if biting {
                    (sunk, ripple, splash) = (3, 5, true);
                } else if nibble > 0 {
                    (sunk, ripple) = ((self.tick / 3 % 2) as i32, 2);
                }
            }
            Phase::Fighting { mood, strain, .. } => {
                let thrash = mood == Mood::Thrash;
                (sunk, ripple) = match mood {
                    Mood::Thrash => (2, 5),
                    Mood::Tell => (
                        (self.tick / 8 % 2) as i32 + 1,
                        3 + (self.tick / 4 % 3) as i32,
                    ),
                    Mood::Calm => (1, 3),
                };
                if thrash {
                    let jerk = if (self.tick / 4).is_multiple_of(2) {
                        1
                    } else {
                        -1
                    };
                    float += match self.dir {
                        Dir::Up | Dir::Down => Point::new(jerk, 0),
                        Dir::Left | Dir::Right => Point::new(0, jerk),
                    };
                    splash = (self.tick / 4).is_multiple_of(2);
                }
                line = match strain {
                    s if s >= FULL * 3 / 4 => ui::RED,
                    s if s >= FULL / 2 => ui::YELLOW,
                    _ => LINE,
                };
                slack = !self.held;
                // The rod bends toward the float, reeling in.
                if !slack {
                    let d = float - tip;
                    tip += Point::new(d.x.signum(), d.y.signum());
                }
                let filled = (u32::from(strain) * 12).div_ceil(u32::from(FULL));
                let color = match strain {
                    s if s >= FULL * 3 / 4 => ui::RED,
                    s if s >= FULL / 2 => ui::YELLOW,
                    _ => ui::GREEN,
                };
                bar(d, filled, color)?;
            }
        }
        rod(d, hand, tip)?;
        let end = float + Point::new(1, sunk);
        if slack {
            sag(d, tip, end, line)?;
        } else {
            Line::new(tip, end)
                .into_styled(PrimitiveStyle::with_stroke(line, 1))
                .draw(d)?;
        }
        let water = float + Point::new(1, 3);
        if ripple > 0 {
            Ellipse::with_center(water, Size::new(2 * ripple as u32 + 1, 3))
                .into_styled(PrimitiveStyle::with_stroke(RIPPLE, 1))
                .draw(d)?;
        }
        let rows = FLOAT.iter().take(4 - sunk as usize).enumerate();
        let pixels = rows.flat_map(|(y, row)| {
            row.bytes().enumerate().filter_map(move |(x, c)| {
                let color = match c {
                    b'#' => INK,
                    b'r' => RED,
                    b'w' => ui::WHITE,
                    _ => return None,
                };
                Some(Pixel(float + Point::new(x as i32, y as i32 + sunk), color))
            })
        });
        d.draw_iter(pixels)?;
        if splash {
            let drops = SPLASH
                .iter()
                .map(|&(x, y)| Pixel(water + Point::new(x, y - 1), ui::WHITE));
            d.draw_iter(drops)?;
        }
        if let Some(bubble) = bubble {
            ui::bubble(d, bubble, px + crate::scene::CROWN)?;
        }
        Ok(())
    }
}

/// The rod, from the `hand` to its `tip`, shaded.
fn rod<D: DrawTarget<Color = Rgb565>>(d: &mut D, hand: Point, tip: Point) -> Result<(), D::Error> {
    Line::new(hand, tip)
        .into_styled(PrimitiveStyle::with_stroke(ROD, 1))
        .draw(d)?;
    let shade = Point::new(1, 0);
    Line::new(hand + shade, tip + shade)
        .into_styled(PrimitiveStyle::with_stroke(ROD_SHADE, 1))
        .draw(d)
}

/// A slack line from `a` to `b`: bowed out sideways three pixels, toward
/// the bottom of the screen where it can.
fn sag<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    a: Point,
    b: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    let span = b - a;
    let len = span.x.abs().max(span.y.abs()).max(1);
    // Across the line, down (or right) of it.
    let mut across = Point::new(-span.y, span.x);
    if across.y < 0 || (across.y == 0 && across.x < 0) {
        across = -across;
    }
    let bow = (a + b) / 2 + across * 6 / len;
    let style = PrimitiveStyle::with_stroke(color, 1);
    let mut from = a;
    for i in 1..=8 {
        let (t, u) = (i, 8 - i);
        let to = (a * (u * u) + bow * (2 * u * t) + b * (t * t)) / 64;
        Line::new(from, to).into_styled(style).draw(d)?;
        from = to;
    }
    Ok(())
}
