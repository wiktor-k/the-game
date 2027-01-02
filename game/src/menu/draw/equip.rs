//! The Equip tab: what each wears, and the pickers of gear and scrolls.

use super::*;
use crate::assets::BOARD_ICON;

/// The Equip tab for a character: name, `page` (like "1/3"), sprite, then
/// each piece of gear and the scrolls in the weapon on lines under it, as
/// in the Skills tab; scrolling from the row first shown, kept in
/// `rows.1`, so the cursor on `rows.0` shows.
pub(super) fn draw_equip<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    stats: &Stats,
    (cursor, first, has_runes): (Option<usize>, &Cell<usize>, bool),
    page: &str,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    draw_header(d, body, stats, page, Paging::Sideways(cursor.is_some()))?;
    let rows = equip_rows(stats, has_runes);
    let list_top = top + HEADER;
    let visible = ((bottom + 1 - list_top) / (ROW + 1)).max(1) as usize;
    // As before, moved only as far as the cursor needs.
    let mut shown = first.get().min(rows.len().saturating_sub(visible));
    if let Some(cursor) = cursor {
        shown = shown.min(cursor).max((cursor + 1).saturating_sub(visible));
    }
    first.set(shown);
    let line = left + 5;
    for (n, &row) in rows.iter().enumerate().skip(shown).take(visible) {
        let y = list_top + (n - shown) as i32 * (ROW + 1);
        // The line from the piece above ends here.
        let last = (rows.get(n + 1)).is_none_or(|next| matches!(next, EquipRow::Gear(_)));
        let x = match row {
            EquipRow::Gear(slot) => {
                let kind = SLOTS[slot];
                match stats.worn(kind) {
                    // Its slots' dots, filled as they are; grey, cursed,
                    // as it won't come off.
                    Some(item) => {
                        skills::crisp(d, ITEMS[item].icon, Point::new(left, y))?;
                        let color = if items::cursed(item) { GREY } else { WHITE };
                        let filled = |n: usize| match kind {
                            Slot::Weapon => stats.scrolls[n].is_some(),
                            _ => stats.charm.is_some() || stats.piece(kind).is_some(),
                        };
                        draw_name(d, item, Point::new(left + 14, y + 1), color, filled)?;
                    }
                    None => ui::text(d, kind.name(), Point::new(left + 14, y + 1), GREY)?,
                }
                left
            }
            // Burned into an accessory: grey, as in a weapon.
            EquipRow::Burned(slot, n) => {
                let burned = stats.worn(SLOTS[slot]).map_or(&[][..], |i| ITEMS[i].burned);
                let x = branch(d, line, y, last)?;
                if let Some(&scroll) = burned.get(n) {
                    let scroll = &ITEMS[usize::from(scroll)];
                    skills::crisp(d, scroll.icon, Point::new(x, y))?;
                    ui::text(d, scroll.name, Point::new(x + 14, y + 1), GREY)?;
                }
                x
            }
            EquipRow::Board(slot) => {
                let x = branch(d, line, y, last)?;
                skills::crisp(d, &BOARD_ICON, Point::new(x, y))?;
                let what = match stats.lays(SLOTS[slot]) {
                    true => "Edit board",
                    false => "View board",
                };
                ui::text(d, what, Point::new(x + 14, y + 1), WHITE)?;
                x
            }
            EquipRow::Runes(slot) => {
                let x = branch(d, line, y, last)?;
                let at = Point::new(x + 14, y + 1);
                match stats.piece(SLOTS[slot]) {
                    Some(laid) => {
                        let (icon, name) = laid.shown(SLOTS[slot]);
                        skills::crisp(d, icon, Point::new(x, y))?;
                        // Grey, if it doesn't do anything.
                        let color = if laid.worn().is_some() { WHITE } else { GREY };
                        ui::text(d, &name, at, color)?;
                    }
                    None => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", at, GREY)?;
                    }
                }
                x
            }
            // The charm's, purifying: a bar draining as it goes.
            EquipRow::Charm => {
                let x = branch(d, line, y, last)?;
                match (stats.purifying(), stats.charm) {
                    (Some((scroll, left)), _) => {
                        skills::crisp(d, ITEMS[scroll].icon, Point::new(x, y))?;
                        let at = Point::new(x + 14, y + 1);
                        ui::text(d, ITEMS[scroll].name, at, WHITE)?;
                        let width = ITEMS[scroll].name.len() as u32 * CHAR.width;
                        let under = at + Point::new(0, CHAR.height as i32);
                        skills::bar(d, under, width, left)?;
                    }
                    // Bait.
                    (None, Some(charm)) => {
                        let scroll = &ITEMS[usize::from(charm.scroll)];
                        skills::crisp(d, scroll.icon, Point::new(x, y))?;
                        ui::text(d, scroll.name, Point::new(x + 14, y + 1), WHITE)?;
                    }
                    (None, None) => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", Point::new(x + 14, y + 1), GREY)?;
                    }
                }
                x
            }
            EquipRow::Scroll(slot) => {
                let x = branch(d, line, y, last)?;
                match stats.shown(slot) {
                    Some((icon, name)) => {
                        skills::crisp(d, icon, Point::new(x, y))?;
                        // A spell they know already: mastering it, or
                        // doing nothing. A stuck one, coming loose.
                        let learning = stats.learning(slot).or(stats.mastering(slot));
                        let learning = learning.or(stats.sticking(slot));
                        // Or runes that do something by themselves, or an Empty
                        // Scroll waiting.
                        let does = stats.laid(slot).is_some_and(|laid| laid.skill().is_none())
                            || stats.waiting(Slot::Weapon, slot);
                        let color = if does || learning.is_some() {
                            WHITE
                        } else {
                            GREY
                        };
                        let at = Point::new(x + 14, y + 1);
                        ui::text(d, &name, at, color)?;
                        if let Some((_, progress)) = learning {
                            let width = name.len() as u32 * CHAR.width;
                            let under = at + Point::new(0, CHAR.height as i32);
                            skills::bar(d, under, width, progress)?;
                        }
                    }
                    None => {
                        skills::ring(d, Point::new(x, y))?;
                        ui::text(d, "Empty", Point::new(x + 14, y + 1), GREY)?;
                    }
                }
                x
            }
        };
        if cursor == Some(n) {
            ui::cursor(d, Point::new(x - 2, y + 6), false)?;
        }
    }
    let height = visible as u32 * (ROW as u32 + 1);
    ui::scrollbar(d, right + 3, list_top, height, (shown, visible, rows.len()))?;
    Ok(())
}

