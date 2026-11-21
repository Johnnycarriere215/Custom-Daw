//! A send's level opens its Send window, as in Pro Tools: a fader with Alt-click for 0 dB, moved to
//! another send by clicking that send's level, closed by clicking the same one again. Creating a send
//! opens it too.

use egui::{Event, Modifiers, PointerButton, Pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_ui_egui::{MainWindow, Services, SoundApp};

fn harness() -> (Harness<'static, SoundApp>, soundcraft_model::TrackId) {
    let mut engine = soundcraft_engine::Engine::default();
    engine.execute("track.new", &json!({"name": "Vox"})).unwrap();
    let vox = engine.session().tracks[0].id;
    for (slot, bus) in [(0, "Verb"), (1, "Delay")] {
        engine.execute("mix.new_bus", &json!({"name": bus})).unwrap();
        engine.execute("mix.send", &json!({"track": vox.0, "slot": slot, "bus": bus, "level_db": -10.0})).unwrap();
    }
    let mut app = SoundApp::new(engine, None, Services::default());
    app.ui.window = MainWindow::Mix;
    let mut h = Harness::builder().with_size(vec2(1400.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SoundApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    (h, vox)
}

fn level(h: &Harness<SoundApp>, slot: usize) -> f32 {
    h.state().engine.session().tracks[0].mixer.sends[slot].as_ref().unwrap().level_db
}

fn press(h: &mut Harness<SoundApp>, at: Pos2, pressed: bool, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::PointerButton { pos: at, button: PointerButton::Primary, pressed, modifiers });
    h.step();
}

fn key(h: &mut Harness<SoundApp>, key: egui::Key, modifiers: Modifiers) {
    h.event(Event::ModifiersChanged(modifiers));
    h.event(Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers });
    h.step();
    h.event(Event::Key { key, physical_key: None, pressed: false, repeat: false, modifiers });
    h.step();
}

/// A send's level opens its window; Alt-click resets the fader to 0 dB, dragging reaches −∞, and clicking the
/// same send again closes the window.
#[test]
fn a_sends_level_opens_its_send_window() {
    let (mut h, vox) = harness();
    h.get_by_label("Send A level for Vox").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.send_window, Some((vox, 0)));
    assert!(h.query_by_label_contains("Vox · Send A").is_some());

    let fader = h.get_by_label("Send level").rect();
    h.hover_at(fader.center());
    press(&mut h, fader.center(), true, Modifiers::ALT);
    press(&mut h, fader.center(), false, Modifiers::ALT);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(level(&h, 0), 0.0, "Alt-click on the fader gives 0 dB");

    press(&mut h, fader.center(), true, Modifiers::NONE);
    for dy in [10.0, 60.0, 150.0, 300.0] {
        h.hover_at(fader.center() + vec2(0.0, dy));
        h.step();
    }
    press(&mut h, fader.center() + vec2(0.0, 300.0), false, Modifiers::NONE);
    assert_eq!(level(&h, 0), -144.0, "the fader goes down to −∞");
    assert_eq!(level(&h, 1), -10.0);

    h.get_by_label("Send B level for Vox").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.send_window, Some((vox, 1)), "another send's level moves the window there");
    assert!(h.query_by_label_contains("Vox · Send B").is_some());
    h.get_by_label("Send B level for Vox").click();
    h.run_steps(3);
    assert_eq!(h.state().ui.send_window, None, "clicking the same send again closes it");
    assert!(h.query_by_label_contains("Vox · Send").is_none());
}

/// Creating a send opens its Send window, so the new send's fader is on screen right away (#1269). The
/// window moves there from the send it was showing, and undoing the new send closes it.
#[test]
fn a_new_send_shows_its_fader_at_once() {
    let (mut h, vox) = harness();
    h.get_by_label("Send A level for Vox").click();
    h.run_steps(3);
    assert!(h.query_by_label_contains("Vox · Send A").is_some());

    h.get_by_label("Send C for Vox").click();
    h.run_steps(3);
    // Send A's own "Verb" label is on screen too, so pick the menu's button.
    h.get_by_role_and_label(egui::accesskit::Role::Button, "Verb").click();
    h.run_steps(3);
    assert!(h.state().engine.session().tracks[0].mixer.sends[2].is_some(), "send C was created");
    assert_eq!(h.state().ui.send_window, Some((vox, 2)));
    assert!(h.query_by_label_contains("Vox · Send C").is_some(), "the window shows the new send");
    assert!(h.query_by_label_contains("Vox · Send A").is_none(), "and no longer send A");
    assert!(h.query_by_label("Send level").is_some(), "the new send's fader is on screen");

    h.state_mut().engine.execute("edit.undo", &json!({})).unwrap();
    h.run_steps(3);
    assert!(h.state().engine.session().tracks[0].mixer.sends[2].is_none(), "the send was undone");
    assert_eq!(h.state().ui.send_window, None, "undoing the send closes its window");
    assert!(h.query_by_label_contains("Vox · Send").is_none());
}

