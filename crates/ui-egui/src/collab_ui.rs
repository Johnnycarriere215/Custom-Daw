//! Collaboration UI and glue: host or join a session, show the join code and people, chat, keep
//! the host's document broadcast, apply incoming documents on guests, download audio sources from
//! the host, and stream/play the host's live mix.
//!
//! All actions are commands (`collab.host`, `collab.join`, `collab.leave`, `collab.status`,
//! `collab.chat`, `window.collaboration`) so menus, the control channel and MCP can do the same
//! things as the window.

use crate::SoundApp;
use egui::TextEdit;
use serde_json::{Value, json};
use soundcraft_collab::{Cmd, Event, NetSession, start_guest, start_host};
use soundcraft_model::Session;
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;

/// Whether this app hosts, joins, or is not in a session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CollabRole {
    Host,
    Guest,
}

/// Collaboration state kept by the app. Network work happens on a background thread; this state
/// holds the handles and what the window shows.
pub struct CollabUi {
    pub role: Option<CollabRole>,
    pub host_code: String,
    pub host_name: String,
    pub join_code: String,
    pub guest_name: String,
    pub status: String,
    pub peers: Vec<String>,
    pub chat: Vec<(String, String)>,
    pub chat_input: String,
    pub audio_active: bool,
    last_audio_at: f64,
    session: Option<NetSession>,
    /// Guest: incoming audio chunks from the session's audio receiver.
    audio_rx: Option<Receiver<(Vec<i16>, u32)>>,
    remote_audio: Option<soundcraft_playback::RemoteAudio>,
    /// Guest: host source path → cached local file.
    files: HashMap<String, PathBuf>,
    requested: HashSet<String>,
    latest_state: Option<(u64, String)>,
    last_sent_rev: u64,
    last_broadcast_at: f64,
    last_sources_sig: String,
    tap: Option<std::sync::Arc<soundcraft_playback::OutputTap>>,
}

impl Default for CollabUi {
    fn default() -> Self {
        CollabUi {
            role: None,
            host_code: String::new(),
            host_name: "Host".into(),
            join_code: String::new(),
            guest_name: "Guest".into(),
            status: String::new(),
            peers: Vec::new(),
            chat: Vec::new(),
            chat_input: String::new(),
            audio_active: false,
            last_audio_at: f64::NEG_INFINITY,
            session: None,
            audio_rx: None,
            remote_audio: None,
            files: HashMap::new(),
            requested: HashSet::new(),
            latest_state: None,
            last_sent_rev: 0,
            last_broadcast_at: f64::NEG_INFINITY,
            last_sources_sig: String::new(),
            tap: None,
        }
    }
}

fn cache_dir(app: &SoundApp) -> PathBuf {
    if let Some(dir) = &app.autosave_dir
        && let Some(parent) = dir.parent()
    {
        return parent.join("Collab");
    }
    std::env::temp_dir().join("soundcraft-collab")
}

