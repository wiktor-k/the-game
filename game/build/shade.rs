//! The shade beside what stands on a map, trees, houses, walls and bridges:
//! worked out from the tiles, so nobody paints it.

use super::*;

/// How far shade reaches from what casts it, right and down, in pixels.
pub const REACH: usize = 4;

/// A map's pixels, some of them drawn on: their colours, or `TRANSPARENT`.
struct Marks {
    width: usize,
    colours: Vec<u16>,
}

impl Marks {
    fn new(parts: &MapParts) -> Self {
        let [width, height] = [parts.width, parts.height].map(|n| (n * TILE) as usize);
        Self {
            width,
            colours: vec![TRANSPARENT; width * height],
        }
    }

    /// Whether there's anything on the pixel `at`.
    fn marked(&self, at: usize) -> bool {
        self.colours[at] != TRANSPARENT
    }

    /// Draws `layer`, in the cells `wanted`.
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
                    if pixel != TRANSPARENT {
                        self.colours[from + y * self.width + x] = pixel;
                    }
                }
            }
        }
    }

    /// The pixels of `cell`, by their place on the map.
    fn cell(&self, cell: usize) -> impl Iterator<Item = usize> + use<> {
        let (size, width) = (TILE as usize, self.width);
        let from = cell / (width / size) * size * width + cell % (width / size) * size;
        (0..size * size).map(move |i| from + i / size * width + i % size)
    }

    /// The commonest colour in `cell`: the ground's own.
    fn plain(&self, cell: usize) -> u16 {
        let mut colours: Vec<u16> = self.cell(cell).map(|at| self.colours[at]).collect();
        colours.sort_unstable();
        let runs = colours.chunk_by(|a, b| a == b);
        runs.max_by_key(|run| run.len())
            .map_or(TRANSPARENT, |run| run[0])
    }

    /// Whether the pixel `at` in `cell` is water, or its foam or shallows.
    fn wet(&self, at: usize, cell: usize) -> bool {
        let pixel = self.colours[at];
        let [red, green, blue] = [pixel >> 11, pixel >> 6 & 31, pixel & 31];
        // Blue, or white: where there's no water beside it, that's snow.
        let looks = blue > red && blue + 1 >= green || pixel == u16::MAX;
        looks && self.cell(cell).any(|at| self.colours[at] == WATER)
    }

    /// Leaves out of what's drawn of `layer` the pixels like the `floor`'s
    /// own: a whole tile, a ledge's say, has some of the ground on it.
    fn lift(&mut self, layer: &[u16], atlas: &Atlas, floor: &Marks) {
        let size = (TILE * TILE) as usize;
        for (cell, &tile) in layer.iter().enumerate().filter(|&(_, &tile)| tile != 0) {
            let pixels = &atlas.pixels[(usize::from(tile) - 1) * size..][..size];
            if pixels.contains(&TRANSPARENT) {
                continue;
            }
            let plain = floor.plain(cell);
            for at in self.cell(cell) {
                if self.colours[at] == plain {
                    self.colours[at] = TRANSPARENT;
                }
            }
        }
    }

    /// Whether what's drawn casts shade on the pixel `at`, away from it.
    fn shades(&self, at: usize) -> bool {
        let (x, y) = (at % self.width, at / self.width);
        !self.marked(at) && (1..=REACH.min(x).min(y)).any(|n| self.marked(at - n * self.width - n))
    }
}

