//! How skills are drawn in lists: a row each, learning bars, slots' dots.

use super::*;

/// A learning bar: light as far as learnt.
const BAR_FILL: Rgb565 = Rgb565::new(12, 50, 31);
const BAR_EMPTY: Rgb565 = Rgb565::new(1, 2, 4);
/// A skill that can be used right here.
pub const YELLOW: Rgb565 = Rgb565::new(31, 60, 8);

/// An icon in its own pixels, not shrunk: the middle 12×12 of `sheet`, at
/// `at`.
pub fn crisp<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    sheet: &Sheet,
    at: Point,
) -> Result<(), D::Error> {
    let size = sheet.size();
    let (w, h) = (size.width.min(12), size.height.min(12));
    let src = Rectangle::new(
        Point::new(
            ((size.width - w) / 2) as i32,
            ((size.height - h) / 2) as i32,
        ),
        Size::new(w, h),
    );
    let centred = Point::new(((12 - w) / 2) as i32, ((12 - h) / 2) as i32);
    sheet.draw(d, src, at + centred)
}

/// In a word, how hard a blow of `power` in a hundred of a plain attack is.
pub fn strength(power: u16) -> &'static str {
    word(power, [100, 140, 200, 300])
}

/// The same of a spell's `damage`.
pub fn force(damage: u16) -> &'static str {
    word(damage, [40, 70, 100, 140])
}

/// In words, how much `hp` is, healed: "some", to say before HP.
pub fn much(hp: u16) -> &'static str {
    match hp {
        ..15 => "a little",
        15..40 => "some",
        40..80 => "plenty of",
        80.. => "loads of",
    }
}

/// The same of `mp`, there being so much less of it.
pub fn much_mp(mp: u16) -> &'static str {
    much(mp.saturating_mul(4))
}

/// The word for `n`, each from one of `steps` on.
fn word(n: u16, steps: [u16; 4]) -> &'static str {
    let words = ["weak", "fair", "strong", "fierce", "mighty"];
    words[steps.iter().filter(|&&step| n >= step).count()]
}

/// Writes what `skill` does in battle, as strong as `power`, in a few words;
/// nothing for what isn't for one, or by whom it's done with.
pub fn does(w: &mut impl core::fmt::Write, skill: usize, power: u16) -> core::fmt::Result {
    match SKILLS[skill].kind {
        Kind::Spell(spell, _) => write!(w, "Does {} {} damage", force(power), spell.name()),
        Kind::Heal(_) => write!(w, "Heals {} HP", much(power)),
        Kind::Tech(..) if SKILLS[skill].later > 0 => {
            write!(w, "A {} hit, its turn later", strength(power))
        }
        Kind::Tech(..) => write!(w, "A {} hit", strength(power)),
        Kind::Charge { .. } => write!(w, "A {} hit, next turn", strength(power)),
        Kind::Stance(_) => write!(w, "Defends, a {} hit back", strength(power)),
        Kind::Drain(_) => write!(w, "A {} hit, as HP", strength(power)),
        Kind::Star { .. } if heals(skill) => write!(w, "Heals {} HP each", much(power)),
        Kind::Star { .. } => write!(w, "Does {} damage to each", force(power)),
        Kind::Mirror(_) => w.write_str("Sends spells back a while"),
        Kind::Sap(_) => write!(w, "Draws {} MP", much_mp(power)),
        Kind::Boost(boost) => write!(w, "{} for a while", boost.name()),
        Kind::Steal => w.write_str("Takes an item a foe has"),
        Kind::Card => w.write_str("Its card, likelier weak"),
        Kind::Call => w.write_str("A monster by its card"),
        Kind::Wake { .. } => w.write_str("Who's one of a kind"),
        Kind::Recall { .. } => w.write_str("The fallen, again"),
        Kind::Cover => w.write_str("Struck in their place"),
        Kind::Scan => w.write_str("Its HP and element"),
        Kind::Mime { .. }
        | Kind::Double { .. }
        | Kind::Gain(..)
        | Kind::Redeem { .. }
        | Kind::Reveal { .. } => Ok(()),
    }
}

