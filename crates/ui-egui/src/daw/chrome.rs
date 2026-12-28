//! The DAW bar, and the painted pieces the shell shares: the mark, the glyphs, pills and rows.

use super::{PRODUCT, Screen};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Color32, FontId, Layout, Rect, RichText, Sense, Stroke, StrokeKind, Ui, pos2, vec2};

pub const HEIGHT: f32 = 46.0;
/// Height when the bar wraps onto two rows at narrow window widths.
pub const STACKED_HEIGHT: f32 = 82.0;

/// The logo plate: FL-style amber, with a white sound wave, so the taskbar icon and this bar are
/// one mark.
pub const MARK_AMBER: Color32 = Color32::from_rgb(0xF2, 0x8C, 0x2B);

// Panel button tints: each panel has its own colour, as FL Studio's toolbar does.
const TINT_PLAYLIST: Color32 = Color32::from_rgb(0xF6, 0x99, 0x44);
const TINT_PIANO: Color32 = Color32::from_rgb(0x62, 0xB6, 0xF2);
const TINT_CHANNELS: Color32 = Color32::from_rgb(0x6C, 0xC7, 0x7C);
const TINT_MIXER: Color32 = Color32::from_rgb(0xE8, 0xC2, 0x54);
const TINT_BROWSER: Color32 = Color32::from_rgb(0x52, 0xC7, 0xBE);
const TINT_COLLAB: Color32 = Color32::from_rgb(0xEE, 0x82, 0xB0);
const TINT_HELP: Color32 = Color32::from_rgb(0xE3, 0x9B, 0x5A);
const TINT_UPDATE: Color32 = Color32::from_rgb(0x8B, 0xD4, 0x50);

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

/// Width of one [`pill`] with `label`.
fn pill_width(ui: &Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.to_owned(), regular(12.5), Color32::WHITE).size().x + 26.0
}

/// Width of one [`tile`] (icon and label) with `label`.
fn tile_width(ui: &Ui, label: &str) -> f32 {
    ui.painter().layout_no_wrap(label.to_owned(), regular(12.5), Color32::WHITE).size().x + 8.0 + 16.0 + 4.0 + 8.0
}

/// Paint the bar in one row when the window is wide enough, and on two rows when it is not, so
/// the left tools and the right panel buttons never draw over each other.
fn stacked(app: &SoundApp, ui: &Ui) -> bool {
    // The window width in points, not this layout's remaining width: the bar sits at the top of
    // the window and must wrap when the window itself is narrower than its two groups together.
    let inner = ui.ctx().content_rect().width() - 32.0;
    let mut left = 28.0 + 10.0 + 44.0 + 18.0;
    for screen in Screen::ALL {
        left += tile_width(ui, text(screen.label())) + 4.0;
    }
    left += 12.0 + 36.0 + 36.0 + tile_width(ui, text("Save Session")) + 8.0;
    if app.ui.daw.screen == Screen::Studio {
        left += pill_width(ui, text("Add effect")) + 4.0;
    }
    let mut right = tile_width(ui, text("Tutorial"))
        + 12.0
        + 10.0
        + ui.painter().layout_no_wrap(app.engine.session().name.clone(), regular(12.5), Color32::WHITE).size().x;
    for label in ["Update", "Collaborate", "Browser", "Mixer", "Channel Rack", "Piano Roll", "Keyboard", "Playlist"] {
        right += tile_width(ui, text(label)) + 8.0;
    }
    left + right + 24.0 > inner
}

/// One session/panel button: a coloured icon and its label, in the FL Studio toolbar style.
fn tile(ui: &mut Ui, icon: &str, label: &str, active: bool, enabled: bool, tint: Color32) -> egui::Response {
    let t = Tokens::current();
    let font = regular(12.5);
    let measured = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE).size();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(8.0 + 16.0 + 4.0 + measured.x + 8.0, 30.0), sense);
    let hovered = enabled && response.hovered();
    let fill = if active {
        t.row_selected
    } else if hovered {
        t.button
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 8.0, fill);
    if active {
        ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, t.border_light), StrokeKind::Inside);
    }
    let icon_color = if !enabled {
        t.text_dim.gamma_multiply(0.55)
    } else if active || hovered {
        tint
    } else {
        tint.gamma_multiply(0.82)
    };
    let icon_rect = Rect::from_center_size(pos2(rect.min.x + 8.0 + 8.0, rect.center().y), vec2(16.0, 16.0));
    crate::icons::draw(ui.painter(), icon_rect, icon, icon_color);
    let shown = if !enabled {
        t.text_dim.gamma_multiply(0.55)
    } else if active || hovered {
        t.text
    } else {
        t.text_dim
    };
    let text_pos = pos2(rect.min.x + 8.0 + 16.0 + 4.0, rect.center().y);
    ui.painter().text(text_pos, Align2::LEFT_CENTER, label, font, shown);
    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label.to_owned()));
    response
}

