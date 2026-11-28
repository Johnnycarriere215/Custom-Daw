//! Four everyday mixing effects: Tremolo, Auto Filter, Stereo Width and Transient Shaper.

use crate::biquad::{Biquad, FilterType};
use crate::params::{Params, choice, lin, log, param_plumbing};
use crate::util::{Smoother, flush, frames_in, sane_channels, sane_sr, time_coef};
use crate::{Category, ParamInfo, Plugin, PluginInfo, Unit};

// ---------------------------------------------------------------------------------------------

const SHAPES: &[&str] = &["Sine", "Triangle", "Square", "Ramp"];

static TREM_PARAMS: [ParamInfo; 5] = [
    log("rate", "Rate", 0.05, 20.0, 3.0, Unit::Hz),
    lin("depth", "Depth", 0.0, 100.0, 60.0, Unit::Percent),
    choice("shape", "Shape", SHAPES, 0),
    lin("phase", "Stereo", 0.0, 100.0, 50.0, Unit::Percent),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static TREMOLO_INFO: PluginInfo = PluginInfo {
    id: "tremolo",
    name: "Tremolo",
    short_name: "Trem",
    category: Category::Modulation,
    params: &TREM_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// One cycle of a shape, `phase` in 0..1, as -1..1.
fn shape_at(shape: usize, phase: f32) -> f32 {
    let p = phase.rem_euclid(1.0);
    match shape {
        1 => 1.0 - 4.0 * (p - 0.5).abs(),
        2 => {
            if p < 0.5 {
                1.0
            } else {
                -1.0
            }
        }
        3 => 2.0 * p - 1.0,
        _ => (std::f32::consts::TAU * p).sin(),
    }
}

/// Amplitude modulation with a choice of shape and a stereo phase offset.
pub struct Tremolo {
    p: Params,
    sr: f32,
    phase: f32,
    depth: Smoother,
    mix: Smoother,
}

impl Default for Tremolo {
    fn default() -> Self {
        Self::new()
    }
}

impl Tremolo {
    pub fn new() -> Self {
        let mut t = Self { p: Params::new(&TREM_PARAMS), sr: 48_000.0, phase: 0.0, depth: Smoother::new(0.6), mix: Smoother::new(1.0) };
        t.update();
        t
    }

    fn update(&mut self) {
        self.depth.set(self.p.v(1) / 100.0);
        self.mix.set(self.p.v(4) / 100.0);
    }
}

impl Plugin for Tremolo {
    param_plumbing!(TREMOLO_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, _channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.depth.set_time(20.0, self.sr);
        self.mix.set_time(20.0, self.sr);
        self.update();
        self.phase = 0.0;
    }

    fn reset(&mut self) {
        self.phase = 0.0;
        self.depth.snap();
        self.mix.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = io.len();
        let frames = frames_in(io, frames, ch);
        let inc = self.p.v(0) / self.sr.max(1.0);
        let shape = self.p.choice(2);
        let spread = self.p.v(3) / 100.0 * 0.5;
        for n in 0..frames {
            let depth = self.depth.next();
            let m = self.mix.next();
            let base = self.phase;
            self.phase = (self.phase + inc).fract();
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                let offset = if c % 2 == 1 { spread } else { 0.0 };
                let w = shape_at(shape, base + offset);
                let gain = 1.0 - depth * (0.5 - 0.5 * w);
                if let Some(out) = io[c].get_mut(n) {
                    *out = dry * (1.0 - m) + dry * gain * m;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------

const SOURCES: &[&str] = &["LFO", "Envelope"];
const FILTER_TYPES: &[&str] = &["Low Pass", "High Pass", "Band Pass"];

static FILTER_PARAMS: [ParamInfo; 7] = [
    choice("source", "Source", SOURCES, 0),
    choice("type", "Type", FILTER_TYPES, 0),
    log("rate", "Rate", 0.02, 20.0, 1.0, Unit::Hz),
    log("center", "Center", 30.0, 18_000.0, 1200.0, Unit::Hz),
    lin("depth", "Depth", 0.0, 100.0, 60.0, Unit::Percent),
    lin("resonance", "Resonance", 0.5, 12.0, 2.0, Unit::None),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static AUTO_FILTER_INFO: PluginInfo = PluginInfo {
    id: "auto_filter",
    name: "Auto Filter",
    short_name: "AutoFlt",
    category: Category::Modulation,
    params: &FILTER_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// Coefficients are refreshed this often (samples) while the cutoff sweeps.
const FILTER_REFRESH: usize = 32;
/// Octaves the cutoff moves at full depth.
const FILTER_OCTAVES: f32 = 4.0;

/// A resonant filter swept by an LFO or by the input's own level.
pub struct AutoFilter {
    p: Params,
    sr: f32,
    filters: Vec<Biquad>,
    phase: f32,
    env: f32,
    attack: f32,
    release: f32,
    mix: Smoother,
}

impl Default for AutoFilter {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoFilter {
    pub fn new() -> Self {
        let mut f = Self {
            p: Params::new(&FILTER_PARAMS),
            sr: 48_000.0,
            filters: Vec::new(),
            phase: 0.0,
            env: 0.0,
            attack: 0.0,
            release: 0.0,
            mix: Smoother::new(1.0),
        };
        f.update();
        f
    }

    fn update(&mut self) {
        self.mix.set(self.p.v(6) / 100.0);
    }

    fn kind(&self) -> FilterType {
        match self.p.choice(1) {
            1 => FilterType::HighPass,
            2 => FilterType::BandPass,
            _ => FilterType::LowPass,
        }
    }

    fn design(&mut self, cutoff: f32) {
        let (kind, q, sr) = (self.kind(), self.p.v(5), self.sr);
        for f in &mut self.filters {
            f.set(kind, cutoff, q, 0.0, sr);
        }
    }
}

impl Plugin for AutoFilter {
    param_plumbing!(AUTO_FILTER_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.filters = vec![Biquad::default(); sane_channels(channels)];
        self.attack = time_coef(5.0, self.sr);
        self.release = time_coef(120.0, self.sr);
        self.mix.set_time(20.0, self.sr);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.filters.iter_mut().for_each(Biquad::reset);
        self.phase = 0.0;
        self.env = 0.0;
        self.mix.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.filters.len().min(io.len());
        let frames = frames_in(io, frames, ch);
        let inc = self.p.v(2) / self.sr.max(1.0);
        let env_source = self.p.choice(0) == 1;
        let center = self.p.v(3);
        let octaves = self.p.v(4) / 100.0 * FILTER_OCTAVES;
        let nyq = self.sr * 0.45;
        for n in 0..frames {
            let level = io.iter().take(ch).filter_map(|b| b.get(n)).filter(|x| x.is_finite()).fold(0.0f32, |m, x| m.max(x.abs()));
            let k = if level > self.env { self.attack } else { self.release };
            self.env = flush(level + (self.env - level) * k);
            if n % FILTER_REFRESH == 0 {
                let m = if env_source { self.env.min(1.0) } else { (std::f32::consts::TAU * self.phase).sin() };
                let cutoff = (center * 2f32.powf(octaves * m)).clamp(20.0, nyq);
                self.design(cutoff);
            }
            self.phase = (self.phase + inc).fract();
            let m = self.mix.next();
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                let wet = self.filters[c].process_sample(dry);
                if let Some(out) = io[c].get_mut(n) {
                    *out = dry * (1.0 - m) + wet * m;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------

static WIDTH_PARAMS: [ParamInfo; 2] =
    [lin("width", "Width", 0.0, 200.0, 100.0, Unit::Percent), lin("bass_mono", "Bass Mono Below", 0.0, 500.0, 0.0, Unit::Hz)];

pub static STEREO_WIDTH_INFO: PluginInfo = PluginInfo {
    id: "stereo_width",
    name: "Stereo Width",
    short_name: "Width",
    category: Category::Other,
    params: &WIDTH_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// Mid/side width control, with an optional mono bass band so the low end stays centred.
pub struct StereoWidth {
    p: Params,
    sr: f32,
    low: [f32; 2],
    k: f32,
    width: Smoother,
}

impl Default for StereoWidth {
    fn default() -> Self {
        Self::new()
    }
}

impl StereoWidth {
    pub fn new() -> Self {
        let mut w = Self { p: Params::new(&WIDTH_PARAMS), sr: 48_000.0, low: [0.0; 2], k: 0.0, width: Smoother::new(1.0) };
        w.update();
        w
    }

    fn update(&mut self) {
        self.width.set(self.p.v(0) / 100.0);
        let f = self.p.v(1);
        self.k = if f > 0.0 { (-std::f32::consts::TAU * f / self.sr.max(1.0)).exp().clamp(0.0, 0.9999) } else { 0.0 };
    }
}

impl Plugin for StereoWidth {
    param_plumbing!(STEREO_WIDTH_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, _channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.width.set_time(20.0, self.sr);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.low = [0.0; 2];
        self.width.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        if io.len() < 2 {
            return;
        }
        let frames = frames_in(io, frames, 2);
        let mono = self.k > 0.0;
        for n in 0..frames {
            let width = self.width.next();
            let l = io[0].get(n).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
            let r = io[1].get(n).copied().filter(|v| v.is_finite()).unwrap_or(0.0);
            let mid = (l + r) * 0.5;
            let side = (l - r) * 0.5 * width;
            let (mut left, mut right) = (mid + side, mid - side);
            if mono {
                self.low[0] = flush(self.low[0] * self.k + l * (1.0 - self.k));
                self.low[1] = flush(self.low[1] * self.k + r * (1.0 - self.k));
                let centre = (self.low[0] + self.low[1]) * 0.5;
                left += centre - self.low[0];
                right += centre - self.low[1];
            }
            if let Some(out) = io[0].get_mut(n) {
                *out = left;
            }
            if let Some(out) = io[1].get_mut(n) {
                *out = right;
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------

static TRANS_PARAMS: [ParamInfo; 4] = [
    lin("attack", "Attack", -100.0, 100.0, 40.0, Unit::Percent),
    lin("sustain", "Sustain", -100.0, 100.0, 0.0, Unit::Percent),
    lin("speed", "Speed", 0.5, 50.0, 5.0, Unit::Ms),
    lin("mix", "Mix", 0.0, 100.0, 100.0, Unit::Percent),
];

pub static TRANSIENT_INFO: PluginInfo = PluginInfo {
    id: "transient_shaper",
    name: "Transient Shaper",
    short_name: "Transnt",
    category: Category::Dynamics,
    params: &TRANS_PARAMS,
    is_instrument: false,
    audiosuite: true,
};

/// Shapes the attack and the body of every hit independently: positive **Attack** lifts the
/// leading edge, positive **Sustain** lifts what follows, and negative values push each down.
pub struct TransientShaper {
    p: Params,
    sr: f32,
    fast: f32,
    slow: f32,
    att: f32,
    rel: f32,
    slow_coef: f32,
    gain: f32,
    smooth: f32,
    mix: Smoother,
}

impl Default for TransientShaper {
    fn default() -> Self {
        Self::new()
    }
}

impl TransientShaper {
    pub fn new() -> Self {
        let mut t = Self {
            p: Params::new(&TRANS_PARAMS),
            sr: 48_000.0,
            fast: 0.0,
            slow: 0.0,
            att: 0.0,
            rel: 0.0,
            slow_coef: 0.0,
            gain: 1.0,
            smooth: 0.0,
            mix: Smoother::new(1.0),
        };
        t.update();
        t
    }

    fn update(&mut self) {
        self.att = time_coef(1.0, self.sr);
        self.rel = time_coef(80.0, self.sr);
        self.slow_coef = time_coef(self.p.v(2), self.sr);
        self.smooth = time_coef(3.0, self.sr);
        self.mix.set(self.p.v(3) / 100.0);
    }
}

impl Plugin for TransientShaper {
    param_plumbing!(TRANSIENT_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, _channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.mix.set_time(20.0, self.sr);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.fast = 0.0;
        self.slow = 0.0;
        self.gain = 1.0;
        self.mix.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = io.len();
        let frames = frames_in(io, frames, ch);
        let attack = self.p.v(0) / 100.0;
        let sustain = self.p.v(1) / 100.0;
        for n in 0..frames {
            let level = io.iter().take(ch).filter_map(|b| b.get(n)).filter(|x| x.is_finite()).fold(0.0f32, |m, x| m.max(x.abs()));
            let k = if level > self.fast { self.att } else { self.rel };
            self.fast = flush(level + (self.fast - level) * k);
            self.slow = flush(level + (self.slow - level) * self.slow_coef);
            let t = self.fast - self.slow;
            let target = (1.0 + 3.0 * attack * t.max(0.0) + 3.0 * sustain * (-t).max(0.0)).clamp(0.0, 4.0);
            self.gain = flush(self.gain + (target - self.gain) * self.smooth);
            let m = self.mix.next();
            for c in 0..ch {
                let Some(x) = io[c].get(n).copied() else { continue };
                let dry = if x.is_finite() { x } else { 0.0 };
                if let Some(out) = io[c].get_mut(n) {
                    *out = dry * (1.0 - m) + dry * self.gain * m;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every shape returns a full -1..1 cycle, so a depthed tremolo really reaches silence.
    #[test]
    fn shapes_sweep_the_whole_range() {
        for shape in 0..SHAPES.len() {
            let v: Vec<f32> = (0..64).map(|i| shape_at(shape, i as f32 / 64.0)).collect();
            let lo = v.iter().copied().fold(f32::INFINITY, f32::min);
            let hi = v.iter().copied().fold(f32::NEG_INFINITY, f32::max);
            assert!(lo > -1.05 && hi < 1.05, "{shape}");
            assert!(hi - lo > 1.5, "{shape} only moves {lo}..{hi}");
        }
    }
}
