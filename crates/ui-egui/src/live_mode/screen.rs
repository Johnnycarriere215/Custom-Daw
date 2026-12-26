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

/// The row whose sound is being dragged from its pad to another.
struct DraggedPad(usize);

/// What a click in the screen asks for, applied once the borrows it needs have ended.
enum Act {
    Select(usize),
    AddSong,
    Save,
    OpenShow,
    Pick(usize),
    Clear(usize),
    Remove(usize),
    Restore,
    Hit(u8),
    Learn(usize),
    MapAll,
    StopMapping,
    Number,
    DoneNumbering,
    Assign(usize, usize),
    AddOn(u8),
    Teach(usize, u8),
    Device(usize),
    AddDevice,
    RemoveDevice,
    AddKit,
    SaveAsKit,
    KitToSetlist,
    DeleteKit,
    AddPad,
    AddWind,
    Wind(&'static str),
    /// Switch a row between looping and playing once.
    Loop(usize),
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
        // Both ways: a pad's row can be wider than a small window.
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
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
    if let Some(hit) = &mut app.live.numbering {
        for note in app.live.fresh.drain(..) {
            if !hit.contains(&note) {
                hit.push(note);
            }
        }
        let count = hit.len();
        if count >= super::MAX_NUMBERED {
            app.finish_numbering();
        } else if count > 0 {
            app.live.message = crate::localized_format!("Pad {n} heard: hit pad {next}, or press Done", n = count, next = count + 1);
        }
        return;
    }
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
    let note = app.live.heard_as(note);
    let Some(pad) = app.live.song_mut().and_then(|s| s.pads.get_mut(index)) else { return };
    pad.note = note;
    app.live.learning = None;
    app.live.touch();
    app.live.message = match app.live.pad_number(note) {
        Some(number) => crate::localized_format!("sound put on pad {number}", number = number),
        None => crate::localized_format!("pad on note {note}", note = note),
    };
    app.sync_live();
}

/// Put `note` on the pad that is next in the map, and arm the one after it. The set is taken live
/// again only once the last pad is written, so mapping does not cut off what is sounding.
fn map_note(app: &mut SoundApp, index: usize, note: u8) {
    let note = app.live.heard_as(note);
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
            // The buttons keep their place at the bottom; the songs scroll in what is left.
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
                ui.add_space(8.0);
                if crate::daw::chrome::wide_button(ui, ui.available_width(), 30.0, text("Add song")).clicked() {
                    act = Some(Act::AddSong);
                }
                ui.add_space(8.0);
                ui.with_layout(Layout::top_down(Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("live_song_list").auto_shrink([false, false]).show(ui, |ui| {
                        let first_kit = app.live.kits_start();
                        for (index, song) in app.live.show.songs.iter().enumerate().take(first_kit) {
                            if song_card(ui, song, index == app.live.song).clicked() {
                                act = Some(Act::Select(index));
                            }
                        }
                        ui.add_space(10.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(text("My kits")).font(bold(13.5)).color(t.text));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                ui.add_space(8.0);
                                if small_pill(ui, text("New kit")).on_hover_text(text("An empty kit: put any sound on any pad")).clicked() {
                                    act = Some(Act::AddKit);
                                }
                            });
                        });
                        if let Some(device) = app.live.device() {
                            ui.label(RichText::new(&device.name).font(regular(10.5)).color(t.text_dim));
                        }
                        ui.add_space(6.0);
                        for (index, kit) in app.live.show.songs.iter().enumerate().skip(first_kit) {
                            if song_card(ui, kit, index == app.live.song).clicked() {
                                act = Some(Act::Select(index));
                            }
                        }
                    });
                });
            });
        });
    if let Some(act) = act {
        apply(app, act);
    }
}

/// A song or a kit in the list.
fn song_card(ui: &mut Ui, song: &super::LiveSong, on: bool) -> egui::Response {
    let t = Tokens::current();
    let sounds = song.pads.iter().filter(|p| !p.sound.trim().is_empty()).count();
    let detail = if song.kit || song.device.is_empty() {
        format!("{sounds} {}", text("sounds"))
    } else {
        format!("{sounds} {} · {}", text("sounds"), song.device)
    };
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
    if resp.has_focus() {
        ui.painter().rect_stroke(rect, 10.0, Stroke::new(2.0, t.accent), egui::StrokeKind::Inside);
    }
    let color = if on { t.text } else { t.text_dim };
    ui.painter().text(rect.min + vec2(16.0, 14.0), egui::Align2::LEFT_CENTER, &song.name, bold(13.0), color);
    ui.painter().text(rect.min + vec2(16.0, 31.0), egui::Align2::LEFT_CENTER, detail, regular(10.0), t.text_dim);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, on, &song.name));
    ui.add_space(4.0);
    resp
}

