//! Limit breaks: what each of the party does once their gauge is full, by an
//! input of its own, a part at a time as it's done right; and what fills the
//! gauge.

use super::*;
use crate::{
    dialogue::LOOK,
    items::{FilledBy, Input, LimitDef},
    scaled::{Dim, Scaled},
};

/// How long it takes them to get there, and to be back after, in ticks.
const LEAD: u16 = 24;
const TAIL: u16 = 40;
/// How long A may be mashed for.
const MASH: u16 = 180;
/// How many arrows there are to copy, and how long for.
const STEPS: usize = 8;
const STEPS_TIME: u16 = 300;
/// When each bell rings, and how early or late A may be.
const BELLS: [u16; 6] = [26, 62, 98, 122, 146, 194];
const IN_TIME: u16 = 9;
/// How long after the last part what's done if all were right comes.
const FINALE: u16 = 18;
/// How long a blow shows on whoever strikes it, and how far in it takes them.
const BLOW: u16 = 6;
const JAB: i32 = 4;

/// A limit break being done.
pub(super) struct Doing {
    /// Whose, and at which monster, unless it's for the party.
    member: usize,
    def: &'static LimitDef,
    foe: usize,
    /// The arrows to copy: 0 to 3, as `defs::BUTTONS` has them.
    steps: [u8; STEPS],
    /// How many of its parts have been tried, and which were right, a bit
    /// each.
    tried: usize,
    right: u16,
    /// When the last right one was.
    last: Option<u16>,
    /// When the finale comes, if all were right, and when it's all over.
    finale: Option<u16>,
    end: Option<u16>,
}

impl Doing {
    /// How many of its parts were right.
    fn count(&self) -> u32 {
        self.right.count_ones()
    }

    /// Part `n` tried at `t`, right or not.
    fn tried(&mut self, t: u16, right: bool) {
        if right {
            self.right |= 1 << self.tried;
            self.last = Some(t);
        }
        self.tried += 1;
    }

    /// Nothing more to do from `t` on: over soon, after the finale if all
    /// `parts` were right.
    fn close(&mut self, t: u16, parts: usize) {
        if self.end.is_none() {
            let all = self.count() as usize == parts;
            self.finale = all.then_some(t + FINALE);
            self.end = Some(t + TAIL + if all { FINALE } else { 0 });
        }
    }
}

impl Battle {
    /// Party member `m` lost `damage` HP: what that fills, theirs or the
    /// others'.
    pub(crate) fn strain(&mut self, m: usize, damage: u16, party: &mut Party) {
        let share = u32::from(damage) * 100 / u32::from(party[m].most_hp().max(1));
        for other in 0..party.len() {
            let fills = match party[other].limit_break().map(|limit| limit.by) {
                Some(FilledBy::Hurt) if other == m => share,
                // There are two others, as a rule.
                Some(FilledBy::Others) if other != m => share * 2 / 3,
                _ => 0,
            };
            self.fill(other, fills, party);
        }
    }

    /// Party member `m` spent `mp` MP.
    pub(crate) fn strive(&mut self, m: usize, mp: u16, party: &mut Party) {
        if party[m]
            .limit_break()
            .is_some_and(|l| l.by == FilledBy::Magic)
        {
            let share = u32::from(mp) * 50 / u32::from(party[m].most_mp().max(1));
            self.fill(m, share, party);
        }
    }

    /// Party member `m`'s gauge fuller by so much: a sparkle and a sound as
    /// it fills up.
    fn fill(&mut self, m: usize, by: u32, party: &mut Party) {
        if party[m].fill_limit(by) {
            self.chime = self.aside(ANIM_LIMIT, Fighter::Party(m), 1 << m);
        }
    }

    /// Animation `anim` plays over those in `at`, on `who`'s side, beside
    /// whatever else does; the sound it starts with.
    pub(super) fn aside(&mut self, anim: usize, who: Fighter, at: u8) -> Option<Sfx> {
        let (phase, sound) = self.stage_at(anim, (who, who), at, Impact::Aid);
        if let Phase::Act(played, _) = phase {
            if self.asides.is_full() {
                self.asides.remove(0);
            }
            let _ = self.asides.push((played, self.tick));
        }
        sound
    }

    /// Whether that of whoever's turn it is is for the party.
    pub(super) fn limit_helps(&self, party: &Party) -> bool {
        let Fighter::Party(m) = self.turn else {
            return false;
        };
        let limit = party[m].limit_break();
        limit.is_some_and(|limit| limit.input == Input::Bells)
    }

