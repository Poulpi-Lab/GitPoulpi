//! The right-hand panes of the Reflog and Lost work views: the commit header, its changed files (Path or
//! Tree) and the selected file's hunks, as the terminal UI's `safety_panel::panes` / `render_panes`. The
//! state here is the panes' focus, the file cursor and the cache of what was read per commit; the reads
//! run off the render thread (one log entry and one diff per commit) and are kept for the life of the
//! panel, so moving the selection costs nothing twice.

use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::{Duration, Instant};

use gitpoulpi_app::file_tree::{build_tree_rows_kept, FileListMode, TreeRow};
use gitpoulpi_core::domain::{
    short, CommitGraph, CommitNode, FileDiff, LineOrigin, LogOptions, Oid, OperationKind,
};
use gitpoulpi_i18n::msg::commit_detail as cd;
use gitpoulpi_i18n::msg::undo_safety as m;
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, uniform_list, Context, FontWeight, InteractiveElement as _, IntoElement,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _,
    UniformListScrollHandle,
};

use super::safety::SafetyView;
use super::safety_model::{age, Tab};
use crate::panels::right::status_glyph;
use crate::theme::Skin;
use crate::util::path_label::{path_label, PathLook};
use crate::zoom::zpx;

/// The two dividers of the panes (the terminal UI's `Divider`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Divider {
    /// Between the commit list and the right pane.
    Vertical,
    /// Between the file list and the diff.
    Horizontal,
}

/// Default shares of the row (list | right) and of the right pane's column (files | diff), per ten
/// thousand (`safety_panel::panes::DEFAULT_COLS` / `DEFAULT_ROWS`).
pub const DEFAULT_COLS: [u16; 2] = [5_000, 5_000];
pub const DEFAULT_ROWS: [u16; 2] = [3_500, 6_500];
/// Two presses on a divider this close in time reset it.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);
/// The gap the vertical divider takes between the panes, and the one of the horizontal one.
const GAP: f32 = 6.0;
/// The least a pane keeps: the terminal's `MIN_PANE_W` (14 cells) and `MIN_BOX_H` (4 rows), in pixels.
pub(super) fn min_col_px() -> f32 {
    min_col() as f32
}
/// [`probe`] for the row of panes.
pub(super) fn probe_cell(
    cell: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
) -> impl IntoElement {
    probe(cell)
}
fn min_col() -> u16 {
    crate::zoom::scale(gitpoulpi_app::pane_split::MIN_PANE_W as f32 * crate::settings::layout::CELL)
        as u16
}
fn min_box() -> u16 {
    crate::zoom::scale(4.0 * ROW_H) as u16
}

/// How many message lines the header shows under the commit id.
const HEADER_MESSAGE_LINES: usize = 3;
const ROW_H: f32 = 22.0;

/// The panes `Tab` walks through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pane {
    List,
    Files,
    Diff,
}

impl Pane {
    pub fn next(self) -> Self {
        match self {
            Pane::List => Pane::Files,
            Pane::Files => Pane::Diff,
            Pane::Diff => Pane::List,
        }
    }

    pub fn prev(self) -> Self {
        match self {
            Pane::List => Pane::Diff,
            Pane::Files => Pane::List,
            Pane::Diff => Pane::Files,
        }
    }
}

/// What was read about one commit.
#[derive(Clone)]
pub struct Loaded {
    pub node: Option<CommitNode>,
    /// Every changed file with its hunks, in the daemon's order.
    pub files: Vec<FileDiff>,
    pub error: Option<String>,
}

pub struct Panes {
    pub focus: Pane,
    pub mode: FileListMode,
    pub collapsed: HashSet<PathBuf>,
    /// The file cursor: a row of the files' rows.
    pub selected: usize,
    /// The commit whose files are listed.
    pub commit: Option<Oid>,
    /// The cursor is placed on the first file once the commit's files arrive.
    placed: bool,
    pub details: HashMap<Oid, Loaded>,
    pending: Option<Oid>,
    /// The diff's first line shown.
    pub diff_offset: usize,
    pub files_scroll: UniformListScrollHandle,
    pub diff_scroll: UniformListScrollHandle,
    /// The shares of the list and the right pane (`None`: the default), as `pane_split` weights.
    pub cols: Option<Vec<u16>>,
    /// The shares of the file list and the diff (`None`: the default).
    pub rows: Option<Vec<u16>>,
    /// The divider being dragged.
    pub drag: Option<Divider>,
    last_press: Option<(Instant, Divider)>,
    /// Where the row of panes and the column of boxes were drawn last (the drags measure against them).
    pub body: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    pub boxes: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
}

