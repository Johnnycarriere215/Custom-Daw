//! The keys strip: a MIDI keyboard you can plug in and play without setting anything up.
//!
//! It sits under the DAW bar while an input is connected. Picking a sound reuses the selected
//! instrument track, or makes one, sets the sound, input-monitors it and opens the on-screen keys,
//! so the first note is one click away instead of a trip through the Mixer's routing menus.
//!
//! The sounds are settings for the built-in Subtractive Synth, not recordings: every note is
//! synthesised, as the rest of the built-in instruments are.

use super::chrome::pill;
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Map, Value, json};
use soundcraft_model::{TrackId, TrackKind};

/// The port events from the on-screen keys are stamped with, so they travel the same path as a
/// hardware keyboard and a track's input filter sees a real name.
pub const SCREEN_PORT: &str = "On-screen keys";

/// One built-in keyboard sound: a name and the Subtractive Synth settings that make it.
pub struct Sound {
    pub name: &'static str,
    /// What it is, in a few words, for the picker.
    pub about: &'static str,
    /// The Subtractive Synth settings that make the sound, which a new instrument track can take
    /// straight away.
    pub params: &'static [(&'static str, f32)],
}

/// The keys the picker offers, softest first.
pub const SOUNDS: &[Sound] = &[
    Sound {
        name: "Soft Piano",
        about: "Rounded and quiet, good for chords",
        params: &[
            ("osc1_wave", 2.0),
            ("osc2_wave", 2.0),
            ("osc2_detune", 4.0),
            ("osc_mix", 38.0),
            ("cutoff", 6000.0),
            ("resonance", 6.0),
            ("filter_env_amount", 12.0),
            ("amp_attack", 3.0),
            ("amp_decay", 1200.0),
            ("amp_sustain", 26.0),
            ("amp_release", 520.0),
            ("level", -8.0),
        ],
    },
    Sound {
        name: "Bright Piano",
        about: "Harder attack, more top end",
        params: &[
            ("osc1_wave", 3.0),
            ("osc2_wave", 2.0),
            ("osc2_semitones", 12.0),
            ("osc_mix", 34.0),
            ("cutoff", 9500.0),
            ("resonance", 8.0),
            ("filter_env_amount", 22.0),
            ("amp_attack", 2.0),
            ("amp_decay", 900.0),
            ("amp_sustain", 20.0),
            ("amp_release", 450.0),
            ("level", -7.0),
        ],
    },
    Sound {
        name: "E-Piano",
        about: "Bell-like, with a long tail",
        params: &[
            ("osc1_wave", 2.0),
            ("osc2_wave", 2.0),
            ("osc2_semitones", 12.0),
            ("osc2_detune", 6.0),
            ("osc_mix", 55.0),
            ("cutoff", 5200.0),
            ("resonance", 10.0),
            ("filter_env_amount", 35.0),
            ("amp_attack", 4.0),
            ("amp_decay", 1500.0),
            ("amp_sustain", 30.0),
            ("amp_release", 700.0),
            ("level", -8.0),
        ],
    },
    Sound {
        name: "Clav",
        about: "Short and plucky, cuts through a mix",
        params: &[
            ("osc1_wave", 1.0),
            ("osc2_wave", 1.0),
            ("osc2_detune", 2.0),
            ("osc_mix", 45.0),
            ("cutoff", 3800.0),
            ("resonance", 42.0),
            ("filter_env_amount", 60.0),
            ("amp_attack", 1.0),
            ("amp_decay", 320.0),
            ("amp_sustain", 4.0),
            ("amp_release", 200.0),
            ("level", -9.0),
        ],
    },
    Sound {
        name: "Drawbar Organ",
        about: "Holds as long as you do",
        params: &[
            ("osc1_wave", 1.0),
            ("osc2_wave", 1.0),
            ("osc2_semitones", 12.0),
            ("osc_mix", 50.0),
            ("cutoff", 12000.0),
            ("resonance", 0.0),
            ("filter_env_amount", 0.0),
            ("amp_attack", 2.0),
            ("amp_decay", 80.0),
            ("amp_sustain", 100.0),
            ("amp_release", 80.0),
            ("level", -10.0),
        ],
    },
    Sound {
        name: "Music Box",
        about: "Tiny, bright and ringing",
        params: &[
            ("osc1_wave", 2.0),
            ("osc2_wave", 2.0),
            ("osc2_semitones", 24.0),
            ("osc_mix", 45.0),
            ("cutoff", 10000.0),
            ("resonance", 12.0),
            ("filter_env_amount", 40.0),
            ("amp_attack", 1.0),
            ("amp_decay", 700.0),
            ("amp_sustain", 0.0),
            ("amp_release", 620.0),
            ("level", -10.0),
        ],
    },
    Sound {
        name: "Warm Pad",
        about: "Slow swell, wide and soft",
        params: &[
            ("osc1_wave", 0.0),
            ("osc2_wave", 0.0),
            ("osc2_detune", 14.0),
            ("osc_mix", 50.0),
            ("cutoff", 1800.0),
            ("resonance", 18.0),
            ("filter_env_amount", 16.0),
            ("amp_attack", 700.0),
            ("amp_decay", 1800.0),
            ("amp_sustain", 80.0),
            ("amp_release", 1800.0),
            ("level", -12.0),
        ],
    },
    Sound {
        name: "Synth Brass",
        about: "Punchy, with a filter swell",
        params: &[
            ("osc1_wave", 0.0),
            ("osc2_wave", 1.0),
            ("osc2_semitones", 7.0),
            ("osc_mix", 48.0),
            ("cutoff", 2800.0),
            ("resonance", 26.0),
            ("filter_env_amount", 55.0),
            ("amp_attack", 35.0),
            ("amp_decay", 600.0),
            ("amp_sustain", 62.0),
            ("amp_release", 320.0),
            ("level", -10.0),
        ],
    },
    Sound {
        name: "Butter Strings",
        about: "Slow, silky ensemble that sits under everything",
        // Triangles rather than saws, a low corner and almost no resonance: a rounded body with no
        // edge to it, so held chords stay smooth instead of buzzing.
        params: &[
            ("osc1_wave", 3.0),
            ("osc2_wave", 3.0),
            ("osc2_detune", 7.0),
            ("osc_mix", 58.0),
            ("cutoff", 2400.0),
            ("resonance", 4.0),
            ("filter_env_amount", 8.0),
            ("filter_attack", 650.0),
            ("filter_decay", 1600.0),
            ("filter_sustain", 62.0),
            ("filter_release", 1500.0),
            ("amp_attack", 520.0),
            ("amp_decay", 1400.0),
            ("amp_sustain", 92.0),
            ("amp_release", 1800.0),
            ("velocity", 30.0),
            ("level", -11.0),
        ],
    },
    Sound {
        name: "Butter Strings Wide",
        about: "The same silk, spread wider and slower",
        params: &[
            ("osc1_wave", 3.0),
            ("osc2_wave", 3.0),
            ("osc2_detune", 16.0),
            ("osc_mix", 62.0),
            ("cutoff", 2100.0),
            ("resonance", 3.0),
            ("filter_env_amount", 6.0),
            ("filter_attack", 900.0),
            ("filter_decay", 2000.0),
            ("filter_sustain", 66.0),
            ("filter_release", 1900.0),
            ("amp_attack", 850.0),
            ("amp_decay", 1900.0),
            ("amp_sustain", 95.0),
            ("amp_release", 2400.0),
            ("velocity", 22.0),
            ("level", -12.0),
        ],
    },
    Sound {
        name: "Velvet Strings",
        about: "Butter's quiet cousin: darker, softer, slower to open",
        params: &[
            ("osc1_wave", 3.0),
            ("osc2_wave", 3.0),
            ("osc2_detune", 5.0),
            ("osc_mix", 50.0),
            ("cutoff", 1500.0),
            ("resonance", 2.0),
            ("filter_env_amount", 5.0),
            ("filter_attack", 1100.0),
            ("filter_decay", 2200.0),
            ("filter_sustain", 70.0),
            ("filter_release", 2400.0),
            ("amp_attack", 1000.0),
            ("amp_decay", 2200.0),
            ("amp_sustain", 96.0),
            ("amp_release", 3000.0),
            ("velocity", 18.0),
            ("level", -13.0),
        ],
    },
    Sound {
        name: "Warm Choir",
        about: "Held vowels, breathy and slow",
        params: &[
            ("osc1_wave", 3.0),
            ("osc2_wave", 2.0),
            ("osc2_semitones", 12.0),
            ("osc2_detune", 11.0),
            ("osc_mix", 46.0),
            ("cutoff", 1900.0),
            ("resonance", 22.0),
            ("filter_env_amount", 12.0),
            ("filter_attack", 780.0),
            ("filter_decay", 1500.0),
            ("filter_sustain", 58.0),
            ("filter_release", 1600.0),
            ("amp_attack", 620.0),
            ("amp_decay", 1600.0),
            ("amp_sustain", 90.0),
            ("amp_release", 2000.0),
            ("velocity", 25.0),
            ("level", -12.0),
        ],
    },
    Sound {
        name: "Analog Strings",
        about: "Seventies string machine, a little brighter",
        params: &[
            ("osc1_wave", 0.0),
            ("osc2_wave", 1.0),
            ("osc2_detune", 9.0),
            ("osc_mix", 44.0),
            ("cutoff", 2200.0),
            ("resonance", 14.0),
            ("filter_env_amount", 25.0),
            ("filter_attack", 350.0),
            ("filter_decay", 900.0),
            ("filter_sustain", 50.0),
            ("filter_release", 700.0),
            ("amp_attack", 320.0),
            ("amp_decay", 900.0),
            ("amp_sustain", 80.0),
            ("amp_release", 900.0),
            ("velocity", 50.0),
            ("level", -12.0),
        ],
    },
    Sound {
        name: "Glass Keys",
        about: "Clean and bell-like, with a short ring",
        params: &[
            ("osc1_wave", 2.0),
            ("osc2_wave", 3.0),
            ("osc2_semitones", 12.0),
            ("osc2_detune", 3.0),
            ("osc_mix", 42.0),
            ("cutoff", 9000.0),
            ("resonance", 10.0),
            ("filter_env_amount", 30.0),
            ("amp_attack", 2.0),
            ("amp_decay", 900.0),
            ("amp_sustain", 25.0),
            ("amp_release", 700.0),
            ("level", -11.0),
        ],
    },
    Sound {
        name: "Warm Bass",
        about: "Round low end for the bottom of a track",
        params: &[
            ("osc1_wave", 0.0),
            ("osc2_wave", 1.0),
            ("osc2_detune", 4.0),
            ("osc_mix", 46.0),
            ("cutoff", 900.0),
            ("resonance", 20.0),
            ("filter_env_amount", 45.0),
            ("amp_attack", 3.0),
            ("amp_decay", 500.0),
            ("amp_sustain", 45.0),
            ("amp_release", 250.0),
            ("velocity", 60.0),
            ("level", -9.0),
        ],
    },
    Sound {
        name: "Pluck Synth",
        about: "Short and bright, good for arpeggios",
        params: &[
            ("osc1_wave", 0.0),
            ("osc2_wave", 1.0),
            ("osc2_detune", 6.0),
            ("osc_mix", 38.0),
            ("cutoff", 4000.0),
            ("resonance", 30.0),
            ("filter_env_amount", 70.0),
            ("amp_attack", 1.0),
            ("amp_decay", 260.0),
            ("amp_sustain", 0.0),
            ("amp_release", 180.0),
            ("level", -9.0),
        ],
    },
];

