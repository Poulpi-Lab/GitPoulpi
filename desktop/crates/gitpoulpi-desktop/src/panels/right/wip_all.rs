//! The working changes' "View all files" (`a`, the checkbox under the header): the whole working tree
//! replaces the two lists, the changed files marked. It is HEAD's tree plus what the working changes touch;
//! a click folds a folder, opens a changed file's diff (the unstaged change first, as the marker is) or an
//! unchanged file's content.

use std::path::PathBuf;

use gitpoulpi_app::file_tree::{build_tree_rows_kept, FileListMode, TreeRow};
use gitpoulpi_core::domain::{FileStatus, Oid, OperationKind};
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, Context, FontWeight, InteractiveElement as _, IntoElement as _,
    ParentElement as _, StatefulInteractiveElement as _, Styled as _,
};

use super::files::status_glyph;
use super::{Mode, RightPanel};
use crate::theme::Skin;
use crate::zoom::zpx;

/// What a row of the list stands for.
#[derive(Clone)]
struct AllRow {
    folder: bool,
    depth: usize,
    label: String,
    path: String,
    collapsed: bool,
    hidden: usize,
    /// The marker of a changed file: the unstaged change first (it is what is on disk), else the staged one.
    status: Option<FileStatus>,
}

impl RightPanel {
    /// The commit the working tree is on (what the whole-tree list is read at).
    pub fn set_head(&mut self, head: Option<Oid>, cx: &mut Context<Self>) {
        if self.head == head {
            return;
        }
        self.head = head;
        if self.view_all && matches!(self.mode, Mode::Wip) {
            self.load_head_tree(cx);
        }
    }

