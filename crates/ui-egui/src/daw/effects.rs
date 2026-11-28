//! The plain-language effects list: what you want to hear, not a plugin catalogue.
//!
//! A track's inserts have always been there, but reaching one meant knowing that effects live in a
//! column of numbered slots. **Add effect** on the DAW bar (and the track's own menu) opens this
//! list for the selected track: pick Reverb, Delay and so on, and the plugin lands on the first
//! free insert with its window open, ready to adjust.

use super::chrome::pill;
use crate::SoundApp;
use crate::localization::text;
use crate::theme::bold;
use egui::Ui;
use serde_json::json;
use soundcraft_model::TrackId;

/// One effect as the list offers it: what it does in a few words, and the plugin behind it.
pub struct Effect {
    pub name: &'static str,
    pub about: &'static str,
    pub plugin: &'static str,
}

/// The everyday effects, in the order a mix usually reaches for them.
pub const EFFECTS: &[Effect] = &[
    Effect { name: "Reverb", about: "Space and depth: the everyday reverb", plugin: "room_reverb" },
    Effect { name: "Plate Reverb", about: "Brighter and longer, for vocals and strings", plugin: "plate_reverb" },
    Effect { name: "Delay", about: "Echoes you can set to the song's beat", plugin: "mod_delay" },
    Effect { name: "Chorus", about: "Widens a sound with a gentle shimmer", plugin: "chorus" },
    Effect { name: "Phaser", about: "A slow sweeping swirl", plugin: "phaser" },
    Effect { name: "Compressor", about: "Evens out the loud and quiet parts", plugin: "compressor" },
    Effect { name: "EQ", about: "Shapes the tone: less rumble, more air", plugin: "eq_7band" },
    Effect { name: "Saturation", about: "Adds warmth and grit", plugin: "saturator" },
    Effect { name: "Pitch Shifter", about: "Moves the sound up or down, an octave each way", plugin: "pitch_shifter" },
    Effect { name: "Gate", about: "Silences the bleed between hits", plugin: "expander_gate" },
    Effect { name: "Tremolo", about: "Pulses the level in time", plugin: "tremolo" },
    Effect { name: "Auto Filter", about: "A filter that opens and closes by itself", plugin: "auto_filter" },
    Effect { name: "Stereo Width", about: "Wider or narrower, with the bass kept centred", plugin: "stereo_width" },
    Effect { name: "Transient Shaper", about: "More or less attack on every hit", plugin: "transient_shaper" },
    Effect { name: "Harmonizer", about: "Two copies tuned to intervals you choose", plugin: "harmonizer" },
    Effect { name: "Octaver", about: "An octave below and an octave above", plugin: "pitch_octaver" },
    Effect { name: "Pitch Glide", about: "Bends the pitch with its Pedal control", plugin: "pitch_glide" },
    Effect { name: "Microshift", about: "Wide doubling that keeps the pitch", plugin: "pitch_detune" },
];

/// The track the bar's button acts on: the first one selected.
pub fn selected(app: &SoundApp) -> Option<TrackId> {
    app.engine.session().edit.selected_tracks.first().copied()
}

/// The first insert slot `id` has free, if any.
fn free_slot(app: &SoundApp, id: TrackId) -> Option<usize> {
    app.engine.session().track(id)?.mixer.inserts.iter().position(Option::is_none)
}

/// Put `plugin` on the track's first free insert and open its window, as picking it from the
/// Mixer's insert menu does.
pub fn add(app: &mut SoundApp, id: TrackId, plugin: &str) {
    let name = app.engine.session().track(id).map(|t| t.name.clone()).unwrap_or_default();
    let Some(slot) = free_slot(app, id) else {
        app.ui.status = crate::localized_format!("{} has no free effect slot", name);
        return;
    };
    match app.run("mix.insert", json!({ "track": id.0, "slot": slot, "plugin": plugin })) {
        Ok(_) => {
            app.pending_open = Some((id, slot));
            let effect = EFFECTS.iter().find(|e| e.plugin == plugin).map_or(plugin, |e| e.name);
            app.ui.status = crate::localized_format!("{} added to {} — adjust it in its window", effect, name);
        }
        Err(e) => app.ui.status = e,
    }
}

/// The name an effect is shown by: the friendly list's, else the plugin's short name.
fn effect_name(plugin: &str) -> String {
    if let Some(effect) = EFFECTS.iter().find(|e| e.plugin == plugin) {
        return effect.name.to_owned();
    }
    crate::mix_window::plugin_info(plugin).map_or_else(|| plugin.to_owned(), |p| p.short_name.to_owned())
}

/// The effects a track already has, by slot.
fn current(app: &SoundApp, id: TrackId) -> Vec<(usize, String)> {
    app.engine
        .session()
        .track(id)
        .map(|t| t.mixer.inserts.iter().enumerate().filter_map(|(slot, ins)| ins.as_ref().map(|i| (slot, i.plugin.clone()))).collect())
        .unwrap_or_default()
}