/// The plugin every drum kit is made of.
const KIT: &str = "drum_synth";
/// A kit made of recorded pads instead of synthesised ones.
const SAMPLE_KIT: &str = "sample_kit";

/// One drum kit: a name and the Drum Synth settings that make it.
pub struct Kit {
    pub name: &'static str,
    /// What it sounds like, in a few words, for the picker.
    pub about: &'static str,
    /// The Drum Synth settings that make the kit, which a new drum track can take straight away.
    pub params: &'static [(&'static str, f32)],
}

/// The kits the picker offers, from the tightest to the biggest.
pub const KITS: &[Kit] = &[
    Kit {
        name: "Standard Kit",
        about: "A plain acoustic kit, the one to start with",
        params: &[
            ("level", -6.0),
            ("kick_tune", 0.0),
            ("kick_decay", 430.0),
            ("snare_tune", 0.0),
            ("snare_snappy", 55.0),
            ("snare_decay", 300.0),
            ("hat_decay", 100.0),
            ("open_hat_decay", 750.0),
            ("tom_tune", 0.0),
            ("tom_decay", 520.0),
            ("cymbal_decay", 2300.0),
        ],
    },
    Kit {
        name: "Studio Kit",
        about: "Tight and balanced, a clean starting point",
        params: &[
            ("level", -6.0),
            ("kick_tune", 0.0),
            ("kick_decay", 320.0),
            ("snare_tune", 0.0),
            ("snare_snappy", 70.0),
            ("snare_decay", 170.0),
            ("hat_decay", 60.0),
            ("open_hat_decay", 420.0),
            ("tom_tune", 0.0),
            ("tom_decay", 380.0),
            ("cymbal_decay", 1600.0),
        ],
    },
    Kit {
        name: "Big Room",
        about: "Long low kick, wide open hats",
        params: &[
            ("level", -6.0),
            ("kick_tune", -4.0),
            ("kick_decay", 900.0),
            ("snare_tune", -2.0),
            ("snare_snappy", 40.0),
            ("snare_decay", 260.0),
            ("hat_decay", 50.0),
            ("open_hat_decay", 900.0),
            ("tom_tune", -3.0),
            ("tom_decay", 700.0),
            ("cymbal_decay", 2600.0),
        ],
    },
    Kit {
        name: "Dusty Break",
        about: "Dry, soft and slightly off, for old-school beats",
        params: &[
            ("level", -7.0),
            ("kick_tune", -2.0),
            ("kick_decay", 520.0),
            ("snare_tune", -4.0),
            ("snare_snappy", 35.0),
            ("snare_decay", 340.0),
            ("hat_decay", 110.0),
            ("open_hat_decay", 1100.0),
            ("tom_tune", -2.0),
            ("tom_decay", 620.0),
            ("cymbal_decay", 2800.0),
        ],
    },
    Kit {
        name: "Sub Boom",
        about: "Huge tuned kick, sharp snare, tiny hats",
        params: &[
            ("level", -8.0),
            ("kick_tune", -9.0),
            ("kick_decay", 1800.0),
            ("snare_tune", 3.0),
            ("snare_snappy", 85.0),
            ("snare_decay", 210.0),
            ("hat_decay", 35.0),
            ("open_hat_decay", 260.0),
            ("tom_tune", -6.0),
            ("tom_decay", 950.0),
            ("cymbal_decay", 1500.0),
        ],
    },
    Kit {
        name: "Electro Kit",
        about: "Snappy and short, cuts through a busy mix",
        params: &[
            ("level", -6.0),
            ("kick_tune", 2.0),
            ("kick_decay", 220.0),
            ("snare_tune", 4.0),
            ("snare_snappy", 100.0),
            ("snare_decay", 120.0),
            ("hat_decay", 30.0),
            ("open_hat_decay", 200.0),
            ("tom_tune", 3.0),
            ("tom_decay", 300.0),
            ("cymbal_decay", 1100.0),
        ],
    },
    Kit {
        name: "Tabla",
        about: "Hand drums: ringing heads over a gliding bass",
        params: &[
            ("kit", 1.0),
            ("level", -6.0),
            ("kick_tune", 0.0),
            ("kick_decay", 450.0),
            ("snare_tune", 0.0),
            ("snare_snappy", 60.0),
            ("snare_decay", 220.0),
            ("hat_decay", 80.0),
            ("open_hat_decay", 600.0),
            ("tom_tune", 0.0),
            ("tom_decay", 500.0),
            ("cymbal_decay", 2000.0),
        ],
    },
    Kit {
        name: "Tabla Room",
        about: "The same strokes with a longer, roomier ring",
        params: &[
            ("kit", 1.0),
            ("level", -7.0),
            ("kick_tune", -1.0),
            ("kick_decay", 850.0),
            ("snare_tune", 1.0),
            ("snare_snappy", 45.0),
            ("snare_decay", 420.0),
            ("hat_decay", 110.0),
            ("open_hat_decay", 900.0),
            ("tom_tune", -1.0),
            ("tom_decay", 800.0),
            ("cymbal_decay", 3000.0),
        ],
    },
    Kit {
        name: "808 Kit",
        about: "Tuned sub kick, tight snare, cowbell: the trap and drill staple",
        params: &[
            ("kit", 2.0),
            ("level", -5.0),
            ("kick_tune", -5.0),
            ("kick_decay", 1500.0),
            ("snare_tune", 2.0),
            ("snare_snappy", 90.0),
            ("snare_decay", 150.0),
            ("hat_decay", 28.0),
            ("open_hat_decay", 240.0),
            ("tom_tune", -3.0),
            ("tom_decay", 700.0),
            ("cymbal_decay", 1300.0),
        ],
    },
    Kit {
        name: "Phonk Kit",
        about: "Cowbell and a long drifting sub, made for Memphis-style beats",
        params: &[
            ("kit", 3.0),
            ("level", -5.0),
            ("kick_tune", -7.0),
            ("kick_decay", 1200.0),
            ("snare_tune", -1.0),
            ("snare_snappy", 75.0),
            ("snare_decay", 190.0),
            ("hat_decay", 35.0),
            ("open_hat_decay", 320.0),
            ("tom_tune", -5.0),
            ("tom_decay", 850.0),
            ("cymbal_decay", 1500.0),
        ],
    },
    Kit {
        name: "Room Kit",
        about: "Loose and natural, like a kit in a live room",
        params: &[
            ("level", -7.0),
            ("kick_tune", 0.0),
            ("kick_decay", 600.0),
            ("snare_tune", 0.0),
            ("snare_snappy", 80.0),
            ("snare_decay", 400.0),
            ("hat_decay", 140.0),
            ("open_hat_decay", 1600.0),
            ("tom_tune", 0.0),
            ("tom_decay", 900.0),
            ("cymbal_decay", 3400.0),
        ],
    },
];

