//! Animations from `anims.lisp`: how a blow, a spell or a technique plays
//! out between who does it and those it's at, and the effects it plays.
//! Nothing here keeps time: everything's worked out from how many ticks in
//! it is.

pub use defs::Beat;

use core::ops::Range;

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    actor::Dir,
    assets::{ANIMS, EFFECTS, Sheet},
    battle::{MAX_ENEMIES, Pose},
    sweep::{Course, ROUND, SHORT, len, lerp},
    weather::{WASHED, Wash},
};

/// An effect: frames side by side, drawn centred on something.
pub struct Fx {
    pub sheet: &'static Sheet,
    pub width: u32,
    /// Ticks a frame shows, unless said otherwise.
    pub pace: u16,
    /// The one frame to show, of a sheet of different ones.
    pub frame: Option<u16>,
}

impl Fx {
    /// How many frames there are.
    pub fn frames(&self) -> u16 {
        (self.sheet.size().width / self.width) as u16
    }

    /// How long it plays, in ticks.
    pub fn lasts(&self) -> u16 {
        self.frames() * self.pace
    }

    /// `t` ticks in, centred on `at`; nothing once it's over.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        t: u16,
    ) -> Result<(), D::Error> {
        self.draw_paced(d, at, t, self.pace)
    }

    /// The same, `pace` ticks a frame.
    pub fn draw_paced<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        t: u16,
        pace: u16,
    ) -> Result<(), D::Error> {
        match t / pace {
            n if n < self.frames() => self.draw_frame(d, at, n),
            _ => Ok(()),
        }
    }

    /// Over and over, as something thrown is; or its one frame.
    pub fn draw_on<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        t: u16,
    ) -> Result<(), D::Error> {
        let n = self.frame.unwrap_or(t / self.pace % self.frames());
        self.draw_frame(d, at, n)
    }

    /// Frame `n`, from 0, centred on `at`.
    pub fn draw_frame<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        at: Point,
        n: u16,
    ) -> Result<(), D::Error> {
        let size = Size::new(self.width, self.sheet.size().height);
        let src = Rectangle::new(Point::new(i32::from(n) * self.width as i32, 0), size);
        let half = Point::new(size.width as i32 / 2, size.height as i32 / 2);
        self.sheet.draw(d, src, at - half)
    }
}

/// The most ticks A may come early or late to be on time.
const ON_TIME: u16 = 12;
/// Hits so many ticks apart or more are a try each for A; closer, nobody
/// could press for each, and they share one.
const APART: u16 = 16;
/// The most hits an animation's tries are told by.
const MAX_HITS: usize = 16;
/// How long something thrown takes round them all, in ticks.
const ROUND_TICKS: u16 = 40;

/// How far a lunge goes, from where they stand, and a step back before it,
/// in pixels.
const LUNGE: i32 = 8;
/// How high over whoever it's at something falls from, in pixels.
const FALL: i32 = 96;
const STEP_BACK: i32 = 4;

/// Which part of what an animation does lands: the `n`th of so many, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Part {
    n: u16,
    of: u16,
}

impl Part {
    /// All of it at once.
    pub const WHOLE: Part = Part { n: 0, of: 1 };

    pub fn first(self) -> bool {
        self.n == 0
    }

    pub fn last(self) -> bool {
        self.n + 1 == self.of
    }

    /// Its share of `whole`: as much each, the last what's left.
    pub fn share(self, whole: u16) -> u16 {
        let each = whole / self.of;
        match self.last() {
            true => whole - each * self.n,
            false => each,
        }
    }
}

/// One try at pressing A, for one hit or some close together.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Try {
    /// Which of the animation's, from 0.
    pub n: usize,
    /// When its first hit lands.
    at: u16,
    /// Where on time may be at all. A third of the way from the try before
    /// is still that one's, the next too soon for this one, or mashing would
    /// do.
    pub within: Range<u16>,
}

