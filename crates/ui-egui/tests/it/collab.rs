//! Two real apps collaborate through the network transport: a host shares its session, a guest
//! joins with the code, edits a track, chats, and the host sees it all.

use soundcraft_ui_egui::{Services, SoundApp};
use std::time::{Duration, Instant};

fn wait<T>(
    what: &str,
    timeout: Duration,
    ctx: &egui::Context,
    apps: &mut [&mut SoundApp],
    mut done: impl FnMut(&mut [&mut SoundApp]) -> Option<T>,
) -> T {
    let start = Instant::now();
    loop {
        for app in apps.iter_mut() {
            app.logic(ctx);
        }
        if let Some(v) = done(apps) {
            return v;
        }
        assert!(
            start.elapsed() < timeout,
            "timed out waiting for {what}: {}",
            apps.iter()
                .map(|a| format!(
                    "role={:?} status={:?} peers={:?} tracks={} code={:?}",
                    a.collab.role,
                    a.collab.status,
                    a.collab.peers,
                    a.engine.session().tracks.len(),
                    a.collab.host_code
                ))
                .collect::<Vec<_>>()
                .join(" | ")
        );
        std::thread::sleep(Duration::from_millis(25));
    }
}

#[test]
fn guest_joins_edits_and_chats_with_host() {
    let ctx = egui::Context::default();
    let mut host = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    host.run("collab.host", serde_json::json!({"name": "Alice"})).unwrap();
    let code = wait("host code", Duration::from_secs(30), &ctx, &mut [&mut host], |apps| {
        let code = apps[0].collab.host_code.clone();
        (!code.is_empty()).then_some(code)
    });
    assert!(code.starts_with("SC1:"), "{code}");

    let mut guest = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    guest.run("collab.join", serde_json::json!({"code": code, "name": "Bob"})).unwrap();
    let host_tracks = host.engine.session().tracks.len();
    assert!(host_tracks > 0);
    wait("guest session and peers", Duration::from_secs(45), &ctx, &mut [&mut host, &mut guest], |apps| {
        let guest = &apps[1];
        let host = &apps[0];
        (guest.engine.session().tracks.len() == host_tracks
            && host.collab.peers.iter().any(|p| p == "Bob")
            && guest.collab.peers.iter().any(|p| p == "Alice"))
        .then_some(())
    });

    // Guest edits a track and the host receives the change.
    guest.run("mix.volume", serde_json::json!({"track": "Kick", "db": -12.0})).unwrap();
    wait("host sees guest edit", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        let db = apps[0].engine.session().track_by_name("Kick").map(|t| t.mixer.volume_db);
        db.is_some_and(|db| (db + 12.0).abs() < 0.01).then_some(())
    });

    // A dragged UI control (fader, pan, send, clip effect, tempo, velocity) runs through
    // `execute_merged`; that edit must reach the host too.
    guest.execute_merged("mix.volume", &serde_json::json!({"track": "Kick", "db": -7.0}), "fader:test").unwrap();
    wait("host sees guest dragged UI edit", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        let db = apps[0].engine.session().track_by_name("Kick").map(|t| t.mixer.volume_db);
        db.is_some_and(|db| (db + 7.0).abs() < 0.01).then_some(())
    });

    // Guest commands that touch host files or the app are refused; editing commands are allowed.
    assert!(!soundcraft_ui_egui::collab_ui::guest_command_allowed("session.save"));
    assert!(!soundcraft_ui_egui::collab_ui::guest_command_allowed("app.quit"));
    assert!(soundcraft_ui_egui::collab_ui::guest_command_allowed("mix.volume"));
    assert!(soundcraft_ui_egui::collab_ui::guest_command_allowed("edit.trim"));

    // Chat reaches the host.
    guest.run("collab.chat", serde_json::json!({"text": "hello Alice"})).unwrap();
    wait("host chat", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        apps[0].collab.chat.iter().any(|(_, text)| text == "hello Alice").then_some(())
    });
    // The guest must show its own message once: no echo from the host on top of its local copy.
    for _ in 0..20 {
        host.logic(&ctx);
        guest.logic(&ctx);
        std::thread::sleep(Duration::from_millis(25));
    }
    let shown = guest.collab.chat.iter().filter(|(_, text)| text == "hello Alice").count();
    assert_eq!(shown, 1, "guest chat should show its own message once: {:?}", guest.collab.chat);
    let host_shown = host.collab.chat.iter().filter(|(_, text)| text == "hello Alice").count();
    assert_eq!(host_shown, 1, "host chat should show the message once: {:?}", host.collab.chat);

    // A guest can mute the host's stream and keep hearing its own playback instead.
    let muted = guest.run("collab.audio", serde_json::json!({"muted": true})).unwrap();
    assert_eq!(muted["muted"], true);
    assert!(guest.collab.remote_muted, "the guest stream is muted");
    assert!(guest.collab.status.contains("muted"), "{}", guest.collab.status);
    let on = guest.run("collab.audio", serde_json::json!({"muted": false})).unwrap();
    assert_eq!(on["muted"], false);
    assert!(!guest.collab.remote_muted, "the host stream is back on");

    guest.run("collab.leave", serde_json::json!({})).unwrap();
    host.run("collab.leave", serde_json::json!({})).unwrap();
    for app in [&mut host, &mut guest] {
        app.logic(&ctx);
    }
}

