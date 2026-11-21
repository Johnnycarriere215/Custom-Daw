//! A popup fader's dB scale stays beside the cap, never under it: the ticks and numbers sit to the
//! left of the cap's widest edge, so moving the fader cannot hide the marks it slides over.

use egui::{Event, FullOutput, Pos2, Rect, Shape, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use serde_json::json;
use soundcraft_ui_egui::{
    Services, SoundApp,
    theme::{ThemeMode, Tokens},
};

/// The numbers a full-size popup fader paints, from +12 dB down.
const MARKS: [&str; 10] = ["12", "6", "0", "5", "10", "15", "20", "30", "40", "60"];

// The palette is process-wide, so tests in this file take turns.
static PALETTE: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[derive(Clone, Copy)]
enum Popup {
    Send,
    Output,
    /// The Edit window's volume readout, which opens the same scaled fader.
    EditVolume,
}

/// A demo session with every strip hidden, so the only fader painted is the open popup's, its cap
/// parked at 0 dB, in the middle of the travel where a scale drawn under it would be covered.
fn popup(which: Popup, mode: ThemeMode) -> Harness<'static, SoundApp> {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    let bus = app.engine.session().busses.first().map(|b| b.name.clone()).expect("the demo has a bus");
    let (id, name) = app
        .engine
        .session()
        .tracks
        .iter()
        .find(|t| t.kind.has_playlist())
        .map(|t| (t.id, t.name.clone()))
        .expect("a track");
    // Every strip hidden, so the only fader painted is the one the test is looking at. The Edit
    // window's popup needs its own track's header on screen, so that one track stays visible and
    // the others go: no header, no strip, no second cap.
    let edit = matches!(which, Popup::EditVolume);
    for track in &mut app.engine.session_mut().tracks {
        track.hidden = !(edit && track.id == id);
    }
    app.run("ui.theme", json!({"mode": mode.id()})).unwrap();
    app.run("mix.volume", json!({"track": id.0, "db": 0.0})).unwrap();
    match which {
        Popup::Send => {
            app.run("window.mix", json!({})).unwrap();
            // The demo's track may already send from this slot; the level is what matters here.
            let _ = app.run("mix.send", json!({"track": id.0, "slot": 0, "bus": bus}));
            app.run("mix.send_level", json!({"track": id.0, "slot": 0, "db": 0.0})).unwrap();
            app.ui.send_window = Some((id, 0));
        }
        Popup::Output => {
            app.run("window.mix", json!({})).unwrap();
            app.ui.output_window = Some(id);
        }
        Popup::EditVolume => {
            app.run("view.edit_io", json!({})).unwrap();
            app.run("track.height", json!({"tracks": [name], "height": "medium"})).unwrap();
        }
    }
    let mut harness = Harness::builder().with_size(vec2(1600.0, 1000.0)).build_ui_state(
        |ui, app: &mut SoundApp| {
            app.logic(ui.ctx());
            app.ui(ui);
        },
        app,
    );
    for _ in 0..4 {
        harness.step();
    }
    if edit {
        // The readout is a button named after its track and its value; the click opens the fader.
        let at = harness.get_by_label(READOUT).rect().center();
        harness.input_mut().events.push(Event::PointerMoved(at));
        for pressed in [true, false] {
            harness.input_mut().events.push(Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            });
            harness.step();
        }
        for _ in 0..3 {
            harness.step();
        }
        assert!(egui::Popup::is_any_open(&harness.ctx), "the volume readout's click did not open its fader");
    }
    harness
}

/// The Edit window's volume readout, named after its track and its value.
const READOUT: &str = "Kick volume 0.0";

/// The popup's cap, its scale ticks and its numbers, checked against each other.
fn scale_clears_the_cap(output: &FullOutput) {
    let t = Tokens::current();
    // The cap's face is the only ~38 pt tall mesh in a window whose strips are all hidden.
    let caps: Vec<Rect> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Mesh(mesh) if (mesh.calc_bounds().height() - 38.0).abs() < 2.5 => Some(mesh.calc_bounds()),
            _ => None,
        })
        .collect();
    assert_eq!(caps.len(), 1, "expected the popup's one fader cap, found {caps:?}");
    let cap = caps[0];
    // The scale's ticks: short horizontal hairlines in the dimmed text colour.
    let tick_ink = t.text_dim.gamma_multiply(0.7);
    let ticks: Vec<[Pos2; 2]> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::LineSegment { points, stroke }
                if stroke.width == 1.0
                    && stroke.color == tick_ink
                    && (points[0].y - points[1].y).abs() < 0.01
                    && (2.0..=4.0).contains(&(points[1].x - points[0].x).abs()) =>
            {
                Some(*points)
            }
            _ => None,
        })
        .collect();
    assert!(ticks.len() >= 8, "found {} dB ticks beside the cap, expected the whole scale", ticks.len());
    let tick_left = ticks.iter().map(|p| p[0].x.min(p[1].x)).fold(f32::MAX, f32::min);
    for [a, b] in &ticks {
        let right = a.x.max(b.x);
        assert!(right <= cap.min.x + 0.5, "a tick ends at {right:.1}, under the cap starting at {:.1}", cap.min.x);
    }
    // The numbers, down the same span as the ticks. The closest marks are dropped when two would
    // sit under 9 pt apart, so a full-size fader paints most of them, never all.
    let (top, bottom) = ticks.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| (lo.min(p[0].y), hi.max(p[0].y)));
    let numbers: Vec<(String, Rect)> = output
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            Shape::Text(text)
                if text.galley.job.sections[0].format.font_id.size == 8.0
                    && MARKS.contains(&text.galley.job.text.as_str())
                    && (top - 2.0..=bottom + 2.0).contains(&text.visual_bounding_rect().center().y) =>
            {
                Some((text.galley.job.text.clone(), text.visual_bounding_rect()))
            }
            _ => None,
        })
        .collect();
    assert!(numbers.len() >= 8, "only {} dB numbers are painted beside the cap: {numbers:?}", numbers.len());
    // The top of the scale and 0 dB — the mark the cap parks over — are always labelled.
    for mark in ["12", "0"] {
        assert!(numbers.iter().any(|(text, _)| text == mark), "the {mark} dB mark is missing: {numbers:?}");
    }
    for (mark, number) in &numbers {
        assert!(
            number.max.x <= cap.min.x + 0.5,
            "the {mark} dB number ends at {:.1}, under the cap starting at {:.1}",
            number.max.x,
            cap.min.x
        );
        // ...and the numbers keep their own room left of the ticks, not touching them.
        assert!(
            number.max.x <= tick_left + 0.5,
            "the {mark} dB number ends at {:.1}, over the ticks starting at {tick_left:.1}",
            number.max.x
        );
    }
}

#[test]
fn a_send_popups_scale_stays_clear_of_its_cap_in_both_palettes() {
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        scale_clears_the_cap(popup(Popup::Send, mode).output());
    }
}

#[test]
fn an_output_popups_scale_stays_clear_of_its_cap_in_both_palettes() {
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        scale_clears_the_cap(popup(Popup::Output, mode).output());
    }
}

/// The Edit window's volume popup draws the same scaled fader as the send and output windows.
#[test]
fn the_edit_windows_volume_popups_scale_stays_clear_of_its_cap_in_both_palettes() {
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        scale_clears_the_cap(popup(Popup::EditVolume, mode).output());
    }
}
