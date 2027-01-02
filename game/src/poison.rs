//! Poison on the ground, the pack's purple pools: whoever of the party stands in
//! it loses some HP every now and then, never the last. It bubbles, and everyone
//! in it wades.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Game,
    actor::Actor,
    assets::Sfx,
    battle::draw_health,
    items::{MAX_PARTY, Status},
    map::{Map, TILE},
    npc::roll,
    ui::{self, CHAR, WHITE},
};

/// Its colours in the tiles, as the build knows the first: all over, and along
/// its edge.
const COLORS: [Rgb565; 2] = [
    Rgb565::new(188 >> 3, 132 >> 2, 181 >> 3),
    Rgb565::new(162 >> 3, 106 >> 2, 131 >> 3),
];
/// Ticks from stepping in till it first takes HP, and from then on.
const FIRST: u8 = 10;
const EVERY: u8 = 40;
/// It takes one in so many of the most they have, as being poisoned does in a
/// battle, a turn.
const SHARE: u16 = 20;
/// Ticks what it took is over them, how long their HP shows, and how long
/// they're violet.
const RISES: u8 = 40;
const SHOWS: u8 = 70;
const VIOLET: u8 = 12;
/// The violet they turn.
const TURNED: Rgb565 = Rgb565::new(24, 20, 30);
/// How far up someone's in it, in pixels, and the colour of the ripples round
/// them, and of bubbles.
const DEEP: i32 = 3;
const LIGHT: Rgb565 = Rgb565::new(29, 50, 30);
/// Ticks from one bubble in a tile to the next, and how long each grows, and
/// what's left of it is there.
const BUBBLE: u32 = 180;
const GROWS: [u32; 3] = [10, 38, 44];

/// Whether `color`, on the ground, is poison's.
pub fn is(color: Rgb565) -> bool {
    COLORS.contains(&color)
}

/// What it does to the party.
#[derive(Default)]
pub struct Poison {
    /// Ticks till it next takes HP; `None` with nobody in it.
    wait: Option<u8>,
    /// What it last took of each of them, and ticks since.
    took: [Option<(u16, u8)>; MAX_PARTY],
}

impl Poison {
    /// How violet party member `m` is, in eighths.
    pub fn turned(&self, m: usize) -> u8 {
        match self.took[m] {
            Some((_, ticks)) => VIOLET.saturating_sub(ticks) * 6 / VIOLET,
            None => 0,
        }
    }
}

impl Game {
    /// Whether `actor` stands in poison.
    pub(crate) fn wades(&self, actor: &Actor) -> bool {
        actor.level == 0 && !actor.sprite.prop() && self.map.poison(actor.feet())
    }

    /// Each of the party who's in poison, as they walk: not someone walking in
    /// their place.
    fn waders(&self) -> [bool; MAX_PARTY] {
        let mut waders = [false; MAX_PARTY];
        let party = core::iter::once(&self.player).chain(&self.followers);
        if self.map.played_as().is_none() {
            for (wades, actor) in waders.iter_mut().zip(party) {
                *wades = self.wades(actor) && self.airborne(actor).is_none();
            }
        }
        waders
    }

    /// A tick of the party in poison, if they're about, not held up.
    pub(crate) fn update_poison(&mut self) {
        for took in &mut self.poison.took {
            *took = took.and_then(|(hp, t)| (t < SHOWS).then_some((hp, t + 1)));
        }
        let waders = self.waders();
        if !waders.contains(&true) {
            self.poison.wait = None;
            return;
        }
        let wait = self.poison.wait.unwrap_or(FIRST);
        self.poison.wait = Some(wait.checked_sub(1).unwrap_or(EVERY - 1));
        if wait > 0 {
            return;
        }
        for (m, stats) in self.party.iter_mut().enumerate() {
            let share = (stats.most_hp() / SHARE).max(1);
            let hp = share.min(stats.hp.saturating_sub(1));
            let proof = u32::from(stats.proof(Status::Poison));
            if !waders[m] || hp == 0 || proof > 0 && roll(&mut self.rng) % 100 < proof {
                continue;
            }
            stats.hp -= hp;
            self.poison.took[m] = Some((hp, 0));
        }
        if self.poison.took.iter().flatten().any(|&(_, t)| t == 0) {
            self.play(Sfx::Bubble);
        }
    }

