//! Desktop simulator. Usage: `cargo run [-- WIDTHxHEIGHT]`, default 240x240
//! (Waveshare Pico-LCD-1.3).
//!
//! Keys: arrows = joystick, Space = joystick press (cycles pixel scale),
//! Z/X/A/S = buttons A/B/X/Y, Enter = X (menu), Esc = quit.

use std::{
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window, sdl2::Keycode,
};
use game::{Buttons, Game, TICKS_PER_SECOND, audio::Mixer};
use tinyaudio::{OutputDevice, OutputDeviceParameters, run_output_device};

fn main() {
    let size = std::env::args()
        .nth(1)
        .map(|arg| parse_size(&arg).expect("expected screen size like 320x240"))
        .unwrap_or(Size::new(240, 240));

    let mut display = SimulatorDisplay::<Rgb565>::new(size);
    let settings = OutputSettingsBuilder::new().scale(2).build();
    let mut window = Window::new("the-game", &settings);
    window.set_max_fps(60);

    let mixer = Arc::new(Mutex::new(Mixer::new()));
    let _sound = start_sound(mixer.clone());

    let mut game = Game::new();
    let mut buttons = Buttons::default();
    let tick = Duration::from_secs(1) / TICKS_PER_SECOND;
    let mut next_tick = Instant::now();

    loop {
        while next_tick <= Instant::now() {
            game.update(buttons);
            let mut mixer = mixer.lock().unwrap();
            for event in game.take_audio() {
                mixer.handle(event);
            }
            next_tick += tick;
        }
        game.draw(&mut display).unwrap();
        window.update(&display);

        for event in window.events() {
            match event {
                SimulatorEvent::Quit => return,
                SimulatorEvent::KeyDown {
                    keycode: Keycode::Escape,
                    ..
                } => return,
                SimulatorEvent::KeyDown { keycode, .. } => set_key(&mut buttons, keycode, true),
                SimulatorEvent::KeyUp { keycode, .. } => set_key(&mut buttons, keycode, false),
                _ => {}
            }
        }
    }
}

/// Plays what the mixer makes; without a sound device the game runs silent.
fn start_sound(mixer: Arc<Mutex<Mixer>>) -> Option<OutputDevice> {
    let params = OutputDeviceParameters {
        sample_rate: 44_100,
        channels_count: 2,
        channel_sample_count: 1024,
    };
    let mut samples = Vec::new();
    let device = run_output_device(params, move |data| {
        samples.resize(data.len() / 2, 0);
        mixer
            .lock()
            .unwrap()
            .render(&mut samples, params.sample_rate as u32);
        for (frame, &s) in data.chunks_exact_mut(2).zip(&samples) {
            frame.fill(f32::from(s) / 32768.0);
        }
    });
    device.inspect_err(|e| eprintln!("no sound: {e}")).ok()
}

fn set_key(buttons: &mut Buttons, key: Keycode, pressed: bool) {
    let button = match key {
        Keycode::Up => &mut buttons.up,
        Keycode::Down => &mut buttons.down,
        Keycode::Left => &mut buttons.left,
        Keycode::Right => &mut buttons.right,
        Keycode::Space => &mut buttons.center,
        Keycode::Z => &mut buttons.a,
        Keycode::X => &mut buttons.b,
        Keycode::A | Keycode::Return => &mut buttons.x,
        Keycode::S => &mut buttons.y,
        _ => return,
    };
    *button = pressed;
}

fn parse_size(s: &str) -> Option<Size> {
    let (w, h) = s.split_once('x')?;
    Some(Size::new(w.parse().ok()?, h.parse().ok()?))
}
