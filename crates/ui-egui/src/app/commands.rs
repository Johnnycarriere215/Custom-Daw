use super::{SoundApp, Value, bounce, menus};
use serde_json::json;

impl SoundApp {
    /// Run a command; errors go to the status line. Returns the result.
    pub fn run(&mut self, id: &str, params: Value) -> Result<Value, String> {
        let _language = crate::localization::enter(self.ui.language);
        if matches!(id, "session.new" | "session.open" | "session.close" | "session.revert") && bounce::refuses_session_switch(self) {
            return Err(self.ui.status.clone());
        }
        if let Some(r) = crate::collab_ui::command(self, id, &params) {
            return r;
        }
        if let Some(r) = menus::run_ui_command(self, id, &params) {
            return r;
        }
        if id.starts_with("session.save") || id.starts_with("file.bounce") || id == "track.save_preset" {
            // Third-party plugins keep state the session can't see: store it first.
            self.capture_plugin_states();
        }
        let replacing = matches!(id, "session.new" | "session.open" | "session.close" | "session.revert");
        let params = self.zoom_keeps_the_view(id, params);
        // A guest's selection and clipboard live on this machine, not on the host. Capture them
        // before the command runs (cut, paste and track paste change them) so the host runs the
        // same edit against the same selection and clipboard material.
        let guest_ctx = crate::collab_ui::guest_context(self, id);
        match self.engine.execute(id, &params) {
            Ok(v) => {
                if !replacing {
                    let shared = crate::collab_ui::attach_guest_context(&params, guest_ctx);
                    self.share_guest_command(id, &shared);
                }
                if replacing {
                    // Note indices and gestures belong to the old session's clips (#443).
                    self.document_replaced();
                    // A project opened (or created) from Home goes straight to the studio. Live
                    // keeps its screen: a song load opens a session behind the setlist.
                    if self.ui.daw.screen == crate::daw::Screen::Home {
                        self.ui.daw.screen = crate::daw::Screen::Studio;
                    }
                }
                if replacing || (id.starts_with("session.save") && !self.engine.is_dirty()) {
                    self.release_autosave(false);
                }
                if id == "app.quit" {
                    self.quit_requested = true;
                }
                if id == "options.scrolling" {
                    // Re-selecting a scrolling mode resumes the playhead follow.
                    self.edit_layout.follow_hold = false;
                }
                if id == "view.zoom_toggle_cancel" && v["canceled"] == true {
                    self.edit_layout.forget_zoom_back();
                }
                if id == "track.clear_clip_indicators" {
                    self.meters.values_mut().chain([&mut self.main_meter]).for_each(|m| m.clip = false);
                }
                if id.starts_with("session.save") {
                    self.ui.status = saved_status(&v);
                }
                Ok(v)
            }
            Err(e) => {
                self.ui.status = crate::localization::error_text(&e.to_string());
                log::warn!("{id}: {e}");
                Err(e.to_string())
            }
        }
    }

    /// Run an edit that coalesces into one undo step while its gesture key is held. A guest
    /// shares the edit with the host after every change, so a drag in the mixer, a fader or a
    /// clip effect is seen by everyone. Other commands that keep the view local use
    /// [`Self::run`].
    pub fn execute_merged(&mut self, id: &str, params: &Value, key: &str) -> Result<Value, String> {
        let guest_ctx = crate::collab_ui::guest_context(self, id);
        let result = self.engine.execute_merged(id, params, key).map_err(|e| e.to_string());
        if result.is_ok() {
            let shared = crate::collab_ui::attach_guest_context(params, guest_ctx);
            self.share_guest_command(id, &shared);
        }
        result
    }

    /// A zoom from a key, menu or button keeps what the user is looking at in the middle of the
    /// timeline. Without a pixel the engine anchors on the edit cursor and can jump the view to it,
    /// which loses the take the user scrolled to; scripts that pass `engine.execute` are unchanged.
    fn zoom_keeps_the_view(&self, id: &str, mut params: Value) -> Value {
        if matches!(id, "view.zoom_in" | "view.zoom_out" | "view.zoom_by") && params.get("x").is_none() {
            let [left, _, right, _] = self.edit_layout.timeline;
            if right > left {
                params["x"] = json!(f64::from(right - left) * 0.5);
            }
        }
        params
    }
}

#[cfg(test)]
mod tests {
    use crate::{Services, SoundApp};
    use serde_json::json;

    /// A save says where it went, so it is never silent.
    #[test]
    fn a_save_reports_the_file_it_wrote() {
        let dir = std::env::temp_dir().join(format!("soundcraft-saved-status-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("Song.scraft");
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        app.run("session.save_as", json!({"path": path.to_string_lossy()})).unwrap();
        let status = app.ui.status.clone();
        assert!(status.contains("Song.scraft"), "{status}");
        assert!(status.contains("Song"), "{status}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// What the status line says after a save: the name it was saved under, the file it went to and
/// any audio written beside it, so a save is never silent.
fn saved_status(v: &Value) -> String {
    let raw = v.get("path").and_then(Value::as_str).unwrap_or_default();
    let file = soundcraft_engine::io::session_file(raw);
    let name = file.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or(raw);
    let path = file.display().to_string();
    match v.get("audio_files_written").and_then(Value::as_u64).unwrap_or(0) {
        0 => crate::localized_format!("Saved “{name}” to {path}", name = name, path = path),
        1 => crate::localized_format!("Saved “{name}” to {path} (1 new audio file)", name = name, path = path),
        n => crate::localized_format!("Saved “{name}” to {path} ({n} new audio files)", name = name, path = path, n = n),
    }
}