impl Default for Panes {
    fn default() -> Self {
        Self {
            focus: Pane::List,
            // Path, as the terminal UI's `Panes::default`.
            mode: FileListMode::Path,
            collapsed: HashSet::new(),
            selected: 0,
            commit: None,
            placed: false,
            details: HashMap::new(),
            pending: None,
            diff_offset: 0,
            files_scroll: UniformListScrollHandle::new(),
            diff_scroll: UniformListScrollHandle::new(),
            cols: None,
            rows: None,
            drag: None,
            last_press: None,
            body: Rc::default(),
            boxes: Rc::default(),
        }
    }
}

/// One line of the diff box.
struct DiffRow {
    text: String,
    origin: Option<LineOrigin>,
    header: bool,
}

/// Where its parent was drawn, noted into `cell` each frame (the drags measure against it).
fn probe(cell: Rc<Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>) -> impl IntoElement {
    gpui_kit::canvas(move |b, _, _| cell.set(Some(b)), |_, _, _, _| {})
        .absolute()
        .size_full()
}

impl SafetyView {
    /// The commit the panes show: the list's cursor.
    pub fn pane_commit(&self) -> Option<Oid> {
        match self.tab {
            Tab::Reflog => self.reflog.selected().map(|e| e.new),
            Tab::Lost => self.lost.selected().map(|c| c.oid),
            Tab::History => None,
        }
    }

    fn detail(&self) -> Option<&Loaded> {
        self.panes
            .commit
            .and_then(|oid| self.panes.details.get(&oid))
    }

    /// The paths of the shown commit's files.
    pub fn pane_paths(&self) -> Vec<PathBuf> {
        self.detail()
            .map(|d| d.files.iter().map(|f| f.path.clone()).collect())
            .unwrap_or_default()
    }

    /// The files' rows (Path or Tree).
    pub fn pane_rows(&self) -> Vec<TreeRow> {
        let paths = self.pane_paths();
        let folders_first = true;
        build_tree_rows_kept(
            &paths,
            self.panes.mode,
            &self.panes.collapsed,
            "",
            folders_first,
            None,
        )
    }

    /// The file under the cursor (`None` on a folder).
    pub fn pane_file(&self) -> Option<&FileDiff> {
        let rows = self.pane_rows();
        match rows.get(self.panes.selected)? {
            TreeRow::File { index, .. } => self.detail()?.files.get(*index),
            TreeRow::Folder { .. } => None,
        }
    }

    /// Every frame, before painting: follows the list's cursor, starts the reads of a commit not read yet
    /// and puts the file cursor on the first file of a new commit. Never waits.
    pub(super) fn prepare_panes(&mut self, cx: &mut Context<Self>) {
        if self.tab == Tab::History {
            return;
        }
        let want = self.pane_commit();
        if self.panes.commit != want {
            self.panes.commit = want;
            self.panes.collapsed.clear();
            self.panes.selected = 0;
            self.panes.diff_offset = 0;
            self.panes.placed = false;
        }
        let Some(oid) = want else {
            return;
        };
        if !self.panes.details.contains_key(&oid) {
            self.read_commit(oid, cx);
        } else {
            self.place_cursor();
        }
    }

    /// Once the commit's files are known: the cursor goes on the first file (not on a folder).
    fn place_cursor(&mut self) {
        let known = self
            .panes
            .commit
            .is_some_and(|o| self.panes.details.contains_key(&o));
        if known && !self.panes.placed {
            self.panes.placed = true;
            self.panes.selected = self
                .pane_rows()
                .iter()
                .position(|r| matches!(r, TreeRow::File { .. }))
                .unwrap_or(0);
        }
    }

