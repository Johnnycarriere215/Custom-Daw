//! Native (iroh) collaboration transport.

use std::collections::HashMap;
use std::hash::Hasher;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use iroh::endpoint::{Connection, RecvStream, SendStream, presets};
use iroh::protocol::{AcceptError, ProtocolHandler, Router};
use iroh::{Endpoint, EndpointAddr, SecretKey};
use iroh_tickets::endpoint::EndpointTicket;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use soundcraft_playback::OutputTap;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use crate::{CODE_PREFIX, HostIdentity, JoinCode, MAX_CHAT_BYTES, MAX_FILE_BYTES, MAX_FRAME_BYTES, parse_code};

/// Protocol version exchanged in the handshake. A peer with another version is refused.
pub const PROTOCOL_VERSION: u32 = 1;
const ALPN: &[u8] = b"soundcraft-collab/1";
const AUDIO_MAGIC: &[u8; 4] = b"SCA1";
const AUDIO_HEADER: usize = 16;
const FILE_CHUNK: usize = 256 << 10;
/// The most peers one host serves at once.
const MAX_PEERS: usize = 16;

/// What the UI receives from the network thread.
#[derive(Debug)]
pub enum Event {
    /// The host is online and reachable; share `code` with friends.
    HostReady { code: String },
    /// A guest joined (`peer` is its id).
    PeerJoined { peer: u64, name: String },
    /// A guest left.
    PeerLeft { peer: u64, name: String },
    /// The list of peer names, host first.
    Peers { names: Vec<String> },
    /// A guest asked the host to run a command.
    Command { peer: u64, id: String, params: Value },
    /// A chat message from someone (name, text).
    Chat { from: String, text: String },
    /// A host session snapshot arrived on a guest (`session` is the JSON document).
    State { revision: u64, session: String },
    /// A guest finished downloading an audio file (`original` is the host's path, `local` the
    /// cached copy on this machine).
    FileReady { original: String, local: String },
    /// A guest completed the handshake.
    Joined { host: String, peers: Vec<String> },
    /// An error worth showing the user.
    Error(String),
    /// The host or guest connection ended; `None` when the user left on purpose.
    Disconnected { reason: String },
}

/// What the UI asks the network thread to do.
pub enum Cmd {
    /// Host: publish a new session snapshot (throttled by the UI).
    UpdateState { revision: u64, session: String },
    /// Host: the audio files guests may download, keyed by the path in the session.
    SetFiles { files: HashMap<String, PathBuf> },
    /// Host: stream this tap's output to guests.
    SetAudioTap { tap: Option<Arc<OutputTap>> },
    /// Host: update the host's display name.
    SetName { name: String },
    /// Guest: ask the host to run a command.
    SendCommand { id: String, params: Value },
    /// Guest: ask the host for an audio file by its session path.
    RequestFile { path: String },
    /// Send a chat message.
    Chat { text: String },
    /// Leave the session and close the connection.
    Shutdown,
}

/// An open collaboration session's handles.
pub struct NetSession {
    pub events: Receiver<Event>,
    /// Incoming host audio chunks `(interleaved stereo i16, rate)`. Bounded; a slow reader drops
    /// chunks instead of letting audio pile up.
    pub audio: Receiver<(Vec<i16>, u32)>,
    cmds: UnboundedSender<Cmd>,
    _cancel: tokio::sync::oneshot::Sender<()>,
}

impl NetSession {
    /// Send a command to the network thread (ignored once it has stopped).
    pub fn send(&self, cmd: Cmd) {
        let _ = self.cmds.send(cmd);
    }
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum ClientMsg {
    Hello { version: u32, token: String, name: String },
    Command { id: String, params: Value },
    FileRequest { path: String },
    Chat { text: String },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum ServerMsg {
    Welcome { version: u32, host: String, peers: Vec<String>, revision: u64, session: String },
    State { revision: u64, session: String },
    Peers { names: Vec<String> },
    Chat { from: String, text: String },
    Rejected { reason: String },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "t", rename_all = "snake_case")]
enum FileHeader {
    FileBegin { path: String, size: u64 },
}

fn hex_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

fn hex_decode(hex: &str) -> Option<Vec<u8>> {
    if !hex.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(hex.len() / 2);
    for pair in hex.as_bytes().as_chunks::<2>().0 {
        let hi = (pair[0] as char).to_digit(16)?;
        let lo = (pair[1] as char).to_digit(16)?;
        out.push((hi * 16 + lo) as u8);
    }
    Some(out)
}

fn parse_secret(hex: &str) -> Option<SecretKey> {
    let bytes: [u8; 32] = hex_decode(hex)?.try_into().ok()?;
    Some(SecretKey::from_bytes(&bytes))
}

/// A fresh room identity: a new join token and a new endpoint secret key.
pub fn new_host_identity() -> HostIdentity {
    let key = SecretKey::generate();
    HostIdentity { token: random_token(), secret: hex_encode(&key.to_bytes()) }
}

fn random_token() -> String {
    let mut bytes = [0u8; 16];
    if getrandom::fill(&mut bytes).is_err() {
        // Extremely unlikely; still produce a non-empty unpredictable-enough token.
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
        bytes.copy_from_slice(&seed.to_le_bytes());
    }
    let mut out = String::with_capacity(32);
    for b in bytes {
        out.push_str(&format!("{b:02x}"));
    }
    out
}

async fn write_frame(send: &mut SendStream, payload: &[u8]) -> io::Result<()> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    send.write_all(&(payload.len() as u32).to_be_bytes()).await.map_err(io_err)?;
    send.write_all(payload).await.map_err(io_err)?;
    send.flush().await.map_err(io_err)
}

