//! Painting the undo-safety panel and taking its keys.

use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::FrameFill as _;
use crate::zoom::zpx;
use gitpoulpi_core::domain::{short, JournalState};
use gitpoulpi_i18n::msg::undo_safety as m;
use gitpoulpi_link::undo_label as label;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, AnyElement, App, AppContext as _, Context, Entity, Focusable,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::safety::{current, OpenSafety, SafetyView};

gpui_kit::actions!(gp_safety, [PaneNext, PanePrev, ViewNext, ViewPrev]);

/// Key context of the panel. `Tab` walks the panes and `Ctrl+Tab` the views, as the terminal UI's panel; the
/// window would otherwise take them for its own focus walk.
pub(crate) const CONTEXT: &str = "GpSafety";

pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", PaneNext, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("shift-tab", PanePrev, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("ctrl-tab", ViewNext, Some(CONTEXT)),
        gpui_kit::KeyBinding::new("ctrl-shift-tab", ViewPrev, Some(CONTEXT)),
    ]);
}
use super::safety_model::{
    age, day_heading, history_detail, person, row_state, tag, Act, Line, RowState, Tab,
};
use super::safety_panes::{Divider, Pane};
use super::widgets::{button_tab, chip};
use crate::theme::Skin;

pub(super) const ROW_H: f32 = 24.0;

/// Room left around the panel, which otherwise takes the whole window.
const PANEL_MARGIN: f32 = 8.0;

impl Focusable for SafetyView {
    fn focus_handle(&self, _: &App) -> gpui_kit::FocusHandle {
        self.focus.clone()
    }
}

