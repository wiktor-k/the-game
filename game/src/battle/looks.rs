//! Where everyone in a battle is, and how they look, as it goes.

use super::*;

impl Battle {
    /// Where a fighter's sprite stands.
    pub(super) fn at(&self, who: Fighter) -> Point {
        let spot = match who {
            Fighter::Party(m) => self.spots[m],
            Fighter::Enemy(e) => self.enemies[e].at,
        };
        spot + self.shift[Self::slot(who)]
    }

    /// The kind of monster `who` is, met or called, if they are one.
    pub(super) fn kind(&self, who: Fighter, party: &Party) -> Option<&'static MonsterDef> {
        match who {
            Fighter::Party(m) => party.get(m)?.monster(),
            Fighter::Enemy(e) => Some(self.enemies[e].def),
        }
    }

    /// What a fighter's sprite covers: 16×16 at [`Battle::at`], or a bigger
    /// monster standing on that square; of a boss, as it first is.
    pub(super) fn body(&self, who: Fighter) -> Rectangle {
        let body = match who {
            Fighter::Party(m) => self.bodies[m],
            Fighter::Enemy(e) => self.enemies[e].body,
        };
        body.translate(self.at(who))
    }

    /// Where numbers and bubbles go over a fighter's head: the top left of
    /// a 16-wide square centred on top of its sprite.
    pub(super) fn over(&self, who: Fighter) -> Point {
        let body = self.body(who);
        Point::new(body.center().x - 8, body.top_left.y)
    }

    /// The middle of a fighter's sprite.
    pub(super) fn middle(&self, who: Fighter) -> Point {
        self.body(who).center()
    }

    /// The monsters in the bit mask `hit`, and their middles.
    pub(super) fn middles(&self, hit: u8) -> heapless::Vec<(usize, Point), MAX_ENEMIES> {
        (0..self.enemies.len())
            .filter(|&e| hit & 1 << e != 0)
            .map(|e| (e, self.middle(Fighter::Enemy(e))))
            .collect()
    }

    /// How far from where they stand a fighter's drawn now, stepping about.
    pub(super) fn astray(&self, who: Fighter, party: &Party) -> Point {
        self.look(who, party).offset - self.shift[Self::slot(who)]
    }

    /// How to draw a fighter now: stepping in to strike, arms up casting, or
    /// a monster hopping, blinking from a hit, down, cheering.
    pub fn look(&self, who: Fighter, party: &Party) -> Look {
        let mut look = Look {
            offset: self.shift[Self::slot(who)],
            hop: 0,
            visible: true,
            pose: Pose::Stand,
            face: None,
            walk: 0,
            trail: [None; 2],
            act: None,
        };
        // What it strikes with stays up while it holds a blow back.
        if self.held[Self::slot(who)].is_some() {
            let raising = match self.phase {
                Phase::Act(played, t) if played.who == who => t,
                _ => u16::MAX,
            };
            let kind = self.kind(who, party);
            look.act = kind.and_then(|kind| kind.act(Act::Raise, raising));
        }
        // A secret point shows only through Scan★.
        if let Fighter::Enemy(e) = who
            && self.enemies.get(e).is_some_and(|e| e.secret)
            && self.focus.is_none()
        {
            look.visible = false;
        }
        if let Fighter::Party(m) = who {
            let down = party.get(m).is_some_and(|s| s.hp == 0);
            if down && party[m].called.is_some() {
                // A monster called blinks till it's gone.
                look.visible = (self.tick / 2).is_multiple_of(2) && self.gone & 1 << m == 0;
            } else if down {
                look.pose = Pose::Down;
            } else if matches!(self.phase, Phase::Won(_)) {
                look.pose = Pose::Cheer;
            }
        }
        // Everyone walks to where they fight; an ambush appears there.
        if let Phase::Gather(t) = self.phase {
            let (from, at) = match who {
                Fighter::Enemy(e) if self.enemies[e].ambush => {
                    look.visible = t >= AMBUSH_SHOWS;
                    (self.enemies[e].at, self.enemies[e].at)
                }
                Fighter::Enemy(e) => (self.enemies[e].from, self.enemies[e].at),
                Fighter::Party(m) => (self.party_from[m], self.spots[m]),
            };
            if from != at {
                let left = i32::from(GATHER_TICKS - t);
                look.offset = (from - at) * left / i32::from(GATHER_TICKS);
                look.face = Some(Dir::towards(from, at));
                look.walk = u32::from(t) + 1;
            }
        }
        // Covering someone, it's there in a few steps, and back after.
        if let Some((guard, was, since)) = self.stepped
            && guard == who
        {
            let there = self.tick.wrapping_sub(since).min(STEP_IN_TICKS);
            let left = match self.phase {
                Phase::Show(t) => t.min(STEP_IN_TICKS),
                _ => STEP_IN_TICKS,
            };
            let to_go = i32::from(STEP_IN_TICKS - there.min(left));
            look.offset += (was - look.offset) * to_go / i32::from(STEP_IN_TICKS);
            look.walk = if to_go > 0 { u32::from(self.tick) } else { 0 };
        }
        if let Phase::Limit(t) = self.phase {
            self.look_limit(&mut look, who, t, self.kind(who, party));
        }
        if let (Phase::Hop(t), Some(doing)) = (self.phase, &self.doing)
            && who == Fighter::Enemy(doing.who)
        {
            look.hop = crate::hop(t);
        }
        if let Phase::Act(played, t) = self.phase {
            self.look_playing(&mut look, who, (&played, t), self.kind(who, party));
            // Monsters have no arms to raise: standing still, they hop.
            let monster = match who {
                Fighter::Party(m) => party.get(m).is_some_and(|s| s.called.is_some()),
                Fighter::Enemy(_) => true,
            };
            let partner = played.partner == Some(who);
            if monster && (partner || who == played.who) {
                look.hop = self.play(&played).raised(t, partner).map_or(0, crate::hop);
            }
        }
        look
    }

    /// How `who` looks as `played` plays, `t` ticks in: whoever does it as
    /// its animation has them, whoever gives a double its element arms up
    /// first, and those it lands on flinching.
    pub(super) fn look_playing(
        &self,
        look: &mut Look,
        who: Fighter,
        (played, t): (&Played, u16),
        kind: Option<&MonsterDef>,
    ) {
        let play = self.play(played);
        let party = matches!(who, Fighter::Party(_));
        if played.partner == Some(who) {
            match play.partner(t) {
                Pose::Stand => {}
                pose => look.pose = pose,
            }
        }
        if who == played.who {
            let shot = play.shot(t);
            look.trail = shot.trail.map(|t| t.map(|t| look.offset + t));
            look.offset += shot.offset;
            look.face = shot.face.or(look.face);
            let act = match shot.pose {
                Pose::Raise => Some(Act::Raise),
                Pose::Attack => Some(Act::Strike),
                _ => None,
            };
            let act = act.and_then(|act| kind?.act(act, shot.posed));
            look.act = act.or(look.act);
            if party && shot.pose != Pose::Stand {
                look.pose = shot.pose;
            }
        }
        match played.impact {
            Impact::Heal { .. }
            | Impact::Aid
            | Impact::Forage(_)
            | Impact::Trade
            | Impact::Card(_)
            | Impact::Reflect { .. } => return,
            Impact::Vanish | Impact::Appear => {
                if let (true, Fighter::Enemy(e)) = (played.reaches(who), who) {
                    let now = play.hits().next().is_some_and(|(when, _)| t >= when);
                    // Gone in smoke without a blink when it got away.
                    let blink = (t / 2).is_multiple_of(2) || self.enemies[e].retreated;
                    match played.impact {
                        Impact::Appear => look.visible = now,
                        _ => look.visible &= !now && blink,
                    }
                }
                return;
            }
            Impact::Revive => {
                if played.reaches(who) {
                    // There from its `(hit)` on, or blinking a while.
                    look.visible = match play.hits().next() {
                        Some((when, _)) => t >= when,
                        None => t >= BLINK || (t / 2).is_multiple_of(2),
                    };
                }
                return;
            }
            _ => {}
        }
        // Weapon up against it, from the moment A's pressed: no flinching.
        if self.parries(who, played) && look.pose == Pose::Stand {
            look.pose = Pose::Raise;
            return;
        }
        let landed = || {
            let landed = play.hits().map(|(when, _)| when);
            landed.take_while(|&when| when <= t).last()
        };
        let hit = match played.reaches(who) {
            true => played.cut(who).or_else(landed),
            false => None,
        };
        if let Some(when) = hit.filter(|&when| self.flinches(who, played, when)) {
            self.flinch(look, (t, when), kind);
        }
    }

    /// Hit at tick `at` of what's happening, now `t`: it blinks and
    /// shakes a moment; a monster of a `kind` with frames of being hit plays them
    /// instead of blinking, [`ACT_FRAME`] ticks each.
    pub(super) fn flinch(&self, look: &mut Look, (t, at): (u16, u16), kind: Option<&MonsterDef>) {
        let Some(since) = t.checked_sub(at) else {
            return;
        };
        match kind.and_then(|def| def.flinch) {
            Some(sheet) => {
                let frames = sheet.size().width / sheet.size().height.max(1);
                let frame = u32::from(since / ACT_FRAME);
                if frame < frames {
                    look.act = Some((Act::Flinch, frame));
                }
            }
            None if since < 8 => look.visible = (t / 2).is_multiple_of(2),
            None => {}
        }
        if since < 8 {
            look.offset.x += if (t / 4).is_multiple_of(2) { 1 } else { -1 };
        }
    }

    /// The colour what's happening turns the field to, if any.
    pub fn wash(&self) -> Option<Wash> {
        match self.phase {
            Phase::Act(played, t) => self.play(&played).wash(t),
            Phase::Limit(t) => self.limit_wash(t),
            _ => None,
        }
    }

    /// Whether a critical hit is flashing the screen.
    pub fn flashing(&self) -> bool {
        self.flash > 0
    }

    /// How far the screen is off to a side, shaking.
    pub fn shaking(&self) -> i32 {
        crate::scene::shaken(self.shake)
    }

    /// Where Scan★'s look is centred while someone holds it: halfway from
    /// the party to the secret points, or to the monsters if there's none.
    pub fn scan_at(&self, party: &Party) -> Option<Point> {
        self.focus?;
        let middle = |points: &mut dyn Iterator<Item = Point>| {
            let (sum, n) = points.fold((Point::zero(), 0), |(sum, n), p| (sum + p, n + 1));
            (n > 0).then(|| sum / n)
        };
        let party_at = middle(&mut (0..party.len()).map(|m| self.at(Fighter::Party(m))))?;
        let alive = |e: &&Enemy| e.hp > 0;
        let secret = middle(
            &mut (self.enemies.iter())
                .filter(alive)
                .filter(|e| e.secret)
                .map(|e| e.at),
        );
        let foes = middle(&mut (self.enemies.iter()).filter(alive).map(|e| e.at));
        let foes = secret.or(foes)?;
        Some((party_at + foes) / 2 + Point::new(8, 8))
    }
}