    /// Reads HEAD's tree off the render thread, once per HEAD.
    pub(super) fn load_head_tree(&mut self, cx: &mut Context<Self>) {
        let Some(head) = self.head else {
            self.head_tree = None;
            return;
        };
        if self.head_tree.as_ref().is_some_and(|(at, _)| *at == head) {
            return;
        }
        let fut = self
            .backend
            .call_typed::<Vec<PathBuf>>(OperationKind::ListTree, serde_json::json!({ "at": head }));
        cx.spawn(async move |this, cx| {
            let tree = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.head != Some(head) {
                    return;
                }
                match tree {
                    Ok(paths) => this.head_tree = Some((head, paths)),
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), cx),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Every path of the working tree: HEAD's tree and what the working changes touch, once each.
    fn all_paths(&self) -> Vec<PathBuf> {
        let mut all: Vec<PathBuf> = self
            .head_tree
            .as_ref()
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        all.extend(self.status.files.iter().map(|f| f.path.clone()));
        all.sort();
        all.dedup();
        all
    }

    fn all_rows(&self) -> Vec<AllRow> {
        let paths = self.all_paths();
        let folded: std::collections::HashSet<PathBuf> =
            self.collapsed.iter().map(PathBuf::from).collect();
        let mode = if self.status_tree {
            FileListMode::Tree
        } else {
            FileListMode::Path
        };
        let slash = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
        build_tree_rows_kept(&paths, mode, &folded, "", self.folders_first, None)
            .into_iter()
            .map(|row| match row {
                TreeRow::Folder {
                    depth,
                    path,
                    label,
                    collapsed,
                    files,
                } => AllRow {
                    folder: true,
                    depth,
                    label,
                    path: slash(&path),
                    collapsed,
                    hidden: files,
                    status: None,
                },
                TreeRow::File {
                    depth,
                    label,
                    index,
                } => {
                    let path = &paths[index];
                    let status = self
                        .status
                        .files
                        .iter()
                        .find(|f| f.path == *path)
                        .and_then(|e| e.worktree.or(e.index));
                    AllRow {
                        folder: false,
                        depth,
                        label,
                        path: slash(path),
                        collapsed: false,
                        hidden: 0,
                        status,
                    }
                }
            })
            .collect()
    }

    /// The row paths of the whole-tree list in order (folders included).
    pub fn all_list_paths(&self) -> Vec<String> {
        self.all_rows().into_iter().map(|r| r.path).collect()
    }

    /// A click on row `ix` of the whole-tree list: a folder folds, a changed file opens its diff, any other
    /// file its content.
    pub fn click_all_row(&mut self, ix: usize, cx: &mut Context<Self>) {
        let Some(row) = self.all_rows().get(ix).cloned() else {
            return;
        };
        self.all_cursor = Some(ix);
        if row.folder {
            if !self.collapsed.remove(&row.path) {
                self.collapsed.insert(row.path);
            }
        } else if let Some(entry) = self
            .status
            .files
            .iter()
            .find(|f| f.path.to_string_lossy().replace('\\', "/") == row.path)
        {
            let staged = entry.worktree.is_none() && entry.index.is_some();
            self.open_working(row.path, staged, false, cx);
        } else if let Some(at) = self.head {
            cx.emit(super::RightEvent::ViewFile {
                path: row.path.into(),
                at,
            });
        }
        cx.notify();
    }

    /// The bordered whole-tree list that replaces the two boxes.
    pub(super) fn wip_all_box(
        &self,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let rows = self.all_rows();
        let title = if self.head_tree.is_none() && self.head.is_some() {
            msg::file_panel::ALL_FILES_LOADING.get().trim().to_string()
        } else {
            msg::file_panel::all_files_title(rows.len() as u64, self.status.files.len() as u64)
                .trim()
                .to_string()
        };
        let (local, remote, warning, danger, muted, text, selection, hover) = (
            skin.local,
            skin.remote,
            skin.warning,
            skin.danger,
            skin.muted,
            skin.text,
            skin.selection,
            skin.hover,
        );
        let me = cx.entity().downgrade();
        let cursor = self.all_cursor;
        let n = rows.len();
        let list = uniform_list("wip-all", n, move |range, _w, _cx| {
            range
                .map(|i| {
                    let r = rows[i].clone();
                    let me = me.clone();
                    let (glyph, class) = r.status.map_or(("", 1), status_glyph);
                    let color = [local, warning, danger, remote][class as usize];
                    h_flex()
                        .debug_selector(move || format!("wip-all-row-{i}"))
                        .id(("wip-all", i))
                        .w_full()
                        .h(px(crate::zoom::scale(24.0)))
                        .px(zpx(8.0))
                        .pl(px(crate::zoom::scale(8.0 + r.depth as f32 * 14.0)))
                        .gap(zpx(6.0))
                        .items_center()
                        .cursor_pointer()
                        .when(cursor == Some(i), |d| d.bg(selection))
                        .hover(|d| d.bg(hover))
                        .child(if r.folder {
                            div().flex_none().text_color(muted).child(if r.collapsed {
                                "\u{25B8}"
                            } else {
                                "\u{25BE}"
                            })
                        } else {
                            div()
                                .w(zpx(14.0))
                                .flex_none()
                                .text_color(color)
                                .child(glyph)
                        })
                        .child(if r.folder {
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .font_weight(FontWeight::BOLD)
                                .text_color(muted)
                                .child(format!("{}/", r.label))
                                .into_any_element()
                        } else {
                            div()
                                .flex_1()
                                .min_w_0()
                                .h_full()
                                .flex()
                                .text_sm()
                                .child(crate::util::path_label::path_label(
                                    crate::util::path_label::PathLook::row(
                                        format!("wip-all-name-{i}").into(),
                                        r.label.clone(),
                                        String::new(),
                                        r.path.clone(),
                                        if r.status.is_some() { text } else { muted },
                                        muted,
                                    ),
                                ))
                                .into_any_element()
                        })
                        .when(r.folder && r.hidden > 0, |d| {
                            d.child(
                                div()
                                    .flex_none()
                                    .text_sm()
                                    .text_color(muted)
                                    .child(format!("({})", r.hidden)),
                            )
                        })
                        .on_click(move |_, _, cx| {
                            let _ = me.update(cx, |this, cx| this.click_all_row(i, cx));
                        })
                        .into_any_element()
                })
                .collect()
        })
        .size_full()
        .track_scroll(&self.scroll_all);
        v_flex()
            .id("wip-all-box")
            .debug_selector(|| "wip-all-box".to_string())
            .flex_1()
            .min_h_0()
            .w_full()
            .border_1()
            .border_color(if self.files_focused {
                skin.accent
            } else {
                skin.border
            })
            .rounded(zpx(3.0))
            .child(
                div()
                    .flex_none()
                    .h(zpx(26.0))
                    .px(zpx(8.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .text_color(if self.files_focused {
                        skin.accent
                    } else {
                        skin.muted
                    })
                    .child(title),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(list)
                    .child(Scrollbar::vertical(&self.scroll_all)),
            )
    }
}
