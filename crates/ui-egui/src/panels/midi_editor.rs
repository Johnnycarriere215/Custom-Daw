//! The MIDI Editor: a piano roll with a velocity lane, docked under the Edit window.

use crate::SoundApp;
use crate::theme::{Tokens, bold, regular};
use egui::{Align2, Color32, Rect, Sense, Stroke, StrokeKind, Ui, pos2, vec2};
use serde_json::json;
use soundcraft_model::{ClipContent, ClipId, Tool};
use soundcraft_time::TICKS_PER_QUARTER;

const KEY_W: f32 = 56.0;
const ROW_H: f32 = 12.0;
const VEL_H: f32 = 72.0;

#[derive(Debug, Clone, Default)]
pub struct MidiEditorState {
    pub selected: Vec<usize>,
    pub drag: Option<NoteDrag>,
    pub scroll: f32,
    pub clip: Option<ClipId>,
    /// Rubber-band selection start (screen position).
    pub band: Option<egui::Pos2>,
    /// The lane under the roll: `None` shows velocities, `Some(cc)` a MIDI controller.
    pub lane: Option<u8>,
    /// Notes copied in the editor, with their earliest start moved to 0.
    pub note_clipboard: Vec<soundcraft_midi::Note>,
}

impl MidiEditorState {
    /// Start editing `id`. Note indices only mean something inside one clip, so the selection and
    /// any gesture in progress are dropped when the clip changes.
    fn switch_clip(&mut self, id: ClipId) {
        if self.clip != Some(id) {
            self.selected.clear();
            self.drag = None;
            self.band = None;
        }
        self.clip = Some(id);
    }
}

#[derive(Debug, Clone)]
pub struct NoteDrag {
    pub index: usize,
    pub resize: bool,
    pub start: egui::Pos2,
    pub dx_ticks: i64,
    pub dy_semi: i64,
}

/// The MIDI clip being edited: the first selected MIDI clip, else a MIDI clip under the insertion
/// point on a selected track.
pub fn target_clip(app: &SoundApp) -> Option<ClipId> {
    let s = app.engine.session();
    for id in &s.edit.selected_clips {
        if let Some((_, c)) = s.find_clip(*id)
            && matches!(c.content, ClipContent::Midi { .. })
        {
            return Some(*id);
        }
    }
    let at = s.edit.selection.start;
    s.tracks
        .iter()
        .filter(|t| s.edit.selected_tracks.contains(&t.id) && t.kind.is_midi())
        .flat_map(|t| t.clips().iter())
        .find(|c| c.range().contains(at) || c.range().overlaps(&s.edit.selection))
        .or_else(|| s.tracks.iter().filter(|t| s.edit.selected_tracks.contains(&t.id) && t.kind.is_midi()).flat_map(|t| t.clips().iter()).next())
        .map(|c| c.id)
}

fn is_black(p: i32) -> bool {
    matches!(p.rem_euclid(12), 1 | 3 | 6 | 8 | 10)
}

/// Draw the MIDI editor for the target clip, with an empty-state prompt that adds a clip on the selected MIDI track.
/// The piano roll's geometry: where it is drawn and how ticks and pitches map onto it.
#[derive(Clone, Copy)]
struct Roll<'a> {
    sequence: &'a soundcraft_midi::Sequence,
    roll: Rect,
    keys: Rect,
    vel: Rect,
    px_per_tick: f32,
    len_ticks: i64,
    scroll: f32,
    grid_ticks: i64,
    rows: i32,
    /// Pitch classes of the session's key at the clip's start, for scale highlighting.
    scale: Option<[bool; 12]>,
}

