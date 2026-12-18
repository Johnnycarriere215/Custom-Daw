//! Built-in sounds, synthesised in code (no third-party media): an 808 drum kit, warm
//! "Butter Strings", and a set of synth one-shots. They are written as 16-bit stereo WAV files
//! into the shared Sound Library on first start, so the Browser has sounds ready to use offline.

use crate::library::{InstalledPack, InstalledSound};
use std::f32::consts::TAU;
use std::path::Path;

pub const PACK_ID: &str = "builtin-starter";
pub const PACK_NAME: &str = "Starter Sounds";
const SR: f32 = 44_100.0;

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

fn midi_hz(note: f32) -> f32 {
    440.0 * 2f32.powf((note - 69.0) / 12.0)
}

fn zeros(seconds: f32) -> (Vec<f32>, Vec<f32>) {
    let n = (seconds * SR) as usize;
    (vec![0.0; n], vec![0.0; n])
}

fn finish(l: &mut [f32], r: &mut [f32]) {
    let fade = (SR * 0.008) as usize;
    for buf in [l, r] {
        let n = buf.len();
        for i in 0..fade.min(n) {
            let g = i as f32 / fade as f32;
            buf[n - 1 - i] *= g;
        }
    }
}

fn saw_blep(phase: f32, dt: f32) -> f32 {
    let mut v = 2.0 * phase - 1.0;
    if phase < dt {
        let t = phase / dt;
        v -= t + t - t * t - 1.0;
    } else if phase > 1.0 - dt {
        let t = (phase - 1.0) / dt;
        v -= t * t + t + t + 1.0;
    }
    v
}

fn square_blep(phase: f32, dt: f32) -> f32 {
    let mut v = if phase < 0.5 { 1.0 } else { -1.0 };
    if phase < dt {
        let t = phase / dt;
        v += t + t - t * t - 1.0;
    } else if phase > 1.0 - dt {
        let t = (phase - 1.0) / dt;
        v -= t * t + t + t + 1.0;
    }
    if phase > 0.5 - dt && phase < 0.5 + dt {
        let t = (phase - 0.5) / dt;
        v += 2.0 * (t * t * 0.5 - t + 0.5) - 1.0;
    }
    v
}

fn lowpass(buf: &mut [f32], cutoff: f32) {
    let a = 1.0 - (-TAU * cutoff / SR).exp();
    let mut y = 0.0;
    for x in buf.iter_mut() {
        y += a * (*x - y);
        *x = y;
    }
}

fn highpass(buf: &mut [f32], cutoff: f32) {
    let a = 1.0 - (-TAU * cutoff / SR).exp();
    let mut y = 0.0;
    for x in buf.iter_mut() {
        y += a * (*x - y);
        *x -= y;
    }
}

fn drive(x: f32, amount: f32) -> f32 {
    (x * amount).tanh() / amount.tanh()
}

// ---- 808 drums ----