async fn read_frame(recv: &mut RecvStream) -> io::Result<Vec<u8>> {
    let mut len = [0u8; 4];
    recv.read_exact(&mut len).await.map_err(io_err)?;
    let n = u32::from_be_bytes(len) as usize;
    if n > MAX_FRAME_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidData, "frame too large"));
    }
    let mut buf = vec![0u8; n];
    recv.read_exact(&mut buf).await.map_err(io_err)?;
    Ok(buf)
}

fn io_err<E: std::fmt::Display>(e: E) -> io::Error {
    io::Error::other(e.to_string())
}

fn send_msg<T: Serialize>(out: &UnboundedSender<Vec<u8>>, msg: &T) -> bool {
    match serde_json::to_vec(msg) {
        Ok(bytes) if bytes.len() <= MAX_FRAME_BYTES => out.send(bytes).is_ok(),
        _ => false,
    }
}

fn truncate_text(text: &str) -> String {
    let mut s: String = text.chars().take(MAX_CHAT_BYTES / 4).collect();
    if s.is_empty() && !text.is_empty() {
        s = "…".into();
    }
    s
}

// ─── Host ─────────────────────────────────────────────────────────────────────────────────────

#[derive(Debug)]
struct PeerSlot {
    name: String,
    tx: UnboundedSender<Vec<u8>>,
}

#[derive(Debug)]
struct HostShared {
    token: String,
    host_name: Mutex<String>,
    state: Mutex<(u64, String)>,
    files: Mutex<HashMap<String, PathBuf>>,
    peers: Mutex<HashMap<u64, PeerSlot>>,
    next_peer: AtomicU64,
    events: std::sync::mpsc::Sender<Event>,
    audio_tx: tokio::sync::broadcast::Sender<Bytes>,
}

impl HostShared {
    fn peer_names(&self, host_first: bool) -> Vec<String> {
        let mut names: Vec<String> = self.peers.lock().unwrap_or_else(PoisonError::into_inner).values().map(|p| p.name.clone()).collect();
        names.sort();
        if host_first {
            names.insert(0, self.host_name.lock().unwrap_or_else(PoisonError::into_inner).clone());
        }
        names
    }

    fn broadcast<T: Serialize>(&self, msg: &T) {
        self.broadcast_except(None, msg);
    }

    /// Send to every peer except `skip`. Used for chat: the sender shows its own message at
    /// once, so an echo back to it would show the message twice.
    fn broadcast_except<T: Serialize>(&self, skip: Option<u64>, msg: &T) {
        let Ok(bytes) = serde_json::to_vec(msg) else { return };
        if bytes.len() > MAX_FRAME_BYTES {
            return;
        }
        let peers = self.peers.lock().unwrap_or_else(PoisonError::into_inner);
        for (id, p) in peers.iter() {
            if Some(*id) == skip {
                continue;
            }
            let _ = p.tx.send(bytes.clone());
        }
    }

    fn broadcast_peers(&self) {
        let names = self.peer_names(true);
        self.broadcast(&ServerMsg::Peers { names: names.clone() });
        // Keep the host's own window in step too.
        let _ = self.events.send(Event::Peers { names });
    }
}

#[derive(Clone, Debug)]
struct HostHandler {
    shared: Arc<HostShared>,
}

impl ProtocolHandler for HostHandler {
    async fn accept(&self, connection: Connection) -> Result<(), AcceptError> {
        // The router closes the connection when this returns, so stay until the guest leaves.
        let shared = Arc::clone(&self.shared);
        if let Err(e) = handle_guest_connection(connection, shared).await {
            log::debug!("collab guest connection ended: {e}");
        }
        Ok(())
    }
}

