//! Maps made in Tiled (`maps/*.tmx`), converted at build time.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    actor::Dir,
    assets::{self, Hint, Level, Lying, MapData, Warp, Water},
    flow::{Glints, WATER},
    grown::Floor,
    items::Gain,
    mirror::GLASS,
    poison,
    scaled::{SHADOW_LIGHT, Shade, dim},
};

/// Tile size in pixels.
pub const TILE: i32 = 16;

/// The tile pixel `at` is on.
pub fn tile_of(at: Point) -> Point {
    Point::new(at.x.div_euclid(TILE), at.y.div_euclid(TILE))
}

/// Where someone's feet are, standing in the middle of `tile`.
pub fn feet_on(tile: Point) -> Point {
    tile * TILE + Point::new(8, 14)
}

pub struct Map {
    data: &'static MapData,
    /// Ground tiles whose water Ice froze, a bit each, see [`Map::freeze`];
    /// gone with the map.
    ice: [u32; ICE_WORDS],
    /// Its floor, if it's grown, in place of the levels painted.
    floor: Option<Floor>,
    /// Which of its [`MapData::gates`] are shut, a bit each: their layers
    /// aren't there.
    shut: u32,
    /// Which of its waters aren't there by their gates, a bit each.
    dry: u16,
}

const ICE_WORDS: usize = assets::MAX_CELLS.div_ceil(32);

impl Map {
    pub const fn new(data: &'static MapData) -> Self {
        Self {
            data,
            ice: [0; ICE_WORDS],
            floor: None,
            shut: 0,
            dry: 0,
        }
    }

    /// Shows the layers that are there by these `flags`, and no others, and has
    /// fish only in the waters that are; whether any of those came or went.
    pub(crate) fn open_gates(&mut self, flags: &[bool]) -> bool {
        let gates = self.data.gates.iter().enumerate();
        let shut = gates.filter(|(_, gate)| flags[usize::from(gate.flag)] != gate.set);
        self.shut = shut.fold(0, |shut, (i, _)| shut | 1 << i);
        let there = |water: &Water| {
            let mut gates = water.gates.iter();
            gates.all(|&(flag, set)| flags[usize::from(flag)] == set)
        };
        let waters = self.data.fishing.iter().enumerate();
        let dry = waters.filter(|(_, water)| !there(water));
        let dry = dry.fold(0, |dry, (i, _)| dry | 1 << i);
        core::mem::replace(&mut self.dry, dry) != dry
    }

    /// Which layers of `level`, or of those above everyone, aren't there, a
    /// bit each.
    fn hidden(&self, level: Option<usize>) -> u16 {
        let gates = self.data.gates.iter().enumerate();
        let shut = gates
            .filter(|(i, gate)| self.shut & 1 << i != 0 && gate.level.map(usize::from) == level);
        shut.fold(0, |hidden, (_, gate)| hidden | 1 << gate.layer)
    }

    /// The layers above everyone that are there, by their place among all.
    fn above(&self) -> impl DoubleEndedIterator<Item = (usize, &'static [u16])> {
        let hidden = self.hidden(None);
        let layers = self.data.above.iter().copied().enumerate();
        layers.filter(move |(i, _)| hidden & 1 << i == 0)
    }

    /// Grows its floor anew, if it's a map that's grown.
    pub(crate) fn grow(&mut self, rng: &mut u32) {
        let (width, height) = (self.data.width as usize, self.data.height as usize);
        self.floor = (self.data.grown).then(|| Floor::grow(width, height, rng));
    }

    /// Its floor, if that has been grown.
    pub(crate) fn floor(&self) -> Option<&Floor> {
        self.floor.as_ref()
    }

