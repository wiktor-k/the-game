//! The Skills tab, a skill in detail, and who casts what on the map.

use super::*;
use crate::skills::Price;
use defs::Duet;

/// The spells to cast, in `body`: for each one in the party who knows any,
/// a line with their name, dots, and their MP; their spells under it as in
/// battle, but for what `need` has free, grey where they do nothing or
/// there isn't the MP. The cursor on spell `cursor`, scrolled to show it; what fits of
/// the next row, faded.
pub(super) fn draw_casts<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    party: &[Stats],
    (castable, sneak, need): (impl Fn(&Stats, usize) -> bool, bool, Need),
    cursor: usize,
) -> Result<(), D::Error> {
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    let line = CHAR.height as i32 + 2;
    let casts = casts(party, sneak);
    // Each row's top from the list's, a character's line before their
    // first spell, a gap before the next character's.
    let mut ys: heapless::Vec<(i32, Option<usize>), { MAX_PARTY * (SKILL_COUNT + 1) }> =
        heapless::Vec::new();
    let mut y = 0;
    for (i, &(m, _)) in casts.iter().enumerate() {
        if i == 0 || casts[i - 1].0 != m {
            if i > 0 {
                y += 3;
            }
            let _ = ys.push((y, None));
            y += line;
        }
        let _ = ys.push((y, Some(i)));
        y += ROW + 1;
    }
    let height = y;
    // Scrolled so the cursor's row shows, and its character's line if it
    // can.
    let room = bottom + 1 - top;
    let at = ys.iter().position(|&(_, n)| n == Some(cursor)).unwrap_or(0);
    let row_bottom = ys.get(at).map_or(0, |&(y, _)| y + ROW);
    let mut scroll = (row_bottom - room).max(0);
    if let Some(&(y, None)) = at.checked_sub(1).and_then(|h| ys.get(h)) {
        scroll = scroll.min(y);
    }
    let clip = Rectangle::with_corners(Point::new(left - 4, top), Point::new(right + 4, bottom));
    let mut header = None;
    for &(y, row) in &ys {
        let y = top + y - scroll;
        let faded = y + ROW > bottom + 1;
        let mut d = Dim {
            inner: &mut d.clipped(&clip),
            light: if faded { 4 } else { 8 },
        };
        match row {
            None => header = Some(y),
            Some(n) => {
                let (m, skill) = casts[n];
                let stats = &party[m];
                // Their line, once.
                if let Some(y) = header.take() {
                    draw_caster(&mut d, stats, (left, right, y))?;
                }
                let price = match need.free(skill) {
                    true => Price::Mp(0),
                    false => stats.price(skill, None),
                };
                let (number, unit) = price.shown();
                let color = if castable(stats, skill) { WHITE } else { GREY };
                let after = [(number.as_str(), color), (unit, GREY)];
                let row = (skill, None, stats.starred(skill));
                skills::draw_row(&mut d, row, color, (left + 6, right, y), after)?;
                if n == cursor {
                    ui::cursor(&mut d, Point::new(left + 4, y + 6), false)?;
                }
            }
        }
    }
    let shown = (room.max(0) as usize).min(height.max(1) as usize);
    let total = height.max(1) as usize;
    ui::scrollbar(
        d,
        right + 3,
        top,
        room.max(0) as u32,
        (scroll.max(0) as usize, shown, total),
    )
}

/// A caster's line: their name, a dotted line, and the MP they have.
pub(super) fn draw_caster<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    stats: &Stats,
    (left, right, y): (i32, i32, i32),
) -> Result<(), D::Error> {
    let char = CHAR.width as i32;
    ui::text(d, stats.name, Point::new(left, y), WHITE)?;
    let label = right - 2 * char;
    ui::text(d, "MP", Point::new(label, y), GREY)?;
    let mut s = heapless::String::<8>::new();
    let _ = write!(s, "{}", stats.mp);
    ui::text_right(d, &s, Point::new(label - 3, y), WHITE)?;
    let from = left + (stats.name.len() as i32 + 1) * char;
    let to = label - 3 - (s.len() as i32 + 1) * char;
    for x in (from..=to).step_by(2) {
        d.fill_solid(&Rectangle::new(Point::new(x, y + 4), Size::new(1, 1)), GREY)?;
    }
    Ok(())
}

