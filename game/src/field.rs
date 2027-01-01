//! What A and Y do on the map: who or what's ahead, casting there, the hint
//! in the corner, and the spark.

use defs::HINT;
use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    Game, HINT_FADE, Note, PEEK_ITEM, PEEK_SONG, REVEAL, SCAN_RAMP,
    actor::overlaps,
    assets::{self, Sfx, Sheet, Use, Warp},
    cards, dark,
    fishing::Fishing,
    flute,
    items::{self, Gain, Stats},
    map,
    menu::{self, Menu},
    npc::{self, CastAt, Npc, Pick},
    scaled::{Dim, Scaled},
    skills::{self, Kind},
    spell_fx,
    ui::{self, HINT_FONT, Pad},
    within,
};

/// Ticks the name of a place arrived at is up.
const PLACE_TICKS: u16 = 150;
/// Ticks it takes to fade in, and out.
const PLACE_FADE: u16 = 24;
/// A place's name, drawn so many times: edged in black, to read on snow
/// too.
const EDGED: [(Point, Rgb565); 6] = [
    (Point::new(-1, 0), Rgb565::BLACK),
    (Point::new(1, 0), Rgb565::BLACK),
    (Point::new(0, -1), Rgb565::BLACK),
    (Point::new(0, 1), Rgb565::BLACK),
    (Point::new(1, 1), Rgb565::BLACK),
    (Point::new(0, 0), ui::WHITE),
];
/// How far from a place on an overworld, in pixels, the leader's at it.
pub(crate) const PLACE_REACH: i32 = 4;
/// How fast a spark runs, in pixels a tick, how far apart the glints it
/// leaves are, in ticks, and how long they last.
const SPARK_SPEED: i32 = 2;
const SPARK_GLINTS: u16 = 2;
const SPARK_FADE: u16 = 7 * SPARK_GLINTS;
/// How long the arc behind a spark is, in ticks of its run, and the
/// colour it glows.
const SPARK_ARC: u16 = 14;
const SPARK_GLOW: Rgb565 = Rgb565::new(31, 56, 6);

/// What Scan★ shows over a thing or someone on the map, see [`Game::peek`].
#[derive(Clone, PartialEq)]
pub(crate) enum Peek {
    /// What's in it, by its icon.
    Holds(&'static Sheet),
    /// How a song they listen for goes, somewhere in it.
    Listens(flute::Passage),
}

/// What Y does here, see [`Game::y_does`].
pub(crate) enum YDoes {
    /// Casts at someone ahead who takes spells.
    Npc(usize),
    /// Ice at water ahead, on this tile.
    Water(Point),
    /// This item, where a [`Hint`](assets::Hint) says so.
    Item(usize),
    /// Around the leader: Scan★, if it's known; Fire, on a dark map not
    /// yet lit, if someone can cast it; or the flute.
    Around { reveal: bool, light: bool },
}

/// The action buttons' hint in the corner, see [`Game::draw_hints`].
#[derive(Clone, Copy, Default)]
pub(crate) struct Hints {
    /// What A would do here, if anything, in a word; Y, always the same, as
    /// it opens what there is to choose from, but where a [`Hint`](assets::Hint) names what
    /// to use, and whether it can be, or is only shown grey; and X, open the
    /// bag on what just came, see [`Game::recent`], or what A would do at
    /// what they ride, seen from outside.
    pub(crate) a: Option<&'static str>,
    pub(crate) y: Option<(&'static str, bool)>,
    pub(crate) x: Option<&'static str>,
    /// How far it's faded in, to `HINT_FADE`.
    pub(crate) fade: u8,
}

/// A spark running along a line on the map ([`npc::Op::Spark`]), leaving
/// glints behind it: its points, ticks since it set off and when it
/// stopped, at a plate with nothing on it or the end.
pub struct Spark {
    line: &'static [Point],
    ticks: u16,
    stopped: Option<u16>,
}

impl Spark {
    pub fn new(line: &'static [Point]) -> Self {
        Self {
            line,
            ticks: 0,
            stopped: None,
        }
    }

