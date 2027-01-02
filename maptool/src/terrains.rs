//! Terrain sets for Tiled's terrain brush, which picks the edges and
//! corners of a path or a pond as it's painted.
//!
//! The pack lays the tiles of every such ground out the same way, so one
//! table a [`Shape`] says which side of which tile is inside; [`TERRAINS`]
//! names the places in the tilesets where one lies. That it does lie there
//! is seen from the pictures: tiles that the table says go side by side
//! have to look alike where they meet ([`Picture::fits`]). So after an
//! update of the pack, a ground that moved, went or is new is found.

use std::path::{Path, PathBuf};

/// A tile's side in pixels.
const TILE: usize = 16;

/// How the tiles of a ground are laid out in a tileset.
pub(crate) struct Shape {
    /// Row by row, a word a tile: its top, top right corner, right and so
    /// on clockwise, as Tiled has them, `1` inside the ground and `0`
    /// around it. A tile that isn't a piece of the ground is a `.`.
    tiles: &'static [&'static str],
}

/// Paths, ponds, floors: every way a tile can be next to others. Left out
/// is the spot on its own: to Tiled it's the same as no ground at all.
pub(crate) const PATH: Shape = Shape {
    tiles: &[
        "00111000 00111110 00001110 00001000 00101000 00101110 00111010 00001010 00101010 10111011 .",
        "11111000 11111111 10001111 10001000 11101000 11101111 11111011 10001011 11101011 11101110 .",
        "11100000 11100011 10000011 10000000 10111000 10111111 11111110 10001110 10111110 10111010 10101110",
        "00100000 00100010 00000010 . 10100000 10100011 11100010 10000010 10100010 11101010 10101011",
        ". . . . 10101000 10101111 11111010 10001010 10101010 . .",
    ],
};

/// The top of a cliff, its face the bottom edge.
const CLIFF: Shape = Shape {
    tiles: &[
        "00001000 00111000 00111110 00001110",
        "10001000 11111000 11111111 10001111",
        "10000000 11100000 11100011 10000011",
        "11111110 10111111 . .",
        "11111011 11101111 10111110 11101011",
    ],
};

/// Land and mountains on the world's map.
const LAND: Shape = Shape {
    tiles: &[
        "00111000 00111110 00111110 00111110 00001110 11101111 11111011",
        "11111000 11111111 . . 10001111 10111111 11111110",
        "11111000 . . . 10001111 . .",
        "11100000 11100011 11100011 . 10000011 . .",
    ],
};

/// Woods on the world's map.
const WOODS: Shape = Shape {
    tiles: &[
        "00111000 00111110 00111110 00001110 11101111 11111011",
        "11111000 11111111 . 10001111 10111111 11111110",
        "11100000 11100011 11100011 10000011 . .",
    ],
};

/// A ground in a tileset.
struct Terrain {
    tileset: &'static str,
    /// Of its first tile, in tiles.
    x: usize,
    y: usize,
    /// As Tiled shows it.
    name: &'static str,
    shape: &'static Shape,
}

const fn terrain(
    tileset: &'static str,
    (x, y): (usize, usize),
    shape: &'static Shape,
    name: &'static str,
) -> Terrain {
    Terrain {
        tileset,
        x,
        y,
        name,
        shape,
    }
}