/// Escape first closes a send menu or cancels level typing, then a further Escape closes the send window.
#[test]
fn escape_closes_the_send_window_after_menus_and_typing() {
    let (mut h, vox) = harness();
    h.get_by_label("Send A level for Vox").click();
    h.run_steps(3);

    // A right-click menu on top takes the first Escape.
    let at = h.get_by_label("Send A level for Vox").rect().center();
    h.hover_at(at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
    // The window's own PRE toggle is a button labelled "Pre-fader"; the menu's is a checkbox.
    assert!(h.query_by_role_and_label(egui::accesskit::Role::CheckBox, "Pre-fader").is_some(), "the send's options menu is open");
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(h.query_by_role_and_label(egui::accesskit::Role::CheckBox, "Pre-fader").is_none());
    assert_eq!(h.state().ui.send_window, Some((vox, 0)), "that Escape only closed the menu");

    // So does typing a level in the window.
    let fader = h.get_by_label("Send level").rect();
    let field = egui::pos2(fader.center().x, fader.max.y + 10.0);
    h.hover_at(field);
    press(&mut h, field, true, Modifiers::NONE);
    press(&mut h, field, false, Modifiers::NONE);
    h.run_steps(3);
    assert!(h.state().ui.send_window.is_some());
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().ui.send_window, Some((vox, 0)), "that Escape only cancelled the typing");

    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert_eq!(h.state().ui.send_window, None);
    assert_eq!(level(&h, 0), -10.0);
}

/// A send fader clicked once takes the arrow keys: 1 dB a press, a tenth with Shift, stopping at +12 dB.
/// Its Alt-click and double-click resets still work while it is armed, and a fader that was never clicked
/// ignores the arrows.
#[test]
fn a_clicked_send_fader_takes_the_arrow_keys() {
    let (mut h, vox) = harness();
    h.get_by_label("Send A level for Vox").click();
    h.run_steps(3);
    let fader = h.get_by_label("Send level").rect();
    h.hover_at(fader.center());

    // Opening the window leaves the fader unarmed, so the arrows do nothing yet.
    key(&mut h, egui::Key::ArrowUp, Modifiers::NONE);
    assert_eq!(level(&h, 0), -10.0, "an unfocused fader ignores the arrow keys");

    press(&mut h, fader.center(), true, Modifiers::NONE);
    press(&mut h, fader.center(), false, Modifiers::NONE);
    h.run_steps(2);
    key(&mut h, egui::Key::ArrowUp, Modifiers::NONE);
    assert_eq!(level(&h, 0), -9.0, "Up steps the fader 1 dB");
    key(&mut h, egui::Key::ArrowUp, Modifiers::NONE);
    assert_eq!(level(&h, 0), -8.0);
    key(&mut h, egui::Key::ArrowDown, Modifiers::NONE);
    assert_eq!(level(&h, 0), -9.0);
    key(&mut h, egui::Key::ArrowUp, Modifiers::SHIFT);
    assert_eq!(level(&h, 0), -8.9, "Shift+Up steps a tenth of a dB");
    key(&mut h, egui::Key::ArrowDown, Modifiers::SHIFT);
    assert_eq!(level(&h, 0), -9.0);
    for _ in 0..30 {
        key(&mut h, egui::Key::ArrowUp, Modifiers::NONE);
    }
    assert_eq!(level(&h, 0), 12.0, "the arrows stop at +12 dB");

    // Alt-click still resets, though the click now arms the fader rather than taking the keyboard away.
    press(&mut h, fader.center(), true, Modifiers::ALT);
    press(&mut h, fader.center(), false, Modifiers::ALT);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(2);
    assert_eq!(level(&h, 0), 0.0, "Alt-click still resets to 0 dB");

    // So does a double-click. Let egui's click count lapse first, or these read as a triple-click.
    h.state_mut().engine.execute("mix.send_level", &json!({"track": vox.0, "slot": 0, "db": -6.0})).unwrap();
    h.run_steps(2);
    assert_eq!(level(&h, 0), -6.0);
    h.run_steps(40);
    for pressed in [true, false, true, false] {
        h.event(Event::PointerMoved(fader.center()));
        h.event(Event::PointerButton { pos: fader.center(), button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
        h.step();
    }
    assert_eq!(level(&h, 0), 0.0, "double-click still resets to 0 dB");
}

/// Arming a fader must not take the keyboard from the app: Space still starts playback, and the arrows
/// still nudge the fader afterwards.
#[test]
fn space_still_plays_after_clicking_a_fader() {
    let (mut h, _vox) = harness();
    h.get_by_label("Send A level for Vox").click();
    h.run_steps(3);
    let fader = h.get_by_label("Send level").rect();
    h.hover_at(fader.center());
    press(&mut h, fader.center(), true, Modifiers::NONE);
    press(&mut h, fader.center(), false, Modifiers::NONE);
    h.run_steps(2);
    assert!(!h.state().engine.transport.playing);

    h.key_press(egui::Key::Space);
    h.run_steps(2);
    assert!(h.state().engine.transport.playing, "Space plays after clicking a fader");

    key(&mut h, egui::Key::ArrowUp, Modifiers::NONE);
    assert_eq!(level(&h, 0), -9.0, "the fader still takes the arrows while the transport runs");
}
