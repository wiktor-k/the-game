//! Pictures from the asset files, as RGB565 with a colour key: for the game's
//! build script, which bakes them in, and the editor.

use std::{
    format,
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
    string::String,
    vec,
    vec::Vec,
};

use defs::TRANSPARENT;

/// Our own pictures and sounds, drawn or changed for the game, at the
/// same paths as in the pack: found first.
pub const OWN: &str = "assets/starcube";
/// The Ninja Adventure asset pack, as it comes.
pub const PACK: &str = "assets/ninja-adventure";
/// Where items' icons are, and a coin; paths here are in the assets, see
/// [`asset`].
pub const ITEM_ICONS: &str = "Items";
pub const GOLD: &str = "Items/Treasure/GoldCoin.png";
/// Keys, in text and on a keypad, `(code …)`: those of `defs::BUTTONS`, in
/// its order, and an empty one.
pub const KEY_ICONS: [(&str, &str); 9] = [
    ("KEY_DOWN", "Ui/Input/Keyboard/KeyDown.png"),
    ("KEY_LEFT", "Ui/Input/Keyboard/KeyLeft.png"),
    ("KEY_RIGHT", "Ui/Input/Keyboard/KeyRight.png"),
    ("KEY_UP", "Ui/Input/Keyboard/KeyUp.png"),
    ("KEY_A", "Ui/Input/Keyboard/KeyA.png"),
    ("KEY_B", "Ui/Input/Keyboard/KeyB.png"),
    ("KEY_X", "Ui/Input/Keyboard/KeyX.png"),
    ("KEY_Y", "Ui/Input/Keyboard/KeyY.png"),
    ("KEY_EMPTY", "Ui/Input/Keyboard/KeyEmpty.png"),
];
/// The runes scrolls are written in, by `defs::Rune`'s number, each so wide
/// and high.
pub const SIGNS: &str = "Ui/Runes.png";
pub const SIGN_SIDE: u32 = 14;
/// A colour in the screen's pixels.
pub const fn rgb565(r: u8, g: u8, b: u8) -> u16 {
    ((r as u16) >> 3) << 11 | ((g as u16) >> 2) << 5 | (b as u16) >> 3
}

/// A picture's pixels, RGB565, row by row; [`TRANSPARENT`] where there's
/// nothing.
#[derive(Clone)]
pub struct Image {
    pub width: u32,
    pub pixels: Vec<u16>,
}