async fn handle_guest_connection(connection: Connection, shared: Arc<HostShared>) -> io::Result<()> {
    let (mut send, mut recv) = connection.accept_bi().await.map_err(io_err)?;
    // Handshake.
    let hello = match read_frame(&mut recv).await {
        Ok(bytes) => serde_json::from_slice::<ClientMsg>(&bytes),
        Err(e) => {
            return Err(e);
        }
    };
    let (token, name) = match hello {
        Ok(ClientMsg::Hello { version, token, name }) => {
            if version != PROTOCOL_VERSION {
                let reject = serde_json::to_vec(&ServerMsg::Rejected {
                    reason: format!("protocol version {version} is not supported (host has {PROTOCOL_VERSION})"),
                })
                .unwrap_or_default();
                let _ = write_frame(&mut send, &reject).await;
                let _ = send.finish();
                connection.close(1u32.into(), b"version");
                return Ok(());
            }
            (token, name)
        }
        _ => {
            let reject = serde_json::to_vec(&ServerMsg::Rejected { reason: "bad handshake".into() }).unwrap_or_default();
            let _ = write_frame(&mut send, &reject).await;
            let _ = send.finish();
            connection.close(1u32.into(), b"handshake");
            return Ok(());
        }
    };
    if token != shared.token {
        let reject = serde_json::to_vec(&ServerMsg::Rejected { reason: "this join code is not valid for this session".into() }).unwrap_or_default();
        let _ = write_frame(&mut send, &reject).await;
        let _ = send.finish();
        connection.close(2u32.into(), b"token");
        return Ok(());
    }
    let name = {
        let trimmed = name.trim();
        if trimmed.is_empty() { "Guest".to_string() } else { truncated(trimmed, 48) }
    };
    // Admit up to MAX_PEERS.
    let peer_id = shared.next_peer.fetch_add(1, Ordering::Relaxed);
    let full = shared.peers.lock().unwrap_or_else(PoisonError::into_inner).len() >= MAX_PEERS;
    if full {
        let reject =
            serde_json::to_vec(&ServerMsg::Rejected { reason: format!("this session is full ({MAX_PEERS} guests at most)") }).unwrap_or_default();
        let _ = write_frame(&mut send, &reject).await;
        let _ = send.finish();
        connection.close(3u32.into(), b"full");
        return Ok(());
    }
    // Welcome with the current document.
    let (revision, session) = {
        let guard = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
        (guard.0, guard.1.clone())
    };
    let mut peers = shared.peer_names(true);
    peers.push(name.clone());
    let welcome = ServerMsg::Welcome {
        version: PROTOCOL_VERSION,
        host: shared.host_name.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        peers,
        revision,
        session,
    };
    match serde_json::to_vec(&welcome) {
        Ok(bytes) => {
            if let Err(e) = write_frame(&mut send, &bytes).await {
                connection.close(4u32.into(), b"welcome");
                return Err(e);
            }
        }
        Err(e) => return Err(io_err(e)),
    }
    // Start the writer task and register the peer.
    let (tx, mut rx) = unbounded_channel::<Vec<u8>>();
    let writer_conn = connection.clone();
    let writer = tokio::spawn(async move {
        while let Some(payload) = rx.recv().await {
            if write_frame(&mut send, &payload).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
        let _ = writer_conn;
    });
    // Audio forwarding for this peer: datagrams from the host's broadcast channel.
    let audio_conn = connection.clone();
    let mut audio_rx = shared.audio_tx.subscribe();
    let audio_task = tokio::spawn(async move {
        let Some(max_datagram) = audio_conn.max_datagram_size() else {
            return;
        };
        loop {
            match audio_rx.recv().await {
                Ok(packet) => {
                    if packet.len() > max_datagram {
                        continue;
                    }
                    // Drop audio when the link is congested instead of queueing it.
                    if audio_conn.send_datagram(packet).is_err() {
                        tokio::time::sleep(Duration::from_millis(2)).await;
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                Err(_) => break,
            }
        }
    });
    shared.peers.lock().unwrap_or_else(PoisonError::into_inner).insert(peer_id, PeerSlot { name: name.clone(), tx });
    let _ = shared.events.send(Event::PeerJoined { peer: peer_id, name: name.clone() });
    shared.broadcast_peers();
    // Read commands until the guest leaves or the link breaks.
    while let Ok(bytes) = read_frame(&mut recv).await {
        let msg: ClientMsg = match serde_json::from_slice(&bytes) {
            Ok(m) => m,
            Err(_) => continue,
        };
        match msg {
            ClientMsg::Command { id, params } => {
                if id.len() > 256 {
                    continue;
                }
                let _ = shared.events.send(Event::Command { peer: peer_id, id, params });
            }
            ClientMsg::FileRequest { path } => {
                let local = shared.files.lock().unwrap_or_else(PoisonError::into_inner).get(&path).cloned();
                let Some(local) = local else {
                    log::warn!("collab: refused file request for unknown path `{path}`");
                    continue;
                };
                let conn = connection.clone();
                tokio::spawn(async move {
                    if let Err(e) = serve_file(&conn, &path, &local).await {
                        log::debug!("collab: file send `{path}` failed: {e}");
                    }
                });
            }
            ClientMsg::Chat { text } => {
                let text = truncate_text(&text);
                if text.is_empty() {
                    continue;
                }
                let _ = shared.events.send(Event::Chat { from: name.clone(), text: text.clone() });
                shared.broadcast_except(Some(peer_id), &ServerMsg::Chat { from: name.clone(), text });
            }
            ClientMsg::Hello { .. } => {}
        }
    }
    shared.peers.lock().unwrap_or_else(PoisonError::into_inner).remove(&peer_id);
    audio_task.abort();
    writer.abort();
    let _ = shared.events.send(Event::PeerLeft { peer: peer_id, name });
    shared.broadcast_peers();
    connection.close(0u32.into(), b"bye");
    Ok(())
}

fn truncated(s: &str, max_chars: usize) -> String {
    s.chars().take(max_chars).collect()
}

/// Send one audio source file to a guest on a fresh unidirectional stream.
async fn serve_file(connection: &Connection, original: &str, local: &Path) -> io::Result<()> {
    let meta = tokio::fs::metadata(local).await.map_err(io_err)?;
    if !meta.is_file() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "not a regular file"));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "file too large to share"));
    }
    let mut file = tokio::fs::File::open(local).await.map_err(io_err)?;
    let mut send = connection.open_uni().await.map_err(io_err)?;
    let header = serde_json::to_vec(&FileHeader::FileBegin { path: original.to_string(), size: meta.len() }).map_err(io_err)?;
    write_frame(&mut send, &header).await?;
    let mut buf = vec![0u8; FILE_CHUNK];
    let mut sent = 0u64;
    loop {
        let n = file.read(&mut buf).await.map_err(io_err)?;
        if n == 0 {
            break;
        }
        sent += n as u64;
        if sent > MAX_FILE_BYTES {
            return Err(io::Error::new(io::ErrorKind::InvalidInput, "file grew while sending"));
        }
        send.write_all(&buf[..n]).await.map_err(io_err)?;
    }
    send.flush().await.map_err(io_err)?;
    send.finish().map_err(io_err)?;
    Ok(())
}