    /// Party member `m`'s begins, at monster `foe`, or for everyone.
    pub(super) fn begin_limit(&mut self, m: usize, foe: usize, party: &mut Party) -> Option<Sfx> {
        let def = party[m].limit_break()?;
        party[m].limit = Some(0);
        self.message.clear();
        let steps = core::array::from_fn(|_| (self.roll() % 4) as u8);
        self.limit = Some(Doing {
            member: m,
            def,
            foe,
            steps,
            tried: 0,
            right: 0,
            last: None,
            finale: None,
            end: None,
        });
        self.phase = Phase::Limit(0);
        self.aside(ANIM_LIMIT, Fighter::Party(m), 1 << m)
    }

    /// A tick of it, `t` in, with buttons newly `pressed`.
    pub(super) fn limit_on(
        &mut self,
        t: u16,
        pressed: Buttons,
        party: &mut Party,
        npcs: &mut [Npc],
    ) -> Option<Sfx> {
        self.phase = Phase::Limit(t);
        let mut doing = self.limit.take()?;
        let on = t.checked_sub(LEAD).filter(|_| doing.end.is_none());
        let mut sound = None;
        match (doing.def.input, on) {
            (Input::Mash, Some(on)) => {
                if pressed.a {
                    doing.last = Some(t);
                    doing.tried += 1;
                    sound = self.limit_blow(&doing, 1 << doing.foe, party);
                }
                if on >= MASH {
                    doing.close(t, usize::MAX);
                }
            }
            (Input::Steps, Some(on)) => {
                let arrows = [pressed.down, pressed.left, pressed.right, pressed.up];
                if let Some(arrow) = arrows.iter().position(|&a| a) {
                    let right = arrow == usize::from(doing.steps[doing.tried]);
                    doing.tried(t, right);
                    sound = match right {
                        true => self.limit_blow(&doing, 1 << doing.foe, party),
                        false => Some(Sfx::Denied),
                    };
                }
                if doing.tried == STEPS || on >= STEPS_TIME {
                    doing.close(t, STEPS);
                }
            }
            (Input::Bells, Some(on)) => {
                let bell = BELLS[doing.tried];
                let in_time = on.abs_diff(bell) <= IN_TIME;
                // Too early is that one missed, so no mashing.
                if pressed.a {
                    doing.tried(t, in_time);
                    sound = match in_time {
                        true => self.limit_bell(&doing, party),
                        false => Some(Sfx::Denied),
                    };
                } else if on > bell + IN_TIME {
                    doing.tried(t, false);
                }
                if doing.tried == BELLS.len() {
                    doing.close(t, BELLS.len());
                }
            }
            _ => {}
        }
        if doing.finale == Some(t) {
            doing.last = Some(t);
            sound = match doing.def.input {
                Input::Bells => self.limit_rises(&doing, party),
                _ => {
                    self.flash = FLASH_TICKS;
                    let all = self.targets().fold(0, |mask, e| mask | 1 << e);
                    self.limit_blow(&doing, all, party)
                }
            };
        }
        if doing.end == Some(t) {
            let (phase, next) = self.next_fall(Fighter::Party(doing.member), party, npcs);
            self.phase = phase;
            return sound.or(next);
        }
        self.limit = Some(doing);
        sound
    }

    /// A blow of it at the monsters in `at`; none, if they've all fallen.
    fn limit_blow(&mut self, doing: &Doing, at: u8, party: &mut Party) -> Option<Sfx> {
        if at == 0 {
            return None;
        }
        let who = Fighter::Party(doing.member);
        for e in (0..self.enemies.len()).filter(|e| at & 1 << e != 0) {
            let damage = self.tech_damage(doing.member, e, doing.def.power, party);
            self.land(who, Fighter::Enemy(e), (damage, None), party);
        }
        let anim = match doing.def.input {
            Input::Mash => ANIM_FIST,
            _ => ANIM_STEP,
        };
        let first = Fighter::Enemy(at.trailing_zeros() as usize);
        self.aside(anim, first, at)
    }

    /// A bell of it, rung in time: everyone standing has so much of their HP
    /// and MP back.
    fn limit_bell(&mut self, doing: &Doing, party: &mut Party) -> Option<Sfx> {
        let share = |most: u16| (u32::from(most) * u32::from(doing.def.power)).div_ceil(100) as u16;
        let standing = standing(party);
        for m in (0..party.len()).filter(|m| standing & 1 << m != 0) {
            let stats = &mut party[m];
            let (hp, mp) = (share(stats.most_hp()), share(stats.most_mp()));
            stats.hp = (stats.hp + hp).min(stats.most_hp()).max(stats.hp);
            stats.mp = (stats.mp + mp).min(stats.most_mp()).max(stats.mp);
            self.popup(self.over(Fighter::Party(m)), hp, Number::Hp);
            self.popup(self.over(Fighter::Party(m)), mp, Number::Mp);
        }
        self.aside(ANIM_BELL, Fighter::Party(doing.member), standing)
    }

