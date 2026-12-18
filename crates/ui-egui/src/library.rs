//! The sound library: free sample packs downloaded from the internet into one folder that every
//! session shares.
//!
//! The packs the window offers are listed in `library/catalogue.json`, so a pack can be added or a
//! dead link fixed by editing that file. Each sound is a single audio file downloaded next to its
//! pack (`<library>/<pack id>/<file>`); `index.json` in the library folder records what is there,
//! and `CREDITS.txt` names every pack's licence and source. A sound is used by making it an
//! instrument track's Sampler sample (`mix.sampler_load`), which copies it into the session, so the
//! session stays portable while the library stays shared.

use crate::SoundApp;
use egui::RichText;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, channel};

/// The packs shipped with the app.
const CATALOGUE: &str = include_str!("../library/catalogue.json");

/// The packs the Sounds window offers, as `library/catalogue.json` writes them.
#[derive(Debug, Clone, Default, Deserialize)]
pub struct Catalogue {
    pub packs: Vec<CataloguePack>,
}

/// One pack: where its files are, what licence they are under, and the sounds in it.
#[derive(Debug, Clone, Deserialize)]
pub struct CataloguePack {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub homepage: String,
    #[serde(default)]
    pub credits: String,
    /// The URL every `file` is relative to.
    pub base: String,
    pub sounds: Vec<CatalogueSound>,
}

/// One file in a pack.
#[derive(Debug, Clone, Deserialize)]
pub struct CatalogueSound {
    pub name: String,
    /// The path of the file under its pack's `base`.
    pub file: String,
    #[serde(default)]
    pub category: String,
    /// The MIDI note the recording plays (60 unless the catalogue says otherwise).
    #[serde(default)]
    pub root: Option<u8>,
    /// Drums are one-shots: a hit plays through however long the key is held.
    #[serde(default)]
    pub one_shot: bool,
    /// Which of the Sample Kit's pads this drum fills (0 is the kick), when it is a drum at all.
    #[serde(default)]
    pub pad: Option<usize>,
}

/// A pack that is in the library folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledPack {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub licence: String,
    #[serde(default)]
    pub homepage: String,
    /// The folder the pack was indexed from when it is the user's own, rather than a download.
    /// Such a pack is only forgotten when removed: its files are never deleted.
    #[serde(default)]
    pub folder: Option<String>,
    pub sounds: Vec<InstalledSound>,
}

/// A sound file in the library folder.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledSound {
    pub name: String,
    pub path: String,
    #[serde(default)]
    pub category: String,
    #[serde(default = "middle_c")]
    pub root: u8,
    #[serde(default)]
    pub one_shot: bool,
    /// The Sample Kit pad this drum fills, for a kit built from the pack.
    #[serde(default)]
    pub pad: Option<usize>,
}

fn middle_c() -> u8 {
    60
}

/// What the library folder's `index.json` holds.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Index {
    pub packs: Vec<InstalledPack>,
    /// Folders of the user's own sounds that are indexed into `packs`.
    #[serde(default)]
    pub folders: Vec<String>,
}

/// A download worker's report.
enum Message {
    Progress(usize, usize),
    Done(Box<InstalledPack>),
    Failed(String),
}

/// What a click in the Sounds window asks for, applied once the window has closed its frame (the
/// window borrows the library while it draws, and these change it or the session).
enum Action {
    Download(String),
    Remove(String),
    AddFolder,
    Rescan(String),
    NewTrack(InstalledSound),
    NewKit(InstalledPack),
    Preview(InstalledSound),
}

/// The shared sound library and its window.
#[derive(Debug)]
pub struct Library {
    /// The one folder every session reads from, once the app has told it where the app's files go.
    root: Option<PathBuf>,
    pub catalogue: Catalogue,
    pub installed: Vec<InstalledPack>,
    /// Folders of the user's own sounds, indexed as packs named after them.
    pub folders: Vec<String>,
    /// Whether the Sounds window is open.
    pub open: bool,
    /// The last thing that happened, shown at the bottom of the window.
    pub message: String,
    /// The pack being downloaded and its progress, if one is.
    downloading: Option<(String, usize, usize)>,
    worker: Option<Receiver<Message>>,
    /// The filter typed in the Sounds window.
    pub search: String,
}

impl Default for Library {
    fn default() -> Self {
        Self::new()
    }
}

