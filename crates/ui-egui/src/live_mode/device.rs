//! The controllers a player owns, saved by name: which notes each numbered pad sends, and the kits
//! built for them. They live beside the shows, in the Live folder's `devices.json`, so every show
//! uses the same pads and kits.
//!
//! Songs and kits name a pad by one fixed note, its **id** ([`LiveShow::pad_notes`]). What a pad
//! really sends can differ with the preset chosen on the controller, so a device keeps every note
//! heard from each pad and they all lead to the id. Teaching a pad a note changes no song.

use super::{FIRST_NOTE, LiveSong, LiveState, MAX_NUMBERED};
use crate::localization::text;
use std::path::Path;

/// The devices file's name in the Live folder.
const FILE: &str = "devices.json";

/// One controller.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LiveDevice {
    pub name: String,
    /// The notes each pad sends, pad 1 first; the newest of a pad's notes comes first.
    pub pads: Vec<Vec<u8>>,
    /// The pad ids `kits` were saved with.
    pub ids: Vec<u8>,
    /// The kits built for it. While the device is in use they are in the show instead, marked
    /// [`LiveSong::kit`].
    pub kits: Vec<LiveSong>,
}

/// Every saved controller, and the one in use.
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct LiveDevices {
    pub current: usize,
    pub devices: Vec<LiveDevice>,
}

impl LiveState {
    /// The controller in use.
    pub fn device(&self) -> Option<&LiveDevice> {
        self.devices.devices.get(self.devices.current)
    }

    /// The numbered pads' ids, pad 1 first.
    pub fn pads(&self) -> &[u8] {
        let count = self.device().map_or(usize::MAX, |d| d.pads.len());
        self.show.pad_notes.get(..count).unwrap_or(&self.show.pad_notes)
    }

    /// The pad id a note from the controller stands for: itself when no pad is known to send it.
    pub fn heard_as(&self, note: u8) -> u8 {
        let pad = self.device().and_then(|d| d.pads.iter().position(|notes| notes.contains(&note)));
        pad.and_then(|i| self.show.pad_notes.get(i)).copied().unwrap_or(note)
    }

    /// The note the controller sends for pad `id`.
    pub fn sent_by(&self, id: u8) -> u8 {
        let pad = self.pads().iter().position(|n| *n == id);
        pad.and_then(|i| self.device()?.pads.get(i)?.first()).copied().unwrap_or(id)
    }

    /// Every note whose pad has another id, for the player.
    pub(super) fn aliases(&self) -> Vec<(u8, u8)> {
        (0..=127u8).map(|n| (n, self.heard_as(n))).filter(|(n, id)| n != id).collect()
    }

    /// Remember that pad `number` sends `note`, besides what it is known to send. A note belongs to
    /// one pad, so another pad gives it up.
    pub fn teach_pad(&mut self, number: usize, note: u8) -> bool {
        if !(1..=MAX_NUMBERED).contains(&number) || note > 127 {
            return false;
        }
        if self.device().is_none() {
            self.push_device(text("My pads"));
        }
        let current = self.devices.current;
        let Some(device) = self.devices.devices.get_mut(current) else { return false };
        for notes in &mut device.pads {
            notes.retain(|n| *n != note);
        }
        if device.pads.len() < number {
            device.pads.resize(number, Vec::new());
        }
        if let Some(notes) = device.pads.get_mut(number - 1) {
            notes.insert(0, note);
        }
        self.name_pads();
        self.touch();
        true
    }

    /// Give every pad of the device an id: the note it sends, unless another pad has that one.
    fn name_pads(&mut self) {
        let pads = self.device().map(|d| d.pads.clone()).unwrap_or_default();
        for notes in pads.iter().skip(self.show.pad_notes.len()) {
            let ids = &self.show.pad_notes;
            let free = |n: &u8| !ids.contains(n);
            let spare = || (FIRST_NOTE..=127).chain(0..FIRST_NOTE).find(|n| free(n) && !pads.iter().any(|p| p.contains(n)));
            if let Some(id) = notes.first().copied().filter(free).or_else(spare) {
                self.show.pad_notes.push(id);
            }
        }
    }

    fn push_device(&mut self, name: &str) {
        self.devices.devices.push(LiveDevice { name: name.to_owned(), ..LiveDevice::default() });
        self.devices.current = self.devices.devices.len() - 1;
    }

    /// Add a controller with no pads yet and use it.
    pub fn add_device(&mut self, name: &str) {
        self.put_kits_away();
        self.push_device(name);
        self.touch();
    }

    /// Use another saved controller: the songs stay on the same pad numbers, and its kits come out.
    pub fn use_device(&mut self, index: usize) -> bool {
        if index >= self.devices.devices.len() {
            return false;
        }
        if index != self.devices.current {
            self.put_kits_away();
            self.devices.current = index;
            self.take_kits_out();
            self.touch();
        }
        true
    }

    /// Forget the controller in use. One that has kits is kept, so no kit is lost with it.
    pub fn remove_device(&mut self) -> bool {
        if self.device().is_none() || self.show.songs.iter().any(|s| s.kit) {
            return false;
        }
        self.devices.devices.remove(self.devices.current);
        self.devices.current = 0;
        self.take_kits_out();
        self.touch();
        true
    }

