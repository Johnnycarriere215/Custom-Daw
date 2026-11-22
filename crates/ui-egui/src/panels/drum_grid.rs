//! The drum grid: a step sequencer for a drum kit, in the MIDI Editor.
//!
//! One row per kit sound and one column per step, a sixteenth of a bar by default. A click puts a
//! hit on that step (or takes it off again), so a beat is drawn rather than played by hand. The
//! hits are ordinary MIDI notes in the clip, so the piano roll and every MIDI operation still see
//! them, and the grid is only shown for a clip whose track plays the Drum Synth.
//!
//! A long clip has more steps than fit across the window, so the grid scrolls sideways and its
//! steps can be zoomed in and out: every step stays reachable however long the clip is. The sound
//! names stay in their own column, so a row is always named while the steps move.

use crate::SoundApp;
use crate::theme::{Tokens, bold, regular};
use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use soundcraft_model::ClipId;
use soundcraft_time::TICKS_PER_QUARTER;

/// Width of the row-name column on the left.
const NAME_W: f32 = 92.0;
/// Height of the step-number strip above the rows.
const STRIP_H: f32 = 20.0;
/// Narrowest a step may be drawn: a long clip scrolls rather than shrinking past this.
const MIN_CELL: f32 = 7.0;
/// Zoom is kept between these: all the way out still shows a reachable grid, all the way in is a
/// comfortable editing size.
const MIN_ZOOM: f32 = 0.35;
const MAX_ZOOM: f32 = 6.0;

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

/// The width of one step in the space `available` px wide: at least [`MIN_CELL`], wider when the
/// clip is short, and scaled by the zoom. A width that runs past `available` is what makes the
/// grid scroll instead of cutting its last steps off.
fn cell_width(available: f32, steps: usize, zoom: f32) -> f32 {
    let fit = ((available - 8.0).max(1.0) / steps.max(1) as f32).max(MIN_CELL);
    (fit * zoom.clamp(MIN_ZOOM, MAX_ZOOM)).max(MIN_CELL)
}

