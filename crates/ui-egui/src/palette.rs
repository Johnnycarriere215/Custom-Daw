//! Search: a command palette over every engine and UI command (Window › Search, Cmd+Ctrl+S).
//!
//! An empty query lists the commands most recently run from the palette, so the few actions a
//! session keeps using stay one keystroke away. Typing searches every command by label, menu path
//! or id, and a new query always starts at its first match.

use crate::SoundApp;
use crate::theme::{Tokens, bold, mono, regular};
use egui::{Align, Align2, Key, Layout, Rect, RichText, Sense, pos2, vec2};

/// How many recent commands the empty palette lists.
const RECENTS: usize = 8;
/// How many matches a query lists.
const RESULTS: usize = 12;
const ROW_HEIGHT: f32 = 26.0;

#[derive(Debug, Clone, Default)]
pub struct PaletteState {
    pub query: String,
    pub selected: usize,
    /// Commands run from the palette, most recent first. Kept when the palette closes.
    pub recents: Vec<String>,
    /// The query `selected` belongs to; a changed query starts again at the first match.
    last_query: String,
}

impl PaletteState {
    /// Start a query. A new query selects its first match, so Enter never runs a stale row.
    fn set_query(&mut self, query: &str) {
        if self.last_query != query {
            self.last_query = query.to_owned();
            self.selected = 0;
        }
    }

    /// Record a run command at the front of the recents, once.
    fn remember(&mut self, id: &str) {
        self.recents.retain(|recent| recent != id);
        self.recents.insert(0, id.to_owned());
        self.recents.truncate(RECENTS);
    }

    /// Close the palette, keeping the recents for the next open.
    fn close(&mut self) {
        self.query.clear();
        self.selected = 0;
        self.last_query.clear();
    }
}

#[derive(Clone, Debug)]
struct Entry {
    id: String,
    label: String,
    /// The menu path as shown, with `›` between levels.
    path: String,
    /// The menu path as the catalog spells it, with `>` between levels.
    catalog: String,
    shortcut: String,
}

fn entries() -> Vec<Entry> {
    let mut v: Vec<Entry> = soundcraft_engine::command_specs()
        .iter()
        .map(|c| Entry {
            id: c.id.to_string(),
            label: c.label.to_string(),
            path: c.menu.join(" › "),
            catalog: c.menu.join(" > "),
            shortcut: c.shortcut.unwrap_or("").to_string(),
        })
        .collect();
    for (id, label, path, shortcut) in crate::menus::UI_COMMANDS {
        v.push(Entry {
            id: id.to_string(),
            label: label.to_string(),
            path: path.replace(" > ", " › "),
            catalog: path.to_string(),
            shortcut: shortcut.unwrap_or("").to_string(),
        });
    }
    // A command the app keeps as a placeholder is never offered as something to run.
    v.retain(|entry| !soundcraft_engine::catalog::is_placeholder(&entry.catalog));
    v
}

/// Subsequence match score (higher is better), or None.
fn score(hay: &str, needle: &str) -> Option<i32> {
    if needle.is_empty() {
        return Some(0);
    }
    let h = hay.to_lowercase();
    let n = needle.to_lowercase();
    if let Some(i) = h.find(&n) {
        return Some(1000 - i32::try_from(i).unwrap_or(999));
    }
    let mut it = h.chars();
    let mut gaps = 0;
    for c in n.chars() {
        let mut found = false;
        for hc in it.by_ref() {
            if hc == c {
                found = true;
                break;
            }
            gaps += 1;
        }
        if !found {
            return None;
        }
    }
    Some(500 - gaps)
}

/// The matches for a query, best first, capped at [`RESULTS`].
fn matching(all: &[Entry], query: &str) -> Vec<Entry> {
    let mut hits: Vec<(i32, Entry)> = all
        .iter()
        .filter_map(|entry| {
            let label = crate::localization::text(&entry.label);
            let path = entry.path.split(" › ").map(crate::localization::text).collect::<Vec<_>>().join(" › ");
            score(&format!("{label} {path} {} {} {}", entry.label, entry.path, entry.id), query).map(|s| (s, entry.clone()))
        })
        .collect();
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.label.cmp(&b.1.label)));
    hits.truncate(RESULTS);
    hits.into_iter().map(|(_, entry)| entry).collect()
}

