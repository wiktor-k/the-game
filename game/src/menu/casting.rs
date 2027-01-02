//! Skills from the menu: the Skills tab, healing with them, and who casts
//! what on the map.

use super::*;

impl Menu {
    /// Whether party member `stats` can cast `skill` here, learnt.
    pub(super) fn castable(&self, stats: &Stats, skill: usize) -> bool {
        match self.sneak {
            Some(no_card) => {
                let card = skills::def(skill).kind == Kind::Card;
                stats.hp > 0
                    && stats.affords(stats.price(skill, None))
                    && !(card && no_card.is_some())
            }
            None => can_cast(
                self.spells.as_deref().unwrap_or_default(),
                stats,
                skill,
                self.need,
            ),
        }
    }

    /// The spells to cast, of everyone: up and down choose, A casts one that
    /// does something here and that its caster has the MP for; B (or X)
    /// gives up.
    pub(super) fn choose_cast(&mut self, pressed: Buttons, party: &[Stats]) -> Action {
        if pressed.b || pressed.x {
            return Action::Picked(None);
        }
        let casts = casts(party, self.sneak.is_some());
        if pressed.a {
            return match casts.get(self.cursor) {
                Some(&(m, skill)) if self.castable(&party[m], skill) => Action::Cast(m, skill),
                // Card at a monster it won't do on: why.
                Some(&(_, skill)) if skills::def(skill).kind == Kind::Card => {
                    if let Some(Some(why)) = self.sneak {
                        self.say(format_args!("{why}"));
                    }
                    Action::Play(Sfx::Denied)
                }
                _ => Action::Play(Sfx::Denied),
            };
        }
        let before = self.cursor;
        self.cursor = ui::step(self.cursor, pressed, casts.len());
        match self.cursor != before {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
    }

    /// The Skills tab with the cursor on `row`: up and down move it over
    /// the skills, left and right go to the others with skills, A on a
    /// skill that can be used here uses it, or casts it at what's ahead as Y
    /// would, Y shows all about it; B goes
    /// back.
    pub(super) fn choose_skill(&mut self, pressed: Buttons, party: &[Stats], row: usize) -> Action {
        if pressed.b {
            self.skill_row = None;
            return Action::Play(Sfx::Close);
        }
        let members: heapless::Vec<usize, ALONG> = skilled(party).collect();
        let at = members.iter().position(|&m| m == self.member).unwrap_or(0);
        let rows = |member: usize| {
            skill_lines(party, member)
                .iter()
                .filter(|l| l.row())
                .count()
        };
        if (pressed.left || pressed.right) && members.len() > 1 {
            let n = members.len();
            self.member = members[(at + if pressed.right { 1 } else { n - 1 }) % n];
            self.skill_row = Some(row.min(rows(self.member).saturating_sub(1)));
            return Action::Play(Sfx::Cursor);
        }
        let Some(stats) = party.get(self.member) else {
            self.skill_row = None;
            return Action::None;
        };
        let chosen = ui::step(row, pressed, rows(self.member));
        self.skill_row = Some(chosen);
        // Y: all about a spell, or a double.
        let lines = skill_lines(party, self.member);
        let about = match lines.iter().filter(|l| l.row()).nth(chosen) {
            Some(SkillLine::Double(double, with)) => About::Double(*double, *with),
            _ => About::Spell(chosen),
        };
        if pressed.y {
            (self.details, self.scrolled, self.about) = (true, Scrolled::default(), about);
            return Action::Play(Sfx::Open);
        }
        if pressed.a {
            return match self.skill_at(stats) {
                Some((skill, _)) if is_redeem(skill) && usable_here(stats, skill, None) => {
                    Action::Redeem(self.member, skill)
                }
                Some((skill, progress)) if usable_here(stats, skill, progress) => {
                    self.target = Some(self.member);
                    Action::Play(Sfx::Open)
                }
                Some((skill, None)) if self.casts_ahead(stats, skill) => {
                    Action::CastAhead(self.member, skill)
                }
                _ => Action::Play(Sfx::Denied),
            };
        }
        match chosen != row {
            true => Action::Play(Sfx::Cursor),
            false => Action::None,
        }
    }

    /// The skill with the cursor in the Skills tab, if it's on one.
    pub(crate) fn skill_at(&self, stats: &Stats) -> Option<(usize, Option<Progress>)> {
        stats.spells().get(self.skill_row?).copied()
    }

    /// Whether `stats`, whose tab is up, could cast `skill` at what's ahead right
    /// here: not waiting somewhere.
    pub(super) fn casts_ahead(&self, stats: &Stats, skill: usize) -> bool {
        let Ahead {
            skills: ahead,
            need,
            ..
        } = &self.ahead;
        let pays = need.free(skill) || stats.affords(stats.price(skill, None));
        let walks = self.member < MAX_PARTY;
        walks && stats.hp > 0 && pays && ahead.contains(&(skills::base(skill) as u16))
    }

    /// Who the skill with the cursor heals: up and down choose, A heals,
    /// B goes back; one that heals everyone, A heals those standing. After
    /// the party, what's ahead, if it takes it: healing, or ripening.
    pub(super) fn choose_healed(
        &mut self,
        pressed: Buttons,
        party: &mut [Stats],
        target: usize,
    ) -> Action {
        let skill = party
            .get(self.member)
            .and_then(|stats| self.skill_at(stats));
        let Some((skill, None)) = skill else {
            self.target = None;
            return Action::None;
        };
        if pressed.b {
            self.target = None;
            self.message_ticks = 0;
            return Action::Play(Sfx::Close);
        }
        let all = skills::heals_all(skill);
        let ahead = self.casts_ahead(&party[self.member], skill);
        let rows = party.len() + usize::from(ahead);
        let chosen = if all {
            target
        } else {
            ui::step(target.min(rows - 1), pressed, rows)
        };
        self.target = Some(chosen);
        if !pressed.a {
            return match chosen != target {
                true => Action::Play(Sfx::Cursor),
                false => Action::None,
            };
        }
        if chosen == party.len() {
            return Action::CastAhead(self.member, skill);
        }
        let healer = &party[self.member];
        let (cost, power) = (healer.cost(skill, None), healer.power(skill, None));
        if all {
            let gives = |s: &Stats| match s.hp {
                0 => 0,
                hp => hp.saturating_add(power).min(s.most_hp()) - hp,
            };
            let total: u16 = party.iter().map(gives).sum();
            let why = match () {
                _ if healer.mp < cost => "Not enough MP.",
                _ if total == 0 => "HP is full.",
                _ => "",
            };
            if !why.is_empty() {
                self.say(format_args!("{why}"));
                return Action::Play(Sfx::Denied);
            }
            for stats in party.iter_mut() {
                stats.hp += gives(stats);
            }
            party[self.member].mp -= cost;
            party[self.member].lean_with(skill, skills::CAST_STEP);
            self.say(format_args!("+{total} HP"));
            return Action::Play(Sfx::Heal);
        }
        let healed = &party[chosen];
        let after = healed.hp.saturating_add(power).min(healed.most_hp());
        let why = match () {
            _ if healer.mp < cost => "Not enough MP.",
            _ if healed.hp == 0 => "Needs reviving first.",
            _ if after == healed.hp => "HP is full.",
            _ => "",
        };
        if !why.is_empty() {
            self.say(format_args!("{why}"));
            return Action::Play(Sfx::Denied);
        }
        self.say(format_args!("+{} HP", after - healed.hp));
        party[chosen].hp = after;
        party[self.member].mp -= cost;
        party[self.member].lean_with(skill, skills::CAST_STEP);
        Action::Play(Sfx::Heal)
    }
}

/// The spells those walking know, all learnt: whose and which, in order.
pub fn casts(
    party: &[Stats],
    sneak: bool,
) -> heapless::Vec<(usize, usize), { MAX_PARTY * skills::MOST_SPELLS }> {
    let mut casts = heapless::Vec::new();
    for (m, stats) in party.iter().enumerate().take(MAX_PARTY) {
        for (skill, progress) in stats.spells() {
            let kind = skills::def(skill).kind;
            // On the map one out of runes does what it is at heart.
            let heart = skills::def(skills::base(skill)).kind;
            let listed = match sneak {
                // At a monster: what hurts it, takes from it or catches it,
                // one person's (no doubles).
                true => {
                    matches!(
                        kind,
                        Kind::Spell(..)
                            | Kind::Void(_)
                            | Kind::Wild(..)
                            | Kind::Sap(_)
                            | Kind::Tech(..)
                            | Kind::Steal
                            | Kind::Card
                    ) || matches!(kind, Kind::Star { .. }) && !skills::on_party(skill)
                }
                // Techniques, Card, Call and mastered skills beside their plain
                // ones are for battles (Card★ from the Skills tab).
                false => !matches!(
                    heart,
                    Kind::Tech(..)
                        | Kind::Void(_)
                        | Kind::Wild(..)
                        | Kind::Charge { .. }
                        | Kind::Stance(_)
                        | Kind::Star { .. }
                        | Kind::Card
                        | Kind::Call
                        | Kind::Wake { .. }
                        | Kind::Recall { .. }
                        | Kind::Mime { .. }
                        | Kind::Cover
                        | Kind::Forage
                        | Kind::Redeem { .. }
                ),
            };
            if progress.is_none() && listed {
                let _ = casts.push((m, skill));
            }
        }
    }
    casts
}

/// What casting from [`Menu::cast`] needs of the caster.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Need {
    /// The spell's MP.
    #[default]
    Mp,
    /// The spell's MP, but nothing for Scan★, letting go what it revealed.
    LetGo,
    /// The spell's MP, but nothing for this one: Steal, only to look.
    But(u16),
}