fn kick_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(0.9);
    let mut ph = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let f = 46.0 + 170.0 * (-t * 34.0).exp();
        ph = (ph + f / SR) % 1.0;
        let body = (TAU * ph).sin();
        let env = (-t * 5.2).exp();
        let click = if t < 0.004 { (1.0 - t / 0.004) * 0.4 } else { 0.0 };
        let v = drive(body * env * 0.9 + click, 2.2) * 0.78;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn snare_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(0.4);
    let mut rng = Rng(0x51a7_e123);
    let mut hp = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let n = rng.next();
        hp += 0.35 * (n - hp);
        let noise = (n - hp) * (-t * 20.0).exp();
        let tone = (TAU * 185.0 * t).sin() * (-t * 26.0).exp() * 0.45;
        let v = (noise * 0.55 + tone) * 0.8;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn clap_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(0.38);
    let mut rng = Rng(0xc1a9_5511);
    let mut lp = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let n = rng.next();
        lp += 0.5 * (n - lp);
        let band = n - lp;
        let mut env = (-t * 16.0).exp() * 0.9;
        for offset in [0.0f32, 0.010, 0.020, 0.031] {
            if t >= offset && t < offset + 0.012 {
                env += (1.0 - (t - offset) / 0.012) * 0.5;
            }
        }
        let v = band * env * 0.45;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn hat_808(open: bool) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(if open { 0.5 } else { 0.09 });
    let mut rng = Rng(if open { 0x0eae_2222 } else { 0xc105_ed11 });
    let mut prev = 0.0f32;
    let decay = if open { 8.0 } else { 65.0 };
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let n = rng.next();
        let hp = n - prev + 0.55 * prev;
        prev = n;
        let env = (-t * decay).exp();
        let v = hp * env * 0.32;
        l[i] = v;
        r[i] = v * 0.94;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn cowbell_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(0.35);
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let a = (TAU * 540.0 * t).sin().signum() * 0.5 + (TAU * 540.0 * t).sin() * 0.5;
        let b = (TAU * 800.0 * t).sin().signum() * 0.5 + (TAU * 800.0 * t).sin() * 0.5;
        let env = (-t * 11.0).exp() * (1.0 - (-t * 900.0).exp());
        let v = (a + b) * env * 0.24;
        l[i] = v;
        r[i] = v;
    }
    lowpass(&mut l, 4200.0);
    lowpass(&mut r, 4200.0);
    finish(&mut l, &mut r);
    (l, r)
}

fn tom_808(low: bool) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(if low { 0.55 } else { 0.42 });
    let (start, end) = if low { (150.0, 72.0) } else { (270.0, 150.0) };
    let mut ph = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let f = end + (start - end) * (-t * 22.0).exp();
        ph = (ph + f / SR) % 1.0;
        let v = (TAU * ph).sin() * (-t * 8.5).exp() * 0.7;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn rim_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(0.07);
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let v = ((TAU * 1700.0 * t).sin() * 0.6 + (TAU * 830.0 * t).sin() * 0.4) * (-t * 80.0).exp() * 0.55;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn crash_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.4);
    let mut rng = Rng(0xc2a5_7777);
    let mut rng2 = Rng(0x9191_aaaa);
    let mut prev = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let (n, m) = (rng.next(), rng2.next());
        let hp = n - prev;
        prev = n;
        let env = (-t * 3.0).exp();
        let shimmer = ((TAU * 5110.0 * t).sin() + (TAU * 6370.0 * t).sin()) * 0.12;
        l[i] = (hp * 0.3 + shimmer) * env * 0.42;
        r[i] = (m - m * 0.25 + shimmer * 0.8) * env * 0.38;
    }
    highpass(&mut l, 1200.0);
    highpass(&mut r, 1200.0);
    finish(&mut l, &mut r);
    (l, r)
}

fn ride_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.1);
    let freqs = [3240.0f32, 4560.0, 5890.0, 7110.0];
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let mut v = 0.0f32;
        for (k, f) in freqs.iter().enumerate() {
            v += (TAU * f * t * (1.0 + 0.0007 * k as f32)).sin();
        }
        let env = (-t * 4.2).exp();
        let hit = if t < 0.012 { 0.25 } else { 0.0 };
        l[i] = (v * 0.08 + hit) * env * 0.7;
        r[i] = (v * 0.095 + hit) * env * 0.65;
    }
    highpass(&mut l, 2000.0);
    highpass(&mut r, 2000.0);
    finish(&mut l, &mut r);
    (l, r)
}

fn conga_808() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(0.34);
    let mut ph = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let f = 235.0 + 75.0 * (-t * 35.0).exp();
        ph = (ph + f / SR) % 1.0;
        let v = (TAU * ph).sin() * (-t * 12.0).exp() * 0.65;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

// ---- Pitched instruments ----

