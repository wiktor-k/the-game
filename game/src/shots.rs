//! Pictures of the game's screens, for looking at: `(shot name)` in a
//! script's test, and the start screen here. Saved only when asked for,
//! `just shots`: PNGs in the folder `SHOTS_DIR` names.

use std::{fs::File, io::BufWriter, path::Path, vec::Vec};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};

use crate::{Buttons, Game};

/// The console's screen, a square.
const SIDE: u32 = 240;
/// How many times bigger the picture is: the game's pixels are 2 of the
/// screen's already.
const ZOOM: usize = 2;

/// The screen's pixels, row after row.
#[derive(PartialEq)]
pub struct Screen(pub Vec<Rgb565>);

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        Size::new_equal(SIDE)
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Rgb565>>,
    {
        let area = self.bounding_box();
        for Pixel(at, color) in pixels {
            if area.contains(at) {
                self.0[(at.y as u32 * SIDE + at.x as u32) as usize] = color;
            }
        }
        Ok(())
    }
}

/// The screen as the console shows it now.
pub fn drawn(game: &mut Game) -> Screen {
    let mut screen = Screen(std::vec![Rgb565::BLACK; (SIDE * SIDE) as usize]);
    game.fit(screen.size());
    game.draw(&mut screen).unwrap();
    screen
}

/// Saves the screen as the console would show it, if pictures are asked
/// for.
pub fn shot(game: &mut Game, name: &str) {
    let Some(dir) = std::env::var_os("SHOTS_DIR") else {
        return;
    };
    let screen = drawn(game);
    let mut rgb = Vec::new();
    for row in screen.0.chunks(SIDE as usize) {
        for _ in 0..ZOOM {
            for &color in row {
                // 5 or 6 bits a channel to 8.
                let (r, g, b) = (color.r() << 3, color.g() << 2, color.b() << 3);
                rgb.extend([r | r >> 5, g | g >> 6, b | b >> 5].repeat(ZOOM));
            }
        }
    }
    let file = File::create(Path::new(&dir).join(name).with_extension("png")).unwrap();
    let side = SIDE * ZOOM as u32;
    let mut png = png::Encoder::new(BufWriter::new(file), side, side);
    png.set_color(png::ColorType::Rgb);
    let mut png = png.write_header().unwrap();
    png.write_image_data(&rgb).unwrap();
}

/// The start screen, its cube turning, and its menu.
#[test]
fn title_shot() {
    let mut game = Game::boot([&[]; crate::SLOTS]);
    for _ in 0..240 {
        game.update(Buttons::default());
    }
    shot(&mut game, "title");
}