/// The pads the kit's window shows, in a controller's order: the note each one sends and what it
/// plays. These are the General MIDI drum notes the Drum Synth is built around.
pub const PADS: [(u8, &str); 12] = [
    (36, "Kick"),
    (38, "Snare"),
    (37, "Clap"),
    (42, "Closed Hat"),
    (46, "Open Hat"),
    (41, "Floor Tom"),
    (45, "Low Tom"),
    (47, "Mid Tom"),
    (50, "High Tom"),
    (49, "Crash"),
    (51, "Ride"),
    (56, "Cowbell"),
];

/// The same pads on the Tabla kit: the left hand's basses first, then the right hand's strokes.
/// Both lists share their notes and order, so a pad stays where the player learned it.
pub const TABLA_PADS: [(u8, &str); 12] = [
    (36, "Ge"),
    (38, "Na"),
    (37, "Tin"),
    (42, "Te"),
    (46, "Tun"),
    (41, "Ke"),
    (45, "Ta"),
    (47, "Dha"),
    (50, "Dhin"),
    (49, "Ti"),
    (51, "Kat"),
    (56, "Ri"),
];

/// The connected input ports the app is listening to, by name.
pub fn devices(app: &SoundApp) -> Vec<String> {
    app.midi_inputs.as_ref().map(|m| m.ports().iter().filter(|p| p.enabled && p.open).map(|p| p.name.clone()).collect()).unwrap_or_default()
}