    /// The HP of whoever's in poison, or just was, and what it takes: `d` as the
    /// map.
    pub(crate) fn draw_poisoned<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
    ) -> Result<(), D::Error> {
        let party = core::iter::once(&self.player).chain(&self.followers);
        let waders = self.waders();
        for (m, (actor, stats)) in party.zip(&self.party).enumerate() {
            let took = self.poison.took[m];
            if waders[m] || took.is_some() {
                let under = actor.px() + Point::new(8, TILE + 1);
                draw_health(d, under, stats.hp, stats.most_hp())?;
            }
            if let Some((hp, t)) = took.filter(|&(_, t)| t < RISES) {
                let mut text = heapless::String::<5>::new();
                let _ = core::fmt::write(&mut text, format_args!("{hp}"));
                let half = text.len() as i32 * CHAR.width as i32 / 2;
                let at = actor.px() + Point::new(8 - half, -8 - i32::from(t / 3));
                ui::text(d, &text, at + Point::new(1, 1), Rgb565::BLACK)?;
                ui::text(d, &text, at, WHITE)?;
            }
        }
        Ok(())
    }
}

/// A draw target for someone in poison: nothing of them under it, and as violet
/// as it's just turned them.
pub struct Wading<'a, D> {
    inner: &'a mut D,
    /// The row it's up to, if they're in it.
    line: Option<i32>,
    /// In eighths.
    turned: u8,
}

impl<'a, D: DrawTarget<Color = Rgb565>> Wading<'a, D> {
    /// For `actor`, who `wades` or not: with ripples round them.
    pub fn new(
        inner: &'a mut D,
        actor: &Actor,
        (wades, turned): (bool, u8),
        tick: u32,
    ) -> Result<Self, D::Error> {
        let bounds = actor.bounds_at(actor.px());
        let (left, width) = (bounds.top_left.x, bounds.size.width);
        let bottom = bounds.top_left.y + bounds.size.height as i32;
        if wades {
            let wider = tick / 16 % 2;
            for (down, inset) in [(DEEP - 1, 1 - wider), (DEEP - 2, 3)] {
                let at = Point::new(left + inset as i32, bottom - down);
                let size = Size::new(width.saturating_sub(2 * inset), 1);
                inner.fill_solid(&Rectangle::new(at, size), LIGHT)?;
            }
        }
        Ok(Self {
            inner,
            line: wades.then_some(bottom - DEEP),
            turned,
        })
    }
}

impl<D: Dimensions> Dimensions for Wading<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Wading<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (line, turned) = (self.line, u16::from(self.turned));
        let mix = |from: u8, to: u8| {
            ((u16::from(from) * (8 - turned) + u16::from(to) * turned) / 8) as u8
        };
        let over = pixels
            .into_iter()
            .filter(|Pixel(at, _)| line.is_none_or(|line| at.y < line));
        self.inner.draw_iter(over.map(|Pixel(at, c)| {
            let (r, g) = (mix(c.r(), TURNED.r()), mix(c.g(), TURNED.g()));
            Pixel(at, Rgb565::new(r, g, mix(c.b(), TURNED.b())))
        }))
    }
}

