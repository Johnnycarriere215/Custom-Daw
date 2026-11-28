use super::{Align2, Color32, Rect, Sense, SoundApp, Stroke, Tokens, Ui, bold, json, mono, pos2, regular, vec2};

/// Draw plugin windows for instrument and insert slots that still exist, removing closed ones from the list.
pub(super) fn plugin_windows(app: &mut SoundApp, ctx: &egui::Context) {
    let wins = app.ui.plugin_windows.clone();
    let mut keep = Vec::new();
    for (tid, slot) in wins {
        // The instrument slot (an instrument track's instrument) or an insert slot.
        let instrument = slot == soundcraft_mix::INSTRUMENT_SLOT;
        let Some((tname, ins)) = app.engine.session().track(tid).and_then(|t| {
            let ins = if instrument { t.instrument.clone() } else { t.mixer.inserts.get(slot).cloned().flatten() };
            ins.map(|i| (t.name.clone(), i))
        }) else {
            continue;
        };
        let Some(info) = crate::mix_window::plugin_info(&ins.plugin) else { continue };
        let place = if instrument { "instrument".to_string() } else { char::from(b'a'.saturating_add(slot as u8)).to_string() };
        let mut open = true;
        let shown = egui::Window::new(format!("{tname} · {place} · {}", info.name))
            .id(egui::Id::unique(("plugin", tid.0, slot)))
            .open(&mut open)
            .default_width(340.0)
            .default_pos(egui::pos2(ctx.content_rect().width() - 380.0, 120.0))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    // Bypass and presets act on insert slots.
                    if !instrument {
                        ui.label(egui::RichText::new(&ins.preset).color(Tokens::current().text_dim));
                        let label = crate::localization::text(if ins.bypass { "BYPASSED" } else { "Bypass" });
                        if ui.button(label).clicked() {
                            let _ = app.run("mix.insert_bypass", json!({"track": tid.0, "slot": slot}));
                        }
                        ui.menu_button(crate::localization::text("Presets v"), |ui| preset_menu(app, ui, tid, slot, info, &ins));
                    }
                    if soundcraft_mix::is_third_party(&ins.plugin) {
                        let open = app.player.as_ref().is_some_and(|p| p.editor_open(tid, slot));
                        let available = app.player.as_ref().is_some_and(|p| p.has_editor(tid, slot));
                        let label = crate::localization::text(if open { "Close Plugin Editor" } else { "Open Plugin Editor" });
                        let resp = ui.add_enabled(available, egui::Button::new(label));
                        let resp = if available {
                            resp
                        } else {
                            resp.on_disabled_hover_text(crate::localization::text("This plugin has no editor of its own, or it is not loaded"))
                        };
                        if resp.clicked()
                            && let Some(p) = &app.player
                        {
                            if open {
                                p.close_editor(tid, slot);
                            } else if let Err(e) = p.open_editor(tid, slot) {
                                app.ui.status = format!("{}: {}", info.name, crate::localization::error_text(&e.to_string()));
                            }
                        }
                    }
                });
                if instrument && soundcraft_mix::is_third_party(&ins.plugin) {
                    // A hosted instrument keeps its sounds and settings in its own editor.
                    ui.label(
                        egui::RichText::new(crate::localization::text("Load and edit sounds in the plugin's own editor."))
                            .color(Tokens::current().text_dim),
                    );
                    return;
                }
                if instrument && ins.plugin == crate::sampler_window::SAMPLER {
                    crate::sampler_window::sample_strip(app, ui, tid, &ins);
                    ui.add_space(4.0);
                }
                if info.id == "eq_7band" || info.id == "eq_1band" {
                    eq_curve(app, ui, tid, slot, info, &ins);
                }
                egui::ScrollArea::vertical().show(ui, |ui| {
                    egui::Grid::new(("pg", tid.0, slot)).num_columns(3).show(ui, |ui| {
                        // Built-in parameters are translated; a third-party plugin supplies its own names.
                        let localize_params = !soundcraft_mix::is_third_party(&ins.plugin);
                        for p in info.params {
                            let v = ins.params.get(p.id).copied().unwrap_or(p.default);
                            let label_text = if localize_params { crate::localization::text(p.name) } else { p.name };
                            let label = ui.label(label_text);
                            let mut x = v;
                            let resp = if !p.choices.is_empty() {
                                let mut idx = x.round().max(0.0) as usize;
                                let selected = p.choices.get(idx).copied().unwrap_or("?");
                                let selected_text = if localize_params { crate::localization::text(selected) } else { selected };
                                let r = craft_ui::ComboBox::from_id_salt(("pc", tid.0, slot, p.id)).selected_text(selected_text).show_ui(ui, |ui| {
                                    for (i, c) in p.choices.iter().enumerate() {
                                        let choice_text = if localize_params { crate::localization::text(c) } else { c };
                                        ui.selectable_value(&mut idx, i, choice_text);
                                    }
                                });
                                x = idx as f32;
                                if r.response.clicked() && ui.input(|i| i.modifiers.alt) {
                                    x = p.default;
                                    egui::Popup::close_all(ui.ctx());
                                }
                                r.response
                            } else {
                                let mut wide = f64::from(x);
                                let mut sl = crate::widgets::FineSlider::new(&mut wide, f64::from(p.min)..=f64::from(p.max))
                                    .id_salt(p.id)
                                    .show_value(false)
                                    .default_value(f64::from(p.default));
                                if instrument && crate::sampler_window::whole_number(&ins.plugin, p.id) {
                                    sl = sl.integer();
                                }
                                if p.taper == soundcraft_dsp::Taper::Log && p.min > 0.0 {
                                    sl = sl.logarithmic(true);
                                }
                                let r = sl.show(ui);
                                x = wide as f32;
                                r
                            };
                            // The grid cell's painted label is not an accesskit name; tie the
                            // combo box or slider to it so screen readers and label queries find it.
                            let resp = resp.labelled_by(label.id);
                            let shown = if instrument {
                                crate::sampler_window::format_param(&ins.plugin, p, x)
                            } else {
                                app.player.as_ref().and_then(|pl| pl.editor_value_text(tid, slot, p.id, x)).unwrap_or_else(|| p.format(x))
                            };
                            // The value is in its own units and can be typed, not only dragged:
                            // click it, type a number and press Enter. A choice is picked instead.
                            if p.choices.is_empty() {
                                let salt = format!("{tid}:{slot}:{}", p.id);
                                let (entry, typed) =
                                    crate::widgets::typed_value(ui, f64::from(x), f64::from(p.min)..=f64::from(p.max), &shown, &salt);
                                let named = if localize_params { crate::localization::text(p.name) } else { p.name };
                                let name = crate::localized_format!("{name} value", name = named);
                                crate::widgets::named_text_field(entry, &name)
                                    .on_hover_text(crate::localization::text("Click the value and type a number to set it exactly"));
                                if (typed as f32 - x).abs() > f32::EPSILON {
                                    x = typed as f32;
                                }
                            } else {
                                ui.label(egui::RichText::new(shown).font(mono(11.0)));
                            }
                            if (x - v).abs() > f32::EPSILON && instrument {
                                let _ = app.engine.execute_merged(
                                    "mix.instrument_param",
                                    &json!({"track": tid.0, "param": p.id, "value": x}),
                                    &format!("instrument_param:{}:{}", tid.0, p.id),
                                );
                            } else if (x - v).abs() > f32::EPSILON {
                                let _ = app.engine.execute_merged(
                                    "mix.insert_param",
                                    &json!({"track": tid.0, "slot": slot, "param": p.id, "value": x}),
                                    &format!("param:{}:{slot}:{}", tid.0, p.id),
                                );
                                if let Some(pl) = &app.player {
                                    // Keep the plugin's own editor in step.
                                    pl.editor_set_param(tid, slot, p.id, x);
                                }
                            }
                            let _ = resp;
                            ui.end_row();
                        }
                    });
                });
            });
        if let Some(w) = shown
            && instrument
            && ins.plugin == crate::sampler_window::SAMPLER
        {
            crate::sampler_window::drop_target(app, ctx, w.response.rect, tid);
        }
        if open {
            keep.push((tid, slot));
        }
    }
    app.ui.plugin_windows = keep;
}