#[test]
fn host_save_resume_discard_and_chat_deletion() {
    let dir = std::env::temp_dir().join(format!("soundcraft-collab-lifecycle-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let ctx = egui::Context::default();
    let token = |code: &str| code.split(':').nth(1).unwrap_or_default().to_string();

    let mut host = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    host.autosave_dir = Some(dir.join("Autosave"));
    host.run("collab.host", serde_json::json!({"name": "Alice"})).unwrap();
    let code = wait("host code", Duration::from_secs(30), &ctx, &mut [&mut host], |apps| {
        (!apps[0].collab.host_code.is_empty()).then(|| apps[0].collab.host_code.clone())
    });
    let room = dir.join("Collab/room/host-room.json");
    assert!(room.is_file(), "the host room record should exist while hosting");
    let tracks = host.engine.session().tracks.len();
    assert!(tracks > 0);

    let mut guest = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    guest.autosave_dir = Some(dir.join("Guest/Autosave"));
    guest.run("collab.join", serde_json::json!({"code": code, "name": "Bob"})).unwrap();
    wait("guest joined", Duration::from_secs(45), &ctx, &mut [&mut host, &mut guest], |apps| {
        (apps[1].engine.session().tracks.len() == tracks && apps[0].collab.peers.iter().any(|p| p == "Bob")).then_some(())
    });
    guest.run("collab.chat", serde_json::json!({"text": "secret chat"})).unwrap();
    wait("host sees chat", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        apps[0].collab.chat.iter().any(|(_, t)| t == "secret chat").then_some(())
    });

    // The host saves and closes the session: the room stays saved, chat is deleted on both sides.
    host.run("collab.leave", serde_json::json!({"save": true})).unwrap();
    host.logic(&ctx);
    assert!(host.collab.role.is_none());
    assert!(host.collab.chat.is_empty(), "host chat must be deleted after closing");
    assert!(room.is_file(), "saving keeps the room for later");
    wait("guest disconnected", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| apps[1].collab.role.is_none().then_some(()));
    assert!(guest.collab.chat.is_empty(), "guest chat must be deleted on disconnect");

    // A fresh app with the same settings folder resumes the saved session with the same token,
    // the same music, and no chat.
    let mut host2 = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    host2.autosave_dir = Some(dir.join("Autosave"));
    host2.logic(&ctx);
    let code2 = wait("resumed host code", Duration::from_secs(30), &ctx, &mut [&mut host2], |apps| {
        (apps[0].collab.role == Some(soundcraft_ui_egui::collab_ui::CollabRole::Host) && !apps[0].collab.host_code.is_empty())
            .then(|| apps[0].collab.host_code.clone())
    });
    assert_eq!(host2.engine.session().tracks.len(), tracks, "the saved session comes back");
    assert_eq!(token(&code), token(&code2), "a resumed room keeps the same join token");
    assert!(host2.collab.chat.is_empty(), "chat is never restored with a saved session");

    let mut guest2 = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    guest2.autosave_dir = Some(dir.join("Guest2/Autosave"));
    // The guest rejoins the resumed host with the code saved before the host restarted.
    guest2.run("collab.join", serde_json::json!({"code": code, "name": "Bob"})).unwrap();
    wait("guest rejoined resumed session with the saved code", Duration::from_secs(60), &ctx, &mut [&mut host2, &mut guest2], |apps| {
        (apps[1].engine.session().tracks.len() == tracks && apps[0].collab.peers.iter().any(|p| p == "Bob")).then_some(())
    });
    assert!(guest2.collab.chat.is_empty());

    // Ending without saving deletes the room and access, disconnects the guest, clears chat, and
    // keeps the host's music open.
    // (The next test covers guest selection and clipboard edits.)
    host2.run("collab.chat", serde_json::json!({"text": "more chat"})).unwrap();
    host2.run("collab.leave", serde_json::json!({})).unwrap();
    host2.logic(&ctx);
    assert!(host2.collab.role.is_none());
    assert!(host2.collab.chat.is_empty());
    assert!(!room.exists(), "ending without saving deletes the saved room");
    assert_eq!(host2.engine.session().tracks.len(), tracks, "the music stays open");
    wait("guest2 disconnected", Duration::from_secs(20), &ctx, &mut [&mut host2, &mut guest2], |apps| apps[1].collab.role.is_none().then_some(()));
    assert!(guest2.collab.chat.is_empty());

    // Starting again with the same settings folder must not resume a deleted room.
    let mut host3 = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    host3.autosave_dir = Some(dir.join("Autosave"));
    for _ in 0..5 {
        host3.logic(&ctx);
    }
    assert!(host3.collab.role.is_none());
    assert!(host3.collab.host_code.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn guest_copy_paste_and_selection_edits_use_the_guest_selection_and_clipboard() {
    use serde_json::json;
    let ctx = egui::Context::default();
    let mut host = SoundApp::new(soundcraft_engine::demo::demo_engine(), None, Services::default());
    host.run("collab.host", json!({"name": "Alice"})).unwrap();
    let code = wait("host code", Duration::from_secs(30), &ctx, &mut [&mut host], |apps| {
        (!apps[0].collab.host_code.is_empty()).then(|| apps[0].collab.host_code.clone())
    });
    let mut guest = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
    guest.run("collab.join", json!({"code": code, "name": "Bob"})).unwrap();
    let host_tracks = host.engine.session().tracks.len();
    wait("guest synced", Duration::from_secs(45), &ctx, &mut [&mut host, &mut guest], |apps| {
        (apps[1].engine.session().tracks.len() == host_tracks && apps[0].collab.peers.iter().any(|p| p == "Bob")).then_some(())
    });

    // Host selects and copies Snare, so the host clipboard holds Snare material and the host
    // selection is Snare, not what the guest is about to copy and paste.
    let snare_clips = host.engine.session().track_by_name("Snare").expect("Snare").clips().len();
    let snare_clip = host.engine.session().track_by_name("Snare").expect("Snare").clips()[0].clone();
    host.run("edit.select", json!({"tracks": ["Snare"], "start": snare_clip.start, "end": snare_clip.end()})).unwrap();
    host.run("edit.copy", json!({})).unwrap();

    // Guest selects and copies a Kick clip, then moves the insertion point to empty space on Kick.
    let kick_clip = guest.engine.session().track_by_name("Kick").expect("Kick").clips()[0].clone();
    let at = guest.engine.session().track_by_name("Kick").expect("Kick").clips().iter().map(|c| c.end()).max().unwrap_or(0) + 48_000;
    guest.run("edit.select", json!({"tracks": ["Kick"], "start": kick_clip.start, "end": kick_clip.end()})).unwrap();
    guest.run("edit.copy", json!({})).unwrap();
    guest.run("edit.select", json!({"tracks": ["Kick"], "start": at, "end": at})).unwrap();
    wait("host receives guest selection", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        let sel = apps[0].engine.session().edit.selection;
        let tracks = &apps[0].engine.session().edit.selected_tracks;
        (sel.start == at && sel.end == at && tracks.iter().any(|id| apps[0].engine.session().track(*id).is_some_and(|t| t.name == "Kick")))
            .then_some(())
    });
    // Host now moves its own selection and clipboard use away from the guest's: selects Snare again.
    host.run("edit.select", json!({"tracks": ["Snare"], "start": snare_clip.start, "end": snare_clip.end()})).unwrap();

    guest.run("edit.paste", json!({})).unwrap();
    let want_kick_len = kick_clip.end() - kick_clip.start;
    let want_kick_clips = guest.engine.session().track_by_name("Kick").unwrap().clips().len();
    wait("host sees guest paste on Kick", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        let kick = apps[0].engine.session().track_by_name("Kick")?;
        let clips = kick.clips();
        let snare_count = apps[0].engine.session().track_by_name("Snare")?.clips().len();
        (clips.len() == want_kick_clips && snare_count == snare_clips && clips.iter().any(|c| c.start == at && c.end() - c.start == want_kick_len))
            .then_some(())
    });

    // Whole-track copy and paste: guest copies Kick while the host has Snare selected and copied.
    guest.run("edit.select", json!({"tracks": ["Kick"], "start": 0, "end": 0})).unwrap();
    wait("host sees guest track selection", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        let s = apps[0].engine.session();
        s.edit.selected_tracks.iter().any(|id| s.track(*id).is_some_and(|t| t.name == "Kick")).then_some(())
    });
    host.run("edit.select", json!({"tracks": ["Snare"], "start": snare_clip.start, "end": snare_clip.end()})).unwrap();
    guest.run("track.copy", json!({})).unwrap();
    guest.run("track.paste", json!({})).unwrap();
    let want_tracks = guest.engine.session().tracks.len();
    wait("host sees guest track paste", Duration::from_secs(20), &ctx, &mut [&mut host, &mut guest], |apps| {
        let s = apps[0].engine.session();
        (s.tracks.len() == want_tracks && s.tracks.iter().any(|t| t.name == "Kick copy") && !s.tracks.iter().any(|t| t.name == "Snare copy"))
            .then_some(())
    });

    guest.run("collab.leave", json!({})).unwrap();
    host.run("collab.leave", json!({})).unwrap();
    for app in [&mut host, &mut guest] {
        app.logic(&ctx);
    }
}
