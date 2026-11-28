//! WebAssembly build. `index.html` calls these exports on every animation
//! frame and copies the RGBA image straight out of wasm memory, so no
//! wasm-bindgen or other glue is needed.

use std::{cell::RefCell, convert::Infallible};

use embedded_graphics::{
    pixelcolor::{Rgb565, Rgb888},
    prelude::*,
};
use game::{Buttons, Game, audio::Mixer};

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
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

/// Starts a game on a `width`×`height` screen.
#[unsafe(no_mangle)]
pub extern "C" fn init(width: u32, height: u32) {
    let rgba = vec![0; (width * height * 4) as usize];
    let screen = Screen {
        size: Size::new(width, height),
        rgba,
    };
    STATE.set(Some(State {
        game: Game::new(),
        screen,
        mixer: Mixer::new(),
        samples: Vec::new(),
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
    };
    STATE.with_borrow_mut(|state| {
        let State {
            game,
            screen,
            mixer,
            ..
        } = state.as_mut().expect("init must be called first");
        for _ in 0..ticks {
            game.update(input);
            for event in game.take_audio() {
                mixer.handle(event);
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

#[unsafe(no_mangle)]
pub extern "C" fn ticks_per_second() -> u32 {
    game::TICKS_PER_SECOND
}