/// A skill's row from `left` to `right` at `y`: the icon of its scroll,
/// its name, `color`, or grey with a bar under it while being learnt, a
/// star after it if `starred`; and on the right, `after`, like "4 MP".
pub fn draw_row<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    (skill, progress, starred): (usize, Option<Progress>, bool),
    color: Rgb565,
    (left, right, y): (i32, i32, i32),
    after: [(&str, Rgb565); 2],
) -> Result<(), D::Error> {
    crisp(d, ITEMS[scroll_of(skill)].icon, Point::new(left, y))?;
    let name = SKILLS[skill].name;
    let at = Point::new(left + 14, y + 1);
    let [(first, first_color), (last, last_color)] = after;
    let x = right - last.len() as i32 * CHAR.width as i32;
    ui::text(d, last, Point::new(x, y + 1), last_color)?;
    ui::text_right(d, first, Point::new(x - 3, y + 1), first_color)?;
    // The name in what's left, scrolling if it doesn't fit.
    let room = (x - 3 - first.len() as i32 * CHAR.width as i32 - 2 - at.x).max(0) as u32;
    let room = room.saturating_sub(if starred { STAR_WIDTH } else { 0 });
    let ticks = ui::CLOCK.load(core::sync::atomic::Ordering::Relaxed);
    let width = (name.len() as u32 * CHAR.width).min(room);
    if starred {
        let shine = if color == GREY { GREY } else { YELLOW };
        star(d, at + Point::new(width as i32 + 1, 2), shine)?;
    }
    match progress {
        Some(p) => {
            ui::marquee(d, name, at, room, ticks, GREY)?;
            bar(d, at + Point::new(0, CHAR.height as i32), width, p)
        }
        None => ui::marquee(d, name, at, room, ticks, color),
    }
}

/// A learning bar `width` wide, yellow for mastering.
pub fn bar<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    width: u32,
    p: Progress,
) -> Result<(), D::Error> {
    d.fill_solid(&Rectangle::new(at, Size::new(width, 1)), BAR_EMPTY)?;
    let lit = (width * p.ap / p.needed.max(1)).min(width);
    let color = if p.mastery { YELLOW } else { BAR_FILL };
    d.fill_solid(&Rectangle::new(at, Size::new(lit, 1)), color)
}

/// Room for a star after a name.
const STAR_WIDTH: u32 = 7;

/// A mastered skill's star, 5×6 at `at`, in `color`.
pub fn star<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    color: Rgb565,
) -> Result<(), D::Error> {
    const STAR: [&str; 6] = ["  #  ", "  #  ", "#####", " ### ", " # # ", "#   #"];
    for (y, row) in STAR.iter().enumerate() {
        for (x, _) in row.bytes().enumerate().filter(|&(_, c)| c == b'#') {
            Pixel(at + Point::new(x as i32, y as i32), color).draw(d)?;
        }
    }
    Ok(())
}

/// A weapon's `count` slots, after its name at `at`: grey rings in the
/// middle of the line, filled where `filled` says a scroll is.
pub fn dots<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    count: usize,
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let color = GREY;
    const RING: [(i32, i32); 12] = [
        (1, 0),
        (2, 0),
        (3, 0),
        (0, 1),
        (4, 1),
        (0, 2),
        (4, 2),
        (0, 3),
        (4, 3),
        (1, 4),
        (2, 4),
        (3, 4),
    ];
    for n in 0..count {
        let at = at + Point::new(n as i32 * 7, 2);
        for (x, y) in RING {
            d.fill_solid(
                &Rectangle::new(at + Point::new(x, y), Size::new(1, 1)),
                color,
            )?;
        }
        if filled(n) {
            d.fill_solid(
                &Rectangle::new(at + Point::new(1, 1), Size::new(3, 3)),
                color,
            )?;
        }
    }
    Ok(())
}

/// An empty slot, as big as an icon: a hollow ring.
pub fn ring<D: DrawTarget<Color = Rgb565>>(d: &mut D, at: Point) -> Result<(), D::Error> {
    let c = at + Point::new(5, 5);
    for (x, y) in [(-1, 3), (0, 3), (1, 3), (-2, 2), (2, 2)] {
        for (x, y) in [(x, y), (x, -y), (y, x), (-y, x)] {
            d.fill_solid(&Rectangle::new(c + Point::new(x, y), Size::new(1, 1)), GREY)?;
        }
    }
    Ok(())
}
