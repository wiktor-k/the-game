//! Firmware for Raspberry Pi Pico 2 (W) with the Waveshare Pico-LCD-1.3
//! (240×240 ST7789 display, joystick and four buttons).
//!
//! Pin assignment: <https://www.waveshare.com/wiki/Pico-LCD-1.3>

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::{
    Peri,
    gpio::{Input, Level, Output, Pin, Pull},
    spi::{self, Spi},
};
use embassy_time::{Delay, Duration, Instant, Timer};
use embedded_graphics::{
    framebuffer::{Framebuffer, buffer_size},
    pixelcolor::{
        Rgb565,
        raw::{BigEndian, RawU16},
    },
};
use embedded_hal_bus::spi::ExclusiveDevice;
use game::{Buttons, Game, TICKS_PER_SECOND};
use mipidsi::{
    interface::SpiInterface,
    models::ST7789,
    options::{ColorInversion, Orientation, Rotation},
};
use panic_halt as _;
use static_cell::StaticCell;

const WIDTH: usize = 240;
const HEIGHT: usize = 240;

/// RP2350 SPI clock is 150 MHz divided by an even number: 37.5 MHz is the
/// fastest rate within the ST7789 spec. 75 MHz is overclocking but often works.
const SPI_FREQ: u32 = 37_500_000;

type Fb =
    Framebuffer<Rgb565, RawU16, BigEndian, WIDTH, HEIGHT, { buffer_size::<Rgb565>(WIDTH, HEIGHT) }>;

#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [embassy_rp::binary_info::EntryAddr; 3] = [
    embassy_rp::binary_info::rp_program_name!(c"the-game"),
    embassy_rp::binary_info::rp_cargo_version!(),
    embassy_rp::binary_info::rp_program_build_attribute!(),
];

/// Joystick and buttons, all active low.
struct Pad {
    up: Input<'static>,
    down: Input<'static>,
    left: Input<'static>,
    right: Input<'static>,
    center: Input<'static>,
    a: Input<'static>,
    b: Input<'static>,
    x: Input<'static>,
    y: Input<'static>,
}

impl Pad {
    fn read(&self) -> Buttons {
        Buttons {
            up: self.up.is_low(),
            down: self.down.is_low(),
            left: self.left.is_low(),
            right: self.right.is_low(),
            center: self.center.is_low(),
            a: self.a.is_low(),
            b: self.b.is_low(),
            x: self.x.is_low(),
            y: self.y.is_low(),
        }
    }
}

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    let mut config = spi::Config::default();
    config.frequency = SPI_FREQ;
    let spi = Spi::new_blocking_txonly(p.SPI1, p.PIN_10, p.PIN_11, config);
    let spi = ExclusiveDevice::new_no_delay(spi, Output::new(p.PIN_9, Level::High)).unwrap();
    let dc = Output::new(p.PIN_8, Level::Low);
    let rst = Output::new(p.PIN_12, Level::Low);
    let _backlight = Output::new(p.PIN_13, Level::High);

    static SPI_BUFFER: StaticCell<[u8; 4096]> = StaticCell::new();
    let di = SpiInterface::new(spi, dc, SPI_BUFFER.init([0; 4096]));
    let mut display = mipidsi::Builder::new(ST7789, di)
        .display_size(WIDTH as u16, HEIGHT as u16)
        .invert_colors(ColorInversion::Inverted)
        // Landscape, like Waveshare's demo. Change if the picture is rotated.
        .orientation(Orientation::new().rotate(Rotation::Deg90))
        .reset_pin(rst)
        .init(&mut Delay)
        .unwrap();

    fn button(pin: Peri<'static, impl Pin>) -> Input<'static> {
        Input::new(pin, Pull::Up)
    }
    let pad = Pad {
        up: button(p.PIN_2),
        down: button(p.PIN_18),
        left: button(p.PIN_16),
        right: button(p.PIN_20),
        center: button(p.PIN_3),
        a: button(p.PIN_15),
        b: button(p.PIN_17),
        x: button(p.PIN_19),
        y: button(p.PIN_21),
    };

    static FRAMEBUFFER: StaticCell<Fb> = StaticCell::new();
    let fb = FRAMEBUFFER.init(Fb::new());

    let mut game = Game::new();
    let tick = Duration::from_hz(TICKS_PER_SECOND.into());
    let mut next_tick = Instant::now();
    loop {
        // Logic runs at a fixed rate, frames are drawn as fast as the display allows.
        while next_tick <= Instant::now() {
            game.update(pad.read());
            next_tick += tick;
        }
        game.draw(fb).unwrap();
        let pixels = fb
            .data()
            .chunks_exact(2)
            .map(|b| Rgb565::from(RawU16::new(u16::from_be_bytes([b[0], b[1]]))));
        display
            .set_pixels(0, 0, WIDTH as u16 - 1, HEIGHT as u16 - 1, pixels)
            .unwrap();
        Timer::at(next_tick).await;
    }
}