    /// What it's made of, as the build made it.
    pub fn data(&self) -> &'static MapData {
        self.data
    }

    /// Tile (tx, ty)'s place in the layers, if it's on the map.
    fn cell(&self, tx: i32, ty: i32) -> Option<usize> {
        let (w, h) = (self.data.width as i32, self.data.height as i32);
        ((0..w).contains(&tx) && (0..h).contains(&ty)).then_some((ty * w + tx) as usize)
    }

    /// Whether tile (tx, ty) is ice: painted there, or water Ice froze.
    pub fn iced(&self, tx: i32, ty: i32) -> bool {
        let middle = Point::new(tx, ty) * TILE + Point::new(TILE / 2, TILE / 2);
        self.froze(tx, ty) || self.data.ice.iter().any(|area| area.contains(middle))
    }

    /// Whether tile (tx, ty) is water on the ground Ice froze.
    fn froze(&self, tx: i32, ty: i32) -> bool {
        (self.cell(tx, ty)).is_some_and(|i| self.ice[i / 32] & 1 << (i % 32) != 0)
    }

    /// Whether the ground's water at tile (tx, ty) can freeze: in the way, or
    /// poison, and not where it flows.
    pub fn freezable(&self, tx: i32, ty: i32) -> bool {
        let Some(i) = self.cell(tx, ty) else {
            return false;
        };
        let ground = self.level(0);
        let middle = Point::new(tx, ty) * TILE + Point::new(TILE / 2, TILE / 2);
        (ground.collision()[i] != 0 || self.poisoned(tx, ty))
            && ground
                .layers()
                .any(|(layer, _)| assets::frozen(layer[i]).is_some())
            && !self
                .data
                .flowing
                .iter()
                .any(|(area, _)| area.contains(middle))
    }

    /// Whether there's poison to stand in at `at`, on the ground: nothing on it,
    /// nor frozen over.
    pub fn poison(&self, at: Point) -> bool {
        let tile = tile_of(at);
        !self.froze(tile.x, tile.y)
            && (self.painted(at, 0, 0)).is_some_and(|(color, _)| poison::is(color))
    }

    /// Whether there's any in tile (tx, ty), by a few of its pixels.
    fn poisoned(&self, tx: i32, ty: i32) -> bool {
        let at = Point::new(tx, ty) * TILE;
        let mut inside = [1, 8, 14].into_iter();
        inside.any(|y| {
            [1, 8, 14]
                .iter()
                .any(|&x| self.poison(at + Point::new(x, y)))
        })
    }

    /// Freezes the water in the 3×3 tiles around (tx, ty), to walk on
    /// until the map is left; whether any froze.
    pub fn freeze(&mut self, tx: i32, ty: i32) -> bool {
        let mut any = false;
        for (x, y) in (ty - 1..=ty + 1).flat_map(|y| (tx - 1..=tx + 1).map(move |x| (x, y))) {
            if let Some(i) = self
                .cell(x, y)
                .filter(|_| self.freezable(x, y) && !self.froze(x, y))
            {
                self.ice[i / 32] |= 1 << (i % 32);
                any = true;
            }
        }
        any
    }

    pub fn size_px(&self) -> Size {
        Size::new(self.data.width, self.data.height) * TILE as u32
    }

    /// The waters to fish in, its `fishing` rectangles.
    pub fn waters(&self) -> &'static [Water] {
        self.data.fishing
    }

    /// What lies in its waters, caught once.
    pub fn lying(&self) -> &'static [Lying] {
        self.data.lying
    }

    /// What grows or lies about, for Forage.
    pub fn forage(&self) -> &'static [(Gain, u8)] {
        self.data.forage
    }

    /// The water to fish in at `at`, if any is there and not frozen over.
    pub fn fishing_at(&self, at: Point) -> Option<&'static Water> {
        if self.froze(at.x.div_euclid(TILE), at.y.div_euclid(TILE)) {
            return None;
        }
        let mut waters = self.data.fishing.iter().enumerate();
        let there =
            |&(i, water): &(usize, &Water)| self.dry & 1 << i == 0 && water.area.contains(at);
        waters.find(there).map(|(_, water)| water)
    }

    /// Where water flows, and which way.
    pub fn flows(&self) -> &'static [(Rectangle, Dir)] {
        self.data.flowing
    }

    /// Where the wind blows, and which way.
    pub fn winds(&self) -> &'static [(Rectangle, Dir)] {
        self.data.winds
    }

    /// The map's warps.
    pub fn warps(&self) -> &'static [Warp] {
        self.data.warps
    }

    /// The warp whose area contains `feet`.
    pub fn warp_at(&self, feet: Point) -> Option<&'static Warp> {
        self.data.warps.iter().find(|warp| warp.area.contains(feet))
    }

    pub fn music(&self) -> Option<u8> {
        self.data.music
    }

    /// See [`MapData::music_volume`].
    pub fn music_volume(&self) -> u8 {
        self.data.music_volume
    }

    /// The hint at `at`, of what to use there.
    pub fn hint(&self, at: Point) -> Option<&'static Hint> {
        self.data.hints.iter().find(|h| h.area.contains(at))
    }

    /// Plates, and the flag each sets while a block's on it.
    pub fn plates(&self) -> &'static [(Rectangle, u16)] {
        self.data.plates
    }

    /// Gaps to jump over.
    pub fn gaps(&self) -> &'static [Rectangle] {
        self.data.gaps
    }

    /// Where a smoke bomb takes the party, out of a dungeon.
    pub fn exit(&self) -> Option<&'static Warp> {
        self.data.exit.as_ref()
    }

    /// Its index into `MAPS` (0 for maps that aren't there, like tests').
    pub fn index(&self) -> usize {
        assets::MAPS
            .iter()
            .position(|m| core::ptr::eq(*m, self.data))
            .unwrap_or(0)
    }

    /// Whether the game can be saved from the menu here: no monsters.
    pub fn safe(&self) -> bool {
        self.data.npcs.iter().all(|npc| npc.monster.is_none())
    }

    pub fn npcs(&self) -> &'static [crate::npc::NpcDef] {
        self.data.npcs
    }

    pub fn birds(&self) -> &'static [crate::birds::BirdDef] {
        self.data.birds
    }

    pub fn leaves(&self) -> u8 {
        self.data.leaves
    }

    pub fn clouds(&self) -> u8 {
        self.data.clouds
    }

    pub fn rain(&self) -> bool {
        self.data.rain
    }

    /// Whether it snows there, hard on the days it rains elsewhere.
    pub fn snow(&self) -> bool {
        self.data.snow
    }

    /// Where in a battle a monster's point of this `kind` stands, if the map
    /// says.
    pub fn stand(&self, kind: u16) -> Option<Point> {
        let mut stands = self.data.stands.iter();
        stands.find(|&&(n, _)| n == kind).map(|&(_, at)| at)
    }

    /// Where its torches' flames are.
    pub fn torches(&self) -> &[Point] {
        match &self.floor {
            Some(floor) => &floor.torches,
            None => self.data.torches,
        }
    }

    /// Whether it's seen from further away.
    pub fn far(&self) -> bool {
        self.data.far
    }

    /// Whether its warps are places, entered with A.
    pub fn overworld(&self) -> bool {
        self.data.overworld
    }

    /// Who walks there in the party's place, if anyone.
    pub fn played_as(&self) -> Option<crate::actor::Sprite> {
        self.data.played_as
    }

    /// Its name, if that comes up as the party arrives.
    pub fn announced(&self) -> Option<&'static str> {
        self.data.announced.then_some(self.data.name)
    }

    /// Whether its colours are faded.
    pub fn faded(&self) -> bool {
        self.data.faded
    }

    pub fn level_count(&self) -> usize {
        match self.floor {
            Some(_) => Floor::LEVELS,
            None => self.data.levels.len(),
        }
    }

    /// Level the player switches to when its feet are at `point`: the
    /// highest, where zones overlap.
    pub fn zone_level(&self, point: Point) -> Option<u8> {
        let zones = match &self.floor {
            Some(floor) => &floor.zones,
            None => self.data.zones,
        };
        (zones.iter())
            .filter(|zone| zone.area.contains(point))
            .map(|zone| zone.level)
            .max()
    }

    /// Level `n`, or the highest there is.
    fn level(&self, n: usize) -> Tiles<'_> {
        let n = n.min(self.level_count() - 1);
        match &self.floor {
            Some(floor) => Tiles::Grown(floor, n),
            None => Tiles::Painted(&self.data.levels[n], self.hidden(Some(n))),
        }
    }

    /// Its levels, the ground first.
    fn levels(&self) -> impl DoubleEndedIterator<Item = Tiles<'_>> + ExactSizeIterator {
        (0..self.level_count()).map(|n| self.level(n))
    }

    /// What the tile blocks on `level`: 0 nothing, 1 all of it (also
    /// outside the map), n the part drawn in `SHAPES[n - 2]`.
    fn collision(&self, tx: i32, ty: i32, level: u8) -> u8 {
        if level == 0 && self.froze(tx, ty) {
            return 0;
        }
        let (Ok(x), Ok(y)) = (u32::try_from(tx), u32::try_from(ty)) else {
            return 1;
        };
        let (w, h) = (self.data.width, self.data.height);
        if x >= w || y >= h {
            return 1;
        }
        self.level(level.into()).collision()[(y * w + x) as usize]
    }

    /// Whether `area` (in pixels) overlaps anything solid on `level`, to
    /// the pixel for partly solid tiles.
    pub fn is_blocked(&self, area: &Rectangle, level: u8) -> bool {
        tiles(area).any(|(tx, ty)| match self.collision(tx, ty, level) {
            0 => false,
            1 => true,
            shape => {
                let mask = &assets::SHAPES[usize::from(shape - 2)];
                // The part of `area` on this tile, in its pixels.
                let at = area.top_left - Point::new(tx, ty) * TILE;
                let (x0, y0) = (at.x.max(0), at.y.max(0));
                let x1 = (at.x + area.size.width as i32).min(TILE);
                let y1 = (at.y + area.size.height as i32).min(TILE);
                let columns = ((1u32 << x1) - (1u32 << x0)) as u16;
                (y0..y1).any(|y| mask[y as usize] & columns != 0)
            }
        })
    }

    /// Whether anything is drawn over `area` for someone on `level`: an
    /// `above` layer (tree tops, roofs) or a higher level (a bridge).
    pub fn is_covered(&self, area: &Rectangle, level: u8) -> bool {
        self.is_under_above(area) || self.is_under_level(area, level)
    }

    /// Whether an `above` layer has anything in `area`.
    pub fn is_under_above(&self, area: &Rectangle) -> bool {
        self.above().any(|(_, layer)| self.drawn(layer, area))
    }

    /// Whether a level higher than `level` has anything in `area`.
    pub fn is_under_level(&self, area: &Rectangle, level: u8) -> bool {
        let mut higher = self.levels().skip(usize::from(level) + 1);
        higher.any(|l| l.layers().any(|(layer, _)| self.drawn(layer, area)))
    }

    /// Whether `layer` has a tile in `area`.
    fn drawn(&self, layer: &[u16], area: &Rectangle) -> bool {
        let (w, h) = (self.data.width as i32, self.data.height as i32);
        tiles(area)
            .filter(|&(tx, ty)| (0..w).contains(&tx) && (0..h).contains(&ty))
            .any(|(tx, ty)| layer[(ty * w + tx) as usize] != 0)
    }

    /// Draws the levels in `levels`, for the visible part (`view`, in pixels).
    pub fn draw_levels<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        levels: impl core::ops::RangeBounds<usize>,
        view: &Rectangle,
        time_ms: u32,
    ) -> Result<(), D::Error> {
        let shown = self.levels().enumerate();
        for (_, level) in shown.filter(|(n, _)| levels.contains(n)) {
            for (layer, ground) in level.layers() {
                let shade = if ground { level.shade() } else { &[] };
                self.draw_layer(d, layer, shade, view, time_ms)?;
            }
        }
        Ok(())
    }

    /// The colour of the ground at `at`, as someone on `level` stands on it,
    /// if anything's painted there; as in the light, in the shade too.
    pub fn colour(&self, at: Point, level: u8) -> Option<Rgb565> {
        self.painted(at, level, 0).map(|(color, _)| color)
    }

    /// The colour of the plain water at `at`, `None` where the ground shows
    /// something else: foam or a bank, say, or the streaks on ice.
    pub fn water(&self, at: Point, time_ms: u32) -> Option<Rgb565> {
        let (color, ground) = self.painted(at, 0, time_ms)?;
        (color == WATER).then(|| match ground && self.shaded(at) {
            true => dim(color, SHADOW_LIGHT),
            false => color,
        })
    }

    /// The loudest ambient sound at `at`, and its volume, of 255: all of it
    /// in its area, falling off with the square of the distance.
    pub fn ambient(&self, at: Point) -> Option<(u8, u8)> {
        let heard = self.data.ambients.iter().map(|ambient| {
            let (from, to) = (
                ambient.area.top_left,
                ambient.area.top_left + ambient.area.size,
            );
            let away = at - Point::new(at.x.clamp(from.x, to.x), at.y.clamp(from.y, to.y));
            let far = (away.x * away.x + away.y * away.y).isqrt();
            let near = (ambient.reach - far).max(0);
            let volume = 255 * near * near / (ambient.reach * ambient.reach);
            (ambient.sound, volume as u8)
        });
        heard.max_by_key(|&(_, volume)| volume)
    }

    /// Whether some of what's above is clear, see [`MapData::clear`].
    pub fn has_clear(&self) -> bool {
        self.data.clear != 0
    }

    /// The colour of what's clear above `at`, like falling water, with
    /// nothing over it.
    pub fn clear(&self, at: Point, time_ms: u32) -> Option<Rgb565> {
        let tile = tile_of(at);
        let cell = self.cell(tile.x, tile.y)?;
        let layers = self.above().rev();
        let mut painted = layers.filter_map(|(i, layer)| {
            let color = assets::tile_pixel(layer[cell], at - tile * TILE, time_ms)?;
            Some((color, self.data.clear & (1 << i) != 0))
        });
        painted
            .next()
            .filter(|&(_, clear)| clear)
            .map(|(color, _)| color)
    }

    /// Mirrors, see [`MapData::mirrors`].
    pub fn mirrors(&self) -> &'static [Rectangle] {
        self.data.mirrors
    }

    /// Whether there's a mirror's plain glass at `at`.
    pub fn glass(&self, at: Point) -> bool {
        (self.painted(at, 0, 0)).is_some_and(|(color, _)| color == GLASS)
    }

    /// Whether there's water on the ground in the tiles `area` overlaps.
    pub fn water_in(&self, area: &Rectangle) -> bool {
        let layers = || self.level(0).layers();
        tiles(area)
            .filter_map(|(tx, ty)| self.cell(tx, ty))
            .any(|cell| layers().any(|(layer, _)| assets::frozen(layer[cell]).is_some()))
    }

    /// Whether something floating fits in `area`: the ground's blue there,
    /// water shallow or deep, not foam or a bank, with nothing on it.
    pub fn afloat(&self, area: &Rectangle) -> bool {
        let blue = |color: Rgb565| color.b() >= color.r() + 6;
        let (from, to) = (area.top_left, area.top_left + area.size - Point::new(1, 1));
        // Every fourth pixel does, and the far edges.
        let along = |from: i32, to: i32| (from..to).step_by(4).chain([to]);
        along(from.y, to.y).all(|y| {
            along(from.x, to.x).all(|x| {
                (self.painted(Point::new(x, y), 0, 0))
                    .is_some_and(|(color, ground)| ground && blue(color))
            })
        })
    }

    /// What's painted at `at`, on `level` or below, and whether it's the
    /// ground there, see [`Level::ground`]; without the shade on it.
    fn painted(&self, at: Point, level: u8, time_ms: u32) -> Option<(Rgb565, bool)> {
        let tile = tile_of(at);
        let cell = self.cell(tile.x, tile.y)?;
        let (inside, froze) = (at - tile * TILE, self.froze(tile.x, tile.y));
        let levels = self.levels().take(usize::from(level) + 1);
        levels.rev().find_map(|level| {
            level.layers().rev().find_map(|(layer, ground)| {
                let mut tile = layer[cell];
                if froze {
                    tile = assets::frozen(tile).unwrap_or(tile);
                }
                let color = assets::tile_pixel(tile, inside, time_ms)?;
                Some((color, ground))
            })
        })
    }

    /// Whether the ground at `at` is in the shade of something on it.
    fn shaded(&self, at: Point) -> bool {
        let tile = tile_of(at);
        let inside = at - tile * TILE;
        (self.cell(tile.x, tile.y))
            .and_then(|cell| self.level(0).shade().get(cell))
            .is_some_and(|&shade| {
                assets::SHADES[usize::from(shade)][inside.y as usize] & (0x8000 >> inside.x) != 0
            })
    }

    /// Draws `levels` for `area` again through `shade`, dark on the ground
    /// layers, as they are on the rest: a shadow on the ground, under what
    /// stands on it.
    pub fn draw_shadow<D: DrawTarget<Color = Rgb565>>(
        &self,
        shade: &mut Shade<'_, D>,
        levels: impl core::ops::RangeBounds<usize>,
        area: &Rectangle,
        time_ms: u32,
    ) -> Result<(), D::Error> {
        let shown = self.levels().enumerate();
        for (_, level) in shown.filter(|(n, _)| levels.contains(n)) {
            for (layer, ground) in level.layers() {
                shade.dark = ground;
                self.draw_layer(shade, layer, &[], area, time_ms)?;
            }
        }
        Ok(())
    }

    /// Draws the layers that are always above the player.
    pub fn draw_above<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: &Rectangle,
        time_ms: u32,
    ) -> Result<(), D::Error> {
        for (_, layer) in self.above() {
            self.draw_layer(d, layer, &[], view, time_ms)?;
        }
        Ok(())
    }

    /// Draws `layer`, darker in the `shade` on it, see [`Level::shade`].
    fn draw_layer<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        layer: &[u16],
        shade: &[u16],
        view: &Rectangle,
        time_ms: u32,
    ) -> Result<(), D::Error> {
        let Some(bottom_right) = view.bottom_right() else {
            return Ok(());
        };
        let (w, h) = (self.data.width as i32, self.data.height as i32);
        let x0 = view.top_left.x.div_euclid(TILE).max(0);
        let y0 = view.top_left.y.div_euclid(TILE).max(0);
        let x1 = bottom_right.x.div_euclid(TILE).min(w - 1);
        let y1 = bottom_right.y.div_euclid(TILE).min(h - 1);
        let d = &mut Glints {
            inner: d,
            flows: self.data.flowing,
            time_ms,
        };
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                let cell = (ty * w + tx) as usize;
                let mut tile = layer[cell];
                if self.froze(tx, ty) {
                    tile = assets::frozen(tile).unwrap_or(tile);
                }
                let at = Point::new(tx, ty) * TILE;
                match shade.get(cell) {
                    None | Some(0) => assets::draw_tile(d, tile, at, time_ms)?,
                    Some(&shade) => {
                        let mut shaded = Shade {
                            inner: d,
                            at,
                            shape: &assets::SHADES[usize::from(shade)],
                            light: SHADOW_LIGHT,
                            dark: true,
                            around: true,
                        };
                        assets::draw_tile(&mut shaded, tile, at, time_ms)?;
                    }
                }
            }
        }
        Ok(())
    }
}

