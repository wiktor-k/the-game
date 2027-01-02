//! How a battle is drawn: over the map, the numbers, the windows.

use super::*;
use crate::{assets::FX_STAR, rich, scaled::Scaled};

/// Ticks a frame of the star over whoever's struck on time lasts.
const STAR_PACE: u16 = 3;

/// Where a bubble's tail points, on the right of the head, from the top left
/// of a [`Battle::over`].
const HEAD: Point = Point::new(12, 2);

/// The colour of a boost's ring around a party member.
pub(super) fn boost_color(boost: Boost) -> Rgb565 {
    match boost {
        Boost::Haste => Rgb565::new(6, 60, 31),
        Boost::Guard => Rgb565::new(10, 28, 31),
        Boost::Power => Rgb565::new(31, 12, 6),
        Boost::Regen => Rgb565::new(8, 58, 8),
        Boost::Focus => Rgb565::new(31, 20, 31),
    }
}

/// Where the windows are on a screen of `size`: fighters standing there
/// would be hidden. Of messages, which come and go
/// at the top, only the first line counts.
pub fn windows(size: Size, top: bool) -> [Rectangle; 3] {
    [
        column_window(size, COLUMN_MAX, PREVIEW),
        pad_area(size),
        message_window(size, 1, top),
    ]
}

/// Room for the buttons, with a word of six letters on either side.
const PAD: Size = Size::new(56, 24);

/// Where the buttons go: always at the bottom right, over the end of a window
/// that's there, as in a text box.
fn pad_area(size: Size) -> Rectangle {
    Rectangle::new(Point::zero() + size - PAD - Point::new(3, 1), PAD)
}

/// The turn order column, `width` wide with `shown` turns, at the top right.
pub(super) fn column_window(size: Size, width: u32, shown: usize) -> Rectangle {
    Rectangle::new(
        Point::new(size.width as i32 - width as i32 - 2, 2),
        Size::new(width, TAG.height * shown.max(1) as u32),
    )
}

/// Where a window `height` tall starts, against the top or the bottom.
pub(super) fn edge(size: Size, height: u32, top: bool) -> i32 {
    if top {
        2
    } else {
        size.height as i32 - height as i32 - 2
    }
}

/// Where something `long` that starts at `at` starts on the screen, `edges`
/// of it, a pixel in from them, its shadow a pixel more.
fn within(at: i32, long: i32, edges: Range<i32>) -> i32 {
    let first = edges.start + 1;
    at.clamp(first, (edges.end - long - 2).max(first))
}

/// Small letters, 5 high, `#` for a pixel, with their top left at `at`, in
/// `color` with a shadow.
pub(super) fn small<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    letters: &[&str; 5],
    color: Rgb565,
) -> Result<(), D::Error> {
    for (shadow, color) in [(Point::new(1, 1), Rgb565::BLACK), (Point::zero(), color)] {
        for (y, row) in letters.iter().enumerate() {
            for (x, _) in row.bytes().enumerate().filter(|&(_, c)| c == b'#') {
                Pixel(at + shadow + Point::new(x as i32, y as i32), color).draw(d)?;
            }
        }
    }
    Ok(())
}

/// A message of `rows` lines at the bottom, or at the top left of the turn
/// order.
pub(super) fn message_window(size: Size, rows: usize, top: bool) -> Rectangle {
    let height = rows as u32 * CHAR.height + 8;
    // At the top, beside the turn order column; at the bottom, out of its
    // way, the whole width.
    let width = match top {
        true => size.width.saturating_sub(COLUMN_MAX + 6),
        false => size.width.saturating_sub(4),
    };
    Rectangle::new(
        Point::new(2, edge(size, height, top)),
        Size::new(width, height),
    )
}

/// A list `height` tall, all across the bottom.
fn list_window(size: Size, height: i32) -> Rectangle {
    Rectangle::new(
        Point::new(2, edge(size, height as u32, false)),
        Size::new(size.width.saturating_sub(4), height as u32),
    )
}

/// Party members an item for everyone points at, those standing; none for
/// an item for one.
pub(super) fn pointed_at(item: usize, party: &Party) -> heapless::Vec<usize, MAX_PARTY> {
    let all = ITEMS[item].for_all();
    (0..party.len())
        .filter(|&m| all && party[m].hp > 0)
        .collect()
}

/// The face of `sprite`, `TAG` big at `at`: the middle of its first frame,
/// from a quarter of the way down what's drawn in it, edge to edge.
pub(super) fn draw_face<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    sprite: Sprite,
    at: Point,
) -> Result<(), D::Error> {
    if let Sprite::Character(sheet) | Sprite::Big(sheet) | Sprite::Animal(sheet, _) = sprite {
        let size = sprite.size() as i32;
        let frame = Rectangle::new(Point::zero(), Size::new(size as u32, size as u32));
        let top = sheet.top(frame);
        // No lower than the frame goes: a fish has little above its feet.
        let y = (top + (size - top) / 4).min(size - TAG.height as i32);
        let face = Point::new(size / 2 - 8, y);
        sheet.draw(d, Rectangle::new(face, TAG), at)?;
    }
    Ok(())
}

