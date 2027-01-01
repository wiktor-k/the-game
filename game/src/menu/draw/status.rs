//! A page a party member: its header, and the Status tab.

use super::*;

/// A character: sprite, name and stats; `page` like "1/3" for which one
/// of the party it is.
/// How a tab goes through the party: down at its top, or left and right
/// in its list (`true` while the cursor is in it).
#[derive(Clone, Copy)]
pub(super) enum Paging {
    Down,
    Sideways(bool),
}

/// The top of the Status, Equip and Skills tabs: a character's sprite,
/// name and the elements they're at home in, and on the right `page`
/// (like "1/3"), always in the same place: an arrow under it, or either
/// side of it, says how to go to the others. Under the name there's room
/// for a line; the rest starts [`HEADER`] lower.
pub(super) fn draw_header<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    page: &str,
    paging: Paging,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let right = body.bottom_right().map_or(left, |p| p.x);
    let char = CHAR.width as i32;
    let sprite = CHARACTERS[usize::from(stats.character)].sprite;
    sprite.draw_tile(d, (0, 0), Point::new(left, top + 1))?;
    let side = Point::new(left + 20, top);
    ui::text(d, stats.name, side, WHITE)?;
    let mut x = side.x + (stats.name.len() as i32 + 1) * char;
    for home in skills::leaning(stats) {
        skills::crisp(d, skills::home_icon(home), Point::new(x, top - 1))?;
        x += 13;
    }
    if page.is_empty() {
        return Ok(());
    }
    // Room for an arrow on the right.
    let end = right - 5;
    ui::text_right(d, page, Point::new(end, top), GREY)?;
    let start = end - page.len() as i32 * char;
    match paging {
        Paging::Down => ui::arrow(d, Point::new((start + end) / 2, top + 13), true),
        Paging::Sideways(true) => {
            ui::left_arrow(d, Point::new(start - 5, top + 4))?;
            ui::arrow(d, Point::new(right, top + 4), false)
        }
        Paging::Sideways(false) => Ok(()),
    }
}

pub(super) fn draw_status<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    page: &str,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let line = CHAR.height as i32 + 1;
    let mut s = heapless::String::<24>::new();
    let mut text = |d: &mut D, at: Point, color, args: core::fmt::Arguments| {
        s.clear();
        let _ = s.write_fmt(args);
        ui::text(d, &s, at, color)
    };
    let right = body.bottom_right().map_or(left, |p| p.x);
    draw_header(d, body, stats, page, Paging::Down)?;
    // Two columns: HP, MP; attack, defence, speed with gear.
    let rows = [
        (
            format_args!("HP {}/{}", stats.hp, stats.most_hp()),
            Stat::Attack,
        ),
        (
            format_args!("MP {}/{}", stats.mp, stats.most_mp()),
            Stat::Defense,
        ),
        (format_args!(""), Stat::Speed),
        (format_args!(""), Stat::Luck),
    ];
    for (n, (left_column, stat)) in rows.into_iter().enumerate() {
        let y = top + (n as i32 + 2) * line;
        text(d, Point::new(left, y), WHITE, left_column)?;
        // "HP 999/999" fits on the left; two digits after the label.
        let label = Point::new(right - 6 * CHAR.width as i32, y);
        ui::text(d, stat.label(), label, WHITE)?;
        let mut value = heapless::String::<6>::new();
        let _ = write!(value, "{}", stats.get(stat));
        ui::text_right(d, &value, Point::new(right, y), WHITE)?;
    }
    // Their limit break, once it's learnt, and how full its gauge is: in a
    // rainbow once it is.
    let Some((limit, full)) = stats.limit_break().zip(stats.limit) else {
        return Ok(());
    };
    let at = Point::new(left, top + 6 * line + 4);
    let wide = Size::new((right - left) as u32, 4);
    let bar = Rectangle::new(at + Point::new(0, line), wide);
    let inside = bar.offset(-1);
    let share = inside.size.width * u32::from(full) / u32::from(crate::items::LIMIT_FULL);
    let filled = Rectangle::new(inside.top_left, Size::new(share, inside.size.height));
    d.fill_solid(&bar, Rgb565::BLACK)?;
    if stats.at_limit() {
        let mut d = ui::Rainbow::new(d, 28);
        ui::text(&mut d, limit.name, at, WHITE)?;
        return d.fill_solid(&filled, WHITE);
    }
    ui::text(d, limit.name, at, WHITE)?;
    d.fill_solid(&filled, ui::YELLOW)
}