/// The song in front: its name, the controller it was built on, and whether it is on stage.
fn header(app: &mut SoundApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::current();
    let has_pads = app.live.song().is_some_and(|song| !song.pads.is_empty());
    egui::Frame::NONE.fill(t.panel_bg).corner_radius(14).inner_margin(16).stroke(Stroke::new(1.0, t.border)).show(ui, |ui| {
        ui.horizontal(|ui| {
            let live = &mut app.live;
            if let Some(song) = live.show.songs.get_mut(live.song) {
                ui.vertical(|ui| {
                    if ui.add(egui::TextEdit::singleline(&mut song.name).font(bold(17.0)).desired_width(220.0)).changed() {
                        live.revision += 1;
                    }
                    let about = if song.kit {
                        text("A kit of your own: it is saved with the device")
                    } else {
                        text("Sounds for this song's pads, on its own notes")
                    };
                    ui.label(RichText::new(about).font(regular(10.5)).color(t.text_dim));
                });
            }
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if crate::daw::chrome::pill(ui, text("Stop all"), false, has_pads).clicked() {
                    *act = Some(Act::StopAll);
                }
                if app.live.song().is_some_and(|s| s.kit) {
                    // Asked twice: a kit that is deleted is gone.
                    let asked = egui::Id::unique(("live_delete_kit", app.live.song));
                    let sure = ui.data(|d| d.get_temp::<bool>(asked)).unwrap_or(false);
                    let label = if sure { text("Really delete?") } else { text("Delete kit") };
                    let resp = crate::daw::chrome::pill(ui, label, sure, true);
                    if resp.clicked() {
                        ui.data_mut(|d| d.insert_temp(asked, !sure));
                        if sure {
                            *act = Some(Act::DeleteKit);
                        }
                    } else if sure && resp.clicked_elsewhere() {
                        ui.data_mut(|d| d.remove::<bool>(asked));
                    }
                    if crate::daw::chrome::pill(ui, text("Add to setlist"), false, true).clicked() {
                        *act = Some(Act::KitToSetlist);
                    }
                } else if crate::daw::chrome::pill(ui, text("Save as kit"), false, has_pads).clicked() {
                    *act = Some(Act::SaveAsKit);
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

/// Which saved controller is in use, and its name.
fn device(app: &mut SoundApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::current();
    let live = &mut app.live;
    let current = live.devices.current;
    let names: Vec<String> = live.devices.devices.iter().map(|d| d.name.clone()).collect();
    let has_kits = live.show.songs.iter().any(|s| s.kit);
    ui.horizontal(|ui| {
        ui.label(RichText::new(text("Device")).font(regular(11.0)).color(t.text_dim));
        let shown = names.get(current).cloned().unwrap_or_else(|| text("none saved yet").to_owned());
        let spoken = shown.clone();
        let resp = craft_ui::ComboBox::from_id_salt("live_saved_device")
            .selected_text(shown)
            .width(200.0)
            .show_ui(ui, |ui| {
                for (index, name) in names.iter().enumerate() {
                    if ui.selectable_label(index == current, name).clicked() {
                        *act = Some(Act::Device(index));
                    }
                }
                ui.separator();
                if ui.button(text("Add a device…")).clicked() {
                    *act = Some(Act::AddDevice);
                }
                let remove = ui.add_enabled(!names.is_empty() && !has_kits, egui::Button::new(text("Remove this device")));
                if remove.on_disabled_hover_text(text("Delete its kits first")).clicked() {
                    *act = Some(Act::RemoveDevice);
                }
            })
            .response;
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), format!("{} {spoken}", text("Device"))));
        if let Some(device) = live.devices.devices.get_mut(current) {
            let name = ui.add(egui::TextEdit::singleline(&mut device.name).desired_width(170.0).hint_text(text("Device name")));
            if name.on_hover_text(text("Rename the device")).changed() {
                live.revision += 1;
            }
            let pads = device.pads.len();
            ui.label(RichText::new(format!("{pads} {}", text("pads"))).font(regular(10.5)).color(t.text_dim));
        }
    });
    ui.add_space(6.0);
}

/// The controller as it lies on the stand: its numbered pads, what each plays in this song, and
/// the one hit last, so a sound can be put on a pad by its number instead of its note.
fn controller(app: &mut SoundApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::current();
    device(app, ui, act);
    let app = &*app;
    let numbering = app.live.numbering.as_ref();
    let ids = app.live.pads();
    // While they are being numbered, the pads hit so far.
    let notes: Vec<u8> = numbering.map_or_else(|| ids.to_vec(), |hit| hit.iter().enumerate().map(|(i, n)| *ids.get(i).unwrap_or(n)).collect());
    let last = app.live.last_note.map(|n| app.live.heard_as(n));
    ui.horizontal(|ui| {
        let line = if numbering.is_some() {
            app.live.message.clone()
        } else if notes.is_empty() {
            text("Number your controller's pads once, then put sounds on them by number.").to_owned()
        } else if let Some(note) = app.live.last_note {
            match (app.live.pad_number(note), playing(app, app.live.heard_as(note))) {
                (Some(number), Some(name)) => crate::localized_format!("You hit pad {number}: {name}", number = number, name = name),
                (Some(number), None) => crate::localized_format!("You hit pad {number}: no sound on it", number = number),
                (None, _) => crate::localized_format!("New pad sound heard (note {note}). Which pad did you hit?", note = note),
            }
        } else {
            text("Hit a pad to see its number here.").to_owned()
        };
        ui.label(RichText::new(line).font(bold(13.0)).color(t.text));
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let label = if numbering.is_some() { text("Done") } else { text("Number pads") };
            if small_pill(ui, label).on_hover_text(text("Hit your pads in order, starting with pad 1")).clicked() {
                *act = Some(if numbering.is_some() { Act::DoneNumbering } else { Act::Number });
            }
        });
    });
    // A pad can send another note after a change on the controller: say which it was, once.
    let unknown = app.live.last_note.filter(|n| numbering.is_none() && app.live.staged == Some(app.live.song) && app.live.pad_number(*n).is_none());
    if let Some(note) = unknown.filter(|_| !notes.is_empty()) {
        ui.horizontal(|ui| {
            for number in 1..=(notes.len() + 1).min(super::MAX_NUMBERED) {
                let label = if number > notes.len() { crate::localized_format!("New pad {number}", number = number) } else { number.to_string() };
                if small_pill(ui, &label).on_hover_text(text("Remember that this pad sends this note too")).clicked() {
                    *act = Some(Act::Teach(number, note));
                }
            }
        });
    }
    if notes.is_empty() {
        return;
    }
    ui.add_space(6.0);
    let columns = if notes.len() > 9 { 4 } else { 3 };
    for (row, chunk) in notes.chunks(columns).enumerate() {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for (column, &note) in chunk.iter().enumerate() {
                let number = row * columns + column + 1;
                let name = playing(app, note);
                let lit = last == Some(note);
                let shown = name.clone().unwrap_or_else(|| text("Choose a sound").to_owned());
                let index = sounding(app, note).filter(|_| numbering.is_none());
                let sense = if index.is_some() { egui::Sense::click_and_drag() } else { egui::Sense::click() };
                let (rect, resp) = ui.allocate_exact_size(vec2(210.0, 46.0), sense);
                if let Some(index) = index {
                    resp.dnd_set_drag_payload(DraggedPad(index));
                }
                let target = resp.dnd_hover_payload::<DraggedPad>().is_some_and(|from| Some(from.0) != index);
                ui.painter().rect_filled(rect, 8.0, if resp.hovered() || target { t.button } else { t.panel_bg2 });
                let edge = if lit || target || resp.has_focus() { Stroke::new(2.5, t.accent) } else { Stroke::new(1.0, t.border) };
                ui.painter().rect_stroke(rect, 8.0, edge, egui::StrokeKind::Inside);
                let mut named = rect.shrink(4.0);
                if let Some(index) = index {
                    named.max.x -= 50.0;
                    if loop_button(app, ui, rect, index).clicked() {
                        *act = Some(Act::Loop(index));
                    }
                }
                let paint = ui.painter().with_clip_rect(named);
                paint.text(rect.left_center() + vec2(14.0, 0.0), egui::Align2::LEFT_CENTER, number.to_string(), bold(20.0), t.text);
                let color = if name.is_some() { t.text } else { t.text_dim };
                paint.text(rect.left_center() + vec2(44.0, 0.0), egui::Align2::LEFT_CENTER, &shown, regular(11.5), color);
                let label = format!("{number} {shown}");
                resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, lit, &label));
                if resp.dragged()
                    && let Some(pointer) = ui.ctx().pointer_interact_pos()
                {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
                    let held = egui::Rect::from_min_size(pointer + vec2(12.0, 8.0), vec2(150.0, 30.0));
                    let over = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("live_dragged_pad")));
                    over.rect(held, 8.0, t.button, Stroke::new(1.5, t.accent), egui::StrokeKind::Inside);
                    over.with_clip_rect(held.shrink(4.0)).text(
                        held.left_center() + vec2(12.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        &shown,
                        regular(11.5),
                        t.text,
                    );
                }
                if let Some(from) = resp.dnd_release_payload::<DraggedPad>()
                    && numbering.is_none()
                    && Some(from.0) != index
                {
                    *act = Some(Act::Assign(from.0, number));
                }
                let resp = if index.is_some() {
                    resp.on_hover_text(text("Click to hear it, or drag it to another pad: two sounds trade places"))
                } else {
                    resp
                };
                if resp.clicked() && numbering.is_none() {
                    *act = Some(if name.is_some() { Act::Hit(note) } else { Act::AddOn(note) });
                }
            }
            if numbering.is_none() && (row + 1) * columns >= notes.len() {
                trash(app, ui, act);
            }
        });
    }
}