impl Need {
    /// Whether `skill` costs nothing.
    pub fn free(self, skill: usize) -> bool {
        match self {
            Need::Mp => false,
            Need::LetGo => crate::assets::REVEAL_SPELLS.contains(&(skill as u16)),
            Need::But(free) => usize::from(free) == skill,
        }
    }
}

/// Whether `stats`, who know `skill`, can cast it here, one of `spells`,
/// as `need` asks.
pub(super) fn can_cast(spells: &[u16], stats: &Stats, skill: usize, need: Need) -> bool {
    spells.contains(&(skills::base(skill) as u16))
        && (need.free(skill) || stats.mp >= stats.cost(skill, None))
}

/// Whether `skill` does something in the menu, healing, and `stats` know
/// it and have the MP.
pub(super) fn usable_here(stats: &Stats, skill: usize, progress: Option<Progress>) -> bool {
    let here = skills::heals(skill) || is_redeem(skill);
    here && progress.is_none() && stats.mp >= stats.cost(skill, None)
}

pub(super) fn is_redeem(skill: usize) -> bool {
    matches!(skills::def(skill).kind, Kind::Redeem { .. })
}

/// Who of the party the Skills tab is for: those who know a spell, or are
/// learning one.
pub(super) fn skilled(party: &[Stats]) -> impl Iterator<Item = usize> + '_ {
    (0..party.len()).filter(move |&i| !party[i].spells().is_empty())
}

