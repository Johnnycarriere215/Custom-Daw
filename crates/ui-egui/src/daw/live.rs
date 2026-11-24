//! Live mode: the setlist, and the only place a song change happens.
//!
//! Nothing here advances on its own. A song loads when its row, Next or Previous is clicked, so the
//! show follows the player and never the clock. A song load opens its session, sets the song's
//! tempo and recalls its mutes and solos, each through ordinary engine commands.

use super::chrome::{self, Glyph, cell_left, cell_right, draw_glyph, pill, row};
use super::showfile::{self, Show, ShowSong};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Layout, Rect, RichText, Sense, Stroke, Ui, pos2, vec2};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const HEADER: f32 = 64.0;
const FOOTER: f32 = 56.0;

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    load_saved_show(app);
    let t = Tokens::current();
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.window_bg);
    chrome::bar(app, ui);
    header(app, ui);
    footer(app, ui);
    setlist(app, ui);
    let ctx = ui.ctx().clone();
    prompt(app, &ctx);
}

/// The show in front: its name, what it holds, and the three things you do with it.
fn header(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let name = app.ui.daw.show.as_ref().map_or_else(|| text("No show loaded").to_owned(), |show| show.name.clone());
    let count = app.ui.daw.show.as_ref().map_or(0, |show| show.songs.len());
    let path = app.ui.daw.show_path.as_deref().map_or_else(
        || text("not saved yet").to_owned(),
        |path| Path::new(path).file_name().map_or_else(|| path.to_owned(), |name| name.to_string_lossy().to_string()),
    );
    let has_show = app.ui.daw.show.is_some();
    let can_add = app.engine.path.is_some();
    egui::Panel::top("live_header")
        .exact_size(HEADER)
        .frame(egui::Frame::NONE.fill(t.window_bg).inner_margin(egui::Margin::symmetric(20, 10)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                ui.vertical(|ui| {
                    ui.label(RichText::new(name).font(bold(18.0)).color(t.text));
                    ui.label(RichText::new(format!("{} · {path}", songs(count))).font(regular(10.5)).color(t.text_dim));
                });
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if pill(ui, text("Live sounds"), false, true).clicked() {
                        app.ui.daw.session_setlist = false;
                    }
                    if pill(ui, text("Save Show…"), false, has_show).clicked() {
                        save_show(app);
                    }
                    if pill(ui, text("Add Current Project"), false, can_add).clicked() {
                        add_current(app);
                    }
                    if pill(ui, text("Open Show…"), false, true).clicked() {
                        pick_show(app);
                    }
                });
            });
        });
}

fn footer(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let count = app.ui.daw.show.as_ref().map_or(0, |show| show.songs.len());
    let can_step = count > 0;
    egui::Panel::bottom("live_footer")
        .exact_size(FOOTER)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(20, 10)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                if pill(ui, text("Previous"), false, can_step).clicked() {
                    let result = step(app, -1);
                    report(app, result);
                }
                if pill(ui, text("Next"), false, can_step).clicked() {
                    let result = step(app, 1);
                    report(app, result);
                }
                ui.add_space(18.0);
                let loaded = app.ui.daw.live_index.is_some();
                let now = song_name(app, app.ui.daw.live_index).unwrap_or_else(|| text("nothing loaded").to_owned());
                ui.label(RichText::new(text("Now")).font(regular(10.0)).color(t.text_dim));
                ui.label(RichText::new(now).font(bold(13.0)).color(if loaded { t.text } else { t.text_dim }));
                ui.add_space(18.0);
                let next = next_name(app).unwrap_or_else(|| text("end of show").to_owned());
                ui.label(RichText::new(text("Next")).font(regular(10.0)).color(t.text_dim));
                ui.label(RichText::new(next).font(regular(12.0)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if let Some(index) = app.ui.daw.live_index.filter(|_| can_step) {
                        let position = format!("{} / {count}", index + 1);
                        ui.label(RichText::new(position).font(regular(11.0)).color(t.text_dim));
                    }
                });
            });
        });
}