/// Item `item`'s name at `at`, `color`, and if it's a weapon with slots,
/// them after it, filled where `filled` says.
pub(super) fn draw_name<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    item: usize,
    at: Point,
    color: Rgb565,
    filled: impl Fn(usize) -> bool,
) -> Result<(), D::Error> {
    let def = &ITEMS[item];
    ui::text(d, def.name, at, color)?;
    let after = at + Point::new(def.name.len() as i32 * CHAR.width as i32 + 3, 0);
    // A burned-in scroll's always filled.
    let burned = def.burned.len();
    skills::dots(d, after, usize::from(def.slots), |n| {
        n < burned || filled(n)
    })
}

/// The Skills tab for party member `m`: the [`draw_header`], their MP
/// under the name; then their spells and the doubles they'd do with each of
/// the others, the cursor on `row` (not counting sections).
pub(super) fn draw_skills<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    body: &Rectangle,
    party: &[Stats],
    m: usize,
    row: Option<usize>,
    page: &str,
) -> Result<(), D::Error> {
    let Some(stats) = party.get(m) else {
        return Ok(());
    };
    let (left, top) = (body.top_left.x, body.top_left.y);
    let (right, bottom) = body.bottom_right().map_or((left, top), |p| (p.x, p.y));
    let char = CHAR.width as i32;
    draw_header(d, body, stats, page, Paging::Sideways(row.is_some()))?;
    let mut s = heapless::String::<12>::new();
    let at = Point::new(left + 20, top + 10);
    ui::text(d, "MP", at, GREY)?;
    let _ = write!(s, "{}/{}", stats.mp, stats.most_mp());
    ui::text(d, &s, at + Point::new(3 * char, 0), WHITE)?;

    let lines = skill_lines(party, m);
    let list_top = top + HEADER;
    let room = bottom + 1 - list_top;
    // The line with the cursor, and as many before it as fit with it.
    let at = row.and_then(|row| {
        let mut rows = lines.iter().enumerate().filter(|(_, l)| l.row());
        rows.nth(row).map(|(n, _)| n)
    });
    let mut first = 0;
    if let Some(at) = at {
        first = at;
        let mut used = lines[at].height();
        while first > 0 && used + lines[first - 1].height() <= room {
            first -= 1;
            used += lines[first].height();
        }
    }
    let mut y = list_top;
    let mut shown = 0;
    for (n, &line) in lines.iter().enumerate().skip(first) {
        if y + line.height() > bottom + 1 {
            break;
        }
        s.clear();
        match line {
            SkillLine::Spell(skill, progress) => {
                let price = stats.price(skill, progress);
                let (number, unit) = price.shown();
                // Grey without the MP (or HP) for it.
                let short = !stats.affords(price);
                let after = [
                    (number.as_str(), if short { GREY } else { WHITE }),
                    (unit, GREY),
                ];
                let color = match () {
                    _ if short => GREY,
                    _ if usable_here(stats, skill, progress) => YELLOW,
                    _ => WHITE,
                };
                let row = (skill, progress, stats.starred(skill));
                skills::draw_row(d, row, color, (left + 6, right, y), after)?;
            }
            // "with Rin", dotted out to the right.
            SkillLine::With(partner) => {
                let _ = write!(s, "with {}", party[partner].name);
                ui::text(d, &s, Point::new(left, y + 1), GREY)?;
                let from = left + (s.len() as i32 + 1) * char;
                for x in (from..=right).step_by(2) {
                    d.fill_solid(&Rectangle::new(Point::new(x, y + 6), Size::new(1, 1)), GREY)?;
                }
            }
            // Both their MP, grey if either is short.
            SkillLine::Double(double, with) => {
                let Some((own, partner, theirs)) = skills::shares(party, m, double, Some(with))
                else {
                    continue;
                };
                let _ = write!(s, "{own}+{theirs}");
                let short = !stats.affords(own) || !party[partner].affords(theirs);
                let color = if short { GREY } else { WHITE };
                let after = [(s.as_str(), color), ("MP", GREY)];
                skills::draw_row(d, (double, None, false), color, (left + 6, right, y), after)?;
            }
        }
        if at == Some(n) {
            ui::cursor(d, Point::new(left + 4, y + 6), false)?;
        }
        y += line.height();
        shown += 1;
    }
    let height = (bottom - list_top) as u32;
    ui::scrollbar(d, right + 3, list_top, height, (first, shown, lines.len()))
}