impl Library {
    pub fn new() -> Self {
        // A missing or edited catalogue leaves the window empty rather than taking the app down.
        let catalogue = serde_json::from_str(CATALOGUE).inspect_err(|e| log::warn!("library catalogue: {e}")).unwrap_or_default();
        Self {
            root: None,
            catalogue,
            installed: Vec::new(),
            folders: Vec::new(),
            open: false,
            message: String::new(),
            downloading: None,
            worker: None,
            search: String::new(),
        }
    }

    /// Point the library at the app's folder (`…/Sound Library`) and read what is already in it.
    pub fn set_root(&mut self, root: Option<PathBuf>) {
        self.root = root;
        let index = self.read_index();
        self.installed = index.packs;
        self.folders = index.folders;
        // Built-in sounds are written on first start, so the Browser always has sounds ready.
        let builtin = self.root.as_ref().and_then(|root| crate::builtin_sounds::ensure(root));
        let mut changed = false;
        if let Some(pack) = builtin {
            let same = self
                .installed
                .iter()
                .any(|p| p.id == pack.id && p.sounds.len() == pack.sounds.len() && !p.sounds.is_empty() && p.sounds[0].path == pack.sounds[0].path);
            if !same {
                self.installed.retain(|p| p.id != pack.id);
                self.installed.push(pack);
                changed = true;
            }
        }
        // A pack downloaded before packs had pads gets them back, so it still makes a kit.
        if self.take_pads_from_the_catalogue() || changed {
            self.write_index();
        }
    }

    /// Fill in the pads of an index written by an older build, where they were not recorded yet.
    fn take_pads_from_the_catalogue(&mut self) -> bool {
        let mut changed = false;
        for pack in &mut self.installed {
            let Some(catalogue) = self.catalogue.packs.iter().find(|p| p.id == pack.id) else { continue };
            for sound in &mut pack.sounds {
                if sound.pad.is_none()
                    && let Some(pad) = catalogue.sounds.iter().find(|s| s.name == sound.name).and_then(|s| s.pad)
                {
                    sound.pad = Some(pad);
                    changed = true;
                }
            }
        }
        changed
    }

    pub fn root(&self) -> Option<&Path> {
        self.root.as_deref()
    }

    /// Whether the pack is in the library folder.
    pub fn is_installed(&self, id: &str) -> bool {
        self.installed.iter().any(|p| p.id == id)
    }

    /// The pack being downloaded, if one is: its id, how many files are in, and how many in all.
    fn progress_of(&self, id: &str) -> Option<(usize, usize)> {
        self.downloading.as_ref().filter(|(p, ..)| p == id).map(|(_, done, total)| (*done, *total))
    }

    fn read_index(&self) -> Index {
        self.root
            .as_ref()
            .and_then(|r| std::fs::read_to_string(r.join("index.json")).ok())
            .and_then(|text| serde_json::from_str(&text).inspect_err(|e| log::warn!("library index: {e}")).ok())
            .unwrap_or_default()
    }

    fn write_index(&self) {
        let Some(root) = &self.root else { return };
        let index = Index { packs: self.installed.clone(), folders: self.folders.clone() };
        if let Err(e) = std::fs::create_dir_all(root)
            .and_then(|()| std::fs::write(root.join("index.json"), serde_json::to_string_pretty(&index).unwrap_or_default()))
        {
            log::warn!("library index: {e}");
        }
        let mut credits = String::from("SoundCraft sound library — sources and licences\n\n");
        for pack in &self.installed {
            credits.push_str(&format!("{} — {}\n  {}\n", pack.name, pack.licence, pack.homepage));
        }
        let _ = std::fs::write(root.join("CREDITS.txt"), credits);
    }

    /// Take in a pack whose files are already in the folder (the download worker and the tests).
    fn add_pack(&mut self, pack: InstalledPack) {
        self.installed.retain(|p| p.id != pack.id);
        self.installed.push(pack);
        self.write_index();
    }

    /// Remove a pack's folder and its place in the index.
    pub fn remove(&mut self, id: &str) {
        let own_folder = self.installed.iter().find(|p| p.id == id).and_then(|p| p.folder.clone());
        if let Some(folder) = own_folder {
            // The user's own folder is only forgotten: the files are theirs and stay where they are.
            self.folders.retain(|f| f != &folder);
        } else if let Some(root) = &self.root
            && let Err(e) = std::fs::remove_dir_all(root.join(id))
        {
            self.message = format!("{}: {e}", crate::localization::text("could not remove the pack"));
        }
        self.installed.retain(|p| p.id != id);
        self.write_index();
    }