/// The instrument track a sound or the on-screen keys play: the selected one if it has an
/// instrument, otherwise the first instrument track.
pub fn target(app: &SoundApp) -> Option<TrackId> {
    let s = app.engine.session();
    s.edit
        .selected_tracks
        .iter()
        .copied()
        .find(|id| s.track(*id).is_some_and(|t| matches!(t.kind, TrackKind::Instrument | TrackKind::Midi) && !t.inactive))
        .or_else(|| s.tracks.iter().find(|t| matches!(t.kind, TrackKind::Instrument | TrackKind::Midi) && !t.inactive).map(|t| t.id))
}

/// The sound the target track plays, if it is one of ours, read back from its settings so the
/// picker stays right on a track that was renamed.
fn current_sound(app: &SoundApp) -> Option<&'static Sound> {
    let ins = app.engine.session().track(target(app)?)?.instrument.as_ref()?;
    if ins.plugin != "subtractive_synth" {
        return None;
    }
    let info = soundcraft_dsp::plugin_info("subtractive_synth")?;
    SOUNDS.iter().find(|sound| {
        sound.params.iter().all(|(id, value)| {
            let default = info.param(id).map_or(0.0, |p| p.default);
            (ins.params.get(*id).copied().unwrap_or(default) - value).abs() < 0.01
        })
    })
}

/// Where the picker sits in the step order: the keyboard sounds, then the kits.
fn current_index(app: &SoundApp) -> Option<usize> {
    if let Some(kit) = current_kit(app) {
        return KITS.iter().position(|k| k.name == kit.name).map(|i| SOUNDS.len() + i);
    }
    current_sound(app).and_then(|sound| SOUNDS.iter().position(|s| s.name == sound.name))
}

/// Step to the next or previous sound or kit and make it playable, wrapping at the ends, so the
/// player changes sound from the keys without opening the picker.
pub fn step(app: &mut SoundApp, forward: bool) {
    let total = SOUNDS.len() + KITS.len();
    let next = match current_index(app) {
        Some(i) => {
            if forward {
                (i + 1) % total
            } else {
                (i + total - 1) % total
            }
        }
        None => 0,
    };
    if next < SOUNDS.len() {
        start(app, &SOUNDS[next]);
    } else if let Some(kit) = KITS.get(next - SOUNDS.len()) {
        start_kit(app, kit);
    }
}

/// The plugin and settings behind a picker name, for a new track's Sound column: a keyboard sound
/// makes a Subtractive Synth track and a kit a Drum Synth one, so a new drum track can open on a
/// chosen kit.
pub fn preset(name: &str) -> Option<(&'static str, Map<String, Value>)> {
    if name.is_empty() {
        return None;
    }
    let (plugin, params) = match SOUNDS.iter().find(|s| s.name == name) {
        Some(sound) => ("subtractive_synth", sound.params),
        None => ("drum_synth", KITS.iter().find(|k| k.name == name)?.params),
    };
    Some((plugin, params.iter().map(|(id, value)| ((*id).to_string(), json!(*value))).collect()))
}

/// Whether `id` plays a drum kit: the Drum Synth's, or a Sample Kit of downloaded recordings.
pub fn plays_kit(app: &SoundApp, id: TrackId) -> bool {
    app.engine.session().track(id).and_then(|t| t.instrument.as_ref()).is_some_and(|i| i.plugin == KIT || i.plugin == SAMPLE_KIT)
}

/// The kit the target track plays, read back from its settings: a drum track that matches a kit's
/// settings exactly is that kit, so the picker stays right even on a track that was renamed.
fn current_kit(app: &SoundApp) -> Option<&'static Kit> {
    let ins = app.engine.session().track(target(app)?)?.instrument.as_ref()?;
    if ins.plugin != KIT {
        return None;
    }
    let info = soundcraft_dsp::plugin_info(KIT)?;
    KITS.iter().find(|kit| {
        kit.params.iter().all(|(id, value)| {
            let default = info.param(id).map_or(0.0, |p| p.default);
            (ins.params.get(*id).copied().unwrap_or(default) - value).abs() < 0.01
        })
    })
}

/// Whether the keys window should show pads: the target track plays a drum kit.
pub fn pads_active(app: &SoundApp) -> bool {
    target(app).is_some_and(|id| plays_kit(app, id))
}

/// The pads a track's kit shows: a tabla kit names its strokes instead of a drum kit's voices.
pub fn kit_pads(app: &SoundApp, id: TrackId) -> &'static [(u8, &'static str)] {
    let tabla = app
        .engine
        .session()
        .track(id)
        .and_then(|t| t.instrument.as_ref())
        .and_then(|i| i.params.get("kit"))
        .is_some_and(|kit| kit.round() as i32 == 1);
    if tabla { &TABLA_PADS } else { &PADS }
}

/// What to call what the keys play: the kit or sound's name, or the instrument's short name for
/// a track that was renamed or loaded with a hosted instrument.
pub(crate) fn pick_label(app: &SoundApp) -> Option<String> {
    if let Some(kit) = current_kit(app) {
        return Some(kit.name.to_owned());
    }
    if let Some(sound) = current_sound(app) {
        return Some(sound.name.to_owned());
    }
    let track = target(app).and_then(|id| app.engine.session().track(id))?;
    track.instrument.as_ref().and_then(|i| crate::mix_window::plugin_info(&i.plugin)).map(|p| p.short_name.to_string())
}

/// Send one note from the on-screen keys into the same feed a hardware keyboard uses. Nothing
/// sounds unless the target track is input-monitored or record-armed, which [`start`] sets.
pub fn play(app: &SoundApp, note: u8, on: bool) {
    let Some(feed) = app.midi_inputs.as_ref().map(|m| m.feed()) else { return };
    let Some(port) = key_port(app) else { return };
    let velocity = if on { 100 } else { 0 };
    feed.receive(port, &[if on { 0x90 } else { 0x80 }, note & 0x7F, velocity]);
}

/// Release every note the on-screen keys may have left down.
pub fn release_all(app: &SoundApp) {
    let Some(feed) = app.midi_inputs.as_ref().map(|m| m.feed()) else { return };
    let Some(port) = key_port(app) else { return };
    // All Notes Off, then All Sound Off: a hung note ends either way.
    feed.receive(port, &[0xB0, 123, 0]);
    feed.receive(port, &[0xB0, 120, 0]);
}

/// The port the on-screen keys send on: the target track's own MIDI device when it has one, so a
/// track bound to a device hears the keys exactly as that device's notes, and the app's screen
/// port otherwise, which every track with no device of its own listens to.
fn key_port(app: &SoundApp) -> Option<u8> {
    let feed = app.midi_inputs.as_ref()?.feed();
    // The first device of the track's own list: a track listening to two keyboards answers the
    // keys exactly as it answers either of them.
    let device =
        target(app).and_then(|id| app.engine.session().track(id)).and_then(|t| soundcraft_model::MidiInput::of(&t.mixer.input).devices().next());
    Some(feed.ports().assign(device.unwrap_or(SCREEN_PORT)))
}