fn strings(seconds: f32, attack: f32, release: f32, bright: f32) -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(seconds);
    let base = midi_hz(60.0);
    let detunes = [-11.0f32, -4.0, 4.0, 11.0];
    let mut phases = [0.0f32; 8];
    for (i, p) in phases.iter_mut().enumerate() {
        *p = i as f32 * 0.137;
    }
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let env = (t / attack).min(1.0) * ((seconds - t) / release).clamp(0.0, 1.0);
        let vib = 1.0 + 0.0035 * (TAU * 5.1 * t).sin();
        let mut vl = 0.0f32;
        let mut vr = 0.0f32;
        for (k, cents) in detunes.iter().enumerate() {
            let f = base * vib * 2f32.powf(cents / 1200.0);
            let dt = f / SR;
            // Left and right strings detune in opposite directions for width.
            phases[k * 2] = (phases[k * 2] + dt) % 1.0;
            phases[k * 2 + 1] = (phases[k * 2 + 1] + dt * 0.997) % 1.0;
            let swell = 0.75 + 0.25 * (TAU * (0.35 + 0.07 * k as f32) * t).sin();
            vl += saw_blep(phases[k * 2], dt) * swell;
            vr += saw_blep(phases[k * 2 + 1], dt) * swell;
        }
        l[i] = vl * env * 0.16;
        r[i] = vr * env * 0.16;
    }
    lowpass(&mut l, bright);
    lowpass(&mut r, bright * 1.08);
    lowpass(&mut l, bright * 1.25);
    lowpass(&mut r, bright * 1.25);
    (l, r)
}

fn butter_strings() -> (Vec<f32>, Vec<f32>) {
    strings(2.4, 0.14, 0.5, 2100.0)
}

fn butter_strings_short() -> (Vec<f32>, Vec<f32>) {
    strings(0.55, 0.02, 0.3, 2600.0)
}

fn warm_pad() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = strings(2.8, 0.45, 0.7, 1150.0);
    let mut rng = Rng(0x77aa_1122);
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let env = (t / 0.45).min(1.0) * ((2.8 - t) / 0.7).clamp(0.0, 1.0);
        let air = rng.next() * 0.008 * env;
        l[i] += air;
        r[i] -= air * 0.8;
    }
    (l, r)
}

fn neon_lead() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.4);
    let base = midi_hz(60.0);
    let mut ph1 = 0.0f32;
    let mut ph2 = 0.31f32;
    let mut lp = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let vib = 1.0 + 0.004 * (TAU * 5.6 * t).sin() * (t * 2.0).min(1.0);
        let f = base * vib;
        let dt = f / SR;
        ph1 = (ph1 + dt) % 1.0;
        ph2 = (ph2 + dt * 1.006) % 1.0;
        let osc = saw_blep(ph1, dt) * 0.55 + square_blep(ph2, dt * 1.006) * 0.45;
        let cutoff = 500.0 + 4200.0 * (-t * 5.0).exp();
        let a = 1.0 - (-TAU * cutoff / SR).exp();
        lp += a * (osc - lp);
        let amp = (t / 0.006).min(1.0) * (-t * 1.6).exp() * ((1.4 - t) / 0.15).clamp(0.0, 1.0);
        let v = drive(lp * amp * 0.65, 1.4) * 0.62;
        l[i] = v;
        r[i] = drive(lp * amp * 0.65, 1.4) * 0.58;
    }
    (l, r)
}

fn analog_brass() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.5);
    let base = midi_hz(60.0);
    let mut ph = [0.0f32; 4];
    let mut lp1 = 0.0f32;
    let mut lp2 = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let vib = 1.0 + 0.0025 * (TAU * 5.0 * t).sin() * (t / 0.3).min(1.0);
        let mut v = 0.0f32;
        for (k, cents) in [-9.0f32, -3.0, 3.0, 9.0].iter().enumerate() {
            let f = base * vib * 2f32.powf(cents / 1200.0);
            let dt = f / SR;
            ph[k] = (ph[k] + dt) % 1.0;
            v += saw_blep(ph[k], dt);
        }
        let cutoff = 350.0 + 2900.0 * (t / 0.09).min(1.0) * (1.0 - 0.35 * (t / 1.5).min(1.0));
        let a = 1.0 - (-TAU * cutoff / SR).exp();
        lp1 += a * (v - lp1);
        lp2 += a * (lp1 - lp2);
        let amp = (t / 0.07).min(1.0) * ((1.5 - t) / 0.25).clamp(0.0, 1.0) * (1.0 - 0.2 * t);
        let val = drive(lp2 * amp * 0.16, 1.3) * 0.66;
        l[i] = val;
        r[i] = val * 0.94;
    }
    (l, r)
}

