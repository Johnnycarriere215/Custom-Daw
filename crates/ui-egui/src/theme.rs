//! Design tokens and the named palettes that ship with the app. Colours were chosen by eye; they
//! are ours. Everything painted reads [`Tokens::current`], so a palette changes the whole app.

use egui::{Color32, FontFamily, FontId};
use soundcraft_model::EditMode;
use std::sync::atomic::{AtomicU8, Ordering};

/// Whether the Light palette is active. Dark is the default (the incumbent is dark-only).
static ACTIVE: AtomicU8 = AtomicU8::new(Palette::FlStudio as u8);

/// Unit tests that change or read the process-wide palette must own it until their assertions
/// finish. The lock is re-entrant per thread, so a test may hold it and still build apps
/// (`SoundApp::new` takes it too) without deadlocking itself.
#[cfg(test)]
pub(crate) fn lock_test_palette() -> TestPaletteGuard {
    TestPaletteGuard::acquire()
}

/// RAII handle for the re-entrant, per-thread test palette lock; see [`lock_test_palette`].
#[cfg(test)]
pub(crate) struct TestPaletteGuard;

#[cfg(test)]
impl TestPaletteGuard {
    fn acquire() -> Self {
        palette_lock::acquire();
        Self
    }
}

#[cfg(test)]
impl Drop for TestPaletteGuard {
    fn drop(&mut self) {
        palette_lock::release();
    }
}

#[cfg(test)]
mod palette_lock {
    use std::cell::{Cell, RefCell};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    static PALETTE: Mutex<()> = Mutex::new(());

    thread_local! {
        /// How many guards this thread holds; the OS lock is taken on 0→1 and released on 1→0.
        static DEPTH: Cell<usize> = const { Cell::new(0) };
        static GUARD: RefCell<Option<MutexGuard<'static, ()>>> = const { RefCell::new(None) };
    }

    pub(super) fn acquire() {
        DEPTH.with(|depth| {
            if depth.get() == 0 {
                GUARD.with(|guard| *guard.borrow_mut() = Some(PALETTE.lock().unwrap_or_else(PoisonError::into_inner)));
            }
            depth.set(depth.get() + 1);
        });
    }

    pub(super) fn release() {
        DEPTH.with(|depth| {
            let left = depth.get().saturating_sub(1);
            depth.set(left);
            if left == 0 {
                GUARD.with(|guard| *guard.borrow_mut() = None);
            }
        });
    }
}

/// The Appearance setting (`ui.theme {mode}`). FL Studio is the default: a dark slate theme with
/// orange highlights, modelled on the FL Studio window layout. Bright, Dark and Light are the
/// original studio palettes, QWorkspace the slate-and-cyan desktop theme, Midnight the deep-violet
/// one, and System follows the desktop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    System,
    Dark,
    Light,
    Bright,
    #[default]
    FlStudio,
    QWorkspace,
    Midnight,
}

impl ThemeMode {
    /// The picker's order: the default first, then the others, then the desktop-following one.
    pub const ALL: [Self; 7] = [Self::FlStudio, Self::Bright, Self::Dark, Self::Light, Self::QWorkspace, Self::Midnight, Self::System];

    pub const fn label(self) -> &'static str {
        match self {
            Self::System => "System",
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Bright => "Bright",
            Self::FlStudio => "FL Studio",
            Self::QWorkspace => "QWorkspace",
            Self::Midnight => "Midnight",
        }
    }

    /// The id used in `ui.theme {"mode": …}` and in the saved UI prefs.
    pub const fn id(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Dark => "dark",
            Self::Light => "light",
            Self::Bright => "bright",
            Self::FlStudio => "fl",
            Self::QWorkspace => "qworkspace",
            Self::Midnight => "midnight",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().to_ascii_lowercase();
        Self::ALL.into_iter().find(|m| m.id().eq_ignore_ascii_case(&s) || serde_name(*m) == s)
    }
}

/// The name `serde` writes for a mode (`flstudio`, `qworkspace`, …), which differs from [`ThemeMode::id`]
/// for FL Studio.
fn serde_name(mode: ThemeMode) -> &'static str {
    match mode {
        ThemeMode::System => "system",
        ThemeMode::Dark => "dark",
        ThemeMode::Light => "light",
        ThemeMode::Bright => "bright",
        ThemeMode::FlStudio => "flstudio",
        ThemeMode::QWorkspace => "qworkspace",
        ThemeMode::Midnight => "midnight",
    }
}

/// A saved theme this build does not know (for example an old `kanagawa` value) falls back to the
/// default instead of rejecting the whole settings file, so the other saved settings still load.
impl<'de> serde::Deserialize<'de> for ThemeMode {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = <String as serde::Deserialize>::deserialize(deserializer)?;
        Ok(Self::parse(&name).unwrap_or_default())
    }
}

/// One complete set of colours. The active one is process-wide, exactly as the palette always was;
/// `System` resolves to [`Palette::Light`] or [`Palette::Dark`] each frame.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum Palette {
    Dark = 0,
    Light = 1,
    Bright = 2,
    QWorkspace = 3,
    Midnight = 4,
    #[default]
    FlStudio = 5,
}

impl Palette {
    pub const ALL: [Self; 6] = [Self::FlStudio, Self::Bright, Self::Dark, Self::Light, Self::QWorkspace, Self::Midnight];

    /// Whether this palette paints light surfaces and dark ink.
    pub const fn light(self) -> bool {
        matches!(self, Self::Light | Self::Bright)
    }

