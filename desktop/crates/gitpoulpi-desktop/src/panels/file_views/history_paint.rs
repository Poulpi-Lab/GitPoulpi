//! Painting the File History's list: a row per commit (summary, author, date, size of the change), the
//! message of an empty or failed list, and the header with its mode buttons.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::history::HistoryAction;
use gitpoulpi_core::domain::{short, FileHistoryEntry};
use gitpoulpi_i18n::msg::history_view as hv;
use gitpoulpi_link::history_model::ViewMode;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, MouseButton,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity,
};

use super::history::HistoryPanel;
use super::ViewEvent;
use crate::panels::editor::view::{back_button, bar_button};
use crate::theme::Skin;

/// Height of one commit in the list: the summary line and the author line.
pub(super) const ROW_H: f32 = 40.0;
pub(super) fn row_h() -> f32 {
    crate::zoom::scale(ROW_H)
}

/// One row of the list, as a snapshot the list closure owns.
pub(super) struct RowEnv {
    pub(super) entries: Arc<Vec<FileHistoryEntry>>,
    pub(super) cursor: usize,
    pub(super) range: (usize, usize),
    pub(super) more: bool,
    pub(super) loading: bool,
    pub(super) skin: Skin,
    pub(super) dates: gitpoulpi_app::dates::DateSettings,
    pub(super) avatars: Option<super::avatars::Avatars>,
    pub(super) me: WeakEntity<HistoryPanel>,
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
        let stats = match (e.added, e.removed) {
            (Some(a), Some(r)) => format!("+{a} -{r}"),
            _ => hv::BINARY.get().to_string(),
        };
        let rename = match &e.change {
            gitpoulpi_core::domain::FileChangeKind::Renamed { from } => {
                format!("  \u{2190} {}", from.display())
            }
            _ => String::new(),
        };
        v_flex()
            .id(("hrow", ix))
            .w_full()
            .h(px(row_h()))
            .px(zpx(8.0))
            .py(zpx(3.0))
            .justify_center()
            .border_l_2()
            .border_color(if ix == self.cursor {
                skin.accent
            } else {
                gpui_kit::transparent_black()
            })
            .when(selected, |d| d.bg(skin.selection))
            .cursor_pointer()
            .child(
                div()
                    .truncate()
                    .font_weight(if ix == self.cursor {
                        FontWeight::SEMIBOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .child(format!("{}{rename}", e.summary)),
            )
            .child(
                h_flex()
                    .gap(zpx(6.0))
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
                    }))
                    .child(
                        div()
                            .truncate()
                            .min_w_0()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(format!(
                                "{}  {}  {}  {}",
                                short(e.commit),
                                e.author_name,
                                self.dates.format_short(e.timestamp),
                                stats
                            )),
                    ),
            )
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
        .p(zpx(12.0))
        .text_color(skin.muted)
        .child(SharedString::from(text))
        .into_any_element()
}

impl HistoryPanel {
    pub(super) fn header(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let path = self.model.path.display().to_string();
        let title = if self.model.is_range() {
            let (lo, hi) = self.model.range();
            hv::title_range((hi - lo + 1) as u64, &path)
        } else {
            hv::title(&path)
        };
        let mode_button =
            |id: &'static str, label: &'static str, mode: ViewMode, cx: &mut Context<Self>| {
                bar_button(id, label, true, skin)
                    .when(self.model.mode == mode && !self.model.vs_worktree, |d| {
                        d.bg(skin.hover).text_color(skin.accent)
                    })
                    .on_click(cx.listener(move |this, _, _, cx| this.set_mode(mode, cx)))
            };
        let act =
            |id: &'static str, label: &'static str, a: HistoryAction, cx: &mut Context<Self>| {
                bar_button(id, label, true, skin)
                    .on_click(cx.listener(move |this, _, window, cx| this.run(a, window, cx)))
            };
        h_flex()
            .flex_none()
            .min_h(zpx(30.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.border)
            .child(
                back_button("history-close", skin)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ViewEvent::Close))),
            )
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .truncate()
                    .min_w_0()
                    .child(title),
            )
            .child(div().flex_1())
            .child(mode_button(
                "mode-diff",
                msg::desktop::FILE_VIEWS_MODE_DIFF.get(),
                ViewMode::Diff,
                cx,
            ))
            .child(mode_button(
                "mode-file",
                msg::desktop::FILE_VIEWS_MODE_FILE.get(),
                ViewMode::File,
                cx,
            ))
            .child(mode_button(
                "mode-blame",
                msg::diff_view::B_BLAME.get(),
                ViewMode::Blame,
                cx,
            ))
            .child(
                act(
                    "mode-worktree",
                    msg::compare::WORKING_TREE.get(),
                    HistoryAction::CompareWorkingTree,
                    cx,
                )
                .when(self.model.vs_worktree, |d| {
                    d.bg(skin.hover).text_color(skin.accent)
                }),
            )
            .child(act("show-in-log", "Log", HistoryAction::ShowInLog, cx))
            .child(
                act(
                    "restore",
                    msg::desktop::FILE_VIEWS_RESTORE.get(),
                    HistoryAction::Restore,
                    cx,
                )
                .text_color(skin.danger),
            )
    }
}
