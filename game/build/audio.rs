//! Converts music (OGG) and sound effects (WAV) to mono 16 kHz IMA ADPCM.

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::BufReader,
    path::Path,
};

#[path = "../src/adpcm.rs"]
mod adpcm;

/// Sounds and music, in the assets (see `asset`).
pub const AUDIO: &str = "Audio";
const MUSIC: &str = "Audio/Musics";
const AMBIENT: &str = "Audio/Sounds/Ambient";
pub const RATE: u32 = 16_000;

/// Sound effects: `Sfx` variant and file in `AUDIO`, see `script::SFX`.
use script::SFX;

/// Rust code for the `Sfx` enum and `SFX` table.
pub fn sfx_code(out_dir: &Path) -> String {
    let mut code = String::from(
        "/// Sound effects, see `SFX` in `build/audio.rs`.\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum Sfx {\n",
    );
    for (name, _) in SFX {
        writeln!(code, "    {name},").unwrap();
    }
    // The Pan Flute's notes after them: a script's `(hum …)` plays them.
    for n in 0..FLUTE.len() {
        writeln!(code, "    Note{n},").unwrap();
    }
    code += "}\n/// Every `Sfx`, in order, for scripts' `(sound …)` and `(hum …)`.\n\
         pub const SFX_ALL: &[Sfx] = &[";
    for (name, _) in SFX {
        write!(code, "Sfx::{name}, ").unwrap();
    }
    for n in 0..FLUTE.len() {
        write!(code, "Sfx::Note{n}, ").unwrap();
    }
    code += "];\npub static SFX: &[Sound] = &[\n";
    for (name, file) in SFX {
        let sound = convert(
            &super::asset(Path::new(AUDIO).join(file)),
            &out_dir.join(format!("sfx-{name}.adpcm")),
            |samples| samples,
        );
        writeln!(code, "    {sound},").unwrap();
    }
    for (n, &pitch) in FLUTE.iter().enumerate() {
        let sound = encode(&flute(pitch), &out_dir.join(format!("note-{n}.adpcm")));
        writeln!(code, "    {sound},").unwrap();
    }
    code + "];\n/// The Pan Flute's notes, low to high, as `script::NOTES` names them.\n\
         pub const NOTE_SFX: [Sfx; 7] = [Sfx::Note0, Sfx::Note1, Sfx::Note2, Sfx::Note3, \
         Sfx::Note4, Sfx::Note5, Sfx::Note6];\n"
}

/// The Pan Flute's pitches, in Hz: G A B C D E F, from the G under the
/// middle of the treble staff, as many tunes as can go on seven notes.
const FLUTE: [f32; 7] = [392.0, 440.0, 493.88, 523.25, 587.33, 659.25, 698.46];

/// A note on the Pan Flute: breathy, a quick swell, a slight vibrato
/// once it's held; held long enough for a song's longest (the next note
/// cuts it, see `Mixer`), softening, then dying away over half a second.
fn flute(pitch: f32) -> Vec<f32> {
    use std::f32::consts::TAU;
    let rate = RATE as f32;
    let length = 1.6;
    let (mut phase, mut noise) = (0.0f32, 0x2545_f491u32);
    (0..(length * rate) as usize)
        .map(|i| {
            let t = i as f32 / rate;
            let attack = (t / 0.04).min(1.0);
            let soften = 1.0 - 0.25 * (t / 1.1).min(1.0);
            let release = ((length - t) / 0.5).clamp(0.0, 1.0);
            let swell = attack * soften * release;
            let vibrato = 1.0 + 0.004 * (TAU * 5.5 * t).sin() * (t / 0.2).min(1.0);
            phase += TAU * pitch * vibrato / rate;
            noise ^= noise << 13;
            noise ^= noise >> 17;
            noise ^= noise << 5;
            let breath = (noise as f32 / u32::MAX as f32 - 0.5) * (0.25 - t).max(0.05);
            let tone = phase.sin() + 0.2 * (2.0 * phase).sin() + 0.06 * (3.0 * phase).sin();
            0.3 * swell * (tone + breath)
        })
        .collect()
}

/// Path of a track named in a map's `music` property.
pub fn track_path(name: &str) -> Result<std::path::PathBuf, String> {
    let path = super::asset(Path::new(MUSIC).join(format!("{name}.ogg")));
    if path.exists() {
        Ok(path)
    } else {
        Err(format!(
            "no music \"{name}\": {} doesn't exist",
            path.display()
        ))
    }
}

