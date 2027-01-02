//! A save as text, to look into or change by hand: `just unpack save1`
//! writes `save1.lisp` beside `save1.bin`, `just pack save1` makes it a save
//! again, of the format there is now. Everything goes by the name it has in
//! the game's own lists, so nothing here knows of numbers or hashes; but an
//! opponent at cards no longer in the scripts is only a hash.
//!
//! ```text
//! (order 7)
//! (ticks 298620) ; 1:22:57
//! (at shiohama 412 230 (level 0) down)
//! (gold 340)
//! (goal tsukishiro)
//! (errand stew)
//! (errand carrots done)
//! (flags
//!   bear-beaten
//!   met-rin)
//! (items
//!   (onigiri 5)
//!   (katana 1 new))
//! (cards
//!   (slime-card new (12 n e) (0 s)))
//! (hand (slime-card 2) (bat-card best))
//! (taken mira slime-card (3 w))
//! (wins mira 4)
//! (freed 2)
//! (dice-level 1)
//! (nights 12)
//! (found hit block)
//! (resting bear-card)
//! (taught flam-card heal)
//! (robbed "village:Ben" 2 0 3)
//! (caught "Hinoki Pond" fish 12 42 new)
//! (spot pier kurogane pier)
//! (moored overworld hayate 1200 1310 left)
//! (self village:45:crop cabbage)
//! (self village:45:day 12)
//! (member rin
//!   (hp 71 90)
//!   (weapon katana)
//!   (scrolls (fire-scroll 40 0) none)
//!   (learnt (fire 1)))
//! (away hana)
//! ```
//!
//! Only where they stand, `(at …)`, and someone in the party have to be
//! there. What a member leaves out is as they join with it. A card has its
//! experience and arrows, a scroll its AP and what they've gained of it.

use std::{
    fmt::Display,
    format,
    path::{Path, PathBuf},
    string::{String, ToString},
    vec::Vec,
};

use script::{ARROWS, Expr};

use super::*;
use crate::{
    assets::{FLAG_NAMES, MapData, OWN_IDS, OWN_SCROLL},
    items::Effect,
    npc::{NpcDef, Op},
};

/// What someone's at home in, in the order of [`Stats::affinity`].
const HOMES: [&str; 5] = ["fire", "ice", "thunder", "rock", "leaf"];
/// The ways to face, in the order of [`DIRS`].
const FACING: [&str; 4] = ["down", "up", "left", "right"];

/// The arrows of a card and its experience.
fn card_text(card: Card) -> String {
    let arrows = (0..8).filter(|&i| card.arrows >> i & 1 > 0);
    let arrows: String = arrows.map(|i| format!(" {}", ARROWS[i])).collect();
    format!("({}{arrows})", card.exp)
}

/// Opponents at cards, by the name their scripts have for them.
fn opponents() -> Vec<&'static str> {
    let ops = MAPS.iter().flat_map(|map| map.npcs).flat_map(|npc| npc.ops);
    let games = ops.filter_map(|op| match op {
        Op::Cards { who, .. } => Some(*who),
        _ => None,
    });
    games.collect()
}

/// An errand by its id: the main goal's is what it says, `"Hana's plea"`.
fn errand_text(n: u8) -> String {
    let id = ERRANDS[usize::from(n)].id;
    match id.contains(|c: char| !(c.is_ascii_alphanumeric() || c == '-')) {
        true => Expr::Str(id.into(), Default::default()).to_string(),
        false => id.into(),
    }
}

/// Who hashes to `who`, or the hash.
fn who_text(who: u32) -> String {
    let known = opponents();
    match find(known.iter().copied(), who) {
        Some(i) => known[i].to_string(),
        None => who.to_string(),
    }
}

/// Everyone there's something to steal from, `map:name`, and what they're
/// saved by, see `Pockets::who`.
fn people() -> Vec<(String, u32)> {
    let named = |map: &MapData, npc: &NpcDef| {
        let who = npc.ops.iter().find_map(|op| match op {
            Op::Steals { pockets, .. } => Some(pockets.who),
            _ => None,
        });
        who.map(|who| (format!("{}:{}", map.id, npc.name), who))
    };
    let on = |map: &&'static MapData| {
        let map = *map;
        map.npcs.iter().filter_map(move |npc| named(map, npc))
    };
    MAPS.iter().flat_map(|map| on(map)).collect()
}

