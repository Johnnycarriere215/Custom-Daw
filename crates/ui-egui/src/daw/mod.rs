//! The DAW shell: the Home, Studio and Live screens drawn over the existing engine.
//!
//! The shell owns no audio path of its own. Everything it draws runs an engine command through
//! [`SoundApp::run`], so undo, the command line and the MCP server keep seeing the same edits as
//! the rest of the application.

pub(crate) mod chrome;
pub(crate) mod effects;
pub(crate) mod home;
pub(crate) mod keyboard;
mod live;
mod mixer;
pub(crate) mod showfile;
pub(crate) mod sidebar;

pub use chrome::{HEIGHT as CHROME_HEIGHT, STACKED_HEIGHT as CHROME_STACKED_HEIGHT};
pub(crate) use keyboard::release_all as keyboard_release_all;
pub use keyboard::{KITS, SOUNDS, keys_panel, pads_active};
pub(crate) use keyboard::{kit_pads, plays_kit};
pub use live::open_show;
pub use showfile::{Show, ShowSong};

use crate::{MainWindow, SoundApp, edit_window, mix_window};
use serde_json::{Value, json};

/// The product name the shell shows. Crates and file formats keep their upstream names.
pub const PRODUCT: &str = "DAW";

/// Which screen fills the main window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Screen {
    Home,
    /// The Edit or Mix studio window, exactly as it was before the shell existed.
    #[default]
    Studio,
    Live,
}

impl Screen {
    pub const ALL: [Self; 3] = [Self::Home, Self::Studio, Self::Live];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Studio => "studio",
            Self::Live => "live",
        }
    }

    /// The label on the screen buttons.
    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Studio => "Studio",
            Self::Live => "Live",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|screen| screen.id().eq_ignore_ascii_case(name.trim()))
    }

    /// The id the tutorial uses to find this screen's top-bar button.
    pub const fn mark(self) -> &'static str {
        match self {
            Self::Home => "btn_home",
            Self::Studio => "btn_studio",
            Self::Live => "btn_live",
        }
    }
}

/// Which screen the application opens on (`ui.daw_start`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartScreen {
    Home,
    /// Reopen on whichever screen was in front when the app last closed.
    #[default]
    Last,
    Studio,
    Live,
}

impl StartScreen {
    pub const ALL: [Self; 4] = [Self::Last, Self::Home, Self::Studio, Self::Live];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Home => "home",
            Self::Last => "last",
            Self::Studio => "studio",
            Self::Live => "live",
        }
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Home => "Home",
            Self::Last => "Last used",
            Self::Studio => "Studio",
            Self::Live => "Live",
        }
    }

    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|start| start.id().eq_ignore_ascii_case(name.trim()))
    }

    /// The screen to open on, given the one that was in front when the app closed.
    pub fn resolve(self, last: Screen) -> Screen {
        match self {
            Self::Home => Screen::Home,
            Self::Last => last,
            Self::Studio => Screen::Studio,
            Self::Live => Screen::Live,
        }
    }
}

/// The shell's saved state. The loaded show is not serialised: the show file is its own record,
/// and a stale copy in the preferences would hide an edit made in a text editor.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct DawState {
    /// The screen in front.
    pub screen: Screen,
    /// Which screen to open on.
    pub start: StartScreen,
    /// The show file Live mode works from.
    pub show_path: Option<String>,
    /// The song of that show currently loaded, if any.
    pub live_index: Option<usize>,
    /// The Mixer floats above the Edit window (Window › Floating Mixer).
    pub mixer_float: bool,
    /// The floating Mixer's last rectangle as `[x, y, width, height]`.
    pub mixer_rect: Option<[f32; 4]>,
    /// Live shows the session setlist (the `.dawshow` screen) instead of the Live sound sets.
    #[serde(default)]
    pub session_setlist: bool,
    /// The show read from `show_path`; loaded on the first Live frame.
    #[serde(skip)]
    pub show: Option<Show>,
    /// Sidebar state: `None` follows the screen (open on Home and Live, collapsed in Studio).
    #[serde(default)]
    pub sidebar_open: Option<bool>,
    /// Text of the Open Show path prompt, while it is open. Desktop hosts use a native picker
    /// instead, so this only appears where no picker is available.
    #[serde(skip)]
    pub prompt: Option<String>,
}

/// Create one named track through the same command the menus run. The Home screen's quick-add
/// buttons and the Tracks panel's "+" both use it, so a new track is one tap away in either place.
pub fn add_track(app: &mut SoundApp, kind: &str, name: &str) {
    let _ = app.run("track.new", json!({ "kind": kind, "name": name }));
}

/// Draw the screen in front, then the windows that float over every screen.
pub fn show(app: &mut SoundApp, ui: &mut egui::Ui) {
    // Live mode's pads play the song in front whenever its screen is open, and the session takes it
    // back the moment Live is left.
    let live = app.ui.daw.screen == Screen::Live && !app.ui.daw.session_setlist;
    if live && app.live.staged != Some(app.live.song) && app.live.song().is_some() {
        app.stage_live();
    } else if !live && app.live.staged.is_some() {
        app.unstake_live();
    }
    sidebar::show(app, ui);
    match app.ui.daw.screen {
        Screen::Home => home::show(app, ui),
        Screen::Studio => studio(app, ui),
        Screen::Live => {
            // Live mode is its own thing: the sound sets and the pads. The session setlist the
            // shell was built with is still there, one pill away.
            if app.ui.daw.session_setlist {
                live::show(app, ui);
            } else {
                app.live_screen(ui);
            }
        }
    }
    if app.ui.daw.mixer_float && app.ui.daw.screen != Screen::Home {
        mixer::show(app, ui.ctx());
    }
}