/// Rust code for the `TRACKS` table.
pub fn tracks_code(tracks: &[String], out_dir: &Path) -> String {
    let mut code = String::from("pub static TRACKS: &[Sound] = &[\n");
    for name in tracks {
        let path = track_path(name).unwrap();
        let file = name.replace('/', "-");
        let sound = convert(&path, &out_dir.join(format!("track-{file}.adpcm")), once);
        writeln!(code, "    {sound}, // {name}").unwrap();
    }
    code + "];\n"
}

/// Path of a sound named in a map's `ambient` rectangle.
pub fn ambient_path(name: &str) -> Result<std::path::PathBuf, String> {
    let path = super::asset(Path::new(AMBIENT).join(format!("{name}.wav")));
    match path.exists() {
        true => Ok(path),
        false => Err(format!("no sound: {} doesn't exist", path.display())),
    }
}

/// Rust code for the `AMBIENTS` table.
pub fn ambients_code(sounds: &[String], out_dir: &Path) -> String {
    let mut code = String::from(
        "/// Sounds maps' `ambient` rectangles name, to loop.\npub static AMBIENTS: &[Sound] = &[\n",
    );
    for name in sounds {
        let path = ambient_path(name).unwrap();
        let sound = convert(
            &path,
            &out_dir.join(format!("ambient-{name}.adpcm")),
            steady,
        );
        writeln!(code, "    {sound}, // {name}").unwrap();
    }
    code + "];\n"
}

/// How loud ambient sounds are made, on average, of 1, for right beside
/// them: under the music, which is about 0.12.
const LOUDNESS: f32 = 0.05;

/// A sound to loop, on and on: without its first and last moments, which
/// fade in and out, its end blending into its start; as loud as the others.
fn steady(mut samples: Vec<f32>) -> Vec<f32> {
    // Some of the recordings are off to one side, and drift, too slow to be
    // heard: it would take most of the loudness, and thump as the volume
    // changes. What's under about 20 Hz goes.
    let (mut before, mut level) = (0.0, 0.0);
    for sample in &mut samples {
        level = *sample - before + level * 0.992;
        before = core::mem::replace(sample, level);
    }
    let (edge, blend) = (RATE as usize * 3 / 10, RATE as usize * 6 / 10);
    let kept = samples.get(edge..samples.len().saturating_sub(edge));
    let kept = kept.filter(|kept| kept.len() > 2 * blend);
    let kept = kept.expect("too short to loop: 2 s at least");
    let (start, rest) = kept.split_at(blend);
    let mut looped = rest.to_vec();
    let from = looped.len() - blend;
    for (i, (end, start)) in looped[from..].iter_mut().zip(start).enumerate() {
        // As loud all along: noise adds up by its power.
        let t = i as f32 / blend as f32;
        *end = *end * (1.0 - t).sqrt() + start * t.sqrt();
    }
    let power: f32 = looped.iter().map(|s| s.powi(2)).sum();
    let louder = LOUDNESS / (power / looped.len() as f32).sqrt();
    looped.iter_mut().for_each(|s| *s *= louder);
    looped
}

/// The last samples of a track, 5 ms, fade out: it starts over from
/// silence, and would click.
const FADE: usize = RATE as usize / 200;

/// Only the first half of a track that plays the same music twice, as many
/// do: it loops anyway, and music takes most of the flash. The halves are
/// the same when what's between them is a fiftieth of the music's power, as
/// they're never the same to the sample. Its end fades out, see [`FADE`].
fn once(mut samples: Vec<f32>) -> Vec<f32> {
    let half = samples.len() / 2;
    let (first, second) = samples.split_at(half);
    let apart: f32 = first.iter().zip(second).map(|(a, b)| (a - b).powi(2)).sum();
    let power: f32 = second.iter().map(|s| s.powi(2)).sum();
    if apart < power / 50.0 {
        samples.truncate(half);
    }
    let start = samples.len().saturating_sub(FADE);
    for (i, sample) in samples[start..].iter_mut().enumerate() {
        *sample *= 1.0 - i as f32 / FADE as f32;
    }
    samples
}