    /// Every bell was: the fallen get up with what the bells gave the others,
    /// and everyone has Regen.
    fn limit_rises(&mut self, doing: &Doing, party: &mut Party) -> Option<Sfx> {
        for m in 0..party.len() {
            let (who, stats) = (Fighter::Party(m), &mut party[m]);
            if stats.hp == 0 && stats.called.is_none() {
                let all = u32::from(doing.def.power) * BELLS.len() as u32;
                let hp = (u32::from(stats.most_hp()) * all / 100) as u16;
                stats.hp = hp.clamp(1, stats.most_hp());
                let hp = stats.hp;
                self.popup(self.over(who), hp, Number::Hp);
                self.wait[Self::slot(who)] = self.delay(who, party);
            }
            if party[m].hp > 0 {
                self.give_boost(who, Boost::Regen, false);
            }
        }
        self.aside(ANIM_RISE, Fighter::Party(doing.member), standing(party))
    }

    /// How `who` looks while one's done, `t` ticks in.
    pub(super) fn look_limit(
        &self,
        look: &mut Look,
        who: Fighter,
        t: u16,
        kind: Option<&MonsterDef>,
    ) {
        let Some(doing) = &self.limit else {
            return;
        };
        let since = doing.last.map(|last| t - last);
        let blow = since.is_some_and(|since| since < BLOW);
        let (by, foe) = (Fighter::Party(doing.member), Fighter::Enemy(doing.foe));
        if who != by {
            let all = doing.finale.is_some_and(|finale| t >= finale);
            let hit = match who {
                Fighter::Enemy(_) => doing.def.input != Input::Bells && (who == foe || all),
                Fighter::Party(_) => false,
            };
            if let (true, Some(last)) = (hit, doing.last) {
                self.flinch(look, (t, last), kind);
            }
            return;
        }
        if doing.def.input == Input::Bells {
            look.pose = if blow || t < LEAD {
                Pose::Cheer
            } else {
                Pose::Stand
            };
            return;
        }
        // Beside it, there and back; stepping, on the other side after each
        // cut.
        let (from, to) = (self.middle(by), self.middle(foe));
        let d = to - from;
        let short = d * sweep::SHORT / sweep::len(d).max(1);
        let (near, far) = (d - short, d + short);
        let crossed = doing.def.input == Input::Steps && doing.count() % 2 == 1;
        let (stands, was) = if crossed { (far, near) } else { (near, far) };
        let mut at = match (doing.def.input, since) {
            (Input::Steps, Some(since)) if since < BLOW => {
                look.trail = [2, 4].map(|ago| {
                    let then = sweep::lerp(was, stands, since.saturating_sub(ago), BLOW);
                    Some(look.offset + then)
                });
                sweep::lerp(was, stands, since, BLOW)
            }
            (Input::Mash, Some(0..2)) => stands + short * JAB / sweep::SHORT,
            _ => stands,
        };
        if t < LEAD {
            at = sweep::lerp(Point::zero(), near, t, LEAD);
            look.walk = u32::from(t) + 1;
        }
        if let Some(left) = doing.end.map(|end| end - t).filter(|&left| left < LEAD / 2) {
            at = sweep::lerp(Point::zero(), stands, left, LEAD / 2);
        }
        look.offset += at;
        look.face = Some(Dir::towards(at, d));
        look.pose = match (blow, doing.end) {
            (true, _) => Pose::Attack,
            (_, Some(_)) => Pose::Stand,
            _ => Pose::Raise,
        };
    }

    /// The field turns dark blue while one's done.
    pub(super) fn limit_wash(&self, t: u16) -> Option<Wash> {
        let left = self
            .limit
            .as_ref()?
            .end
            .map_or(u16::MAX, |end| end.saturating_sub(t));
        Some(Wash {
            colour: [70, 60, 150],
            by: t.min(left).min(crate::weather::WASHED),
        })
    }