/// Switch input monitoring on for the track the keys play, so a pad or key is heard even when the
/// track was not chosen through the sound picker.
fn ensure_monitored(app: &mut SoundApp) {
    let Some(id) = target(app) else { return };
    let on = app.engine.session().track(id).is_some_and(|t| t.mixer.input_monitor);
    if !on {
        let _ = app.run("mix.input_monitor", json!({"tracks": [id.0], "value": true}));
    }
}

/// Write one note at the insertion point and move the insertion on by its length, as step input.
/// When the target track has no MIDI clip yet, a bar-long clip is made first, so a pad or key
/// writes straight into the editor on a new track.
fn step_write(app: &mut SoundApp, pitch: u8, len: i64) {
    let Some(track) = target(app) else { return };
    let cid = match crate::midi_editor::target_clip(app) {
        Some(cid) => cid,
        None => {
            if !app.engine.session().track(track).is_some_and(|t| t.kind.is_midi()) {
                return;
            }
            let (at, end) = {
                let s = app.engine.session();
                let at = s.edit.playhead.max(0);
                let tick = s.tempo.samples_to_ticks(at, s.sample_rate);
                (at, s.tempo.tick_to_samples(tick + soundcraft_time::TICKS_PER_QUARTER * 16, s.sample_rate))
            };
            let Ok(v) = app.run("midi.new_clip", json!({"track": track.0, "start": at, "end": end.max(at + 1)})) else { return };
            let Some(clip) = v["clip"].as_u64() else { return };
            app.select_clips(vec![clip]);
            soundcraft_model::ClipId(clip)
        }
    };
    let (clip_start, at, next) = {
        let s = app.engine.session();
        let (clip_start, at) = (s.find_clip(cid).map_or(0, |(_, c)| c.start), s.edit.playhead.max(0));
        let at_tick = s.tempo.samples_to_ticks(at, s.sample_rate);
        (clip_start, at, s.tempo.tick_to_samples(at_tick + len, s.sample_rate))
    };
    let rel = {
        let s = app.engine.session();
        s.tempo.samples_to_ticks(at, s.sample_rate) - s.tempo.samples_to_ticks(clip_start, s.sample_rate)
    };
    if app.run("midi.note_add", json!({"clip": cid.0, "pitch": pitch, "start_ticks": rel.max(0), "length_ticks": len})).is_ok() {
        let _ = app.run("transport.locate", json!({"at": next}));
    }
}

/// Make `sound` playable now: reuse the target instrument track or add one, set the sound,
/// input-monitor it and show the keys.
pub fn start(app: &mut SoundApp, sound: &'static Sound) {
    let Some(id) = target(app).or_else(|| new_instrument_track(app, sound.name)) else { return };
    if let Err(e) = apply_preset(app, id, "subtractive_synth", sound.params) {
        app.ui.status = e;
        return;
    }
    ready(app, id, format!("{} is ready — play your keyboard, or the keys in the window.", sound.name));
}

/// Pick a kit for the pads: the drum track already playing one takes it, otherwise a new drum
/// track is made, so the pads and the keyboard's own sound can be played side by side.
pub fn start_kit(app: &mut SoundApp, kit: &'static Kit) {
    let drums = {
        let s = app.engine.session();
        let selected = s.edit.selected_tracks.iter().copied().find(|id| plays_kit(app, *id));
        selected.or_else(|| {
            s.tracks.iter().find(|t| matches!(t.kind, TrackKind::Instrument | TrackKind::Midi) && !t.inactive && plays_kit(app, t.id)).map(|t| t.id)
        })
    };
    let Some(id) = drums.or_else(|| new_instrument_track(app, kit.name)) else { return };
    if let Err(e) = apply_preset(app, id, KIT, kit.params) {
        app.ui.status = e;
        return;
    }
    ready(app, id, crate::localized_format!("{} is ready — tap the pads in the window, or play your controller.", kit.name));
}

/// Point the keys at the built-in Sampler, where one audio file plays across the pads and keys.
/// The file is chosen in the window that opens, so nothing is loaded behind the user's back.
pub fn use_own_sample(app: &mut SoundApp) {
    let Some(id) = target(app).or_else(|| new_instrument_track(app, text("Sampler"))) else {
        app.ui.status = text("No instrument track to load a sample into.").to_owned();
        return;
    };
    if let Err(e) = app.run("mix.instrument", json!({ "track": id.0, "plugin": "sampler" })) {
        app.ui.status = e;
        return;
    }
    let slot = soundcraft_mix::INSTRUMENT_SLOT;
    if !app.ui.plugin_windows.contains(&(id, slot)) {
        app.ui.plugin_windows.push((id, slot));
    }
    ready(app, id, text("Sampler ready — choose Load Sample… in its window.").to_owned());
}

/// Switch input monitoring on for `id`, open the keys and say what is playing.
fn ready(app: &mut SoundApp, id: TrackId, status: String) {
    let _ = app.run("mix.input_monitor", json!({ "tracks": [id.0], "value": true }));
    app.ui.show_midi_keyboard = true;
    app.ui.status = status;
}

/// Make a new instrument track named `name`, select it and return it.
fn new_instrument_track(app: &mut SoundApp, name: &str) -> Option<TrackId> {
    if let Err(e) = app.run("track.new", json!({ "kind": "instrument", "name": name })) {
        app.ui.status = e;
        return None;
    }
    let id = app.engine.session().tracks.iter().rev().find(|t| t.kind == TrackKind::Instrument)?.id;
    let _ = app.run("edit.select", json!({ "tracks": [id.0], "exact": true }));
    Some(id)
}

/// Load `plugin` on track `id` with `params` as one undoable edit.
fn apply_preset(app: &mut SoundApp, id: TrackId, plugin: &str, params: &[(&str, f32)]) -> Result<(), String> {
    let mut map = Map::new();
    for (k, v) in params {
        map.insert((*k).to_string(), json!(v));
    }
    app.run("mix.instrument", json!({ "track": id.0, "plugin": plugin, "params": Value::Object(map) })).map(|_| ())
}

