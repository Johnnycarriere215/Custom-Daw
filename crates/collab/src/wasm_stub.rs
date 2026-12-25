//! Browser stub: collaboration needs local networking, which the web build does not have.

use serde_json::Value;
use soundcraft_playback::OutputTap;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel, sync_channel};

use crate::HostIdentity;
pub const PROTOCOL_VERSION: u32 = 1;

#[derive(Debug)]
pub enum Event {
    HostReady { code: String },
    PeerJoined { peer: u64, name: String },
    PeerLeft { peer: u64, name: String },
    Peers { names: Vec<String> },
    Command { peer: u64, id: String, params: Value },
    Chat { from: String, text: String },
    State { revision: u64, session: String },
    FileReady { original: String, local: String },
    Joined { host: String, peers: Vec<String> },
    Error(String),
    Disconnected { reason: String },
}

pub enum Cmd {
    UpdateState { revision: u64, session: String },
    SetFiles { files: HashMap<String, PathBuf> },
    SetAudioTap { tap: Option<Arc<OutputTap>> },
    SetName { name: String },
    SendCommand { id: String, params: Value },
    RequestFile { path: String },
    Chat { text: String },
    Shutdown,
}

pub struct NetSession {
    pub events: Receiver<Event>,
    pub audio: Receiver<(Vec<i16>, u32)>,
}

impl NetSession {
    pub fn send(&self, _cmd: Cmd) {}
}

pub fn new_host_identity() -> HostIdentity {
    HostIdentity { token: String::new(), secret: String::new() }
}

pub fn start_host_with_identity(name: String, revision: u64, session: String, _identity: HostIdentity) -> NetSession {
    start_host(name, revision, session)
}

pub fn start_host(_name: String, _revision: u64, _session: String) -> NetSession {
    let (tx, events) = channel();
    let _ = tx.send(Event::Error("collaboration needs the desktop app".into()));
    let (_atx, audio) = sync_channel(1);
    NetSession { events, audio }
}

pub fn start_guest(_code: String, _name: String, _cache: PathBuf) -> NetSession {
    let (tx, events) = channel();
    let _ = tx.send(Event::Error("collaboration needs the desktop app".into()));
    let (_atx, audio) = sync_channel(1);
    NetSession { events, audio }
}
