//! The game on a Raspberry Pi (made for a Pi 400) with a Waveshare 1.5"
//! RGB OLED: an SSD1351, 128×128, on SPI. The game shows at 1×, as much of
//! the world as the console's 240×240 screen at 2×. See `README.md` for
//! the wiring.
//!
//! Keys, as in the simulator: arrows = joystick, Space = joystick press,
//! Z/X/A/S = buttons A/B/X/Y, Enter = X (menu), Esc = quit. No sound yet.
//!
//! Saves go to `~/.starcube/save1.bin` … `save3.bin`, like the simulator's.

use std::{
    error::Error,
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use evdev::{Device, KeyCode};
use game::{Buttons, Game, SLOTS, TICKS_PER_SECOND};
use rppal::{
    gpio::{Gpio, OutputPin},
    spi::{Bus, Mode, SlaveSelect, Spi},
};

/// The panel, in pixels.
const SIZE: u32 = 128;
/// BCM GPIO numbers of the panel's DC and RST, as in Waveshare's demos.
const DC: u8 = 25;
const RST: u8 = 27;
/// The SSD1351 takes up to 20 MHz.
const SPI_HZ: u32 = 16_000_000;
/// Most bytes spidev takes in one write, by default.
const SPI_CHUNK: usize = 4096;
/// Remap and colour depth: 65k colours, rows split odd and even, scanned
/// bottom up. If red and blue come out swapped, flip bit 2 (0x70).
const REMAP: u8 = 0x74;

fn main() -> Result<(), Box<dyn Error>> {
    let mut oled = Oled::new()?;
    let mut keyboard = keyboard()?;
    // Keys go to the game only, not to the terminal it runs in.
    keyboard.grab()?;

    let saves = saves_dir();
    let stored: [Vec<u8>; SLOTS] =
        std::array::from_fn(|slot| fs::read(save_file(&saves, slot)).unwrap_or_default());
    let mut game = Game::boot(stored.each_ref().map(Vec::as_slice));
    game.fit(Size::new(SIZE, SIZE));
    let mut frame = Frame::new();

    let tick = Duration::from_secs(1) / TICKS_PER_SECOND;
    let mut next_tick = Instant::now();
    loop {
        let keys = keyboard.get_key_state()?;
        if keys.contains(KeyCode::KEY_ESC) {
            return Ok(());
        }
        let held = |key| keys.contains(key);
        let input = Buttons {
            up: held(KeyCode::KEY_UP),
            down: held(KeyCode::KEY_DOWN),
            left: held(KeyCode::KEY_LEFT),
            right: held(KeyCode::KEY_RIGHT),
            center: held(KeyCode::KEY_SPACE),
            a: held(KeyCode::KEY_Z),
            b: held(KeyCode::KEY_X),
            x: held(KeyCode::KEY_A) || held(KeyCode::KEY_ENTER),
            y: held(KeyCode::KEY_S),
            repeat: false,
        };
        while next_tick <= Instant::now() {
            game.update(input);
            if let Some((slot, bytes)) = game.take_save() {
                store(&saves, slot, &bytes);
            }
            // No sound yet: the events are dropped.
            let _ = game.take_audio();
            for trap in game.take_traps() {
                eprintln!("trap: {trap}");
            }
            for log in game.take_logs() {
                eprintln!("log: {log}");
            }
            next_tick += tick;
        }
        game.draw(&mut frame)?;
        oled.show(&frame)?;
        thread::sleep(next_tick.saturating_duration_since(Instant::now()));
    }
}

/// The first keyboard with arrows and letters, like the Pi 400's own.
fn keyboard() -> Result<Device, Box<dyn Error>> {
    let keyboard = evdev::enumerate().map(|(_, device)| device).find(|device| {
        device
            .supported_keys()
            .is_some_and(|keys| keys.contains(KeyCode::KEY_UP) && keys.contains(KeyCode::KEY_Z))
    });
    Ok(keyboard.ok_or("no keyboard in /dev/input (is the user in the input group?)")?)
}

/// What's on the panel, its bytes as the SSD1351 takes them: big-endian
/// RGB565, row by row.
struct Frame {
    bytes: Vec<u8>,
}

impl Frame {
    fn new() -> Self {
        Self {
            bytes: vec![0; (SIZE * SIZE * 2) as usize],
        }
    }
}

impl OriginDimensions for Frame {
    fn size(&self) -> Size {
        Size::new(SIZE, SIZE)
    }
}

impl DrawTarget for Frame {
    type Color = Rgb565;
    type Error = core::convert::Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(at, color) in pixels {
            if (0..SIZE as i32).contains(&at.x) && (0..SIZE as i32).contains(&at.y) {
                let i = (at.y as usize * SIZE as usize + at.x as usize) * 2;
                self.bytes[i..i + 2].copy_from_slice(&color.into_storage().to_be_bytes());
            }
        }
        Ok(())
    }
}