/// The grounds there are.
const TERRAINS: &[Terrain] = &[
    terrain("floor", (0, 0), &PATH, "Sand in desert"),
    terrain("floor", (11, 0), &PATH, "Sand in pink"),
    terrain("floor", (0, 7), &PATH, "Dirt in meadow"),
    terrain("floor", (11, 7), &PATH, "Dirt in grass"),
    terrain("floor", (0, 14), &PATH, "Path in snow"),
    terrain("floor", (11, 14), &PATH, "Mud"),
    terrain("floor", (0, 21), &PATH, "Blue in white"),
    terrain("floor", (11, 21), &PATH, "Orange in white"),
    terrain("floor-b", (0, 0), &PATH, "Snow"),
    terrain("harbour", (0, 3), &PATH, "Beach in meadow"),
    terrain("hole", (0, 0), &PATH, "Hole"),
    terrain("interior-floor", (0, 0), &PATH, "Pale bricks"),
    terrain("interior-floor", (11, 0), &PATH, "Pale panels"),
    terrain("interior-floor", (0, 6), &PATH, "Orange bricks"),
    terrain("interior-floor", (11, 6), &PATH, "Green panels"),
    terrain("interior-floor", (0, 12), &PATH, "Pale cobbles"),
    terrain("interior-floor", (11, 12), &PATH, "Dark cobbles"),
    terrain("relief", (0, 0), &CLIFF, "Cliff in snow"),
    terrain("relief", (0, 5), &CLIFF, "Cliff in desert"),
    terrain("water", (0, 0), &PATH, "Water in desert"),
    terrain("water", (13, 0), &PATH, "Ice in snow"),
    terrain("water", (0, 6), &PATH, "Water in meadow"),
    terrain("water", (13, 6), &PATH, "Poison in mud"),
    terrain("water", (0, 12), &PATH, "Boards"),
    terrain("water-forest", (0, 0), &PATH, "Water in grass"),
    terrain("world", (0, 0), &PATH, "Sea in snow"),
    terrain("world", (11, 0), &PATH, "Sea in mud"),
    terrain("world", (22, 0), &PATH, "Lava in mud"),
    terrain("world-map", (0, 0), &LAND, "Meadow"),
    terrain("world-map", (7, 0), &LAND, "Snow"),
    terrain("world-map", (0, 4), &LAND, "Grass"),
    terrain("world-map", (7, 4), &LAND, "Mud"),
    terrain("world-map", (0, 8), &LAND, "Desert"),
    terrain("world-map", (0, 12), &LAND, "Red mountains"),
    terrain("world-map", (7, 12), &LAND, "Gray mountains"),
    terrain("world-map", (0, 16), &WOODS, "Dark woods"),
    terrain("world-map", (0, 19), &WOODS, "Light woods"),
];

impl Shape {
    /// Its tiles: where, from its first one, and their sides.
    fn tiles(&self) -> Vec<(usize, usize, &'static [u8])> {
        (self.tiles.iter().enumerate())
            .flat_map(|(y, row)| {
                (row.split(' ').enumerate()).map(move |(x, sides)| (x, y, sides.as_bytes()))
            })
            .filter(|(_, _, sides)| *sides != b".")
            .collect()
    }

    /// The tile with these `sides` inside the ground.
    pub(crate) fn tile(&self, sides: [bool; 8]) -> Option<(usize, usize)> {
        let same = |have: &[u8]| have.iter().zip(sides).all(|(&h, s)| (h == b'1') == s);
        (self.tiles().into_iter())
            .find(|(_, _, have)| same(have))
            .map(|(x, y, _)| (x, y))
    }
}

/// A picture, a tileset's or one put together.
pub(crate) struct Picture {
    /// In pixels.
    pub(crate) width: usize,
    /// Red, green, blue and alpha; clear pixels are all zeroes.
    pub(crate) pixels: Vec<[u8; 4]>,
}

impl Picture {
    /// A black one.
    pub(crate) fn new(width: usize, height: usize) -> Self {
        Self {
            width,
            pixels: vec![[0, 0, 0, 255]; width * height],
        }
    }

    /// Puts the piece of `other` at `piece`, `size` big, on it at `at`,
    /// what's clear in it left out; `turn` says which pixel of the piece
    /// goes where.
    pub(crate) fn stamp(
        &mut self,
        at: (usize, usize),
        other: &Self,
        piece: (usize, usize),
        size: (usize, usize),
        turn: impl Fn(usize, usize) -> (usize, usize),
    ) {
        for (x, y) in (0..size.1).flat_map(|y| (0..size.0).map(move |x| (x, y))) {
            let (px, py) = turn(x, y);
            let pixel = other.pixels[(piece.1 + py) * other.width + piece.0 + px];
            if pixel[3] > 0 {
                self.pixels[(at.1 + y) * self.width + at.0 + x] = pixel;
            }
        }
    }

