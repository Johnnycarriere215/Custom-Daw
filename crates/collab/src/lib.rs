//! Collaboration transport for SoundCraft.
//!
//! One app instance hosts a session and others join with a code. Connections are encrypted QUIC
//! peer-to-peer links (iroh), which try a direct path first and fall back to a public relay when
//! the network blocks direct connections, so friends far apart can connect without port
//! forwarding or an account. A host's live mix is streamed to every guest as datagrams.
//!
//! The host is authoritative: it runs every edit and broadcasts the resulting session document.
//! Guests edit freely (their changes apply locally at once, then reach the host as commands) and
//! apply each new host snapshot, keeping their own zoom and selection. This is last-change-wins
//! per value, and edits to different tracks do not overwrite one another.
//!
//! On the browser (`wasm32`) this crate compiles as a stub with no networking.

#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(not(target_arch = "wasm32"))]
pub use native::{Cmd, Event, NetSession, PROTOCOL_VERSION, new_host_identity, start_guest, start_host, start_host_with_identity};

#[cfg(target_arch = "wasm32")]
mod wasm_stub;
#[cfg(target_arch = "wasm32")]
pub use wasm_stub::{Cmd, Event, NetSession, PROTOCOL_VERSION, new_host_identity, start_guest, start_host, start_host_with_identity};

/// The most bytes one JSON frame may hold. Plugin states travel base64-encoded inside a session
/// snapshot, so this allows the same 64 MiB plugin state the control channel allows plus room
/// for the rest of the document.
pub const MAX_FRAME_BYTES: usize = 128 << 20;

/// The most bytes of one audio source file a guest may download.
pub const MAX_FILE_BYTES: u64 = 4 << 30;

/// The most bytes of one chat message.
pub const MAX_CHAT_BYTES: usize = 4096;

/// The prefix of a join code.
pub const CODE_PREFIX: &str = "SC1";

/// The host's long-lived room identity: the join token and the endpoint secret key (hex).
/// Keeping it lets a saved session resume later with the same endpoint and token, so guests
/// can reach the same room again while the host is online.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostIdentity {
    pub token: String,
    pub secret: String,
}

/// A parsed join code: the random room token and the host's endpoint ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JoinCode {
    pub token: String,
    pub ticket: String,
}

/// Parse a join code of the form `SC1:<token>:<ticket>`. Whitespace around or inside the code
/// (line breaks from a chat app) is ignored.
pub fn parse_code(code: &str) -> Option<JoinCode> {
    let cleaned: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let rest = cleaned.strip_prefix(CODE_PREFIX)?.strip_prefix(':')?;
    let (token, ticket) = rest.split_once(':')?;
    if token.is_empty() || ticket.is_empty() {
        return None;
    }
    Some(JoinCode { token: token.to_string(), ticket: ticket.to_string() })
}