    /// Where it is `ticks` after setting off; `None` past the end.
    fn at(&self, ticks: u16) -> Option<Point> {
        let mut left = i32::from(ticks) * SPARK_SPEED;
        for pair in self.line.windows(2) {
            let d = pair[1] - pair[0];
            let len = d.x.abs().max(d.y.abs());
            if left <= len {
                return Some(pair[0] + d * left / len.max(1));
            }
            left -= len;
        }
        None
    }

    /// A crackling arc along the line just behind it, while it runs, and
    /// glints where it's been lately, each through its frames.
    pub(crate) fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        use embedded_graphics::primitives::{Line, PrimitiveStyle};
        let head = self.stopped.unwrap_or(self.ticks);
        if self.stopped.is_none() {
            // Kinks every couple of pixels, jumping about every other tick.
            let jitter = |t: u16| {
                let h =
                    u32::from(t).wrapping_mul(2_654_435_761) ^ (u32::from(self.ticks / 2) * 40_503);
                let h = h ^ (h >> 13);
                Point::new((h % 7) as i32 - 3, ((h >> 8) % 7) as i32 - 3)
            };
            let kinks = (head.saturating_sub(SPARK_ARC)..=head).rev();
            let kinks = kinks.filter_map(|t| Some(self.at(t)? + jitter(t) * i32::from(t != head)));
            let mut last = None;
            for at in kinks {
                if let Some(from) = last {
                    for (color, width) in [(SPARK_GLOW, 3), (ui::WHITE, 1)] {
                        let style = PrimitiveStyle::with_stroke(color, width);
                        Line::new(from, at).into_styled(style).draw(d)?;
                    }
                }
                last = Some(at);
            }
        }
        let since = self.ticks.saturating_sub(SPARK_FADE - 1);
        for t in (since..=head).filter(|t| t % SPARK_GLINTS == 0) {
            if let Some(at) = self.at(t) {
                assets::FX_GLINT.draw(d, at, self.ticks - t)?;
            }
        }
        Ok(())
    }
}

/// How far ahead Y casts on the field, in pixels from the feet: three
/// tiles, like Golden Sun's Psynergy.
const CAST_REACH: i32 = 48;

impl Game {
    /// Opens one of `item`, which turns into one of what it holds, by how
    /// often (a card only with the Cards), with a note: "Got Honey".
    pub(crate) fn open(&mut self, item: usize) {
        let items::Effect::Random(choices) = assets::ITEMS[item].effect else {
            return;
        };
        let Some(gain) = self.pick(choices) else {
            return;
        };
        self.inventory[item] -= 1;
        self.unseen.came(gain);
        match gain {
            Gain::Item(got) => {
                items::add(&mut self.inventory, got, 1);
            }
            Gain::Card(card) => self.cards.add(cards::Card::new(card, &mut self.rng)),
            Gain::Cards => return,
        }
        let _ = self.notes.push_back(Note::Got(gain, 1));
        if let Some(menu) = &mut self.menu {
            menu.fit_cursor(&self.inventory);
        }
        self.play(Sfx::Item);
    }

    /// One of `choices` by how often, out of their sum; a card only with
    /// the Cards to keep it in.
    pub(crate) fn pick(&mut self, choices: &[(Gain, u8)]) -> Option<Gain> {
        let case = self.inventory[assets::CARD_CASE] > 0;
        items::pick(choices, case, &mut self.rng)
    }

    /// A tick of a spark's run: on along its line, out at a plate with
    /// nothing on it (in a puff), or at the line's end; gone once its
    /// glints have faded.
    pub(crate) fn update_spark(&mut self) {
        let Some(spark) = &mut self.spark else {
            return;
        };
        spark.ticks += 1;
        if let Some(end) = spark.stopped {
            if spark.ticks > end + SPARK_FADE {
                self.spark = None;
            }
            return;
        }
        let Some(at) = spark.at(spark.ticks) else {
            spark.stopped = Some(spark.ticks - 1);
            return;
        };
        let (plates, flags) = (self.map.plates(), &self.flags);
        if (plates.iter()).any(|&(area, flag)| area.contains(at) && !flags[usize::from(flag)]) {
            spark.stopped = Some(spark.ticks);
            let _ = self.puffs.push((at, 0));
            self.play(Sfx::Denied);
        }
    }