impl Roll<'_> {
    fn x_of(&self, tick: i64) -> f32 {
        self.roll.min.x + tick as f32 * self.px_per_tick
    }

    fn y_of(&self, pitch: i32) -> f32 {
        self.roll.min.y + (127 - pitch) as f32 * ROW_H - self.scroll
    }

    fn pitch_at(&self, y: f32) -> i32 {
        127 - ((y - self.roll.min.y + self.scroll) / ROW_H).floor() as i32
    }

    /// The note under `pos` and whether `pos` is on its resize edge. The edge zone is wide enough
    /// for a trackpad, but at most two fifths of a short note so the note can still be dragged.
    fn hit(&self, pos: egui::Pos2) -> Option<(usize, bool)> {
        self.sequence.notes.iter().enumerate().rev().find_map(|(i, n)| {
            let r = Rect::from_min_max(
                pos2(self.x_of(n.start), self.y_of(i32::from(n.pitch))),
                pos2(self.x_of(n.start + n.length).max(self.x_of(n.start) + 7.0), self.y_of(i32::from(n.pitch)) + ROW_H),
            );
            let edge = 8.0_f32.min(r.width() * 0.4);
            r.contains(pos).then_some((i, pos.x > r.max.x - edge))
        })
    }

    /// `tk` ticks, rounded to the grid.
    fn snap(&self, tk: f32) -> i64 {
        ((tk / self.grid_ticks as f32).round() as i64) * self.grid_ticks
    }
}

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    // Painter-only contents do not advance the layout. Claim the resized
    // space, including the empty state, so the dock keeps its chosen height.
    ui.take_available_space();
    let t = Tokens::current();
    let full = ui.max_rect();
    ui.painter().rect_filled(full, 0.0, t.panel_bg);
    let header = Rect::from_min_size(full.min, vec2(full.width(), 22.0));
    ui.painter().rect_filled(header, 0.0, t.panel_bg2);
    // A track that plays a kit gets the step grid, so the pane says which editor it is.
    let drum = target_clip(app).is_some_and(|cid| app.engine.session().find_clip(cid).is_some_and(|(track, _)| crate::daw::plays_kit(app, track)));
    ui.painter().text(
        pos2(header.min.x + 8.0, header.center().y),
        Align2::LEFT_CENTER,
        crate::localization::text(if drum { "DRUM EDITOR" } else { "MIDI EDITOR" }),
        bold(11.5),
        t.header_text,
    );
    let Some(cid) = target_clip(app) else {
        empty_state(app, ui, full, header);
        return;
    };
    let Some((track, clip)) = app.engine.session().find_clip(cid).map(|(t, c)| (t, c.clone())) else { return };
    let ClipContent::Midi { sequence } = &clip.content else { return };
    // A drum kit gets a step grid instead of a piano roll: one row per pad, a sixteenth per step.
    if drum {
        let len_ticks = {
            let s = app.engine.session();
            let sr = s.sample_rate;
            (s.tempo.samples_to_ticks(clip.end(), sr) - s.tempo.samples_to_ticks(clip.start, sr)).max(1)
        };
        crate::panels::drum_grid::show(app, ui, full, header, cid, track, len_ticks);
        return;
    }
    // A second, taller row holds the note tools, so the Pencil that adds notes stands out.
    let tools = Rect::from_min_size(pos2(full.min.x, header.max.y), vec2(full.width(), 32.0));
    ui.painter().rect_filled(tools, 0.0, t.panel_bg2);
    let track_color = app.engine.session().track(track).map_or([120, 120, 200], |t| t.color);
    ui.painter().text(
        pos2(header.min.x + 110.0, header.center().y),
        Align2::LEFT_CENTER,
        format!(
            "{} · {} notes · {} selected · Pencil: click the grid to add notes · drag: move · Delete: remove",
            clip.name,
            sequence.notes.len(),
            app.midi.selected.len()
        ),
        regular(11.0),
        t.text_dim,
    );
    let grid_ticks = grid_ticks_of(app);
    let s = app.engine.session_arc();
    let sr = s.sample_rate;
    let base_tick = s.tempo.samples_to_ticks(clip.start, sr);
    let len_ticks = (s.tempo.samples_to_ticks(clip.end(), sr) - base_tick).max(1);
    // Scale highlighting follows the key signature the clip starts in.
    let key = s.key_signatures.iter().rev().find(|(at, _)| s.tempo.samples_to_ticks(*at, sr) <= base_tick).map(|(_, k)| k.clone());
    let scale = key.as_deref().and_then(scale_pitches);
    midi_toolbar(app, ui, tools, cid, grid_ticks, key.clone());
    let roll = Rect::from_min_max(pos2(full.min.x + KEY_W, tools.max.y), pos2(full.max.x - 4.0, full.max.y - VEL_H - 4.0));
    let keys = Rect::from_min_max(pos2(full.min.x, roll.min.y), pos2(roll.min.x, roll.max.y));
    let vel = Rect::from_min_max(pos2(roll.min.x, roll.max.y + 4.0), pos2(roll.max.x, full.max.y - 2.0));
    // Vertical range: centre on the notes the first time.
    let rows = (roll.height() / ROW_H).floor() as i32;
    if app.midi.clip != Some(cid) {
        let hi = sequence.notes.iter().map(|n| i32::from(n.pitch)).max().unwrap_or(72);
        let lo = sequence.notes.iter().map(|n| i32::from(n.pitch)).min().unwrap_or(48);
        app.midi.scroll = (127 - (hi + lo) / 2 - rows / 2) as f32 * ROW_H;
        app.midi.switch_clip(cid);
    }
    if ui.rect_contains_pointer(roll) {
        app.midi.scroll -= ui.input(|i| i.smooth_scroll_delta.y);
    }
    app.midi.scroll = app.midi.scroll.clamp(0.0, (128.0 * ROW_H - roll.height()).max(0.0));
    let scroll = app.midi.scroll;
    let px_per_tick = roll.width() / len_ticks as f32;
    let g = Roll { sequence, roll, keys, vel, px_per_tick, len_ticks, scroll, grid_ticks, rows, scale };
    let painter = ui.painter().with_clip_rect(roll.union(keys));
    draw_roll_background(&painter, &g);
    // Notes.
    let base = egui::Color32::from_rgb(track_color[0], track_color[1], track_color[2]);
    draw_notes(app, &painter, &g, base);
    let roll_id = ui.scope_id().with(("roll", cid.0));
    note_pointer(app, ui, &g, cid, track, s.edit.tool == Tool::Pencil, roll_id);
    note_keys(app, ui, &g, cid, roll_id);
    velocity_lane(app, ui, &g, cid, base, full.min.x + 6.0);
}