/// Who `who` is, stolen from; or the number, if it's no one else's name.
fn person_text(who: u32) -> String {
    let people = people();
    let name = people
        .iter()
        .find(|&&(_, w)| w == who)
        .map(|(name, _)| name);
    match name.filter(|name| people.iter().filter(|(n, _)| n == *name).count() == 1) {
        Some(name) => Expr::Str(name.clone(), Default::default()).to_string(),
        None => who.to_string(),
    }
}

/// Runes on a board, and which of them are at home there, a bit for each; and
/// which are in one piece, if some are, as [`Board::joined`] has it.
fn laid_text(laid: Option<&Laid>) -> String {
    let Some(laid) = laid else {
        return "none".into();
    };
    let rune = |rune: &Option<Rune>| match rune {
        Some(rune) => rune.letters().iter().collect(),
        None => String::from(".."),
    };
    let rows = (laid.runes.iter()).map(|row| format!("{:?}", row.each_ref().map(rune).join(" ")));
    let rows = rows.collect::<Vec<_>>().join(" ");
    match laid.runes.joined() {
        0 => format!("({rows} {})", laid.home),
        joined => format!("({rows} {} {joined})", laid.home),
    }
}

/// Someone of the party, or who left it, as `head` says.
fn member_text(head: &str, s: &Stats) -> String {
    let mut lines = Vec::from([format!(
        "({head} {}",
        CHARACTER_IDS[usize::from(s.character)]
    )]);
    let mut line = |name: &str, args: String| {
        let line = format!("({name} {args}");
        lines.push(format!("  {})", line.trim_end()));
    };
    line("hp", format!("{} {}", s.hp, s.max_hp));
    line("mp", format!("{} {}", s.mp, s.max_mp));
    for (stat, n) in [
        ("attack", s.attack),
        ("defense", s.defense),
        ("speed", s.speed),
    ] {
        line(stat, n.to_string());
    }
    for (slot, piece) in items::SLOTS.iter().zip(s.gear) {
        let item = piece.map_or("none", |item| ITEM_IDS[usize::from(item)]);
        line(&slot.name().to_lowercase(), item.into());
    }
    let scroll = |slot: Option<Socketed>| match slot {
        Some(slot) => {
            let id = ITEM_IDS[usize::from(slot.scroll)];
            format!("({id} {} {})", slot.ap, slot.gained)
        }
        None => "none".into(),
    };
    line("scrolls", s.scrolls.map(scroll).join(" "));
    line("charm", scroll(s.charm));
    let learnt = (0..SKILL_COUNT).filter(|&k| s.learnt[k] > 0);
    let learnt: Vec<String> = learnt
        .map(|k| format!("({} {})", SKILL_IDS[k], s.learnt[k]))
        .collect();
    line("learnt", learnt.join(" "));
    // Only for who has some: a board's rows, then which of it's at home.
    if s.own().next().is_some() {
        let own: Vec<String> = s.own().map(|laid| laid_text(Some(laid))).collect();
        line("own", own.join(" "));
    }
    if s.pieces.iter().any(Option::is_some) {
        line(
            "pieces",
            s.pieces.map(|laid| laid_text(laid.as_ref())).join(" "),
        );
    }
    if s.laid.iter().any(Option::is_some) {
        line(
            "laid",
            s.laid.map(|laid| laid_text(laid.as_ref())).join(" "),
        );
    }
    let homes = HOMES.iter().zip(s.affinity);
    let homes: Vec<String> = homes.map(|(home, n)| format!("({home} {n})")).collect();
    line("affinity", homes.join(" "));
    if let Some(full) = s.limit {
        line("limit", full.to_string());
    }
    lines.join("\n") + ")"
}