    fn read_commit(&mut self, oid: Oid, cx: &mut Context<Self>) {
        if self.panes.pending == Some(oid) {
            return;
        }
        self.panes.pending = Some(oid);
        let node = self.backend.call::<CommitGraph>(
            OperationKind::Log,
            serde_json::json!({ "opts": LogOptions {
                limit: Some(1),
                start_ref: Some(oid.to_hex()),
                ..LogOptions::default()
            } }),
        );
        let files = self.backend.commit_diff(oid);
        self.loads_push(cx.spawn(async move |this, cx| {
            let node = node.await;
            let files = files.await;
            let _ = this.update(cx, |this, cx| {
                if this.panes.pending == Some(oid) {
                    this.panes.pending = None;
                }
                let (files, error) = match files {
                    Ok(f) => (f, None),
                    Err(e) => (Vec::new(), Some(e.to_string())),
                };
                this.panes.details.insert(
                    oid,
                    Loaded {
                        node: node.ok().and_then(|g| g.nodes.into_iter().next()),
                        files,
                        error,
                    },
                );
                cx.notify();
            });
        }));
    }

    // ---- keys and gestures ---------------------------------------------------------------------

    /// `v`: flips Path / Tree.
    pub fn toggle_mode(&mut self, cx: &mut Context<Self>) {
        let mode = self.panes.mode.toggled();
        self.set_mode(mode, cx);
    }

    pub fn set_mode(&mut self, mode: FileListMode, cx: &mut Context<Self>) {
        if self.panes.mode != mode {
            self.panes.mode = mode;
            self.panes.selected = 0;
            self.panes.placed = false;
            self.panes.diff_offset = 0;
            self.place_cursor();
        }
        cx.notify();
    }

    /// `Tab` / `Shift+Tab`: the next pane (the history view has only its list).
    pub fn cycle_focus(&mut self, forward: bool, cx: &mut Context<Self>) {
        if self.tab == Tab::History {
            return;
        }
        let f = self.panes.focus;
        self.panes.focus = if forward { f.next() } else { f.prev() };
        cx.notify();
    }

    pub fn focus_pane(&mut self, pane: Pane, cx: &mut Context<Self>) {
        self.panes.focus = pane;
        cx.notify();
    }