fn glass_pluck() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.4);
    let base = midi_hz(60.0);
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let index = 2.8 * (-t * 7.0).exp() + 0.15;
        let m = (TAU * base * 2.0 * t).sin() * index;
        let car = (TAU * base * t + m).sin();
        let octave = (TAU * base * 2.0 * t + 0.4).sin() * 0.18 * (-t * 9.0).exp();
        let amp = (t / 0.003).min(1.0) * (-t * 3.4).exp() * ((1.4 - t) / 0.2).clamp(0.0, 1.0);
        let v = (car + octave) * amp * 0.55;
        l[i] = v;
        r[i] = (car * 0.92 + octave) * amp * 0.55;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn future_bass_chord() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.7);
    let chord = [0.0f32, 3.0, 7.0, 12.0];
    let detunes = [-13.0f32, -6.0, 0.0, 6.0, 13.0];
    let mut phases = [[0.0f32; 5]; 4];
    for (c, row) in phases.iter_mut().enumerate() {
        for (k, p) in row.iter_mut().enumerate() {
            *p = (c * 5 + k) as f32 * 0.171;
        }
    }
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let env = (t / 0.008).min(1.0) * (-t * 1.4).exp() * ((1.7 - t) / 0.25).clamp(0.0, 1.0);
        let mut vl = 0.0f32;
        let mut vr = 0.0f32;
        for (c, semi) in chord.iter().enumerate() {
            let f0 = midi_hz(60.0 + semi);
            for (k, cents) in detunes.iter().enumerate() {
                let f = f0 * 2f32.powf(cents / 1200.0);
                let dt = f / SR;
                phases[c][k] = (phases[c][k] + dt) % 1.0;
                let s = saw_blep(phases[c][k], dt);
                if k % 2 == 0 {
                    vl += s * 0.7;
                    vr += s * 0.3;
                } else {
                    vl += s * 0.3;
                    vr += s * 0.7;
                }
            }
        }
        l[i] = vl * env * 0.055;
        r[i] = vr * env * 0.055;
    }
    lowpass(&mut l, 4200.0);
    lowpass(&mut r, 4600.0);
    (l, r)
}

fn deep_bass() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(1.0);
    let base = midi_hz(36.0);
    let mut ph = 0.0f32;
    let mut sub = 0.0f32;
    let mut lp = 0.0f32;
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let dt = base / SR;
        ph = (ph + dt) % 1.0;
        sub = (sub + dt) % 1.0;
        let saw = saw_blep(ph, dt);
        let sine = (TAU * sub).sin();
        let cutoff = 180.0 + 900.0 * (-t * 9.0).exp();
        let a = 1.0 - (-TAU * cutoff / SR).exp();
        lp += a * (saw - lp);
        let amp = (t / 0.004).min(1.0) * (-t * 2.2).exp() * ((1.0 - t) / 0.1).clamp(0.0, 1.0);
        let v = drive((lp * 0.6 + sine * 0.55) * amp, 1.5) * 0.62;
        l[i] = v;
        r[i] = v;
    }
    finish(&mut l, &mut r);
    (l, r)
}

fn choir_aah() -> (Vec<f32>, Vec<f32>) {
    let (mut l, mut r) = zeros(2.2);
    let base = midi_hz(60.0);
    let mut ph = [0.0f32; 6];
    for (i, p) in ph.iter_mut().enumerate() {
        *p = i as f32 * 0.191;
    }
    for i in 0..l.len() {
        let t = i as f32 / SR;
        let env = (t / 0.28).min(1.0) * ((2.2 - t) / 0.45).clamp(0.0, 1.0);
        let vib = 1.0 + 0.005 * (TAU * 4.8 * t).sin();
        let mut vl = 0.0f32;
        let mut vr = 0.0f32;
        for (k, cents) in [-14.0f32, -5.0, 3.0, 9.0, 15.0].iter().enumerate() {
            let f = base * vib * 2f32.powf(cents / 1200.0);
            let dt = f / SR;
            ph[k] = (ph[k] + dt) % 1.0;
            let s = saw_blep(ph[k], dt) * 0.6 + (TAU * ph[k]).sin() * 0.4;
            if k % 2 == 0 {
                vl += s;
                vr += s * 0.4;
            } else {
                vl += s * 0.4;
                vr += s;
            }
        }
        l[i] = vl * env * 0.11;
        r[i] = vr * env * 0.11;
    }
    lowpass(&mut l, 1500.0);
    lowpass(&mut r, 1700.0);
    (l, r)
}

