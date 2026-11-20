//! The Home screen: start or reopen a project, then choose a mode.

use super::Screen;
use super::chrome::{caption, cell, mark, row};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Layout, RichText, Sense, Ui, vec2};

/// The width of the content column, so the screen reads well on a wide monitor.
const COLUMN: f32 = 720.0;
const MAX_RECENT: usize = 8;

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    // Only the area below the menu bar: the root Ui's `max_rect` still starts at the window's top
    // edge, and painting that would hide the menu bar.
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.window_bg);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(30.0);
        ui.allocate_ui_with_layout(vec2(ui.available_width(), 0.0), Layout::top_down(Align::Center), |ui| {
            ui.allocate_ui_with_layout(vec2(COLUMN, 0.0), Layout::top_down(Align::Center), |ui| {
                header(ui);
                ui.add_space(22.0);
                actions(app, ui);
                ui.add_space(26.0);
                ui.allocate_ui_with_layout(vec2(COLUMN, 0.0), Layout::top_down(Align::Min), |ui| {
                    recent(app, ui);
                    ui.add_space(24.0);
                    modes(app, ui);
                });
                ui.add_space(26.0);
                let version = format!("{} {}", super::PRODUCT, env!("CARGO_PKG_VERSION"));
                ui.label(RichText::new(version).font(regular(10.5)).color(t.text_dim));
                ui.add_space(20.0);
            });
        });
    });
}

fn header(ui: &mut Ui) {
    let t = Tokens::current();
    let (rect, _) = ui.allocate_exact_size(vec2(48.0, 48.0), Sense::hover());
    mark(ui.painter(), rect);
    ui.add_space(10.0);
    ui.label(RichText::new(super::PRODUCT).font(bold(30.0)).color(t.text));
    ui.add_space(2.0);
    ui.label(RichText::new(text("Studio and stage, one session")).font(regular(13.0)).color(t.text_dim));
}

fn actions(app: &mut SoundApp, ui: &mut Ui) {
    ui.allocate_ui_with_layout(vec2(400.0, 40.0), Layout::left_to_right(Align::Center), |ui| {
        if ui.add_sized(vec2(190.0, 38.0), egui::Button::new(RichText::new(text("New Project")).size(14.0))).clicked() {
            let _ = app.dialogs.open_for_command(&app.engine, "session.new");
        }
        ui.add_space(10.0);
        if ui.add_sized(vec2(190.0, 38.0), egui::Button::new(RichText::new(text("Open Project…")).size(14.0))).clicked() {
            let _ = app.dialogs.open_for_command(&app.engine, "session.open");
        }
    });
}

fn recent(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    caption(ui, "Recent Projects");
    ui.add_space(6.0);
    let paths: Vec<String> = app.ui.recent_sessions.iter().take(MAX_RECENT).cloned().collect();
    if paths.is_empty() {
        ui.label(
            RichText::new(text("No projects yet. Create one with New Project, or drop a session file on the window."))
                .font(regular(12.0))
                .color(t.text_dim),
        );
        return;
    }
    let mut open: Option<String> = None;
    for path in paths {
        let file = std::path::Path::new(&path);
        let name = file.file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().to_string());
        let dir = file.parent().map(|d| d.display().to_string()).unwrap_or_default();
        let (rect, response) = row(ui, 34.0, false);
        cell(ui, rect, 10.0, Align2::LEFT_CENTER, &name, regular(13.0), t.text);
        cell(ui, rect, 10.0, Align2::RIGHT_CENTER, &dir, regular(11.0), t.text_dim);
        if response.clicked() {
            open = Some(path);
        }
        ui.add_space(2.0);
    }
    if let Some(path) = open {
        crate::dialogs::open_path(app, std::path::Path::new(&path));
    }
}

fn modes(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    caption(ui, "Modes");
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        for (screen, blurb) in [(Screen::Studio, "Record, edit and mix a project"), (Screen::Live, "Play a setlist, one song at a time")] {
            ui.vertical(|ui| {
                let button = egui::Button::new(RichText::new(text(screen.label())).size(13.5)).min_size(vec2(140.0, 28.0));
                if ui.add(button).clicked() {
                    app.ui.daw.screen = screen;
                }
                ui.label(RichText::new(text(blurb)).font(regular(11.0)).color(t.text_dim));
            });
            ui.add_space(28.0);
        }
    });
}
