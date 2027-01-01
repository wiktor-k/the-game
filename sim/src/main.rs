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
//!
//! `--record run.rec` records the game played, till the window's closed.
//! `--replay run.rec` plays it again at once, to its end or `--to` a moment
//! (`3:25`, `-0:10` from the end, or in ticks), and hands over from there;
//! recorded too, it goes on.
//! `--from save.bin` goes on from a save at once; saves made then aren't
//! kept.
//!
//! `--trace file.lisp` prints each line of the scripts as it runs, those
//! NPCs do by themselves, `(on start …)`, only in that file; P pauses and
//! goes on, N goes on to the next line. `--debug file.lisp` does it for an
//! editor instead, over the Debug Adapter Protocol on standard input and
//! output: `just debug`. With `--test name`, either goes on from where that
//! test of the file sets out (its first one without a name), or from where
//! it is by `--line n`: `just play`. None of it's in release builds.

#[cfg(debug_assertions)]
mod debug;
#[cfg(debug_assertions)]
mod follow;
mod watch;

use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use embedded_graphics::{pixelcolor::Rgb565, prelude::*};
use embedded_graphics_simulator::{
    OutputSettingsBuilder, SimulatorDisplay, SimulatorEvent, Window, sdl2::Keycode,
};
use game::{Buttons, Game, TICKS_PER_SECOND, audio::Mixer};
use replay::Recording;
use sdl2::{
    GameControllerSubsystem,
    audio::{AudioCallback, AudioDevice, AudioSpecDesired},
    controller::{Axis, Button, GameController},
};

#[cfg(not(debug_assertions))]
use dap as _;
#[cfg(debug_assertions)]
use {debug::Debugger, follow::Follow};

use watch::{Unwatched, Watch};

fn main() {
    let options = Options::parse();
    let saves = saves_dir();
    let mixer = Arc::new(Mutex::new(Mixer::new()));
    // The game replayed, or the start screen with the saves there are.
    let recording = match &options.replay {
        Some(file) => read_recording(file, options.to.as_deref()),
        None => {
            let stored = |slot| fs::read(save_file(&saves, slot)).unwrap_or_default();
            Recording::new(options.size, std::array::from_fn(stored))
        }
    };
    let mut game = match &options.from {
        Some(file) => resume(file, options.size),
        None => recording.play(|event| mixer.lock().unwrap().handle(event)),
    };
    let size = recording.size();
    let mut watch = options.watch(&mut game);
    let mut recorder = (options.record).map(|file| Recorder { file, recording });

    let mut display = SimulatorDisplay::<Rgb565>::new(size);
    let settings = OutputSettingsBuilder::new().scale(2).build();
    let mut window = Window::new("StarCube", &settings);
    window.set_max_fps(60);

    let _sound = start_sound(mixer.clone());

    let mut buttons = Buttons::default();
    let mut pad = Pad::new();
    let tick = Duration::from_secs(1) / TICKS_PER_SECOND;
    let mut next_tick = Instant::now();

    loop {
        watch.listen(&mut game);
        let mut input = buttons;
        if let Some(pad) = &mut pad {
            pad.read(&mut input);
        }
        while next_tick <= Instant::now() {
            if watch.holds(&game) {
                next_tick = Instant::now();
                break;
            }
            if let Some(recorder) = &mut recorder {
                recorder.recording.push(input);
            }
            game.update(input);
            if let Some((slot, bytes)) = game.take_save() {
                match &options.from {
                    Some(_) => eprintln!("not kept: only trying something out"),
                    None => store(&saves, slot, &bytes),
                }
            }
            let mut mixer = mixer.lock().unwrap();
            for event in game.take_audio() {
                mixer.handle(event);
            }
            for trap in game.take_traps() {
                watch.tell(&format!("trap: {trap}"));
            }
            for log in game.take_logs() {
                watch.tell(&format!("log: {log}"));
            }
            watch.show(&mut game);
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
                SimulatorEvent::KeyDown { keycode, .. } => {
                    watch.key(&mut game, keycode);
                    set_key(&mut buttons, keycode, true);
                }
                SimulatorEvent::KeyUp { keycode, .. } => set_key(&mut buttons, keycode, false),
                _ => {}
            }
        }
    }
}

/// What the command line asks for.
struct Options {
    size: Size,
    record: Option<PathBuf>,
    replay: Option<PathBuf>,
    /// How far to replay, see [`replay::moment`].
    to: Option<String>,
    /// A save to go on from.
    from: Option<PathBuf>,
    /// Follow the scripts in the terminal, or for an editor; with the
    /// routines in this file.
    trace: Option<String>,
    debug: Option<String>,
    /// The test of that file to go on from, and the line.
    test: Option<String>,
    line: Option<String>,
}

