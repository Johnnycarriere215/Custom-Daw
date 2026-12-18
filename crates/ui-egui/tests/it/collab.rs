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

    guest.run("collab.leave", serde_json::json!({})).unwrap();
    host.run("collab.leave", serde_json::json!({})).unwrap();
    for app in [&mut host, &mut guest] {
        app.logic(&ctx);
    }
}
