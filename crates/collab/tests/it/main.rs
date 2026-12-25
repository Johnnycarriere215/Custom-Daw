//! End-to-end transport check: a host and a guest connect with a join code, exchange a document,
//! send a command and chat, and transfer an audio file.

use soundcraft_collab::{Cmd, Event, new_host_identity, start_guest, start_host, start_host_with_identity};
use soundcraft_playback::OutputTap;
use std::time::{Duration, Instant};

fn wait_for<T>(what: &str, timeout: Duration, mut f: impl FnMut() -> Option<T>) -> T {
    let start = Instant::now();
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(start.elapsed() < timeout, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn host_and_guest_share_session_commands_chat_and_files() {
    let dir = std::env::temp_dir().join(format!("soundcraft-collab-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let audio = dir.join("tone.wav");
    std::fs::write(&audio, b"RIFF-test-bytes").unwrap();

    let session = r#"{"format_version":1,"name":"Shared"}"#.to_string();
    let host = start_host("Host".into(), 1, session);
    let code = wait_for("host code", Duration::from_secs(30), || {
        while let Ok(ev) = host.events.try_recv() {
            match ev {
                Event::HostReady { code } => return Some(code),
                Event::Error(e) => panic!("host error: {e}"),
                _ => {}
            }
        }
        None
    });
    assert!(code.starts_with("SC1:"), "{code}");
    let mut files = std::collections::HashMap::new();
    files.insert("Audio Files/tone.wav".to_string(), audio.clone());
    host.send(Cmd::SetFiles { files });

    let guest = start_guest(code, "Guest".into(), dir.join("cache"));
    let mut joined = false;
    let mut state = String::new();
    wait_for("guest join and state", Duration::from_secs(45), || {
        while let Ok(ev) = guest.events.try_recv() {
            match ev {
                Event::Joined { .. } => joined = true,
                Event::State { session, .. } => state = session,
                Event::Error(e) => panic!("guest error: {e}"),
                Event::Disconnected { reason } => panic!("guest disconnected: {reason}"),
                _ => {}
            }
        }
        (joined && !state.is_empty()).then_some(())
    });
    assert!(state.contains("Shared"), "{state}");

    // Guest asks the host for a file and receives it into its cache.
    guest.send(Cmd::RequestFile { path: "Audio Files/tone.wav".into() });
    let local = wait_for("file", Duration::from_secs(30), || {
        while let Ok(ev) = guest.events.try_recv() {
            if let Event::FileReady { original, local } = ev {
                assert_eq!(original, "Audio Files/tone.wav");
                return Some(local);
            }
        }
        None
    });
    assert_eq!(std::fs::read(&local).unwrap(), b"RIFF-test-bytes");

    // Guest sends a command and chat; host sees both.
    guest.send(Cmd::SendCommand { id: "mix.mute".into(), params: serde_json::json!({"track": 1}) });
    guest.send(Cmd::Chat { text: "hello host".into() });
    let mut saw_command = false;
    let mut saw_chat = false;
    wait_for("host command and chat", Duration::from_secs(20), || {
        while let Ok(ev) = host.events.try_recv() {
            match ev {
                Event::Command { id, .. } if id == "mix.mute" => saw_command = true,
                Event::Chat { text, .. } if text == "hello host" => saw_chat = true,
                _ => {}
            }
        }
        (saw_command && saw_chat).then_some(())
    });
    // The host must not echo a guest's chat back to that guest: the guest shows its own message
    // at once, so an echo would make it appear twice. Give the echo time to arrive.
    std::thread::sleep(Duration::from_millis(300));
    while let Ok(ev) = guest.events.try_recv() {
        assert!(!matches!(ev, Event::Chat { .. }), "guest got its own chat echoed back: {ev:?}");
    }

    // Host broadcasts a new document; guest receives it.
    host.send(Cmd::UpdateState { revision: 2, session: r#"{"format_version":1,"name":"Updated"}"#.into() });
    wait_for("guest update", Duration::from_secs(20), || {
        while let Ok(ev) = guest.events.try_recv() {
            if let Event::State { revision: 2, session } = ev {
                assert!(session.contains("Updated"));
                return Some(());
            }
        }
        None
    });

    guest.send(Cmd::Shutdown);
    host.send(Cmd::Shutdown);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_saved_host_identity_reuses_its_token_and_survives_a_bad_secret() {
    let id = new_host_identity();
    assert!(!id.token.is_empty());
    assert_eq!(id.secret.len(), 64);
    let host = start_host_with_identity("Host".into(), 1, r#"{"format_version":1,"name":"Saved"}"#.into(), id.clone());
    let code = wait_for("host code", Duration::from_secs(30), || {
        while let Ok(ev) = host.events.try_recv() {
            match ev {
                Event::HostReady { code } => return Some(code),
                Event::Error(e) => panic!("host error: {e}"),
                _ => {}
            }
        }
        None
    });
    let parsed = soundcraft_collab::parse_code(&code).unwrap();
    assert_eq!(parsed.token, id.token);
    host.send(Cmd::Shutdown);

    // A damaged saved secret must not stop hosting: a fresh endpoint key is used instead.
    let damaged = soundcraft_collab::HostIdentity { token: id.token.clone(), secret: "not-hex".into() };
    let recovered = start_host_with_identity("Host".into(), 1, r#"{"format_version":1,"name":"Saved"}"#.into(), damaged);
    let code = wait_for("recovered code", Duration::from_secs(30), || {
        while let Ok(ev) = recovered.events.try_recv() {
            match ev {
                Event::HostReady { code } => return Some(code),
                Event::Error(e) => panic!("host error: {e}"),
                _ => {}
            }
        }
        None
    });
    assert_eq!(soundcraft_collab::parse_code(&code).unwrap().token, id.token);
    recovered.send(Cmd::Shutdown);
}

#[test]
fn host_streams_live_audio_to_guest() {
    let dir = std::env::temp_dir().join(format!("soundcraft-collab-audio-it-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    let session = r#"{"format_version":1,"name":"Live"}"#.to_string();
    let host = start_host("Host".into(), 1, session);
    let code = wait_for("host code", Duration::from_secs(30), || {
        while let Ok(ev) = host.events.try_recv() {
            match ev {
                Event::HostReady { code } => return Some(code),
                Event::Error(e) => panic!("host error: {e}"),
                _ => {}
            }
        }
        None
    });

    let tap = OutputTap::new(3.0);
    host.send(Cmd::SetAudioTap { tap: Some(tap.clone()) });

    let guest = start_guest(code, "Guest".into(), dir.join("cache"));
    wait_for("guest joined and host saw peer", Duration::from_secs(45), || {
        let mut joined = false;
        while let Ok(ev) = guest.events.try_recv() {
            match ev {
                Event::Joined { .. } => joined = true,
                Event::Error(e) => panic!("guest error: {e}"),
                Event::Disconnected { reason } => panic!("guest disconnected: {reason}"),
                _ => {}
            }
        }
        let mut peer = false;
        while let Ok(ev) = host.events.try_recv() {
            match ev {
                Event::PeerJoined { name, .. } if name == "Guest" => peer = true,
                Event::Error(e) => panic!("host error: {e}"),
                _ => {}
            }
        }
        (joined && peer).then_some(())
    });

    // The host's output callback feeds 100 ms of an alternating stereo tone at 48 kHz.
    let frames = 4_800;
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let v = if i % 2 == 0 { 0.5 } else { -0.5 };
        out.push(v);
        out.push(v);
    }
    tap.push_interleaved(&out, 2, 48_000);

    let mut got_samples = 0usize;
    let mut got_rate = 0u32;
    let mut peak = 0i16;
    wait_for("guest live audio", Duration::from_secs(20), || {
        while let Ok((samples, rate)) = guest.audio.try_recv() {
            got_rate = rate;
            got_samples += samples.len() / 2;
            peak = peak.max(samples.iter().map(|s| s.abs()).max().unwrap_or(0));
        }
        (got_samples >= 4_800).then_some(())
    });
    assert_eq!(got_rate, 48_000);
    assert!(got_samples >= 4_800, "got {got_samples} frames");
    assert!(peak > 12_000, "audio is silent or clipped: peak {peak}");

    guest.send(Cmd::Shutdown);
    host.send(Cmd::Shutdown);
    let _ = std::fs::remove_dir_all(&dir);
}