    /// Index a folder of the user's own sounds as a pack named after it. The files are read where
    /// they are, never copied or moved, so a big sample collection costs one scan.
    pub fn add_folder(&mut self, path: &Path) -> usize {
        let folder = path.display().to_string();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).filter(|n| !n.trim().is_empty()).unwrap_or_else(|| folder.clone());
        let id = format!("folder-{hash:016x}", hash = path_hash(path));
        let sounds: Vec<InstalledSound> = scan_folder(path)
            .into_iter()
            .map(|(name, file, category)| InstalledSound { name, path: file.display().to_string(), category, root: 60, one_shot: false, pad: None })
            .collect();
        let found = sounds.len();
        self.folders.retain(|f| f != &folder);
        self.folders.push(folder.clone());
        self.installed.retain(|p| p.id != id);
        self.installed.push(InstalledPack {
            id,
            name: name.clone(),
            licence: crate::localization::text("Your own files").to_owned(),
            homepage: String::new(),
            folder: Some(folder),
            sounds,
        });
        self.write_index();
        self.message = crate::localized_format!("{name}: {count} sounds in your library", name = name, count = found);
        found
    }

    /// Download a pack's files into the library, on a worker thread so the window keeps drawing.
    pub fn download(&mut self, pack: &CataloguePack) {
        let Some(root) = self.root.clone() else {
            self.message = crate::localization::text("there is nowhere to put the library: the app has no folder of its own").to_string();
            return;
        };
        if self.downloading.is_some() {
            return;
        }
        let (tx, rx) = channel();
        self.worker = Some(rx);
        self.downloading = Some((pack.id.clone(), 0, pack.sounds.len()));
        self.message.clear();
        let pack = pack.clone();
        let dir = root.join(&pack.id);
        std::thread::spawn(move || {
            if let Err(e) = std::fs::create_dir_all(&dir) {
                let _ = tx.send(Message::Failed(e.to_string()));
                return;
            }
            let mut sounds = Vec::new();
            for (i, sound) in pack.sounds.iter().enumerate() {
                let _ = tx.send(Message::Progress(i, pack.sounds.len()));
                let url = format!("{}{}", pack.base, encode_path(&sound.file));
                let bytes = match fetch(&url) {
                    Ok(b) => b,
                    Err(e) => {
                        let _ = tx.send(Message::Failed(format!("{}: {e}", sound.name)));
                        return;
                    }
                };
                let name = Path::new(&sound.file).file_name().map_or_else(|| format!("{i}.wav"), |n| n.to_string_lossy().into_owned());
                let path = dir.join(name);
                if let Err(e) = std::fs::write(&path, bytes) {
                    let _ = tx.send(Message::Failed(format!("{}: {e}", sound.name)));
                    return;
                }
                sounds.push(InstalledSound {
                    name: sound.name.clone(),
                    path: path.display().to_string(),
                    category: sound.category.clone(),
                    root: sound.root.unwrap_or(60),
                    one_shot: sound.one_shot,
                    pad: sound.pad,
                });
            }
            let installed = InstalledPack { id: pack.id, name: pack.name, licence: pack.licence, homepage: pack.homepage, folder: None, sounds };
            let _ = tx.send(Message::Progress(installed.sounds.len(), installed.sounds.len()));
            let _ = tx.send(Message::Done(Box::new(installed)));
        });
    }

    /// Collect what the worker has reported since the last frame.
    pub fn poll(&mut self) {
        let Some(rx) = self.worker.take() else { return };
        let mut done = false;
        while let Ok(message) = rx.try_recv() {
            match message {
                Message::Progress(at, total) => {
                    if let Some((_, d, t)) = &mut self.downloading {
                        (*d, *t) = (at, total);
                    }
                }
                Message::Done(pack) => {
                    self.message = crate::localized_format!("{name} is in your library", name = pack.name);
                    self.add_pack(*pack);
                    done = true;
                }
                Message::Failed(e) => {
                    self.message = e;
                    done = true;
                }
            }
        }
        if done {
            self.downloading = None;
        } else {
            self.worker = Some(rx);
        }
    }
}

/// Percent-encode a path for a URL, keeping its slashes: catalogue paths hold spaces and commas.
fn encode_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for byte in path.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'/' => out.push(byte as char),
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// Most files one folder scan indexes, so a whole drive picked by mistake cannot stall a frame.
const SCAN_LIMIT: usize = 4000;
/// Deepest sub-folder a scan walks.
const SCAN_DEPTH: usize = 6;

/// A stable id for a folder, so indexing it again replaces its pack instead of adding another.
fn path_hash(path: &Path) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    h.finish()
}

