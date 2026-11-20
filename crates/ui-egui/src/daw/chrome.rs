//! The DAW bar, and the painted pieces the shell shares: the mark, the glyphs, pills and rows.

use super::{PRODUCT, Screen};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Shape, Stroke, StrokeKind, Ui, pos2, vec2};

pub const HEIGHT: f32 = 38.0;

/// The logo plate: the same blue as `assets/app-icon/icon.svg`, so the icon in the taskbar, the
/// window manager and this bar are one mark.
pub const MARK_BLUE: Color32 = Color32::from_rgb(0x3a, 0x7e, 0xd6);

/// The small line glyphs the shell paints. Drawn, so they need no bitmap and stay crisp.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Glyph {
    House,
    Wave,
    Play,
    Plus,
    Folder,
    Import,
    Sliders,
}

/// Draw the bar above the studio window.
pub fn bar(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Panel::top("daw_chrome")
        .exact_size(HEIGHT)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(12, 7)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let (mark_rect, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                mark(ui.painter(), mark_rect);
                ui.add_space(7.0);
                // Painted, not a label: the window's menu carries the accessible name, and two
                // controls called DAW would make both ambiguous to a screen reader and to tests.
                let (word, _) = ui.allocate_exact_size(vec2(34.0, 18.0), Sense::hover());
                ui.painter().text(pos2(word.min.x, word.center().y), Align2::LEFT_CENTER, PRODUCT, bold(13.5), t.text);
                ui.add_space(16.0);
                for screen in Screen::ALL {
                    if pill(ui, text(screen.label()), app.ui.daw.screen == screen, true).clicked() {
                        app.ui.daw.screen = screen;
                    }
                    ui.add_space(2.0);
                }
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill(ui, text("Mixer"), app.ui.daw.mixer_float, true).clicked() {
                        app.ui.daw.mixer_float = !app.ui.daw.mixer_float;
                    }
                    ui.add_space(12.0);
                    let dirty = if app.engine.is_dirty() { " *" } else { "" };
                    let name = format!("{}{dirty}", app.engine.session().name);
                    ui.label(RichText::new(name).font(regular(11.5)).color(t.text_dim));
                });
            });
        });
}

/// The DAW mark: a rounded plate with three level bars, the app icon in miniature.
pub fn mark(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, rect.width() * 0.26, MARK_BLUE);
    let unit = rect.width();
    let bar = (unit * 0.1).max(1.0);
    for (index, height) in [0.36_f32, 0.62, 0.46].into_iter().enumerate() {
        let center = pos2(rect.min.x + unit * (0.28 + 0.22 * index as f32), rect.center().y);
        painter.rect_filled(Rect::from_center_size(center, vec2(bar, unit * height)), bar * 0.4, Color32::WHITE);
    }
}

/// One stroke glyph, sized to `rect`.
pub fn draw_glyph(painter: &egui::Painter, rect: Rect, glyph: Glyph, color: Color32) {
    let stroke = Stroke::new(1.3, color);
    let (w, h) = (rect.width(), rect.height());
    let c = rect.center();
    match glyph {
        Glyph::House => {
            painter.add(Shape::line(vec![pos2(rect.min.x, c.y - h * 0.08), pos2(c.x, rect.min.y), pos2(rect.max.x, c.y - h * 0.08)], stroke));
            painter.line_segment([pos2(rect.min.x + w * 0.16, c.y - h * 0.02), pos2(rect.min.x + w * 0.16, rect.max.y)], stroke);
            painter.line_segment([pos2(rect.max.x - w * 0.16, c.y - h * 0.02), pos2(rect.max.x - w * 0.16, rect.max.y)], stroke);
            painter.line_segment([pos2(rect.min.x + w * 0.16, rect.max.y), pos2(rect.max.x - w * 0.16, rect.max.y)], stroke);
        }
        Glyph::Wave => {
            for (index, height) in [0.42_f32, 0.86, 0.62, 0.34].into_iter().enumerate() {
                let x = rect.min.x + w * (0.12 + 0.25 * index as f32);
                let half = h * height / 2.0;
                painter.line_segment([pos2(x, c.y - half), pos2(x, c.y + half)], Stroke::new(1.6, color));
            }
        }
        Glyph::Play => {
            let points =
                vec![pos2(rect.min.x + w * 0.22, rect.min.y + h * 0.08), pos2(rect.max.x, c.y), pos2(rect.min.x + w * 0.22, rect.max.y - h * 0.08)];
            painter.add(Shape::convex_polygon(points, color, Stroke::NONE));
        }
        Glyph::Plus => {
            painter.line_segment([pos2(rect.min.x + w * 0.15, c.y), pos2(rect.max.x - w * 0.15, c.y)], stroke);
            painter.line_segment([pos2(c.x, rect.min.y + h * 0.15), pos2(c.x, rect.max.y - h * 0.15)], stroke);
        }
        Glyph::Folder => {
            let body = Rect::from_min_max(pos2(rect.min.x, rect.min.y + h * 0.24), pos2(rect.max.x, rect.max.y));
            painter.rect_stroke(body, 2.0, stroke, StrokeKind::Middle);
            painter.line_segment([pos2(rect.min.x + w * 0.08, rect.min.y + h * 0.24), pos2(rect.min.x + w * 0.42, rect.min.y + h * 0.24)], stroke);
            painter.line_segment([pos2(rect.min.x + w * 0.42, rect.min.y + h * 0.24), pos2(rect.min.x + w * 0.5, rect.min.y + h * 0.08)], stroke);
        }
        Glyph::Import => {
            painter.line_segment([pos2(c.x, rect.min.y), pos2(c.x, rect.max.y - h * 0.36)], stroke);
            painter.line_segment([pos2(c.x, rect.max.y - h * 0.36), pos2(c.x - w * 0.2, rect.max.y - h * 0.58)], stroke);
            painter.line_segment([pos2(c.x, rect.max.y - h * 0.36), pos2(c.x + w * 0.2, rect.max.y - h * 0.58)], stroke);
            painter.line_segment([pos2(rect.min.x, rect.max.y), pos2(rect.max.x, rect.max.y)], stroke);
            painter.line_segment([pos2(rect.min.x, rect.max.y), pos2(rect.min.x, rect.max.y - h * 0.22)], stroke);
            painter.line_segment([pos2(rect.max.x, rect.max.y), pos2(rect.max.x, rect.max.y - h * 0.22)], stroke);
        }
        Glyph::Sliders => {
            for (level, knob) in [(0.28_f32, 0.68_f32), (0.5, 0.34), (0.72, 0.58)] {
                let y = rect.min.y + h * level;
                painter.line_segment([pos2(rect.min.x, y), pos2(rect.max.x, y)], Stroke::new(1.2, color));
                painter.circle_filled(pos2(rect.min.x + w * knob, y), 1.8, color);
            }
        }
    }
}