    /// Y: a skill at a monster sneaked up on, or a spell at what's ahead.
    pub(crate) fn press_y(&mut self) {
        self.precast = None;
        // Sneaked up on a monster: a skill to strike first with, time
        // stopped while it's chosen; or a spell at what's ahead.
        match self.monster_ahead() {
            Some(monster) if !menu::casts(&self.party, true).is_empty() => {
                self.menu = Some(Menu::sneak(self.no_card(monster.1)));
                self.sneaking = Some(monster);
                self.play(Sfx::Open);
            }
            _ => self.cast_ahead(),
        }
    }

    /// Why Card won't do on `monster`, if it won't.
    pub(crate) fn no_card(&self, monster: u16) -> Option<&'static str> {
        match crate::battle::kind_of(monster).card {
            _ if self.inventory[assets::CARD_CASE] == 0 => Some("Needs the Cards"),
            None => Some("No card for it."),
            Some(_) => None,
        }
    }

    /// The action buttons' hint: lit while they'd do something, faded out
    /// while nothing would, or something else is up.
    pub(crate) fn update_hints(&mut self, locked: bool) {
        let free = self.dialogue.is_none()
            && !locked
            && self.menu.is_none()
            && self.pick == Pick::None
            && self.fishing.is_none()
            && self.holding.is_none();
        let (a, y) = match free {
            true => (self.a_does(), self.y_hint()),
            false => (None, None),
        };
        self.place = self.place_shown();
        // X as soon as what came is held up, as it works then (above).
        let new = self.recent.is_some() && self.dialogue.is_none() && !locked;
        let aboard = self.riding().filter(|_| free).map(|i| self.npcs[i].def);
        let x = match aboard {
            Some(def) => def.talk.map(|_| def.a),
            None => new.then_some("BAG"),
        };
        let fade = self.hints.fade;
        self.hints = Hints {
            a,
            y,
            x,
            fade: match a.or(y.map(|(word, _)| word)).or(x) {
                Some(_) => (fade + 1).min(HINT_FADE),
                None => fade.saturating_sub(1),
            },
        };
    }

    /// Y on the field: casts at the first thing ahead, up to three tiles
    /// off, with an `(on cast …)` section, if anyone knows a spell or the
    /// bag holds a scroll of one.
    pub(crate) fn cast_ahead(&mut self) {
        match self.y_does() {
            Some(YDoes::Npc(npc)) => {
                if !self.npcs[npc].busy() {
                    self.npcs[npc].trigger(npc::CAST_EVENT);
                }
            }
            Some(YDoes::Item(assets::PAN_FLUTE)) => {
                self.play(Sfx::Open);
                self.flute_up(crate::flute::Flute::new());
            }
            Some(YDoes::Item(item)) => self.open_bag_at(item),
            Some(YDoes::Water(_) | YDoes::Around { .. }) => {
                self.pick = self.casting_ahead().unwrap_or(Pick::None);
            }
            None => {}
        }
    }

