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

/// A sub-pane whose title may carry the terminal UI's key hint: the title alone, then the hint behind an
/// info icon (`util::info_hint`, selector `hint_sel`).
pub(super) fn boxed(
    skin: &Skin,
    title: SharedString,
    hint: Option<(&'static str, String)>,
    right: Option<gpui_kit::AnyElement>,
) -> gpui_kit::Div {
    boxed_lead(skin, title, hint, right, 8.0, false)
}

/// The pane's first sub-pane (the commit's details, the comparison): its title row starts after the
/// collapse chevron's room and carries the selector the chevron is measured against.
pub(super) fn boxed_first(
    skin: &Skin,
    title: SharedString,
    right: Option<gpui_kit::AnyElement>,
) -> gpui_kit::Div {
    // The row starts at the divider, the line the chevron stands beside.
    let lead = super::DIVIDER_W + super::CHEVRON_ROOM;
    boxed_lead(skin, title, None, right, lead, true)
}

/// A sub-pane of the right pane: its title row and what the caller adds under it, across the pane's
/// whole width with no frame (one hairline between two sub-panes, drawn by the pane). `lead` px before
/// the title; `first`: the pane's first title row. The title row looks the same whether the sub-pane has
/// the keyboard or not: the caller marks its focus (`util::focus_mark`) last.
fn boxed_lead(
    skin: &Skin,
    title: SharedString,
    hint: Option<(&'static str, String)>,
    right: Option<gpui_kit::AnyElement>,
    lead: f32,
    first: bool,
) -> gpui_kit::Div {
    let head = h_flex()
        .when(first, |d| {
            d.debug_selector(|| super::FIRST_TITLE.to_string())
        })
        .relative()
        .flex_none()
        .h(zpx(super::TITLE_ROW_H))
        .pl(zpx(lead))
        .pr(zpx(8.0))
        .items_center()
        .gap(zpx(4.0))
        .child(
            div()
                .text_sm()
                // A box title is plain, as the terminal UI's block titles are.
                .text_color(skin.text)
                .child(title),
        )
        .when_some(hint, |d, (sel, hint)| {
            d.child(crate::util::info_hint::icon(sel, hint, skin.muted))
        })
        .child(div().flex_1())
        .when_some(right, |d, r| d.child(r));
    v_flex().w_full().child(head)
}

fn segment(label: String, on: bool, skin: &Skin) -> gpui_kit::Div {
    div()
        .px(zpx(8.0))
        .h(zpx(20.0))
        .flex()
        .items_center()
        .text_xs()
        .rounded(zpx(2.0))
        .cursor_pointer()
        .when(on, |d| {
            d.bg(skin.accent)
                .text_color(skin.on_button)
                .hover(|d| d.opacity(0.85))
        })
        .when(!on, |d| {
            d.text_color(skin.text).hover({
                let hover = skin.hover;
                move |d| d.bg(hover)
            })
        })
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
                                // The terminal UI's highlight: the selection's colour, in bold.
                                .when(is_selected, |d| {
                                    d.bg(selection).font_weight(FontWeight::BOLD)
                                })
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
                                        .child(if r.unchanged { "" } else { glyph })
                                        .into_any_element()
                                })
                                .child(if r.folder {
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_sm()
                                        // The terminal UI's folder rows: muted and bold (`file_rows.rs`).
                                        .font_weight(FontWeight::BOLD)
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

/// One control of the working-changes row.
struct WipCtl {
    id: &'static str,
    /// Its priority: 0 is the last to go behind the `...`.
    priority: u8,
    /// The label in the row, without and with the key hint.
    plain: String,
    hinted: String,
    /// A shorter label for a narrow pane (View all files' `All`, the terminal UI's `view_all_label`).
    short: Option<String>,
    /// The row of the `...` menu.
    menu: String,
}

impl RightPanel {
    /// The controls the working-changes row offers, in order (Path, Tree, Collapse or Expand all in Tree
    /// mode, View all files, LFS only when the repository has LFS files), as the terminal UI's
    /// `status_toolbar_row` lists them.
    fn wip_controls_list(&self) -> Vec<WipCtl> {
        use gitpoulpi_app::keymap::{bracket, current, hint, paren, Action};
        let km = current();
        let toggles = msg::button_bar::TOGGLES.get();
        let mut out = vec![
            WipCtl {
                id: "wip-path",
                priority: 0,
                plain: msg::commit_detail::MODE_PATH.get().to_string(),
                hinted: msg::commit_detail::MODE_PATH.get().to_string(),
                short: None,
                menu: msg::button_bar::path_view(hint(&km, Action::StatusToggleFileMode, toggles)),
            },
            WipCtl {
                id: "wip-tree",
                priority: 1,
                plain: msg::commit_detail::MODE_TREE.get().to_string(),
                hinted: format!(
                    "{}{}",
                    msg::commit_detail::MODE_TREE.get(),
                    bracket(&km, Action::StatusToggleFileMode)
                ),
                short: None,
                menu: msg::button_bar::tree_view(hint(&km, Action::StatusToggleFileMode, toggles)),
            },
        ];
        if self.status_tree {
            let label = if self.collapsed.is_empty() {
                msg::button_bar::COLLAPSE_ALL.get()
            } else {
                msg::button_bar::EXPAND_ALL.get()
            };
            out.push(WipCtl {
                id: "wip-fold",
                priority: 2,
                plain: label.to_string(),
                hinted: label.to_string(),
                short: None,
                menu: label.to_string(),
            });
        }
        let check = |on: bool| if on { "[x]" } else { "[ ]" };
        let view_all = msg::commit_detail::VIEW_ALL_FILES
            .get()
            .trim_end_matches(char::is_whitespace);
        out.push(WipCtl {
            id: "wip-view-all",
            priority: 3,
            plain: format!("{} {view_all}", check(self.view_all)),
            hinted: format!(
                "{} {view_all}{}",
                check(self.view_all),
                bracket(&km, Action::StatusViewAllFiles)
            ),
            short: Some(format!(
                "{} {}",
                check(self.view_all),
                msg::commit_detail::VIEW_ALL_FILES_SHORT
                    .get()
                    .trim_end_matches(char::is_whitespace)
            )),
            menu: msg::button_bar::view_all_files(paren(&km, Action::StatusViewAllFiles)),
        });
        if self.lfs_has_files {
            let lfs = msg::commit_detail::LFS_ONLY
                .get()
                .trim_end_matches(char::is_whitespace);
            out.push(WipCtl {
                id: "wip-lfs-only",
                priority: 4,
                plain: format!("{} {lfs}", check(self.lfs_only.is_some())),
                hinted: format!(
                    "{} {lfs}{}",
                    check(self.lfs_only.is_some()),
                    bracket(&km, Action::StatusLfsOnly)
                ),
                short: None,
                menu: msg::button_bar::lfs_only(paren(&km, Action::StatusLfsOnly)),
            });
        }
        out
    }

    /// A control of the row was picked from the `...` menu: what its own click does.
    pub fn wip_bar_click(&mut self, id: &str, cx: &mut Context<Self>) {
        match id {
            "wip-path" => self.set_tree(false, cx),
            "wip-tree" => self.set_tree(true, cx),
            "wip-fold" => self.toggle_fold_all(cx),
            "wip-view-all" => self.toggle_view_all(cx),
            _ => {}
        }
    }

    /// The working-changes row, the terminal UI's `status_toolbar_row`: Path / Tree, then Collapse all (or
    /// Expand all) in Tree mode, View all files, and LFS only when the repository has LFS files. No sort.
    /// A narrow pane folds what does not fit behind a `...` (least important first), as the terminal UI
    /// does; the key hints are shown only while everything still fits with them, and View all files says
    /// its short `All` before it folds (the terminal UI's `view_all_label`).
    pub(super) fn wip_controls(
        &self,
        window: &gpui_kit::Window,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let defs = self.wip_controls_list();
        // The room the row was painted in, measured in the pane's text.
        let size = zpx(12.0);
        let font = window.text_style().font();
        let measure = |text: &str| -> f32 {
            let run = gpui_kit::TextRun {
                len: text.len(),
                font: font.clone(),
                color: gpui_kit::Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text.to_string().into(), size, &[run], None)
                .width
                .as_f32()
        };
        let pad = 2.0 * zpx(8.0).as_f32();
        let gap = zpx(12.0).as_f32();
        let more_w = measure("\u{22EF}") + pad;
        let room = self.wip_room.get() - 2.0 * zpx(8.0).as_f32();
        // How the labels are written: 0 with the key hints, 1 plain, 2 plain with the short labels.
        let text_of = |d: &WipCtl, form: u8| -> String {
            match form {
                0 => d.hinted.clone(),
                1 => d.plain.clone(),
                _ => d.short.clone().unwrap_or_else(|| d.plain.clone()),
            }
        };
        let fit_for = |form: u8| {
            let widths: Vec<(f32, u8)> = defs
                .iter()
                .map(|d| {
                    let text = text_of(d, form);
                    let extra = if d.id == "wip-path" || d.id == "wip-tree" {
                        pad
                    } else {
                        0.0
                    };
                    (measure(&text) + extra, d.priority)
                })
                .collect();
            if self.wip_room.get() > 0.0 {
                crate::util::bar_fit::fit_bar(&widths, room, gap, more_w)
            } else {
                crate::util::bar_fit::Fit::all(widths.len())
            }
        };
        // The longest form whose controls all fit; else the short one, what does not fit behind the `...`.
        let (form, fit) = (0..2)
            .map(|form| (form, fit_for(form)))
            .find(|(_, fit)| fit.kept.iter().all(|k| *k))
            .unwrap_or_else(|| (2, fit_for(2)));
        let mut hidden: Vec<(&'static str, String)> = Vec::new();
        let mut shown: Vec<gpui_kit::AnyElement> = Vec::new();
        for (d, keep) in defs.iter().zip(&fit.kept) {
            if !*keep {
                hidden.push((d.id, d.menu.clone()));
                continue;
            }
            let label = text_of(d, form);
            let id = d.id;
            let me = cx.entity().downgrade();
            let el = match id {
                "wip-path" | "wip-tree" => {
                    let tree = id == "wip-tree";
                    segment(label, self.status_tree == tree, skin)
                        .id(if tree { "m-tree" } else { "m-path" })
                        .debug_selector(move || if tree { "m-tree" } else { "m-path" }.to_string())
                        .on_click(cx.listener(move |this, _, _, cx| this.set_tree(tree, cx)))
                        .into_any_element()
                }
                "wip-fold" => div()
                    .id("collapse-all")
                    .debug_selector(|| "collapse-all".to_string())
                    .text_color(skin.accent)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .child(label)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_fold_all(cx)))
                    .into_any_element(),
                "wip-view-all" => h_flex()
                    .id("view-all")
                    .debug_selector(|| "view-all".to_string())
                    .text_color(skin.muted)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .child(label)
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_view_all(cx)))
                    .into_any_element(),
                _ => h_flex()
                    .id("lfs-only")
                    .debug_selector(|| "lfs-only".to_string())
                    .text_color(skin.muted)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .child(label)
                    .on_click(move |_, window, cx| {
                        let _ = &me;
                        crate::commands::run(
                            crate::commands::Command::Action(
                                gitpoulpi_app::keymap::Action::StatusLfsOnly,
                            ),
                            window,
                            cx,
                        );
                    })
                    .into_any_element(),
            };
            shown.push(el);
        }
        let more = (!hidden.is_empty()).then(|| {
            let me = cx.entity().downgrade();
            div()
                .id("wip-more")
                .debug_selector(|| "wip-more".to_string())
                .px(zpx(8.0))
                .text_color(skin.accent)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child("\u{22EF}")
                .tooltip(|window, cx| {
                    crate::util::tip::guard(
                        gpui_kit::component::tooltip::Tooltip::new(
                            msg::button_bar::MORE.get().to_string(),
                        )
                        .build(window, cx),
                        window,
                        cx,
                    )
                })
                .on_click(move |ev, _, cx| {
                    let at = ev.position();
                    let rows = hidden.clone();
                    let _ = me.update(cx, |_, cx| {
                        cx.emit(super::RightEvent::BarOverflow { rows, at })
                    });
                })
        });
        let measured = self.wip_room.clone();
        let me = cx.entity().downgrade();
        let probe = gpui_kit::canvas(
            move |b, _, cx| {
                let w = b.size.width.as_f32();
                if (measured.get() - w).abs() > 0.5 {
                    measured.set(w);
                    let me = me.clone();
                    cx.defer(move |cx| {
                        let _ = me.update(cx, |_, cx| cx.notify());
                    });
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .size_full();
        h_flex()
            .debug_selector(|| "wip-controls".to_string())
            .relative()
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(8.0))
            .gap_x(zpx(12.0))
            .items_center()
            .overflow_hidden()
            .text_xs()
            .child(probe)
            .children(shown)
            .children(more)
    }
}