/// The PNG at `path`.
pub fn decode(path: &Path) -> Result<Image, String> {
    let wrong = |e: &dyn std::fmt::Display| format!("{}: {e}", path.display());
    let file = File::open(path).map_err(|e| wrong(&e))?;
    let mut decoder = png::Decoder::new(BufReader::new(file));
    decoder.set_transformations(png::Transformations::normalize_to_color8());
    let mut reader = decoder.read_info().map_err(|e| wrong(&e))?;
    let mut buf = vec![0; reader.output_buffer_size().ok_or(wrong(&"too big"))?];
    let info = reader.next_frame(&mut buf).map_err(|e| wrong(&e))?;
    let channels = match info.color_type {
        png::ColorType::Rgba => 4,
        png::ColorType::Rgb => 3,
        other => return Err(wrong(&format!("unsupported color type {other:?}"))),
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
    Ok(Image {
        width: info.width,
        pixels,
    })
}

/// `path` in the assets of the game in the folder `game`: ours if we have it,
/// else the pack's.
pub fn asset(game: &Path, path: impl AsRef<Path>) -> PathBuf {
    let own = game.join(OWN).join(&path);
    if own.exists() {
        own
    } else {
        game.join(PACK).join(path)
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

/// The squares `image` is made of, `side` wide and high, row by row.
pub fn cut(image: &Image, side: u32) -> Vec<Image> {
    let (width, height) = (image.width, image.pixels.len() as u32 / image.width);
    let corners = (0..height / side).flat_map(|y| (0..width / side).map(move |x| (x, y)));
    let square = |(left, top): (u32, u32)| {
        let rows = (0..side).map(move |y| ((top * side + y) * width + left * side) as usize);
        rows.flat_map(|at| &image.pixels[at..at + side as usize])
    };
    corners
        .map(|corner| Image {
            width: side,
            pixels: square(corner).copied().collect(),
        })
        .collect()
}

/// The icon of some runes in one piece, by their rows and columns in it and their
/// pictures as [`cut`] out of [`SIGNS`]: a block of each one's colour with a dot on
/// it, small enough for a list.
pub fn piece(runes: &[(usize, usize, &Image)]) -> Image {
    const WIDE: usize = 5;
    const HEIGHT: usize = 12;
    let most = |of: fn(&(usize, usize, &Image)) -> usize| runes.iter().map(of).max().unwrap_or(0);
    let (rows, width) = (most(|r| r.0) + 1, (most(|r| r.1) + 1) * WIDE + 2);
    let from = |row: usize| 1 + row * (HEIGHT - 2) / rows;
    let mut pixels = vec![TRANSPARENT; width * HEIGHT];
    for &(row, column, rune) in runes {
        // By the edge, under the sign.
        let color = rune.pixels[(rune.width * (SIGN_SIDE - 3) + 2) as usize];
        let left = 1 + column * WIDE;
        for y in from(row)..from(row + 1) {
            pixels[y * width + left..][..WIDE].fill(color);
        }
        let middle = (from(row) + from(row + 1) - 1) / 2;
        pixels[middle * width + left + WIDE / 2] = rgb565(255, 255, 255);
    }
    // An edge round it all, its corners left out.
    let filled = pixels.clone();
    let edge = runes[0].2.pixels[1];
    for (n, pixel) in pixels.iter_mut().enumerate() {
        let (x, y) = (n % width, n / width);
        let beside = [
            (x > 0).then(|| n - 1),
            (x + 1 < width).then(|| n + 1),
            (y > 0).then(|| n - width),
            (y + 1 < HEIGHT).then(|| n + width),
        ];
        let mut beside = beside.into_iter().flatten();
        if *pixel == TRANSPARENT && beside.any(|n| filled[n] != TRANSPARENT) {
            *pixel = edge;
        }
    }
    Image {
        width: width as u32,
        pixels,
    }
}

/// `image` cut down to what's drawn in it, if anything is.
pub fn trimmed(image: &Image) -> Option<Image> {
    let (width, height) = (image.width, image.pixels.len() as u32 / image.width);
    let drawn = |x: u32, y: u32| image.pixels[(y * width + x) as usize] != TRANSPARENT;
    let xs: Vec<u32> = (0..width)
        .filter(|&x| (0..height).any(|y| drawn(x, y)))
        .collect();
    let ys: Vec<u32> = (0..height)
        .filter(|&y| (0..width).any(|x| drawn(x, y)))
        .collect();
    let (left, right) = (*xs.first()?, *xs.last()?);
    let (top, bottom) = (*ys.first()?, *ys.last()?);
    let pixels = (top..=bottom)
        .flat_map(|y| (left..=right).map(move |x| image.pixels[(y * width + x) as usize]))
        .collect();
    Some(Image {
        width: right - left + 1,
        pixels,
    })
}

/// A face out of the plain square it's on, edged in the square's colour. The
/// outline of it is that colour too: what's in the face but a pixel's width
/// from outside stays closed.
pub fn cut_out(image: &Image) -> Image {
    let (width, height) = (
        image.width as i32,
        image.pixels.len() as i32 / image.width as i32,
    );
    let ground = image.pixels[0];
    let inside = |x: i32, y: i32| (0..width).contains(&x) && (0..height).contains(&y);
    let at = |x: i32, y: i32| (y * width + x) as usize;
    const BESIDE: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
    // All that's the ground's colour, from the edges in.
    let mut out = vec![false; image.pixels.len()];
    let edges = (0..width).flat_map(|x| [(x, 0), (x, height - 1)]);
    let mut next: Vec<(i32, i32)> = (edges)
        .chain((0..height).flat_map(|y| [(0, y), (width - 1, y)]))
        .collect();
    while let Some((x, y)) = next.pop() {
        if inside(x, y) && !out[at(x, y)] && image.pixels[at(x, y)] == ground {
            out[at(x, y)] = true;
            next.extend(BESIDE.map(|(dx, dy)| (x + dx, y + dy)));
        }
    }
    // Only where it's two wide, and not the edge.
    let is_out = |x: i32, y: i32| !inside(x, y) || out[at(x, y)];
    let wide = |x: i32, y: i32| {
        (-1..=0).any(|l| {
            (-1..=0).any(|t| (0..2).all(|dx| (0..2).all(|dy| is_out(x + l + dx, y + t + dy))))
        })
    };
    let pixels = (0..height)
        .flat_map(|y| (0..width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let clear = wide(x, y) && BESIDE.iter().all(|(dx, dy)| is_out(x + dx, y + dy));
            match out[at(x, y)] && clear {
                true => TRANSPARENT,
                false => image.pixels[at(x, y)],
            }
        })
        .collect();
    Image {
        width: image.width,
        pixels,
    }
}

/// Pixels as a [`Sheet`](crate::Sheet) has them.
pub fn to_bytes(pixels: &[u16]) -> Vec<u8> {
    pixels.iter().flat_map(|p| p.to_le_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Squares side by side and below one another, row by row.
    #[test]
    fn a_sheet_is_cut_up() {
        let pixels = vec![1, 1, 2, 2, 1, 1, 2, 2, 3, 3, 4, 4, 3, 3, 4, 4];
        let squares = cut(&Image { width: 4, pixels }, 2);
        let squares: Vec<Vec<u16>> = squares.into_iter().map(|s| s.pixels).collect();
        assert_eq!(squares, [[1; 4], [2; 4], [3; 4], [4; 4]]);
    }

    /// The square's gone but for an edge round the face; a crack in the
    /// face's own outline, a pixel wide, lets nothing out.
    #[test]
    fn a_face_is_cut_out() {
        let rows = [
            "..........",
            "..........",
            "...#.##...",
            "..##.##...",
            "..######..",
            "..######..",
            "..######..",
            "..........",
        ];
        let pixels = (rows.iter())
            .flat_map(|row| row.bytes().map(|b| u16::from(b == b'#')))
            .collect();
        let cut = cut_out(&Image { width: 10, pixels });
        let shown: Vec<String> = (cut.pixels.chunks(10))
            .map(|row| {
                let letter = |&c: &u16| match c {
                    TRANSPARENT => ' ',
                    0 => '.',
                    _ => '#',
                };
                row.iter().map(letter).collect()
            })
            .collect();
        assert_eq!(
            shown,
            [
                "          ",
                "   . ..   ",
                "  .#.##.  ",
                " .##.##.  ",
                " .######. ",
                " .######. ",
                " .######. ",
                "  ......  ",
            ]
        );
    }
}
