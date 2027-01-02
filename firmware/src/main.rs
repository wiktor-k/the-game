//! Firmware for an RP2350 board in the Pico 2's shape, with 16 MiB of flash
//! (4 MiB with the `flash-4m` feature), and the Waveshare Pico-LCD-1.3
//! (240×240 ST7789 display, joystick and four buttons).
//!
//! Pin assignment: <https://www.waveshare.com/wiki/Pico-LCD-1.3>. Sound goes
//! to a MAX98357A I2S amplifier on GP26 (DIN), GP27 (BCLK) and GP28 (LRC),
//! mixed on core 1 so that drawing never starves it. Saves go in the last
//! sectors of the flash, one each; `memory.x` keeps the program out.

#![no_std]
#![no_main]

use embassy_executor::Spawner;
use embassy_rp::{
    Peri, bind_interrupts, dma,
    executor::Executor,
    flash::{Blocking, ERASE_SIZE, Flash},
    gpio::{Input, Level, Output, Pin, Pull},
    multicore::{Stack, spawn_core1},
    peripherals::{DMA_CH0, PIN_26, PIN_27, PIN_28, PIO0},
    pio::{self, Pio},
    pio_programs::i2s::{PioI2sOut, PioI2sOutProgram},
    spi::{self, Spi},
};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, channel::Channel};
use embassy_time::{Delay, Duration, Instant, Timer};
use embedded_graphics::{
    framebuffer::{Framebuffer, buffer_size},
    pixelcolor::{
        Rgb565,
        raw::{BigEndian, RawU16},
    },
};
use embedded_hal_bus::spi::ExclusiveDevice;
use game::{
    Buttons, Game, SAVE_SIZE, SLOTS, TICKS_PER_SECOND,
    audio::{AudioEvent, Mixer, SAMPLE_RATE},
};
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

/// Samples per I2S transfer: 32 ms at 16 kHz.
const AUDIO_BUFFER: usize = 512;

/// The flash, and where the save slots start: a sector each at the end, and
/// before those another each, for a save longer than that.
#[cfg(not(feature = "flash-4m"))]
const FLASH_SIZE: usize = 16 * 1024 * 1024;
#[cfg(feature = "flash-4m")]
const FLASH_SIZE: usize = 4 * 1024 * 1024;
const SAVES: usize = FLASH_SIZE - SLOTS * ERASE_SIZE;
const SECTORS: usize = SAVE_SIZE.div_ceil(ERASE_SIZE);

bind_interrupts!(struct Irqs {
    PIO0_IRQ_0 => pio::InterruptHandler<PIO0>;
    DMA_IRQ_0 => dma::InterruptHandler<DMA_CH0>;
});

/// Sound events from the game on core 0 to the mixer on core 1.
static AUDIO: Channel<CriticalSectionRawMutex, AudioEvent, 16> = Channel::new();

type Fb =
    Framebuffer<Rgb565, RawU16, BigEndian, WIDTH, HEIGHT, { buffer_size::<Rgb565>(WIDTH, HEIGHT) }>;

#[unsafe(link_section = ".bi_entries")]
#[used]
pub static PICOTOOL_ENTRIES: [embassy_rp::binary_info::EntryAddr; 3] = [
    embassy_rp::binary_info::rp_program_name!(c"StarCube"),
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
            repeat: false,
        }
    }
}

#[embassy_executor::main(
    executor = "embassy_rp::executor::Executor",
    entry = "cortex_m_rt::entry"
)]
async fn main(_spawner: Spawner) {
    let p = embassy_rp::init(Default::default());

    static mut CORE1_STACK: Stack<8192> = Stack::new();
    static CORE1_EXECUTOR: StaticCell<Executor> = StaticCell::new();
    let (pio, dma, din, bclk, lrc) = (p.PIO0, p.DMA_CH0, p.PIN_26, p.PIN_27, p.PIN_28);
    // SAFETY: the only reference to the stack, handed to core 1 once.
    let stack = unsafe { &mut *core::ptr::addr_of_mut!(CORE1_STACK) };
    spawn_core1(p.CORE1, stack, move || {
        CORE1_EXECUTOR
            .init(Executor::new())
            .run(|spawner| spawner.spawn(sound(pio, dma, din, bclk, lrc).unwrap()))
    });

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

    // Flash work pauses core 1 (sound) for a moment; only when saving.
    let mut flash = Flash::<_, Blocking, FLASH_SIZE>::new_blocking(p.FLASH);
    let sector =
        |slot: usize, part: usize| (SAVES + slot * ERASE_SIZE - part * SLOTS * ERASE_SIZE) as u32;
    let mut game = {
        let mut stored = [[0; SAVE_SIZE]; SLOTS];
        for (slot, bytes) in stored.iter_mut().enumerate() {
            for (part, bytes) in bytes.chunks_mut(ERASE_SIZE).enumerate() {
                let _ = flash.blocking_read(sector(slot, part), bytes);
            }
        }
        Game::boot(stored.each_ref().map(|bytes| bytes.as_slice()))
    };
    let tick = Duration::from_hz(TICKS_PER_SECOND.into());
    let mut next_tick = Instant::now();
    loop {
        // Logic runs at a fixed rate, frames are drawn as fast as the display allows.
        while next_tick <= Instant::now() {
            game.update(pad.read());
            for event in game.take_audio() {
                let _ = AUDIO.try_send(event);
            }
            if let Some((slot, bytes)) = game.take_save() {
                // Erased even if there's nothing to write: an emptied slot.
                for part in 0..bytes.len().div_ceil(ERASE_SIZE).clamp(1, SECTORS) {
                    let at = sector(slot, part);
                    let _ = flash.blocking_erase(at, at + ERASE_SIZE as u32);
                    if let Some(bytes) = bytes.chunks(ERASE_SIZE).nth(part) {
                        let _ = flash.blocking_write(at, bytes);
                    }
                }
            }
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

/// Mixes music and sound effects and streams them to the amplifier, one
/// buffer playing while the next is mixed.
#[embassy_executor::task]
async fn sound(
    pio: Peri<'static, PIO0>,
    dma: Peri<'static, DMA_CH0>,
    din: Peri<'static, PIN_26>,
    bclk: Peri<'static, PIN_27>,
    lrc: Peri<'static, PIN_28>,
) {
    let Pio {
        mut common, sm0, ..
    } = Pio::new(pio, Irqs);
    let program = PioI2sOutProgram::new(&mut common);
    let mut i2s = PioI2sOut::new(
        &mut common,
        sm0,
        dma,
        Irqs,
        din,
        bclk,
        lrc,
        SAMPLE_RATE,
        16,
        &program,
    );
    i2s.start();

    let mut mixer = Mixer::new();
    let mut mono = [0i16; AUDIO_BUFFER];
    let mut buffers = [[0u32; AUDIO_BUFFER]; 2];
    let [front, back] = &mut buffers;
    let (mut front, mut back) = (front, back);
    loop {
        let transfer = i2s.write(&front[..]);
        while let Ok(event) = AUDIO.try_receive() {
            mixer.handle(event);
        }
        mixer.render(&mut mono, SAMPLE_RATE);
        for (word, &sample) in back.iter_mut().zip(&mono) {
            // Left in the high half, right in the low: the same on both.
            let sample = u32::from(sample as u16);
            *word = sample << 16 | sample;
        }
        transfer.await;
        core::mem::swap(&mut front, &mut back);
    }
}
