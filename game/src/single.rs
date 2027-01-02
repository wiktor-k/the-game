//! A fight for one of the party on their own, `(fight npc monster one)`: the
//! box to pick who, and the others stepping back from it, to look on till
//! it's over.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

use crate::{
    Buttons, Game,
    actor::Actor,
    assets::{CHARACTERS, Sfx},
    dialogue::Dialogue,
    items::{MAX_PARTY, Stats},
    npc::Fight,
    scaled::Scaled,
    ui::{self, WHITE, YELLOW},
};

/// What's asked.
const ASKED: &str = "Who fights?";
/// How wide each of the party is in the box, in pixels.
const EACH: i32 = 37;

/// Who's pointed at, while it's asked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Who(usize);

/// What a press did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Done {
    /// Still up.
    Open,
    Closed,
    /// This one fights.
    Goes(usize),
}

impl Who {
    /// The first of `party` still standing.
    fn new(party: &[Stats]) -> Self {
        Self(party.iter().position(|s| s.hp > 0).unwrap_or(0))
    }

    /// Who's pointed at, by their place in the party.
    #[cfg(test)]
    pub(crate) fn at(self) -> usize {
        self.0
    }

    /// Left and right go to the next one standing, A picks them, B nobody.
    fn update(&mut self, pressed: Buttons, party: &[Stats]) -> (Done, Option<Sfx>) {
        let stands = |&i: &usize| party[i].hp > 0;
        let next = match () {
            _ if pressed.a => return (Done::Goes(self.0), Some(Sfx::Cursor)),
            _ if pressed.b => return (Done::Closed, Some(Sfx::Close)),
            _ if pressed.right => (self.0 + 1..party.len()).find(stands),
            _ if pressed.left => (0..self.0).rev().find(stands),
            _ => None,
        };
        match next {
            Some(next) => {
                self.0 = next;
                (Done::Open, Some(Sfx::Cursor))
            }
            None => (Done::Open, None),
        }
    }

    /// The box where a text's would be, at the `top` or the bottom: what's
    /// asked and who's pointed at, and the party side by side, their HP and
    /// MP beside them.
    pub(crate) fn draw<D: DrawTarget<Color = Rgb565>>(
        self,
        d: &mut Scaled<D>,
        top: bool,
        party: &[Stats],
    ) -> Result<(), D::Error> {
        let area = Dialogue::new(ASKED, None).area(d.bounding_box().size, top);
        ui::window(d, &area)?;
        let at = area.top_left + Point::new(4, 4);
        ui::text(d, ASKED, at, WHITE)?;
        if let Some(stats) = party.get(self.0) {
            let right = at + Point::new(area.size.width as i32 - 8, 0);
            ui::text_right(d, stats.name, right, YELLOW)?;
        }
        for (i, stats) in party.iter().enumerate() {
            let at = at + Point::new(4 + i as i32 * EACH, 13);
            let sheets = &CHARACTERS[usize::from(stats.character)];
            match stats.hp {
                0 => sheets.poses.down.draw_tile(d, (0, 0), at)?,
                _ => sheets.sprite.draw_tile(d, (0, 0), at)?,
            }
            let hp = (stats.hp, stats.most_hp());
            let mp = (stats.mp, stats.most_mp());
            ui::bars::bars(d, at + Point::new(24, 5), hp, mp)?;
            if i == self.0 {
                ui::cursor(d, at + Point::new(-2, 8), false)?;
            }
        }
        Ok(())
    }
}

/// Who sits a fight out, in the party's order, while the one who fights is
/// all there is of the party.
#[derive(Default)]
pub(crate) struct Aside {
    others: heapless::Vec<Stats, { MAX_PARTY - 1 }>,
    /// Where in the party the one who fights goes.
    place: usize,
    /// Where everyone stood before it, whoever fights first, in pixels.
    pub(crate) stood: heapless::Vec<Point, MAX_PARTY>,
}

impl Aside {
    /// Nobody's sitting a fight out.
    pub(crate) fn is_empty(&self) -> bool {
        self.others.is_empty()
    }
}

impl Game {
    /// Asks who fights, if there's a choice; whether it did.
    pub(crate) fn ask_who(&mut self) -> bool {
        if self.party.len() < 2 {
            return false;
        }
        self.who = Some(Who::new(&self.party));
        self.play(Sfx::Open);
        true
    }

    /// The box that asks who fights, till one's picked, or nobody.
    pub(crate) fn update_who(&mut self, pressed: Buttons) {
        let Some(who) = &mut self.who else { return };
        let (done, sound) = who.update(pressed, &self.party);
        if let Some(sfx) = sound {
            self.play(sfx);
        }
        match done {
            Done::Open => return,
            Done::Closed => self.fight = Fight::Fought(None),
            Done::Goes(i) => {
                self.send_in(i);
                self.start_fight();
            }
        }
        self.who = None;
    }

    /// Everyone in the party, whoever sits a fight out last.
    pub(crate) fn everyone(&self) -> impl Iterator<Item = &Stats> {
        self.party.iter().chain(&self.aside.others)
    }

    /// Makes number `i` all of the party there is, in the leader's place, and
    /// the leader in theirs.
    fn send_in(&mut self, i: usize) {
        let mut actors: heapless::Vec<Actor, MAX_PARTY> = core::iter::once(&self.player)
            .chain(&self.followers)
            .copied()
            .collect();
        if i >= actors.len() {
            return;
        }
        let mut one = actors.remove(i);
        let stood = core::iter::once(&one).chain(&actors).map(Actor::px);
        let stood = stood.collect();
        if let Some(leader) = actors.first_mut().filter(|_| i > 0) {
            core::mem::swap(&mut one.pos, &mut leader.pos);
        }
        (self.player, self.followers) = (one, actors.into_iter().collect());
        let one = self.party.remove(i);
        self.aside = Aside {
            others: self.party.iter().copied().collect(),
            place: i,
            stood,
        };
        self.party.clear();
        let _ = self.party.push(one);
    }

