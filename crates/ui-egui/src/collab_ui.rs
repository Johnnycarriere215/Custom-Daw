//! Collaboration UI and glue: host or join a session, show the join code and people, chat, keep
//! the host's document broadcast, apply incoming documents on guests, download audio sources from
//! the host, and stream/play the host's live mix.
//!
//! All actions are commands (`collab.host`, `collab.join`, `collab.leave`, `collab.status`,
//! `collab.chat`, `window.collaboration`) so menus, the control channel and MCP can do the same
//! things as the window.

use crate::SoundApp;
use egui::TextEdit;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use soundcraft_collab::{Cmd, Event, HostIdentity, NetSession, new_host_identity, start_guest, start_host_with_identity};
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
    /// Guest: mute the host's stream and hear only this machine's own playback.
    pub remote_muted: bool,
    last_audio_at: f64,
    /// Host: the room identity kept in the saved room, so a resumed session gets the same
    /// endpoint and token.
    host_identity: Option<HostIdentity>,
    /// Whether the saved host room was already checked for resuming on this run.
    room_checked: bool,
    /// Resume a saved host room on the first frame (off for demo or file launches).
    pub auto_resume: bool,
    /// Revision and time of the last room snapshot copy.
    room_saved_rev: u64,
    room_saved_at: f64,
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
            remote_muted: false,
            last_audio_at: f64::NEG_INFINITY,
            host_identity: None,
            room_checked: false,
            auto_resume: true,
            room_saved_rev: 0,
            room_saved_at: 0.0,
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

const ROOM_FILE: &str = "host-room.json";
const ROOM_SESSION: &str = "Session.scraft";

/// The saved host room: access identity, last join code, and the session snapshot. Chat is never
/// part of it.
#[derive(Serialize, Deserialize)]
struct SavedRoom {
    version: u32,
    token: String,
    secret: String,
    host_name: String,
    code: String,
    session_file: String,
}

/// The folder holding a saved host room, or `None` when the app has no settings folder (test runs
/// without preferences keep their rooms in memory only).
fn room_dir(app: &SoundApp) -> Option<PathBuf> {
    Some(app.autosave_dir.as_ref()?.parent()?.join("Collab").join("room"))
}

/// Write the saved room record and (when `refresh_snapshot` is set, or no snapshot exists yet) a
/// copy of the current session and its audio into the room folder.
fn save_room(app: &SoundApp, refresh_snapshot: bool) -> Result<(), String> {
    let Some(dir) = room_dir(app) else { return Ok(()) };
    let Some(identity) = &app.collab.host_identity else { return Err("the session has no room identity".into()) };
    std::fs::create_dir_all(&dir).map_err(|e| format!("could not create the session folder: {e}"))?;
    let session_path = dir.join(ROOM_SESSION);
    if refresh_snapshot || !session_path.is_file() {
        let path = session_path.to_str().ok_or("the session folder path is not valid Unicode")?;
        soundcraft_engine::io::save_session_copy(&app.engine, path).map_err(|e| format!("could not save the session: {e}"))?;
    }
    let room = SavedRoom {
        version: 1,
        token: identity.token.clone(),
        secret: identity.secret.clone(),
        host_name: app.collab.host_name.clone(),
        code: app.collab.host_code.clone(),
        session_file: ROOM_SESSION.into(),
    };
    let bytes = serde_json::to_vec_pretty(&room).map_err(|e| format!("could not write the session record: {e}"))?;
    let tmp = dir.join("host-room.tmp");
    std::fs::write(&tmp, bytes).map_err(|e| format!("could not write the session record: {e}"))?;
    std::fs::rename(&tmp, dir.join(ROOM_FILE)).map_err(|e| format!("could not write the session record: {e}"))?;
    Ok(())
}

fn read_saved_room(app: &SoundApp) -> Option<SavedRoom> {
    let path = room_dir(app)?.join(ROOM_FILE);
    let bytes = std::fs::read(path).ok()?;
    let room: SavedRoom = serde_json::from_slice(&bytes).ok()?;
    (room.version == 1 && !room.token.is_empty() && !room.secret.is_empty()).then_some(room)
}

