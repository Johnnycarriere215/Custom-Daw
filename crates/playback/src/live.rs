//! Live mode's sound player: samples straight to the output, notes straight from the MIDI input.
//!
//! There is no session, no track and no transport here. A Live set is a handful of recordings
//! mapped to MIDI notes, mixed in the device callback itself, so a pad sounds one device buffer
//! after its message arrives rather than one UI frame later. A pad plays once (a drum hit, a
//! stab) or loops until it is hit again (the wind), and the whole set has a master level and a
//! two-band tone for an uneven room.

use std::sync::Arc;

/// How many pads may sound at once.
pub const MAX_VOICES: usize = 32;

/// Fades, so a pad starts and stops without a click.
const FADE_IN_MS: f32 = 2.0;
const FADE_OUT_MS: f32 = 8.0;
/// The tone's corner: below it is **Low**, above it **High**.
const TONE_HZ: f32 = 700.0;

/// A recording a Live pad plays, kept at its own rate (the mixer resamples as it reads).
#[derive(Debug)]
pub struct LiveSound {
    pub name: String,
    /// Planar audio, `rate` frames a second.
    pub channels: Vec<Vec<f32>>,
    pub rate: f64,
}

impl LiveSound {
    /// Frames in the recording (0 for an empty one).
    pub fn frames(&self) -> usize {
        self.channels.first().map_or(0, Vec::len)
    }

    /// Seconds it lasts.
    pub fn seconds(&self) -> f64 {
        if self.rate > 0.0 { self.frames() as f64 / self.rate } else { 0.0 }
    }
}

/// One pad: a note, the recording it plays and how it is played.
#[derive(Debug, Clone)]
pub struct LivePad {
    /// The MIDI note that plays this pad.
    pub note: u8,
    pub sound: Option<Arc<LiveSound>>,
    /// Level trim in dB.
    pub gain_db: f32,
    /// Loops until the pad is hit again (the wind), instead of playing once.
    pub looping: bool,
}

impl LivePad {
    fn gain(&self) -> f32 {
        gain(self.gain_db)
    }
}

/// Everything one song's pads need: its sounds, its notes and its output level.
#[derive(Debug, Clone, Default)]
pub struct LiveSet {
    pub name: String,
    pub pads: Vec<LivePad>,
    pub master_db: f32,
    /// The two-band tone: below [`TONE_HZ`] and above it, in dB.
    pub low_db: f32,
    pub high_db: f32,
}

impl LiveSet {
    /// The pad that plays `note`, if the song has one.
    pub fn pad(&self, note: u8) -> Option<&LivePad> {
        self.pads.iter().find(|p| p.note == note && p.sound.is_some())
    }

    /// Whether any pad plays `note` (a pad with no recording is still a mapping).
    pub fn has_note(&self, note: u8) -> bool {
        self.pads.iter().any(|p| p.note == note)
    }
}

fn gain(db: f32) -> f32 {
    if db.is_finite() { 10f32.powf(db.clamp(-60.0, 24.0) / 20.0) } else { 1.0 }
}

/// One sounding pad.
struct Voice {
    sound: Arc<LiveSound>,
    note: u8,
    /// Frames into the recording, held as a float so a resampled one plays at its own pitch.
    pos: f64,
    /// Recording frames read per device frame.
    step: f64,
    gain: f32,
    looping: bool,
    /// 0 just started, 1 at full level, and down again once it is stopping.
    env: f32,
    attack: f32,
    release: f32,
    stopping: bool,
}

impl Voice {
    /// The recording's sample at the current position, interpolated; a mono recording feeds both
    /// sides.
    fn read(&self, ch: usize) -> f32 {
        let Some(c) = self.sound.channels.get(ch).or_else(|| self.sound.channels.first()) else { return 0.0 };
        if c.len() < 2 {
            return 0.0;
        }
        let i = (self.pos.floor() as usize).min(c.len() - 1);
        let next = if i + 1 < c.len() { i + 1 } else { 0 };
        let f = (self.pos - i as f64) as f32;
        c[i] * (1.0 - f) + c[next] * f
    }
}

/// The pads of the song on stage, mixed in the audio callback.
#[derive(Default)]
pub(crate) struct LiveMixer {
    set: Option<Arc<LiveSet>>,
    voices: Vec<Voice>,
    sr: f32,
    /// The tone's split filter, per side.
    low: [f32; 2],
    coef: f32,
    master: f32,
    low_gain: f32,
    high_gain: f32,
    attack: f32,
    release: f32,
}