    /// The spells Y would have to choose from here, and what for: those
    /// someone ahead asks for first thing, or for water, or around.
    pub(crate) fn casting_ahead(&self) -> Option<Pick> {
        let (spells, scrolls, at) = match self.y_does()? {
            YDoes::Npc(npc) => match *self.npcs[npc].first_op(npc::CAST_EVENT, &self.flags)? {
                npc::Op::AskCast {
                    spells, scrolls, ..
                } => (spells, scrolls, CastAt::Npc(npc)),
                _ => return None,
            },
            YDoes::Water(tile) => (assets::ICE_SPELLS, assets::ICE_SCROLLS, CastAt::Water(tile)),
            // A look around for what's hidden; once revealed, Scan★ again
            // lets it go, for nothing, in case it's in the way. And the
            // Pan Flute, first of the items, where it'd do something.
            YDoes::Around { reveal, light } => (
                match (reveal, light) {
                    (true, true) => assets::REVEAL_LIGHT_SPELLS,
                    (true, false) => assets::REVEAL_SPELLS,
                    (false, true) => assets::LIGHT_SPELLS,
                    (false, false) => &[],
                },
                if light { assets::LIGHT_SCROLLS } else { &[] },
                match self.reveal {
                    Some(_) => CastAt::Dispel,
                    None => CastAt::Reveal,
                },
            ),
            YDoes::Item(_) => return None,
        };
        Some(Pick::Casting {
            spells,
            scrolls,
            at,
        })
    }

    /// What Y would do here, see [`Game::cast_ahead`]: use the item the
    /// place is for, if it's in the bag; else nothing unless
    /// someone can cast or has a scroll or the flute's of use; at someone
    /// ahead who takes spells; else at water ahead not yet frozen, for
    /// Ice, if anyone can cast it; else around, with Scan★, Fire on a dark
    /// map not yet lit, or the flute.
    pub(crate) fn y_does(&self) -> Option<YDoes> {
        if let Some(Use::Item(item)) = self.hint()
            && self.inventory[item] > 0
        {
            return Some(YDoes::Item(item));
        }
        let scroll = |(item, &n): (usize, &u8)| {
            n > 0 && skills::taught(item).is_some_and(|s| assets::SKILLS[s].cast())
        };
        let flute = self.flute_useful();
        if menu::casts(&self.party, false).is_empty()
            && !self.inventory.iter().enumerate().any(scroll)
            && !flute
        {
            return None;
        }
        let p = &self.player;
        let target = (2..=CAST_REACH / 4).find_map(|k| {
            let at = p.feet() + p.dir.delta() * (k * 4);
            let castable = |s, i| {
                npc::can_cast(&self.party, &self.inventory, s)
                    && (assets::SKILLS[s].kind != Kind::Steal || self.stealable(i))
            };
            self.npcs.iter().enumerate().position(|(i, npc)| {
                npc.present()
                    && npc.actor.level == p.level
                    && npc.actor.hitbox().offset(4).contains(at)
                    && npc.takes(&self.flags, |s| castable(s, i), flute)
            })
        });
        if let Some(npc) = target {
            return Some(YDoes::Npc(npc));
        }
        let ice = |&s: &u16| self.party.iter().any(|m| m.knows(usize::from(s)));
        let scroll = |&i: &u16| self.inventory[usize::from(i)] > 0;
        let can = assets::ICE_SPELLS.iter().any(ice) || assets::ICE_SCROLLS.iter().any(scroll);
        let water = (1..=CAST_REACH / map::TILE)
            .map(|k| map::tile_of(p.feet() + p.dir.delta() * (k * map::TILE)))
            .find(|t| self.map.freezable(t.x, t.y) && !self.map.iced(t.x, t.y));
        if let Some(tile) = water
            && can
            && p.level == 0
        {
            return Some(YDoes::Water(tile));
        }
        let knows = |&s: &u16| {
            let s = usize::from(s);
            (self.party.iter()).any(|m| m.spells().iter().any(|&(k, _)| k == s))
        };
        let reveal = assets::REVEAL_SPELLS.iter().any(knows);
        let fire = assets::LIGHT_SPELLS.iter().any(ice) || assets::LIGHT_SCROLLS.iter().any(scroll);
        let light = fire && self.dark() && !self.lantern;
        (reveal || light || flute).then_some(YDoes::Around { reveal, light })
    }

    /// How dark it is here, in a hundred: not at all once the flag of the
    /// map's `lit` is set, if it has one.
    pub(crate) fn darkness(&self) -> u8 {
        let map = self.map.data();
        match map.lit {
            Some(flag) if self.flags[usize::from(flag)] => 0,
            _ => map.dark,
        }
    }