/// Delete the saved room: its join code stops working and it will not resume later.
fn discard_room(app: &SoundApp) {
    if let Some(dir) = room_dir(app)
        && let Err(e) = std::fs::remove_dir_all(&dir)
        && e.kind() != std::io::ErrorKind::NotFound
    {
        log::warn!("collab: could not delete the saved room: {e}");
    }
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
    app.collab.host_identity = None;
    app.collab.audio_active = false;
    app.collab.remote_muted = false;
    app.collab.last_audio_at = f64::NEG_INFINITY;
    app.collab.tap = None;
    // Chat is never kept: it is deleted on every way out of a session, saved or not.
    app.collab.chat.clear();
    app.collab.chat_input.clear();
}

/// Leave the current session. On the host, `save` keeps the room and its session snapshot so the
/// same join code works again later; without it the saved room is deleted and the code revoked.
/// Leaving a guest copy only closes this machine's connection. Chat is always cleared.
fn leave(app: &mut SoundApp, save: bool) -> Result<(), String> {
    let host = app.collab.role == Some(CollabRole::Host);
    if host && save {
        save_room(app, true)?;
    }
    if host && !save {
        discard_room(app);
    }
    if let Some(sess) = &app.collab.session {
        sess.send(Cmd::Shutdown);
    }
    cleanup(app);
    app.collab.status = if host {
        if save {
            crate::localization::text("Session saved. It will reopen with the same join code.").into()
        } else {
            crate::localization::text("Session ended. The join code no longer works.").into()
        }
    } else {
        crate::localization::text("Left the collaboration session").into()
    };
    Ok(())
}

/// Resume the saved host room on startup: load its session snapshot, then host again with the
/// saved identity. Returns true when hosting started.
pub fn resume_saved_room(app: &mut SoundApp) -> bool {
    if app.collab.session.is_some() || app.collab.role.is_some() {
        return false;
    }
    let Some(dir) = room_dir(app) else { return false };
    let Some(room) = read_saved_room(app) else { return false };
    let session_path = dir.join(&room.session_file);
    if session_path.is_file() {
        match soundcraft_engine::io::open_session(&mut app.engine, &session_path) {
            Ok(_) => {
                app.engine.path = None;
                app.document_replaced();
            }
            Err(e) => {
                log::warn!("collab: could not restore the saved session: {e}");
                app.collab.status = crate::localized_format!("Could not restore the saved session: {e}", e = e);
                return false;
            }
        }
    }
    app.collab.host_name = if room.host_name.trim().is_empty() { "Host".into() } else { room.host_name };
    app.collab.host_identity = Some(HostIdentity { token: room.token, secret: room.secret });
    app.collab.room_saved_rev = app.engine.revision;
    app.collab.room_saved_at = app.uptime;
    if let Err(e) = host(app, &json!({"name": app.collab.host_name})) {
        app.collab.status = e;
        return false;
    }
    app.collab.status = crate::localization::text("Resumed the saved session").into();
    true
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
    let identity = app.collab.host_identity.clone().unwrap_or_else(new_host_identity);
    app.collab.host_identity = Some(identity.clone());
    let sess = start_host_with_identity(app.collab.host_name.clone(), rev, json, identity);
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
    app.collab.room_saved_rev = 0;
    app.collab.room_saved_at = 0.0;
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
    app.collab.remote_muted = false;
    app.collab.status = "Joining…".into();
    // The guest hears the host's stream, so silence the local player.
    if let Some(player) = &app.player {
        player.set_muted(true);
    }
    app.ui.show_collaboration = true;
    Ok(json!({"joining": true, "name": app.collab.guest_name}))
}

/// Guest: hear the host's mix, or mute it and work on this machine's own playback instead.
fn audio_setting(app: &mut SoundApp, p: &Value) -> Result<Value, String> {
    let muted = p.get("muted").and_then(Value::as_bool).unwrap_or(!app.collab.remote_muted);
    app.collab.remote_muted = muted;
    if let Some(audio) = &app.collab.remote_audio {
        audio.reset();
    }
    if let Some(player) = &app.player {
        player.set_muted(!muted);
    }
    app.collab.status = if muted {
        crate::localization::text("Session audio muted: you hear only your own playback.").into()
    } else {
        crate::localization::text("Session audio on: you hear the host's mix.").into()
    };
    Ok(json!({"muted": muted}))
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
            let save = p.get("save").and_then(Value::as_bool).unwrap_or(false);
            Some(leave(app, save).map(|()| json!({})))
        }
        "collab.status" => Some(Ok(status(app))),
        "collab.chat" => Some(chat(app, p)),
        "collab.audio" => Some(audio_setting(app, p)),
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

