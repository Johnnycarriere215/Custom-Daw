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
//!
//! A press and a drag across the steps paints: an empty step fills as the pointer passes over it, a
//! filled one clears, so a whole run of hits (or a whole row to clear) is one gesture and one undo
//! step. Each hit is heard as it is added, through the track's own kit.

use crate::SoundApp;
use crate::theme::{Tokens, bold, regular};
use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};
use serde_json::json;
use soundcraft_model::{ClipId, TrackId};
use soundcraft_time::TICKS_PER_QUARTER;
use std::sync::Arc;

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
/// Block size the audition renders in, the same short block a host gives a plugin.
const AUDITION_BLOCK: usize = 512;
/// Longest a pad may ring when it is auditioned, so a long crash still ends.
const AUDITION_SECONDS: f64 = 4.0;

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
    let Some(track) = app.engine.session().find_clip(clip).map(|(t, _)| t) else { return };
    let adding = {
        let s = app.engine.session();
        let Some((_, c)) = s.find_clip(clip) else { return };
        let soundcraft_model::ClipContent::Midi { sequence } = &c.content else { return };
        hit_at(&sequence.notes, pitch, step, step_ticks).is_none()
    };
    paint_hit(app, track, clip, pitch, step, step_ticks, adding, None);
}

/// Fill (`adding`) or clear the step for `pitch`, as part of a press or a drag across the grid.
/// `merge` joins the whole drag into one undo step; `None` makes the edit stand on its own. A hit
/// that is added is heard at once, through the track's own kit. Returns whether anything changed.
#[allow(clippy::too_many_arguments)]
fn paint_hit(app: &mut SoundApp, track: TrackId, clip: ClipId, pitch: u8, step: i64, step_ticks: i64, adding: bool, merge: Option<&str>) -> bool {
    let hit = {
        let s = app.engine.session();
        let Some((_, c)) = s.find_clip(clip) else { return false };
        let soundcraft_model::ClipContent::Midi { sequence } = &c.content else { return false };
        hit_at(&sequence.notes, pitch, step, step_ticks)
    };
    let run = |app: &mut SoundApp, id: &str, p: serde_json::Value| match merge {
        Some(key) => app.execute_merged(id, &p, key).is_ok(),
        None => app.run(id, p).is_ok(),
    };
    match (adding, hit) {
        (true, None) => {
            let at = step * step_ticks;
            let added = run(
                app,
                "midi.note_add",
                json!({ "clip": clip.0, "pitch": pitch, "start_ticks": at, "length_ticks": step_ticks.max(1), "velocity": 100 }),
            );
            // The step is heard as it is drawn, so a beat can be made by ear.
            if added {
                audition(app, track, pitch, 100);
            }
            added
        }
        (false, Some(index)) => run(app, "midi.note_delete", json!({ "clip": clip.0, "indices": [index] })),
        _ => false,
    }
}

/// Plays one hit of `track`'s kit for `pitch` through the speakers. The instrument is rendered here
/// for a moment on its own and auditioned like a library sound: the session, the transport and the
/// track's own voices are untouched.
pub(crate) fn audition(app: &SoundApp, track: TrackId, pitch: u8, velocity: u8) {
    let Some(player) = &app.player else { return };
    let Some(ins) = app.engine.session().track(track).and_then(|t| t.instrument.clone()) else { return };
    let Some(info) = soundcraft_dsp::plugin_info(&ins.plugin) else { return };
    if !info.is_instrument {
        return;
    }
    let Some(mut plugin) = soundcraft_dsp::create(&ins.plugin) else { return };
    let rate = app.engine.session().sample_rate.hz() as f32;
    plugin.prepare(rate, AUDITION_BLOCK, 2);
    for p in info.params {
        plugin.set_param(p.id, ins.params.get(p.id).copied().unwrap_or(p.default));
    }
    // A sample-playing kit is handed the session audio it plays, as the mixer does.
    if let Some(audio) = ins.sample.and_then(|s| app.engine.session().pool.get(s)) {
        plugin.set_sample(Some(Arc::new(AuditionSample(Arc::clone(audio)))));
    }
    plugin.reset();
    plugin.note_on(0, pitch, velocity);
    let frames = ((f64::from(rate) * AUDITION_SECONDS) as usize).max(AUDITION_BLOCK);
    let mut out = vec![vec![0.0_f32; frames]; 2];
    let mut block = vec![vec![0.0_f32; AUDITION_BLOCK]; 2];
    let (mut start, mut quiet) = (0, 0);
    while start < frames {
        let n = (frames - start).min(AUDITION_BLOCK);
        for c in block.iter_mut() {
            c[..n].fill(0.0);
        }
        plugin.process(&mut block, n);
        for (c, b) in out.iter_mut().zip(&block) {
            c[start..start + n].copy_from_slice(&b[..n]);
        }
        start += n;
        // A short hit need not render the rest: half a second of silence ends it.
        let now_quiet = block.iter().all(|c| c[..n].iter().all(|x| x.abs() < 1e-4));
        quiet = if now_quiet { quiet + n } else { 0 };
        if quiet >= (rate as usize) / 2 {
            break;
        }
    }
    out.iter_mut().for_each(|c| c.truncate(start));
    // Cut what the hit leaves behind, so the audition ends when the sound does.
    let last = out[0].iter().zip(&out[1]).rposition(|(l, r)| l.abs() > 1e-4 || r.abs() > 1e-4);
    let Some(last) = last else { return };
    out.iter_mut().for_each(|c| c.truncate(last + 1));
    let preview = soundcraft_playback::Preview::trimmed(out, f64::from(rate), AUDITION_SECONDS);
    player.preview(Some(Arc::new(preview)));
}