impl Options {
    fn parse() -> Self {
        let mut options = Options {
            size: Size::new(240, 240),
            record: None,
            replay: None,
            to: None,
            from: None,
            trace: None,
            debug: None,
            test: None,
            line: None,
        };
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            let mut value = || args.next().unwrap_or_else(|| panic!("{arg} what?"));
            match arg.as_str() {
                "--record" => options.record = Some(value().into()),
                "--replay" => options.replay = Some(value().into()),
                "--to" => options.to = Some(value()),
                "--from" => options.from = Some(value().into()),
                "--trace" => options.trace = Some(value()),
                "--debug" => options.debug = Some(value()),
                "--test" => options.test = Some(value()),
                "--line" => options.line = Some(value()),
                size => {
                    options.size = parse_size(size).expect("expected screen size like 320x240");
                }
            }
        }
        // A recording starts on the start screen, with the player's saves.
        assert!(
            options.from.is_none() || options.record.is_none() && options.replay.is_none(),
            "--from can't be recorded or replayed"
        );
        assert!(
            cfg!(debug_assertions) || options.trace.is_none() && options.debug.is_none(),
            "--trace and --debug are only in dev builds"
        );
        if let (Some(test), Some(file)) = (&options.test, options.followed()) {
            options.from = Some(set_scene(file, test, options.line.as_deref().unwrap_or("")));
        }
        options
    }

    /// The script whose lines are followed.
    fn followed(&self) -> Option<&String> {
        self.debug.as_ref().or(self.trace.as_ref())
    }

    /// Who's to watch the scripts of `game`.
    #[cfg(debug_assertions)]
    fn watch(&self, game: &mut Game) -> Box<dyn Watch> {
        let Some(file) = self.followed() else {
            return Box::new(Unwatched);
        };
        game.trace(file.replace('\\', "/").leak());
        if self.debug.is_some() {
            let output = Box::new(std::io::stdout());
            return Box::new(Debugger::new(std::io::stdin(), output));
        }
        println!("P pauses and goes on, N goes on to the next line");
        Box::<Follow>::default()
    }

    /// No one, in a release build.
    #[cfg(not(debug_assertions))]
    fn watch(&self, _: &mut Game) -> Box<dyn Watch> {
        Box::new(Unwatched)
    }
}

/// Has the game's tests play `test` of the script `file` up to where it
/// sets out, or up to `line`, and save there: the save. Cargo's run from
/// here, with no shell in between, so it works the same on Windows.
fn set_scene(file: &str, test: &str, line: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let save = root.join("target/scene.bin");
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let done = Command::new(cargo)
        .args(["test", "-q", "-p", "game", "scripted::scene"])
        .args(["--", "--ignored", "--nocapture"])
        .env("SCRIPT_TEST_FILE", file)
        .env("SCRIPT_TEST_NAME", test)
        .env("PLAY_LINE", line)
        .env("PLAY_SAVE", &save)
        .current_dir(&root)
        // The editor's debugger talks over both: this isn't for it.
        .stdin(Stdio::null())
        .stdout(std::io::stderr())
        .status();
    if !done.is_ok_and(|status| status.success()) {
        eprintln!("no scene to play");
        std::process::exit(1);
    }
    save
}

/// The game going on from the save in `file`, on a `screen` that size.
fn resume(file: &Path, screen: Size) -> Game {
    let bytes = fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let mut game = Game::resume(&bytes).unwrap_or_else(|| panic!("{}: not a save", file.display()));
    game.fit(screen);
    game
}

/// The recording in `file`, up to the moment `to`.
fn read_recording(file: &Path, to: Option<&str>) -> Recording {
    let bytes = fs::read(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let mut recording = Recording::from_bytes(&bytes)
        .unwrap_or_else(|| panic!("{}: not a recording", file.display()));
    if let Some(to) = to {
        recording.cut(replay::moment(to).expect("expected --to like 3:25 or 600"));
    }
    recording
}

/// Records the game to a file, written as the simulator ends, even in a
/// panic.
struct Recorder {
    file: PathBuf,
    recording: Recording,
}

impl Drop for Recorder {
    fn drop(&mut self) {
        let seconds = self.recording.ticks() / TICKS_PER_SECOND;
        match fs::write(&self.file, self.recording.to_bytes()) {
            Ok(()) => eprintln!(
                "{}: {}:{:02} recorded",
                self.file.display(),
                seconds / 60,
                seconds % 60
            ),
            Err(e) => eprintln!("{}: {e}", self.file.display()),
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