impl LiveMixer {
    /// Stage a song's set (`None`: Live is off and the session plays as usual). A new set stops
    /// whatever was sounding, so a song change never leaves the last song's wind running.
    pub(crate) fn set(&mut self, set: Option<Arc<LiveSet>>, device_rate: f32) {
        self.sr = if device_rate.is_finite() && device_rate > 0.0 { device_rate } else { 48_000.0 };
        self.attack = 1.0 / (FADE_IN_MS / 1000.0 * self.sr).max(1.0);
        self.release = 1.0 / (FADE_OUT_MS / 1000.0 * self.sr).max(1.0);
        self.coef = 1.0 - (-std::f32::consts::TAU * TONE_HZ / self.sr).exp();
        self.voices.clear();
        self.low = [0.0; 2];
        if let Some(s) = &set {
            self.master = gain(s.master_db);
            self.low_gain = gain(s.low_db);
            self.high_gain = gain(s.high_db);
        }
        self.set = set;
    }

    /// Whether a song is on stage.
    pub(crate) fn active(&self) -> bool {
        self.set.is_some()
    }

    /// The set on stage, for tests and for the UI's readback.
    #[cfg(test)]
    pub(crate) fn staged(&self) -> Option<&Arc<LiveSet>> {
        self.set.as_ref()
    }

    /// A pad was hit. A looping pad toggles: the wind starts on the first hit and stops on the
    /// next. One-shot pads always start, however often they are hit.
    pub(crate) fn note_on(&mut self, note: u8, velocity: u8) {
        let Some(set) = self.set.clone() else { return };
        let Some(pad) = set.pad(note).cloned() else { return };
        let Some(sound) = pad.sound.clone() else { return };
        if pad.looping && self.voices.iter().any(|v| v.note == note && v.looping && !v.stopping) {
            for v in self.voices.iter_mut().filter(|v| v.note == note && v.looping) {
                v.stopping = true;
            }
            return;
        }
        if self.voices.len() >= MAX_VOICES {
            // The oldest goes, so a pad is never silent for want of a voice.
            self.voices.remove(0);
        }
        let velocity = (f32::from(velocity) / 127.0).clamp(0.0, 1.0);
        let step = if self.sr > 0.0 { sound.rate / f64::from(self.sr) } else { 1.0 };
        self.voices.push(Voice {
            sound,
            note,
            pos: 0.0,
            step,
            gain: pad.gain() * velocity,
            looping: pad.looping,
            env: 0.0,
            attack: self.attack,
            release: self.release,
            stopping: false,
        });
    }

    /// Stop every loop at once (a panic button, and what All Notes Off does).
    pub(crate) fn all_off(&mut self) {
        for v in &mut self.voices {
            v.stopping = true;
        }
    }

    /// The next device frame: every sounding pad, the tone, then the master level.
    pub(crate) fn next_frame(&mut self) -> (f32, f32) {
        let (mut l, mut r) = (0.0f32, 0.0f32);
        let mut i = 0;
        while i < self.voices.len() {
            let v = &mut self.voices[i];
            let g = v.gain * v.env;
            l += v.read(0) * g;
            r += v.read(1) * g;
            if v.stopping {
                v.env -= v.release;
            } else if v.env < 1.0 {
                v.env = (v.env + v.attack).min(1.0);
            }
            v.pos += v.step;
            let frames = v.sound.frames() as f64;
            if v.looping && frames > 1.0 {
                while v.pos >= frames {
                    v.pos -= frames;
                }
            } else if v.pos >= frames {
                // The recording has played out: fade its last moments, then let it go.
                v.stopping = true;
                v.pos = frames;
            }
            if v.stopping && v.env <= 0.0 {
                self.voices.remove(i);
            } else {
                i += 1;
            }
        }
        let (mut l, mut r) = (l, r);
        if self.active() {
            self.low[0] += (l - self.low[0]) * self.coef;
            self.low[1] += (r - self.low[1]) * self.coef;
            l = self.low[0] * self.low_gain + (l - self.low[0]) * self.high_gain;
            r = self.low[1] * self.low_gain + (r - self.low[1]) * self.high_gain;
            l *= self.master;
            r *= self.master;
        }
        (l, r)
    }