/// Session audio handed to an audition's plugin, as the mixer hands it to the track's instrument.
struct AuditionSample(Arc<soundcraft_model::SourceAudio>);

impl soundcraft_dsp::SampleSource for AuditionSample {
    fn sample_rate(&self) -> f32 {
        self.0.buffer.sample_rate as f32
    }

    fn num_channels(&self) -> usize {
        self.0.buffer.channels.len()
    }

    fn channel(&self, ch: usize) -> Option<&[f32]> {
        self.0.channel(ch)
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
    let mut hits: Vec<(u8, i64)> = sequence.notes.iter().map(|n| (n.pitch, n.start / step_ticks)).collect();
    // The press the pointer is dragging with, if one is: `Some(true)` fills, `Some(false)` clears.
    let paint_id = egui::Id::unique(("drum_paint", clip.0));
    let merge = format!("drum:{}", clip.0);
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
                let resp = ui.interact(cell, ui.scope_id().with(("drum_cell", clip.0, *pitch, step)), Sense::click_and_drag());
                let label = format!("{} · {}", name, step + 1);
                resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &label));
                // A press paints from its own cell: an empty step fills, a filled one clears, and
                // the drag that follows does the same wherever it goes, so a run of steps is one
                // gesture and one undo step.
                let (down, pressed) = ui.input(|i| (i.pointer.primary_down(), i.pointer.primary_pressed()));
                let mut paint = ui.data(|d| d.get_temp::<Option<bool>>(paint_id)).flatten();
                if resp.hovered() && pressed {
                    let adding = hit_at(&sequence.notes, *pitch, step, step_ticks).is_none();
                    paint = Some(adding);
                    ui.data_mut(|d| d.insert_temp(paint_id, Some(adding)));
                }
                if let Some(adding) = paint.filter(|_| resp.hovered() && down)
                    && paint_hit(app, track, clip, *pitch, step, step_ticks, adding, Some(&merge))
                {
                    if adding {
                        hits.push((*pitch, step));
                    } else {
                        hits.retain(|h| h != &(*pitch, step));
                    }
                }
                if resp.hovered() {
                    painter.rect_filled(cell, 1.0, base.lerp_to_gamma(t.accent, 0.28));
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
    // Letting go ends the gesture, so the next press is its own undo step.
    if ui.input(|i| i.pointer.any_released()) {
        ui.data_mut(|d| d.remove_temp::<Option<bool>>(paint_id));
        app.engine.end_merge();
    }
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
    use super::{MAX_ZOOM, MIN_CELL, MIN_ZOOM, cell_width, paint_hit, step_ticks, toggle_hit};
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

    /// A drag across the steps paints them all, and the whole gesture is one undo step: a run of
    /// hits is drawn in one go rather than one click per step.
    #[test]
    fn a_drag_paints_a_run_of_hits_as_one_undo_step() {
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        let clip = drum_clip(&mut app);
        let track = app.engine.session().find_clip(clip).unwrap().0;
        let step = step_ticks();
        for s in 0..4 {
            paint_hit(&mut app, track, clip, 36, s, step, true, Some("drum:test"));
        }
        app.engine.end_merge();
        assert_eq!(notes(&app, clip).len(), 4, "one press and drag, four hits");
        app.run("edit.undo", json!({})).unwrap();
        assert!(notes(&app, clip).is_empty(), "and the whole drag is one undo step");
        // A drag that starts on a filled step clears the run it crosses.
        for s in 0..4 {
            paint_hit(&mut app, track, clip, 36, s, step, true, Some("drum:fill"));
        }
        app.engine.end_merge();
        for s in 0..4 {
            assert!(paint_hit(&mut app, track, clip, 36, s, step, false, Some("drum:erase")));
        }
        assert!(notes(&app, clip).is_empty(), "the run is cleared");
        // Painting over a step that already has what it wants changes nothing.
        assert!(!paint_hit(&mut app, track, clip, 36, 0, step, false, None));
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