/// All about a scroll for what it does to whoever wears it, dark, bad or
/// an accessory's, in a window over `area` as [`draw_skill_details`] has it: its icon and name, its
/// description, what it does to whoever wears it, and where a skill's says
/// how far it's learnt, "Cursed", or what it purifies into. In a charm, the
/// AP `to_go` to purify it, a bar draining as it goes; stuck in a weapon, to
/// unlearn it.
pub(super) fn draw_worn_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    scroll: usize,
    (to_go, in_charm): (Option<Progress>, bool),
) -> Result<(), D::Error> {
    let def = &ITEMS[scroll];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let mut effect = heapless::String::<32>::new();
    match def.gives() {
        true => _ = def.write_passive(&mut effect),
        false => def.write_effect(&mut effect),
    }
    let mut status = heapless::String::<32>::new();
    let color = match def.purifies {
        Some(clean) => {
            let verb = if in_charm { "Purifying" } else { "Purifies" };
            let _ = write!(status, "{verb} into {}", ITEMS[usize::from(clean)].name);
            WHITE
        }
        None if def.curse.is_some() => {
            let _ = status.push_str("Cursed");
            ui::VIOLET
        }
        None => {
            let _ = status.push_str("Burned in");
            WHITE
        }
    };
    let stuck = (to_go.is_some() && !in_charm).then_some(("Unlearning", WHITE));
    let lines = || {
        let about = dialogue::lines(def.description, columns).map(|t| (t, WHITE));
        let effect = dialogue::lines(&effect, columns).map(|t| (t, GREY));
        let status = dialogue::lines(&status, columns).map(move |t| (t, color));
        about.chain(effect).chain(status).chain(stuck)
    };
    let rows = lines().count() + usize::from(to_go.is_some());
    let height = 5 + ROW + 4 + rows as i32 * line + 3;
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    skills::crisp(d, def.icon, Point::new(left, y))?;
    ui::text(d, def.name, Point::new(left + 14, y + 1), WHITE)?;
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    for (text, color) in lines() {
        ui::text(d, text, Point::new(left, y), color)?;
        y += line;
    }
    // The AP left, counting down, beside the bar.
    if let Some(p) = to_go {
        let mut numbers = heapless::String::<16>::new();
        let _ = write!(numbers, "{} AP", p.ap);
        ui::text_right(d, &numbers, Point::new(right, y), WHITE)?;
        let width = (right - left - numbers.len() as i32 * CHAR.width as i32 - 4).max(0);
        skills::bar(
            d,
            Point::new(left, y + CHAR.height as i32 / 2),
            width as u32,
            p,
        )?;
    }
    Ok(())
}

/// A line of [`draw_skill_details`]: text, a learning or mastering bar, a
/// divider, or a double and whom it's done with.
pub(super) enum Detail<'a> {
    Text(&'a str, Rgb565),
    Bar(Progress),
    Divider,
    Double(usize, usize),
}

