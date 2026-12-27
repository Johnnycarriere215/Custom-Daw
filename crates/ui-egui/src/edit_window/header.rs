use super::layout::STRIP_W;
use super::tracks::{click_track, folder_depth, height_targets, in_edit_window, track_context_menu, view_label, view_menu};
use super::{
    Align2, AutoParam, Color32, Gesture, Pos2, Rect, Sense, Shape, SoundApp, Stroke, StrokeKind, Tokens, Track, TrackHeight, TrackId, TrackKind, Ui,
    bold, groove, json, level_pos, meter_pos, pos2, raised_key, regular, rgb, shade, vec2,
};

/// Name plate and playlist menu geometry, shared with tests so they do not hard-code pixels.
pub(super) const NAME_X: f32 = 20.0;
pub(super) const NAME_W: f32 = 124.0;
pub(super) const NAME_TEXT_INSET: f32 = 3.0;
pub(super) const PLAYLIST_X: f32 = 147.0;

/// Freeze key in a track header (the detail row under R, I, S, M).
pub fn freeze_rect(head: Rect) -> Rect {
    Rect::from_min_size(pos2(head.min.x + 29.0, head.min.y + 39.0), vec2(13.0, 17.0))
}

/// Voice selector beside the freeze key.
pub fn voice_rect(head: Rect) -> Rect {
    Rect::from_min_size(pos2(head.min.x + 44.0, head.min.y + 39.0), vec2(26.0, 17.0))
}

/// Automation-lane toggle at the bottom-left of a track header.
pub fn auto_lane_rect(head: Rect) -> Rect {
    Rect::from_min_size(pos2(head.min.x + 3.0, head.min.y + head.height() - 12.0), vec2(9.0, 9.0))
}

/// Draw one track header: resize edge, selection and context menu, folder/options control, automation-lane toggle,
/// name and the remaining track controls.
pub(super) fn track_header(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect, selected: bool, head_bg: Color32) {
    let id = track.id;
    // Click on header background selects the track.
    let bg = ui.interact(head, ui.scope_id().with(("hdr", id.0)), Sense::click());
    if bg.clicked() {
        click_track(app, id, ui.input(|i| i.modifiers), in_edit_window);
    }
    bg.context_menu(|ui| track_context_menu(app, ui, id));
    color_strip(app, ui, id, head);
    resize_edge(app, ui, track, head);
    strip_buttons(app, ui, track, head);
    name_plate(app, ui, track, head, selected);
    // A band of the track's own colour across the top, the way every friendly DAW marks a lane.
    if head.height() >= 37.0 {
        ui.painter().rect_filled(Rect::from_min_size(head.min, vec2(head.width(), 3.0)), 0.0, rgb(track.color));
    }
    channel_row(app, ui, track, head);
    playlist_menu(app, ui, track, head, head_bg);
    toggle_keys(app, ui, track, head);
    fx_key(app, ui, track, head);
    // The detail row of a tall header, then the compact bottom row of selectors.
    field_row(app, ui, track, head, head_bg);
    voice_row(app, ui, track, head);
    view_selector(app, ui, track, head);
    let md = app.meters.get(&id).copied().unwrap_or_default();
    header_meter(ui, Rect::from_min_max(pos2(head.max.x - 8.0, head.min.y + 1.0), pos2(head.max.x, head.max.y - 1.5)), &md, track.channels() >= 2);
}

/// The colour strip: a click selects the track as the header does, a double click opens the Color
/// Palette for the selected tracks. A plain click on a track that is already selected keeps the
/// selection, so double-clicking one of several selected tracks colours them all. Registered after
/// the header background, so it sits on top of it, and before the strip's own buttons and the
/// resize edge, which stay on top of it.
fn color_strip(app: &mut SoundApp, ui: &mut Ui, id: TrackId, head: Rect) {
    let strip = Rect::from_min_size(head.min, vec2(STRIP_W, head.height()));
    let resp = ui.interact(strip, ui.scope_id().with(("color_strip", id.0)), Sense::click());
    let mods = ui.input(|i| i.modifiers);
    let selected = app.engine.session().edit.selected_tracks.contains(&id);
    if resp.double_clicked() {
        // A Cmd click toggles, so a Cmd double click's first click deselected the track: add it back.
        if !selected {
            click_track(app, id, mods, in_edit_window);
        }
        app.ui.show_color_palette = true;
    } else if resp.clicked() && !(selected && mods.is_none()) {
        click_track(app, id, mods, in_edit_window);
    }
    resp.context_menu(|ui| track_context_menu(app, ui, id));
}

/// Drag the bottom edge of the header to resize the track (snaps to the height presets).
fn resize_edge(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    let id = track.id;
    let edge = Rect::from_min_max(pos2(head.min.x, head.max.y - 4.0), pos2(head.max.x, head.max.y + 2.0));
    let eresp = ui.interact(edge, ui.scope_id().with(("hedge", id.0)), Sense::drag());
    if eresp.hovered() || eresp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeVertical);
    }
    if eresp.drag_started() {
        ui.data_mut(|d| d.insert_temp(eresp.id, track.height));
    }
    if eresp.dragged()
        && let Some(p) = ui.ctx().pointer_latest_pos()
        && let Some(origin) = ui.input(|i| i.pointer.press_origin()).filter(|o| o.y != p.y)
    {
        let start = ui.data(|d| d.get_temp::<TrackHeight>(eresp.id)).unwrap_or(track.height);
        let want = start.points() + p.y - origin.y;
        let m = ui.input(|i| i.modifiers);
        let best = if m.command {
            TrackHeight::from_points(want)
        } else {
            TrackHeight::ALL.into_iter().min_by_key(|h| ((h.points() - want).abs() * 10.0) as i64).unwrap_or(start)
        };
        let s = app.engine.session();
        let tracks = height_targets(s, m, &[id]);
        if tracks.iter().any(|t| s.track(TrackId(*t)).is_some_and(|tr| tr.height != best)) {
            let _ = app.execute_merged("track.height", &json!({"tracks": tracks, "height": best.points()}), &format!("track_height:{}", id.0));
            ui.ctx().request_repaint();
        }
    }
}

