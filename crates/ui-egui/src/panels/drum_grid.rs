//! The drum grid: a step sequencer for a drum kit, in the MIDI Editor.
//!
//! One row per kit sound and one column per step, a sixteenth of a bar by default. A click puts a
//! hit on that step (or takes it off again), so a beat is drawn rather than played by hand. The
//! hits are ordinary MIDI notes in the clip, so the piano roll and every MIDI operation still see
//! them, and the grid is only shown for a clip whose track plays the Drum Synth.

use crate::SoundApp;
use crate::theme::{Tokens, bold, regular};
use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use soundcraft_model::ClipId;
use soundcraft_time::TICKS_PER_QUARTER;

/// Width of the row-name column on the left.
const NAME_W: f32 = 92.0;
/// Height of the step-number strip above the rows.
const STRIP_H: f32 = 18.0;
/// Narrowest a step may be drawn: past this the grid is cut at the right edge instead.
const MIN_CELL: f32 = 11.0;

/// Ticks in one grid step: a sixteenth unless the clip's tempo map says otherwise (a step is a
/// musical unit, so it is ticks all the way down).
pub fn step_ticks() -> i64 {
    TICKS_PER_QUARTER / 4
}

/// The note in `notes` that sits on `step` for `pitch`, if any: a hit is any note of that pitch
/// starting inside the step, so a note moved in the piano roll still reads back on the grid.
fn hit_at(notes: &[soundcraft_midi::Note], pitch: u8, step: i64, step_ticks: i64) -> Option<usize> {
    let from = step * step_ticks;
    notes.iter().position(|n| n.pitch == pitch && n.start >= from && n.start < from + step_ticks)
}

/// Put a hit on `step` for `pitch`, or take the one there off: the click a cell takes, as one
/// undoable edit (`midi.note_add` / `midi.note_delete`).
pub fn toggle_hit(app: &mut SoundApp, clip: ClipId, pitch: u8, step: i64, step_ticks: i64) {
    let hit = {
        let s = app.engine.session();
        let Some((_, c)) = s.find_clip(clip) else { return };
        let soundcraft_model::ClipContent::Midi { sequence } = &c.content else { return };
        hit_at(&sequence.notes, pitch, step, step_ticks)
    };
    match hit {
        Some(index) => {
            let _ = app.run("midi.note_delete", json!({ "clip": clip.0, "indices": [index] }));
        }
        None => {
            let at = step * step_ticks;
            let _ = app.run(
                "midi.note_add",
                json!({ "clip": clip.0, "pitch": pitch, "start_ticks": at, "length_ticks": step_ticks.max(1), "velocity": 100 }),
            );
        }
    }
}