    pub const fn label(self) -> &'static str {
        match self {
            Self::Dark => "Dark",
            Self::Light => "Light",
            Self::Bright => "Bright",
            Self::FlStudio => "FL Studio",
            Self::QWorkspace => "QWorkspace",
            Self::Midnight => "Midnight",
        }
    }

    pub const fn tokens(self) -> Tokens {
        match self {
            Self::Dark => Tokens::DARK,
            Self::Light => Tokens::LIGHT,
            Self::Bright => Tokens::BRIGHT,
            Self::QWorkspace => Tokens::QWORKSPACE,
            Self::Midnight => Tokens::MIDNIGHT,
            Self::FlStudio => Tokens::FL_STUDIO,
        }
    }

    fn from_u8(v: u8) -> Self {
        match v {
            0 => Self::Dark,
            1 => Self::Light,
            3 => Self::QWorkspace,
            4 => Self::Midnight,
            5 => Self::FlStudio,
            _ => Self::Bright,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Tokens {
    pub window_bg: Color32,
    pub panel_bg: Color32,
    pub panel_bg2: Color32,
    pub toolbar_bg: Color32,
    pub toolbar_group: Color32,
    pub border: Color32,
    pub border_light: Color32,
    /// The lit top/left edge of raised panels: track headers and Mix strips.
    pub edge_light: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub text_dark: Color32,
    pub header_text: Color32,
    pub counter_bg: Color32,
    pub counter_text: Color32,
    pub counter_label: Color32,
    pub accent: Color32,
    pub accent_dark: Color32,
    pub mode_on: Color32,
    pub mode_on_text: Color32,
    pub mode_off_text: Color32,
    pub button: Color32,
    pub button_hi: Color32,
    pub button_border: Color32,
    pub name_field: Color32,
    pub name_field_sel: Color32,
    pub ruler_bg: Color32,
    pub ruler_label_bg: Color32,
    pub ruler_text: Color32,
    pub ruler_tick: Color32,
    pub tempo_ruler: Color32,
    pub meter_ruler: Color32,
    pub marker_ruler: Color32,
    pub playlist_bg: Color32,
    pub playlist_alt: Color32,
    pub grid_line: Color32,
    pub bar_line: Color32,
    pub selection: Color32,
    pub playhead: Color32,
    pub insertion: Color32,
    /// The playback line while the transport runs without recording: a mid grey, set well apart
    /// from `insertion` (the edit cursor stands beside it while playing) in both themes.
    pub playback: Color32,
    pub solo: Color32,
    pub mute: Color32,
    pub rec: Color32,
    pub input: Color32,
    pub auto_read: Color32,
    pub auto_write: Color32,
    pub auto_touch: Color32,
    pub auto_latch: Color32,
    pub meter_green: Color32,
    pub meter_yellow: Color32,
    pub meter_red: Color32,
    pub fader_track: Color32,
    pub strip_bg: Color32,
    pub strip_section: Color32,
    pub slot_bg: Color32,
    pub automation_line: Color32,
    /// Menu bar background.
    pub menu_bar: Color32,
    /// Outline of toolbar groups.
    pub group_border: Color32,
    /// Edit-mode cell, not selected.
    pub mode_off: Color32,
    /// Edit-mode cell, selected: one colour per mode so the active mode reads at a glance
    /// (see [`Tokens::edit_mode_on`]). The label on them is `mode_on_text`.
    pub mode_shuffle: Color32,
    pub mode_spot: Color32,
    pub mode_slip: Color32,
    pub mode_grid: Color32,
    pub mode_grid_relative: Color32,
    /// Counter-panel toggle (Grid, Count Off), off.
    pub counter_off: Color32,
    /// Outline of the counter panels.
    pub counter_border: Color32,
    /// Divider inside the counter panels.
    pub counter_rule: Color32,
    /// Smart-tool bracket, off.
    pub tool_bracket_off: Color32,
    /// Selected row in the Tracks, Groups and Clips lists.
    pub row_selected: Color32,
    /// Track-visible dot in the Tracks list.
    pub visible_dot: Color32,
    /// Big Counter background.
    pub big_counter_bg: Color32,
    /// Edit-window track header, selected.
    pub header_selected: Color32,
    /// Mix-window strip, selected.
    pub strip_selected: Color32,
    /// Marker names on the marker ruler.
    pub marker_text: Color32,
    /// Alternate-playlist lanes.
    pub playlist_lane: Color32,
    /// Universe overview background.
    pub universe_bg: Color32,
    /// Universe visible-area outline.
    pub universe_view: Color32,
    /// Meter background.
    pub meter_bg: Color32,
    /// Meter clip indicator, not clipped.
    pub meter_clip_off: Color32,
    /// Pan knob body.
    pub knob_bg: Color32,
    /// Pan knob outline.
    pub knob_ring: Color32,
    /// Pan knob pointer.
    pub knob_pointer: Color32,
    /// Mix-window section captions (INSERTS A-E, I/O…).
    pub section_label: Color32,
    /// Plugin slots, as Pro Tools draws them: the well they sit in, an empty slot, a used slot's
    /// face (top, bottom), a bypassed one's, and the dots, letters and arrows on them.
    pub slot_well: Color32,
    pub slot_empty: Color32,
    pub slot_face: [Color32; 2],
    pub slot_bypassed: [Color32; 2],
    pub slot_mark: Color32,
}

impl Tokens {
    pub const DARK: Tokens = Tokens {
        // Logic's dark chrome: neutral greys, never black, with one system blue for selection.
        window_bg: Color32::from_rgb(28, 28, 30),
        panel_bg: Color32::from_rgb(38, 38, 41),
        panel_bg2: Color32::from_rgb(45, 45, 48),
        toolbar_bg: Color32::from_rgb(32, 32, 35),
        toolbar_group: Color32::from_rgb(44, 44, 47),
        border: Color32::from_rgb(60, 60, 64),
        border_light: Color32::from_rgb(84, 84, 89),
        edge_light: Color32::from_rgba_premultiplied(255, 255, 255, 18),
        text: Color32::from_rgb(232, 232, 235),
        text_dim: Color32::from_rgb(154, 154, 160),
        text_dark: Color32::from_rgb(18, 18, 20),
        header_text: Color32::from_rgb(224, 224, 228),
        counter_bg: Color32::from_rgb(20, 20, 22),
        // Logic's display reads as soft white numerals on near-black.
        counter_text: Color32::from_rgb(238, 238, 242),
        counter_label: Color32::from_rgb(150, 150, 156),
        accent: Color32::from_rgb(10, 132, 255),
        accent_dark: Color32::from_rgb(12, 70, 140),
        mode_on: Color32::from_rgb(112, 178, 126),
        mode_on_text: Color32::from_rgb(10, 30, 12),
        mode_off_text: Color32::from_rgb(150, 150, 156),
        button: Color32::from_rgb(52, 52, 56),
        button_hi: Color32::from_rgb(66, 66, 71),
        button_border: Color32::from_rgb(78, 78, 83),
        name_field: Color32::from_rgb(44, 44, 47),
        name_field_sel: Color32::from_rgb(58, 58, 62),
        ruler_bg: Color32::from_rgb(34, 34, 36),
        ruler_label_bg: Color32::from_rgb(34, 34, 36),
        ruler_text: Color32::from_rgb(198, 198, 203),
        ruler_tick: Color32::from_rgb(112, 112, 118),
        tempo_ruler: Color32::from_rgb(30, 38, 52),
        meter_ruler: Color32::from_rgb(34, 36, 52),
        marker_ruler: Color32::from_rgb(38, 38, 41),
        playlist_bg: Color32::from_rgb(30, 30, 32),
        playlist_alt: Color32::from_rgb(34, 34, 36),
        grid_line: Color32::from_rgb(46, 46, 49),
        bar_line: Color32::from_rgb(62, 62, 66),
        selection: Color32::from_rgba_premultiplied(24, 78, 150, 110),
        playhead: Color32::from_rgb(245, 245, 246),
        insertion: Color32::from_rgb(250, 250, 252),
        playback: Color32::from_rgb(120, 120, 126),
        solo: Color32::from_rgb(255, 214, 10),
        mute: Color32::from_rgb(120, 170, 240),
        rec: Color32::from_rgb(255, 69, 58),
        input: Color32::from_rgb(90, 200, 140),
        auto_read: Color32::from_rgb(10, 132, 255),
        auto_write: Color32::from_rgb(255, 92, 141),
        auto_touch: Color32::from_rgb(255, 214, 10),
        auto_latch: Color32::from_rgb(176, 140, 255),
        meter_green: Color32::from_rgb(58, 214, 120),
        meter_yellow: Color32::from_rgb(245, 205, 70),
        meter_red: Color32::from_rgb(240, 70, 80),
        fader_track: Color32::from_rgb(26, 26, 28),
        strip_bg: Color32::from_rgb(38, 38, 41),
        strip_section: Color32::from_rgb(31, 31, 34),
        slot_bg: Color32::from_rgb(28, 28, 30),
        automation_line: Color32::from_rgb(245, 245, 248),
        menu_bar: Color32::from_rgb(28, 28, 30),
        group_border: Color32::from_rgb(60, 60, 64),
        mode_off: Color32::from_rgb(52, 52, 56),
        mode_shuffle: Color32::from_rgb(246, 112, 102),
        mode_spot: Color32::from_rgb(236, 148, 38),
        mode_slip: Color32::from_rgb(92, 196, 108),
        mode_grid: Color32::from_rgb(86, 162, 238),
        mode_grid_relative: Color32::from_rgb(176, 134, 238),
        counter_off: Color32::from_rgb(46, 46, 50),
        counter_border: Color32::from_rgb(62, 62, 66),
        counter_rule: Color32::from_rgb(50, 50, 54),
        tool_bracket_off: Color32::from_rgb(84, 84, 89),
        row_selected: Color32::from_rgb(28, 62, 112),
        visible_dot: Color32::from_rgb(206, 206, 212),
        big_counter_bg: Color32::from_rgb(14, 14, 16),
        header_selected: Color32::from_rgb(45, 55, 74),
        strip_selected: Color32::from_rgb(46, 54, 68),
        marker_text: Color32::from_rgb(240, 241, 246),
        playlist_lane: Color32::from_rgb(10, 10, 13),
        universe_bg: Color32::from_rgb(10, 10, 13),
        universe_view: Color32::from_rgb(244, 245, 248),
        meter_bg: Color32::from_rgb(6, 6, 8),
        meter_clip_off: Color32::from_rgb(60, 20, 26),
        knob_bg: Color32::from_rgb(16, 16, 20),
        knob_ring: Color32::from_rgb(150, 152, 166),
        knob_pointer: Color32::from_rgb(244, 245, 248),
        section_label: Color32::from_rgb(168, 170, 180),
        slot_well: Color32::from_rgb(36, 36, 40),
        slot_empty: Color32::from_rgb(48, 48, 53),
        slot_face: [Color32::from_rgb(62, 62, 68), Color32::from_rgb(52, 52, 58)],
        slot_bypassed: [Color32::from_rgb(58, 72, 116), Color32::from_rgb(48, 58, 96)],
        slot_mark: Color32::from_rgb(170, 172, 182),
    };

    /// FL Studio-style dark slate with orange highlights: dark blue-grey panels, a dark
    /// playlist grid, warm orange accent and green "on" keys.
    pub const FL_STUDIO: Tokens = Tokens {
        window_bg: Color32::from_rgb(24, 30, 38),
        panel_bg: Color32::from_rgb(32, 40, 50),
        panel_bg2: Color32::from_rgb(39, 48, 59),
        toolbar_bg: Color32::from_rgb(28, 35, 44),
        toolbar_group: Color32::from_rgb(38, 47, 58),
        border: Color32::from_rgb(52, 64, 78),
        border_light: Color32::from_rgb(76, 92, 110),
        edge_light: Color32::from_rgba_premultiplied(255, 255, 255, 16),
        text: Color32::from_rgb(232, 238, 245),
        text_dim: Color32::from_rgb(142, 156, 172),
        text_dark: Color32::from_rgb(15, 19, 24),
        header_text: Color32::from_rgb(236, 241, 247),
        counter_bg: Color32::from_rgb(16, 21, 27),
        counter_text: Color32::from_rgb(240, 245, 250),
        counter_label: Color32::from_rgb(146, 160, 175),
        accent: Color32::from_rgb(242, 140, 40),
        accent_dark: Color32::from_rgb(140, 74, 18),
        mode_on: Color32::from_rgb(122, 178, 70),
        mode_on_text: Color32::from_rgb(12, 24, 8),
        mode_off_text: Color32::from_rgb(146, 160, 175),
        button: Color32::from_rgb(46, 56, 68),
        button_hi: Color32::from_rgb(60, 72, 87),
        button_border: Color32::from_rgb(72, 86, 102),
        name_field: Color32::from_rgb(39, 48, 59),
        name_field_sel: Color32::from_rgb(52, 64, 78),
        ruler_bg: Color32::from_rgb(27, 34, 43),
        ruler_label_bg: Color32::from_rgb(27, 34, 43),
        ruler_text: Color32::from_rgb(202, 212, 224),
        ruler_tick: Color32::from_rgb(106, 122, 139),
        tempo_ruler: Color32::from_rgb(32, 42, 56),
        meter_ruler: Color32::from_rgb(35, 43, 56),
        marker_ruler: Color32::from_rgb(32, 40, 50),
        playlist_bg: Color32::from_rgb(24, 31, 40),
        playlist_alt: Color32::from_rgb(28, 36, 46),
        grid_line: Color32::from_rgb(40, 50, 62),
        bar_line: Color32::from_rgb(59, 73, 90),
        selection: Color32::from_rgba_premultiplied(242, 140, 40, 70),
        playhead: Color32::from_rgb(255, 176, 84),
        insertion: Color32::from_rgb(255, 214, 150),
        playback: Color32::from_rgb(124, 138, 154),
        solo: Color32::from_rgb(255, 210, 54),
        mute: Color32::from_rgb(112, 164, 220),
        rec: Color32::from_rgb(244, 84, 72),
        input: Color32::from_rgb(122, 190, 100),
        auto_read: Color32::from_rgb(242, 140, 40),
        auto_write: Color32::from_rgb(244, 110, 150),
        auto_touch: Color32::from_rgb(255, 210, 54),
        auto_latch: Color32::from_rgb(170, 142, 250),
        meter_green: Color32::from_rgb(122, 196, 84),
        meter_yellow: Color32::from_rgb(246, 202, 64),
        meter_red: Color32::from_rgb(244, 82, 78),
        fader_track: Color32::from_rgb(18, 24, 30),
        strip_bg: Color32::from_rgb(32, 40, 50),
        strip_section: Color32::from_rgb(26, 33, 42),
        slot_bg: Color32::from_rgb(24, 31, 40),
        automation_line: Color32::from_rgb(250, 214, 156),
        menu_bar: Color32::from_rgb(24, 30, 38),
        group_border: Color32::from_rgb(58, 72, 88),
        mode_off: Color32::from_rgb(44, 55, 67),
        mode_shuffle: Color32::from_rgb(238, 108, 94),
        mode_spot: Color32::from_rgb(242, 152, 58),
        mode_slip: Color32::from_rgb(126, 190, 112),
        mode_grid: Color32::from_rgb(94, 170, 232),
        mode_grid_relative: Color32::from_rgb(182, 140, 240),
        counter_off: Color32::from_rgb(36, 45, 56),
        counter_border: Color32::from_rgb(64, 79, 96),
        counter_rule: Color32::from_rgb(45, 56, 69),
        tool_bracket_off: Color32::from_rgb(76, 92, 110),
        row_selected: Color32::from_rgb(66, 48, 30),
        visible_dot: Color32::from_rgb(212, 220, 230),
        big_counter_bg: Color32::from_rgb(14, 19, 25),
        header_selected: Color32::from_rgb(50, 48, 44),
        strip_selected: Color32::from_rgb(48, 55, 64),
        marker_text: Color32::from_rgb(240, 244, 250),
        playlist_lane: Color32::from_rgb(17, 22, 29),
        universe_bg: Color32::from_rgb(12, 16, 22),
        universe_view: Color32::from_rgb(238, 242, 247),
        meter_bg: Color32::from_rgb(8, 12, 16),
        meter_clip_off: Color32::from_rgb(68, 22, 28),
        knob_bg: Color32::from_rgb(18, 24, 31),
        knob_ring: Color32::from_rgb(150, 164, 180),
        knob_pointer: Color32::from_rgb(246, 248, 251),
        section_label: Color32::from_rgb(160, 174, 190),
        slot_well: Color32::from_rgb(24, 32, 41),
        slot_empty: Color32::from_rgb(36, 46, 58),
        slot_face: [Color32::from_rgb(52, 65, 80), Color32::from_rgb(42, 53, 66)],
        slot_bypassed: [Color32::from_rgb(60, 74, 112), Color32::from_rgb(50, 61, 94)],
        slot_mark: Color32::from_rgb(174, 184, 196),
    };

    pub const LIGHT: Tokens = Tokens {
        window_bg: Color32::from_rgb(184, 186, 190),
        panel_bg: Color32::from_rgb(204, 206, 210),
        panel_bg2: Color32::from_rgb(216, 218, 222),
        toolbar_bg: Color32::from_rgb(194, 196, 200),
        toolbar_group: Color32::from_rgb(208, 210, 214),
        border: Color32::from_rgb(100, 103, 109),
        border_light: Color32::from_rgb(150, 153, 159),
        edge_light: Color32::from_rgba_premultiplied(150, 150, 150, 150),
        text: Color32::from_rgb(24, 25, 28),
        text_dim: Color32::from_rgb(68, 70, 76),
        text_dark: Color32::from_rgb(16, 17, 20),
        header_text: Color32::from_rgb(30, 32, 36),
        counter_bg: Color32::from_rgb(224, 226, 228),
        counter_text: Color32::from_rgb(18, 108, 40),
        counter_label: Color32::from_rgb(54, 57, 63),
        accent: Color32::from_rgb(62, 116, 180),
        accent_dark: Color32::from_rgb(43, 88, 145),
        mode_on: Color32::from_rgb(75, 158, 88),
        mode_on_text: Color32::from_rgb(255, 255, 255),
        mode_off_text: Color32::from_rgb(38, 106, 52),
        button: Color32::from_rgb(214, 216, 220),
        button_hi: Color32::from_rgb(200, 203, 208),
        button_border: Color32::from_rgb(108, 111, 117),
        name_field: Color32::from_rgb(236, 237, 239),
        name_field_sel: Color32::from_rgb(224, 232, 244),
        ruler_bg: Color32::from_rgb(198, 200, 204),
        ruler_label_bg: Color32::from_rgb(198, 200, 204),
        ruler_text: Color32::from_rgb(48, 50, 56),
        ruler_tick: Color32::from_rgb(108, 111, 118),
        tempo_ruler: Color32::from_rgb(92, 156, 112),
        meter_ruler: Color32::from_rgb(80, 144, 172),
        marker_ruler: Color32::from_rgb(186, 189, 194),
        playlist_bg: Color32::from_rgb(210, 212, 216),
        playlist_alt: Color32::from_rgb(202, 204, 208),
        grid_line: Color32::from_rgb(188, 191, 196),
        bar_line: Color32::from_rgb(162, 166, 172),
        selection: Color32::from_rgba_premultiplied(100, 145, 205, 90),
        playhead: Color32::from_rgb(210, 48, 42),
        insertion: Color32::from_rgb(35, 36, 40),
        playback: Color32::from_rgb(110, 113, 119),
        solo: Color32::from_rgb(178, 145, 20),
        mute: Color32::from_rgb(194, 106, 22),
        rec: Color32::from_rgb(190, 42, 38),
        input: Color32::from_rgb(45, 126, 64),
        auto_read: Color32::from_rgb(52, 142, 68),
        auto_write: Color32::from_rgb(190, 50, 45),
        auto_touch: Color32::from_rgb(180, 122, 24),
        auto_latch: Color32::from_rgb(118, 80, 170),
        meter_green: Color32::from_rgb(36, 160, 58),
        meter_yellow: Color32::from_rgb(190, 162, 20),
        meter_red: Color32::from_rgb(195, 42, 35),
        fader_track: Color32::from_rgb(120, 123, 129),
        strip_bg: Color32::from_rgb(198, 200, 204),
        strip_section: Color32::from_rgb(210, 212, 216),
        slot_bg: Color32::from_rgb(194, 196, 201),
        automation_line: Color32::from_rgb(30, 32, 38),
        menu_bar: Color32::from_rgb(204, 206, 210),
        group_border: Color32::from_rgb(118, 121, 127),
        mode_off: Color32::from_rgb(202, 212, 204),
        mode_shuffle: Color32::from_rgb(188, 48, 42),
        mode_spot: Color32::from_rgb(176, 94, 4),
        mode_slip: Color32::from_rgb(44, 128, 62),
        mode_grid: Color32::from_rgb(62, 116, 180),
        mode_grid_relative: Color32::from_rgb(124, 82, 178),
        counter_off: Color32::from_rgb(192, 212, 198),
        counter_border: Color32::from_rgb(118, 121, 127),
        counter_rule: Color32::from_rgb(188, 191, 196),
        tool_bracket_off: Color32::from_rgb(172, 175, 181),
        row_selected: Color32::from_rgb(174, 196, 226),
        visible_dot: Color32::from_rgb(86, 89, 96),
        big_counter_bg: Color32::from_rgb(224, 226, 228),
        header_selected: Color32::from_rgb(184, 200, 224),
        strip_selected: Color32::from_rgb(184, 200, 224),
        marker_text: Color32::from_rgb(24, 25, 28),
        playlist_lane: Color32::from_rgb(200, 202, 206),
        universe_bg: Color32::from_rgb(198, 200, 204),
        universe_view: Color32::from_rgb(40, 42, 48),
        meter_bg: Color32::from_rgb(52, 54, 58),
        meter_clip_off: Color32::from_rgb(92, 54, 54),
        knob_bg: Color32::from_rgb(232, 233, 236),
        knob_ring: Color32::from_rgb(116, 120, 128),
        knob_pointer: Color32::from_rgb(30, 32, 38),
        section_label: Color32::from_rgb(56, 58, 64),
        slot_well: Color32::from_rgb(212, 214, 218),
        slot_empty: Color32::from_rgb(198, 200, 205),
        slot_face: [Color32::from_rgb(244, 245, 247), Color32::from_rgb(214, 216, 220)],
        slot_bypassed: [Color32::from_rgb(190, 210, 240), Color32::from_rgb(160, 186, 228)],
        slot_mark: Color32::from_rgb(92, 95, 102),
    };

    /// The friendly studio: white cards on a pale grey desk, a teal accent and bright track colours.
    /// Rounder, higher-contrast and less dense than Light, which keeps the industrial grey.
    pub const BRIGHT: Tokens = Tokens {
        window_bg: Color32::from_rgb(236, 239, 244),
        panel_bg: Color32::from_rgb(255, 255, 255),
        panel_bg2: Color32::from_rgb(246, 248, 251),
        toolbar_bg: Color32::from_rgb(255, 255, 255),
        toolbar_group: Color32::from_rgb(240, 243, 248),
        border: Color32::from_rgb(214, 220, 229),
        border_light: Color32::from_rgb(190, 198, 210),
        text: Color32::from_rgb(24, 32, 42),
        text_dim: Color32::from_rgb(84, 96, 112),
        header_text: Color32::from_rgb(20, 28, 38),
        counter_bg: Color32::from_rgb(244, 247, 251),
        counter_text: Color32::from_rgb(20, 32, 42),
        counter_label: Color32::from_rgb(95, 107, 122),
        accent: Color32::from_rgb(18, 181, 165),
        accent_dark: Color32::from_rgb(12, 132, 120),
        mode_on: Color32::from_rgb(18, 181, 165),
        mode_on_text: Color32::from_rgb(255, 255, 255),
        mode_off_text: Color32::from_rgb(60, 72, 86),
        button: Color32::from_rgb(242, 245, 249),
        button_hi: Color32::from_rgb(230, 236, 243),
        button_border: Color32::from_rgb(210, 217, 226),
        name_field: Color32::from_rgb(255, 255, 255),
        name_field_sel: Color32::from_rgb(230, 246, 243),
        ruler_bg: Color32::from_rgb(250, 251, 253),
        ruler_label_bg: Color32::from_rgb(255, 255, 255),
        ruler_text: Color32::from_rgb(70, 82, 96),
        ruler_tick: Color32::from_rgb(160, 170, 182),
        tempo_ruler: Color32::from_rgb(232, 246, 244),
        meter_ruler: Color32::from_rgb(234, 242, 250),
        marker_ruler: Color32::from_rgb(244, 247, 251),
        playlist_bg: Color32::from_rgb(250, 251, 253),
        playlist_alt: Color32::from_rgb(243, 246, 250),
        grid_line: Color32::from_rgb(230, 235, 242),
        bar_line: Color32::from_rgb(205, 212, 222),
        selection: Color32::from_rgba_premultiplied(18, 181, 165, 60),
        playhead: Color32::from_rgb(255, 90, 95),
        insertion: Color32::from_rgb(30, 40, 52),
        playback: Color32::from_rgb(120, 130, 142),
        solo: Color32::from_rgb(214, 148, 8),
        mute: Color32::from_rgb(40, 132, 232),
        rec: Color32::from_rgb(228, 54, 58),
        input: Color32::from_rgb(18, 150, 104),
        meter_green: Color32::from_rgb(28, 186, 118),
        meter_yellow: Color32::from_rgb(232, 184, 36),
        meter_red: Color32::from_rgb(232, 66, 70),
        fader_track: Color32::from_rgb(205, 212, 222),
        strip_bg: Color32::from_rgb(255, 255, 255),
        strip_section: Color32::from_rgb(246, 248, 251),
        slot_bg: Color32::from_rgb(238, 242, 247),
        automation_line: Color32::from_rgb(30, 40, 52),
        menu_bar: Color32::from_rgb(255, 255, 255),
        group_border: Color32::from_rgb(208, 215, 225),
        row_selected: Color32::from_rgb(214, 240, 236),
        visible_dot: Color32::from_rgb(90, 102, 116),
        big_counter_bg: Color32::from_rgb(246, 248, 251),
        header_selected: Color32::from_rgb(214, 240, 236),
        strip_selected: Color32::from_rgb(214, 240, 236),
        marker_text: Color32::from_rgb(24, 32, 42),
        universe_bg: Color32::from_rgb(238, 242, 247),
        universe_view: Color32::from_rgb(30, 40, 52),
        meter_bg: Color32::from_rgb(226, 232, 240),
        meter_clip_off: Color32::from_rgb(240, 205, 205),
        knob_bg: Color32::from_rgb(255, 255, 255),
        knob_ring: Color32::from_rgb(150, 160, 174),
        knob_pointer: Color32::from_rgb(24, 32, 42),
        section_label: Color32::from_rgb(90, 102, 116),
        slot_well: Color32::from_rgb(240, 244, 249),
        slot_empty: Color32::from_rgb(232, 238, 245),
        slot_face: [Color32::from_rgb(255, 255, 255), Color32::from_rgb(240, 244, 249)],
        slot_bypassed: [Color32::from_rgb(206, 236, 232), Color32::from_rgb(188, 226, 221)],
        ..Self::LIGHT
    };

    /// Slate and cyan: a dark desktop bar's own colours, carried into the studio.
    pub const QWORKSPACE: Tokens = Tokens {
        window_bg: Color32::from_rgb(12, 18, 26),
        panel_bg: Color32::from_rgb(18, 26, 36),
        panel_bg2: Color32::from_rgb(24, 34, 46),
        toolbar_bg: Color32::from_rgb(14, 21, 30),
        toolbar_group: Color32::from_rgb(26, 37, 50),
        border: Color32::from_rgb(38, 52, 68),
        border_light: Color32::from_rgb(58, 76, 96),
        text: Color32::from_rgb(232, 242, 248),
        text_dim: Color32::from_rgb(142, 160, 176),
        header_text: Color32::from_rgb(226, 238, 246),
        counter_bg: Color32::from_rgb(8, 13, 19),
        counter_text: Color32::from_rgb(92, 225, 235),
        counter_label: Color32::from_rgb(130, 150, 168),
        accent: Color32::from_rgb(52, 209, 222),
        accent_dark: Color32::from_rgb(18, 120, 132),
        mode_on: Color32::from_rgb(52, 209, 222),
        mode_on_text: Color32::from_rgb(6, 22, 26),
        button: Color32::from_rgb(28, 40, 54),
        button_hi: Color32::from_rgb(38, 53, 70),
        button_border: Color32::from_rgb(52, 70, 90),
        name_field: Color32::from_rgb(24, 34, 46),
        name_field_sel: Color32::from_rgb(30, 62, 70),
        ruler_bg: Color32::from_rgb(16, 24, 33),
        ruler_label_bg: Color32::from_rgb(16, 24, 33),
        ruler_text: Color32::from_rgb(200, 214, 226),
        ruler_tick: Color32::from_rgb(96, 116, 136),
        playlist_bg: Color32::from_rgb(14, 21, 29),
        playlist_alt: Color32::from_rgb(19, 28, 38),
        grid_line: Color32::from_rgb(30, 42, 56),
        bar_line: Color32::from_rgb(46, 62, 80),
        selection: Color32::from_rgba_premultiplied(52, 209, 222, 70),
        playhead: Color32::from_rgb(92, 225, 235),
        meter_green: Color32::from_rgb(56, 214, 150),
        header_selected: Color32::from_rgb(26, 48, 58),
        strip_selected: Color32::from_rgb(26, 48, 58),
        row_selected: Color32::from_rgb(24, 54, 64),
        knob_bg: Color32::from_rgb(10, 16, 23),
        knob_ring: Color32::from_rgb(140, 168, 184),
        slot_well: Color32::from_rgb(20, 30, 41),
        slot_empty: Color32::from_rgb(32, 45, 60),
        slot_face: [Color32::from_rgb(44, 61, 78), Color32::from_rgb(34, 48, 63)],
        ..Self::DARK
    };

    /// Deep violet and pale gold, for long nights and loud monitors.
    pub const MIDNIGHT: Tokens = Tokens {
        window_bg: Color32::from_rgb(17, 15, 28),
        panel_bg: Color32::from_rgb(23, 20, 38),
        panel_bg2: Color32::from_rgb(30, 26, 48),
        toolbar_bg: Color32::from_rgb(20, 17, 33),
        toolbar_group: Color32::from_rgb(33, 28, 52),
        border: Color32::from_rgb(48, 42, 72),
        border_light: Color32::from_rgb(70, 62, 100),
        text: Color32::from_rgb(236, 232, 248),
        text_dim: Color32::from_rgb(158, 150, 184),
        accent: Color32::from_rgb(167, 139, 250),
        accent_dark: Color32::from_rgb(104, 78, 190),
        mode_on: Color32::from_rgb(167, 139, 250),
        mode_on_text: Color32::from_rgb(20, 14, 36),
        button: Color32::from_rgb(36, 31, 56),
        button_hi: Color32::from_rgb(48, 41, 74),
        button_border: Color32::from_rgb(64, 55, 96),
        name_field: Color32::from_rgb(30, 26, 48),
        name_field_sel: Color32::from_rgb(48, 40, 78),
        ruler_bg: Color32::from_rgb(21, 18, 35),
        ruler_label_bg: Color32::from_rgb(21, 18, 35),
        ruler_text: Color32::from_rgb(214, 208, 234),
        ruler_tick: Color32::from_rgb(110, 102, 140),
        playlist_bg: Color32::from_rgb(19, 17, 32),
        playlist_alt: Color32::from_rgb(24, 21, 40),
        grid_line: Color32::from_rgb(40, 35, 60),
        bar_line: Color32::from_rgb(58, 50, 84),
        selection: Color32::from_rgba_premultiplied(167, 139, 250, 70),
        playhead: Color32::from_rgb(190, 168, 255),
        header_selected: Color32::from_rgb(44, 37, 70),
        strip_selected: Color32::from_rgb(44, 37, 70),
        row_selected: Color32::from_rgb(46, 38, 74),
        slot_well: Color32::from_rgb(26, 22, 42),
        slot_empty: Color32::from_rgb(40, 34, 60),
        slot_face: [Color32::from_rgb(52, 44, 78), Color32::from_rgb(40, 34, 62)],
        ..Self::DARK
    };

    pub fn current() -> Tokens {
        active_palette().tokens()
    }

    /// Fill of the edit-mode key while `mode` is the active one.
    // ponytail: one label colour (`mode_on_text`) serves the five fills; Light needs fills dark enough for
    // white text, so Spot is a deep orange. A per-mode label token is the way out if a fill must go lighter.
    pub fn edit_mode_on(&self, mode: EditMode) -> Color32 {
        match mode {
            EditMode::Shuffle => self.mode_shuffle,
            EditMode::Spot => self.mode_spot,
            EditMode::Slip => self.mode_slip,
            EditMode::Grid => self.mode_grid,
            EditMode::GridRelative => self.mode_grid_relative,
        }
    }
}

/// Whether the active palette paints light surfaces.
pub fn is_light() -> bool {
    active_palette().light()
}

/// The palette in force. Set by [`apply`]; everything that paints reads it through [`Tokens::current`].
pub fn active_palette() -> Palette {
    Palette::from_u8(ACTIVE.load(Ordering::Relaxed))
}

/// Resolve the setting to the palette it means right now. `System` asks the integration's current OS
/// appearance, or on Linux the desktop's own setting when egui reports none; unknown follows the
/// OS too (egui reports None, which reads as dark).
pub fn palette_for(ctx: &egui::Context, mode: ThemeMode) -> Palette {
    match mode {
        ThemeMode::Dark => Palette::Dark,
        ThemeMode::Light => Palette::Light,
        ThemeMode::Bright => Palette::Bright,
        ThemeMode::FlStudio => Palette::FlStudio,
        ThemeMode::QWorkspace => Palette::QWorkspace,
        ThemeMode::Midnight => Palette::Midnight,
        ThemeMode::System => {
            if crate::appearance::resolve(ctx.system_theme(), || crate::appearance::desktop_theme(ctx)) == Some(egui::Theme::Light) {
                Palette::Light
            } else {
                Palette::Dark
            }
        }
    }
}

/// Whether the setting resolves to light surfaces right now.
pub fn wants_light(ctx: &egui::Context, mode: ThemeMode) -> bool {
    palette_for(ctx, mode).light()
}

/// A track's header and lane backgrounds in the Edit window, tinted with its colour by `tint` (0..1).
pub fn track_backgrounds(color: [u8; 3], selected: bool, tint: f32) -> (Color32, Color32) {
    let t = Tokens::current();
    let k = tint.clamp(0.0, 1.0);
    if k <= 0.0 {
        return if selected { (t.header_selected, t.playlist_alt) } else { (t.panel_bg2, t.playlist_bg) };
    }
    let c = rgb(color);
    if is_light() {
        let header = t.panel_bg2.lerp_to_gamma(c, k * 0.55);
        let header = if selected { crate::widgets::shade(header, 0.1) } else { header };
        let lane = if selected { t.playlist_alt } else { t.playlist_bg }.lerp_to_gamma(c, k * 0.2);
        return (header, lane);
    }
    // A near-black surface with a whisper of the track's colour: the strip and the clips carry the
    // identity, so the header stays as quiet as the rest of the shell.
    let base = if selected { t.header_selected } else { t.panel_bg2 };
    let header = base.lerp_to_gamma(c, k * 0.1);
    let lane = if selected { t.playlist_alt } else { t.playlist_bg }.lerp_to_gamma(c, k * 0.05);
    (header, lane)
}

/// Track colours tinted for clip bodies.
pub fn clip_colors(rgb: [u8; 3], selected: bool) -> (Color32, Color32, Color32) {
    let [r, g, b] = rgb;
    let c = Color32::from_rgb(r, g, b);
    let shade = |k: f32| Color32::from_rgb((f32::from(r) * k) as u8, (f32::from(g) * k) as u8, (f32::from(b) * k) as u8);
    let tint = |k: f32| {
        let t = |c: u8| (f32::from(c) + (255.0 - f32::from(c)) * k) as u8;
        Color32::from_rgb(t(r), t(g), t(b))
    };
    let bar = tint(0.4);
    if is_light() {
        // Logic's light regions: a pale wash of the track's colour with dark ink on top.
        return if selected { (tint(0.5), bar, shade(0.24)) } else { (tint(0.68), bar, shade(0.32)) };
    }
    // Logic's dark regions are the track's colour itself, held at a mid lightness so the light region
    // name and waveform read on every hue; selection deepens the colour and brightens the ink.
    let t = Tokens::current();
    let body = c.lerp_to_gamma(t.playlist_bg, if selected { 0.12 } else { 0.3 });
    (body, bar, t.text.lerp_to_gamma(c, if selected { 0.08 } else { 0.24 }))
}

pub fn rgb(c: [u8; 3]) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

/// Make `palette` the active one and apply its visuals. Call only when it changes.
pub fn apply(ctx: &egui::Context, palette: Palette) {
    ACTIVE.store(palette as u8, Ordering::Relaxed);
    let t = Tokens::current();
    let mut v = if palette.light() { egui::Visuals::light() } else { egui::Visuals::dark() };
    v.panel_fill = t.panel_bg;
    v.window_fill = t.panel_bg2;
    v.extreme_bg_color = t.slot_bg;
    v.faint_bg_color = t.panel_bg2;
    v.selection.bg_fill = t.accent;
    v.widgets.inactive.weak_bg_fill = t.button;
    v.widgets.inactive.bg_fill = t.button;
    v.widgets.hovered.weak_bg_fill = t.button_hi;
    v.widgets.active.weak_bg_fill = t.panel_bg2;
    v.widgets.open.weak_bg_fill = t.panel_bg2;
    v.widgets.noninteractive.weak_bg_fill = t.toolbar_bg;
    v.widgets.noninteractive.fg_stroke.color = t.text;
    v.widgets.inactive.fg_stroke.color = t.text;
    v.widgets.hovered.fg_stroke.color = t.text;
    v.window_stroke = egui::Stroke::new(1.0, t.border);
    // Soft surfaces with hairline borders, as the interface reference draws them.
    v.window_corner_radius = egui::CornerRadius::same(12);
    v.menu_corner_radius = egui::CornerRadius::same(8);
    v.widgets.inactive.corner_radius = egui::CornerRadius::same(7);
    v.widgets.hovered.corner_radius = egui::CornerRadius::same(7);
    v.widgets.active.corner_radius = egui::CornerRadius::same(7);
    v.widgets.noninteractive.corner_radius = egui::CornerRadius::same(7);
    // Keep receiving native OS appearance changes even when our palette is manual. On macOS,
    // pinning egui's theme also pins the window appearance and hides later OS changes.
    ctx.set_theme(egui::ThemePreference::System);
    // Both egui style branches must use our resolved palette: egui can select either branch
    // as the OS changes, including while SoundCraft's manual Light/Dark choice stays fixed.
    ctx.all_styles_mut(|s| {
        s.visuals = v.clone();
        s.spacing.item_spacing = egui::vec2(6.0, 4.0);
        s.spacing.button_padding = egui::vec2(6.0, 2.0);
        s.interaction.tooltip_delay = 0.4;
        // A plain wheel moves whatever scrolls under it, sideways-only strips too, and a thin bar
        // stays in view wherever there is more to see.
        s.always_scroll_the_only_direction = true;
        s.spacing.scroll = egui::style::ScrollStyle { floating_width: 4.0, dormant_handle_opacity: 0.35, ..egui::style::ScrollStyle::floating() };
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Services, SoundApp, UiState};
    use serde_json::json;

    #[test]
    fn test_palette_lock_is_reentrant_and_excludes_other_threads() {
        // Regression for the parallel-run flakes: the process-wide palette must be owned for a
        // whole test, re-entrant on the owning thread (so `SoundApp::new` can take it too), and
        // exclusive against other threads (so a frame cannot flip it mid-test).
        let outer = lock_test_palette();
        let inner = lock_test_palette();
        let app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _held = lock_test_palette();
            let _ = tx.send(());
        });
        assert!(rx.recv_timeout(std::time::Duration::from_millis(100)).is_err(), "another thread must wait for the palette lock");
        drop(inner);
        drop(outer);
        drop(app);
        // Other tests compete for the lock too, and some hold it for seconds: allow for a queue.
        assert!(rx.recv_timeout(std::time::Duration::from_secs(120)).is_ok(), "the palette lock must be released when every holder drops it");
    }

    #[test]
    fn fl_studio_is_the_default() {
        assert_eq!(ThemeMode::default(), ThemeMode::FlStudio);
        assert_eq!(UiState::default().theme, ThemeMode::FlStudio);
        assert_eq!(UiState::default().language, crate::localization::Language::English);
        // Prefs saved before the setting existed load as the default.
        let old: UiState = serde_json::from_value(json!({"show_tracks_list": false})).unwrap();
        assert_eq!(old.theme, ThemeMode::FlStudio);
        assert_eq!(old.language, crate::localization::Language::English);
        assert!(!old.show_tracks_list);
    }

    #[test]
    fn prefs_saved_before_track_tint_get_the_default() {
        let ui: UiState = serde_json::from_value(json!({"theme": "light"})).unwrap();
        assert!((ui.track_tint - 0.5).abs() < f32::EPSILON);
    }

    #[test]
    fn modes_round_trip_through_prefs() {
        for mode in ThemeMode::ALL {
            assert_eq!(ThemeMode::parse(mode.id()), Some(mode));
            let ui = UiState { theme: mode, ..UiState::default() };
            let back: UiState = serde_json::from_value(serde_json::to_value(&ui).unwrap_or_default()).unwrap_or_default();
            assert_eq!(back.theme, mode);
        }
        assert_eq!(ThemeMode::parse(" Light "), Some(ThemeMode::Light));
        assert_eq!(ThemeMode::parse("flstudio"), Some(ThemeMode::FlStudio));
        assert_eq!(ThemeMode::parse("sepia"), None);
    }

    #[test]
    fn an_unknown_saved_theme_falls_back_and_keeps_other_settings() {
        let ui: UiState = serde_json::from_value(json!({"theme": "kanagawa", "show_tracks_list": false, "window_size": [1000.0, 700.0]})).unwrap();
        assert_eq!(ui.theme, ThemeMode::FlStudio);
        assert!(!ui.show_tracks_list);
        assert_eq!(ui.window_size, [1000.0, 700.0]);
    }

    #[test]
    fn theme_command_sets_and_reports_the_mode() {
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        assert_eq!(app.run("ui.theme", json!({})), Ok(json!({"mode": "fl"})));
        assert_eq!(app.run("ui.theme", json!({"mode": "light"})), Ok(json!({"mode": "light"})));
        assert_eq!(app.ui.theme, ThemeMode::Light);
        assert!(app.run("ui.theme", json!({"mode": "sepia"})).is_err());
        assert_eq!(app.ui.theme, ThemeMode::Light);
        assert_eq!(app.run("ui.theme", json!({"mode": "system"})), Ok(json!({"mode": "system"})));
        assert!(crate::menus::UI_COMMANDS.iter().any(|c| c.0 == "ui.theme"));
    }

    #[test]
    fn language_command_sets_reports_and_validates_the_language() {
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        assert_eq!(app.run("ui.language", json!({})), Ok(json!({"language": "en"})));
        assert_eq!(app.run("ui.language", json!({"language": "pt-BR"})), Ok(json!({"language": "pt-BR"})));
        assert_eq!(app.ui.language, crate::localization::Language::PortugueseBrazil);
        assert!(app.run("ui.language", json!({"language": "fr"})).is_err());
        assert_eq!(app.ui.language, crate::localization::Language::PortugueseBrazil);
        assert!(crate::menus::UI_COMMANDS.iter().any(|command| command.0 == "ui.language"));
    }

    #[test]
    fn language_survives_state_round_trip_and_configuration_recall() {
        let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
        let _ = app.run("ui.language", json!({"language": "pt-BR"}));
        let saved = serde_json::to_value(&app.ui).unwrap_or_default();
        assert_eq!(saved["language"], "pt-BR");
        let restored: crate::UiState = serde_json::from_value(saved.clone()).unwrap_or_default();
        assert_eq!(restored.language, crate::localization::Language::PortugueseBrazil);
        // Language is a global preference like the theme: a saved configuration never changes it.
        let mut snapshot = saved;
        snapshot["language"] = json!("en");
        assert_eq!(crate::panels::windows::recall_configuration(&mut app, &snapshot), Ok(()));
        assert_eq!(app.ui.language, crate::localization::Language::PortugueseBrazil);
    }

    #[test]
    fn application_frames_follow_system_appearance_and_preserve_manual_palettes() {
        // Mixer rendering tests also change the process-wide custom-painted palette.
        let _palette = lock_test_palette();
        fn frame(app: &mut SoundApp, ctx: &egui::Context, system_theme: Option<egui::Theme>, light: bool) {
            let mode = app.ui.theme;
            let colors = |app: &SoundApp| {
                app.engine
                    .session()
                    .tracks
                    .iter()
                    .map(|track| {
                        (track.color, track.playlists.iter().flat_map(|playlist| &playlist.clips).map(|clip| clip.color).collect::<Vec<_>>())
                    })
                    .collect::<Vec<_>>()
            };
            let before = colors(app);
            let mut output = ctx.run_ui(egui::RawInput { system_theme, ..Default::default() }, |ui| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                let tokens = if light { Tokens::LIGHT } else { Tokens::DARK };
                assert_eq!(is_light(), light, "custom palette for {mode:?} with {system_theme:?}");
                assert_eq!(Tokens::current().panel_bg, tokens.panel_bg);
                assert_eq!(ctx.options(|options| options.theme_preference), egui::ThemePreference::System);
                for theme in [egui::Theme::Light, egui::Theme::Dark] {
                    let style = ctx.style_of(theme);
                    assert_eq!(style.visuals.dark_mode, !light);
                    assert_eq!(style.visuals.panel_fill, tokens.panel_bg);
                    assert_eq!(style.visuals.widgets.inactive.bg_fill, tokens.button);
                    assert_eq!(style.visuals.widgets.inactive.fg_stroke.color, tokens.text);
                    assert_eq!(style.spacing.button_padding, egui::vec2(6.0, 2.0));
                }
                app.ui(ui);
                assert_eq!(ui.visuals().panel_fill, tokens.panel_bg);
                assert_eq!(ui.visuals().widgets.inactive.bg_fill, tokens.button);
            });
            output.textures_delta.clear();
            assert_eq!(app.ui.theme, mode);
            assert_eq!(serde_json::to_value(&app.ui).unwrap()["theme"], mode.id());
            assert_eq!(colors(app), before, "appearance must preserve track and clip colors");
        }

        let appearances = [Some(egui::Theme::Light), Some(egui::Theme::Dark), Some(egui::Theme::Light), None];
        for initial in [Some(egui::Theme::Light), Some(egui::Theme::Dark), None] {
            let ctx = egui::Context::default();
            let mut app = SoundApp::new(soundcraft_engine::Engine::default(), None, Services::default());
            app.ui = serde_json::from_value(json!({"theme": "system"})).unwrap();
            frame(&mut app, &ctx, initial, initial == Some(egui::Theme::Light));
        }

        let ctx = egui::Context::default();
        let mut engine = soundcraft_engine::demo::demo_engine();
        let track = engine.session_mut().tracks.first_mut().unwrap();
        track.color = [19, 83, 147];
        track.playlists.iter_mut().flat_map(|playlist| &mut playlist.clips).next().unwrap().color = Some([211, 57, 99]);
        let mut app = SoundApp::new(engine, None, Services::default());
        for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            app.run("ui.theme", json!({"mode": mode.id()})).unwrap();
            for appearance in appearances {
                let light = mode == ThemeMode::Light || (mode == ThemeMode::System && appearance == Some(egui::Theme::Light));
                frame(&mut app, &ctx, appearance, light);
            }
            if mode != ThemeMode::System {
                let latest = if mode == ThemeMode::Light { egui::Theme::Dark } else { egui::Theme::Light };
                frame(&mut app, &ctx, Some(latest), mode == ThemeMode::Light);
                app.run("ui.theme", json!({"mode": "system"})).unwrap();
                // Resolve the current context immediately, without another OS appearance event.
                app.logic(&ctx);
                assert_eq!(is_light(), latest == egui::Theme::Light);
                assert_eq!(ctx.global_style().visuals.dark_mode, latest != egui::Theme::Light);
                frame(&mut app, &ctx, Some(latest), latest == egui::Theme::Light);
            }
        }
    }

    /// Every palette must be usable, not just pretty: body and dim text readable on the desk, panels
    /// raised above it, and each palette recognisably its own.
    #[test]
    fn every_palette_is_readable_and_distinct() {
        fn lum(c: Color32) -> f64 {
            let lin = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        }
        fn contrast(a: Color32, b: Color32) -> f64 {
            let (a, b) = (lum(a), lum(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }
        for p in Palette::ALL {
            let t = p.tokens();
            let body = contrast(t.text, t.window_bg);
            let dim = contrast(t.text_dim, t.window_bg);
            assert!(body >= 7.0, "{p:?}: body text {body:.2}:1");
            assert!(dim >= 4.5, "{p:?}: dim text {dim:.2}:1");
            assert_ne!(t.panel_bg, t.window_bg, "{p:?}: a panel must sit above the desk");
            assert_eq!(p.light(), lum(t.window_bg) > lum(t.text), "{p:?}: a light palette's desk must be lighter than its ink");
        }
        for (i, a) in Palette::ALL.iter().enumerate() {
            for b in &Palette::ALL[i + 1..] {
                assert_ne!(a.tokens().window_bg, b.tokens().window_bg, "{a:?} and {b:?} share a desk");
                assert_ne!(a.tokens().accent, b.tokens().accent, "{a:?} and {b:?} share an accent");
            }
        }
    }

    #[test]
    fn each_edit_mode_has_its_own_readable_active_colour() {
        // WCAG relative luminance and contrast ratio.
        fn lum(c: Color32) -> f64 {
            let lin = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * lin(c.r()) + 0.7152 * lin(c.g()) + 0.0722 * lin(c.b())
        }
        fn contrast(a: Color32, b: Color32) -> f64 {
            let (a, b) = (lum(a), lum(b));
            (a.max(b) + 0.05) / (a.min(b) + 0.05)
        }
        let modes = [EditMode::Shuffle, EditMode::Spot, EditMode::Slip, EditMode::Grid, EditMode::GridRelative];
        for (name, t) in [("dark", Tokens::DARK), ("light", Tokens::LIGHT)] {
            for (i, a) in modes.into_iter().enumerate() {
                let fill = t.edit_mode_on(a);
                assert_ne!(fill, t.mode_off, "{name}: {a:?} active must differ from inactive");
                // Small bold label: WCAG AA wants 4.5:1, at rest and at both ends of the pressed gradient.
                let pressed = crate::widgets::PRESSED_SHADE.map(|k| crate::widgets::shade(fill, k));
                for (state, face) in [("active", fill), ("pressed top", pressed[0]), ("pressed bottom", pressed[1])] {
                    let ratio = contrast(face, t.mode_on_text);
                    assert!(ratio >= 4.5, "{name}: {a:?} {state} label contrast {ratio:.2} is below 4.5");
                }
                for b in &modes[i + 1..] {
                    assert_ne!(fill, t.edit_mode_on(*b), "{name}: {a:?} and {b:?} share an active colour");
                }
            }
        }
    }
}