impl SafetyView {
    /// A key typed in the panel: moves, switches view, runs the action whose letter it is.
    pub fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        // `Alt+arrows` move the dividers of the panes, `Alt+0` puts them back (the terminal's `alt_key`).
        if ks.modifiers.alt
            && !ks.modifiers.platform
            && !ks.modifiers.control
            && self.tab != Tab::History
        {
            match ks.key.as_str() {
                "left" => self.nudge_divider(Divider::Vertical, -1, cx),
                "right" => self.nudge_divider(Divider::Vertical, 1, cx),
                "up" => self.nudge_divider(Divider::Horizontal, -1, cx),
                "down" => self.nudge_divider(Divider::Horizontal, 1, cx),
                "0" => self.reset_dividers(cx),
                _ => {}
            }
            return;
        }
        if ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        if ks.modifiers.control {
            if ks.key == "p" {
                window.defer(cx, crate::commands::palette::open);
            }
            return;
        }
        let key = ks.key.as_str();
        let panes = self.tab != Tab::History;
        let focus = self.panes.focus;
        match key {
            "up" | "k" if panes && focus == Pane::Files => self.move_file(-1, cx),
            "down" | "j" if panes && focus == Pane::Files => self.move_file(1, cx),
            "up" | "k" if panes && focus == Pane::Diff => self.scroll_diff(-1, cx),
            "down" | "j" if panes && focus == Pane::Diff => self.scroll_diff(1, cx),
            "pageup" if panes && focus == Pane::Files => self.move_file(-8, cx),
            "pagedown" if panes && focus == Pane::Files => self.move_file(8, cx),
            "pageup" if panes && focus == Pane::Diff => self.scroll_diff(-8, cx),
            "pagedown" if panes && focus == Pane::Diff => self.scroll_diff(8, cx),
            "home" if panes && focus == Pane::Files => self.move_file(-100_000, cx),
            "end" | "G" if panes && focus == Pane::Files => self.move_file(100_000, cx),
            "home" if panes && focus == Pane::Diff => self.scroll_diff(-100_000, cx),
            "end" | "G" if panes && focus == Pane::Diff => self.scroll_diff(100_000, cx),
            "left" | "right" if panes && focus == Pane::Files => {
                self.fold_at_cursor(key == "right", cx)
            }
            "enter" if panes && focus == Pane::Files => self.enter_file(cx),
            "v" if panes => self.toggle_mode(cx),
            "up" | "k" => self.move_selection(-1, cx),
            "down" | "j" => self.move_selection(1, cx),
            "pageup" => self.move_selection(-8, cx),
            "pagedown" => self.move_selection(8, cx),
            "home" => self.move_selection(-100_000, cx),
            "end" | "G" => self.move_selection(100_000, cx),
            "escape" => window.close_dialog(cx),
            // The row menu (the terminal UI's `.`, Menu and Shift+F10).
            "." | "menu" => self.open_row_menu(None, window, cx),
            "f10" if ks.modifiers.shift => self.open_row_menu(None, window, cx),
            "1" => self.set_tab(Tab::History, cx),
            "2" => self.set_tab(Tab::Reflog, cx),
            "3" => self.set_tab(Tab::Lost, cx),
            letter => {
                let acts = self.actions();
                let all = [
                    Act::UndoTo,
                    Act::RedoTo,
                    Act::UndoSequence,
                    Act::RestoreOnly,
                    Act::Offer,
                    Act::ShowInLog,
                    Act::CreateBranch,
                    Act::RestoreRef,
                    Act::CherryPick,
                    Act::CreateTag,
                    Act::ApplyToWorktree,
                    Act::SaveAsStash,
                    Act::LoadMore,
                ];
                // Several views share a letter; the action that applies to the selected row wins.
                let hit = all
                    .iter()
                    .copied()
                    .find(|a| a.key() == letter && acts.contains(a))
                    .or_else(|| {
                        all.iter()
                            .copied()
                            .find(|a| a.key() == letter && self.owns(*a))
                    });
                if let Some(act) = hit {
                    self.run(act, cx);
                }
            }
        }
    }

    /// `Ctrl+Tab` / `Ctrl+Shift+Tab`: the next view.
    pub fn cycle_tab(&mut self, forward: bool, cx: &mut Context<Self>) {
        let order = [Tab::History, Tab::Reflog, Tab::Lost];
        let at = order.iter().position(|t| *t == self.tab).unwrap_or(0);
        let next = if forward {
            order[(at + 1) % 3]
        } else {
            order[(at + 2) % 3]
        };
        self.set_tab(next, cx);
    }

    /// Whether `act` belongs to the open view at all (so a letter that does not apply to the selected
    /// row still says why instead of doing nothing).
    fn owns(&self, act: Act) -> bool {
        match self.tab {
            Tab::History => matches!(
                act,
                Act::UndoTo | Act::RedoTo | Act::UndoSequence | Act::RestoreOnly | Act::Offer
            ),
            Tab::Reflog => matches!(
                act,
                Act::ShowInLog
                    | Act::CreateBranch
                    | Act::CreateTag
                    | Act::ApplyToWorktree
                    | Act::SaveAsStash
                    | Act::RestoreRef
                    | Act::LoadMore
            ),
            Tab::Lost => matches!(
                act,
                Act::CreateBranch
                    | Act::CreateTag
                    | Act::CherryPick
                    | Act::ApplyToWorktree
                    | Act::SaveAsStash
            ),
        }
    }

    /// The header line over the list.
    fn header(&self, state: &JournalState, cx: &App) -> String {
        match self.tab {
            Tab::History => {
                if !self.history.loaded {
                    return m::LOADING.get().to_string();
                }
                let n = self.history.undo_count as u64;
                let redo = self
                    .history
                    .rows
                    .len()
                    .saturating_sub(self.history.undo_count) as u64;
                let depth = crate::prefs::PrefsStore::get(cx)
                    .common()
                    .general
                    .undo_depth;
                let mut text = if depth == 0 {
                    m::header_unlimited(n)
                } else {
                    m::header_count(n, u64::from(depth))
                };
                if redo > 0 {
                    text.push_str("  |  ");
                    text.push_str(&m::header_redo(redo));
                }
                if state.disabled {
                    text = gitpoulpi_i18n::msg::undo_ui::DISABLED.get().to_string();
                }
                text
            }
            Tab::Reflog => m::reflog_for(self.reflog.refname.trim_start_matches("refs/heads/")),
            Tab::Lost => m::LOST_INTRO.get().to_string(),
        }
    }

    /// The number of lines in the open list.
    pub fn line_count(&self) -> usize {
        match self.tab {
            Tab::History => self.history.lines.len(),
            Tab::Reflog => self.reflog.rows(),
            Tab::Lost => self.lost.commits.len(),
        }
    }

    /// The text of the open list when it has nothing to list.
    pub fn empty_text(&self) -> Option<String> {
        match self.tab {
            Tab::History => self.history.error.clone().or_else(|| {
                (self.history.loaded && self.history.rows.is_empty())
                    .then(|| m::HISTORY_EMPTY.get().to_string())
            }),
            Tab::Reflog => self.reflog.error.clone().or_else(|| {
                (self.reflog.loaded && self.reflog.entries.is_empty())
                    .then(|| m::reflog_empty(&self.reflog.refname))
            }),
            Tab::Lost => self.lost.error.clone().or_else(|| {
                (self.lost.loaded && !self.lost.scanning && self.lost.commits.is_empty())
                    .then(|| m::LOST_EMPTY.get().to_string())
            }),
        }
    }

    /// What a row says, as the terminal's `row_cells`: the left text, the age, the tag, the tag's colour and
    /// whether the left text is dimmed (an undone entry).
    fn row_cells(
        &self,
        ix: usize,
        skin: &Skin,
        state: &JournalState,
    ) -> Option<(String, String, String, gpui_kit::Hsla, bool)> {
        match self.tab {
            Tab::History => {
                let Line::Row(row) = *self.history.lines.get(ix)? else {
                    return None;
                };
                let r = &self.history.rows[row];
                let st = row_state(r, row, state);
                let color = match &st {
                    RowState::Blocked(_) => skin.warning,
                    RowState::Undone => skin.muted,
                    RowState::Undoable => skin.accent,
                };
                Some((
                    label::entry_text(&r.entry),
                    age(r.entry.summary.at),
                    tag(r, &st),
                    color,
                    r.redo,
                ))
            }
            Tab::Reflog => {
                if self.reflog.is_more_row(ix) {
                    // The row that asks for the next page.
                    let text = if self.reflog.fetching_more {
                        m::LOADING.get().to_string()
                    } else {
                        format!("... {}", m::BTN_LOAD_MORE.get())
                    };
                    return Some((text, String::new(), String::new(), skin.accent, false));
                }
                let e = self.reflog.entries.get(ix)?;
                Some((
                    format!("{}  {}", short(e.new), e.message),
                    age(e.time),
                    person(&e.committer).to_string(),
                    skin.muted,
                    false,
                ))
            }
            Tab::Lost => {
                let c = self.lost.commits.get(ix)?;
                let source = match c.source {
                    gitpoulpi_core::domain::LostSource::Reflog => m::SOURCE_REFLOG.get(),
                    gitpoulpi_core::domain::LostSource::Pin => m::SOURCE_PIN.get(),
                    gitpoulpi_core::domain::LostSource::Dangling => m::SOURCE_DANGLING.get(),
                };
                Some((
                    format!("{}  {}", short(c.oid), c.summary),
                    age(c.time),
                    format!("[{source}]"),
                    skin.accent,
                    false,
                ))
            }
        }
    }

    /// The width of the age and tag columns, in the terminal's cells: one width for the whole list, the tag
    /// column reserved even on rows without a tag, so every age lines up.
    fn column_cells(&self, skin: &Skin, state: &JournalState) -> (usize, usize) {
        use crate::settings::layout::width_of;
        (0..self.line_count())
            .filter_map(|ix| self.row_cells(ix, skin, state))
            .fold((0, 0), |(a, t), (_, age, tag, _, _)| {
                (a.max(width_of(&age)), t.max(width_of(&tag)))
            })
    }

    /// The key line under the buttons, per view (the terminal UI's `render_hints`).
    fn hint_pairs(&self) -> Vec<(String, &'static str)> {
        let mut pairs: Vec<(String, &'static str)> =
            vec![("\u{2191}\u{2193}".to_string(), m::HINT_MOVE.get())];
        if self.tab != Tab::History {
            pairs.push(("Tab".into(), m::HINT_PANE.get()));
        }
        pairs.push(("1-3".into(), m::HINT_VIEWS.get()));
        match self.tab {
            Tab::History => {
                pairs.push(("u".into(), m::HINT_UNDO_TO.get()));
                pairs.push(("r".into(), m::HINT_RESTORE.get()));
                pairs.push(("y".into(), m::HINT_REDO_TO.get()));
            }
            Tab::Reflog => {
                pairs.push(("r".into(), m::HINT_RESTORE.get()));
                pairs.push(("b".into(), m::HINT_BRANCH.get()));
                pairs.push(("t".into(), m::HINT_TAG.get()));
                pairs.push(("w".into(), m::HINT_APPLY.get()));
                pairs.push(("s".into(), m::HINT_STASH.get()));
                pairs.push(("l".into(), m::HINT_SHOW.get()));
                pairs.push(("v".into(), m::HINT_TREE.get()));
                if self.reflog.more {
                    pairs.push(("m".into(), m::BTN_LOAD_MORE.get()));
                }
            }
            Tab::Lost => {
                pairs.push(("b".into(), m::HINT_BRANCH.get()));
                pairs.push(("t".into(), m::HINT_TAG.get()));
                pairs.push(("c".into(), m::HINT_PICK.get()));
                pairs.push(("w".into(), m::HINT_APPLY.get()));
                pairs.push(("s".into(), m::HINT_STASH.get()));
                pairs.push(("v".into(), m::HINT_TREE.get()));
            }
        }
        pairs.push((".".into(), m::HINT_MENU.get()));
        if self.tab != Tab::History {
            pairs.push(("Alt+\u{2190}/\u{2192}".into(), m::HINT_RESIZE.get()));
        }
        pairs
    }

    /// The key line's words, as the panel shows them (`move · 1-3 view · ...`).
    pub fn hint_line(&self) -> String {
        self.hint_pairs()
            .into_iter()
            .map(|(k, w)| format!("{k} {w}"))
            .collect::<Vec<_>>()
            .join(" \u{00b7} ")
    }

    fn hints_row(&self, skin: &Skin) -> gpui_kit::Div {
        let (accent, muted) = (skin.accent, skin.muted);
        let mut row = h_flex()
            .debug_selector(|| "safety-hints".to_string())
            .flex_none()
            .px_3()
            .pb_2()
            .text_xs()
            .overflow_hidden()
            .whitespace_nowrap();
        for (i, (key, what)) in self.hint_pairs().into_iter().enumerate() {
            let sep = if i == 0 { "" } else { " \u{00b7} " };
            row = row
                .child(div().text_color(muted).child(sep))
                .child(
                    div()
                        .text_color(accent)
                        .child(SharedString::from(format!("{key} "))),
                )
                .child(div().text_color(muted).child(what));
        }
        row
    }

    /// The panel's title, per view (the terminal UI's border title).
    pub fn title(&self) -> &'static str {
        match self.tab {
            Tab::History => m::TITLE_HISTORY.get(),
            Tab::Reflog => m::TITLE_REFLOG.get(),
            Tab::Lost => m::TITLE_LOST.get(),
        }
    }

    fn render_row(
        &self,
        ix: usize,
        skin: &Skin,
        state: &JournalState,
        cols: (usize, usize),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use crate::settings::layout::cells;
        let base = h_flex()
            .id(("safety-row", ix))
            .debug_selector(move || format!("safety-row-{ix}"))
            .w_full()
            .h(px(crate::zoom::scale(ROW_H)))
            .px_3()
            .gap_3()
            .items_center()
            .text_sm();
        // The history list's separators: a day heading or the undone divider, a thin labelled rule.
        if self.tab == Tab::History {
            let text = match self.history.lines[ix] {
                Line::Day(day) => Some(day_heading(day, crate::prefs::PrefsStore::get(cx).dates())),
                Line::Redo => Some(
                    gitpoulpi_i18n::msg::undo_label::DIVIDER_REDO
                        .get()
                        .to_string(),
                ),
                Line::Row(_) => None,
            };
            if let Some(text) = text {
                return base
                    .text_color(skin.muted)
                    .child(
                        div()
                            .flex_none()
                            .child(SharedString::from(format!("\u{2500}\u{2500} {text} "))),
                    )
                    .child(div().flex_1().h(zpx(1.0)).bg(skin.border))
                    .into_any_element();
            }
        }
        let Some((left, when, tag, tag_color, dim)) = self.row_cells(ix, skin, state) else {
            return base.into_any_element();
        };
        let selected = match self.tab {
            Tab::History => self.history.selected == ix,
            Tab::Reflog => self.reflog.cursor.selected == ix,
            Tab::Lost => self.lost.cursor.selected == ix,
        };
        let (age_w, tag_w) = cols;
        // One fixed-width icon column on the history rows, one glyph per action family.
        let icon = match (self.tab, self.history.lines.get(ix)) {
            (Tab::History, Some(Line::Row(row))) => Some(super::safety_model::family_glyph(
                label::family(self.history.rows[*row].entry.summary.kind),
            )),
            _ => None,
        };
        base.text_color(if dim { skin.muted } else { skin.text })
            .when(selected, |d| d.bg(skin.selection))
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .when_some(icon, |d, glyph| {
                d.child(
                    div()
                        .flex_none()
                        .w(cells(2))
                        .debug_selector(move || format!("safety-icon-{ix}"))
                        .flex()
                        .justify_center()
                        .child(glyph),
                )
            })
            .child(
                div()
                    .id(("safety-label", ix))
                    .debug_selector(move || format!("safety-label-{ix}"))
                    .flex_1()
                    .truncate()
                    .tooltip(crate::util::path_label::owned_tip(
                        self.row_tip(ix, &left, state),
                    ))
                    .child(SharedString::from(left)),
            )
            .child(
                div()
                    .flex_none()
                    .w(cells(age_w))
                    .debug_selector(move || format!("safety-age-{ix}"))
                    .flex()
                    .justify_end()
                    // The terminal UI paints the age in the row's tag colour (`safety_panel/render.rs`):
                    // the accent on an undoable entry, muted once undone, the warning when blocked.
                    .text_color(crate::weight::note_color(
                        &format!("safety-age-{ix}"),
                        tag_color,
                    ))
                    .child(SharedString::from(when)),
            )
            .when(tag_w > 0, |d| {
                d.child(
                    div()
                        .flex_none()
                        .w(cells(tag_w))
                        .debug_selector(move || format!("safety-tag-{ix}"))
                        .text_color(tag_color)
                        .child(SharedString::from(tag)),
                )
            })
            .on_click(cx.listener(move |this, _, _, cx| this.select(ix, cx)))
            // A right-click selects the row and opens its menu under the pointer (the terminal UI's).
            .on_mouse_down(
                gpui_kit::MouseButton::Right,
                cx.listener(move |this, ev: &gpui_kit::MouseDownEvent, window, cx| {
                    this.select(ix, cx);
                    this.open_row_menu(Some(ev.position), window, cx);
                    cx.stop_propagation();
                }),
            )
            .into_any_element()
    }

    /// The tooltip of a row's label: its whole text (the label is cut to the list's width) and, on a
    /// history entry, the lines the detail area shows for it once selected (the terminal UI's).
    fn row_tip(&self, ix: usize, left: &str, state: &JournalState) -> String {
        let mut lines = vec![left.to_string()];
        if self.tab == Tab::History {
            if let Some(Line::Row(row)) = self.history.lines.get(ix) {
                let r = &self.history.rows[*row];
                lines.extend(history_detail(r, &row_state(r, *row, state)));
            }
        }
        lines.join("\n")
    }

    /// The lines under the list: what the selected row is and what its actions bring back.
    fn detail_lines(&self, state: &JournalState) -> Vec<String> {
        match self.tab {
            Tab::History => self
                .history
                .selected()
                .map(|r| {
                    let index = self.history.selected_row().unwrap_or(0);
                    history_detail(r, &row_state(r, index, state))
                })
                .unwrap_or_default(),
            // The terminal shows the selected entry's words only under the history list; the panes of the
            // other two views carry the commit's header.
            Tab::Reflog | Tab::Lost => Vec::new(),
        }
    }
}

