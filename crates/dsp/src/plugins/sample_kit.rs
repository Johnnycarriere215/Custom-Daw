//! Sample Kit: a drum kit made of recordings, on the Drum Synth's note map.
//!
//! The host hands over one sample ([`Plugin::set_sample`]) holding every pad's audio end to end,
//! and each pad's **Start** parameter says where its part begins as a percentage of that sample;
//! a pad therefore runs from its own start to the next pad's, the last one to the end. That keeps
//! a whole kit of WAV files in the session's single sample slot, so the step grid, the pads and the
//! keys all work exactly as they do on a synthesised kit. Pads are one-shots: a hit plays its
//! recording through, whatever the key does next.

use std::sync::Arc;

use super::synth::{Event, EventKind, EventQueue, MAX_EVENTS};
use crate::params::{Params, lin, param_plumbing};
use crate::util::{Smoother, frames_in, ms_to_samples, sane_channels, sane_sr};
use crate::{Category, ParamInfo, Plugin, PluginInfo, SampleSource, Unit, db_to_gain};

/// The pads in note order: the Drum Synth's notes, so a clip sounds the same on either kit.
const NOTES: [u8; PADS] = [36, 38, 37, 42, 46, 41, 45, 47, 50, 49, 51, 56];
const PADS: usize = 12;

const LEVEL: usize = 0;
const STARTS: usize = 1;

/// A pool of 16 voices: enough for a roll, a flam and a long crash at once.
const VOICES: usize = 16;
/// Fade in and out at a pad's edges, so cutting a recording never clicks.
const FADE_MS: f32 = 2.0;

macro_rules! kit_params {
    ($($name:literal),+ $(,)?) => {
        [
            lin("level", "Level", -48.0, 6.0, 0.0, Unit::Db),
            $(lin($name, $name, 0.0, 100.0, 0.0, Unit::Percent)),+
        ]
    };
}

static KIT_PARAMS: [ParamInfo; STARTS + PADS] = kit_params!(
    "Kick Start",
    "Snare Start",
    "Clap Start",
    "Closed Hat Start",
    "Open Hat Start",
    "Floor Tom Start",
    "Low Tom Start",
    "Mid Tom Start",
    "High Tom Start",
    "Crash Start",
    "Ride Start",
    "Cowbell Start",
);

pub static SAMPLE_KIT_INFO: PluginInfo = PluginInfo {
    id: "sample_kit",
    name: "Sample Kit",
    short_name: "Kit",
    category: Category::Instrument,
    params: &KIT_PARAMS,
    is_instrument: true,
    audiosuite: false,
};

#[derive(Debug, Clone, Copy)]
struct Voice {
    /// Read position in the sample's frames.
    pos: f64,
    /// The pad's first and last frame (exclusive).
    span: (f64, f64),
    gain: f32,
    /// Frames a hit keeps above zero after its last frame.
    fade: f64,
    /// Order in which hits arrived, so the oldest voice can be stolen.
    age: u64,
    active: bool,
}

impl Voice {
    const fn new() -> Self {
        Self { pos: 0.0, span: (0.0, 0.0), gain: 0.0, fade: 1.0, age: 0, active: false }
    }
}

/// A drum kit played from recordings.
pub struct SampleKit {
    p: Params,
    sr: f32,
    ch: usize,
    sample: Option<Arc<dyn SampleSource>>,
    /// Frames in the sample (0 = nothing to play).
    len: usize,
    sample_sr: f32,
    voices: [Voice; VOICES],
    events: EventQueue,
    counter: u64,
    level: Smoother,
}

impl Default for SampleKit {
    fn default() -> Self {
        Self::new()
    }
}

impl SampleKit {
    pub fn new() -> Self {
        let mut k = Self {
            p: Params::new(&KIT_PARAMS),
            sr: 48_000.0,
            ch: 0,
            sample: None,
            len: 0,
            sample_sr: 48_000.0,
            voices: [Voice::new(); VOICES],
            events: EventQueue::new(),
            counter: 0,
            level: Smoother::new(1.0),
        };
        k.update();
        k
    }

    /// What a parameter change changes (the parameter plumbing calls this).
    fn update(&mut self) {
        self.level.set(db_to_gain(self.p.v(LEVEL)));
    }

    /// The frames a pad covers: from its own Start to the next pad's, the last to the sample's end.
    fn span(&self, pad: usize) -> (f64, f64) {
        if self.len == 0 || pad >= PADS {
            return (0.0, 0.0);
        }
        let len = self.len as f64;
        let at = |i: usize| f64::from(self.p.v(STARTS + i)).clamp(0.0, 100.0) / 100.0 * len;
        let start = if pad == 0 { 0.0 } else { at(pad) };
        let end = if pad + 1 == PADS { len } else { at(pad + 1) };
        (start.min(len), end.max(start.min(len)))
    }