/// On a tile: whether its sound keeps playing or plays once, and the switch between the two.
fn loop_button(app: &SoundApp, ui: &mut Ui, tile: egui::Rect, index: usize) -> egui::Response {
    let t = Tokens::current();
    let (looping, name) = app.live.song().and_then(|s| s.pads.get(index)).map_or((false, ""), |p| (p.looping, p.name.as_str()));
    let rect = egui::Rect::from_center_size(tile.right_center() - vec2(30.0, 0.0), vec2(46.0, 26.0));
    let resp = ui.interact(rect, ui.scope_id().with(("live_loop", index)), egui::Sense::click());
    ui.painter().rect_filled(rect, 6.0, if resp.hovered() { t.button } else { t.counter_off });
    let edge = if looping || resp.has_focus() { t.accent } else { t.border };
    ui.painter().rect_stroke(rect, 6.0, Stroke::new(if resp.has_focus() { 2.5 } else { 1.0 }, edge), egui::StrokeKind::Inside);
    let (label, hint) = if looping {
        (text("Loop"), text("Keeps playing until you hit it again. Click to play it once"))
    } else {
        (text("Once"), text("Plays once. Click to keep it playing until you hit it again"))
    };
    ui.painter().text(rect.center(), egui::Align2::CENTER_CENTER, label, regular(11.0), if looping { t.text } else { t.text_dim });
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, looping, format!("{label} {name}")));
    resp.on_hover_text(hint)
}

