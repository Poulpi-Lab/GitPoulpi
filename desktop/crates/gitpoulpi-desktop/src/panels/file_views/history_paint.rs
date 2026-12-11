//! Painting the File History's list: a row per commit (summary, author, date, size of the change), the
//! message of an empty or failed list, and the header with its mode buttons.

use crate::zoom::zpx;
use std::sync::Arc;

use gitpoulpi_app::compare::relative_age;
use gitpoulpi_core::domain::{short, FileChangeKind, FileHistoryEntry};
use gitpoulpi_i18n::msg::history_view as hv;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, relative, AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    WeakEntity,
};

use super::history::HistoryPanel;
use super::ViewEvent;
use crate::theme::Skin;

/// Height of one commit in the list: the summary line and the author line (the terminal UI's two lines).
pub(super) const ROW_H: f32 = 52.0;
pub(super) fn row_h() -> f32 {
    crate::zoom::scale(ROW_H)
}

/// The left gutter both lines share: the change badge on the first line, the avatar on the second.
const GUTTER: f32 = 18.0;
/// The room of the colored `+a -d` (or the word for a binary file), right-aligned.
const STATS_W: f32 = 84.0;
/// The stats appear from this list width up, the summary always staying (the terminal UI's 30 cells).
const SHOW_STATS_AT: f32 = 260.0;

/// One row of the list, as a snapshot the list closure owns.
pub(super) struct RowEnv {
    pub(super) entries: Arc<Vec<FileHistoryEntry>>,
    pub(super) cursor: usize,
    pub(super) range: (usize, usize),
    pub(super) more: bool,
    pub(super) loading: bool,
    pub(super) skin: Skin,
    pub(super) avatars: Option<super::avatars::Avatars>,
    /// The list's width in logical pixels (0 before the first layout).
    pub(super) width: f32,
    pub(super) now: i64,
    pub(super) me: WeakEntity<HistoryPanel>,
}

/// The change badge's letter and color, as git's own status letters.
fn badge(change: &FileChangeKind, skin: &Skin) -> (&'static str, Hsla) {
    match change {
        FileChangeKind::Added => ("A", skin.success),
        FileChangeKind::Modified => ("M", skin.warning),
        FileChangeKind::Deleted => ("D", skin.danger),
        FileChangeKind::Renamed { .. } => ("R", skin.info),
    }
}

impl RowEnv {
    pub(super) fn row(&self, ix: usize, cx: &mut gpui_kit::App) -> AnyElement {
        let row = self.row_of(ix);
        if let Some(a) = &self.avatars {
            a.flush(cx);
        }
        row
    }

