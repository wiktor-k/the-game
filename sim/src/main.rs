//! Desktop simulator. Usage: `cargo run [-- WIDTHxHEIGHT]`, default 240x240
//! (Waveshare Pico-LCD-1.3).
//!
//! Keys: arrows = joystick, Space = joystick press (cycles pixel scale),
//! Z/X/A/S = buttons A/B/X/Y, Enter = X (menu), Esc = quit.

use std::time::{Duration, Instant};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window, sdl2::Keycode,
};
use game::{Buttons, Game, TICKS_PER_SECOND};

fn main() {
    let size = std::env::args()
        .nth(1)
        .map(|arg| parse_size(&arg).expect("expected screen size like 320x240"))
        .unwrap_or(Size::new(240, 240));

    let mut display = SimulatorDisplay::<Rgb565>::new(size);
    let settings = OutputSettingsBuilder::new().scale(2).build();
    let mut window = Window::new("the-game", &settings);
    window.set_max_fps(60);

    let mut game = Game::new();
    let mut buttons = Buttons::default();
    let tick = Duration::from_secs(1) / TICKS_PER_SECOND;
    let mut next_tick = Instant::now();

    loop {
        while next_tick <= Instant::now() {
            game.update(buttons);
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