/// `save`, written out.
pub fn text(save: &Save) -> String {
    let mut out = String::new();
    let mut line = |line: String| {
        out.push_str(&line);
        out.push('\n');
    };
    line(format!("(order {})", save.order));
    let seconds = save.ticks / TICKS_PER_SECOND;
    let (hours, minutes) = (seconds / 3600, seconds / 60 % 60);
    line(format!(
        "(ticks {}) ; {hours}:{minutes:02}:{:02}",
        save.ticks,
        seconds % 60
    ));
    let facing = DIRS.iter().position(|&d| d == save.dir).unwrap_or(0);
    line(format!(
        "(at {} {} {} (level {}) {})",
        MAPS[save.map].id, save.feet.x, save.feet.y, save.level, FACING[facing]
    ));
    line(format!("(gold {})", save.gold));
    if let Some(n) = save.journal.goal {
        line(format!("(goal {})", errand_text(n)));
    }
    for &(n, done) in &save.journal.favours {
        let done = if done { " done" } else { "" };
        line(format!("(errand {}{done})", errand_text(n)));
    }
    // A list, each on a line of its own.
    let list = |head: &str, all: Vec<String>| {
        let all: String = all.iter().map(|one| format!("\n  {one}")).collect();
        format!("({head}{all})")
    };
    let new = |gain: Gain| if save.unseen.is_new(gain) { " new" } else { "" };
    let flags = (0..FLAG_COUNT).filter(|&f| save.flags[f]);
    line(list(
        "flags",
        flags.map(|f| FLAG_NAMES[f].to_string()).collect(),
    ));
    let bag = (0..ITEM_COUNT).filter(|&i| save.inventory[i] > 0);
    let bag = bag.map(|i| {
        let (id, count) = (ITEM_IDS[i], save.inventory[i]);
        format!("({id} {count}{})", new(Gain::Item(i)))
    });
    line(list("items", bag.collect()));
    let counts = save.cards.counts();
    let kinds = (0..CARD_COUNT).filter(|&c| counts[c] > 0);
    let kinds = kinds.map(|c| {
        let mut kind = format!("({}{}", CARD_IDS[c], new(Gain::Card(c)));
        for &i in &save.cards.of(c) {
            let _ = write!(kind, " {}", card_text(save.cards.all[usize::from(i)]));
        }
        kind + ")"
    });
    line(list("cards", kinds.collect()));
    let hand = save.hand.iter().map(|&(card, level)| {
        let level = match level {
            BEST => "best".into(),
            level => level.to_string(),
        };
        format!(" ({} {level})", CARD_IDS[usize::from(card)])
    });
    line(format!("(hand{})", hand.collect::<String>()));
    for &(who, card) in &save.taken {
        let id = CARD_IDS[usize::from(card.card)];
        line(format!(
            "(taken {} {id} {})",
            who_text(who),
            card_text(card)
        ));
    }
    for &(who, games) in &save.wins {
        line(format!("(wins {} {games})", who_text(who)));
    }
    line(format!("(freed {})", save.cards.freed));
    line(format!("(dice-level {})", save.dice_level));
    line(format!("(nights {})", save.nights));
    let found = [(save.found.hit, " hit"), (save.found.block, " block")];
    let found: String = found.iter().filter(|f| f.0).map(|f| f.1).collect();
    if !found.is_empty() {
        line(format!("(found{found})"));
    }
    for &card in &save.cards.resting {
        line(format!("(resting {})", CARD_IDS[usize::from(card)]));
    }
    for &(card, skill) in &save.cards.taught {
        let (card, skill) = (usize::from(card), usize::from(skill));
        line(format!("(taught {} {})", CARD_IDS[card], SKILL_IDS[skill]));
    }
    for &(who, used, gone) in &save.robbed {
        let gone = (0..16).filter(|n| gone >> n & 1 > 0);
        let gone: String = gone.map(|n| format!(" {n}")).collect();
        line(format!("(robbed {} {used}{gone})", person_text(who)));
    }
    for had in &save.log.catches {
        let (water, item) = (usize::from(had.water), usize::from(had.item));
        let (water, item) = (WATERS[water].name, ITEM_IDS[item]);
        let new = if had.seen { "" } else { " new" };
        line(format!(
            "(caught {water:?} {item} {} {}{new})",
            had.count, had.biggest
        ));
    }
    for (spot, place) in SPOT_NAMES.iter().zip(save.spots) {
        if let Some(place) = place {
            let spot = spot.trim_start_matches(script::SPOT);
            line(format!(
                "(spot {spot} {})",
                SCRIPT_WARP_NAMES[usize::from(place)]
            ));
        }
    }
    if let Some(moored) = save.moored {
        let map = MAPS[moored.map];
        let way = DIRS.iter().position(|&d| d == moored.dir).unwrap_or(0);
        line(format!(
            "(moored {} {} {} {} {})",
            map.id, map.npcs[moored.npc].name, moored.at.x, moored.at.y, FACING[way]
        ));
    }
    // What objects keep that isn't as at first.
    for (own, name) in OWN.iter().zip(OWN_IDS) {
        let n = usize::from(own.held);
        let held = save.held[n];
        match (held as usize).checked_sub(1) {
            _ if held == HELD_START[n] => {}
            Some(item) if own.item => line(format!("(self {name} {})", ITEM_IDS[item])),
            _ => line(format!("(self {name} {held})")),
        }
    }
    let (away, waiting) = save
        .bench
        .split_at(save.bench.len() - usize::from(save.waiting));
    for (head, party) in [
        ("member", &save.party[..]),
        ("waiting", waiting),
        ("away", away),
    ] {
        for stats in party {
            line(format!("\n{}", member_text(head, stats)));
        }
    }
    out
}