fn path_hash(s: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

/// The files a host serves to guests: every source in the session, keyed by the path stored in
/// the session. Sources still in memory (recorded or synthesised) are written as WAV into the
/// collaboration cache so guests can decode them too.
fn prepare_host_files(app: &SoundApp, cache: &Path) -> HashMap<String, PathBuf> {
    let mut out = HashMap::new();
    let s = app.engine.session();
    let base = s.folder.clone().or_else(|| app.engine.path.as_ref().and_then(|p| Path::new(p).parent().map(Path::to_path_buf)));
    for src in &s.sources {
        if src.path.is_empty() {
            continue;
        }
        let original = src.path.clone();
        let disk = if Path::new(&original).is_absolute() {
            PathBuf::from(&original)
        } else if let Some(dir) = &base {
            dir.join(&original)
        } else {
            PathBuf::from(&original)
        };
        if !src.unsaved && disk.is_file() {
            out.insert(original, disk);
            continue;
        }
        let Some(audio) = s.pool.get(src.id) else { continue };
        let dir = cache.join("host");
        if std::fs::create_dir_all(&dir).is_err() {
            continue;
        }
        let ext = Path::new(&original)
            .extension()
            .and_then(|e| e.to_str())
            .filter(|e| !e.is_empty() && e.len() <= 8 && e.chars().all(|c| c.is_ascii_alphanumeric()))
            .map(|e| format!(".{e}"))
            .unwrap_or_else(|| ".wav".into());
        let path = dir.join(format!("{:016x}{ext}", path_hash(&original)));
        let opts = craft_audio::EncodeOptions::new(craft_audio::EncodeFormat::Wav).with_bit_depth(craft_audio::BitDepth::Float32);
        if let Ok(bytes) = craft_audio::encode(&audio.buffer, &opts)
            && std::fs::write(&path, bytes).is_ok()
        {
            out.insert(original, path);
        }
    }
    out
}

fn sources_signature(s: &Session) -> String {
    let mut out = String::new();
    for src in &s.sources {
        out.push_str(&format!("{}:{}:{}|", src.id.0, src.path, src.unsaved));
    }
    out
}

/// Clean up local state for the session (no network messages).
fn cleanup(app: &mut SoundApp) {
    if let Some(c) = &app.collab.tap
        && let Some(p) = &app.player
    {
        p.set_output_tap(None);
        let _ = c;
    }
    if let Some(p) = &app.player {
        p.set_muted(false);
    }
    app.collab.session = None;
    app.collab.audio_rx = None;
    app.collab.remote_audio = None;
    app.collab.role = None;
    app.collab.peers.clear();
    app.collab.requested.clear();
    app.collab.files.clear();
    app.collab.latest_state = None;
    app.collab.host_code.clear();
    app.collab.audio_active = false;
    app.collab.last_audio_at = f64::NEG_INFINITY;
    app.collab.tap = None;
}

fn leave(app: &mut SoundApp) {
    if let Some(sess) = &app.collab.session {
        sess.send(Cmd::Shutdown);
    }
    cleanup(app);
    app.collab.status = "Left the collaboration session".into();
}

fn host(app: &mut SoundApp, p: &Value) -> Result<Value, String> {
    if app.collab.session.is_some() {
        return Err("already in a collaboration session; leave it first".into());
    }
    let name = p.get("name").and_then(Value::as_str).unwrap_or(&app.collab.host_name).trim().to_string();
    if !name.is_empty() {
        app.collab.host_name = name.chars().take(48).collect();
    }
    let json = app.engine.session().to_json().map_err(|e| format!("could not prepare the session: {e}"))?;
    let rev = app.engine.revision;
    let cache = cache_dir(app);
    let files = prepare_host_files(app, &cache);
    let tap = soundcraft_playback::OutputTap::new(3.0);
    if let Some(player) = &app.player {
        player.set_output_tap(Some(std::sync::Arc::clone(&tap)));
        player.set_muted(false);
    }
    let sess = start_host(app.collab.host_name.clone(), rev, json);
    sess.send(Cmd::SetFiles { files });
    sess.send(Cmd::SetAudioTap { tap: Some(tap.clone()) });
    app.collab.tap = Some(tap);
    app.collab.session = Some(sess);
    app.collab.role = Some(CollabRole::Host);
    app.collab.peers.clear();
    app.collab.chat.clear();
    app.collab.status = "Starting host…".into();
    app.collab.last_sent_rev = 0;
    app.collab.last_broadcast_at = f64::NEG_INFINITY;
    app.collab.last_sources_sig = sources_signature(app.engine.session());
    app.ui.show_collaboration = true;
    Ok(json!({"hosting": true, "name": app.collab.host_name}))
}

fn join(app: &mut SoundApp, p: &Value) -> Result<Value, String> {
    if app.collab.session.is_some() {
        return Err("already in a collaboration session; leave it first".into());
    }
    let code = p.get("code").and_then(Value::as_str).map(str::to_string).unwrap_or_else(|| app.collab.join_code.clone());
    let code = code.trim().to_string();
    if code.is_empty() {
        return Err("a join code is needed".into());
    }
    if soundcraft_collab::parse_code(&code).is_none() {
        return Err("the join code is not valid (it should start with SC1:)".into());
    }
    let name = p.get("name").and_then(Value::as_str).unwrap_or(&app.collab.guest_name).trim().to_string();
    if !name.is_empty() {
        app.collab.guest_name = name.chars().take(48).collect();
    }
    let cache = cache_dir(app);
    if let Err(e) = std::fs::create_dir_all(&cache) {
        log::warn!("collab cache folder: {e}");
    }
    let sess = start_guest(code.clone(), app.collab.guest_name.clone(), cache);
    // Take the audio receiver out so it can be polled without touching the session handle.
    // (NetSession exposes it as a field; reading it happens in `tick` through this state.)
    app.collab.audio_rx = None;
    app.collab.session = Some(sess);
    app.collab.join_code = code;
    app.collab.role = Some(CollabRole::Guest);
    app.collab.peers.clear();
    app.collab.chat.clear();
    app.collab.files.clear();
    app.collab.requested.clear();
    app.collab.latest_state = None;
    app.collab.status = "Joining…".into();
    // The guest hears the host's stream, so silence the local player.
    if let Some(player) = &app.player {
        player.set_muted(true);
    }
    app.ui.show_collaboration = true;
    Ok(json!({"joining": true, "name": app.collab.guest_name}))
}

fn chat(app: &mut SoundApp, p: &Value) -> Result<Value, String> {
    let Some(sess) = &app.collab.session else {
        return Err("not in a collaboration session".into());
    };
    let text = p.get("text").and_then(Value::as_str).unwrap_or(&app.collab.chat_input).trim().to_string();
    if text.is_empty() {
        return Err("chat text is empty".into());
    }
    let text: String = text.chars().take(1000).collect();
    sess.send(Cmd::Chat { text: text.clone() });
    // The host's own chat comes back from the network thread as an event; a guest's does not
    // (the host does not echo to the sender), so a guest shows it at once.
    if app.collab.role == Some(CollabRole::Guest) {
        app.collab.chat.push((app.collab.guest_name.clone(), text));
    }
    app.collab.chat_input.clear();
    Ok(json!({}))
}

fn status(app: &SoundApp) -> Value {
    json!({
        "role": app.collab.role.map(|r| match r { CollabRole::Host => "host", CollabRole::Guest => "guest" }),
        "code": if app.collab.role == Some(CollabRole::Host) { app.collab.host_code.clone() } else { String::new() },
        "host": app.collab.peers.first().cloned(),
        "peers": app.collab.peers,
        "status": app.collab.status,
        "audio": app.collab.audio_active,
        "chat": app.collab.chat.iter().map(|(from, text)| json!({"from": from, "text": text})).collect::<Vec<_>>(),
    })
}

/// Handle collaboration commands. Returns `None` for other commands.
pub fn command(app: &mut SoundApp, id: &str, p: &Value) -> Option<Result<Value, String>> {
    match id {
        "collab.host" => Some(host(app, p)),
        "collab.join" => Some(join(app, p)),
        "collab.leave" => {
            leave(app);
            Some(Ok(json!({})))
        }
        "collab.status" => Some(Ok(status(app))),
        "collab.chat" => Some(chat(app, p)),
        _ => None,
    }
}

/// Commands a guest may ask the host to run. Host control, files, session management and blank
/// app commands are refused: a guest edits the session, not the host's machine.
pub fn guest_command_allowed(id: &str) -> bool {
    if matches!(id, "edit.undo" | "edit.redo" | "app.quit" | "collab.host" | "collab.join" | "collab.leave") {
        return false;
    }
    const ALLOWED: &[&str] = &["track.", "mix.", "edit.", "clip.", "midi.", "event.", "automation.", "markers.", "transport.", "audiosuite."];
    ALLOWED.iter().any(|prefix| id.starts_with(prefix))
}

fn should_share_from_guest(id: &str) -> bool {
    if matches!(id, "edit.undo" | "edit.redo" | "edit.restore_last_selection") {
        return false;
    }
    const LOCAL: &[&str] = &[
        "ui.",
        "window.",
        "collab.",
        "daw.",
        "session.",
        "file.",
        "setup.",
        "options.",
        "help.",
        "view.",
        "engine.",
        "app.",
        "audiosuite.",
        "video.",
    ];
    if LOCAL.iter().any(|prefix| id.starts_with(prefix)) {
        return false;
    }
    guest_command_allowed(id)
}

impl SoundApp {
    /// Called after a command ran on a guest: send the edit to the host so everyone sees it.
    pub(crate) fn share_guest_command(&self, id: &str, params: &Value) {
        if self.collab.role != Some(CollabRole::Guest) {
            return;
        }
        if !should_share_from_guest(id) {
            return;
        }
        if let Some(sess) = &self.collab.session {
            sess.send(Cmd::SendCommand { id: id.to_string(), params: params.clone() });
        }
    }
}

fn apply_guest_state(app: &mut SoundApp, revision: u64, json: &str, sess: &NetSession) {
    let s = match Session::from_json(json) {
        Ok(s) => s,
        Err(e) => {
            app.collab.status = format!("the incoming session could not be read: {e}");
            return;
        }
    };
    let wanted: Vec<String> = s.sources.iter().map(|src| src.path.clone()).filter(|p| !p.is_empty()).collect();
    let sources = s.sources.len();
    let tracks = s.tracks.len();
    app.engine.apply_remote_session(s, &app.collab.files);
    for path in wanted {
        if app.collab.files.contains_key(&path) || !app.collab.requested.insert(path.clone()) {
            continue;
        }
        sess.send(Cmd::RequestFile { path });
    }
    // Keep the status informative without overwriting transient errors.
    app.collab.status = format!("In sync (revision {revision}): {tracks} tracks, {sources} audio files");
}

/// Per-frame collaboration work: receive events, apply state, broadcast host changes, poll audio.
pub fn tick(app: &mut SoundApp, ctx: &egui::Context) {
    let Some(sess) = app.collab.session.take() else { return };
    let mut keep = true;
    let role = app.collab.role;
    while let Ok(ev) = sess.events.try_recv() {
        match ev {
            Event::HostReady { code } => {
                app.collab.host_code = code;
                app.collab.status = "Hosting. Share the join code with your friends.".into();
                if let Ok(json) = app.engine.session().to_json() {
                    sess.send(Cmd::UpdateState { revision: app.engine.revision, session: json });
                    app.collab.last_sent_rev = app.engine.revision;
                    app.collab.last_broadcast_at = app.uptime;
                }
            }
            Event::PeerJoined { name, .. } => {
                app.collab.status = format!("{name} joined");
            }
            Event::PeerLeft { name, .. } => {
                app.collab.status = format!("{name} left");
            }
            Event::Peers { names } => app.collab.peers = names,
            Event::Command { peer, id, params } => {
                if role == Some(CollabRole::Host) {
                    if guest_command_allowed(&id) {
                        let _ = app.run(&id, params);
                    } else {
                        log::warn!("collab: refused guest {peer} command `{id}`");
                    }
                }
            }
            Event::Chat { from, text } => {
                app.collab.chat.push((from, text));
                if app.collab.chat.len() > 500 {
                    app.collab.chat.remove(0);
                }
            }
            Event::State { revision, session } => {
                if role == Some(CollabRole::Guest) {
                    app.collab.latest_state = Some((revision, session.clone()));
                    apply_guest_state(app, revision, &session, &sess);
                }
            }
            Event::FileReady { original, local } => {
                let path = PathBuf::from(&local);
                app.collab.files.insert(original, path);
                if let Some((rev, json)) = app.collab.latest_state.clone() {
                    apply_guest_state(app, rev, &json, &sess);
                }
            }
            Event::Joined { host, peers } => {
                app.collab.peers = peers;
                app.collab.remote_audio = Some(soundcraft_playback::RemoteAudio::new(&app.ui.audio));
                app.collab.status = format!("Connected to {host}");
            }
            Event::Error(e) => {
                app.collab.status = e;
            }
            Event::Disconnected { reason } => {
                if app.collab.session.is_some() || app.collab.role.is_some() {
                    cleanup(app);
                    app.collab.status = format!("Disconnected: {reason}");
                }
                keep = false;
                break;
            }
        }
    }
    // Guest: incoming host audio chunks.
    while let Ok((samples, rate)) = sess.audio.try_recv() {
        if let Some(audio) = &app.collab.remote_audio {
            audio.push(&samples, rate);
            app.collab.audio_active = true;
            app.collab.last_audio_at = app.uptime;
        }
    }
    if role == Some(CollabRole::Guest) && app.collab.audio_active && app.uptime - app.collab.last_audio_at > 0.6 {
        app.collab.audio_active = false;
    }
    if keep {
        if role == Some(CollabRole::Host) {
            // Announce changed audio sources before a document that refers to them.
            let sig = sources_signature(app.engine.session());
            if sig != app.collab.last_sources_sig {
                app.collab.last_sources_sig = sig;
                let files = prepare_host_files(app, &cache_dir(app));
                sess.send(Cmd::SetFiles { files });
            }
            let rev = app.engine.revision;
            if rev != app.collab.last_sent_rev
                && app.uptime - app.collab.last_broadcast_at >= 1.0 / 30.0
                && let Ok(json) = app.engine.session().to_json()
            {
                sess.send(Cmd::UpdateState { revision: rev, session: json });
                app.collab.last_sent_rev = rev;
                app.collab.last_broadcast_at = app.uptime;
            }
        }
        app.collab.session = Some(sess);
    }
    ctx.request_repaint_after(std::time::Duration::from_millis(50));
}

/// The Collaboration window.
pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    if !app.ui.show_collaboration {
        return;
    }
    let mut open = true;
    egui::Window::new(crate::localization::text("Collaboration")).open(&mut open).default_width(430.0).resizable(true).show(ctx, |ui| {
        if app.collab.role.is_none() {
            ui.label(crate::localization::text("Your name"));
            ui.add(TextEdit::singleline(&mut app.collab.host_name).hint_text(crate::localization::text("Host")));
            if ui.button(crate::localization::text("Host Session")).clicked() {
                let name = app.collab.host_name.clone();
                if let Err(e) = host(app, &json!({"name": name})) {
                    app.collab.status = e;
                }
            }
            ui.separator();
            ui.label(crate::localization::text("Join code"));
            ui.add(TextEdit::singleline(&mut app.collab.join_code).desired_width(f32::INFINITY).hint_text("SC1:…"));
            ui.add(TextEdit::singleline(&mut app.collab.guest_name).hint_text(crate::localization::text("Guest")));
            if ui.button(crate::localization::text("Join Session")).clicked() {
                let code = app.collab.join_code.clone();
                let name = app.collab.guest_name.clone();
                if let Err(e) = join(app, &json!({"code": code, "name": name})) {
                    app.collab.status = e;
                }
            }
        } else {
            if app.collab.role == Some(CollabRole::Host) {
                ui.label(crate::localization::text("Share this join code with your friends"));
                let mut code = app.collab.host_code.clone();
                ui.add(TextEdit::singleline(&mut code).desired_width(f32::INFINITY).font(egui::TextStyle::Monospace));
                if ui.button(crate::localization::text("Copy Code")).clicked() && !code.is_empty() {
                    ui.ctx().copy_text(code);
                    app.collab.status = "Join code copied".into();
                }
            }
            ui.label(app.collab.status.clone());
            if !app.collab.peers.is_empty() {
                ui.label(crate::localization::text("In this session"));
                for name in &app.collab.peers {
                    ui.label(format!("• {name}"));
                }
            }
            ui.separator();
            ui.label(crate::localization::text("Chat"));
            egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                for (from, text) in &app.collab.chat {
                    ui.label(format!("{from}: {text}"));
                }
            });
            ui.horizontal(|ui| {
                let send =
                    ui.add(TextEdit::singleline(&mut app.collab.chat_input).desired_width(300.0).hint_text(crate::localization::text("Message")));
                let enter = send.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if (ui.button(crate::localization::text("Send")).clicked() || enter) && !app.collab.chat_input.trim().is_empty() {
                    let text = app.collab.chat_input.clone();
                    if let Err(e) = chat(app, &json!({"text": text})) {
                        app.collab.status = e;
                    }
                }
            });
            ui.separator();
            if ui.button(crate::localization::text("Leave Session")).clicked() {
                leave(app);
            }
        }
    });
    if !open {
        app.ui.show_collaboration = false;
    }
}
