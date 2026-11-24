//! The wind: one long recording, made here, that loops without a seam.
//!
//! It is synthesised rather than downloaded: a low body with a wide band of moving air over it, and
//! just enough of the top to feel cold — a storm heard from inside a room rather than a whistle in
//! the eaves. The band that moves is deliberately wide and low: a narrow one rings like a note and
//! turns the wind into an owl, which is exactly what ambient wind must not do. It is made periodic
//! (its gusts complete whole cycles inside the recording) and crossfaded end into start, so a pad
//! that loops it can play for a whole song without a click. The file is written once and then it is
//! an ordinary sample like any other.
//!
//! Under every one of them is a quieter whoosh of its own: wind right at the ear, fluttering as
//! turbulence does, crossing from the right ear to the left and back over the loop.
//!
//! Beside the wind its pads play, there are a few variations ([`FLAVOURS`]) in their own files: the
//! same storm calmer and further away, deeper and heavier, with more air, and a snowstorm that fills
//! the room instead of sitting behind it. They are made to be compared by ear, and nothing that uses
//! the wind is changed by making them.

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
const VERSION: &str = "snowstorm-6";
/// Where [`VERSION`] is kept, beside the recording.
const STAMP: &str = "wind.version";
/// The variations' own stamp, and its version.
const VARIANTS_STAMP: &str = "wind-variants.version";
const VARIANTS_VERSION: &str = "7";
/// The variations, by file name inside the Live folder.
pub const CALM: &str = "wind-calm.wav";
pub const DEEP: &str = "wind-deep.wav";
pub const AIR: &str = "wind-air.wav";
pub const SNOWSTORM: &str = "wind-snowstorm.wav";

/// One wind: how much weight, how much air, how fast it gusts, and how much of it moves across the
/// ears. The main recording's numbers are [`WIND`].
#[derive(Debug, Clone, Copy)]
pub struct Flavour {
    /// The recording's file name in the Live folder, and the label it is offered under.
    pub file: &'static str,
    pub label: &'static str,
    /// The moving air: its corner at the lull and at the rush, and how loud it is.
    air_lull: f32,
    air_rush: f32,
    air_gain: f32,
    /// The body: its corner, and how loud it is (a lower corner needs more gain to be heard).
    body_hz: f32,
    body_gain: f32,
    /// The deep bed under everything.
    deep_hz: f32,
    deep_gain: f32,
    /// The top kept for cold.
    top_hz: f32,
    top_gain: f32,
    /// Cycles of swell and of drift over the whole recording.
    swell: f32,
    drift: f32,
    /// The gust's floor: how quiet a lull gets.
    floor: f32,
    /// The peak the finished recording is normalised to.
    level: f32,
    /// A whoosh of its own, crossing from the right ear to the left, as a share of the wind's own
    /// level in the ear it is in.
    pan: f32,
    /// That whoosh's own shape: how open its breath is at the ear, how far down its rumble is cut,
    /// how many times it crosses the ears over the recording, and how fast it flutters inside a
    /// gust. A tall, fast one is a draught past the ear; a wide, slow one surrounds it.
    whoosh_hz: f32,
    whoosh_low_hz: f32,
    whoosh_cycles: f32,
    whoosh_flutter: f32,
    /// How far the two sides gust apart. A wide one is a big stereo picture, but it also hides a
    /// sound that moves across the middle, so the variations keep it lower than the wind does.
    spread: f32,
}

/// The wind a pad plays: what the storm has been since it was made ambient and low.
pub const WIND: Flavour = Flavour {
    file: FILE,
    label: "Wind",
    air_lull: 300.0,
    air_rush: 850.0,
    air_gain: 0.55,
    body_hz: 480.0,
    body_gain: 9.0,
    deep_hz: 95.0,
    deep_gain: 0.80,
    top_hz: 4_500.0,
    top_gain: 0.012,
    swell: 4.0,
    drift: 9.0,
    floor: 0.30,
    level: 0.30,
    // The whoosh at the ear is in the wind itself too, well under it: the storm it was before, with
    // air crossing from the right to the left behind it. It is matched in level to the storm's own
    // weight, so adding it leaves the recording as heavy as it was without it.
    pan: 0.12,
    spread: 1.0,
    whoosh_hz: 2_600.0,
    whoosh_low_hz: 220.0,
    whoosh_cycles: 2.0,
    whoosh_flutter: 1.0,
};