fn setlist(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Frame::NONE.fill(t.window_bg).inner_margin(egui::Margin::symmetric(20, 8)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let Some(show) = app.ui.daw.show.clone() else {
                empty(app, ui);
                return;
            };
            if show.songs.is_empty() {
                empty(app, ui);
                return;
            }
            let current = app.ui.daw.live_index;
            let mut go: Option<usize> = None;
            for (index, song) in show.songs.iter().enumerate() {
                let selected = current == Some(index);
                let (rect, response) = row(ui, 52.0, selected);
                let paint = ui.painter().with_clip_rect(rect);
                if selected {
                    let bar = Rect::from_min_size(rect.min + vec2(8.0, 12.0), vec2(3.0, rect.height() - 24.0));
                    paint.rect_filled(bar, 1.5, t.accent);
                    draw_glyph(&paint, Rect::from_center_size(rect.min + vec2(30.0, rect.height() / 2.0), vec2(11.0, 11.0)), Glyph::Play, t.accent);
                } else {
                    cell_left(&paint, rect, 22.0, &format!("{:02}", index + 1), regular(11.5), t.text_dim);
                }
                cell_left(&paint, rect, 50.0, &song.name, bold(14.0), t.text);
                let session = Path::new(&song.session).file_name().map_or_else(|| song.session.clone(), |n| n.to_string_lossy().to_string());
                let tempo = song.tempo.map_or_else(|| text("session tempo").to_owned(), |bpm| format!("{bpm:.0} BPM"));
                cell_right(&paint, rect, 14.0, &format!("{session}  ·  {tempo}"), regular(11.0), t.text_dim);
                if response.clicked() {
                    go = Some(index);
                }
                ui.add_space(4.0);
            }
            if let Some(index) = go {
                let result = go_to(app, index);
                report(app, result);
            }
            ui.add_space(12.0);
        });
    });
}

/// An empty setlist uses the same card language as Home: a bordered surface, one primary action.
fn empty(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    ui.add_space(18.0);
    let width = ui.available_width().min(560.0);
    let (rect, _) = ui.allocate_exact_size(vec2(width, 176.0), Sense::hover());
    ui.painter().rect_filled(rect, 14.0, t.panel_bg);
    ui.painter().rect_stroke(rect, 14.0, Stroke::new(1.0, t.border), egui::StrokeKind::Inside);
    let tile = Rect::from_min_size(rect.min + vec2(18.0, 18.0), vec2(34.0, 34.0));
    ui.painter().rect_filled(tile, 10.0, t.accent.gamma_multiply(0.18));
    draw_glyph(ui.painter(), tile.shrink(9.0), Glyph::Play, t.accent);
    ui.painter().text(rect.min + vec2(18.0, 74.0), Align2::LEFT_CENTER, text("Nothing in the setlist yet"), bold(14.0), t.text);
    ui.painter().text(
        rect.min + vec2(18.0, 96.0),
        Align2::LEFT_CENTER,
        text("A show is a list of session files: one row per song, opened only when you ask for it."),
        regular(11.0),
        t.text_dim,
    );
    let button = Rect::from_min_size(rect.min + vec2(18.0, 124.0), vec2(118.0, 28.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(button));
    if chrome::wide_button(&mut child, button.width(), button.height(), text("Open Show…")).clicked() {
        pick_show(app);
    }
    let hint = pos2(rect.min.x + 148.0, button.center().y);
    ui.painter().text(hint, Align2::LEFT_CENTER, text("or build one in Studio, then Add Current Project"), regular(10.5), t.text_dim);
}

/// Read the saved show on the first Live frame. A show that has been moved is reported once and
/// forgotten, so the screen is usable again.
fn load_saved_show(app: &mut SoundApp) {
    if app.ui.daw.show.is_some() {
        return;
    }
    let Some(path) = app.ui.daw.show_path.clone() else { return };
    match Show::load(Path::new(&path)) {
        Ok(show) => app.ui.daw.show = Some(show),
        Err(e) => {
            app.ui.daw.show_path = None;
            app.ui.status = crate::localization::error_text(&e);
        }
    }
}

/// Load a show file into Live mode. Also reached by dropping a `.dawshow` on the window.
pub fn open_show(app: &mut SoundApp, path: &Path) {
    match Show::load(path) {
        Ok(show) => {
            let count = show.songs.len();
            let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().to_string());
            app.ui.daw.show = Some(show);
            app.ui.daw.show_path = Some(path.to_string_lossy().to_string());
            app.ui.daw.live_index = None;
            app.ui.status = format!("{name} — {}", songs(count));
        }
        Err(e) => app.ui.status = crate::localization::error_text(&e),
    }
}

/// Open the picker, or the typed-path prompt where the host has no native file dialog.
fn pick_show(app: &mut SoundApp) {
    if app.services.pick_open.is_none() {
        app.ui.daw.prompt = Some(app.ui.daw.show_path.clone().unwrap_or_default());
        return;
    }
    let picked = app.services.pick_open.as_ref().and_then(|pick| pick("daw.show_open", &[showfile::EXTENSION]));
    if let Some(path) = picked {
        open_show(app, &path);
    }
}