/// The bands the curve edits: (frequency, gain, width, name), in the order of the EQ's own
/// parameters.
const EQ7_BANDS: [(&str, &str, &str, &str); 5] = [
    ("low_shelf_freq", "low_shelf_gain", "low_shelf_q", "LF"),
    ("low_mid_freq", "low_mid_gain", "low_mid_q", "LMF"),
    ("mid_freq", "mid_gain", "mid_q", "MF"),
    ("high_mid_freq", "high_mid_gain", "high_mid_q", "HMF"),
    ("high_shelf_freq", "high_shelf_gain", "high_shelf_q", "HF"),
];

/// The curve's geometry: frequency is logarithmic from 20 Hz to 20 kHz, gain is ±24 dB.
struct EqPlot {
    rect: Rect,
    lo: f32,
    hi: f32,
    db: f32,
}

impl EqPlot {
    /// Where `hz` sits across the plot.
    fn x(&self, hz: f32) -> f32 {
        let n = ((hz.max(1.0).log10() - self.lo) / (self.hi - self.lo)).clamp(0.0, 1.0);
        self.rect.min.x + n * self.rect.width()
    }

    /// The frequency at `x`: the inverse of [`Self::x`].
    fn freq(&self, x: f32) -> f32 {
        let n = ((x - self.rect.min.x) / self.rect.width().max(1.0)).clamp(0.0, 1.0);
        10f32.powf(self.lo + n * (self.hi - self.lo))
    }

