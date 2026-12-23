//! WebAssembly build. `index.html` calls these exports on every animation
//! frame and copies the RGBA image straight out of wasm memory, so no
//! wasm-bindgen or other glue is needed. Saves go the same way, to and from
//! the browser's storage.

use std::{cell::RefCell, collections::VecDeque, convert::Infallible};

use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
};
use game::{Game, SLOTS, audio::Mixer};
use replay::Recording;

/// RGBA image the game draws into.
struct Screen {
    size: Size,
    rgba: Vec<u8>,
}

impl OriginDimensions for Screen {
    fn size(&self) -> Size {
        self.size
    }
}

impl DrawTarget for Screen {
    type Color = Rgb565;
    type Error = Infallible;

    fn draw_iter<I>(&mut self, pixels: I) -> Result<(), Self::Error>
    where
        I: IntoIterator<Item = Pixel<Self::Color>>,
    {
        for Pixel(p, color) in pixels {
            if let (Ok(x), Ok(y)) = (u32::try_from(p.x), u32::try_from(p.y))
                && x < self.size.width
                && y < self.size.height
            {
                let i = ((y * self.size.width + x) * 4) as usize;
                let c = Rgb888::from(color);
                self.rgba[i..i + 4].copy_from_slice(&[c.r(), c.g(), c.b(), 255]);
            }
        }
        Ok(())
    }
}