    /// Whether it's so dark that it takes a light to see: the leader gives
    /// off a little, and Fire makes a lantern.
    pub(crate) fn dark(&self) -> bool {
        self.darkness() > dark::DUSK
    }

    /// Where Scan★'s look is centred: in a battle, where whoever holds it
    /// there looks; else where it was cast on the map.
    pub(crate) fn scan_centre(&self) -> Option<Point> {
        match &self.battle {
            Some(battle) => battle.scan_at(&self.party),
            None => self.reveal,
        }
    }

    /// What Scan★ shows over `npc` on the map, its look all in, blinking as
    /// the ticks go by: what's in a chest that's still shut; or how a song
    /// they listen for goes, one after another if there are more.
    pub(crate) fn peek(&self, npc: &Npc) -> Option<Peek> {
        let at = self.reveal.filter(|_| self.battle.is_none())?;
        if self.scan.1 < 2 * SCAN_RAMP || !npc.present() || !within(npc.actor.feet(), at, REVEAL) {
            return None;
        }
        if let Some(icon) = npc.holds(&self.flags) {
            return (self.tick % PEEK_ITEM.1 < PEEK_ITEM.0).then_some(Peek::Holds(icon));
        }
        let events = npc.def.events.iter().map(|&(event, _)| event);
        let mut songs: heapless::Vec<_, 8> = events
            .filter(|event| npc.first_op(event, &self.flags).is_some())
            .filter_map(flute::passage)
            .collect();
        if songs.is_empty() || self.tick % PEEK_SONG.1 >= PEEK_SONG.0 {
            return None;
        }
        let turn = (self.tick / PEEK_SONG.1) as usize % songs.len();
        Some(Peek::Listens(songs.swap_remove(turn)))
    }

    /// What to use where the leader stands, if a [`Hint`](assets::Hint) there says.
    pub(crate) fn hint(&self) -> Option<Use> {
        Some(self.map.hint(self.player.feet())?.what)
    }

    /// Whether what a hint says can be done now: the item's in the bag; or
    /// someone knows the spell and has the MP, or there's a scroll of it,
    /// and Y would cast it at something here.
    fn can_use(&self, what: Use) -> bool {
        let spell = match what {
            Use::Item(item) => return self.inventory[item] > 0,
            Use::Spell(spell) => spell,
        };
        let one = |list: &[u16]| list.contains(&(spell as u16));
        let scroll = (0..self.inventory.len())
            .any(|i| self.inventory[i] > 0 && skills::taught(i) == Some(spell));
        let caster = |m: &Stats| m.knows(spell) && m.mp >= m.cost(spell, None);
        (scroll || self.party.iter().any(caster))
            && match self.y_does() {
                Some(YDoes::Npc(npc)) => self.npcs[npc].takes(&self.flags, |s| s == spell, false),
                Some(YDoes::Water(_)) => one(assets::ICE_SPELLS),
                Some(YDoes::Around { reveal, light }) => {
                    reveal && one(assets::REVEAL_SPELLS) || light && one(assets::LIGHT_SPELLS)
                }
                Some(YDoes::Item(_)) | None => false,
            }
    }

    /// The Y hint's word, and whether it's lit, not grey: what a [`Hint`](assets::Hint)
    /// says to use here, lit when it can be; else if Y would do something,
    /// Scan★ around only with a secret thing or way within its reach. A
    /// hint, that; Scan★ still works anywhere.
    pub(crate) fn y_hint(&self) -> Option<(&'static str, bool)> {
        if self.map.played_as().is_some() || self.riding().is_some() {
            return None;
        }
        if let Some(hint) = self.map.hint(self.player.feet()) {
            return Some((hint.name, self.can_use(hint.what)));
        }
        let does = match self.y_does() {
            Some(YDoes::Around {
                reveal,
                light: false,
            }) => {
                let feet = self.player.feet();
                let near = |at: Point| within(at, feet, REVEAL);
                let secret =
                    (self.npcs.iter()).any(|n| n.def.secret && !n.hidden && near(n.actor.feet()));
                let way =
                    (self.map.warps().iter()).any(|w| self.hidden(w) && near(w.area.center()));
                reveal && (secret || way) || self.flute_useful()
            }
            does => does.is_some(),
        };
        does.then_some(("USE", true))
    }

