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

/// The fades a pad has unless it asks for its own, so it starts and stops without a click.
const FADE_IN_MS: f32 = 2.0;
const FADE_OUT_MS: f32 = 8.0;
/// The longest fade a pad may ask for, in seconds.
const MAX_FADE_S: f32 = 10.0;
/// The shortest: a hair above nothing, so a fade always ends instead of hanging.
const MIN_FADE_S: f32 = 0.0005;
/// How long a sound with a held end takes to die away when it is not looping.
const HOLD_END_S: f32 = 3.0;
/// The softest hit an even set plays. Anything fainter is a pad shaken by its neighbour, which full
/// level would turn into a note nobody played.
const FAINTEST: u8 = 10;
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
    /// Seconds into the recording where each repeat begins. What comes before plays once: a swell
    /// builds, then holds. Past the end of the recording it is the start.
    pub loop_from: f32,
    /// A hit starts the pad and the next hit fades it out, whatever the recording does at its end:
    /// a one-shot that is held under the song until the pad is hit again.
    pub toggle: bool,
    /// Starting this pad fades out every other pad set the same way, so only one of them sounds.
    pub exclusive: bool,
    /// Seconds the pad takes to reach full level after a hit: its fade in.
    pub fade_in: f32,
    /// Seconds it takes to die away once it is stopped: the next hit on a looping pad, the end of
    /// a one-shot's recording, or **Stop all**.
    pub fade_out: f32,
}

impl LivePad {
    /// A pad with no recording and the default fades: silent until a sound is chosen.
    pub fn plain() -> Self {
        LivePad {
            note: 0,
            sound: None,
            gain_db: 0.0,
            looping: false,
            loop_from: 0.0,
            toggle: false,
            exclusive: false,
            fade_in: FADE_IN_MS / 1000.0,
            fade_out: FADE_OUT_MS / 1000.0,
        }
    }

    fn gain(&self) -> f32 {
        gain(self.gain_db)
    }

    /// The recording's frame each repeat begins at.
    fn loop_frame(&self, sound: &LiveSound) -> f64 {
        let at = (f64::from(self.loop_from) * sound.rate).floor();
        if at > 0.0 && at + 1.0 < sound.frames() as f64 { at } else { 0.0 }
    }
}