    /// Where `db` sits up the plot.
    fn y(&self, db: f32) -> f32 {
        self.rect.center().y - (db / self.db).clamp(-1.0, 1.0) * self.rect.height() * 0.5
    }

    /// The gain at `y`: the inverse of [`Self::y`].
    fn gain(&self, y: f32) -> f32 {
        ((self.rect.center().y - y) / (self.rect.height() * 0.5).max(1.0)).clamp(-1.0, 1.0) * self.db
    }
}

/// The EQ as a curve rather than a row of dials: the response is drawn and each band is a point
/// on it. Dragging a point moves the band in frequency and gain, Shift-drag changes its width and
/// a double-click flattens it; the sliders under the curve set the same values by number, typed or
/// dragged. Every change is one undo step per gesture.
fn eq_curve(
    app: &mut SoundApp,
    ui: &mut Ui,
    tid: soundcraft_model::TrackId,
    slot: usize,
    info: &'static soundcraft_dsp::PluginInfo,
    ins: &soundcraft_model::Insert,
) {
    let t = Tokens::current();
    let (outer, _) = ui.allocate_exact_size(vec2(ui.available_width().max(320.0), 190.0), Sense::hover());
    ui.painter().rect_filled(outer, 4.0, t.slot_well);
    let rect = Rect::from_min_max(pos2(outer.min.x + 28.0, outer.min.y + 10.0), pos2(outer.max.x - 8.0, outer.max.y - 14.0));
    let plot = EqPlot { rect, lo: 20f32.log10(), hi: 20_000f32.log10(), db: 24.0 };
    // Frequency lines, labelled at the decades a mixing EQ is read by.
    for (hz, label) in [(100.0, "100"), (1_000.0, "1k"), (10_000.0, "10k")] {
        let x = plot.x(hz);
        ui.painter().vline(x, rect.y_range(), Stroke::new(1.0, t.grid_line));
        ui.painter().text(pos2(x, outer.max.y - 6.0), Align2::CENTER_CENTER, label, regular(9.0), t.text_dim);
    }
    for db in [-18.0f32, -6.0, 6.0, 18.0] {
        ui.painter().hline(rect.x_range(), plot.y(db), Stroke::new(1.0, t.grid_line));
    }
    for (db, label) in [(-12.0f32, "-12"), (0.0, "0"), (12.0, "+12")] {
        let y = plot.y(db);
        let ink = if db == 0.0 { t.border_light } else { t.grid_line };
        ui.painter().hline(rect.x_range(), y, Stroke::new(1.0, ink));
        ui.painter().text(pos2(outer.min.x + 3.0, y), Align2::LEFT_CENTER, label, regular(8.5), t.text_dim);
    }
    // The cut filters sit where their frequency is, so the curve is read as a whole.
    if info.id == "eq_7band" {
        for (on, id, label) in [("hpf_on", "hpf_freq", "HPF"), ("lpf_on", "lpf_freq", "LPF")] {
            if ins.params.get(on).is_some_and(|v| *v >= 0.5) {
                let x = plot.x(ins.params.get(id).copied().unwrap_or(1_000.0));
                ui.painter().vline(x, rect.y_range(), Stroke::new(1.0, t.accent.gamma_multiply(0.45)));
                ui.painter().text(pos2(x, rect.min.y + 6.0), Align2::CENTER_CENTER, label, bold(8.5), t.text_dim);
            }
        }
    }
    // The response itself.
    let sr = app.engine.session().sample_rate.hz() as f32;
    let n = 200;
    let freqs: Vec<f32> = (0..n).map(|i| 10f32.powf(plot.lo + (plot.hi - plot.lo) * i as f32 / (n - 1) as f32)).collect();
    let params: Vec<(&str, f32)> = ins.params.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let response =
        if info.id == "eq_7band" { soundcraft_dsp::eq7_response(&params, &freqs, sr) } else { soundcraft_dsp::eq1_response(&params, &freqs, sr) };
    let pts: Vec<egui::Pos2> = response.iter().enumerate().map(|(i, db)| pos2(plot.x(freqs[i]), plot.y(*db))).collect();
    ui.painter().add(egui::Shape::line(pts, Stroke::new(2.5, t.counter_text)));
    // The bands on the curve, each one a handle.
    let bands: &[(&str, &str, &str, &str)] = if info.id == "eq_1band" { &[("freq", "gain", "q", "EQ")] } else { &EQ7_BANDS };
    for (i, (freq_id, gain_id, q_id, name)) in bands.iter().enumerate() {
        let (Some(fp), Some(gp), Some(qp)) = (
            info.params.iter().find(|p| p.id == *freq_id),
            info.params.iter().find(|p| p.id == *gain_id),
            info.params.iter().find(|p| p.id == *q_id),
        ) else {
            continue;
        };
        let (freq, gain, q) = (
            ins.params.get(*freq_id).copied().unwrap_or(fp.default),
            ins.params.get(*gain_id).copied().unwrap_or(gp.default),
            ins.params.get(*q_id).copied().unwrap_or(qp.default),
        );
        let at = pos2(plot.x(freq), plot.y(gain));
        let resp = ui.interact(Rect::from_center_size(at, vec2(18.0, 18.0)), ui.scope_id().with(("eq_band", info.id, i)), Sense::click_and_drag());
        let on = resp.hovered() || resp.dragged();
        let radius = if on { 6.5 } else { 5.0 };
        ui.painter().circle_filled(at, radius, t.accent);
        ui.painter().circle_stroke(at, radius, Stroke::new(1.0, Color32::WHITE));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Slider, ui.is_enabled(), crate::localization::text(name)));
        let merge = format!("eq:{}:{slot}:{i}", tid.0);
        if resp.double_clicked() {
            eq_set(app, tid, slot, gain_id, 0.0f32.clamp(gp.min, gp.max), &merge);
        } else if resp.dragged() {
            if ui.input(|i| i.modifiers.shift) {
                // Shift-drag narrows or widens the band, the way a normal EQ's wheel does.
                let width = (q * (1.0 - resp.drag_delta().y * 0.02)).clamp(qp.min, qp.max);
                if (width - q).abs() > 1e-3 {
                    eq_set(app, tid, slot, q_id, width, &merge);
                }
            } else if let Some(p) = resp.interact_pointer_pos() {
                let f = plot.freq(p.x).clamp(fp.min, fp.max);
                let g = plot.gain(p.y).clamp(gp.min, gp.max);
                if (f - freq).abs() > freq * 0.002 {
                    eq_set(app, tid, slot, freq_id, f, &merge);
                }
                if (g - gain).abs() > 0.05 {
                    eq_set(app, tid, slot, gain_id, g, &merge);
                }
            }
        }
        let hint = crate::localization::text("Drag to move, Shift-drag to change the width, double-click to flatten");
        resp.on_hover_text(format!("{}: {} · {} · Q {}\n{hint}", crate::localization::text(name), fp.format(freq), gp.format(gain), qp.format(q)));
    }
}

