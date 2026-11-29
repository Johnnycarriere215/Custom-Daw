//! Live mode's screen: the setlist on the left, the song's pads on the right.
//!
//! It is laid out like Home rather than like the studio — the same icon rail, rounded cards on a
//! quiet desk, one place to read and one place to act — because it is played from a stage and not
//! read like a session. Every control here does something real: a pad is a note, its sound is a
//! recording on disk, and the song goes to the audio callback the moment it is selected.

use super::{EXTENSION, LivePadSpec, LiveState};
use crate::SoundApp;
use crate::localization::text;
use crate::theme::{Tokens, bold, regular};
use egui::{Align, Color32, Layout, RichText, Stroke, Ui, vec2};

/// What a click in the screen asks for, applied once the borrows it needs have ended.
enum Act {
    Select(usize),
    AddSong,
    Save,
    OpenShow,
    Pick(usize),
    Clear(usize),
    Remove(usize),
    Hit(u8),
    Learn(usize),
    MapAll,
    StopMapping,
    AddPad,
    AddWind,
    Wind(&'static str),
    Stage,
    Unstage,
    StopAll,
}

pub fn show(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    ui.painter().rect_filled(ui.available_rect_before_wrap(), 0.0, t.window_bg);
    crate::daw::home::rail(app, ui);
    songs(app, ui);
    let mut act = None;
    let t = Tokens::current();
    egui::Frame::NONE.fill(t.window_bg).inner_margin(egui::Margin::symmetric(22, 14)).show(ui, |ui| {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            header(app, ui, &mut act);
            ui.add_space(12.0);
            pads(app, ui, &mut act);
            ui.add_space(12.0);
            tone(app, ui);
            ui.add_space(10.0);
            let message = app.live.message.clone();
            if !message.is_empty() {
                ui.label(RichText::new(message).font(regular(11.0)).color(t.text_dim));
            }
        });
    });
    if let Some(act) = act {
        apply(app, act);
    }
    sound_picker(app, ui.ctx());
    // A sound, a level or a fade changed on a song that is already on stage: it plays as edited.
    app.sync_live();
    app.live.autosave();
}

/// Learn: the next note the player hears this frame goes on the armed pad, so a controller is
/// mapped by playing it instead of by looking up note numbers. Mapping the whole set does the same
/// for every pad in turn, from the first row down, so hitting the pads left to right maps them
/// left to right.
pub(crate) fn learn_fresh_note(app: &mut SoundApp) {
    if app.live.learning.is_none() && app.live.mapping.is_none() {
        app.live.fresh.clear();
        return;
    }
    // Every hit, in the order they arrived: the screen may draw once for several of them.
    while !app.live.fresh.is_empty() {
        let note = app.live.fresh.remove(0);
        if let Some(index) = app.live.learning {
            learn_note(app, index, note);
            break;
        }
        let Some(index) = app.live.mapping else { break };
        map_note(app, index, note);
    }
    app.live.fresh.clear();
}

/// Put `note` on one armed pad, and take the pads live again so the next hit of that pad is heard.
fn learn_note(app: &mut SoundApp, index: usize, note: u8) {
    let Some(pad) = app.live.song_mut().and_then(|s| s.pads.get_mut(index)) else { return };
    pad.note = note;
    app.live.learning = None;
    app.live.touch();
    app.live.message = crate::localized_format!("pad on note {note}", note = note);
    app.sync_live();
}

/// Put `note` on the pad that is next in the map, and arm the one after it. The set is taken live
/// again only once the last pad is written, so mapping does not cut off what is sounding.
fn map_note(app: &mut SoundApp, index: usize, note: u8) {
    let count = app.live.song().map_or(0, |s| s.pads.len());
    let Some(pad) = app.live.song_mut().and_then(|s| s.pads.get_mut(index)) else {
        app.live.mapping = None;
        return;
    };
    pad.note = note;
    app.live.touch();
    if index + 1 < count {
        app.live.mapping = Some(index + 1);
        app.live.message =
            crate::localized_format!("Pad {n} of {count} mapped to note {note}: hit the next pad", n = index + 1, count = count, note = note);
    } else {
        app.live.mapping = None;
        app.live.message = crate::localized_format!("All {count} pads mapped", count = count);
        app.sync_live();
    }
}