/// A level's tiles: painted, but for the layers that aren't there, a bit
/// each; or a grown floor's, on its level so many.
#[derive(Clone, Copy)]
enum Tiles<'a> {
    Painted(&'static Level, u16),
    Grown(&'a Floor, usize),
}

impl<'a> Tiles<'a> {
    /// Its layers, the lowest first, and whether each is the ground.
    fn layers(self) -> impl DoubleEndedIterator<Item = (&'a [u16], bool)> {
        let (count, hidden) = match self {
            Self::Painted(level, hidden) => (level.layers.len(), hidden),
            Self::Grown(floor, level) => (floor.layers(level).len(), 0),
        };
        let there = (0..count).filter(move |i| hidden & 1 << i == 0);
        there.map(move |i| match self {
            Self::Painted(level, _) => (level.layers[i], level.ground & (1 << i) != 0),
            // The ground, or a bridge.
            Self::Grown(floor, level) => (&floor.layers(level)[i][..], i == 0),
        })
    }

    /// See [`Level::collision`].
    fn collision(self) -> &'a [u8] {
        match self {
            Self::Painted(level, _) => level.collision,
            Self::Grown(floor, level) => &floor.collision[level],
        }
    }

    /// See [`Level::shade`].
    fn shade(self) -> &'a [u16] {
        match self {
            Self::Painted(level, _) => level.shade,
            Self::Grown(floor, 0) => &floor.shade,
            Self::Grown(..) => &[],
        }
    }
}