    /// Where the kits begin: they follow the setlist's songs.
    pub fn kits_start(&self) -> usize {
        self.show.songs.iter().position(|s| s.kit).unwrap_or(self.show.songs.len())
    }

    /// Move the kits from the show to their device.
    pub(super) fn put_kits_away(&mut self) {
        let kits = self.show.songs.split_off(self.kits_start());
        let ids = self.show.pad_notes.clone();
        let current = self.devices.current;
        if let Some(device) = self.devices.devices.get_mut(current) {
            device.kits = kits;
            device.ids = ids;
        }
        self.song = self.song.min(self.show.songs.len().saturating_sub(1));
        (self.trashed, self.picking, self.learning, self.mapping) = (None, None, None, None);
    }

    /// Bring the device's kits into the show, on the pads of the same number.
    pub(super) fn take_kits_out(&mut self) {
        self.name_pads();
        let to = self.show.pad_notes.clone();
        let current = self.devices.current;
        let Some(device) = self.devices.devices.get_mut(current) else { return };
        let from = std::mem::take(&mut device.ids);
        for mut kit in std::mem::take(&mut device.kits) {
            for pad in &mut kit.pads {
                if let Some(id) = from.iter().position(|n| *n == pad.note).and_then(|i| to.get(i)) {
                    pad.note = *id;
                }
            }
            kit.kit = true;
            self.show.songs.push(kit);
        }
    }

    /// Read the saved devices. A show numbered before there were any becomes the first one.
    pub(super) fn open_devices(&mut self) {
        let path = self.dir.as_ref().map(|d| d.join(FILE));
        if let Some(path) = path.filter(|p| p.exists()) {
            match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string())) {
                Ok(devices) => self.devices = devices,
                Err(e) => {
                    // Kept aside, so saving does not write over kits that could not be read.
                    let _ = std::fs::rename(&path, path.with_extension("json.unreadable"));
                    self.message = format!("{}: {e}", path.display());
                }
            }
        }
        if self.devices.devices.is_empty() && !self.show.pad_notes.is_empty() {
            self.push_device(text("My pads"));
            if let Some(device) = self.devices.devices.first_mut() {
                device.pads = self.show.pad_notes.iter().map(|n| vec![*n]).collect();
            }
        }
        self.devices.current = self.devices.current.min(self.devices.devices.len().saturating_sub(1));
        self.take_kits_out();
    }

    /// Write the devices and their kits. Written whole beside the old file first, so a crash
    /// cannot leave half a file.
    pub(super) fn save_devices(&self) -> Result<(), String> {
        let Some(dir) = self.dir.as_ref().filter(|_| !self.devices.devices.is_empty()) else { return Ok(()) };
        let mut devices = self.devices.clone();
        if let Some(device) = devices.devices.get_mut(self.devices.current) {
            device.kits = self.show.songs.iter().filter(|s| s.kit).cloned().collect();
            device.ids = self.show.pad_notes.clone();
        }
        let write = |path: &Path| -> std::io::Result<()> {
            std::fs::create_dir_all(dir)?;
            let part = path.with_extension("json.part");
            std::fs::write(&part, serde_json::to_string_pretty(&devices)? + "\n")?;
            std::fs::rename(&part, path)
        };
        let path = dir.join(FILE);
        write(&path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// A kit with nothing on its pads yet, shown at once.
    pub fn add_kit(&mut self) {
        let count = self.show.songs.iter().filter(|s| s.kit).count();
        self.push_kit(LiveSong { name: format!("{} {}", text("Kit"), count + 1), ..LiveSong::default() });
    }

    /// Keep a copy of the song in front as a kit, and show it.
    pub fn save_as_kit(&mut self) -> bool {
        let Some(song) = self.song().cloned() else { return false };
        self.push_kit(song);
        true
    }

    fn push_kit(&mut self, song: LiveSong) {
        // A kit belongs to a device, and is saved with it.
        if self.device().is_none() {
            self.push_device(text("My pads"));
        }
        self.show.songs.push(LiveSong { kit: true, ..song });
        self.song = self.show.songs.len() - 1;
        self.touch();
    }

    /// Put a copy of the kit in front at the end of the setlist, and show it.
    pub fn kit_to_setlist(&mut self) -> bool {
        let Some(kit) = self.song().filter(|s| s.kit).cloned() else { return false };
        let at = self.kits_start();
        self.show.songs.insert(at, LiveSong { kit: false, ..kit });
        self.song = at;
        self.trashed = None;
        self.touch();
        true
    }

    /// Delete the kit in front. A song is never deleted this way.
    pub fn delete_kit(&mut self) -> bool {
        if !self.song().is_some_and(|s| s.kit) {
            return false;
        }
        self.show.songs.remove(self.song);
        self.song = self.song.min(self.show.songs.len().saturating_sub(1));
        (self.trashed, self.picking, self.learning, self.mapping) = (None, None, None, None);
        self.touch();
        true
    }
}