/// Where a sound is dropped to take it off its pad, and clicked to put the last one back.
fn trash(app: &SoundApp, ui: &mut Ui, act: &mut Option<Act>) {
    let t = Tokens::current();
    let (rect, resp) = ui.allocate_exact_size(vec2(64.0, 46.0), egui::Sense::click());
    let carrying = egui::DragAndDrop::has_payload_of_type::<DraggedPad>(ui.ctx());
    let over = resp.dnd_hover_payload::<DraggedPad>().is_some();
    let full = app.live.trashed.is_some();
    ui.painter().rect_filled(rect, 8.0, if over || resp.hovered() { t.button } else { t.panel_bg2 });
    let edge = if over || resp.has_focus() { Stroke::new(2.5, t.accent) } else { Stroke::new(1.0, if carrying { t.accent } else { t.border }) };
    ui.painter().rect_stroke(rect, 8.0, edge, egui::StrokeKind::Inside);
    let glyph = egui::Rect::from_center_size(rect.center(), vec2(20.0, 20.0));
    crate::icons::draw(ui.painter(), glyph, "trash", if over || full { t.text } else { t.text_dim });
    let label = if full { text("Trash can: put the last sound back") } else { text("Trash can") };
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
    if let Some(from) = resp.dnd_release_payload::<DraggedPad>() {
        *act = Some(Act::Remove(from.0));
    }
    let hint = if full {
        text("Drop a sound here to take it off its pad. Click to put the last one back")
    } else {
        text("Drop a sound here to take it off its pad")
    };
    if resp.on_hover_text(hint).clicked() && full {
        *act = Some(Act::Restore);
    }
}

/// The row of the song in front that `note` plays.
fn sounding(app: &SoundApp, note: u8) -> Option<usize> {
    app.live.song()?.pads.iter().position(|p| p.note == note && !p.sound.trim().is_empty())
}

