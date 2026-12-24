//! Pictures: read, cut and packed, as RGB565 with a colour key.

use super::*;

/// How a tile's turned on the map, as Tiled has it: mirrored left to right,
/// upside down, and along its diagonal, which makes a quarter turn of them.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct Turn {
    pub h: bool,
    pub v: bool,
    pub d: bool,
}

impl Turn {
    /// Where the pixel at (`x`, `y`) of the turned tile is on it as drawn.
    pub fn source(self, (x, y): (u32, u32)) -> (u32, u32) {
        let x = if self.h { TILE - 1 - x } else { x };
        let y = if self.v { TILE - 1 - y } else { y };
        if self.d { (y, x) } else { (x, y) }
    }
}

impl From<&tiled::LayerTileData> for Turn {
    fn from(tile: &tiled::LayerTileData) -> Self {
        let (h, v, d) = (tile.flip_h, tile.flip_v, tile.flip_d);
        Self { h, v, d }
    }
}

impl From<&tiled::ObjectTileData> for Turn {
    fn from(tile: &tiled::ObjectTileData) -> Self {
        let (h, v, d) = (tile.flip_h, tile.flip_v, tile.flip_d);
        Self { h, v, d }
    }
}

/// Tiles used by the maps, in order of first use. Tile `n` is at y = 16 × (n - 1),
/// 0 means no tile.
#[derive(Default)]
pub struct Atlas {
    /// By tileset image, tile, how it's turned and whether its water is
    /// frozen.
    pub index: HashMap<(PathBuf, u32, Turn, bool), u16>,
    pub pixels: Vec<u16>,
    /// Animated tile and its frames: tile and duration in ms.
    pub animations: Vec<(u16, Vec<(u16, u32)>)>,
    /// Each tile with water in it, and the tile with that water frozen.
    pub frozen: Vec<(u16, u16)>,
}

/// Water's colour in the tilesets, and the light streaks ice has over it,
/// as in the pack's snowy ice tiles: where a tile's x + y, mod 16, is one
/// of [`ICE_STREAKS`].
pub const WATER: u16 = rgb565(113, 221, 238);
pub const ICE: u16 = rgb565(212, 245, 250);
pub const ICE_STREAKS: [u32; 8] = [0, 1, 8, 9, 10, 11, 12, 13];

pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16) >> 3) << 11 | ((g as u16) >> 2) << 5 | (b as u16) >> 3
}

impl Atlas {
    pub fn add(
        &mut self,
        tileset: &tiled::Tileset,
        id: u32,
        turn: Turn,
        images: &mut Images,
    ) -> u16 {
        self.add_tile(tileset, id, turn, images, false)
    }

    /// Tile `id` with its water frozen: streaked like the pack's ice, and
    /// still, so ice can lie beside grass, where the pack has none.
    pub fn add_frozen(
        &mut self,
        tileset: &tiled::Tileset,
        id: u32,
        turn: Turn,
        images: &mut Images,
    ) -> u16 {
        self.add_tile(tileset, id, turn, images, true)
    }

    pub fn add_tile(
        &mut self,
        tileset: &tiled::Tileset,
        id: u32,
        turn: Turn,
        images: &mut Images,
        frozen: bool,
    ) -> u16 {
        let image = tileset.image.as_ref().unwrap_or_else(|| {
            panic!(
                "tileset {}: image collections are not supported",
                tileset.name
            )
        });
        let key = (image.source.clone(), id, turn, frozen);
        if let Some(&n) = self.index.get(&key) {
            return n;
        }
        if tileset.tile_width != TILE || tileset.tile_height != TILE {
            panic!("tileset {}: tiles must be 16×16", tileset.name);
        }

        let sheet = images.get(&image.source);
        let step = TILE + tileset.spacing;
        let x0 = tileset.margin + id % tileset.columns * step;
        let y0 = tileset.margin + id / tileset.columns * step;
        let mut water = false;
        for y in 0..TILE {
            for x in 0..TILE {
                let (sx, sy) = turn.source((x, y));
                let pixel = sheet.pixels[((y0 + sy) * sheet.width + x0 + sx) as usize];
                water |= pixel == WATER;
                let streak = ICE_STREAKS.contains(&((x + y) % TILE));
                self.pixels.push(match frozen && pixel == WATER && streak {
                    true => ICE,
                    false => pixel,
                });
            }
        }
        let n = u16::try_from(self.pixels.len() / (TILE * TILE) as usize).expect("too many tiles");
        self.index.insert(key, n);
        // Water an Ice spell can freeze where it lies.
        if water && !frozen {
            let ice = self.add_tile(tileset, id, turn, images, true);
            self.frozen.push((n, ice));
        }

        let animation = tileset.get_tile(id).and_then(|tile| tile.animation.clone());
        if let Some(frames) = animation.filter(|_| !frozen) {
            let frames = frames
                .iter()
                .map(|frame| {
                    (
                        self.add(tileset, frame.tile_id, turn, images),
                        frame.duration,
                    )
                })
                .collect();
            self.animations.push((n, frames));
        }
        n
    }
}