/// Set one parameter of an insert from the curve; `merge` makes a whole drag one undo step.
fn eq_set(app: &mut SoundApp, tid: soundcraft_model::TrackId, slot: usize, id: &str, value: f32, merge: &str) {
    let _ = app.engine.execute_merged("mix.insert_param", &json!({"track": tid.0, "slot": slot, "param": id, "value": value}), merge);
}

/// Folder for a plugin's user presets.
fn preset_dir(app: &SoundApp, plugin: &str) -> Option<std::path::PathBuf> {
    app.preset_dir.as_ref().map(|d| d.join(crate::preset_folder_name(plugin)))
}

/// Factory default plus user presets for a plugin insert; user presets need a desktop preset directory.
fn preset_menu(
    app: &mut SoundApp,
    ui: &mut Ui,
    tid: soundcraft_model::TrackId,
    slot: usize,
    info: &soundcraft_dsp::PluginInfo,
    ins: &soundcraft_model::Insert,
) {
    if ui.button(crate::localization::text("<factory default>")).clicked() {
        let defaults: serde_json::Map<String, serde_json::Value> = info.params.iter().map(|p| (p.id.to_string(), json!(p.default))).collect();
        let _ = app.run("mix.insert_params", json!({"track": tid.0, "slot": slot, "params": defaults, "preset": "<factory default>"}));
        ui.close();
    }
    let Some(dir) = preset_dir(app, info.id) else {
        ui.label(crate::localization::text("User presets need the desktop app."));
        return;
    };
    let mut names: Vec<String> = std::fs::read_dir(&dir)
        .map(|rd| rd.flatten().filter_map(|e| e.path().file_stem().and_then(std::ffi::OsStr::to_str).map(str::to_string)).collect())
        .unwrap_or_default();
    names.sort();
    for n in &names {
        if ui.button(n).clicked() {
            if let Ok(text) = std::fs::read_to_string(dir.join(format!("{n}.json")))
                && let Ok(v) = serde_json::from_str::<serde_json::Value>(&text)
            {
                // Old presets may carry parameters the plugin no longer exposes; drop them so recall succeeds.
                let params: serde_json::Map<String, serde_json::Value> = v
                    .get("params")
                    .and_then(serde_json::Value::as_object)
                    .into_iter()
                    .flatten()
                    .filter(|(k, val)| info.params.iter().any(|pi| pi.id == k.as_str()) && val.as_f64().is_some_and(f64::is_finite))
                    .map(|(k, val)| (k.clone(), val.clone()))
                    .collect();
                let _ = app.run("mix.insert_params", json!({"track": tid.0, "slot": slot, "params": params, "preset": n}));
            }
            ui.close();
        }
    }
    ui.separator();
    let key = egui::Id::unique(("preset_name", tid.0, slot));
    let mut name: String = ui.ctx().memory(|m| m.data.get_temp(key)).unwrap_or_else(|| format!("{} preset", info.name));
    ui.horizontal(|ui| {
        crate::widgets::named_text_field(
            ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0)),
            crate::localization::text("Preset name"),
        );
        if ui.button(crate::localization::text("Save")).clicked() {
            let clean = soundcraft_engine::io::sanitize_name(&name);
            let body = json!({"format": "soundcraft-plugin-preset", "plugin": info.id, "params": ins.params});
            let ok = std::fs::create_dir_all(&dir).is_ok() && std::fs::write(dir.join(format!("{clean}.json")), body.to_string()).is_ok();
            app.ui.status = if ok {
                crate::localized_format!("Saved preset {clean}", clean = clean)
            } else {
                crate::localization::text("Could not save the preset").into()
            };
            if ok {
                let _ = app.run("mix.insert_params", json!({"track": tid.0, "slot": slot, "params": {}, "preset": clean}));
            }
        }
    });
    ui.ctx().memory_mut(|m| m.data.insert_temp(key, name));
}

