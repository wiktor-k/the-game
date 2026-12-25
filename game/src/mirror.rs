//! Reflections in the water: whoever stands by it or on a bridge over it,
//! upside down under their feet, faint and swaying, wherever the ground
//! shows plain water.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::{map::Map, scaled::mix};

/// How much of a reflection shows on the water, in eighths.
const SHOWN: u8 = 2;
/// How the rows sway, in pixels to the side, one after the other, and how
/// long each stays so, in milliseconds.
const SWAY: [i32; 8] = [0, 0, 1, 1, 0, 0, -1, -1];
const SWAY_MS: u32 = 250;

/// Draw target that draws what's above the row `line` upside down below it,
/// as the water there shows it.
pub struct Mirror<'a, D> {
    pub inner: &'a mut D,
    pub map: &'a Map,
    pub line: i32,
    pub time_ms: u32,
}

impl<D: DrawTarget<Color = Rgb565>> DrawTarget for Mirror<'_, D> {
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

impl<D: Dimensions> Dimensions for Mirror<'_, D> {
    fn bounding_box(&self) -> Rectangle {
        let area = self.inner.bounding_box();
        let bottom = area.top_left.y + area.size.height as i32;
        Rectangle::new(
            Point::new(area.top_left.x, 2 * self.line - bottom),
            area.size,
        )
    }
}

#[cfg(test)]
mod tests {
    use embedded_graphics::mock_display::MockDisplay;

    use super::*;
    use crate::{fixtures, scene::BANK};

    const RED: Rgb565 = Rgb565::CSS_RED;

    /// What `map` shows of a red tile right above the row 16.
    fn reflected(map: &Map) -> MockDisplay<Rgb565> {
        let mut shown = MockDisplay::new();
        let mut mirror = Mirror {
            inner: &mut shown,
            map,
            line: 16,
            time_ms: 0,
        };
        mirror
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
}