/// The strip's round options/folder button and the automation-lane toggle.
fn strip_buttons(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    let id = track.id;
    let h = head.height();
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(head.min.x + x, head.min.y + y), vec2(w, h));
    let t = Tokens::current();
    // A quiet tint of the track's colour, not a block of it: the strip beside the header and the
    // track's clips carry the identity.
    let strip = t.panel_bg2.lerp_to_gamma(rgb(track.color), 0.45);
    let ink = t.text;
    let round = at(9.0, 2.0, 9.0, 9.0);
    let rresp = ui.interact(round, ui.scope_id().with(("options", id.0)), Sense::click());
    ui.painter().circle_filled(round.center(), 4.5, if rresp.hovered() { strip.lerp_to_gamma(t.text, 0.25) } else { strip });
    arrow(ui.painter(), round.center(), !track.is_folder() || track.folder_open, ink);
    if track.is_folder() {
        if rresp.on_hover_text(crate::localization::text(if track.folder_open { "Close folder" } else { "Open folder" })).clicked() {
            let _ = app.run("track.folder_toggle", json!({"track": id.0}));
        }
    } else {
        egui::Popup::menu(&rresp.on_hover_text(crate::localization::text("Track options"))).show(|ui| track_context_menu(app, ui, id));
    }
    if h >= 40.0 && track.kind.has_playlist() {
        let ar = auto_lane_rect(head);
        let aresp = ui.interact(ar, ui.scope_id().with(("auto_lane", id.0)), Sense::click());
        let showing = AutoParam::parse(&track.view).is_some();
        let fill = if aresp.hovered() || showing { strip.lerp_to_gamma(t.text, 0.2) } else { strip };
        ui.painter().rect_filled(ar, 1.5, fill);
        let (a, b) = (ar.min + vec2(2.5, 2.5), ar.max - vec2(2.5, 2.5));
        ui.painter().line_segment([a, b], Stroke::new(1.0, ink));
        ui.painter().circle_filled(a, 1.3, ink);
        ui.painter().circle_filled(b, 1.3, ink);
        if aresp.on_hover_text(crate::localization::text(if showing { "Hide automation" } else { "Show volume automation" })).clicked() {
            let view = if !showing {
                "volume"
            } else if track.kind.is_midi() {
                "notes"
            } else {
                "waveform"
            };
            let _ = app.run("track.view", json!({"track": id.0, "view": view}));
        }
    }
}

/// The track name, highlighted when selected, with click, rename and drag-to-reorder.
fn name_plate(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect, selected: bool) {
    let t = Tokens::current();
    let id = track.id;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(head.min.x + x, head.min.y + y), vec2(w, h));
    let indent = folder_depth(app.engine.session(), track) as f32 * 8.0;
    let name_r = at(NAME_X + indent, 1.0, NAME_W - indent, 16.0);
    // Dark: the selected header is already tinted, so the name needs no plate; light keeps one.
    if selected && crate::theme::is_light() {
        ui.painter().rect_filled(name_r, 3.0, t.name_field_sel);
    }
    let shown_name = if app.engine.session().edit.flag("edit_view.track_number") {
        let n = app.engine.session().track_index(id).map_or(0, |i| i + 1);
        format!("{n}  {}", track.name)
    } else {
        track.name.clone()
    };
    let name_color = if selected && crate::theme::is_light() { t.text_dark } else { t.text };
    let font = bold(12.0);
    let galley = ui.painter().layout_no_wrap(shown_name.clone(), font.clone(), name_color);
    let overflows = galley.size().x > name_r.width() - 4.0;
    // Logic sets the track name at the left of its header, right after the type icon.
    let (text_pos, align) = (pos2(name_r.min.x + NAME_TEXT_INSET, name_r.center().y), Align2::LEFT_CENTER);
    ui.painter().with_clip_rect(name_r).text(text_pos, align, &shown_name, font, name_color);
    let mut nresp = ui.interact(name_r, ui.scope_id().with(("name", id.0)), Sense::click_and_drag());
    if overflows {
        nresp = nresp.on_hover_ui(|ui| {
            ui.label(&shown_name);
        });
    }
    if nresp.double_clicked() {
        app.dialogs.open_rename_track(id, &track.name);
    } else if nresp.clicked() {
        click_track(app, id, ui.input(|i| i.modifiers), in_edit_window);
    }
    nresp.context_menu(|ui| track_context_menu(app, ui, id));
    // Drag the name plate to reorder tracks.
    if nresp.dragged()
        && let Some(p) = ui.ctx().pointer_latest_pos()
    {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        let line_y = app
            .edit_layout
            .rows
            .iter()
            .map(|(_, r)| r[1])
            .chain(app.edit_layout.rows.last().map(|(_, r)| r[3]))
            .min_by_key(|y| ((y - p.y).abs() * 10.0) as i64)
            .unwrap_or(p.y);
        ui.ctx()
            .layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::unique("reorder")))
            .line_segment([pos2(head.min.x, line_y), pos2(head.max.x + 600.0, line_y)], Stroke::new(3.0, Tokens::current().accent));
    }
    if nresp.drag_stopped()
        && let Some(p) = ui.ctx().pointer_latest_pos()
    {
        let rows = app.edit_layout.rows.clone();
        let target_row = rows.iter().position(|(_, r)| p.y < (r[1] + r[3]) * 0.5).unwrap_or(rows.len());
        // Convert the visible-row index to a session index.
        let s = app.engine.session();
        let to = rows.get(target_row).and_then(|(tid, _)| s.track_index(TrackId(*tid))).unwrap_or(s.tracks.len());
        let from = s.track_index(id).unwrap_or(0);
        let to = if to > from { to - 1 } else { to };
        if to != from {
            let _ = app.run("track.move", json!({"track": id.0, "to": to}));
        }
    }
}