/// The tiles `area` (in pixels) overlaps, also outside the map.
pub fn tiles(area: &Rectangle) -> impl Iterator<Item = (i32, i32)> {
    let corners = area.bottom_right().map(|bottom_right| {
        let tile = |p: Point| (p.x.div_euclid(TILE), p.y.div_euclid(TILE));
        (tile(area.top_left), tile(bottom_right))
    });
    corners.into_iter().flat_map(|((x0, y0), (x1, y1))| {
        (y0..=y1).flat_map(move |ty| (x0..=x1).map(move |tx| (tx, ty)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::actor::{Actor, Dir, Sprite};

    /// Draw target of one pixel, `at`, keeping the last colour drawn there.
    struct Dot {
        at: Point,
        color: Option<Rgb565>,
    }

    impl Dimensions for Dot {
        fn bounding_box(&self) -> Rectangle {
            Rectangle::new(self.at, Size::new(1, 1))
        }
    }

    impl DrawTarget for Dot {
        type Color = Rgb565;
        type Error = core::convert::Infallible;

        fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
        where
            I: IntoIterator<Item = Pixel<Self::Color>>,
        {
            for Pixel(at, color) in pixels {
                if at == self.at {
                    self.color = Some(color);
                }
            }
            Ok(())
        }
    }

    /// Past every edge of a map without walls there's no walking.
    #[test]
    fn outside_is_solid() {
        let data = crate::fixtures::drawn(&[&["...", "..."]]);
        let map = Map::new(crate::fixtures::leak(data));
        let blocked = |x, y| {
            let pixel = Rectangle::new(Point::new(x, y), Size::new(1, 1));
            map.is_blocked(&pixel, 0)
        };
        let (right, bottom) = (3 * TILE, 2 * TILE);
        assert!(!blocked(0, 0) && !blocked(right - 1, bottom - 1));
        assert!(blocked(-1, 0) && blocked(right, 0));
        assert!(blocked(0, -1) && blocked(0, bottom));
    }

    /// What's clear, like falling water, casts no shade: none beside it but
    /// what something else casts.
    #[test]
    fn whats_clear_casts_no_shade() {
        for data in assets::MAPS.iter().filter(|data| data.clear != 0) {
            let map = Map::new(data);
            let ground = &data.levels[0];
            let clear = |cell: usize| {
                (data.above.iter().enumerate())
                    .any(|(i, layer)| data.clear & (1 << i) != 0 && layer[cell] != 0)
            };
            let casts = |cell: usize| {
                let layers = ground.layers.iter().enumerate();
                let mut standing = layers.filter(|(i, _)| ground.ground & (1 << i) == 0);
                standing.any(|(_, layer)| layer[cell] != 0)
            };
            for (tx, ty) in
                tiles(&Rectangle::new(Point::zero(), map.size_px())).filter(|&(tx, _)| tx > 0)
            {
                let (left, cell) = (map.cell(tx - 1, ty), map.cell(tx, ty));
                let (left, cell) = (left.unwrap(), cell.unwrap());
                if clear(left) && !clear(cell) && !casts(left) && !casts(cell) {
                    let beside = Point::new(tx, ty) * TILE + Point::new(0, TILE - 2);
                    assert!(!map.shaded(beside), "{}: shade at {beside}", data.id);
                }
            }
        }
    }

    /// The ground one walks onto off a bridge, on its level, is as high as
    /// it: no shade under its end, nor beside where it starts.
    #[test]
    fn no_bridge_shades_the_ground_it_ends_on() {
        let mut ends = 0;
        for data in assets::MAPS.iter() {
            let (map, width) = (Map::new(data), data.width as usize);
            for level in data.levels.iter().skip(1) {
                // A roof, say, is no ground.
                let bridge = |cell: usize| {
                    let mut layers = level.layers.iter().enumerate();
                    layers.any(|(i, layer)| level.ground & (1 << i) != 0 && layer[cell] != 0)
                };
                let onto = |&cell: &usize| level.collision[cell] == 0 && !bridge(cell);
                for cell in (width..level.collision.len()).filter(onto) {
                    let at = Point::new((cell % width) as i32, (cell / width) as i32) * TILE;
                    let from = [
                        (cell - width, Point::new(TILE / 2, 1)),
                        (cell - 1, Point::new(1, TILE / 2)),
                    ];
                    for (_, inside) in from.into_iter().filter(|&(from, _)| bridge(from)) {
                        assert!(!map.shaded(at + inside), "{}: {}", data.id, at + inside);
                        ends += 1;
                    }
                }
            }
        }
        assert!(ends > 0);
    }

    /// Every cell of every map is painted: some layer has a tile there.
    /// Nothing is drawn under an empty one, so whatever was on the screen
    /// before (the menu, say) would show through.
    #[test]
    fn every_cell_is_painted() {
        // Known gaps, (map, tile x, tile y), until they are painted.
        const UNPAINTED: &[(&str, u32, u32)] = &[
            ("cave2", 5, 25),
            ("well", 0, 0),
            ("well", 0, 8),
            ("well", 1, 8),
            ("well", 2, 8),
            ("well-2", 0, 0),
        ];
        let mut wrong = std::vec::Vec::new();
        for data in assets::MAPS {
            let layers =
                || (data.levels.iter().flat_map(|l| l.layers.iter())).chain(data.above.iter());
            for y in 0..data.height {
                for x in 0..data.width {
                    let bare = layers().all(|layer| layer[(y * data.width + x) as usize] == 0);
                    let known = UNPAINTED.contains(&(data.id, x, y));
                    if bare && !known {
                        wrong.push(format!("{} ({x}, {y}) has no tile on any layer", data.id));
                    } else if known && !bare {
                        wrong.push(format!(
                            "{} ({x}, {y}) is painted now, drop it from UNPAINTED",
                            data.id
                        ));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    }

    #[test]
    fn layers_match_map_size() {
        for data in assets::MAPS {
            let len = (data.width * data.height) as usize;
            for level in data.levels {
                assert!(level.layers.iter().all(|layer| layer.len() == len));
                assert_eq!(level.collision.len(), len);
                assert!(level.shade.is_empty() || level.shade.len() == len);
            }
            assert!(data.above.iter().all(|layer| layer.len() == len));
        }
    }

    /// Shade falls on the ground, in its shape, and not on what stands there;
    /// and the ground's colour is taken as it is in the light.
    #[test]
    fn shade_falls_on_the_ground() {
        use crate::fixtures::{BARE, leak};
        let dark = |row: &u16| row.count_ones();
        let partly = |shape: &[u16; 16]| (1..256).contains(&shape.iter().map(dark).sum::<u32>());
        let shade = assets::SHADES.iter().position(partly).unwrap();
        // The first tile painted all over.
        let map = |tile: u16, ground| {
            Map::new(leak(MapData {
                levels: leak([Level {
                    layers: leak([&*std::vec![tile].leak()]),
                    collision: &[0],
                    ground,
                    shade: std::vec![shade as u16].leak(),
                }]),
                width: 1,
                height: 1,
                ..BARE
            }))
        };
        let square = || (0..TILE).flat_map(|y| (0..TILE).map(move |x| Point::new(x, y)));
        let all_over = |&tile: &u16| square().all(|at| map(tile, 1).colour(at, 0).is_some());
        let tile = (1..).find(all_over).unwrap();
        let (floor, table) = (map(tile, 1), map(tile, 0));
        let drawn = |map: &Map, at| {
            let mut dot = Dot { at, color: None };
            let area = dot.bounding_box();
            let _ = map.draw_levels(&mut dot, .., &area, 0);
            dot.color.unwrap()
        };
        for at in square() {
            let light = floor.colour(at, 0).unwrap();
            let dark = assets::SHADES[shade][at.y as usize] & (0x8000 >> at.x) != 0;
            let shown = if dark {
                dim(light, SHADOW_LIGHT)
            } else {
                light
            };
            assert_eq!(drawn(&floor, at), shown, "{at}");
            assert_eq!(drawn(&table, at), light, "{at}");
        }
    }

    /// A layer with a gate is there only as its flag says: drawn, its water
    /// to freeze, or over someone.
    #[test]
    fn layers_come_and_go() {
        use crate::{
            assets::Gate,
            fixtures::{drawn, leak},
        };
        let gate = |level, set| Gate {
            level,
            layer: 0,
            flag: 0,
            set,
        };
        let mut map = Map::new(leak(MapData {
            above: leak([leak([1]).as_slice()]),
            gates: leak([gate(Some(0), false), gate(None, true)]),
            ..drawn(&[&["~"]])
        }));
        let all = Rectangle::new(Point::zero(), Size::new(16, 16));
        for set in [false, true, false] {
            map.open_gates(&[set]);
            assert_eq!(map.colour(Point::zero(), 0).is_some(), !set);
            assert_eq!(map.freezable(0, 0), !set);
            assert_eq!(map.is_under_above(&all), set);
        }
    }

    /// A tile may be solid in part, as a pond's edges, only where the water
    /// is: something in the way only of what's on that part.
    #[test]
    fn some_tiles_are_partly_solid() {
        let first = assets::SHAPES.first().expect("a tile solid in part");
        let map = Map::new(crate::fixtures::leak(MapData {
            levels: crate::fixtures::leak([assets::Level {
                layers: &[],
                collision: &[2],
                ground: 0,
                shade: &[],
            }]),
            width: 1,
            height: 1,
            ..crate::fixtures::BARE
        }));
        for (x, y) in (0..TILE).flat_map(|y| (0..TILE).map(move |x| (x, y))) {
            let pixel = Rectangle::new(Point::new(x, y), Size::new(1, 1));
            let solid = first[y as usize] & 1 << x != 0;
            assert_eq!(map.is_blocked(&pixel, 0), solid, "{x}, {y}");
        }
        let all = Rectangle::new(Point::zero(), Size::new(16, 16));
        assert!(map.is_blocked(&all, 0));
    }

    /// Every mirror has glass to show in.
    #[test]
    fn mirrors_have_glass() {
        for data in assets::MAPS {
            let map = Map::new(data);
            for area in data.mirrors {
                let glass = area.points().any(|at| map.glass(at));
                assert!(glass, "{}: a mirror without glass, {area:?}", data.id);
            }
        }
    }

    /// Scripts only pick fights with NPCs on their map.
    #[test]
    fn fights_are_with_someone_there() {
        for map in assets::MAPS {
            for op in map.npcs.iter().flat_map(|npc| npc.ops) {
                if let crate::npc::Op::Fight { npc, .. } = op {
                    let there = map.npcs.iter().any(|n| n.name == *npc);
                    assert!(there, "{}: (fight {npc} …), but no {npc}", map.id);
                }
            }
        }
    }

    /// A tile object holding something, like the herb at home, two tiles
    /// tall: there until taken, no flag or script needed.
    #[test]
    fn a_tile_holding_something_is_there_till_taken() {
        let npcs = assets::MAPS.iter().flat_map(|m| m.npcs);
        let gives = |n: &&crate::npc::NpcDef| {
            matches!(n.sprite, Sprite::Tall(_))
                && (n.ops.iter()).any(|op| matches!(op, crate::npc::Op::Give(..)))
        };
        let mut held = npcs.filter(gives).peekable();
        assert!(held.peek().is_some(), "none on any map");
        assert!(held.all(|n| n.unless.is_some() && n.chest.is_none()));
    }

    /// Arriving through a warp must not land in a wall. It may land on
    /// another warp, like stairs leading both ways: that waits until the
    /// player steps off.
    #[test]
    fn warps_arrive_in_free_space() {
        for data in assets::MAPS {
            for warp in data.warps {
                let target = Map::new(assets::MAPS[usize::from(warp.map)]);
                let player = Actor::new(
                    Sprite::Chest { open: false },
                    &target,
                    warp.to,
                    0,
                    Dir::Down,
                );
                assert!(
                    !target.is_blocked(&player.hitbox(), player.level),
                    "arrival {:?} is blocked",
                    warp.to
                );
            }
        }
    }
}
