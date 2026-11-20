//! The `.dawshow` performance file.
//!
//! A show is a JSON setlist: an ordered list of songs, each pointing at a session file plus the
//! tempo and mix overrides the song needs on stage. It is plain text on purpose, so a band can
//! keep it in version control next to the sessions it plays.

use std::path::{Path, PathBuf};

/// File extension of a show file, without the leading dot.
pub const EXTENSION: &str = "dawshow";

/// An ordered setlist.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Show {
    /// Shown in Live mode and in the window title.
    pub name: String,
    pub songs: Vec<ShowSong>,
}

/// One song of a show: a session, and what the stage needs changed for it.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ShowSong {
    pub name: String,
    /// Session file for this song: absolute, or relative to the show file's folder.
    pub session: String,
    /// Tempo in BPM, applied after the session opens.
    pub tempo: Option<f64>,
    /// Names of the tracks muted for this song; every other track is unmuted.
    pub mute: Vec<String>,
    /// Names of the tracks soloed for this song; every other track is unsoloed.
    pub solo: Vec<String>,
    /// Free text for the player: count-in, key, patch notes.
    pub notes: String,
}

impl Show {
    /// Read a show file. A show without a name takes its file's name.
    pub fn load(path: &Path) -> Result<Self, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut show: Self = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if show.name.trim().is_empty() {
            show.name = path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Show").to_owned();
        }
        Ok(show)
    }

    /// Write the show as pretty JSON with a trailing newline, so a text diff stays readable.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let mut text = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Resolve a song's session file against the folder the show file lives in, so a show folder can
/// be moved or synced as a whole.
pub fn session_path(show: &Path, song: &ShowSong) -> PathBuf {
    let path = Path::new(&song.session);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match show.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(path),
        _ => path.to_path_buf(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_song_session_resolves_against_the_show_file() {
        let show = Path::new("/shows/tour.dawshow");
        let relative = ShowSong { session: "sessions/one.scraft".into(), ..ShowSong::default() };
        assert_eq!(session_path(show, &relative), Path::new("/shows/sessions/one.scraft"));
        let absolute = ShowSong { session: "/srv/audio/two.scraft".into(), ..ShowSong::default() };
        assert_eq!(session_path(show, &absolute), Path::new("/srv/audio/two.scraft"));
    }

    #[test]
    fn a_show_round_trips_through_its_file() {
        let dir = std::env::temp_dir().join(format!("daw-show-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join("set.dawshow");
        let show = Show {
            name: "Rehearsal".into(),
            songs: vec![ShowSong {
                name: "Opener".into(),
                session: "opener.scraft".into(),
                tempo: Some(128.0),
                mute: vec!["Talkback".into()],
                solo: Vec::new(),
                notes: "count 4".into(),
            }],
        };
        show.save(&path).expect("save");
        let back = Show::load(&path).expect("load");
        assert_eq!(back.name, "Rehearsal");
        assert_eq!(back.songs.len(), 1);
        assert_eq!(back.songs[0].tempo, Some(128.0));
        assert_eq!(back.songs[0].mute, vec!["Talkback".to_string()]);
        std::fs::remove_file(&path).ok();
    }

    #[test]
    fn a_show_without_a_name_takes_its_file_name() {
        let dir = std::env::temp_dir().join(format!("daw-show-name-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("scratch folder");
        let path = dir.join("sunset-set.dawshow");
        std::fs::write(&path, "{\"songs\": []}").expect("write");
        assert_eq!(Show::load(&path).expect("load").name, "sunset-set");
        std::fs::remove_file(&path).ok();
    }
}
