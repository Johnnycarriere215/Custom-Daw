//! Live mode: the setlist, and the only place a song change happens.
//!
//! Nothing here advances on its own. A song loads when its row, Next or Previous is clicked, so the
//! show follows the player and never the clock. A song load opens its session, sets the song's
//! tempo and recalls its mutes and solos, each through ordinary engine commands.

use super::PRODUCT;
use super::chrome::{cell, mark, row};
use super::showfile::{self, Show, ShowSong};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Align2, Layout, RichText, Ui, vec2};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    load_saved_show(app);
    let t = Tokens::current();
    // Below the menu bar only; see `home::show`.
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.window_bg);
    header(app, ui);
    footer(app, ui);
    setlist(app, ui);
    let ctx = ui.ctx().clone();
    prompt(app, &ctx);
}

fn header(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Panel::top("live_header").exact_size(44.0).frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(12, 6))).show(
        ui,
        |ui| {
            ui.horizontal_centered(|ui| {
                let (mark_rect, _) = ui.allocate_exact_size(vec2(20.0, 20.0), egui::Sense::hover());
                mark(ui.painter(), mark_rect);
                ui.add_space(6.0);
                ui.label(RichText::new(PRODUCT).font(bold(14.0)).color(t.text));
                ui.add_space(10.0);
                ui.separator();
                let name = app.ui.daw.show.as_ref().map_or_else(|| text("No show loaded").to_owned(), |show| show.name.clone());
                ui.label(RichText::new(name).font(regular(13.5)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.button(text("Open Show…")).clicked() {
                        pick_show(app);
                    }
                    let can_add = app.engine.path.is_some();
                    if ui.add_enabled(can_add, egui::Button::new(text("Add Current Project"))).clicked() {
                        add_current(app);
                    }
                    let can_save = app.ui.daw.show.is_some();
                    if ui.add_enabled(can_save, egui::Button::new(text("Save Show…"))).clicked() {
                        save_show(app);
                    }
                });
            });
        },
    );
}

fn footer(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Panel::bottom("live_footer")
        .exact_size(54.0)
        .frame(egui::Frame::NONE.fill(t.toolbar_bg).inner_margin(egui::Margin::symmetric(12, 9)))
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let count = app.ui.daw.show.as_ref().map_or(0, |show| show.songs.len());
                let can_step = count > 0;
                if ui.add_enabled(can_step, egui::Button::new(RichText::new(text("◀ Previous")).size(13.0))).clicked() {
                    let result = step(app, -1);
                    report(app, result);
                }
                if ui.add_enabled(can_step, egui::Button::new(RichText::new(text("Next ▶")).size(13.0))).clicked() {
                    let result = step(app, 1);
                    report(app, result);
                }
                ui.add_space(12.0);
                let now = song_name(app, app.ui.daw.live_index);
                let next = next_name(app);
                let now = now.map_or_else(|| text("nothing loaded").to_owned(), |name| name);
                let next = next.map_or_else(|| text("end of show").to_owned(), |name| name);
                ui.label(RichText::new(format!("{}: {now}", text("Now"))).font(bold(12.5)).color(t.text));
                ui.add_space(10.0);
                ui.label(RichText::new(format!("{}: {next}", text("Next"))).font(regular(12.0)).color(t.text_dim));
            });
        });
}

fn setlist(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        ui.add_space(10.0);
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
            let (rect, response) = row(ui, 54.0, current == Some(index));
            cell(ui, rect, 12.0, Align2::LEFT_CENTER, &format!("{:02}", index + 1), regular(12.0), t.text_dim);
            cell(ui, rect, 46.0, Align2::LEFT_CENTER, &song.name, bold(15.0), t.text);
            let session = Path::new(&song.session).file_name().map_or_else(|| song.session.clone(), |n| n.to_string_lossy().to_string());
            let tempo = song.tempo.map_or_else(|| text("session tempo").to_owned(), |bpm| format!("{bpm:.0} BPM"));
            let right = format!("{session}  ·  {tempo}");
            cell(ui, rect, 12.0, Align2::RIGHT_CENTER, &right, regular(11.0), t.text_dim);
            if response.clicked() {
                go = Some(index);
            }
            ui.add_space(2.0);
        }
        if let Some(index) = go {
            let result = go_to(app, index);
            report(app, result);
        }
        ui.add_space(12.0);
    });
}

fn empty(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    ui.vertical_centered(|ui| {
        ui.add_space(56.0);
        ui.label(RichText::new(text("No show loaded")).font(bold(17.0)).color(t.text));
        ui.add_space(6.0);
        ui.label(
            RichText::new(text("A show (.dawshow) is a setlist of session files: one row per song, opened only when you ask for it."))
                .font(regular(12.5))
                .color(t.text_dim),
        );
        ui.add_space(14.0);
        if ui.add_sized(vec2(180.0, 34.0), egui::Button::new(RichText::new(text("Open Show…")).size(13.5))).clicked() {
            pick_show(app);
        }
        ui.add_space(8.0);
        ui.label(RichText::new(text("Set up a project in Studio, then use Add Current Project here.")).font(regular(11.5)).color(t.text_dim));
    });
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
}