impl Render for SafetyView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.prepare_panes(cx);
        let skin = cx.global::<Skin>().clone();
        let state = self.journal_state();
        let count = self.line_count();
        // The undo history is as tall as its rows (the dialog follows its content); the other views take
        // the dialog's whole height.
        let history_h =
            (self.tab == Tab::History).then(|| history_size(count, window.viewport_size()).1);
        let tabs = h_flex()
            .gap_1()
            .child(
                button_tab(
                    "safety-tab-history",
                    m::TAB_HISTORY.get(),
                    self.tab == Tab::History,
                    &skin,
                )
                .nav_spot()
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::History, cx))),
            )
            .child(
                button_tab(
                    "safety-tab-reflog",
                    m::tab_reflog(self.reflog.refname.trim_start_matches("refs/heads/")),
                    self.tab == Tab::Reflog,
                    &skin,
                )
                .nav_spot()
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Reflog, cx))),
            )
            .child(
                button_tab(
                    "safety-tab-lost",
                    m::TAB_LOST.get(),
                    self.tab == Tab::Lost,
                    &skin,
                )
                .nav_spot()
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Lost, cx))),
            );
        let list: AnyElement = match self.empty_text() {
            Some(text)
                if count == 0 || self.tab == Tab::History && self.history.rows.is_empty() =>
            {
                div()
                    .flex_1()
                    .p_3()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(text)
                    .into_any_element()
            }
            _ => uniform_list(
                "safety-list",
                count,
                cx.processor(|this, range: std::ops::Range<usize>, _window, cx| {
                    let skin = cx.global::<Skin>().clone();
                    let state = this.journal_state();
                    let cols = this.column_cells(&skin, &state);
                    range
                        .map(|ix| this.render_row(ix, &skin, &state, cols, cx))
                        .collect::<Vec<_>>()
                }),
            )
            .track_scroll(&self.scroll)
            .flex_1()
            .min_h_0()
            .into_any_element(),
        };
        let refname = self.reflog.refname.clone();
        let buttons: Vec<AnyElement> = self
            .actions()
            .into_iter()
            .map(|act| {
                let danger = matches!(act, Act::UndoSequence);
                chip(
                    ("safety-act", act as usize),
                    act.label(&state, &refname),
                    act.key(),
                    !self.busy,
                    danger,
                    &skin,
                )
                .on_click(cx.listener(move |this, _, _, cx| this.run(act, cx)))
                .into_any_element()
            })
            .collect();
        let detail = self.detail_lines(&state);
        v_flex()
            .key_context(CONTEXT)
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
            .on_action(cx.listener(|this, _: &PaneNext, _, cx| this.cycle_focus(true, cx)))
            .on_action(cx.listener(|this, _: &PanePrev, _, cx| this.cycle_focus(false, cx)))
            .on_action(cx.listener(|this, _: &ViewNext, _, cx| this.cycle_tab(true, cx)))
            .on_action(cx.listener(|this, _: &ViewPrev, _, cx| this.cycle_tab(false, cx)))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            // A held divider follows the pointer until the button is let go.
            .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                if this.panes.drag.is_some() {
                    this.drag_to(ev.position, cx);
                }
            }))
            .on_mouse_up(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, _, _, cx| this.release_divider(cx)),
            )
            .debug_selector(|| "safety-panel".to_string())
            .w_full()
            // The history's own height is its rows'; once the user sizes the dialog the frame's height
            // rules (`frame_body`), and the list between the fixed rows takes what is given or taken.
            .map(|d| match history_h {
                Some(h) => d.frame_body(h),
                None => d.h_full().fills_frame(),
            })
            // The terminal UI's order: the title in the frame, the views, the count line.
            .child(
                div()
                    .debug_selector(|| "safety-title".to_string())
                    .px_3()
                    .pt_2()
                    .pr(zpx(40.0))
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.text)
                    .child(self.title()),
            )
            .child(div().px_2().py_1().child(tabs))
            .child(
                div()
                    .px_3()
                    .pb_1()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(self.header(&state, cx)),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_h_0()
                    .border_t_1()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(if self.tab == Tab::History {
                        list
                    } else {
                        {
                            let cols = self.shares(Divider::Vertical);
                            let mut list_box = v_flex()
                                .debug_selector(|| "safety-list-box".to_string())
                                .h_full()
                                .min_h_0()
                                .child(list);
                            list_box.style().flex_grow = Some(f32::from(cols[0]));
                            list_box.style().flex_basis = Some(px(0.0).into());
                            let mut right = self.right_column(&skin, cx);
                            right.style().flex_grow = Some(f32::from(cols[1]));
                            right.style().flex_basis = Some(px(0.0).into());
                            h_flex()
                                .relative()
                                .flex_1()
                                .min_h_0()
                                .child(list_box.min_w(px(super::safety_panes::min_col_px())))
                                .child(self.divider(Divider::Vertical, &skin, cx))
                                .child(right.min_w(px(super::safety_panes::min_col_px())))
                                .child(super::safety_panes::probe_cell(self.panes.body.clone()))
                                .into_any_element()
                        }
                    }),
            )
            .child(
                v_flex()
                    .px_3()
                    .py_1()
                    .min_h(zpx(if self.tab == Tab::History { 54.0 } else { 0.0 }))
                    .text_xs()
                    .text_color(skin.muted)
                    .children(
                        detail
                            .into_iter()
                            .map(|l| div().child(SharedString::from(l))),
                    )
                    .when_some(self.note.clone(), |d, (text, error)| {
                        d.child(
                            div()
                                .text_color(if error { skin.danger } else { skin.text })
                                .child(SharedString::from(text)),
                        )
                    }),
            )
            .child(
                h_flex()
                    .px_2()
                    .py_2()
                    .gap_2()
                    .flex_wrap()
                    .children(buttons)
                    .child(div().flex_1())
                    .child(
                        chip("safety-close", m::BTN_CLOSE.get(), "", true, false, &skin)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    ),
            )
            .child(self.hints_row(&skin))
            .children(self.row_menu().cloned())
    }
}