/// The empty state: a clear button that adds a clip on the selected MIDI track, or a hint to pick one.
fn empty_state(app: &mut SoundApp, ui: &mut Ui, full: Rect, header: Rect) {
    let t = Tokens::current();
    let track = {
        let s = app.engine.session();
        s.tracks.iter().find(|t| t.kind.is_midi() && s.edit.selected_tracks.contains(&t.id)).map(|t| (t.id, t.name.clone()))
    };
    let body = Rect::from_min_max(pos2(full.min.x, header.max.y), full.max);
    let mut make = false;
    if let Some((id, name)) = &track {
        let title = crate::localized_format!("Add notes to {} in the MIDI Editor", name = name);
        ui.painter().text(pos2(full.center().x, full.center().y - 34.0), Align2::CENTER_CENTER, title, regular(13.5), t.text_dim);
        let button = Rect::from_center_size(full.center(), vec2(190.0, 38.0));
        let resp = ui.interact(button, ui.scope_id().with("new_clip"), Sense::click());
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, crate::localization::text("Add MIDI Clip")));
        let fill = if resp.hovered() { t.button_hi } else { t.button };
        ui.painter().rect_filled(button, 10.0, fill);
        ui.painter().rect_stroke(button, 10.0, Stroke::new(1.0, t.accent), StrokeKind::Inside);
        ui.painter().text(button.center(), Align2::CENTER_CENTER, crate::localization::text("Add MIDI Clip"), bold(13.5), t.text);
        if resp.clicked() {
            make = true;
        }
        let _ = id;
    } else {
        ui.painter().text(
            full.center(),
            Align2::CENTER_CENTER,
            crate::localization::text("Select a MIDI clip (or a MIDI track) to edit its notes."),
            regular(13.0),
            t.text_dim,
        );
    }
    // Clicking anywhere else in the empty editor adds a clip too, so the whole pane says yes.
    if !make
        && let Some((id, _)) = track
        && ui.interact(body, ui.scope_id().with("new_clip_body"), Sense::click()).clicked()
    {
        let sel = app.engine.session().edit.selection;
        if let Ok(v) = app.run("midi.new_clip", json!({"track": id.0, "start": sel.start, "end": sel.end}))
            && let Some(clip) = v["clip"].as_u64()
        {
            app.select_clips(vec![clip]);
        }
        return;
    }
    if make && let Some((id, _)) = track {
        let sel = app.engine.session().edit.selection;
        if let Ok(v) = app.run("midi.new_clip", json!({"track": id.0, "start": sel.start, "end": sel.end}))
            && let Some(clip) = v["clip"].as_u64()
        {
            app.select_clips(vec![clip]);
        }
    }
}

/// The grid step in ticks, from the Edit window's grid value.
fn grid_ticks_of(app: &SoundApp) -> i64 {
    match app.engine.session().edit.grid {
        soundcraft_time::GridValue::Note { value, dotted, triplet } => {
            let mut g = value.ticks();
            if dotted {
                g = g * 3 / 2;
            }
            if triplet {
                g = g * 2 / 3;
            }
            g.max(1)
        }
        _ => TICKS_PER_QUARTER / 4,
    }
}

/// The MIDI tools row: whole-clip note operations, humanize/ramp and the key scale highlighting follows.
fn midi_toolbar(app: &mut SoundApp, ui: &mut Ui, tools: Rect, cid: ClipId, grid_ticks: i64, key: Option<String>) {
    let mut tb = ui.new_child(
        egui::UiBuilder::new().max_rect(tools.shrink2(vec2(6.0, 2.0))).layout(egui::Layout::left_to_right(egui::Align::Center).with_main_wrap(true)),
    );
    tb.spacing_mut().item_spacing.x = 4.0;
    // `clips` applies to the whole clip through the Event operations; the note commands name it directly.
    let mut op: Option<(&str, serde_json::Value, bool)> = None;
    let selected = app.midi.selected.clone();
    // The Pencil is the button that adds notes: one click toggles between drawing and selecting.
    let pencil = app.engine.session().edit.tool == Tool::Pencil;
    let pencil_btn = egui::Button::new(egui::RichText::new(crate::localization::text("Pencil")).font(bold(11.5)).color(if pencil {
        egui::Color32::WHITE
    } else {
        tb.visuals().text_color()
    }))
    .selected(pencil)
    .min_size(vec2(0.0, 24.0));
    if tb.add(pencil_btn).on_hover_text(crate::localization::text("Draw notes: click the piano roll to add a note, drag to move it")).clicked() {
        let _ = app.run("edit.tool", json!({"tool": if pencil { "smart" } else { "pencil" }}));
    }
    tb.separator();
    if tb.small_button(crate::localization::text("Quantize")).on_hover_text(crate::localization::text("Quantize to the grid")).clicked() {
        op = Some(("event.quantize", json!({"grid": grid_ticks, "strength": 100}), true));
    }
    if tb.small_button(crate::localization::text("Legato")).clicked() {
        op = Some(("event.change_duration", json!({"legato": 0}), true));
    }
    if tb.small_button(crate::localization::text("Vel −10")).clicked() {
        op = Some(("event.change_velocity", json!({"add": -10}), true));
    }
    if tb.small_button(crate::localization::text("Vel +10")).clicked() {
        op = Some(("event.change_velocity", json!({"add": 10}), true));
    }
    if tb
        .small_button(crate::localization::text("Ramp"))
        .on_hover_text(crate::localization::text("Ramp the selected notes' velocity from the first to the last"))
        .clicked()
    {
        op = Some(("midi.velocity_ramp", json!({"clip": cid.0, "indices": selected}), false));
    }
    if tb
        .small_button(crate::localization::text("Humanize"))
        .on_hover_text(crate::localization::text("Nudge the selected notes' timing and velocity"))
        .clicked()
    {
        // A fresh seed each press, so pressing again varies the performance.
        let seed = (tb.input(|i| i.time) * 1000.0) as u64;
        op = Some(("midi.humanize", json!({"clip": cid.0, "indices": selected, "seed": seed}), false));
    }
    let label = match &key {
        Some(k) => crate::localized_format!("Key: {key}", key = k),
        None => crate::localization::text("Key: none").into(),
    };
    let mut chosen: Option<String> = None;
    tb.menu_button(label, |ui| {
        for (mode, name) in [("major", "Major"), ("minor", "Minor")] {
            ui.menu_button(crate::localization::text(name), |ui| {
                for root in ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"] {
                    if ui.button(root).clicked() {
                        chosen = Some(format!("{root} {mode}"));
                    }
                }
            });
        }
    })
    .response
    .on_hover_text(crate::localization::text("Highlight the rows in the session's key"));
    if let Some((id, mut p, clips)) = op {
        if clips {
            p["clips"] = json!([cid.0]);
        }
        let _ = app.run(id, p);
    }
    if let Some(k) = chosen {
        let at = app.engine.session().find_clip(cid).map(|(_, c)| c.start).unwrap_or(0);
        let _ = app.run("event.add_key_change", json!({"key": k, "at": at}));
    }
}

