//! Building blocks of the right pane: boxed sections, the file list and its controls.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex, Icon};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle,
};

use std::collections::HashSet;

use super::files::{status_glyph, FileRow};
use super::RightPanel;
use crate::commands::nav_badges::NavTarget;
use crate::strings;
use crate::theme::Skin;

/// Which list a row belongs to.
#[derive(Clone, Copy)]
pub(super) enum ListKind {
    /// Files of the selected commit.
    Commit,
}

pub(super) fn boxed(
    skin: &Skin,
    title: SharedString,
    right: Option<gpui_kit::AnyElement>,
) -> gpui_kit::Div {
    let head = h_flex()
        .flex_none()
        .h(zpx(26.0))
        .px(zpx(8.0))
        .items_center()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.text)
                .child(title),
        )
        .child(div().flex_1())
        .when_some(right, |d, r| d.child(r));
    v_flex()
        .w_full()
        .border_1()
        .border_color(skin.border)
        .rounded(zpx(3.0))
        .child(head)
}

fn segment(label: String, on: bool, skin: &Skin) -> gpui_kit::Div {
    div()
        .px(zpx(8.0))
        .h(zpx(20.0))
        .flex()
        .items_center()
        .text_xs()
        .rounded(zpx(2.0))
        .when(on, |d| d.bg(skin.accent).text_color(skin.on_button))
        .when(!on, |d| d.text_color(skin.text))
        .child(label)
}