/// The undo history dialog's default width at 100% zoom: room for an entry's words (the label takes what the
/// icon, age and tag leave), its age and tag, and the key line. The whole window was too wide, 760 px a
/// little narrow.
const HISTORY_W: f32 = 880.0;
/// Its default ceiling at 100% zoom; past it the list scrolls.
const HISTORY_MAX_H: f32 = 736.0;
/// Everything but the list, at 100% zoom: the title, the views, the count line, the selected entry's words
/// (at least three lines), the buttons and the key line.
const HISTORY_CHROME_H: f32 = 240.0;
/// The fewest rows the list keeps room for, so an empty or short history is not a sliver.
const HISTORY_MIN_ROWS: usize = 9;
/// What the dialog leaves of the window around it.
const HISTORY_ROOM: f32 = 24.0;
/// The undo history's id in the dialog frame (its kept place and size) and its smallest size, in terminal
/// cells: room for the tabs, a few rows, the selected entry's words and the buttons.
const HISTORY_FRAME: &str = "undo_history";
const HISTORY_MIN_COLS: u16 = 60;
const HISTORY_MIN_ROWS_CELLS: u16 = 16;

/// The undo history dialog's size for `lines` list lines in a window of `room`: its rows' height plus the
/// rest, between a few rows and the ceiling, never past the window.
fn history_size(
    lines: usize,
    room: gpui_kit::Size<gpui_kit::Pixels>,
) -> (gpui_kit::Pixels, gpui_kit::Pixels) {
    let around = zpx(HISTORY_ROOM) * 2.0;
    let width = zpx(HISTORY_W).min(room.width - around);
    let rows = lines.max(HISTORY_MIN_ROWS) as f32;
    let fit = zpx(HISTORY_CHROME_H) + px(crate::zoom::scale(ROW_H)) * rows;
    let height = fit
        .min(zpx(HISTORY_MAX_H))
        .min(room.height - around)
        .max(px(0.0));
    (width.max(px(0.0)), height)
}