/// The left side of the bar: mark, screen tabs, undo/redo, Save and (in the studio) Add effect.
fn left_items(app: &mut SoundApp, ui: &mut Ui, with_effect: bool) {
    let t = Tokens::current();
    let (mark_rect, _) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::hover());
    mark(ui.painter(), mark_rect);
    ui.add_space(10.0);
    // Painted, not a label: the window's menu carries the accessible name, and two
    // controls called DAW would make both ambiguous to a screen reader and to tests.
    let (word, _) = ui.allocate_exact_size(vec2(44.0, 24.0), Sense::hover());
    ui.painter().text(pos2(word.min.x, word.center().y), Align2::LEFT_CENTER, PRODUCT, bold(16.0), t.text);
    ui.add_space(18.0);
    for (screen, icon, tint) in
        [(Screen::Home, "screen_home", TINT_PLAYLIST), (Screen::Studio, "screen_studio", TINT_PIANO), (Screen::Live, "screen_live", TINT_CHANNELS)]
    {
        let resp = tile(ui, icon, text(screen.label()), app.ui.daw.screen == screen, true, tint);
        crate::tutorial::mark(ui.ctx(), screen.mark(), resp.rect);
        if resp.clicked() {
            app.ui.daw.screen = screen;
        }
        ui.add_space(4.0);
    }
    ui.add_space(12.0);
    // Save, undo and redo sit next to the screen tabs, where the hand starts.
    let undo = crate::widgets::icon_button(ui, vec2(36.0, 28.0), "undo", false, text("Undo (Cmd+Z)"));
    crate::tutorial::mark(ui.ctx(), "btn_undo", undo.rect);
    if undo.clicked() {
        let _ = app.run("edit.undo", serde_json::json!({}));
    }
    let redo = crate::widgets::icon_button(ui, vec2(36.0, 28.0), "redo", false, text("Redo (Cmd+Shift+Z)"));
    crate::tutorial::mark(ui.ctx(), "btn_redo", redo.rect);
    if redo.clicked() {
        let _ = app.run("edit.redo", serde_json::json!({}));
    }
    let save = tile(ui, "save", text("Save Session"), app.engine.is_dirty(), true, TINT_PLAYLIST).on_hover_text(text("Save the session (Cmd+S)"));
    crate::tutorial::mark(ui.ctx(), "btn_save", save.rect);
    if save.clicked() && !crate::menus::invoke_shortcut_dialog(app, "session.save") {
        let _ = app.run("session.save", serde_json::json!({}));
    }
    ui.add_space(8.0);
    // Tracks only exist in the studio, so the button belongs there.
    if with_effect {
        super::effects::bar_button(app, ui);
    }
}

/// The right side of the bar: session name and the main panel buttons, called as in FL Studio;
/// each opens its panel or view. Drawn right to left, so the caller gives a right-to-left layout.
fn right_items(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let dirty = if app.engine.is_dirty() { " *" } else { "" };
    let name = format!("{}{dirty}", app.engine.session().name);
    ui.label(RichText::new(name).font(regular(12.5)).color(t.text_dim));
    ui.add_space(10.0);
    let tutorial =
        tile(ui, "help", text("Tutorial"), app.tutorial.open, true, TINT_HELP).on_hover_text(text("Open the guided tutorial (replay any time)"));
    crate::tutorial::mark(ui.ctx(), "btn_tutorial", tutorial.rect);
    if tutorial.clicked() {
        if app.tutorial.open {
            app.tutorial.open = false;
        } else {
            crate::tutorial::start(app);
        }
    }
    ui.add_space(8.0);
    let collab = tile(ui, "panel_collab", text("Collaborate"), app.collab.role.is_some() || app.ui.show_collaboration, true, TINT_COLLAB)
        .on_hover_text(text("Host or join a shared session"));
    crate::tutorial::mark(ui.ctx(), "btn_collaborate", collab.rect);
    if collab.clicked() {
        app.ui.show_collaboration = !app.ui.show_collaboration;
    }
    let browser =
        tile(ui, "panel_browser", text("Browser"), app.library.open, true, TINT_BROWSER).on_hover_text(text("Open the Browser (sounds and samples)"));
    crate::tutorial::mark(ui.ctx(), "btn_browser", browser.rect);
    if browser.clicked() {
        app.library.open = !app.library.open;
    }
    let mixer =
        tile(ui, "panel_mixer", text("Mixer"), app.ui.daw.screen == Screen::Studio && app.ui.window == crate::MainWindow::Mix, true, TINT_MIXER)
            .on_hover_text(text("Open the Mixer"));
    crate::tutorial::mark(ui.ctx(), "btn_mixer", mixer.rect);
    if mixer.clicked() {
        let _ = app.run("window.mix", serde_json::json!({}));
        app.ui.daw.screen = Screen::Studio;
    }
    let rack = tile(ui, "panel_channels", text("Channel Rack"), app.ui.show_tracks_list, true, TINT_CHANNELS)
        .on_hover_text(text("Open the Channel Rack (track list)"));
    crate::tutorial::mark(ui.ctx(), "btn_channel_rack", rack.rect);
    if rack.clicked() {
        let _ = app.run("window.track_list", serde_json::json!({}));
    }
    let piano = tile(ui, "panel_piano", text("Piano Roll"), app.ui.show_midi_editor, true, TINT_PIANO)
        .on_hover_text(text("Open the Piano Roll (MIDI editor)"));
    crate::tutorial::mark(ui.ctx(), "btn_piano_roll", piano.rect);
    if piano.clicked() {
        let _ = app.run("window.midi_editor", serde_json::json!({}));
    }
    let keyboard = tile(ui, "note", text("Keyboard"), app.ui.show_midi_keyboard, true, TINT_PLAYLIST)
        .on_hover_text(text("Open the MIDI Keyboard: play keys or click them to add notes"));
    if keyboard.clicked() {
        let _ = app.run("window.midi_keyboard", serde_json::json!({}));
    }
    let playlist = tile(
        ui,
        "panel_playlist",
        text("Playlist"),
        app.ui.daw.screen == Screen::Studio && app.ui.window == crate::MainWindow::Edit,
        true,
        TINT_PLAYLIST,
    )
    .on_hover_text(text("Open the Playlist (tracks and clips)"));
    crate::tutorial::mark(ui.ctx(), "btn_playlist", playlist.rect);
    if playlist.clicked() {
        let _ = app.run("window.edit", serde_json::json!({}));
        app.ui.daw.screen = Screen::Studio;
    }
    let update =
        tile(ui, "download", text("Update"), app.updates_rt.open, true, TINT_UPDATE).on_hover_text(text("Check for a newer version and install it"));
    if update.clicked() {
        crate::updates_ui::open(app);
    }
}