pub struct Image {
    pub width: u32,
    pub pixels: Vec<u16>,
}

/// Decoded PNGs by path.
#[derive(Default)]
pub struct Images(pub HashMap<PathBuf, Rc<Image>>);

impl Images {
    pub fn get(&mut self, path: &Path) -> Rc<Image> {
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| decode(path).into())
            .clone()
    }
}

pub fn decode(path: &Path) -> Image {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => panic!("{}: unsupported color type {other:?}", path.display()),
    };
    let pixels = buf[..info.buffer_size()]
        .chunks_exact(channels)
        .map(|px| {
            let opaque = channels == 3 || px[3] >= 128;
            match (opaque, rgb565(px[0], px[1], px[2])) {
                (false, _) => TRANSPARENT,
                (true, TRANSPARENT) => TRANSPARENT ^ 1,
                (true, c) => c,
            }
        })
        .collect();
    Image {
        width: info.width,
        pixels,
    }
}

/// `path` in the assets: ours if we have it, else the pack's.
pub fn asset(path: impl AsRef<Path>) -> PathBuf {
    let own = Path::new(OWN).join(&path);
    if own.exists() {
        own
    } else {
        Path::new(PACK).join(path)
    }
}

/// The folder `name` in `base` in the assets, ours or the pack's, whatever
/// the case of its letters (on macOS and Windows "oldman" opens "OldMan",
/// so it should here too). Returns its path in the assets, for `asset`.
pub fn folder(base: &str, name: &str) -> Option<PathBuf> {
    let exact = Path::new(base).join(name);
    if asset(&exact).is_dir() {
        return Some(exact);
    }
    [OWN, PACK]
        .iter()
        .filter_map(|root| fs::read_dir(Path::new(root).join(base)).ok())
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.file_name()))
        .find(|n| n.to_string_lossy().eq_ignore_ascii_case(name))
        .map(|n| Path::new(base).join(n))
}

/// A weapon held out, from a `SpriteInHand.png` (pointing down, the
/// handle at the top): four square frames side by side pointing down, up,
/// left and right like the columns of the character sheets, each with the
/// handle in the middle.
pub fn in_hand(image: &Image) -> Image {
    let w = image.width as i32;
    let h = image.pixels.len() as i32 / w;
    let frame = 2 * w.max(h) + 2;
    let mut pixels = vec![TRANSPARENT; (4 * frame * frame) as usize];
    type Turn = fn(i32, i32) -> (i32, i32);
    let turns: [Turn; 4] = [
        |x, y| (x, y),
        |x, y| (-x, -y),
        |x, y| (-y, x),
        |x, y| (y, -x),
    ];
    for (n, turn) in turns.iter().enumerate() {
        for y in 0..h {
            for x in 0..w {
                let color = image.pixels[(y * w + x) as usize];
                if color == TRANSPARENT {
                    continue;
                }
                let (dx, dy) = turn(x - w / 2, y);
                let (fx, fy) = (n as i32 * frame + frame / 2 + dx, frame / 2 + dy);
                pixels[(fy * 4 * frame + fx) as usize] = color;
            }
        }
    }
    Image {
        width: (4 * frame) as u32,
        pixels,
    }
}