/// Every audio file under `root`, as (name, path, the folder it sits in).
fn scan_folder(root: &Path) -> Vec<(String, PathBuf, String)> {
    fn walk(dir: &Path, depth: usize, label: &str, out: &mut Vec<(String, PathBuf, String)>) {
        if depth > SCAN_DEPTH || out.len() >= SCAN_LIMIT {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(std::fs::DirEntry::file_name);
        for entry in entries {
            if out.len() >= SCAN_LIMIT {
                return;
            }
            let path = entry.path();
            let Ok(kind) = entry.file_type() else { continue };
            if kind.is_dir() {
                let next = entry.file_name().to_string_lossy().into_owned();
                walk(&path, depth + 1, &next, out);
            } else if kind.is_file() {
                let ext = path.extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
                if ext.is_some_and(|ext| craft_audio::DECODE_EXTENSIONS.contains(&ext.as_str())) {
                    let name = path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    out.push((name, path, label.to_owned()));
                }
            }
        }
    }
    let mut out = Vec::new();
    walk(root, 0, "", &mut out);
    out
}

/// Fetch one file, refusing anything that is not a WAV.
#[cfg(not(target_arch = "wasm32"))]
fn fetch(url: &str) -> Result<Vec<u8>, String> {
    let bytes =
        ureq::get(url).header("User-Agent", "SoundCraft").call().map_err(|e| e.to_string())?.body_mut().read_to_vec().map_err(|e| e.to_string())?;
    if bytes.len() < 12 || !bytes.starts_with(b"RIFF") {
        return Err("not a WAV file".into());
    }
    Ok(bytes)
}

#[cfg(target_arch = "wasm32")]
fn fetch(_url: &str) -> Result<Vec<u8>, String> {
    Err("downloads need the desktop app".into())
}

/// Make a new instrument track that plays `sound`, named after it, with a bar to program so the
/// editor opens on a clip. The sample is copied into the session, so the session keeps working if
/// the library folder goes away.
pub fn new_track(app: &mut SoundApp, sound: &InstalledSound) {
    let params = if sound.one_shot {
        // A drum is one hit: it plays through, unpitched by the key.
        serde_json::json!({"root_note": sound.root, "key_track": 0, "play_mode": 1, "loop_mode": 0, "attack": 0.2, "release": 90})
    } else {
        serde_json::json!({"root_note": sound.root, "key_track": 1, "loop_mode": 0, "release": 250})
    };
    let created = app.run("track.new", serde_json::json!({"kind": "instrument", "format": "stereo", "name": sound.name}));
    if let Err(e) = created {
        app.ui.status = e;
        return;
    }
    match app.run("mix.sampler_load", serde_json::json!({"path": sound.path, "params": params, "clip": true})) {
        Ok(v) => {
            app.ui.status =
                crate::localized_format!("{name}: new track playing {sound}", name = sound.name, sound = v["name"].as_str().unwrap_or_default())
        }
        Err(e) => app.ui.status = e,
    }
}

/// Make a new drum track that plays a whole pack as one Sample Kit, so its drums open in the step
/// grid: each drum fills the pad the catalogue gives it, and pads the pack leaves empty stay
/// silent.
pub fn new_kit(app: &mut SoundApp, pack: &InstalledPack) {
    const PADS: usize = 12;
    let mut files = vec![String::new(); PADS];
    for sound in &pack.sounds {
        if let Some(pad) = sound.pad.filter(|p| *p < PADS) {
            files[pad] = sound.path.clone();
        }
    }
    if files.iter().all(String::is_empty) {
        app.ui.status = crate::localization::text("this pack has no drum pads to build a kit from").to_string();
        return;
    }
    if let Err(e) = app.run("track.new", serde_json::json!({"kind": "instrument", "format": "stereo", "name": pack.name})) {
        app.ui.status = e;
        return;
    }
    match app.run("mix.kit_load", serde_json::json!({"files": files, "name": pack.name})) {
        Ok(v) => {
            let pads = v["pads"].as_array().map_or(0, |p| p.len());
            app.ui.status =
                crate::localized_format!("{name}: a new drum track with {count} pads, open in the step grid", name = pack.name, count = pads)
        }
        Err(e) => app.ui.status = e,
    }
}

/// Hear a library sound without making a track: the file plays over the output on its own, and
/// the session is not touched.
pub fn preview(app: &mut SoundApp, sound: &InstalledSound) {
    let Some(player) = &app.player else {
        app.ui.status = crate::localization::text("no audio output to preview through").to_string();
        return;
    };
    let ext = Path::new(&sound.path).extension().and_then(|e| e.to_str()).map(str::to_ascii_lowercase);
    let decoded = std::fs::read(&sound.path)
        .map_err(|e| e.to_string())
        .and_then(|bytes| craft_audio::decode(&bytes, ext.as_deref()).map_err(|e| e.to_string()));
    match decoded {
        Ok((_, buf)) => {
            // Eight seconds is enough to judge a sound, and a sustain cannot take over the output.
            let clip = soundcraft_playback::Preview::trimmed(buf.channels, f64::from(buf.sample_rate), 8.0);
            player.preview(Some(std::sync::Arc::new(clip)));
            app.ui.status = crate::localized_format!("previewing {name}", name = sound.name);
        }
        Err(e) => app.ui.status = e,
    }
}

/// Draw the Sounds window when it is open.
pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    app.library.poll();
    if !app.library.open {
        return;
    }
    let mut open = true;
    let mut action = None;
    let mut search = std::mem::take(&mut app.library.search);
    let library = &app.library;
    let mut window = egui::Window::new(crate::localization::text("Sounds")).resizable(true).default_width(560.0);
    window = window.open(&mut open);
    window.show(ctx, |ui| {
        ui.label(
            RichText::new(crate::localization::text("Free packs from the internet, downloaded once into one folder that every session shares."))
                .color(ui.visuals().weak_text_color()),
        );
        ui.horizontal(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut search)
                    .id(egui::Id::unique("sound_search"))
                    .hint_text(crate::localization::text("Filter sounds"))
                    .desired_width(260.0),
            );
            if !search.is_empty() && ui.small_button(crate::localization::text("Clear")).clicked() {
                search.clear();
            }
        });
        let needle = search.trim().to_lowercase();
        if let Some(root) = library.root() {
            ui.label(RichText::new(root.display().to_string()).small().color(ui.visuals().weak_text_color()));
        } else {
            ui.label(crate::localization::text("The library folder is not ready yet."));
        }
        ui.separator();
        for pack in &library.catalogue.packs {
            ui.horizontal(|ui| {
                ui.label(RichText::new(&pack.name).strong());
                if !pack.licence.is_empty() {
                    ui.label(RichText::new(&pack.licence).small().color(ui.visuals().weak_text_color()));
                }
            });
            if !pack.summary.is_empty() {
                ui.label(RichText::new(&pack.summary).small().color(ui.visuals().weak_text_color()));
            }
            ui.horizontal(|ui| {
                if library.is_installed(&pack.id) {
                    if let Some(p) = library.installed.iter().find(|p| p.id == pack.id) {
                        ui.label(crate::localized_format!("{count} sounds in your library", count = p.sounds.len()));
                    }
                    if ui.button(crate::localization::text("Remove")).clicked() {
                        action = Some(Action::Remove(pack.id.clone()));
                    }
                } else if let Some((done, total)) = library.progress_of(&pack.id) {
                    ui.label(crate::localized_format!("downloading {sound} of {total}", sound = done, total = total));
                } else if ui.button(crate::localization::text("Download")).clicked() {
                    action = Some(Action::Download(pack.id.clone()));
                }
            });
            ui.add_space(4.0);
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.label(RichText::new(crate::localization::text("Your folders")).strong());
            if ui
                .button(crate::localization::text("Add a folder…"))
                .on_hover_text(crate::localization::text("Index a folder of your own sounds; the files stay where they are"))
                .clicked()
            {
                action = Some(Action::AddFolder);
            }
        });
        for folder in &library.folders {
            ui.horizontal(|ui| {
                ui.label(RichText::new(folder).small().color(ui.visuals().weak_text_color()));
                if ui.button(crate::localization::text("Scan again")).clicked() {
                    action = Some(Action::Rescan(folder.clone()));
                }
            });
        }
        ui.separator();
        ui.label(RichText::new(crate::localization::text("In your library")).strong());
        if library.installed.is_empty() {
            ui.label(crate::localization::text("Nothing downloaded yet."));
        }
        for pack in &library.installed {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(&pack.name).strong());
                if pack.sounds.iter().any(|s| s.pad.is_some())
                    && ui
                        .button(crate::localization::text("New drum kit"))
                        .on_hover_text(crate::localization::text("A drum track of the whole pack, open in the step grid"))
                        .clicked()
                {
                    action = Some(Action::NewKit(pack.clone()));
                }
                if pack.id == crate::builtin_sounds::PACK_ID {
                    ui.label(RichText::new(crate::localization::text("Built in")).small().color(ui.visuals().weak_text_color()));
                } else if ui
                    .button(crate::localization::text("Remove"))
                    .on_hover_text(match &pack.folder {
                        Some(_) => crate::localization::text("Forget this folder; your files are not deleted"),
                        None => crate::localization::text("Delete the downloaded pack from the library folder"),
                    })
                    .clicked()
                {
                    action = Some(Action::Remove(pack.id.clone()));
                }
            });
            for sound in &pack.sounds {
                if !needle.is_empty() && !sound.name.to_lowercase().contains(&needle) && !sound.category.to_lowercase().contains(&needle) {
                    continue;
                }
                ui.horizontal(|ui| {
                    ui.label(&sound.name);
                    if !sound.category.is_empty() {
                        ui.label(RichText::new(&sound.category).small().color(ui.visuals().weak_text_color()));
                    }
                    if ui.button(crate::localization::text("Preview")).clicked() {
                        action = Some(Action::Preview(sound.clone()));
                    }
                    if ui.button(crate::localization::text("New track")).clicked() {
                        action = Some(Action::NewTrack(sound.clone()));
                    }
                });
            }
        }
        if !library.message.is_empty() {
            ui.separator();
            ui.label(&library.message);
        }
    });
    if !open {
        app.library.open = false;
        search.clear();
    }
    app.library.search = search;
    match action {
        Some(Action::Download(id)) => {
            if let Some(pack) = app.library.catalogue.packs.iter().find(|p| p.id == id).cloned() {
                app.library.download(&pack);
            }
        }
        Some(Action::Remove(id)) => app.library.remove(&id),
        Some(Action::AddFolder) => {
            let start = app.library.root().map(Path::to_path_buf).unwrap_or_default();
            let picked = app.services.pick_folder.as_ref().and_then(|pick| pick(&start));
            match picked {
                Some(dir) => {
                    let found = app.library.add_folder(&dir);
                    if found == 0 {
                        app.library.message = crate::localization::text("no audio files in that folder").to_owned();
                    }
                }
                None => {
                    app.library.message =
                        crate::localization::text("there is nowhere to look for folders: the app has no folder of its own").to_owned()
                }
            }
        }
        Some(Action::Rescan(path)) => {
            app.library.add_folder(Path::new(&path));
        }
        Some(Action::NewTrack(sound)) => new_track(app, &sound),
        Some(Action::NewKit(pack)) => new_kit(app, &pack),
        Some(Action::Preview(sound)) => preview(app, &sound),
        None => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use soundcraft_engine::Engine;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("sc-library-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// Every pack the window offers is complete enough to download from.
    #[test]
    fn the_catalogue_parses_and_its_urls_are_absolute() {
        let library = Library::new();
        assert!(!library.catalogue.packs.is_empty(), "the shipped catalogue must list packs");
        for pack in &library.catalogue.packs {
            assert!(pack.base.starts_with("https://"), "{}: base {}", pack.id, pack.base);
            assert!(!pack.sounds.is_empty(), "{} has no sounds", pack.id);
            assert!(!pack.licence.is_empty(), "{} has no licence", pack.id);
            for sound in &pack.sounds {
                assert!(!sound.name.is_empty() && sound.file.ends_with(".wav"), "{}: {:?}", pack.id, sound.name);
            }
            // A drum pack's pads are the kit's twelve, each drum on one of them.
            let mut pads: Vec<usize> = pack.sounds.iter().filter_map(|s| s.pad).collect();
            assert!(pads.iter().all(|p| *p < 12), "{}: a pad past the kit's", pack.id);
            pads.sort_unstable();
            pads.dedup();
            assert_eq!(pads.len(), pack.sounds.iter().filter(|s| s.pad.is_some()).count(), "{}: two drums on one pad", pack.id);
        }
    }

    /// The first sound of the first pack really comes down as a WAV. Ignored with the other tests:
    /// it needs the internet, and no other check does.
    #[test]
    #[ignore = "downloads from the internet"]
    fn the_catalogue_downloads_a_sound() {
        let pack = Library::new().catalogue.packs.first().cloned().expect("a pack ships");
        let url = format!("{}{}", pack.base, encode_path(&pack.sounds[0].file));
        let bytes = fetch(&url).expect("the first sound downloads");
        assert!(bytes.starts_with(b"RIFF") && bytes.len() > 4096, "{} bytes", bytes.len());
    }

    /// Spaces and commas become URL escapes; the slashes that build the path stay.
    #[test]
    fn a_catalogue_path_is_url_encoded_but_keeps_its_slashes() {
        assert_eq!(encode_path("A B/C,D.E"), "A%20B/C%2CD.E");
        assert_eq!(encode_path("plain/file.wav"), "plain/file.wav");
    }

    /// The index survives a round trip, and a folder with none reads as an empty library.
    #[test]
    fn the_index_round_trips_through_the_folder() {
        let dir = scratch("index");
        let mut library = Library::new();
        library.set_root(Some(dir.clone()));
        // Only the built-in pack is there before anything is downloaded or indexed.
        assert!(library.installed.iter().all(|p| p.id == crate::builtin_sounds::PACK_ID));
        library.add_pack(InstalledPack {
            id: "p".into(),
            name: "Pack".into(),
            licence: "CC0".into(),
            homepage: "https://example.invalid".into(),
            folder: None,
            sounds: vec![InstalledSound {
                name: "Kick".into(),
                path: "k.wav".into(),
                category: "Drums".into(),
                root: 36,
                one_shot: true,
                pad: Some(0),
            }],
        });
        let mut again = Library::new();
        again.set_root(Some(dir.clone()));
        let pack = again.installed.iter().find(|p| p.id == "p").expect("the saved pack is restored");
        assert_eq!(pack.sounds[0].name, "Kick");
        assert!(pack.sounds[0].one_shot);
        let credits = std::fs::read_to_string(dir.join("CREDITS.txt")).unwrap();
        assert!(credits.contains("Pack — CC0"), "{credits}");
        again.remove("p");
        assert!(again.installed.iter().all(|p| p.id != "p"));
        assert!(!dir.join("p").exists());
    }

    /// Writes a 0.1 s 16-bit WAV of `freq` Hz, for tests of the library's keys.
    fn tone_wav(path: &Path, freq: f32) {
        let n = 4_800;
        let mut wav = Vec::new();
        wav.extend_from_slice(b"RIFF");
        wav.extend_from_slice(&(36u32 + n as u32 * 2).to_le_bytes());
        wav.extend_from_slice(b"WAVEfmt ");
        wav.extend_from_slice(&16u32.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&1u16.to_le_bytes());
        wav.extend_from_slice(&48_000u32.to_le_bytes());
        wav.extend_from_slice(&96_000u32.to_le_bytes());
        wav.extend_from_slice(&2u16.to_le_bytes());
        wav.extend_from_slice(&16u16.to_le_bytes());
        wav.extend_from_slice(b"data");
        wav.extend_from_slice(&(n as u32 * 2).to_le_bytes());
        for i in 0..n {
            let x = (std::f32::consts::TAU * freq * i as f32 / 48_000.0).sin() * 0.5;
            wav.extend_from_slice(&((x * 32_767.0) as i16).to_le_bytes());
        }
        std::fs::write(path, &wav).unwrap();
    }

    /// A downloaded sound becomes an instrument track of its own, playing the file, with a clip.
    #[test]
    fn a_sound_makes_a_named_instrument_track() {
        let dir = scratch("track");
        let path = dir.join("kick.wav");
        tone_wav(&path, 110.0);

        let mut app = SoundApp::new(Engine::default(), None, crate::Services::default());
        let sound = InstalledSound {
            name: "Kick 1".into(),
            path: path.display().to_string(),
            category: "Drums".into(),
            root: 36,
            one_shot: true,
            pad: Some(0),
        };
        new_track(&mut app, &sound);
        let track = app.engine.session().tracks.last().expect("a track was made");
        assert_eq!(track.name, "Kick 1");
        let ins = track.instrument.as_ref().expect("the track plays its sound");
        assert_eq!(ins.plugin, "sampler", "status: {}", app.ui.status);
        assert!(ins.sample.is_some(), "the sample is in the session");
        assert_eq!(ins.params.get("play_mode"), Some(&1.0), "a drum plays as a one shot");
        assert_eq!(ins.params.get("root_note"), Some(&36.0));
        // The sound comes with a bar to program, so the editor is not blank on a new track.
        let clip = track.clips().iter().find(|c| matches!(c.content, soundcraft_model::ClipContent::Midi { .. }));
        let clip = clip.expect("the sound brings a clip with it");
        assert_eq!(crate::panels::midi_editor::target_clip(&app), Some(clip.id), "the editor targets the sound's clip");
    }

    /// A pack downloaded before the catalogue named its pads still makes a kit.
    #[test]
    fn an_older_index_gets_its_pads_back_from_the_catalogue() {
        let dir = scratch("old-index");
        let older = serde_json::json!({"packs": [{
            "id": "stargate-drums",
            "name": "Stargate Drums",
            "licence": "CC0",
            "homepage": "https://example.invalid",
            "sounds": [
                {"name": "Kick — Polmuz 20 Clean", "path": "kick.wav", "category": "Drums", "root": 36, "one_shot": true},
                {"name": "Snare — 12x5", "path": "snare.wav", "category": "Drums", "root": 36, "one_shot": true},
            ],
        }]});
        std::fs::write(dir.join("index.json"), older.to_string()).unwrap();
        let mut library = Library::new();
        library.set_root(Some(dir.clone()));
        let pads: Vec<Option<usize>> = library.installed[0].sounds.iter().map(|s| s.pad).collect();
        assert_eq!(pads, vec![Some(0), Some(1)], "the catalogue's pads come back");
        let saved = std::fs::read_to_string(dir.join("index.json")).unwrap();
        assert!(saved.contains("\"pad\": 0"), "and stay written down: {saved}");
    }

    /// A folder of the user's own sounds is indexed where it is, and forgetting it never deletes
    /// the user's files.
    #[test]
    fn a_folder_is_indexed_in_place_and_forgotten_without_deleting_it() {
        let dir = scratch("own-folder");
        let drums = dir.join("Drums");
        std::fs::create_dir_all(&drums).unwrap();
        tone_wav(&drums.join("kick.wav"), 60.0);
        tone_wav(&dir.join("snare.wav"), 200.0);
        std::fs::write(dir.join("notes.txt"), "not audio").unwrap();
        let mut library = Library::new();
        library.set_root(Some(scratch("own-root")));
        assert_eq!(library.add_folder(&dir), 2, "only audio files are indexed");
        let pack = library.installed.last().expect("the folder is a pack").clone();
        assert_eq!(pack.sounds.len(), 2);
        assert!(pack.sounds.iter().any(|s| s.category == "Drums"), "a sub-folder names the category");
        assert_eq!(library.folders.len(), 1);
        library.remove(&pack.id);
        assert!(drums.join("kick.wav").exists() && dir.join("snare.wav").exists(), "the user's files were deleted");
        assert!(library.installed.iter().all(|p| p.id == crate::builtin_sounds::PACK_ID));
        assert!(library.folders.is_empty());
    }

    /// A drum pack's key makes one step-grid track whose pads are the pack's drums, in pad order.
    #[test]
    fn a_drum_pack_becomes_a_step_grid_kit() {
        let dir = scratch("kit");
        let (kick, snare) = (dir.join("kick.wav"), dir.join("snare.wav"));
        tone_wav(&kick, 110.0);
        tone_wav(&snare, 880.0);
        let sound = |name: &str, path: &Path, pad: usize| InstalledSound {
            name: name.into(),
            path: path.display().to_string(),
            category: "Drums".into(),
            root: 36,
            one_shot: true,
            pad: Some(pad),
        };
        let pack = InstalledPack {
            id: "drums".into(),
            name: "Drum Pack".into(),
            licence: "CC0".into(),
            homepage: String::new(),
            folder: None,
            sounds: vec![sound("Kick", &kick, 0), sound("Snare", &snare, 1)],
        };
        let mut app = SoundApp::new(Engine::default(), None, crate::Services::default());
        new_kit(&mut app, &pack);
        let track = app.engine.session().tracks.last().expect("a track was made");
        assert_eq!(track.name, "Drum Pack");
        let ins = track.instrument.as_ref().expect("the kit plays");
        assert_eq!(ins.plugin, "sample_kit", "status: {}", app.ui.status);
        assert!(ins.sample.is_some());
        assert_eq!(ins.params.get("Kick Start"), Some(&0.0));
        let snare_at = ins.params["Snare Start"];
        assert!((snare_at - 50.0).abs() < 0.5, "the snare is the second half: {snare_at}");
        // The track is a kit, so the MIDI editor opens it on the step grid — and it has a clip, so
        // the grid draws instead of the blank "add a clip" state.
        assert!(crate::daw::plays_kit(&app, track.id), "the grid opens on a sampled kit");
        let on_track = track.clips().iter().find(|c| matches!(c.content, soundcraft_model::ClipContent::Midi { .. }));
        let clip = on_track.expect("the kit brings a clip with it");
        assert_eq!(crate::panels::midi_editor::target_clip(&app), Some(clip.id), "the editor targets the kit's clip");
    }
}