/// The playlist menu button beside the name.
fn playlist_menu(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect, head_bg: Color32) {
    let t = Tokens::current();
    let id = track.id;
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(head.min.x + x, head.min.y + y), vec2(w, h));
    let pl_r = at(PLAYLIST_X, 1.0, 12.0, 16.0);
    let presp = ui.interact(pl_r, ui.scope_id().with(("pl", id.0)), Sense::click());
    // Flat until the pointer arrives: Logic's playlist disclosure is a bare triangle.
    if presp.hovered() {
        ui.painter().rect_filled(pl_r, 3.0, shade(head_bg, 0.12));
    }
    arrow(ui.painter(), pl_r.center(), true, t.text_dim);
    egui::Popup::menu(&presp.on_hover_text(crate::localization::text("Playlists"))).show(|ui| {
        if ui.button(crate::localization::text("New...")).clicked() {
            let _ = app.run("track.playlist_new", json!({"track": id.0}));
        }
        if ui.button(crate::localization::text("Duplicate...")).clicked() {
            let _ = app.run("track.playlist_duplicate", json!({"track": id.0}));
        }
        if ui.button(crate::localization::text("Delete Unused...")).clicked() {
            let _ = app.run("track.playlist_delete_unused", json!({"track": id.0}));
        }
        ui.separator();
        for (i, p) in track.playlists.iter().enumerate() {
            if ui.selectable_label(i == track.active_playlist, &p.name).clicked() {
                let _ = app.run("track.playlist_select", json!({"track": id.0, "index": i}));
            }
        }
    });
}

/// Record, input, solo and mute keys.
fn toggle_keys(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    let id = track.id;
    let h = head.height();
    let m = &track.mixer;
    let is_master = track.kind == TrackKind::Master;
    if h >= 37.0 && !is_master {
        let (records, mixes) = (track.kind.has_playlist(), true);
        let implied = soundcraft_mix::solo_mutes(app.engine.session(), track);
        let keys = [
            (HeaderKey::Rec, m.record_arm, false, "mix.record_arm", records),
            (HeaderKey::Input, m.input_monitor, false, "mix.input_monitor", records),
            (HeaderKey::Solo, m.solo, false, "mix.solo", mixes),
            (HeaderKey::Mute, m.mute, implied, "mix.mute", mixes),
        ];
        // Logic's keys sit tight at the left of the header, not spread across its width.
        for (i, (key, lit, implied, cmd, shown)) in keys.into_iter().enumerate() {
            let r = header_key_at(i).translate(head.min.to_vec2());
            if shown && header_toggle(ui, r, id, &track.name, key, lit, implied).clicked() {
                let _ = app.run(cmd, json!({"track": id.0}));
            }
        }
    }
}

/// The FX key beside the R/I/S/M keys: what the track has, and the list to add, open or remove an
/// effect without leaving the header. It sits in the space the four keys leave free.
fn fx_key(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    if head.height() < 37.0 {
        return;
    }
    let t = Tokens::current();
    let id = track.id;
    let count = track.mixer.inserts.iter().flatten().count();
    let r = Rect::from_min_size(pos2(head.min.x + 84.0, head.min.y + 21.0), vec2(66.0, 13.0));
    let name = crate::localized_format!("Effects for {} ({} added)", track.name, count);
    let resp = ui.interact(r, ui.scope_id().with(("fx", id.0)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &name));
    // Tinted with the accent once something is on the track, so a track with effects reads as one.
    let face = if count > 0 { t.button.lerp_to_gamma(t.accent, 0.4) } else { t.button };
    crate::widgets::key(ui.painter(), r, &resp, face);
    let label: String = if count == 0 { crate::localization::text("Add FX").to_owned() } else { format!("FX {count}") };
    let ink = if count > 0 { t.text } else { t.text_dim };
    ui.painter().text(r.center(), Align2::CENTER_CENTER, label, bold(9.5), ink);
    egui::Popup::menu(&resp.on_hover_text(crate::localization::text("Add or change this track's effects")))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| crate::daw::effects::panel(app, ui, id));
}

/// Where a track header's keys sit, in the header's own coordinates: Record, Input, Solo, Mute.
/// Shared with the control channel, so a moved row cannot leave a scripted click behind.
pub(crate) fn header_key_at(index: usize) -> Rect {
    Rect::from_min_size(pos2(14.0 + index as f32 * 15.0, 21.0), vec2(13.0, 13.0))
}

/// Volume and pan on the header itself, so a track can be balanced without opening the Mix window.
/// Tall headers only: the rows above already use the space on a short one.
fn channel_row(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    if head.height() < 96.0 || matches!(track.kind, TrackKind::Master | TrackKind::Vca) {
        return;
    }
    let y = head.min.y + head.height() - 40.0;
    inline_volume(app, ui, track, Rect::from_min_size(pos2(head.min.x + 14.0, y + 1.0), vec2(112.0, 14.0)));
    inline_pan(app, ui, track, Rect::from_center_size(pos2(head.min.x + 156.0, y + 8.0), vec2(16.0, 16.0)));
}

/// A horizontal volume slider in the header: drag to set, double-click for 0 dB. One undo step per
/// drag, and it goes through [`Gesture::Fader`], so Touch and Latch automation write it as the
/// Mix window's fader does.
fn inline_volume(app: &mut SoundApp, ui: &mut Ui, track: &Track, r: Rect) {
    let t = Tokens::current();
    let id = track.id;
    let db = track.mixer.volume_db;
    let resp = ui.interact(r, ui.scope_id().with(("hdr_vol", id.0)), Sense::click_and_drag());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Slider,
            ui.is_enabled(),
            format!("Volume for {} ({} dB)", track.name, crate::widgets::db_text(db)),
        )
    });
    let key = format!("hdr-vol:{}", id.0);
    if resp.drag_started() {
        app.gesture = Some(Gesture::Fader { track: id, start_db: db });
    }
    if resp.double_clicked() {
        if db.abs() > f32::EPSILON {
            let _ = app.execute_merged("mix.volume", &json!({"track": id.0, "db": 0.0}), &key);
        }
    } else if resp.dragged()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let norm = ((p.x - r.min.x) / r.width()).clamp(0.0, 1.0);
        let want = -60.0 + norm * 66.0;
        if (want - db).abs() > 0.05 {
            let _ = app.execute_merged("mix.volume", &json!({"track": id.0, "db": want}), &key);
        }
    }
    // A slim well with the level filled in the track's colour and a knob at the value.
    let well = Rect::from_center_size(r.center(), vec2(r.width(), 5.0));
    ui.painter().rect_filled(well, 2.5, t.fader_track);
    let norm = ((db + 60.0) / 66.0).clamp(0.0, 1.0);
    let ink = if resp.hovered() || resp.dragged() { rgb(track.color).lerp_to_gamma(t.text, 0.2) } else { rgb(track.color) };
    ui.painter().rect_filled(Rect::from_min_size(well.min, vec2(well.width() * norm, well.height())), 2.5, ink);
    let knob = pos2(well.min.x + well.width() * norm, well.center().y);
    ui.painter().circle_filled(knob, 5.0, t.panel_bg);
    ui.painter().circle_stroke(knob, 5.0, Stroke::new(1.5, ink));
    resp.on_hover_text(crate::localized_format!("{}: {} dB", track.name, crate::widgets::db_text(db)));
}