/// The recent commands, most recent first, skipping any the registry no longer has.
fn recents(all: &[Entry], recents: &[String]) -> Vec<Entry> {
    recents.iter().filter_map(|id| all.iter().find(|entry| entry.id == *id).cloned()).collect()
}

pub fn show(app: &mut SoundApp, ctx: &egui::Context) {
    if !app.ui.show_search {
        return;
    }
    let t = Tokens::current();
    let all = entries();
    let mut run: Option<String> = None;
    let mut close = ctx.input(|i| i.key_pressed(Key::Escape));
    let query = app.palette.query.trim().to_owned();
    app.palette.set_query(&query);
    let hits = if query.is_empty() { recents(&all, &app.palette.recents) } else { matching(&all, &query) };
    let (down, up, enter) = ctx.input(|i| (i.key_pressed(Key::ArrowDown), i.key_pressed(Key::ArrowUp), i.key_pressed(Key::Enter)));
    if down {
        app.palette.selected = (app.palette.selected + 1).min(hits.len().saturating_sub(1));
    }
    if up {
        app.palette.selected = app.palette.selected.saturating_sub(1);
    }
    app.palette.selected = app.palette.selected.min(hits.len().saturating_sub(1));
    let heading =
        if query.is_empty() { crate::localization::text("Recent commands").to_owned() } else { crate::localized_format!("{} results", hits.len()) };
    egui::Window::new(crate::localization::text("Search"))
        .id(egui::Id::unique("Search"))
        .collapsible(false)
        .resizable(false)
        .title_bar(false)
        .anchor(Align2::CENTER_TOP, vec2(0.0, 80.0))
        .default_width(560.0)
        .frame(egui::Frame::window(&ctx.global_style()).inner_margin(egui::Margin::same(12)))
        .show(ctx, |ui| {
            ui.set_width(536.0);
            let edit = ui.add(
                egui::TextEdit::singleline(&mut app.palette.query)
                    .hint_text(crate::localization::text("Search commands…"))
                    .desired_width(f32::INFINITY)
                    .font(mono(15.0)),
            );
            edit.request_focus();
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new(heading).font(bold(10.5)).color(t.text_dim));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(crate::localization::text("↑↓ to move · Enter to run · Esc to close")).font(regular(9.5)).color(t.text_dim),
                    );
                });
            });
            egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(332.0).show(ui, |ui| {
                if hits.is_empty() {
                    ui.add_space(10.0);
                    let message = if query.is_empty() {
                        crate::localization::text("Type to search every command.").to_owned()
                    } else {
                        crate::localized_format!("No commands match “{query}”.", query = query)
                    };
                    ui.label(RichText::new(message).font(regular(11.5)).color(t.text_dim));
                    return;
                }
                for (index, entry) in hits.iter().enumerate() {
                    let shortcut = crate::shortcuts::display_shortcut(&entry.shortcut, ctx.os().is_mac());
                    if command_row(ui, entry, index == app.palette.selected, &shortcut).clicked() {
                        run = Some(entry.id.clone());
                    }
                }
            });
            if enter && let Some(entry) = hits.get(app.palette.selected) {
                run = Some(entry.id.clone());
            }
        });
    if let Some(id) = run {
        close = true;
        app.palette.remember(&id);
        let path = all.iter().find(|entry| entry.id == id).map(|entry| entry.catalog.clone()).unwrap_or_default();
        crate::menus::invoke_menu(app, &id, &path);
    }
    if close {
        app.ui.show_search = false;
        app.palette.close();
    }
}