type Read<T> = Result<T, String>;

/// `what` is wrong with `expr`.
fn wrong<T>(expr: &Expr, what: impl Display) -> Read<T> {
    Err(format!("line {}: {what}", expr.pos()))
}

/// `(head args …)`.
fn form(expr: &Expr) -> Read<(&str, &[Expr])> {
    match expr {
        Expr::List(parts, _) => match parts.as_slice() {
            [Expr::Symbol(head, _), args @ ..] => Ok((head, args)),
            _ => wrong(expr, "a list starts with a name"),
        },
        _ => wrong(expr, format!("{expr} should be a list, (name …)")),
    }
}

/// A number, as big as there's room for.
fn number<T: TryFrom<i64>>(expr: &Expr) -> Read<T> {
    let number = match expr {
        Expr::Int(n, _) => T::try_from(*n).ok(),
        _ => return wrong(expr, format!("{expr} should be a number")),
    };
    number.map_or_else(|| wrong(expr, format!("{expr} doesn't fit")), Ok)
}

/// Which of `names` it is, `kind` of thing.
fn one_of(expr: &Expr, kind: &str, names: &[&str]) -> Read<usize> {
    let said = match expr {
        Expr::Str(said, _) => said,
        _ => &expr.to_string(),
    };
    let found = names.iter().position(|name| name == said);
    found.map_or_else(|| wrong(expr, format!("no {kind} {expr}")), Ok)
}

/// An item to wear in `slot`, or none.
fn worn(expr: &Expr, slot: items::Slot) -> Read<Option<u16>> {
    if expr.to_string() == "none" {
        return Ok(None);
    }
    let item = one_of(expr, "item", &ITEM_IDS)?;
    match ITEMS[item].effect {
        Effect::Equip(own, ..) if own == slot => Ok(Some(item as u16)),
        _ => wrong(expr, format!("{expr} isn't worn there")),
    }
}

/// `(scroll ap gained)`, or none.
fn socketed(expr: &Expr) -> Read<Option<Socketed>> {
    if expr.to_string() == "none" {
        return Ok(None);
    }
    let Expr::List(parts, _) = expr else {
        return wrong(expr, "expected (scroll ap gained), or none");
    };
    let [scroll, ap, gained] = parts.as_slice() else {
        return wrong(expr, "expected (scroll ap gained), or none");
    };
    let item = one_of(scroll, "item", &ITEM_IDS)?;
    let scroll_like = ITEMS[item].effect == Effect::Scroll || item == OWN_SCROLL;
    if !scroll_like && ITEMS[item].teaches.is_none() {
        return wrong(scroll, format!("{scroll} isn't a scroll"));
    }
    Ok(Some(Socketed {
        scroll: item as u16,
        ap: number(ap)?,
        gained: number(gained)?,
    }))
}

/// `(experience arrow …)`, of kind `card`.
fn card(expr: &Expr, card: usize) -> Read<Card> {
    let Expr::List(parts, _) = expr else {
        return wrong(expr, "expected (experience arrow …)");
    };
    let [exp, ways @ ..] = parts.as_slice() else {
        return wrong(expr, "expected (experience arrow …)");
    };
    let mut arrows = 0;
    for way in ways {
        arrows |= 1 << one_of(way, "arrow", &ARROWS)?;
    }
    Ok(Card {
        card: card as u8,
        arrows,
        exp: number(exp)?,
    })
}

/// An opponent at cards, by name or hash.
fn who(expr: &Expr) -> Read<u32> {
    match expr {
        Expr::Int(..) => number(expr),
        _ => one_of(expr, "opponent", &opponents()).map(|_| hash(expr.to_string().as_bytes())),
    }
}

