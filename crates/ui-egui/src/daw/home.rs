//! The Home screen: the app-shell layout — an icon rail, a session sidebar and the workspace.
//!
//! Every card is a real action: a session starts, a picker opens, or a screen switches. Nothing on
//! this screen is decoration over a dead control.

use super::chrome::{Glyph, cell_left, draw_glyph, hairline, row, wide_button};
use super::{PRODUCT, Screen};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Color32, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};

const RAIL: f32 = 54.0;
const SIDE: f32 = 272.0;
const MAX_RECENT: usize = 8;
const GAP: f32 = 14.0;

/// The tinted icon tiles the reference gives each card.
const TEAL: Color32 = Color32::from_rgb(47, 214, 195);
const VIOLET: Color32 = Color32::from_rgb(167, 139, 250);
const GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const BLUE: Color32 = Color32::from_rgb(96, 165, 250);
const PINK: Color32 = Color32::from_rgb(244, 127, 163);
const AMBER: Color32 = Color32::from_rgb(251, 191, 36);

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.window_bg);
    // The shared sidebar (daw::sidebar) carries the navigation, session summary and quick add.
    workspace(app, ui);
}

/// The narrow icon rail: the three screens, drawn as glyphs. Kept for older callers; the shared
/// sidebar now draws navigation on every screen.
#[allow(dead_code)]
pub(crate) fn rail(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Panel::left("daw_home_rail")
        .exact_size(RAIL)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(7, 12)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.vertical_centered(|ui| {
                for screen in Screen::ALL {
                    let active = app.ui.daw.screen == screen;
                    let (rect, response) = ui.allocate_exact_size(vec2(38.0, 36.0), Sense::click());
                    let fill = if active {
                        t.panel_bg2
                    } else if response.hovered() {
                        t.button
                    } else {
                        Color32::TRANSPARENT
                    };
                    ui.painter().rect_filled(rect, 10.0, fill);
                    let color = if active { t.accent } else { t.text_dim };
                    draw_glyph(ui.painter(), Rect::from_center_size(rect.center(), vec2(17.0, 17.0)), glyph_for(screen), color);
                    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(text(screen.label()).to_owned()));
                    let clicked = response.clicked();
                    response.on_hover_text(text(screen.label()));
                    if clicked {
                        app.ui.daw.screen = screen;
                    }
                    ui.add_space(6.0);
                }
            });
        });
}

fn glyph_for(screen: Screen) -> Glyph {
    match screen {
        Screen::Home => Glyph::House,
        Screen::Studio => Glyph::Wave,
        Screen::Live => Glyph::Play,
    }
}

/// The session sidebar: what is open, and the way back into the studio or the setlist.
#[allow(dead_code)]
fn sidebar(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Panel::left("daw_home_side")
        .exact_size(SIDE)
        .frame(egui::Frame::NONE.fill(t.window_bg).inner_margin(egui::Margin::symmetric(16, 14)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            let name = app.engine.session().name.clone();
            let path = app.engine.path.clone();
            let sample_rate = app.engine.session().sample_rate.hz();
            let bits = match app.engine.session().bit_depth {
                soundcraft_model::BitDepthSetting::Int16 => text("16-bit"),
                soundcraft_model::BitDepthSetting::Int24 => text("24-bit"),
                soundcraft_model::BitDepthSetting::Float32 => text("32-bit float"),
            };
            let tracks = app.engine.session().tracks.len();
            ui.horizontal(|ui| {
                ui.label(RichText::new(text("Session")).font(bold(13.0)).color(t.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(RichText::new(format!("{tracks} {}", text("tracks"))).font(regular(11.0)).color(t.text_dim));
                });
            });
            ui.add_space(12.0);
            ui.label(RichText::new(name).font(bold(14.5)).color(t.text));
            ui.add_space(3.0);
            ui.label(RichText::new(path.unwrap_or_else(|| text("Not saved yet").to_owned())).font(regular(10.5)).color(t.text_dim));
            ui.add_space(4.0);
            ui.label(RichText::new(format!("{sample_rate} Hz · {bits}")).font(regular(10.5)).color(t.text_dim));
            ui.add_space(16.0);
            let width = ui.available_width();
            if wide_button(ui, width, 30.0, text("Open in Studio")).clicked() {
                app.ui.daw.screen = Screen::Studio;
            }
            ui.add_space(8.0);
            if wide_button(ui, width, 30.0, text("Live Setlist…")).clicked() {
                app.ui.daw.screen = Screen::Live;
            }
            quick_add(app, ui, width);
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                ui.label(RichText::new(text("Local · no account · your machine")).font(regular(10.0)).color(t.text_dim));
            });
        });
}