/// The setlist: one card per song, then the ways a show is opened or started.
fn songs(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    let mut act = None;
    egui::Panel::left("live_songs")
        .exact_size(268.0)
        .frame(egui::Frame::NONE.fill(t.panel_bg).inner_margin(egui::Margin::symmetric(14, 14)).stroke(Stroke::new(1.0, t.border)))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(text("Setlist")).font(bold(13.5)).color(t.text));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if small_pill(ui, text("Open…")).clicked() {
                        act = Some(Act::OpenShow);
                    }
                });
            });
            ui.label(RichText::new(app.live.show.name.clone()).font(regular(11.0)).color(t.text_dim));
            ui.add_space(10.0);
            for (index, song) in app.live.show.songs.iter().enumerate() {
                let on = index == app.live.song;
                let pads = song.pads.len();
                let device = if song.device.is_empty() { text("any controller").to_owned() } else { song.device.clone() };
                let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 46.0), egui::Sense::click());
                let fill = if on {
                    t.panel_bg2
                } else if resp.hovered() {
                    t.button
                } else {
                    Color32::TRANSPARENT
                };
                ui.painter().rect_filled(rect, 10.0, fill);
                if on {
                    let bar = egui::Rect::from_min_size(rect.min + vec2(6.0, 10.0), vec2(3.0, rect.height() - 20.0));
                    ui.painter().rect_filled(bar, 1.5, t.accent);
                }
                ui.painter().text(
                    rect.min + vec2(16.0, 14.0),
                    egui::Align2::LEFT_CENTER,
                    &song.name,
                    bold(13.0),
                    if on { t.text } else { t.text_dim },
                );
                ui.painter().text(
                    rect.min + vec2(16.0, 31.0),
                    egui::Align2::LEFT_CENTER,
                    format!("{pads} {} · {device}", text("pads")),
                    regular(10.0),
                    t.text_dim,
                );
                if resp.clicked() {
                    act = Some(Act::Select(index));
                }
                ui.add_space(4.0);
            }
            ui.add_space(8.0);
            if crate::daw::chrome::wide_button(ui, ui.available_width(), 30.0, text("Add song")).clicked() {
                act = Some(Act::AddSong);
            }
            ui.with_layout(Layout::bottom_up(Align::Min), |ui| {
                if crate::daw::chrome::wide_button(ui, ui.available_width(), 28.0, text("Session setlist…")).clicked() {
                    app.ui.daw.session_setlist = true;
                }
                ui.add_space(6.0);
                if crate::daw::chrome::wide_button(ui, ui.available_width(), 28.0, text("Save show")).clicked() {
                    act = Some(Act::Save);
                }
                ui.add_space(6.0);
                let path = app.live.path.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| text("not saved yet").to_owned());
                ui.label(RichText::new(path).font(regular(9.5)).color(t.text_dim));
            });
        });
    if let Some(act) = act {
        apply(app, act);
    }
}