/// Background rows, piano keys and the grid.
fn draw_roll_background(painter: &egui::Painter, g: &Roll<'_>) {
    let Roll { roll, keys, px_per_tick, len_ticks, grid_ticks, rows, .. } = *g;
    // Background rows and keys.
    let top = g.pitch_at(roll.min.y);
    for r in 0..=rows + 1 {
        let pitch = top - r;
        let y = g.y_of(pitch);
        let row = Rect::from_min_size(pos2(roll.min.x, y), vec2(roll.width(), ROW_H));
        // Rows in the session's key are tinted over the black/white pattern, so the scale reads at a
        // glance while the octave pattern still does.
        let in_key = g.scale.is_some_and(|s| s[pitch.rem_euclid(12) as usize]);
        painter.rect_filled(row, 0.0, if is_black(pitch) { Color32::from_rgb(30, 30, 32) } else { Color32::from_rgb(40, 40, 42) });
        if in_key {
            painter.rect_filled(row, 0.0, Color32::from_rgba_unmultiplied(96, 158, 255, 22));
        }
        let key = Rect::from_min_size(pos2(keys.min.x, y), vec2(KEY_W - 2.0, ROW_H - 1.0));
        painter.rect_filled(key, 1.0, if is_black(pitch) { Color32::from_rgb(20, 20, 20) } else { Color32::from_rgb(225, 225, 225) });
        if in_key {
            let strip = Rect::from_min_max(pos2(key.max.x - 3.0, y + 1.0), pos2(key.max.x, y + ROW_H - 1.0));
            painter.rect_filled(strip, 0.0, Color32::from_rgb(120, 170, 255));
        }
        if pitch.rem_euclid(12) == 0 && (0..=127).contains(&pitch) {
            painter.text(
                pos2(key.max.x - 3.0, key.center().y),
                Align2::RIGHT_CENTER,
                soundcraft_midi::note_name(pitch as u8),
                regular(8.0),
                Color32::from_rgb(40, 40, 40),
            );
            painter.line_segment([pos2(roll.min.x, y + ROW_H), pos2(roll.max.x, y + ROW_H)], Stroke::new(1.0, Color32::from_rgb(64, 64, 68)));
        }
    }
    // Grid.
    let step = grid_stride(grid_ticks, px_per_tick);
    let mut tick = 0;
    while tick <= len_ticks {
        let bar = tick % (TICKS_PER_QUARTER * 4) == 0;
        let x = g.x_of(tick);
        painter.line_segment(
            [pos2(x, roll.min.y), pos2(x, roll.max.y)],
            Stroke::new(1.0, if bar { Color32::from_rgb(80, 80, 86) } else { Color32::from_rgb(50, 50, 54) }),
        );
        tick = tick.saturating_add(step);
    }
}

/// The pitch classes of the scale a key signature names, for example `"C major"` or `"A minor"`.
/// Sharps and flats are both understood; anything but major or minor has no highlighting.
pub fn scale_pitches(key: &str) -> Option<[bool; 12]> {
    let lower = key.trim().to_ascii_lowercase();
    let minor = lower.contains("minor");
    if !minor && !lower.contains("major") {
        return None;
    }
    let root = key.split_whitespace().next()?;
    let mut chars = root.chars();
    let base = match chars.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let mut pc: i32 = base;
    for c in chars {
        match c {
            '#' | '\u{266f}' => pc += 1,
            'b' | '\u{266d}' => pc -= 1,
            _ => return None,
        }
    }
    let pc = pc.rem_euclid(12);
    let steps: [i32; 7] = if minor { [0, 2, 3, 5, 7, 8, 10] } else { [0, 2, 4, 5, 7, 9, 11] };
    let mut out = [false; 12];
    for s in steps {
        out[((pc + s).rem_euclid(12)) as usize] = true;
    }
    Some(out)
}

/// Closest lines the grid draws, in points.
const MIN_GRID_PX: f32 = 4.0;