/// The panel on a track header's FX key: what the track has, with a click to open or remove each
/// one, and the effects to add below it. Adding leaves the panel open, so the new effect appears in
/// the list right where it was clicked.
pub fn panel(app: &mut SoundApp, ui: &mut Ui, id: TrackId) {
    ui.set_min_width(240.0);
    let effects = current(app, id);
    ui.label(egui::RichText::new(text("On this track")).font(bold(12.0)));
    if effects.is_empty() {
        ui.weak(text("No effects yet"));
    }
    for (slot, plugin) in effects {
        ui.horizontal(|ui| {
            if ui.button(effect_name(&plugin)).on_hover_text(text("Open its window")).clicked() {
                app.pending_open = Some((id, slot));
                ui.close();
            }
            if crate::widgets::close_button(ui, "Remove effect").clicked() {
                if let Err(e) = app.run("mix.insert_remove", json!({"track": id.0, "slot": slot})) {
                    app.ui.status = e;
                }
            }
        });
    }
    ui.separator();
    ui.label(egui::RichText::new(text("Add an effect")).font(bold(12.0)));
    for effect in EFFECTS {
        if ui.button(effect.name).on_hover_text(effect.about).clicked() {
            add(app, id, effect.plugin);
        }
    }
    match free_slot(app, id) {
        Some(_) => {
            if ui.button(text("More effects…")).on_hover_text(text("Every built-in and installed plugin, by category")).clicked() {
                open_picker(app, id);
                ui.close();
            }
        }
        None => {
            ui.weak(text("Every effect slot on this track is in use"));
        }
    }
}

/// The list itself: an effect per row, then the full plugin window for anything not named here.
pub fn menu(app: &mut SoundApp, ui: &mut Ui, id: TrackId) {
    ui.label(egui::RichText::new(text("Add an effect")).font(bold(12.0)));
    for effect in EFFECTS {
        if ui.button(effect.name).on_hover_text(effect.about).clicked() {
            add(app, id, effect.plugin);
            ui.close();
        }
    }
    ui.separator();
    match free_slot(app, id) {
        Some(_) => {
            if ui.button(text("More effects…")).on_hover_text(text("Every built-in and installed plugin, by category")).clicked() {
                open_picker(app, id);
                ui.close();
            }
        }
        None => {
            ui.weak(text("Every effect slot on this track is in use"));
        }
    }
}

/// **More effects…** opens the complete list in a window of its own, adding to the track's next
/// free slot. A window rather than a submenu of the panel: the list's own categories are menus,
/// and a menu inside the FX panel closed as soon as the pointer left it for the category.
pub fn open_picker(app: &mut SoundApp, id: TrackId) {
    app.ui.insert_picker = Some(id);
}

/// Draw the complete effect list for the track `open_picker` chose; picking one closes the window.
/// It targets whatever slot is free when it draws, so it is never letting an effect replace an
/// effect it just added.
pub fn picker_window(app: &mut SoundApp, ctx: &egui::Context) {
    let Some(id) = app.ui.insert_picker else { return };
    let Some(name) = app.engine.session().track(id).map(|t| t.name.clone()) else {
        app.ui.insert_picker = None;
        return;
    };
    let before = current(app, id).len();
    let mut open = true;
    egui::Window::new(format!("{} · {name}", text("Add an effect")))
        .id(egui::Id::unique("insert_picker"))
        .open(&mut open)
        .collapsible(false)
        .default_width(260.0)
        .show(ctx, |ui| {
            ui.set_min_width(240.0);
            match free_slot(app, id) {
                Some(slot) => crate::mix_window::plugin_menu(app, ui, id, slot, false),
                None => {
                    ui.weak(text("Every effect slot on this track is in use"));
                }
            }
        });
    // The effect has landed on the track: the window's work is done and its own window is open.
    if !open || current(app, id).len() != before {
        app.ui.insert_picker = None;
    }
}

/// **Add effect** on the DAW bar: the same list, for the selected track. Disabled when nothing is
/// selected, so the button never looks live while doing nothing.
pub fn bar_button(app: &mut SoundApp, ui: &mut Ui) {
    let target = selected(app);
    let resp = pill(ui, text("Add effect"), false, target.is_some());
    let resp = resp.on_hover_text(match target.and_then(|id| app.engine.session().track(id).map(|t| t.name.clone())) {
        Some(name) => crate::localized_format!("Add reverb, delay and more to {}", name),
        None => text("Select a track first").to_owned(),
    });
    egui::Popup::menu(&resp).close_behavior(egui::PopupCloseBehavior::CloseOnClick).show(|ui| {
        if let Some(id) = target {
            ui.set_min_width(220.0);
            menu(app, ui, id);
        }
    });
    ui.add_space(2.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every listed effect must be a real, built-in effect: a typo would add nothing and leave the
    /// track unchanged.
    #[test]
    fn every_effect_is_a_built_in_effect_plugin() {
        let mut names: Vec<&str> = Vec::new();
        for effect in EFFECTS {
            let info = soundcraft_dsp::plugin_info(effect.plugin).unwrap_or_else(|| panic!("{}: `{}` is not a plugin", effect.name, effect.plugin));
            assert!(!info.is_instrument, "{} names an instrument", effect.name);
            assert!(!effect.about.trim().is_empty(), "{} needs a description", effect.name);
            assert!(!names.contains(&effect.name), "{} is listed twice", effect.name);
            names.push(effect.name);
        }
    }

    /// Adding an effect has to land on the track's inserts and fill the next slot on the next add,
    /// which is what makes the list useful on any track.
    #[test]
    fn adding_effects_fills_the_tracks_inserts_in_order() {
        let _palette = crate::theme::lock_test_palette();
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, crate::Services::default());
        app.run("track.new", json!({ "kind": "audio", "name": "Guitar" })).unwrap();
        let id = app.engine.session().tracks.iter().rev().find(|t| t.name == "Guitar").expect("the new track").id;
        add(&mut app, id, EFFECTS[0].plugin);
        add(&mut app, id, EFFECTS[2].plugin);
        let track = app.engine.session().track(id).expect("the track");
        assert_eq!(track.mixer.inserts[0].as_ref().map(|i| i.plugin.as_str()), Some(EFFECTS[0].plugin));
        assert_eq!(track.mixer.inserts[1].as_ref().map(|i| i.plugin.as_str()), Some(EFFECTS[2].plugin));
        assert_eq!(app.pending_open, Some((id, 1)), "the last effect opens its window");
    }
}