/// What `note` plays in the song in front, by the name on its row.
fn playing(app: &SoundApp, note: u8) -> Option<String> {
    let pad = app.live.song()?.pads.get(sounding(app, note)?)?;
    Some(if pad.name.trim().is_empty() { crate::localized_format!("note {note}", note = note) } else { pad.name.clone() })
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
        controller(app, ui, act);
        ui.add_space(10.0);
        // No song, or a song with no pads: say what to do instead of leaving bare column headers.
        if let Some(song) = app.live.song() {
            if song.pads.is_empty() {
                ui.label(
                    RichText::new(if app.live.pads().is_empty() {
                        text("No pads yet: add one, give it a note, and choose the recording it plays.")
                    } else {
                        text("Nothing on the pads yet: click a pad above to choose its sound.")
                    })
                    .font(regular(11.0))
                    .color(t.text_dim),
                );
                return;
            }
        } else {
            ui.label(RichText::new(text("No song yet: add one to the setlist, then give it pads.")).font(regular(11.0)).color(t.text_dim));
            return;
        }
        // The headings are drawn once the first row has said where its columns start.
        let (heading, _) = ui.allocate_exact_size(vec2(ui.available_width(), 12.0), egui::Sense::hover());
        let mut columns: Vec<(f32, &str)> = Vec::new();
        ui.add_space(2.0);
        let rows = app.live.song().map(|s| s.pads.len()).unwrap_or(0);
        for index in 0..rows {
            ui.horizontal(|ui| {
                ui.spacing_mut().slider_width = 64.0;
                let mut column = |ui: &Ui, label: &'static str| {
                    if index == 0 {
                        columns.push((ui.cursor().min.x, label));
                    }
                };
                let live = &mut app.live;
                let Some(number) = live.song().and_then(|s| s.pads.get(index)).map(|p| live.pad_number(p.note)) else { return };
                let shown = number.map_or_else(|| "–".to_owned(), |n| n.to_string());
                let spoken = shown.clone();
                column(ui, "No.");
                ui.add_enabled_ui(!live.pads().is_empty(), |ui| {
                    let resp = craft_ui::ComboBox::from_id_salt(("live_pad_number", index))
                        .selected_text(shown)
                        .width(46.0)
                        .show_ui(ui, |ui| {
                            for n in 1..=live.pads().len() {
                                if ui.selectable_label(number == Some(n), n.to_string()).clicked() {
                                    *act = Some(Act::Assign(index, n));
                                }
                            }
                        })
                        .response
                        .on_hover_text(text("Which numbered pad plays this sound: two sounds trade places"));
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::ComboBox, ui.is_enabled(), format!("{} {spoken}", text("No."))));
                });
                let Some(pad) = live.show.songs.get_mut(live.song).and_then(|s| s.pads.get_mut(index)) else { return };
                let mut edited = false;
                let mut note = pad.note;
                column(ui, "Note");
                if ui.add(egui::DragValue::new(&mut note).range(0..=127).speed(1)).changed() {
                    pad.note = note;
                    edited = true;
                }
                ui.add_space(6.0);
                let mut name = pad.name.clone();
                column(ui, "Name");
                if ui.add(egui::TextEdit::singleline(&mut name).desired_width(96.0)).changed() {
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
                column(ui, "Sound");
                if ui.add_sized([104.0, 20.0], egui::Button::new(shown).truncate()).clicked() {
                    *act = Some(Act::Pick(index));
                }
                // The space is kept without a sound, so the columns stay under their headings.
                let clear = ui.add_enabled_ui(!sound.is_empty(), |ui| small_pill(ui, "×").on_hover_text(text("Clear this pad's sound"))).inner;
                if clear.clicked() {
                    *act = Some(Act::Clear(index));
                }
                let mut gain = pad.gain_db;
                column(ui, "Level");
                if ui.add(egui::Slider::new(&mut gain, -24.0..=12.0).suffix(" dB").show_value(true)).changed() {
                    pad.gain_db = gain;
                    edited = true;
                }
                column(ui, "Loop");
                let mut looping = pad.looping;
                let about = if pad.loop_from > 0.0 {
                    crate::localized_format!(
                        "Plays its beginning once, then holds from {at} s until the pad is hit again",
                        at = format!("{:.1}", pad.loop_from)
                    )
                } else {
                    text("Loops until the pad is hit again").to_owned()
                };
                if switch(ui, 32.0, &mut looping, text("Loop")).on_hover_text(about).changed() {
                    pad.looping = looping;
                    edited = true;
                }
                // Any sound can be held: a hit starts it, the next hit fades it out.
                column(ui, "Start/stop");
                let mut toggle = pad.toggle;
                if switch(ui, 54.0, &mut toggle, text("Start/stop")).on_hover_text(text("A hit starts it and the next hit fades it out")).changed() {
                    pad.toggle = toggle;
                    edited = true;
                }
                column(ui, "One at a time");
                if switch(ui, 72.0, &mut pad.exclusive, text("One at a time"))
                    .on_hover_text(text("Starting it fades out the other pads with this on"))
                    .changed()
                {
                    edited = true;
                }
                // The pad's own fades: in when it is hit, out once it is stopped.
                ui.add_space(2.0);
                column(ui, "Fade in");
                if ui
                    .add(egui::DragValue::new(&mut pad.fade_in).range(0.0..=10.0).speed(0.05).fixed_decimals(2).suffix(" s"))
                    .on_hover_text(text("Seconds to fade in when the pad is hit"))
                    .changed()
                {
                    edited = true;
                }
                ui.add_space(2.0);
                column(ui, "Fade out");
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
        for (x, label) in columns {
            ui.painter().text(egui::pos2(x, heading.center().y), egui::Align2::LEFT_CENTER, text(label), regular(9.5), t.text_dim);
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
                ui.add_space(14.0);
                changed |= ui
                    .checkbox(&mut song.dynamics, text("Dynamics"))
                    .on_hover_text(text("Soft hits play softer. Turn it off to play every hit at full volume."))
                    .changed();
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

/// A row's checkbox, as wide as its heading, which is also the name it is read out by.
fn switch(ui: &mut Ui, width: f32, on: &mut bool, name: &str) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(width, 20.0), Layout::left_to_right(Align::Center), |ui| {
        ui.set_min_width(width);
        let resp = ui.checkbox(on, "");
        let checked = *on;
        resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), checked, name));
        resp
    })
    .inner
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
        app.stage_live();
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

    /// Pads are numbered by hitting them, a bounced hit does not take two numbers, and a sound put
    /// on a numbered pad trades places with the one that was there.
    #[test]
    fn sounds_are_put_on_pads_by_number() {
        let dir = std::env::temp_dir().join(format!("live-number-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        for (note, name) in [(36u8, "kick"), (57, "bell")] {
            app.live.song_mut().expect("a song").pads.push(LivePadSpec { note, name: name.into(), ..LivePadSpec::default() });
        }
        apply(&mut app, Act::Number);
        for note in [49u8, 57, 57, 36] {
            app.live.fresh = vec![note];
            learn_fresh_note(&mut app);
        }
        apply(&mut app, Act::DoneNumbering);
        assert_eq!(app.live.pads(), [49, 57, 36]);
        let on = |app: &SoundApp| app.live.song().unwrap().pads.iter().map(|p| app.live.pad_number(p.note)).collect::<Vec<_>>();
        assert_eq!(on(&app), [Some(3), Some(2)]);
        apply(&mut app, Act::Assign(0, 2));
        assert_eq!(on(&app), [Some(2), Some(3)], "the two sounds trade pads");
        apply(&mut app, Act::Assign(0, 1));
        assert_eq!(on(&app), [Some(1), Some(3)], "an empty pad is simply taken");
        apply(&mut app, Act::Number);
        apply(&mut app, Act::DoneNumbering);
        assert_eq!(app.live.pads(), [49, 57, 36], "numbering nothing changes nothing");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A pad that starts sending another note keeps its sound, and so do pads numbered in a new order.
    #[test]
    fn a_pad_keeps_its_sound_whatever_note_it_sends() {
        let dir = std::env::temp_dir().join(format!("live-teach-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        for (i, note) in [36u8, 38].into_iter().enumerate() {
            app.live.teach_pad(i + 1, note);
            app.live.song_mut().expect("a song").pads.push(LivePadSpec { note, ..LivePadSpec::default() });
        }
        assert_eq!(app.live.pad_number(41), None);
        apply(&mut app, Act::Teach(2, 41));
        assert_eq!((app.live.pad_number(41), app.live.pad_number(38)), (Some(2), Some(2)), "both of its notes are pad 2");
        assert_eq!(app.live.set().expect("a set").aliases, [(41, 38)], "the player hears the new note as the pad's own");
        apply(&mut app, Act::Number);
        app.live.fresh = vec![38, 36];
        learn_fresh_note(&mut app);
        apply(&mut app, Act::DoneNumbering);
        assert_eq!((app.live.pad_number(38), app.live.pad_number(36)), (Some(1), Some(2)));
        assert_eq!((app.live.heard_as(38), app.live.sent_by(36)), (36, 38), "a sound stays with its pad's number");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// Kits are saved with their device and not in the show, come back after a restart, and leave
    /// with their device.
    #[test]
    fn kits_belong_to_their_device() {
        let dir = std::env::temp_dir().join(format!("live-kits-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut first = app(&dir);
        first.live.teach_pad(1, 49);
        apply(&mut first, Act::AddKit);
        first.live.song_mut().unwrap().name = "Mine".into();
        apply(&mut first, Act::AddOn(49));
        first.live.song_mut().unwrap().pads[0].sound = "a.wav".into();
        first.live.touch();
        first.live.autosave();
        let show = crate::live_mode::LiveShow::load(&dir.join("show.dawlive")).unwrap();
        assert!(show.songs.iter().all(|s| s.name != "Mine"), "the show file holds songs only");

        // Another show numbers its pads by other ids: the kit's sound is still on pad 1.
        crate::live_mode::LiveShow { pad_notes: vec![60], ..show }.save(&dir.join("show.dawlive")).unwrap();
        let mut again = app(&dir);
        let names = |app: &SoundApp| app.live.show.songs.iter().filter(|s| s.kit).map(|s| s.name.clone()).collect::<Vec<_>>();
        assert_eq!(names(&again), ["Mine"]);
        assert_eq!(again.live.pad_number(49), Some(1));
        assert_eq!(again.live.show.songs.last().unwrap().pads[0].note, again.live.pads()[0]);

        again.live.add_device("Other");
        assert!(names(&again).is_empty());
        apply(&mut again, Act::Device(0));
        assert_eq!(names(&again), ["Mine"]);
        assert!(!again.live.remove_device(), "a device with kits is not forgotten");
        again.live.song = again.live.kits_start();
        apply(&mut again, Act::KitToSetlist);
        assert_eq!(names(&again), ["Mine"], "the kit stays when a copy joins the setlist");
        apply(&mut again, Act::DeleteKit);
        assert_eq!(names(&again), ["Mine"], "a song is not deleted as a kit");
        std::fs::remove_dir_all(&dir).ok();
    }

    /// The pads are live whenever the Live screen is in front, every time it is opened, and a tile's
    /// button switches its sound between looping and playing once.
    #[test]
    fn opening_the_screen_is_going_live() {
        use crate::daw::Screen;
        use egui_kittest::kittest::Queryable;
        let dir = std::env::temp_dir().join(format!("live-always-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        app.live.teach_pad(1, 49);
        app.live.song_mut().expect("a song").pads.push(LivePadSpec {
            note: 49,
            name: "one".into(),
            sound: "one.wav".into(),
            ..LivePadSpec::default()
        });
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 720.0)).build_ui_state(
            |ui, app: &mut SoundApp| {
                app.logic(ui.ctx());
                if ui.ctx().cumulative_pass_nr() > 0 {
                    crate::daw::show(app, ui);
                }
            },
            app,
        );
        for (screen, setlist, live) in [
            (Screen::Live, false, true),
            (Screen::Studio, false, false),
            (Screen::Live, false, true),
            (Screen::Live, true, false),
            (Screen::Live, false, true),
        ] {
            h.state_mut().ui.daw.screen = screen;
            h.state_mut().ui.daw.session_setlist = setlist;
            h.step();
            h.step();
            assert_eq!(h.state().live.staged.is_some(), live, "{screen:?}, session setlist {setlist}");
        }
        h.state_mut().live.add_song();
        h.step();
        h.step();
        assert_eq!(h.state().live.staged, Some(1), "the song in front is the one the pads play");
        h.state_mut().live.song = 0;
        h.step();
        let looping = |h: &egui_kittest::Harness<SoundApp>| h.state().live.song().unwrap().pads[0].looping;
        for (label, after) in [("Once", true), ("Loop", false)] {
            h.get_by_label(&format!("{} one", text(label))).click();
            h.step();
            h.step();
            assert_eq!(looping(&h), after);
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    /// A sound dragged from its tile lands on the pad it is dropped on; one already there trades.
    #[test]
    fn dragging_a_tile_moves_its_sound() {
        let dir = std::env::temp_dir().join(format!("live-drag-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut app = app(&dir);
        for (i, note) in [49, 57, 51, 48].into_iter().enumerate() {
            app.live.teach_pad(i + 1, note);
        }
        for (note, name) in [(49u8, "one"), (57, "two")] {
            let sound = format!("{name}.wav");
            app.live.song_mut().expect("a song").pads.push(LivePadSpec { note, name: name.into(), sound, ..LivePadSpec::default() });
        }
        let mut h = egui_kittest::Harness::builder().with_size(vec2(1280.0, 720.0)).build_ui_state(
            |ui, app: &mut SoundApp| {
                app.logic(ui.ctx());
                if ui.ctx().cumulative_pass_nr() == 0 {
                    return; // The fonts arrive with the next pass.
                }
                let mut act = None;
                controller(app, ui, &mut act);
                if let Some(act) = act {
                    apply(app, act);
                }
            },
            app,
        );
        let mut drag = |from: &str, to: &str| {
            use egui_kittest::kittest::Queryable;
            let (from, to) = (h.get_by_label(from).rect().center(), h.get_by_label(to).rect().center());
            h.drag_at(from);
            h.step();
            h.hover_at(from + (to - from) * 0.5);
            h.step();
            h.hover_at(to);
            h.step();
            h.drop_at(to);
            h.step();
            h.step();
            h.state().live.song().unwrap().pads.iter().map(|p| p.note).collect::<Vec<_>>()
        };
        let empty = format!("4 {}", text("Choose a sound"));
        assert_eq!(drag("1 one", &empty), [48, 57], "an empty pad is taken");
        assert_eq!(drag("4 one", "2 two"), [57, 48], "two sounds trade pads");
        assert_eq!(drag("2 one", text("Trash can")), [48], "the trash can takes a sound off its pad");
        apply(h.state_mut(), Act::AddOn(57));
        h.state_mut().live.song_mut().unwrap().pads[1].sound = "new.wav".into();
        apply(h.state_mut(), Act::Restore);
        let live = &h.state().live;
        let back = live.song().unwrap().pads.last().unwrap();
        assert_eq!((back.name.as_str(), live.pad_number(back.note)), ("one", Some(1)), "its own pad is taken, so a free one gets it");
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
        app.stage_live();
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
            pad_notes: Vec::new(),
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
            if app.live.trash_pad(index) {
                app.live.message = text("Taken off its pad: click the trash can to put it back").to_owned();
            }
        }
        Act::Restore => {
            app.live.message = if app.live.restore_pad() { text("Put back on its pad") } else { text("No pad is free: empty one first") }.to_owned();
        }
        Act::Hit(note) => app.hit_pad(note),
        Act::Wind(file) => app.preview_wind(file),
        Act::Learn(index) => app.learn_pad(index),
        Act::MapAll => app.map_pads(0),
        Act::StopMapping => app.stop_mapping(),
        Act::Number => app.number_pads(),
        Act::DoneNumbering => app.finish_numbering(),
        Act::Assign(index, number) => {
            app.live.assign_pad(index, number);
        }
        Act::AddOn(note) => {
            // A row left without a sound on this pad is used again rather than doubled.
            let row = app.live.song().and_then(|s| s.pads.iter().position(|p| p.note == note));
            app.live.picking = row.or_else(|| {
                app.live.add_pad()?.note = note;
                Some(app.live.song()?.pads.len() - 1)
            });
        }
        Act::Teach(number, note) => {
            if app.live.teach_pad(number, note) {
                app.live.message = crate::localized_format!("Pad {number} remembered", number = number);
            }
        }
        Act::Device(index) => {
            app.live.use_device(index);
            app.after_song_list_changed();
        }
        Act::AddDevice => {
            // Named after what is plugged in, when that is a controller.
            let ports = app.midi_inputs.as_ref().map(|m| m.ports()).unwrap_or_default();
            let port = ports.iter().find(|p| p.enabled && !p.name.contains("Midi Through")).map(|p| p.name.clone());
            app.live.add_device(&port.unwrap_or_else(|| text("New device").to_owned()));
            app.after_song_list_changed();
            app.number_pads();
        }
        Act::RemoveDevice => {
            app.live.remove_device();
            app.after_song_list_changed();
        }
        Act::AddKit => {
            app.live.add_kit();
            app.after_song_list_changed();
        }
        Act::SaveAsKit => {
            if app.live.save_as_kit() {
                app.live.message = text("Saved as a kit: this is the copy").to_owned();
            }
            app.after_song_list_changed();
        }
        Act::KitToSetlist => {
            if app.live.kit_to_setlist() {
                app.live.message = text("Added to the end of the setlist").to_owned();
            }
            app.after_song_list_changed();
        }
        Act::DeleteKit => {
            app.live.delete_kit();
            app.after_song_list_changed();
        }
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
                    loop_from: 0.0,
                    toggle: true,
                    exclusive: false,
                    // A wind that fades in and out is what its pad is for, and a storm takes its
                    // time coming up and going away.
                    fade_in: 3.5,
                    fade_out: 4.5,
                });
                app.live.touch();
            }
        }
        Act::Loop(index) => {
            if let Some(pad) = app.live.song_mut().and_then(|s| s.pads.get_mut(index)) {
                pad.looping = !pad.looping;
                app.live.touch();
            }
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
        ui.label(RichText::new(text("From your songs and kits")).font(regular(11.0)).color(t.text_dim));
        egui::ScrollArea::vertical().id_salt("live_song_sounds").auto_shrink([false, true]).max_height(260.0).show(ui, |ui| {
            for (at, song) in app.live.show.songs.iter().enumerate().filter(|(_, s)| s.pads.iter().any(|p| !p.sound.trim().is_empty())) {
                egui::CollapsingHeader::new(&song.name).id_salt(("live_song_sounds", at)).show(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        for pad in song.pads.iter().filter(|p| !p.sound.trim().is_empty()) {
                            let file = std::path::Path::new(&pad.sound).file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            let name = if pad.name.trim().is_empty() { file } else { pad.name.clone() };
                            if ui.button(&name).clicked() {
                                picked = Some((pad.sound.clone(), name));
                            }
                        }
                    });
                });
            }
        });
        ui.separator();
        ui.label(RichText::new(text("From your sound library")).font(regular(11.0)).color(t.text_dim));
        let library = &app.library.installed;
        egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(320.0).show(ui, |ui| {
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
            pad.loop_from = 0.0;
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
