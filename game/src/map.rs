//! Maps made in Tiled (`maps/*.tmx`), converted at build time.

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::assets::{self, MapData};

/// Tile size in pixels.
pub const TILE: i32 = 16;

pub struct Map {
    data: &'static MapData,
}

impl Map {
    pub const TEST: Map = Map {
        data: &assets::TEST,
    };

    pub fn size_px(&self) -> Size {
        Size::new(self.data.width, self.data.height) * TILE as u32
    }

    /// Where the player's feet start, in pixels.
    pub fn spawn(&self) -> Point {
        self.data.spawn
    }

    /// Whether the tile is on the collision layer. Outside the map is solid.
    fn is_solid(&self, tx: i32, ty: i32) -> bool {
        let (Ok(x), Ok(y)) = (u32::try_from(tx), u32::try_from(ty)) else {
            return true;
        };
        x >= self.data.width
            || y >= self.data.height
            || self.data.collision[(y * self.data.width + x) as usize] != 0
    }

    /// Whether `area` (in pixels) overlaps a solid tile.
    pub fn is_blocked(&self, area: &Rectangle) -> bool {
        let Some(bottom_right) = area.bottom_right() else {
            return false;
        };
        let (x0, y0) = (
            area.top_left.x.div_euclid(TILE),
            area.top_left.y.div_euclid(TILE),
        );
        let (x1, y1) = (
            bottom_right.x.div_euclid(TILE),
            bottom_right.y.div_euclid(TILE),
        );
        (y0..=y1).any(|ty| (x0..=x1).any(|tx| self.is_solid(tx, ty)))
    }

    /// Draws the layers below the player for the visible part (`view`, in pixels).
    pub fn draw_below<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: &Rectangle,
        time_ms: u32,
    ) -> Result<(), D::Error> {
        self.draw_layers(d, self.data.below, view, time_ms)
    }

    /// Draws the layers above the player.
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn outside_is_solid() {
        assert!(Map::TEST.is_solid(-1, 0));
        assert!(Map::TEST.is_solid(0, 1000));
    }

    #[test]
    fn layers_match_map_size() {
        let data = Map::TEST.data;
        let len = (data.width * data.height) as usize;
        assert!(
            data.below
                .iter()
                .chain(data.above)
                .all(|layer| layer.len() == len)
        );
        assert_eq!(data.collision.len(), len);
    }
}
