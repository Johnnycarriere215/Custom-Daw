//! The guided tutorial: a replayable tour of the app that dims the window, outlines the part of
//! the interface each step talks about, and shows a short card with Back and Next.
//!
//! Other modules record where their controls were drawn with [`mark`]; the tutorial reads those
//! rectangles back with [`rect_of`] and highlights them on the next frame.

use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Color32, Key, Modifiers, Order, Rect, RichText, Stroke, pos2, vec2};
use std::collections::HashMap;

/// Where the tutorial is and whether it is open. Kept while the app runs, so closing and opening
/// the tutorial starts it again from the first step.
#[derive(Debug, Clone, Copy, Default)]
pub struct TutorialState {
    pub open: bool,
    pub step: usize,
}

struct Step {
    title: &'static str,
    body: &'static str,
    /// The recorded rectangle to highlight, if any.
    target: Option<&'static str>,
    /// A command an "Open" button runs so the user can try the screen right away.
    action: Option<&'static str>,
}

const STEPS: &[Step] = &[
    Step {
        title: "Welcome to SoundCraft",
        body: "This short tour shows you around the studio. Use Back and Next below or the arrow keys. Open it again any time with the Tutorial button in the top bar.",
        target: None,
        action: None,
    },
    Step {
        title: "The top bar",
        body: "Home, Studio and Live switch screens. Your session name is on the right, and the panel buttons open the Playlist, Piano Roll, Channel Rack, Mixer, Browser and Collaborate.",
        target: Some("top_bar"),
        action: None,
    },
    Step {
        title: "Playlist",
        body: "Playlist opens the Edit window: tracks on the left, clips and audio on the timeline. Click to select, drag to move, and trim from the clip edges.",
        target: Some("btn_playlist"),
        action: Some("window.edit"),
    },
    Step {
        title: "Channel Rack",
        body: "Channel Rack shows the track list. Add audio, instrument and drum tracks here, and set mute, solo and volume. The + button adds a track.",
        target: Some("btn_channel_rack"),
        action: Some("window.track_list"),
    },
    Step {
        title: "Transport and tempo",
        body: "The Studio toolbar holds the transport keys, the position readout and the tempo. Press Space to play or stop.",
        target: Some("toolbar"),
        action: None,
    },
    Step {
        title: "Piano Roll",
        body: "Piano Roll opens the MIDI editor for the selected instrument or drum track. Draw notes, change pitches, and build drum steps on the grid.",
        target: Some("btn_piano_roll"),
        action: Some("window.midi_editor"),
    },
    Step {
        title: "Mixer",
        body: "Mixer shows every track as a channel strip with inserts, sends, pan, fader and meter.",
        target: Some("btn_mixer"),
        action: Some("window.mix"),
    },
    Step {
        title: "Sounds browser",
        body: "Browser opens the sound library. Starter Sounds are already there: an 808 drum kit, Butter Strings and synths. Preview a sound, add it as a track, or build an 808 kit in one click.",
        target: Some("btn_browser"),
        action: Some("library.open"),
    },
    Step {
        title: "Working together",
        body: "Collaborate hosts or joins a shared session. The host gets a join code; friends edit the same song and hear live audio.",
        target: Some("btn_collaborate"),
        action: Some("window.collaboration"),
    },
    Step {
        title: "Save your work",
        body: "The disc button saves the session; the arrows undo and redo. The Tutorial (?) button opens this tour again whenever you want.",
        target: Some("btn_save"),
        action: None,
    },
    Step {
        title: "You are ready",
        body: "Add a track, pick an 808 kit or Butter Strings from the Browser, and press Play. Come back to this tutorial any time.",
        target: None,
        action: None,
    },
];

fn rects_id() -> egui::Id {
    egui::Id::unique("tutorial_rects")
}

/// Record where a control was drawn this frame, for a tutorial step to highlight.
pub fn mark(ctx: &egui::Context, name: &'static str, rect: Rect) {
    ctx.data_mut(|d| {
        let mut map = d.get_temp::<HashMap<&'static str, Rect>>(rects_id()).unwrap_or_default();
        map.insert(name, rect);
        d.insert_temp(rects_id(), map);
    });
}

