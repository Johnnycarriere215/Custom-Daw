//! The Edit-window automation lane's right-click **Automation Curve** menu applies a shape
//! (here Exponential) to the segment under the pointer, writing it as breakpoints.

use egui::{Event, Modifiers, PointerButton, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_engine::demo::demo_engine;
use soundcraft_model::AutoParam;
use soundcraft_ui_egui::{Services, SoundApp};

fn step(h: &mut Harness<'_, SoundApp>) {
    let mut raw = std::mem::take(h.input_mut());
    let ctx = h.ctx.clone();
    h.state_mut().raw_input_hook(&ctx, &mut raw);
    *h.input_mut() = raw;
    h.step();
}

fn press_secondary(h: &mut Harness<'_, SoundApp>, x: f32, y: f32) {
    let pos = pos2(x, y);
    h.state_mut().synthetic.extend([
        Event::PointerMoved(pos),
        Event::PointerButton { pos, button: PointerButton::Secondary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos, button: PointerButton::Secondary, pressed: false, modifiers: Modifiers::NONE },
    ]);
    for _ in 0..12 {
        step(h);
    }
}

fn click_at(h: &mut Harness<'_, SoundApp>, x: f32, y: f32) {
    let pos = pos2(x, y);
    h.state_mut().synthetic.extend([
        Event::PointerMoved(pos),
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE },
        Event::PointerButton { pos, button: PointerButton::Primary, pressed: false, modifiers: Modifiers::NONE },
    ]);
    for _ in 0..12 {
        step(h);
    }
}

#[test]
fn automation_curve_menu_exponential_writes_breakpoints() {
    let mut engine = demo_engine();
    let pad_id = engine.session().track_by_name("Pad").unwrap().id;
    engine.execute("edit.select", &json!({"tracks": [pad_id.0]})).unwrap();
    engine.execute("track.view", &json!({"tracks": [pad_id.0], "view": "volume"})).unwrap();
    engine.execute("track.height", &json!({"tracks": [pad_id.0], "height": "large"})).unwrap();

    let app = SoundApp::new(engine, None, Services::default());
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    for _ in 0..8 {
        step(&mut h);
    }

    let row = h.state().edit_layout.rows.iter().find(|(t, _)| *t == pad_id.0).map(|(_, r)| *r).unwrap();
    let before = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());

    // Right-click in the Pad track's automation lane, mid-segment.
    let x = row[0] + 136.0 + 200.0;
    let y = row[1] + 40.0;
    press_secondary(&mut h, x, y);

    // Open the Automation Curve submenu, then Exponential, then pick strength 4.
    let ac = h.get_by_label("Automation Curve").rect().center();
    click_at(&mut h, ac.x, ac.y);
    let exp = h.get_by_label("Exponential").rect().center();
    click_at(&mut h, exp.x, exp.y);
    let strength = h.get_by_label("4").rect().center();
    click_at(&mut h, strength.x, strength.y);

    let after = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());
    assert!(after > before, "Exponential (strength 4) should add breakpoints: {before} -> {after}");
}

#[test]
fn automation_curve_menu_linear_straightens() {
    let mut engine = demo_engine();
    let pad_id = engine.session().track_by_name("Pad").unwrap().id;
    engine.execute("edit.select", &json!({"tracks": [pad_id.0]})).unwrap();
    engine.execute("track.view", &json!({"tracks": [pad_id.0], "view": "volume"})).unwrap();
    engine.execute("track.height", &json!({"tracks": [pad_id.0], "height": "large"})).unwrap();

    let app = SoundApp::new(engine, None, Services::default());
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    for _ in 0..8 {
        step(&mut h);
    }

    let row = h.state().edit_layout.rows.iter().find(|(t, _)| *t == pad_id.0).map(|(_, r)| *r).unwrap();
    // First bend the segment.
    let x = row[0] + 136.0 + 200.0;
    let y = row[1] + 40.0;
    press_secondary(&mut h, x, y);
    let ac = h.get_by_label("Automation Curve").rect().center();
    click_at(&mut h, ac.x, ac.y);
    let exp = h.get_by_label("Exponential").rect().center();
    click_at(&mut h, exp.x, exp.y);
    let s = h.get_by_label("4").rect().center();
    click_at(&mut h, s.x, s.y);
    let curved = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());

    // Then Linear should collapse it back towards a straight line (no more points than curved).
    press_secondary(&mut h, x, y);
    let ac = h.get_by_label("Automation Curve").rect().center();
    click_at(&mut h, ac.x, ac.y);
    let lin = h.get_by_label("Linear").rect().center();
    click_at(&mut h, lin.x, lin.y);
    let after = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());
    assert!(after <= curved, "Linear should not add points: {curved} -> {after}");
}

#[test]
fn automation_curve_menu_strength_one_is_linear() {
    let mut engine = demo_engine();
    let pad_id = engine.session().track_by_name("Pad").unwrap().id;
    engine.execute("edit.select", &json!({"tracks": [pad_id.0]})).unwrap();
    engine.execute("track.view", &json!({"tracks": [pad_id.0], "view": "volume"})).unwrap();
    engine.execute("track.height", &json!({"tracks": [pad_id.0], "height": "large"})).unwrap();

    let app = SoundApp::new(engine, None, Services::default());
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    for _ in 0..8 {
        step(&mut h);
    }

    let row = h.state().edit_layout.rows.iter().find(|(t, _)| *t == pad_id.0).map(|(_, r)| *r).unwrap();
    let before = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());
    let x = row[0] + 136.0 + 200.0;
    let y = row[1] + 40.0;
    press_secondary(&mut h, x, y);
    let ac = h.get_by_label("Automation Curve").rect().center();
    click_at(&mut h, ac.x, ac.y);
    let exp = h.get_by_label("Exponential").rect().center();
    click_at(&mut h, exp.x, exp.y);
    let s = h.get_by_label("1").rect().center();
    click_at(&mut h, s.x, s.y);
    let after = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());
    // strength 1 is treated as linear: no intermediate breakpoints are added.
    assert!(after <= before, "strength 1 should not add breakpoints: {before} -> {after}");
}

#[test]
fn automation_curve_menu_logarithmic_writes_breakpoints() {
    let mut engine = demo_engine();
    let pad_id = engine.session().track_by_name("Pad").unwrap().id;
    engine.execute("edit.select", &json!({"tracks": [pad_id.0]})).unwrap();
    engine.execute("track.view", &json!({"tracks": [pad_id.0], "view": "volume"})).unwrap();
    engine.execute("track.height", &json!({"tracks": [pad_id.0], "height": "large"})).unwrap();

    let app = SoundApp::new(engine, None, Services::default());
    let mut h = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    for _ in 0..8 {
        step(&mut h);
    }

    let row = h.state().edit_layout.rows.iter().find(|(t, _)| *t == pad_id.0).map(|(_, r)| *r).unwrap();
    let before = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());
    let x = row[0] + 136.0 + 200.0;
    let y = row[1] + 40.0;
    press_secondary(&mut h, x, y);
    let ac = h.get_by_label("Automation Curve").rect().center();
    click_at(&mut h, ac.x, ac.y);
    let log = h.get_by_label("Logarithmic").rect().center();
    click_at(&mut h, log.x, log.y);
    let s = h.get_by_label("3").rect().center();
    click_at(&mut h, s.x, s.y);
    let after = h.state().engine.session().track(pad_id).unwrap().lane(&AutoParam::Volume).map_or(0, |l| l.points.len());
    assert!(after > before, "Logarithmic (strength 3) should add breakpoints: {before} -> {after}");
}