/// On a line from the icon of the piece above, at `line`, for a row at
/// `y`: ├ to the next one, └ for the `last`. Where the row's icon goes.
pub(super) fn branch<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    line: i32,
    y: i32,
    last: bool,
) -> Result<i32, D::Error> {
    let middle = y + 6;
    let end = if last { middle } else { y + ROW + 1 };
    let down = Rectangle::with_corners(Point::new(line, y - 1), Point::new(line, end));
    d.fill_solid(&down, GREY)?;
    let across = Rectangle::with_corners(Point::new(line, middle), Point::new(line + 5, middle));
    d.fill_solid(&across, GREY)?;
    Ok(line + 8)
}

/// The window over the status screen listing what can go in `slot`:
/// Remove, then the pieces in the bag that fit, the cursor on `pick`, and
/// at the bottom, as in the item list, the piece's description and under
/// it what it would do, e.g. "ATK: 12 → 17".
pub(super) fn draw_gear<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    menu: &Rectangle,
    (inventory, stats): (&[u8], &Stats),
    (slot, pick): (Slot, usize),
    ticks: u32,
) -> Result<(), D::Error> {
    let line = CHAR.height as i32;
    let header = line + 6;
    // What the choice would do: the piece's stat, or the worn one's; and
    // if what comes off raised another stat, that too, with its icon.
    let picked = pick
        .checked_sub(1)
        .and_then(|n| fitting(inventory, slot, stats).nth(n));
    let change = match picked {
        Some(item) => stats.effect_of(item),
        None => stats.worn(slot).and_then(|item| {
            let Effect::Equip(_, stat, _) = ITEMS[item].effect else {
                return None;
            };
            let mut bare = *stats;
            bare.gear[slot as usize] = None;
            Some((stat.label(), stats.get(stat), bare.get(stat)))
        }),
    };
    // Then each other stat it changes, with the piece's icon it comes from.
    let others = stats.side_effects(slot, picked);
    // Under them, the piece's description.
    let footer = line + 6 + others.len() as i32 * EXTRA + if others.is_empty() { 0 } else { 2 };
    let footer = footer + line + 3;
    let entries = 1 + fitting(inventory, slot, stats).count();
    let area = picker(menu);
    let room = area.size.height as i32 - header - footer - 4;
    let visible = (room / ROW).max(1) as usize;
    ui::window(d, &area)?;
    let left = area.top_left.x + 9;
    let right = area.top_left.x + area.size.width as i32 - 5;
    let top = area.top_left.y + 4;
    ui::text(d, slot.name(), Point::new(left - 1, top), WHITE)?;
    divider(d, &area, top + line + 1)?;

    let first = (pick + 1).saturating_sub(visible);
    let rows = core::iter::once(None).chain(fitting(inventory, slot, stats).map(Some));
    for (i, item) in rows.enumerate().skip(first).take(visible) {
        let y = top + header + (i - first) as i32 * ROW;
        match item {
            None => ui::text(d, "Remove", Point::new(left + 13, y), GREY)?,
            Some(item) => {
                draw_icon(d, item, Point::new(left - 7, y), ROW, ICON)?;
                draw_name(d, item, Point::new(left + 13, y), WHITE, |_| false)?;
            }
        }
        if i == pick {
            ui::cursor(d, Point::new(left - 5, y + 4), false)?;
        }
    }

    let bottom = top + header + visible as i32 * ROW + 2;
    divider(d, &area, bottom)?;
    let middle = (left + right) / 2;
    if first > 0 {
        ui::more(d, Point::new(middle, top + line + 1), true)?;
    }
    if first + visible < entries {
        ui::more(d, Point::new(middle, bottom), false)?;
    }
    let list_top = top + header;
    let height = (bottom - 2 - list_top) as u32;
    ui::scrollbar(d, right + 2, list_top, height, (first, visible, entries))?;
    let at = Point::new(left - 1, bottom + 3);
    if let Some(item) = picked {
        let width = (right - left + 2) as u32;
        let text = ITEMS[item].description;
        ui::marquee(d, text, at, width, ticks, WHITE)?;
    }
    let at = at + Point::new(0, line + 1);
    let room = |at: Point| (at, (right - at.x) as u32);
    if let Some((label, now, after)) = change {
        ui::change(d, room(at), label, now, After::Is(after))?;
    } else if let Some((label, now)) = picked.and_then(|item| stats.unsure_of(item)) {
        ui::change(d, room(at), label, now, After::Unknown)?;
    } else if let Some(item) = picked {
        let mut effect = heapless::String::<EFFECT>::new();
        ITEMS[item].write_effect(&mut effect);
        ui::text(d, &effect, at, GREY)?;
    }
    // Each with the icon of the piece it comes from.
    for (n, &(piece, label, now, after)) in others.iter().enumerate() {
        let y = at.y + line + 1 + n as i32 * EXTRA;
        draw_icon(d, piece, Point::new(left - 7, y), line, ICON)?;
        let at = room(Point::new(left + 13, y));
        ui::change(d, at, label, now, After::Is(after))?;
    }
    Ok(())
}