struct Def {
    name: &'static str,
    category: &'static str,
    file: &'static str,
    root: u8,
    one_shot: bool,
    pad: Option<usize>,
    render: fn() -> (Vec<f32>, Vec<f32>),
}

const SOUNDS: &[Def] = &[
    Def { name: "808 Kick", category: "808 Drums", file: "808-kick.wav", root: 36, one_shot: true, pad: Some(0), render: kick_808 },
    Def { name: "808 Snare", category: "808 Drums", file: "808-snare.wav", root: 36, one_shot: true, pad: Some(1), render: snare_808 },
    Def { name: "808 Clap", category: "808 Drums", file: "808-clap.wav", root: 36, one_shot: true, pad: Some(2), render: clap_808 },
    Def {
        name: "808 Closed Hat",
        category: "808 Drums",
        file: "808-hat-closed.wav",
        root: 36,
        one_shot: true,
        pad: Some(3),
        render: || hat_808(false),
    },
    Def { name: "808 Open Hat", category: "808 Drums", file: "808-hat-open.wav", root: 36, one_shot: true, pad: Some(4), render: || hat_808(true) },
    Def { name: "808 Cowbell", category: "808 Drums", file: "808-cowbell.wav", root: 36, one_shot: true, pad: Some(5), render: cowbell_808 },
    Def { name: "808 Low Tom", category: "808 Drums", file: "808-low-tom.wav", root: 36, one_shot: true, pad: Some(6), render: || tom_808(true) },
    Def { name: "808 High Tom", category: "808 Drums", file: "808-high-tom.wav", root: 36, one_shot: true, pad: Some(7), render: || tom_808(false) },
    Def { name: "808 Rim", category: "808 Drums", file: "808-rim.wav", root: 36, one_shot: true, pad: Some(8), render: rim_808 },
    Def { name: "808 Crash", category: "808 Drums", file: "808-crash.wav", root: 36, one_shot: true, pad: Some(9), render: crash_808 },
    Def { name: "808 Ride", category: "808 Drums", file: "808-ride.wav", root: 36, one_shot: true, pad: Some(10), render: ride_808 },
    Def { name: "808 Conga", category: "808 Drums", file: "808-conga.wav", root: 36, one_shot: true, pad: Some(11), render: conga_808 },
    Def { name: "Butter Strings", category: "Strings", file: "butter-strings.wav", root: 60, one_shot: false, pad: None, render: butter_strings },
    Def {
        name: "Butter Strings Staccato",
        category: "Strings",
        file: "butter-strings-staccato.wav",
        root: 60,
        one_shot: false,
        pad: None,
        render: butter_strings_short,
    },
    Def { name: "Neon Lead", category: "Synth", file: "neon-lead.wav", root: 60, one_shot: false, pad: None, render: neon_lead },
    Def { name: "Warm Pad", category: "Synth", file: "warm-pad.wav", root: 60, one_shot: false, pad: None, render: warm_pad },
    Def { name: "Glass Pluck", category: "Synth", file: "glass-pluck.wav", root: 60, one_shot: false, pad: None, render: glass_pluck },
    Def {
        name: "Future Bass Chord",
        category: "Synth",
        file: "future-bass-chord.wav",
        root: 60,
        one_shot: false,
        pad: None,
        render: future_bass_chord,
    },
    Def { name: "Analog Brass", category: "Synth", file: "analog-brass.wav", root: 60, one_shot: false, pad: None, render: analog_brass },
    Def { name: "Choir Aah", category: "Synth", file: "choir-aah.wav", root: 60, one_shot: false, pad: None, render: choir_aah },
    Def { name: "Deep Bass", category: "Bass", file: "deep-bass.wav", root: 36, one_shot: false, pad: None, render: deep_bass },
];