/// Ticks between grid lines: the grid when its lines are more than [`MIN_GRID_PX`] apart, else
/// as few common multiples of the grid and a bar as keep that spacing (so every line is a snap
/// position and falls on a bar). The lines drawn are then bounded by the roll's width, however long
/// the clip, instead of by its length.
fn grid_stride(grid_ticks: i64, px_per_tick: f32) -> i64 {
    let bar_ticks = TICKS_PER_QUARTER * 4;
    if grid_ticks as f32 * px_per_tick > MIN_GRID_PX {
        return grid_ticks.max(1);
    }
    let grid = grid_ticks.max(1);
    let (mut a, mut b) = (grid, bar_ticks);
    while b != 0 {
        (a, b) = (b, a % b);
    }
    let common = (grid / a).saturating_mul(bar_ticks);
    // `as` saturates a huge or NaN quotient; a zero `px_per_tick` gives one common multiple.
    let n = (MIN_GRID_PX / (common as f32 * px_per_tick)).ceil().max(1.0) as i64;
    common.saturating_mul(n)
}

/// The notes, with a drag in progress applied.
fn draw_notes(app: &SoundApp, painter: &egui::Painter, g: &Roll<'_>, base: Color32) {
    let Roll { sequence, grid_ticks, .. } = *g;
    // Notes.
    let drag = app.midi.drag.clone();
    for (i, n) in sequence.notes.iter().enumerate() {
        let (mut st, mut ln, mut p) = (n.start, n.length, i32::from(n.pitch));
        if let Some(d) = &drag
            && (d.index == i || (!d.resize && app.midi.selected.contains(&i) && app.midi.selected.contains(&d.index)))
        {
            if d.resize {
                if d.index == i {
                    ln = (ln + d.dx_ticks).max(grid_ticks.min(ln).max(1));
                }
            } else {
                st = (st + d.dx_ticks).max(0);
                p = (p + d.dy_semi as i32).clamp(0, 127);
            }
        }
        let r = Rect::from_min_max(pos2(g.x_of(st), g.y_of(p) + 1.0), pos2(g.x_of(st + ln).max(g.x_of(st) + 7.0), g.y_of(p) + ROW_H - 1.0));
        let sel = app.midi.selected.contains(&i);
        let k = 0.45 + 0.55 * f32::from(n.velocity) / 127.0;
        let fill = if sel {
            Color32::WHITE
        } else {
            Color32::from_rgb((f32::from(base.r()) * k) as u8, (f32::from(base.g()) * k) as u8, (f32::from(base.b()) * k) as u8)
        };
        painter.rect(r, 2.0, fill, Stroke::new(1.0, Color32::BLACK), StrokeKind::Inside);
    }
}

/// Pointer interaction on the roll: note and band selection, drags and clicks.
fn note_pointer(app: &mut SoundApp, ui: &mut Ui, g: &Roll<'_>, cid: ClipId, track: soundcraft_model::TrackId, pencil: bool, roll_id: egui::Id) {
    let Roll { sequence, roll, px_per_tick, grid_ticks, .. } = *g;
    // Interaction.
    let resp = ui.interact(roll, roll_id, Sense::click_and_drag());
    // Take keyboard focus when the roll is used, so the arrows keep moving notes afterwards even
    // with the pointer off the pane — the way a piano roll is expected to behave.
    if resp.clicked() || resp.drag_started() || resp.gained_focus() {
        resp.request_focus();
    }
    // Show what a press would do: stretch on a note edge, move on its body, draw with the Pencil.
    if let Some(hover) = resp.hover_pos() {
        match g.hit(hover) {
            Some((_, true)) => ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal),
            Some((_, false)) => ui.ctx().set_cursor_icon(egui::CursorIcon::Grab),
            None if pencil => ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair),
            None => {}
        }
    }
    if resp.drag_started()
        && let Some(p) = resp.interact_pointer_pos()
    {
        if let Some((i, edge)) = g.hit(p) {
            if !app.midi.selected.contains(&i) {
                app.midi.selected = vec![i];
            }
            app.midi.drag = Some(NoteDrag { index: i, resize: edge, start: p, dx_ticks: 0, dy_semi: 0 });
        } else {
            app.midi.band = Some(p);
        }
    }
    // Rubber-band selection on empty space.
    if let (Some(a), Some(b)) = (app.midi.band, ui.ctx().pointer_latest_pos()) {
        let band = Rect::from_two_pos(a, b);
        ui.painter().rect(
            band,
            0.0,
            Color32::from_rgba_unmultiplied(120, 170, 255, 40),
            Stroke::new(1.0, Color32::from_rgb(120, 170, 255)),
            StrokeKind::Inside,
        );
        if resp.drag_stopped() {
            app.midi.selected = sequence
                .notes
                .iter()
                .enumerate()
                .filter(|(_, n)| {
                    let r = Rect::from_min_max(
                        pos2(g.x_of(n.start), g.y_of(i32::from(n.pitch))),
                        pos2(g.x_of(n.start + n.length), g.y_of(i32::from(n.pitch)) + ROW_H),
                    );
                    r.intersects(band)
                })
                .map(|(i, _)| i)
                .collect();
            app.midi.band = None;
        }
    }
    if resp.dragged()
        && let (Some(d), Some(p)) = (&mut app.midi.drag, resp.interact_pointer_pos())
    {
        d.dx_ticks = g.snap((p.x - d.start.x) / px_per_tick);
        d.dy_semi = -((p.y - d.start.y) / ROW_H).round() as i64;
    }
    if resp.drag_stopped()
        && let Some(d) = app.midi.drag.take()
    {
        if d.resize {
            if let Some(n) = sequence.notes.get(d.index) {
                let _ = app.run("midi.note_edit", json!({"clip": cid.0, "index": d.index, "length_ticks": (n.length + d.dx_ticks).max(1)}));
            }
        } else if d.dx_ticks != 0 || d.dy_semi != 0 {
            let _ = app.run("midi.notes_move", json!({"clip": cid.0, "indices": app.midi.selected, "ticks": d.dx_ticks, "semitones": d.dy_semi}));
            app.midi.selected.clear();
        }
    }
    if resp.clicked()
        && let Some(p) = resp.interact_pointer_pos()
    {
        match g.hit(p) {
            Some((i, _)) => {
                if ui.input(|x| x.modifiers.shift) {
                    if !app.midi.selected.contains(&i) {
                        app.midi.selected.push(i);
                    }
                } else {
                    app.midi.selected = vec![i];
                }
                // Hear the note through the track's instrument, so notes can be placed by ear.
                if let Some(n) = sequence.notes.get(i) {
                    crate::panels::drum_grid::audition(app, track, n.pitch, n.velocity);
                }
            }
            None if pencil => {
                let pitch = g.pitch_at(p.y).clamp(0, 127);
                // The nearest grid line to the click, as note moves snap; the left edge of the
                // grid cell would put the note up to half a step away from the cursor.
                let start = g.snap(p.x - roll.min.x);
                let added = app.run(
                    "midi.note_add",
                    json!({"clip": cid.0, "pitch": pitch, "start_ticks": start.max(0), "length_ticks": grid_ticks, "velocity": 100}),
                );
                if added.is_ok() {
                    crate::panels::drum_grid::audition(app, track, pitch as u8, 100);
                }
                app.midi.selected.clear();
            }
            None => app.midi.selected.clear(),
        }
    }
}