/// A pan knob in the header: drag left and right, double-click to centre.
fn inline_pan(app: &mut SoundApp, ui: &mut Ui, track: &Track, r: Rect) {
    let t = Tokens::current();
    let id = track.id;
    let Some(&pan) = track.mixer.pan.first() else { return };
    let resp = ui.interact(r, ui.scope_id().with(("hdr_pan", id.0)), Sense::click_and_drag());
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::accesskit::Role::Slider,
            ui.is_enabled(),
            format!("Pan for {} ({})", track.name, crate::widgets::pan_text(pan)),
        )
    });
    let key = format!("hdr-pan:{}", id.0);
    if resp.double_clicked() {
        if pan.abs() > f32::EPSILON {
            let _ = app.execute_merged("mix.pan", &json!({"track": id.0, "pan": 0.0, "index": 0}), &key);
        }
    } else if resp.dragged()
        && let Some(p) = resp.interact_pointer_pos()
    {
        let want = (((p.x - r.min.x) / r.width()) * 2.0 - 1.0).clamp(-1.0, 1.0);
        if (want - pan).abs() > 0.005 {
            let _ = app.execute_merged("mix.pan", &json!({"track": id.0, "pan": want, "index": 0}), &key);
        }
    }
    let ink = if resp.hovered() || resp.dragged() { t.text } else { t.text_dim };
    ui.painter().circle_filled(r.center(), r.width() * 0.5, t.knob_bg);
    ui.painter().circle_stroke(r.center(), r.width() * 0.5, Stroke::new(1.2, t.knob_ring));
    // The pointer leans with the pan, from hard left to hard right.
    let angle = pan.clamp(-1.0, 1.0) * std::f32::consts::FRAC_PI_2 * 0.8;
    let dir = vec2(angle.sin(), -angle.cos());
    ui.painter().line_segment([r.center(), r.center() + dir * (r.width() * 0.38)], Stroke::new(1.6, ink));
    resp.on_hover_text(crate::localized_format!("{}: pan {}", track.name, crate::widgets::pan_text(pan)));
}

/// The track view selector.
fn view_selector(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    let t = Tokens::current();
    let id = track.id;
    let h = head.height();
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(head.min.x + x, head.min.y + y), vec2(w, h));
    let is_master = track.kind == TrackKind::Master;
    // Master has no keys, so its selectors keep the free rows; every other track pins them to the
    // bottom of the header, as Logic does in its compact layout.
    let (view_x, view_y, view_w, view_min_h) = if is_master { (17.0, 20.0, 150.0, 37.0) } else { (68.0, h - 19.0, 112.0, 58.0) };
    if h >= view_min_h {
        let vresp = header_selector(
            ui,
            at(view_x, view_y, view_w, 16.0),
            ui.scope_id().with(("view", id.0)),
            crate::localization::text(&view_label(&track.view)),
            t.text,
            true,
            &crate::localized_format!("Track view for {}", track.name),
        );
        egui::Popup::menu(&vresp).show(|ui| view_menu(app, ui, track));
    }
    if is_master && h >= 58.0 {
        automation_selector(app, ui, track, at(17.0, 39.0, 150.0, 16.0));
    } else if !is_master && h >= 58.0 {
        automation_selector(app, ui, track, at(15.0, h - 19.0, 50.0, 16.0));
    }
}

/// The automation mode, in the mode's own colour: a flat cell like the view's, beside it.
fn automation_selector(app: &mut SoundApp, ui: &mut Ui, track: &Track, r: Rect) {
    let t = Tokens::current();
    let id = track.id;
    let mode = track.mixer.automation_mode;
    let col = match mode {
        soundcraft_model::AutomationMode::Read => t.auto_read,
        soundcraft_model::AutomationMode::Write => t.auto_write,
        soundcraft_model::AutomationMode::Touch | soundcraft_model::AutomationMode::TouchLatch => t.auto_touch,
        soundcraft_model::AutomationMode::Latch => t.auto_latch,
        _ => t.text_dim,
    };
    let mode_name = crate::localized_format!("Automation mode for {}", track.name);
    let aresp = header_selector(ui, r, ui.scope_id().with(("auto_mode", id.0)), crate::localization::text(mode.label()), col, true, &mode_name);
    egui::Popup::menu(&aresp).show(|ui| {
        for m in soundcraft_model::AutomationMode::ALL {
            if ui.selectable_label(m == mode, crate::localization::text(m.label())).clicked() {
                let _ = app.run("mix.automation_mode", json!({"track": id.0, "mode": m.label()}));
            }
        }
    });
}

/// Freeze and voice, on the detail row of a tall header.
fn voice_row(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect) {
    if track.kind == TrackKind::Master {
        return;
    }
    let t = Tokens::current();
    let id = track.id;
    let h = head.height();
    if h >= 76.0 {
        if matches!(track.kind, TrackKind::Audio | TrackKind::Instrument | TrackKind::Aux) {
            let r = freeze_rect(head);
            let resp = ui.interact(r, ui.scope_id().with(("freeze", id.0)), Sense::click());
            crate::widgets::key(ui.painter(), r, &resp, if track.frozen { t.accent } else { t.button });
            let ink = if track.frozen { t.text_dark } else { t.text_dim };
            for a in [0.0f32, 60.0, 120.0] {
                let d = vec2(a.to_radians().sin(), a.to_radians().cos()) * 3.2;
                ui.painter().line_segment([r.center() - d, r.center() + d], Stroke::new(1.3, ink));
            }
            if resp.on_hover_text(crate::localization::text(if track.frozen { "Unfreeze" } else { "Freeze" })).clicked() {
                let _ = app.run("track.freeze", json!({"tracks": [id.0]}));
            }
        }
        if !matches!(track.kind, TrackKind::Master | TrackKind::Vca | TrackKind::Folder) {
            let (voice, color) = if track.inactive { ("off", t.text_dim) } else { ("dyn", t.text) };
            let voice_name = crate::localized_format!("Voice for {}", track.name);
            let resp = header_selector(
                ui,
                voice_rect(head),
                ui.scope_id().with(("voice", id.0)),
                crate::localization::text(voice),
                color,
                false,
                &voice_name,
            );
            egui::Popup::menu(&resp.on_hover_text(crate::localization::text("Voice: dyn plays the track, off makes it inactive"))).show(|ui| {
                for (label, inactive) in [("dyn", false), ("off", true)] {
                    if ui.selectable_label(track.inactive == inactive, crate::localization::text(label)).clicked() {
                        let _ = app.run("track.make_inactive", json!({"tracks": [id.0], "inactive": inactive}));
                    }
                }
            });
        }
    }
}

