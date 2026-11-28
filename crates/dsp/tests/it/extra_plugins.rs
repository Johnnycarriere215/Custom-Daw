//! The multi-voice pitch shifters and the extra mixing effects: each one has to do what its
//! controls promise on a known signal.

use std::f32::consts::TAU;

use soundcraft_dsp::{Plugin, create};

const SR: f32 = 48_000.0;
const BLOCK: usize = 512;

fn run(p: &mut dyn Plugin, input: Vec<Vec<f32>>) -> Vec<Vec<f32>> {
    let len = input[0].len();
    let ch = input.len();
    let mut out = vec![Vec::with_capacity(len); ch];
    let mut buf = vec![vec![0.0f32; BLOCK]; ch];
    let mut pos = 0;
    while pos < len {
        let n = BLOCK.min(len - pos);
        for c in 0..ch {
            buf[c][..n].copy_from_slice(&input[c][pos..pos + n]);
        }
        p.process(&mut buf, n);
        for c in 0..ch {
            out[c].extend_from_slice(&buf[c][..n]);
        }
        pos += n;
    }
    out
}

fn sine(freq: f32, amp: f32, len: usize) -> Vec<f32> {
    (0..len).map(|i| amp * (TAU * freq * i as f32 / SR).sin()).collect()
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

/// Energy at one frequency (Goertzel), normalised by length.
fn mag(x: &[f32], freq: f32) -> f32 {
    let c = 2.0 * (TAU * freq / SR).cos();
    let (mut s1, mut s2) = (0.0f32, 0.0f32);
    for &v in x {
        let s0 = v + c * s1 - s2;
        s2 = s1;
        s1 = s0;
    }
    ((s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0)).sqrt() / x.len().max(1) as f32
}

fn plugin(id: &str, params: &[(&str, f32)]) -> Box<dyn Plugin> {
    let mut p = create(id).unwrap_or_else(|| panic!("no plugin {id}"));
    p.prepare(SR, BLOCK, 2);
    for (k, v) in params {
        assert!(p.set_param(k, *v), "{id}: {k}");
    }
    // A host resets after loading an insert's saved settings, so the first sample already runs
    // with them instead of gliding from the defaults.
    p.reset();
    p
}

/// Past the shifter's window, so the sweep has settled before it is measured.
const SETTLED: f32 = 0.2;

fn settled(x: &[f32]) -> &[f32] {
    let skip = (SR * SETTLED) as usize;
    x.get(skip..).unwrap_or_default()
}

#[test]
fn the_pitch_glide_shifts_an_octave() {
    let mut p = plugin("pitch_glide", &[("from", 12.0), ("to", 12.0), ("pedal", 0.0), ("glide", 20.0)]);
    let input = vec![sine(440.0, 0.5, 48_000); 2];
    let out = run(p.as_mut(), input);
    let w = settled(&out[0]);
    let (up, at) = (mag(w, 880.0), mag(w, 440.0));
    assert!(up > 4.0 * at, "880 Hz {up} vs 440 Hz {at}");
}

#[test]
fn the_harmonizer_sounds_both_intervals() {
    let mut p = plugin("harmonizer", &[("interval1", -12.0), ("level1", 100.0), ("interval2", 7.0), ("level2", 100.0), ("mix", 100.0)]);
    let out = run(p.as_mut(), vec![sine(440.0, 0.4, 48_000); 2]);
    let w = settled(&out[0]);
    let (low, fifth, dry) = (mag(w, 220.0), mag(w, 659.26), mag(w, 440.0));
    assert!(low > 0.01 && fifth > 0.01, "octave {low}, fifth {fifth}");
    assert!(low > 2.0 * dry && fifth > 2.0 * dry, "dry {dry} leaks past the harmony");
}

#[test]
fn the_octaver_adds_an_octave_below() {
    let mut p = plugin("pitch_octaver", &[("sub", 100.0), ("up", 0.0), ("dry", 0.0)]);
    let out = run(p.as_mut(), vec![sine(440.0, 0.4, 48_000); 2]);
    let w = settled(&out[0]);
    let (sub, dry) = (mag(w, 220.0), mag(w, 440.0));
    assert!(sub > 4.0 * dry, "sub {sub} vs dry {dry}");
}

#[test]
fn the_microshift_widens_without_moving_the_pitch() {
    let mut p = plugin("pitch_detune", &[("spread", 25.0), ("width", 100.0), ("mix", 100.0)]);
    let out = run(p.as_mut(), vec![sine(440.0, 0.4, 96_000); 2]);
    let (l, r) = (settled(&out[0]), settled(&out[1]));
    let side: Vec<f32> = l.iter().zip(r).map(|(a, b)| a - b).collect();
    assert!(rms(&side) > 0.02, "the two channels are identical: {}", rms(&side));
    assert!(mag(l, 880.0) < 0.1 * mag(l, 440.0), "it shifted the pitch instead of doubling it");
}

#[test]
fn the_tremolo_pulses_the_level() {
    let mut p = plugin("tremolo", &[("rate", 5.0), ("depth", 100.0), ("shape", 0.0)]);
    let out = run(p.as_mut(), vec![sine(440.0, 0.5, 48_000); 2]);
    let w = settled(&out[0]);
    // 5 Hz on a 48 kHz tone is 9600 samples a cycle: look at ten windows of one cycle.
    let step = 960;
    let levels: Vec<f32> = w.chunks_exact(step).map(rms).collect();
    let lo = levels.iter().copied().fold(f32::INFINITY, f32::min);
    let hi = levels.iter().copied().fold(0.0f32, f32::max);
    assert!(hi > 0.3 && lo < 0.1 * hi, "level swings {lo}..{hi}");
}

#[test]
fn the_auto_filter_closes_on_a_high_tone() {
    let mut p = plugin("auto_filter", &[("source", 0.0), ("type", 0.0), ("center", 200.0), ("depth", 0.0), ("rate", 0.05), ("mix", 100.0)]);
    let input = vec![sine(6_000.0, 0.5, 48_000); 2];
    let out = run(p.as_mut(), input.clone());
    let before = rms(settled(&input[0]));
    let after = rms(settled(&out[0]));
    assert!(after < 0.2 * before, "6 kHz went from {before} to {after}");
}

#[test]
fn stereo_width_collapses_and_opens_the_image() {
    let mut narrow = plugin("stereo_width", &[("width", 0.0)]);
    let stereo = vec![sine(440.0, 0.4, 48_000), sine(660.0, 0.4, 48_000)];
    let out = run(narrow.as_mut(), stereo.clone());
    let diff: Vec<f32> = out[0].iter().zip(&out[1]).map(|(a, b)| a - b).collect();
    assert!(rms(&diff) < 0.01, "width 0 left a stereo image: {}", rms(&diff));

    let mut wide = plugin("stereo_width", &[("width", 200.0)]);
    let out = run(wide.as_mut(), stereo);
    let diff: Vec<f32> = out[0].iter().zip(&out[1]).map(|(a, b)| a - b).collect();
    assert!(rms(&diff) > 0.3, "width 200 did not widen: {}", rms(&diff));
}

/// A click train: one short burst every 100 ms.
fn clicks(len: usize) -> Vec<f32> {
    let mut v = vec![0.0; len];
    for start in (0..len).step_by(4_800) {
        for i in 0..240 {
            if let Some(slot) = v.get_mut(start + i) {
                *slot = (TAU * 1_000.0 * i as f32 / SR).sin() * (1.0 - i as f32 / 240.0) * 0.6;
            }
        }
    }
    v
}

#[test]
fn the_transient_shaper_moves_the_attack() {
    let input = vec![clicks(24_000); 2];
    let mut soft = plugin("transient_shaper", &[("attack", -100.0), ("sustain", 0.0), ("speed", 5.0)]);
    let mut hard = plugin("transient_shaper", &[("attack", 100.0), ("sustain", 0.0), ("speed", 5.0)]);
    let soft = run(soft.as_mut(), input.clone());
    let hard = run(hard.as_mut(), input);
    let start = rms(&soft[0][4_800..5_040]);
    let lifted = rms(&hard[0][4_800..5_040]);
    assert!(lifted > 1.2 * start, "attack boost {lifted} vs cut {start}");
}