/// One result: its name, the menu it lives in, and its shortcut at the right edge.
fn command_row(ui: &mut egui::Ui, entry: &Entry, selected: bool, shortcut: &str) -> egui::Response {
    let t = Tokens::current();
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), ROW_HEIGHT), Sense::click());
    let paint = ui.painter().with_clip_rect(rect);
    if selected {
        paint.rect_filled(rect, 6.0, t.selection);
    } else if response.hovered() {
        paint.rect_filled(rect, 6.0, t.button);
    }
    let label = crate::localization::text(&entry.label);
    let galley = paint.layout_no_wrap(label.to_owned(), bold(12.5), t.text);
    let label_width = galley.size().x;
    paint.galley(pos2(rect.min.x + 8.0, rect.center().y - galley.size().y / 2.0), galley, t.text);
    let shortcut_galley = (!shortcut.is_empty()).then(|| paint.layout_no_wrap(shortcut.to_owned(), mono(10.0), t.text_dim));
    let shortcut_left = shortcut_galley.as_ref().map_or(rect.max.x - 8.0, |galley| rect.max.x - 8.0 - galley.size().x);
    let path = entry.path.split(" › ").map(crate::localization::text).collect::<Vec<_>>().join(" › ");
    if !path.is_empty() {
        let path_x = (rect.min.x + 20.0 + label_width).min(shortcut_left - 24.0);
        let path_galley = paint.layout_no_wrap(path, regular(10.0), t.text_dim);
        let clip = Rect::from_min_max(pos2(path_x, rect.min.y), pos2(shortcut_left - 12.0, rect.max.y));
        paint.with_clip_rect(clip).galley(pos2(path_x, rect.center().y - path_galley.size().y / 2.0), path_galley, t.text_dim);
    }
    if let Some(galley) = shortcut_galley {
        paint.galley(pos2(shortcut_left, rect.center().y - galley.size().y / 2.0), galley, t.text_dim);
    }
    let name = format!("{} — {}", label, entry.path);
    let _ = ui.ctx().accesskit_node_builder(response.id, |node| node.set_label(name));
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: &str, label: &str) -> Entry {
        Entry {
            id: id.to_owned(),
            label: label.to_owned(),
            path: "Edit › Test".to_owned(),
            catalog: "Edit > Test".to_owned(),
            shortcut: String::new(),
        }
    }

    #[test]
    fn scoring_prefers_substrings() {
        assert!(super::score("Duplicate", "dup") > super::score("Duplicate", "dpl"));
        assert!(super::score("Bounce Mix", "xyz").is_none());
        assert_eq!(super::score("anything", ""), Some(0));
    }

    /// A recents list is ordered most recent first, holds each command once and stays capped.
    #[test]
    fn recents_are_ordered_unique_and_capped() {
        let mut state = PaletteState::default();
        state.remember("a");
        state.remember("b");
        state.remember("a");
        assert_eq!(state.recents, ["a", "b"]);
        for i in 0..20 {
            state.remember(&format!("cmd{i}"));
        }
        assert_eq!(state.recents.len(), RECENTS);
        assert_eq!(state.recents[0], "cmd19");
    }

    /// A new query selects its first match, so Enter cannot run a row from the previous query.
    #[test]
    fn a_new_query_starts_at_the_first_match() {
        let mut state = PaletteState::default();
        state.set_query("mix");
        state.selected = 5;
        state.set_query("mix");
        assert_eq!(state.selected, 5, "the same query keeps the selection");
        state.set_query("bounce");
        assert_eq!(state.selected, 0);
    }

    /// The empty palette resolves recents to real commands and skips ones that no longer exist.
    #[test]
    fn recents_resolve_and_skip_missing_commands() {
        let all = [entry("a", "Alpha"), entry("b", "Beta")];
        let listed = super::recents(&all, &["b".to_owned(), "gone".to_owned(), "a".to_owned()]);
        assert_eq!(listed.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["b", "a"]);
    }

    /// Closing keeps the recents but clears the query and the highlight.
    #[test]
    fn closing_keeps_recents() {
        let mut state = PaletteState::default();
        state.remember("mix.window");
        state.query = "bounce".to_owned();
        state.selected = 3;
        state.close();
        assert!(state.query.is_empty());
        assert_eq!(state.selected, 0);
        assert_eq!(state.recents, ["mix.window"]);
    }
}