    /// How many pads are sounding (0 in silence), for tests.
    #[cfg(test)]
    pub(crate) fn voices(&self) -> usize {
        self.voices.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sound(rate: f64, len: usize, value: f32) -> Arc<LiveSound> {
        Arc::new(LiveSound { name: "tone".into(), channels: vec![vec![value; len], vec![value; len]], rate })
    }

    fn set(pads: Vec<LivePad>) -> Arc<LiveSet> {
        Arc::new(LiveSet { name: "Set".into(), pads, ..LiveSet::default() })
    }

    fn pad(note: u8, sound: Arc<LiveSound>, looping: bool, gain_db: f32) -> LivePad {
        LivePad { note, sound: Some(sound), gain_db, looping }
    }

    /// A hit sounds, its level is the pad's trim and the master's, and it stops at the end of the
    /// recording instead of ringing forever.
    #[test]
    fn a_pad_plays_its_recording_once() {
        let mut m = LiveMixer::default();
        m.set(Some(set(vec![pad(36, sound(48_000.0, 480, 0.5), false, -6.0)])), 48_000.0);
        m.note_on(36, 127);
        assert_eq!(m.voices(), 1);
        let mut peak = 0.0f32;
        for _ in 0..2_000 {
            let (l, r) = m.next_frame();
            peak = peak.max(l.abs()).max(r.abs());
            assert_eq!(l, r, "a mono pad feeds both sides");
        }
        // 0.5 × −6 dB, through the master's 0 dB.
        let want = 0.5 * gain(-6.0);
        assert!((peak - want).abs() < 0.02, "peak {peak}, want {want}");
        assert_eq!(m.voices(), 0, "the recording ends, and the voice with it");
    }

    /// A looping pad toggles: hit once it starts and stays, hit again it stops.
    #[test]
    fn a_looping_pad_starts_and_stops_on_the_same_note() {
        let mut m = LiveMixer::default();
        // Ten frames long: it starts over and over if it really loops.
        m.set(Some(set(vec![pad(60, sound(48_000.0, 10, 0.25), true, 0.0)])), 48_000.0);
        m.note_on(60, 100);
        assert_eq!(m.voices(), 1, "the wind starts");
        for i in 0..1_000 {
            let (l, _) = m.next_frame();
            // Past the 2 ms fade in, it never falls silent, however short the file it loops.
            if i > 200 {
                assert!(l.abs() > 0.1, "and keeps sounding, however short the file");
            }
        }
        assert_eq!(m.voices(), 1);
        m.note_on(60, 100);
        // The stop is an 8 ms fade, so it is gone well inside 800 frames at 48 kHz.
        for _ in 0..800 {
            m.next_frame();
        }
        assert_eq!(m.voices(), 0, "the next hit stops it, after a fade");
    }

    /// A song change stops the last song's loops: the wind of song one does not play through
    /// song two.
    #[test]
    fn staging_another_song_silences_the_last_one() {
        let mut m = LiveMixer::default();
        m.set(Some(set(vec![pad(60, sound(48_000.0, 64, 0.5), true, 0.0)])), 48_000.0);
        m.note_on(60, 100);
        assert_eq!(m.voices(), 1);
        m.set(Some(set(vec![pad(60, sound(48_000.0, 64, 0.5), true, 0.0)])), 48_000.0);
        assert_eq!(m.voices(), 0);
        assert_eq!(m.next_frame(), (0.0, 0.0), "nothing of the old song is left");
    }

    /// A note with no pad on it plays nothing, and a pad with no recording is silent rather than
    /// a missing note.
    #[test]
    fn notes_without_a_sound_do_nothing() {
        let mut m = LiveMixer::default();
        m.set(Some(set(vec![LivePad { note: 40, sound: None, gain_db: 0.0, looping: false }])), 48_000.0);
        m.note_on(40, 100);
        m.note_on(99, 100);
        assert_eq!(m.voices(), 0);
        assert_eq!(m.next_frame(), (0.0, 0.0));
    }

    /// The tone shelves what is below it and above it, so a boomy room can be quietened and a
    /// dull one brightened.
    #[test]
    fn the_tone_and_the_master_change_the_level() {
        let staged = |low: f32, high: f32, master: f32| {
            let mut m = LiveMixer::default();
            let s = Arc::new(LiveSet {
                name: "S".into(),
                pads: vec![pad(36, sound(48_000.0, 4_800, 0.4), false, 0.0)],
                master_db: master,
                low_db: low,
                high_db: high,
            });
            m.set(Some(s), 48_000.0);
            m.note_on(36, 127);
            let mut peak = 0.0f32;
            for _ in 0..4_800 {
                peak = peak.max(m.next_frame().0.abs());
            }
            peak
        };
        let flat = staged(0.0, 0.0, 0.0);
        // A steady signal is all "low": cutting the lows cuts it.
        let quiet = staged(-12.0, 0.0, 0.0);
        assert!(quiet < flat * 0.6, "low cut: {quiet} against {flat}");
        let quieter = staged(0.0, 0.0, -12.0);
        assert!(quieter < flat * 0.6, "master: {quieter} against {flat}");
    }

    /// A pad's velocity trims its level, as a controller's harder hit should.
    #[test]
    fn velocity_trims_a_pad() {
        let peak_at = |velocity: u8| {
            let mut m = LiveMixer::default();
            m.set(Some(set(vec![pad(36, sound(48_000.0, 480, 0.8), false, 0.0)])), 48_000.0);
            m.note_on(36, velocity);
            let mut peak = 0.0f32;
            for _ in 0..1_000 {
                peak = peak.max(m.next_frame().0.abs());
            }
            peak
        };
        let (soft, hard) = (peak_at(32), peak_at(127));
        assert!(soft < hard * 0.5, "soft {soft}, hard {hard}");
    }
}