impl Battle {
    /// The skill picker, all across the bottom: whose MP on top, their
    /// spells, a few at a time; what the one with the `cursor` does in a note
    /// at the top.
    pub(super) fn draw_skills<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
        cursor: usize,
    ) -> Result<(), D::Error> {
        let Fighter::Party(member) = self.turn else {
            return Ok(());
        };
        let size = d.bounding_box().size;
        let stats = &party[member];
        let spells = skill_list(party, member);
        let line = CHAR.height as i32;
        let rows = ROWS;
        let area = list_window(size, 4 + line + 3 + rows as i32 * SKILL_ROW + 2);
        let width = area.size.width;
        ui::window(d, &area)?;
        let (left, right) = (area.top_left.x + 6, area.top_left.x + width as i32 - 8);
        let y = area.top_left.y + 4;
        let mut s = heapless::String::<12>::new();
        let _ = write!(s, "{}/{}", stats.mp, stats.most_mp());
        ui::text_right(d, &s, Point::new(right, y), WHITE)?;
        // Called, a monster may have a longer name: no "MP" beside it then,
        // and it scrolls by if it still doesn't fit.
        let chars = |n: usize| n as i32 * CHAR.width as i32;
        let mut room = right - chars(s.len() + 1);
        if left + chars(stats.name.len() + 3) <= room {
            ui::text_right(d, "MP", Point::new(room, y), GREY)?;
            room -= chars(3);
        }
        let (at, room) = (Point::new(left, y), (room - left) as u32);
        ui::marquee(d, stats.name, at, room, self.tick.into(), WHITE)?;
        let divider = Rectangle::new(
            Point::new(area.top_left.x + 3, y + line + 1),
            Size::new(width - 6, 1),
        );
        d.fill_solid(&divider, GREY)?;
        let list_top = y + line + 4;
        let first = cursor.saturating_sub(rows - 1);
        for (row, &(skill, progress, with)) in spells.iter().enumerate().skip(first).take(rows) {
            let y = list_top + (row - first) as i32 * SKILL_ROW;
            // A double's MP is theirs and their partner's.
            s.clear();
            let _ = match skills::shares(party, member, skill, with) {
                Some((mine, _, theirs)) => write!(s, "{mine}+{theirs}"),
                None => match stats.price(skill, progress) {
                    price if price.amount() == 0 => Ok(()),
                    price => write!(s, "{price}"),
                },
            };
            // Grey without the MP for it.
            let usable =
                affordable(party, member, (skill, progress, with)) && self.allows(skill, party);
            let color = if usable { WHITE } else { GREY };
            // No "MP" after it, as it's on top: room for the name.
            let after = [(s.as_str(), color), ("", GREY)];
            let entry = (skill, progress, stats.starred(skill));
            skills::draw_row(d, entry, color, (left + 4, right, y), after)?;
            if row == cursor {
                ui::cursor(d, Point::new(left + 2, y + 6), false)?;
            }
        }
        let shown = (rows * SKILL_ROW as usize) as u32;
        ui::scrollbar(d, right + 4, list_top, shown, (first, rows, spells.len()))?;
        // What it does, in a note at the top, or why it can't be done now.
        let Some(&(skill, progress, with)) = spells.get(cursor) else {
            return Ok(());
        };
        let note = message_window(size, 1, true);
        ui::window(d, &note)?;
        let at = note.top_left + Point::new(5, 4);
        let mut text = heapless::String::<128>::new();
        let partner = skills::shares(party, member, skill, with);
        let kind = skills::def(skill).kind;
        let (allowed, affordable) = (
            self.allows(skill, party),
            affordable(party, member, (skill, progress, with)),
        );
        let _ = match (kind, partner) {
            (Kind::Double { .. }, _) if !allowed => write!(text, "It's blowing already"),
            (Kind::Recall { .. }, _) if !allowed => write!(text, "Nobody has fallen"),
            (Kind::Mime { .. }, _) if !allowed => write!(text, "Nothing to copy"),
            (Kind::Forage, _) if !allowed => write!(text, "Nothing more here"),
            _ if !allowed => write!(text, "Needs the Cards"),
            (_, Some((mine, p, theirs))) if !affordable && stats.affords(mine) => {
                write!(text, "{} lacks {}", party[p].name, theirs.unit())
            }
            _ if !affordable => {
                let mine = partner.map_or_else(|| stats.price(skill, progress), |p| p.0);
                write!(text, "Not enough {}", mine.unit())
            }
            (Kind::Mime { .. }, _) => {
                let what = self.mimed(Fighter::Party(member), skill);
                write!(text, "Now: {}", what.map_or_default(Did::name))
            }
            (_, Some((_, p, _))) => {
                write!(text, "With {}: {}", party[p].name, skills::def(skill).about)
            }
            _ => text.write_str(skills::def(skill).about),
        };
        let color = if allowed && affordable { WHITE } else { GREY };
        ui::marquee(d, &text, at, note.size.width - 10, self.tick.into(), color)
    }

    /// The party's health bars, effects and bubbles over heads, in map
    /// coordinates.
    pub fn draw_world<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
    ) -> Result<(), D::Error> {
        // A bar under each of the party, and with a Scan Scroll worn, under
        // the monsters. Not while running off.
        if !matches!(self.phase, Phase::Fled(_)) {
            let shown = party.iter().enumerate();
            for (m, stats) in shown.filter(|&(m, _)| self.gone & 1 << m == 0) {
                let who = Fighter::Party(m);
                let at = self.at(who) + self.astray(who, party);
                self.draw_gauge(d, m, stats, at + Point::new(8, 17))?;
            }
            if party
                .iter()
                .any(|s| s.passives().any(|p| p == Passive::Scan))
            {
                for (e, enemy) in self.enemies.iter().enumerate() {
                    if enemy.hp > 0 && enemy.of.is_none() {
                        let who = Fighter::Enemy(e);
                        let body = self.body(who).translate(self.astray(who, party));
                        let below = Point::new(
                            body.center().x + 1,
                            body.top_left.y + body.size.height as i32 + 1,
                        );
                        ui::bars::health(d, below, enemy.hp, enemy.max_hp)?;
                    }
                }
            }
        }
        // The effects playing, how far in, centred on a sprite's middle.
        let mut effects: heapless::Vec<(&Fx, Point, u16), MAX_ENEMIES> = heapless::Vec::new();
        let enemies = 0..self.enemies.len();
        match self.phase {
            Phase::Act(played, t) => self.play(&played).draw(d, t)?,
            // The smoke bomb's puff where the party stood, sped up to
            // clear before they're gone.
            Phase::Fled(left) => {
                let t = (FLEE_TICKS - left) * FX_SMOKE.lasts() / FLEE_TICKS;
                for m in 0..party.len() {
                    let at = self.body(Fighter::Party(m)).center();
                    let _ = effects.push((&FX_SMOKE, at, t));
                }
            }
            Phase::Gather(t) => {
                for e in enemies.filter(|&e| self.enemies[e].ambush) {
                    let at = self.body(Fighter::Enemy(e)).center();
                    let _ = effects.push((&FX_SMOKE, at, t));
                }
            }
            _ => {}
        }
        for (fx, at, t) in effects {
            fx.draw(d, at, t)?;
        }
        for (played, since) in &self.asides {
            self.play(played).draw(d, self.tick.wrapping_sub(*since))?;
        }
        // Bubbles, on the right of the head, out of the numbers' way. A
        // status's, or a monster's own.
        for (e, enemy) in self.enemies.iter().enumerate() {
            let who = Fighter::Enemy(e);
            let own = enemy.emote.map(|n| EMOTES[usize::from(n)]);
            let bubble = self.status_bubble(who).or(own);
            if let Some(bubble) = bubble.filter(|_| enemy.hp > 0) {
                ui::bubble(d, bubble, self.over(who) + HEAD)?;
            }
        }
        // The party's, or a heart by whoever ate their favorite.
        for (m, &heart) in self.hearts.iter().enumerate() {
            let who = Fighter::Party(m);
            let heart = (heart > 0).then_some(&EMOTE_HEART);
            if let Some(bubble) = heart.or(self.status_bubble(who)) {
                ui::bubble(d, bubble, self.over(who) + HEAD)?;
            }
        }
        Ok(())
    }

    /// Whose turn it is, and whom it's aimed at, as bright in the dark: `d` as
    /// for [`Battle::draw_world`].
    pub fn draw_marks<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
    ) -> Result<(), D::Error> {
        // Over them, or beside them at the edge of the screen.
        let mark = |d: &mut D, who, color| ui::cursor_by(d, &self.body(who), color);
        // A technique's line or zone, dotted.
        if let (Phase::Target { enemy, .. }, Aim::Reach(doer, reach)) =
            (self.phase, self.aim(party))
        {
            for dot in self.course(doer, reach, enemy, self.aimed(party)).guide() {
                Pixel(dot, WHITE).draw(d)?;
            }
        }
        match self.phase {
            // Every monster reached: faint but for the one pointed at, as
            // in Chrono Trigger; at all of them, all blinking.
            Phase::Target { enemy, .. } => {
                let (blink, aimed) = (
                    (self.tick / ui::BLINK_ARROWS).is_multiple_of(2),
                    self.aimed(party),
                );
                let all = self.aim(party) == Aim::All;
                for e in self.targets().filter(|&e| aimed & 1 << e != 0) {
                    let who = Fighter::Enemy(e);
                    match (all, e == enemy) {
                        (true, _) if blink => mark(d, who, WHITE)?,
                        (false, true) => mark(d, who, WHITE)?,
                        (false, false) => mark(d, who, GREY)?,
                        _ => {}
                    }
                }
            }
            // Everyone at once, blinking, or one.
            Phase::ItemTarget { item, .. } if ITEMS[item].for_all() => {
                if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) {
                    for m in pointed_at(item, party) {
                        mark(d, Fighter::Party(m), WHITE)?;
                    }
                }
            }
            Phase::ItemTarget { who, .. } => mark(d, who, WHITE)?,
            // Healing everyone: everyone standing, blinking.
            Phase::SkillTarget { skill, .. } if at_all(skill) => {
                if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) {
                    for m in (0..party.len()).filter(|&m| party[m].hp > 0) {
                        mark(d, Fighter::Party(m), WHITE)?;
                    }
                }
            }
            Phase::SkillTarget { skill, .. }
                if matches!(skills::def(skill).kind, Kind::Recall { .. }) =>
            {
                if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) {
                    for m in (0..party.len()).filter(|m| fallen(party) & 1 << m != 0) {
                        mark(d, Fighter::Party(m), WHITE)?;
                    }
                }
            }
            Phase::SkillTarget { member, .. } => mark(d, Fighter::Party(member), WHITE)?,
            Phase::LimitTarget(_) if self.limit_helps(party) => {
                if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) {
                    for m in 0..party.len() {
                        mark(d, Fighter::Party(m), WHITE)?;
                    }
                }
            }
            Phase::LimitTarget(foe) => mark(d, Fighter::Enemy(foe), WHITE)?,
            // The party all at once, or whoever it is.
            Phase::Offer(e, n) => {
                let mut all = (0..party.len()).map(Fighter::Party);
                match self.enemies[e].offers[n].at {
                    Offered::Party if (self.tick / ui::BLINK_ARROWS).is_multiple_of(2) => {
                        all.try_for_each(|who| mark(d, who, WHITE))?;
                    }
                    Offered::Party => {}
                    Offered::Own => mark(d, Fighter::Enemy(e), WHITE)?,
                    Offered::Point(kind) => {
                        if let Some(point) = self.point_of(e, kind) {
                            mark(d, Fighter::Enemy(point), WHITE)?;
                        }
                    }
                }
            }
            Phase::Confirm(_) => {
                if let Fighter::Party(m) = self.turn {
                    mark(d, Fighter::Party(m), WHITE)?;
                }
            }
            // Whose turn it is: corners round them and their HP bar.
            Phase::Command | Phase::Item | Phase::Skill(_) => {
                if let Fighter::Party(i) = self.turn {
                    let who = Fighter::Party(i);
                    let at = self.at(who) + self.astray(who, party);
                    let around = Rectangle::new(at - Point::new(2, 2), Size::new(20, 25));
                    ui::corners(d, &around, 4)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Damage and healing numbers rising over heads, over everything else
    /// and always on screen: `d` as for [`Battle::draw_world`].
    pub fn draw_numbers<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        let screen = d.bounding_box();
        // A star over whoever's struck, or parries, on time, under the numbers.
        for popup in self.popups.iter().filter(|p| p.kind.beside()) {
            let since = POPUP_TICKS - popup.ticks;
            FX_STAR.draw_paced(d, popup.at + Point::new(8, 6), since, STAR_PACE)?;
        }
        for (i, popup) in self.popups.iter().enumerate() {
            let text = popup.text();
            let digits = (text.len() as u32 * CHAR.width) as i32;
            let mp = matches!(popup.kind, Number::Mp | Number::MpLost);
            let at = self.popup_at(i, screen);
            if popup.kind == Number::Card {
                let card = cards::Placed::of(usize::from(popup.value), cards::Side::You);
                cards::draw_face(d, card, popup.at + Point::new(2, -14 - popup.rise()), 12)?;
                continue;
            }
            ui::text(d, &text, at + Point::new(1, 1), Rgb565::BLACK)?;
            ui::text(d, &text, at, popup.kind.color())?;
            if mp {
                small(d, at + Point::new(digits + 1, 4), &SMALL_MP, WHITE)?;
            }
            // Over the number, as far in from the edges.
            if let Some((letters, width, color)) = popup.kind.word() {
                let x = within(at.x + digits / 2 - width / 2, width, screen.columns());
                small(d, Point::new(x, at.y - WORD_HEIGHT), letters, color)?;
            }
        }
        Ok(())
    }

    /// The numbers about the same blow as popup `i`: the one the others are
    /// beside, and they.
    fn popup_row(&self, i: usize) -> impl Iterator<Item = &Popup> {
        let at = self.popups[i].at;
        let first = |p: &Popup| p.at == at && !p.kind.beside();
        let (before, after) = self.popups.split_at(i + 1);
        let start = before.iter().rposition(first).unwrap_or(0);
        let end = i + 1 + after.iter().position(first).unwrap_or(after.len());
        self.popups[start..end].iter().filter(move |p| p.at == at)
    }

    /// Where on `screen` popup `i` is drawn, its top left. Those about the
    /// same blow are kept on it together, or at an edge they'd be drawn over
    /// one another.
    pub(super) fn popup_at(&self, i: usize, screen: Rectangle) -> Point {
        let (popup, row) = (&self.popups[i], || self.popup_row(i));
        let start = row().map(|p| p.span().start).min().unwrap_or(0);
        let end = row().map(|p| p.span().end).max().unwrap_or(0);
        let word = row().any(|p| p.kind.word().is_some());
        let over = if word { WORD_HEIGHT } else { 0 };
        let middle = popup.at + Point::new(8, -8 - popup.rise());
        let x = within(middle.x + start, end - start, screen.columns());
        let y = within(middle.y - over, CHAR.height as i32 + over, screen.rows());
        Point::new(x + popup.span().start - start, y + over)
    }

    /// What each button does now, in a word: X, Y, A and B. Whoever's turn
    /// it is acts by one of them, then A does it and B goes back; in a list
    /// they're what they always are.
    pub(super) fn buttons(&self, party: &Party) -> Option<[Option<&'static str>; 4]> {
        // What a monster does is there to read while it's at it; and a blow to be
        // on time for.
        if self.reads() {
            return Some([None, None, None, Some("BACK")]);
        }
        if self.busy() {
            let read = self.readable().map(|_| "READ");
            let timed = self.timed_word();
            return (read.is_some() || timed.is_some()).then_some([read, None, timed, None]);
        }
        let Fighter::Party(m) = self.turn else {
            return None;
        };
        let does = match self.phase {
            Phase::Command => {
                // A monster called doesn't use the bag.
                let x = match party[m].called {
                    Some(_) => "RETURN",
                    None => "ITEMS",
                };
                let y = (!skill_list(party, m).is_empty()).then_some("SKILLS");
                return Some([Some(x), y, Some("ATTACK"), Some("DEFEND")]);
            }
            Phase::Confirm(Sure::Defend) => "DEFEND",
            Phase::Confirm(Sure::Return) => "RETURN",
            Phase::Offer(e, n) => self.enemies[e].offers[n].word,
            Phase::Target {
                item: None,
                skill: None,
                ..
            } => "ATTACK",
            Phase::Target { .. }
            | Phase::SkillTarget { .. }
            | Phase::ItemTarget { .. }
            | Phase::LimitTarget(_) => "USE",
            Phase::Limit(_) => return Some([None, None, Some(self.limit_word()?), None]),
            _ => return None,
        };
        Some([None, None, Some(does), Some("BACK")])
    }

    /// The buttons and what each does, see [`pad_area`]; `lit`, unless it's
    /// a dark place.
    pub fn draw_buttons<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
        party: &Party,
        lit: bool,
    ) -> Result<(), D::Error> {
        self.draw_limit(screen)?;
        let Some(words) = self.buttons(party) else {
            return Ok(());
        };
        let on_window = self.window_rows() > 0 && !self.panel_top;
        // From A, till the player's found it; and for a blow to be on time for,
        // as its word comes up, and as it's time.
        let calls = !self.begun && self.phase == Phase::Command || self.limit_word() == Some("HIT");
        let ripple = match calls {
            true => ui::Pad::ripples(2),
            false => self.timed_ring().map(|t| (2, t)),
        };
        let pad = ui::Pad {
            words,
            // Nothing sticking out of a window for what isn't there.
            rings: self.phase == Phase::Command,
            ripple,
            soft: lit && !on_window && !matches!(self.phase, Phase::Limit(_)),
            ..ui::Pad::default()
        };
        // Over a message at the bottom, not on it.
        let over = match self.busy() && !self.panel_top {
            true => self.over_message(screen.size()),
            false => 0,
        };
        pad.draw(
            screen,
            pad_area(screen.size()).center() - Point::new(0, over),
        )?;
        // And what's there to do by the d-pad, in its corner.
        if self.phase == Phase::Command {
            let offer = self.offered(party);
            let mut limit = heapless::String::<12>::new();
            if let Fighter::Party(m) = self.turn
                && party[m].at_limit()
                && let Some(def) = party[m].limit_break()
            {
                let _ = limit.push_str(def.name);
                limit.make_ascii_uppercase();
            }
            let cross = ui::Cross {
                left: offer.map(|(e, n)| self.enemies[e].offers[n].word),
                up: (!limit.is_empty()).then_some(&limit),
                soft: lit && !on_window,
            };
            let corner = Point::new(4, screen.size().height as i32 - 4);
            cross.draw(screen, corner)?;
        }
        Ok(())
    }

    /// `at`, in the window `area` that says what it does, and how wide it is
    /// from there: up to the buttons, if they're on it.
    fn line_from(&self, size: Size, area: &Rectangle, at: Point) -> (Point, u32) {
        let right = area.top_left.x + area.size.width as i32 - 5;
        let right = match self.panel_top {
            true => right,
            false => right.min(pad_area(size).center().x - 5),
        };
        (at, (right - at.x).max(0) as u32)
    }

    /// How many rows the window has that says what it does for whom it's
    /// aimed at: none, unless it says more than the cursor over them.
    fn window_rows(&self) -> usize {
        match self.phase {
            Phase::ItemTarget {
                item,
                who: Fighter::Party(_),
            } => {
                let def = &ITEMS[item];
                let rows = match def.effect {
                    Effect::Flee => 1,
                    _ if gauges::in_bars(item) => 0,
                    _ => 2,
                };
                rows + usize::from(def.boost.is_some())
            }
            _ => 0,
        }
    }

    /// Who's next, as a column of tags on the right: the top of each
    /// fighter's sprite on blue for the party, red for monsters. The current
    /// turn has the cursor; the rest are set in more the longer they come
    /// after the one before. Whoever is being chosen as a target lights up, to
    /// see when they act. Not once it's won, nor before a first strike is
    /// over. The cursors over them, [`Battle::draw_marks`], go on top.
    pub fn draw_turns<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
    ) -> Result<(), D::Error> {
        if !self.shows_turns() {
            return Ok(());
        }
        let size = d.bounding_box().size;
        let order = self.turn_order(party);
        let shown = order.len();
        // Each turn a pixel or more right of the one before: the longer it
        // comes after it, the more. The column grows with them.
        let mut offsets = heapless::Vec::<u32, PREVIEW>::new();
        let mut before = order.first().map_or(0, |&(_, at)| at);
        // Choosing a double: both doing it, at their next turns, a ▶
        // on the left of each, with room for it.
        let partner = self.pending_partner(party);
        let mut x = if partner.is_some() { POINTER } else { 0 };
        for (i, &(_, at)) in order.iter().enumerate() {
            if i > 0 {
                x += 1 + ((at - before) * (MAX_STEP - 1) / FULL_STEP).min(MAX_STEP - 1);
            }
            before = at;
            let _ = offsets.push(x);
        }
        let column = column_window(size, (x + TAG.width).max(COLUMN_MIN), shown);
        ui::backdrop(d, &column)?;
        // The rest a technique reaches lit less than the one aimed at.
        let (aimed, all) = (self.aimed(party), self.aim(party) == Aim::All);
        let chosen = |fighter: Fighter| match (self.phase, fighter) {
            (Phase::Target { enemy, .. }, Fighter::Enemy(e)) if aimed & 1 << e != 0 => {
                Some(match e == enemy || all {
                    true => CHOSEN_TAG,
                    false => REACHED_TAG,
                })
            }
            (Phase::ItemTarget { item, .. }, Fighter::Party(m)) if ITEMS[item].for_all() => {
                pointed_at(item, party).contains(&m).then_some(CHOSEN_TAG)
            }
            (Phase::ItemTarget { who, .. }, _) => (fighter == who).then_some(CHOSEN_TAG),
            (Phase::SkillTarget { skill, .. }, Fighter::Party(m)) if at_all(skill) => {
                (party[m].hp > 0).then_some(CHOSEN_TAG)
            }
            (Phase::SkillTarget { member, .. }, _) => {
                (fighter == Fighter::Party(member)).then_some(CHOSEN_TAG)
            }
            (Phase::Confirm(_), _) => (fighter == self.turn).then_some(CHOSEN_TAG),
            _ => None,
        };
        let mut marked = 0u8;
        for (i, (&(fighter, _), &indent)) in order.iter().zip(&offsets).enumerate() {
            let y = i as i32 * TAG.height as i32;
            let (sprite, color) = match fighter {
                Fighter::Party(m) => (party[m].sprite(), PARTY_TAG),
                Fighter::Enemy(e) => (self.enemies[e].sprite, ENEMY_TAG),
            };
            let doing = matches!(fighter, Fighter::Party(m) if partner.is_some()
                && (fighter == self.turn || partner == Some(m)) && i > 0 && marked & 1 << m == 0);
            if let (true, Fighter::Party(m)) = (doing, fighter) {
                marked |= 1 << m;
            }
            let color = match chosen(fighter) {
                Some(chosen) => chosen,
                None if doing => DOING_TAG,
                None => color,
            };
            let tag = Rectangle::new(column.top_left + Point::new(indent as i32, y), TAG);
            d.fill_solid(&tag, color)?;
            draw_face(d, sprite, tag.top_left)?;
            if i == 0 {
                // ◀, pointing at the tag.
                let tip = tag.top_left + Point::new(TAG.width as i32 + 1, 4);
                for x in 0..3 {
                    let line =
                        Rectangle::new(tip + Point::new(x, -x), Size::new(1, 2 * x as u32 + 1));
                    d.fill_solid(&line, WHITE)?;
                }
            } else if doing {
                // ▶ on the left, in the tag's colour, for those doing
                // the double.
                let tip = tag.top_left + Point::new(-2, 4);
                for x in 0..3 {
                    let line =
                        Rectangle::new(tip + Point::new(-x, -x), Size::new(1, 2 * x as u32 + 1));
                    d.fill_solid(&line, DOING_TAG)?;
                }
            }
        }
        Ok(())
    }

    /// Windows: lists and messages.
    pub fn draw_ui<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        party: &Party,
        inventory: &[u8],
        cards: &cards::Collection,
    ) -> Result<(), D::Error> {
        let size = d.bounding_box().size;
        let line = CHAR.height as i32;

        // Skills or items, or a message, at the bottom left or the top.
        let top = self.panel_top;
        match self.phase {
            Phase::Skill(cursor) => {
                self.draw_skills(d, party, cursor)?;
                let listed = |m| skill_list(party, m).get(cursor).copied();
                if let (Some(scrolled), Fighter::Party(m)) = (&self.details, self.turn)
                    && let Some((skill, _, with)) = listed(m)
                {
                    let shown = (m, cursor, self.has_runes);
                    crate::menu::draw_listed(d, party, shown, (skill, with), scrolled)?;
                }
            }
            Phase::Scan(e) => self.scan_box(d, e)?,
            // The bag's list goes where the skills do; out of the way while
            // choosing who gets the item.
            Phase::Item => {
                if let Some(items) = &self.items {
                    let list = list_window(size, 7 + ROWS as i32 * crate::menu::ROW + 2);
                    let note = message_window(size, 2, true);
                    items.draw_in_battle(d, (&list, &note), inventory)?;
                }
            }
            // Over everything, as from the menu.
            Phase::Redeem(_) => {
                if let (Some(redeeming), Fighter::Party(m)) = (&self.redeeming, self.turn) {
                    let area =
                        Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
                    redeeming.draw(d, &area, cards, party[m].mp)?;
                }
            }
            Phase::Call(_) => {
                if let (Some(calling), Fighter::Party(m)) = (&self.calling, self.turn) {
                    let area =
                        Rectangle::new(Point::new(2, 2), size.saturating_sub(Size::new(4, 4)));
                    calling.draw(d, &area, cards, &party[m])?;
                }
            }
            _ => {}
        }
        // Who gets the item, and what it would do for them, if their bars
        // don't show it; or what it does.
        let rows = self.window_rows();
        if let Phase::ItemTarget {
            item,
            who: Fighter::Party(member),
        } = self.phase
            && rows > 0
        {
            let def = &ITEMS[item];
            let area = message_window(size, rows, top);
            ui::window(d, &area)?;
            let at = area.top_left + Point::new(5, 4);
            if def.effect == Effect::Flee {
                ui::text(d, def.name, at, WHITE)?;
            } else if let Some(stats) = party.get(member)
                && !gauges::in_bars(item)
            {
                ui::text(d, stats.name, at, WHITE)?;
                if let Some((label, now, after)) = stats.effect_of(item) {
                    let at = self.line_from(size, &area, at + Point::new(0, line));
                    ui::change(d, at, label, now, After::Is(after))?;
                }
            }
            // And the boost: its icon and name, in its ring's colour, on the
            // last line.
            if let Some(boost) = def.boost {
                let last = at + Point::new(0, (rows as i32 - 1) * line);
                boost_icon(boost).draw_fit(d, last + Point::new(0, -1), Size::new(12, 12))?;
                ui::text(
                    d,
                    boost.name(),
                    last + Point::new(15, 0),
                    boost_color(boost),
                )?;
            }
        }
        let game_over = self.phase == Phase::Lost && !self.sparring;
        if game_over {
            let area = Rectangle::new(
                Point::new(10, size.height as i32 / 2 - 16),
                Size::new(size.width.saturating_sub(20), 2 * line as u32 + 12),
            );
            ui::window(d, &area)?;
            let center = |text: &str, y: i32| {
                let width = (text.len() as u32 * CHAR.width) as i32;
                Point::new(area.top_left.x + (area.size.width as i32 - width) / 2, y)
            };
            ui::text(
                d,
                "GAME OVER",
                center("GAME OVER", area.top_left.y + 5),
                WHITE,
            )?;
            ui::text(
                d,
                "A: try again",
                center("A: try again", area.top_left.y + 5 + line + 2),
                GREY,
            )?;
        }
        if !self.message.is_empty() && !game_over && !matches!(self.phase, Phase::Won(_)) {
            self.message_box(d, &self.message, false)?;
        }
        // What a monster's using, past what it says, if anything; it hops, and its
        // turn shows in the column.
        let mut area = message_window(size, 1, top);
        let past = self.over_message(size);
        area.top_left.y += if top { past } else { -past };
        if let Some((icon, name)) = self.named() {
            area.size.width = (14 + 10) + name.len() as u32 * CHAR.width;
            ui::window(d, &area)?;
            let max = Size::new(12, 12);
            let fit = icon.fit_size(max);
            let at = area.top_left + Point::new(5, 4);
            let middle = Point::new((12 - fit.width as i32) / 2, (line - fit.height as i32) / 2);
            icon.draw_fit(d, at + middle, max)?;
            ui::text(d, &name, at + Point::new(14, 0), WHITE)?;
        }
        // What's read, in the corner, under all that if it's at the top.
        if let Some(scroll) = self.scroll {
            let under = area.top_left.y + area.size.height as i32 + 2;
            let at = Point::new(2, if top { under } else { 2 });
            crate::runes::draw_scroll(d, at, scroll.runes, scroll.open)?;
        }
        Ok(())
    }

    /// Where `text` goes as a message, where the menu does, its lines, up to two,
    /// and how high each is; `wide` as wide as the screen, without the turns
    /// beside it.
    fn message_lines<'a>(
        &self,
        size: Size,
        text: &'a str,
        wide: bool,
    ) -> (Rectangle, [Option<&'a str>; 2], u32) {
        let top = self.panel_top;
        let window = |rows, height| {
            let mut area = message_window(size, rows, top);
            area.size.height = rows as u32 * height + 8;
            area.top_left.y = edge(size, area.size.height, top);
            if wide {
                area.size.width = size.width - 2 * area.top_left.x as u32;
            }
            area
        };
        let width = window(1, CHAR.height).size.width.saturating_sub(10);
        // With icons, rows as tall as they are, broken where it fits.
        let (lines, height) = if rich::has_icons(text) {
            let fits = text
                .match_indices(' ')
                .map(|(i, _)| i)
                .take_while(|&i| rich::width(&text[..i]) <= width)
                .last();
            match fits.filter(|_| rich::width(text) > width) {
                Some(i) => ([Some(&text[..i]), Some(&text[i + 1..])], rich::ICON.height),
                None => ([Some(text), None], rich::ICON.height),
            }
        } else {
            let columns = (width / CHAR.width).max(1) as usize;
            let mut wrapped = lines(text, columns);
            let (first, second, more) = (wrapped.next(), wrapped.next(), wrapped.next().is_some());
            // What doesn't fit in two lines scrolls by on the second.
            let second = second.map(|line| match more {
                true => &text[line.as_ptr() as usize - text.as_ptr() as usize..],
                false => line,
            });
            ([first, second], CHAR.height)
        };
        let area = window(lines.iter().flatten().count().max(1), height);
        (area, lines, height)
    }

    /// A message, see [`Battle::message_lines`].
    pub(super) fn message_box<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        text: &str,
        wide: bool,
    ) -> Result<(), D::Error> {
        let (area, lines, height) = self.message_lines(d.bounding_box().size, text, wide);
        let width = area.size.width.saturating_sub(10);
        ui::window(d, &area)?;
        for (i, line) in lines.into_iter().flatten().enumerate() {
            let start = area.top_left + Point::new(5, 4 + i as i32 * height as i32);
            let offset = ui::marquee_offset(rich::width(line), width, self.tick.into());
            let mut row = d.clipped(&Rectangle::new(start, Size::new(width, height)));
            rich::draw(&mut row, line, start - Point::new(offset, 0), height)?;
        }
        Ok(())
    }

    /// The icon and the name of what a monster's using, an item, or a skill,
    /// unless what it says has that in it already.
    fn named(&self) -> Option<(&'static Sheet, skills::Name)> {
        let item = match self.phase {
            Phase::Act(play, _) => play.scroll().or(self.using),
            _ => None,
        };
        if let Some(item) = item {
            return Some((ITEMS[item].icon, skills::Name::Given(ITEMS[item].name)));
        }
        let skill = self.doing.as_ref().filter(|_| self.busy())?.skill;
        let icon = ITEMS[skills::scroll_of(skill)].icon;
        (!rich::has_icons(&self.message)).then(|| (icon, skills::def(skill).name))
    }

    /// Whether something's being done, or has just been.
    pub(super) fn busy(&self) -> bool {
        matches!(self.phase, Phase::Hop(_) | Phase::Act(..) | Phase::Show(_))
    }

    /// How much higher than at the edge what's over a message there is.
    fn over_message(&self, size: Size) -> i32 {
        match self.message.is_empty() {
            true => 0,
            false => self.message_lines(size, &self.message, false).0.size.height as i32 + 1,
        }
    }

    /// What Scan sees in monster `e`: its HP, its element, what there still
    /// is to steal, what it may drop, and what's said of it, in a window as
    /// wide as the screen.
    pub(super) fn scan_box<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        e: usize,
    ) -> Result<(), D::Error> {
        let enemy = &self.enemies[e];
        let def = enemy.def;
        let mut text: heapless::Vec<heapless::String<96>, 7> = heapless::Vec::new();
        let mut line = heapless::String::new();
        let _ = write!(line, "{} HP {}/{}", def.name, enemy.hp, enemy.max_hp);
        let _ = text.push(line);
        if let Some((affinity, spell)) = def.element {
            let mut line = heapless::String::new();
            let _ = match affinity {
                Affinity::Immune => write!(line, "Immune to {}", spell.name()),
                Affinity::Absorb => write!(line, "Absorbs {}", spell.name()),
            };
            let _ = text.push(line);
        }
        text.extend(self.loot(e).into_iter().filter(|line| !line.is_empty()));
        let size = d.bounding_box().size;
        let mut area = message_window(size, 4, self.panel_top);
        area.size.width = size.width - 2 * area.top_left.x as u32;
        let columns = ((area.size.width - 10) / CHAR.width).max(1) as usize;
        for about in lines(def.about, columns) {
            let mut line = heapless::String::new();
            let _ = line.push_str(about);
            let _ = text.push(line);
        }
        area.size.height = text.len() as u32 * CHAR.height + 8;
        area.top_left.y = edge(size, area.size.height, self.panel_top);
        ui::window(d, &area)?;
        // What doesn't fit scrolls by.
        let width = area.size.width - 10;
        for (i, line) in text.iter().enumerate() {
            let start = area.top_left + Point::new(5, 4 + i as i32 * CHAR.height as i32);
            let offset = ui::marquee_offset(rich::width(line), width, self.tick.into());
            let mut row = d.clipped(&Rectangle::new(start, Size::new(width, CHAR.height)));
            rich::draw(&mut row, line, start - Point::new(offset, 0), CHAR.height)?;
        }
        Ok(())
    }

    /// What there still is to steal from monster `e`, and what it may drop, a
    /// line each, empty for nothing.
    pub(super) fn loot(&self, e: usize) -> [heapless::String<96>; 2] {
        let enemy = &self.enemies[e];
        let drops = enemy.def.ops.iter().filter_map(|op| match *op {
            Op::Drop { item, .. } => Some(item),
            _ => None,
        });
        let steals = enemy.steals.iter().map(|&(item, _)| item);
        let line = |what: &str, items: heapless::Vec<u16, 8>| {
            let mut line = heapless::String::new();
            for (n, &item) in items.iter().enumerate() {
                let before = if n > 0 { ", " } else { what };
                let _ = write!(line, "{before}{}", ITEMS[usize::from(item)].name);
            }
            line
        };
        [
            line("Steal: ", steals.collect()),
            line("Drops: ", drops.take(8).collect()),
        ]
    }

    /// Where `skill` is among `member`'s spells, for the cursor.
    pub(super) fn skill_cursor(&self, party: &Party, member: usize, skill: usize) -> usize {
        // Copied, it's by what copies it that it was picked.
        let skill = self.miming.unwrap_or(skill);
        let spells = skill_list(party, member);
        let listed = |&(s, _, with): &Listed| s == skill && (with.is_none() || with == self.with);
        spells.iter().position(listed).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{assets::MAPS, shots::Screen};

    /// Whoever a script fights has a face in the turn order, a cat too.
    #[test]
    fn animals_have_faces() {
        let animal = |sprite: &Sprite| matches!(sprite, Sprite::Animal(..));
        let sprites = MAPS.iter().flat_map(|map| map.npcs).map(|npc| npc.sprite);
        for sprite in sprites.filter(animal) {
            let mut screen = Screen(std::vec![Rgb565::BLACK; 240 * 240]);
            draw_face(&mut screen, sprite, Point::zero()).unwrap();
            assert!(screen.0.iter().any(|&c| c != Rgb565::BLACK));
        }
    }
}