/// Bubbles rising in the poison on `map`'s ground in `view`, one in a tile now
/// and then, and bursting.
pub fn draw_bubbles<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    map: &Map,
    view: &Rectangle,
    tick: u32,
) -> Result<(), D::Error> {
    let [small, big, gone] = GROWS;
    for tile in crate::map::tiles(view) {
        let tile = Point::new(tile.0, tile.1);
        // Each tile in its own time, and elsewhere in it each time.
        let spread = |n: u32| n.wrapping_mul(2_654_435_761).rotate_right(13);
        let own = spread((tile.y as u32) << 16 | tile.x as u32);
        let (round, t) = ((tick + own % 997) / BUBBLE, (tick + own % 997) % BUBBLE);
        if t >= gone {
            continue;
        }
        let n = spread(own ^ round);
        let at = tile * TILE + Point::new((n % 12) as i32 + 2, (n / 12 % 12) as i32 + 2);
        let corners = [(-2, -2), (3, -2), (-2, 3), (3, 3)];
        if !corners
            .iter()
            .all(|&(x, y)| map.poison(at + Point::new(x, y)))
        {
            continue;
        }
        let dots: &[(i32, i32)] = match () {
            _ if t < small => &[(0, 0)],
            _ if t < big => &[(1, 0), (0, 1), (1, 1)],
            _ => &[(0, -2), (-2, 0), (3, 0), (1, 3), (-1, 2), (2, -1)],
        };
        let dot = |&(x, y): &(i32, i32), c| Pixel(at + Point::new(x, y), c);
        d.draw_iter(dots.iter().map(|at| dot(at, LIGHT)))?;
        if (small..big).contains(&t) {
            let round = [
                (0, -1),
                (1, -1),
                (-1, 0),
                (2, 0),
                (-1, 1),
                (2, 1),
                (0, 2),
                (1, 2),
            ];
            d.draw_iter(round.iter().map(|at| dot(at, COLORS[1])))?;
            d.draw_iter([dot(&(0, 0), WHITE)])?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::vec::Vec;

    use defs::MOST_ROWS;

    use super::*;
    use crate::{
        Buttons, Stats,
        fixtures::{drawn, game_on, on},
        shots::Screen,
        skills::Laid,
        tests::press,
    };

    /// Someone walking a row of poison after the leader, all at 100 HP.
    fn game() -> Game {
        let mut game = game_on(drawn(&[&["......", "..%%%%", "......"]]), 1, 1);
        let _ = game.party.push(Stats::new(1));
        for stats in &mut game.party {
            (stats.hp, stats.max_hp) = (100, 100);
        }
        press(&mut game, Buttons::default(), 5);
        game
    }

    fn hp(game: &Game) -> [u16; 2] {
        [game.party[0].hp, game.party[1].hp]
    }

    fn right() -> Buttons {
        Buttons {
            right: true,
            ..Buttons::default()
        }
    }

    /// In poison it's a twentieth of their HP, again and again, whoever's in
    /// it, down to the last; out of it, nothing.
    #[test]
    fn poison_takes_hp_but_never_the_last() {
        let mut game = game();
        press(&mut game, Buttons::default(), 100);
        assert_eq!(hp(&game), [100, 100]);
        // The leader in, the other not yet.
        let first = on(2, 1).x;
        while game.player.feet().x < first {
            press(&mut game, right(), 1);
        }
        press(&mut game, Buttons::default(), u32::from(FIRST) + 1);
        assert_eq!(hp(&game), [95, 100]);
        assert!(game.poison.turned(0) > 0 && game.poison.turned(1) == 0);
        press(&mut game, Buttons::default(), u32::from(EVERY));
        assert_eq!(hp(&game), [90, 100]);
        // Both.
        press(&mut game, right(), 20);
        press(&mut game, Buttons::default(), 25 * u32::from(EVERY));
        assert_eq!(hp(&game), [1, 1]);
    }

    /// Frozen, it's slid on, and takes nothing.
    #[test]
    fn ice_freezes_it() {
        let mut game = game();
        assert!(game.map.freezable(3, 1) && !game.map.freezable(3, 0));
        assert!(game.map.freeze(4, 1));
        assert!(game.map.iced(3, 1) && !game.map.poison(on(3, 1)));
        game.map.freeze(2, 1);
        press(&mut game, right(), 200);
        assert_eq!(hp(&game), [100, 100]);
        assert!(game.player.feet().x > on(4, 1).x);
    }

    /// Gear that's proof against poison is against this, most of the time.
    #[test]
    fn gear_can_keep_it_off() {
        let rows = ["gx ..", "gt gp", "gw go"];
        let rows = rows.iter().map(|r| defs::row(r).unwrap());
        let rows: heapless::Vec<_, MOST_ROWS> = rows.collect();
        let mut game = game();
        game.party[0].pieces[1] = Some(Laid::at_home(defs::Board::new(&rows), 0));
        assert!(game.party[0].proof(Status::Poison) > 50);
        press(&mut game, right(), 40);
        press(&mut game, Buttons::default(), 12 * u32::from(EVERY));
        let [worn, without] = hp(&game);
        assert!(worn > without + 20, "{worn}, {without}");
    }

    /// Whoever's in it is in it up to the ankles, ripples round them.
    #[test]
    fn they_wade() {
        let game = game();
        let mut actor = game.player;
        actor.pos = Actor::pos_for(Point::new(50, 50));
        let bottom = actor.px().y + 16;
        let rows = |wades: bool| {
            let mut screen = Screen(std::vec![Rgb565::BLACK; 240 * 240]);
            let d = &mut Wading::new(&mut screen, &actor, (wades, 0), 0).unwrap();
            actor.draw(d).unwrap();
            let under = screen.0.split_off(240 * (bottom - DEEP) as usize);
            under.into_iter().filter(|&c| c != Rgb565::BLACK).collect()
        };
        let (dry, wet): (Vec<Rgb565>, Vec<Rgb565>) = (rows(false), rows(true));
        assert!(dry.iter().any(|&c| c != LIGHT));
        assert!(!wet.is_empty() && wet.iter().all(|&c| c == LIGHT));
    }
}