/// The strip under the DAW bar. It only appears while a MIDI input is connected, so a laptop
/// without one keeps the screen it had.
#[allow(dead_code)]
pub fn strip(app: &mut SoundApp, ui: &mut Ui) {
    let devices = devices(app);
    if devices.is_empty() {
        return;
    }
    let t = Tokens::current();
    egui::Panel::top("daw_keys")
        .exact_size(52.0)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(16, 10)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(28.0, 20.0), Sense::hover());
                piano_glyph(ui.painter(), rect, t.accent);
                ui.add_space(12.0);
                ui.label(RichText::new(text("MIDI keyboard")).font(bold(13.5)).color(t.text));
                ui.add_space(10.0);
                let names = devices.join(", ");
                ui.label(RichText::new(names).font(regular(12.5)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill(ui, text("Set up…"), false, true).on_hover_text(text("Choose which MIDI inputs are listened to")).clicked() {
                        app.ui.show_playback_engine = true;
                    }
                    ui.add_space(6.0);
                    let pick = pick_label(app);
                    let label = pick.clone().unwrap_or_else(|| text("Pick a sound or kit").to_owned());
                    let resp = pill(ui, &label, pick.is_some(), true).on_hover_text(text("Pick a sound for the keys or a kit for the pads"));
                    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| pick_menu(app, ui));
                    ui.add_space(4.0);
                    // The same stepper as the window, so a sound changes in one click from here too.
                    if ui.small_button("▶").on_hover_text(text("Next sound")).clicked() {
                        step(app, true);
                    }
                    if ui.small_button("◀").on_hover_text(text("Previous sound")).clicked() {
                        step(app, false);
                    }
                });
            });
        });
}

/// Everything the picker offers, shared by the strip and the keys window: the keyboard sounds,
/// the kits for the pads, and the way out to hosted instruments and a sample of your own.
pub(crate) fn pick_menu(app: &mut SoundApp, ui: &mut Ui) {
    ui.label(RichText::new(text("Keyboard sounds")).font(bold(12.0)));
    for sound in SOUNDS {
        if ui.button(sound.name).on_hover_text(sound.about).clicked() {
            start(app, sound);
            ui.close();
        }
    }
    ui.separator();
    ui.label(RichText::new(text("Drum kits for the pads")).font(bold(12.0)));
    for kit in KITS {
        if ui.button(kit.name).on_hover_text(kit.about).clicked() {
            start_kit(app, kit);
            ui.close();
        }
    }
    ui.separator();
    if let Some(id) = target(app)
        && ui.button(text("More instruments…")).clicked()
    {
        // The Mixer's own picker, so hosted plugins are here too.
        app.ui.plugin_windows.push((id, soundcraft_mix::INSTRUMENT_SLOT));
        ui.close();
    }
    if ui
        .button(text("My own sample…"))
        .on_hover_text(text("The Sampler plays one audio file across the pads and keys. This replaces the sound on the track."))
        .clicked()
    {
        use_own_sample(app);
        ui.close();
    }
}

/// A tiny piano: five white keys and three black ones.
fn piano_glyph(painter: &egui::Painter, rect: Rect, ink: egui::Color32) {
    painter.rect_stroke(rect, 2.0, Stroke::new(1.0, ink), egui::StrokeKind::Inside);
    for i in 1..5 {
        let x = rect.min.x + rect.width() * i as f32 / 5.0;
        painter.vline(x, rect.y_range(), Stroke::new(1.0, ink));
    }
    for f in [0.6_f32, 1.4, 3.4] {
        let x = rect.min.x + rect.width() * f / 5.0;
        painter.rect_filled(Rect::from_min_size(pos2(x - 1.4, rect.min.y), vec2(2.8, rect.height() * 0.55)), 0.5, ink);
    }
}