/// The song in front: its name, the controller it was built on, and whether it is on stage.
fn header(app: &mut SoundApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::current();
    let staged = app.live.staged == Some(app.live.song);
    let has_pads = app.live.song().is_some_and(|song| !song.pads.is_empty());
    egui::Frame::NONE.fill(t.panel_bg).corner_radius(14).inner_margin(16).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let live = &mut app.live;
            if let Some(song) = live.show.songs.get_mut(live.song) {
                ui.vertical(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut song.name).font(bold(17.0)).desired_width(220.0));
                    ui.label(RichText::new(text("Sounds for this song's pads, on its own notes")).font(regular(10.5)).color(t.text_dim));
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::daw::chrome::pill(ui, text("Stop all"), false, has_pads).clicked() {
                    *act = Some(Act::StopAll);
                }
                let label = if staged { text("On stage") } else { text("Take live") };
                // Nothing to put on stage, and nothing to stop, without a pad in the song.
                if crate::daw::chrome::pill(ui, label, staged, has_pads || staged).clicked() {
                    *act = Some(if staged { Act::Unstage } else { Act::Stage });
                }
                if let Some(note) = app.live.last_note {
                    ui.label(RichText::new(format!("{} {note}", text("last note"))).font(regular(10.5)).color(t.text_dim));
                }
            });
        });
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            ui.label(RichText::new(text("Controller")).font(regular(11.0)).color(t.text_dim));
            let mut ports: Vec<String> =
                app.midi_inputs.as_ref().map(|m| m.ports().iter().filter(|p| p.enabled).map(|p| p.name.clone()).collect()).unwrap_or_default();
            ports.sort();
            ports.dedup();
            let live = &mut app.live;
            if let Some(song) = live.show.songs.get_mut(live.song) {
                let shown = if song.device.is_empty() { text("any controller").to_owned() } else { song.device.clone() };
                egui::ComboBox::from_id_salt("live_device").selected_text(shown).width(240.0).show_ui(ui, |ui| {
                    let mut changed = false;
                    if ui.selectable_label(song.device.is_empty(), text("any controller")).clicked() {
                        song.device.clear();
                        changed = true;
                    }
                    for port in &ports {
                        if ui.selectable_label(song.device == *port, port).clicked() {
                            song.device = port.clone();
                            changed = true;
                        }
                    }
                    if changed {
                        live.revision += 1;
                    }
                });
            }
            ui.label(
                RichText::new(text("Notes from any controller play these pads: plug one in and it works.")).font(regular(10.0)).color(t.text_dim),
            );
        });
    });
}