async fn host_main(shared: Arc<HostShared>, mut cmds: UnboundedReceiver<Cmd>, mut cancel: tokio::sync::oneshot::Receiver<()>, secret_hex: String) {
    // A saved room passes its old secret key so the endpoint id (and the join ticket) stays the
    // same when the host comes back online.
    let secret = parse_secret(&secret_hex).unwrap_or_else(SecretKey::generate);
    let endpoint = match Endpoint::builder(presets::N0).secret_key(secret).bind().await {
        Ok(ep) => ep,
        Err(e) => {
            let _ = shared.events.send(Event::Error(format!("could not start the collaboration network: {e}")));
            let _ = shared.events.send(Event::Disconnected { reason: "network unavailable".into() });
            return;
        }
    };
    // Wait briefly for the endpoint to be reachable (relay/home address) so the code works at once.
    let _ = tokio::time::timeout(Duration::from_secs(10), endpoint.online()).await;
    let router = Router::builder(endpoint.clone()).accept(ALPN, HostHandler { shared: Arc::clone(&shared) }).spawn();
    let ticket = EndpointTicket::new(endpoint.addr());
    let code = format!("{CODE_PREFIX}:{}:{}", shared.token, ticket);
    let _ = shared.events.send(Event::HostReady { code });
    let mut tick = tokio::time::interval(Duration::from_millis(10));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut seq: u32 = 0;
    let mut last_audio_activity = std::time::Instant::now();
    let mut tap: Option<Arc<OutputTap>> = None;
    loop {
        tokio::select! {
            _ = &mut cancel => break,
            cmd = cmds.recv() => {
                let Some(cmd) = cmd else { break };
                match cmd {
                    Cmd::UpdateState { revision, session } => {
                        {
                            let mut guard = shared.state.lock().unwrap_or_else(PoisonError::into_inner);
                            if revision < guard.0 {
                                continue;
                            }
                            *guard = (revision, session.clone());
                        }
                        shared.broadcast(&ServerMsg::State { revision, session });
                    }
                    Cmd::SetFiles { files } => {
                        *shared.files.lock().unwrap_or_else(PoisonError::into_inner) = files;
                    }
                    Cmd::SetAudioTap { tap: new_tap } => tap = new_tap,
                    Cmd::SetName { name } => {
                        let name = if name.trim().is_empty() { "Host".to_string() } else { truncated(name.trim(), 48) };
                        *shared.host_name.lock().unwrap_or_else(PoisonError::into_inner) = name;
                        shared.broadcast_peers();
                    }
                    Cmd::Chat { text } => {
                        let text = truncate_text(&text);
                        if text.is_empty() { continue; }
                        let from = shared.host_name.lock().unwrap_or_else(PoisonError::into_inner).clone();
                        let _ = shared.events.send(Event::Chat { from: from.clone(), text: text.clone() });
                        shared.broadcast(&ServerMsg::Chat { from, text });
                    }
                    Cmd::Shutdown => break,
                    Cmd::SendCommand { .. } | Cmd::RequestFile { .. } => {}
                }
            }
            _ = tick.tick() => {
                // Stream the host's output to guests while there is audio to hear.
                let Some(active_tap) = tap.clone() else {
                    continue;
                };
                if shared.peers.lock().unwrap_or_else(PoisonError::into_inner).is_empty() {
                    let _ = active_tap.drain();
                    continue;
                }
                let (samples, rate) = active_tap.drain();
                if samples.is_empty() {
                    continue;
                }
                let loud = samples.iter().any(|s| s.abs() > 0.0005);
                if loud {
                    last_audio_activity = std::time::Instant::now();
                }
                // Keep streaming a moment after silence so the tail is not cut off; otherwise
                // idle callbacks cost no bandwidth.
                if !loud && last_audio_activity.elapsed() > Duration::from_millis(600) {
                    continue;
                }
                let frames = samples.len() / 2;
                let max_payload = 1000usize;
                let per_frame = 4usize;
                let chunk_frames = (max_payload / per_frame).max(1);
                let mut i = 0;
                while i < frames {
                    let n = (frames - i).min(chunk_frames);
                    let mut packet = Vec::with_capacity(AUDIO_HEADER + n * 4);
                    packet.extend_from_slice(AUDIO_MAGIC);
                    packet.extend_from_slice(&seq.to_be_bytes());
                    packet.extend_from_slice(&rate.to_be_bytes());
                    packet.extend_from_slice(&(n as u16).to_be_bytes());
                    packet.push(2u8);
                    packet.push(0u8);
                    for k in i..i + n {
                        let l = (samples[k * 2].clamp(-1.0, 1.0) * 32767.0).round() as i16;
                        let r = (samples[k * 2 + 1].clamp(-1.0, 1.0) * 32767.0).round() as i16;
                        packet.extend_from_slice(&l.to_le_bytes());
                        packet.extend_from_slice(&r.to_le_bytes());
                    }
                    let _ = shared.audio_tx.send(Bytes::from(packet));
                    seq = seq.wrapping_add(1);
                    i += n;
                }
            }
        }
    }
    let _ = router.shutdown().await;
    let _ = shared.events.send(Event::Disconnected { reason: "host stopped".into() });
}

