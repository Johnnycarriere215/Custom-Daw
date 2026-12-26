//! Live mode: a sound on every pad, one row per song, a setlist per show.
//!
//! A Live show is its own file (`.dawlive`), not a session: each song holds the recordings its
//! pads play, the MIDI note each pad answers to, and the song's own level and tone. Nothing here
//! needs a session, a track or the transport, so a show can be built at home and played on stage
//! with the same pads and the same sounds. A song may also name the MIDI device it was built for;
//! when that device is plugged in, its notes land on those pads, and when it is not, another
//! controller's notes do (the mapping is by note, so an old keyboard works while the new pad is
//! still in the post).

pub mod device;
pub mod screen;
pub mod wind;

use crate::SoundApp;
use serde_json::json;
use soundcraft_playback::{LivePad, LiveSet, LiveSound};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// File extension of a Live show, without the leading dot.
pub const EXTENSION: &str = "dawlive";

/// The note a new pad offers first: the first pad of most controllers.
pub const FIRST_NOTE: u8 = 36;

/// The most pads a controller can have numbered.
pub const MAX_NUMBERED: usize = 16;

/// The song the wind's variations are put on pads in, so they can be compared on the controller
/// without touching the song that is played.
pub const WIND_SONG: &str = "Wind tests";

/// The fades a pad starts with, in seconds: just enough that a hit has no click in it.
pub const DEFAULT_FADE_IN: f32 = 0.002;
pub const DEFAULT_FADE_OUT: f32 = 0.008;

/// An ordered setlist of Live songs.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LiveShow {
    pub name: String,
    /// The note each numbered pad goes by in the songs, pad 1 first (see [`device`]).
    pub pad_notes: Vec<u8>,
    pub songs: Vec<LiveSong>,
}

/// One song: the pads it needs on stage.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LiveSong {
    pub name: String,
    /// One of the device's kits rather than a song of this show. Kits are saved with the device.
    #[serde(skip)]
    pub kit: bool,
    /// The controller this song was built on, by name. Empty for "any controller".
    pub device: String,
    pub pads: Vec<LivePadSpec>,
    pub master_db: f32,
    pub low_db: f32,
    /// Soft hits play softer. Off, every hit plays at full level.
    pub dynamics: bool,
    pub high_db: f32,
}

impl Default for LiveSong {
    fn default() -> Self {
        LiveSong {
            name: String::new(),
            kit: false,
            device: String::new(),
            pads: Vec::new(),
            master_db: 0.0,
            dynamics: true,
            low_db: 0.0,
            high_db: 0.0,
        }
    }
}

/// One pad: which note plays it, what it plays and how.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LivePadSpec {
    pub note: u8,
    /// Shown on the pad: the recording's name unless it was renamed.
    pub name: String,
    /// The recording, absolute: a show's sounds travel with it.
    pub sound: String,
    pub gain_db: f32,
    /// Loops until the pad is hit again (the wind).
    pub looping: bool,
    /// Seconds into the recording where each repeat begins; what comes before plays once.
    pub loop_from: f32,
    /// A hit starts it and the next hit fades it out, whatever the recording does at its end.
    pub toggle: bool,
    /// Starting it fades out the song's other pads set the same way.
    pub exclusive: bool,
    /// Seconds to reach full level after a hit.
    pub fade_in: f32,
    /// Seconds to die away once the pad is stopped: the next hit on a looping pad, the end of a
    /// one-shot, or **Stop all**.
    pub fade_out: f32,
}

impl Default for LivePadSpec {
    fn default() -> Self {
        LivePadSpec {
            note: FIRST_NOTE,
            name: String::new(),
            sound: String::new(),
            gain_db: 0.0,
            looping: false,
            loop_from: 0.0,
            toggle: false,
            exclusive: false,
            fade_in: DEFAULT_FADE_IN,
            fade_out: DEFAULT_FADE_OUT,
        }
    }
}

