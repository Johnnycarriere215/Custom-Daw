//! Window menu extras: the Renderer (speaker layout of the main output with live levels and the
//! object tracks' positions), UI Customization, and auto-updating the active window configuration.

use crate::SoundApp;
use crate::theme::{Tokens, bold, regular};
use egui::{Align2, Rect, Sense, Stroke, pos2, vec2};
use serde_json::{Value, json};
use soundcraft_model::{Speaker, TrackKind};

/// How often an auto-updating configuration is refreshed (seconds).
const AUTO_UPDATE_SECS: f64 = 2.0;

#[derive(Debug, Clone)]
pub struct ExtraState {
    pub show_renderer: bool,
    pub show_ui_customization: bool,
    pub auto_update_config: bool,
    pub ui_scale: f32,
    pub tooltips: bool,
    /// The filter in the Keyboard Shortcuts window, kept while the app runs.
    pub shortcut_search: String,
    /// Whether the Appearance window should focus the current theme card when it next draws.
    pub theme_focus: bool,
    /// The pointer position in the new points, to report on the frame after a scale change.
    pub pointer_fix: Option<egui::Pos2>,
    last_auto_update: f64,
    applied: Option<(f32, bool)>,
}

impl Default for ExtraState {
    fn default() -> Self {
        Self {
            show_renderer: false,
            show_ui_customization: false,
            auto_update_config: false,
            ui_scale: 1.0,
            tooltips: true,
            shortcut_search: String::new(),
            theme_focus: false,
            pointer_fix: None,
            last_auto_update: 0.0,
            applied: None,
        }
    }
}

/// UI commands handled here (`window.renderer`, `window.ui_customization`, `window.config_auto_update`).
pub fn run(app: &mut SoundApp, id: &str, p: &Value) -> Option<Value> {
    let flag = |v: &mut bool| {
        *v = p.get("value").and_then(Value::as_bool).unwrap_or(!*v);
        json!({"value": *v})
    };
    Some(match id {
        "window.renderer" => flag(&mut app.extra.show_renderer),
        "window.ui_customization" => {
            let v = flag(&mut app.extra.show_ui_customization);
            if app.extra.show_ui_customization {
                app.extra.theme_focus = true;
            }
            v
        }
        "window.config_auto_update" => flag(&mut app.extra.auto_update_config),
        _ => return None,
    })
}

pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    auto_update(app, ctx);
    renderer(app, ctx);
    ui_customization(app, ctx);
    apply_customization(app, ctx);
}

fn apply_customization(app: &mut SoundApp, ctx: &egui::Context) {
    let reduce = match app.ui.reduce_visual_effects {
        crate::preferences::ReduceVisualEffects::Never => false,
        crate::preferences::ReduceVisualEffects::Playback => app.is_playing(),
        crate::preferences::ReduceVisualEffects::Always => true,
    };
    let want = (app.extra.ui_scale.clamp(0.75, 2.0), reduce);
    // Rescaling mid-drag would move the Interface scale slider out from under the pointer.
    if app.extra.applied == Some(want) || ctx.input(|i| i.pointer.any_down()) {
        return;
    }
    // Only touch the zoom once the user has changed it, so platform scaling stays untouched.
    if app.extra.applied.is_some() || (want.0 - 1.0).abs() > f32::EPSILON {
        let old = ctx.zoom_factor();
        ctx.set_zoom_factor(want.0);
        // egui keeps the pointer in the old points after a zoom change, so the next click would
        // land by the ratio of the scales until the mouse moved. Re-send the pointer in the new
        // points on the next frame (see `SoundApp::raw_input_hook`).
        if let Some(pos) = ctx.input(|i| i.pointer.latest_pos()) {
            app.extra.pointer_fix = Some(pos * (old / want.0));
        }
    }
    ctx.global_style_mut(|s| s.animation_time = if want.1 { 0.0 } else { 1.0 / 12.0 });
    app.extra.applied = Some(want);
}

fn auto_update(app: &mut SoundApp, ctx: &egui::Context) {
    if !app.extra.auto_update_config || app.ui.configurations.is_empty() {
        return;
    }
    let now = ctx.input(|i| i.time);
    if now - app.extra.last_auto_update >= AUTO_UPDATE_SECS {
        app.extra.last_auto_update = now;
        let _ = crate::menus::run_ui_command(app, "window.config_update", &json!({}));
    }
}