/// Start hosting with a new room identity. The join code arrives as [`Event::HostReady`].
pub fn start_host(host_name: String, revision: u64, session: String) -> NetSession {
    start_host_with_identity(host_name, revision, session, new_host_identity())
}

/// Start hosting with a saved room identity, so guests can reach the same room again.
pub fn start_host_with_identity(host_name: String, revision: u64, session: String, identity: HostIdentity) -> NetSession {
    let token = if identity.token.is_empty() { random_token() } else { identity.token };
    let secret_hex = identity.secret;
    let (events_tx, events_rx) = channel();
    let (_audio_tx, audio_rx) = channel();
    let (cmds_tx, cmds_rx) = unbounded_channel();
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
    let (audio_bcast_tx, _) = tokio::sync::broadcast::channel::<Bytes>(16);
    let shared = Arc::new(HostShared {
        token,
        host_name: Mutex::new(if host_name.trim().is_empty() { "Host".into() } else { truncated(host_name.trim(), 48) }),
        state: Mutex::new((revision, session)),
        files: Mutex::new(HashMap::new()),
        peers: Mutex::new(HashMap::new()),
        next_peer: AtomicU64::new(1),
        events: events_tx,
        audio_tx: audio_bcast_tx,
    });
    let spawn_shared = Arc::clone(&shared);
    let spawned = std::thread::Builder::new().name("soundcraft-collab-host".into()).spawn(move || {
        let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = spawn_shared.events.send(Event::Error(format!("could not start the network thread: {e}")));
                return;
            }
        };
        rt.block_on(host_main(spawn_shared, cmds_rx, cancel_rx, secret_hex));
    });
    if let Err(e) = spawned {
        let _ = shared.events.send(Event::Error(format!("could not start the network thread: {e}")));
    }
    NetSession { events: events_rx, audio: audio_rx, cmds: cmds_tx, _cancel: cancel_tx }
}