    pub(crate) fn write(&self, path: &Path) -> Result<(), String> {
        let error = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let file = std::fs::File::create(path).map_err(|e| error(&e))?;
        let (width, height) = (self.width, self.pixels.len() / self.width);
        let mut encoder =
            png::Encoder::new(std::io::BufWriter::new(file), width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        let mut writer = encoder.write_header().map_err(|e| error(&e))?;
        (writer.write_image_data(self.pixels.as_flattened())).map_err(|e| error(&e))
    }

    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        let error = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
        let file = std::fs::File::open(path).map_err(|e| error(&e))?;
        let mut decoder = png::Decoder::new(std::io::BufReader::new(file));
        decoder.set_transformations(png::Transformations::normalize_to_color8());
        let mut reader = decoder.read_info().map_err(|e| error(&e))?;
        let mut bytes = vec![0; reader.output_buffer_size().ok_or("a picture too big")?];
        let info = reader.next_frame(&mut bytes).map_err(|e| error(&e))?;
        let pixels = bytes[..info.buffer_size()]
            .chunks(info.color_type.samples())
            .map(|p| match *p {
                [_, _, _, 0] | [_, 0] => [0; 4],
                [r, g, b, a] => [r, g, b, a],
                [r, g, b] => [r, g, b, 255],
                [v, a] => [v, v, v, a],
                [v] => [v, v, v, 255],
                _ => unreachable!("samples of a pixel"),
            })
            .collect();
        Ok(Self {
            width: info.width as usize,
            pixels,
        })
    }

    /// Its size in whole tiles.
    fn size(&self) -> (usize, usize) {
        let height = self.pixels.len() / self.width;
        (self.width / TILE, height / TILE)
    }

    /// A pixel of the tile at (`x`, `y`).
    fn pixel(&self, x: usize, y: usize, (px, py): (usize, usize)) -> [u8; 4] {
        self.pixels[(y * TILE + py) * self.width + x * TILE + px]
    }

    /// Whether the tile at (`x`, `y`) has nothing on it.
    fn is_clear(&self, x: usize, y: usize) -> bool {
        self.plain(x, y) == Some([0; 4])
    }

    /// The colour of the tile at (`x`, `y`), when it's of one alone.
    fn plain(&self, x: usize, y: usize) -> Option<[u8; 4]> {
        let first = self.pixel(x, y, (0, 0));
        (0..TILE * TILE)
            .all(|i| self.pixel(x, y, (i % TILE, i / TILE)) == first)
            .then_some(first)
    }

    /// Whether `shape` lies at (`left`, `top`): its tiles are all there,
    /// and those that go side by side are far more alike where they meet
    /// than those that don't. In the pack's pictures the first differ by
    /// up to half as much as the others, anywhere else by two thirds or
    /// more.
    fn fits(&self, shape: &Shape, left: usize, top: usize) -> bool {
        let tiles = shape.tiles();
        let (width, height) = self.size();
        let there = |&(x, y, _): &(usize, usize, &[u8])| {
            left + x < width && top + y < height && !self.is_clear(left + x, top + y)
        };
        if !tiles.iter().all(there) {
            return false;
        }
        // How much pairs that go together differ and how many there are,
        // then those that don't.
        let mut pairs = [(0, 0); 2];
        for &(ax, ay, a) in &tiles {
            for &(bx, by, b) in &tiles {
                let differ = |edge: fn(usize) -> [(usize, usize); 2]| -> u64 {
                    (0..TILE)
                        .map(|i| {
                            let [from, to] = edge(i);
                            let from = self.pixel(left + ax, top + ay, from);
                            let to = self.pixel(left + bx, top + by, to);
                            (from.iter().zip(to))
                                .map(|(&f, t)| u64::from(f.abs_diff(t)))
                                .sum::<u64>()
                        })
                        .sum()
                };
                // `b` right of `a`, then below it.
                let beside = [a[1], a[2], a[3]] == [b[7], b[6], b[5]];
                let below = [a[5], a[4], a[3]] == [b[7], b[0], b[1]];
                for (together, difference) in [
                    (beside, differ(|i| [(TILE - 1, i), (0, i)])),
                    (below, differ(|i| [(i, TILE - 1), (i, 0)])),
                ] {
                    let (sum, count) = &mut pairs[usize::from(!together)];
                    *sum += difference;
                    *count += 1;
                }
            }
        }
        let [(alike, together), (unlike, apart)] = pairs;
        // alike / together < 0.6 × unlike / apart
        alike * apart * 10 < unlike * together * 6
    }
}