/// All about what party member `member`'s Skills or Equip tab `shown`, in
/// a window over `area`: a scroll in a slot, a skill they can cast, a
/// double, or a scroll lent by what they wear ("DEF +6", where a slot's
/// says "Learn DEF +6"). Its
/// icon, name and MP; the description; what it does for them, by their
/// affinity, and its rank; how far it's learnt or mastered, in numbers;
/// and the doubles they can do with it in this party, whatever the MP.
/// What mastering it brings stays a surprise. What's under the name
/// scrolls from line `scroll.0`, and sets `scroll.1` to the furthest it
/// can.
pub(super) fn draw_skill_details<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    area: &Rectangle,
    party: &[Stats],
    (member, shown): (usize, About),
    scroll: (usize, &Cell<usize>),
) -> Result<(), D::Error> {
    let Some(stats) = party.get(member) else {
        return Ok(());
    };
    let (skill, progress, with) = match shown {
        About::Slot(n) if let Some((scroll, left)) = stats.sticking(n) => {
            return draw_worn_details(d, area, scroll, (Some(left), false));
        }
        About::Slot(n) => {
            let Some(skill) = stats.scrolls[n].and_then(|s| skills::taught(usize::from(s.scroll)))
            else {
                return Ok(());
            };
            (skill, stats.learning(n).or(stats.mastering(n)), None)
        }
        // A skill: being learnt, or mastered by a scroll in a slot.
        About::Spell(n) => match stats.spells().get(n) {
            Some(&(skill, progress)) => {
                let mastering = (0..stats.slots())
                    .find_map(|n| stats.mastering(n).filter(|&(s, _)| s == skill));
                (skill, progress.map(|p| (skill, p)).or(mastering), None)
            }
            None => return Ok(()),
        },
        About::Double(double, with) => (double, None, Some(with)),
        About::Lent(scroll) => match skills::taught(scroll) {
            Some(skill) => (skill, None, None),
            None => return Ok(()),
        },
        About::Gear(_) => return Ok(()),
        About::Worn(scroll) => return draw_worn_details(d, area, scroll, (None, false)),
        About::Charm => {
            return match stats.purifying() {
                Some((scroll, left)) => draw_worn_details(d, area, scroll, (Some(left), true)),
                None => Ok(()),
            };
        }
    };
    // A double: with whom, and both their MP.
    let shares = skills::shares(party, member, skill, with);
    let progress = progress.map(|(_, p)| p);
    let def = &SKILLS[skill];
    let line = CHAR.height as i32 + 1;
    let width = area.size.width - 6;
    let columns = ((width - 12) / CHAR.width) as usize;
    let about = || dialogue::lines(def.about, columns);
    // What it does for them, then its rank: none for a gain.
    let mut does = heapless::String::<64>::new();
    let learning = progress.filter(|p| !p.mastery);
    let power = stats.power(skill, learning);
    let rank = stats.rank(skill);
    let _ = match def.kind {
        Kind::Spell(spell, _) => write!(does, "{power} {} damage, rank {rank}", spell.name()),
        Kind::Heal(_) => write!(does, "Heals {power} HP, rank {rank}"),
        Kind::Mirror(_) => write!(does, "Reflects spells {power} turns"),
        Kind::Sap(_) => write!(does, "Draws {power} MP, rank {rank}"),
        Kind::Boost(boost) => write!(
            does,
            "{} for {} turns",
            boost.name(),
            crate::battle::BOOST_TURNS
        ),
        Kind::Steal => match stats.goes(skill) {
            0 | 1 => write!(does, "Takes an item a foe has"),
            goes => write!(does, "{goes} goes at the rarest"),
        },
        Kind::Charge { .. } => write!(does, "{power}% of a hit, next turn, rank {rank}"),
        Kind::Stance(_) => write!(does, "Defends, answers at {power}%"),
        Kind::Drain(_) => write!(does, "{power}% of a hit, as HP"),
        Kind::Card => write!(does, "A foe's card, likelier weak"),
        Kind::Call => write!(does, "A monster by its card"),
        Kind::Wake { .. } => write!(does, "Who's one of a kind"),
        Kind::Recall { .. } => write!(does, "The fallen, again"),
        Kind::Mime { .. } => write!(does, "The last thing done, again"),
        Kind::Cover => write!(does, "Struck in their place"),
        Kind::Scan => write!(does, "Sees into a foe, a mind"),
        Kind::Redeem { .. } => write!(does, "A card for its two items"),
        Kind::Reveal { .. } => write!(does, "Shows what's hidden"),
        Kind::Tech(_, reach) => {
            let reach = match () {
                _ if reach.line() => ", a line",
                _ if reach.zone() => ", a zone",
                _ => "",
            };
            let _ = write!(does, "{power}% of a hit{reach}");
            match SKILLS[skill].later {
                0 => Ok(()),
                n => write!(does, ", its next turn {n}% later"),
            }
            .and_then(|()| write!(does, ", rank {rank}"))
        }
        Kind::Star { .. } if skills::heals(skill) => {
            write!(does, "Heals {power} HP each, rank {rank}")
        }
        Kind::Star { of, .. } => {
            let element = SKILLS[of].element().map_or("", items::Spell::name);
            write!(does, "{power} {element} damage each, rank {rank}")
        }
        // Learnt, it's for good; lent, while it's worn.
        Kind::Gain(growth, n) if matches!(shown, About::Lent(_)) => {
            write!(does, "{} +{n}", growth.short())
        }
        Kind::Gain(growth, n) => write!(does, "Learn {} +{n}", growth.short()),
        // How much, as those doing it are.
        Kind::Double { .. } => {
            let n = skills::duet_power(party, member, skill, with).unwrap_or(power);
            let _ = match skills::duet(skill) {
                Some(Duet::Element(_, spell)) => write!(does, "{n}% {}", spell.name()),
                Some(Duet::Heal) => write!(does, "Heals {n} HP each"),
                Some(Duet::Steam) => write!(does, "{n} damage no element stops, shocks"),
                Some(Duet::Hurry) => write!(does, "{n}% of a hit, now"),
                Some(Duet::Wind) => write!(does, "The next to fall is back up at {n} HP"),
                Some(Duet::Bounce(spell)) => {
                    write!(does, "{n} {}, and on, with A on time", spell.name())
                }
                None => Ok(()),
            };
            let _ = write!(does, ", rank {rank}");
            match shares {
                Some((_, partner, _)) => write!(does, ", with {}", party[partner].name),
                None => Ok(()),
            }
        }
    };
    let does = || dialogue::lines(&does, columns);
    // How far along: learning or mastering, the numbers beside the bar;
    // or mastered.
    let along = match progress {
        Some(p) if p.mastery => "Mastering",
        Some(_) => "Learning",
        None if stats.mastered(skill) => "Mastered",
        // Lent by a weapon or what they wear, not learnt.
        None if stats.learnt[skill] == 0 && stats.held(skill) => "Lent while held",
        None if stats.learnt[skill] == 0 && stats.knows(skill) => "Lent while worn",
        None => "",
    };

    // The doubles they can do with it, and with whom.
    let doubles: heapless::Vec<(usize, usize), 8> = (0..crate::assets::SKILL_COUNT)
        .filter(|&double| {
            matches!(SKILLS[double].kind, Kind::Double { tech, spell, .. } if skill == tech || skill == spell)
        })
        .flat_map(|double| skills::partners(party, member, double).map(move |p| (double, p)))
        .collect();
    // Under the name, a line at a time, to scroll through.
    let mut body: heapless::Vec<Detail, 48> = heapless::Vec::new();
    let texts = about().map(|t| (t, WHITE)).chain(does().map(|t| (t, GREY)));
    body.extend(texts.map(|(text, color)| Detail::Text(text, color)));
    match progress {
        Some(p) => {
            let _ = body.push(Detail::Text(along, WHITE));
            let _ = body.push(Detail::Bar(p));
        }
        // Mastered in yellow; lent in white, as for one being learnt.
        None if along == "Mastered" => {
            let _ = body.push(Detail::Text(along, YELLOW));
        }
        None if !along.is_empty() => {
            let _ = body.push(Detail::Text(along, WHITE));
        }
        None => {}
    }
    if !doubles.is_empty() {
        let _ = body.push(Detail::Divider);
        let _ = body.push(Detail::Text("Doubles with", GREY));
        body.extend(
            doubles
                .iter()
                .map(|&(double, partner)| Detail::Double(double, partner)),
        );
    }
    let tall = |detail: &Detail| match detail {
        Detail::Divider => 4,
        Detail::Double(..) => ROW,
        Detail::Text(..) | Detail::Bar(_) => line,
    };
    // As tall as what's in it, up to the menu's height: then it scrolls,
    // up to where the last line shows.
    let head = 5 + ROW + 4;
    let all: i32 = body.iter().map(tall).sum();
    let height = (head + all + 3).min(area.size.height as i32 - 4);
    let room = height - head - 3;
    let (mut most, mut fits) = (body.len(), 0);
    while most > 0 && fits + tall(&body[most - 1]) <= room {
        most -= 1;
        fits += tall(&body[most]);
    }
    scroll.1.set(most);
    let first = scroll.0.min(most);
    let top = area.top_left.y + (area.size.height as i32 - height).max(0) / 2;
    let window = Rectangle::new(
        Point::new(area.top_left.x + 3, top),
        Size::new(width, height as u32),
    );
    ui::window(d, &window)?;
    let (left, right) = (window.top_left.x + 6, window.top_left.x + width as i32 - 6);
    let mut y = top + 5;
    let mut s = heapless::String::<8>::new();
    match (def.kind, shares) {
        (Kind::Gain(..), _) => {}
        (Kind::Double { .. }, Some((own, _, theirs))) => {
            let _ = write!(s, "{own}+{theirs} MP");
        }
        _ => {
            let (number, unit) = stats.price(skill, learning).shown();
            let _ = write!(s, "{number} {unit}");
        }
    }
    let row = (skill, None, stats.starred(skill));
    skills::draw_row(d, row, WHITE, (left, right, y), [("", GREY), (&s, GREY)])?;
    y += ROW;
    divider(d, &window, y + 1)?;
    y += 4;
    let (body_top, mut shown) = (y, 0);
    for detail in body.iter().skip(first) {
        if y + tall(detail) > body_top + room {
            break;
        }
        match *detail {
            Detail::Text(text, color) => ui::text(d, text, Point::new(left, y), color)?,
            // The numbers beside the bar.
            Detail::Bar(p) => {
                let mut numbers = heapless::String::<16>::new();
                let unit = if p.mastery { "" } else { " AP" };
                let _ = write!(numbers, "{}/{}{unit}", p.ap, p.needed);
                ui::text_right(d, &numbers, Point::new(right, y), WHITE)?;
                let width = (right - left - numbers.len() as i32 * CHAR.width as i32 - 4).max(0);
                let at = Point::new(left, y + CHAR.height as i32 / 2);
                skills::bar(d, at, width as u32, p)?;
            }
            Detail::Divider => divider(d, &window, y + 1)?,
            // With whom, on the right.
            Detail::Double(double, partner) => {
                let with = [("", GREY), (party[partner].name, GREY)];
                skills::draw_row(d, (double, None, false), WHITE, (left, right, y), with)?;
            }
        }
        y += tall(detail);
        shown += 1;
    }
    ui::scrollbar(
        d,
        right + 3,
        body_top,
        room as u32,
        (first, shown, body.len()),
    )?;
    Ok(())
}