/// Keyboard: select all, move and delete notes.
fn note_keys(app: &mut SoundApp, ui: &mut Ui, g: &Roll<'_>, cid: ClipId, roll_id: egui::Id) {
    let Roll { sequence, roll, grid_ticks, .. } = *g;
    // Keyboard: Cmd+A select all; arrows transpose (Shift = octave) and move by the grid. The roll
    // keeps the keys once it has been clicked, and hovering it also counts.
    // The roll owns the keyboard once it has been clicked: a text field elsewhere must not stop it,
    // and the pointer may have moved off the pane. Without focus it takes keys only while hovered
    // and nothing else wants them.
    let focused = ui.memory(|m| m.has_focus(roll_id));
    let active = focused || (!ui.ctx().egui_wants_keyboard_input() && (ui.rect_contains_pointer(roll) || !app.midi.selected.is_empty()));
    if active {
        let (all, up, down, left, right, shift, copy, cut, paste) = ui.input(|i| {
            let arrows = !i.modifiers.alt && !i.modifiers.command && !i.modifiers.ctrl;
            let cmd = i.modifiers.command && !i.modifiers.alt && !i.modifiers.shift;
            (
                cmd && i.key_pressed(egui::Key::A),
                arrows && i.key_pressed(egui::Key::ArrowUp),
                arrows && i.key_pressed(egui::Key::ArrowDown),
                arrows && i.key_pressed(egui::Key::ArrowLeft),
                arrows && i.key_pressed(egui::Key::ArrowRight),
                i.modifiers.shift,
                cmd && i.key_pressed(egui::Key::C),
                cmd && i.key_pressed(egui::Key::X),
                cmd && i.key_pressed(egui::Key::V),
            )
        });
        if all {
            app.midi.selected = (0..sequence.notes.len()).collect();
        }
        // Note clipboard: the roll takes Copy/Cut/Paste for its notes whenever it owns the keys
        // (it is hovered or focused, or notes are selected).
        if (copy || cut) && !app.midi.selected.is_empty() {
            let mut notes: Vec<soundcraft_midi::Note> =
                sequence.notes.iter().enumerate().filter(|(i, _)| app.midi.selected.contains(i)).map(|(_, n)| *n).collect();
            if let Some(first) = notes.iter().map(|n| n.start).min() {
                for n in &mut notes {
                    n.start -= first;
                }
            }
            app.midi.note_clipboard = notes;
            if cut {
                let _ = app.run("midi.note_delete", json!({"clip": cid.0, "indices": app.midi.selected}));
                app.midi.selected.clear();
            }
        } else if paste && !app.midi.note_clipboard.is_empty() {
            let (clip_start, at) = {
                let s = app.engine.session();
                (s.find_clip(cid).map_or(0, |(_, c)| c.start), s.edit.selection.start)
            };
            let s = app.engine.session();
            let rel = s.tempo.samples_to_ticks(at.max(clip_start), s.sample_rate) - s.tempo.samples_to_ticks(clip_start, s.sample_rate);
            let paste_at = (rel / grid_ticks).max(0) * grid_ticks;
            let notes = app.midi.note_clipboard.clone();
            let mut selected = Vec::new();
            for n in notes {
                let added = app.run(
                    "midi.note_add",
                    json!({"clip": cid.0, "pitch": n.pitch, "start_ticks": paste_at + n.start, "length_ticks": n.length, "velocity": n.velocity, "channel": n.channel}),
                );
                if let Ok(v) = added
                    && let Some(i) = v["index"].as_u64()
                {
                    selected.push(i as usize);
                }
            }
            if !selected.is_empty() {
                app.midi.selected = selected;
            }
        }
        // Shift+Left/Right stretches the selected notes, so note length needs no mouse at all.
        let stretch = if shift && right {
            grid_ticks
        } else if shift && left {
            -grid_ticks
        } else {
            0
        };
        if stretch != 0 && !app.midi.selected.is_empty() {
            let _ = app.run("midi.notes_stretch", json!({"clip": cid.0, "indices": app.midi.selected, "ticks": stretch}));
        }
        let semi = if up {
            1
        } else if down {
            -1
        } else {
            0
        } * if shift { 12 } else { 1 };
        let ticks = if right && !shift {
            grid_ticks
        } else if left && !shift {
            -grid_ticks
        } else {
            0
        };
        if (semi != 0 || ticks != 0) && !app.midi.selected.is_empty() {
            let moved = app.run("midi.notes_move", json!({"clip": cid.0, "indices": app.midi.selected, "ticks": ticks, "semitones": semi}));
            // The engine re-sorts the notes: follow the moved ones to their new indices, so the
            // selection never points at other notes and the arrows can keep nudging it.
            app.midi.selected = moved.ok().and_then(|v| serde_json::from_value(v["indices"].clone()).ok()).unwrap_or_default();
        }
    }
    if !app.midi.selected.is_empty() && active && ui.input(|i| i.key_pressed(egui::Key::Delete) || i.key_pressed(egui::Key::Backspace)) {
        let _ = app.run("midi.note_delete", json!({"clip": cid.0, "indices": app.midi.selected}));
        app.midi.selected.clear();
    }
}