/// One-tap track creation, the way a browser DAW starts a project: pick what you are adding and
/// the track is there, named and ready, with no dialog to fill in.
pub(crate) fn quick_add(app: &mut SoundApp, ui: &mut Ui, width: f32) {
    let t = Tokens::current();
    ui.add_space(18.0);
    ui.label(RichText::new(text("Add a track")).font(bold(12.5)).color(t.text));
    ui.add_space(8.0);
    for (kind, name, label) in
        [("audio", "Audio", "Audio track"), ("instrument", "Keys", "Instrument"), ("instrument", "Drums", "Drums"), ("audio", "Voice", "Voice")]
    {
        if wide_button(ui, width, 28.0, text(label)).clicked() {
            super::add_track(app, kind, name);
            app.ui.daw.screen = Screen::Studio;
        }
        ui.add_space(6.0);
    }
}

/// The workspace: a quiet top row, the hero, then the action cards and recent projects.
fn workspace(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.window_bg);
    egui::Frame::NONE.fill(t.window_bg).inner_margin(egui::Margin::symmetric(26, 12)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let origin = ui.cursor().min + vec2(0.0, 3.0);
            draw_glyph(ui.painter(), Rect::from_min_size(origin, vec2(13.0, 13.0)), Glyph::House, t.text_dim);
            ui.add_space(19.0);
            ui.label(RichText::new(text("Home")).font(regular(12.5)).color(t.text_dim));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(RichText::new(format!("{PRODUCT} {}", env!("CARGO_PKG_VERSION"))).font(regular(10.5)).color(t.text_dim));
                ui.add_space(12.0);
            });
        });
        ui.add_space(8.0);
        hairline(ui);
        ui.add_space(14.0);
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.label(RichText::new(text("Record, mix and play a set — on your own machine.")).font(bold(26.0)).color(t.text));
            ui.add_space(9.0);
            ui.label(
                RichText::new(text(
                    "A local-first workstation: a full studio for recording and mixing, and a live setlist for the stage. Nothing leaves the machine.",
                ))
                .font(regular(12.5))
                .color(t.text_dim),
            );
            ui.add_space(20.0);
            cards(app, ui);
            ui.add_space(22.0);
            recent(app, ui);
            ui.add_space(16.0);
        });
    });
}

fn cards(app: &mut SoundApp, ui: &mut Ui) {
    let width = ((ui.available_width() - 2.0 * GAP) / 3.0).max(150.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let new = Card { title: text("New Project"), subtitle: text("Start an empty session."), tint: TEAL, glyph: Glyph::Plus, tall: true };
        if card(ui, width, new) {
            let _ = app.dialogs.open_for_command(&app.engine, "session.new");
        }
        let open =
            Card { title: text("Open Project…"), subtitle: text("Load a session from disk."), tint: VIOLET, glyph: Glyph::Folder, tall: true };
        if card(ui, width, open) {
            let _ = app.dialogs.open_for_command(&app.engine, "session.open");
        }
        let import =
            Card { title: text("Import Audio…"), subtitle: text("Bring audio or MIDI in."), tint: GREEN, glyph: Glyph::Import, tall: true };
        if card(ui, width, import) {
            let _ = app.dialogs.open_for_command(&app.engine, "file.import_audio");
        }
    });
    ui.add_space(GAP);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        let studio = Card { title: text("Studio"), subtitle: text("Record, edit and mix."), tint: BLUE, glyph: Glyph::Wave, tall: false };
        if card(ui, width, studio) {
            app.ui.daw.screen = Screen::Studio;
        }
        let live = Card { title: text("Live"), subtitle: text("Play the setlist."), tint: PINK, glyph: Glyph::Play, tall: false };
        if card(ui, width, live) {
            app.ui.daw.screen = Screen::Live;
        }
        let mixer = Card { title: text("Mixer"), subtitle: text("Float the channel strips."), tint: AMBER, glyph: Glyph::Sliders, tall: false };
        if card(ui, width, mixer) {
            app.ui.daw.screen = Screen::Studio;
            app.ui.daw.mixer_float = true;
        }
    });
}

/// What a card shows. The caller runs the action when [`card`] reports a click.
struct Card {
    title: &'static str,
    subtitle: &'static str,
    tint: Color32,
    glyph: Glyph,
    tall: bool,
}