#[cfg(test)]
mod tests {
    use super::EqPlot;
    use egui::{Rect, pos2};

    fn plot() -> EqPlot {
        EqPlot { rect: Rect::from_min_max(pos2(0.0, 0.0), pos2(200.0, 100.0)), lo: 20f32.log10(), hi: 20_000f32.log10(), db: 24.0 }
    }

    /// A band handle sits where its frequency and gain are, and dragging maps back to them.
    #[test]
    fn the_curve_maps_frequency_and_gain_both_ways() {
        let p = plot();
        assert!(p.x(20.0).abs() < 0.01 && (p.x(20_000.0) - 200.0).abs() < 0.01);
        for hz in [40.0, 100.0, 1_000.0, 7_500.0] {
            assert!((p.freq(p.x(hz)) - hz).abs() < hz * 0.01, "{hz}");
        }
        // Gain is linear: 0 dB on the middle line, the ends at the edges.
        assert!((p.y(0.0) - 50.0).abs() < 0.01);
        assert!(p.y(24.0).abs() < 0.01 && (p.y(-24.0) - 100.0).abs() < 0.01);
        assert!((p.gain(p.y(-12.0)) + 12.0).abs() < 0.01);
        // Past the ends a drag stops at the edge rather than running away.
        assert_eq!(p.gain(-1000.0), 24.0);
        assert_eq!(p.gain(1000.0), -24.0);
        assert!((p.freq(-50.0) - 20.0).abs() < 0.01);
        assert!((p.freq(500.0) - 20_000.0).abs() < 1.0);
    }
}
