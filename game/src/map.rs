//! Test map: ground tiles from a text grid plus larger objects (house, trees).

use embedded_graphics::{pixelcolor::Rgb565, prelude::*, primitives::Rectangle};

use crate::assets::{ANIMATED, FLOOR, TALL_GRASS, VILLAGE};

/// Tile size in pixels.
pub const TILE: i32 = 16;

/// One character per tile, see [`Tile::from_byte`].
const TEST_MAP: &[&[u8]] = &[
    b"########################",
    b"#......................#",
    b"#......................#",
    b"#......................#",
    b"#...,..................#",
    b"#...,.....*............#",
    b"#...,,,,,,,,,,,,,,,,...#",
    b"#..*...............,...#",
    b"#..................,.g.#",
    b"#.....g............,...#",
    b"#..................,...#",
    b"#..o...............,...#",
    b"#.......*...,,,,,,,,...#",
    b"#...........,..........#",
    b"#..g........,.......*..#",
    b"#.......*...,..........#",
    b"#...........,..........#",
    b"########################",
];

/// Sorted by [`Object::base`], so they can be drawn in order.
const TEST_OBJECTS: &[Object] = &[
    Object::new(ObjectKind::Tree, 14, 1),
    Object::new(ObjectKind::House, 3, 1),
    Object::new(ObjectKind::Tree, 8, 2),
    Object::new(ObjectKind::Tree, 19, 2),
    Object::new(ObjectKind::Tree, 1, 8),
    Object::new(ObjectKind::Tree, 7, 8),
    Object::new(ObjectKind::Tree, 15, 8),
    Object::new(ObjectKind::Tree, 20, 9),
    Object::new(ObjectKind::Tree, 4, 13),
    Object::new(ObjectKind::Tree, 16, 14),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tile {
    Grass,
    Path,
    Flowers,
    TallGrass,
    Bush,
    Stump,
}

impl Tile {
    fn from_byte(b: u8) -> Self {
        match b {
            b',' => Tile::Path,
            b'*' => Tile::Flowers,
            b'g' => Tile::TallGrass,
            b'#' => Tile::Bush,
            b'o' => Tile::Stump,
            _ => Tile::Grass,
        }
    }

    pub fn is_solid(self) -> bool {
        matches!(self, Tile::Bush | Tile::Stump)
    }
}

#[derive(Clone, Copy)]
pub enum ObjectKind {
    House,
    Tree,
}

impl ObjectKind {
    /// Part of the village sheet.
    const fn sprite(self) -> Rectangle {
        match self {
            ObjectKind::House => Rectangle::new(Point::new(11 * 16, 3 * 16), Size::new(48, 48)),
            ObjectKind::Tree => Rectangle::new(Point::new(4 * 16, 6 * 16), Size::new(32, 32)),
        }
    }

    /// Solid part, relative to the sprite's top-left corner.
    const fn hitbox(self) -> Rectangle {
        match self {
            ObjectKind::House => Rectangle::new(Point::new(1, 14), Size::new(46, 34)),
            ObjectKind::Tree => Rectangle::new(Point::new(8, 22), Size::new(16, 8)),
        }
    }
}

#[derive(Clone, Copy)]
pub struct Object {
    kind: ObjectKind,
    /// Top-left corner in pixels.
    pos: Point,
}

impl Object {
    const fn new(kind: ObjectKind, tx: i32, ty: i32) -> Self {
        Self {
            kind,
            pos: Point::new(tx * TILE, ty * TILE),
        }
    }

    pub fn bounds(&self) -> Rectangle {
        Rectangle::new(self.pos, self.kind.sprite().size)
    }

    /// Y coordinate of the bottom edge, used for draw order.
    pub fn base(&self) -> i32 {
        self.pos.y + self.kind.sprite().size.height as i32
    }

    pub fn draw<D: DrawTarget<Color = Rgb565>>(&self, d: &mut D) -> Result<(), D::Error> {
        VILLAGE.draw(d, self.kind.sprite(), self.pos)
    }
}

pub fn overlaps(a: &Rectangle, b: &Rectangle) -> bool {
    !a.intersection(b).is_zero_sized()
}

pub struct Map {
    rows: &'static [&'static [u8]],
    objects: &'static [Object],
}