impl RightPanel {
    pub(super) fn file_list(
        &self,
        rows: Vec<FileRow>,
        scroll: &UniformListScrollHandle,
        id: &'static str,
        kind: ListKind,
        cx: &mut Context<Self>,
        skin: &Skin,
    ) -> gpui_kit::Div {
        let (success, warning, danger, info, muted, text, selection, hover) = (
            skin.local,
            skin.warning,
            skin.danger,
            skin.remote,
            skin.muted,
            skin.text,
            skin.selection,
            skin.hover,
        );
        let selected = self.selected;
        let picked: HashSet<(String, bool)> = rows
            .iter()
            .filter(|r| self.commit_row_picked(&r.path, r.folder))
            .map(|r| (r.path.clone(), r.folder))
            .collect();
        let me = cx.entity().downgrade();
        let n = rows.len();
        let commit_list = matches!(kind, ListKind::Commit);
        let me_empty = me.clone();
        div()
            .relative()
            .flex_1()
            .min_h_0()
            .debug_selector(move || format!("{id}-area"))
            // The rows stop their own right clicks: what reaches here is the empty area under them.
            .on_mouse_down(gpui_kit::MouseButton::Right, move |ev, _, cx| {
                let at = ev.position;
                let _ = me_empty.update(cx, |this, cx| this.commit_empty_right_click(at, cx));
            })
            .child(
                uniform_list(id, n, move |range, _w, _cx| {
                    range
                        .map(|i| {
                            let r = rows[i].clone();
                            let (glyph, class) = status_glyph(r.status);
                            let color: Hsla = [success, warning, danger, info][class as usize];
                            let me = me.clone();
                            let me_menu = me.clone();
                            let is_selected = (selected == Some(r.ix) && !r.folder && commit_list)
                                || picked.contains(&(r.path.clone(), r.folder));
                            h_flex()
                                .debug_selector(move || format!("{id}-row-{i}"))
                                .id((id, i))
                                .w_full()
                                .h(zpx(24.0))
                                .px(zpx(8.0))
                                .pl(px(crate::zoom::scale(8.0 + r.depth as f32 * 14.0)))
                                .gap(zpx(6.0))
                                .items_center()
                                .when(is_selected, |d| d.bg(selection))
                                .hover(|d| d.bg(hover))
                                .child(if r.folder {
                                    Icon::new(AssetIcon::FolderOpen)
                                        .size(zpx(14.0))
                                        .text_color(warning)
                                        .into_any_element()
                                } else {
                                    div()
                                        .w(zpx(14.0))
                                        .flex_none()
                                        .text_color(color)
                                        .font_weight(FontWeight::BOLD)
                                        .child(if r.unchanged { "" } else { glyph })
                                        .into_any_element()
                                })
                                .child(if r.folder {
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        .text_color(muted)
                                        .child(r.label())
                                        .into_any_element()
                                } else {
                                    let (name, suffix) = r.parts();
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .h_full()
                                        .flex()
                                        .text_sm()
                                        .child(crate::util::path_label::path_label(
                                            crate::util::path_label::PathLook::row(
                                                format!("{id}-name-{i}").into(),
                                                name,
                                                suffix,
                                                r.path.clone(),
                                                text,
                                                muted,
                                            ),
                                        ))
                                        .into_any_element()
                                })
                                .when(!r.folder && commit_list && !r.unchanged, |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .text_xs()
                                            .text_color(success)
                                            .child(format!("+{}", r.adds)),
                                    )
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_xs()
                                            .text_color(danger)
                                            .child(format!("-{}", r.dels)),
                                    )
                                })
                                .when(r.folder, |d| d.text_color(muted))
                                .on_mouse_down(gpui_kit::MouseButton::Right, {
                                    let (me, path, folder) = (me_menu, r.path.clone(), r.folder);
                                    move |ev, _, cx| {
                                        cx.stop_propagation();
                                        let (path, at) = (path.clone(), ev.position);
                                        let _ = me.update(cx, |this, cx| {
                                            if folder {
                                                this.commit_folder_menu(path, at, cx)
                                            } else {
                                                this.file_row_menu(
                                                    path,
                                                    crate::ref_target::FileSide::Commit,
                                                    at,
                                                    cx,
                                                )
                                            }
                                        });
                                    }
                                })
                                .on_click(move |ev, _, cx| {
                                    // The second click of a double click is ignored: the first one already
                                    // acted, so a double click never flips back and forth.
                                    if ev.click_count() >= 2 {
                                        return;
                                    }
                                    let m = ev.modifiers();
                                    let _ = me.update(cx, |this, cx| match kind {
                                        ListKind::Commit => this.click_commit_row(i, m, cx),
                                    });
                                })
                                .into_any_element()
                        })
                        .collect()
                })
                .size_full()
                .track_scroll(scroll),
            )
            .child(Scrollbar::vertical(scroll))
    }

    /// Sort toggle, Path / Tree switch and "View all files".
    pub(super) fn controls(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        h_flex()
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(8.0))
            .gap(zpx(10.0))
            .items_center()
            .text_xs()
            .child(
                div()
                    .id("sort")
                    .debug_selector(|| "files-sort".to_string())
                    .relative()
                    .children(self.badge_of(NavTarget::CommitSort, skin, cx))
                    .text_color(skin.muted)
                    .child(strings::sort_label(self.sort_az))
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.sort_az = !this.sort_az;
                        this.rebuild_rows(cx);
                    })),
            )
            .child(
                h_flex()
                    .gap(zpx(2.0))
                    .child(
                        segment(
                            msg::commit_detail::MODE_PATH.get().to_string(),
                            !self.tree,
                            skin,
                        )
                        .id("m-path")
                        .debug_selector(|| "m-path".to_string())
                        .relative()
                        .children(self.badge_of(NavTarget::CommitPathTree, skin, cx))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tree = false;
                            this.rebuild_rows(cx);
                        })),
                    )
                    .child(
                        segment(
                            format!(
                                "{}{}",
                                msg::commit_detail::MODE_TREE.get(),
                                gitpoulpi_app::keymap::bracket(
                                    &gitpoulpi_app::keymap::current(),
                                    gitpoulpi_app::keymap::Action::LogToggleFileMode
                                )
                            ),
                            self.tree,
                            skin,
                        )
                        .id("m-tree")
                        .debug_selector(|| "m-tree".to_string())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.tree = true;
                            this.rebuild_rows(cx);
                        })),
                    ),
            )
            .child(div().flex_1())
            .child(
                h_flex()
                    .id("view-all")
                    .debug_selector(|| "view-all".to_string())
                    .relative()
                    .children(self.badge_of(NavTarget::CommitViewAll, skin, cx))
                    .gap(zpx(4.0))
                    .text_color(skin.text)
                    .child(if self.view_all { "[x]" } else { "[ ]" })
                    .child(format!(
                        "{}{}",
                        msg::commit_detail::VIEW_ALL_FILES
                            .get()
                            .trim_end_matches(char::is_whitespace),
                        gitpoulpi_app::keymap::bracket(
                            &gitpoulpi_app::keymap::current(),
                            gitpoulpi_app::keymap::Action::LogViewAllFiles
                        )
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_view_all(cx))),
            )
    }
}