/// Timebase key and the instrument or elastic field, on the detail row beside freeze and voice.
fn field_row(app: &mut SoundApp, ui: &mut Ui, track: &Track, head: Rect, head_bg: Color32) {
    let t = Tokens::current();
    let id = track.id;
    let h = head.height();
    let at = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(head.min.x + x, head.min.y + y), vec2(w, h));
    if h >= 76.0 {
        if track.kind.has_playlist() {
            let r = at(14.0, 39.0, 13.0, 17.0);
            let resp = ui.interact(r, ui.scope_id().with(("timebase", id.0)), Sense::click());
            crate::widgets::key(ui.painter(), r, &resp, t.button);
            // The shell's own icons, so the key reads without a legend: a note for musical time,
            // a waveform for absolute samples.
            let (icon, ink) = if track.ticks_timebase { ("note", t.text) } else { ("wave", t.text_dim) };
            crate::icons::draw(ui.painter(), Rect::from_center_size(r.center(), vec2(9.0, 9.0)), icon, ink);
            let tip = if track.ticks_timebase { "Timebase: ticks" } else { "Timebase: samples" };
            egui::Popup::menu(&resp.on_hover_text(tip)).show(|ui| {
                for (label, ticks) in [("Samples", false), ("Ticks", true)] {
                    if ui.selectable_label(track.ticks_timebase == ticks, label).clicked() {
                        let _ = app.run("track.timebase", json!({"tracks": [id.0], "ticks": ticks}));
                    }
                }
            });
        }
        let field = at(72.0, 39.0, 110.0, 17.0);
        if matches!(track.kind, TrackKind::Audio | TrackKind::Instrument | TrackKind::Midi) {
            let resp = ui.interact(field, ui.scope_id().with(("field", id.0)), Sense::click());
            ui.painter().rect_filled(field, 2.0, shade(head_bg, if resp.hovered() { -0.02 } else { -0.1 }));
            if matches!(track.kind, TrackKind::Instrument | TrackKind::Midi) {
                let empty = if track.kind == TrackKind::Midi {
                    crate::localization::text("Choose sound")
                } else {
                    crate::localization::text("no instrument")
                };
                let name = track.instrument.as_ref().and_then(|i| crate::mix_window::plugin_info(&i.plugin)).map_or(empty, |p| p.short_name);
                ui.painter().with_clip_rect(field).text(pos2(field.min.x + 5.0, field.center().y), Align2::LEFT_CENTER, name, bold(10.0), t.text);
                egui::Popup::menu(&resp.on_hover_text(crate::localization::text("Instrument")))
                    .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
                    .show(|ui| crate::mix_window::instrument_menu(app, ui, id));
            } else {
                let c = pos2(field.min.x + 7.0, field.center().y);
                ui.painter().line_segment([c + vec2(0.0, -3.5), c + vec2(0.0, 1.0)], Stroke::new(1.0, t.text));
                ui.painter().add(Shape::convex_polygon(vec![c + vec2(0.0, 0.5), c + vec2(3.0, 3.5), c + vec2(-3.0, 3.5)], t.text, Stroke::NONE));
                let (alg, ink) = match &track.elastic {
                    Some(alg) => (soundcraft_engine::feature_names::display_label(alg), t.text),
                    None => (crate::localization::text("off"), t.text_dim),
                };
                ui.painter().with_clip_rect(field).text(pos2(field.min.x + 14.0, field.center().y), Align2::LEFT_CENTER, alg, bold(10.0), ink);
                egui::Popup::menu(&resp.on_hover_text(crate::localization::text("Elastic Audio"))).show(|ui| {
                    for alg in ["none", "polyphonic", "rhythmic", "monophonic", "varispeed", "x-form"] {
                        let current = track.elastic.as_deref().unwrap_or("none") == alg;
                        if ui.selectable_label(current, soundcraft_engine::feature_names::display_label(alg)).clicked() {
                            let _ = app.run("track.elastic", json!({"tracks": [id.0], "algorithm": alg}));
                        }
                    }
                });
            }
        }
    }
}

/// A small menu arrow, pointing down, or right for a closed folder.
fn arrow(p: &egui::Painter, c: Pos2, down: bool, color: Color32) {
    let pts = if down {
        vec![c + vec2(-2.5, -1.75), c + vec2(2.5, -1.75), c + vec2(0.0, 1.75)]
    } else {
        vec![c + vec2(-1.75, -2.5), c + vec2(1.75, 0.0), c + vec2(-1.75, 2.5)]
    };
    p.add(Shape::convex_polygon(pts, color, Stroke::NONE));
}

/// A header selector (track view, automation mode…): the value centred, and for menus an arrow
/// in the top-right corner. `name` is the accessible meaning of the value (for example
/// "Automation mode"), not the short text painted inside the slot.
pub(super) fn header_selector(ui: &Ui, r: Rect, id: egui::Id, text: &str, color: Color32, menu: bool, name: &str) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click());
    resp.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::accesskit::Role::ComboBox, ui.is_enabled(), name);
        // `text` can be a user-defined route name (a bus called "File"), so show it unchanged.
        info.current_text_value = Some(text.to_string());
        info
    });
    let t = Tokens::current();
    // Flat and quiet, as Logic sets them: a bare label on the header, a face under the pointer.
    if resp.hovered() {
        ui.painter().rect_filled(r, 3.0, t.button_hi);
        ui.painter().rect_stroke(r.shrink(0.5), 3.0, Stroke::new(1.0, t.button_border), StrokeKind::Inside);
    }
    let tr = if menu { r.with_max_x(r.max.x - 9.0) } else { r };
    ui.painter().with_clip_rect(tr.shrink(1.5)).text(pos2(tr.min.x + 2.0, tr.center().y), Align2::LEFT_CENTER, text, bold(9.5), color);
    if menu {
        arrow(ui.painter(), pos2(r.max.x - 5.0, r.center().y), true, t.text_dim);
    }
    resp
}