/// A snowstorm rather than a draught: the wind it plays is the same one, but bigger and moving round
/// the room instead of sitting behind it. The air is wide open rather than banded, so it roars
/// through the middle instead of hissing at the top, the gusts take longer to come and go, and the
/// whoosh at the ear is a great deal more of it — wide, slow, and close enough to be felt in the
/// room rather than heard as a flutter.
pub const STORM: Flavour = Flavour {
    file: SNOWSTORM,
    label: "Snowstorm",
    air_lull: 320.0,
    air_rush: 2_600.0,
    air_gain: 1.05,
    body_hz: 440.0,
    body_gain: 10.5,
    deep_hz: 72.0,
    deep_gain: 1.7,
    top_hz: 5_200.0,
    top_gain: 0.012,
    swell: 2.0,
    drift: 6.0,
    floor: 0.22,
    level: 0.33,
    pan: 0.40,
    spread: 0.8,
    whoosh_hz: 3_600.0,
    whoosh_low_hz: 140.0,
    whoosh_cycles: 3.0,
    whoosh_flutter: 0.5,
};

/// The variations offered beside the wind, each in its own file.
pub const FLAVOURS: [Flavour; 4] = [
    // Calmer and further away: darker, steadier, quieter, and mostly air that moves.
    Flavour {
        file: CALM,
        label: "Calmer",
        air_lull: 160.0,
        air_rush: 460.0,
        air_gain: 1.0,
        body_hz: 330.0,
        body_gain: 12.0,
        deep_hz: 85.0,
        deep_gain: 0.7,
        top_hz: 3_000.0,
        top_gain: 0.004,
        swell: 3.0,
        drift: 7.0,
        floor: 0.45,
        level: 0.22,
        pan: 0.40,
        spread: 0.35,
        whoosh_hz: 2_600.0,
        whoosh_low_hz: 220.0,
        whoosh_cycles: 2.0,
        whoosh_flutter: 1.0,
    },
    // Deeper and heavier: the weight of the storm, with less of it moving up top.
    Flavour {
        file: DEEP,
        label: "Deeper",
        air_lull: 120.0,
        air_rush: 380.0,
        air_gain: 1.0,
        body_hz: 250.0,
        body_gain: 18.0,
        deep_hz: 58.0,
        deep_gain: 2.4,
        top_hz: 2_600.0,
        top_gain: 0.003,
        swell: 3.0,
        drift: 6.0,
        floor: 0.38,
        level: 0.32,
        pan: 0.30,
        spread: 0.35,
        whoosh_hz: 2_600.0,
        whoosh_low_hz: 220.0,
        whoosh_cycles: 2.0,
        whoosh_flutter: 1.0,
    },
    // A bit more air: the same weight, with more of the cold moving over it.
    Flavour {
        file: AIR,
        label: "More air",
        air_lull: 420.0,
        air_rush: 1_500.0,
        air_gain: 2.5,
        body_hz: 620.0,
        body_gain: 8.0,
        deep_hz: 90.0,
        deep_gain: 0.5,
        top_hz: 6_000.0,
        top_gain: 0.05,
        swell: 4.0,
        drift: 10.0,
        floor: 0.30,
        level: 0.30,
        pan: 0.45,
        spread: 0.35,
        whoosh_hz: 2_600.0,
        whoosh_low_hz: 220.0,
        whoosh_cycles: 2.0,
        whoosh_flutter: 1.0,
    },
    STORM,
];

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

