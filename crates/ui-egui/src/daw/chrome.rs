//! The DAW bar above the studio window: the mark, the three screens, the project name and the
//! floating Mixer's switch.

use super::{PRODUCT, Screen};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Color32, Layout, Rect, RichText, Sense, Ui, pos2, vec2};

pub const HEIGHT: f32 = 34.0;

/// Draw the bar. It sits above the Edit and Mix windows so the same three screens are always one
/// click away, whichever studio window is in front.
pub fn bar(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Panel::top("daw_chrome").exact_size(HEIGHT).frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(10, 4))).show(
        ui,
        |ui| {
            ui.horizontal_centered(|ui| {
                let (mark_rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                mark(ui.painter(), mark_rect);
                ui.add_space(6.0);
                // Painted, not a label: the window's menu carries the accessible name, and two
                // buttons called DAW would make both ambiguous to a screen reader and to tests.
                let (word, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                ui.painter().text(pos2(word.min.x, word.center().y), Align2::LEFT_CENTER, PRODUCT, bold(13.5), t.text);
                ui.add_space(8.0);
                ui.separator();
                for screen in Screen::ALL {
                    let active = app.ui.daw.screen == screen;
                    if ui.selectable_label(active, RichText::new(text(screen.label())).size(12.0)).clicked() {
                        app.ui.daw.screen = screen;
                        ui.ctx().request_repaint();
                    }
                }
                ui.separator();
                let name = app.engine.session().name.clone();
                let dirty = if app.engine.is_dirty() { " *" } else { "" };
                ui.label(RichText::new(format!("{name}{dirty}")).font(regular(12.5)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let floating = app.ui.daw.mixer_float;
                    if ui.selectable_label(floating, RichText::new(text("Mixer")).size(12.0)).clicked() {
                        app.ui.daw.mixer_float = !floating;
                    }
                });
            });
        },
    );
}

/// The DAW mark: a rounded plate with three level bars. Drawn, so it stays crisp at any size and
/// needs no bitmap asset.
pub fn mark(painter: &egui::Painter, rect: Rect) {
    let t = Tokens::current();
    painter.rect_filled(rect, rect.width() * 0.26, t.accent);
    let unit = rect.width();
    let bar = (unit * 0.1).max(1.0);
    for (index, height) in [0.36_f32, 0.62, 0.46].into_iter().enumerate() {
        let center = pos2(rect.min.x + unit * (0.28 + 0.22 * index as f32), rect.center().y);
        painter.rect_filled(Rect::from_center_size(center, vec2(bar, unit * height)), bar * 0.4, Color32::WHITE);
    }
}

/// A dim caption above a group of things (RECENT PROJECTS, MODES).
pub fn caption(ui: &mut Ui, label: &str) {
    let t = Tokens::current();
    ui.label(RichText::new(text(label).to_uppercase()).font(bold(10.5)).color(t.section_label));
}

/// A full-width clickable row used by the Home and Live lists. Returns true when clicked.
pub fn row(ui: &mut Ui, height: f32, selected: bool) -> (Rect, egui::Response) {
    let t = Tokens::current();
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let fill = if selected {
        t.accent_dark
    } else if response.hovered() {
        t.panel_bg2
    } else {
        t.panel_bg
    };
    ui.painter().rect_filled(rect, 3.0, fill);
    ui.painter().rect_stroke(rect, 3.0, egui::Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    (rect, response)
}

/// One text cell inside a [`row`].
pub fn cell(ui: &Ui, rect: Rect, x: f32, anchor: Align2, text_value: &str, font: egui::FontId, color: Color32) {
    let y = rect.center().y;
    let x = if anchor == Align2::RIGHT_CENTER { rect.max.x - x } else { rect.min.x + x };
    ui.painter().text(pos2(x, y), anchor, text_value, font, color);
}
