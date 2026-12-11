//! Maps made in Tiled (`maps/*.tmx`), converted at build time.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    assets::{self, Level, MapData, Warp, Water},
    scaled::Shade,
};

/// Tile size in pixels.
pub const TILE: i32 = 16;

pub struct Map {
    data: &'static MapData,
}

impl Map {
    pub const fn new(data: &'static MapData) -> Self {
        Self { data }
    }

    pub fn size_px(&self) -> Size {
        Size::new(self.data.width, self.data.height) * TILE as u32
    }

    /// The water to fish in at `at`, if any.
    pub fn fishing_at(&self, at: Point) -> Option<&'static Water> {
        self.data
            .fishing
            .iter()
            .find(|water| water.area.contains(at))
    }

    /// The warp whose area contains `feet`.
    pub fn warp_at(&self, feet: Point) -> Option<&'static Warp> {
        self.data.warps.iter().find(|warp| warp.area.contains(feet))
    }

    pub fn music(&self) -> Option<u8> {
        self.data.music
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

    pub fn level_count(&self) -> usize {
        self.data.levels.len()
    }

    /// Level the player switches to when its feet are at `point`.
    pub fn zone_level(&self, point: Point) -> Option<u8> {
        self.data
            .zones
            .iter()
            .find(|zone| zone.area.contains(point))
            .map(|zone| zone.level)
    }

    fn level(&self, level: u8) -> &Level {
        let levels = self.data.levels;
        levels
            .get(usize::from(level))
            .unwrap_or(&levels[levels.len() - 1])
    }

    /// What the tile blocks on `level`: 0 nothing, 1 all of it (also
    /// outside the map), n the part drawn in `SHAPES[n - 2]`.
    fn collision(&self, tx: i32, ty: i32, level: u8) -> u8 {
        let (Ok(x), Ok(y)) = (u32::try_from(tx), u32::try_from(ty)) else {
            return 1;
        };
        let (w, h) = (self.data.width, self.data.height);
        if x >= w || y >= h {
            return 1;
        }
        self.level(level).collision[(y * w + x) as usize]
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
        self.data.above.iter().any(|layer| self.drawn(layer, area))
    }

    /// Whether a level higher than `level` has anything in `area`.
    pub fn is_under_level(&self, area: &Rectangle, level: u8) -> bool {
        let mut higher = self.data.levels.iter().skip(usize::from(level) + 1);
        higher.any(|l| l.layers.iter().any(|layer| self.drawn(layer, area)))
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
        let levels = self
            .data
            .levels
            .iter()
            .enumerate()
            .filter(|(n, _)| levels.contains(n));
        for (_, level) in levels {
            self.draw_layers(d, level.layers, view, time_ms)?;
        }
        Ok(())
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
        let shown = self.data.levels.iter().enumerate();
        for (_, level) in shown.filter(|(n, _)| levels.contains(n)) {
            for (i, layer) in level.layers.iter().enumerate() {
                shade.dark = level.ground & (1 << i) != 0;
                self.draw_layers(shade, &[layer], area, time_ms)?;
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
        self.draw_layers(d, self.data.above, view, time_ms)
    }

    fn draw_layers<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        layers: &[&[u16]],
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
        for layer in layers {
            for ty in y0..=y1 {
                for tx in x0..=x1 {
                    let tile = layer[(ty * w + tx) as usize];
                    assets::draw_tile(d, tile, Point::new(tx, ty) * TILE, time_ms)?;
                }
            }
        }
        Ok(())
    }
}

/// The tiles `area` (in pixels) overlaps, also outside the map.
fn tiles(area: &Rectangle) -> impl Iterator<Item = (i32, i32)> {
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

    #[test]
    fn outside_is_solid() {
        let map = Map::new(assets::MAPS[0]);
        let pixel = |x, y| Rectangle::new(Point::new(x, y), Size::new(1, 1));
        assert!(map.is_blocked(&pixel(-1, 0), 0));
        assert!(map.is_blocked(&pixel(0, 1000 * TILE), 0));
    }

    #[test]
    fn layers_match_map_size() {
        for data in assets::MAPS {
            let len = (data.width * data.height) as usize;
            for level in data.levels {
                assert!(level.layers.iter().all(|layer| layer.len() == len));
                assert_eq!(level.collision.len(), len);
            }
            assert!(data.above.iter().all(|layer| layer.len() == len));
        }
    }

    /// The pond's edges are solid only where the water is: the top half of
    /// its top edge is grass to walk on, the corners only their corner.
    #[test]
    fn pond_edges_are_partly_solid() {
        let map = Map::new(&assets::VILLAGE);
        let hitbox = |x, y| Rectangle::new(Point::new(x, y), Size::new(10, 7));
        // Its top edge is row 12, from x 19 to 24.
        let (edge, top) = (20 * TILE, 12 * TILE);
        assert!(!map.is_blocked(&hitbox(edge + 3, top), 0));
        assert!(map.is_blocked(&hitbox(edge + 3, top + 9), 0));
        // The top left corner tile: free but for its bottom right corner.
        let corner = 19 * TILE;
        assert!(!map.is_blocked(&hitbox(corner, top + 6), 0));
        assert!(map.is_blocked(&hitbox(corner + 6, top + 9), 0));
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

    /// Walking tile by tile from where the game starts, through warps and
    /// ladders, reaches every map, every warp, and a spot next to every
    /// chest on its level. Scripts' warps count once their map is reached.
    /// Coarse (NPCs are ignored), but it catches walled-off doors and
    /// chests.
    #[test]
    fn everything_is_reachable() {
        use std::collections::{HashSet, VecDeque};
        let tile = |p: Point| (p.x.div_euclid(TILE), p.y.div_euclid(TILE));
        let center = |(tx, ty): (i32, i32)| Point::new(tx * TILE + 8, ty * TILE + 12);
        let free = |map: &Map, (tx, ty): (i32, i32), level| {
            let hitbox = Rectangle::new(Point::new(tx * TILE + 3, ty * TILE + 8), Size::new(10, 7));
            !map.is_blocked(&hitbox, level)
        };
        let start = (assets::START_MAP, tile(assets::START), 0);
        let mut seen = HashSet::from([start]);
        let mut queue = VecDeque::from([start]);
        let mut scripted = HashSet::new();
        while let Some((i, (tx, ty), level)) = queue.pop_front() {
            let map = Map::new(assets::MAPS[i]);
            let mut next = vec![];
            if scripted.insert(i) {
                for op in map.npcs().iter().flat_map(|npc| npc.ops) {
                    if let crate::npc::Op::Warp(n) = op {
                        let warp = &assets::SCRIPT_WARPS[usize::from(*n)];
                        let to = Map::new(assets::MAPS[usize::from(warp.map)]);
                        let level = to.zone_level(warp.to).unwrap_or(0);
                        next.push((usize::from(warp.map), tile(warp.to), level));
                    }
                }
            }
            for t in [(tx + 1, ty), (tx - 1, ty), (tx, ty + 1), (tx, ty - 1)] {
                if free(&map, t, level) {
                    let to = map.zone_level(center(t)).filter(|&l| free(&map, t, l));
                    next.push((i, t, to.unwrap_or(level)));
                }
            }
            if let Some(warp) = map.warp_at(center((tx, ty))) {
                let to = Map::new(assets::MAPS[usize::from(warp.map)]);
                let level = to.zone_level(warp.to).unwrap_or(0);
                next.push((usize::from(warp.map), tile(warp.to), level));
            }
            for n in next {
                if seen.insert(n) {
                    queue.push_back(n);
                }
            }
        }
        let reached = |i: usize, t: (i32, i32), level: Option<u8>| {
            seen.iter()
                .any(|&(m, at, l)| m == i && at == t && level.is_none_or(|level| level == l))
        };
        for (i, data) in assets::MAPS.iter().enumerate() {
            assert!(
                seen.iter().any(|&(map, _, _)| map == i),
                "map {i} can't be reached"
            );
            for warp in data.warps {
                let at = tile(warp.area.center());
                assert!(
                    reached(i, at, None),
                    "map {i}: warp at tile {at:?} can't be reached"
                );
            }
            for npc in data.npcs.iter().filter(|npc| npc.chest.is_some()) {
                let (tx, ty) = tile(npc.feet);
                let near = [(tx + 1, ty), (tx - 1, ty), (tx, ty + 1), (tx, ty - 1)];
                assert!(
                    near.iter().any(|&t| reached(i, t, Some(npc.level))),
                    "map {i}: chest at tile {:?} can't be reached",
                    (tx, ty)
                );
            }
        }
    }

    /// A tile object with only an `unless` flag, like the herb at home, is
    /// there until the flag is set.
    #[test]
    fn a_tile_with_only_a_flag_is_there() {
        let picked = assets::FLAG_NAMES.iter().position(|&f| f == "got-herb");
        let picked = picked.map(|f| f as u16);
        assert!(
            assets::HOME
                .npcs
                .iter()
                .any(|n| n.unless == picked && n.ops.is_empty())
        );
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