/// One of the party, or a monster, in the middle of an animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    /// From where they stand.
    pub offset: Point,
    /// Facing, if not the usual.
    pub face: Option<Dir>,
    pub pose: Pose,
    /// How long they've held it, in ticks.
    pub posed: u16,
    /// Afterimages, dashing: from where they stand.
    pub trail: [Option<Point>; 2],
}

/// A beat, when it starts and how long it takes, and where the user is
/// before and after, from where they stand.
struct Span {
    beat: Beat,
    start: u16,
    len: u16,
    before: Point,
    after: Point,
    course: Option<Course>,
}

/// An animation playing out.
pub struct Play {
    beats: &'static [Beat],
    /// The middles of who does it, and of whom they aimed at.
    from: Point,
    to: Point,
    /// Those it's at: their numbers and middles.
    foes: heapless::Vec<(usize, Point), MAX_ENEMIES>,
    /// What its effects over them look like instead: an Attack's slash with
    /// a tinted weapon.
    pub slash: Option<&'static Fx>,
}

impl Play {
    /// Animation `anim`, from `from` at `to`, `foes` being those it's at.
    pub fn new(
        anim: usize,
        (from, to): (Point, Point),
        foes: heapless::Vec<(usize, Point), MAX_ENEMIES>,
    ) -> Self {
        Play {
            beats: ANIMS[anim],
            from,
            to,
            foes,
            slash: None,
        }
    }