#[derive(Clone, Copy, PartialEq)]
enum HeaderKey {
    Rec,
    Input,
    Solo,
    Mute,
}

/// Record, input, solo or mute: `lit` gives the key its colour, `implied` a dark shade of it (a
/// mute that another track's solo implies). Record keys stay dark red when off, as in Pro Tools.
fn header_toggle(ui: &Ui, r: Rect, track: TrackId, track_name: &str, key: HeaderKey, lit: bool, implied: bool) -> egui::Response {
    let t = Tokens::current();
    let (source_label, color) = match key {
        HeaderKey::Rec => ("Record enable", t.rec),
        HeaderKey::Input => ("Input monitoring", t.input),
        HeaderKey::Solo => ("Solo", t.solo),
        HeaderKey::Mute => ("Mute", t.mute),
    };
    let label = crate::localization::text(source_label);
    // Fixed badges, independent of the translated label: in some languages the translated
    // labels for two different buttons would otherwise start with the same letter.
    let badge = match key {
        HeaderKey::Rec => "",
        HeaderKey::Input => "I",
        HeaderKey::Solo => "S",
        HeaderKey::Mute => "M",
    };
    let name = crate::localized_format!("{} for {}", label, track_name);
    let resp = ui.interact(r, ui.scope_id().with((source_label, track.0)), Sense::click());
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, ui.is_enabled(), lit, &name));
    let rec = key == HeaderKey::Rec;
    // Flat keys with a hairline, as Logic draws them: the lit key carries the whole colour.
    let face = if lit {
        color
    } else if implied {
        t.button.lerp_to_gamma(color, 0.3)
    } else {
        t.button
    };
    crate::widgets::key(ui.painter(), r, &resp, face);
    ui.painter().rect_stroke(r.shrink(0.5), 3.0, Stroke::new(1.0, if lit { color } else { t.button_border }), StrokeKind::Inside);
    let ink = if lit { t.text_dark } else { t.text };
    if rec {
        // A record key is a dot: a faint red one at rest, solid on its key when armed.
        let dot = if lit { t.text_dark } else { color.gamma_multiply(0.55) };
        ui.painter().circle_filled(r.center(), 3.2, dot);
    } else {
        ui.painter().text(r.center(), Align2::CENTER_CENTER, badge, bold(9.0), ink);
    }
    resp.on_hover_text(label)
}

/// The header's level meter: black-rimmed bars, dim where unlit, with a clip light on top.
fn header_meter(ui: &Ui, r: Rect, md: &crate::MeterDisplay, stereo: bool) {
    let t = Tokens::current();
    let p = ui.painter();
    p.rect_filled(r, 0.0, t.meter_bg);
    let inner = r.shrink(1.0);
    let clip = inner.with_max_y(inner.min.y + 4.0);
    p.rect_filled(clip, 0.0, if md.clip { t.meter_red } else { t.meter_red.gamma_multiply(0.18) });
    let body = inner.with_min_y(clip.max.y + 1.0);
    let n = if stereo { 2 } else { 1 };
    let w = (body.width() - (n - 1) as f32) / n as f32;
    let (amber, red) = (meter_pos(-12.0), meter_pos(-3.0));
    for ch in 0..n {
        let bar = Rect::from_min_size(pos2(body.min.x + ch as f32 * (w + 1.0), body.min.y), vec2(w, body.height()));
        let y = |f: f32| bar.max.y - bar.height() * f;
        let lv = level_pos(md.level[ch]);
        for (lo, hi, col) in [(0.0, amber, t.meter_green), (amber, red, t.meter_yellow), (red, 1.0, t.meter_red)] {
            p.rect_filled(Rect::from_x_y_ranges(bar.x_range(), y(hi)..=y(lo)), 0.0, col.gamma_multiply(0.18));
            if lv > lo {
                p.rect_filled(Rect::from_x_y_ranges(bar.x_range(), y(lv.min(hi))..=y(lo)), 0.0, col);
            }
        }
        let hv = level_pos(md.hold[ch]);
        if hv > 0.01 {
            p.hline(bar.x_range(), y(hv), Stroke::new(1.0, if hv > red { t.meter_red } else { t.meter_yellow }));
        }
    }
}

/// A header column's own Ui, so its slots' ids can't collide with the track header's.
fn column_ui(ui: &mut Ui, col: &str, r: Rect) -> Ui {
    ui.new_child(egui::UiBuilder::new().id_salt(("edit_column", col)).max_rect(r))
}

/// One optional Edit-window column for a track (I/O, inserts, sends, comments).
pub(super) fn header_column(app: &mut SoundApp, ui: &mut Ui, track: &Track, col: &str, r: Rect, head_bg: Color32) {
    match col {
        "io" => io_column(app, ui, track, r),
        "comments" => {
            ui.painter().rect_filled(r, 0.0, head_bg);
            ui.painter().vline(r.min.x, r.y_range(), Stroke::new(1.0, Tokens::current().border));
            let mut c = track.comments.clone();
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(r.shrink(3.0)));
            let field = crate::widgets::named_text_field(
                child.add(egui::TextEdit::multiline(&mut c).desired_width(r.width() - 6.0).font(regular(10.0))),
                &crate::localized_format!("Comments for {}", track.name),
            );
            if field.changed() {
                let _ = app.execute_merged("track.comments", &json!({"track": track.id.0, "comments": c}), &format!("comments:{}", track.id.0));
            }
        }
        _ => plugin_column(app, ui, track, col, r),
    }
}