/// Someone stolen from, by name or hash.
fn person(expr: &Expr) -> Read<u32> {
    match expr {
        Expr::Str(name, _) => {
            let people = people();
            let found = people.iter().find(|(n, _)| n == name);
            found.map_or_else(
                || wrong(expr, "nobody's there by that name"),
                |&(_, who)| Ok(who),
            )
        }
        _ => number(expr),
    }
}

/// Runes on a board, see [`laid_text`].
fn laid(expr: &Expr) -> Read<Option<Laid>> {
    let usage = || {
        wrong(
            expr,
            "expected none, or (\"rt ..\" … home), four rows, and after that what's joined",
        )
    };
    let Expr::List(parts, _) = expr else {
        return Ok(None);
    };
    let rows = parts.iter().map_while(|part| match part {
        Expr::Str(src, _) => Some(defs::row(src)),
        _ => None,
    });
    let Some(runes) = rows.collect::<Option<Vec<_>>>() else {
        return usage();
    };
    let (home, joined) = match &parts[runes.len()..] {
        [home] => (number(home)?, 0),
        [home, joined] => (number(home)?, number(joined)?),
        _ => return usage(),
    };
    Ok(Some(Laid::at_home(Board::new(&runes), home).join(joined)))
}

/// Someone, after `member` or `away`.
fn member(name: &Expr, about: &[Expr]) -> Read<Stats> {
    let mut stats = Stats::new(one_of(name, "character", CHARACTER_IDS)? as u16);
    for expr in about {
        match form(expr)? {
            ("hp", [now, most]) => (stats.hp, stats.max_hp) = (number(now)?, number(most)?),
            ("mp", [now, most]) => (stats.mp, stats.max_mp) = (number(now)?, number(most)?),
            ("attack", [n]) => stats.attack = number(n)?,
            ("defense", [n]) => stats.defense = number(n)?,
            ("speed", [n]) => stats.speed = number(n)?,
            ("scrolls", [one, two]) => stats.scrolls = [socketed(one)?, socketed(two)?],
            ("charm", [scroll]) => stats.charm = socketed(scroll)?,
            ("learnt", skills) => {
                stats.learnt = [0; SKILL_COUNT];
                for skill in skills {
                    let (id, times) = pair(skill, "(skill times)")?;
                    stats.learnt[one_of(id, "skill", &SKILL_IDS)?] = number(times)?;
                }
            }
            ("own", learnt) => {
                stats.own = [None; MOST_OWN];
                for (own, runes) in stats.own.iter_mut().zip(learnt) {
                    *own = laid(runes)?;
                }
            }
            ("laid", [one, two]) => stats.laid = [laid(one)?, laid(two)?],
            ("pieces", [one, two]) => stats.pieces = [laid(one)?, laid(two)?],
            ("affinity", homes) => {
                for home in homes {
                    let (id, n) = pair(home, "(element n)")?;
                    let most = defs::MAX_AFFINITY;
                    let n: i8 = number(n)?;
                    if !(-most..=most).contains(&n) {
                        return wrong(home, format!("affinity goes from -{most} to {most}"));
                    }
                    stats.affinity[one_of(id, "element", &HOMES)?] = n;
                }
            }
            ("limit", [n]) => stats.limit = Some(number(n)?),
            (slot, [item]) => {
                let slots = items::SLOTS.iter();
                let found = slots.zip(&mut stats.gear);
                let found = found
                    .into_iter()
                    .find(|(s, _)| s.name().to_lowercase() == slot);
                let Some((slot, piece)) = found else {
                    return wrong(expr, format!("{expr} isn't about a member"));
                };
                *piece = worn(item, *slot)?;
            }
            _ => return wrong(expr, format!("{expr} isn't about a member")),
        }
    }
    Ok(stats)
}

/// Two things in a list, `usage` like.
fn pair<'a>(expr: &'a Expr, usage: &str) -> Read<(&'a Expr, &'a Expr)> {
    match expr {
        Expr::List(parts, _) if parts.len() == 2 => Ok((&parts[0], &parts[1])),
        _ => wrong(expr, format!("expected {usage}")),
    }
}