/// A quiet pill, as the reference's navigation uses: transparent until hovered, a hairline surface
/// when it is the active one. Disabled pills paint dimmer and cannot be clicked, so no control
/// looks live while doing nothing.
pub fn pill(ui: &mut Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let t = Tokens::current();
    let font = regular(12.0);
    let measured = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE).size();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(measured.x + 22.0, 24.0), sense);
    let hovered = enabled && response.hovered();
    let fill = if active {
        t.panel_bg2
    } else if hovered {
        t.button
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    if active {
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, t.border_light), StrokeKind::Inside);
    }
    let shown = if !enabled {
        t.text_dim.gamma_multiply(0.55)
    } else if active || hovered {
        t.text
    } else {
        t.text_dim
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, font, shown);
    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label.to_owned()));
    response
}

/// A quiet, full-width button. Painted here rather than taken from egui's widget so the label is
/// centred in the whole height: `add_sized` justifies the widget and leaves its text at the top.
pub fn wide_button(ui: &mut Ui, width: f32, height: f32, label: &str) -> egui::Response {
    let t = Tokens::current();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let fill = if response.hovered() { t.button_hi } else { t.button };
    ui.painter().rect_filled(rect, 8.0, fill);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let color = if response.hovered() { t.text } else { t.text.lerp_to_gamma(t.text_dim, 0.35) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, regular(12.0), color);
    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label.to_owned()));
    response
}

/// A full-width clickable row used by the Home and Live lists.
pub fn row(ui: &mut Ui, height: f32, selected: bool) -> (Rect, egui::Response) {
    let t = Tokens::current();
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let fill = if selected {
        t.row_selected
    } else if response.hovered() {
        t.panel_bg2
    } else {
        t.panel_bg
    };
    ui.painter().rect_filled(rect, 12.0, fill);
    ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0, t.border), StrokeKind::Inside);
    (rect, response)
}

/// Text in a [`row`], `x` from its left edge.
pub fn cell_left(painter: &egui::Painter, rect: Rect, x: f32, text_value: &str, font: FontId, color: Color32) {
    painter.text(pos2(rect.min.x + x, rect.center().y), Align2::LEFT_CENTER, text_value, font, color);
}

/// Text in a [`row`], `x` from its right edge.
pub fn cell_right(painter: &egui::Painter, rect: Rect, x: f32, text_value: &str, font: FontId, color: Color32) {
    painter.text(pos2(rect.max.x - x, rect.center().y), Align2::RIGHT_CENTER, text_value, font, color);
}

/// A one-pixel rule across the UI at the cursor, in the shell's hairline colour.
pub fn hairline(ui: &mut Ui) {
    let t = Tokens::current();
    let rect = ui.max_rect();
    ui.painter().hline(rect.x_range(), ui.cursor().min.y, Stroke::new(1.0, t.border));
    ui.add_space(1.0);
}
