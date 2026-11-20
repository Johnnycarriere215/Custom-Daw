//! The floating Mixer: the Mix window's own strips, in a window that stays on screen while the
//! Edit window or Live mode is in front.

use crate::SoundApp;
use crate::theme::Tokens;

const DEFAULT_SIZE: [f32; 2] = [1180.0, 540.0];
/// Below the menu bar and the DAW bar, clear of the window's top-left corner.
const DEFAULT_POS: [f32; 2] = [200.0, 210.0];
const MIN_SIZE: [f32; 2] = [420.0, 260.0];

/// Draw the Mixer when `ui.daw.mixer_float` is on. Its position and size come back into the saved
/// UI state every frame, so it reopens where it was left.
pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    let saved = app.ui.daw.mixer_rect;
    let mut open = true;
    let mut window = egui::Window::new(crate::localization::text("Mixer"))
        .id(egui::Id::unique("daw_mixer"))
        .resizable(true)
        .default_size(DEFAULT_SIZE)
        .default_pos(egui::pos2(DEFAULT_POS[0], DEFAULT_POS[1]))
        .min_size(egui::vec2(MIN_SIZE[0], MIN_SIZE[1]))
        .open(&mut open);
    if let Some([x, y, width, height]) = saved {
        window = window.default_pos(egui::pos2(x, y)).default_size(egui::vec2(width.max(MIN_SIZE[0]), height.max(MIN_SIZE[1])));
    }
    let t = Tokens::current();
    let response = window.frame(egui::Frame::NONE.fill(t.panel_bg2).inner_margin(6)).show(ctx, |ui| {
        ui.set_min_height(MIN_SIZE[1]);
        crate::mix_window::content(app, ui);
    });
    if let Some(inner) = response {
        let rect = inner.response.rect;
        app.ui.daw.mixer_rect = Some([rect.min.x, rect.min.y, rect.size().x, rect.size().y]);
    }
    if !open {
        app.ui.daw.mixer_float = false;
    }
}
