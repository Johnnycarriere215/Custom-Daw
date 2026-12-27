//! Copy and paste whole tracks from the Tracks list and track headers, and the track right-click menu.

use egui::accesskit::Role;
use egui::{Event, Id, Key, Modifiers, PointerButton, Pos2, RawInput, Rect, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_ui_egui::{Services, SoundApp, shortcuts};

fn frame(ctx: &egui::Context, app: &mut SoundApp, events: Vec<Event>) {
    let raw = RawInput { screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1600.0, 1000.0))), events, ..Default::default() };
    ctx.run_ui(raw, |ui| {
        app.logic(ui.ctx());
        app.ui(ui);
    })
    .textures_delta
    .clear();
}

fn press(ctx: &egui::Context, app: &mut SoundApp, key: Key, modifiers: Modifiers) {
    let events = [true, false].map(|pressed| Event::Key { key, physical_key: None, pressed, repeat: false, modifiers }).to_vec();
    ctx.run_ui(RawInput { events, ..Default::default() }, |ui| shortcuts::handle(app, ui.ctx())).textures_delta.clear();
}

fn button(pos: Pos2, pressed: bool) -> Event {
    Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
}

fn rig() -> (egui::Context, SoundApp) {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    app.run("edit.select", json!({"tracks": ["Kick"], "start": 0, "end": 0})).unwrap();
    let ctx = egui::Context::default();
    frame(&ctx, &mut app, vec![]);
    frame(&ctx, &mut app, vec![]);
    (ctx, app)
}

fn names(app: &SoundApp) -> Vec<String> {
    app.engine.session().tracks.iter().map(|t| t.name.clone()).collect()
}

#[test]
fn ctrl_c_and_ctrl_v_copy_and_paste_the_selected_track() {
    let (ctx, mut app) = rig();
    let before = app.engine.session().tracks.len();
    press(&ctx, &mut app, Key::C, Modifiers::COMMAND);
    assert_eq!(app.engine.track_clipboard.len(), 1, "the selected track is copied");
    press(&ctx, &mut app, Key::V, Modifiers::COMMAND);
    assert_eq!(app.engine.session().tracks.len(), before + 1, "pasting adds the copied track");
    let list = names(&app);
    let pasted = list.iter().position(|n| n == "Kick copy").expect("the pasted track has a fresh name");
    assert_eq!(list[pasted - 1], "Kick", "the copy lands after the track it came from");
    let selected = &app.engine.session().edit.selected_tracks;
    assert_eq!(selected.len(), 1);
    assert_eq!(app.engine.session().track(selected[0]).map(|t| t.name.as_str()), Some("Kick copy"));
    press(&ctx, &mut app, Key::Z, Modifiers::COMMAND);
    assert_eq!(app.engine.session().tracks.len(), before, "undo removes the pasted track");
}

#[test]
fn copy_and_paste_follow_the_pointer_between_the_track_list_and_the_timeline() {
    let (ctx, mut app) = rig();
    // A time selection is present; over the Tracks panel Copy/Paste still act on tracks.
    app.run("edit.select", json!({"tracks": ["Kick"], "start": 100, "end": 200})).unwrap();
    frame(&ctx, &mut app, vec![]);
    let panel = ctx.data(|d| d.get_temp::<Rect>(Id::unique("soundcraft-tracks-panel"))).expect("the Tracks panel");
    let before = app.engine.session().tracks.len();
    frame(&ctx, &mut app, vec![Event::PointerMoved(panel.center())]);
    press(&ctx, &mut app, Key::C, Modifiers::COMMAND);
    assert_eq!(app.engine.track_clipboard.len(), 1);
    press(&ctx, &mut app, Key::V, Modifiers::COMMAND);
    assert_eq!(app.engine.session().tracks.len(), before + 1, "the pointer over the Tracks panel pastes tracks");

    // Over the timeline the same keys stay with clips and do not paste another track.
    let [_, y0, x1, y1] = [app.edit_layout.timeline[0], app.edit_layout.timeline[1], app.edit_layout.timeline[2], app.edit_layout.timeline[3]];
    let before = app.engine.session().tracks.len();
    frame(&ctx, &mut app, vec![Event::PointerMoved(pos2((x1 + 400.0) / 2.0, (y0 + y1) / 2.0))]);
    press(&ctx, &mut app, Key::V, Modifiers::COMMAND);
    assert_eq!(app.engine.session().tracks.len(), before, "the pointer over the timeline leaves tracks alone");
}

