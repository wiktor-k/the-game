//! The shade beside what stands on a map, trees, houses, walls and bridges:
//! worked out from the tiles, so nobody paints it.

use super::*;

/// How far shade reaches from what casts it, right and down, in pixels.
const REACH: usize = 4;

/// A map's pixels, some of them marked.
struct Marks {
    width: usize,
    marked: Vec<bool>,
}

impl Marks {
    fn new(parts: &MapParts) -> Self {
        let [width, height] = [parts.width, parts.height].map(|n| (n * TILE) as usize);
        Self {
            width,
            marked: vec![false; width * height],
        }
    }

    /// Marks what's drawn of `layer`, in the cells `wanted`.
    fn draw(&mut self, layer: &[u16], atlas: &Atlas, wanted: impl Fn(usize) -> bool) {
        let (size, columns) = (TILE as usize, self.width / TILE as usize);
        for (cell, &tile) in layer.iter().enumerate() {
            let Some(tile) = usize::from(tile).checked_sub(1).filter(|_| wanted(cell)) else {
                continue;
            };
            let from = cell / columns * size * self.width + cell % columns * size;
            for (y, row) in atlas.pixels[tile * size * size..][..size * size]
                .chunks(size)
                .enumerate()
            {
                for (x, &pixel) in row.iter().enumerate() {
                    self.marked[from + y * self.width + x] |= pixel != TRANSPARENT;
                }
            }
        }
    }

    /// Whether what's marked casts shade on the pixel `at`, away from it.
    fn shades(&self, at: usize) -> bool {
        let (x, y) = (at % self.width, at / self.width);
        !self.marked[at] && (1..=REACH.min(x).min(y)).any(|n| self.marked[at - n * self.width - n])
    }
}

/// For each level of a map, the shade on its ground: a cell's shape, by its
/// number in `ctx.shades`, 0 for none. All that isn't the ground casts it,
/// but for what one walks over, like a doormat; so do bridges, and the
/// levels above and the `above` layers whole, but for those that are clear.
pub fn shade(parts: &MapParts, ctx: &mut Context) -> Vec<Vec<u16>> {
    let columns = parts.width as usize;
    let cells = columns * parts.height as usize;
    let levels = parts.levels.iter().enumerate();
    let shades = levels.map(|(n, level)| {
        let ground = |i: usize| level.ground & (1 << i) != 0;
        let standing = || (level.layers.iter().enumerate()).filter(|&(i, _)| !ground(i));
        // A door is walked into, but stands between walls.
        let solid = |cell: usize| level.collision[cell] != 0;
        let stands = |cell: usize| {
            let x = cell % columns;
            solid(cell) || (1..columns - 1).contains(&x) && solid(cell - 1) && solid(cell + 1)
        };
        let (mut high, mut over, mut bridges) =
            (Marks::new(parts), Marks::new(parts), Marks::new(parts));
        for (_, layer) in standing() {
            high.draw(layer, &ctx.atlas, stands);
            over.draw(layer, &ctx.atlas, |_| true);
        }
        let higher = parts.levels[n + 1..].iter().flat_map(|l| &l.layers);
        let above = parts.above.iter().enumerate();
        let above = above.map(|(i, layer)| (layer, parts.clear & (1 << i) == 0));
        for (layer, casts) in higher.map(|layer| (layer, true)).chain(above) {
            high.draw(layer, &ctx.atlas, |_| casts);
            over.draw(layer, &ctx.atlas, |_| true);
        }
        for (i, layer) in level.layers.iter().enumerate() {
            if level.raised & (1 << i) != 0 {
                bridges.draw(layer, &ctx.atlas, |_| true);
            }
        }
        let size = TILE as usize;
        let shape = |cell: usize| {
            let from = cell / columns * size * high.width + cell % columns * size;
            // The leftmost pixel the highest bit, as in the game's `Shade`.
            std::array::from_fn(|y| {
                (0..size).fold(0, |row, x| {
                    let at = from + y * high.width + x;
                    // Not under what's drawn over it: nobody sees it there.
                    let dark = !over.marked[at] && (high.shades(at) || bridges.shades(at));
                    row << 1 | u16::from(dark)
                })
            })
        };
        let mut numbered = |shape: [u16; 16]| {
            let number = ctx.shades.iter().position(|s| *s == shape);
            let number = number.unwrap_or_else(|| {
                ctx.shades.push(shape);
                ctx.shades.len() - 1
            });
            u16::try_from(number).expect("too many shapes of shade")
        };
        let grounds = level.layers.iter().enumerate().filter(|&(i, _)| ground(i));
        let grounds: Vec<&Vec<u16>> = grounds.map(|(_, layer)| layer).collect();
        let shaded = (0..cells).map(|cell| match grounds.iter().any(|g| g[cell] != 0) {
            true => numbered(shape(cell)),
            false => 0,
        });
        let shaded: Vec<u16> = shaded.collect();
        match shaded.iter().all(|&s| s == 0) {
            true => Vec::new(),
            false => shaded,
        }
    });
    shades.collect()
}
