//! Desktop simulator. Usage: `cargo run [-- WIDTHxHEIGHT]`, default 240x240
//! (Waveshare Pico-LCD-1.3); 128x128 is the Raspberry Pi's OLED (`pi/`).
//!
//! Keys: arrows = joystick, Space = joystick press (cycles pixel scale),
//! Z/X/A/S = buttons A/B/X/Y, Enter = X (menu), Esc = quit.
//!
//! A game controller (Xbox and others SDL knows): d-pad or left stick =
//! joystick, stick press = joystick press, A/B/X/Y = A/B/X/Y, Start = X.
//!
//! Saves go to `~/.starcube/save1.bin` … `save3.bin`.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window, sdl2::Keycode,
};
use game::{Buttons, Game, SLOTS, TICKS_PER_SECOND, audio::Mixer};
use sdl2::{
    GameControllerSubsystem,
    audio::{AudioCallback, AudioDevice, AudioSpecDesired},
    controller::{Axis, Button, GameController},
};

fn main() {
    let size = std::env::args()
        .nth(1)
        .map(|arg| parse_size(&arg).expect("expected screen size like 320x240"))
        .unwrap_or(Size::new(240, 240));

    let mut display = SimulatorDisplay::<Rgb565>::new(size);
    let settings = OutputSettingsBuilder::new().scale(2).build();
    let mut window = Window::new("StarCube", &settings);
    window.set_max_fps(60);

    let mixer = Arc::new(Mutex::new(Mixer::new()));
    let _sound = start_sound(mixer.clone());

    let saves = saves_dir();
    let stored: [Vec<u8>; SLOTS] =
        std::array::from_fn(|slot| fs::read(save_file(&saves, slot)).unwrap_or_default());
    let mut game = Game::boot(stored.each_ref().map(Vec::as_slice));
    game.fit(size);
    let mut buttons = Buttons::default();
    let mut pad = Pad::new();
    let tick = Duration::from_secs(1) / TICKS_PER_SECOND;
    let mut next_tick = Instant::now();

    loop {
        let mut input = buttons;
        if let Some(pad) = &mut pad {
            pad.read(&mut input);
        }
        while next_tick <= Instant::now() {
            game.update(input);
            if let Some((slot, bytes)) = game.take_save() {
                store(&saves, slot, &bytes);
            }
            let mut mixer = mixer.lock().unwrap();
            for event in game.take_audio() {
                mixer.handle(event);
            }
            for trap in game.take_traps() {
                eprintln!("trap: {trap}");
            }
            for log in game.take_logs() {
                eprintln!("log: {log}");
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

/// Hands SDL what the mixer makes, at the rate it asks for.
struct Sound {
    mixer: Arc<Mutex<Mixer>>,
    rate: u32,
}

impl AudioCallback for Sound {
    type Channel = i16;

    fn callback(&mut self, out: &mut [i16]) {
        self.mixer.lock().unwrap().render(out, self.rate);
    }
}

/// Plays what the mixer makes, through the simulator's own SDL; without a
/// sound device the game runs silent.
fn start_sound(mixer: Arc<Mutex<Mixer>>) -> Option<AudioDevice<Sound>> {
    let desired = AudioSpecDesired {
        freq: Some(44_100),
        channels: Some(1),
        samples: Some(1024),
    };
    let device = sdl2::init().and_then(|sdl| sdl.audio()).and_then(|audio| {
        audio.open_playback(None, &desired, |spec| Sound {
            mixer,
            rate: spec.freq as u32,
        })
    });
    let device = device.inspect_err(|e| eprintln!("no sound: {e}")).ok()?;
    device.resume();
    Some(device)
}

fn set_key(buttons: &mut Buttons, key: Keycode, pressed: bool) {
    let button = match key {
        Keycode::Up | Keycode::I => &mut buttons.up,
        Keycode::Down | Keycode::K => &mut buttons.down,
        Keycode::Left | Keycode::J => &mut buttons.left,
        Keycode::Right | Keycode::L => &mut buttons.right,
        Keycode::Space => &mut buttons.center,
        Keycode::Z => &mut buttons.a,
        Keycode::X => &mut buttons.b,
        Keycode::A | Keycode::Return => &mut buttons.x,
        Keycode::S => &mut buttons.y,
        _ => return,
    };
    *button = pressed;
}

/// `~/.starcube`, where saves go: moved there from `~/.the-game`, as the
/// game was called, the first time.
fn saves_dir() -> PathBuf {
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    let home = home.map(PathBuf::from).unwrap_or_default();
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

/// The first game controller plugged in. SDL updates its state while the
/// window reads its events.
struct Pad {
    subsystem: GameControllerSubsystem,
    controller: Option<GameController>,
}

impl Pad {
    fn new() -> Option<Self> {
        let subsystem = sdl2::init().and_then(|sdl| sdl.game_controller());
        let subsystem = subsystem
            .inspect_err(|e| eprintln!("no game controllers: {e}"))
            .ok()?;
        Some(Self {
            subsystem,
            controller: None,
        })
    }

    /// Adds what's held on the controller to `buttons`.
    fn read(&mut self, buttons: &mut Buttons) {
        // Plugged in, or a new one after the old one was pulled out.
        let attached = self
            .controller
            .as_ref()
            .is_some_and(GameController::attached);
        if !attached {
            let count = self.subsystem.num_joysticks().unwrap_or(0);
            self.controller = (0..count)
                .filter(|&i| self.subsystem.is_game_controller(i))
                .find_map(|i| self.subsystem.open(i).ok());
        }
        let Some(pad) = &self.controller else {
            return;
        };
        // Past half way counts as pushed.
        const TILT: i16 = 16_384;
        let (x, y) = (pad.axis(Axis::LeftX), pad.axis(Axis::LeftY));
        buttons.up |= pad.button(Button::DPadUp) || y < -TILT;
        buttons.down |= pad.button(Button::DPadDown) || y > TILT;
        buttons.left |= pad.button(Button::DPadLeft) || x < -TILT;
        buttons.right |= pad.button(Button::DPadRight) || x > TILT;
        buttons.center |= pad.button(Button::LeftStick);
        buttons.a |= pad.button(Button::A);
        buttons.b |= pad.button(Button::B);
        buttons.x |= pad.button(Button::X) || pad.button(Button::Start);
        buttons.y |= pad.button(Button::Y);
    }
}

fn parse_size(s: &str) -> Option<Size> {
    let (w, h) = s.split_once('x')?;
    Some(Size::new(w.parse().ok()?, h.parse().ok()?))
}