/// Shows the panel on `tab` (the Reflog of `refname`) in a dialog; the open one is reused.
pub fn open(
    tab: Tab,
    refname: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<SafetyView>> {
    if let Some(existing) = current(cx) {
        existing.update(cx, |v, cx| match (tab, refname.as_deref()) {
            (Tab::Reflog, Some(name)) => v.show_reflog_of(name, cx),
            _ => v.set_tab(tab, cx),
        });
        return Some(existing);
    }
    let backend = crate::app::workspace_of(cx)?.read(cx).backend().clone();
    let view = cx.new(|cx| SafetyView::new(backend, tab, refname, window, cx));
    cx.set_global(OpenSafety(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, window, cx| {
            let room = window.viewport_size();
            let dialog = dialog.close_button(true).overlay_closable(true).p_0();
            let (tab, lines) = {
                let v = view.read(cx);
                (v.tab, v.line_count())
            };
            let view = view.clone();
            // The undo history is a dialog of its own size: a readable width, as tall as its rows up to a
            // ceiling (then its list scrolls), centred. The view sets that height on itself (a height set
            // on the dialog is not what the toolkit centres with); rebuilt on every frame, so it follows
            // the rows and the window.
            if tab == Tab::History {
                let (w, _) = history_size(lines, room);
                // The shared dialog frame: moved by its title, resized by its edges and corners (never
                // under `HISTORY_MIN_COLS` x `HISTORY_MIN_ROWS_CELLS`, never past the window), centred
                // again by the reset.
                return crate::movable::attach(
                    dialog.w(w).centered(),
                    crate::movable::Frame::resizable(
                        HISTORY_FRAME,
                        HISTORY_MIN_COLS,
                        HISTORY_MIN_ROWS_CELLS,
                    )
                    .centered(),
                    view,
                    window,
                    cx,
                );
            }
            let dialog = {
                // The Reflog and Lost work keep the whole window for their commit and diff panes, as the
                // terminal UI's panel (a small margin keeps the frame visible).
                let margin = zpx(PANEL_MARGIN);
                dialog
                    .w(room.width - margin * 2.0)
                    .h(room.height - margin * 2.0)
                    .margin_top(margin)
            };
            dialog.content(move |content, _, _| content.child(view.clone()))
        }
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus.clone();
        handle.focus(window, cx);
    });
    Some(view)
}