/// Draw the bar above the studio window, in the FL Studio tool-bar arrangement: the app mark and
/// screen tabs at the left, edit keys beside them, and the main panel buttons (Playlist, Piano
/// Roll, Channel Rack, Mixer, Browser) at the right.
#[allow(dead_code)]
pub fn bar(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let with_effect = app.ui.daw.screen == Screen::Studio;
    let two_rows = stacked(app, ui);
    let panel = egui::Panel::top("daw_chrome")
        .exact_size(if two_rows { STACKED_HEIGHT } else { HEIGHT })
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(16, 8)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            if two_rows {
                // Two compact rows: the left tools first, then the panel buttons aligned right.
                // Plain `horizontal` takes one row's height, so the second row has room to draw.
                ui.horizontal(|ui| left_items(app, ui, with_effect));
                ui.add_space(4.0);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| right_items(app, ui));
            } else {
                ui.horizontal_centered(|ui| {
                    left_items(app, ui, with_effect);
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| right_items(app, ui));
                });
            }
        });
    crate::tutorial::mark(ui.ctx(), "top_bar", panel.response.rect);
}

/// The DAW mark: an amber rounded plate with a white sound wave, the app icon in miniature.
pub fn mark(painter: &egui::Painter, rect: Rect) {
    painter.rect_filled(rect, rect.width() * 0.24, MARK_AMBER);
    let unit = rect.width();
    let pts: Vec<egui::Pos2> = [(0.18, 0.5), (0.3, 0.28), (0.44, 0.72), (0.58, 0.22), (0.72, 0.68), (0.84, 0.5)]
        .into_iter()
        .map(|(x, y)| pos2(rect.min.x + x * unit, rect.min.y + y * unit))
        .collect();
    painter.add(egui::Shape::line(pts, Stroke::new((unit * 0.11).max(1.2), Color32::WHITE)));
}

/// One glyph from the app's icon set, sized to `rect`.
pub fn draw_glyph(painter: &egui::Painter, rect: Rect, glyph: Glyph, color: Color32) {
    crate::icons::draw(
        painter,
        rect,
        match glyph {
            Glyph::House => "screen_home",
            Glyph::Wave => "screen_studio",
            Glyph::Play => "screen_live",
            Glyph::Plus => "plus",
            Glyph::Folder => "folder",
            Glyph::Import => "import",
            Glyph::Sliders => "sliders",
        },
        color,
    );
}

/// A quiet pill, as the reference's navigation uses: transparent until hovered, a hairline surface
/// when it is the active one. Disabled pills paint dimmer and cannot be clicked, so no control
/// looks live while doing nothing.
pub fn pill(ui: &mut Ui, label: &str, active: bool, enabled: bool) -> egui::Response {
    let t = Tokens::current();
    let font = regular(12.5);
    let measured = ui.painter().layout_no_wrap(label.to_owned(), font.clone(), Color32::WHITE).size();
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(vec2(measured.x + 26.0, 30.0), sense);
    let hovered = enabled && response.hovered();
    // The selected pill carries a tint of the accent, so the active screen reads on a white bar.
    let fill = if active {
        t.row_selected
    } else if hovered {
        t.button
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 10.0, fill);
    if active {
        ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, t.border_light), StrokeKind::Inside);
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
    ui.painter().rect_filled(rect, 10.0, fill);
    ui.painter().rect_stroke(rect, 10.0, Stroke::new(1.0, t.border), StrokeKind::Inside);
    let color = if response.hovered() { t.text } else { t.text.lerp_to_gamma(t.text_dim, 0.35) };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, label, regular(13.5), color);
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
