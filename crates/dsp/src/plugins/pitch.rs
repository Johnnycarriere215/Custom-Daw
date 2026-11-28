//! Realtime Pitch Shifter: two crossfaded read taps sweeping through a short delay (granular
//! "rotating tape head" design). Latency is half the grain window.

use crate::params::{Params, lin, log, param_plumbing};
use crate::util::{DelayLine, Smoother, frames_in, ms_to_samples, sane_channels, sane_sr};
use crate::{Category, ParamInfo, Plugin, PluginInfo, Unit};

const WINDOW_MS: f32 = 50.0;

static PITCH_PARAMS: [ParamInfo; 3] = [
    lin("semitones", "Semitones", -24.0, 24.0, 0.0, Unit::Semitones),
    lin("cents", "Fine", -100.0, 100.0, 0.0, Unit::Cents),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static PITCH_INFO: PluginInfo = PluginInfo {
    id: "pitch_shifter",
    name: "Pitch Shifter",
    short_name: "Pitch",
    category: Category::PitchShift,
    params: &PITCH_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

pub struct PitchShifter {
    p: Params,
    sr: f32,
    lines: Vec<DelayLine>,
    window: f32,
    phase: f32,
    shift: Smoother,
    mix: Smoother,
}

impl Default for PitchShifter {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchShifter {
    pub fn new() -> Self {
        let mut p = Self {
            p: Params::new(&PITCH_PARAMS),
            sr: 48_000.0,
            lines: Vec::new(),
            window: 2400.0,
            phase: 0.0,
            shift: Smoother::new(0.0),
            mix: Smoother::new(1.0),
        };
        p.update();
        p
    }

    fn update(&mut self) {
        self.shift.set(self.p.v(0) + self.p.v(1) / 100.0);
        self.mix.set(self.p.v(2) / 100.0);
    }
}

impl Plugin for PitchShifter {
    param_plumbing!(PITCH_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.window = ms_to_samples(WINDOW_MS, self.sr).max(16.0);
        self.lines = (0..sane_channels(channels))
            .map(|_| {
                let mut d = DelayLine::default();
                d.allocate(self.window as usize + 8);
                d
            })
            .collect();
        self.shift.set_time(30.0, self.sr);
        self.mix.set_time(20.0, self.sr);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.phase = 0.0;
        self.shift.snap();
        self.mix.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.lines.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        let w = self.window;
        let half = w * 0.5 + 2.0;
        for n in 0..frames {
            let ratio = 2f32.powf(self.shift.next() / 12.0);
            let m = self.mix.next();
            self.phase += (1.0 - ratio) / w;
            self.phase -= self.phase.floor();
            if !self.phase.is_finite() {
                self.phase = 0.0;
            }
            let p2 = if self.phase >= 0.5 { self.phase - 0.5 } else { self.phase + 0.5 };
            let g1 = (std::f32::consts::PI * self.phase).sin().powi(2);
            let g2 = 1.0 - g1;
            let (d1, d2) = (self.phase * w + 2.0, p2 * w + 2.0);
            for c in 0..ch {
                let (Some(buf), Some(line)) = (io.get_mut(c), self.lines.get_mut(c)) else { continue };
                let Some(x) = buf.get_mut(n) else { continue };
                line.push(if x.is_finite() { *x } else { 0.0 });
                let wet = g1 * line.read(d1) + g2 * line.read(d2);
                let dry = line.read(half);
                *x = dry * (1.0 - m) + wet * m;
            }
        }
    }

    fn latency(&self) -> usize {
        (self.window * 0.5 + 1.0).round() as usize
    }
}

// ---------------------------------------------------------------------------------------------
// Multi-voice shifters on the same rotating-tape-head design: Microshift, Harmonizer, Octaver
// and the pedal-controlled Pitch Glide.

/// Read taps a multi-voice shifter can sweep at once.
const TAPS: usize = 3;

/// One rotating read tap: `phase` is where its sweep is, `semis` how far it is shifted. Call it
/// after the dry sample was pushed into `line`.
#[inline]
fn tap(line: &DelayLine, phase: &mut f32, semis: f32, window: f32) -> f32 {
    let ratio = 2f32.powf(semis / 12.0);
    *phase += (1.0 - ratio) / window;
    *phase -= phase.floor();
    if !phase.is_finite() {
        *phase = 0.0;
    }
    let other = if *phase >= 0.5 { *phase - 0.5 } else { *phase + 0.5 };
    let g = (std::f32::consts::PI * *phase).sin().powi(2);
    g * line.read(*phase * window + 2.0) + (1.0 - g) * line.read(other * window + 2.0)
}

/// Delay lines and sweep phases shared by the multi-voice shifters.
struct Bank {
    window: f32,
    lines: Vec<DelayLine>,
    phases: Vec<[f32; TAPS]>,
}

impl Bank {
    fn new() -> Self {
        Self { window: 2400.0, lines: Vec::new(), phases: Vec::new() }
    }

    fn prepare(&mut self, sr: f32, channels: usize) {
        self.window = ms_to_samples(WINDOW_MS, sane_sr(sr)).max(16.0);
        self.lines = (0..sane_channels(channels))
            .map(|_| {
                let mut d = DelayLine::default();
                d.allocate(self.window as usize + 8);
                d
            })
            .collect();
        self.reset();
    }

    fn reset(&mut self) {
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.phases = (0..self.lines.len())
            .map(|c| {
                // A quarter-grain offset: half a grain would swap the two crossfaded taps and
                // leave the channel identical to the left one.
                let offset = if c % 2 == 1 { 0.25 } else { 0.0 };
                std::array::from_fn(|v| (v as f32 / TAPS as f32 + offset).rem_euclid(1.0))
            })
            .collect();
    }

    /// Pushes one dry frame and returns it as the taps hear it (`dry`, delayed by the declared
    /// latency) and the sum of the taps weighted by `gains`.
    #[inline]
    fn frame(&mut self, c: usize, dry: f32, semis: [f32; TAPS], gains: [f32; TAPS]) -> (f32, f32) {
        let Some((line, phases)) = self.lines.get_mut(c).zip(self.phases.get_mut(c)) else { return (dry, dry) };
        line.push(dry);
        let aligned = line.read(self.window * 0.5 + 2.0);
        let mut wet = 0.0;
        for v in 0..TAPS {
            if gains[v] > 0.0 {
                wet += gains[v] * tap(line, &mut phases[v], semis[v], self.window);
            }
        }
        (aligned, wet)
    }

    fn latency(&self) -> usize {
        (self.window * 0.5 + 1.0).round() as usize
    }
}

// ---------------------------------------------------------------------------------------------

static DETUNE_PARAMS: [ParamInfo; 4] = [
    lin("spread", "Spread", 0.0, 50.0, 12.0, Unit::Cents),
    log("rate", "Drift", 0.02, 2.0, 0.25, Unit::Hz),
    lin("width", "Width", 0.0, 100.0, 100.0, Unit::Percent),
    lin("mix", "Mix", 0.0, 100.0, 50.0, Unit::Percent),
];

pub static DETUNE_INFO: PluginInfo = PluginInfo {
    id: "pitch_detune",
    name: "Microshift",
    short_name: "Micro",
    category: Category::PitchShift,
    params: &DETUNE_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// Three slowly drifting voices a few cents apart: a wide, doubling shimmer that keeps the
/// original pitch instead of moving it.
pub struct Microshift {
    p: Params,
    bank: Bank,
    lfo: f32,
    sr: f32,
    spread: Smoother,
    width: Smoother,
    mix: Smoother,
}

impl Default for Microshift {
    fn default() -> Self {
        Self::new()
    }
}

impl Microshift {
    pub fn new() -> Self {
        let mut m = Self {
            p: Params::new(&DETUNE_PARAMS),
            bank: Bank::new(),
            lfo: 0.0,
            sr: 48_000.0,
            spread: Smoother::new(12.0),
            width: Smoother::new(1.0),
            mix: Smoother::new(0.5),
        };
        m.update();
        m
    }

    fn update(&mut self) {
        self.spread.set(self.p.v(0));
        self.width.set(self.p.v(2) / 100.0);
        self.mix.set(self.p.v(3) / 100.0);
    }
}

impl Plugin for Microshift {
    param_plumbing!(DETUNE_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.bank.prepare(sample_rate, channels);
        let sr = sane_sr(sample_rate);
        self.sr = sr;
        for s in [&mut self.spread, &mut self.width] {
            s.set_time(40.0, sr);
        }
        self.mix.set_time(20.0, sr);
        self.update();
        self.lfo = 0.0;
    }

    fn reset(&mut self) {
        self.bank.reset();
        self.lfo = 0.0;
        for s in [&mut self.spread, &mut self.width, &mut self.mix] {
            s.snap();
        }
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.bank.lines.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        let inc = self.p.v(1).max(0.0) / self.sr.max(1.0);
        for n in 0..frames {
            let spread = self.spread.next();
            let width = self.width.next();
            let m = self.mix.next();
            self.lfo = (self.lfo + inc).fract();
            let drift = (std::f32::consts::TAU * self.lfo).sin();
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                let s = if c % 2 == 1 { spread * width } else { spread };
                let semis = [-s * (1.0 + 0.35 * drift) / 100.0, 0.0, s * (1.0 - 0.35 * drift) / 100.0];
                let (aligned, wet) = self.bank.frame(c, dry, semis, [1.0 / 3.0; TAPS]);
                if let Some(out) = io[c].get_mut(n) {
                    *out = aligned * (1.0 - m) + wet * m;
                }
            }
        }
    }

    fn latency(&self) -> usize {
        self.bank.latency()
    }
}

// ---------------------------------------------------------------------------------------------

static HARMONIZER_PARAMS: [ParamInfo; 5] = [
    lin("interval1", "Interval 1", -24.0, 24.0, -12.0, Unit::Semitones),
    lin("level1", "Level 1", 0.0, 100.0, 70.0, Unit::Percent),
    lin("interval2", "Interval 2", -24.0, 24.0, 7.0, Unit::Semitones),
    lin("level2", "Level 2", 0.0, 100.0, 50.0, Unit::Percent),
    lin("mix", "Mix", 0.0, 100.0, 50.0, Unit::Percent),
];

pub static HARMONIZER_INFO: PluginInfo = PluginInfo {
    id: "harmonizer",
    name: "Harmonizer",
    short_name: "Harmony",
    category: Category::PitchShift,
    params: &HARMONIZER_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// Two independently tuned copies of the input, each with its own level: a fixed-interval
/// harmony in one insert.
pub struct Harmonizer {
    p: Params,
    bank: Bank,
    level1: Smoother,
    level2: Smoother,
    mix: Smoother,
}

impl Default for Harmonizer {
    fn default() -> Self {
        Self::new()
    }
}

impl Harmonizer {
    pub fn new() -> Self {
        let mut h = Self {
            p: Params::new(&HARMONIZER_PARAMS),
            bank: Bank::new(),
            level1: Smoother::new(0.7),
            level2: Smoother::new(0.5),
            mix: Smoother::new(0.5),
        };
        h.update();
        h
    }

    fn update(&mut self) {
        self.level1.set(self.p.v(1) / 100.0);
        self.level2.set(self.p.v(3) / 100.0);
        self.mix.set(self.p.v(4) / 100.0);
    }
}

impl Plugin for Harmonizer {
    param_plumbing!(HARMONIZER_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.bank.prepare(sample_rate, channels);
        let sr = sane_sr(sample_rate);
        for s in [&mut self.level1, &mut self.level2, &mut self.mix] {
            s.set_time(20.0, sr);
        }
        self.update();
    }

    fn reset(&mut self) {
        self.bank.reset();
        for s in [&mut self.level1, &mut self.level2, &mut self.mix] {
            s.snap();
        }
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.bank.lines.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        let i1 = self.p.v(0);
        let i2 = self.p.v(2);
        for n in 0..frames {
            let l1 = self.level1.next();
            let l2 = self.level2.next();
            let m = self.mix.next();
            let norm = 1.0 / 1f32.max(l1 + l2);
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                let (aligned, wet) = self.bank.frame(c, dry, [i1, i2, 0.0], [l1 * norm, l2 * norm, 0.0]);
                if let Some(out) = io[c].get_mut(n) {
                    *out = aligned * (1.0 - m) + wet * m;
                }
            }
        }
    }

    fn latency(&self) -> usize {
        self.bank.latency()
    }
}

// ---------------------------------------------------------------------------------------------

static OCTAVER_PARAMS: [ParamInfo; 4] = [
    lin("sub", "Sub Octave", 0.0, 100.0, 60.0, Unit::Percent),
    lin("up", "Up Octave", 0.0, 100.0, 0.0, Unit::Percent),
    lin("dry", "Dry", 0.0, 100.0, 100.0, Unit::Percent),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static OCTAVER_INFO: PluginInfo = PluginInfo {
    id: "pitch_octaver",
    name: "Octaver",
    short_name: "Octaver",
    category: Category::PitchShift,
    params: &OCTAVER_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// An octave below and an octave above the input, at their own levels: the classic octave-divider
/// sound for a bass or a lead.
pub struct Octaver {
    p: Params,
    bank: Bank,
    levels: [Smoother; 3],
    mix: Smoother,
}

impl Default for Octaver {
    fn default() -> Self {
        Self::new()
    }
}

impl Octaver {
    pub fn new() -> Self {
        let mut o = Self {
            p: Params::new(&OCTAVER_PARAMS),
            bank: Bank::new(),
            levels: [Smoother::new(0.6), Smoother::new(0.0), Smoother::new(1.0)],
            mix: Smoother::new(1.0),
        };
        o.update();
        o
    }

    fn update(&mut self) {
        self.levels[0].set(self.p.v(0) / 100.0);
        self.levels[1].set(self.p.v(1) / 100.0);
        self.levels[2].set(self.p.v(2) / 100.0);
        self.mix.set(self.p.v(3) / 100.0);
    }
}

impl Plugin for Octaver {
    param_plumbing!(OCTAVER_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.bank.prepare(sample_rate, channels);
        let sr = sane_sr(sample_rate);
        for s in self.levels.iter_mut().chain(std::iter::once(&mut self.mix)) {
            s.set_time(20.0, sr);
        }
        self.update();
    }

    fn reset(&mut self) {
        self.bank.reset();
        for s in self.levels.iter_mut().chain(std::iter::once(&mut self.mix)) {
            s.snap();
        }
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.bank.lines.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        for n in 0..frames {
            let sub = self.levels[0].next();
            let up = self.levels[1].next();
            let dry_level = self.levels[2].next();
            let m = self.mix.next();
            let norm = 1.0 / 1f32.max(sub + up + dry_level);
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                let (aligned, wet) = self.bank.frame(c, dry, [-12.0, 12.0, 0.0], [sub * norm, up * norm, 0.0]);
                if let Some(out) = io[c].get_mut(n) {
                    *out = aligned * (1.0 - m) + (aligned * dry_level * norm + wet) * m;
                }
            }
        }
    }

    fn latency(&self) -> usize {
        self.bank.latency()
    }
}

// ---------------------------------------------------------------------------------------------

static GLIDE_PARAMS: [ParamInfo; 5] = [
    lin("pedal", "Pedal", 0.0, 100.0, 0.0, Unit::Percent),
    lin("from", "From", -24.0, 24.0, 0.0, Unit::Semitones),
    lin("to", "To", -24.0, 24.0, 12.0, Unit::Semitones),
    log("glide", "Glide", 5.0, 2000.0, 250.0, Unit::Ms),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static GLIDE_INFO: PluginInfo = PluginInfo {
    id: "pitch_glide",
    name: "Pitch Glide",
    short_name: "Glide",
    category: Category::PitchShift,
    params: &GLIDE_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// A pedal from one interval to another: moving **Pedal** bends the pitch from **From** towards
/// **To** over **Glide** milliseconds, so automation or a controller plays a smooth dive or rise.
pub struct PitchGlide {
    p: Params,
    bank: Bank,
    shift: Smoother,
    mix: Smoother,
}

impl Default for PitchGlide {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchGlide {
    pub fn new() -> Self {
        let mut g = Self { p: Params::new(&GLIDE_PARAMS), bank: Bank::new(), shift: Smoother::new(0.0), mix: Smoother::new(1.0) };
        g.update();
        g
    }

    fn update(&mut self) {
        let t = self.p.v(0) / 100.0;
        self.shift.set(self.p.v(1) + (self.p.v(2) - self.p.v(1)) * t);
        self.mix.set(self.p.v(4) / 100.0);
    }
}

impl Plugin for PitchGlide {
    param_plumbing!(GLIDE_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.bank.prepare(sample_rate, channels);
        let sr = sane_sr(sample_rate);
        self.shift.set_time(self.p.v(3), sr);
        self.mix.set_time(20.0, sr);
        self.update();
    }

    fn reset(&mut self) {
        self.bank.reset();
        self.shift.snap();
        self.mix.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.bank.lines.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        for n in 0..frames {
            let semis = self.shift.next();
            let m = self.mix.next();
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                let (aligned, wet) = self.bank.frame(c, dry, [semis, 0.0, 0.0], [1.0, 0.0, 0.0]);
                if let Some(out) = io[c].get_mut(n) {
                    *out = aligned * (1.0 - m) + wet * m;
                }
            }
        }
    }

    fn latency(&self) -> usize {
        self.bank.latency()
    }
}