// ─── Guest ────────────────────────────────────────────────────────────────────────────────────

struct GuestState {
    events: std::sync::mpsc::Sender<Event>,
    audio: SyncSender<(Vec<i16>, u32)>,
    cache_dir: PathBuf,
}

fn local_cache_path(cache_dir: &Path, original: &str) -> PathBuf {
    // A stable hash of the host's path, plus a cleaned extension. Never uses the host's path
    // components, so a hostile path cannot escape the cache folder.
    let mut h = std::collections::hash_map::DefaultHasher::new();
    std::hash::Hash::hash(original, &mut h);
    let hash = h.finish();
    let ext: String = Path::new(original)
        .extension()
        .and_then(|e| e.to_str())
        .map(|e| e.chars().filter(|c| c.is_ascii_alphanumeric()).take(8).collect::<String>().to_ascii_lowercase())
        .unwrap_or_default();
    let name = if ext.is_empty() { format!("src-{hash:016x}") } else { format!("src-{hash:016x}.{ext}") };
    cache_dir.join("files").join(name)
}

async fn receive_files(connection: Connection, state: Arc<GuestState>) {
    let cache = state.cache_dir.clone();
    loop {
        let Ok(mut recv) = connection.accept_uni().await else { break };
        let state = Arc::clone(&state);
        let cache = cache.clone();
        tokio::spawn(async move {
            let header = match read_frame(&mut recv).await {
                Ok(bytes) => serde_json::from_slice::<FileHeader>(&bytes),
                Err(_) => return,
            };
            let FileHeader::FileBegin { path, size } = match header {
                Ok(h) => h,
                Err(_) => return,
            };
            if size > MAX_FILE_BYTES {
                log::warn!("collab: refused file `{path}` larger than {MAX_FILE_BYTES} bytes");
                return;
            }
            let _ = tokio::fs::create_dir_all(cache.join("files")).await;
            let dest = local_cache_path(&cache, &path);
            let tmp = dest.with_extension("part");
            let mut file = match tokio::fs::File::create(&tmp).await {
                Ok(f) => f,
                Err(e) => {
                    log::warn!("collab: cannot create cache file: {e}");
                    return;
                }
            };
            let mut buf = vec![0u8; FILE_CHUNK];
            let mut total = 0u64;
            loop {
                match recv.read(&mut buf).await {
                    Ok(Some(0)) | Ok(None) => break,
                    Ok(Some(n)) => {
                        total += n as u64;
                        if total > MAX_FILE_BYTES {
                            let _ = tokio::fs::remove_file(&tmp).await;
                            return;
                        }
                        if file.write_all(&buf[..n]).await.is_err() {
                            let _ = tokio::fs::remove_file(&tmp).await;
                            return;
                        }
                    }
                    Err(_) => {
                        let _ = tokio::fs::remove_file(&tmp).await;
                        return;
                    }
                }
            }
            if let Err(e) = file.flush().await {
                log::warn!("collab: cannot flush cache file: {e}");
                let _ = tokio::fs::remove_file(&tmp).await;
                return;
            }
            drop(file);
            if total != size {
                log::warn!("collab: file `{path}` arrived with {total} bytes, expected {size}");
                let _ = tokio::fs::remove_file(&tmp).await;
                return;
            }
            if let Err(e) = tokio::fs::rename(&tmp, &dest).await {
                log::warn!("collab: cannot keep cache file: {e}");
                let _ = tokio::fs::remove_file(&tmp).await;
                return;
            }
            let _ = state.events.send(Event::FileReady { original: path, local: dest.to_string_lossy().into_owned() });
        });
    }
}