/// The typed-path prompt, for hosts without a native file dialog.
fn prompt(app: &mut SoundApp, ctx: &egui::Context) {
    let Some(mut value) = app.ui.daw.prompt.clone() else { return };
    let mut open = true;
    let mut load = false;
    let mut cancel = false;
    egui::Window::new(text("Open Show")).id(egui::Id::unique("daw_open_show")).collapsible(false).resizable(false).open(&mut open).show(ctx, |ui| {
        ui.label(text("Path to a .dawshow file:"));
        let response = ui.add(egui::TextEdit::singleline(&mut value).desired_width(420.0));
        if response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
            load = true;
        }
        ui.horizontal(|ui| {
            if ui.button(text("Open")).clicked() {
                load = true;
            }
            if ui.button(text("Cancel")).clicked() {
                cancel = true;
            }
        });
    });
    if load {
        open_show(app, Path::new(&value));
        app.ui.daw.prompt = None;
    } else if cancel || !open {
        app.ui.daw.prompt = None;
    } else {
        app.ui.daw.prompt = Some(value);
    }
}

/// Load the song at `index`: open its session, set its tempo, recall its mix.
pub fn go_to(app: &mut SoundApp, index: usize) -> Result<Value, String> {
    let show = app.ui.daw.show.clone().ok_or_else(|| text("no show loaded").to_owned())?;
    let song = show.songs.get(index).cloned().ok_or_else(|| format!("{}: {index}", text("the show has no song")))?;
    let show_file = app.ui.daw.show_path.clone().map(PathBuf::from).ok_or_else(|| text("open a show file first").to_owned())?;
    let session = showfile::session_path(&show_file, &song);
    open_session(app, &session)?;
    if let Some(bpm) = song.tempo.filter(|bpm| *bpm > 0.0) {
        app.run("event.tempo", json!({ "bpm": bpm, "at": 0 }))?;
    }
    recall_mix(app, &song)?;
    app.ui.daw.live_index = Some(index);
    app.ui.status = format!("{}: {}", text("loaded"), song.name);
    Ok(json!({ "song": index, "name": song.name }))
}

/// Step forward (`1`) or back (`-1`), stopping at either end of the show.
pub fn step(app: &mut SoundApp, delta: isize) -> Result<Value, String> {
    let count = app.ui.daw.show.as_ref().map_or(0, |show| show.songs.len());
    if count == 0 {
        return Err(text("no show loaded").to_owned());
    }
    let last = count as isize - 1;
    let index = match app.ui.daw.live_index {
        Some(current) => (current as isize + delta).clamp(0, last) as usize,
        None if delta > 0 => 0,
        None => last as usize,
    };
    go_to(app, index)
}

/// A song's session must be the one in front. Refusing an unsaved switch keeps the show from
/// silently throwing away edits, and keeps a half-finished save dialog out of a performance.
fn open_session(app: &mut SoundApp, path: &Path) -> Result<(), String> {
    let want = path.to_string_lossy().to_string();
    if app.engine.path.as_deref() == Some(want.as_str()) {
        return Ok(());
    }
    if !path.exists() {
        return Err(format!("{}: {}", path.display(), text("file not found")));
    }
    if app.engine.is_dirty() {
        return Err(text("save the open project before changing songs").to_owned());
    }
    app.run("session.open", json!({ "path": want }))?;
    Ok(())
}

/// Apply the song's mutes and solos by track name, and only where they differ from what is loaded.
fn recall_mix(app: &mut SoundApp, song: &ShowSong) -> Result<(), String> {
    let tracks: Vec<(String, bool, bool)> =
        app.engine.session().tracks.iter().map(|track| (track.name.clone(), track.mixer.mute, track.mixer.solo)).collect();
    for (name, muted, soloed) in tracks {
        let want_mute = song.mute.iter().any(|track| track == &name);
        if want_mute != muted {
            app.run("mix.mute", json!({ "tracks": [&name], "value": want_mute }))?;
        }
        let want_solo = song.solo.iter().any(|track| track == &name);
        if want_solo != soloed {
            app.run("mix.solo", json!({ "tracks": [&name], "value": want_solo }))?;
        }
    }
    Ok(())
}

/// Add the project in front as the next song of the show.
fn add_current(app: &mut SoundApp) {
    let Some(session) = app.engine.path.clone() else {
        app.ui.status = text("save the project first: a song points at a session file").to_owned();
        return;
    };
    if app.ui.daw.show.is_none() {
        app.ui.daw.show = Some(Show { name: text("Show").to_owned(), songs: Vec::new() });
    }
    let name = app.engine.session().name.clone();
    let tempo = None;
    let Some(show) = app.ui.daw.show.as_mut() else { return };
    if show.songs.iter().any(|song| song.session == session) {
        app.ui.status = format!("{name}: {}", text("already in the show"));
        return;
    }
    show.songs.push(ShowSong { name: name.clone(), session, tempo, mute: Vec::new(), solo: Vec::new(), notes: String::new() });
    app.ui.status = format!("{name}: {}", text("added to the show"));
    save_show(app);
}

