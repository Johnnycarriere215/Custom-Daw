use egui::{Event, Key, Modifiers, vec2};
use egui_kittest::Harness;
use serde_json::json;
use soundcraft_ui_egui::dialogs::Dialog;
use soundcraft_ui_egui::{Services, SoundApp};

/// The Keys track's MIDI clip in the editor with its first two notes selected, the Rename Track dialog open or not.
fn harness(rename: bool) -> Harness<'static, SoundApp> {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    app.ui.show_midi_editor = true;
    app.run("edit.select", json!({"tracks": ["Keys"]})).unwrap();
    let keys = app.engine.session().track_by_name("Keys").unwrap().id;
    if rename {
        app.dialogs.open_rename_track(keys, "Keys");
    }
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    for _ in 0..3 {
        h.step();
    }
    h.state_mut().midi.selected = vec![0, 1];
    h
}

fn press(h: &mut Harness<'_, SoundApp>, key: Key) {
    press_with(h, key, Modifiers::NONE);
}

fn press_with(h: &mut Harness<'_, SoundApp>, key: Key, modifiers: Modifiers) {
    h.key_press_modifiers(modifiers, key);
    h.step();
}

fn notes(app: &SoundApp) -> Vec<(i64, i64)> {
    let cid = soundcraft_ui_egui::midi_editor::target_clip(app).expect("a MIDI clip to edit");
    match &app.engine.session().find_clip(cid).expect("the clip").1.content {
        soundcraft_model::ClipContent::Midi { sequence } => sequence.notes.iter().map(|n| (n.start, n.length)).collect(),
        _ => panic!("not a MIDI clip"),
    }
}

#[test]
fn deleting_text_in_the_rename_field_keeps_the_selected_notes() {
    for key in [Key::Backspace, Key::Delete] {
        let mut h = harness(true);
        let before = h.state().engine.session().clone();
        press(&mut h, key);
        // The field opens with the old name selected, so the key clears it.
        assert!(matches!(&h.state().dialogs.open, Some(Dialog::RenameTrack { name, .. }) if name.is_empty()), "{key:?}");
        assert!(*h.state().engine.session() == before, "{key:?} edited the session");
    }
}

#[test]
fn arrows_transpose_the_selected_notes_and_keep_them_selected() {
    for key in [Key::ArrowUp, Key::ArrowDown] {
        let mut h = harness(false);
        h.state_mut().midi.selected = vec![0];
        let before = h.state().engine.session().clone();
        press(&mut h, key);
        assert!(*h.state().engine.session() != before, "{key:?} left the note where it was");
        assert_eq!(h.state().midi.selected, vec![0], "{key:?} lost the selection it moved");
    }
}

#[test]
fn shift_arrows_stretch_the_selected_notes() {
    let mut h = harness(false);
    h.state_mut().midi.selected = vec![0];
    let before = notes(h.state())[0];
    press_with(&mut h, Key::ArrowRight, Modifiers::SHIFT);
    let longer = notes(h.state())[0];
    assert!(longer.1 > before.1, "Shift+Right must make the note longer: {before:?} -> {longer:?}");
    assert_eq!((longer.0, notes(h.state())[1]), (before.0, notes(h.state())[1]), "only the length changes");
    press_with(&mut h, Key::ArrowLeft, Modifiers::SHIFT);
    assert_eq!(notes(h.state())[0], before, "Shift+Left shortens it back");
}

#[test]
fn copy_and_paste_duplicates_the_selected_notes_while_the_pointer_is_over_the_roll() {
    let mut h = harness(false);
    h.state_mut().midi.selected = vec![0];
    let body = h.ctx.data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("soundcraft-midi-body"))).expect("the MIDI editor body");
    h.input_mut().events.push(Event::PointerMoved(body.min + vec2(150.0, 120.0)));
    h.step();
    let before = notes(h.state());
    press_with(&mut h, Key::C, Modifiers::COMMAND);
    assert_eq!(h.state().midi.note_clipboard.len(), 1, "the selected note is copied");
    press_with(&mut h, Key::V, Modifiers::COMMAND);
    let after = notes(h.state());
    assert_eq!(after.len(), before.len() + 1, "pasting adds a copy of the note, and only one copy");
    assert_eq!(h.state().midi.selected.len(), 1, "the pasted note is selected");
}

#[test]
fn deleting_in_the_editor_still_removes_the_selected_notes() {
    for key in [Key::Backspace, Key::Delete] {
        let mut h = harness(false);
        let before = h.state().engine.session().clone();
        press(&mut h, key);
        assert!(*h.state().engine.session() != before, "{key:?} left the notes");
        assert!(h.state().midi.selected.is_empty());
    }
}
