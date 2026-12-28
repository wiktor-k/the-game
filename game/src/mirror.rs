//! Reflections. In the water: whoever stands by it or on a bridge over it,
//! upside down under their feet, faint and swaying, wherever the ground
//! shows plain water. In mirrors: whoever's before them, from their other
//! side, wherever there's plain glass. And whoever's behind something
//! clear, like falling water: a shadow in it.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{
    actor::{Actor, overlaps},
    map::Map,
    scaled::{SHADOW_LIGHT, dim, mix},
};

/// How much of a reflection shows on the water and in the glass, in eighths.
const SHOWN: u8 = 2;
const CLEAR: u8 = 6;
/// How much higher than they'd stand they show in a mirror, in pixels: right
/// up to it, their own head would be before their face.
const LIFT: i32 = 4;
/// The glass's plain colour in the mirrors' tiles: the streaks on it stay
/// over what it shows.
pub const GLASS: Rgb565 = Rgb565::new(150 >> 3, 204 >> 2, 221 >> 3);
/// How the rows sway, in pixels to the side, one after the other, and how
/// long each stays so, in milliseconds.
const SWAY: [i32; 8] = [0, 0, 1, 1, 0, 0, -1, -1];
const SWAY_MS: u32 = 250;

/// Draw target that draws what's above the row `line` upside down below it,
/// as the water there shows it.
pub struct Water<'a, D> {
    pub inner: &'a mut D,
    pub map: &'a Map,
    pub line: i32,
    pub time_ms: u32,
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Water<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (map, line, time_ms) = (self.map, self.line, self.time_ms);
        let mirrored = pixels.into_iter().filter_map(|Pixel(p, color)| {
            let y = 2 * line - 1 - p.y;
            let row = (y + (time_ms / SWAY_MS) as i32).rem_euclid(SWAY.len() as i32);
            let at = Point::new(p.x + SWAY[row as usize], y);
            let water = map.water(at, time_ms)?;
            Some(Pixel(at, mix(color, water, SHOWN)))
        });
        self.inner.draw_iter(mirrored)
    }
}

impl<D: Dimensions> Dimensions for Water<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        let area = self.inner.bounding_box();
        let bottom = area.top_left.y + area.size.height as i32;
        Rectangle::new(
            Point::new(area.top_left.x, 2 * self.line - bottom),
            area.size,
        )
    }
}

/// Draw target that draws only where there's something clear above, see
/// [`Map::clear`]: a shadow of the shape drawn, in it.
pub struct Behind<'a, D> {
    pub inner: &'a mut D,
    pub map: &'a Map,
    pub time_ms: u32,
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Behind<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (map, time_ms) = (self.map, self.time_ms);
        let dimmed = pixels
            .into_iter()
            .filter_map(|Pixel(p, _)| Some(Pixel(p, dim(map.clear(p, time_ms)?, SHADOW_LIGHT))));
        self.inner.draw_iter(dimmed)
    }
}

impl<D: Dimensions> Dimensions for Behind<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        self.inner.bounding_box()
    }
}

/// Draw target that draws `up` pixels higher, only in the glass in `area`.
pub struct Glass<'a, D> {
    pub inner: &'a mut D,
    pub map: &'a Map,
    pub area: Rectangle,
    pub up: i32,
}

/// How far up `actor` shows in the mirror in `area`, if they're before it
/// and show at all: as far behind its bottom as they are before it, and
/// `LIFT`.
pub fn up(area: &Rectangle, actor: &Actor) -> Option<i32> {
    let line = area.top_left.y + area.size.height as i32;
    let hitbox = actor.hitbox();
    let off = hitbox.top_left.y - line;
    let up = 2 * off + hitbox.size.height as i32 + LIFT;
    let shown = actor.bounds_at(actor.px() - Point::new(0, up));
    (off >= 0 && overlaps(&shown, area)).then_some(up)
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Glass<'_, D> {
    type Color = Rgb565;
    type Error = D::Error;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        let (map, area, up) = (self.map, self.area, Point::new(0, self.up));
        let shown = pixels.into_iter().filter_map(|Pixel(p, color)| {
            let at = p - up;
            (area.contains(at) && map.glass(at)).then(|| Pixel(at, mix(color, GLASS, CLEAR)))
        });
        self.inner.draw_iter(shown)
    }
}

impl<D: Dimensions> Dimensions for Glass<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        let area = self.inner.bounding_box();
        area.translate(Point::new(0, self.up))
    }
}

#[cfg(test)]
mod tests {
    use embedded_graphics::mock_display::MockDisplay;

    use super::*;
    use crate::{
        actor::Sprite,
        assets::{self, MapData},
        fixtures,
        npc::NpcDef,
        scene::BANK,
        shots,
    };

    const RED: Rgb565 = Rgb565::CSS_RED;

    /// What `map` shows of a red tile right above the row 16.
    fn reflected(map: &Map) -> MockDisplay<Rgb565> {
        let mut shown = MockDisplay::new();
        let mut water = Water {
            inner: &mut shown,
            map,
            line: 16,
            time_ms: 0,
        };
        water
            .fill_solid(&fixtures::tile(1, 0), RED)
            .expect("drawing can't fail");
        shown
    }