fn parse_audio_datagram(bytes: &[u8]) -> Option<(u32, u32, Vec<i16>)> {
    if bytes.len() < AUDIO_HEADER || &bytes[..4] != AUDIO_MAGIC {
        return None;
    }
    let seq = u32::from_be_bytes(bytes[4..8].try_into().ok()?);
    let rate = u32::from_be_bytes(bytes[8..12].try_into().ok()?);
    let frames = u16::from_be_bytes(bytes[12..14].try_into().ok()?) as usize;
    let channels = bytes[14] as usize;
    if channels == 0 || bytes.len() != AUDIO_HEADER + frames * channels * 2 {
        return None;
    }
    let mut samples = Vec::with_capacity(frames * 2);
    for frame in bytes[AUDIO_HEADER..].chunks_exact(channels * 2) {
        let l = i16::from_le_bytes([frame[0], frame[1]]);
        let r = if channels >= 2 { i16::from_le_bytes([frame[2], frame[3]]) } else { l };
        samples.push(l);
        samples.push(r);
    }
    Some((seq, rate, samples))
}

async fn receive_audio(connection: Connection, state: Arc<GuestState>) {
    let mut last_seq: Option<u32> = None;
    loop {
        match connection.read_datagram().await {
            Ok(packet) => {
                let Some((seq, rate, samples)) = parse_audio_datagram(&packet) else { continue };
                if let Some(last) = last_seq {
                    let ahead = seq.wrapping_sub(last);
                    // A duplicate is ignored. A packet that is only slightly behind is still
                    // played: the internet often reorders packets, and dropping them makes gaps.
                    if ahead == 0 {
                        continue;
                    }
                    if ahead > (1u32 << 31) && last.wrapping_sub(seq) > 64 {
                        continue;
                    }
                    if ahead < (1u32 << 31) {
                        last_seq = Some(seq);
                    }
                } else {
                    last_seq = Some(seq);
                }
                // Drop when the audio queue is full: latency matters more than completeness.
                let _ = state.audio.try_send((samples, rate));
            }
            Err(e) => {
                log::debug!("collab audio datagrams ended: {e}");
                break;
            }
        }
    }
}

/// Send Hello and read the host's Welcome, emitting the first state and the join event.
async fn guest_handshake(send: &mut SendStream, recv: &mut RecvStream, parsed: &JoinCode, name: &str, state: &GuestState) -> Result<(), String> {
    let guest_name = if name.trim().is_empty() { "Guest".into() } else { truncated(name.trim(), 48) };
    let hello = ClientMsg::Hello { version: PROTOCOL_VERSION, token: parsed.token.clone(), name: guest_name };
    let hello = serde_json::to_vec(&hello).map_err(|e| format!("could not send the handshake: {e}"))?;
    write_frame(send, &hello).await.map_err(|e| format!("could not send the handshake: {e}"))?;
    let welcome_bytes = match tokio::time::timeout(Duration::from_secs(20), read_frame(recv)).await {
        Ok(Ok(b)) => b,
        Ok(Err(e)) => return Err(format!("the host closed the connection during the handshake: {e}")),
        Err(_) => return Err("the host did not answer the handshake".into()),
    };
    let welcome: ServerMsg = serde_json::from_slice(&welcome_bytes).map_err(|e| format!("the host sent an unreadable answer: {e}"))?;
    match welcome {
        ServerMsg::Welcome { version, host, peers, revision, session } => {
            if version != PROTOCOL_VERSION {
                return Err(format!("the host uses protocol version {version}; this app has {PROTOCOL_VERSION}"));
            }
            let _ = state.events.send(Event::State { revision, session });
            let _ = state.events.send(Event::Joined { host, peers });
            Ok(())
        }
        ServerMsg::Rejected { reason } => Err(format!("the host refused the connection: {reason}")),
        _ => Err("the host sent an unexpected handshake answer".into()),
    }
}