/// The SSD1351: commands with DC low, their arguments and pixels with DC
/// high.
struct Oled {
    spi: Spi,
    dc: OutputPin,
}

impl Oled {
    fn new() -> Result<Self, Box<dyn Error>> {
        let gpio = Gpio::new()?;
        let spi = Spi::new(Bus::Spi0, SlaveSelect::Ss0, SPI_HZ, Mode::Mode0)?;
        let mut oled = Self {
            spi,
            dc: gpio.get(DC)?.into_output_low(),
        };
        // A reset, then the setup from Waveshare's demo.
        let mut rst = gpio.get(RST)?.into_output_high();
        thread::sleep(Duration::from_millis(100));
        rst.set_low();
        thread::sleep(Duration::from_millis(100));
        rst.set_high();
        thread::sleep(Duration::from_millis(100));
        // Keep RST high after `rst` is dropped.
        rst.set_reset_on_drop(false);
        for (command, args) in [
            (0xFD, &[0x12][..]), // unlock the commands
            (0xFD, &[0xB1]),     // …all of them
            (0xAE, &[]),         // display off
            (0xB3, &[0xF1]),     // clock
            (0xCA, &[0x7F]),     // 128 rows
            (0xA0, &[REMAP]),
            (0x15, &[0x00, 0x7F]),       // columns
            (0x75, &[0x00, 0x7F]),       // rows
            (0xA1, &[0x00]),             // start line
            (0xA2, &[0x00]),             // offset
            (0xB5, &[0x00]),             // GPIO off
            (0xAB, &[0x01]),             // internal regulator
            (0xB1, &[0x32]),             // phase lengths
            (0xBE, &[0x05]),             // VCOMH
            (0xA6, &[]),                 // normal, not inverted
            (0xC1, &[0xC8, 0x80, 0xC8]), // contrast of each colour
            (0xC7, &[0x0F]),             // master contrast
            (0xB4, &[0xA0, 0xB5, 0x55]), // VSL
            (0xB6, &[0x01]),             // second precharge
            (0xAF, &[]),                 // display on
        ] {
            oled.command(command, args)?;
        }
        Ok(oled)
    }

    fn command(&mut self, command: u8, args: &[u8]) -> Result<(), Box<dyn Error>> {
        self.dc.set_low();
        self.spi.write(&[command])?;
        self.dc.set_high();
        self.data(args)
    }

    fn data(&mut self, bytes: &[u8]) -> Result<(), Box<dyn Error>> {
        for chunk in bytes.chunks(SPI_CHUNK) {
            self.spi.write(chunk)?;
        }
        Ok(())
    }

    /// The whole frame, from the top left.
    fn show(&mut self, frame: &Frame) -> Result<(), Box<dyn Error>> {
        self.command(0x15, &[0x00, 0x7F])?;
        self.command(0x75, &[0x00, 0x7F])?;
        self.command(0x5C, &[])?; // write to RAM
        self.data(&frame.bytes)
    }
}

/// `~/.starcube`, where saves go: moved there from `~/.the-game`, as the
/// game was called, the first time.
fn saves_dir() -> PathBuf {
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    let (dir, old) = (home.join(".starcube"), home.join(".the-game"));
    if !dir.exists() && old.is_dir() {
        let _ = std::fs::rename(&old, &dir);
    }
    dir
}

fn save_file(dir: &Path, slot: usize) -> PathBuf {
    dir.join(format!("save{}.bin", slot + 1))
}

/// Writes a save, or deletes it if there are no bytes.
fn store(dir: &Path, slot: usize, bytes: &[u8]) {
    let file = save_file(dir, slot);
    let done = if bytes.is_empty() {
        fs::remove_file(&file)
    } else {
        fs::create_dir_all(dir).and_then(|()| fs::write(&file, bytes))
    };
    if let Err(e) = done {
        eprintln!("{}: {e}", file.display());
    }
}