impl RightPanel {
    /// The working-changes row, the terminal UI's `status_toolbar_row`: Path / Tree, then Collapse all (or
    /// Expand all) in Tree mode, View all files, and LFS only when the repository has LFS files. No sort.
    pub(super) fn wip_controls(&self, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        use gitpoulpi_app::keymap::{bracket, current, Action};
        let km = current();
        // A narrow pane wraps the row instead of pushing a control out of it (the terminal UI folds what does
        // not fit behind a `...`).
        h_flex()
            .debug_selector(|| "wip-controls".to_string())
            .flex_none()
            .flex_wrap()
            .min_h(zpx(28.0))
            .px(zpx(8.0))
            .gap_x(zpx(12.0))
            .gap_y(zpx(2.0))
            .items_center()
            .text_xs()
            .child(
                h_flex()
                    .gap(zpx(0.0))
                    .child(
                        segment(
                            msg::commit_detail::MODE_PATH.get().to_string(),
                            !self.status_tree,
                            skin,
                        )
                        .id("m-path")
                        .debug_selector(|| "m-path".to_string())
                        .on_click(cx.listener(|this, _, _, cx| this.set_tree(false, cx))),
                    )
                    .child(
                        segment(
                            format!(
                                "{}{}",
                                msg::commit_detail::MODE_TREE.get(),
                                bracket(&km, Action::StatusToggleFileMode)
                            ),
                            self.status_tree,
                            skin,
                        )
                        .id("m-tree")
                        .debug_selector(|| "m-tree".to_string())
                        .on_click(cx.listener(|this, _, _, cx| this.set_tree(true, cx))),
                    ),
            )
            .when(self.status_tree, |d| {
                d.child(
                    div()
                        .id("collapse-all")
                        .debug_selector(|| "collapse-all".to_string())
                        .text_color(skin.accent)
                        .cursor_pointer()
                        .hover(|d| d.bg(skin.hover))
                        .child(if self.collapsed.is_empty() {
                            msg::button_bar::COLLAPSE_ALL.get()
                        } else {
                            msg::button_bar::EXPAND_ALL.get()
                        })
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_fold_all(cx))),
                )
            })
            .child(
                h_flex()
                    .id("view-all")
                    .debug_selector(|| "view-all".to_string())
                    .gap(zpx(4.0))
                    .text_color(skin.muted)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .child(if self.view_all { "[x]" } else { "[ ]" })
                    .child(format!(
                        "{}{}",
                        msg::commit_detail::VIEW_ALL_FILES
                            .get()
                            .trim_end_matches(char::is_whitespace),
                        bracket(&km, Action::StatusViewAllFiles)
                    ))
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_view_all(cx))),
            )
            .when(self.lfs_has_files, |d| {
                d.child(
                    h_flex()
                        .id("lfs-only")
                        .debug_selector(|| "lfs-only".to_string())
                        .gap(zpx(4.0))
                        .text_color(skin.muted)
                        .cursor_pointer()
                        .hover(|d| d.bg(skin.hover))
                        .child(if self.lfs_only.is_some() {
                            "[x]"
                        } else {
                            "[ ]"
                        })
                        .child(format!(
                            "{}{}",
                            msg::commit_detail::LFS_ONLY
                                .get()
                                .trim_end_matches(char::is_whitespace),
                            bracket(&km, Action::StatusLfsOnly)
                        ))
                        .on_click(|_, window, cx| {
                            crate::commands::run(
                                crate::commands::Command::Action(Action::StatusLfsOnly),
                                window,
                                cx,
                            );
                        }),
                )
            })
    }
}
