//! The wind: one long recording, made here, that loops without a seam.
//!
//! It is synthesised rather than downloaded: a low body with a wide band of moving air over it, and
//! just enough of the top to feel cold — a storm heard from inside a room rather than a whistle in
//! the eaves. The band that moves is deliberately wide and low: a narrow one rings like a note and
//! turns the wind into an owl, which is exactly what ambient wind must not do. It is made periodic
//! (its gusts complete whole cycles inside the recording) and crossfaded end into start, so a pad
//! that loops it can play for a whole song without a click. The file is written once and then it is
//! an ordinary sample like any other.

use std::path::{Path, PathBuf};

/// Sample rate of the recording: the session's own, so nothing has to be resampled.
pub const RATE: u32 = 48_000;
/// How long it is. Long enough that its gusts do not read as a loop over a song.
pub const SECONDS: f32 = 32.0;
/// Length of the crossfade that makes the end meet the start.
const FADE_SECONDS: f32 = 2.0;
/// Name of the recording inside the Live folder.
pub const FILE: &str = "wind.wav";
/// Which wind the recording holds. Bumped when the sound itself changes, so a machine that already
/// has an older wind makes this one instead of keeping it.
const VERSION: &str = "snowstorm-3";
/// Where [`VERSION`] is kept, beside the recording.
const STAMP: &str = "wind.version";

/// The wind file, made on first use and remade when the wind itself changes. The flag says the
/// recording was written now, so a decode of the old one can be dropped.
pub fn ensure(dir: &Path) -> Result<(PathBuf, bool), String> {
    let path = dir.join(FILE);
    let stamp = dir.join(STAMP);
    let current = std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == VERSION);
    if path.exists() && current {
        return Ok((path, false));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&path, wav()).map_err(|e| format!("{}: {e}", path.display()))?;
    let _ = std::fs::write(&stamp, format!("{VERSION}\n"));
    Ok((path, true))
}

/// A 16-bit stereo WAV of the wind, seamless from its end back to its start.
pub fn wav() -> Vec<u8> {
    let tau = std::f32::consts::TAU;
    let rate = RATE as usize;
    let len = (RATE as f32 * SECONDS) as usize;
    let fade = (RATE as f32 * FADE_SECONDS) as usize;
    let span = SECONDS;
    let mut channels = [vec![0.0f32; len + fade], vec![0.0f32; len + fade]];
    for (side, samples) in channels.iter_mut().enumerate() {
        // A different noise stream per side, so the wind has width without being a copy.
        let mut noise = Noise::new(0x9E37_79B9 ^ (side as u32).wrapping_mul(0x85EB_CA6B));
        let phase = side as f32 * 1.9;
        // The storm's weight: the deep end it is felt in before it is heard as air. Only a little of
        // the very top is kept, just enough for it to feel cold rather than warm.
        // The body is two poles: one leaves a long tail above it, and a tail is what makes wind
        // hiss instead of sit under a song.
        let (mut deep, mut body, mut body2, mut top) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let deep_coef = 1.0 - (-tau * 95.0 / rate as f32).exp();
        let body_coef = 1.0 - (-tau * 480.0 / rate as f32).exp();
        let top_coef = 1.0 - (-tau * 4_500.0 / rate as f32).exp();
        // The whoosh: air moving over the body. Two gentle low-passes, not a resonance — a narrow
        // band rings like a note, an owl in the wind, instead of sounding like air.
        let (mut air, mut air2) = (0.0f32, 0.0f32);
        for (i, out) in samples.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let white = noise.next();
            // Gusts: slow sines that finish whole cycles inside the recording (so the loop has no
            // step in its own movement), so the air swells and falls away over several seconds.
            let swell = 0.5 + 0.5 * (tau * t * 4.0 / span + phase).sin();
            let drift = 0.5 + 0.5 * (tau * t * 9.0 / span + phase * 0.6).sin();
            let gust = (0.30 + 0.70 * swell * swell.sqrt()) * (0.86 + 0.14 * drift);
            // The air's corner opens as a gust arrives and closes in the lulls: the surface of the
            // storm moves with it, and nothing above it is left to whistle.
            let corner = 300.0 + 550.0 * swell;
            let coef = 1.0 - (-tau * corner / rate as f32).exp();
            air += (white - air) * coef;
            air2 += (air - air2) * coef;
            deep += (white - deep) * deep_coef;
            body += (white - body) * body_coef;
            body2 += (body - body2) * body_coef;
            top += (white - top) * top_coef;
            *out = 0.55 * air2 * gust + 9.0 * body2 * (0.2 + 0.8 * gust) + 0.8 * deep * (0.45 + 0.55 * gust) + 0.012 * (white - top);
        }
    }
    // The recording's own tail fills its first frames, so the last frame runs into the first.
    for c in &mut channels {
        for i in 0..fade {
            let w = i as f32 / fade as f32;
            c[i] = c[i] * w + c[len + i] * (1.0 - w);
        }
        c.truncate(len);
    }
    // Level: an ambience that can sit under a song.
    let peak = channels.iter().flat_map(|c| c.iter()).fold(0.0f32, |m, x| m.max(x.abs()));
    let gain = if peak > 0.0 { 0.30 / peak } else { 0.0 };
    for c in &mut channels {
        for x in c.iter_mut() {
            *x *= gain;
        }
    }
    encode(&channels)
}

