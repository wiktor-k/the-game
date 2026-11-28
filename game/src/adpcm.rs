//! IMA ADPCM: 4 bits per sample, decoded with a few adds and shifts. Also
//! used by `build.rs` to encode, so both sides stay in step.

const STEPS: [i32; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408, 449,
    494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066, 2272,
    2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630, 9493,
    10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];
const INDEX_CHANGE: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];

/// Decoder (and encoder) state. Every sound starts from the default.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct State {
    predictor: i32,
    index: i32,
}

impl State {
    /// Applies a 4-bit code, returns the sample.
    pub fn decode(&mut self, code: u8) -> i16 {
        let step = STEPS[self.index as usize];
        let mut diff = step >> 3;
        if code & 4 != 0 {
            diff += step;
        }
        if code & 2 != 0 {
            diff += step >> 1;
        }
        if code & 1 != 0 {
            diff += step >> 2;
        }
        if code & 8 != 0 {
            diff = -diff;
        }
        self.predictor = (self.predictor + diff).clamp(i16::MIN.into(), i16::MAX.into());
        self.index = (self.index + INDEX_CHANGE[usize::from(code & 7)]).clamp(0, 88);
        self.predictor as i16
    }

    /// The code that gets closest to `sample`; updates the state like
    /// [`State::decode`] will.
    #[allow(dead_code)] // used by build.rs
    pub fn encode(&mut self, sample: i16) -> u8 {
        let step = STEPS[self.index as usize];
        let mut diff = i32::from(sample) - self.predictor;
        let mut code = 0;
        if diff < 0 {
            code = 8;
            diff = -diff;
        }
        if diff >= step {
            code |= 4;
            diff -= step;
        }
        if diff >= step >> 1 {
            code |= 2;
            diff -= step >> 1;
        }
        if diff >= step >> 2 {
            code |= 1;
        }
        self.decode(code);
        code
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_follows_the_signal() {
        let input: Vec<i16> = (0..2000)
            .map(|i| ((i as f32 * 0.05).sin() * 12000.0) as i16)
            .collect();
        let (mut enc, mut dec) = (State::default(), State::default());
        let output: Vec<i16> = input.iter().map(|&s| dec.decode(enc.encode(s))).collect();
        // After a short start-up the error stays small.
        let worst = input[200..]
            .iter()
            .zip(&output[200..])
            .map(|(a, b)| (i32::from(*a) - i32::from(*b)).abs())
            .max()
            .unwrap();
        assert!(worst < 600, "error {worst}");
    }
}