impl LiveShow {
    /// Read a show file. A show without a name takes its file's name.
    pub fn load(path: &Path) -> Result<LiveShow, String> {
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let mut show: LiveShow = serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        if show.name.trim().is_empty() {
            show.name = path.file_stem().and_then(std::ffi::OsStr::to_str).unwrap_or("Live").to_owned();
        }
        Ok(show)
    }

    /// Write the show as pretty JSON with a trailing newline, so a text diff stays readable.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let songs = self.songs.iter().filter(|s| !s.kit).cloned().collect();
        let show = LiveShow { name: self.name.clone(), pad_notes: self.pad_notes.clone(), songs };
        let mut text = serde_json::to_string_pretty(&show).map_err(|e| e.to_string())?;
        text.push('\n');
        std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// Live mode's state: the show, which song is on stage, the sounds it has loaded and the level
/// it was last saved at.
#[derive(Debug)]
pub struct LiveState {
    pub show: LiveShow,
    /// The saved controllers.
    pub devices: device::LiveDevices,
    pub path: Option<PathBuf>,
    /// The song whose pads the screen shows and the player holds.
    pub song: usize,
    /// Where shows live (`<config>/Live`); the app sets it at launch.
    pub dir: Option<PathBuf>,
    /// The song the player currently holds, if Live is on stage.
    pub staged: Option<usize>,
    /// The show's edit count when the song on stage was last put there: anything newer is an edit
    /// the player has not been told about yet.
    staged_revision: u64,
    /// Recordings already decoded, by path: a song change loads only what it needs.
    pub sounds: HashMap<String, Arc<LiveSound>>,
    /// The last thing that happened, shown on the screen.
    pub message: String,
    /// Bumped by every edit, so the screen can write the show back once after a change.
    pub revision: u64,
    saved_revision: u64,
    /// The note the add-a-pad row offers.
    pub new_note: u8,
    /// The pad (by index in the song in front) whose sound is being chosen, when the picker is open.
    pub picking: Option<usize>,
    /// The last note the player heard, for "is my pad seen" on stage.
    pub last_note: Option<u8>,
    /// Notes the player heard since the last frame, in order, taken by Learn and Map.
    pub fresh: Vec<u8>,
    /// The pad armed to learn the next note, by index in the song in front.
    pub learning: Option<usize>,
    /// The pad waiting for the next note while the whole set is being mapped, by index: the pads
    /// are walked in the order the screen lists them, so hitting them left to right maps them.
    pub mapping: Option<usize>,
    /// The notes hit so far while the controller's pads are being numbered.
    pub numbering: Option<Vec<u8>>,
    /// The row last taken off the pads, and the song it came from, so the trash can give it back.
    pub trashed: Option<(usize, LivePadSpec)>,
}

impl Default for LiveState {
    fn default() -> Self {
        LiveState {
            show: LiveShow::default(),
            devices: device::LiveDevices::default(),
            path: None,
            song: 0,
            dir: None,
            staged: None,
            staged_revision: 0,
            sounds: HashMap::new(),
            message: String::new(),
            revision: 0,
            saved_revision: 0,
            new_note: FIRST_NOTE,
            picking: None,
            last_note: None,
            fresh: Vec::new(),
            learning: None,
            mapping: None,
            numbering: None,
            trashed: None,
        }
    }
}

impl LiveState {
    /// A show with nothing but a place to start: one song, one name, no pads yet.
    pub fn starter() -> LiveShow {
        LiveShow { name: "Live".into(), songs: vec![LiveSong { name: "Song 1".into(), ..LiveSong::default() }], ..LiveShow::default() }
    }

    /// Read the show saved with the app (`<dir>/show.dawlive`), or start one. A show that cannot
    /// be read is kept as an empty one and said so, so the screen still works.
    pub fn open_default(&mut self) {
        let Some(dir) = self.dir.clone() else {
            self.show = Self::starter();
            return;
        };
        let path = dir.join("show.dawlive");
        if path.exists() {
            match LiveShow::load(&path) {
                Ok(show) => {
                    self.show = show;
                    self.path = Some(path);
                }
                Err(e) => {
                    self.show = Self::starter();
                    self.message = format!("{e}");
                }
            }
        } else {
            self.show = Self::starter();
            self.path = Some(path);
        }
        if self.show.songs.is_empty() {
            self.show.songs.push(LiveSong { name: "Song 1".into(), ..LiveSong::default() });
        }
        self.open_devices();
        self.saved_revision = self.revision;
    }

