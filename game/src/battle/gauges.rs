//! The bars under the party: their HP, and their MP while something would
//! give some. What someone would get blinks at its end, and fills up once
//! they do, so there's no window for it.

use super::*;
use crate::scaled;

/// How many ticks a bar takes to fill from empty.
const FILLS: u16 = 70;
/// How often what's to come blinks, in ticks.
const BLINK: u16 = 10;

const MP: Rgb565 = Rgb565::new(5, 20, 27);
const COMING_MP: Rgb565 = Rgb565::new(17, 52, 31);

/// What a party member's bars show.
#[derive(Clone, Copy, Debug)]
pub(super) struct Gauge {
    /// HP and MP as far as the bars are filled: after those they have, as
    /// long as they've just been given some.
    hp: u16,
    mp: u16,
    /// What's being chosen for them would bring them to, or does, till it's
    /// done.
    coming: Option<Coming>,
}

/// So much of HP or MP after something that gives some.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Coming {
    Hp(u16),
    Mp(u16),
}

impl Gauge {
    /// Shows what they have, whatever it is.
    pub(super) const NEW: Self = Self {
        hp: u16::MAX,
        mp: u16::MAX,
        coming: None,
    };
}

impl Battle {
    /// A tick of the bars: they fill up to what the party has, and drop to
    /// it at once.
    pub(super) fn fill_gauges(&mut self, party: &Party) {
        let playing = matches!(self.phase, Phase::Act(..));
        for (m, stats) in party.iter().enumerate() {
            // Kept till it's landed, and the MP's bar till it's full.
            let coming = match (self.coming(m, party), self.gauges[m].coming) {
                (None, was) if playing => was,
                (None, was @ Some(Coming::Mp(_))) if self.gauges[m].mp < stats.mp => was,
                (coming, _) => coming,
            };
            let gauge = &mut self.gauges[m];
            gauge.coming = coming;
            for (shown, now, most) in [
                (&mut gauge.hp, stats.hp, stats.most_hp()),
                (&mut gauge.mp, stats.mp, stats.most_mp()),
            ] {
                *shown = shown.saturating_add(most.div_ceil(FILLS)).min(now);
            }
        }
    }

    /// What what's being chosen now would bring party member `m` to, if it's
    /// for them and gives HP or MP.
    fn coming(&self, m: usize, party: &Party) -> Option<Coming> {
        let stats = &party[m];
        match self.phase {
            Phase::ItemTarget {
                item,
                who: Fighter::Party(who),
            } if who == m || ITEMS[item].for_all() => {
                let (_, _, after) = stats.effect_of(item)?;
                match ITEMS[item].effect {
                    Effect::Mp(_) => Some(Coming::Mp(after)),
                    _ if in_bars(item) => Some(Coming::Hp(after)),
                    _ => None,
                }
            }
            Phase::SkillTarget { skill, member } if (member == m || at_all(skill)) => {
                let Fighter::Party(caster) = self.turn else {
                    return None;
                };
                let after = match skills::def(skill).kind {
                    Kind::Recall { .. } if fallen(party) & 1 << m != 0 => stats.most_hp(),
                    // Healing doesn't reach the fallen.
                    _ if stats.hp == 0 => return None,
                    _ if skills::mends(skill) => {
                        let heal = skills::duet_power(party, caster, skill, self.with)?;
                        stats.hp.saturating_add(heal)
                    }
                    _ if heals(skill) => {
                        let spells = party[caster].spells();
                        let (_, progress) = *spells.iter().find(|&&(s, _)| s == skill)?;
                        (stats.hp).saturating_add(party[caster].power(skill, progress))
                    }
                    _ => return None,
                };
                Some(Coming::Hp(after.min(stats.most_hp())))
            }
            _ => None,
        }
    }