impl Map {
    pub const TEST: Map = Map {
        rows: TEST_MAP,
        objects: TEST_OBJECTS,
    };

    pub fn size_px(&self) -> Size {
        Size::new(self.rows[0].len() as u32, self.rows.len() as u32) * TILE as u32
    }

    pub fn objects(&self) -> &[Object] {
        self.objects
    }

    /// Tile at tile coordinates; everything outside the map is bushes.
    pub fn tile(&self, tx: i32, ty: i32) -> Tile {
        usize::try_from(ty)
            .ok()
            .and_then(|y| self.rows.get(y))
            .zip(usize::try_from(tx).ok())
            .and_then(|(row, x)| row.get(x))
            .map_or(Tile::Bush, |&b| Tile::from_byte(b))
    }

    /// Whether `area` (in pixels) overlaps a solid tile or object.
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
        let tiles = (y0..=y1).any(|ty| (x0..=x1).any(|tx| self.tile(tx, ty).is_solid()));
        tiles
            || self
                .objects
                .iter()
                .any(|o| overlaps(&o.kind.hitbox().translate(o.pos), area))
    }

    /// Draws the tiles visible in `view` (in world pixels).
    pub fn draw_ground<D: DrawTarget<Color = Rgb565>>(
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
                self.draw_tile(d, tx, ty, tick)?;
            }
        }
        Ok(())
    }

    fn draw_tile<D: DrawTarget<Color = Rgb565>>(
        &self,
        d: &mut D,
        tx: i32,
        ty: i32,
        tick: u32,
    ) -> Result<(), D::Error> {
        let dest = Point::new(tx, ty) * TILE;
        let tile = self.tile(tx, ty);
        if tile == Tile::Path {
            return FLOOR.draw_tile(d, self.path_tile(tx, ty), dest);
        }
        FLOOR.draw_tile(d, grass_tile(tx, ty), dest)?;
        match tile {
            Tile::Flowers => {
                let frame = ((tick / 15) as i32 + tx + ty).rem_euclid(4);
                ANIMATED.draw_tile(d, (frame, 0), dest)
            }
            Tile::TallGrass => TALL_GRASS.draw_tile(d, (0, 0), dest),
            Tile::Bush => VILLAGE.draw_tile(d, (4 + (tx + ty).rem_euclid(2), 5), dest),
            Tile::Stump => VILLAGE.draw_tile(d, (7, 7), dest),
            Tile::Grass | Tile::Path => Ok(()),
        }
    }

    /// Picks the dirt tile matching the neighbouring path tiles.
    fn path_tile(&self, tx: i32, ty: i32) -> (i32, i32) {
        let is_path = |dx, dy| self.tile(tx + dx, ty + dy) == Tile::Path;
        let (n, e, s, w) = (is_path(0, -1), is_path(1, 0), is_path(0, 1), is_path(-1, 0));
        // Coordinates in the floor sheet: the 3×3 dirt patch at (0..3, 7..10)
        // and the one tile wide strips next to it.
        match (n, e, s, w) {
            (false, false, false, false) => (3, 10),
            (false, true, false, false) => (0, 10),
            (false, false, false, true) => (2, 10),
            (false, true, false, true) => (1, 10),
            (false, false, true, false) => (3, 7),
            (true, false, false, false) => (3, 9),
            (true, false, true, false) => (3, 8),
            (false, true, true, false) => (0, 7),
            (false, false, true, true) => (2, 7),
            (true, true, false, false) => (0, 9),
            (true, false, false, true) => (2, 9),
            (false, true, true, true) => (1, 7),
            (true, true, false, true) => (1, 9),
            (true, true, true, false) => (0, 8),
            (true, false, true, true) => (2, 8),
            (true, true, true, true) => (1, 8),
        }
    }
}

/// Mostly plain grass with some detailed tiles mixed in.
fn grass_tile(tx: i32, ty: i32) -> (i32, i32) {
    const DETAILED: [(i32, i32); 4] = [(1, 12), (2, 12), (3, 11), (4, 12)];
    let h = (tx * 7 + ty * 13).rem_euclid(16) as usize;
    DETAILED.get(h).copied().unwrap_or((0, 12))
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

    #[test]
    fn objects_are_in_draw_order() {
        assert!(TEST_OBJECTS.windows(2).all(|w| w[0].base() <= w[1].base()));
    }
}