/// The pads: one row per note, its recording, its level and whether it loops.
fn pads(app: &mut SoundApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::current();
    egui::Frame::NONE.fill(t.panel_bg).corner_radius(14).inner_margin(16).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(text("Pads")).font(bold(13.0)).color(t.text));
            if let Some(index) = app.live.mapping {
                let count = app.live.song().map_or(0, |s| s.pads.len());
                ui.label(RichText::new(format!("{} / {count}", (index + 1).min(count))).font(bold(11.0)).color(t.accent));
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::daw::chrome::pill(ui, text("Add wind loop"), false, true).clicked() {
                    *act = Some(Act::AddWind);
                }
                if crate::daw::chrome::pill(ui, text("Add pad"), false, true).clicked() {
                    *act = Some(Act::AddPad);
                }
                let mapping = app.live.mapping.is_some();
                let label = if mapping { text("Stop mapping") } else { text("Map pads") };
                if crate::daw::chrome::pill(ui, label, mapping, true)
                    .on_hover_text(text("Arm every pad in turn: hit them on the controller left to right"))
                    .clicked()
                {
                    *act = Some(if mapping { Act::StopMapping } else { Act::MapAll });
                }
            });
        });
        ui.add_space(6.0);
        // No song, or a song with no pads: say what to do instead of leaving bare column headers.
        if let Some(song) = app.live.song() {
            if song.pads.is_empty() {
                ui.label(
                    RichText::new(text("No pads yet: add one, give it a note, and choose the recording it plays."))
                        .font(regular(11.0))
                        .color(t.text_dim),
                );
                return;
            }
        } else {
            ui.label(RichText::new(text("No song yet: add one to the setlist, then give it pads.")).font(regular(11.0)).color(t.text_dim));
            return;
        }
        ui.horizontal(|ui| {
            for label in ["Note", "Pad", "Sound", "Level", "Loop", "Start/stop", "Fade in", "Fade out", ""] {
                ui.label(RichText::new(text(label)).font(regular(9.5)).color(t.text_dim));
                ui.add_space(if label == "Sound" {
                    120.0
                } else if label.starts_with("Fade") {
                    14.0
                } else {
                    26.0
                });
            }
        });
        ui.add_space(2.0);
        let rows = app.live.song().map(|s| s.pads.len()).unwrap_or(0);
        for index in 0..rows {
            ui.horizontal(|ui| {
                let live = &mut app.live;
                let Some(pad) = live.show.songs.get_mut(live.song).and_then(|s| s.pads.get_mut(index)) else { return };
                let mut edited = false;
                let mut note = pad.note;
                if ui.add(egui::DragValue::new(&mut note).range(0..=127).speed(1)).changed() {
                    pad.note = note;
                    edited = true;
                }
                ui.add_space(6.0);
                let mut name = pad.name.clone();
                if ui.add(egui::TextEdit::singleline(&mut name).desired_width(110.0)).changed() {
                    pad.name = name;
                    edited = true;
                }
                ui.add_space(6.0);
                let sound = pad.sound.clone();
                let shown = if sound.is_empty() {
                    text("Choose sound…").to_owned()
                } else {
                    std::path::Path::new(&sound).file_stem().map_or_else(|| sound.clone(), |n| n.to_string_lossy().to_string())
                };
                if ui.button(shown).clicked() {
                    *act = Some(Act::Pick(index));
                }
                if !sound.is_empty() && small_pill(ui, "×").clicked() {
                    *act = Some(Act::Clear(index));
                }
                let mut gain = pad.gain_db;
                if ui.add(egui::Slider::new(&mut gain, -24.0..=12.0).suffix(" dB").show_value(true)).changed() {
                    pad.gain_db = gain;
                    edited = true;
                }
                let mut looping = pad.looping;
                if ui.checkbox(&mut looping, "").on_hover_text(text("Loops until the pad is hit again")).changed() {
                    pad.looping = looping;
                    edited = true;
                }
                // Any sound can be held: a hit starts it, the next hit fades it out.
                let mut toggle = pad.toggle;
                if ui.checkbox(&mut toggle, "").on_hover_text(text("A hit starts it and the next hit fades it out")).changed() {
                    pad.toggle = toggle;
                    edited = true;
                }
                // The pad's own fades: in when it is hit, out once it is stopped.
                ui.add_space(2.0);
                if ui
                    .add(egui::DragValue::new(&mut pad.fade_in).range(0.0..=10.0).speed(0.05).fixed_decimals(2).suffix(" s"))
                    .on_hover_text(text("Seconds to fade in when the pad is hit"))
                    .changed()
                {
                    edited = true;
                }
                ui.add_space(2.0);
                if ui
                    .add(egui::DragValue::new(&mut pad.fade_out).range(0.0..=10.0).speed(0.05).fixed_decimals(2).suffix(" s"))
                    .on_hover_text(text("Seconds to fade out once the pad is stopped: a loop's second hit, or Stop all"))
                    .changed()
                {
                    edited = true;
                }
                let armed = live.learning == Some(index) || live.mapping == Some(index);
                if small_pill(ui, if armed { text("Listening…") } else { text("Learn") })
                    .on_hover_text(text("Arm this pad, then hit it on the controller"))
                    .clicked()
                {
                    *act = Some(Act::Learn(index));
                }
                if small_pill(ui, text("Play")).clicked() {
                    *act = Some(Act::Hit(pad.note));
                }
                if small_pill(ui, "×").on_hover_text(text("Remove this pad")).clicked() {
                    *act = Some(Act::Remove(index));
                }
                if edited {
                    live.revision += 1;
                }
            });
            ui.add_space(2.0);
        }
        ui.add_space(6.0);
        // The wind's variations, to compare by ear: each plays on its own and changes nothing.
        ui.horizontal(|ui| {
            ui.label(RichText::new(text("Wind variations")).font(regular(10.0)).color(t.text_dim));
            for flavour in crate::live_mode::wind::FLAVOURS {
                let label = match flavour.file {
                    crate::live_mode::wind::CALM => text("Calmer"),
                    crate::live_mode::wind::DEEP => text("Deeper"),
                    crate::live_mode::wind::SNOWSTORM => text("Snowstorm"),
                    _ => text("More air"),
                };
                if small_pill(ui, label).on_hover_text(text("Plays on its own: the pads and the show are not changed")).clicked() {
                    *act = Some(Act::Wind(flavour.file));
                }
                ui.add_space(4.0);
            }
        });
    });
}