/// The save `src` writes out, see [`text`].
pub fn save(src: &str) -> Read<Save> {
    let mut placed = None;
    let mut save = Save {
        ticks: 0,
        map: 0,
        feet: Point::zero(),
        level: 0,
        dir: Dir::Down,
        gold: 0,
        flags: [false; FLAG_COUNT],
        inventory: [0; ITEM_COUNT],
        cards: Collection::default(),
        hand: heapless::Vec::new(),
        taken: Taken::new(),
        wins: Wins::new(),
        journal: Journal::default(),
        party: Party::new(),
        bench: Others::new(),
        waiting: 0,
        order: 0,
        unseen: Unseen::default(),
        dice_level: 0,
        nights: 0,
        found: Found::default(),
        robbed: Robbed::new(),
        log: Log::default(),
        spots: [None; SPOT_NAMES.len()],
        moored: None,
        held: HELD_START,
    };
    let errands: Vec<&str> = ERRANDS.iter().map(|e| e.id).collect();
    let maps: Vec<&str> = MAPS.iter().map(|m| m.id).collect();
    for expr in &script::read(src)? {
        let full = || format!("line {}: no room for another", expr.pos());
        match form(expr)? {
            ("order", [n]) => save.order = number(n)?,
            ("ticks", [n]) => save.ticks = number(n)?,
            ("gold", [n]) => save.gold = number(n)?,
            ("freed", [n]) => save.cards.freed = number(n)?,
            ("dice-level", [n]) => save.dice_level = number(n)?,
            ("nights", [n]) => save.nights = number(n)?,
            ("found", what) => {
                for what in what {
                    match one_of(what, "thing found out", &["hit", "block"])? {
                        0 => save.found.hit = true,
                        _ => save.found.block = true,
                    }
                }
            }
            ("resting", [id]) => {
                let c = one_of(id, "card", &CARD_IDS)? as u8;
                save.cards.resting.push(c).map_err(|_| full())?;
            }
            ("taught", [card, skill]) => {
                let card = one_of(card, "card", &CARD_IDS)?;
                save.cards.teach(card, one_of(skill, "skill", &SKILL_IDS)?);
            }
            // How many tries it took so far, then what's gone, by its place
            // on their list.
            ("robbed", [from, used, gone @ ..]) => {
                let mut bits = 0;
                for n in gone {
                    bits |= 1u16.checked_shl(number(n)?).unwrap_or(0);
                }
                (save.robbed.push((person(from)?, number(used)?, bits))).map_err(|_| full())?;
            }
            // How many of it, and the biggest.
            ("caught", [water, item, count, biggest, new @ ..]) if new.len() < 2 => {
                let waters = WATERS.each_ref().map(|w| w.name);
                let had = Catches {
                    water: one_of(water, "water", &waters)? as u8,
                    item: one_of(item, "item", &ITEM_IDS)? as u16,
                    count: number(count)?,
                    biggest: number(biggest)?,
                    seen: new.is_empty(),
                };
                save.log.catches.push(had).map_err(|_| full())?;
            }
            ("spot", [spot, map, point]) => {
                let spots = SPOT_NAMES.map(|s| s.trim_start_matches(script::SPOT));
                let spot = one_of(spot, "spot", &spots)?;
                let name = format!("{map} {point}");
                let place = SCRIPT_WARP_NAMES.iter().position(|&n| n == name);
                let place = place.map_or_else(|| wrong(map, format!("no place {name}")), Ok);
                save.spots[spot] = Some(place? as u16);
            }
            ("moored", [map, npc, x, y, dir]) => {
                let map = one_of(map, "map", &maps)?;
                let names: Vec<&str> = MAPS[map].npcs.iter().map(|npc| npc.name).collect();
                let (x, y): (i16, i16) = (number(x)?, number(y)?);
                save.moored = Some(Moored {
                    map,
                    npc: one_of(npc, "object", &names)?,
                    at: Point::new(x.into(), y.into()),
                    dir: DIRS[one_of(dir, "way", &FACING)?],
                });
            }
            ("self", [name, held]) => {
                let own = &OWN[one_of(name, "object's own", &OWN_IDS)?];
                save.held[usize::from(own.held)] = match held {
                    Expr::Symbol(..) if own.item => one_of(held, "item", &ITEM_IDS)? as u32 + 1,
                    _ => number(held)?,
                };
            }
            ("at", [map, x, y, level, dir]) => {
                save.map = one_of(map, "map", &maps)?;
                let (x, y): (i16, i16) = (number(x)?, number(y)?);
                save.feet = Point::new(x.into(), y.into());
                save.level = match form(level)? {
                    ("level", [n]) => number(n)?,
                    _ => return wrong(level, "expected (level n)"),
                };
                save.dir = DIRS[one_of(dir, "way", &FACING)?];
                placed = Some(());
            }
            ("goal", [id]) => save.journal.goal = Some(one_of(id, "goal", &errands)? as u8),
            ("errand", [id, done @ ..]) => {
                let done = match done {
                    [] => false,
                    [Expr::Symbol(done, _)] if done == "done" => true,
                    [other, ..] => return wrong(other, "expected done, or nothing"),
                };
                let errand = one_of(id, "errand", &errands)? as u8;
                (save.journal.favours.push((errand, done))).map_err(|_| full())?;
            }
            ("flags", flags) => {
                for flag in flags {
                    let f = one_of(flag, "flag", &FLAG_NAMES)?;
                    if FLAG_NUMBERS[f].is_none() {
                        return wrong(flag, format!("{flag} isn't in saved.lisp: just fix"));
                    }
                    save.flags[f] = true;
                }
            }
            ("items", bag) => {
                for expr in bag {
                    let Expr::List(parts, _) = expr else {
                        return wrong(expr, "expected (item n), or (item n new)");
                    };
                    let [id, count, new @ ..] = parts.as_slice() else {
                        return wrong(expr, "expected (item n), or (item n new)");
                    };
                    let i = one_of(id, "item", &ITEM_IDS)?;
                    let count: u8 = number(count)?;
                    if count > ITEMS[i].most {
                        return wrong(expr, format!("{} at most", ITEMS[i].most));
                    }
                    save.inventory[i] = count;
                    if is_new(new)? {
                        save.unseen.mark(Gain::Item(i));
                    }
                }
            }
            ("cards", kinds) => {
                for kind in kinds {
                    let (id, own) = form(kind)?;
                    let Some(c) = CARD_IDS.iter().position(|card| *card == id) else {
                        return wrong(kind, format!("no card {id}"));
                    };
                    let marks = own.iter().take_while(|e| matches!(e, Expr::Symbol(..)));
                    let (new, own) = own.split_at(marks.count());
                    if is_new(new)? {
                        save.unseen.mark(Gain::Card(c));
                    }
                    for one in own {
                        (save.cards.all.push(card(one, c)?)).map_err(|_| full())?;
                    }
                }
            }
            ("hand", hand) => {
                for expr in hand {
                    let (id, level) = pair(expr, "(card level), or (card best)")?;
                    let c = one_of(id, "card", &CARD_IDS)? as u8;
                    let level = match level {
                        Expr::Symbol(best, _) if best == "best" => BEST,
                        level => number(level)?,
                    };
                    save.hand.push((c, level)).map_err(|_| full())?;
                }
            }
            ("taken", [by, id, one]) => {
                let c = one_of(id, "card", &CARD_IDS)?;
                (save.taken.push((who(by)?, card(one, c)?))).map_err(|_| full())?;
            }
            ("wins", [against, games]) => {
                (save.wins.push((who(against)?, number(games)?))).map_err(|_| full())?;
            }
            ("member", [name, about @ ..]) => {
                (save.party.push(member(name, about)?)).map_err(|_| full())?;
            }
            ("waiting", [name, about @ ..]) => {
                (save.bench.push(member(name, about)?)).map_err(|_| full())?;
                save.waiting += 1;
            }
            // Before those waiting.
            ("away", [name, about @ ..]) => {
                let at = save.bench.len() - usize::from(save.waiting);
                (save.bench.insert(at, member(name, about)?)).map_err(|_| full())?;
            }
            (head, _) => return wrong(expr, format!("({head} …) isn't in a save, or not so")),
        }
    }
    placed.ok_or("where do they stand? (at map x y (level n) down)")?;
    if save.party.is_empty() {
        return Err("no one's in the party: (member hiro)".into());
    }
    // One too big to store doesn't load.
    match Save::decode(&save.encode()) {
        Some(_) => Ok(save),
        None => Err(format!("more than the {SAVE_SIZE} bytes a save has")),
    }
}