async fn guest_main(
    code: String,
    name: String,
    state: Arc<GuestState>,
    mut cmds: UnboundedReceiver<Cmd>,
    mut cancel: tokio::sync::oneshot::Receiver<()>,
) {
    let fail = |reason: String| {
        let _ = state.events.send(Event::Error(reason.clone()));
        let _ = state.events.send(Event::Disconnected { reason });
    };
    let Some(parsed) = parse_code(&code) else {
        fail("the join code is not valid (it should start with SC1:)".into());
        return;
    };
    let ticket: EndpointTicket = match parsed.ticket.parse() {
        Ok(t) => t,
        Err(e) => {
            fail(format!("the join code's host address is not valid: {e}"));
            return;
        }
    };
    let addr: EndpointAddr = ticket.into();
    let endpoint = match Endpoint::bind(presets::N0).await {
        Ok(ep) => ep,
        Err(e) => {
            fail(format!("could not start the collaboration network: {e}"));
            return;
        }
    };
    let _ = tokio::time::timeout(Duration::from_secs(10), endpoint.online()).await;
    let connection = match tokio::time::timeout(Duration::from_secs(20), endpoint.connect(addr, ALPN)).await {
        Ok(Ok(c)) => c,
        Ok(Err(e)) => {
            fail(format!("could not reach the host: {e}"));
            let _ = endpoint.close().await;
            return;
        }
        Err(_) => {
            fail("could not reach the host (timed out). Check the code and that the host is still hosting.".into());
            let _ = endpoint.close().await;
            return;
        }
    };
    let (mut send, mut recv) = match connection.open_bi().await {
        Ok(pair) => pair,
        Err(e) => {
            fail(format!("could not open the session channel: {e}"));
            connection.close(0u32.into(), b"bye");
            let _ = endpoint.close().await;
            return;
        }
    };
    if let Err(reason) = guest_handshake(&mut send, &mut recv, &parsed, &name, &state).await {
        fail(reason);
        connection.close(0u32.into(), b"bye");
        let _ = endpoint.close().await;
        return;
    }
    // Writer task for outgoing control frames.
    let (tx, mut rx) = unbounded_channel::<Vec<u8>>();
    let writer = tokio::spawn(async move {
        while let Some(payload) = rx.recv().await {
            if write_frame(&mut send, &payload).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });
    let files_task = tokio::spawn(receive_files(connection.clone(), Arc::clone(&state)));
    let audio_task = tokio::spawn(receive_audio(connection.clone(), Arc::clone(&state)));
    let mut shutdown = false;
    loop {
        tokio::select! {
            _ = &mut cancel => { shutdown = true; break; }
            cmd = cmds.recv() => {
                let Some(cmd) = cmd else { break };
                match cmd {
                    Cmd::SendCommand { id, params } => {
                        let msg = ClientMsg::Command { id, params };
                        let _ = send_msg(&tx, &msg);
                    }
                    Cmd::RequestFile { path } => {
                        let msg = ClientMsg::FileRequest { path };
                        let _ = send_msg(&tx, &msg);
                    }
                    Cmd::Chat { text } => {
                        let msg = ClientMsg::Chat { text };
                        let _ = send_msg(&tx, &msg);
                    }
                    Cmd::Shutdown => { shutdown = true; break; }
                    Cmd::UpdateState { .. } | Cmd::SetFiles { .. } | Cmd::SetAudioTap { .. } | Cmd::SetName { .. } => {}
                }
            }
            frame = read_frame(&mut recv) => {
                match frame {
                    Ok(bytes) => {
                        let Ok(msg) = serde_json::from_slice::<ServerMsg>(&bytes) else { continue };
                        match msg {
                            ServerMsg::State { revision, session } => {
                                let _ = state.events.send(Event::State { revision, session });
                            }
                            ServerMsg::Chat { from, text } => {
                                let _ = state.events.send(Event::Chat { from, text });
                            }
                            ServerMsg::Peers { names } => {
                                let _ = state.events.send(Event::Peers { names });
                            }
                            ServerMsg::Welcome { .. } => {}
                            ServerMsg::Rejected { reason } => {
                                let _ = state.events.send(Event::Error(format!("the host refused a message: {reason}")));
                            }
                        }
                    }
                    Err(e) => {
                        let reason = format!("the connection to the host was lost: {e}");
                        let _ = state.events.send(Event::Disconnected { reason });
                        shutdown = true;
                        break;
                    }
                }
            }
        }
    }
    files_task.abort();
    audio_task.abort();
    writer.abort();
    connection.close(0u32.into(), if shutdown { b"bye" } else { b"done" });
    let _ = endpoint.close().await;
}

/// Join a host with a join code. `cache_dir` holds downloaded audio files.
pub fn start_guest(code: String, name: String, cache_dir: PathBuf) -> NetSession {
    let (events_tx, events_rx) = channel();
    let (audio_tx, audio_rx) = sync_channel(64);
    let (cmds_tx, cmds_rx) = unbounded_channel();
    let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel();
    let state = Arc::new(GuestState { events: events_tx.clone(), audio: audio_tx, cache_dir });
    let spawned = std::thread::Builder::new().name("soundcraft-collab-guest".into()).spawn(move || {
        let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = state.events.send(Event::Error(format!("could not start the network thread: {e}")));
                return;
            }
        };
        rt.block_on(guest_main(code, name, state, cmds_rx, cancel_rx));
    });
    if let Err(e) = spawned {
        let _ = events_tx.send(Event::Error(format!("could not start the network thread: {e}")));
    }
    NetSession { events: events_rx, audio: audio_rx, cmds: cmds_tx, _cancel: cancel_tx }
}