/// The song's output: its level and the two-band tone for the room.
fn tone(app: &mut SoundApp, ui: &mut Ui) {
    let t = Tokens::current();
    egui::Frame::NONE.fill(t.panel_bg).corner_radius(14).inner_margin(16).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
        ui.label(RichText::new(text("Song output")).font(bold(13.0)).color(t.text));
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let mut changed = false;
            let live = &mut app.live;
            if let Some(song) = live.show.songs.get_mut(live.song) {
                ui.label(RichText::new(text("Level")).font(regular(11.0)).color(t.text_dim));
                changed |= ui.add(egui::Slider::new(&mut song.master_db, -60.0..=12.0).suffix(" dB")).changed();
                ui.add_space(14.0);
                ui.label(RichText::new(text("Low")).font(regular(11.0)).color(t.text_dim));
                changed |= ui.add(egui::Slider::new(&mut song.low_db, -24.0..=12.0).suffix(" dB")).changed();
                ui.add_space(14.0);
                ui.label(RichText::new(text("High")).font(regular(11.0)).color(t.text_dim));
                changed |= ui.add(egui::Slider::new(&mut song.high_db, -24.0..=12.0).suffix(" dB")).changed();
            }
            if changed {
                live.revision += 1;
            }
        });
        ui.label(
            RichText::new(text("Low and High shelve the whole song around 700 Hz, for a boomy or a dull room."))
                .font(regular(10.0))
                .color(t.text_dim),
        );
    });
}