/// Paint one action card. Returns true when it was clicked.
fn card(ui: &mut Ui, width: f32, card: Card) -> bool {
    let t = Tokens::current();
    let height = if card.tall { 132.0 } else { 92.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let hovered = response.hovered();
    let fill = if hovered { t.panel_bg2 } else { t.panel_bg };
    ui.painter().rect_filled(rect, 14.0, fill);
    ui.painter().rect_filled(rect.shrink(1.0), 13.0, card.tint.gamma_multiply(0.05));
    let edge = if hovered { card.tint.gamma_multiply(0.5) } else { t.border };
    ui.painter().rect_stroke(rect, 14.0, Stroke::new(1.0, edge), egui::StrokeKind::Inside);

    let pad = 16.0;
    let tile = Rect::from_min_size(rect.min + vec2(pad, pad), vec2(34.0, 34.0));
    ui.painter().rect_filled(tile, 10.0, card.tint.gamma_multiply(0.18));
    draw_glyph(ui.painter(), tile.shrink(9.0), card.glyph, card.tint);

    let title_y = if card.tall { 66.0 } else { 62.0 };
    let sub_y = title_y + 22.0;
    ui.painter().text(rect.min + vec2(pad, title_y), Align2::LEFT_CENTER, card.title, bold(13.5), t.text);
    ui.painter().text(rect.min + vec2(pad, sub_y), Align2::LEFT_CENTER, card.subtitle, regular(11.0), t.text_dim);

    if card.tall {
        let wave = Rect::from_min_max(pos2(rect.center().x + 6.0, rect.min.y + 20.0), pos2(rect.max.x - 16.0, rect.min.y + 64.0));
        let mut x = wave.min.x;
        let mut i = 0;
        while x < wave.max.x {
            let k = ((i as f32) * 0.9).sin().abs() * 0.8 + 0.2;
            let height = wave.height() * k;
            ui.painter().rect_filled(Rect::from_center_size(pos2(x, wave.center().y), vec2(1.5, height)), 1.0, card.tint.gamma_multiply(0.3));
            x += 6.0;
            i += 1;
        }
    }

    let tip = rect.max - vec2(pad, pad - 1.0);
    let arrow = if hovered { t.text } else { t.text_dim };
    ui.painter().line_segment([tip - vec2(11.0, 0.0), tip], Stroke::new(1.2, arrow));
    ui.painter().line_segment([tip, tip - vec2(4.0, 4.0)], Stroke::new(1.2, arrow));
    ui.painter().line_segment([tip, tip + vec2(-4.0, 4.0)], Stroke::new(1.2, arrow));

    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(card.title.to_owned()));
    response.clicked()
}

fn recent(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let paths: Vec<String> = app.ui.recent_sessions.iter().take(MAX_RECENT).cloned().collect();
    ui.horizontal(|ui| {
        ui.label(RichText::new(text("Recent projects")).font(bold(13.5)).color(t.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if !paths.is_empty() {
                ui.label(RichText::new(paths.len().to_string()).font(regular(11.0)).color(t.text_dim));
            }
        });
    });
    ui.add_space(8.0);
    if paths.is_empty() {
        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), Sense::hover());
        ui.painter().rect_filled(rect, 12.0, t.panel_bg);
        ui.painter().rect_stroke(rect, 12.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
        ui.painter().text(
            rect.min + vec2(16.0, rect.height() / 2.0),
            Align2::LEFT_CENTER,
            text("No projects yet. New Project starts one; a dropped session file appears here."),
            regular(11.5),
            t.text_dim,
        );
        return;
    }
    let mut open: Option<String> = None;
    for path in paths {
        let file = std::path::Path::new(&path);
        let name = file.file_name().map_or_else(|| path.clone(), |n| n.to_string_lossy().to_string());
        let dir = file.parent().map(|d| d.display().to_string()).unwrap_or_default();
        let (rect, response) = row(ui, 44.0, false);
        let paint = ui.painter().with_clip_rect(rect);
        let chip = Rect::from_min_size(rect.min + vec2(12.0, 8.0), vec2(28.0, 28.0));
        paint.rect_filled(chip, 8.0, t.accent.gamma_multiply(0.2));
        paint.text(chip.center(), Align2::CENTER_CENTER, initials(&name), bold(10.5), t.accent);
        cell_left(&paint, rect, 50.0, &name, regular(12.5), t.text);
        paint.text(rect.min + vec2(50.0, 30.0), Align2::LEFT_CENTER, &dir, regular(10.0), t.text_dim);
        let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name.clone()));
        if response.clicked() {
            open = Some(path);
        }
        ui.add_space(6.0);
    }
    if let Some(path) = open {
        crate::dialogs::open_path(app, std::path::Path::new(&path));
    }
}

/// Up to two initials for a session's avatar chip.
fn initials(name: &str) -> String {
    let out: String =
        name.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty()).take(2).filter_map(|word| word.chars().next()).collect();
    if out.is_empty() { "·".to_owned() } else { out.to_uppercase() }
}

#[cfg(test)]
mod tests {
    use super::initials;
    use crate::Services;

    #[test]
    fn a_session_name_becomes_two_initials() {
        assert_eq!(initials("Midnight Groove"), "MG");
        assert_eq!(initials("demo"), "D");
        assert_eq!(initials("  "), "·");
    }

    #[test]
    fn a_quick_add_track_arrives_named_and_ready() {
        let mut app = crate::SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        crate::daw::add_track(&mut app, "instrument", "Drums");
        let session = app.engine.session();
        assert_eq!(session.tracks.len(), 1);
        assert_eq!(session.tracks[0].name, "Drums");
    }
}
