use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, PointerButton, Pos2, Vec2, pos2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use soundcraft_ui_egui::theme::ThemeMode;
use soundcraft_ui_egui::{Services, SoundApp};

const WINDOW_PX: Vec2 = vec2(1600.0, 1000.0);

fn frame(h: &mut Harness<'_, SoundApp>, px: Pos2, pressed: Option<bool>) {
    let zoom = h.ctx.zoom_factor();
    h.set_size(WINDOW_PX / zoom);
    let pos = (px.to_vec2() / zoom).to_pos2();
    h.input_mut().events.push(Event::PointerMoved(pos));
    if let Some(pressed) = pressed {
        h.input_mut().events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
    }
    h.step();
}

#[test]
fn interface_scale_slider_follows_the_pointer() {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    app.extra.show_ui_customization = true;
    let mut h = Harness::builder().with_size(WINDOW_PX).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(6);
    let rail = h.get_by_role(Role::Slider).rect();
    let start = pos2(rail.left() + rail.width() / 3.0, rail.center().y);
    let end = pos2(rail.right() + 40.0, rail.center().y);
    frame(&mut h, start, Some(true));
    let mut scales = vec![];
    for i in 1..=20 {
        frame(&mut h, start.lerp(end, i as f32 / 20.0), None);
        scales.push(h.state().extra.ui_scale);
    }
    assert!(scales.windows(2).all(|w| w[0] <= w[1]), "{scales:?}");
    frame(&mut h, end, Some(false));
    frame(&mut h, end, None);
    assert_eq!(h.state().extra.ui_scale, 2.0);
    assert_eq!(h.ctx.zoom_factor(), 2.0);
}

/// The theme cards work as a radio group from the keyboard: opening Appearance focuses the current
/// theme and the arrow keys choose another, so the theme can be changed without a mouse.
#[test]
fn the_arrow_keys_choose_a_theme_card() {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    app.extra.show_ui_customization = true;
    app.extra.theme_focus = true;
    let mut h = Harness::builder().with_size(WINDOW_PX).with_pixels_per_point(1.0).build_ui_state(
        |ui, app: &mut SoundApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(6);
    let cursor = h.state().engine.session().edit.selection.start;
    h.event(Event::Key { key: Key::ArrowRight, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    assert_eq!(h.state().ui.theme, ThemeMode::Bright, "the right arrow picks the next theme");
    h.event(Event::Key { key: Key::ArrowLeft, physical_key: None, pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.run_steps(2);
    assert_eq!(h.state().ui.theme, ThemeMode::FlStudio, "the left arrow picks the one before");
    assert_eq!(h.state().engine.session().edit.selection.start, cursor, "the arrow keys do not also scrub");
}