/// A 16-bit PCM WAV of planar channels at [`RATE`].
fn encode(channels: &[Vec<f32>]) -> Vec<u8> {
    let frames = channels.first().map_or(0, Vec::len);
    let bytes = frames * channels.len() * 2;
    let mut out = Vec::with_capacity(44 + bytes);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&((36 + bytes) as u32).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&(channels.len() as u16).to_le_bytes());
    out.extend_from_slice(&RATE.to_le_bytes());
    out.extend_from_slice(&(RATE * channels.len() as u32 * 2).to_le_bytes());
    out.extend_from_slice(&(channels.len() as u16 * 2).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&(bytes as u32).to_le_bytes());
    for i in 0..frames {
        for c in channels {
            let v = c.get(i).copied().unwrap_or(0.0).clamp(-1.0, 1.0);
            out.extend_from_slice(&((v * 32_767.0) as i16).to_le_bytes());
        }
    }
    out
}

/// A small, fast, perfectly reproducible noise source (one per side, so the wind is wide).
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Noise(seed | 1)
    }

    fn next(&mut self) -> f32 {
        // xorshift32: the same file every time, on every machine.
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        // −1..1
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

#[cfg(test)]
mod tests {
    use super::{FADE_SECONDS, RATE, SECONDS, encode, ensure, wav};

    /// Side 0 of a WAV made by [`wav`], in −1..1, and how many frames it holds.
    fn side(bytes: &[u8]) -> (Vec<f32>, usize) {
        let data = &bytes[44..];
        let frames = data.len() / 4;
        let at = |frame: usize| i16::from_le_bytes([data[frame * 4], data[frame * 4 + 1]]) as f32 / 32_767.0;
        ((0..frames).map(at).collect(), frames)
    }

    /// The loop has no seam: what the recording ends on runs into what it starts with, and the
    /// step is far below anything an ear or a speaker would click on.
    #[test]
    fn the_wind_loops_without_a_seam() {
        let bytes = wav();
        assert_eq!(&bytes[..4], b"RIFF");
        let data = &bytes[44..];
        let frames = data.len() / 4;
        assert_eq!(frames, (RATE as f32 * SECONDS) as usize, "the whole recording, at its rate");
        // Interleaved stereo 16-bit: read the first and last frame of each side.
        let at =
            |frame: usize, side: usize| i16::from_le_bytes([data[(frame * 4 + side * 2) as usize], data[(frame * 4 + side * 2 + 1) as usize]]) as f32;
        for side in 0..2 {
            let (start, end) = (at(0, side), at(frames - 1, side));
            assert!((start - end).abs() < 1_500.0, "side {side}: {end} runs into {start}");
        }
        // It is audible (not silence) without being a full-scale hit.
        let peak = (0..frames).flat_map(|f| [at(f, 0), at(f, 1)]).fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 6_000.0 && peak < 33_000.0, "peak {peak}");
        assert!(FADE_SECONDS > 0.0);
    }

    /// It is air and not a whistle, and it whooshes: the weight is down low, almost nothing sits up
    /// top to ring like a note, and half-second windows differ by a lot, so the air swells and
    /// falls away instead of sitting at one level.
    #[test]
    fn the_wind_is_ambient_and_whooshes() {
        let (samples, frames) = side(&wav());
        let rms_of = |energy: f64, n: usize| (energy / n.max(1) as f64).sqrt() as f32;
        let total = rms_of(samples.iter().map(|x| f64::from(x * x)).sum(), samples.len());
        // The same noise below 300 Hz, and what is left of it above 2 kHz.
        let (mut low_lp, mut high_lp) = (0.0f32, 0.0f32);
        let (low_coef, high_coef) = (
            1.0 - (-std::f32::consts::TAU * 300.0 / RATE as f32).exp(),
            1.0 - (-std::f32::consts::TAU * 2_000.0 / RATE as f32).exp(),
        );
        let (mut low_energy, mut high_energy) = (0.0f64, 0.0f64);
        for &x in &samples {
            low_lp += (x - low_lp) * low_coef;
            high_lp += (x - high_lp) * high_coef;
            low_energy += f64::from(low_lp * low_lp);
            high_energy += f64::from((x - high_lp) * (x - high_lp));
        }
        let low = rms_of(low_energy, samples.len());
        let high = rms_of(high_energy, samples.len());
        assert!(low > high * 3.0, "bassy: {low} down low against {high} up top");
        assert!(high < total * 0.25, "and not screechy: {high} up top of {total} in all");
        let window = RATE as usize / 2;
        let rms: Vec<f32> = (0..frames / window)
            .map(|w| {
                let start = w * window;
                (samples[start..start + window].iter().map(|x| x * x).sum::<f32>() / window as f32).sqrt()
            })
            .collect();
        let loud = rms.iter().copied().fold(0.0f32, f32::max);
        let quiet = rms.iter().copied().fold(f32::MAX, f32::min);
        assert!(loud > quiet * 2.5, "gusts: {loud} against {quiet}");
    }

    /// An older wind on disk is remade — once — so a show built on it hears the storm instead.
    #[test]
    fn an_older_wind_is_remade_once() {
        let dir = std::env::temp_dir().join(format!("wind-version-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("wind.wav"), b"old").unwrap();
        let (path, remade) = ensure(&dir).expect("the wind is made");
        assert_eq!(path, dir.join("wind.wav"));
        assert!(remade, "no stamp: the recording is written again");
        assert_eq!(&std::fs::read(&path).unwrap()[..4], b"RIFF");
        assert!(!ensure(&dir).expect("kept").1, "and from then on it is kept");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A recording with no channels is still a valid, empty WAV header rather than a panic.
    #[test]
    fn an_empty_recording_encodes() {
        let bytes = encode(&[Vec::new()]);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(bytes.len(), 44);
    }
}