    /// The fight's over: everyone's in the party again, each where they
    /// stand, and the camera goes over to the leader.
    pub(crate) fn bring_back(&mut self) {
        if self.aside.is_empty() {
            return;
        }
        let Aside { others, place, .. } = core::mem::take(&mut self.aside);
        let _ = self.party.extend_from_slice(&others);
        self.party[..=place].rotate_left(1);
        let before = self.player.pos;
        for follower in self.followers.iter_mut().take(place).rev() {
            core::mem::swap(&mut self.player, follower);
        }
        self.shift += (before - self.player.pos) / crate::actor::SUBPX;
        self.record_step();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        assets::MapData,
        battle_tests::{arena, fight_until},
        fixtures::{leak, monster},
        map::Map,
        npc::{NpcDef, Op},
        tests::{PRESS_A as A, tap},
    };

    const NONE: Buttons = Buttons { a: false, ..A };
    const LEFT: Buttons = Buttons { left: true, ..NONE };
    const RIGHT: Buttons = Buttons {
        right: true,
        ..NONE
    };
    const B: Buttons = Buttons { b: true, ..NONE };

    /// Three of them facing someone who fights one of them, or all for
    /// practice, and says by flag 0 that they lost, by flag 1 that it's over.
    fn challenged(practice: bool) -> Game {
        let weak = arena(monster("Slime"));
        let foe = NpcDef {
            monster: None,
            ops: leak([
                Op::Fight {
                    npc: "foe",
                    monster: monster("Slime"),
                    deadly: false,
                    one: !practice,
                    practice,
                },
                Op::JumpIfLost {
                    value: false,
                    target: 3,
                },
                Op::Set(0),
                Op::Set(1),
                Op::End,
            ]),
            talk: Some(0),
            ..weak.npcs[0]
        };
        let map = leak(MapData {
            npcs: leak([foe]),
            ..*weak
        });
        let mut game = Game::with_map(Map::new(map), Point::new(40, 46));
        game.player.dir = crate::actor::Dir::Right;
        for character in [1, 2] {
            let _ = game.party.push(Stats::new(character));
        }
        game.update(NONE);
        tap(&mut game, A);
        for _ in 0..10 {
            game.update(NONE);
        }
        game
    }

    fn who(game: &Game) -> Vec<u16> {
        game.party.iter().map(|stats| stats.character).collect()
    }

    /// One's picked, past who's fallen; only they fight, from where the
    /// leader stood, the others well back; then everyone's in the party
    /// again, where they stood in it.
    #[test]
    fn one_fights_alone() {
        let ways: [(Option<usize>, &[Buttons], usize); 4] = [
            (None, &[], 0),
            (None, &[RIGHT, RIGHT, RIGHT, LEFT], 1),
            (None, &[RIGHT, RIGHT], 2),
            (Some(1), &[RIGHT], 2),
        ];
        for (fallen, presses, one) in ways {
            let mut game = challenged(false);
            assert!(game.who.is_some() && game.battle.is_none());
            if let Some(fallen) = fallen {
                game.party[fallen].hp = 0;
            }
            let (front, hp) = (game.player.px(), game.party[one].hp);
            for &press in presses {
                tap(&mut game, press);
            }
            tap(&mut game, A);
            assert_eq!(who(&game), [one as u16]);
            assert_eq!(game.player.px(), front);
            assert!(game.followers.iter().all(|f| (f.px().x - front.x) < -20));
            game.party[0].attack = 999;
            fight_until(&mut game, &[A, A], |game| game.battle.is_none());
            assert_eq!(who(&game), [0, 1, 2]);
            assert_eq!(game.party[one].attack, 999);
            assert_eq!(game.party[one].hp, hp);
            for _ in 0..5 {
                game.update(NONE);
            }
            assert!(!game.flags[0] && game.flags[1]);
        }
    }

    /// For practice: MP's back each turn, and after it all's as it was.
    #[test]
    fn practice_costs_nothing() {
        let mut game = challenged(true);
        let stats = |game: &Game| {
            (
                game.party[0].attack,
                game.party[0].hp,
                game.party[0].mp,
                game.inventory,
            )
        };
        let before = stats(&game);
        fight_until(&mut game, &[NONE], |game| game.battle.is_some());
        assert!(game.battle.as_ref().is_some_and(|battle| battle.practice));
        for stats in &mut game.party {
            (stats.mp, stats.attack) = (0, 999);
        }
        game.inventory[0] += 1;
        // Once their turn comes, there's MP for anything.
        fight_until(&mut game, &[NONE], |game| {
            game.party.iter().all(|stats| stats.mp == stats.most_mp())
        });
        fight_until(&mut game, &[A, A], |game| game.battle.is_none());
        assert_eq!(stats(&game), before);
    }

    /// Nobody's picked: no fight, and neither won nor lost.
    #[test]
    fn nobody_fights() {
        let mut game = challenged(false);
        tap(&mut game, B);
        for _ in 0..5 {
            game.update(NONE);
        }
        assert!(game.battle.is_none() && game.who.is_none());
        assert_eq!(who(&game), [0, 1, 2]);
        assert!(game.flags[1]);
    }
}