    /// The bars of party member `m`, `at` the middle of their top.
    pub(super) fn draw_gauge<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        m: usize,
        stats: &Stats,
        at: Point,
    ) -> Result<(), D::Error> {
        let gauge = self.gauges[m];
        // Blinking only while it's a choice.
        let lit = matches!(self.phase, Phase::Act(..)) || (self.tick / BLINK).is_multiple_of(2);
        let shown = |shown: u16, now: u16, after: u16| {
            let shown = shown.min(now);
            (shown, now.max(if lit { after } else { shown }))
        };
        let after = match gauge.coming {
            Some(Coming::Hp(after)) => after,
            _ => 0,
        };
        let (hp, to) = shown(gauge.hp, stats.hp, after);
        let most = stats.most_hp();
        match stats.at_limit() {
            // All the colours, darker where it's empty.
            true => {
                let mut d = ui::Rainbow::new(d, 14);
                let inside = (WHITE, scaled::mix(WHITE, Rgb565::BLACK, 6));
                draw_bar_on(&mut d, at, (hp, to, most), inside, DARK)?;
            }
            false => draw_bar(d, at, (hp, to, most), health_colors(hp, to, most))?,
        }
        if let Some(Coming::Mp(after)) = gauge.coming {
            let (mp, to) = shown(gauge.mp, stats.mp, after);
            let below = at + Point::new(0, BAR.height as i32 - 1);
            draw_bar(d, below, (mp, to, stats.most_mp()), (MP, COMING_MP))?;
        }
        Ok(())
    }

    /// How far party member `m`'s bars are filled, HP and MP, and what's to
    /// come.
    #[cfg(test)]
    pub(crate) fn gauge(&self, m: usize) -> (u16, u16, Option<u16>) {
        let Gauge { hp, mp, coming } = self.gauges[m];
        let coming = coming.map(|coming| match coming {
            Coming::Hp(n) | Coming::Mp(n) => n,
        });
        (hp, mp, coming)
    }
}

/// Whether the bars show all `item` does for someone but its boost: it gives
/// them HP or MP.
pub(super) fn in_bars(item: usize) -> bool {
    matches!(
        ITEMS[item].effect,
        Effect::Heal(_) | Effect::HealFull | Effect::HealAll(_) | Effect::Revive(_) | Effect::Mp(_)
    )
}

/// How big a bar is, its edge too: as wide as a sprite but a pixel at its
/// sides, so neighbours' don't touch.
const BAR: Size = Size::new(14, 4);

/// The colours of `hp` HP of `max`, and of what's to come up to `to`: green,
/// yellow below a half, red below a quarter, each as it'd be, what's to come a
/// little paler.
fn health_colors(hp: u16, to: u16, max: u16) -> (Rgb565, Rgb565) {
    let color = |hp: u16| match u32::from(hp) * 4 / u32::from(max.max(1)) {
        0 => ui::RED,
        1 => ui::YELLOW,
        _ => ui::GREEN,
    };
    (color(hp), scaled::mix(color(to), WHITE, 5))
}

/// A health bar centred on `at`, its top.
pub(crate) fn draw_health<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    hp: u16,
    max: u16,
) -> Result<(), D::Error> {
    draw_bar(d, at, (hp, hp, max), health_colors(hp, hp, max))
}

/// Someone's HP and MP, a bar under the other, centred on `at`, their top.
pub(crate) fn draw_bars<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    stats: &Stats,
) -> Result<(), D::Error> {
    draw_health(d, at, stats.hp, stats.most_hp())?;
    let below = at + Point::new(0, BAR.height as i32 - 1);
    let mp = (stats.mp, stats.mp, stats.most_mp());
    draw_bar(d, below, mp, (MP, COMING_MP))
}

/// Where there's nothing in a bar that's a rainbow.
const DARK: Rgb565 = Rgb565::new(11, 22, 11);

/// A bar centred on `at`, its top, filled as far as `now` in the first
/// colour, then as far as `to` in the second, a pixel at least; full, it's
/// `most`.
fn draw_bar<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    filled: (u16, u16, u16),
    colors: (Rgb565, Rgb565),
) -> Result<(), D::Error> {
    draw_bar_on(d, at, filled, colors, Rgb565::BLACK)
}

/// The same, `empty` where there's nothing in it.
fn draw_bar_on<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    at: Point,
    (now, to, most): (u16, u16, u16),
    (color, coming): (Rgb565, Rgb565),
    empty: Rgb565,
) -> Result<(), D::Error> {
    let frame = Rectangle::new(at - Point::new(BAR.width as i32 / 2, 0), BAR);
    d.fill_solid(&frame, Rgb565::BLACK)?;
    let inside = BAR - Size::new(2, 2);
    let filled = |n: u16| (u32::from(n) * inside.width).div_ceil(u32::from(most.max(1)));
    let end = filled(to).min(inside.width);
    let start = match to > now {
        true => filled(now).min(end.saturating_sub(1)),
        false => end,
    };
    let part = |from: u32, to: u32| {
        let corner = frame.top_left + Point::new(1 + from as i32, 1);
        Rectangle::new(corner, Size::new(to - from, inside.height))
    };
    d.fill_solid(&part(0, start), color)?;
    d.fill_solid(&part(start, end), coming)?;
    d.fill_solid(&part(end, inside.width), empty)
}