    /// What A would do here, if anything: strike a monster ahead first,
    /// talk to someone ahead, or fish in water ahead with the rod.
    pub(crate) fn a_does(&self) -> Option<&'static str> {
        if self.monster_ahead().is_some() {
            return Some("FIGHT");
        }
        let ahead = (self.npc_in_front().map(|i| &self.npcs[i])).filter(|npc| !npc.busy());
        if let Some(def) = ahead.map(|npc| npc.def).filter(|def| def.talk.is_some()) {
            // A chest that's been opened: nothing in it, but to see that.
            let empty = def.opened.is_none()
                && (def.chest).is_some_and(|open| self.flags[usize::from(open)]);
            let word = match def.plot {
                Some(plot) => plot.a(&self.flags),
                None if empty => "CHECK",
                None => def.a,
            };
            // Nothing for one that's hidden, `(on interact hidden …)`.
            return Some(word).filter(|word| !word.is_empty());
        }
        if self.place_near().is_some_and(|place| !self.hidden(place)) {
            return Some("ENTER");
        }
        let fish = self.map.played_as().is_none()
            && self.riding().is_none()
            && self.has_rod()
            && Fishing::water(&self.map, self.player.feet(), self.player.dir).is_some();
        fish.then_some("FISH")
    }

    /// The place on an overworld the leader's at, if any: up against it, or
    /// on it, as nobody's kept off a secret one. Riding by, it's none.
    pub(crate) fn place_near(&self) -> Option<&'static Warp> {
        if self.riding().is_some() {
            return None;
        }
        let me = self.player.hitbox();
        let near = |warp: &&Warp| overlaps(&warp.area.offset(PLACE_REACH), &me);
        self.map
            .overworld()
            .then(|| self.map.warps().iter().find(near))?
    }

    /// Whether nothing's to say that a warp is there: it's secret, not
    /// revealed by Scan★ and, on an overworld, not been to.
    pub(crate) fn hidden(&self, warp: &Warp) -> bool {
        let visited = warp
            .visited
            .is_some_and(|flag| self.flags[usize::from(flag)]);
        warp.secret && !visited && self.reveal.is_none()
    }

    /// Into the place the leader's at. Its name's been up, if it's known.
    pub(crate) fn enter_place(&mut self, place: &'static Warp) {
        if !self.hidden(place) {
            self.place = Some((place.map, PLACE_TICKS));
        }
        self.leave_by(place);
    }

    /// Whose name's up next tick, and for how long it has been: on an
    /// overworld it stays while the leader's at a place, then fades.
    fn place_shown(&self) -> Option<(u8, u16)> {
        // Going in, it's as it was left.
        if self.transition.is_some() {
            return self.place;
        }
        let near = self.place_near().filter(|place| !self.hidden(place));
        match (near.map(|place| place.map), self.place) {
            (Some(map), Some((at, t))) if at == map => {
                Some((map, (t.min(PLACE_TICKS - t) + 1).min(PLACE_FADE)))
            }
            (Some(map), _) => Some((map, 0)),
            (None, Some((at, t))) if self.map.overworld() => {
                Some((at, (t.max(PLACE_TICKS - t) + 1).min(PLACE_TICKS)))
            }
            (None, place) => place.map(|(at, t)| (at, (t + 1).min(PLACE_TICKS))),
        }
    }

    /// On map `to` now: its name's to come up if it's a place that has it
    /// announced, and not where the party just was, like a town come out to
    /// from one of its houses. An overworld leaves every place behind.
    pub(crate) fn announce(&mut self, to: u8) {
        if self.map.overworld() {
            self.place = None;
        } else if self.map.announced().is_some() && self.place.is_none_or(|(at, _)| at != to) {
            self.place = Some((to, 0));
        }
    }

    /// On an overworld, the name of the place the leader's at, over it on
    /// the map, small; or just inside, with the party in the way, all of it
    /// within `view`.
    pub(crate) fn draw_label<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: &Rectangle,
    ) -> Result<(), D::Error> {
        let Some((place, t)) = self.place.filter(|_| self.map.overworld()) else {
            return Ok(());
        };
        let feet = self.player.feet();
        // The nearest way in, if it has more.
        let ways = self.map.warps().iter().filter(|warp| warp.map == place);
        let far = |warp: &&Warp| {
            let off = warp.area.center() - feet;
            off.x.abs() + off.y.abs()
        };
        let Some(area) = ways.min_by_key(far).map(|warp| warp.area) else {
            return Ok(());
        };
        let name = assets::MAPS[usize::from(place)].name;
        let wide = name.len() as i32 * ui::CHAR.width as i32;
        let (left, top) = (view.top_left.x + 2, area.top_left.y);
        let right = left + view.size.width as i32 - 4 - wide;
        let y = match feet.y <= top {
            true => top + 6,
            false => top - 4 - ui::CHAR.height as i32,
        };
        let at = Point::new((area.center().x - wide / 2).min(right).max(left), y);
        let mut d = Dim {
            inner: d,
            light: (t.min(PLACE_TICKS - t) / 3).min(8) as u8,
        };
        if d.light == 0 {
            return Ok(());
        }
        for (off, color) in EDGED {
            ui::text(&mut d, name, at + off, color)?;
        }
        Ok(())
    }

    /// The name of the place arrived at, near the top, faded in and out.
    pub(crate) fn draw_place<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
    ) -> Result<(), D::Error> {
        let (Some(name), Some((_, t))) = (self.map.announced(), self.place) else {
            return Ok(());
        };
        let light = t.min(PLACE_TICKS - t) / 3;
        if light == 0 || self.map.overworld() {
            return Ok(());
        }
        let wide = name.len() as i32 * ui::CHAR.width as i32;
        let at = Point::new((d.bounding_box().size.width as i32 - wide) / 2, 12);
        let mut d = Dim {
            inner: d,
            light: light.min(8) as u8,
        };
        for (off, color) in EDGED {
            let at = at + off;
            ui::text(&mut d, name, at, color)?;
            let line = Rectangle::new(at + Point::new(-4, 12), Size::new(wide as u32 + 7, 1));
            d.fill_solid(&line, color)?;
        }
        Ok(())
    }

    /// The action buttons in the corner: A, Y and X lit while they'd do
    /// something here, that beside them in a word, the rest faded in with
    /// them; out of the way while anything else is up. The words are in the
    /// screen's own pixels, thinner than the game's.
    pub(crate) fn draw_hints<D: DrawTarget<Color = Rgb565>>(
        &self,
        screen: &mut Scaled<D>,
    ) -> Result<(), D::Error> {
        let light = self.hints.fade;
        if light == 0 {
            return Ok(());
        }
        let (view, scale) = (screen.size(), screen.scale() as i32);
        // Room for a word on either side.
        let letter = HINT_FONT.character_size.width as i32;
        let room = (HINT as i32 * letter + scale - 1) / scale;
        let middle = Point::new(view.width as i32 - room - 13, view.height as i32 - 13);
        let Hints { a, y, x, .. } = self.hints;
        let pad = Pad {
            words: [x, y.map(|(word, _)| word), a, None],
            grey: matches!(y, Some((_, false))),
            soft: !self.dark(),
            light,
            // Where there's something to use just here, and it can be.
            ripples: (matches!(y, Some((_, true))) && self.hint().is_some()).then_some(1),
            ..Pad::default()
        };
        pad.draw(screen, middle)
    }

    /// What A would start now, see [`Game::npc_in_front`]: an NPC with
    /// something to say, not saying it yet, when nothing else is up. What
    /// they ride needs no pointing at.
    pub(crate) fn actionable(&self) -> Option<usize> {
        let busy = self.dialogue.is_some()
            || self.menu.is_some()
            || self.battle.is_some()
            || self.fishing.is_some()
            || self.slide.is_some()
            || self.jump.is_some()
            || self.sleep.is_some()
            || self.riding().is_some()
            || self.npcs.iter().any(Npc::locks);
        let i = self.npc_in_front().filter(|_| !busy)?;
        let npc = &self.npcs[i];
        (npc.def.talk.is_some() && !npc.busy()).then_some(i)
    }

    /// Who the player would talk to: right in front, or across something
    /// solid a tile wide, like a shopkeeper behind a counter. What's to be
    /// taken only from right before it, not through a wall. From what they
    /// ride, whoever's near, whichever way it's headed, but no chests.
    pub(crate) fn npc_in_front(&self) -> Option<usize> {
        if let Some(ride) = self.riding() {
            let ship = &self.npcs[ride].actor;
            let near = ship.hitbox().offset(map::TILE);
            return (self.npcs.iter().enumerate()).position(|(i, npc)| {
                i != ride
                    && npc.solid()
                    && npc.def.chest.is_none()
                    && npc.actor.level == ship.level
                    && overlaps(&npc.actor.hitbox(), &near)
            });
        }
        let p = &self.player;
        let ahead = |distance: i32| p.feet() + p.dir.delta() * distance;
        let at = |reach: Point, across: bool| {
            self.npcs.iter().position(|npc| {
                npc.solid()
                    && (!across || npc.def.across())
                    && npc.actor.level == p.level
                    && npc.actor.hitbox().offset(4).contains(reach)
            })
        };
        at(ahead(8), false).or_else(|| {
            let counter = Rectangle::new(ahead(8), Size::new(1, 1));
            self.map
                .is_blocked(&counter, p.level)
                .then(|| at(ahead(8 + map::TILE), true))
                .flatten()
        })
    }

    /// Party member `caster` casts `skill` at the NPC that asked for it,
    /// see [`Pick::Casting`]: its look plays there, then the script goes
    /// on.
    pub(crate) fn cast_spell(&mut self, skill: usize, caster: usize) {
        let Pick::Casting { at, .. } = self.pick else {
            return;
        };
        let at = match at {
            CastAt::Npc(npc) => self.npcs[npc].actor.px(),
            CastAt::Water(tile) => tile * map::TILE,
            CastAt::Reveal | CastAt::Dispel => self.player.px(),
        } + Point::new(8, 8);
        self.spell_fx = Some((skill, at, 0, caster));
        self.caster = caster;
        self.play(spell_fx(skill).1);
    }

    /// A tick of a spell cast on the map; once it's played, the script
    /// that asked for it has it.
    pub(crate) fn update_spell_fx(&mut self) {
        let Some((skill, at, t, caster)) = self.spell_fx else {
            return;
        };
        if t + 1 < spell_fx(skill).0.lasts() {
            self.spell_fx = Some((skill, at, t + 1, caster));
        } else {
            self.spell_fx = None;
            let light = assets::LIGHT_SPELLS.contains(&(skill as u16));
            self.pick = match self.pick {
                // Fire around, in the dark: the lantern.
                Pick::Casting {
                    at: CastAt::Reveal | CastAt::Dispel,
                    ..
                } if light => {
                    self.lantern = true;
                    Pick::None
                }
                Pick::Casting {
                    at: CastAt::Water(tile),
                    ..
                } => {
                    self.map.freeze(tile.x, tile.y);
                    Pick::None
                }
                Pick::Casting {
                    at: CastAt::Reveal, ..
                } => {
                    self.reveal = Some(self.player.feet());
                    Pick::None
                }
                Pick::Casting {
                    at: CastAt::Dispel, ..
                } => {
                    self.reveal = None;
                    self.hide_by_flags();
                    Pick::None
                }
                _ => Pick::Picked(Some(skill as u16)),
            };
        }
    }
}
