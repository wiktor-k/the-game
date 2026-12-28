//! Music and sound effects, mixed in software so every frontend sounds the
//! same.
//!
//! The game reports what should be heard as [`AudioEvent`]s
//! ([`crate::Game::take_audio`]); a [`Mixer`], possibly on another core or
//! thread, turns them into samples.

use crate::adpcm;
pub use crate::assets::Sfx;
use crate::assets::{AMBIENTS, NOTE_SFX, SFX, TRACKS};

/// Rate the sounds are stored at, in samples per second.
pub const SAMPLE_RATE: u32 = 16_000;

/// Mono IMA ADPCM, two samples per byte, low nibble first.
pub struct Sound {
    pub data: &'static [u8],
    pub samples: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AudioEvent {
    /// Start a music track (index into the tracks maps name), looping.
    Music(u8),
    Sfx(Sfx),
    /// Bring the music's volume to `volume` (of 255, all of it) over `ms`
    /// milliseconds, at once for 0; a new track plays at full volume.
    MusicVolume {
        volume: u8,
        ms: u16,
    },
    /// What's heard nearby (index into the sounds maps' `ambient` rectangles
    /// name), looping beside the music, `volume` of 255 loud.
    Ambient {
        sound: u8,
        volume: u8,
    },
}

impl AudioEvent {
    /// How long to shake for this, in milliseconds, where there's a way to
    /// (a phone's vibration, a motor): for the big blasts only.
    pub fn buzz(self) -> u32 {
        match self {
            AudioEvent::Sfx(Sfx::Boom) => 150,
            AudioEvent::Sfx(Sfx::Rock) => 80,
            _ => 0,
        }
    }
}

/// Volumes in 1/256.
const MUSIC_VOLUME: i32 = 200;
const SFX_VOLUME: i32 = 256;
/// The music at full volume, see [`Mixer::gain`].
const FULL: i32 = 1 << 16;
/// How much an ambient sound's volume moves a sample: all the way in a
/// quarter of a second.
const GLIDE: i32 = FULL / (SAMPLE_RATE as i32 / 4);
/// Sound effects that can play at once.
const VOICES: usize = 4;
/// Samples a sound cut short fades out over, not to click.
const FADE: u16 = 160;

struct Voice {
    sound: &'static Sound,
    pos: u32,
    state: adpcm::State,
    looping: bool,
    /// Cut short: samples left of fading out.
    fade: Option<u16>,
}

impl Voice {
    fn new(sound: &'static Sound, looping: bool) -> Self {
        Self {
            sound,
            pos: 0,
            state: adpcm::State::default(),
            looping,
            fade: None,
        }
    }

    fn next(&mut self) -> Option<i16> {
        if self.fade == Some(0) {
            return None;
        }
        if self.pos >= self.sound.samples {
            if !self.looping || self.sound.samples == 0 {
                return None;
            }
            self.pos = 0;
            self.state = adpcm::State::default();
        }
        let byte = self.sound.data[(self.pos / 2) as usize];
        let code = if self.pos.is_multiple_of(2) {
            byte & 15
        } else {
            byte >> 4
        };
        self.pos += 1;
        let sample = self.state.decode(code);
        Some(match &mut self.fade {
            Some(left) => {
                *left -= 1;
                (i32::from(sample) * i32::from(*left) / i32::from(FADE)) as i16
            }
            None => sample,
        })
    }
}

/// The ambient sound: its volume glides to what the game says, and another
/// one starts when it's gone quiet.
struct Ambience {
    voice: Option<Voice>,
    /// Index into `AMBIENTS` of the one to play.
    sound: u8,
    /// Its volume, in 1/65536, and where it's going.
    gain: i32,
    target: i32,
}

impl Ambience {
    fn next(&mut self) -> i32 {
        let sound = AMBIENTS.get(usize::from(self.sound));
        let playing = self.voice.as_ref().map(|v| v.sound);
        let same = matches!((sound, playing), (Some(a), Some(b)) if core::ptr::eq(a, b));
        let target = if same { self.target } else { 0 };
        self.gain += (target - self.gain).clamp(-GLIDE, GLIDE);
        if self.gain == 0 {
            if !same && self.target > 0 {
                self.voice = sound.map(|s| Voice::new(s, true));
            }
            return 0;
        }
        let sample = self.voice.as_mut().and_then(Voice::next);
        (i32::from(sample.unwrap_or(0)) * (self.gain >> 8)) >> 8
    }
}

pub struct Mixer {
    music: Option<Voice>,
    /// The music's volume, in 1/65536, where it's going, and how far a
    /// sample at `SAMPLE_RATE`.
    gain: i32,
    target: i32,
    step: i32,
    ambience: Ambience,
    sfx: [Option<Voice>; VOICES],
    /// Output resampling: position between `prev` and `next` in 1/65536.
    phase: u32,
    prev: i16,
    next: i16,
}

impl Default for Mixer {
    fn default() -> Self {
        Self::new()
    }
}

impl Mixer {
    pub const fn new() -> Self {
        Self {
            music: None,
            gain: FULL,
            target: FULL,
            step: 0,
            ambience: Ambience {
                voice: None,
                sound: 0,
                gain: 0,
                target: 0,
            },
            sfx: [const { None }; VOICES],
            phase: 0,
            prev: 0,
            next: 0,
        }
    }