/// A 16-bit stereo PCM WAV file.
fn wav_bytes(l: &[f32], r: &[f32]) -> Vec<u8> {
    let n = l.len().min(r.len());
    let data = (n * 4) as u32;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&(SR as u32).to_le_bytes());
    out.extend_from_slice(&((SR as u32) * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for i in 0..n {
        let a = (l[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        let b = (r[i].clamp(-1.0, 1.0) * 32767.0) as i16;
        out.extend_from_slice(&a.to_le_bytes());
        out.extend_from_slice(&b.to_le_bytes());
    }
    out
}

/// Write every built-in sound into `root/builtin-starter` when missing, and return the pack.
/// Returns the pack only when the files are all in place.
pub fn ensure(root: &Path) -> Option<InstalledPack> {
    let dir = root.join(PACK_ID);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        log::warn!("built-in sounds: {e}");
        return None;
    }
    let mut sounds = Vec::with_capacity(SOUNDS.len());
    for def in SOUNDS {
        let path = dir.join(def.file);
        if !path.exists() {
            let (l, r) = (def.render)();
            if let Err(e) = std::fs::write(&path, wav_bytes(&l, &r)) {
                log::warn!("built-in sound {}: {e}", def.name);
                return None;
            }
        }
        sounds.push(InstalledSound {
            name: def.name.to_owned(),
            path: path.display().to_string(),
            category: def.category.to_owned(),
            root: def.root,
            one_shot: def.one_shot,
            pad: def.pad,
        });
    }
    Some(InstalledPack {
        id: PACK_ID.to_owned(),
        name: PACK_NAME.to_owned(),
        licence: "Original sounds synthesised by SoundCraft".to_owned(),
        homepage: String::new(),
        folder: None,
        sounds,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_builtin_pack_has_808s_butter_strings_and_synths() {
        let names: Vec<&str> = SOUNDS.iter().map(|s| s.name).collect();
        assert!(names.contains(&"808 Kick") && names.contains(&"808 Snare"), "{names:?}");
        assert!(names.contains(&"Butter Strings"), "{names:?}");
        assert!(SOUNDS.iter().filter(|s| s.category == "Synth").count() >= 4);
        let pads: Vec<usize> = SOUNDS.iter().filter_map(|s| s.pad).collect();
        let mut sorted = pads.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, pads, "each 808 drum has its own pad");
    }

    #[test]
    fn every_sound_renders_audible_audio() {
        for def in SOUNDS {
            let (l, r) = (def.render)();
            assert!(!l.is_empty() && l.len() == r.len(), "{}: empty or uneven", def.name);
            let peak = l.iter().chain(r.iter()).fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(peak > 0.05 && peak <= 1.0, "{}: peak {peak}", def.name);
            assert!(l.iter().all(|v| v.is_finite()) && r.iter().all(|v| v.is_finite()), "{}: not finite", def.name);
        }
    }

    #[test]
    fn the_pack_writes_wav_files_and_reuses_them() {
        let dir = std::env::temp_dir().join(format!("sc-builtin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pack = ensure(&dir).expect("pack");
        assert_eq!(pack.sounds.len(), SOUNDS.len());
        for s in &pack.sounds {
            let bytes = std::fs::read(&s.path).unwrap_or_default();
            assert!(bytes.starts_with(b"RIFF") && bytes.len() > 1000, "{}", s.name);
        }
        let first = std::fs::metadata(&pack.sounds[0].path).and_then(|m| m.modified()).ok();
        let again = ensure(&dir).expect("pack again");
        let second = std::fs::metadata(&again.sounds[0].path).and_then(|m| m.modified()).ok();
        assert_eq!(first, second, "existing files are kept");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
