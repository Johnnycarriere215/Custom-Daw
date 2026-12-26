//! SoundCraft Setup for Windows: one executable that installs SoundCraft for the current
//! account, adds Start menu and desktop shortcuts, registers the app and can start it at the end.
//! The Windows build is embedded at build time; packaging/windows/setup.sh builds it.

#![cfg_attr(all(windows, not(test)), windows_subsystem = "windows")]

mod install;

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::time::Duration;

use eframe::egui;
use egui::{Color32, CornerRadius, FontId, RichText};

const LOGO_PNG: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/128x128/apps/ai.storyteller.soundcraft.png");
const ICON_PNG: &[u8] = include_bytes!("../../../assets/app-icon/hicolor/256x256/apps/ai.storyteller.soundcraft.png");
const PAYLOAD: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/payload.zip"));

const PRODUCT: &str = "SoundCraft";
const TAGLINE: &str = "Digital audio workstation";
const PUBLISHER: &str = "Learning Machines LLC";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const BG: Color32 = Color32::from_rgb(0x17, 0x19, 0x1d);
const PANEL: Color32 = Color32::from_rgb(0x21, 0x25, 0x2c);
const TEXT: Color32 = Color32::from_rgb(0xee, 0xf1, 0xf5);
const MUTED: Color32 = Color32::from_rgb(0x9a, 0xa5, 0xb4);
const ACCENT: Color32 = Color32::from_rgb(0x4c, 0x8f, 0xe8);
const OK: Color32 = Color32::from_rgb(0x4c, 0xc9, 0x8a);
const ERROR: Color32 = Color32::from_rgb(0xf0, 0x6a, 0x5e);

enum Event {
    Step(&'static str, f32),
    Done(Result<PathBuf, String>),
}

struct SetupApp {
    logo: Option<egui::TextureHandle>,
    rx: Option<Receiver<Event>>,
    step: &'static str,
    progress: f32,
    outcome: Option<Result<PathBuf, String>>,
    auto_open: bool,
    launch: bool,
}

impl SetupApp {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        let mut visuals = egui::Visuals::dark();
        visuals.panel_fill = BG;
        visuals.window_fill = BG;
        visuals.override_text_color = Some(TEXT);
        visuals.widgets.inactive.corner_radius = CornerRadius::same(8);
        visuals.widgets.hovered.corner_radius = CornerRadius::same(8);
        visuals.widgets.active.corner_radius = CornerRadius::same(8);
        cc.egui_ctx.set_visuals(visuals);
        let logo = decode_png(LOGO_PNG).map(|img| cc.egui_ctx.load_texture("setup-logo", img, egui::TextureOptions::LINEAR));
        Self { logo, rx: None, step: "Preparing the install", progress: 0.0, outcome: None, auto_open: true, launch: false }
    }

    fn poll(&mut self) {
        let Some(rx) = self.rx.take() else { return };
        let mut keep = true;
        while let Ok(event) = rx.try_recv() {
            match event {
                Event::Step(step, progress) => {
                    self.step = step;
                    self.progress = progress;
                }
                Event::Done(result) => {
                    keep = false;
                    self.launch = self.auto_open && result.is_ok();
                    self.outcome = Some(result);
                }
            }
        }
        if keep {
            self.rx = Some(rx);
        }
    }

