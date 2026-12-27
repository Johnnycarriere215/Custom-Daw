//! A MIDI track can change its sound from the Keyboard, and every Mixer strip offers inserts, an
//! instrument picker (on MIDI and instrument strips) and an EQ.

use egui::vec2;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_model::TrackKind;
use soundcraft_ui_egui::{Services, SoundApp};

fn harness(app: SoundApp) -> Harness<'static, SoundApp> {
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SoundApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(5);
    h
}

#[test]
fn the_keyboard_button_opens_the_keys_and_a_sound_changes_the_selected_midi_track() {
    let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    app.run("track.new", json!({"name": "Midi Keys", "kind": "midi"})).unwrap();
    app.run("edit.select", json!({"tracks": ["Midi Keys"], "exact": true})).unwrap();
    let mut h = harness(app);
    assert!(!h.state().ui.show_midi_keyboard);
    h.get_by_label("Keyboard").click();
    h.run_steps(3);
    assert!(h.state().ui.show_midi_keyboard, "the DAW bar's Keyboard button opens the MIDI Keyboard");

    assert!(h.query_by_label("Pick a sound or kit").is_some(), "the selected MIDI track is what the keys play");
    h.get_by_label("Pick a sound or kit").click();
    h.run_steps(2);
    h.get_by_label("Soft Piano").click();
    h.run_steps(3);
    let track = h.state().engine.session().track_by_name("Midi Keys").expect("the same MIDI track");
    assert_eq!(track.kind, TrackKind::Midi, "the sound changes the MIDI track itself, no new track");
    let ins = track.instrument.as_ref().expect("the MIDI track now has a sound");
    assert_eq!(ins.plugin, "subtractive_synth");
    assert_eq!(ins.params.get("cutoff").copied(), Some(6000.0), "Soft Piano's setting");
}

#[test]
fn every_mixer_strip_offers_inserts_eq_and_midi_strips_have_a_sound_picker() {
    let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    app.run("track.new", json!({"name": "Kick", "kind": "audio"})).unwrap();
    app.run("track.new", json!({"name": "Midi Keys", "kind": "midi"})).unwrap();
    app.run("window.mix", json!({})).unwrap();
    let mut h = harness(app);
    let strips = h.state().engine.session().tracks.iter().filter(|t| !t.hidden && t.kind != TrackKind::Video).count();
    assert_eq!(h.query_all_by_label_contains("Insert A for").count(), strips, "every strip has insert slots");
    let add_eq = h.query_all_by_label_contains("Add EQ for").count();
    assert_eq!(add_eq, strips, "every strip has an EQ button");
    assert!(h.query_by_label("Instrument for Midi Keys").is_some(), "the MIDI strip has a sound slot");
    assert!(h.query_by_label("Instrument for Kick").is_none(), "an audio strip has no instrument slot");

    h.query_all_by_label_contains("Add EQ for").next().unwrap().click();
    h.run_steps(3);
    assert_eq!(h.query_all_by_label_contains("Add EQ for").count(), add_eq - 1, "the strip with an EQ shows its curve now");
    let with_eq = h.state().engine.session().tracks.iter().filter(|t| t.mixer.inserts.iter().flatten().any(|i| i.plugin == "eq_7band")).count();
    assert_eq!(with_eq, 1, "clicking Add EQ inserts a 7-band EQ on that track");
}