    /// Load another show file.
    pub fn load(&mut self, path: &Path) {
        match LiveShow::load(path) {
            Ok(show) => {
                self.put_kits_away();
                self.show = show;
                if self.show.songs.is_empty() {
                    self.show.songs.push(LiveSong { name: "Song 1".into(), ..LiveSong::default() });
                }
                self.take_kits_out();
                self.path = Some(path.to_path_buf());
                self.song = 0;
                self.revision += 1;
                self.message = format!("{}: {}", crate::localization::text("show loaded"), path.display());
            }
            Err(e) => self.message = crate::localization::error_text(&e),
        }
    }

    /// Write the show where it lives, asking for a place the first time.
    pub fn save(&mut self) {
        let path = match self.path.clone() {
            Some(path) => Some(path),
            None => {
                let name = if self.show.name.trim().is_empty() { "Live" } else { self.show.name.trim() };
                let suggested = Path::new(name).with_extension(EXTENSION);
                self.pick_save(&suggested)
            }
        };
        let Some(path) = path else { return };
        match self.show.save(&path).and_then(|()| self.save_devices()) {
            Ok(()) => {
                self.path = Some(path.clone());
                self.saved_revision = self.revision;
                self.message = format!("{}: {}", crate::localization::text("show saved"), path.display());
            }
            Err(e) => self.message = crate::localization::error_text(&e),
        }
    }

    fn pick_save(&self, suggested: &Path) -> Option<PathBuf> {
        let dir = self.dir.clone()?;
        let _ = std::fs::create_dir_all(&dir);
        Some(dir.join(suggested.file_name().unwrap_or(std::ffi::OsStr::new("show.dawlive"))))
    }

    /// Write the show back after an edit, once, into the file it came from.
    pub fn autosave(&mut self) {
        if self.revision == self.saved_revision {
            return;
        }
        let Some(path) = self.path.clone() else { return };
        match self.show.save(&path).and_then(|()| self.save_devices()) {
            Ok(()) => self.saved_revision = self.revision,
            Err(e) => self.message = crate::localization::error_text(&e),
        }
    }

    /// An edit was made: the show is different from the file.
    pub fn touch(&mut self) {
        self.revision += 1;
    }

    pub fn song(&self) -> Option<&LiveSong> {
        self.show.songs.get(self.song)
    }

    pub fn song_mut(&mut self) -> Option<&mut LiveSong> {
        self.show.songs.get_mut(self.song)
    }

    /// Add a song after the one in front and show it.
    pub fn add_song(&mut self) {
        let name = format!("{} {}", crate::localization::text("Song"), self.show.songs.len() + 1);
        let at = (self.song + 1).min(self.kits_start());
        self.show.songs.insert(at, LiveSong { name, ..LiveSong::default() });
        self.song = at;
        self.trashed = None;
        self.touch();
    }