/// Reserved param key carrying a guest's selection and clipboard to the host.
const GUEST_CONTEXT: &str = "__guest_context";

/// Commands whose result depends on what the guest has selected (or copied).
fn guest_needs_context(id: &str) -> bool {
    ["edit.", "track.", "clip.", "midi.", "automation."].iter().any(|prefix| id.starts_with(prefix))
}

/// Snapshot of the guest's selection and, for a paste, the clipboard material it is pasting.
/// `None` unless this app is a guest and `id` is a shared edit that depends on selection.
pub(crate) fn guest_context(app: &SoundApp, id: &str) -> Option<Value> {
    if app.collab.role != Some(CollabRole::Guest) || !should_share_from_guest(id) || !guest_needs_context(id) {
        return None;
    }
    let s = app.engine.session();
    let mut ctx = json!({
        "selection": [s.edit.selection.start, s.edit.selection.end],
        "tracks": s.edit.selected_tracks.iter().map(|t| t.0).collect::<Vec<_>>(),
        "clips": s.edit.selected_clips.iter().map(|t| t.0).collect::<Vec<_>>(),
        "sources": s.edit.selected_sources.iter().map(|t| t.0).collect::<Vec<_>>(),
    });
    if id.starts_with("edit.")
        && id.contains("paste")
        && let Ok(cb) = serde_json::to_value(&app.engine.clipboard)
    {
        ctx["clipboard"] = cb;
    }
    if id == "track.paste"
        && let Ok(tc) = serde_json::to_value(&app.engine.track_clipboard)
    {
        ctx["track_clipboard"] = tc;
    }
    Some(ctx)
}

/// Add the guest context to the params sent to the host.
pub(crate) fn attach_guest_context(params: &Value, ctx: Option<Value>) -> Value {
    match (ctx, params) {
        (Some(ctx), Value::Object(map)) => {
            let mut out = map.clone();
            out.insert(GUEST_CONTEXT.to_string(), ctx);
            Value::Object(out)
        }
        _ => params.clone(),
    }
}

/// Host: before running a guest's command, put this machine's selection and clipboard in the
/// guest's state. The reserved key is removed before the command runs.
fn apply_guest_context(app: &mut SoundApp, params: Value) -> Value {
    let mut params = params;
    let Some(ctx) = params.as_object_mut().and_then(|obj| obj.remove(GUEST_CONTEXT)) else {
        return params;
    };
    let ids =
        |key: &str| -> Vec<u64> { ctx.get(key).and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_u64).collect()).unwrap_or_default() };
    let selection = ctx.get("selection").and_then(Value::as_array).filter(|a| a.len() == 2).and_then(|a| Some((a[0].as_i64()?, a[1].as_i64()?)));
    let tracks: Vec<soundcraft_model::TrackId> = ids("tracks").into_iter().map(soundcraft_model::TrackId).collect();
    let clips: Vec<soundcraft_model::ClipId> = ids("clips").into_iter().map(soundcraft_model::ClipId).collect();
    let sources: Vec<soundcraft_model::SourceId> = ids("sources").into_iter().map(soundcraft_model::SourceId).collect();
    {
        let s = app.engine.session_mut();
        if let Some((start, end)) = selection {
            s.edit.selection = soundcraft_time::Range::new(start, end);
        }
        s.edit.selected_tracks = tracks.into_iter().filter(|id| s.track(*id).is_some()).collect();
        s.edit.selected_clips = clips;
        s.edit.selected_sources = sources;
    }
    if let Some(cb) = ctx.get("clipboard").cloned()
        && let Ok(cb) = serde_json::from_value::<soundcraft_engine::Clipboard>(cb)
    {
        app.engine.clipboard = cb;
    }
    if let Some(tc) = ctx.get("track_clipboard").cloned()
        && let Ok(tc) = serde_json::from_value::<Vec<soundcraft_model::Track>>(tc)
    {
        app.engine.track_clipboard = tc;
    }
    params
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

