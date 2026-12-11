//! Converts music (OGG) and sound effects (WAV) to mono 16 kHz IMA ADPCM.

use std::{
    fmt::Write as _,
    fs::{self, File},
    io::BufReader,
    path::Path,
};

#[path = "../src/adpcm.rs"]
mod adpcm;

pub const AUDIO: &str = "assets/ninja-adventure/Audio";
const MUSIC: &str = "assets/ninja-adventure/Audio/Musics";
pub const RATE: u32 = 16_000;

/// Sound effects: `Sfx` variant and file in `AUDIO`.
const SFX: &[(&str, &str)] = &[
    ("Talk", "Sounds/Menu/Move1.wav"),
    ("Cursor", "Sounds/Menu/Move2.wav"),
    ("Open", "Sounds/Menu/Menu8.wav"),
    ("Close", "Sounds/Menu/Cancel2.wav"),
    ("Item", "Jingles/Success1.wav"),
    ("Heal", "Sounds/Magic & Skill/Heal.wav"),
    ("Denied", "Sounds/Menu/Cancel.wav"),
    ("Door", "Sounds/Whoosh & Slash/Whoosh.wav"),
    ("Encounter", "Sounds/Alert/Alert3.wav"),
    ("Slash", "Sounds/Whoosh & Slash/Slash.wav"),
    ("Hit", "Sounds/Hit & Impact/Hit1.wav"),
    ("Defeat", "Sounds/Hit & Impact/Impact.wav"),
    ("Win", "Jingles/Success2.wav"),
    ("LevelUp", "Jingles/LevelUp1.wav"),
    ("GameOver", "Jingles/GameOver2.wav"),
    ("Boom", "Sounds/Elemental/Explosion2.wav"),
    ("Equip", "Sounds/Whoosh & Slash/Sword2.wav"),
    ("Coin", "Sounds/Bonus/Coin.wav"),
    ("Fire", "Sounds/Elemental/Fire.wav"),
    ("Revive", "Sounds/Magic & Skill/Spirit.wav"),
    ("Rest", "Jingles/Success3.wav"),
    ("Bird", "Sounds/Creature/Bird.wav"),
    ("Ice", "Sounds/Magic & Skill/Magic1.wav"),
    ("Thunder", "Sounds/Elemental/Explosion4.wav"),
    ("Rock", "Sounds/Hit & Impact/Impact3.wav"),
    ("Curse", "Jingles/GameOver4.wav"),
];

/// Sound names for scripts' `(sound name)`: the `Sfx` variants in lower case.
pub fn sfx_names() -> Vec<String> {
    SFX.iter().map(|(name, _)| name.to_lowercase()).collect()
}

/// Rust code for the `Sfx` enum and `SFX` table.
pub fn sfx_code(out_dir: &Path) -> String {
    let mut code = String::from(
        "/// Sound effects, see `SFX` in `build/audio.rs`.\n\
         #[derive(Clone, Copy, Debug, PartialEq, Eq)]\npub enum Sfx {\n",
    );
    for (name, _) in SFX {
        writeln!(code, "    {name},").unwrap();
    }
    code +=
        "}\n/// Every `Sfx`, in order, for scripts' `(sound …)`.\npub const SFX_ALL: &[Sfx] = &[";
    for (name, _) in SFX {
        write!(code, "Sfx::{name}, ").unwrap();
    }
    code += "];\npub static SFX: &[Sound] = &[\n";
    for (name, file) in SFX {
        let sound = convert(
            &Path::new(AUDIO).join(file),
            &out_dir.join(format!("sfx-{name}.adpcm")),
        );
        writeln!(code, "    {sound},").unwrap();
    }
    code + "];\n"
}

/// Path of a track named in a map's `music` property.
pub fn track_path(name: &str) -> Result<std::path::PathBuf, String> {
    let path = Path::new(MUSIC).join(format!("{name}.ogg"));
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
    for (i, name) in tracks.iter().enumerate() {
        let path = track_path(name).unwrap();
        let sound = convert(&path, &out_dir.join(format!("track-{i}.adpcm")));
        writeln!(code, "    {sound}, // {name}").unwrap();
    }
    code + "];\n"
}

/// Converts a file, returns a `Sound` expression.
fn convert(path: &Path, out: &Path) -> String {
    let fail = |e: String| -> ! { panic!("{}: {e}", path.display()) };
    let (samples, rate) = match path.extension().and_then(|e| e.to_str()) {
        Some("ogg") => read_ogg(path),
        Some("wav") => read_wav(path),
        _ => Err("only .ogg and .wav are supported".into()),
    }
    .unwrap_or_else(|e| fail(e));
    let samples = resample(&samples, rate, RATE);
    let mut state = adpcm::State::default();
    let codes: Vec<u8> = samples
        .iter()
        .map(|&s| state.encode((s * 32767.0).clamp(-32768.0, 32767.0) as i16))
        .collect();
    let bytes: Vec<u8> = codes
        .chunks(2)
        .map(|c| c[0] | c.get(1).unwrap_or(&0) << 4)
        .collect();
    fs::write(out, bytes).unwrap_or_else(|e| fail(e.to_string()));
    format!(
        "Sound {{ data: include_bytes!({out:?}), samples: {} }}",
        samples.len()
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