/// The lane under the roll: note velocities, or a MIDI controller drawn as a curve.
fn velocity_lane(app: &mut SoundApp, ui: &mut Ui, g: &Roll<'_>, cid: ClipId, base: Color32, label_x: f32) {
    let Roll { sequence, vel, .. } = *g;
    ui.painter().rect_filled(vel, 0.0, Color32::from_rgb(28, 28, 30));
    // Lane picker in the key gutter: velocities, or one of the controllers a synth reads.
    let gutter = Rect::from_min_max(pos2(label_x, vel.min.y), pos2(vel.min.x - 2.0, vel.max.y));
    let mut gu = ui.new_child(egui::UiBuilder::new().max_rect(gutter).layout(egui::Layout::top_down(egui::Align::Min)));
    gu.add_space(2.0);
    gu.spacing_mut().button_padding.x = 2.0;
    gu.menu_button(lane_short(app.midi.lane), |ui| {
        ui.selectable_value(&mut app.midi.lane, None, crate::localization::text("Velocity"));
        ui.selectable_value(&mut app.midi.lane, Some(1), crate::localization::text("Mod (CC 1)"));
        ui.selectable_value(&mut app.midi.lane, Some(11), crate::localization::text("Expression (CC 11)"));
        ui.selectable_value(&mut app.midi.lane, Some(64), crate::localization::text("Sustain (CC 64)"));
        ui.selectable_value(&mut app.midi.lane, Some(7), crate::localization::text("Volume (CC 7)"));
    });
    let vresp = ui.interact(vel, ui.scope_id().with(("vel", cid.0)), Sense::click_and_drag());
    let Some(cc) = app.midi.lane else {
        for (i, n) in sequence.notes.iter().enumerate() {
            let x = g.x_of(n.start);
            let h = (vel.height() - 4.0) * f32::from(n.velocity) / 127.0;
            let col = if app.midi.selected.contains(&i) { Color32::WHITE } else { base };
            ui.painter().line_segment([pos2(x + 1.0, vel.max.y - 2.0), pos2(x + 1.0, vel.max.y - 2.0 - h)], Stroke::new(3.0, col));
            ui.painter().circle_filled(pos2(x + 1.0, vel.max.y - 2.0 - h), 2.5, col);
        }
        if (vresp.clicked() || vresp.dragged())
            && let Some(p) = vresp.interact_pointer_pos()
            && let Some((i, n)) = sequence.notes.iter().enumerate().min_by_key(|(_, n)| ((g.x_of(n.start) - p.x).abs() * 10.0) as i64)
            && (g.x_of(n.start) - p.x).abs() < 8.0
        {
            let v = (((vel.max.y - 2.0 - p.y) / (vel.height() - 4.0)) * 127.0).round().clamp(1.0, 127.0) as i64;
            let _ = app.execute_merged("midi.note_edit", &json!({"clip": cid.0, "index": i, "velocity": v}), &format!("vel:{}", cid.0));
        }
        return;
    };
    controller_lane(app, ui, g, cid, cc, &vresp, base);
}