/// Called after a command ran on a guest: send the edit to the host so everyone sees it.
/// Takes `CollabUi` directly so a gesture that already borrows another field of `SoundApp` can
/// still share its edit.
pub(crate) fn share_guest_command(collab: &CollabUi, id: &str, params: &Value) {
    if collab.role != Some(CollabRole::Guest) {
        return;
    }
    if !should_share_from_guest(id) {
        return;
    }
    if let Some(sess) = &collab.session {
        sess.send(Cmd::SendCommand { id: id.to_string(), params: params.clone() });
    }
}

impl SoundApp {
    /// Called after a command ran on a guest: send the edit to the host so everyone sees it.
    pub(crate) fn share_guest_command(&self, id: &str, params: &Value) {
        share_guest_command(&self.collab, id, params);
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
    if !app.collab.room_checked {
        app.collab.room_checked = true;
        if app.collab.auto_resume && app.collab.role.is_none() && app.engine.path.is_none() {
            resume_saved_room(app);
        }
    }
    let Some(sess) = app.collab.session.take() else { return };
    let mut keep = true;
    let role = app.collab.role;
    while let Ok(ev) = sess.events.try_recv() {
        match ev {
            Event::HostReady { code } => {
                app.collab.host_code = code;
                app.collab.status = crate::localization::text("Hosting. Share the join code with your friends.").into();
                if let Ok(json) = app.engine.session().to_json() {
                    sess.send(Cmd::UpdateState { revision: app.engine.revision, session: json });
                    app.collab.last_sent_rev = app.engine.revision;
                    app.collab.last_broadcast_at = app.uptime;
                }
                // Keep a saved room from the start, so a crash or power loss can resume it.
                if let Err(e) = save_room(app, true) {
                    log::warn!("collab: saved room: {e}");
                }
                app.collab.room_saved_rev = app.engine.revision;
                app.collab.room_saved_at = app.uptime;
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
                        let params = apply_guest_context(app, params);
                        if let Err(e) = app.run(&id, params) {
                            log::warn!("collab: guest {peer} command `{id}` failed: {e}");
                        }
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
    // Guest: incoming host audio chunks. A muted stream is dropped at once, so nothing piles up.
    while let Ok((samples, rate)) = sess.audio.try_recv() {
        if app.collab.remote_muted {
            continue;
        }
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
            // Refresh the saved snapshot every ten seconds while edits keep coming in.
            let rev = app.engine.revision;
            if rev != app.collab.room_saved_rev && app.uptime - app.collab.room_saved_at >= 10.0 {
                match save_room(app, true) {
                    Ok(()) => {
                        app.collab.room_saved_rev = rev;
                        app.collab.room_saved_at = app.uptime;
                    }
                    Err(e) => log::warn!("collab: saved room: {e}"),
                }
            }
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
            if app.collab.role == Some(CollabRole::Guest) {
                let mut muted = app.collab.remote_muted;
                if crate::widgets::checkbox(ui, &mut muted, crate::localization::text("Mute the session audio (hear only my own playback)")).changed()
                {
                    let _ = audio_setting(app, &json!({"muted": muted}));
                }
            } else {
                // The host streams the mix; soloing the selected tracks lets everyone hear just
                // those tracks, which is how a friend listens to one part of the song.
                let selected: Vec<u64> = app.engine.session().edit.selected_tracks.iter().map(|t| t.0).collect();
                let all_solo =
                    !selected.is_empty() && app.engine.session().tracks.iter().filter(|t| selected.contains(&t.id.0)).all(|t| t.mixer.solo);
                if !selected.is_empty()
                    && ui
                        .button(crate::localization::text(if all_solo { "Stop soloing my tracks" } else { "Solo my selected tracks for everyone" }))
                        .on_hover_text(crate::localization::text("Everyone hears only these tracks; your other tracks go quiet"))
                        .clicked()
                {
                    let _ = app.run("mix.solo", json!({"tracks": selected, "value": !all_solo}));
                }
            }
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
            let hosting = app.collab.role == Some(CollabRole::Host);
            let label = if hosting { crate::localization::text("End Session") } else { crate::localization::text("Leave Session") };
            if ui.button(label).clicked() {
                app.dialogs.set(crate::dialogs::Dialog::CollabClose { hosting, then: None });
            }
        }
    });
    if !open {
        app.ui.show_collaboration = false;
    }
}
