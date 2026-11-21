use egui::{Color32, FullOutput, Rect, Shape, epaint::TextShape, vec2};
use egui_kittest::Harness;
use serde_json::json;
use soundcraft_ui_egui::{
    Services, SoundApp,
    theme::{ThemeMode, Tokens},
};

const SCALE: [&str; 10] = ["12", "6", "0", "5", "10", "15", "20", "30", "40", "60"];

// The palette is process-wide, so tests in this file take turns.
static PALETTE: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn mix(mode: ThemeMode) -> Harness<'static, SoundApp> {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    app.engine.session_mut().edit.selected_tracks.clear();
    // Fader caps at the bottom of their travel, where a strip's blocks are easiest to compare.
    for track in &mut app.engine.session_mut().tracks {
        track.mixer.volume_db = -144.0;
    }
    app.run("window.mix", json!({})).unwrap();
    app.run("ui.theme", json!({"mode": mode.id()})).unwrap();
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
    harness
}

fn texts<'a>(output: &'a FullOutput, keep: impl Fn(&TextShape) -> bool + 'a) -> impl Iterator<Item = &'a TextShape> + 'a {
    output.shapes.iter().filter_map(move |shape| match &shape.shape {
        Shape::Text(text) if keep(text) => Some(text),
        _ => None,
    })
}

#[test]
fn strips_carry_no_db_scale_beside_the_fader() {
    // Logic puts the value in the strip's readout and the meter beside the fader; a column of dB
    // numbers between them was the Pro Tools reading this replaced.
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    for mode in [ThemeMode::Dark, ThemeMode::Light] {
        let harness = mix(mode);
        let numbers = texts(harness.output(), |t| t.galley.job.sections[0].format.font_id.size == 8.0 && SCALE.contains(&t.galley.job.text.as_str()));
        assert_eq!(numbers.count(), 0, "{mode:?}: the fader scale is still painted in the strips");
    }
}

#[test]
fn stereo_strips_line_up_with_mono_strips() {
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    let harness = mix(ThemeMode::Dark);
    let solo_keys: Vec<f32> = texts(harness.output(), |t| t.galley.job.text == "S").map(|t| t.visual_bounding_rect().center().y).collect();
    assert!(solo_keys.len() >= 6, "found {} solo keys", solo_keys.len());
    let (top, bottom) = solo_keys.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &y| (lo.min(y), hi.max(y)));
    assert!(bottom - top < 0.5, "solo keys span {top}..{bottom}");
}

#[test]
fn the_meter_is_bonded_to_the_faders_edge_and_spans_its_travel() {
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    let harness = mix(ThemeMode::Dark);
    let palette = Tokens::DARK;
    let rects = |fill: Color32| -> Vec<egui::Rect> {
        harness
            .output()
            .shapes
            .iter()
            .filter_map(|s| match &s.shape {
                Shape::Rect(r) if r.fill == fill => Some(r.rect),
                _ => None,
            })
            .collect()
    };
    let grooves = rects(palette.fader_track);
    let meters: Vec<_> = rects(palette.meter_bg).into_iter().filter(|r| r.height() > 60.0).collect();
    // The cap's face is the one 40 pt mesh in the strip; its right edge is what the eye bonds to the meter.
    let caps: Vec<_> = harness
        .output()
        .shapes
        .iter()
        .filter_map(|s| match &s.shape {
            // The cap's face is the only ~38 pt tall mesh in a strip.
            Shape::Mesh(mesh) if (mesh.calc_bounds().height() - 38.0).abs() < 2.5 => Some(mesh.calc_bounds()),
            _ => None,
        })
        .collect();
    assert!(
        grooves.len() >= 6 && meters.len() >= 6 && caps.len() >= 6,
        "found {} grooves, {} meters, {} caps",
        grooves.len(),
        meters.len(),
        caps.len()
    );
    for cap in caps {
        let meter = meters
            .iter()
            .filter(|m| m.min.x > cap.max.x && m.min.x - cap.max.x < 10.0)
            .min_by(|a, b| (a.min.x - cap.max.x).total_cmp(&(b.min.x - cap.max.x)))
            .unwrap_or_else(|| panic!("no meter beside the fader cap at {cap:?}"));
        assert!(meter.min.x - cap.max.x <= 4.5, "the meter floats {:.1} pt off the fader cap", meter.min.x - cap.max.x);
        // The cap's centre is the travel's end, so the meter runs from above the cap down to it.
        assert!(meter.min.y < cap.min.y && meter.max.y >= cap.center().y - 0.5, "the meter must span the fader's travel: {meter:?} vs {cap:?}");
    }
    for groove in grooves {
        let meter = meters.iter().filter(|m| m.min.x > groove.max.x).min_by(|a, b| a.min.x.total_cmp(&b.min.x)).expect("a meter in the strip");
        assert!(meter.min.y < groove.min.y && meter.max.y >= groove.max.y - 0.5, "the meter spans the groove: {meter:?} vs {groove:?}");
    }
}

#[test]
fn narrow_strips_show_ticks_without_numbers() {
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    let mut harness = mix(ThemeMode::Dark);
    harness.state_mut().ui.narrow_mix = true;
    for _ in 0..3 {
        harness.step();
    }
    let numbers = texts(harness.output(), |t| t.galley.job.sections[0].format.font_id.size == 8.0 && SCALE.contains(&t.galley.job.text.as_str()));
    assert_eq!(numbers.count(), 0);
}

/// A Mix harness whose only strip is one fresh instrument, so its patch text ("SubSynth") can be
/// counted without another strip or the demo session painting the same name.
fn one_instrument_strip(sections: &[&str]) -> Harness<'static, SoundApp> {
    let mut app = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    for track in &mut app.engine.session_mut().tracks {
        track.hidden = true;
    }
    app.run("track.new", json!({"kind": "instrument", "name": "Keys"})).unwrap();
    app.run("window.mix", json!({})).unwrap();
    app.run("view.mix_section", json!({"section": "minimal"})).unwrap();
    for section in sections {
        app.run("view.mix_section", json!({"section": section})).unwrap();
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
    harness
}

#[test]
fn a_strip_prints_its_patch_once() {
    // A strip names its instrument once: in the INSTRUMENT slot when that section is shown, and
    // under the track name when it is not. Never both.
    let _palette = PALETTE.lock().unwrap_or_else(|e| e.into_inner());
    let patches = |harness: &Harness<'static, SoundApp>| -> Vec<Rect> {
        texts(harness.output(), |t| t.galley.job.text == "SubSynth").map(|t| t.visual_bounding_rect()).collect()
    };
    let with_slot = patches(&one_instrument_strip(&["instruments"]));
    assert_eq!(with_slot.len(), 1, "the patch should be printed once, in its slot: {with_slot:?}");
    let without_slot = patches(&one_instrument_strip(&[]));
    assert_eq!(without_slot.len(), 1, "with no instrument slot the patch belongs under the name: {without_slot:?}");
    assert!(
        without_slot[0].center().y < with_slot[0].center().y,
        "the single patch should move up to the name plate: {without_slot:?} vs {with_slot:?}"
    );
}