/// Draw the step grid for `clip`, whose track plays the Drum Synth, `len_ticks` long.
///
/// The grid is the MIDI clip seen as steps: a click is a note add or delete on that step, so the
/// piano roll, quantize and undo all work on the same notes.
#[allow(clippy::too_many_arguments)]
pub fn show(app: &mut SoundApp, ui: &mut Ui, full: Rect, header: Rect, clip: ClipId, track: soundcraft_model::TrackId, len_ticks: i64) {
    let t = Tokens::current();
    let pads = crate::daw::kit_pads(app, track);
    let step_ticks = step_ticks();
    let steps = (len_ticks / step_ticks).clamp(1, 256);
    let grid = Rect::from_min_max(pos2(full.min.x + NAME_W, header.max.y + STRIP_H), pos2(full.max.x - 6.0, full.max.y - 6.0));
    let cell_w = ((grid.width() / steps as f32).floor()).max(MIN_CELL);
    let row_h = ((grid.height() / pads.len() as f32).floor()).max(14.0).min(30.0);
    let sequence = {
        let s = app.engine.session();
        let Some((_, c)) = s.find_clip(clip) else { return };
        let soundcraft_model::ClipContent::Midi { sequence } = &c.content else { return };
        sequence.clone()
    };
    let hits: Vec<(u8, i64)> = sequence.notes.iter().map(|n| (n.pitch, n.start / step_ticks)).collect();
    let painter = ui.painter().with_clip_rect(full);
    // Row names and the step strip.
    for (row, (pitch, name)) in pads.iter().enumerate() {
        let y = grid.min.y + row as f32 * row_h;
        let band = Rect::from_min_size(pos2(full.min.x, y), vec2(full.width(), row_h));
        if row % 2 == 1 {
            painter.rect_filled(band, 0.0, t.panel_bg2);
        }
        painter.text(pos2(full.min.x + 8.0, y + row_h / 2.0), Align2::LEFT_CENTER, *name, regular(10.5), t.text);
        for step in 0..steps {
            let x = grid.min.x + step as f32 * cell_w;
            let cell = Rect::from_min_size(pos2(x, y), vec2(cell_w - 1.0, row_h - 1.0));
            // The bar and beat lines are what the eye counts in.
            let beat = step % 16 == 0;
            let quarter = step % 4 == 0;
            let base = if beat { t.panel_bg.lerp_to_gamma(t.edge_light, 0.55) } else if quarter { t.panel_bg2 } else { t.panel_bg };
            painter.rect_filled(cell, 1.0, base);
            let resp = ui.interact(cell, ui.scope_id().with(("drum_cell", clip.0, *pitch, step)), Sense::click());
            let label = format!("{} · {}", name, step + 1);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
            if resp.hovered() {
                painter.rect_filled(cell, 1.0, base.lerp_to_gamma(t.accent, 0.28));
            }
            if resp.clicked() {
                toggle_hit(app, clip, *pitch, step, step_ticks);
            }
            if hits.contains(&(*pitch, step)) {
                let ink = t.accent;
                let hit = cell.shrink(2.0);
                painter.rect_filled(hit, 2.0, ink);
                painter.rect_stroke(hit, 2.0, Stroke::new(1.0, ink.lerp_to_gamma(Color32::WHITE, 0.35)), egui::StrokeKind::Inside);
            }
        }
    }
    // Step numbers along the top, with the bar count where a bar starts.
    for step in 0..steps {
        let x = grid.min.x + step as f32 * cell_w + cell_w / 2.0;
        let y = header.max.y + STRIP_H / 2.0;
        if step % 16 == 0 {
            painter.text(pos2(x, y), Align2::CENTER_CENTER, format!("{}", step / 16 + 1), bold(10.5), t.text);
        } else if cell_w >= 14.0 {
            painter.text(pos2(x, y), Align2::CENTER_CENTER, format!("{}", step % 16 + 1), regular(9.0), t.text_dim);
        }
    }
    // What this is, and the one hint it needs.
    painter.text(
        pos2(full.min.x + 8.0, header.max.y + STRIP_H / 2.0),
        Align2::LEFT_CENTER,
        crate::localization::text("STEPS"),
        bold(10.0),
        t.header_text,
    );
}

#[cfg(test)]
mod tests {
    use super::{step_ticks, toggle_hit};
    use crate::SoundApp;
    use serde_json::json;
    use soundcraft_model::{ClipContent, ClipId};

    fn drum_clip(app: &mut SoundApp) -> ClipId {
        app.run("track.new", json!({"kind": "instrument", "name": "Drums"})).unwrap();
        let id = app.engine.session().tracks[0].id;
        app.run("mix.instrument", json!({"track": id.0, "plugin": "drum_synth"})).unwrap();
        let v = app.run("midi.new_clip", json!({"track": id.0, "start": 0, "end": 96_000})).unwrap();
        ClipId(v["clip"].as_u64().unwrap())
    }

    fn notes(app: &SoundApp, clip: ClipId) -> Vec<(u8, i64, i64)> {
        match &app.engine.session().find_clip(clip).unwrap().1.content {
            ClipContent::Midi { sequence } => sequence.notes.iter().map(|n| (n.pitch, n.start, n.length)).collect(),
            _ => panic!("not a MIDI clip"),
        }
    }

    #[test]
    fn a_click_puts_a_hit_on_the_step_and_takes_it_off_again() {
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        let clip = drum_clip(&mut app);
        let step = step_ticks();
        toggle_hit(&mut app, clip, 36, 0, step);
        assert_eq!(notes(&app, clip), [(36, 0, step)], "the hit is a real note of the step's length");
        toggle_hit(&mut app, clip, 36, 0, step);
        assert!(notes(&app, clip).is_empty(), "clicking the same cell again takes the hit off");
        // Each step is its own cell, and each row its own pitch.
        toggle_hit(&mut app, clip, 36, 1, step);
        toggle_hit(&mut app, clip, 36, 2, step);
        toggle_hit(&mut app, clip, 38, 2, step);
        assert_eq!(notes(&app, clip), [(36, step, step), (36, 2 * step, step), (38, 2 * step, step)]);
    }
}