    /// Moves the file cursor; the diff starts at its top for the new file.
    pub fn move_file(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.pane_rows().len();
        if len == 0 {
            return;
        }
        let before = self.panes.selected;
        self.panes.selected = self
            .panes
            .selected
            .saturating_add_signed(delta)
            .min(len - 1);
        if self.panes.selected != before {
            self.panes.diff_offset = 0;
            self.panes
                .files_scroll
                .scroll_to_item(self.panes.selected, gpui_kit::ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Puts the file cursor on `row` (a click); a folder row folds.
    pub fn click_file_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.panes.focus = Pane::Files;
        let rows = self.pane_rows();
        if row >= rows.len() {
            return;
        }
        if self.panes.selected != row {
            self.panes.diff_offset = 0;
        }
        self.panes.selected = row;
        if matches!(rows[row], TreeRow::Folder { .. }) {
            self.toggle_folder(row);
        }
        cx.notify();
    }

    /// Folds or unfolds the folder row at `row`; `true` when it was one.
    pub fn toggle_folder(&mut self, row: usize) -> bool {
        let rows = self.pane_rows();
        let Some(TreeRow::Folder { path, .. }) = rows.get(row) else {
            return false;
        };
        if !self.panes.collapsed.remove(path) {
            self.panes.collapsed.insert(path.clone());
        }
        true
    }

    /// `Right` / `Left` on the file list: unfold / fold the folder row.
    pub fn fold_at_cursor(&mut self, open: bool, cx: &mut Context<Self>) {
        let row = self.panes.selected;
        let rows = self.pane_rows();
        if let Some(TreeRow::Folder { collapsed, .. }) = rows.get(row) {
            if *collapsed == open {
                self.toggle_folder(row);
            }
        }
        cx.notify();
    }

    /// `Enter` on the file list: a folder folds, a file sends the keyboard to its hunks.
    pub fn enter_file(&mut self, cx: &mut Context<Self>) {
        let row = self.panes.selected;
        if !self.toggle_folder(row) {
            self.panes.focus = Pane::Diff;
        }
        cx.notify();
    }

    /// Scrolls the diff by `delta` lines.
    pub fn scroll_diff(&mut self, delta: isize, cx: &mut Context<Self>) {
        let len = self.diff_rows().len();
        self.panes.diff_offset = self
            .panes
            .diff_offset
            .saturating_add_signed(delta)
            .min(len.saturating_sub(1));
        self.panes
            .diff_scroll
            .scroll_to_item(self.panes.diff_offset, gpui_kit::ScrollStrategy::Top);
        cx.notify();
    }

    fn diff_rows(&self) -> Vec<DiffRow> {
        let Some(file) = self.pane_file() else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        for h in &file.hunks {
            rows.push(DiffRow {
                text: format!(
                    "@@ -{},{} +{},{} @@",
                    h.old_start, h.old_lines, h.new_start, h.new_lines
                ),
                origin: None,
                header: true,
            });
            for l in &h.lines {
                let sign = match l.origin {
                    LineOrigin::Add => '+',
                    LineOrigin::Delete => '-',
                    LineOrigin::Context => ' ',
                };
                rows.push(DiffRow {
                    text: format!("{sign}{}", l.content.trim_end_matches('\n')),
                    origin: Some(l.origin.clone()),
                    header: false,
                });
            }
        }
        rows
    }

    // ---- painting ------------------------------------------------------------------------------

    fn pane_box(
        &self,
        id: &'static str,
        pane: Pane,
        title: SharedString,
        right: Option<gpui_kit::AnyElement>,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let focused = self.panes.focus == pane;
        v_flex()
            .debug_selector(move || id.to_string())
            .w_full()
            .min_h_0()
            .border_1()
            .border_color(if focused { skin.accent } else { skin.muted })
            .rounded(zpx(3.0))
            .on_mouse_down(
                gpui_kit::MouseButton::Left,
                cx.listener(move |this, _, _, cx| this.focus_pane(pane, cx)),
            )
            .child(
                h_flex()
                    .flex_none()
                    .h(zpx(22.0))
                    .px(zpx(8.0))
                    .items_center()
                    .text_sm()
                    .text_color(if focused { skin.text } else { skin.muted })
                    .when(focused, |d| d.font_weight(FontWeight::BOLD))
                    .child(title)
                    .child(div().flex_1())
                    .when_some(right, |d, r| d.child(r)),
            )
    }

    /// The commit's id line and its first message lines.
    fn commit_header(&self, skin: &Skin) -> gpui_kit::Div {
        let mut head = v_flex()
            .debug_selector(|| "safety-commit-header".to_string())
            .flex_none()
            .px(zpx(8.0))
            .text_sm();
        let Some(oid) = self.panes.commit else {
            return head;
        };
        let id = div()
            .text_color(skin.accent)
            .font_weight(FontWeight::BOLD)
            .child(short(oid));
        let Some(loaded) = self.detail() else {
            return head.child(
                h_flex()
                    .gap(zpx(8.0))
                    .child(id)
                    .child(div().text_color(skin.muted).child(m::DETAIL_LOADING.get())),
            );
        };
        let Some(node) = &loaded.node else {
            return head.child(id);
        };
        head = head.child(
            h_flex().gap(zpx(8.0)).child(id).child(
                div()
                    .text_color(skin.muted)
                    .child(m::detail_author(&node.author_name, age(node.timestamp))),
            ),
        );
        for line in node.message.lines().take(HEADER_MESSAGE_LINES) {
            head = head.child(
                div()
                    .truncate()
                    .text_color(skin.text)
                    .child(SharedString::from(line.to_string())),
            );
        }
        head
    }

    fn mode_toggle(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::AnyElement {
        h_flex()
            .gap(zpx(2.0))
            .children([FileListMode::Path, FileListMode::Tree].map(|mode| {
                let on = self.panes.mode == mode;
                let (label, id) = match mode {
                    FileListMode::Path => (cd::MODE_PATH.get(), "safety-mode-path"),
                    FileListMode::Tree => (cd::MODE_TREE.get(), "safety-mode-tree"),
                };
                div()
                    .id(id)
                    .debug_selector(move || id.to_string())
                    .px(zpx(6.0))
                    .text_xs()
                    .cursor_pointer()
                    .rounded(zpx(2.0))
                    .when(on, |d| {
                        d.bg(skin.accent)
                            .text_color(skin.on_button)
                            .font_weight(FontWeight::BOLD)
                    })
                    .when(!on, |d| {
                        d.text_color(skin.muted).hover(|d| d.bg(skin.hover))
                    })
                    .child(format!(" {label} "))
                    .on_click(cx.listener(move |this, _, _, cx| this.set_mode(mode, cx)))
            }))
            .into_any_element()
    }

    fn files_box(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::Div {
        let paths = self.pane_paths();
        let rows = self.pane_rows();
        let title = if paths.is_empty() {
            String::new()
        } else {
            m::detail_files(paths.len() as u64)
        };
        let boxed = self.pane_box(
            "safety-files",
            Pane::Files,
            title.into(),
            Some(self.mode_toggle(skin, cx)),
            skin,
            cx,
        );
        if rows.is_empty() {
            let words = if self.detail().is_none() {
                m::DETAIL_LOADING.get().to_string()
            } else {
                cd::NO_FILE_CHANGES_PAREN.get().to_string()
            };
            return boxed.child(
                div()
                    .debug_selector(|| "safety-files-empty".to_string())
                    .px(zpx(8.0))
                    .text_sm()
                    .text_color(skin.muted)
                    .child(words),
            );
        }
        let meta: Vec<(gitpoulpi_core::domain::FileStatus, Option<PathBuf>)> = self
            .detail()
            .map(|d| {
                d.files
                    .iter()
                    .map(|f| (f.status, f.renamed_from.clone()))
                    .collect()
            })
            .unwrap_or_default();
        let selected = self.panes.selected;
        let (text, muted, hover, selection) = (skin.text, skin.muted, skin.hover, skin.selection);
        let colors = [skin.local, skin.warning, skin.danger, skin.remote];
        let n = rows.len();
        let scroll = self.panes.files_scroll.clone();
        let me = cx.entity().downgrade();
        boxed.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list("safety-file-rows", n, move |range, _w, _cx| {
                        range
                            .map(|i| {
                                let row = rows[i].clone();
                                let me = me.clone();
                                let go = move |_: &gpui_kit::ClickEvent, _: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
                                    let _ = me.update(cx, |this, cx| this.click_file_row(i, cx));
                                };
                                let base = h_flex()
                                    .debug_selector(move || format!("safety-file-row-{i}"))
                                    .id(("safety-file-row", i))
                                    .w_full()
                                    .h(px(crate::zoom::scale(ROW_H)))
                                    .px(zpx(8.0))
                                    .gap(zpx(6.0))
                                    .items_center()
                                    .text_sm()
                                    .cursor_pointer()
                                    .when(selected == i, |d| d.bg(selection))
                                    .hover(|d| d.bg(hover));
                                match row {
                                    TreeRow::Folder {
                                        depth,
                                        label,
                                        collapsed,
                                        files,
                                        ..
                                    } => base
                                        .pl(px(crate::zoom::scale(8.0 + depth as f32 * 14.0)))
                                        .text_color(muted)
                                        .font_weight(FontWeight::BOLD)
                                        .child(if collapsed { "\u{25B8}" } else { "\u{25BE}" })
                                        .child(format!("{label}/"))
                                        .when(collapsed, |d| {
                                            d.child(
                                                div()
                                                    .font_weight(FontWeight::NORMAL)
                                                    .child(gitpoulpi_app::file_tree::folder_count_text(files)),
                                            )
                                        })
                                        .on_click(go),
                                    TreeRow::File {
                                        depth,
                                        label,
                                        index,
                                    } => {
                                        let (status, from) = match meta.get(index).cloned() {
                                            Some((s, f)) => (Some(s), Some(f)),
                                            None => (None, None),
                                        };
                                        let (glyph, class) = status_glyph(
                                            status.unwrap_or(gitpoulpi_core::domain::FileStatus::Modified),
                                        );
                                        let suffix = from
                                            .flatten()
                                            .map(|f| format!(" <- {}", f.display()))
                                            .unwrap_or_default();
                                        base.pl(px(crate::zoom::scale(8.0 + depth as f32 * 14.0)))
                                            .child(
                                                div()
                                                    .w(zpx(14.0))
                                                    .flex_none()
                                                    .font_weight(FontWeight::BOLD)
                                                    .text_color(colors[class as usize])
                                                    .child(glyph),
                                            )
                                            .child(path_label(PathLook::row(
                                                format!("safety-file-name-{i}").into(),
                                                label.clone(),
                                                suffix,
                                                label,
                                                text,
                                                muted,
                                            )))
                                            .on_click(go)
                                    }
                                }
                            })
                            .collect()
                    })
                    .size_full()
                    .track_scroll(&scroll),
                )
                .child(Scrollbar::vertical(&scroll)),
        )
    }

    fn diff_box(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::Div {
        let file = self.pane_file();
        let title = match file {
            Some(f) => m::pane_diff(f.path.display().to_string()),
            None => m::PANE_DIFF_PLAIN.get().to_string(),
        };
        let boxed = self.pane_box("safety-diff", Pane::Diff, title.into(), None, skin, cx);
        let say = |text: String, color| {
            div()
                .debug_selector(|| "safety-diff-note".to_string())
                .px(zpx(8.0))
                .text_sm()
                .text_color(color)
                .child(text)
        };
        let Some(loaded) = self.detail() else {
            return if self.panes.commit.is_some() {
                boxed.child(say(m::PANE_DIFF_LOADING.get().to_string(), skin.muted))
            } else {
                boxed.child(say(m::PANE_DIFF_NONE.get().to_string(), skin.muted))
            };
        };
        if let Some(why) = &loaded.error {
            return boxed.child(say(why.clone(), skin.danger));
        }
        if file.is_none() {
            return boxed.child(say(m::PANE_DIFF_NONE.get().to_string(), skin.muted));
        }
        let rows = self.diff_rows();
        let n = rows.len();
        let (text, muted, add, del) = (skin.text, skin.muted, skin.local, skin.danger);
        let scroll = self.panes.diff_scroll.clone();
        boxed.child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    uniform_list("safety-diff-rows", n, move |range, _w, _cx| {
                        range
                            .map(|i| {
                                let r = &rows[i];
                                let color = if r.header {
                                    muted
                                } else {
                                    match r.origin {
                                        Some(LineOrigin::Add) => add,
                                        Some(LineOrigin::Delete) => del,
                                        _ => text,
                                    }
                                };
                                div()
                                    .id(("safety-diff-row", i))
                                    .h(px(crate::zoom::scale(ROW_H - 4.0)))
                                    .px(zpx(8.0))
                                    .text_xs()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_color(color)
                                    .child(SharedString::from(r.text.clone()))
                            })
                            .collect()
                    })
                    .size_full()
                    .track_scroll(&scroll),
                )
                .child(Scrollbar::vertical(&scroll)),
        )
    }