fn renderer(app: &mut SoundApp, ctx: &egui::Context) {
    let mut open = app.extra.show_renderer;
    if !open {
        return;
    }
    let t = Tokens::current();
    let fmt = app.engine.session().main_format();
    let peaks: Vec<f32> = if app.player.is_some() { app.meter_snapshot.main.peaks.clone() } else { Vec::new() };
    let objects: Vec<(String, f32, f32, f32)> = app
        .engine
        .session()
        .tracks
        .iter()
        .filter(|tr| tr.kind != TrackKind::Master && app.engine.session().edit.flag(&format!("object.{}", tr.id.0)))
        .map(|tr| {
            let sp = tr.mixer.surround.unwrap_or_default();
            (tr.name.clone(), sp.x, sp.y, sp.z)
        })
        .collect();
    egui::Window::new(egui::RichText::new(crate::localization::text("Renderer")).font(bold(13.0)))
        .id(egui::Id::unique("Renderer"))
        .open(&mut open)
        .default_size(vec2(380.0, 440.0))
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(egui::RichText::new(crate::localized_format!("Main output: {}", fmt.label())).font(regular(11.0)).color(t.text));
            let side = ui.available_width().min(360.0);
            let (r, _) = ui.allocate_exact_size(vec2(side, side), Sense::hover());
            let p = ui.painter_at(r);
            p.rect_filled(r, 6.0, t.counter_bg);
            let c = r.center();
            let rad = side * 0.40;
            p.circle_stroke(c, rad, Stroke::new(1.0, t.border));
            p.circle_stroke(c, rad * 0.55, Stroke::new(1.0, t.grid_line));
            p.text(pos2(c.x, r.min.y + 8.0), Align2::CENTER_TOP, crate::localization::text("front"), regular(9.0), t.text_dim);
            for (i, sp) in fmt.speakers().iter().enumerate() {
                let level = peaks.get(i).copied().unwrap_or(0.0).clamp(0.0, 1.0);
                let ring = if sp.is_height() { rad * 0.55 } else { rad };
                let a = sp.azimuth().to_radians();
                let pos = if *sp == Speaker::Lfe { pos2(c.x, c.y + rad * 0.2) } else { pos2(c.x + ring * a.sin(), c.y - ring * a.cos()) };
                let glow = t.meter_green.gamma_multiply(0.25 + level * 0.75);
                p.circle_filled(pos, 9.0 + level * 6.0, glow);
                p.circle_stroke(pos, 9.0, Stroke::new(1.0, t.text_dim));
                p.text(pos, Align2::CENTER_CENTER, format!("{sp:?}"), bold(8.0), t.text);
            }
            for (name, x, y, z) in &objects {
                let pos = pos2(c.x + x.clamp(-1.0, 1.0) * rad, c.y - y.clamp(-1.0, 1.0) * rad);
                p.circle_filled(pos, 5.0 + z.clamp(0.0, 1.0) * 3.0, t.solo);
                p.text(pos2(pos.x + 8.0, pos.y), Align2::LEFT_CENTER, name, regular(9.0), t.solo.lerp_to_gamma(t.text, 0.35));
            }
            ui.add_space(4.0);
            if objects.is_empty() {
                ui.label(
                    egui::RichText::new(crate::localization::text(
                        "No object tracks. Use the Object view in the Mix window to route tracks as objects.",
                    ))
                    .small()
                    .color(t.text_dim),
                );
            } else {
                ui.label(egui::RichText::new(crate::localized_format!("{} object track(s)", objects.len())).small().color(t.text_dim));
            }
        });
    app.extra.show_renderer = open;
}

