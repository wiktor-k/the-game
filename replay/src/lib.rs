//! Recordings of the game played: what it starts from (the screen's size
//! and the saves) and the buttons held each tick. The game takes nothing
//! else from outside, its dice included, so the same buttons play the same
//! game again, to any moment of it; as long as it's the same version of the
//! game, its content too.
//!
//! As a file, all numbers little endian: `STARREC1`, the screen's width and
//! height (u16), each save slot's length (u16) and bytes, then runs of
//! ticks with the same buttons held: the buttons (u16, a bit each, see
//! [`buttons`]) and how many ticks (u16).

use embedded_graphics::prelude::Size;
use game::{Buttons, Game, SLOTS, TICKS_PER_SECOND, audio::AudioEvent};

const MAGIC: &[u8] = b"STARREC1";

/// A game being recorded, or read back.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Recording {
    size: Size,
    saves: [Vec<u8>; SLOTS],
    /// Buttons, as [`bits`], and for how many ticks.
    runs: Vec<(u16, u16)>,
}

impl Recording {
    /// Of a game about to start on a screen of `size`, with these saves.
    pub fn new(size: Size, saves: [Vec<u8>; SLOTS]) -> Self {
        Self {
            size,
            saves,
            runs: Vec::new(),
        }
    }

    /// The screen's size.
    pub fn size(&self) -> Size {
        self.size
    }

    /// The game at its start.
    pub fn start(&self) -> Game {
        let mut game = Game::boot(self.saves.each_ref().map(Vec::as_slice));
        game.fit(self.size);
        game
    }

    /// Adds a tick with these buttons held.
    pub fn push(&mut self, input: Buttons) {
        let held = bits(input);
        match self.runs.last_mut() {
            Some((same, ticks)) if *same == held && *ticks < u16::MAX => *ticks += 1,
            _ => self.runs.push((held, 1)),
        }
    }

    /// How many ticks it lasts.
    pub fn ticks(&self) -> u32 {
        self.runs.iter().map(|&(_, ticks)| u32::from(ticks)).sum()
    }

    /// Only the first `ticks` of it; all but the last `-ticks` if negative.
    pub fn cut(&mut self, ticks: i32) {
        let mut left = match ticks < 0 {
            true => self.ticks().saturating_sub(ticks.unsigned_abs()),
            false => ticks as u32,
        };
        for run in &mut self.runs {
            run.1 = run.1.min(left.min(u16::MAX.into()) as u16);
            left -= u32::from(run.1);
        }
        self.runs.retain(|&(_, ticks)| ticks > 0);
    }

    /// The game as it is at its end: played there at once, its sounds,
    /// saves and notes gone unnoticed but the music, told to `music`.
    pub fn play(&self, mut music: impl FnMut(AudioEvent)) -> Game {
        let mut game = self.start();
        for &(held, ticks) in &self.runs {
            for _ in 0..ticks {
                game.update(buttons(held));
                game.take_save();
                game.take_traps();
                game.take_logs();
                for event in game.take_audio() {
                    if !matches!(event, AudioEvent::Sfx(_)) {
                        music(event);
                    }
                }
            }
        }
        game
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = MAGIC.to_vec();
        out.extend((self.size.width as u16).to_le_bytes());
        out.extend((self.size.height as u16).to_le_bytes());
        for save in &self.saves {
            out.extend((save.len() as u16).to_le_bytes());
            out.extend(save);
        }
        for &(held, ticks) in &self.runs {
            out.extend(held.to_le_bytes());
            out.extend(ticks.to_le_bytes());
        }
        out
    }

    /// Reads what [`Recording::to_bytes`] wrote; `None` if it isn't that.
    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        let mut rest = bytes.strip_prefix(MAGIC)?;
        let number = |rest: &mut &[u8]| {
            let (n, after) = rest.split_first_chunk()?;
            *rest = after;
            Some(u16::from_le_bytes(*n))
        };
        let (width, height) = (number(&mut rest)?, number(&mut rest)?);
        let mut saves: [Vec<u8>; SLOTS] = Default::default();
        for save in &mut saves {
            let length = number(&mut rest)?;
            let (bytes, after) = rest.split_at_checked(length.into())?;
            (*save, rest) = (bytes.to_vec(), after);
        }
        let mut runs = Vec::new();
        while !rest.is_empty() {
            runs.push((number(&mut rest)?, number(&mut rest)?));
        }
        Some(Self {
            size: Size::new(width.into(), height.into()),
            saves,
            runs,
        })
    }
}