    /// The right column: header, files, diff, the horizontal divider between the last two.
    pub(super) fn right_column(&self, skin: &Skin, cx: &mut Context<Self>) -> gpui_kit::Div {
        let rows = self.shares(Divider::Horizontal);
        let grow = |mut d: gpui_kit::Div, w: u16, min: u16| {
            d.style().flex_grow = Some(f32::from(w));
            d.style().flex_basis = Some(px(0.0).into());
            d.min_h(px(min as f32)).h(zpx(10.0))
        };
        v_flex()
            .debug_selector(|| "safety-right".to_string())
            .h_full()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .pl(zpx(4.0))
            .child(self.commit_header(skin))
            .child(
                v_flex()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(grow(self.files_box(skin, cx), rows[0], min_box()))
                    .child(self.divider(Divider::Horizontal, skin, cx))
                    .child(grow(self.diff_box(skin, cx), rows[1], min_box()))
                    .child(probe(self.panes.boxes.clone())),
            )
    }

    /// The shares of a pair of panes: the user's, else the default.
    pub(super) fn shares(&self, which: Divider) -> [u16; 2] {
        let (mine, default) = match which {
            Divider::Vertical => (&self.panes.cols, DEFAULT_COLS),
            Divider::Horizontal => (&self.panes.rows, DEFAULT_ROWS),
        };
        match mine.as_deref() {
            Some([a, b]) => [*a, *b],
            _ => default,
        }
    }