/// The variations' files, made once. They stand apart from the wind every pad plays: a show is not
/// touched by making them, and nothing here overwrites `wind.wav`.
pub fn variants(dir: &Path) -> Result<Vec<(&'static Flavour, PathBuf)>, String> {
    let stamp = dir.join(VARIANTS_STAMP);
    let current = std::fs::read_to_string(&stamp).is_ok_and(|s| s.trim() == VARIANTS_VERSION);
    let complete = FLAVOURS.iter().all(|f| dir.join(f.file).exists());
    if !current || !complete {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for flavour in &FLAVOURS {
            let path = dir.join(flavour.file);
            std::fs::write(&path, render(flavour)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        let _ = std::fs::write(&stamp, format!("{VARIANTS_VERSION}\n"));
    }
    Ok(FLAVOURS.iter().map(|f| (f, dir.join(f.file))).collect())
}

/// One variation by its file name, made if it is not there yet.
pub fn variant(dir: &Path, file: &str) -> Result<Option<(&'static Flavour, PathBuf)>, String> {
    Ok(variants(dir)?.into_iter().find(|(f, _)| f.file == file))
}

/// A 16-bit stereo WAV of the wind, seamless from its end back to its start.
pub fn wav() -> Vec<u8> {
    render(&WIND)
}

/// A 16-bit stereo WAV of one wind, seamless from its end back to its start.
fn render(f: &Flavour) -> Vec<u8> {
    let tau = std::f32::consts::TAU;
    let rate = RATE as usize;
    let len = (RATE as f32 * SECONDS) as usize;
    let fade = (RATE as f32 * FADE_SECONDS) as usize;
    let span = SECONDS;
    let mut channels = [vec![0.0f32; len + fade], vec![0.0f32; len + fade]];
    for (side, samples) in channels.iter_mut().enumerate() {
        // A different noise stream per side, so the wind has width without being a copy.
        let mut noise = Noise::new(0x9E37_79B9 ^ (side as u32).wrapping_mul(0x85EB_CA6B));
        let phase = side as f32 * 1.9 * f.spread;
        // The storm's weight: the deep end it is felt in before it is heard as air. Only a little of
        // the very top is kept, just enough for it to feel cold rather than warm. The body is two
        // poles: one leaves a long tail above it, and a tail is what makes wind hiss.
        let (mut deep, mut body, mut body2, mut top) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let deep_coef = 1.0 - (-tau * f.deep_hz / rate as f32).exp();
        let body_coef = 1.0 - (-tau * f.body_hz / rate as f32).exp();
        let top_coef = 1.0 - (-tau * f.top_hz / rate as f32).exp();
        // The whoosh: air moving over the body. Two gentle low-passes, not a resonance — a narrow
        // band rings like a note, an owl in the wind, instead of sounding like air.
        let (mut air, mut air2) = (0.0f32, 0.0f32);
        for (i, out) in samples.iter_mut().enumerate() {
            let t = i as f32 / rate as f32;
            let white = noise.next();
            // Gusts: slow sines that finish whole cycles inside the recording (so the loop has no
            // step in its own movement), so the air swells and falls away over several seconds.
            let swell = 0.5 + 0.5 * (tau * t * f.swell / span + phase).sin();
            let drift = 0.5 + 0.5 * (tau * t * f.drift / span + phase * 0.6).sin();
            let gust = (f.floor + (1.0 - f.floor) * swell * swell.sqrt()) * (0.86 + 0.14 * drift);
            // The air's corner opens as a gust arrives and closes in the lulls: the surface of the
            // storm moves with it, and nothing above it is left to whistle.
            let coef = 1.0 - (-tau * (f.air_lull + (f.air_rush - f.air_lull) * swell) / rate as f32).exp();
            air += (white - air) * coef;
            air2 += (air - air2) * coef;
            deep += (white - deep) * deep_coef;
            body += (white - body) * body_coef;
            body2 += (body - body2) * body_coef;
            top += (white - top) * top_coef;
            *out = f.air_gain * air2 * gust
                + f.body_gain * body2 * (0.2 + 0.8 * gust)
                + f.deep_gain * deep * (0.45 + 0.55 * gust)
                + f.top_gain * (white - top);
        }
    }
    if f.pan > 0.0 {
        // A whoosh of its own, kept under the wind: wind right at the ear, crossing from the right
        // to the left, so the storm has somewhere it is going instead of sitting in the middle.
        let layer = pan_layer(len + fade, f);
        let wind_rms = (channels.iter().flat_map(|c| c.iter()).map(|x| x * x).sum::<f32>() / (channels[0].len() * 2) as f32).sqrt();
        let layer_rms = (layer.iter().map(|x| x * x).sum::<f32>() / layer.len() as f32).sqrt();
        let scale = if layer_rms > 0.0 { f.pan * wind_rms / layer_rms } else { 0.0 };
        for (i, value) in layer.into_iter().enumerate() {
            // Right at the start of the recording, left at its middle, back again: a whole cycle, so
            // the loop has no jump in where the air is.
            let angle = (0.5 + 0.5 * (tau * i as f32 / rate as f32 / span).cos()) * std::f32::consts::FRAC_PI_2;
            let value = value * scale;
            channels[0][i] += value * angle.cos();
            channels[1][i] += value * angle.sin();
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
    let gain = if peak > 0.0 { f.level / peak } else { 0.0 };
    for c in &mut channels {
        for x in c.iter_mut() {
            *x *= gain;
        }
    }
    encode(&channels)
}

/// The whoosh that crosses the ears: air close by, fluttering the way turbulence does. Not one
/// smooth swell — the ragged push of wind right at the ear, with the distance (its rumble) taken
/// out and only the breath of it kept. How open that breath is, how far down the rumble is cut, how
/// often it crosses the ears and how fast it flutters are the flavour's own.
fn pan_layer(len: usize, f: &Flavour) -> Vec<f32> {
    let tau = std::f32::consts::TAU;
    let rate = RATE as usize;
    let span = SECONDS;
    let mut noise = Noise::new(0x51ED_2701);
    let mut out = vec![0.0f32; len];
    let (mut rumble, mut air, mut air2) = (0.0f32, 0.0f32, 0.0f32);
    let rumble_coef = 1.0 - (-tau * f.whoosh_low_hz / rate as f32).exp();
    // Air, not hiss: two gentle low-passes keep it to the body of a breath, with nothing sharp left
    // on top of it to scratch at the ear.
    let breath_coef = 1.0 - (-tau * f.whoosh_hz / rate as f32).exp();
    for (i, out) in out.iter_mut().enumerate() {
        let t = i as f32 / rate as f32;
        let white = noise.next();
        // It arrives as the recording starts and comes back as it turns round, so the whoosh is
        // loudest exactly where it is most to one side.
        let swell = 0.5 + 0.5 * (tau * t * f.whoosh_cycles / span).cos();
        // Turbulence rather than a tremolo: three fast sines whose whole cycles fit the recording,
        // so the flutter is ragged and the loop still closes without a step.
        let flutter = 0.62
            + 0.20 * (tau * t * 96.0 * f.whoosh_flutter / span + 0.7).sin()
            + 0.12 * (tau * t * 224.0 * f.whoosh_flutter / span + 2.1).sin()
            + 0.06 * (tau * t * 380.0 * f.whoosh_flutter / span).sin();
        rumble += (white - rumble) * rumble_coef;
        let breath = white - rumble;
        air += (breath - air) * breath_coef;
        air2 += (air - air2) * breath_coef;
        *out = air2 * (0.25 + 0.75 * swell) * flutter;
    }
    out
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
    use super::{AIR, CALM, DEEP, FADE_SECONDS, FLAVOURS, RATE, SECONDS, SNOWSTORM, STORM, WIND, encode, ensure, render, variants, wav};

    /// One side of a WAV made here, in −1..1, and how many frames it holds.
    fn channel(bytes: &[u8], ch: usize) -> (Vec<f32>, usize) {
        let data = &bytes[44..];
        let frames = data.len() / 4;
        let at = |frame: usize| i16::from_le_bytes([data[frame * 4 + ch * 2], data[frame * 4 + ch * 2 + 1]]) as f32 / 32_767.0;
        ((0..frames).map(at).collect(), frames)
    }

    fn side(bytes: &[u8]) -> (Vec<f32>, usize) {
        channel(bytes, 0)
    }

    fn temp(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("wind-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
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
        // The whoosh at the ear is in it too, and stays under it.
        assert!(super::WIND.pan > 0.0 && super::WIND.pan < 0.30, "the wind carries the whoosh: {}", super::WIND.pan);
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

    /// The variations are their own files, kept apart from the wind the pads play, and they are the
    /// winds they claim to be: the deep one carries more weight down low than the airy one, and the
    /// airy one keeps more of the top. Each also carries the background whoosh that starts on the
    /// right and ends on the left.
    #[test]
    fn the_variations_are_separate_and_sound_as_named() {
        let dir = temp("variants");
        let made = variants(&dir).expect("the variations are made");
        assert_eq!(made.len(), 4);
        let bands = |file: &str| {
            let bytes = std::fs::read(dir.join(file)).expect("the recording");
            let (samples, _) = side(&bytes);
            let (mut low_lp, mut high_lp) = (0.0f32, 0.0f32);
            let (low_coef, high_coef) = (
                1.0 - (-std::f32::consts::TAU * 300.0 / RATE as f32).exp(),
                1.0 - (-std::f32::consts::TAU * 2_000.0 / RATE as f32).exp(),
            );
            let (mut low, mut high) = (0.0f64, 0.0f64);
            for &x in &samples {
                low_lp += (x - low_lp) * low_coef;
                high_lp += (x - high_lp) * high_coef;
                low += f64::from(low_lp * low_lp);
                high += f64::from((x - high_lp) * (x - high_lp));
            }
            let low = (low / samples.len() as f64).sqrt();
            let high = (high / samples.len() as f64).sqrt();
            (low, high)
        };
        let (calm_low, calm_high) = bands(CALM);
        let (deep_low, _) = bands(DEEP);
        let (air_low, air_high) = bands(AIR);
        assert!(deep_low > air_low, "deeper carries more weight: {deep_low} against {air_low}");
        assert!(air_high > calm_high, "more air keeps more of the top: {air_high} against {calm_high}");
        assert!(calm_low < deep_low && calm_high < air_high, "the calm one is the far one");
        assert!(!dir.join("wind.wav").exists(), "the pads' own wind is not written here");
        // The background whoosh crosses the ears: right at the start, left at the middle. It is
        // measured against the same wind with no whoosh at all, so the movement is what is read and
        // not the difference between two noise streams.
        let mut still = FLAVOURS[2];
        still.pan = 0.0;
        let (still_left, _) = channel(&render(&still), 0);
        let (still_right, _) = channel(&render(&still), 1);
        let bytes = std::fs::read(dir.join(AIR)).expect("the recording");
        let (left, _) = channel(&bytes, 0);
        let (right, _) = channel(&bytes, 1);
        let rms = |c: &[f32], from: usize, to: usize| (c[from..to].iter().map(|x| x * x).sum::<f32>() / (to - from) as f32).sqrt();
        let start = RATE as usize * 3 / 2;
        let middle = RATE as usize * 14;
        let span = RATE as usize * 2;
        let balance = |l: &[f32], r: &[f32], from: usize, to: usize| rms(r, from, to) / rms(l, from, to);
        assert!(
            balance(&left, &right, 0, start) > balance(&still_left, &still_right, 0, start) * 1.08,
            "it starts on the right: {} against {}",
            balance(&left, &right, 0, start),
            balance(&still_left, &still_right, 0, start)
        );
        assert!(
            balance(&right, &left, middle, middle + span) > balance(&still_right, &still_left, middle, middle + span) * 1.08,
            "and crosses to the left: {} against {}",
            balance(&right, &left, middle, middle + span),
            balance(&still_right, &still_left, middle, middle + span)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The whoosh is wind at the ear: it flutters inside a single second the way broken-up air does,
    /// and it has no rumble under it — the rumble is what makes wind sound far away.
    #[test]
    fn the_whoosh_is_wind_at_the_ear() {
        let layer = super::pan_layer(RATE as usize * 4, &WIND);
        let step = RATE as usize / 50;
        let at = |from: usize| (layer[from..from + step].iter().map(|x| x * x).sum::<f32>() / step as f32).sqrt();
        let rms: Vec<f32> = (0..RATE as usize / step).map(|w| at(w * step)).collect();
        let loud = rms.iter().copied().fold(0.0f32, f32::max);
        let quiet = rms.iter().copied().fold(f32::MAX, f32::min);
        assert!(loud > quiet * 2.0, "it flutters inside a second: {loud} against {quiet}");
        let mut lp = 0.0f32;
        let coef = 1.0 - (-std::f32::consts::TAU * 180.0 / RATE as f32).exp();
        let (mut low, mut all) = (0.0f64, 0.0f64);
        for &x in &layer {
            lp += (x - lp) * coef;
            low += f64::from(lp * lp);
            all += f64::from(x * x);
        }
        assert!((low / all).sqrt() < 0.35, "close air, not a rumble: {}", (low / all).sqrt());
    }

    /// The snowstorm is the bigger of the two: more of it is air moving above the body than the wind
    /// has, its whoosh crosses the ears much further, and it is still a storm rather than a hiss.
    #[test]
    fn the_snowstorm_is_bigger_than_the_wind() {
        let bands = |bytes: &[u8]| {
            let (samples, _) = side(bytes);
            let (mut low_lp, mut high_lp) = (0.0f32, 0.0f32);
            let (low_coef, high_coef) = (
                1.0 - (-std::f32::consts::TAU * 300.0 / RATE as f32).exp(),
                1.0 - (-std::f32::consts::TAU * 2_000.0 / RATE as f32).exp(),
            );
            let (mut low, mut high, mut all) = (0.0f64, 0.0f64, 0.0f64);
            for &x in &samples {
                low_lp += (x - low_lp) * low_coef;
                high_lp += (x - high_lp) * high_coef;
                low += f64::from(low_lp * low_lp);
                high += f64::from((x - high_lp) * (x - high_lp));
                all += f64::from(x * x);
            }
            let n = samples.len() as f64;
            ((low / n).sqrt() as f32, (high / n).sqrt() as f32, (all / n).sqrt() as f32)
        };
        let (_, wind_high, wind_all) = bands(&render(&WIND));
        let (storm_low, storm_high, storm_all) = bands(&render(&STORM));
        assert!(
            storm_high / storm_all > wind_high / wind_all * 1.15,
            "more of it is moving: {} of {} against {} of {}",
            storm_high,
            storm_all,
            wind_high,
            wind_all
        );
        assert!(storm_low > storm_high * 2.5, "and it is still a storm: {storm_low} down low against {storm_high} up top");
        assert!(storm_all > wind_all * 0.9, "with as much of it to hear: {storm_all} against {wind_all}");
        assert!(STORM.pan > WIND.pan * 2.0, "and its whoosh the bigger one: {} against {}", STORM.pan, WIND.pan);
    }

    /// Each variation is offered by name, and asking for one that is not there answers nothing.
    #[test]
    fn a_variation_is_found_by_its_file() {
        let dir = temp("variant");
        let (flavour, path) = super::variant(&dir, DEEP).expect("made").expect("found");
        assert_eq!(flavour.file, DEEP);
        assert!(path.exists());
        assert!(super::variant(&dir, "wind-nothing.wav").expect("made").is_none());
        assert_eq!(FLAVOURS.len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// An older wind on disk is remade — once — so a show built on it hears the storm instead.
    #[test]
    fn an_older_wind_is_remade_once() {
        let dir = temp("version");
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