    fn row_of(&self, ix: usize) -> AnyElement {
        let skin = &self.skin;
        let Some(e) = self.entries.get(ix) else {
            let text = if self.loading {
                hv::LOADING_MORE.get()
            } else {
                ""
            };
            return div()
                .h(px(row_h()))
                .px(zpx(8.0))
                .text_color(skin.muted)
                .child(text)
                .into_any_element();
        };
        let selected = ix >= self.range.0 && ix <= self.range.1;
        let (click, menu) = (self.me.clone(), self.me.clone());
        let (letter, color) = badge(&e.change, skin);
        let show_stats = self.width <= 0.0 || self.width >= crate::zoom::scale(SHOW_STATS_AT);
        let (selection, hover) = (skin.selection, skin.hover);
        let cursor = ix == self.cursor;
        let who = format!("{} <{}>", e.author_name, e.author_email);

        // Line 1: the badge, the summary, the colored `+a -d`.
        let mut first = h_flex()
            .w_full()
            .h(zpx(28.0))
            .flex_none()
            .overflow_hidden()
            .items_center()
            .gap(zpx(6.0))
            .child(
                div()
                    .debug_selector(move || format!("history-badge-{ix}"))
                    .w(zpx(GUTTER))
                    .flex_none()
                    .text_color(color)
                    .font_weight(FontWeight::BOLD)
                    .child(letter),
            )
            .child(
                div()
                    .debug_selector(move || format!("history-summary-{ix}"))
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .when(cursor, |d| d.font_weight(FontWeight::BOLD))
                    .child(e.summary.clone()),
            );
        if show_stats {
            let stats = div()
                .debug_selector(move || format!("history-stats-{ix}"))
                .w(zpx(STATS_W))
                .flex_none()
                .flex()
                .justify_end()
                .gap(zpx(4.0))
                .text_xs();
            first = first.child(match (e.added, e.removed) {
                (Some(a), Some(d)) => stats
                    .child(div().text_color(skin.success).child(format!("+{a}")))
                    .child(div().text_color(skin.danger).child(format!("-{d}"))),
                _ => stats.text_color(skin.muted).child(hv::BINARY.get()),
            });
        }

        // Line 2 (muted): the avatar, the author, the age, `old -> new` on a rename, the short sha.
        let sep = || div().flex_none().text_color(skin.muted).child("\u{b7}");
        let mut second = h_flex()
            .w_full()
            .h(zpx(22.0))
            .flex_none()
            .overflow_hidden()
            .items_center()
            .gap(zpx(6.0))
            .text_xs()
            .text_color(skin.muted)
            .child(crate::panels::log::tips::with_tip(
                div()
                    .id(("history-avatar-tip", ix))
                    .debug_selector(move || format!("history-avatar-{ix}"))
                    .w(zpx(GUTTER))
                    .flex_none()
                    .flex()
                    .items_center()
                    .children(self.avatars.as_ref().map(|a| {
                        a.draw(
                            &e.author_name,
                            &e.author_email,
                            &e.commit.to_hex(),
                            ix,
                            14.0,
                            skin,
                        )
                    })),
                who.clone(),
            ))
            .child(crate::panels::log::tips::with_tip(
                div()
                    .id(("history-author-tip", ix))
                    .debug_selector(move || format!("history-author-{ix}"))
                    .min_w_0()
                    .truncate()
                    .text_color(skin.text)
                    .child(e.author_name.clone()),
                who,
            ))
            .child(sep())
            .child(
                div()
                    .debug_selector(move || format!("history-date-{ix}"))
                    .flex_none()
                    .child(relative_age(self.now, e.timestamp)),
            );
        if let FileChangeKind::Renamed { from } = &e.change {
            second = second.child(sep()).child(
                div()
                    .debug_selector(move || format!("history-rename-{ix}"))
                    .min_w_0()
                    .max_w(relative(0.5))
                    .truncate()
                    .child(format!("{} \u{2192} {}", from.display(), e.path.display())),
            );
        }
        second = second.child(sep()).child(
            div()
                .debug_selector(move || format!("history-sha-{ix}"))
                .flex_none()
                .child(short(e.commit)),
        );

        v_flex()
            .id(("hrow", ix))
            .debug_selector(move || format!("history-row-{ix}"))
            .w_full()
            .h(px(row_h()))
            .flex_none()
            .overflow_hidden()
            .px(zpx(8.0))
            .py(zpx(2.0))
            .justify_center()
            .when(selected, |d| d.bg(selection))
            .when(!selected, |d| d.hover(move |d| d.bg(hover)))
            .child(first)
            .child(second)
            .on_click(move |ev, window, cx| {
                let shift = ev.modifiers().shift;
                let _ = click.update(cx, |p, cx| {
                    p.set_cursor(ix, shift, cx);
                    p.focus.focus(window, cx);
                });
            })
            .on_mouse_down(MouseButton::Right, move |ev, window, cx| {
                let at = ev.position;
                let _ = menu.update(cx, |p, cx| p.open_menu(ix, at, window, cx));
            })
            .into_any_element()
    }
}

pub(super) fn message(skin: &Skin, text: String) -> AnyElement {
    div()
        .debug_selector(|| "history-message".to_string())
        .p(zpx(12.0))
        .text_color(skin.muted)
        .child(SharedString::from(text))
        .into_any_element()
}

impl HistoryPanel {
    /// `focused`: the list has the keyboard. As the terminal UI's border title, which takes the border's
    /// colour, the title dims when the keyboard is on the diff.
    pub(super) fn header(
        &self,
        skin: &Skin,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        self.title_dimmed.set(!focused);
        let path = self.model.path.display().to_string();
        let title = if self.model.is_range() {
            let (lo, hi) = self.model.range();
            hv::title_range((hi - lo + 1) as u64, &path)
        } else {
            hv::title(&path)
        };
        // As the terminal UI's border title: the file, and the close cross. The view tabs, the column
        // selector and the Diff's controls are on the one bar over the view (`app/workspace/view_bar.rs`); the
        // working-tree comparison, Show in Log and Restore are the list's menu and the palette.
        h_flex()
            .debug_selector(|| "history-title".to_string())
            .relative()
            // The list with the keyboard: the accent bar over its title row and the tint behind it (the
            // list has no frame to light).
            .when(focused, |d| {
                d.bg(crate::util::focus_mark::tint(skin))
                    .child(crate::util::focus_mark::bar("history-title", skin))
            })
            .flex_none()
            .min_h(zpx(26.0))
            .px(zpx(8.0))
            .gap(zpx(8.0))
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .child(
                // The terminal UI's border title (`history_view/render.rs`): plain, in the border's
                // colour, the focused one's while the list has the keys.
                crate::weight::set(div(), "history-title-text", false)
                    .text_color(crate::weight::note_color(
                        "history-title-text",
                        if focused {
                            skin.border_focused
                        } else {
                            skin.border
                        },
                    ))
                    .truncate()
                    .min_w_0()
                    .child(title),
            )
            .child(div().flex_1())
            .child(
                crate::panels::editor::view::close_cross("history-close", skin)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewEvent::Close))),
            )
    }
}
