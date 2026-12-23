//! WebAssembly build. `index.html` calls these exports on every animation
//! frame and copies the RGBA image straight out of wasm memory, so no
//! wasm-bindgen or other glue is needed. Saves go the same way, to and from
//! the browser's storage.

use std::{cell::RefCell, collections::VecDeque, convert::Infallible};

use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
};
use game::{Buttons, Game, SLOTS, audio::Mixer};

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

/// Starts a game on a `width`×`height` screen.
#[unsafe(no_mangle)]
pub extern "C" fn init(width: u32, height: u32) {
    let rgba = vec![0; (width * height * 4) as usize];
    let screen = Screen {
        size: Size::new(width, height),
        rgba,
    };
    let stored = STORED.take();
    STATE.set(Some(State {
        game: Game::boot(stored.each_ref().map(Vec::as_slice)),
        screen,
        mixer: Mixer::new(),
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
    let bit = |n: u32| buttons & (1 << n) != 0;
    let input = Buttons {
        up: bit(0),
        down: bit(1),
        left: bit(2),
        right: bit(3),
        center: bit(4),
        a: bit(5),
        b: bit(6),
        x: bit(7),
        y: bit(8),
        repeat: false,
    };
    STATE.with_borrow_mut(|state| {
        let State {
            game,
            screen,
            mixer,
            saves,
            buzz,
            log,
            ..
        } = state.as_mut().expect("init must be called first");
        for _ in 0..ticks {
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