/// The I/O column as Pro Tools draws it: input and output selectors, then volume and pan.
fn io_column(app: &mut SoundApp, ui: &mut Ui, track: &Track, r: Rect) {
    let t = Tokens::current();
    let id = track.id;
    ui.painter().rect_filled(r, 0.0, t.slot_well);
    let ui = column_ui(ui, "io", r);
    let row = |y: f32, h: f32| (r.height() >= y + h + 1.0).then_some(Rect::from_min_size(r.min + vec2(7.0, y), vec2(r.width() - 14.0, h)));
    if let Some(input) = row(4.0, 15.0).filter(|_| crate::mix_window::has_input_selector(track.kind)) {
        let input_name = crate::mix_window::input_name(app, track);
        let name = crate::localized_format!("Input for {}", track.name);
        let resp = header_selector(&ui, input, ui.scope_id().with(("in", id.0)), &input_name, t.text, true, &name);
        crate::mix_window::route_popup(app, &resp.on_hover_text(crate::localization::text("Input")), id, true);
    }
    if let Some(out) = row(21.0, 17.0) {
        let (sel, fader) = (out.with_max_x(out.max.x - 11.0), out.with_min_x(out.max.x - 11.0));
        let resp = ui.interact(sel, ui.scope_id().with(("out", id.0)), Sense::click());
        let output_name = crate::mix_window::route_name(app, &track.mixer.output);
        resp.widget_info(|| {
            let mut info = egui::WidgetInfo::labeled(egui::accesskit::Role::ComboBox, ui.is_enabled(), format!("Output for {}", track.name));
            info.current_text_value = Some(output_name.clone());
            info
        });
        let fresp = ui.interact(fader, ui.scope_id().with(("out_fader", id.0)), Sense::click());
        let shown = app.ui.output_window == Some(id);
        fresp.widget_info(|| {
            egui::WidgetInfo::selected(egui::accesskit::Role::Button, ui.is_enabled(), shown, format!("Output window for {}", track.name))
        });
        raised_key(ui.painter(), out, t.slot_face, resp.hovered() || fresp.hovered());
        groove(ui.painter(), fader.min.x - 0.5, out.min.y + 1.0..=out.max.y - 1.0, t.slot_face[0]);
        ui.painter().with_clip_rect(sel.shrink(1.0)).text(sel.center(), Align2::CENTER_CENTER, &output_name, bold(10.0), t.text);
        let c = fader.center() + vec2(0.5, 0.0);
        ui.painter().vline(c.x, c.y - 5.0..=c.y + 5.0, Stroke::new(1.0, t.text));
        ui.painter().rect_filled(Rect::from_center_size(c + vec2(0.0, -1.5), vec2(5.0, 2.5)), 0.5, t.text);
        if shown {
            ui.painter().rect_stroke(fader.shrink(0.5), 1.0, Stroke::new(1.5, t.accent), StrokeKind::Inside);
        }
        crate::mix_window::route_popup(app, &resp.on_hover_text(crate::localization::text("Output")), id, false);
        // As in Pro Tools, the fader button opens the track's Output window, not the Mix window (#1392).
        if fresp.on_hover_text(crate::localization::text("Output window")).clicked() {
            crate::mix_window::toggle_output_window(app, id);
        }
    }
    if let Some(vr) = row(45.0, 30.0).map(|vr| vr.shrink2(vec2(1.0, 0.0))) {
        ui.painter().rect_filled(vr, 2.0, Color32::from_gray(15));
        ui.painter().rect_filled(vr.shrink(1.5), 1.5, Color32::BLACK);
        let m = &track.mixer;
        let pan = m.pan.first().map_or("-".into(), |p| crate::widgets::pan_text(*p));
        // The readout is black in both themes, so it takes the dark palette's green.
        let ink = Tokens::DARK.counter_text;
        // The two rows are buttons: a click opens a fader or pan sliders, an Alt-click resets.
        // The Mix window's strip has no stereo pan for a VCA or for a track on a multichannel output (it shows a surround panner), so the pan stays text.
        // ponytail: surround-panned tracks are placed in the Mix window. Upgrade: `widgets::surround_panner` in the pan popup.
        let pannable = !m.pan.is_empty() && track.kind != TrackKind::Vca && !crate::mix_window::surround_panned(app, track);
        let vol_row = Rect::from_x_y_ranges(vr.x_range(), vr.min.y + 1.5..=vr.min.y + 14.0).shrink2(vec2(1.5, 0.0));
        let pan_row = Rect::from_x_y_ranges(vr.x_range(), vr.min.y + 15.0..=vr.max.y - 1.5).shrink2(vec2(1.5, 0.0));
        let vol_text = crate::widgets::db_text(m.volume_db);
        let vol = readout_button(
            &ui,
            vol_row,
            ui.scope_id().with(("vol", id.0)),
            &format!("{} volume", track.name),
            &vol_text,
            "Volume: click for a fader, Alt-click for 0 dB",
        );
        let pan_resp = pannable.then(|| {
            readout_button(
                &ui,
                pan_row,
                ui.scope_id().with(("pan", id.0)),
                &format!("{} pan", track.name),
                &pan,
                "Pan: click for sliders, Alt-click to reset",
            )
        });
        let alt = ui.input(|i| i.modifiers.alt);
        if vol.clicked() && alt && m.volume_db.abs() > f32::EPSILON {
            // Merged, so a reset during an automation pass joins the pass's undo step; the merge ends by itself on the next frame.
            let _ = app.execute_merged("mix.volume", &json!({"track": id.0, "db": 0.0}), &format!("fader:{}", id.0));
        }
        if let Some(resp) = &pan_resp
            && resp.clicked()
            && alt
        {
            reset_pan(app, track);
        }
        for (y, label, value) in [(7.5, "vol", vol_text), (22.0, "pan", pan)] {
            ui.painter().text(pos2(vr.min.x + 7.0, vr.min.y + y), Align2::LEFT_CENTER, label, bold(10.0), ink);
            ui.painter().text(pos2(vr.max.x - 6.5, vr.min.y + y), Align2::RIGHT_CENTER, value, bold(10.0), ink);
        }
        ui.painter().hline(vr.min.x + 7.0..=vr.max.x - 6.0, vr.min.y + 14.5, Stroke::new(1.0, Color32::from_gray(35)));
        readout_popup(&vol, !alt).show(|ui| volume_fader(app, ui, track));
        if let Some(resp) = &pan_resp {
            readout_popup(resp, !alt).show(|ui| pan_sliders(app, ui, track));
        }
    }
}

/// A readout row of the I/O column as a button, named `name` (the track's, so two tracks showing the same value differ) and its value. It lights up under the pointer, with the keyboard focus or while its popup is open,
/// and paints nothing otherwise, so an untouched column looks the same as before.
fn readout_button(ui: &Ui, r: Rect, id: egui::Id, name: &str, value: &str, tip: &str) -> egui::Response {
    let resp = ui.interact(r, id, Sense::click()).on_hover_text(tip).on_hover_cursor(egui::CursorIcon::PointingHand);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, format!("{name} {value}")));
    if resp.hovered() || resp.has_focus() || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&resp)) {
        ui.painter().rect_filled(r, 1.5, Color32::from_gray(38));
    }
    resp
}