/// The studio: the Edit or Mix window, with the session room left to it. Navigation and panel
/// buttons live in the shared sidebar, so no second bar sits above the toolbar.
fn studio(app: &mut SoundApp, ui: &mut egui::Ui) {
    match if app.ui.mix_separate { MainWindow::Edit } else { app.ui.window } {
        MainWindow::Edit => edit_window::show(app, ui),
        MainWindow::Mix => mix_window::show(app, ui),
    }
}

/// The shell's control-channel methods, dispatched to [`run_ui_command`] by `control.rs`.
pub const COMMANDS: &[&str] =
    &["ui.screen", "ui.daw_start", "window.mixer_float", "daw.show_open", "daw.show_song", "daw.show_next", "daw.show_prev"];

/// The shell's own commands (`ui.screen`, `ui.daw_start`, `window.mixer_float`, `daw.show_*`).
/// Returns `None` for anything else, leaving the command to the engine.
pub fn run_ui_command(app: &mut SoundApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    let result = match id {
        "ui.screen" => match p.get("screen").and_then(Value::as_str) {
            None => json!({ "screen": app.ui.daw.screen.id() }),
            Some(name) => match Screen::parse(name) {
                Some(screen) => {
                    app.ui.daw.screen = screen;
                    json!({ "screen": screen.id() })
                }
                None => return Some(Err(format!("unknown screen `{name}` (home, studio or live)"))),
            },
        },
        "ui.daw_start" => match p.get("screen").and_then(Value::as_str) {
            None => json!({ "start": app.ui.daw.start.id() }),
            Some(name) => match StartScreen::parse(name) {
                Some(start) => {
                    app.ui.daw.start = start;
                    json!({ "start": start.id() })
                }
                None => return Some(Err(format!("unknown start screen `{name}` (last, home, studio or live)"))),
            },
        },
        "window.mixer_float" => {
            app.ui.daw.mixer_float = p.get("value").and_then(Value::as_bool).unwrap_or(!app.ui.daw.mixer_float);
            json!({ "value": app.ui.daw.mixer_float })
        }
        "daw.show_open" => {
            let Some(path) = p.get("path").and_then(Value::as_str) else {
                return Some(Err("daw.show_open needs a path".into()));
            };
            open_show(app, std::path::Path::new(path));
            json!({ "path": path })
        }
        "daw.show_song" => {
            let Some(index) = p.get("index").and_then(Value::as_u64).filter(|index| *index < u32::MAX as u64) else {
                return Some(Err("daw.show_song needs an index".into()));
            };
            match live::go_to(app, index as usize) {
                Ok(v) => v,
                Err(e) => return Some(Err(e)),
            }
        }
        "daw.show_next" => match live::step(app, 1) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        },
        "daw.show_prev" => match live::step(app, -1) {
            Ok(v) => v,
            Err(e) => return Some(Err(e)),
        },
        _ => return None,
    };
    Some(Ok(result))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;

    fn app() -> SoundApp {
        SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default())
    }

    #[test]
    fn the_studio_screen_is_the_default_so_existing_layouts_still_load() {
        let ui = crate::UiState::default();
        assert_eq!(ui.daw.screen, Screen::Studio);
        assert_eq!(ui.daw.start, StartScreen::Last);
        assert!(!ui.daw.mixer_float);
    }

    #[test]
    fn screens_round_trip_through_prefs_and_parse_by_name() {
        for screen in Screen::ALL {
            assert_eq!(Screen::parse(screen.id()), Some(screen));
        }
        for start in StartScreen::ALL {
            assert_eq!(StartScreen::parse(start.id()), Some(start));
        }
        assert_eq!(Screen::parse(" Live "), Some(Screen::Live));
        assert_eq!(Screen::parse("stage"), None);

        let mut ui = crate::UiState::default();
        ui.daw.screen = Screen::Live;
        ui.daw.start = StartScreen::Home;
        let back: crate::UiState = serde_json::from_value(serde_json::to_value(&ui).unwrap_or_default()).unwrap_or_default();
        assert_eq!(back.daw.screen, Screen::Live);
        assert_eq!(back.daw.start, StartScreen::Home);
    }

    #[test]
    fn the_screen_command_sets_reports_and_validates() {
        let mut app = app();
        assert_eq!(app.run("ui.screen", json!({})), Ok(json!({ "screen": "studio" })));
        assert_eq!(app.run("ui.screen", json!({ "screen": "live" })), Ok(json!({ "screen": "live" })));
        assert_eq!(app.ui.daw.screen, Screen::Live);
        assert!(app.run("ui.screen", json!({ "screen": "stage" })).is_err());
        assert_eq!(app.ui.daw.screen, Screen::Live);
        assert_eq!(app.run("ui.daw_start", json!({ "screen": "home" })), Ok(json!({ "start": "home" })));
        assert_eq!(StartScreen::Home.resolve(Screen::Studio), Screen::Home);
        assert_eq!(StartScreen::Last.resolve(Screen::Studio), Screen::Studio);
    }

    #[test]
    fn the_floating_mixer_toggles_and_remembers_its_rectangle() {
        let mut app = app();
        assert_eq!(app.run("window.mixer_float", json!({})), Ok(json!({ "value": true })));
        assert_eq!(app.run("window.mixer_float", json!({ "value": false })), Ok(json!({ "value": false })));
        app.ui.daw.mixer_rect = Some([40.0, 60.0, 900.0, 500.0]);
        let saved = serde_json::to_value(&app.ui).unwrap_or_default();
        assert_eq!(saved["daw"]["mixer_rect"][2], json!(900.0));
    }
}