fn small_pill(ui: &mut Ui, label: impl Into<String>) -> egui::Response {
    let t = Tokens::current();
    let text: String = label.into();
    let width = (text.chars().count() as f32 * 7.0 + 16.0).max(26.0);
    let (rect, resp) = ui.allocate_exact_size(vec2(width, 20.0), egui::Sense::click());
    let fill = if resp.hovered() { t.button } else { t.counter_off };
    ui.painter().rect_filled(rect, 6.0, fill);
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, &text, regular(10.5), t.text);
    let _ = resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, resp.enabled(), &text));
    resp
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Services;

    fn app(dir: &std::path::Path) -> SoundApp {
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        app.live.dir = Some(dir.to_path_buf());
        app.live.open_default();
        app
    }

    /// What the screen's buttons do: the wind pad is added looping on a free note, and the song
    /// goes on stage when it is asked to.
    #[test]
    fn the_screen_puts_a_wind_pad_on_the_song_and_takes_it_live() {
        let dir = std::env::temp_dir().join(format!("live-screen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        apply(&mut app, Act::AddWind);
        let song = app.live.song().cloned().expect("a song");
        assert_eq!(song.pads.len(), 1, "the wind pad is on the song");
        assert!(song.pads[0].looping, "and it loops");
        assert!(song.pads[0].sound.ends_with("wind.wav"));
        assert_eq!(song.pads[0].note, crate::live_mode::FIRST_NOTE, "on the first free note");
        apply(&mut app, Act::Stage);
        assert_eq!(app.live.staged, Some(0), "the song is on stage");
        // The screen writes the show back on the frame after an edit.
        app.live.autosave();
        assert!(app.live.path.as_ref().is_some_and(|p| p.exists()), "and the show is written down");
        apply(&mut app, Act::AddSong);
        assert_eq!(app.live.show.songs.len(), 2, "a setlist takes another song");
        assert_eq!(app.live.song, 1, "and shows it");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// One press of **Map pads** walks the rows: the notes that arrive on the controller, in the
    /// order the pads are hit, land on the pads top to bottom.
    #[test]
    fn one_press_maps_every_pad_in_row_order() {
        let dir = std::env::temp_dir().join(format!("live-map-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        {
            let song = app.live.song_mut().expect("a song");
            for note in [40u8, 41, 42] {
                song.pads.push(LivePadSpec { note, name: format!("pad {note}"), ..LivePadSpec::default() });
            }
        }
        apply(&mut app, Act::MapAll);
        assert_eq!(app.live.mapping, Some(0), "the first row is armed");
        // The controller's pads are hit left to right: every note goes on the next row.
        for note in [36u8, 60, 72] {
            app.live.fresh = vec![note];
            learn_fresh_note(&mut app);
        }
        assert_eq!(app.live.mapping, None, "the map is done after the last pad");
        let notes: Vec<u8> = app.live.song().unwrap().pads.iter().map(|p| p.note).collect();
        assert_eq!(notes, [36, 60, 72], "left to right, top to bottom");
        assert_eq!(app.live.song().unwrap().pads[0].name, "pad 40", "the sounds stay where they were");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Stopping a map leaves the pads it already wrote alone, and a single Learn clears it.
    #[test]
    fn stopping_a_map_keeps_what_was_written() {
        let dir = std::env::temp_dir().join(format!("live-map-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        {
            let song = app.live.song_mut().expect("a song");
            for note in [36u8, 37, 38] {
                song.pads.push(LivePadSpec { note, ..LivePadSpec::default() });
            }
        }
        apply(&mut app, Act::MapAll);
        app.live.fresh = vec![50];
        learn_fresh_note(&mut app);
        apply(&mut app, Act::StopMapping);
        assert_eq!(app.live.mapping, None);
        let notes: Vec<u8> = app.live.song().unwrap().pads.iter().map(|p| p.note).collect();
        assert_eq!(notes, [50, 37, 38], "only the pad that was hit changed");
        apply(&mut app, Act::Learn(1));
        assert_eq!(app.live.mapping, None, "a single Learn is not a map");
        assert_eq!(app.live.learning, Some(1));
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A sound chosen for a pad is an edit of the show, and the song on stage is told about it, so
    /// the pad plays the recording that was chosen and not the one it was staged with.
    #[test]
    fn choosing_a_sound_reaches_the_song_on_stage() {
        let dir = std::env::temp_dir().join(format!("live-sync-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        {
            let song = app.live.song_mut().expect("a song");
            song.pads.push(LivePadSpec { note: 36, ..LivePadSpec::default() });
        }
        apply(&mut app, Act::Stage);
        assert_eq!(app.live.staged, Some(0), "the song is on stage");
        let wind = app.live.wind().expect("the wind is made");
        app.live.song_mut().expect("a song").pads[0].sound = wind.clone();
        app.live.touch();
        app.sync_live();
        assert_eq!(app.live.staged_revision, app.live.revision, "the edit went to the stage");
        assert_eq!(app.live.song().expect("a song").pads[0].sound, wind, "and the pad keeps it");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A show opened from its file is the one the screen shows, pads and all.
    #[test]
    fn opening_a_show_loads_its_pads() {
        let dir = std::env::temp_dir().join(format!("live-open-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("other.dawlive");
        let show = crate::live_mode::LiveShow {
            name: "Other".into(),
            songs: vec![crate::live_mode::LiveSong { name: "Opener".into(), ..Default::default() }],
        };
        show.save(&path).unwrap();
        let mut app = app(&dir);
        app.live.load(&path);
        assert_eq!(app.live.show.name, "Other");
        assert_eq!(app.live.song().map(|s| s.name.as_str()), Some("Opener"));
        std::fs::remove_dir_all(&dir).ok();
    }
}

/// Apply what the screen asked for.
fn apply(app: &mut SoundApp, act: Act) {
    match act {
        Act::Select(index) => {
            app.live.song = index.min(app.live.show.songs.len().saturating_sub(1));
            if app.live.staged.is_some() {
                app.stage_live();
            }
        }
        Act::AddSong => {
            app.live.add_song();
            if app.live.staged.is_some() {
                app.stage_live();
            }
        }
        Act::Save => app.live.save(),
        Act::OpenShow => open_show(app),
        Act::Pick(index) => {
            app.live.picking = Some(index);
        }
        Act::Clear(index) => {
            if let Some(pad) = app.live.song_mut().and_then(|s| s.pads.get_mut(index)) {
                pad.sound.clear();
                pad.name.clear();
            }
            app.live.touch();
        }
        Act::Remove(index) => {
            if let Some(song) = app.live.song_mut() {
                song.pads.remove(index);
            }
            app.live.touch();
        }
        Act::Hit(note) => app.hit_pad(note),
        Act::Wind(file) => app.preview_wind(file),
        Act::Learn(index) => app.learn_pad(index),
        Act::MapAll => app.map_pads(0),
        Act::StopMapping => app.stop_mapping(),
        Act::AddPad => {
            app.live.add_pad();
            app.live.touch();
        }
        Act::AddWind => {
            let note = app.live.free_note();
            let wind = app.live.wind();
            if let (Some(wind), Some(song)) = (wind, app.live.song_mut()) {
                let name = text("Wind (loop)").to_owned();
                song.pads.push(LivePadSpec {
                    note,
                    name,
                    sound: wind,
                    gain_db: -6.0,
                    looping: true,
                    toggle: true,
                    // A wind that fades in and out is what its pad is for, and a storm takes its
                    // time coming up and going away.
                    fade_in: 3.5,
                    fade_out: 4.5,
                });
                app.live.touch();
            }
        }
        Act::Stage => {
            app.stage_live();
            app.live.message = text("On stage: the pads are live").to_owned();
        }
        Act::Unstage => {
            app.unstake_live();
            app.live.message = text("Off stage: the session has the output").to_owned();
        }
        Act::StopAll => {
            if let Some(player) = &app.player {
                player.live_all_off();
            }
        }
    }
}

/// The picker: the Sound Library's recordings, or any file the host can open.
fn sound_picker(app: &mut SoundApp, ctx: &egui::Context) {
    let Some(index) = app.live.picking else { return };
    let t = Tokens::current();
    let mut open = true;
    let mut picked: Option<(String, String)> = None;
    let mut close = false;
    egui::Window::new(text("Choose a pad sound")).id(egui::Id::unique("live_sound_picker")).open(&mut open).default_width(420.0).show(ctx, |ui| {
        if ui.button(text("Choose a file…")).clicked()
            && let Some(pick) = &app.services.pick_open
            && let Some(path) = pick("audio.open", &["wav", "aiff", "aif", "flac", "mp3", "ogg"])
        {
            let path = path.to_string_lossy().to_string();
            let name = std::path::Path::new(&path).file_stem().map_or_else(|| path.clone(), |n| n.to_string_lossy().to_string());
            picked = Some((path, name));
        }
        ui.separator();
        ui.label(RichText::new(text("From your sound library")).font(regular(11.0)).color(t.text_dim));
        let library = &app.library.installed;
        egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
            for pack in library {
                ui.label(RichText::new(&pack.name).font(bold(11.5)).color(t.text));
                for sound in &pack.sounds {
                    if ui.button(&sound.name).clicked() {
                        picked = Some((sound.path.clone(), sound.name.clone()));
                    }
                }
                ui.add_space(6.0);
            }
        });
    });
    if let Some((path, name)) = picked {
        if let Some(pad) = app.live.song_mut().and_then(|s| s.pads.get_mut(index)) {
            pad.sound = path;
            if pad.name.trim().is_empty() {
                pad.name = name;
            }
        }
        app.live.touch();
        close = true;
    }
    if close || !open {
        app.live.picking = None;
    }
}

/// Open a show, through the host's file dialog or a window with the Live folder's shows.
fn open_show(app: &mut SoundApp) {
    let picked = app
        .services
        .pick_open
        .as_ref()
        .and_then(|pick| pick("live.show_open", &[EXTENSION]))
        .or_else(|| app.live.path.clone())
        .or_else(|| app.live.dir.as_ref().map(|d| d.join("show.dawlive")));
    if let Some(path) = picked.filter(|p| p.exists()) {
        app.live.load(&path);
    }
}

/// The show, for the control channel's inspection.
pub fn state_json(state: &LiveState) -> serde_json::Value {
    super::show_json(state)
}