/// The popup of a readout button, to its right so it doesn't hide the tracks below. An Alt-click
/// resets instead of opening (`toggle` false). Clicks inside it keep it open; Escape or a click outside closes it.
fn readout_popup(resp: &egui::Response, toggle: bool) -> egui::Popup<'static> {
    egui::Popup::from_response(resp)
        .open_memory((toggle && resp.clicked()).then_some(egui::SetOpenCommand::Toggle))
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .align(egui::RectAlign::RIGHT_START)
        .gap(2.0)
}

/// What a panner returns to: centre on a mono track, hard left or right on a stereo one, as on a new track.
fn default_pan(track: &Track, index: usize) -> f32 {
    soundcraft_model::Mixer::new(track.format).pan.get(index).copied().unwrap_or(0.0)
}

/// Put every panner of the track (L and R on a stereo one) back to its default, as one undo step. The merge ends by itself on the next frame.
fn reset_pan(app: &mut SoundApp, track: &Track) {
    let key = format!("pan-reset:{}", track.id.0);
    for (i, now) in track.mixer.pan.iter().enumerate().take(2) {
        let to = default_pan(track, i);
        // Only a real change may start the merged step: a no-op first call would leave the next one folded into an older edit.
        if (now - to).abs() > f32::EPSILON {
            let _ = app.execute_merged("mix.pan", &json!({"track": track.id.0, "pan": to, "index": i}), &key);
        }
    }
}

/// The volume popup: a fader like the Mix window's, over a readout that takes a typed value.
/// A drag is one undo step and goes through [`Gesture::Fader`], so Touch and Latch automation write it.
fn volume_fader(app: &mut SoundApp, ui: &mut Ui, track: &Track) {
    let t = Tokens::current();
    let id = track.id;
    let db = track.mixer.volume_db;
    let key = format!("fader:{}", id.0);
    let (well, _) = ui.allocate_exact_size(vec2(56.0, 16.0), Sense::hover());
    crate::widgets::inset(ui.painter(), well, t.counter_bg);
    let readout_id = ui.scope_id().with(("io-vol", id.0));
    let (_, typed) = crate::mix_window::editable_readout(
        ui,
        well,
        readout_id,
        crate::mix_window::Readout {
            name: &format!("{} volume", track.name),
            display: &crate::widgets::db_text(db),
            edit_initial: &format!("{db:.1}"),
            parse: crate::mix_window::parse_db,
            reset: 0.0,
        },
    );
    if let Some(db) = typed {
        let _ = app.execute_merged("mix.volume", &json!({"track": id.0, "db": db}), &key);
    }
    ui.add_space(4.0);
    // The fader takes the arrow keys once clicked; the readout above it still takes a typed value.
    let (slot, _) = ui.allocate_exact_size(vec2(56.0, 170.0), Sense::hover());
    if let Some(moved) = crate::widgets::fader(ui, slot, db, ui.scope_id().with(("io-fader", id.0)), &format!("{} level", track.name)) {
        app.gesture = Some(Gesture::Fader { track: id, start_db: db });
        let _ = app.execute_merged("mix.volume", &json!({"track": id.0, "db": moved}), &key);
    }
}

/// The pan popup: one slider, or L and R on a stereo track. A drag is one undo step per panner.
fn pan_sliders(app: &mut SoundApp, ui: &mut Ui, track: &Track) {
    ui.spacing_mut().slider_width = 120.0;
    let stereo = track.mixer.pan.len() > 1;
    for (i, side) in ["L", "R"].into_iter().enumerate().take(track.mixer.pan.len()) {
        let before = track.mixer.pan.get(i).copied().unwrap_or(0.0);
        let mut pan = before;
        // ponytail: no double-click reset on the sliders; the readout's Alt-click resets every panner at once.
        // No step either: a slider rounds to it when drawn, which would rewrite a pan off the grid just by opening the popup.
        let slider = egui::Slider::new(&mut pan, -1.0..=1.0)
            .text(if stereo { side } else { "Pan" })
            .custom_formatter(|v, _| crate::widgets::pan_text(v as f32))
            .custom_parser(|s| crate::mix_window::parse_pan(s).map(f64::from));
        ui.add(slider);
        if (pan - before).abs() > f32::EPSILON {
            let _ = app.execute_merged("mix.pan", &json!({"track": track.id.0, "pan": pan, "index": i}), &format!("pan:{}:{i}", track.id.0));
        }
    }
}

/// Inserts, sends or the instrument, laid out as Pro Tools does: 15-point cells every 18 points
/// on a neutral well, or on tracks too short for three of them, a row of squares.
fn plugin_column(app: &mut SoundApp, ui: &mut Ui, track: &Track, col: &str, r: Rect) {
    let t = Tokens::current();
    ui.painter().rect_filled(r, 0.0, t.slot_well);
    let rows = if r.height() < 16.0 { 0 } else { ((r.height() - 16.0) / 18.0) as usize + 1 };
    let cell = |row: usize| Rect::from_min_size(pos2(r.min.x + 4.0, r.min.y + 1.0 + row as f32 * 18.0), vec2(r.width() - 8.0, 15.0));
    let square = |i: usize, row: usize| Rect::from_min_size(cell(row).min + vec2(i as f32 * 14.0, 0.0), vec2(10.0, 15.0));
    let mut ui = column_ui(ui, col, r);
    if col == "instruments" {
        if rows > 0 && track.kind == TrackKind::Instrument {
            crate::mix_window::instrument_slot(app, &mut ui, track, cell(0));
        }
        return;
    }
    let off = if col.ends_with("ae") { 0 } else { 5 };
    let slot = if col.starts_with("inserts") { crate::mix_window::insert_slot } else { crate::mix_window::send_slot };
    let n = match rows {
        0 => 0,
        1 | 2 => 5,
        _ => rows.min(5),
    };
    for i in 0..n {
        slot(app, &mut ui, track, off + i, if rows < 3 { square(i, 0) } else { cell(i) });
    }
    if rows == 2 {
        for i in 0..5 {
            ui.painter().rect_filled(square(i, 1), 1.5, t.slot_empty);
        }
    }
}