/// Whether what's marked says `new`.
fn is_new(marks: &[Expr]) -> Read<bool> {
    match marks {
        [] => Ok(false),
        [Expr::Symbol(new, _)] if new == "new" => Ok(true),
        [other, ..] => wrong(other, "expected new, or nothing"),
    }
}

/// The file `SAVE` says, `.bin` or `.lisp` as `end` has it: `save1` is
/// `~/.starcube/save1.bin`; one with a `/`, from where `just` was called.
fn file(end: &str) -> PathBuf {
    let name = std::env::var("SAVE").unwrap();
    let home = Path::new(&std::env::var("HOME").unwrap_or_default()).join(".starcube");
    let from = std::env::var("FROM").unwrap_or_default();
    let dir = if name.contains('/') {
        Path::new(&from)
    } else {
        &home
    };
    dir.join(name).with_extension(end)
}

/// `just unpack`.
#[test]
#[ignore = "it writes a file: just unpack"]
fn unpack() {
    let (from, to) = (file("bin"), file("lisp"));
    let bytes = std::fs::read(&from).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    let save = Save::decode(&bytes).unwrap_or_else(|| panic!("{}: not a save", from.display()));
    std::fs::write(&to, text(&save)).unwrap();
    std::println!("wrote {}", to.display());
}