/// Appearance window: interface scale, reduce visual effects, theme, language, auto-update configuration and Reset.
fn ui_customization(app: &mut SoundApp, ctx: &egui::Context) {
    let mut open = app.extra.show_ui_customization;
    if !open {
        return;
    }
    let language = app.ui.language;
    egui::Window::new(egui::RichText::new(crate::localization::text("Appearance")).font(bold(13.0)))
        .id(egui::Id::unique("Appearance"))
        .open(&mut open)
        .default_size(vec2(360.0, 320.0))
        .resizable(false)
        .show(ctx, |ui| {
            // Each control carries its own visible label, which is also its accessible name. A
            // label in a neighbouring grid cell is only painted text: a screen reader (and the
            // kittest accessibility check) would see an unnamed slider, checkbox or combo box.
            ui.add(
                egui::Slider::new(&mut app.extra.ui_scale, 0.75..=2.0)
                    .step_by(0.05)
                    .custom_formatter(|v, _| format!("{:.0} %", v * 100.0))
                    .text(crate::localization::text("Interface scale")),
            );
            let mut chosen_effects = None;
            craft_ui::ComboBox::from_label(crate::localization::text("Reduce visual effects"))
                .selected_text(crate::localization::text(app.ui.reduce_visual_effects.label()))
                .show_ui(ui, |ui| {
                    for mode in crate::preferences::ReduceVisualEffects::ALL {
                        if ui.selectable_label(app.ui.reduce_visual_effects == mode, crate::localization::text(mode.label())).clicked() {
                            chosen_effects = Some(mode);
                        }
                    }
                });
            if let Some(mode) = chosen_effects {
                let _ = app.run("ui.reduce_visual_effects", json!({"mode": mode.id()}));
            }
            let mut selected_language = None;
            craft_ui::ComboBox::from_label(crate::localization::text("Language"))
                .selected_text(crate::localization::text(language.native_name()))
                .show_ui(ui, |ui| {
                    for choice in crate::localization::Language::ALL {
                        if ui.selectable_label(language == choice, crate::localization::text(choice.native_name())).clicked() {
                            selected_language = Some(choice);
                        }
                    }
                });
            if let Some(choice) = selected_language {
                let _ = app.run("ui.language", json!({"language": choice.id()}));
            }
            // Each theme shows its own panel colour and accent, so the choice is made by eye. The
            // arrow keys walk the cards, so the palette can be changed without a mouse.
            ui.label(crate::localization::text("Theme"));
            let mut chosen = None;
            let mut cards = Vec::new();
            ui.horizontal_wrapped(|ui| {
                for mode in crate::theme::ThemeMode::ALL {
                    let preview = crate::theme::palette_for(ctx, mode).tokens();
                    let (rect, _) = ui.allocate_exact_size(vec2(104.0, 38.0), Sense::hover());
                    let id = egui::Id::unique(("theme_card", mode.id()));
                    let response = ui.interact(rect, id, Sense::click());
                    let selected = app.ui.theme == mode;
                    let paint = ui.painter();
                    paint.rect_filled(rect, 8.0, preview.panel_bg);
                    paint.rect_filled(Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(4.0, rect.height() - 2.0)), 2.0, preview.accent);
                    let ring = if selected {
                        Stroke::new(2.0, preview.accent)
                    } else if response.hovered() {
                        Stroke::new(1.0, preview.border_light)
                    } else {
                        Stroke::new(1.0, preview.border)
                    };
                    paint.rect_stroke(rect, 8.0, ring, egui::StrokeKind::Inside);
                    let label = crate::localization::text(mode.label());
                    paint.text(pos2(rect.min.x + 14.0, rect.center().y), Align2::LEFT_CENTER, label, bold(10.5), preview.text);
                    // A real button in the accessibility tree, so Tab and the arrow keys reach it.
                    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, label));
                    if response.clicked() {
                        chosen = Some(mode);
                    }
                    cards.push(id);
                }
            });
            // Opening the window puts the keyboard on the current theme, so the arrow keys switch
            // themes straight away.
            if std::mem::take(&mut app.extra.theme_focus) {
                let current = egui::Id::unique(("theme_card", app.ui.theme.id()));
                let card = if cards.contains(&current) { current } else { cards.first().copied().unwrap_or(current) };
                ui.memory_mut(|m| m.request_focus(card));
            }
            // The arrows walk the palette itself, wrapping at either end: the window can be used
            // from the keyboard without depending on where egui puts the focus ring.
            let (left, right) = ui.input(|i| {
                (
                    i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowUp),
                    i.key_pressed(egui::Key::ArrowRight) || i.key_pressed(egui::Key::ArrowDown),
                )
            });
            // A dropdown uses the arrows itself: leave them to the open menu.
            if (left || right) && !ui.ctx().any_popup_open() {
                let all = crate::theme::ThemeMode::ALL;
                let at = all.iter().position(|mode| *mode == app.ui.theme).unwrap_or(0);
                let to = (at as isize + if right { 1 } else { -1 }).rem_euclid(all.len() as isize) as usize;
                if let Some(card) = cards.get(to).copied() {
                    ui.memory_mut(|m| m.request_focus(card));
                }
                chosen = Some(all[to]);
            }
            if let Some(mode) = chosen {
                let _ = app.run("ui.theme", json!({"mode": mode.id()}));
            }
            crate::widgets::checkbox(ui, &mut app.extra.auto_update_config, crate::localization::text("Auto-update configuration"));
            ui.add_space(4.0);
            if ui.button(crate::localization::text("Reset")).clicked() {
                app.extra.ui_scale = 1.0;
                let _ = app.run("ui.reduce_visual_effects", json!({"mode": "never"}));
                let _ = app.run("ui.theme", json!({"mode": crate::theme::ThemeMode::default().id()}));
            }
        });
    app.extra.show_ui_customization = open;
}