#[test]
fn dragging_the_header_divider_resizes_the_header_column() {
    let (ctx, mut app) = rig();
    let before = app.ui.edit_header_w;
    let tl_x = app.edit_layout.timeline[0];
    let row = app.edit_layout.rows[0].1;
    let at = pos2(tl_x, (row[1] + row[3]) / 2.0);
    let drag = 40.0;
    frame(&ctx, &mut app, vec![Event::PointerMoved(at)]);
    frame(&ctx, &mut app, vec![button(at, true)]);
    // Two moves: the width follows the pointer from the start value, so the total is not doubled.
    frame(&ctx, &mut app, vec![Event::PointerMoved(at + vec2(drag / 2.0, 0.0))]);
    frame(&ctx, &mut app, vec![Event::PointerMoved(at + vec2(drag, 0.0))]);
    frame(&ctx, &mut app, vec![]);
    let grown = app.ui.edit_header_w;
    assert!((grown - before - drag).abs() < 1.0, "the header column grows by the drag: {before} -> {grown}");
    assert!(app.edit_layout.timeline[0] > tl_x, "the timeline moves right with it");
    frame(&ctx, &mut app, vec![button(at + vec2(drag, 0.0), false)]);
    frame(&ctx, &mut app, vec![]);
}

#[test]
fn copy_with_clips_selected_keeps_copying_clips_over_the_tracks_panel() {
    let (ctx, mut app) = rig();
    let clip = app.engine.session().tracks.iter().flat_map(|t| t.clips().iter()).next().expect("a demo clip");
    let (id, start, end) = (clip.id, clip.start, clip.end());
    app.run("edit.select", json!({"clips": [id.0], "start": start, "end": end})).unwrap();
    frame(&ctx, &mut app, vec![]);
    let panel = ctx.data(|d| d.get_temp::<Rect>(Id::unique("soundcraft-tracks-panel"))).expect("the Tracks panel");
    frame(&ctx, &mut app, vec![Event::PointerMoved(panel.center())]);
    press(&ctx, &mut app, Key::C, Modifiers::COMMAND);
    assert!(app.engine.clipboard.tracks.iter().any(|t| !t.is_empty()), "the selected clip is copied");
    assert!(app.engine.track_clipboard.is_empty(), "no tracks are copied when clips are selected");
}

fn right_click(h: &mut Harness<SoundApp>, at: Pos2) {
    h.hover_at(at);
    for pressed in [true, false] {
        h.event(Event::PointerButton { pos: at, button: PointerButton::Secondary, pressed, modifiers: Modifiers::NONE });
    }
    h.run_steps(3);
}

#[test]
fn right_click_on_a_track_list_row_opens_the_full_track_menu() {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    app.run("edit.select", json!({"tracks": ["Kick"], "start": 0, "end": 0})).unwrap();
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut SoundApp| {
            app.logic(&ui.ctx().clone());
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    let panel = h.ctx.data(|d| d.get_temp::<Rect>(Id::unique("soundcraft-tracks-panel"))).expect("the Tracks panel");
    let mut at = None;
    for node in h.query_all_by_label_contains("Kick") {
        let c = node.rect().center();
        if panel.contains(c) {
            at = Some(c);
            break;
        }
    }
    let at = at.expect("a Kick row in the Tracks panel");
    right_click(&mut h, at);
    for label in ["Copy Tracks", "Paste Tracks", "Make Inactive", "Track Height", "Track Color"] {
        assert!(h.query_by_role_and_label(Role::Button, label).is_some(), "the track menu has {label}");
    }
    // Pick Snare with the menu open: Paste Tracks pastes the copied Kick below it.
    h.key_press(Key::Escape);
    h.run_steps(2);
    h.state_mut().engine.execute("track.copy", &json!({"tracks": ["Kick"]})).unwrap();
    let mut snare = None;
    for node in h.query_all_by_label_contains("Snare") {
        let c = node.rect().center();
        if panel.contains(c) {
            snare = Some(c);
            break;
        }
    }
    right_click(&mut h, snare.expect("a Snare row in the Tracks panel"));
    h.get_by_role_and_label(Role::Button, "Paste Tracks").click();
    h.run_steps(3);
    let list: Vec<String> = h.state().engine.session().tracks.iter().map(|t| t.name.clone()).collect();
    let paste = list.iter().position(|n| n == "Kick copy").expect("pasted track");
    assert_eq!(list[paste - 1], "Snare", "Paste Tracks from the menu lands below the clicked track");
}