struct State {
    game: Game,
    /// The game so far, if it's to be recorded.
    recording: Option<Recording>,
    screen: Screen,
    mixer: Mixer,
    /// Last samples from `audio`.
    samples: Vec<i16>,
    /// Saves to store, and the one `take_save` handed out.
    saves: VecDeque<(usize, Vec<u8>)>,
    saved: Vec<u8>,
    /// The longest shake asked for since `take_buzz`, in milliseconds.
    buzz: u32,
    /// What scripts trapped or logged since `take_log`, a line each, `!`
    /// before a trap, a space before a note.
    log: String,
    /// What `take_log` handed out.
    logged: String,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    /// What the save slots hold, until `init`.
    static STORED: RefCell<[Vec<u8>; SLOTS]> = RefCell::new(Default::default());
    /// A recording's file, on the way in or out.
    static FILE: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

#[unsafe(no_mangle)]
pub extern "C" fn save_slots() -> u32 {
    SLOTS as u32
}

/// Room for `len` bytes of what save slot `slot` holds, to fill before
/// `init`.
#[unsafe(no_mangle)]
pub extern "C" fn slot_buffer(slot: u32, len: u32) -> *mut u8 {
    STORED.with_borrow_mut(|stored| {
        let bytes = &mut stored[slot as usize];
        bytes.resize(len as usize, 0);
        bytes.as_mut_ptr()
    })
}

/// Starts a game on a `width`×`height` screen, recorded if `record` isn't 0.
#[unsafe(no_mangle)]
pub extern "C" fn init(width: u32, height: u32, record: u32) {
    let recording = Recording::new(Size::new(width, height), STORED.take());
    start(recording, record != 0);
}

/// Goes on from the end of `recording`, recording on if `record`.
fn start(recording: Recording, record: bool) {
    let size = recording.size();
    let mut mixer = Mixer::new();
    STATE.set(Some(State {
        game: recording.play(|event| mixer.handle(event)),
        recording: record.then_some(recording),
        screen: Screen {
            size,
            rgba: vec![0; (size.width * size.height * 4) as usize],
        },
        mixer,
        samples: Vec::new(),
        saves: VecDeque::new(),
        saved: Vec::new(),
        buzz: 0,
        log: String::new(),
        logged: String::new(),
    }));
}

/// Runs `ticks` logic updates, draws a frame and returns a pointer to its
/// RGBA pixels. Bits of `buttons`: up, down, left, right, joystick press,
/// A, B, X, Y.
#[unsafe(no_mangle)]
pub extern "C" fn frame(buttons: u32, ticks: u32) -> *const u8 {
    let input = replay::buttons(buttons as u16);
    STATE.with_borrow_mut(|state| {
        let State {
            game,
            recording,
            screen,
            mixer,
            saves,
            buzz,
            log,
            ..
        } = state.as_mut().expect("init must be called first");
        for _ in 0..ticks {
            if let Some(recording) = recording {
                recording.push(input);
            }
            game.update(input);
            for event in game.take_audio() {
                *buzz = (*buzz).max(event.buzz());
                mixer.handle(event);
            }
            if let Some((slot, bytes)) = game.take_save() {
                saves.push_back((slot, bytes.to_vec()));
            }
            for trap in game.take_traps() {
                *log += &format!("! {trap}\n");
            }
            for note in game.take_logs() {
                *log += &format!("  {note}\n");
            }
        }
        let Ok(()) = game.draw(screen);
        screen.rgba.as_ptr()
    })
}

/// Mixes the next `count` mono samples at `rate` per second and returns a
/// pointer to them (16-bit signed).
#[unsafe(no_mangle)]
pub extern "C" fn audio(count: u32, rate: u32) -> *const i16 {
    STATE.with_borrow_mut(|state| {
        let state = state.as_mut().expect("init must be called first");
        state.samples.resize(count as usize, 0);
        state.mixer.render(&mut state.samples, rate);
        state.samples.as_ptr()
    })
}

/// Makes a file of the game so far, at `file_ptr`; its length, 0 if it
/// isn't recorded.
#[unsafe(no_mangle)]
pub extern "C" fn save_recording() -> u32 {
    let bytes = STATE.with_borrow(|state| {
        let recording = state.as_ref()?.recording.as_ref()?;
        Some(recording.to_bytes())
    });
    let bytes = bytes.unwrap_or_default();
    let length = bytes.len() as u32;
    FILE.set(bytes);
    length
}

/// Room for a recording's file of `len` bytes, to fill before
/// `load_recording`.
#[unsafe(no_mangle)]
pub extern "C" fn file_buffer(len: u32) -> *mut u8 {
    FILE.with_borrow_mut(|file| {
        file.resize(len as usize, 0);
        file.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn file_ptr() -> *const u8 {
    FILE.with_borrow(|file| file.as_ptr())
}

/// Plays the recording in the file at once, its first `ticks` or all but
/// the last `-ticks` if negative, and goes on from there. The screen's size
/// then, width times 65536 and height; 0 if it's no recording.
#[unsafe(no_mangle)]
pub extern "C" fn load_recording(ticks: i32) -> u32 {
    let Some(mut recording) = Recording::from_bytes(&FILE.take()) else {
        return 0;
    };
    recording.cut(ticks);
    let size = recording.size();
    let record = STATE.with_borrow(|s| s.as_ref().is_some_and(|s| s.recording.is_some()));
    start(recording, record);
    size.width << 16 | size.height
}

/// The next save to store: its slot, and its bytes at `saved_ptr` (none
/// means delete it); -1 when there's nothing to store.
#[unsafe(no_mangle)]
pub extern "C" fn take_save() -> i32 {
    STATE.with_borrow_mut(|state| {
        let state = state.as_mut().expect("init must be called first");
        match state.saves.pop_front() {
            Some((slot, bytes)) => {
                state.saved = bytes;
                slot as i32
            }
            None => -1,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn saved_ptr() -> *const u8 {
    STATE.with_borrow(|state| {
        state
            .as_ref()
            .map_or(std::ptr::null(), |s| s.saved.as_ptr())
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn saved_len() -> u32 {
    STATE.with_borrow(|state| state.as_ref().map_or(0, |s| s.saved.len() as u32))
}

/// What scripts trapped or logged since the last call, a line each at
/// `log_ptr`, `!` and a space before a trap, two spaces before a note, for
/// the console; its length in bytes, 0 for nothing.
#[unsafe(no_mangle)]
pub extern "C" fn take_log() -> u32 {
    STATE.with_borrow_mut(|state| {
        let Some(state) = state.as_mut() else {
            return 0;
        };
        state.logged = core::mem::take(&mut state.log);
        state.logged.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn log_ptr() -> *const u8 {
    STATE.with_borrow(|state| {
        state
            .as_ref()
            .map_or(std::ptr::null(), |s| s.logged.as_ptr())
    })
}

/// How long to vibrate for what happened since the last call, in
/// milliseconds; 0 for nothing.
#[unsafe(no_mangle)]
pub extern "C" fn take_buzz() -> u32 {
    STATE.with_borrow_mut(|state| state.as_mut().map_or(0, |s| core::mem::take(&mut s.buzz)))
}

#[unsafe(no_mangle)]
pub extern "C" fn ticks_per_second() -> u32 {
    game::TICKS_PER_SECOND
}