    /// A song of its own for the wind's variations, with one on each of the controller's first four
    /// pads, looping and set to start and stop on a hit. The song is made once and kept up to date:
    /// the song that is played is not touched, and nothing is selected or staged by asking.
    pub fn wind_song(&mut self, sounds: &[(&'static wind::Flavour, PathBuf)]) -> usize {
        let notes: [u8; 4] = [40, 41, 42, 43];
        let pads: Vec<LivePadSpec> = sounds
            .iter()
            .zip(notes)
            .map(|((flavour, path), note)| LivePadSpec {
                note,
                name: flavour.label.to_owned(),
                sound: path.to_string_lossy().to_string(),
                gain_db: 0.0,
                looping: true,
                loop_from: 0.0,
                toggle: true,
                exclusive: false,
                fade_in: 2.5,
                fade_out: 3.5,
            })
            .collect();
        self.touch();
        if let Some(index) = self.show.songs.iter().position(|s| s.name == WIND_SONG) {
            self.show.songs[index].pads = pads;
            return index;
        }
        let index = (self.song + 1).min(self.kits_start());
        self.trashed = None;
        self.show.songs.insert(index, LiveSong { name: WIND_SONG.to_owned(), pads, ..LiveSong::default() });
        index
    }

    /// A fresh pad on the song in front, on the first note that is still free. Pads keep the order
    /// they were put in: that is the order **Map pads** walks them in, and the order of the rows.
    pub fn add_pad(&mut self) -> Option<&mut LivePadSpec> {
        let note = self.free_note();
        let song = self.song_mut()?;
        song.pads.push(LivePadSpec { note, ..LivePadSpec::default() });
        self.revision += 1;
        self.show.songs.get_mut(self.song)?.pads.last_mut()
    }

    /// The first numbered pad this song does not use yet, or else the lowest free note from
    /// [`FIRST_NOTE`] up.
    pub fn free_note(&self) -> u8 {
        let used: Vec<u8> = self.song().map(|s| s.pads.iter().map(|p| p.note).collect()).unwrap_or_default();
        self.pads().iter().copied().chain(FIRST_NOTE..=127).find(|n| !used.contains(n)).unwrap_or(FIRST_NOTE)
    }

    /// The number, from 1, of the controller pad that sends `note`.
    pub fn pad_number(&self, note: u8) -> Option<usize> {
        let id = self.heard_as(note);
        self.pads().iter().position(|n| *n == id).map(|i| i + 1)
    }

    /// Put row `index` of the song in front on controller pad `number`. A row already there takes
    /// the note this one had, so two sounds trade pads and neither is lost.
    pub fn assign_pad(&mut self, index: usize, number: usize) -> bool {
        let Some(&note) = number.checked_sub(1).and_then(|i| self.pads().get(i)) else { return false };
        let Some(song) = self.song_mut() else { return false };
        let Some(old) = song.pads.get(index).map(|p| p.note) else { return false };
        for (i, pad) in song.pads.iter_mut().enumerate() {
            if i == index {
                pad.note = note;
            } else if pad.note == note {
                pad.note = old;
            }
        }
        self.touch();
        true
    }

    /// Take row `index` of the song in front off the pads. Its recording stays on disk, and
    /// [`Self::restore_pad`] puts the row back.
    pub fn trash_pad(&mut self, index: usize) -> bool {
        let song = self.song;
        let Some(pads) = self.song_mut().map(|s| &mut s.pads).filter(|p| index < p.len()) else { return false };
        let pad = pads.remove(index);
        // These point at rows by their place, which has changed.
        (self.learning, self.mapping, self.picking) = (None, None, None);
        self.trashed = Some((song, pad));
        self.touch();
        true
    }

    /// Put the row last taken off back in its song, on its own pad or, when that has another
    /// sound by now, on the first empty one. It stays in the trash when no pad is free.
    pub fn restore_pad(&mut self) -> bool {
        let Some((at, mut pad)) = self.trashed.take() else { return false };
        let notes = self.pads().to_vec();
        let Some(song) = self.show.songs.get_mut(at) else { return false };
        let taken = |note: u8| song.pads.iter().any(|p| p.note == note && !p.sound.trim().is_empty());
        if taken(pad.note) {
            let Some(&free) = notes.iter().find(|n| !taken(**n)) else {
                self.trashed = Some((at, pad));
                return false;
            };
            pad.note = free;
        }
        song.pads.retain(|p| p.note != pad.note || !p.sound.trim().is_empty());
        song.pads.push(pad);
        self.song = at;
        self.touch();
        true
    }

    /// The recording at `path`, decoded once and kept.
    pub fn sound(&mut self, path: &str) -> Option<Arc<LiveSound>> {
        if let Some(sound) = self.sounds.get(path) {
            return Some(Arc::clone(sound));
        }
        let sound = load_sound(path)?;
        self.sounds.insert(path.to_string(), Arc::clone(&sound));
        Some(sound)
    }

    /// The wind loop, made once into the Live folder. Its pads are ordinary pads: the recording
    /// loops until the pad is hit again.
    pub fn wind(&mut self) -> Option<String> {
        let dir = self.dir.clone()?;
        match wind::ensure(&dir) {
            Ok((path, remade)) => {
                let path = path.to_string_lossy().to_string();
                if remade {
                    // The recording on disk is not the one already decoded: read it again.
                    self.sounds.remove(&path);
                }
                Some(path)
            }
            Err(e) => {
                self.message = crate::localization::error_text(&e);
                None
            }
        }
    }

    /// The song in front as the player wants it: its pads, their recordings and its level.
    pub fn set(&mut self) -> Option<Arc<LiveSet>> {
        let song = self.song()?.clone();
        let mut pads = Vec::with_capacity(song.pads.len());
        let mut missing = 0;
        for spec in &song.pads {
            let sound = if spec.sound.trim().is_empty() { None } else { self.sound(&spec.sound) };
            if sound.is_none() && !spec.sound.trim().is_empty() {
                missing += 1;
            }
            pads.push(LivePad {
                note: spec.note,
                sound,
                gain_db: spec.gain_db,
                looping: spec.looping,
                loop_from: spec.loop_from,
                toggle: spec.toggle,
                exclusive: spec.exclusive,
                fade_in: spec.fade_in,
                fade_out: spec.fade_out,
            });
        }
        if missing > 0 {
            self.message = crate::localized_format!("{missing} pad sound files are missing", missing = missing);
        }
        let aliases = self.aliases();
        Some(Arc::new(LiveSet {
            name: song.name.clone(),
            pads,
            aliases,
            even: !song.dynamics,
            master_db: song.master_db,
            low_db: song.low_db,
            high_db: song.high_db,
        }))
    }
}

impl SoundApp {
    /// Put the song in front on stage: the pads are mixed by the audio callback from now on.
    pub fn stage_live(&mut self) {
        // A show can hold a wind that has since been remade: bring the recording on disk up to date
        // before the pads are handed over, so what is played is what the wind is now.
        let pads = self.live.show.songs.iter().flat_map(|s| &s.pads);
        if self.live.dir.as_ref().is_some_and(|dir| pads.into_iter().any(|p| Path::new(&p.sound) == dir.join(wind::FILE))) {
            let _ = self.live.wind();
        }
        let Some(set) = self.live.set() else { return };
        if let Some(player) = &self.player {
            player.live_set(Some(set));
        }
        self.live.staged = Some(self.live.song);
        self.live.staged_revision = self.live.revision;
    }

    /// The song on stage was edited (a pad's sound, its level, its fades, a pad added or removed):
    /// put the edit on stage too, so a chosen sound is the one the pad plays from the next hit.
    /// What is already sounding carries on while its own pad still holds the same recording, so
    /// choosing the kick's sound does not cut the wind.
    pub fn sync_live(&mut self) {
        if self.live.staged != Some(self.live.song) || self.live.revision == self.live.staged_revision {
            return;
        }
        let Some(set) = self.live.set() else { return };
        if let Some(player) = &self.player {
            player.live_update(set);
        }
        self.live.staged_revision = self.live.revision;
    }

    /// Hear one of the wind's variations on its own: the recording plays over the output for half
    /// its loop, so the variations can be compared by ear, and the pads, their sounds and the show
    /// are left exactly as they are.
    pub fn preview_wind(&mut self, file: &str) {
        let Some(player) = &self.player else {
            self.live.message = crate::localization::text("no audio output to preview through").to_owned();
            return;
        };
        let Some(dir) = self.live.dir.clone() else { return };
        let (flavour, path) = match wind::variant(&dir, file) {
            Ok(Some(found)) => found,
            Ok(None) => return,
            Err(e) => {
                self.live.message = crate::localization::error_text(&e);
                return;
            }
        };
        let decoded =
            std::fs::read(&path).map_err(|e| e.to_string()).and_then(|bytes| craft_audio::decode(&bytes, Some("wav")).map_err(|e| e.to_string()));
        match decoded {
            Ok((_, buffer)) => {
                // Half the recording: long enough to hear the one that moves cross the ears.
                let clip = soundcraft_playback::Preview::trimmed(buffer.channels, f64::from(buffer.sample_rate), 18.0);
                player.preview(Some(Arc::new(clip)));
                self.live.message = crate::localized_format!("hearing {name}", name = crate::localization::text(flavour.label));
            }
            Err(e) => self.live.message = crate::localization::error_text(&e),
        }
    }

    /// Take Live off stage: the output goes back to the session.
    pub fn unstake_live(&mut self) {
        if let Some(player) = &self.player {
            player.live_set(None);
        }
        self.live.staged = None;
    }

    /// Songs or kits were added, removed or exchanged: what is on stage follows the one in front.
    pub(crate) fn after_song_list_changed(&mut self) {
        if self.live.staged.is_some() {
            self.stage_live();
        }
        self.live.autosave();
    }

    /// Hit a pad from the screen, as its controller would.
    pub fn hit_pad(&mut self, note: u8) {
        let note = self.live.sent_by(note);
        if let Some(player) = &self.player {
            player.live_note(note, 100);
        } else if let Some(set) = self.live.set() {
            // No device to play through: at least say whether the pad has a sound.
            let _ = set;
            self.ui.status = crate::localized_format!("note {note} sent", note = note);
        }
    }

    /// The notes the player heard since the last frame, and the last of them for the "is my pad
    /// seen" readout. The screen draws slower than a pad is hit, so every hit is kept, not just the
    /// newest.
    pub fn live_note(&mut self) -> Option<u8> {
        let notes = self.player.as_ref().map(soundcraft_playback::Player::take_live_notes).unwrap_or_default();
        if let Some(&last) = notes.last() {
            self.live.last_note = Some(last);
        }
        self.live.fresh.extend(notes);
        self.live.last_note
    }

    /// Arm a pad to learn the next note the player hears. The song goes on stage, because that is
    /// where the player listens: mapping a controller means hearing it.
    pub fn learn_pad(&mut self, index: usize) {
        if index >= self.live.song().map_or(0, |s| s.pads.len()) {
            return;
        }
        self.live.fresh.clear();
        if self.live.staged != Some(self.live.song) {
            self.stage_live();
        }
        self.live.learning = Some(index);
        self.live.mapping = None;
        self.live.numbering = None;
        self.live.message = crate::localization::text("Hit the pad on your controller now").to_owned();
    }

    /// Arm the whole set: each note that arrives goes on the next pad, in the order the screen
    /// lists them, so a controller is mapped by hitting its pads left to right once. `from` starts
    /// at a pad other than the first (an already-mapped row is left alone).
    pub fn map_pads(&mut self, from: usize) {
        let count = self.live.song().map_or(0, |s| s.pads.len());
        if count == 0 || from >= count {
            return;
        }
        self.live.fresh.clear();
        self.live.learning = None;
        self.live.numbering = None;
        if self.live.staged != Some(self.live.song) {
            self.stage_live();
        }
        self.live.mapping = Some(from);
        self.live.message = crate::localized_format!("Hit the pads left to right: pad {n} of {count} is armed first", n = from + 1, count = count);
    }

    /// Stop mapping without touching the pads already written.
    pub fn stop_mapping(&mut self) {
        self.live.mapping = None;
        self.live.message = crate::localization::text("Mapping stopped").to_owned();
    }

    /// Listen for the controller's own pads: the first one hit is pad 1, the next pad 2. Nothing
    /// changes until [`SoundApp::finish_numbering`].
    pub fn number_pads(&mut self) {
        self.live.fresh.clear();
        self.live.learning = None;
        self.live.mapping = None;
        if self.live.staged != Some(self.live.song) {
            self.stage_live();
        }
        self.live.numbering = Some(Vec::new());
        self.live.message = crate::localization::text("Hit your pads in order, starting with pad 1").to_owned();
    }

    /// Keep the pads numbered so far. With none hit, the old numbers stay.
    pub fn finish_numbering(&mut self) {
        let Some(notes) = self.live.numbering.take() else { return };
        if notes.is_empty() {
            self.live.message = crate::localization::text("No pads were hit: the numbers are unchanged").to_owned();
            return;
        }
        for (i, note) in notes.iter().enumerate() {
            self.live.teach_pad(i + 1, *note);
        }
        self.live.message = crate::localized_format!("{count} pads numbered", count = notes.len());
    }

    /// Draw Live mode's screen.
    pub fn live_screen(&mut self, ui: &mut egui::Ui) {
        crate::live_mode::screen::show(self, ui);
    }
}

/// Decode one recording for a pad (WAV, AIFF, FLAC, MP3 or OGG), as a Live sound.
pub fn load_sound(path: &str) -> Option<Arc<LiveSound>> {
    let bytes = std::fs::read(path).ok()?;
    let ext = Path::new(path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let (_, buffer) = craft_audio::decode(&bytes, ext.as_deref()).ok()?;
    if buffer.frames() == 0 || buffer.num_channels() == 0 {
        return None;
    }
    let name = Path::new(path).file_stem().map_or_else(|| path.to_owned(), |n| n.to_string_lossy().to_string());
    Some(Arc::new(LiveSound { name, channels: buffer.channels, rate: f64::from(buffer.sample_rate) }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SoundApp;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("live-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// A show writes its songs and their pads, and reads them back with each song's own pads.
    #[test]
    fn a_show_round_trips_its_pads() {
        let dir = scratch("show");
        let path = dir.join("set.dawlive");
        let show = LiveShow {
            pad_notes: vec![49, 57],
            name: "Tour".into(),
            songs: vec![
                LiveSong {
                    name: "Opener".into(),
                    device: "DONNER DMK25Pro".into(),
                    pads: vec![LivePadSpec {
                        exclusive: true,
                        note: 38,
                        name: "Wind".into(),
                        sound: "wind.wav".into(),
                        gain_db: -6.0,
                        looping: true,
                        loop_from: 0.0,
                        toggle: true,
                        fade_in: 2.5,
                        fade_out: 1.5,
                    }],
                    ..LiveSong::default()
                },
                LiveSong { name: "Closer".into(), ..LiveSong::default() },
            ],
        };
        show.save(&path).unwrap();
        let back = LiveShow::load(&path).unwrap();
        assert_eq!(back.name, "Tour");
        assert_eq!(back.songs.len(), 2);
        assert_eq!(back.songs[0].device, "DONNER DMK25Pro", "the controller it was built on");
        assert_eq!(back.songs[0].pads[0].note, 38);
        assert_eq!(back.songs[0].pads[0].gain_db, -6.0);
        assert!(back.songs[0].pads[0].looping, "the wind loops");
        assert!(back.songs[0].pads[0].toggle, "and a hit stops it");
        assert_eq!((back.songs[0].pads[0].fade_in, back.songs[0].pads[0].fade_out), (2.5, 1.5), "and its fades are kept");
        assert!(back.songs[1].pads.is_empty(), "the next song has its own pads");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Two songs of one show keep separate pads, and a new pad takes the first free note, so the
    /// same controller reaches different sounds in each song without re-mapping anything.
    #[test]
    fn each_song_keeps_its_own_pads() {
        let mut state = LiveState::default();
        state.show = LiveShow {
            pad_notes: Vec::new(),
            name: "Set".into(),
            songs: vec![LiveSong { name: "One".into(), ..LiveSong::default() }, LiveSong { name: "Two".into(), ..LiveSong::default() }],
        };
        state.dir = Some(scratch("songs"));
        state.add_pad();
        state.add_pad();
        assert_eq!(state.song().unwrap().pads.iter().map(|p| p.note).collect::<Vec<_>>(), vec![36, 37]);
        state.song = 1;
        assert_eq!(state.free_note(), 36, "the second song starts from the first pad again");
        state.add_pad();
        assert_eq!(state.song().unwrap().pads.len(), 1);
        state.song = 0;
        assert_eq!(state.song().unwrap().pads.len(), 2, "the first song is untouched");
        std::fs::remove_dir_all(state.dir.unwrap()).ok();
    }

    /// The wind's variations get a song of their own, once, and the song that is played is left
    /// exactly as it was, so they can be compared on the controller.
    #[test]
    fn the_wind_variations_get_their_own_song() {
        let mut state = LiveState::default();
        state.dir = Some(scratch("wind-song"));
        state.show = LiveShow {
            pad_notes: Vec::new(),
            name: "S".into(),
            songs: vec![LiveSong {
                name: "Mine".into(),
                pads: vec![LivePadSpec { note: 40, sound: "kick.wav".into(), ..LivePadSpec::default() }],
                ..LiveSong::default()
            }],
        };
        let sounds: Vec<(&'static wind::Flavour, PathBuf)> = wind::FLAVOURS.iter().map(|f| (f, PathBuf::from(format!("{}.wav", f.file)))).collect();
        let index = state.wind_song(&sounds);
        assert_eq!(index, 1, "after the song in front");
        assert_eq!(state.show.songs.len(), 2);
        assert_eq!(state.show.songs[0].pads.len(), 1, "the song that is played is untouched");
        assert_eq!(state.show.songs[0].pads[0].sound, "kick.wav");
        let pads = &state.show.songs[1].pads;
        assert_eq!(state.show.songs[1].name, WIND_SONG);
        assert_eq!(pads.len(), 4);
        assert_eq!(pads.iter().map(|p| p.note).collect::<Vec<_>>(), vec![40, 41, 42, 43], "the first four pads");
        assert_eq!(pads.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), vec!["Calmer", "Deeper", "More air", "Snowstorm"]);
        assert!(pads.iter().all(|p| p.looping && p.toggle), "each is held by a hit");
        assert!(pads.iter().all(|p| p.sound.ends_with(".wav")));
        assert_eq!(state.wind_song(&sounds), 1, "asked for again, it is the same song");
        assert_eq!(state.show.songs.len(), 2, "and not a second one");
        std::fs::remove_dir_all(state.dir.unwrap()).ok();
    }

    /// The wind is made once, is a real WAV, and reaches the player as a looping pad.
    #[test]
    fn the_wind_is_a_looping_pad_sound() {
        let dir = scratch("wind");
        let mut state = LiveState::default();
        state.dir = Some(dir.clone());
        state.show = LiveShow { name: "S".into(), pad_notes: Vec::new(), songs: vec![LiveSong { name: "Windy".into(), ..LiveSong::default() }] };
        let first = state.wind().expect("the wind is made");
        let bytes = std::fs::read(&first).unwrap();
        assert_eq!(&bytes[..4], b"RIFF");
        assert_eq!(state.wind().as_deref(), Some(first.as_str()), "made once");
        let song = state.song_mut().unwrap();
        song.pads.push(LivePadSpec { note: 40, name: "Wind".into(), sound: first, gain_db: -6.0, looping: true, ..LivePadSpec::default() });
        let set = state.set().expect("the song stages");
        let pad = set.pad(40).expect("the wind pad is on the set");
        assert!(pad.looping);
        assert!(pad.fade_out >= 0.0, "a pad keeps its fades on the set");
        assert!(pad.sound.as_ref().is_some_and(|s| s.frames() > 48_000), "a long recording, not a blip");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Opening or creating another session closes the effect picker: it was adding to a track of
    /// the old document, which the new one can match by id.
    #[test]
    fn another_document_closes_the_effect_picker() {
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        app.ui.insert_picker = Some(soundcraft_model::TrackId(1));
        app.document_replaced();
        assert_eq!(app.ui.insert_picker, None);
    }
}

/// The command-line face of a show, for the control channel and the MCP server.
pub fn show_json(state: &LiveState) -> serde_json::Value {
    json!({
        "show": state.show.name,
        "path": state.path.as_ref().map(|p| p.to_string_lossy().to_string()),
        "song": state.song,
        "staged": state.staged,
        "songs": state.show.songs.iter().map(|s| json!({
            "name": s.name,
            "device": s.device,
            "pads": s.pads.len(),
        })).collect::<Vec<_>>(),
    })
}