    pub fn handle(&mut self, event: AudioEvent) {
        match event {
            AudioEvent::Music(track) => {
                // The track playing already goes on.
                let sound = TRACKS.get(usize::from(track));
                let playing = self.music.as_ref().map(|v| v.sound);
                let same = matches!((sound, playing), (Some(a), Some(b)) if core::ptr::eq(a, b));
                if !same {
                    self.music = sound.map(|s| Voice::new(s, true));
                    (self.gain, self.target) = (FULL, FULL);
                }
            }
            AudioEvent::MusicVolume { volume, ms } => {
                self.target = FULL * i32::from(volume) / 255;
                // So a new track can start silent and come up.
                if ms == 0 {
                    self.gain = self.target;
                }
                let samples = (u32::from(ms) * SAMPLE_RATE / 1000).max(1) as i32;
                self.step = ((self.target - self.gain).abs() / samples).max(1);
            }
            AudioEvent::Ambient { sound, volume } => {
                self.ambience.sound = sound;
                self.ambience.target = FULL * i32::from(volume) / 255;
            }
            // The flute plays a note at a time: a new one fades the one
            // before out, which would ring on, in a voice of its own.
            AudioEvent::Sfx(sfx) if NOTE_SFX.contains(&sfx) => {
                let note = |v: &Voice| {
                    NOTE_SFX
                        .iter()
                        .any(|&n| core::ptr::eq(v.sound, &SFX[n as usize]))
                };
                for voice in self.sfx.iter_mut().flatten().filter(|v| note(v)) {
                    voice.fade = Some(voice.fade.unwrap_or(FADE));
                }
                let slot = (self.sfx.iter().position(Option::is_none)).unwrap_or(0);
                self.sfx[slot] = Some(Voice::new(&SFX[sfx as usize], false));
            }
            AudioEvent::Sfx(sfx) => {
                // Restart the same sound if it's playing, else take a free
                // voice, else cut the first one short.
                let sound = &SFX[sfx as usize];
                let playing =
                    |v: &Option<Voice>| v.as_ref().is_some_and(|v| core::ptr::eq(v.sound, sound));
                let slot = (self.sfx.iter().position(playing))
                    .or_else(|| self.sfx.iter().position(Option::is_none))
                    .unwrap_or(0);
                self.sfx[slot] = Some(Voice::new(sound, false));
            }
        }
    }

    /// The next sample at [`SAMPLE_RATE`].
    fn sample(&mut self) -> i16 {
        let mut sum = 0;
        if self.gain != self.target {
            let d = (self.target - self.gain).clamp(-self.step, self.step);
            self.gain += d;
        }
        if let Some(music) = &mut self.music {
            let volume = (MUSIC_VOLUME * (self.gain >> 8)) >> 8;
            sum += (i32::from(music.next().unwrap_or(0)) * volume) >> 8;
        }
        sum += self.ambience.next();
        for slot in &mut self.sfx {
            if let Some(voice) = slot {
                match voice.next() {
                    Some(s) => sum += (i32::from(s) * SFX_VOLUME) >> 8,
                    None => *slot = None,
                }
            }
        }
        sum.clamp(i16::MIN.into(), i16::MAX.into()) as i16
    }

