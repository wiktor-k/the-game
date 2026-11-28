//! Converts the PNG sprite sheets in `assets/` to raw RGB565 (little endian)
//! and generates `assets.rs` with a `Sheet` static for each of them.

use std::{
    env,
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
};

/// Name of the generated static and PNG path relative to `assets/`.
const SHEETS: &[(&str, &str)] = &[
    ("FLOOR", "ninja-adventure/tileset_floor.png"),
    ("VILLAGE", "ninja-adventure/tileset_village_abandoned.png"),
    ("ANIMATED", "ninja-adventure/tileset_animated.png"),
    ("TALL_GRASS", "ninja-adventure/tall_grass.png"),
    ("NINJA", "ninja-adventure/ninja_blue.png"),
];

/// Must match `TRANSPARENT` in `src/assets.rs`.
const TRANSPARENT: u16 = 0xF81F;

fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let mut code = String::new();
    for (name, file) in SHEETS {
        let path = Path::new("assets").join(file);
        println!("cargo:rerun-if-changed={}", path.display());
        let (width, data) = convert(&path);
        let bin = out.join(format!("{name}.bin"));
        fs::write(&bin, data).unwrap();
        code +=
            &format!("pub static {name}: Sheet = Sheet::new({width}, include_bytes!({bin:?}));\n");
    }
    fs::write(out.join("assets.rs"), code).unwrap();
}

fn convert(path: &Path) -> (u32, Vec<u8>) {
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

    let data = buf[..info.buffer_size()]
        .chunks_exact(channels)
        .flat_map(|px| {
            let opaque = channels == 3 || px[3] >= 128;
            let rgb565 = (u16::from(px[0]) >> 3) << 11
                | (u16::from(px[1]) >> 2) << 5
                | u16::from(px[2]) >> 3;
            let value = match (opaque, rgb565) {
                (false, _) => TRANSPARENT,
                (true, TRANSPARENT) => TRANSPARENT ^ 1,
                (true, c) => c,
            };
            value.to_le_bytes()
        })
        .collect();
    (info.width, data)
}