/// The on-screen keyboard the strip opens: octave, live play and the optional step input.
pub fn keys_panel(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let target = target(app);
    ui.horizontal(|ui| {
        ui.label(RichText::new(text("Keys play")).font(regular(11.0)).color(t.text_dim));
        let name =
            target.and_then(|id| app.engine.session().track(id)).map_or_else(|| text("no instrument track").to_owned(), |track| track.name.clone());
        ui.label(RichText::new(name).font(bold(11.5)).color(t.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let mut octave = ui.data(|d| d.get_temp::<i32>(egui::Id::unique("keys-octave"))).unwrap_or(4);
            if ui.small_button("+").on_hover_text(text("Octave up")).clicked() {
                octave = (octave + 1).min(8);
            }
            ui.label(RichText::new(format!("C{octave}")).font(regular(11.0)).color(t.text_dim));
            if ui.small_button("−").on_hover_text(text("Octave down")).clicked() {
                octave = (octave - 1).max(0);
            }
            ui.data_mut(|d| d.insert_temp(egui::Id::unique("keys-octave"), octave));
        });
    });
    ui.add_space(2.0);
    // The sound itself, one click away: step through every preset, or open the list from its name.
    ui.horizontal(|ui| {
        ui.label(RichText::new(text("Sound")).font(regular(11.0)).color(t.text_dim));
        if ui.small_button("◀").on_hover_text(text("Previous sound")).clicked() {
            step(app, false);
        }
        let label = pick_label(app).unwrap_or_else(|| text("Pick a sound or kit").to_owned());
        let resp = pill(ui, &label, true, true).on_hover_text(text("Pick a sound for the keys or a kit for the pads"));
        egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| pick_menu(app, ui));
        if ui.small_button("▶").on_hover_text(text("Next sound")).clicked() {
            step(app, true);
        }
        ui.add_space(6.0);
        // The sound's own controls, without leaving the keys: the plugin window floats, so the
        // keys stay playable while a knob is turned.
        if let Some(id) = target
            && pill(ui, text("Edit sound"), false, true).on_hover_text(text("Open this sound's controls: tone, envelope, tune")).clicked()
        {
            let slot = soundcraft_mix::INSTRUMENT_SLOT;
            if !app.ui.plugin_windows.contains(&(id, slot)) {
                app.ui.plugin_windows.push((id, slot));
            }
        }
    });
    ui.add_space(6.0);
    let keys_h = app.ui.keys_height.clamp(110.0, 360.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(520.0), keys_h), Sense::click_and_drag());
    let octave = ui.data(|d| d.get_temp::<i32>(egui::Id::unique("keys-octave"))).unwrap_or(4);
    let base = ((octave.clamp(0, 8) as u8) * 12 + 12).min(108);
    // White keys first, then the black keys over them, each with the note it plays.
    let whites: Vec<u8> = (base..base.saturating_add(24)).filter(|p| !matches!(p % 12, 1 | 3 | 6 | 8 | 10)).collect();
    let w = rect.width() / whites.len().max(1) as f32;
    let mut hits: Vec<(Rect, u8, bool)> = Vec::with_capacity(17);
    for (i, p) in whites.iter().enumerate() {
        let key = Rect::from_min_size(pos2(rect.min.x + i as f32 * w, rect.min.y), vec2(w - 1.0, rect.height()));
        ui.painter().rect_filled(key, 3.0, Color32::from_rgb(238, 241, 246));
        ui.painter().rect_stroke(key, 3.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        ui.painter().text(
            pos2(key.center().x, key.max.y - 7.0),
            egui::Align2::CENTER_BOTTOM,
            soundcraft_midi::note_name(*p),
            regular(10.0),
            t.text_dim,
        );
        hits.push((key, *p, false));
    }
    // A black key sits over the seam after the white key below it.
    for p in base..base.saturating_add(24) {
        if !matches!(p % 12, 1 | 3 | 6 | 8 | 10) {
            continue;
        }
        let white_before = whites.iter().filter(|w| **w < p).count();
        let x = rect.min.x + white_before as f32 * w;
        let key = Rect::from_min_size(pos2(x - w * 0.3, rect.min.y), vec2(w * 0.6, rect.height() * 0.6));
        ui.painter().rect_filled(key, 2.0, Color32::from_rgb(32, 36, 42));
        hits.push((key, p, true));
    }
    // The note under the pointer, black keys winning where they overlap.
    let held_id = egui::Id::unique("keys-held-note");
    let down = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
    let under = resp.interact_pointer_pos().and_then(|pos| hits.iter().rev().find(|(r, _, _)| r.contains(pos)).map(|(_, p, _)| *p));
    let held: Option<u8> = ui.data(|d| d.get_temp(held_id));
    let want = if down { under } else { None };
    if want != held {
        if want.is_some() {
            ensure_monitored(app);
        }
        if let Some(note) = held {
            play(app, note, false);
        }
        if let Some(note) = want {
            play(app, note, true);
        }
        ui.data_mut(|d| d.insert_temp(held_id, want));
    }
    if let Some(note) = want {
        for (r, p, black) in &hits {
            if *p == note {
                ui.painter().rect_filled(r.shrink(1.0), 3.0, if *black { t.accent } else { t.accent.gamma_multiply(0.55) });
            }
        }
    }
    // Step input, as the MIDI Keyboard window always did: a click writes the note into the
    // selected MIDI clip at the insertion point and moves the insertion on.
    if resp.clicked()
        && let Some(pitch) = under
    {
        step_write(app, pitch, soundcraft_time::TICKS_PER_QUARTER / 2);
    }
    if let Some(id) = target.filter(|id| plays_kit(app, *id)) {
        ui.add_space(6.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(text("Pads")).font(bold(11.0)).color(t.text));
            if let Some(kit) = current_kit(app) {
                ui.label(RichText::new(kit.name).font(regular(11.0)).color(t.text_dim));
            }
            ui.label(RichText::new(text("tap a pad to play its drum")).font(regular(11.0)).color(t.text_dim));
        });
        let pads = kit_pads(app, id);
        pad_grid(app, ui, pads);
    }
    ui.label(RichText::new(text("Click keys to play. With a MIDI clip open, a click adds that note at the playhead.")).small().color(t.text_dim));
    ui.add_space(10.0);
    // Size controls on their own row: a fixed label, a fixed-width slider and the value to the
    // right, so the two sliders never crowd each other or the window edge.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.label(RichText::new(text("Key height")).font(regular(11.0)).color(t.text_dim));
        let mut keys_h = app.ui.keys_height;
        ui.add_sized(vec2(180.0, 20.0), egui::Slider::new(&mut keys_h, 110.0..=360.0).show_value(false));
        ui.label(RichText::new(format!("{keys_h:.0} px")).font(regular(11.0)).color(t.text));
        app.ui.keys_height = keys_h;
        if pads_active(app) {
            ui.add_space(18.0);
            ui.label(RichText::new(text("Pad height")).font(regular(11.0)).color(t.text_dim));
            let mut pad_h = app.ui.pad_height;
            ui.add_sized(vec2(140.0, 20.0), egui::Slider::new(&mut pad_h, 42.0..=110.0).show_value(false));
            ui.label(RichText::new(format!("{pad_h:.0} px")).font(regular(11.0)).color(t.text));
            app.ui.pad_height = pad_h;
        }
    });
    ui.add_space(6.0);
}