impl Terrain {
    /// Its set as Tiled writes it: the ground inside, and, when the tileset
    /// has plain tiles of what's around, those too, to paint it back.
    fn set(&self, picture: &Picture) -> String {
        let (columns, rows) = picture.size();
        let id = |x, y| y * columns + x;
        // The first tile of every shape is a corner, or an end.
        let around = picture.pixel(self.x, self.y, (0, 0));
        let ground = (0..rows)
            .flat_map(|y| (0..columns).map(move |x| (x, y)))
            .find(|&(x, y)| around != [0; 4] && picture.plain(x, y) == Some(around))
            .map(|(x, y)| id(x, y));
        let mut tiles: Vec<(usize, &[u8])> = (self.shape.tiles().into_iter())
            .map(|(x, y, sides)| (id(self.x + x, self.y + y), sides))
            .collect();
        tiles.extend(ground.map(|id| (id, &b"00000000"[..])));
        tiles.sort_unstable();
        let mut set = format!(
            "  <wangset name=\"{}\" type=\"mixed\" tile=\"{}\">\n",
            self.name,
            id(self.x, self.y)
        );
        let inside = (self.shape.tiles().iter())
            .find(|(_, _, sides)| *sides == b"11111111")
            .map(|&(x, y, _)| id(self.x + x, self.y + y));
        for (name, colour, tile) in [("Inside", "#ff0000", inside), ("Around", "#00ff00", ground)] {
            if let Some(tile) = tile {
                set += &format!(
                    "   <wangcolor name=\"{name}\" color=\"{colour}\" tile=\"{tile}\" probability=\"1\"/>\n"
                );
            }
        }
        for (id, sides) in tiles {
            let sides: Vec<&str> = (sides.iter())
                .map(|side| match side {
                    b'1' => "1",
                    _ if ground.is_some() => "2",
                    _ => "0",
                })
                .collect();
            let sides = sides.join(",");
            set += &format!("   <wangtile tileid=\"{id}\" wangid=\"{sides}\"/>\n");
        }
        set + "  </wangset>\n"
    }
}

/// A tileset file as it is, and as it should be.
pub struct Tileset {
    pub path: PathBuf,
    pub old: String,
    pub new: String,
}

/// The tileset `text` with its sets of the names in `ours` replaced by
/// `sets`; those made by hand stay, after them.
fn with_sets(text: &str, sets: &str, ours: &[&str]) -> String {
    const OPEN: &str = " <wangsets>\n";
    const CLOSE: &str = " </wangsets>\n";
    const END: &str = "  </wangset>\n";
    let (before, inside, after) = match (text.find(OPEN), text.find(CLOSE)) {
        (Some(from), Some(to)) => (
            &text[..from],
            &text[from + OPEN.len()..to],
            &text[to + CLOSE.len()..],
        ),
        _ => {
            let end = text.rfind("</tileset>").expect("a tileset");
            (&text[..end], "", &text[end..])
        }
    };
    let by_hand: String = (inside.split_inclusive(END))
        .filter(|set| !(ours.iter()).any(|name| set.contains(&format!("<wangset name=\"{name}\""))))
        .collect();
    if sets.is_empty() && by_hand.is_empty() {
        return format!("{before}{after}");
    }
    format!("{before}{OPEN}{sets}{by_hand}{CLOSE}{after}")
}