/// A line of the Skills tab: a spell they know or are learning, then for
/// each of the others who'd do doubles with them a section, "with Rin",
/// and those doubles.
#[derive(Clone, Copy, Debug)]
pub(super) enum SkillLine {
    Spell(usize, Option<Progress>),
    With(usize),
    /// A double, and who does it with them.
    Double(usize, usize),
}

impl SkillLine {
    /// Whether the cursor goes on it: not on a section.
    pub(super) fn row(self) -> bool {
        !matches!(self, SkillLine::With(_))
    }

    pub(super) fn height(self) -> i32 {
        match self {
            SkillLine::With(_) => CHAR.height as i32 + 2,
            _ => ROW + 1,
        }
    }
}

/// As many as there can be: all they know, and for each of the others a few doubles.
const LINES: usize = skills::MOST_SPELLS + 8 * ALONG;

/// The lines of party member `m`'s Skills tab, each list cheapest first.
pub(super) fn skill_lines(party: &[Stats], m: usize) -> heapless::Vec<SkillLine, LINES> {
    let mut lines = heapless::Vec::new();
    let Some(stats) = party.get(m) else {
        return lines;
    };
    let spells = stats.spells().into_iter();
    lines.extend(spells.map(|(skill, progress)| SkillLine::Spell(skill, progress)));
    for partner in (0..party.len()).filter(|&p| p != m) {
        let with = |&d: &usize| skills::pair(party, m, d, Some(partner)).is_some();
        let mut doubles: heapless::Vec<usize, { crate::assets::SKILL_COUNT }> =
            (0..crate::assets::SKILL_COUNT).filter(with).collect();
        if doubles.is_empty() {
            continue;
        }
        doubles.sort_unstable_by_key(|&d| skills::by_mp(d));
        let _ = lines.push(SkillLine::With(partner));
        for double in doubles {
            let _ = lines.push(SkillLine::Double(double, partner));
        }
    }
    lines
}