/// `image`, or only its `metal`, a blade's, in the colours of `tint`, light,
/// middle and dark: the lightest of its own gets the first, the next the
/// second, all others the third.
pub fn tinted(image: &Image, tint: [u32; 3], metal: bool) -> Image {
    let rgb = |c: u16| [c >> 11 << 3, (c >> 5 & 63) << 2, (c & 31) << 3].map(i32::from);
    let spread = |c: u16| {
        let rgb = rgb(c);
        rgb.iter().max().unwrap() - rgb.iter().min().unwrap()
    };
    let light = |c: u16| rgb(c).iter().sum::<i32>();
    let mut colors: Vec<u16> = image.pixels.clone();
    // Metal is grey, and lighter than the outlines.
    let is_metal = |c: u16| spread(c) <= 32 && light(c) > 3 * 100;
    colors.retain(|&c| c != TRANSPARENT && (!metal || is_metal(c)));
    colors.sort_unstable_by_key(|&c| (std::cmp::Reverse(light(c)), c));
    colors.dedup();
    let to = tint.map(|c| {
        let [r, g, b] = [c >> 16, c >> 8 & 255, c & 255].map(|c| c as u16);
        r >> 3 << 11 | g >> 2 << 5 | b >> 3
    });
    let pixels = (image.pixels.iter())
        .map(|&c| match colors.iter().position(|&own| own == c) {
            Some(n) => to[n.min(2)],
            None => c,
        })
        .collect();
    Image {
        width: image.width,
        pixels,
    }
}

/// `image` cut down to what's drawn in it.
pub fn trimmed(image: &Image) -> Image {
    let (width, height) = (image.width, image.pixels.len() as u32 / image.width);
    let drawn = |x: u32, y: u32| image.pixels[(y * width + x) as usize] != TRANSPARENT;
    let xs: Vec<u32> = (0..width)
        .filter(|&x| (0..height).any(|y| drawn(x, y)))
        .collect();
    let ys: Vec<u32> = (0..height)
        .filter(|&y| (0..width).any(|x| drawn(x, y)))
        .collect();
    let (Some(&left), Some(&right), Some(&top), Some(&bottom)) =
        (xs.first(), xs.last(), ys.first(), ys.last())
    else {
        panic!("an empty icon");
    };
    let pixels = (top..=bottom)
        .flat_map(|y| (left..=right).map(move |x| image.pixels[(y * width + x) as usize]))
        .collect();
    Image {
        width: right - left + 1,
        pixels,
    }
}

pub fn to_bytes(pixels: &[u16]) -> Vec<u8> {
    pixels.iter().flat_map(|p| p.to_le_bytes()).collect()
}

/// A collision tileset image's width, and which of its pixels aren't
/// transparent.
pub fn solid_pixels(path: &Path) -> (u32, Vec<bool>) {
    let file = File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().unwrap();
    let mut buf = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut buf).unwrap();
    let solid = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|px| px[3] > 0)
            .collect(),
        _ => vec![true; (info.width * info.height) as usize],
    };
    (info.width, solid)
}

/// The pictures noted, each a `Sheet`.
pub fn sheets(ctx: &mut Context, out: &Path) -> String {
    let mut code = String::new();
    for (name, path) in &ctx.sheets {
        if !path.exists() {
            panic!("{} not found", path.display());
        }
        let mut image = ctx.images.get(path);
        if let Some(&tint) = ctx.tints.get(name) {
            image = tinted(&image, tint, name.starts_with("ICON_")).into();
        }
        // Item icons without their empty edges, so they fit and centre by
        // what's drawn.
        if name.starts_with("ICON_") {
            image = trimmed(&image).into();
        }
        let bin = out.join(format!("{name}.bin"));
        fs::write(&bin, to_bytes(&image.pixels)).unwrap();
        writeln!(
            code,
            "pub static {name}: Sheet = Sheet::new({}, include_bytes!({bin:?}));",
            image.width
        )
        .unwrap();
    }
    code
}

/// The tiles the maps use, and what moves or freezes among them.
pub fn tiles(atlas: &Atlas, out: &Path) -> String {
    let mut code = String::new();
    let bin = out.join("TILES.bin");
    fs::write(&bin, to_bytes(&atlas.pixels)).unwrap();
    writeln!(
        code,
        "pub static TILES: Sheet = Sheet::new({TILE}, include_bytes!({bin:?}));"
    )
    .unwrap();
    let mut frozen = atlas.frozen.clone();
    frozen.sort();
    writeln!(
        code,
        "/// Tiles with water, by tile, and theirs with it frozen.\npub static FROZEN: &[(u16, u16)] = &{frozen:?};"
    )
    .unwrap();
    writeln!(code, "pub static ANIMATIONS: &[Animation] = &[").unwrap();
    for (tile, frames) in &atlas.animations {
        let frames: Vec<String> = frames
            .iter()
            .map(|(t, ms)| format!("({t}, {ms})"))
            .collect();
        writeln!(
            code,
            "    Animation {{ tile: {tile}, frames: &[{}] }},",
            frames.join(", ")
        )
        .unwrap();
    }
    writeln!(code, "];").unwrap();
    code
}