/// Every tileset with a ground in it, or what's wrong: a ground of
/// [`TERRAINS`] that isn't there, or one not among them.
pub fn tilesets() -> Result<Vec<Tileset>, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../game/maps/tilesets");
    let mut paths: Vec<PathBuf> = (std::fs::read_dir(&folder))
        .map_err(|e| format!("{}: {e}", folder.display()))?
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "tsx"))
        .collect();
    paths.sort();
    let mut wrong = Vec::new();
    let mut files = Vec::new();
    for path in paths {
        let name = path.file_stem().unwrap_or_default().to_string_lossy();
        let tileset = (tiled::Loader::new().load_tsx_tileset(&path)).map_err(|e| e.to_string())?;
        let Some(image) = tileset.image else {
            continue;
        };
        let picture = Picture::read(&image.source)?;
        let here: Vec<&Terrain> = TERRAINS.iter().filter(|t| t.tileset == name).collect();
        for t in &here {
            if !picture.fits(t.shape, t.x, t.y) {
                wrong.push(format!(
                    "{name}.tsx: {} isn't at tile {}, {} any more",
                    t.name, t.x, t.y
                ));
            }
        }
        let (columns, rows) = picture.size();
        for (x, y) in (0..rows).flat_map(|y| (0..columns).map(move |x| (x, y))) {
            if !here.iter().any(|t| (t.x, t.y) == (x, y)) && picture.fits(&PATH, x, y) {
                wrong.push(format!("{name}.tsx: a ground at tile {x}, {y} has no name"));
            }
        }
        if here.is_empty() || !wrong.is_empty() {
            continue;
        }
        let sets: String = here.iter().map(|t| t.set(&picture)).collect();
        let names: Vec<&str> = here.iter().map(|t| t.name).collect();
        let old = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        files.push(Tileset {
            new: with_sets(&old, &sets, &names),
            path,
            old,
        });
    }
    if wrong.is_empty() {
        return Ok(files);
    }
    wrong.push("Put it right in TERRAINS, maptool/src/terrains.rs".into());
    Err(wrong.join("\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The tilesets have the terrain sets of the pictures as they are now.
    #[test]
    fn the_tilesets_have_their_terrains() {
        let files = tilesets().unwrap_or_else(|wrong| panic!("{wrong}"));
        for file in files {
            assert!(
                file.old == file.new,
                "{}: run `just terrains`",
                file.path.display()
            );
        }
    }

    /// Writing the sets keeps those made by hand, and again changes nothing.
    #[test]
    fn sets_made_by_hand_stay() {
        let set = |name| format!("  <wangset name=\"{name}\" type=\"mixed\">\n  </wangset>\n");
        let bare = "<tileset>\n <image/>\n</tileset>\n";
        let ours = with_sets(bare, &set("Path"), &["Path"]);
        assert_eq!(
            ours,
            format!(
                "<tileset>\n <image/>\n <wangsets>\n{} </wangsets>\n</tileset>\n",
                set("Path")
            )
        );
        let both = ours.replace(&set("Path"), &(set("Mine") + &set("Path")));
        let again = with_sets(&both, &set("Path"), &["Path"]);
        assert!(again.contains(&set("Mine")) && again.contains(&set("Path")));
        assert_eq!(with_sets(&again, &set("Path"), &["Path"]), again);
        assert_eq!(with_sets(&ours, "", &["Path"]), bare);
    }

    /// A corner is inside only when the sides next to it are.
    #[test]
    fn shapes_hold_together() {
        for shape in [&PATH, &CLIFF, &LAND, &WOODS] {
            for (x, y, sides) in shape.tiles() {
                assert_eq!(sides.len(), 8, "tile {x}, {y}");
                for corner in [1, 3, 5, 7] {
                    let inside = sides[corner - 1] == b'1' && sides[(corner + 1) % 8] == b'1';
                    assert!(sides[corner] == b'0' || inside, "tile {x}, {y}");
                }
            }
        }
    }
}
