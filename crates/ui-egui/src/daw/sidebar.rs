//! The one sidebar every screen shares: Home, Studio and Live switch here, and the Studio panels
//! open from here. It collapses to an icon rail (the Studio starts collapsed so the session has
//! the room), and can be dragged wider.

use super::{PRODUCT, Screen};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align2, Color32, Rect, Sense, Stroke, Ui, pos2, vec2};

/// Width of the collapsed rail.
pub const RAIL_W: f32 = 58.0;
/// Default width when open; saved in [`crate::UiState::sidebar_w`].
pub const OPEN_W: f32 = 238.0;
pub const MIN_OPEN_W: f32 = 196.0;
pub const MAX_OPEN_W: f32 = 360.0;

/// Whether the sidebar is open right now: an explicit choice wins; otherwise Home and Live show
/// it open and Studio keeps it collapsed.
pub fn is_open(app: &SoundApp) -> bool {
    app.ui.daw.sidebar_open.unwrap_or(app.ui.daw.screen != Screen::Studio)
}

/// Switch screens and return the sidebar to its automatic state.
pub fn switch(app: &mut SoundApp, screen: Screen) {
    app.ui.daw.screen = screen;
    app.ui.daw.sidebar_open = None;
}

/// One sidebar row. In the collapsed rail it paints just the icon; open, it shows icon and label.
fn item(ui: &mut Ui, open: bool, icon: &str, label: &str, active: bool) -> egui::Response {
    let t = Tokens::current();
    let label = text(label);
    let height = 36.0;
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let fill = if active {
        t.row_selected
    } else if response.hovered() {
        t.button
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, 9.0, fill);
    if active {
        ui.painter().rect_stroke(rect, 9.0, Stroke::new(1.0, t.border_light), egui::StrokeKind::Inside);
    }
    let ink = if active { t.accent } else { t.text_dim };
    let icon_rect = if open {
        Rect::from_center_size(pos2(rect.min.x + 20.0, rect.center().y), vec2(16.0, 16.0))
    } else {
        Rect::from_center_size(rect.center(), vec2(18.0, 18.0))
    };
    crate::icons::draw(ui.painter(), icon_rect, icon, ink);
    if open {
        ui.painter().text(
            pos2(rect.min.x + 38.0, rect.center().y),
            Align2::LEFT_CENTER,
            label,
            if active { bold(13.0) } else { regular(13.0) },
            if active { t.text } else { t.text_dim },
        );
    }
    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(label.to_owned()));
    response.on_hover_text(label)
}

fn section(ui: &mut Ui, title: &str) {
    let t = Tokens::current();
    ui.add_space(8.0);
    ui.label(egui::RichText::new(text(title)).font(bold(10.5)).color(t.text_dim));
    ui.add_space(2.0);
}

fn divider(ui: &mut Ui) {
    let t = Tokens::current();
    ui.add_space(6.0);
    let rect = ui.max_rect();
    ui.painter().hline(rect.x_range().shrink(2.0), ui.cursor().min.y, Stroke::new(1.0, t.border));
    ui.add_space(6.0);
}

/// Draw the sidebar at the left of the window and return its width.
pub fn show(app: &mut SoundApp, ui: &mut Ui) -> f32 {
    let t = Tokens::current();
    let open = is_open(app);
    let width = if open { app.ui.sidebar_w.clamp(MIN_OPEN_W, MAX_OPEN_W) } else { RAIL_W };
    let margin = if open { 12 } else { 8 };
    let panel = egui::Panel::left("daw_sidebar")
        .exact_size(width)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(margin, 12)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            // Header: the mark, the product name and the collapse button.
            ui.horizontal(|ui| {
                let (mark_rect, _) = ui.allocate_exact_size(vec2(26.0, 26.0), Sense::hover());
                super::chrome::mark(ui.painter(), mark_rect);
                if open {
                    ui.add_space(4.0);
                    ui.label(egui::RichText::new(PRODUCT).font(bold(15.0)).color(t.text));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let tip = if open { text("Collapse sidebar") } else { text("Expand sidebar") };
                    let (r, resp) = ui.allocate_exact_size(vec2(28.0, 28.0), Sense::click());
                    ui.painter().rect_filled(r, 7.0, if resp.hovered() { t.button } else { Color32::TRANSPARENT });
                    let glyph = if open { "‹" } else { "›" };
                    ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, bold(18.0), t.text_dim);
                    let _ = ui.ctx().accesskit_node_builder(resp.id, |node| node.set_label(tip.to_owned()));
                    if resp.on_hover_text(tip).clicked() {
                        app.ui.daw.sidebar_open = Some(!open);
                    }
                });
            });
            divider(ui);
            // Screen switching: the one place Home, Studio and Live live.
            for screen in Screen::ALL {
                let resp = item(ui, open, glyph_icon(screen), screen.label(), app.ui.daw.screen == screen);
                crate::tutorial::mark(ui.ctx(), screen.mark(), resp.rect);
                if resp.clicked() {
                    switch(app, screen);
                }
            }
            divider(ui);
            if open {
                if app.ui.daw.screen == Screen::Home {
                    home_summary(app, ui);
                    divider(ui);
                }
                studio_tools(app, ui, true);
                if app.ui.daw.screen != Screen::Home {
                    divider(ui);
                    sound_picker(app, ui);
                }
            } else {
                // Collapsed: the Studio panels stay one icon away, with tooltips for their names.
                studio_tools(app, ui, false);
            }
        })
        .response;
    if open {
        // Drag the right edge to make the sidebar as wide as you like.
        let edge = Rect::from_min_max(pos2(panel.rect.max.x - 3.0, panel.rect.min.y), pos2(panel.rect.max.x + 3.0, panel.rect.max.y));
        let resp = ui.interact(edge, ui.scope_id().with("daw_sidebar_resize"), Sense::drag());
        if resp.hovered() || resp.dragged() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
        if resp.drag_started() {
            ui.data_mut(|d| d.insert_temp(resp.id, (app.ui.sidebar_w, panel.rect.max.x)));
        }
        if resp.dragged()
            && let Some((start, _)) = ui.data(|d| d.get_temp::<(f32, f32)>(resp.id))
        {
            app.ui.sidebar_w = (start + resp.drag_delta().x).clamp(MIN_OPEN_W, MAX_OPEN_W);
            ui.ctx().request_repaint();
        }
    }
    width
}