    /// Its beats, one after another.
    fn spans(&self) -> impl Iterator<Item = Span> + '_ {
        let (mut t, mut at) = (0, Point::zero());
        let d = self.to - self.from;
        let toward = move |px: i32| d * px / d.x.abs().max(d.y.abs()).max(1);
        // Till when the effects started so far play.
        let mut playing = 0;
        self.beats.iter().map(move |&beat| {
            let (start, before) = (t, at);
            let mut course = None;
            let len = match beat {
                Beat::Lunge(n) => {
                    at = toward(LUNGE);
                    n.into()
                }
                Beat::StepBack(n) => {
                    at = toward(-STEP_BACK);
                    n.into()
                }
                Beat::Run(speed) => {
                    at = d - d * SHORT / len(d).max(1);
                    (len(at - before) / i32::from(speed)).max(1) as u16
                }
                Beat::Back(n) => {
                    at = Point::zero();
                    n.into()
                }
                Beat::Effect { effect, pace, .. } => {
                    playing = playing.max(start + EFFECTS[effect].frames() * u16::from(pace));
                    0
                }
                Beat::Wait(Some(n)) => n.into(),
                Beat::Wait(None) => playing.saturating_sub(start),
                Beat::Cut { reach, .. } => {
                    let cut = Course::new(reach, self.from + before, self.to, &self.foes);
                    at = before + cut.after();
                    course.insert(cut).lasts()
                }
                Beat::Round { .. } => ROUND_TICKS,
                Beat::Fall { ticks, .. } => ticks.into(),
                Beat::Sound(_)
                | Beat::Pose(_)
                | Beat::Partner(_)
                | Beat::Hit
                | Beat::Shake(_)
                | Beat::Flash
                | Beat::Wash(_) => 0,
            };
            t += len;
            Span {
                beat,
                start,
                len,
                before,
                after: at,
                course,
            }
        })
    }

    /// How long it takes, in ticks.
    pub fn end(&self) -> u16 {
        self.spans().last().map_or(0, |s| s.start + s.len)
    }

    /// When each of those it's at is cut, by their numbers; 0 for the rest,
    /// and for all of them if it doesn't cut.
    pub fn cuts(&self) -> [u16; MAX_ENEMIES] {
        let cut = (self.spans()).find_map(|s| Some((s.start, s.course?.hits(&self.foes))));
        let Some((start, mut hits)) = cut else {
            return [0; MAX_ENEMIES];
        };
        for hit in hits.iter_mut().filter(|hit| **hit > 0) {
            *hit += start;
        }
        hits
    }

    /// When what it does lands, and which part of it.
    pub fn hits(&self) -> impl Iterator<Item = (u16, Part)> + '_ {
        let of = self.beats.iter().filter(|b| **b == Beat::Hit).count() as u16;
        (self.spans().filter(|s| s.beat == Beat::Hit))
            .zip(0..)
            .map(move |(s, n)| (s.start, Part { n, of }))
    }

    /// Which try pressing A `t` ticks in is for, if anything lands: each hit
    /// is one, unless it's too close to the one before ([`APART`]); all that
    /// a technique cuts along its way is one.
    pub fn try_at(&self, t: u16) -> Option<Try> {
        let mut hits: heapless::Vec<u16, MAX_HITS> = self.hits().map(|h| h.0).collect();
        if hits.is_empty() {
            let _ = hits.push(self.cuts().into_iter().filter(|&t| t > 0).min()?);
        }
        let mut tries = hits.chunk_by(|a, b| b - a < APART).enumerate().peekable();
        let mut start = 0;
        while let Some((n, hits)) = tries.next() {
            let third = match (hits.last(), tries.peek()) {
                (Some(last), Some((_, next))) => (last, (next[0] - last) / 3),
                _ => (&u16::MAX, 0),
            };
            let end = third.0 + third.1;
            if t < end {
                return Some(Try {
                    n,
                    at: hits[0],
                    within: start..end,
                });
            }
            start = end + third.1;
        }
        None
    }

    /// When pressing A parries what lands in `one`: [`ON_TIME`] before it at
    /// most, not after.
    pub fn parry(&self, one: &Try) -> Range<u16> {
        one.at.saturating_sub(ON_TIME).max(one.within.start)..one.at + 1
    }

    /// When pressing A is on time for what lands in `one`: from the start of
    /// the step before it to the end of the one after, or for what cuts, of
    /// the one it's in; at most [`ON_TIME`] either way.
    pub fn window(&self, one: &Try) -> Range<u16> {
        let at = one.at;
        let starts = || self.spans().map(|s| s.start).chain([self.end()]);
        let before = starts().filter(|&t| t < at).max().unwrap_or(0);
        let after = starts().filter(|&t| t > at).min().unwrap_or(at + 1);
        let start = before.max(at.saturating_sub(ON_TIME));
        start.max(one.within.start)..after.min(at + ON_TIME).min(one.within.end)
    }

    /// What starts `t` ticks in: sounds, shakes, flashes.
    pub fn cues(&self, t: u16) -> impl Iterator<Item = Beat> + '_ {
        self.spans().filter(move |s| s.start == t).map(|s| s.beat)
    }

    /// The colour the field turns to `t` ticks in, if any, and how far: it
    /// comes slowly, and goes as slowly by the end.
    pub fn wash(&self, t: u16) -> Option<Wash> {
        let washes = self.spans().take_while(|s| s.start <= t);
        let last = washes.filter_map(|s| match s.beat {
            Beat::Wash(colour) => Some((t - s.start, colour)),
            _ => None,
        });
        let (since, colour) = last.last()?;
        let by = since.min(self.end().saturating_sub(t)).min(WASHED);
        Some(Wash { colour, by })
    }

    /// How long ago whoever does it raised their arms or weapon, `t` ticks
    /// in, or the other of a double, their `partner`; if it moves nobody.
    pub fn raised(&self, t: u16, partner: bool) -> Option<u16> {
        let raises = |beat| match beat {
            Beat::Partner(pose) if partner => matches!(pose, Pose::Cheer | Pose::Raise),
            Beat::Pose(pose) if !partner => matches!(pose, Pose::Cheer | Pose::Raise),
            _ => false,
        };
        let still = self.spans().all(|s| s.after == s.before);
        let raised = self.spans().take_while(|s| s.start <= t);
        let last = raised.filter(|s| raises(s.beat)).last()?;
        still.then_some(t - last.start)
    }

    /// How the other of a double holds themselves, `t` ticks in.
    pub fn partner(&self, t: u16) -> Pose {
        let poses = self.spans().take_while(|s| s.start <= t);
        let poses = poses.filter_map(|s| match s.beat {
            Beat::Partner(pose) => Some(pose),
            _ => None,
        });
        poses.last().unwrap_or(Pose::Stand)
    }

    /// Where something thrown round them all is, `t` ticks in: from the
    /// side of whoever threw it, a little over once round.
    fn round(&self, t: u16) -> Option<Point> {
        let middles = self.foes.iter().map(|&(_, at)| at);
        let low = middles.clone().reduce(|a, b| a.component_min(b))?;
        let high = middles.reduce(|a, b| a.component_max(b))?;
        let (middle, half) = ((low + high) / 2, (high - low) / 2 + Point::new(14, 12));
        let from = self.from - middle;
        let start = (0..ROUND.len())
            .max_by_key(|&i| ROUND[i].0 * from.x.signum() + ROUND[i].1 * from.y.signum())?;
        let steps = ROUND.len() * 5 / 4;
        let step = (start + usize::from(t) * steps / usize::from(ROUND_TICKS)) % ROUND.len();
        let (x, y) = ROUND[step];
        (t <= ROUND_TICKS).then(|| middle + Point::new(x * half.x, y * half.y) / 64)
    }

    /// Whoever does it, `t` ticks in.
    pub fn shot(&self, t: u16) -> Shot {
        let mut shot = Shot {
            offset: Point::zero(),
            face: None,
            pose: Pose::Stand,
            posed: 0,
            trail: [None; 2],
        };
        let face = Dir::towards(self.from, self.to);
        for span in self.spans().take_while(|s| s.start <= t) {
            let k = (t - span.start).min(span.len);
            match (span.beat, &span.course) {
                (Beat::Pose(pose), _) => (shot.pose, shot.posed) = (pose, t - span.start),
                (Beat::Lunge(_) | Beat::StepBack(_) | Beat::Run(_) | Beat::Back(_), _) => {
                    shot.offset = lerp(span.before, span.after, k, span.len);
                    shot.face = Some(face);
                }
                (Beat::Cut { .. }, Some(course)) => {
                    let (offset, face, striking) = course.user(k);
                    shot.offset = span.before + offset;
                    shot.face = Some(face);
                    shot.pose = if striking { Pose::Attack } else { Pose::Stand };
                    shot.trail = [None; 2];
                    if t - span.start <= span.len {
                        shot.trail = (course.trail(k)).map(|at| Some(span.before + at?));
                    }
                }
                _ => {}
            }
        }
        shot
    }

    /// Its effects `t` ticks in: over those it's at, on each as they're cut,
    /// and what's thrown or swirls.
    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D, t: u16) -> Result<(), D::Error> {
        for span in self.spans().take_while(|s| s.start <= t) {
            let k = t - span.start;
            match (span.beat, &span.course) {
                (Beat::Effect { effect, pace, own }, _) => {
                    let fx = self.slash.unwrap_or(EFFECTS[effect]);
                    if own {
                        fx.draw_paced(d, self.from + self.shot(t).offset, k, pace.into())?;
                        continue;
                    }
                    for &(_, at) in &self.foes {
                        fx.draw_paced(d, at, k, pace.into())?;
                    }
                }
                (
                    Beat::Cut {
                        thrown,
                        each,
                        trail,
                        ..
                    },
                    Some(course),
                ) => {
                    let each = each.map(|n| EFFECTS[n]);
                    let hits = course.hits(&self.foes);
                    for (fx, &(e, at)) in each
                        .iter()
                        .flat_map(|fx| self.foes.iter().map(move |f| (fx, f)))
                    {
                        if let Some(since) = k.checked_sub(hits[e]) {
                            fx.draw(d, at, since)?;
                        }
                    }
                    draw_trail(d, trail, k, |t| {
                        (t <= course.cutting()).then(|| course.mover(t))?
                    })?;
                    for (fx, at) in thrown
                        .map(|n| EFFECTS[n])
                        .into_iter()
                        .flat_map(|fx| course.thrown(k).map(move |at| (fx, at)))
                    {
                        fx.draw_on(d, at, k)?;
                    }
                }
                // Faster and faster, till it's there.
                (Beat::Fall { thrown, .. }, _) if k < span.len => {
                    let (k, len) = (i32::from(k), i32::from(span.len));
                    let up = Point::new(0, FALL - FALL * k * k / (len * len));
                    for &(_, at) in &self.foes {
                        EFFECTS[thrown].draw_on(d, at - up, k as u16)?;
                    }
                }
                (Beat::Round { thrown, trail }, _) => {
                    draw_trail(d, trail, k, |t| self.round(t))?;
                    if let Some(at) = self.round(k) {
                        EFFECTS[thrown].draw_on(d, at, k)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }
}

/// The effect `trail`, if any, left every other tick where something
/// was by then, `at`, each playing once; now `k` ticks in.
fn draw_trail<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    trail: Option<usize>,
    k: u16,
    at: impl Fn(u16) -> Option<Point>,
) -> Result<(), D::Error> {
    let Some(fx) = trail.map(|n| EFFECTS[n]) else {
        return Ok(());
    };
    for left in (1..=k).step_by(2) {
        if let Some(at) = at(left) {
            fx.draw(d, at + Point::new(0, 4), k - left)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::{ANIM_SLASH, ITEMS, MONSTERS, SKILLS},
        skills::duet,
    };
    use defs::Kind;

    const FROM: Point = Point::new(0, 0);
    const TO: Point = Point::new(40, 0);

    fn play(beats: &'static [Beat]) -> Play {
        let mut play = Play::new(ANIM_SLASH, (FROM, TO), heapless::Vec::from_iter([(1, TO)]));
        play.beats = beats;
        play
    }

    /// A wash comes and goes slowly, whole in between; most animations have
    /// none.
    #[test]
    fn a_wash_comes_and_goes() {
        static WASHING: [Beat; 2] = [Beat::Wash([255, 105, 55]), Beat::Wait(Some(40))];
        let washing = play(&WASHING);
        let by = |t| washing.wash(t).unwrap().by;
        assert_eq!([by(0), by(5), by(20), by(35), by(40)], [0, 5, WASHED, 5, 0]);
        assert_eq!(play(ANIMS[ANIM_SLASH]).wash(5), None);
    }

    /// A strike: the weapon up and a step back, then in, a blow, a pause and
    /// back, arms swinging.
    #[test]
    fn a_strike_steps_in_and_back() {
        const STRIKE: &[Beat] = &[
            Beat::Pose(Pose::Raise),
            Beat::StepBack(4),
            Beat::Pose(Pose::Attack),
            Beat::Lunge(6),
            Beat::Hit,
            Beat::Wait(Some(10)),
            Beat::Back(8),
        ];
        let strike = play(STRIKE);
        assert_eq!((strike.end(), strike.cuts()), (28, [0; MAX_ENEMIES]));
        assert_eq!(strike.hits().collect::<Vec<_>>(), [(10, Part::WHOLE)]);
        let x = [0, 4, 10, 20, 28].map(|t| strike.shot(t).offset.x);
        assert_eq!(x, [0, -STEP_BACK, LUNGE, LUNGE, 0]);
        let shots = [2, 12].map(|t| strike.shot(t));
        assert_eq!(shots.map(|s| s.pose), [Pose::Raise, Pose::Attack]);
        assert_eq!(shots.map(|s| s.face), [Some(Dir::Right); 2]);
    }

    /// Whatever can be timed takes a moment before it lands, or pressing A
    /// twice would do.
    #[test]
    fn nothing_lands_too_soon() {
        let hurts = |&s: &usize| match SKILLS[s].kind {
            Kind::Spell(..) | Kind::Tech(..) => true,
            Kind::Star { of, .. } => matches!(SKILLS[of].kind, Kind::Spell(..)),
            Kind::Double { .. } => duet(s).is_some_and(|duet| !duet.helps()),
            _ => false,
        };
        let foes = MONSTERS.iter().flat_map(|m| [m.anim, m.drain_anim]);
        for anim in foes {
            let play = Play::new(anim, (FROM, TO), heapless::Vec::from_iter([(0, TO)]));
            let first = play.try_at(0).expect("nothing lands");
            let on_time = play.parry(&first);
            assert!(on_time.start >= 10, "anim {anim}: from {}", on_time.start);
        }
        let weapons = ITEMS.iter().filter_map(|item| item.anim);
        let skills = (0..SKILLS.len())
            .filter(hurts)
            .filter_map(|s| SKILLS[s].anim);
        for anim in weapons.chain(skills).chain([ANIM_SLASH]) {
            let play = Play::new(anim, (FROM, TO), heapless::Vec::from_iter([(0, TO)]));
            let first = play.try_at(0).expect("nothing lands");
            let on_time = play.window(&first);
            assert!(on_time.start >= 10, "anim {anim}: from {}", on_time.start);
        }
    }

    /// A's on time from the start of the step before what lands first to the end of
    /// the one after, so far either way at most; for what cuts, around the
    /// first cut, within its own step.
    #[test]
    fn when_a_is_on_time() {
        const LONG: &[Beat] = &[Beat::Wait(Some(60)), Beat::Hit, Beat::Wait(Some(60))];
        const LAST: &[Beat] = &[Beat::Wait(Some(6)), Beat::Hit];
        const CUTS: &[Beat] = &[Beat::Cut {
            reach: defs::Reach::Dash,
            thrown: None,
            each: None,
            trail: None,
        }];
        let window = |play: &Play| Some(play.window(&play.try_at(0)?));
        let long = play(LONG);
        assert_eq!(window(&long), Some(60 - ON_TIME..60 + ON_TIME));
        assert_eq!(long.parry(&long.try_at(0).unwrap()), 60 - ON_TIME..61);
        assert_eq!(window(&play(LAST)), Some(0..7));
        assert_eq!(window(&play(&[Beat::Wait(Some(6))])), None);
        let mut cuts = play(CUTS);
        cuts.foes = heapless::Vec::from_iter([(0, TO)]);
        let first = cuts.cuts()[0];
        let window = window(&cuts).unwrap();
        assert!(
            window.contains(&first) && window.end <= cuts.end(),
            "{window:?}"
        );
    }

    /// Hits are a try each, a press for the one it's nearest to; those close
    /// together share one, and so does all that's cut along the way.
    #[test]
    fn a_try_for_each_hit() {
        const HITS: &[Beat] = &[
            Beat::Wait(Some(30)),
            Beat::Hit,
            Beat::Wait(Some(APART as u8)),
            Beat::Hit,
            Beat::Wait(Some(APART as u8 - 1)),
            Beat::Hit,
            Beat::Wait(Some(40)),
        ];
        let blow = play(HITS);
        let (second, third) = (30 + APART, APART / 3);
        let tries = [0, 30 + third - 1, 30 + third, second, blow.end()];
        let tries = tries.map(|t| blow.try_at(t).unwrap());
        assert_eq!(tries.each_ref().map(|t| t.n), [0, 0, 1, 1, 1]);
        assert_eq!(
            tries.each_ref().map(|t| t.at),
            [30, 30, second, second, second]
        );
        // Late for the first, then too soon for the second, for a while.
        assert_eq!(blow.window(&tries[0]), 30 - ON_TIME..30 + third);
        let early = second - third;
        assert!(early.abs_diff(30 + 2 * third) <= 2);
        assert_eq!(blow.window(&tries[2]).start, 30 + 2 * third);
        assert_eq!(blow.parry(&tries[2]), 30 + 2 * third..second + 1);
        let mut cuts = play(&[Beat::Cut {
            reach: defs::Reach::Dash,
            thrown: None,
            each: None,
            trail: None,
        }]);
        cuts.foes = heapless::Vec::from_iter([(0, TO), (1, TO + Point::new(90, 0))]);
        let (first, last) = (cuts.cuts()[0], cuts.cuts()[1]);
        assert!(last - first >= APART, "not far enough: {first}, {last}");
        assert_eq!(cuts.try_at(last).unwrap().n, 0);
    }

    /// Two hits split the damage, the last taking what's left; running up,
    /// it's as long as it's far; and waiting for the effects to end.
    #[test]
    fn hits_split_and_waits_last() {
        const TWICE: &[Beat] = &[
            Beat::Run(4),
            Beat::Hit,
            Beat::Shake(3),
            Beat::Wait(Some(5)),
            Beat::Hit,
            Beat::Back(4),
        ];
        let twice = play(TWICE);
        let there = ((TO.x - SHORT) / 4) as u16;
        let hits: Vec<_> = twice.hits().collect();
        assert_eq!((hits[0].0, hits[1].0), (there, there + 5));
        assert_eq!(hits[0].1.share(7) + hits[1].1.share(7), 7);
        assert!(hits[0].1.first() && !hits[0].1.last() && hits[1].1.last());
        assert_eq!(twice.shot(there).offset, Point::new(TO.x - SHORT, 0));
        assert!(twice.cues(there).any(|b| b == Beat::Shake(3)));
        static CASTING: [Beat; 4] = [
            Beat::Pose(Pose::Cheer),
            Beat::Wait(Some(5)),
            Beat::Effect {
                effect: 0,
                pace: 2,
                own: false,
            },
            Beat::Wait(None),
        ];
        let casting = play(&CASTING);
        assert_eq!(casting.end(), 5 + EFFECTS[0].frames() * 2);
        assert_eq!(casting.shot(1).pose, Pose::Cheer);
        assert_eq!(casting.shot(1).face, None, "turned to cast");
    }

    /// What falls is there as the next step comes.
    #[test]
    fn it_lands_as_its_there() {
        const FALLS: &[Beat] = &[
            Beat::Fall {
                thrown: 0,
                ticks: 20,
            },
            Beat::Hit,
        ];
        let hits: Vec<_> = play(FALLS).hits().collect();
        assert_eq!(hits, [(20, Part::WHOLE)]);
    }

    /// What's thrown round them all starts on its thrower's side and stays
    /// outside of them; the other of a double poses till told to stop.
    #[test]
    fn round_them_all_with_a_partner() {
        const WHEEL: &[Beat] = &[
            Beat::Partner(Pose::Cheer),
            Beat::Round {
                thrown: 0,
                trail: None,
            },
            Beat::Partner(Pose::Stand),
            Beat::Hit,
        ];
        let mut wheel = play(WHEEL);
        wheel.foes = heapless::Vec::from_iter([(0, TO), (1, TO + Point::new(0, 24))]);
        let hits: Vec<_> = wheel.hits().collect();
        assert_eq!(hits, [(ROUND_TICKS, Part::WHOLE)]);
        assert_eq!(wheel.cuts(), [0; MAX_ENEMIES]);
        let poses = [0, ROUND_TICKS - 1, ROUND_TICKS].map(|t| wheel.partner(t));
        assert_eq!(poses, [Pose::Cheer, Pose::Cheer, Pose::Stand]);
        assert!(wheel.round(0).unwrap().x < TO.x, "from the thrower's side");
        let clear = |at: Point| wheel.foes.iter().all(|&(_, foe)| len(at - foe) > 8);
        assert!((0..=ROUND_TICKS).all(|t| clear(wheel.round(t).unwrap())));
        assert_eq!(wheel.round(ROUND_TICKS + 1), None);
    }
}