/// For each level of a map, the shade on its ground: a cell's shape, by its
/// number in `ctx.shades`, 0 for none. All that isn't the ground casts it,
/// but for what one walks over, like a doormat; so do the levels above and
/// the `above` layers whole, but for those that are clear. Bridges do on
/// water and on what they lead over, not on the ground as high as they are.
/// A layer that comes and goes by a flag casts none: it'd stay without it.
pub fn shade(parts: &MapParts, ctx: &mut Context) -> Vec<Vec<u16>> {
    let columns = parts.width as usize;
    let cells = columns * parts.height as usize;
    let levels = parts.levels.iter().enumerate();
    let shades = levels.map(|(n, level)| {
        let ground = |i: usize| level.ground & (1 << i) != 0;
        let stays = |level: Option<usize>, layer: usize| {
            let gated =
                |g: &(Option<u8>, usize, _, _)| (g.0.map(usize::from), g.1) == (level, layer);
            !parts.gates.iter().any(gated)
        };
        let standing = || {
            let layers = level.layers.iter().enumerate();
            layers.filter(|&(i, _)| !ground(i) && stays(Some(n), i))
        };
        // A door is walked into, but stands between walls.
        let solid = |cell: usize| level.collision[cell] != 0;
        let raised = |level: &LevelParts, i: usize| level.raised & (1 << i) != 0;
        // What's under a bridge is out of sight, a cliff it starts from say.
        let bridged = |cell: usize| {
            (parts.levels[n + 1..].iter())
                .any(|l| (l.layers.iter().enumerate()).any(|(i, t)| raised(l, i) && t[cell] != 0))
        };
        let stands = |cell: usize| {
            let x = cell % columns;
            let solid =
                solid(cell) || (1..columns - 1).contains(&x) && solid(cell - 1) && solid(cell + 1);
            solid && !bridged(cell)
        };
        let (mut high, mut over) = (Marks::new(parts), Marks::new(parts));
        let mut floor = Marks::new(parts);
        for (i, layer) in level.layers.iter().enumerate() {
            floor.draw(layer, &ctx.atlas, |_| ground(i) && !raised(level, i));
        }
        for (_, layer) in standing() {
            high.draw(layer, &ctx.atlas, stands);
            high.lift(layer, &ctx.atlas, &floor);
            over.draw(layer, &ctx.atlas, |_| true);
        }
        let higher = (n + 1..parts.levels.len()).flat_map(|up| {
            let level = &parts.levels[up];
            let layers = level.layers.iter().enumerate();
            let layers = layers.filter(move |&(i, _)| stays(Some(up), i));
            layers.map(move |(i, layer)| (layer, !raised(level, i)))
        });
        let above = parts.above.iter().enumerate();
        let above = above.filter(|&(i, _)| stays(None, i));
        let above = above.map(|(i, layer)| (layer, parts.clear & (1 << i) == 0));
        for (layer, casts) in higher.chain(above) {
            high.draw(layer, &ctx.atlas, |_| casts);
            over.draw(layer, &ctx.atlas, |_| true);
        }
        // Bridges, each level's, and the cells as high as them.
        let bridges = parts.levels[n..].iter().enumerate().map(|(up, theirs)| {
            let layers = || (theirs.layers.iter().enumerate()).filter(|&(i, _)| raised(theirs, i));
            let mut marks = Marks::new(parts);
            for (_, layer) in layers() {
                marks.draw(layer, &ctx.atlas, |_| true);
            }
            let bridge = |cell: usize| layers().any(|(_, layer)| layer[cell] != 0);
            let even =
                (0..cells).map(|cell| up == 0 || as_high(cell, columns, bridge, theirs, level));
            (marks, even.collect::<Vec<_>>())
        });
        let bridges: Vec<_> = bridges.collect();
        let size = TILE as usize;
        let shape = |cell: usize| {
            let from = cell / columns * size * high.width + cell % columns * size;
            // The leftmost pixel the highest bit, as in the game's `Shade`.
            std::array::from_fn(|y| {
                (0..size).fold(0, |row, x| {
                    let at = from + y * high.width + x;
                    // Not under what's drawn over it: nobody sees it there.
                    let beside = || {
                        (bridges.iter()).any(|(bridge, even)| {
                            bridge.shades(at) && (!even[cell] || floor.wet(at, cell))
                        })
                    };
                    let dark = !over.marked(at) && (high.shades(at) || beside());
                    row << 1 | u16::from(dark)
                })
            })
        };
        let grounds = level.layers.iter().enumerate().filter(|&(i, _)| ground(i));
        let grounds: Vec<&Vec<u16>> = grounds.map(|(_, layer)| layer).collect();
        let shaded = (0..cells).map(|cell| match grounds.iter().any(|g| g[cell] != 0) {
            true => ctx.shade(shape(cell)),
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

/// Whether the ground in `cell`, on level `under` of a map so many `columns`
/// wide, is as high as the ends of the `bridge` on the level `on`, going by
/// where one walks: on from the bridge, on its level; a cell beside that; or
/// one beside the bridge's end where nobody walks, a ledge.
fn as_high(
    cell: usize,
    columns: usize,
    bridge: impl Fn(usize) -> bool,
    on: &LevelParts,
    under: &LevelParts,
) -> bool {
    let beside = |cell: usize| {
        let (x, cells) = (cell % columns, on.collision.len());
        let sides = [
            (x > 0).then(|| cell - 1),
            (x + 1 < columns).then(|| cell + 1),
            cell.checked_sub(columns),
            Some(cell + columns).filter(|&below| below < cells),
        ];
        sides.into_iter().flatten()
    };
    let walked_onto =
        |cell: usize| !bridge(cell) && on.collision[cell] == 0 && beside(cell).any(&bridge);
    let end = |cell: usize| bridge(cell) && beside(cell).any(walked_onto);
    walked_onto(cell)
        || beside(cell).any(walked_onto)
        || under.collision[cell] != 0 && beside(cell).any(end)
}
