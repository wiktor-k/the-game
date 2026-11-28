//! Converts assets at build time:
//! - sprite sheets listed in `SPRITES` become `Sheet` statics,
//! - every Tiled map `maps/*.tmx` becomes a `MapData` static named after the
//!   file (`test.tmx` → `TEST`). All tiles used by the maps are packed into
//!   one atlas, `TILES`, so unused parts of the tilesets cost no flash.
//!   See the README for how layers and objects are interpreted.
//!
//! Images are stored as RGB565 (little endian) with a colour key for
//! transparency.

use std::{
    collections::HashMap,
    env,
    fmt::Write as _,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    rc::Rc,
};

/// Name of the generated static and PNG path.
const SPRITES: &[(&str, &str)] = &[(
    "NINJA",
    "assets/ninja-adventure/Actor/Character/NinjaBlue/SpriteSheet.png",
)];

const TILE: u32 = 16;

/// Must match `TRANSPARENT` in `src/assets.rs`.
const TRANSPARENT: u16 = 0xF81F;

fn main() {
    println!("cargo:rerun-if-changed=assets");
    println!("cargo:rerun-if-changed=maps");

    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut images = Images::default();
    let mut code = String::new();

    for (name, file) in SPRITES {
        let image = images.get(Path::new(file));
        let bin = out.join(format!("{name}.bin"));
        fs::write(&bin, to_bytes(&image.pixels)).unwrap();
        writeln!(
            code,
            "pub static {name}: Sheet = Sheet::new({}, include_bytes!({bin:?}));",
            image.width
        )
        .unwrap();
    }

    let mut maps: Vec<PathBuf> = fs::read_dir("maps")
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "tmx"))
        .collect();
    maps.sort();
    let mut atlas = Atlas::default();
    for path in &maps {
        code += &convert_map(path, &mut atlas, &mut images);
    }

    let bin = out.join("TILES.bin");
    fs::write(&bin, to_bytes(&atlas.pixels)).unwrap();
    writeln!(
        code,
        "pub static TILES: Sheet = Sheet::new({TILE}, include_bytes!({bin:?}));"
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

    fs::write(out.join("assets.rs"), code).unwrap();
}

/// A map while it is being converted.
struct MapParts {
    width: u32,
    height: u32,
    /// Per height level: tile layers and collision.
    levels: Vec<(Vec<Vec<u16>>, Vec<u8>)>,
    above: Vec<Vec<u16>>,
    /// x, y, width, height and the level the area switches to.
    zones: Vec<(i32, i32, u32, u32, u8)>,
    spawn: Option<(i32, i32)>,
    flipped: bool,
}

impl MapParts {
    fn level(&mut self, level: u8) -> &mut (Vec<Vec<u16>>, Vec<u8>) {
        let empty = (Vec::new(), vec![0; (self.width * self.height) as usize]);
        if self.levels.len() <= level.into() {
            self.levels.resize(usize::from(level) + 1, empty);
        }
        &mut self.levels[usize::from(level)]
    }
}

fn convert_map(path: &Path, atlas: &mut Atlas, images: &mut Images) -> String {
    let fail = |msg: &str| -> ! { panic!("{}: {msg}", path.display()) };
    let map = tiled::Loader::new()
        .load_tmx_map(path)
        .unwrap_or_else(|e| fail(&e.to_string()));
    if map.tile_width != TILE || map.tile_height != TILE {
        fail("tiles must be 16×16");
    }

    let mut parts = MapParts {
        width: map.width,
        height: map.height,
        levels: Vec::new(),
        above: Vec::new(),
        zones: Vec::new(),
        spawn: None,
        flipped: false,
    };
    parts.level(0);
    for layer in map.layers() {
        add_layer(&mut parts, layer, 0, atlas, images).unwrap_or_else(|e| fail(&e));
    }
    if parts.flipped {
        println!(
            "cargo:warning={}: flipped and rotated tiles are drawn unflipped",
            path.display()
        );
    }
    let (spawn_x, spawn_y) = parts
        .spawn
        .unwrap_or_else(|| fail("needs a point object named \"spawn\""));

    let name = path
        .file_stem()
        .unwrap()
        .to_str()
        .unwrap()
        .to_uppercase()
        .replace(['-', ' '], "_");
    let layers = |layers: &[Vec<u16>]| {
        let layers: Vec<String> = layers.iter().map(|l| format!("&{l:?}")).collect();
        format!("&[{}]", layers.join(", "))
    };
    let levels: Vec<String> = parts
        .levels
        .iter()
        .map(|(tiles, collision)| {
            format!(
                "Level {{ layers: {}, collision: &{collision:?} }}",
                layers(tiles)
            )
        })
        .collect();
    let zones: Vec<String> = parts
        .zones
        .iter()
        .map(|(x, y, w, h, level)| {
            format!("Zone {{ area: Rectangle::new(Point::new({x}, {y}), Size::new({w}, {h})), level: {level} }}")
        })
        .collect();
    format!(
        "pub static {name}: MapData = MapData {{
    width: {},
    height: {},
    levels: &[{}],
    above: {},
    zones: &[{}],
    spawn: Point::new({spawn_x}, {spawn_y}),
}};
",
        parts.width,
        parts.height,
        levels.join(",\n        "),
        layers(&parts.above),
        zones.join(", "),
    )
}