/// The egui data key a clip's step zoom lives under.
fn zoom_id(clip: ClipId) -> egui::Id {
    egui::Id::unique(("drum_grid_zoom", clip.0))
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
    let body = Rect::from_min_max(pos2(full.min.x, header.max.y), full.max);
    let names = Rect::from_min_max(body.min, pos2((body.min.x + NAME_W).min(body.max.x), body.max.y));
    let grid_area = Rect::from_min_max(pos2(names.max.x, body.min.y), body.max);
    let zoom = ui.data(|d| d.get_temp::<f32>(zoom_id(clip))).unwrap_or(1.0);
    let cell_w = cell_width(grid_area.width(), steps as usize, zoom);
    // The slack at the bottom leaves room for the scrollbar, so the last row is never under it.
    let row_h = (((grid_area.height() - STRIP_H - 14.0).max(40.0)) / pads.len().max(1) as f32).clamp(13.0, 34.0);
    let sequence = {
        let s = app.engine.session();
        let Some((_, c)) = s.find_clip(clip) else { return };
        let soundcraft_model::ClipContent::Midi { sequence } = &c.content else { return };
        sequence.clone()
    };
    let hits: Vec<(u8, i64)> = sequence.notes.iter().map(|n| (n.pitch, n.start / step_ticks)).collect();
    // The fixed column: what this is, the zoom keys, and one name per row.
    let painter = ui.painter().with_clip_rect(body);
    painter.text(
        pos2(names.min.x + 8.0, names.min.y + STRIP_H / 2.0),
        Align2::LEFT_CENTER,
        crate::localization::text("STEPS"),
        bold(10.0),
        t.header_text,
    );
    if let Some(zoom) = zoom_buttons(ui, names, zoom) {
        ui.data_mut(|d| d.insert_temp(zoom_id(clip), zoom));
    }
    for (row, (_, name)) in pads.iter().enumerate() {
        let y = names.min.y + STRIP_H + row as f32 * row_h;
        let band = Rect::from_min_size(pos2(names.min.x, y), vec2(names.width(), row_h - 1.0));
        if row % 2 == 1 {
            painter.rect_filled(band, 0.0, t.panel_bg2);
        }
        painter.text(pos2(names.min.x + 8.0, y + row_h / 2.0), Align2::LEFT_CENTER, *name, regular(10.5), t.text);
    }
    // The steps: a sideways scroll area, so a long clip's later bars are one drag away. The names
    // above never move, so a row is named at every scroll position.
    let mut area = ui.new_child(egui::UiBuilder::new().max_rect(grid_area));
    egui::ScrollArea::horizontal().id_salt(("drum_grid_scroll", clip.0)).auto_shrink([false, false]).show(&mut area, |ui| {
        let canvas = vec2(steps as f32 * cell_w, STRIP_H + pads.len().max(1) as f32 * row_h);
        let (rect, _) = ui.allocate_exact_size(canvas, Sense::hover());
        let painter = ui.painter().with_clip_rect(rect);
        let top = rect.min.y;
        let left = rect.min.x;
        // Step numbers along the top, with the bar number where a bar starts.
        for step in 0..steps {
            let x = left + step as f32 * cell_w + cell_w / 2.0;
            if step % 16 == 0 {
                painter.text(pos2(x, top + STRIP_H / 2.0), Align2::CENTER_CENTER, format!("{}", step / 16 + 1), bold(10.5), t.text);
            } else if cell_w >= 14.0 {
                painter.text(pos2(x, top + STRIP_H / 2.0), Align2::CENTER_CENTER, format!("{}", step % 16 + 1), regular(9.0), t.text_dim);
            }
        }
        for (row, (pitch, name)) in pads.iter().enumerate() {
            let y = top + STRIP_H + row as f32 * row_h;
            for step in 0..steps {
                let x = left + step as f32 * cell_w;
                let cell = Rect::from_min_size(pos2(x, y), vec2(cell_w - 1.0, row_h - 1.0));
                // The bar and beat lines are what the eye counts in.
                let bar = step % 16 == 0;
                let quarter = step % 4 == 0;
                let base = if bar {
                    t.panel_bg.lerp_to_gamma(t.edge_light, 0.55)
                } else if quarter {
                    t.panel_bg2
                } else {
                    t.panel_bg
                };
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
    });
}

/// The two zoom keys in the fixed column. Returns the zoom they ask for, if one was clicked.
fn zoom_buttons(ui: &mut Ui, names: Rect, zoom: f32) -> Option<f32> {
    let t = Tokens::current();
    let rect = Rect::from_min_size(pos2(names.max.x - 46.0, names.min.y + 2.0), vec2(42.0, 16.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect));
    child.spacing_mut().item_spacing.x = 2.0;
    let mut out = None;
    let size = vec2(18.0, 16.0);
    for (label, factor, tip) in
        [("−", 0.7, crate::localization::text("Zoom out: more steps at once")), ("+", 1.4, crate::localization::text("Zoom in: fewer, wider steps"))]
    {
        let (r, resp) = child.allocate_exact_size(size, Sense::click());
        let on = resp.hovered();
        crate::widgets::key(child.painter(), r, &resp, if on { t.mode_on } else { t.counter_off });
        child.painter().text(r.center(), Align2::CENTER_CENTER, label, bold(11.0), if on { t.mode_on_text } else { t.counter_text });
        if resp.on_hover_text(tip).clicked() {
            out = Some((zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{MAX_ZOOM, MIN_CELL, MIN_ZOOM, cell_width, step_ticks, toggle_hit};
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

    /// A clip longer than the window must scroll rather than be cut: the steps are drawn at their
    /// narrowest and their total is wider than the space, and zooming makes them wider still.
    #[test]
    fn every_step_of_a_long_clip_is_reachable() {
        let narrow = cell_width(600.0, 256, 1.0);
        assert_eq!(narrow, MIN_CELL, "a long clip uses the narrowest step");
        assert!(256.0 * narrow > 600.0, "the grid runs past the window, so it scrolls");
        let wide = cell_width(600.0, 256, 2.0);
        assert!(wide > narrow, "zooming in widens the steps");
        assert!(cell_width(600.0, 16, 1.0) > 20.0, "a short clip fills the width");
        let fit = (600.0 - 8.0) / 16.0;
        assert!((cell_width(600.0, 16, 0.0001) - fit * MIN_ZOOM).abs() < 0.01, "the narrowest zoom stops at its floor");
        assert!((cell_width(600.0, 16, 1000.0) - fit * MAX_ZOOM).abs() < 0.01, "the widest zoom stops at its ceiling");
    }
}