/// The kit's pads, laid out like a controller's. Tapping one plays the note that controller pad
/// sends, so what is heard here is what the hardware plays.
fn pad_grid(app: &mut SoundApp, ui: &mut Ui, pads: &[(u8, &'static str)]) {
    let t = Tokens::current();
    let held_id = egui::Id::unique("keys-held-pad");
    let held: Option<u8> = ui.data(|d| d.get_temp(held_id));
    let mut want = None;
    let width = ((ui.available_width() - 18.0) / 4.0).max(60.0);
    let pad_h = app.ui.pad_height.clamp(42.0, 110.0);
    egui::Grid::new("kit-pads").spacing(vec2(6.0, 6.0)).show(ui, |ui| {
        for (i, (note, name)) in pads.iter().enumerate() {
            if i > 0 && i % 4 == 0 {
                ui.end_row();
            }
            let (rect, resp) = ui.allocate_exact_size(vec2(width, pad_h), Sense::click_and_drag());
            let lit = resp.is_pointer_button_down_on() && ui.input(|i| i.pointer.primary_down());
            if lit {
                want = Some(*note);
            }
            ui.painter().rect_filled(rect, 6.0, if lit { t.accent } else { t.toolbar_group });
            ui.painter().rect_stroke(rect, 6.0, Stroke::new(1.0, if lit { t.accent } else { t.border }), egui::StrokeKind::Inside);
            ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, text(name), regular(12.0), if lit { ink_on(t.accent) } else { t.text });
            let _ = ui.ctx().accesskit_node_builder(resp.id, |node| node.set_label(text(name).to_owned()));
            // A clicked pad also writes its note at the insertion point, like a key: a beat made
            // on the pads or with the live sound lands on the track in the editor.
            if resp.clicked() {
                step_write(app, *note, soundcraft_time::TICKS_PER_QUARTER / 4);
            }
        }
    });
    if want != held {
        if want.is_some() {
            ensure_monitored(app);
        }
        if let Some(note) = held {
            play(app, note, false);
        }
        if let Some(note) = want {
            play(app, note, true);
        }
        ui.data_mut(|d| d.insert_temp(held_id, want));
    }
}

/// Readable ink on a filled pad: near-black on a light accent, white on a dark one.
fn ink_on(fill: Color32) -> Color32 {
    let luma = 0.299 * f32::from(fill.r()) + 0.587 * f32::from(fill.g()) + 0.114 * f32::from(fill.b());
    if luma > 150.0 { Color32::from_rgb(16, 22, 30) } else { Color32::WHITE }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A pad or key writes its note into the editor: on a fresh track with no clip yet, a clip is
    /// made first so the note has somewhere to go, and the insertion point moves past it.
    #[test]
    fn step_input_writes_a_note_into_a_new_clip_on_a_fresh_track() {
        use soundcraft_model::ClipContent;
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        app.run("track.new", json!({"kind": "instrument", "name": "Drums"})).unwrap();
        let id = app.engine.session().tracks[0].id;
        app.run("edit.select", json!({"tracks": [id.0]})).unwrap();
        assert!(app.engine.session().track(id).unwrap().clips().is_empty());
        step_write(&mut app, 36, soundcraft_time::TICKS_PER_QUARTER / 4);
        let track = app.engine.session().track(id).unwrap();
        assert_eq!(track.clips().len(), 1, "a clip is made for the first pad hit");
        let ClipContent::Midi { sequence } = &track.clips()[0].content else { panic!("a MIDI clip") };
        assert_eq!(sequence.notes.len(), 1);
        assert_eq!(sequence.notes[0].pitch, 36);
        assert!(app.engine.session().edit.playhead > 0, "the insertion point moved past the note");
    }

    /// A preset with a misspelled parameter would load silently as the default, so check every one
    /// against the instrument's own parameter table.
    #[test]
    fn every_keyboard_sound_is_a_valid_synth_preset() {
        let info = soundcraft_dsp::plugin_info("subtractive_synth").expect("the built-in synth");
        for sound in SOUNDS {
            assert!(!sound.name.trim().is_empty(), "a sound needs a name");
            assert!(!sound.about.trim().is_empty(), "{}: a sound needs a description", sound.name);
            for (id, value) in sound.params {
                let param = info.params.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{}: `{id}` is not a synth parameter", sound.name));
                let clamped = param.clamp(*value);
                assert!((clamped - value).abs() < 0.01, "{}: {id} = {value} is outside its range", sound.name);
            }
        }
    }

    /// A kit with a misspelled parameter would load silently as the default, so check every one
    /// against the drum synth's own parameter table.
    #[test]
    fn every_kit_is_a_valid_drum_synth_preset() {
        let info = soundcraft_dsp::plugin_info(KIT).expect("the built-in drum synth");
        for kit in KITS {
            assert!(!kit.name.trim().is_empty(), "a kit needs a name");
            assert!(!kit.about.trim().is_empty(), "{}: a kit needs a description", kit.name);
            assert!(!kit.params.is_empty(), "{}: a kit needs settings", kit.name);
            for (id, value) in kit.params {
                let param = info.params.iter().find(|p| p.id == *id).unwrap_or_else(|| panic!("{}: `{id}` is not a drum parameter", kit.name));
                assert!((param.clamp(*value) - value).abs() < 0.01, "{}: {id} = {value} is outside its range", kit.name);
            }
        }
    }

    /// Every pad must send a note the kit actually plays, and no two pads the same one. A tabla
    /// kit renames the pads but keeps them where the player learned them, so the notes must match.
    #[test]
    fn every_pad_plays_a_drum_note_of_its_own() {
        let mut seen: Vec<u8> = Vec::new();
        for (note, name) in PADS {
            assert!(soundcraft_midi::gm_drum_name(note).is_some(), "{name} ({note}) is not a drum note");
            assert!(!seen.contains(&note), "{name} repeats note {note}");
            seen.push(note);
        }
        assert_eq!(TABLA_PADS.map(|(note, _)| note), PADS.map(|(note, _)| note), "the tabla pads sit where the drum pads do");
        let mut names: Vec<&str> = TABLA_PADS.iter().map(|(_, name)| *name).collect();
        let count = names.len();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), count, "two tabla pads share a name");
    }

    /// Both tabla kits must select the Tabla voices, or the pads would play a drum kit with tabla
    /// names on them.
    #[test]
    fn every_tabla_kit_selects_the_tabla_voices() {
        for kit in KITS.iter().filter(|kit| kit.name.starts_with("Tabla")) {
            let tabla = kit.params.iter().find(|(id, _)| *id == "kit").map(|(_, value)| *value);
            assert_eq!(tabla, Some(1.0), "{} does not select the tabla", kit.name);
        }
    }

    /// A kit has to leave the pads playable: a drum track with the kit's settings, monitored, with
    /// the pads open and the picker reading back the kit.
    #[test]
    fn picking_a_kit_makes_a_monitored_drum_track() {
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        start_kit(&mut app, &KITS[3]);
        let track = app.engine.session().tracks.iter().find(|t| t.kind == TrackKind::Instrument).expect("an instrument track");
        let ins = track.instrument.as_ref().expect("a kit");
        assert_eq!(ins.plugin, KIT);
        assert!(track.mixer.input_monitor, "pads must be heard without arming record");
        assert!(app.ui.show_midi_keyboard, "the pads open");
        assert_eq!(current_kit(&app).map(|k| k.name), Some(KITS[3].name), "the picker reads back the kit it set");
    }

    /// The stepper in the keys window must walk every sound and then every kit, and wrap, so a
    /// player never has to open the picker to change sound.
    #[test]
    fn stepping_walks_every_sound_then_every_kit_and_wraps() {
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        start(&mut app, &SOUNDS[0]);
        let mut seen = vec![pick_label(&app).expect("a sound")];
        for _ in 1..SOUNDS.len() + KITS.len() {
            step(&mut app, true);
            seen.push(pick_label(&app).expect("a sound or kit"));
        }
        let want: Vec<String> = SOUNDS.iter().map(|s| s.name.to_owned()).chain(KITS.iter().map(|k| k.name.to_owned())).collect();
        assert_eq!(seen, want);
        step(&mut app, true);
        assert_eq!(pick_label(&app).as_deref(), Some(SOUNDS[0].name), "the stepper wraps");
    }

    /// The one-click path has to leave something playable: an instrument track, the chosen sound,
    /// input monitoring on, and the keys open.
    #[test]
    fn picking_a_sound_makes_a_monitored_instrument_track() {
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        start(&mut app, &SOUNDS[2]);
        let track = app.engine.session().tracks.iter().find(|t| t.kind == TrackKind::Instrument).expect("an instrument track");
        assert_eq!(track.name, SOUNDS[2].name);
        assert!(track.mixer.input_monitor, "keys must be heard without arming record");
        assert!(app.ui.show_midi_keyboard, "the on-screen keys open");
        let ins = track.instrument.as_ref().expect("a sound");
        assert_eq!(ins.plugin, "subtractive_synth");
        assert_eq!(ins.params.get("cutoff").copied(), Some(5200.0));
    }
}