    fn trigger(&mut self, pad: usize, vel: u8) {
        if vel == 0 || self.len == 0 {
            return;
        }
        let span = self.span(pad);
        if span.1 - span.0 < 1.0 {
            // No recording in this pad: nothing to play.
            return;
        }
        self.counter += 1;
        let idx = self
            .voices
            .iter()
            .position(|v| !v.active)
            .or_else(|| self.voices.iter().enumerate().min_by_key(|(_, v)| v.age).map(|(i, _)| i))
            .unwrap_or(0);
        let age = self.counter;
        let gain = f32::from(vel.min(127)) / 127.0;
        let fade = f64::from(ms_to_samples(FADE_MS, self.sample_sr).max(1.0));
        if let Some(v) = self.voices.get_mut(idx) {
            *v = Voice { pos: span.0, span, gain, fade, age, active: true };
        }
    }

    /// One channel's frame, interpolated (out-of-range reads are silence).
    fn read(&self, ch: usize, pos: f64) -> f32 {
        let Some(src) = self.sample.as_deref() else { return 0.0 };
        let Some(data) = src.channel(ch) else { return 0.0 };
        let i = pos.floor();
        if i < 0.0 || i as usize >= data.len() {
            return 0.0;
        }
        let a = data[i as usize];
        let b = data.get(i as usize + 1).copied().unwrap_or(a);
        let y = a + (b - a) * (pos - i) as f32;
        if y.is_finite() { y } else { 0.0 }
    }

    fn apply(&mut self, kind: EventKind) {
        match kind {
            EventKind::On(note, vel) => {
                if let Some(pad) = NOTES.iter().position(|n| *n == note) {
                    self.trigger(pad, vel);
                }
            }
            // A drum is a hit, not a held note: the key coming up leaves it ringing.
            EventKind::AllOff => self.voices.iter_mut().for_each(|v| v.active = false),
            _ => {}
        }
    }
}

impl Plugin for SampleKit {
    param_plumbing!(SAMPLE_KIT_INFO);

    fn prepare(&mut self, sample_rate: f32, _max_block: usize, channels: usize) {
        self.sr = sane_sr(sample_rate);
        self.ch = sane_channels(channels);
        self.level.set_time(20.0, self.sr);
        self.update();
        self.reset();
    }

    fn reset(&mut self) {
        self.voices.iter_mut().for_each(|v| v.active = false);
        self.events.clear();
        self.level.snap();
    }

    fn process(&mut self, io: &mut [Vec<f32>], frames: usize) {
        let ch = self.ch.min(io.len());
        let frames = frames_in(io, frames, ch);
        for b in io.iter_mut().take(ch) {
            b.iter_mut().take(frames).for_each(|x| *x = 0.0);
        }
        let mut evs = [Event { offset: 0, kind: EventKind::AllOff }; MAX_EVENTS];
        let count = {
            let sorted = self.events.sorted();
            for (d, s) in evs.iter_mut().zip(sorted) {
                *d = *s;
            }
            sorted.len().min(MAX_EVENTS)
        };
        self.events.clear();
        let step = f64::from(self.sample_sr) / f64::from(self.sr);
        let mut next = 0;
        for n in 0..frames {
            while let Some(e) = evs.get(next).filter(|_| next < count) {
                if e.offset > n && n + 1 < frames {
                    break;
                }
                let kind = e.kind;
                self.apply(kind);
                next += 1;
            }
            let level = self.level.next();
            for i in 0..self.voices.len() {
                let v = self.voices[i];
                if !v.active {
                    continue;
                }
                let left = v.span.1 - v.pos;
                if left <= 0.0 {
                    self.voices[i].active = false;
                    continue;
                }
                let since = v.pos - v.span.0;
                let g = v.gain * ((since / v.fade).min(1.0) * (left / v.fade).min(1.0)) as f32;
                for c in 0..ch {
                    let x = self.read(c, v.pos) * g * level;
                    if let Some(buf) = io.get_mut(c) {
                        buf[n] += x;
                    }
                }
                // The read position moves once a frame, not once per channel.
                self.voices[i].pos += step;
                if self.voices[i].pos >= v.span.1 {
                    self.voices[i].active = false;
                }
            }
        }
        // Anything left for an empty or short block plays at its start.
        for e in evs.iter().take(count).skip(next) {
            self.apply(e.kind);
        }
    }

    fn tail_samples(&self) -> usize {
        if self.len == 0 {
            return 0;
        }
        let each = self.len as f64 * f64::from(self.sr) / f64::from(self.sample_sr);
        if each.is_finite() { each.min(1.0e9) as usize } else { 0 }
    }

    fn note_on(&mut self, offset: usize, note: u8, velocity: u8) {
        self.events.push(offset, EventKind::On(note, velocity));
    }

    fn note_off(&mut self, offset: usize, note: u8) {
        self.events.push(offset, EventKind::Off(note));
    }

    fn all_notes_off(&mut self) {
        self.events.push(0, EventKind::AllOff);
    }

    fn set_sample(&mut self, sample: Option<Arc<dyn SampleSource>>) -> bool {
        self.voices.iter_mut().for_each(|v| v.active = false);
        self.len = sample.as_deref().map_or(0, |s| if s.num_channels() == 0 { 0 } else { s.frames() });
        let rate = sample.as_deref().map_or(self.sr, |s| s.sample_rate());
        self.sample_sr = if rate.is_finite() && rate > 0.0 { rate.min(1_536_000.0) } else { self.sr };
        self.sample = sample;
        true
    }
}

#[cfg(test)]
mod tests;