/// What else gear `item` would change for `stats`, see
/// [`Stats::side_effects`]; nothing for what isn't gear.
pub(super) fn others(
    stats: &Stats,
    item: usize,
) -> heapless::Vec<(usize, &'static str, u16, u16), 2> {
    match ITEMS[item].effect {
        Effect::Equip(slot, ..) => stats.side_effects(slot, Some(item)),
        _ => heapless::Vec::new(),
    }
}

/// The window over the Skills tab listing what can go in weapon slot
/// `slot`: Remove, then the scrolls in the bag, the cursor on `pick`; and
/// at the bottom the skill it teaches.
pub(super) fn draw_scrolls<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    menu: &Rectangle,
    (inventory, stats): (&[u8], &Stats),
    (slot, pick): (usize, usize),
    ticks: u32,
) -> Result<(), D::Error> {
    let line = CHAR.height as i32;
    let header = line + 6;
    let footer = ROW + 6;
    let entries = 1 + scrolls(inventory, slot).count();
    let area = picker(menu);
    let room = area.size.height as i32 - header - footer - 4;
    let visible = (room / ROW).max(1) as usize;
    ui::window(d, &area)?;
    let left = area.top_left.x + 9;
    let right = area.top_left.x + area.size.width as i32 - 5;
    let top = area.top_left.y + 4;
    let mut s = heapless::String::<16>::new();
    let _ = match stats.worn(Slot::Accessory).filter(|_| slot >= CHARM) {
        Some(charm) => s.push_str(ITEMS[charm].name).map_err(|_| core::fmt::Error),
        None => write!(s, "Weapon slot #{}", slot + 1),
    };
    ui::text(d, &s, Point::new(left - 1, top), WHITE)?;
    divider(d, &area, top + line + 1)?;

    let first = (pick + 1).saturating_sub(visible);
    let rows = core::iter::once(None).chain(scrolls(inventory, slot).map(Some));
    let takes = |item| slot >= CHARM || stats.takes(item);
    for (i, item) in rows.enumerate().skip(first).take(visible) {
        let y = top + header + (i - first) as i32 * ROW;
        match item {
            None => ui::text(d, "Remove", Point::new(left + 13, y), GREY)?,
            // Grey where it can't go.
            Some(item) => {
                let color = if takes(item) { WHITE } else { GREY };
                skills::crisp(d, ITEMS[item].icon, Point::new(left - 1, y - 1))?;
                let s = ui::count(inventory[item]);
                ui::text_right(d, &s, Point::new(right, y), color)?;
                // A long name scrolls, at the cursor, before its count.
                let room = right - (s.len() as i32 + 1) * CHAR.width as i32 - (left + 13);
                let shown = if i == pick { ticks } else { 0 };
                let at = Point::new(left + 13, y);
                ui::marquee(d, ITEMS[item].name, at, room.max(0) as u32, shown, color)?;
            }
        }
        if i == pick {
            ui::cursor(d, Point::new(left - 5, y + 4), false)?;
        }
    }
    let bottom = top + header + visible as i32 * ROW + 2;
    divider(d, &area, bottom)?;
    let middle = (left + right) / 2;
    if first > 0 {
        ui::more(d, Point::new(middle, top + line + 1), true)?;
    }
    if first + visible < entries {
        ui::more(d, Point::new(middle, bottom), false)?;
    }
    let list_top = top + header;
    let height = (bottom - 2 - list_top) as u32;
    ui::scrollbar(d, right + 2, list_top, height, (first, visible, entries))?;

    // What the scroll teaches, as in the list; a spell they know, grey,
    // or to master.
    let picked = pick
        .checked_sub(1)
        .and_then(|n| scrolls(inventory, slot).nth(n));
    // One that can't go there: why.
    let weapons = picked.filter(|_| slot < CHARM);
    let at = Point::new(left - 1, bottom + 4);
    let width = (right - left + 1) as u32;
    if let Some(why) = weapons.and_then(|item| stats.keeps_out(item)) {
        return ui::marquee(d, &why, at, width, ticks, GREY);
    }
    // The Empty Scroll teaches nothing yet: what it does.
    if let Some(item) = weapons.filter(|&item| ITEMS[item].empty) {
        let mut does = heapless::String::<EFFECT>::new();
        ITEMS[item].write_effect(&mut does);
        return ui::marquee(d, &does, at, width, ticks, WHITE);
    }
    let Some(skill) = picked.and_then(skills::taught) else {
        return Ok(());
    };
    s.clear();
    let (after, color) = match skills::def(skill).kind {
        _ if skills::def(skill).master.is_some()
            && skills::def(skill).cast()
            && stats.learnt[skill] == 1 =>
        {
            ([("", GREY), ("Master", skills::YELLOW)], WHITE)
        }
        _ if skills::def(skill).cast() && stats.learnt[skill] > 0 => {
            ([("", GREY), ("Known", GREY)], GREY)
        }
        Kind::Gain(growth, gain) => {
            let _ = write!(s, "+{gain}");
            ([(growth.short(), GREY), (s.as_str(), WHITE)], WHITE)
        }
        _ => {
            let (number, unit) = skills::Price::Mp(skills::def(skill).mp).shown();
            let _ = s.push_str(&number);
            ([(s.as_str(), WHITE), (unit, GREY)], WHITE)
        }
    };
    skills::draw_row(
        d,
        (skill, None, stats.starred(skill)),
        color,
        (left - 1, right, bottom + 3),
        after,
    )
}

/// Before changing the piece of `stats` in `slot` with scrolls being
/// learnt or purified in it: those scrolls, with how far along, and
/// whether to go on.
pub(super) fn draw_gear_warning<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    stats: &Stats,
    slot: Slot,
    yes: bool,
) -> Result<(), D::Error> {
    let lines = ["Scrolls will lose", "their progress:"];
    let rows = stats.at_stake(slot).count() as i32;
    let choices = ["Continue", "Cancel"];
    let mut at = ui::ask(d, &lines, rows * (ROW + 1) + 2, choices, area.center(), yes)?;
    at.y += 1;
    for ((icon, name), progress) in stats.at_stake(slot) {
        skills::crisp(d, icon, at)?;
        let text_at = at + Point::new(14, 0);
        ui::text(d, &name, text_at, WHITE)?;
        let width = name.len() as u32 * CHAR.width;
        skills::bar(
            d,
            text_at + Point::new(0, CHAR.height as i32),
            width,
            progress,
        )?;
        at.y += ROW + 1;
    }
    Ok(())
}