/// `just pack`. The save that was there stays beside it, as `.old`.
#[test]
#[ignore = "it writes a file: just pack"]
fn pack() {
    let (from, to) = (file("lisp"), file("bin"));
    let src = std::fs::read_to_string(&from);
    let src = src.unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    let save = save(&src).unwrap_or_else(|e| panic!("{}: {e}", from.display()));
    if to.exists() {
        std::fs::copy(&to, file("old")).unwrap();
    }
    std::fs::write(&to, save.encode()).unwrap();
    std::println!(
        "wrote {}, the one before is {}",
        to.display(),
        file("old").display()
    );
}

/// Everything in a save is in its text, and comes back from it.
#[test]
fn a_save_comes_back_from_its_text() {
    let mut was = super::tests::save();
    was.held = super::tests::kept();
    let text = text(&was);
    let back = save(&text).unwrap_or_else(|e| panic!("{e}\n{text}"));
    assert_eq!(back.encode(), was.encode());
    assert_eq!(script::format(&text), text, "as the formatter has it");
    assert!(text.contains("(at ") && text.contains(" 100 -3 (level 1) left)"));
}

/// The least there has to be; the rest is as they join.
#[test]
fn a_save_written_by_hand() {
    let map = MAPS[0].id;
    let src = format!(
        "(at {map} 24 32 (level 0) up)\n(member {})",
        CHARACTER_IDS[0]
    );
    let save = save(&src).unwrap();
    assert_eq!(
        (save.map, save.feet, save.dir),
        (0, Point::new(24, 32), Dir::Up)
    );
    let joins = Stats::new(0);
    assert_eq!(
        (save.party[0].hp, save.party[0].gear),
        (joins.hp, joins.gear)
    );
}

/// What's wrong is said, and where.
#[test]
fn mistakes_in_the_text() {
    let good = format!(
        "(at {} 1 2 (level 0) up)\n(member {})\n",
        MAPS[0].id, CHARACTER_IDS[0]
    );
    let said = |src: &str| save(&format!("{good}{src}")).err().unwrap_or_default();
    for (src, what) in [
        ("(flags no-such-flag)", "line 3:8: no flag no-such-flag"),
        ("(items (no-such 1))", "line 3:9: no item no-such"),
        ("(gold lots)", "line 3:7: lots should be a number"),
        ("(gold -1)", "line 3:7: -1 doesn't fit"),
        ("(shoes 2)", "line 3:1: (shoes …) isn't in a save"),
        ("(member no-one)", "line 3:9: no character no-one"),
        ("(wins no-one 1)", "line 3:7: no opponent no-one"),
    ] {
        assert!(said(src).starts_with(what), "{src}: {}", said(src));
    }
    let food = (0..ITEM_COUNT).find(|&i| ITEMS[i].food);
    let id = ITEM_IDS[food.unwrap()];
    let worn = format!("(away {} (weapon {id}))", CHARACTER_IDS[0]);
    assert!(said(&worn).ends_with("isn't worn there"));
    let scroll = format!("(away {} (charm ({id} 0 0)))", CHARACTER_IDS[0]);
    assert!(said(&scroll).ends_with("isn't a scroll"));
    assert!(said(&format!("(items ({id} 255))")).ends_with("at most"));
    assert!(save("(gold 1)").is_err_and(|e| e.starts_with("where do they stand?")));
}
