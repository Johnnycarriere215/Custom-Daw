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
    params: &'static [(&'static str, f32)],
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
        .find(|id| s.track(*id).is_some_and(|t| t.kind == TrackKind::Instrument && !t.inactive))
        .or_else(|| s.tracks.iter().find(|t| t.kind == TrackKind::Instrument && !t.inactive).map(|t| t.id))
}

/// The sound the target track plays, if it is one of ours.
fn current_sound(app: &SoundApp) -> Option<&'static Sound> {
    let track = target(app).and_then(|id| app.engine.session().track(id))?;
    SOUNDS.iter().find(|s| s.name == track.name)
}

/// What to call the sound the keys play: the preset's name, or the instrument's short name for a
/// track that was renamed or loaded with a hosted instrument.
fn sound_label(app: &SoundApp) -> Option<String> {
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
    let port = feed.ports().assign(SCREEN_PORT);
    let velocity = if on { 100 } else { 0 };
    feed.receive(port, &[if on { 0x90 } else { 0x80 }, note & 0x7F, velocity]);
}

/// Release every note the on-screen keys may have left down.
pub fn release_all(app: &SoundApp) {
    let Some(feed) = app.midi_inputs.as_ref().map(|m| m.feed()) else { return };
    let port = feed.ports().assign(SCREEN_PORT);
    // All Notes Off, then All Sound Off: a hung note ends either way.
    feed.receive(port, &[0xB0, 123, 0]);
    feed.receive(port, &[0xB0, 120, 0]);
}

/// Make `sound` playable now: reuse the target instrument track or add one, set the sound,
/// input-monitor it and show the keys.
pub fn start(app: &mut SoundApp, sound: &'static Sound) {
    let id = match target(app) {
        Some(id) => id,
        None => {
            if let Err(e) = app.run("track.new", json!({ "kind": "instrument", "name": sound.name })) {
                app.ui.status = e;
                return;
            }
            let Some(id) = app.engine.session().tracks.iter().rev().find(|t| t.kind == TrackKind::Instrument).map(|t| t.id) else {
                return;
            };
            let _ = app.run("edit.select", json!({ "tracks": [id.0], "exact": true }));
            id
        }
    };
    let mut params = Map::new();
    for (k, v) in sound.params {
        params.insert((*k).to_string(), json!(v));
    }
    let params = Value::Object(params);
    if let Err(e) = app.run("mix.instrument", json!({ "track": id.0, "plugin": "subtractive_synth", "params": params })) {
        app.ui.status = e;
        return;
    }
    let _ = app.run("mix.input_monitor", json!({ "tracks": [id.0], "value": true }));
    app.ui.show_midi_keyboard = true;
    app.ui.status = format!("{} is ready — play your keyboard, or the keys in the window.", sound.name);
}

/// The strip under the DAW bar. It only appears while a MIDI input is connected, so a laptop
/// without one keeps the screen it had.
pub fn strip(app: &mut SoundApp, ui: &mut Ui) {
    let devices = devices(app);
    if devices.is_empty() {
        return;
    }
    let t = Tokens::current();
    egui::Panel::top("daw_keys")
        .exact_size(40.0)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(12, 8)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(vec2(22.0, 15.0), Sense::hover());
                piano_glyph(ui.painter(), rect, t.accent);
                ui.add_space(8.0);
                ui.label(RichText::new(text("MIDI keyboard")).font(bold(12.0)).color(t.text));
                ui.add_space(6.0);
                let names = devices.join(", ");
                ui.label(RichText::new(names).font(regular(11.0)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill(ui, text("Set up…"), false, true).on_hover_text(text("Choose which MIDI inputs are listened to")).clicked() {
                        app.ui.show_playback_engine = true;
                    }
                    ui.add_space(6.0);
                    let sound = sound_label(app);
                    let label = sound.clone().unwrap_or_else(|| text("Play a sound").to_owned());
                    let resp = pill(ui, &label, sound.is_some(), true).on_hover_text(text("Pick a sound for the keys"));
                    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
                        ui.label(RichText::new(text("Keyboard sounds")).font(bold(12.0)));
                        for sound in SOUNDS {
                            if ui.button(sound.name).on_hover_text(sound.about).clicked() {
                                start(app, sound);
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
                    });
                });
            });
        });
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
    ui.add_space(4.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width().max(400.0), 86.0), Sense::click_and_drag());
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
            regular(8.5),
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
        && let Some(cid) = crate::midi_editor::target_clip(app)
    {
        let s = app.engine.session();
        let (clip_start, at) = (s.find_clip(cid).map_or(0, |(_, c)| c.start), s.edit.selection.start);
        let rel = s.tempo.samples_to_ticks(at, s.sample_rate) - s.tempo.samples_to_ticks(clip_start, s.sample_rate);
        let len = soundcraft_time::TICKS_PER_QUARTER / 2;
        let _ = app.run("midi.note_add", json!({"clip": cid.0, "pitch": pitch, "start_ticks": rel.max(0), "length_ticks": len}));
        let s = app.engine.session();
        let next = s.tempo.tick_to_samples(s.tempo.samples_to_ticks(at, s.sample_rate) + len, s.sample_rate);
        let _ = app.run("transport.locate", json!({"at": next}));
    }
    ui.label(
        RichText::new(text("Click and hold keys to play. With a MIDI clip selected, a click also writes the note at the insertion point."))
            .small()
            .color(t.text_dim),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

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