/// A moment in a recording, in ticks, for [`Recording::cut`]: `3:25`,
/// minutes and seconds, or a number of ticks; from its end with `-` before
/// it. `None` if it's neither.
pub fn moment(text: &str) -> Option<i32> {
    let ticks = match text.split_once(':') {
        Some((minutes, seconds)) => {
            let minutes: i32 = minutes.trim_start_matches('-').parse().ok()?;
            let ticks = (minutes * 60 + seconds.parse::<i32>().ok()?) * TICKS_PER_SECOND as i32;
            if text.starts_with('-') { -ticks } else { ticks }
        }
        None => text.parse().ok()?,
    };
    Some(ticks)
}

/// The buttons of bits, lowest first: up, down, left, right, joystick
/// press, A, B, X, Y.
pub fn buttons(bits: u16) -> Buttons {
    let bit = |n: u32| bits & (1 << n) != 0;
    Buttons {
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
    }
}

/// The bits of buttons, see [`buttons`].
fn bits(b: Buttons) -> u16 {
    let held = [b.up, b.down, b.left, b.right, b.center, b.a, b.b, b.x, b.y];
    (held.iter().enumerate()).fold(0, |bits, (n, &held)| bits | u16::from(held) << n)
}

#[cfg(test)]
mod tests {
    use embedded_graphics::{
        framebuffer::{Framebuffer, buffer_size},
        pixelcolor::{Rgb565, raw::LittleEndian},
    };

    use super::*;

    type Screen = Framebuffer<
        Rgb565,
        <Rgb565 as embedded_graphics::prelude::PixelColor>::Raw,
        LittleEndian,
        240,
        240,
        { buffer_size::<Rgb565>(240, 240) },
    >;

    /// What the game shows.
    fn screen(game: &Game) -> Vec<u8> {
        let mut screen = Box::new(Screen::new());
        game.draw(&mut *screen).unwrap();
        screen.data().to_vec()
    }

    /// A new game, then a minute and a half of buttons pressed at random,
    /// zooming too, drawn now and then: played back from the file, it's
    /// the same game, and so it is from a moment in the middle.
    #[test]
    fn plays_the_same_game() {
        let mut recording = Recording::new(Size::new(240, 240), Default::default());
        let mut game = recording.start();
        let mut dice = 1u32;
        let mut middle = Vec::new();
        for tick in 0..5400u32 {
            if tick == 2700 {
                middle = screen(&game);
            }
            dice ^= dice << 13;
            dice ^= dice >> 17;
            dice ^= dice << 5;
            // Held for a while; A often, to get through what's said.
            let held = match (tick / 16) % 3 {
                0 => 1 << 5,
                1 => 1 << ((tick / 48 * 7 + 3) % 9),
                _ => 0,
            };
            let input = buttons(held);
            recording.push(input);
            game.update(input);
            game.take_save();
            if dice.is_multiple_of(50) {
                screen(&game);
            }
        }
        assert_eq!(recording.ticks(), 5400);
        let mut read = Recording::from_bytes(&recording.to_bytes()).unwrap();
        assert_eq!(read, recording);
        let end = read.play(|_| {});
        assert!(screen(&end) == screen(&game), "another game");
        assert!(screen(&end) != screen(&read.start()), "nothing happened");
        read.cut(2700);
        assert_eq!(read.ticks(), 2700);
        assert!(screen(&read.play(|_| {})) == middle, "not that moment");
    }

    #[test]
    fn reads_only_recordings() {
        let bytes = Recording::new(Size::new(240, 240), [vec![1, 2], vec![], vec![3]]).to_bytes();
        assert!(Recording::from_bytes(&bytes).is_some());
        assert!(Recording::from_bytes(&bytes[..bytes.len() - 1]).is_none());
        assert!(Recording::from_bytes(b"PNG").is_none());
    }

    #[test]
    fn moments() {
        assert_eq!(moment("0:10"), Some(600));
        assert_eq!(moment("42"), Some(42));
        assert_eq!(moment("-0:10"), Some(-600));
        assert_eq!(moment("-5"), Some(-5));
        assert_eq!(moment("soon"), None);
        let mut recording = Recording::new(Size::new(240, 240), Default::default());
        for _ in 0..100_000 {
            recording.push(Buttons::default());
        }
        for (to, left) in [
            (200_000, 100_000),
            (-1000, 99_000),
            (70_000, 70_000),
            (-80_000, 0),
        ] {
            recording.cut(to);
            assert_eq!(recording.ticks(), left);
        }
    }
}