/// A MIDI controller lane: existing points joined as a step curve, drawn and erased with the pointer.
fn controller_lane(app: &mut SoundApp, ui: &mut Ui, g: &Roll<'_>, cid: ClipId, cc: u8, resp: &egui::Response, base: Color32) {
    let Roll { sequence, vel, .. } = *g;
    let y_of = |v: i32| vel.max.y - 2.0 - (vel.height() - 4.0) * (v.clamp(0, 127) as f32 / 127.0);
    let kind = soundcraft_midi::CtrlKind::Cc(cc);
    let events: Vec<soundcraft_midi::CtrlEvent> = sequence.ctrls.iter().copied().filter(|c| c.kind == kind).collect();
    let mut prev: Option<egui::Pos2> = None;
    for e in &events {
        let p = pos2(g.x_of(e.tick) + 1.0, y_of(e.value));
        if let Some(q) = prev {
            // Hold the last value until the next point, the way a controller behaves.
            ui.painter().line_segment([q, pos2(p.x, q.y)], Stroke::new(1.5, base));
            ui.painter().line_segment([pos2(p.x, q.y), p], Stroke::new(1.5, base));
        }
        ui.painter().circle_filled(p, 2.5, base);
        prev = Some(p);
    }
    if (resp.clicked() || resp.dragged())
        && let Some(p) = resp.interact_pointer_pos()
        && vel.contains(p)
    {
        let value = (((vel.max.y - 2.0 - p.y) / (vel.height() - 4.0)) * 127.0).round().clamp(0.0, 127.0) as i64;
        let tick = g.snap((p.x - vel.min.x) / g.px_per_tick).max(0);
        let _ = app.execute_merged("midi.cc_set", &json!({"clip": cid.0, "cc": cc, "tick": tick, "value": value}), &format!("cc:{}:{}", cid.0, cc));
    }
    if resp.secondary_clicked()
        && let Some(p) = resp.interact_pointer_pos()
        && let Some(e) = events.iter().min_by_key(|e| ((g.x_of(e.tick) + 1.0 - p.x).abs() * 10.0) as i64)
        && (g.x_of(e.tick) + 1.0 - p.x).abs() < 8.0
    {
        let _ = app.run("midi.cc_delete", json!({"clip": cid.0, "cc": cc, "tick": e.tick}));
    }
}

/// The lane picker's short label, which has to fit the key gutter.
fn lane_short(lane: Option<u8>) -> String {
    match lane {
        None => crate::localization::text("Vel").into(),
        Some(1) => crate::localization::text("Mod").into(),
        Some(11) => crate::localization::text("Expr").into(),
        Some(64) => crate::localization::text("Sust").into(),
        Some(7) => crate::localization::text("Vol").into(),
        Some(n) => format!("CC {n}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grid_lines_are_bounded_by_the_roll_width_not_the_clip_length() {
        let sixteenth = TICKS_PER_QUARTER / 4;
        // A 1000 pt roll showing a 4-bar clip: every sixteenth is 16 pt apart and drawn.
        assert_eq!(grid_stride(sixteenth, 1000.0 / (16.0 * TICKS_PER_QUARTER as f32)), sixteenth);
        // The same roll over a clip a billion ticks long: at most a line every 4 pt.
        let (len, px_per_tick) = (1_000_000_000i64, 1000.0 / 1_000_000_000.0f32);
        let step = grid_stride(sixteenth, px_per_tick);
        assert_eq!(step % (TICKS_PER_QUARTER * 4), 0, "lines fall on bars");
        assert!((len / step) <= 251, "{} lines", len / step);
        // a dotted quarter grid (1440 ticks): every line is also a grid position
        let dotted = TICKS_PER_QUARTER * 3 / 2;
        let step = grid_stride(dotted, px_per_tick);
        assert_eq!((step % dotted, step % (TICKS_PER_QUARTER * 4)), (0, 0), "lines are snap positions on bars: {step}");
        assert!((len / step) <= 251, "{} lines", len / step);
        assert!(grid_stride(0, 0.0) >= TICKS_PER_QUARTER * 4, "a zero grid or width still advances");
    }

    #[test]
    fn switching_clip_drops_selection_and_gestures() {
        let mut st = MidiEditorState { selected: vec![0, 2], clip: Some(ClipId(1)), band: Some(pos2(1.0, 2.0)), ..Default::default() };
        st.switch_clip(ClipId(1));
        assert_eq!(st.selected, vec![0, 2]);
        st.switch_clip(ClipId(2));
        assert!(st.selected.is_empty());
        assert!(st.drag.is_none() && st.band.is_none());
        assert_eq!(st.clip, Some(ClipId(2)));
        assert_eq!(st.lane, None, "the lane picker survives a clip change");
    }

    #[test]
    fn a_key_signature_gives_the_rows_to_highlight() {
        let c_major = scale_pitches("C major").unwrap();
        let in_scale: Vec<usize> = (0..12).filter(|p| c_major[*p]).collect();
        assert_eq!(in_scale, [0, 2, 4, 5, 7, 9, 11]);
        let a_minor = scale_pitches("A minor").unwrap();
        let in_scale: Vec<usize> = (0..12).filter(|p| a_minor[*p]).collect();
        assert_eq!(in_scale, [0, 2, 4, 5, 7, 9, 11], "A minor has the notes of C major");
        // Flats name the same rows as their sharps, and the root moves the whole scale.
        assert_eq!(scale_pitches("Bb major"), scale_pitches("A# major"));
        assert!(scale_pitches("F# major").unwrap()[6]);
        assert!(!scale_pitches("F# major").unwrap()[7]);
        assert!(scale_pitches("D minor").unwrap()[5], "F natural in D minor");
        assert_eq!(scale_pitches("no key"), None);
        assert_eq!(scale_pitches("H major"), None);
    }
}