fn glyph_icon(screen: Screen) -> &'static str {
    match screen {
        Screen::Home => "screen_home",
        Screen::Studio => "screen_studio",
        Screen::Live => "screen_live",
    }
}

/// The Home sidebar: the open session and one-tap track creation.
fn home_summary(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let name = app.engine.session().name.clone();
    let tracks = app.engine.session().tracks.len();
    let sample_rate = app.engine.session().sample_rate.hz();
    ui.label(egui::RichText::new(name).font(bold(13.5)).color(t.text));
    ui.label(egui::RichText::new(format!("{tracks} {} · {sample_rate} Hz", text("tracks"))).font(regular(10.5)).color(t.text_dim));
    ui.add_space(8.0);
    let width = ui.available_width();
    if super::chrome::wide_button(ui, width, 30.0, text("Open in Studio")).clicked() {
        switch(app, Screen::Studio);
    }
    ui.add_space(4.0);
    if super::chrome::wide_button(ui, width, 30.0, text("Live Setlist…")).clicked() {
        app.ui.daw.screen = Screen::Live;
    }
    super::home::quick_add(app, ui, width);
}

/// The Studio panel buttons and the help tools.
fn studio_tools(app: &mut SoundApp, ui: &mut Ui, open: bool) {
    if open {
        section(ui, "Studio");
    }
    let studio = app.ui.daw.screen == Screen::Studio;
    // Only the screen in the sidebar is highlighted. Studio panel buttons are active only while
    // Studio is in front, so Home and Live do not show an unrelated panel as selected.
    let panels: [(&str, &str, &str, bool); 9] = [
        ("panel_playlist", "Playlist", "btn_playlist", studio && app.ui.window == crate::MainWindow::Edit),
        ("panel_piano", "Piano Roll", "btn_piano_roll", studio && app.ui.show_midi_editor),
        ("panel_channels", "Channel Rack", "btn_channel_rack", studio && app.ui.show_tracks_list),
        ("panel_mixer", "Mixer", "btn_mixer", studio && app.ui.window == crate::MainWindow::Mix),
        ("note", "Keyboard", "", studio && app.ui.show_midi_keyboard),
        ("panel_browser", "Browser", "btn_browser", studio && app.library.open),
        ("panel_collab", "Collaborate", "btn_collaborate", studio && (app.ui.show_collaboration || app.collab.role.is_some())),
        ("help", "Tutorial", "btn_tutorial", studio && app.tutorial.open),
        ("download", "Update", "", app.updates_rt.open),
    ];
    for (icon, label, mark, active) in panels {
        let resp = item(ui, open, icon, label, active);
        if !mark.is_empty() {
            crate::tutorial::mark(ui.ctx(), mark, resp.rect);
        }
        if resp.clicked() {
            match label {
                "Playlist" => {
                    let _ = app.run("window.edit", serde_json::json!({}));
                    switch(app, Screen::Studio);
                }
                "Piano Roll" => {
                    let _ = app.run("window.midi_editor", serde_json::json!({}));
                }
                "Channel Rack" => {
                    let _ = app.run("window.track_list", serde_json::json!({}));
                }
                "Mixer" => {
                    let _ = app.run("window.mix", serde_json::json!({}));
                    switch(app, Screen::Studio);
                }
                "Keyboard" => {
                    let _ = app.run("window.midi_keyboard", serde_json::json!({}));
                }
                "Browser" => {
                    app.library.open = !app.library.open;
                }
                "Collaborate" => {
                    app.ui.show_collaboration = !app.ui.show_collaboration;
                }
                "Tutorial" => {
                    if app.tutorial.open {
                        app.tutorial.open = false;
                    } else {
                        crate::tutorial::start(app);
                    }
                }
                "Update" => crate::updates_ui::open(app),
                _ => {}
            }
        }
    }
    if open {
        ui.add_space(4.0);
        super::effects::bar_button(app, ui);
    }
}

/// A quick sound picker for the on-screen keys and pads, right in the sidebar.
fn sound_picker(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    section(ui, "MIDI sound");
    let pick = super::keyboard::pick_label(app);
    let label = pick.clone().unwrap_or_else(|| text("Pick a sound or kit").to_owned());
    let resp = super::chrome::pill(ui, &label, pick.is_some(), true)
        .on_hover_text(text("Pick a sound for the keys, a kit for the pads, or your own sample"));
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
        super::keyboard::pick_menu(app, ui);
    });
    ui.add_space(2.0);
    if super::chrome::wide_button(ui, ui.available_width(), 28.0, text("Open keys and pads")).clicked() {
        app.ui.show_midi_keyboard = true;
    }
    ui.label(egui::RichText::new(text("Play with your MIDI controller or the keys and pads in the window.")).font(regular(10.0)).color(t.text_dim));
}