/// Converts a file, returns a `Sound` expression, its samples through
/// `edit` before they're encoded. One converted already, by a build before,
/// is kept: it takes most of a build's time.
fn convert(path: &Path, out: &Path, edit: fn(Vec<f32>) -> Vec<f32>) -> String {
    let fail = |e: String| -> ! { panic!("{}: {e}", path.display()) };
    let changed = |p: &Path| fs::metadata(p).and_then(|m| m.modified());
    let from = [path, Path::new("build/audio.rs"), Path::new("src/adpcm.rs")];
    if let Ok(converted) = changed(out)
        && from.iter().all(|p| changed(p).is_ok_and(|t| t < converted))
    {
        return sound(out);
    }
    let (samples, rate) = match path.extension().and_then(|e| e.to_str()) {
        Some("ogg") => read_ogg(path),
        Some("wav") => read_wav(path),
        _ => Err("only .ogg and .wav are supported".into()),
    }
    .unwrap_or_else(|e| fail(e));
    let samples = edit(resample(&samples, rate, RATE));
    encode(&samples, out)
}

/// Encodes mono samples at `RATE` to `out`, returns a `Sound` expression.
fn encode(samples: &[f32], out: &Path) -> String {
    let fail = |e: String| -> ! { panic!("{}: {e}", out.display()) };
    let mut state = adpcm::State::default();
    let codes: Vec<u8> = samples
        .iter()
        .map(|&s| state.encode((s * 32767.0).clamp(-32768.0, 32767.0) as i16))
        .collect();
    // Two samples a byte.
    let bytes: Vec<u8> = codes
        .chunks(2)
        .map(|c| c[0] | c.get(1).unwrap_or(&0) << 4)
        .collect();
    // Whole or not at all, as it's kept for the next build.
    let part = out.with_extension("part");
    fs::write(&part, bytes)
        .and_then(|()| fs::rename(&part, out))
        .unwrap_or_else(|e| fail(e.to_string()));
    sound(out)
}

/// The `Sound` expression for a converted file.
fn sound(out: &Path) -> String {
    let bytes = fs::metadata(out).map(|m| m.len());
    let bytes = bytes.unwrap_or_else(|e| panic!("{}: {e}", out.display()));
    format!(
        "Sound {{ data: include_bytes!({out:?}), samples: {} }}",
        2 * bytes
    )
}

/// Mono samples from -1 to 1, and the sample rate.
fn read_ogg(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    let mut reader = lewton::inside_ogg::OggStreamReader::new(BufReader::new(file))
        .map_err(|e| e.to_string())?;
    let channels = usize::from(reader.ident_hdr.audio_channels);
    let rate = reader.ident_hdr.audio_sample_rate;
    let mut samples = Vec::new();
    while let Some(packet) = reader.read_dec_packet_itl().map_err(|e| e.to_string())? {
        for frame in packet.chunks(channels) {
            let sum: f32 = frame.iter().map(|&s| f32::from(s)).sum();
            samples.push(sum / channels as f32 / 32768.0);
        }
    }
    Ok((samples, rate))
}

fn read_wav(path: &Path) -> Result<(Vec<f32>, u32), String> {
    let mut reader = hound::WavReader::open(path).map_err(|e| e.to_string())?;
    let spec = reader.spec();
    let interleaved: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Int => {
            let scale = (1u32 << (spec.bits_per_sample - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|s| s as f32 / scale))
                .collect::<Result<_, _>>()
        }
        hound::SampleFormat::Float => reader.samples::<f32>().collect::<Result<_, _>>(),
    }
    .map_err(|e| e.to_string())?;
    let channels = usize::from(spec.channels);
    let mono = interleaved
        .chunks(channels)
        .map(|f| f.iter().sum::<f32>() / channels as f32)
        .collect();
    Ok((mono, spec.sample_rate))
}

/// Windowed-sinc resampling, with a low-pass below the new Nyquist rate.
fn resample(input: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return input.to_vec();
    }
    let ratio = f64::from(to) / f64::from(from);
    let cutoff = ratio.min(1.0) * 0.95;
    let width = (16.0 / cutoff).ceil() as i64;
    let len = (input.len() as f64 * ratio) as usize;
    (0..len)
        .map(|i| {
            let t = i as f64 / ratio;
            let center = t.floor() as i64;
            let mut sum = 0.0;
            for j in (center - width).max(0)..=(center + width).min(input.len() as i64 - 1) {
                let d = t - j as f64;
                let x = std::f64::consts::PI * d * cutoff;
                let sinc = if x.abs() < 1e-9 { 1.0 } else { x.sin() / x };
                let window = 0.5 + 0.5 * (std::f64::consts::PI * d / (width + 1) as f64).cos();
                sum += f64::from(input[j as usize]) * sinc * window * cutoff;
            }
            sum as f32
        })
        .collect()
}