    /// What A does in one being done, in a word, if it's A that does it.
    pub(crate) fn limit_word(&self) -> Option<&'static str> {
        match self.limit.as_ref()?.def.input {
            Input::Mash => Some("HIT"),
            Input::Steps => None,
            Input::Bells => Some("RING"),
        }
    }

    /// What there is to do, along the bottom: how long there's left and the
    /// blows so far; the arrows to copy; or the bells, and a line that comes
    /// to each as it rings.
    pub(super) fn draw_limit<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
    ) -> Result<(), D::Error> {
        let (Phase::Limit(t), Some(doing)) = (self.phase, &self.limit) else {
            return Ok(());
        };
        let on = t.saturating_sub(LEAD);
        let size = screen.size();
        let area = Rectangle::new(
            Point::new(2, size.height as i32 - 26),
            Size::new(size.width.saturating_sub(4), 24),
        );
        ui::window(screen, &area)?;
        let at = area.top_left + Point::new(4, 4);
        // How long there's left, along its foot.
        let bar = |screen: &mut Scaled<D>, wide: u32, of: u16| {
            let left = u32::from(of.saturating_sub(on)) * wide / u32::from(of);
            let corner = Point::new(at.x, area.top_left.y + 19);
            screen.fill_solid(&Rectangle::new(corner, Size::new(left, 2)), ui::YELLOW)
        };
        match doing.def.input {
            Input::Mash => {
                let mut blows = heapless::String::<8>::new();
                let _ = write!(blows, "{} hits", doing.tried);
                ui::text(screen, &blows, at + Point::new(0, 2), WHITE)?;
                bar(screen, 60, MASH)?;
            }
            Input::Steps => {
                for (n, &step) in doing.steps.iter().enumerate() {
                    let corner = at + Point::new(14 * n as i32, 0);
                    let done = n < doing.tried;
                    let mut d = Dim {
                        inner: screen,
                        light: if done { 3 } else { 8 },
                    };
                    LOOK.note(step.into()).draw_all(&mut d, corner)?;
                    if done {
                        let right = doing.right & 1 << n != 0;
                        let color = if right { ui::GREEN } else { ui::RED };
                        let under = Rectangle::new(corner + Point::new(3, 6), Size::new(7, 2));
                        screen.fill_solid(&under, color)?;
                    }
                }
                bar(screen, 110, STEPS_TIME)?;
            }
            Input::Bells => {
                // A pixel every so many ticks.
                let x = |on: u16| at.x + i32::from(on) / 3;
                let y = at.y + 8;
                let along = Rectangle::new(Point::new(at.x, y), Size::new(70, 1));
                screen.fill_solid(&along, GREY)?;
                for (n, &bell) in BELLS.iter().enumerate() {
                    let rung = doing.right & 1 << n != 0;
                    let lost = n < doing.tried && !rung;
                    let scale = screen.scale() as i32;
                    let swing = i32::from(rung && doing.last.is_some_and(|last| t - last < BLOW));
                    let middle = Point::new(x(bell), y + swing) * scale;
                    let mut d = Dim {
                        inner: screen.inner(),
                        light: if lost { 3 } else { 8 },
                    };
                    BELL.draw_all(&mut d, middle - Point::new_equal(8))?;
                    if rung {
                        let under = Rectangle::new(Point::new(x(bell) - 2, y + 7), Size::new(5, 1));
                        screen.fill_solid(&under, ui::GREEN)?;
                    }
                }
                if doing.end.is_none() {
                    let now = Rectangle::new(Point::new(x(on), at.y), Size::new(1, 16));
                    screen.fill_solid(&now, WHITE)?;
                }
            }
        }
        Ok(())
    }

    /// Whether one's being done.
    #[cfg(test)]
    pub fn limiting(&self) -> bool {
        matches!(self.phase, Phase::Limit(_))
    }

    /// For a bot, or a test: what to press now, for it to be done right.
    #[cfg(test)]
    pub fn limit_press(&self) -> Option<Buttons> {
        let (Phase::Limit(t), Some(doing)) = (self.phase, &self.limit) else {
            return None;
        };
        let on = (t + 1).checked_sub(LEAD).filter(|_| doing.end.is_none())?;
        let mut press = Buttons::default();
        match doing.def.input {
            Input::Mash => press.a = on % 8 == 0,
            Input::Steps if on % 8 == 0 => {
                let arrows = [
                    &mut press.down,
                    &mut press.left,
                    &mut press.right,
                    &mut press.up,
                ];
                *arrows.into_iter().nth(doing.steps[doing.tried].into())? = true;
            }
            Input::Steps => {}
            Input::Bells => press.a = on == BELLS[doing.tried],
        }
        Some(press)
    }
}