    fn start(&mut self, ctx: &egui::Context) {
        self.outcome = None;
        self.progress = 0.0;
        self.step = "Preparing the install";
        let (tx, rx) = channel();
        self.rx = Some(rx);
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut report = |step: &'static str, fraction: f32| {
                let _ = tx.send(Event::Step(step, fraction));
                ctx.request_repaint();
            };
            let result = install::install(PAYLOAD, &mut report);
            let _ = tx.send(Event::Done(result));
            ctx.request_repaint();
        });
    }

    fn open_and_close(&mut self, ctx: &egui::Context) {
        if let Some(Ok(exe)) = &self.outcome {
            let _ = install::open(exe);
        }
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }

    fn header(&self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            if let Some(logo) = &self.logo {
                let image = egui::Image::new(egui::load::SizedTexture::new(logo.id(), egui::vec2(76.0, 76.0)));
                ui.add(image);
                ui.add_space(10.0);
            }
            ui.vertical(|ui| {
                ui.label(RichText::new(PRODUCT).font(FontId::proportional(36.0)).strong().color(TEXT));
                ui.label(RichText::new(TAGLINE).font(FontId::proportional(16.0)).color(MUTED));
                ui.label(RichText::new(format!("Version {VERSION}")).font(FontId::proportional(13.0)).color(MUTED));
            });
        });
    }

    fn welcome_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.label(RichText::new("Install SoundCraft for this account").font(FontId::proportional(20.0)).strong());
        ui.add_space(4.0);
        ui.label(RichText::new("It takes a few seconds and needs no administrator rights.").color(MUTED));
        ui.add_space(14.0);
        ui.label(RichText::new("Install folder").font(FontId::proportional(12.0)).color(MUTED));
        ui.label(RichText::new(install::install_dir().display().to_string()).monospace().color(TEXT));
        ui.add_space(16.0);
        ui.checkbox(&mut self.auto_open, RichText::new("Open SoundCraft when the install finishes"));
        ui.add_space(18.0);
        if primary_button(ui, "Install SoundCraft").clicked() {
            self.start(ctx);
        }
        ui.add_space(16.0);
        ui.label(
            RichText::new("Adds Start menu and desktop shortcuts, and an Uninstall entry in Windows Settings.")
                .font(FontId::proportional(12.0))
                .color(MUTED),
        );
        ui.label(RichText::new(format!("Publisher: {PUBLISHER}")).font(FontId::proportional(12.0)).color(MUTED));
    }

    fn progress_page(&self, ui: &mut egui::Ui) {
        ui.label(RichText::new("Installing SoundCraft").font(FontId::proportional(20.0)).strong());
        ui.add_space(10.0);
        ui.label(RichText::new(self.step).color(MUTED));
        ui.add_space(14.0);
        ui.add(egui::ProgressBar::new(self.progress).show_percentage().animate(true));
    }

    fn result_page(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        match self.outcome.clone() {
            Some(Ok(exe)) => {
                ui.label(RichText::new("SoundCraft is installed").font(FontId::proportional(20.0)).strong().color(OK));
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Version {VERSION} is ready. You can start it now or from the Start menu.")).color(MUTED));
                ui.add_space(6.0);
                ui.label(RichText::new(exe.display().to_string()).monospace().color(TEXT));
                ui.add_space(18.0);
                if primary_button(ui, "Open SoundCraft").clicked() {
                    self.open_and_close(ctx);
                }
                ui.add_space(8.0);
                if ui.add(egui::Button::new("Close").min_size(egui::vec2(ui.available_width(), 36.0))).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            Some(Err(message)) => {
                ui.label(RichText::new("The install did not finish").font(FontId::proportional(20.0)).strong().color(ERROR));
                ui.add_space(8.0);
                ui.label(RichText::new(message).color(TEXT));
                ui.add_space(18.0);
                if primary_button(ui, "Try Again").clicked() {
                    self.start(ctx);
                }
                ui.add_space(8.0);
                if ui.add(egui::Button::new("Close").min_size(egui::vec2(ui.available_width(), 36.0))).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            }
            None => {}
        }
    }
}

impl eframe::App for SetupApp {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.poll();
        if self.launch && self.outcome.is_some() {
            self.launch = false;
            self.open_and_close(ctx);
        }
        if self.rx.is_some() {
            ctx.request_repaint_after(Duration::from_millis(60));
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(30))).show(ui, |ui| {
            self.header(ui);
            ui.add_space(22.0);
            egui::Frame::new().fill(PANEL).corner_radius(16).inner_margin(egui::Margin::same(24)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if self.outcome.is_some() {
                    self.result_page(ui, &ctx);
                } else if self.rx.is_some() {
                    self.progress_page(ui);
                } else {
                    self.welcome_page(ui, &ctx);
                }
            });
        });
    }
}

/// The one wide call-to-action button the current page offers.
fn primary_button(ui: &mut egui::Ui, label: &str) -> egui::Response {
    let button = egui::Button::new(RichText::new(label).font(FontId::proportional(18.0)).strong().color(Color32::WHITE))
        .fill(ACCENT)
        .corner_radius(10)
        .min_size(egui::vec2(ui.available_width(), 46.0));
    ui.add(button)
}

fn decode_png(bytes: &[u8]) -> Option<egui::ColorImage> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [image.width() as usize, image.height() as usize];
    Some(egui::ColorImage::from_rgba_unmultiplied(size, image.as_raw()))
}

fn icon_data(bytes: &[u8]) -> Option<egui::IconData> {
    let image = image::load_from_memory(bytes).ok()?.to_rgba8();
    Some(egui::IconData { rgba: image.as_raw().clone(), width: image.width(), height: image.height() })
}

fn main() -> eframe::Result {
    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SoundCraft Setup")
        .with_inner_size([580.0, 500.0])
        .with_resizable(false)
        .with_app_id("ai.storyteller.soundcraft.setup");
    if let Some(icon) = icon_data(ICON_PNG) {
        viewport = viewport.with_icon(icon);
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native("SoundCraft Setup", options, Box::new(|cc| Ok(Box::new(SetupApp::new(cc)))))
}