/// Everything one song's pads need: its sounds, its notes and its output level.
#[derive(Debug, Clone, Default)]
pub struct LiveSet {
    pub name: String,
    pub pads: Vec<LivePad>,
    /// Notes that play the pad of another note, `(heard, pad's)`: a controller can send more than
    /// one note from the same pad.
    pub aliases: Vec<(u8, u8)>,
    /// Every hit plays at full level, however softly the pad was struck.
    pub even: bool,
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

/// How much of a fade one device frame covers: `seconds` to full level (or to silence), at `sr`.
fn fade(seconds: f32, sr: f32) -> f32 {
    let seconds = if seconds.is_finite() { seconds.clamp(MIN_FADE_S, MAX_FADE_S) } else { FADE_IN_MS / 1000.0 };
    1.0 / (seconds * sr.max(1.0)).max(1.0)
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
    /// How hard the pad was hit, 0..1: the hit and the pad's trim are its level together, so an
    /// edit of the trim keeps the level of what is already sounding.
    velocity: f32,
    looping: bool,
    /// The frame each repeat begins at.
    loop_frame: f64,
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
        let next = if i + 1 < c.len() { i + 1 } else { self.loop_frame as usize };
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
}

impl LiveMixer {
    /// Stage a song's set (`None`: Live is off and the session plays as usual). A new set stops
    /// whatever was sounding, so a song change never leaves the last song's wind running.
    pub(crate) fn set(&mut self, set: Option<Arc<LiveSet>>, device_rate: f32) {
        self.sr = if device_rate.is_finite() && device_rate > 0.0 { device_rate } else { 48_000.0 };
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

    /// The song on stage was edited (a sound chosen, a level changed, a pad's fades or its way of
    /// playing changed, a pad added or removed): put the edit on stage too. Whatever is sounding
    /// carries on while its own pad still holds the same recording — choosing the kick's sound
    /// does not cut the wind — and a pad whose recording changed, or that is gone, fades out.
    pub(crate) fn update(&mut self, set: Option<Arc<LiveSet>>, device_rate: f32) {
        let rate = if device_rate.is_finite() && device_rate > 0.0 { device_rate } else { 48_000.0 };
        let Some(set) = set else {
            self.set(None, device_rate);
            return;
        };
        if !self.active() || rate != self.sr {
            // Nothing is on stage yet, or the device changed under it: this is a stage, not an edit.
            self.set(Some(set), device_rate);
            return;
        }
        self.master = gain(set.master_db);
        self.low_gain = gain(set.low_db);
        self.high_gain = gain(set.high_db);
        for voice in &mut self.voices {
            match set.pad(voice.note) {
                Some(pad) if pad.sound.as_ref().is_some_and(|s| Arc::ptr_eq(s, &voice.sound)) => {
                    voice.gain = pad.gain() * voice.velocity;
                    voice.looping = pad.looping;
                    voice.loop_frame = pad.loop_frame(&voice.sound);
                    voice.attack = fade(pad.fade_in, self.sr);
                    voice.release = fade(pad.fade_out, self.sr);
                }
                _ => voice.stopping = true,
            }
        }
        self.set = Some(set);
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

    /// A pad was hit. A pad that holds (`toggle`, and every looping pad) starts on the first hit
    /// and fades out on the next one, whatever its recording does at its end: the wind, and any
    /// one-shot set to be held under the song. Other one-shot pads always start again.
    pub(crate) fn note_on(&mut self, note: u8, velocity: u8) {
        let sr = self.sr;
        let Some(set) = self.set.clone() else { return };
        if set.even && velocity < FAINTEST {
            return;
        }
        let note = set.aliases.iter().find(|(heard, _)| *heard == note).map_or(note, |(_, pad)| *pad);
        let Some(pad) = set.pad(note).cloned() else { return };
        let Some(sound) = pad.sound.clone() else { return };
        if (pad.toggle || pad.looping) && self.voices.iter().any(|v| v.note == note && !v.stopping) {
            for v in self.voices.iter_mut().filter(|v| v.note == note) {
                v.stopping = true;
            }
            return;
        }
        if pad.exclusive {
            for v in self.voices.iter_mut().filter(|v| set.pad(v.note).is_some_and(|p| p.exclusive)) {
                v.stopping = true;
            }
        }
        if self.voices.len() >= MAX_VOICES {
            // The oldest goes, so a pad is never silent for want of a voice.
            self.voices.remove(0);
        }
        let velocity = if set.even { 1.0 } else { (f32::from(velocity) / 127.0).clamp(0.0, 1.0) };
        let step = if self.sr > 0.0 { sound.rate / f64::from(self.sr) } else { 1.0 };
        self.voices.push(Voice {
            loop_frame: pad.loop_frame(&sound),
            sound,
            note,
            pos: 0.0,
            step,
            gain: pad.gain() * velocity,
            velocity,
            looping: pad.looping,
            env: 0.0,
            attack: fade(pad.fade_in, sr),
            release: fade(pad.fade_out, sr),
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
            // Not looping, the held end is only there to die away over.
            let ending = !v.looping && v.loop_frame > 0.0 && v.pos >= v.loop_frame;
            let g = v.gain * v.env;
            l += v.read(0) * g;
            r += v.read(1) * g;
            if v.stopping {
                v.env -= v.release;
            } else if ending {
                v.env -= fade(HOLD_END_S, self.sr);
            } else if v.env < 1.0 {
                v.env = (v.env + v.attack).min(1.0);
            }
            v.pos += v.step;
            let frames = v.sound.frames() as f64;
            if v.looping && frames > 1.0 {
                while v.pos >= frames {
                    v.pos -= frames - v.loop_frame;
                }
            } else if v.pos >= frames {
                // The recording has played out: fade its last moments, then let it go.
                v.stopping = true;
                v.pos = frames;
            }
            if (v.stopping || ending) && v.env <= 0.0 {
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

    /// How many pads are sounding (0 in silence).
    pub(crate) fn voices(&self) -> usize {
        self.voices.len()
    }

    /// Whether `note`'s pad is sounding and has not begun to stop (tests only).
    #[cfg(test)]
    pub(crate) fn voices_sounding(&self, note: u8) -> bool {
        self.voices.iter().any(|v| v.note == note && !v.stopping)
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
        LivePad { note, sound: Some(sound), gain_db, looping, ..LivePad::plain() }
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

    /// A pad's own fade in is what it takes to reach full level, so the wind can creep in over
    /// seconds instead of starting at once.
    #[test]
    fn a_pad_fades_in_over_its_own_time() {
        let mut m = LiveMixer::default();
        let slow = LivePad { fade_in: 0.1, fade_out: 0.008, ..pad(36, sound(48_000.0, 48_000, 1.0), false, 0.0) };
        m.set(Some(set(vec![slow])), 48_000.0);
        m.note_on(36, 127);
        // A tenth of a second at 48 kHz is 4800 frames: a quarter of the way in it is still quiet.
        let mut early = 0.0f32;
        for _ in 0..1_200 {
            early = early.max(m.next_frame().0.abs());
        }
        assert!(early < 0.35, "early level {early} is under a quarter of the way up");
        let mut full = 0.0f32;
        for _ in 0..4_000 {
            full = full.max(m.next_frame().0.abs());
        }
        assert!(full > 0.9, "and reaches the recording's own level ({full})");
    }

    /// Hitting a looping pad again fades it out over its own time: the wind dies away instead of
    /// cutting off.
    #[test]
    fn a_looping_pad_fades_out_over_its_own_time() {
        let mut m = LiveMixer::default();
        let slow = LivePad { fade_in: 0.002, fade_out: 0.1, ..pad(60, sound(48_000.0, 64, 0.5), true, 0.0) };
        m.set(Some(set(vec![slow])), 48_000.0);
        m.note_on(60, 127);
        for _ in 0..1_000 {
            m.next_frame();
        }
        m.note_on(60, 127);
        // Most of a tenth of a second later it is still sounding, and quieter than it was.
        let mut late = 0.0f32;
        for _ in 0..3_600 {
            late = late.max(m.next_frame().0.abs());
        }
        assert!(m.voices() == 1, "the fade is still running");
        assert!(late > 0.01, "and it is still audible ({late})");
        for _ in 0..2_000 {
            m.next_frame();
        }
        assert_eq!(m.voices(), 0, "gone once the fade is over");
    }

    /// Any one-shot can be held the same way a loop is: a hit starts it, the next hit fades it out
    /// instead of retriggering it.
    #[test]
    fn a_one_shot_set_to_start_and_stop_latches() {
        let mut m = LiveMixer::default();
        // A second long: far longer than the hits below, so its own end is not what silences it.
        let held = LivePad { toggle: true, fade_in: 0.002, fade_out: 0.05, ..pad(50, sound(48_000.0, 48_000, 0.5), false, 0.0) };
        m.set(Some(set(vec![held])), 48_000.0);
        m.note_on(50, 127);
        for _ in 0..1_000 {
            m.next_frame();
        }
        assert_eq!(m.voices(), 1, "it is held under the song, not left to end");
        m.note_on(50, 127);
        let mut audible = 0.0f32;
        for _ in 0..1_000 {
            audible = audible.max(m.next_frame().0.abs());
        }
        assert!(audible > 0.0, "the next hit is a fade, not a cut");
        for _ in 0..3_000 {
            m.next_frame();
        }
        assert_eq!(m.voices(), 0, "and it is gone once the fade is over");
    }

    /// Pads that sound one at a time hand over to each other: the next one fades out the last, and
    /// a pad outside the group plays on.
    #[test]
    fn an_exclusive_pad_stops_the_others_of_its_kind() {
        let mut m = LiveMixer::default();
        let synth = |note| LivePad { toggle: true, exclusive: true, ..pad(note, sound(48_000.0, 48_000, 0.5), false, 0.0) };
        m.set(Some(set(vec![synth(50), synth(51), pad(60, sound(48_000.0, 64, 0.5), true, 0.0)])), 48_000.0);
        m.note_on(60, 100);
        m.note_on(50, 100);
        m.note_on(51, 100);
        assert!(!m.voices_sounding(50), "the first synth is on its way out");
        assert!(m.voices_sounding(51), "the next one has taken over");
        assert!(m.voices_sounding(60), "the wind is not one of them");
        m.note_on(51, 100);
        assert!(!m.voices_sounding(51), "its own second hit still stops it");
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

    /// Editing the song on stage is heard at once: a pad given another recording plays that one
    /// from the next hit, and editing one pad does not cut what another is playing.
    #[test]
    fn an_edit_on_stage_reaches_the_playing_set() {
        let mut m = LiveMixer::default();
        let wind = sound(48_000.0, 64, 0.5);
        m.set(Some(set(vec![pad(60, wind.clone(), true, 0.0), pad(36, sound(48_000.0, 4_800, 0.2), false, 0.0)])), 48_000.0);
        m.note_on(60, 100);
        assert_eq!(m.voices(), 1, "the wind is sounding");
        // The kick's recording is replaced on the song that is already on stage.
        let new_kick = sound(48_000.0, 4_800, 0.9);
        m.update(Some(set(vec![pad(60, wind.clone(), true, 0.0), pad(36, new_kick.clone(), false, 0.0)])), 48_000.0);
        assert_eq!(m.voices(), 1, "and the wind is not cut by an edit of another pad");
        assert!(m.voices() == 1 && m.voices_sounding(60), "still sounding on its own note");
        m.note_on(36, 127);
        let mut peak = 0.0f32;
        for _ in 0..1_000 {
            peak = peak.max(m.next_frame().0.abs());
        }
        // The new recording is the one that plays: 0.9 under the wind's 0.5, not 0.2 under it.
        assert!(peak > 1.0, "the chosen recording sounds: peak {peak}");
        let staged = m.staged().cloned().expect("still on stage");
        let kick = staged.pad(36).expect("the kick pad");
        assert!(kick.sound.as_ref().is_some_and(|s| Arc::ptr_eq(s, &new_kick)), "the edit is the set on stage");
    }

    /// A pad whose own recording is replaced stops: it is no longer the same sound, and starting
    /// the new one would be a hit, not an edit.
    #[test]
    fn replacing_a_sounding_recording_fades_that_pad_out() {
        let mut m = LiveMixer::default();
        m.set(Some(set(vec![pad(36, sound(48_000.0, 4_800, 0.5), false, 0.0)])), 48_000.0);
        m.note_on(36, 127);
        assert_eq!(m.voices(), 1);
        m.update(Some(set(vec![pad(36, sound(48_000.0, 4_800, 0.5), false, 0.0)])), 48_000.0);
        assert_eq!(m.voices(), 1, "it fades, it is not cut");
        for _ in 0..1_000 {
            m.next_frame();
        }
        assert_eq!(m.voices(), 0, "and it is gone once the fade is over");
    }

    /// A note with no pad on it plays nothing, and a pad with no recording is silent rather than
    /// a missing note.
    #[test]
    fn notes_without_a_sound_do_nothing() {
        let mut m = LiveMixer::default();
        m.set(Some(set(vec![LivePad { note: 40, sound: None, ..LivePad::plain() }])), 48_000.0);
        m.note_on(40, 100);
        m.note_on(99, 100);
        assert_eq!(m.voices(), 0);
        assert_eq!(m.next_frame(), (0.0, 0.0));
    }

    /// A loop with a start of its own plays what comes before it once, then holds the rest. One that
    /// starts past the recording repeats the whole of it.
    #[test]
    fn a_loop_can_begin_partway_into_its_sound() {
        let ramp: Vec<f32> = (0..1_000).map(|i| if i < 600 { 0.1 } else { 0.5 }).collect();
        let sound = Arc::new(LiveSound { name: "Swell".into(), channels: vec![ramp], rate: 48_000.0 });
        let lowest_after = |loop_from: f32| {
            let mut m = LiveMixer::default();
            let held = LivePad { loop_from, ..pad(36, sound.clone(), true, 0.0) };
            m.set(Some(Arc::new(LiveSet { pads: vec![held], ..LiveSet::default() })), 48_000.0);
            m.note_on(36, 127);
            (0..5_000).map(|_| m.next_frame().0).skip(900).fold(f32::MAX, f32::min)
        };
        assert!(lowest_after(700.0 / 48_000.0) > 0.4, "the quiet beginning is not heard again");
        assert!(lowest_after(0.0) < 0.2);
        for odd in [9.0, -1.0, f32::NAN, f32::INFINITY] {
            assert!(lowest_after(odd) < 0.2);
        }
    }

    /// Switched off its loop, a sound with a held end plays its beginning and then dies away before
    /// its recording is over, even when the loop is switched off while it is holding.
    #[test]
    fn a_held_end_dies_away_without_its_loop() {
        let sr = 48_000.0;
        let long = sound(sr, 48_000 * 10, 0.4);
        let set = |looping: bool| {
            let held = LivePad { loop_from: 1.0, ..pad(36, long.clone(), looping, 0.0) };
            Some(Arc::new(LiveSet { pads: vec![held], ..LiveSet::default() }))
        };
        let run = |m: &mut LiveMixer, seconds: usize| (0..48_000 * seconds).for_each(|_| _ = m.next_frame());
        let mut m = LiveMixer::default();
        m.set(set(false), sr as f32);
        m.note_on(36, 127);
        run(&mut m, 1);
        assert_eq!(m.voices(), 1, "the beginning plays in full");
        run(&mut m, 5);
        assert_eq!(m.voices(), 0);

        m.update(set(true), sr as f32);
        m.note_on(36, 127);
        run(&mut m, 15);
        assert_eq!(m.voices(), 1, "looping, it holds");
        m.update(set(false), sr as f32);
        run(&mut m, 5);
        assert_eq!(m.voices(), 0);
    }

    /// With dynamics off a soft hit is as loud as a hard one; with them on it is quieter.
    #[test]
    fn an_even_set_plays_every_hit_at_the_same_level() {
        let level = |even: bool, velocity: u8| {
            let mut m = LiveMixer::default();
            let pads = vec![pad(36, sound(48_000.0, 4_800, 0.4), false, 0.0)];
            m.set(Some(Arc::new(LiveSet { pads, even, ..LiveSet::default() })), 48_000.0);
            m.note_on(36, velocity);
            (0..2_000).map(|_| m.next_frame().0.abs()).fold(0.0, f32::max)
        };
        assert!(level(false, 40) < level(false, 127));
        assert_eq!(level(true, 40), level(true, 127));
        assert!(level(false, 1) > 0.0);
        assert_eq!(level(true, 1), 0.0, "a neighbour's shake is not played loud");
    }

    /// A pad that sends two notes is one pad: either starts it, and the other then stops it.
    #[test]
    fn a_pad_answers_to_every_note_it_sends() {
        let mut m = LiveMixer::default();
        let held = LivePad { toggle: true, ..pad(38, sound(48_000.0, 4_800, 0.4), false, 0.0) };
        m.set(Some(Arc::new(LiveSet { pads: vec![held], aliases: vec![(41, 38)], ..LiveSet::default() })), 48_000.0);
        m.note_on(41, 100);
        assert!(m.voices_sounding(38));
        m.note_on(38, 100);
        assert!(!m.voices_sounding(38));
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
                ..LiveSet::default()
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