    /// The draggable rule between two panes: a press grabs it (the second press of a double click puts it
    /// back), a drag moves it, the pointer shows it can.
    pub(super) fn divider(
        &self,
        which: Divider,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        use gpui_kit::{CursorStyle, MouseButton};
        let (id, sel) = match which {
            Divider::Vertical => ("safety-divider-v", "safety-divider-v"),
            Divider::Horizontal => ("safety-divider-h", "safety-divider-h"),
        };
        let lit = self.panes.drag == Some(which);
        let (accent, border, hover) = (skin.accent, skin.border, skin.hover);
        let rule = div().bg(if lit { accent } else { border });
        let cell = div()
            .id(id)
            .debug_selector(move || sel.to_string())
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .hover(move |d| d.bg(hover))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.press_divider(which, cx);
                }),
            );
        match which {
            Divider::Vertical => cell
                .w(zpx(GAP))
                .h_full()
                .cursor(CursorStyle::ResizeLeftRight)
                .child(rule.w(zpx(1.0)).h_full()),
            Divider::Horizontal => cell
                .h(zpx(GAP))
                .w_full()
                .cursor(CursorStyle::ResizeUpDown)
                .child(rule.h(zpx(1.0)).w_full()),
        }
        .into_any_element()
    }

    /// A press on a divider: grabs it; the second press of a double click puts it back to its default.
    pub fn press_divider(&mut self, which: Divider, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let double = self
            .panes
            .last_press
            .is_some_and(|(t, d)| d == which && now.duration_since(t) < DOUBLE_CLICK);
        self.panes.last_press = (!double).then_some((now, which));
        if double {
            self.reset_divider(which);
            self.panes.drag = None;
        } else {
            self.panes.drag = Some(which);
        }
        cx.notify();
        double
    }

    pub fn reset_divider(&mut self, which: Divider) {
        match which {
            Divider::Vertical => self.panes.cols = None,
            Divider::Horizontal => self.panes.rows = None,
        }
    }

    /// `Alt+0`: both dividers back to their defaults.
    pub fn reset_dividers(&mut self, cx: &mut Context<Self>) {
        self.panes.cols = None;
        self.panes.rows = None;
        cx.notify();
    }

    /// The pointer is at `at` while a divider is held.
    pub fn drag_to(&mut self, at: gpui_kit::Point<gpui_kit::Pixels>, cx: &mut Context<Self>) {
        use gitpoulpi_app::pane_split as ps;
        let Some(which) = self.panes.drag else {
            return;
        };
        match which {
            Divider::Vertical => {
                let Some(body) = self.panes.body.get() else {
                    return;
                };
                let usable = (body.size.width.as_f32() - crate::zoom::scale(GAP)).max(0.0) as u16;
                let current = ps::widths_min(Some(&self.shares(which)), usable, 2, min_col());
                let left = (at.x - body.left()).as_f32() as i32;
                if let Some(next) = ps::move_divider_min(&current, 0, left, min_col()) {
                    self.panes.cols = Some(ps::weights_for(&next));
                }
            }
            Divider::Horizontal => {
                let Some(boxes) = self.panes.boxes.get() else {
                    return;
                };
                let usable = (boxes.size.height.as_f32() - crate::zoom::scale(GAP)).max(0.0) as u16;
                let current = ps::widths_min(Some(&self.shares(which)), usable, 2, min_box());
                let top = (at.y - boxes.top()).as_f32() as i32;
                if let Some(next) = ps::move_divider_min(&current, 0, top, min_box()) {
                    self.panes.rows = Some(ps::weights_for(&next));
                }
            }
        }
        cx.notify();
    }

    /// The pointer was released: a held divider is let go.
    pub fn release_divider(&mut self, cx: &mut Context<Self>) {
        if self.panes.drag.take().is_some() {
            cx.notify();
        }
    }

    /// `Alt+arrows`: moves a divider one step (the terminal's `nudge_divider`); `towards` is -1 (left, up)
    /// or 1 (right, down).
    pub fn nudge_divider(&mut self, which: Divider, towards: i32, cx: &mut Context<Self>) {
        use gitpoulpi_app::pane_split as ps;
        let (bounds, floor) = match which {
            Divider::Vertical => (self.panes.body.get(), min_col()),
            Divider::Horizontal => (self.panes.boxes.get(), min_box()),
        };
        let Some(bounds) = bounds else {
            return;
        };
        let length = match which {
            Divider::Vertical => bounds.size.width.as_f32(),
            Divider::Horizontal => bounds.size.height.as_f32(),
        };
        let usable = (length - crate::zoom::scale(GAP)).max(0.0) as u16;
        let current = ps::widths_min(Some(&self.shares(which)), usable, 2, floor);
        let mut step = ps::key_step(usable);
        if which == Divider::Horizontal {
            // At most three rows at a time.
            step = step.min(crate::zoom::scale(3.0 * ROW_H) as i32);
        }
        if let Some(next) =
            ps::move_divider_min(&current, 0, i32::from(current[0]) + towards * step, floor)
        {
            let weights = Some(ps::weights_for(&next));
            match which {
                Divider::Vertical => self.panes.cols = weights,
                Divider::Horizontal => self.panes.rows = weights,
            }
        }
        cx.notify();
    }
}
