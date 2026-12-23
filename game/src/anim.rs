//! Animations from `anims.lisp`: how a blow, a spell or a technique plays
//! out between who does it and those it's at, and the effects it plays.
//! Nothing here keeps time: everything's worked out from how many ticks in
//! it is.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    actor::Dir,
    assets::{ANIMS, EFFECTS, FX_EMBER, FX_GLINT, FX_SHARD, Sfx, Sheet},
    battle::{MAX_ENEMIES, Pose, spell_fx},
    items::Spell,
    skills::Reach,
    sweep::{Course, SHORT, len, lerp},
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

/// A step of an animation, see `anims.lisp`. Effects are numbers into
/// [`EFFECTS`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[allow(dead_code)] // not every one is used in anims.lisp
pub enum Beat {
    Sound(Sfx),
    Pose(Pose),
    /// A small step in toward the target, in so many ticks.
    Lunge(u8),
    /// Right up to the target, so many pixels a tick.
    Run(u8),
    /// Back to where they stand, in so many ticks.
    Back(u8),
    /// An effect over each of those it's at, or whoever does it (`own`).
    Effect {
        effect: usize,
        pace: u8,
        own: bool,
    },
    /// What it does lands.
    Hit,
    /// The screen shakes so many ticks.
    Shake(u8),
    Flash,
    /// So many ticks, or till the effects playing are over.
    Wait(Option<u8>),
    /// A line or a zone of them cut one by one, `each` an effect on them.
    Cut {
        reach: Reach,
        thrown: Option<usize>,
        each: Option<usize>,
    },
}

/// How far a lunge goes, in pixels.
const LUNGE: i32 = 8;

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

/// One of the party, or a monster, in the middle of an animation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shot {
    /// From where they stand.
    pub offset: Point,
    /// Facing, if not the usual.
    pub face: Option<Dir>,
    pub pose: Pose,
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
    /// The element someone else gives a technique, a double: its effect
    /// on each, a stone of ice, a trail.
    with: Option<Spell>,
}

impl Play {
    /// Animation `anim`, from `from` at `to`, `foes` being those it's at;
    /// for a double, `with` an element.
    pub fn new(
        anim: usize,
        (from, to): (Point, Point),
        foes: heapless::Vec<(usize, Point), MAX_ENEMIES>,
        with: Option<Spell>,
    ) -> Self {
        Play {
            beats: ANIMS[anim],
            from,
            to,
            foes,
            with,
        }
    }

    /// Its beats, one after another.
    fn spans(&self) -> impl Iterator<Item = Span> + '_ {
        let (mut t, mut at) = (0, Point::zero());
        // Till when the effects started so far play.
        let mut playing = 0;
        self.beats.iter().map(move |&beat| {
            let (start, before) = (t, at);
            let mut course = None;
            let len = match beat {
                Beat::Lunge(n) => {
                    let d = self.to - self.from;
                    at = before + d * LUNGE / d.x.abs().max(d.y.abs()).max(1);
                    n.into()
                }
                Beat::Run(speed) => {
                    let d = self.to - self.from;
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
                Beat::Sound(_) | Beat::Pose(_) | Beat::Hit | Beat::Shake(_) | Beat::Flash => 0,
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

    /// What starts `t` ticks in: sounds, shakes, flashes.
    pub fn cues(&self, t: u16) -> impl Iterator<Item = Beat> + '_ {
        self.spans().filter(move |s| s.start == t).map(|s| s.beat)
    }

    /// Whoever does it, `t` ticks in.
    pub fn shot(&self, t: u16) -> Shot {
        let mut shot = Shot {
            offset: Point::zero(),
            face: None,
            pose: Pose::Stand,
            trail: [None; 2],
        };
        let face = Dir::towards(self.from, self.to);
        for span in self.spans().take_while(|s| s.start <= t) {
            let k = (t - span.start).min(span.len);
            match (span.beat, &span.course) {
                (Beat::Pose(pose), _) => shot.pose = pose,
                (Beat::Lunge(_) | Beat::Run(_) | Beat::Back(_), _) => {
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
                    let fx = EFFECTS[effect];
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
                        reach,
                        thrown,
                        each,
                    },
                    Some(course),
                ) => {
                    let each = match self.with {
                        Some(element) => Some(spell_fx(element).0),
                        None => each.map(|n| EFFECTS[n]),
                    };
                    let hits = course.hits(&self.foes);
                    for (fx, &(e, at)) in each
                        .iter()
                        .flat_map(|fx| self.foes.iter().map(move |f| (fx, f)))
                    {
                        if let Some(since) = k.checked_sub(hits[e]) {
                            fx.draw(d, at, since)?;
                        }
                    }
                    if let Some(element) = self.with.filter(|_| reach.line()) {
                        self.draw_trail(d, course, element, k)?;
                    }
                    let thrown = match (reach, self.with) {
                        (Reach::Stone, Some(Spell::Ice)) => Some(&FX_SHARD),
                        _ => thrown.map(|n| EFFECTS[n]),
                    };
                    for (fx, at) in thrown
                        .into_iter()
                        .flat_map(|fx| course.thrown(k).map(move |at| (fx, at)))
                    {
                        fx.draw_on(d, at, k)?;
                    }
                }
                _ => {}
            }
        }
        Ok(())
    }

    /// A double's trail behind what cuts: embers of fire, or glints.
    fn draw_trail<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        course: &Course,
        element: Spell,
        k: u16,
    ) -> Result<(), D::Error> {
        let fx = match element {
            Spell::Fire => &FX_EMBER,
            _ => &FX_GLINT,
        };
        for spawned in (1..=k.min(course.cutting())).step_by(2) {
            if let Some(at) = course.mover(spawned) {
                fx.draw(d, at + Point::new(0, 4), k - spawned)?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{ANIM_SLASH, SPELL_ANIMS};

    const FROM: Point = Point::new(0, 0);
    const TO: Point = Point::new(40, 0);

    fn play(beats: &'static [Beat]) -> Play {
        let mut play = Play::new(
            ANIM_SLASH,
            (FROM, TO),
            heapless::Vec::from_iter([(1, TO)]),
            None,
        );
        play.beats = beats;
        play
    }

    /// The plain strike: in, a blow, a pause and back, arms swinging.
    #[test]
    fn a_strike_steps_in_and_back() {
        let strike = Play::new(ANIM_SLASH, (FROM, TO), heapless::Vec::new(), None);
        assert_eq!((strike.end(), strike.cuts()), (26, [0; MAX_ENEMIES]));
        assert_eq!(strike.hits().collect::<Vec<_>>(), [(8, Part::WHOLE)]);
        let x = |t| strike.shot(t).offset.x;
        assert_eq!((x(0), x(4), x(8), x(18), x(26)), (0, 4, 8, 8, 0));
        let shot = strike.shot(12);
        assert_eq!((shot.pose, shot.face), (Pose::Attack, Some(Dir::Right)));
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
        let fire = Play::new(SPELL_ANIMS[0], (FROM, TO), heapless::Vec::new(), None);
        assert_eq!(fire.end(), crate::assets::FX_FIRE.lasts());
        assert_eq!(fire.shot(1).pose, Pose::Cheer);
        assert_eq!(fire.shot(1).face, None, "turned to cast");
    }
}
