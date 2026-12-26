//! The Linux tray icon, and the window put away behind it.
//!
//! Closing the window during a set must not stop the pads, so while a tray shows the icon, closing
//! only puts the window away: the process, its audio and its MIDI go on. The icon's menu brings the
//! window back or quits. It is a StatusNotifierItem with a small `com.canonical.dbusmenu`, spoken
//! over the session bus.
//!
//! Everything here answers on the bus's own thread: a window that is put away may draw no frames,
//! so bringing it back cannot wait for one.

use soundcraft_ui_egui::localization::text;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use zbus::blocking::{Connection, connection, fdo::DBusProxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const APP: &str = "ai.storyteller.soundcraft";
const WINDOW_PATH: &str = "/ai/storyteller/soundcraft";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
/// The Hyprland workspace the window waits on: a special one, which is on no monitor until asked for.
const AWAY: &str = "special:soundcraft";
const SHOW: i32 = 1;
const QUIT: i32 = 2;

pub struct Tray {
    ctx: egui::Context,
    /// A tray is showing the icon, so a window put away can be brought back.
    shown: AtomicBool,
    hidden: AtomicBool,
    quit: AtomicBool,
}

impl Tray {
    /// Put the icon in the tray, now or when one appears. `None` without a session bus.
    pub fn start(ctx: &egui::Context) -> Option<Arc<Self>> {
        let tray = Arc::new(Self { ctx: ctx.clone(), shown: false.into(), hidden: false.into(), quit: false.into() });
        let served = connection::Builder::session()
            .and_then(|b| b.serve_at("/StatusNotifierItem", Item(Arc::clone(&tray), icon())))
            .and_then(|b| b.serve_at("/MenuBar", Menu(Arc::clone(&tray))))
            .and_then(|b| b.serve_at(WINDOW_PATH, Window(Arc::clone(&tray))))
            .and_then(connection::Builder::build);
        let connection = match served {
            Ok(c) => c,
            Err(e) => {
                log::warn!("no tray icon, so closing the window quits: {e}");
                return None;
            }
        };
        // Only the first copy running can be brought back by starting the app again.
        if let Err(e) = connection.request_name(APP) {
            log::info!("another copy is running: {e}");
        }
        let watched = Arc::clone(&tray);
        let spawned = std::thread::Builder::new().name("tray".into()).spawn(move || {
            if let Err(e) = watched.follow_the_tray(&connection) {
                watched.shown.store(false, Ordering::Release);
                log::warn!("the tray icon is gone, so closing the window quits: {e}");
            }
        });
        spawned.map_err(|e| log::warn!("no tray icon: {e}")).ok().map(|_| tray)
    }

    /// Register with the tray, and again whenever the desktop bar restarts.
    fn follow_the_tray(&self, connection: &Connection) -> zbus::Result<()> {
        let bus = DBusProxy::new(connection)?;
        let changes = bus.receive_name_owner_changed_with_args(&[(0, WATCHER)])?;
        self.register(connection);
        for change in changes {
            if change.args()?.new_owner().is_some() {
                self.register(connection);
            } else {
                self.shown.store(false, Ordering::Release);
            }
        }
        Ok(())
    }

    fn register(&self, connection: &Connection) {
        let name = connection.unique_name().map(|n| n.as_str()).unwrap_or_default();
        let done = connection.call_method(Some(WATCHER), "/StatusNotifierWatcher", Some(WATCHER), "RegisterStatusNotifierItem", &(name,));
        if let Err(e) = &done {
            log::info!("no tray yet: {e}");
        }
        self.shown.store(done.is_ok(), Ordering::Release);
    }

    /// Whether closing the window should put it away rather than quit.
    pub fn keeps_running(&self) -> bool {
        self.shown.load(Ordering::Acquire)
    }

    /// Whether Quit was chosen in the tray since the last call.
    pub fn take_quit(&self) -> bool {
        self.quit.swap(false, Ordering::AcqRel)
    }

    pub fn hide(&self) {
        self.hidden.store(true, Ordering::Release);
        if !hyprland::move_windows(AWAY, |workspace| workspace != AWAY) {
            // X11 unmaps the window. Wayland has no hiding, so other desktops there minimise it.
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
            if std::env::var_os("WAYLAND_DISPLAY").is_some() {
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
    }

    /// Bring the window back, or forward when it is not away. True when it was away.
    fn show(&self) -> bool {
        let was_hidden = self.hidden.swap(false, Ordering::AcqRel);
        let moved = hyprland::active_workspace().is_some_and(|here| hyprland::move_windows(&here, |workspace| workspace == AWAY));
        if moved || hyprland::running() {
            hyprland::focus();
        } else {
            if was_hidden {
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Visible(true));
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            }
            self.ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        self.ctx.request_repaint();
        was_hidden
    }

    fn choose(&self, item: i32) {
        // Quit shows the window too: it may have to ask about unsaved changes.
        if item == QUIT {
            self.quit.store(true, Ordering::Release);
        }
        if item == SHOW || item == QUIT {
            self.show();
        }
    }
}

/// Bring back the copy of the app that is put away in the tray. False when there is none.
pub fn show_running() -> bool {
    let Ok(connection) = Connection::session() else { return false };
    connection
        .call_method(Some(APP), WINDOW_PATH, Some("ai.storyteller.SoundCraft.Window"), "Show", &())
        .and_then(|reply| reply.body().deserialize::<bool>())
        .unwrap_or(false)
}

struct Window(Arc<Tray>);

#[zbus::interface(name = "ai.storyteller.SoundCraft.Window")]
impl Window {
    /// Bring a window that was put away back; false, and nothing done, when it is on screen.
    fn show(&self) -> bool {
        self.0.hidden.load(Ordering::Acquire) && self.0.show()
    }
}

type Pixmap = Vec<(i32, i32, Vec<u8>)>;

/// The app icon as the tray takes it: ARGB, most significant byte first.
fn icon() -> Pixmap {
    let png = include_bytes!("../../../assets/app-icon/hicolor/48x48/apps/ai.storyteller.soundcraft.png");
    let Ok(icon) = eframe::icon_data::from_png_bytes(png) else { return Vec::new() };
    let (Ok(width), Ok(height)) = (i32::try_from(icon.width), i32::try_from(icon.height)) else { return Vec::new() };
    let mut argb = icon.rgba;
    for pixel in argb.as_chunks_mut::<4>().0 {
        pixel.rotate_right(1);
    }
    vec![(width, height, argb)]
}

struct Item(Arc<Tray>, Pixmap);

#[zbus::interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }
    #[zbus(property)]
    fn id(&self) -> &str {
        "soundcraft"
    }
    #[zbus(property)]
    fn title(&self) -> &str {
        soundcraft_ui_egui::daw::PRODUCT
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }
    #[zbus(property)]
    fn icon_name(&self) -> &str {
        ""
    }
    #[zbus(property)]
    fn icon_pixmap(&self) -> Pixmap {
        self.1.clone()
    }
    #[zbus(property)]
    fn tool_tip(&self) -> (String, Pixmap, String, String) {
        (String::new(), Vec::new(), soundcraft_ui_egui::daw::PRODUCT.into(), String::new())
    }
    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }
    #[zbus(property)]
    fn menu(&self) -> OwnedObjectPath {
        ObjectPath::from_static_str_unchecked("/MenuBar").into()
    }
    fn activate(&self, _x: i32, _y: i32) {
        self.0.show();
    }
    fn secondary_activate(&self, _x: i32, _y: i32) {
        self.0.show();
    }
    fn context_menu(&self, _x: i32, _y: i32) {}
    fn scroll(&self, _delta: i32, _orientation: &str) {}
}

type Properties = HashMap<String, OwnedValue>;
type Node = (i32, Properties, Vec<OwnedValue>);

fn owned(value: impl Into<Value<'static>>) -> Option<OwnedValue> {
    OwnedValue::try_from(value.into()).ok()
}

fn properties(id: i32) -> Properties {
    let value = match id {
        SHOW => ("label", owned(text("Show"))),
        QUIT => ("label", owned(text("Quit"))),
        _ => ("children-display", owned("submenu")),
    };
    value.1.map(|v| (value.0.to_owned(), v)).into_iter().collect()
}

struct Menu(Arc<Tray>);

#[zbus::interface(name = "com.canonical.dbusmenu")]
impl Menu {
    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }
    #[zbus(property)]
    fn text_direction(&self) -> &str {
        "ltr"
    }
    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
    #[zbus(property)]
    fn icon_theme_path(&self) -> Vec<String> {
        Vec::new()
    }
    fn get_layout(&self, parent: i32, depth: i32, _names: Vec<String>) -> (u32, Node) {
        let children = if parent == 0 && depth != 0 {
            [SHOW, QUIT].into_iter().filter_map(|id| owned((id, properties(id), Vec::<OwnedValue>::new()))).collect()
        } else {
            Vec::new()
        };
        (1, (parent, properties(parent), children))
    }
    fn get_group_properties(&self, ids: Vec<i32>, _names: Vec<String>) -> Vec<(i32, Properties)> {
        let ids = if ids.is_empty() { vec![0, SHOW, QUIT] } else { ids };
        ids.into_iter().map(|id| (id, properties(id))).collect()
    }
    fn get_property(&self, id: i32, name: &str) -> zbus::fdo::Result<OwnedValue> {
        properties(id).remove(name).ok_or_else(|| zbus::fdo::Error::InvalidArgs(name.to_owned()))
    }
    fn event(&self, id: i32, event: &str, _data: Value<'_>, _time: u32) {
        if event == "clicked" {
            self.0.choose(id);
        }
    }
    fn event_group(&self, events: Vec<(i32, String, OwnedValue, u32)>) -> Vec<i32> {
        for (id, event, ..) in events {
            if event == "clicked" {
                self.0.choose(id);
            }
        }
        Vec::new()
    }
    fn about_to_show(&self, _id: i32) -> bool {
        false
    }
    fn about_to_show_group(&self, _ids: Vec<i32>) -> (Vec<i32>, Vec<i32>) {
        (Vec::new(), Vec::new())
    }
}