/// Write the show back to its file, asking for a path the first time.
fn save_show(app: &mut SoundApp) {
    let Some(show) = app.ui.daw.show.clone() else { return };
    let path = match app.ui.daw.show_path.clone().map(PathBuf::from) {
        Some(path) => Some(path),
        None => {
            let suggested = Path::new(&show.name).with_extension(showfile::EXTENSION);
            app.services.pick_save.as_ref().and_then(|pick| pick("daw.show_save", &suggested))
        }
    };
    let Some(path) = path else { return };
    match show.save(&path) {
        Ok(()) => {
            app.ui.daw.show_path = Some(path.to_string_lossy().to_string());
            app.ui.status = format!("{}: {}", text("show saved"), path.display());
        }
        Err(e) => app.ui.status = crate::localization::error_text(&e),
    }
}

fn song_name(app: &SoundApp, index: Option<usize>) -> Option<String> {
    let index = index?;
    app.ui.daw.show.as_ref()?.songs.get(index).map(|song| song.name.clone())
}

fn next_name(app: &SoundApp) -> Option<String> {
    let show = app.ui.daw.show.as_ref()?;
    let index = app.ui.daw.live_index.map_or(0, |index| index + 1);
    show.songs.get(index).map(|song| song.name.clone())
}

fn report(app: &mut SoundApp, result: Result<Value, String>) {
    if let Err(e) = result {
        app.ui.status = crate::localization::error_text(&e);
    }
}

fn songs(count: usize) -> String {
    if count == 1 { text("1 song").to_owned() } else { format!("{count} {}", text("songs")) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;

    fn app() -> SoundApp {
        SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default())
    }

    #[test]
    fn stepping_without_a_show_says_so() {
        let mut app = app();
        assert!(step(&mut app, 1).is_err());
        assert!(go_to(&mut app, 0).is_err());
    }

    #[test]
    fn stepping_reports_a_missing_session_and_loads_nothing() {
        let mut app = app();
        let dir = std::env::temp_dir().join(format!("daw-live-step-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        app.ui.daw.show_path = Some(dir.join("set.dawshow").to_string_lossy().to_string());
        app.ui.daw.show = Some(Show {
            name: "Set".into(),
            songs: vec![
                ShowSong { name: "One".into(), session: "one.scraft".into(), ..ShowSong::default() },
                ShowSong { name: "Two".into(), session: "two.scraft".into(), ..ShowSong::default() },
            ],
        });
        // The songs point at files that do not exist, so loading reports a missing file rather
        // than walking off the list.
        let error = step(&mut app, -1).expect_err("a missing session file is reported");
        assert!(error.contains("file not found"), "{error}");
        assert_eq!(app.ui.daw.live_index, None);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn adding_a_project_without_a_path_explains_why_it_cannot() {
        let mut app = app();
        add_current(&mut app);
        assert!(app.ui.daw.show.is_none());
        assert!(app.ui.status.contains("session file"));
    }

    #[test]
    fn a_show_round_trips_through_save_and_open() {
        let dir = std::env::temp_dir().join(format!("daw-live-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join("set.dawshow");
        let mut app = app();
        app.ui.daw.show = Some(Show { name: "Set".into(), songs: Vec::new() });
        app.ui.daw.show_path = Some(path.to_string_lossy().to_string());
        save_show(&mut app);
        assert!(path.exists());
        app.ui.daw.show = None;
        open_show(&mut app, &path);
        assert_eq!(app.ui.daw.show.as_ref().map(|show| show.name.clone()), Some("Set".to_string()));
        assert_eq!(app.ui.daw.show_path, Some(path.to_string_lossy().to_string()));
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn the_last_song_has_no_next() {
        let mut app = app();
        app.ui.daw.show = Some(Show {
            name: "Set".into(),
            songs: vec![ShowSong { name: "One".into(), ..ShowSong::default() }, ShowSong { name: "Two".into(), ..ShowSong::default() }],
        });
        app.ui.daw.live_index = Some(1);
        assert_eq!(next_name(&app), None);
        app.ui.daw.live_index = Some(0);
        assert_eq!(next_name(&app).as_deref(), Some("Two"));
        app.ui.daw.live_index = None;
        assert_eq!(next_name(&app).as_deref(), Some("One"));
    }
}
