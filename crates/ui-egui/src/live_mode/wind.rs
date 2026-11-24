//! The wind: one long recording, made here, that loops without a seam.
//!
//! It is synthesised rather than downloaded: filtered noise, gusting slowly enough to sound like
//! air moving rather than a hiss, made periodic (its gusts complete whole cycles inside the
//! recording) and crossfaded end into start, so a pad that loops it can play for a whole song
//! without a click. The file is written once and then it is an ordinary sample like any other.

use std::path::{Path, PathBuf};

/// Sample rate of the recording: the session's own, so nothing has to be resampled.
pub const RATE: u32 = 48_000;
/// How long it is. Long enough that its gusts do not read as a loop over a song.
pub const SECONDS: f32 = 32.0;
/// Length of the crossfade that makes the end meet the start.
const FADE_SECONDS: f32 = 2.0;
/// Name of the recording inside the Live folder.
pub const FILE: &str = "wind.wav";

/// The wind file, made on first use.
pub fn ensure(dir: &Path) -> Result<PathBuf, String> {
    let path = dir.join(FILE);
    if path.exists() {
        return Ok(path);
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    std::fs::write(&path, wav()).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

/// A 16-bit stereo WAV of the wind, seamless from its end back to its start.
pub fn wav() -> Vec<u8> {
    let rate = RATE as usize;
    let len = (RATE as f32 * SECONDS) as usize;
    let fade = (RATE as f32 * FADE_SECONDS) as usize;
    let mut channels = [vec![0.0f32; len + fade], vec![0.0f32; len + fade]];
    for (side, samples) in channels.iter_mut().enumerate() {
        // A different noise stream per side, so the wind has width without being a copy.
        let mut noise = Noise::new(0x9E37_79B9 ^ (side as u32).wrapping_mul(0x85EB_CA6B));
        // Two gentle low-passes: air, not hiss.
        let (mut a, mut b) = (0.0f32, 0.0f32);
        let coef = 1.0 - (-std::f32::consts::TAU * 900.0 / rate as f32).exp();
        for (i, out) in samples.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let white = noise.next();
            a += (white - a) * coef;
            b += (a - b) * coef * 0.65;
            // Gusts: slow sines that finish whole cycles inside the recording, so the loop has
            // no step in its own movement.
            let span = SECONDS;
            let gust = 0.55
                + 0.2 * (std::f32::consts::TAU * t * 3.0 / span + side as f32 * 1.7).sin()
                + 0.13 * (std::f32::consts::TAU * t * 5.0 / span + side as f32 * 0.6).sin()
                + 0.07 * (std::f32::consts::TAU * t * 11.0 / span).sin();
            // A breath of moving air above the body, so it is heard as wind and not as rumble.
            let whistle = 0.06 * b * (std::f32::consts::TAU * t * 2.0 / span).cos();
            *out = (b * 3.4 + whistle) * gust.max(0.0);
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
    use super::{FADE_SECONDS, RATE, SECONDS, encode, wav};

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

    /// A recording with no channels is still a valid, empty WAV header rather than a panic.
    #[test]
    fn an_empty_recording_encodes() {
        let bytes = encode(&[Vec::new()]);
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(bytes.len(), 44);
    }
}