/// The rectangle recorded for `name` on the last frame.
pub fn rect_of(ctx: &egui::Context, name: &'static str) -> Option<Rect> {
    ctx.data(|d| d.get_temp::<HashMap<&'static str, Rect>>(rects_id()).and_then(|m| m.get(name).copied()))
}

/// Draw the tutorial overlay and card when it is open. Call after all other windows.
pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    if !app.tutorial.open {
        return;
    }
    ctx.request_repaint();
    let total = STEPS.len();
    if app.tutorial.step >= total {
        app.tutorial.step = total - 1;
    }
    // Keyboard: arrow keys move between steps and Escape closes the tour.
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        app.tutorial.open = false;
        return;
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowRight) || i.consume_key(Modifiers::NONE, Key::ArrowDown)) {
        app.tutorial.step = (app.tutorial.step + 1).min(total - 1);
    }
    if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::ArrowLeft) || i.consume_key(Modifiers::NONE, Key::ArrowUp)) {
        app.tutorial.step = app.tutorial.step.saturating_sub(1);
    }
    let index = app.tutorial.step;
    let step = STEPS.get(index);
    let t = Tokens::current();
    let screen = ctx.content_rect();
    let accent = Color32::from_rgb(0xF6, 0x99, 0x44);
    let pulse = 0.5 + 0.5 * (ctx.input(|i| i.time) * 3.0).sin() as f32;
    let highlight = step.and_then(|s| s.target).and_then(|name| rect_of(ctx, name)).map(|r| r.expand(3.0).intersect(screen));

    // Dim everything except the highlighted control.
    egui::Area::new(egui::Id::unique("tutorial_dim")).order(Order::Foreground).fixed_pos(screen.min).interactable(false).show(ctx, |ui| {
        let p = ui.painter();
        let dim = Color32::from_black_alpha(120);
        match highlight {
            Some(h) => {
                let top = Rect::from_min_max(screen.min, pos2(screen.max.x, h.min.y));
                let bottom = Rect::from_min_max(pos2(screen.min.x, h.max.y), screen.max);
                let left = Rect::from_min_max(pos2(screen.min.x, h.min.y), pos2(h.min.x, h.max.y));
                let right = Rect::from_min_max(pos2(h.max.x, h.min.y), pos2(screen.max.x, h.max.y));
                for r in [top, bottom, left, right] {
                    if r.is_positive() {
                        p.rect_filled(r, 0.0, dim);
                    }
                }
                p.rect_filled(h, 8.0, Color32::from_rgba_unmultiplied(246, 153, 68, 24));
                p.rect_stroke(h, 8.0, Stroke::new(2.0 + pulse * 1.5, accent), egui::StrokeKind::Outside);
            }
            None => {
                p.rect_filled(screen, 0.0, dim);
            }
        }
    });

    // The card, placed next to the highlight when there is room, otherwise near the bottom.
    let card_w = 390.0f32;
    let pos = match highlight {
        Some(h) => {
            let x = (h.center().x - card_w * 0.5).clamp(screen.min.x + 12.0, (screen.max.x - card_w - 12.0).max(screen.min.x + 12.0));
            let below = h.max.y + 14.0;
            let y = if below + 240.0 < screen.max.y { below } else { (h.min.y - 250.0).max(screen.min.y + 48.0) };
            pos2(x, y)
        }
        None => pos2((screen.center().x - card_w * 0.5).max(screen.min.x + 12.0), (screen.center().y - 120.0).max(screen.min.y + 48.0)),
    };
    let mut close = false;
    let mut goto: Option<usize> = None;
    let mut run: Option<&'static str> = None;
    egui::Area::new(egui::Id::unique("tutorial_card")).order(Order::Foreground).fixed_pos(pos).show(ctx, |ui| {
        ui.set_max_width(card_w);
        egui::Frame::NONE.fill(t.panel_bg).stroke(Stroke::new(1.5, accent)).corner_radius(12.0).inner_margin(16.0).show(ui, |ui| {
            ui.set_width(card_w - 32.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(text("Tutorial")).font(bold(11.0)).color(accent));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(format!("{} / {}", index + 1, total)).font(regular(11.0)).color(t.text_dim));
                });
            });
            if let Some(step) = step {
                ui.add_space(4.0);
                ui.label(RichText::new(text(step.title)).font(bold(16.0)).color(t.text));
                ui.add_space(4.0);
                ui.label(RichText::new(text(step.body)).font(regular(12.5)).color(t.text));
                if step.action.is_some() {
                    ui.add_space(6.0);
                    if ui.button(RichText::new(text("Open it")).font(bold(12.0))).clicked() {
                        run = step.action;
                    }
                }
            }
            ui.add_space(10.0);
            // Progress dots: filled for done, a ring for the current step, dim for the rest.
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                for i in 0..total {
                    let (r, _) = ui.allocate_exact_size(vec2(7.0, 7.0), egui::Sense::hover());
                    if i == index {
                        ui.painter().circle_stroke(r.center(), 3.0, Stroke::new(1.4, accent));
                    } else {
                        ui.painter().circle_filled(r.center(), 2.4, if i < index { accent } else { t.border_light });
                    }
                }
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(index > 0, egui::Button::new(text("Back"))).clicked() {
                    goto = Some(index.saturating_sub(1));
                }
                if index + 1 < total {
                    if ui.button(RichText::new(text("Next")).font(bold(12.0))).clicked() {
                        goto = Some(index + 1);
                    }
                } else if ui.button(RichText::new(text("Replay")).font(bold(12.0))).clicked() {
                    goto = Some(0);
                }
                if ui.button(text("Close")).clicked() {
                    close = true;
                }
                if index + 1 < total {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(text("Skip tour")).clicked() {
                            close = true;
                        }
                    });
                }
            });
        });
    });
    if let Some(next) = goto {
        app.tutorial.step = next;
    }
    if let Some(command) = run {
        if command == "library.open" {
            app.library.open = true;
        } else {
            let _ = app.run(command, serde_json::json!({}));
            if command == "window.track_list" || command == "window.edit" {
                app.ui.daw.screen = crate::daw::Screen::Studio;
            }
        }
    }
    if close {
        app.tutorial.open = false;
    }
}

/// Open the tutorial at the first step (used by the command and the top-bar button).
pub fn start(app: &mut SoundApp) {
    app.tutorial.open = true;
    app.tutorial.step = 0;
}
