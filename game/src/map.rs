use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

/// Tile size in logical pixels.
pub const TILE: i32 = 16;

/// Test map. One character per tile, see [`Tile::from_byte`].
const TEST_MAP: &[&[u8]] = &[
    b"TTTTTTTTTTTTTTTTTTTTTTTT",
    b"T......*.....,.........T",
    b"T..####......,...~~~...T",
    b"T..#..#......,..~~~~~..T",
    b"T..#..#......,..~~~~~..T",
    b"T..##,#......,...~~~...T",
    b"T....,.......,.........T",
    b"T....,,,,,,,,,,,,,,,,..T",
    b"T.*.........*......,...T",
    b"T.......TT.........,...T",
    b"T..T....TT....*....,...T",
    b"T..................,...T",
    b"T...*..............,.*.T",
    b"T..........T.......,...T",
    b"T..T...........,,,,,...T",
    b"T......*.......,.......T",
    b"T..............,....*..T",
    b"TTTTTTTTTTTTTTTTTTTTTTTT",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Grass,
    Flowers,
    Path,
    Wall,
    Water,
    Tree,
}

impl Tile {
    fn from_byte(b: u8) -> Self {
        match b {
            b'*' => Tile::Flowers,
            b',' => Tile::Path,
            b'#' => Tile::Wall,
            b'~' => Tile::Water,
            b'T' => Tile::Tree,
            _ => Tile::Grass,
        }
    }

    pub fn is_solid(self) -> bool {
        matches!(self, Tile::Wall | Tile::Water | Tile::Tree)
    }
}

pub struct Map {
    rows: &'static [&'static [u8]],
}

impl Map {
    pub const TEST: Map = Map { rows: TEST_MAP };

    pub fn size_px(&self) -> Size {
        Size::new(self.rows[0].len() as u32, self.rows.len() as u32) * TILE as u32
    }

    /// Tile at tile coordinates; everything outside the map is forest.
    pub fn tile(&self, tx: i32, ty: i32) -> Tile {
        usize::try_from(ty)
            .ok()
            .and_then(|y| self.rows.get(y))
            .zip(usize::try_from(tx).ok())
            .and_then(|(row, x)| row.get(x))
            .map_or(Tile::Tree, |&b| Tile::from_byte(b))
    }

    /// Whether any tile overlapping `area` (in pixels) is solid.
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
        (y0..=y1).any(|ty| (x0..=x1).any(|tx| self.tile(tx, ty).is_solid()))
    }

    /// Draws the tiles visible in `view` (in world pixels).
    pub fn draw<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        view: &Rectangle,
        tick: u32,
    ) -> Result<(), D::Error> {
        let Some(bottom_right) = view.bottom_right() else {
            return Ok(());
        };
        let (x0, y0) = (
            view.top_left.x.div_euclid(TILE),
            view.top_left.y.div_euclid(TILE),
        );
        let (x1, y1) = (
            bottom_right.x.div_euclid(TILE),
            bottom_right.y.div_euclid(TILE),
        );
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                draw_tile(d, self.tile(tx, ty), tx, ty, tick)?;
            }
        }
        Ok(())
    }
}

pub const fn rgb(r: u8, g: u8, b: u8) -> Rgb565 {
    Rgb565::new(r >> 3, g >> 2, b >> 3)
}

const GRASS: Rgb565 = rgb(0x5a, 0xb0, 0x46);
const GRASS_DARK: Rgb565 = rgb(0x3e, 0x8c, 0x34);
const PATH: Rgb565 = rgb(0xd9, 0xbf, 0x7f);
const PATH_DARK: Rgb565 = rgb(0xb0, 0x94, 0x5a);
const BRICK: Rgb565 = rgb(0xa8, 0x5a, 0x3c);
const MORTAR: Rgb565 = rgb(0x6e, 0x3a, 0x28);
const WATER: Rgb565 = rgb(0x3a, 0x6e, 0xd8);
const WAVE: Rgb565 = rgb(0x9c, 0xc4, 0xf4);
const LEAVES: Rgb565 = rgb(0x2a, 0x6e, 0x2e);
const LEAVES_LIGHT: Rgb565 = rgb(0x46, 0x96, 0x3c);
const TRUNK: Rgb565 = rgb(0x6e, 0x46, 0x28);
const FLOWER_RED: Rgb565 = rgb(0xe8, 0x48, 0x58);
const FLOWER_YELLOW: Rgb565 = rgb(0xf8, 0xe0, 0x50);

/// Fills a rectangle relative to `origin`.
pub fn rect<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    origin: Point,
    (x, y, w, h): (i32, i32, u32, u32),
    color: Rgb565,
) -> Result<(), D::Error> {
    d.fill_solid(
        &Rectangle::new(origin + Point::new(x, y), Size::new(w, h)),
        color,
    )
}

/// Placeholder art, drawn with rectangles until there are real sprites.
fn draw_tile<D: DrawTarget<Color = Rgb565>>(
    d: &mut D,
    tile: Tile,
    tx: i32,
    ty: i32,
    tick: u32,
) -> Result<(), D::Error> {
    let o = Point::new(tx, ty) * TILE;
    // Cheap per-tile variation so the ground doesn't look like a grid.
    let v = (tx * 7 + ty * 13).rem_euclid(4);
    match tile {
        Tile::Grass | Tile::Flowers | Tile::Tree => {
            rect(d, o, (0, 0, 16, 16), GRASS)?;
            rect(d, o, (3 + v * 2, 4, 1, 2), GRASS_DARK)?;
            rect(d, o, (12 - v, 11, 1, 2), GRASS_DARK)?;
            if tile == Tile::Flowers {
                rect(d, o, (3, 3 + v, 2, 2), FLOWER_RED)?;
                rect(d, o, (10, 9, 2, 2), FLOWER_YELLOW)?;
                rect(d, o, (6 + v, 12, 2, 2), FLOWER_RED)?;
            }
            if tile == Tile::Tree {
                rect(d, o, (6, 11, 4, 5), TRUNK)?;
                rect(d, o, (2, 1, 12, 11), LEAVES)?;
                rect(d, o, (1, 3, 14, 7), LEAVES)?;
                rect(d, o, (4, 3, 4, 2), LEAVES_LIGHT)?;
            }
        }
        Tile::Path => {
            rect(d, o, (0, 0, 16, 16), PATH)?;
            rect(d, o, (4 + v * 2, 5, 2, 1), PATH_DARK)?;
            rect(d, o, (11 - v, 12, 2, 1), PATH_DARK)?;
        }
        Tile::Wall => {
            rect(d, o, (0, 0, 16, 16), BRICK)?;
            for row in 0..4 {
                let y = row * 4;
                rect(d, o, (0, y + 3, 16, 1), MORTAR)?;
                let shift = (row % 2) * 4;
                rect(d, o, (shift + 3, y, 1, 3), MORTAR)?;
                rect(d, o, (shift + 11, y, 1, 3), MORTAR)?;
            }
        }
        Tile::Water => {
            rect(d, o, (0, 0, 16, 16), WATER)?;
            let s = ((tick / 20) as i32 + tx + ty).rem_euclid(4);
            rect(d, o, (2 + s, 4, 4, 1), WAVE)?;
            rect(d, o, (10 - s, 11, 4, 1), WAVE)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rows_have_equal_width() {
        assert!(TEST_MAP.iter().all(|row| row.len() == TEST_MAP[0].len()));
    }

    #[test]
    fn outside_is_solid() {
        assert!(Map::TEST.tile(-1, 0).is_solid());
        assert!(Map::TEST.tile(0, 1000).is_solid());
    }
}