/// "level 2" → 2.
fn parse_level(name: &str) -> Option<u8> {
    name.trim()
        .to_lowercase()
        .strip_prefix("level")?
        .trim()
        .parse()
        .ok()
}

/// Adds a layer drawn at height `level`; group layers named "level N" hold
/// the layers of level N.
fn add_layer(
    parts: &mut MapParts,
    layer: tiled::Layer,
    level: u8,
    atlas: &mut Atlas,
    images: &mut Images,
) -> Result<(), String> {
    let name = layer.name.trim().to_lowercase();
    match layer.layer_type() {
        tiled::LayerType::Tiles(tiled::TileLayer::Finite(tiles)) => {
            let (width, height) = (parts.width as i32, parts.height as i32);
            if name == "collision" {
                let collision = &mut parts.level(level).1;
                for y in 0..height {
                    for x in 0..width {
                        if tiles.get_tile(x, y).is_some() {
                            collision[(y * width + x) as usize] = 1;
                        }
                    }
                }
                return Ok(());
            }
            let mut data = Vec::new();
            for y in 0..height {
                for x in 0..width {
                    data.push(tiles.get_tile(x, y).map_or(0, |t| {
                        parts.flipped |= t.flip_h || t.flip_v || t.flip_d;
                        atlas.add(t.get_tileset(), t.id(), images)
                    }));
                }
            }
            if name.starts_with("above") {
                parts.above.push(data);
            } else {
                parts.level(level).0.push(data);
            }
        }
        tiled::LayerType::Tiles(tiled::TileLayer::Infinite(_)) => {
            return Err(
                "infinite maps are not supported, uncheck Map → Map Properties → Infinite".into(),
            );
        }
        tiled::LayerType::Objects(objects) => {
            for object in objects.objects() {
                if object.name == "spawn" {
                    parts.spawn = Some((object.x as i32, object.y as i32));
                } else if let Some(to) = parse_level(&object.name) {
                    let tiled::ObjectShape::Rect { width, height } = object.shape else {
                        return Err(format!("object \"{}\" must be a rectangle", object.name));
                    };
                    parts.level(to);
                    parts.zones.push((
                        object.x as i32,
                        object.y as i32,
                        width as u32,
                        height as u32,
                        to,
                    ));
                }
            }
        }
        tiled::LayerType::Group(group) => {
            let Some(group_level) = parse_level(&name).filter(|&l| l > 0 && level == 0) else {
                return Err(format!(
                    "group layer \"{}\": only top-level groups named \"level 1\", \"level 2\", … are supported",
                    layer.name
                ));
            };
            for child in group.layers() {
                add_layer(parts, child, group_level, atlas, images)?;
            }
        }
        tiled::LayerType::Image(_) => println!("cargo:warning=ignoring image layer {}", layer.name),
    }
    Ok(())
}

/// Tiles used by the maps, in order of first use. Tile `n` is at y = 16 × (n - 1),
/// 0 means no tile.
#[derive(Default)]
struct Atlas {
    index: HashMap<(PathBuf, u32), u16>,
    pixels: Vec<u16>,
    /// Animated tile and its frames: tile and duration in ms.
    animations: Vec<(u16, Vec<(u16, u32)>)>,
}

impl Atlas {
    fn add(&mut self, tileset: &tiled::Tileset, id: u32, images: &mut Images) -> u16 {
        let image = tileset.image.as_ref().unwrap_or_else(|| {
            panic!(
                "tileset {}: image collections are not supported",
                tileset.name
            )
        });
        let key = (image.source.clone(), id);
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
        for y in y0..y0 + TILE {
            for x in x0..x0 + TILE {
                self.pixels
                    .push(sheet.pixels[(y * sheet.width + x) as usize]);
            }
        }
        let n = u16::try_from(self.pixels.len() / (TILE * TILE) as usize).expect("too many tiles");
        self.index.insert(key, n);

        if let Some(frames) = tileset.get_tile(id).and_then(|tile| tile.animation.clone()) {
            let frames = frames
                .iter()
                .map(|frame| (self.add(tileset, frame.tile_id, images), frame.duration))
                .collect();
            self.animations.push((n, frames));
        }
        n
    }
}

struct Image {
    width: u32,
    pixels: Vec<u16>,
}

/// Decoded PNGs by path.
#[derive(Default)]
struct Images(HashMap<PathBuf, Rc<Image>>);

impl Images {
    fn get(&mut self, path: &Path) -> Rc<Image> {
        self.0
            .entry(path.to_owned())
            .or_insert_with(|| decode(path).into())
            .clone()
    }
}

fn decode(path: &Path) -> Image {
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
            let rgb565 = (u16::from(px[0]) >> 3) << 11
                | (u16::from(px[1]) >> 2) << 5
                | u16::from(px[2]) >> 3;
            match (opaque, rgb565) {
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

fn to_bytes(pixels: &[u16]) -> Vec<u8> {
    pixels.iter().flat_map(|p| p.to_le_bytes()).collect()
}