    /// Fills `out` with mono samples, `rate` per second.
    pub fn render(&mut self, out: &mut [i16], rate: u32) {
        let step = ((u64::from(SAMPLE_RATE) << 16) / u64::from(rate.max(1))) as u32;
        for o in out {
            while self.phase >= 1 << 16 {
                self.phase -= 1 << 16;
                self.prev = self.next;
                self.next = self.sample();
            }
            let diff = i64::from(self.next) - i64::from(self.prev);
            *o = (i64::from(self.prev) + ((diff * i64::from(self.phase)) >> 16)) as i16;
            self.phase += step;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loudness(mixer: &mut Mixer, rate: u32) -> i64 {
        let mut out = vec![0; rate as usize / 4];
        mixer.render(&mut out, rate);
        out.iter().map(|&s| i64::from(s).abs()).sum::<i64>() / out.len() as i64
    }

    /// The build keeps only half of such a track (`once` in
    /// `build/audio.rs`).
    #[test]
    fn no_track_is_the_same_music_twice() {
        for (i, track) in TRACKS.iter().enumerate() {
            let mut voice = Voice::new(track, false);
            let samples: Vec<f64> = core::iter::from_fn(|| voice.next())
                .map(f64::from)
                .collect();
            let (first, second) = samples.split_at(samples.len() / 2);
            let apart: f64 = first.iter().zip(second).map(|(a, b)| (a - b).powi(2)).sum();
            let power: f64 = second.iter().map(|s| s.powi(2)).sum();
            assert!(apart > power / 10.0, "track {i} plays twice");
        }
    }

    #[test]
    fn silent_until_told_otherwise() {
        assert_eq!(loudness(&mut Mixer::new(), 44_100), 0);
    }

    #[test]
    fn music_plays_at_any_rate() {
        for rate in [16_000, 44_100, 48_000] {
            let mut mixer = Mixer::new();
            mixer.handle(AudioEvent::Music(0));
            loudness(&mut mixer, rate); // skip a quiet intro
            assert!(loudness(&mut mixer, rate) > 100, "silent at {rate} Hz");
        }
    }

    /// The music fades out and back in; a new track is loud at once.
    #[test]
    fn music_fades() {
        let mut mixer = Mixer::new();
        mixer.handle(AudioEvent::Music(0));
        loudness(&mut mixer, 16_000);
        let loud = loudness(&mut mixer, 16_000);
        let fade = |volume| AudioEvent::MusicVolume { volume, ms: 100 };
        mixer.handle(fade(0));
        loudness(&mut mixer, 16_000);
        assert_eq!(loudness(&mut mixer, 16_000), 0, "still playing");
        mixer.handle(fade(255));
        loudness(&mut mixer, 16_000);
        assert!(loudness(&mut mixer, 16_000) > loud / 4, "didn't come back");
        mixer.handle(fade(0));
        mixer.handle(AudioEvent::Music(1));
        assert!(loudness(&mut mixer, 16_000) > 0, "a new track silent");
    }

    /// A track can start silent, at once, and come up.
    #[test]
    fn music_comes_up_from_silence() {
        let mut mixer = Mixer::new();
        mixer.handle(AudioEvent::Music(0));
        mixer.handle(AudioEvent::MusicVolume { volume: 0, ms: 0 });
        assert_eq!(loudness(&mut mixer, 16_000), 0, "not at once");
        mixer.handle(AudioEvent::MusicVolume {
            volume: 255,
            ms: 1000,
        });
        let start = loudness(&mut mixer, 16_000);
        for _ in 0..4 {
            loudness(&mut mixer, 16_000);
        }
        assert!(loudness(&mut mixer, 16_000) > 2 * start, "didn't come up");
    }

    /// An ambient sound is as loud as it's told to be, on and on; the next
    /// starts once it's quiet.
    #[test]
    fn ambient_sounds_loop() {
        let mut mixer = Mixer::new();
        mixer.handle(AudioEvent::Ambient {
            sound: 0,
            volume: 255,
        });
        loudness(&mut mixer, 16_000);
        let loud = loudness(&mut mixer, 16_000);
        for _ in 0..AMBIENTS[0].samples / 4_000 {
            let now = loudness(&mut mixer, 16_000);
            assert!((loud / 2..loud * 2).contains(&now), "{now}, not {loud}");
        }
        mixer.handle(AudioEvent::Ambient {
            sound: 0,
            volume: 64,
        });
        loudness(&mut mixer, 16_000);
        let low = loudness(&mut mixer, 16_000);
        assert!((loud / 8..loud / 2).contains(&low), "{low}, not {loud} / 4");
        mixer.handle(AudioEvent::Ambient {
            sound: 0,
            volume: 0,
        });
        loudness(&mut mixer, 16_000);
        assert_eq!(loudness(&mut mixer, 16_000), 0, "still heard");
    }

    #[test]
    fn the_same_music_goes_on() {
        let mut mixer = Mixer::new();
        mixer.handle(AudioEvent::Music(0));
        loudness(&mut mixer, 16_000);
        let at = mixer.music.as_ref().map(|v| v.pos);
        assert!(at > Some(0));
        mixer.handle(AudioEvent::Music(0));
        assert_eq!(mixer.music.as_ref().map(|v| v.pos), at, "started over");
    }

    /// A flute note rings on till the next, which fades it out in a few
    /// milliseconds; the next has a voice of its own, even the same note.
    #[test]
    fn a_note_till_the_next() {
        let mut mixer = Mixer::new();
        mixer.handle(AudioEvent::Sfx(NOTE_SFX[0]));
        let notes = |mixer: &Mixer| mixer.sfx.iter().flatten().count();
        assert!(loudness(&mut mixer, 16_000) > 0);
        assert_eq!(notes(&mixer), 1, "over in 250 ms");
        mixer.handle(AudioEvent::Sfx(NOTE_SFX[0]));
        assert_eq!(notes(&mixer), 2);
        let mut out = [0; FADE as usize + 1];
        mixer.render(&mut out, SAMPLE_RATE);
        assert_eq!(notes(&mixer), 1, "the first not faded out");
    }

    #[test]
    fn sound_effects_end() {
        let mut mixer = Mixer::new();
        mixer.handle(AudioEvent::Sfx(Sfx::Cursor));
        assert!(loudness(&mut mixer, 16_000) > 0);
        assert!(
            mixer.sfx.iter().all(Option::is_none),
            "still playing after 250 ms"
        );
    }
}