/// Hyprland shows no minimised windows and Wayland cannot hide one, so there the windows move to a
/// workspace that is on no monitor.
mod hyprland {
    use serde_json::Value;
    use std::process::Command;

    pub fn running() -> bool {
        std::env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some()
    }

    fn ask(what: &str) -> Option<Value> {
        let out = Command::new("hyprctl").args(["-j", what]).output().ok()?;
        serde_json::from_slice(&out.stdout).ok()
    }

    /// Dispatch in the Lua form of current versions, or else in the classic one.
    fn dispatch(lua: &str, classic: [&str; 2]) -> bool {
        let ok = |args: &[&str]| {
            Command::new("hyprctl").arg("dispatch").args(args).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == "ok")
        };
        ok(&[lua]) || ok(&classic)
    }

    /// The addresses of this process's windows, with the workspace each is on.
    fn windows() -> Vec<(String, String)> {
        let Some(Value::Array(clients)) = running().then(|| ask("clients")).flatten() else { return Vec::new() };
        let pid = u64::from(std::process::id());
        let mine = clients.iter().filter(|c| c.get("pid").and_then(Value::as_u64) == Some(pid));
        mine.filter_map(|c| Some((c.get("address")?.as_str()?.to_owned(), c.get("workspace")?.get("name")?.as_str()?.to_owned()))).collect()
    }

    pub fn active_workspace() -> Option<String> {
        running().then(|| ask("activeworkspace")).flatten()?.get("name")?.as_str().map(str::to_owned)
    }

    /// Move this process's windows whose workspace `from` accepts. True when every one moved.
    pub fn move_windows(to: &str, from: impl Fn(&str) -> bool) -> bool {
        let mut moving = windows();
        moving.retain(|(_, workspace)| from(workspace));
        // A numbered workspace goes by its number, a named one by `name:`.
        let to = if to.starts_with("special:") || to.parse::<i32>().is_ok() { to.to_owned() } else { format!("name:{to}") };
        !moving.is_empty()
            && moving.iter().all(|(window, _)| {
                dispatch(
                    &format!("hl.dsp.window.move({{ workspace = \"{to}\", follow = false, window = \"address:{window}\" }})"),
                    ["movetoworkspacesilent", &format!("{to},address:{window}")],
                )
            })
    }

    pub fn focus() {
        if let Some((window, _)) = windows().first() {
            dispatch(&format!("hl.dsp.focus({{ window = \"address:{window}\" }})"), ["focuswindow", &format!("address:{window}")]);
        }
    }
}