    /// Only on the water, all over it but where the sides sway; on ice,
    /// between its streaks.
    #[test]
    fn water_shows_whats_above_it() {
        let data = fixtures::drawn(&[&["...", "~~~", "..."]]);
        let mut map = Map::new(fixtures::leak(data));
        let water = map.water(Point::new(24, 24), 0).unwrap();
        let shown = reflected(&map);
        for at in shown.bounding_box().points() {
            match shown.get_pixel(at) {
                Some(color) => {
                    assert!((16..32).contains(&at.y), "{at}");
                    assert_eq!(color, mix(RED, water, SHOWN), "{at}");
                }
                None => assert!(!fixtures::tile(1, 1).offset(-1).contains(at), "{at}"),
            }
        }
        assert!(map.freeze(1, 1));
        let ice = reflected(&map);
        let count = |shown: &MockDisplay<Rgb565>| {
            let area = shown.bounding_box();
            (area.points())
                .filter(|&at| shown.get_pixel(at).is_some())
                .count()
        };
        assert!((1..count(&shown)).contains(&count(&ice)));
    }

    /// Mirrored right at the feet on a bridge, lower on the bank, and not at
    /// all away from the water.
    #[test]
    fn mirrored_from_the_bank() {
        let ground = ["...", "...", "...", "~~~", "~~~"];
        let bridge = ["...", "...", "...", ".=.", "..."];
        let line = |y, level| {
            let mut game = fixtures::game_on(fixtures::drawn(&[&ground, &bridge]), 1, y);
            game.player.level = level;
            let feet = game.player.px().y + 16;
            (game.waterline(&game.player, None, 0)).map(|line| line - feet)
        };
        assert!(line(0, 0).is_none());
        assert_eq!(line(1, 0), Some(BANK));
        assert!(line(2, 0) < Some(BANK));
        assert_eq!(line(3, 1), Some(0));
    }

    /// Behind something clear, like falling water, they're a shadow in it,
    /// where it's drawn over them; and don't show in the water under it.
    #[test]
    fn a_shadow_in_falling_water() {
        let ground = ["....", "....", "....", "~~~~", "~~~~"];
        let mut fall: Vec<u16> = vec![0; 20];
        (fall[4 + 1], fall[2 * 4 + 1]) = (1, 1);
        let fall = fixtures::leak([&*fall.leak()]);
        let game = |clear| {
            let map = MapData {
                above: fall,
                clear,
                ..fixtures::drawn(&[&ground])
            };
            fixtures::game_on(map, 1, 2)
        };
        let (mut behind, mut under) = (game(1), game(0));
        assert_eq!(behind.waterline(&behind.player, None, 0), None);
        assert!(under.waterline(&under.player, None, 0).is_some());
        // Under what isn't clear, nothing of them shows, but in the water.
        // The map's in the middle of the screen, 2 of its pixels each.
        let bank = (240 / 2 + crate::map::TILE as usize) * 240;
        let (seen, covered) = (shots::drawn(&mut behind).0, shots::drawn(&mut under).0);
        let shadow = seen[..bank].iter().zip(&covered).filter(|(a, b)| a != b);
        assert!(shadow.clone().count() > 100, "nobody shows");
        for (&seen, &water) in shadow {
            assert_eq!(seen, dim(water, SHADOW_LIGHT));
        }
    }

    /// As far behind the glass as they're before it, till that's too far;
    /// never anyone behind the mirror.
    #[test]
    fn as_far_behind_the_glass() {
        let area = fixtures::tile(1, 1);
        let line = 2 * crate::map::TILE;
        let feet = |off: i32| {
            let mut game = fixtures::room();
            let to = line + off - game.player.hitbox().top_left.y;
            game.player.pos.y += to * crate::actor::SUBPX;
            game.player.pos.x = area.top_left.x * crate::actor::SUBPX;
            up(&area, &game.player).map(|up| game.player.px().y + 16 - up)
        };
        assert_eq!(feet(0), Some(line - LIFT));
        assert_eq!(feet(2), Some(line - 2 - LIFT));
        assert_eq!(feet(20), None);
        assert_eq!(feet(-1), None);
    }

    /// What `reflection` names shows in the water in place of who's by it;
    /// they look the same.
    #[test]
    fn looks_different_in_the_water() {
        let ground = [
            "==========",
            "==========",
            "==========",
            "~~~~~~~~~~",
            "~~~~~~~~~~",
        ];
        let sheets = || {
            assets::CHARACTERS
                .iter()
                .map(|c| Sprite::Character(c.sprite))
        };
        let screen = |reflection| {
            let npcs = fixtures::leak([NpcDef {
                sprite: sheets().next().unwrap(),
                reflection,
                feet: fixtures::on(4, 2),
                ..NpcDef::PROBE
            }]);
            let map = MapData {
                npcs,
                ..fixtures::drawn(&[&ground])
            };
            shots::drawn(&mut fixtures::game_on(map, 1, 0)).0
        };
        let (same, other) = (screen(None), screen(sheets().nth(1)));
        // On the screen, 2 of its pixels each of the map's.
        let bank = 3 * 2 * crate::map::TILE as usize * 240;
        assert!(same[..bank] == other[..bank]);
        assert!(same[bank..] != other[bank..]);
    }
}
