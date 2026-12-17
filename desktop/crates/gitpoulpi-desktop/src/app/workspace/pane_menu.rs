//! The menus of the right pane's file lists as a part of the window: opening them (a right click on a
//! commit's changed file, on a folder row of the commit's files or of the working-changes lists, on the
//! empty area under the commit's files) and carrying out their rows. The rows are `pane_menu::pane_items`
//! (the terminal UI's `pane_menu`); every row that has a twin in the working-changes file menu runs the same
//! op (`run_file_op`), the others run here through the same daemon requests the terminal UI submits.
//!
//! "Treat as binary / text" and "Convert" read git's own answer to "is this file binary" (`binary_hint`, one
//! `BinaryState` request to the daemon per file): until it arrives the row is a placeholder, and the open
//! menu swaps in those rows, and only those, when it does ([`Workspace::refresh_menu_hint`]).

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::tree_fold::TreeFold;
use gitpoulpi_core::domain::{BlobBody, DiffTarget, Oid, PatchSource, RuleScope, Treat};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::{
    binary_hint, Action, DiffContentSide, FileInsightKind, FileInsightOutcome, FileInsightPayload,
    FileInsightRequest,
};
use gpui_kit::{ClipboardItem, Context, Focusable as _, Pixels, Point, Window};

use super::file_views::FileTarget;
use super::Workspace;
use crate::commands::file_ops::{self, FileOp};
use crate::daemon::commit_ops::short;
use crate::pane_menu::{self, PaneKind, PaneList, PaneMenuInput, PaneOp, PaneTarget};
use crate::panels::diff::DiffSource;
use crate::panels::file_views::insight::Mode;
use crate::ref_target::{FileSide, RefTarget};

/// An "Open with" / "Edit in" asked for a version of a file the daemon still has to read: what to do with
/// the bytes when they arrive.
pub struct PendingCopy {
    request: FileInsightRequest,
    which: crate::open_with::Row,
    path: PathBuf,
    rev: String,
}

impl Workspace {
    // -- opening ---------------------------------------------------------------------------------------

    /// The rows of the menu `target` opens, with git's binary answer as it stands.
    fn pane_rows(&self, target: &PaneTarget, cx: &gpui_kit::App) -> Vec<crate::ref_menu::Item> {
        let root = self.backend.repo_root();
        let first = target.first();
        let on_disk = match target.kind {
            PaneKind::File => !first.is_empty() && root.join(first).exists(),
            PaneKind::Folder => target
                .folder
                .as_ref()
                .is_some_and(|f| root.join(f).is_dir()),
            PaneKind::Empty | PaneKind::Selection | PaneKind::Bulk => true,
        };
        // Only a single file reads the hint; `None` until git has answered.
        let binary = match target.kind {
            PaneKind::File => binary_hint::git_answer(&root, Path::new(first)),
            _ => Some(false),
        };
        pane_menu::pane_items(&PaneMenuInput {
            target,
            on_disk,
            binary,
            editor_name: file_ops::editor_name(&file_ops::External::current(cx)),
        })
    }

    fn show_pane_menu(
        &mut self,
        target: PaneTarget,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let items = self.pane_rows(&target, cx);
        if target.kind == PaneKind::File {
            // The row waits for git's answer about this file: ask once.
            let root = self.backend.repo_root();
            let path = PathBuf::from(target.first());
            self.backend
                .with_link(|l| binary_hint::ask_pending(l, &root, &path));
        }
        let title = pane_menu::caption(&target);
        self.show_menu(
            move |cx| crate::ref_menu::RefMenu::new(items, at, cx).with_title(title),
            RefTarget::Pane(target),
            None,
            window,
            cx,
        );
    }

    /// A right click (or the menu key) on a commit's changed file: its menu, the terminal UI's own list.
    /// `false` when the pane shows no single commit (a comparison keeps the viewing menu).
    pub(in crate::app) fn open_commit_file_menu(
        &mut self,
        path: String,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(commit) = self.right.read(cx).shown_target().0 else {
            return false;
        };
        let file_index = self.right.read(cx).commit_file_index(&path);
        self.show_pane_menu(
            PaneTarget {
                list: PaneList::Commit,
                kind: PaneKind::File,
                commit: Some(commit),
                paths: vec![path],
                folder: None,
                file_index,
            },
            at,
            window,
            cx,
        );
        true
    }

    /// The menu of a row (or the empty area) of the working tree's View all files list: the list's own rows
    /// (`PaneList::WipAll`); a changed file has the working-changes file menu instead (the Right pane asks
    /// for that one itself).
    pub fn open_wip_all_menu(
        &mut self,
        kind: PaneKind,
        paths: Vec<String>,
        folder: Option<String>,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_pane_menu(
            PaneTarget {
                list: PaneList::WipAll,
                kind,
                commit: None,
                paths,
                folder,
                file_index: None,
            },
            at,
            window,
            cx,
        );
    }

    /// The menu of a folder row of the commit's files or of a working-changes list.
    pub fn open_folder_menu(
        &mut self,
        path: String,
        list: PaneList,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (commit, paths) = match list {
            PaneList::Commit => (
                self.right.read(cx).shown_target().0,
                self.right.read(cx).commit_files_under(&path),
            ),
            PaneList::Unstaged => (
                None,
                self.right.read(cx).files_under(
                    gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged,
                    &path,
                ),
            ),
            PaneList::Staged => (
                None,
                self.right.read(cx).files_under(
                    gitpoulpi_app::palette::vocab::status_pane::StatusSection::Staged,
                    &path,
                ),
            ),
            PaneList::WipAll => (None, Vec::new()),
        };
        self.show_pane_menu(
            PaneTarget {
                list,
                kind: PaneKind::Folder,
                commit,
                paths,
                folder: Some(path),
                file_index: None,
            },
            at,
            window,
            cx,
        );
    }

    /// The menu of the empty area under the commit's files.
    pub fn open_files_empty_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(commit) = self.right.read(cx).shown_target().0 else {
            return;
        };
        self.show_pane_menu(
            PaneTarget {
                list: PaneList::Commit,
                kind: PaneKind::Empty,
                commit: Some(commit),
                paths: Vec::new(),
                folder: None,
                file_index: None,
            },
            at,
            window,
            cx,
        );
    }

    /// The menu of a working-changes box outside any row: the bulk buttons' twins, Create file, the
    /// repository folder, Expand all and Collapse all.
    pub fn open_status_empty_menu(
        &mut self,
        list: PaneList,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_pane_menu(
            PaneTarget {
                list,
                kind: PaneKind::Empty,
                commit: None,
                paths: Vec::new(),
                folder: None,
                file_index: None,
            },
            at,
            window,
            cx,
        );
    }

    /// A click on a box's `⋯` (its bulk button folded for want of room): the button's action as a menu.
    pub fn open_status_bulk_menu(
        &mut self,
        list: PaneList,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_pane_menu(
            PaneTarget {
                list,
                kind: PaneKind::Bulk,
                commit: None,
                paths: Vec::new(),
                folder: None,
                file_index: None,
            },
            at,
            window,
            cx,
        );
    }

    /// A right click on a row inside a multi-selection (two or more rows) of a working-changes list: the
    /// menu of the selection. `false` when the click is not on one (the row's own menu opens instead).
    pub fn open_selection_menu(
        &mut self,
        list: PaneList,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
        let section = match list {
            PaneList::Unstaged => StatusSection::Unstaged,
            PaneList::Staged => StatusSection::Staged,
            PaneList::Commit => return self.open_commit_selection_menu(at, window, cx),
            PaneList::WipAll => return false,
        };
        let paths: Vec<String> = self
            .right
            .read(cx)
            .selected_paths(section)
            .iter()
            .map(|p| p.to_string_lossy().into_owned())
            .collect();
        if paths.len() < 2 || !self.right.read(cx).selection_gathered() {
            return false;
        }
        self.show_pane_menu(
            PaneTarget {
                list,
                kind: PaneKind::Selection,
                commit: None,
                paths,
                folder: None,
                file_index: None,
            },
            at,
            window,
            cx,
        );
        true
    }

    /// The menu of two or more selected files of the commit's list.
    fn open_commit_selection_menu(
        &mut self,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(commit) = self.right.read(cx).shown_target().0 else {
            return false;
        };
        let paths = self.right.read(cx).commit_selected_paths();
        if paths.len() < 2 {
            return false;
        }
        self.show_pane_menu(
            PaneTarget {
                list: PaneList::Commit,
                kind: PaneKind::Selection,
                commit: Some(commit),
                paths,
                folder: None,
                file_index: None,
            },
            at,
            window,
            cx,
        );
        true
    }

    /// Runs a row of the multi-selection's or the empty area's menu. `true` when `op` was one of them.
    fn run_selection_op(
        &mut self,
        op: PaneOp,
        t: &PaneTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let root = self.backend.repo_root();
        let stage = t.list == PaneList::Unstaged;
        match op {
            PaneOp::StageAll => self.right.update(cx, |r, cx| r.stage_all(cx)),
            PaneOp::UnstageAll => self.right.update(cx, |r, cx| r.unstage_all(cx)),
            PaneOp::DiscardAll => self.right.update(cx, |r, cx| r.discard_all(window, cx)),
            PaneOp::Stage | PaneOp::Unstage if t.kind == PaneKind::Selection => {
                let paths = t.paths.iter().map(PathBuf::from).collect();
                self.right
                    .update(cx, |r, cx| r.stage_paths(paths, stage, cx));
            }
            PaneOp::Discard if t.kind == PaneKind::Selection => {
                let paths = t.paths.iter().map(PathBuf::from).collect();
                self.right
                    .update(cx, |r, cx| r.ask_discard(paths, window, cx));
            }
            PaneOp::IgnoreFiles | PaneOp::IgnoreExtensions => {
                let scope = if op == PaneOp::IgnoreFiles {
                    RuleScope::File
                } else {
                    RuleScope::Extension
                };
                self.pick_rule_file(
                    gitpoulpi_core::domain::RuleKind::Ignore,
                    t.paths.clone(),
                    scope,
                    None,
                    window,
                    cx,
                );
            }
            PaneOp::TreatBinary | PaneOp::TreatText => {
                let treat = if op == PaneOp::TreatBinary {
                    Treat::Binary
                } else {
                    Treat::Text
                };
                self.pick_rule_file(
                    gitpoulpi_core::domain::RuleKind::Attributes,
                    t.paths.clone(),
                    RuleScope::File,
                    Some(treat),
                    window,
                    cx,
                );
            }
            PaneOp::CopyPaths | PaneOp::CopyFullPaths => {
                let lines = crate::pane_menu::copied_paths(
                    (op == PaneOp::CopyFullPaths).then_some(root.as_path()),
                    &t.paths,
                );
                cx.write_to_clipboard(ClipboardItem::new_string(lines.join("\n")));
                self.say(msg::pane_menu::copied_paths(lines.len() as u64), cx);
            }
            PaneOp::Delete if t.kind == PaneKind::Selection => {
                self.ask_delete_files(t.paths.iter().map(PathBuf::from).collect(), window, cx)
            }
            _ => return false,
        }
        true
    }

    // -- git's binary answer ---------------------------------------------------------------------------

    /// The file the open menu's "Treat as ..." row is about, when it is one.
    fn menu_hint_file(&self) -> Option<PathBuf> {
        match self.ref_menu.as_ref().map(|m| &m.target) {
            Some(RefTarget::File(path, _)) => Some(PathBuf::from(path)),
            Some(RefTarget::Pane(t)) if t.kind == PaneKind::File => Some(PathBuf::from(t.first())),
            _ => None,
        }
    }

    /// Git's answer for `rel` landed: the open menu about that file swaps in the rows that answer decides
    /// (Treat as, Convert), cursor kept, so the placeholder row becomes the right one without reopening the
    /// menu. Every other row stays where it was drawn even when the state behind it moved on (LFS status
    /// landing meanwhile adds its row only to the next menu): a click already aimed at "Open with..." must
    /// not run the row that a late LFS row pushed under it.
    pub fn refresh_menu_hint(&mut self, rel: &Path, cx: &mut Context<Self>) {
        let root = self.backend.repo_root();
        if self.menu_hint_file().as_deref() != Some(rel) || !binary_hint::take_landed(&root, rel) {
            return;
        }
        let Some(open) = self.ref_menu.as_ref() else {
            return;
        };
        let items = match &open.target {
            RefTarget::Pane(t) => self.pane_rows(&t.clone(), cx),
            RefTarget::File(path, side) => self.file_rows_for(&path.clone(), *side, cx),
            _ => return,
        };
        let view = open.view.clone();
        view.update(cx, |m, cx| m.refresh_rows(items, pane_menu::binary_row, cx));
    }

    /// Hands the link's reads that are about "binary or text" or an "Open with" copy their answer.
    /// `Some(outcome)` when the outcome is none of those.
    pub(in crate::app) fn take_menu_reads(
        &mut self,
        outcome: FileInsightOutcome,
        cx: &mut Context<Self>,
    ) -> Option<FileInsightOutcome> {
        let root = self.backend.repo_root();
        if outcome.request.kind == FileInsightKind::BinaryState {
            match &outcome.result {
                Ok(FileInsightPayload::BinaryState(binary)) => {
                    binary_hint::record(&root, &outcome.request.path, *binary)
                }
                // No answer will come: the sniff stands in, so the row does not stay a placeholder.
                _ => binary_hint::record_failed(&root, &outcome.request.path),
            }
            self.refresh_menu_hint(&outcome.request.path, cx);
            return None;
        }
        if self
            .pending_copy
            .as_ref()
            .is_some_and(|p| p.request == outcome.request)
        {
            let pending = self.pending_copy.take()?;
            let name = pending
                .path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let bytes = match outcome.result {
                Ok(FileInsightPayload::ImageBytes(bytes)) => bytes,
                Ok(_) => return None,
                Err(e) => {
                    self.say(msg::open_with::read_failed(&name, e), cx);
                    return None;
                }
            };
            let data = match bytes.body {
                BlobBody::Bytes(b) => b,
                BlobBody::Lfs {
                    object: Some(b), ..
                } => b,
                BlobBody::Lfs { object: None, .. }
                    if bytes.size <= gitpoulpi_link::live_settings::image_view_max_bytes() =>
                {
                    self.say(msg::open_with::lfs_missing(&name), cx);
                    return None;
                }
                BlobBody::TooLarge | BlobBody::Lfs { object: None, .. } => {
                    self.say(
                        msg::open_with::too_large(
                            &name,
                            gitpoulpi_core::domain::human_size(bytes.size),
                        ),
                        cx,
                    );
                    return None;
                }
            };
            match crate::panels::file_views::image_edit::materialise(&data, &pending.rev, &name) {
                Ok(copy) => {
                    let note = msg::image_edit_in::copy_notice(&name, &pending.rev);
                    // The list opens once this update is over (it needs the window).
                    let which = pending.which;
                    cx.defer(move |cx| {
                        crate::app::actions::with_workspace(cx, move |ws, window, cx| {
                            ws.choose_app(which, copy, Some(note), window, cx)
                        });
                    });
                }
                Err(e) => self.say(msg::image_edit_in::copy_failed(e), cx),
            }
            return None;
        }
        Some(outcome)
    }

    // -- the apps for a file's type --------------------------------------------------------------------

    /// "Open with..." / "Edit image in...": the list of programs, then the one picked runs on the file. A
    /// commit's version is read from the daemon first and handed over as a read-only copy.
    pub(in crate::app) fn open_apps_of(
        &mut self,
        which: crate::open_with::Row,
        path: &str,
        commit: Option<Oid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.backend.repo_root();
        let name = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        match commit {
            None => {
                let file = file_ops::absolute(&root, path);
                if !file.exists() {
                    return self.say(msg::open_with::gone(&name), cx);
                }
                if crate::open_with::is_lfs_pointer(&file) {
                    return self.say(msg::open_with::lfs_missing(&name), cx);
                }
                self.choose_app(which, file, None, window, cx);
            }
            Some(commit) => {
                let request = FileInsightRequest {
                    path: PathBuf::from(path),
                    at: commit,
                    kind: FileInsightKind::ImageBytes(DiffContentSide::Commit),
                    worktree: false,
                    staged: false,
                };
                self.pending_copy = Some(PendingCopy {
                    request: request.clone(),
                    which,
                    path: PathBuf::from(path),
                    rev: short(commit),
                });
                self.backend.with_link(|l| l.request_file_insight(request));
                self.say(msg::open_with::reading(&name), cx);
            }
        }
    }

    /// The list of programs for `file`; the pick runs.
    pub(in crate::app) fn choose_app(
        &mut self,
        which: crate::open_with::Row,
        file: PathBuf,
        note: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let root = self.backend.repo_root();
        let name = file
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let (title, entries, labels, default) = match which {
            crate::open_with::Row::EditImage => {
                let common = crate::prefs::PrefsStore::get(cx).common();
                let entries = crate::panels::file_views::image_edit::editors_for(
                    common.ui.image_editors.clone(),
                    &name,
                );
                let default = gitpoulpi_config::image_editors::default_index(
                    &entries,
                    &common.ui.image_editor_default,
                );
                let labels = crate::panels::file_views::image_edit::edit_in_labels(
                    &entries,
                    &common.ui.image_editor_default,
                );
                (
                    msg::image_edit_in::BUTTON.get().to_string(),
                    entries,
                    labels,
                    default,
                )
            }
            crate::open_with::Row::OpenWith => {
                let Some(found) = crate::open_with::lookup(&name) else {
                    return self.choose_app_when_found(file, name, note, window, cx);
                };
                if found.apps.is_empty() {
                    return self.say(msg::open_with::no_app(&name), cx);
                }
                let labels = app_labels(&found);
                let entries = found.apps.iter().map(|a| a.entry()).collect();
                (msg::open_with::BUTTON.get().to_string(), entries, labels, 0)
            }
        };
        if entries.is_empty() {
            return self.say(msg::image_edit_in::NO_ENTRIES.get(), cx);
        }
        crate::panels::file_views::image_edit::choose_and_run(
            window,
            cx,
            title,
            file,
            labels,
            entries,
            root,
            note,
            default,
            |cx, said| {
                crate::app::actions::with_workspace(cx, move |ws, _, cx| ws.say(said, cx));
            },
        );
    }

    /// "Open with..." before the OS has said which apps open `name`'s type: the list opens at once with
    /// one "looking up apps..." row and fills itself in when the lookup lands (the terminal UI's popup). A
    /// pick runs the app of the rows shown when it was made: the waiting row runs nothing.
    fn choose_app_when_found(
        &mut self,
        file: PathBuf,
        name: String,
        note: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use std::cell::RefCell;
        use std::rc::Rc;
        let root = self.backend.repo_root();
        let shown: Rc<RefCell<Option<Arc<gitpoulpi_config::os_apps::Found>>>> = Rc::default();
        let picked = Rc::clone(&shown);
        let spec = crate::dialogs::Spec {
            title: msg::open_with::BUTTON.get().to_string(),
            lines: vec![file.to_string_lossy().into_owned()],
            choices: vec![crate::dialogs::Choice::new(format!(
                "  {}",
                msg::open_with::LOOKING_UP.get()
            ))],
            hint: String::new(),
            highlight_first: false,
            yes_no_keys: false,
        };
        crate::dialogs::open_list(
            window,
            cx,
            spec,
            0,
            move |ix, cx| {
                let Some(found) = picked.borrow().clone() else {
                    return;
                };
                let entries: Vec<_> = found.apps.iter().map(|a| a.entry()).collect();
                if ix >= entries.len() {
                    return;
                }
                let said =
                    match crate::panels::file_views::image_edit::run(&entries, ix, &file, &root) {
                        Ok(label) => note.unwrap_or_else(|| msg::open_in_run::opening(&label)),
                        Err(why) => why,
                    };
                crate::app::actions::with_workspace(cx, move |ws, _, cx| ws.say(said, cx));
            },
            || {},
        );
        let Some(dialog) = crate::dialogs::current(cx).map(|d| d.downgrade()) else {
            return;
        };
        let answer = crate::open_with::when_found(&name);
        cx.spawn(async move |_, cx| {
            let Ok(found) = answer.await else {
                return;
            };
            cx.update(|cx| {
                // Closed meanwhile: nothing to fill in.
                let Some(dialog) = dialog.upgrade() else {
                    return;
                };
                let (choices, highlighted) = if found.apps.is_empty() {
                    (
                        vec![format!("  {}", msg::open_with::NONE_FOUND.get())],
                        None,
                    )
                } else {
                    (app_labels(&found), Some(0))
                };
                *shown.borrow_mut() = Some(found);
                dialog.update(cx, |d, cx| {
                    d.set_choices(
                        choices
                            .into_iter()
                            .map(crate::dialogs::Choice::new)
                            .collect(),
                        highlighted,
                        cx,
                    )
                });
            });
        })
        .detach();
    }

    // -- running a row ---------------------------------------------------------------------------------

    pub(in crate::app) fn run_pane_op(
        &mut self,
        op: PaneOp,
        target: Option<RefTarget>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(RefTarget::Pane(t)) = target else {
            return self.say(msg::desktop::SELECT_FILE.get(), cx);
        };
        if self.run_selection_op(op, &t, window, cx) {
            return;
        }
        let root = self.backend.repo_root();
        let first = t.first().to_string();
        let side = match t.list {
            PaneList::Commit => FileSide::Commit,
            PaneList::Unstaged => FileSide::Unstaged,
            PaneList::Staged => FileSide::Staged,
            PaneList::WipAll => FileSide::Unstaged,
        };
        // The rows that have a twin in the working-changes file menu run its op.
        let file_op = |ws: &mut Self, op: FileOp, window: &mut Window, cx: &mut Context<Self>| {
            ws.run_file_op(op, Some(RefTarget::File(first.clone(), side)), window, cx)
        };
        match op {
            PaneOp::OpenDiff => match t.file_index {
                Some(_) => self
                    .right
                    .update(cx, |r, cx| r.open_commit_file_of(&first, cx)),
                None => self.say(msg::desktop::SELECT_FILE.get(), cx),
            },
            PaneOp::OpenFile => {
                // The commit's list reads the file at that commit; the working tree's View all files at the
                // commit the working tree is on.
                let at = t.commit.or_else(|| self.right.read(cx).head_oid());
                if let Some(at) = at {
                    let target = FileTarget {
                        path: PathBuf::from(&first),
                        at,
                        worktree: false,
                        staged: false,
                    };
                    self.open_file_view(target, Mode::File, window, cx);
                }
            }
            PaneOp::FileHistory => file_op(self, FileOp::History, window, cx),
            PaneOp::FileBlame => file_op(self, FileOp::Blame, window, cx),
            PaneOp::OpenInEditor => file_op(self, FileOp::OpenInEditor, window, cx),
            PaneOp::OpenInDefault => file_op(self, FileOp::OpenInDefault, window, cx),
            PaneOp::ShowInFolder => file_op(self, FileOp::ShowInFolder, window, cx),
            PaneOp::EditFile => file_op(self, FileOp::EditFile, window, cx),
            PaneOp::IgnoreFile => file_op(self, FileOp::IgnoreFile, window, cx),
            PaneOp::IgnoreExtension => file_op(self, FileOp::IgnoreExtension, window, cx),
            PaneOp::TreatFileBinary => file_op(self, FileOp::TreatFileBinary, window, cx),
            PaneOp::TreatFileText => file_op(self, FileOp::TreatFileText, window, cx),
            PaneOp::TreatExtensionBinary => file_op(self, FileOp::TreatExtensionBinary, window, cx),
            PaneOp::TreatExtensionText => file_op(self, FileOp::TreatExtensionText, window, cx),
            PaneOp::OpenWith => self.open_apps_of(
                crate::open_with::Row::OpenWith,
                &first,
                t.commit,
                window,
                cx,
            ),
            PaneOp::EditImage => self.open_apps_of(
                crate::open_with::Row::EditImage,
                &first,
                t.commit,
                window,
                cx,
            ),
            PaneOp::DiffWorkingTree => {
                if let Some(commit) = t.commit {
                    self.diff_against_working_tree(commit, first, window, cx);
                }
            }
            PaneOp::CopyPath | PaneOp::CopyFullPath => {
                let line = if t.kind == PaneKind::Folder {
                    t.folder.clone().unwrap_or_default()
                } else {
                    first.clone()
                };
                let line = crate::pane_menu::copied_paths(
                    (op == PaneOp::CopyFullPath).then_some(root.as_path()),
                    &[line],
                )
                .remove(0);
                cx.write_to_clipboard(ClipboardItem::new_string(line.clone()));
                self.say(msg::commit_files::copied_path(&line), cx);
            }
            PaneOp::Restore => {
                if let Some(commit) = t.commit {
                    self.ask_restore(commit, PathBuf::from(&first), window, cx);
                }
            }
            PaneOp::Delete => self.ask_delete_file(first, window, cx),
            PaneOp::CreatePatch => {
                let stem = |p: &str| {
                    Path::new(p)
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                };
                let what = match t.kind {
                    PaneKind::Folder => stem(t.folder.as_deref().unwrap_or("")),
                    _ => stem(&first),
                };
                let (source, name) = match t.commit {
                    Some(commit) => (
                        PatchSource::CommitPaths {
                            commit,
                            paths: t.paths.clone(),
                        },
                        format!("{}-{what}", short(commit)),
                    ),
                    None => (
                        PatchSource::WorkingTree {
                            paths: if t.kind == PaneKind::Folder {
                                t.folder.iter().cloned().collect()
                            } else {
                                t.paths.clone()
                            },
                        },
                        format!("wip-{what}"),
                    ),
                };
                self.start_patch(source, name, window, cx);
            }
            PaneOp::Convert(convert) => {
                if t.paths.is_empty() {
                    return self.say(msg::pane_menu::NOTHING_TO_CONVERT.get(), cx);
                }
                self.say(msg::pane_menu::converting(t.paths.len() as u64), cx);
                self.backend.submit(Action::ConvertFiles {
                    paths: t.paths.iter().map(|p| p.replace('\\', "/")).collect(),
                    op: convert,
                });
            }
            PaneOp::IgnoreFolder => {
                let folder = t.folder.clone().unwrap_or_default();
                self.pick_rule_file(
                    gitpoulpi_core::domain::RuleKind::Ignore,
                    vec![folder],
                    RuleScope::Folder,
                    None,
                    window,
                    cx,
                );
            }
            PaneOp::TreatFolderBinary | PaneOp::TreatFolderText => {
                let folder = t.folder.clone().unwrap_or_default();
                let treat = if op == PaneOp::TreatFolderBinary {
                    Treat::Binary
                } else {
                    Treat::Text
                };
                self.pick_rule_file(
                    gitpoulpi_core::domain::RuleKind::Attributes,
                    vec![folder],
                    RuleScope::Folder,
                    Some(treat),
                    window,
                    cx,
                );
            }
            PaneOp::Stage
            | PaneOp::Unstage
            | PaneOp::Discard
            | PaneOp::StashFolder
            | PaneOp::OpenFolder => self.run_folder_pane_op(op, &t, window, cx),
            PaneOp::CreateFile => {
                self.start_create_file(t.folder.clone().unwrap_or_default(), window, cx)
            }
            PaneOp::OpenRepoFolder => {
                let ext = file_ops::External::current(cx);
                match file_ops::open_folder(&ext, &root) {
                    Ok(_) => self.say(msg::status_list::opened_folder(root.display()), cx),
                    Err(why) => crate::commands::status::set_error(cx, why),
                }
            }
            PaneOp::Fold(fold) => self.fold_pane(fold, &t, cx),
            // Rows of the multi-selection's and the empty area's menus, handled by `run_selection_op`.
            PaneOp::StageAll
            | PaneOp::UnstageAll
            | PaneOp::DiscardAll
            | PaneOp::IgnoreFiles
            | PaneOp::IgnoreExtensions
            | PaneOp::TreatBinary
            | PaneOp::TreatText
            | PaneOp::CopyPaths
            | PaneOp::CopyFullPaths => {}
        }
    }

    /// Expand or collapse: every folder of the list, or the folder the menu opened on and what is below it.
    fn fold_pane(&mut self, fold: TreeFold, t: &PaneTarget, cx: &mut Context<Self>) {
        match t.list {
            PaneList::Commit => {
                let folder = t.folder.clone();
                self.right
                    .update(cx, |r, cx| r.commit_fold_at(fold, folder, cx));
            }
            PaneList::WipAll => {
                let folder = t.folder.clone();
                self.right
                    .update(cx, |r, cx| r.fold_all_rows(fold, folder, cx));
            }
            _ => self.right.update(cx, |r, cx| r.fold(fold, cx)),
        }
    }

    /// "{Diff} against working tree": the commit's version of the file against the file on disk.
    fn diff_against_working_tree(
        &mut self,
        commit: Oid,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let files = self
            .backend
            .target_diff(DiffTarget::CommitVsWorkingTree(commit));
        cx.spawn_in(window, async move |this, cx| {
            let files = files.await;
            let _ = this.update_in(cx, |this, window, cx| match files {
                Ok(files) => {
                    let Some(ix) = files.iter().position(|f| f.path.to_string_lossy() == path)
                    else {
                        return this.say(msg::desktop::SELECT_FILE.get(), cx);
                    };
                    let files = Arc::new(files);
                    // The comparison goes along: the whole-file layout reads the file on disk.
                    let target = Some(DiffTarget::CommitVsWorkingTree(commit));
                    this.diff.update(cx, |d, cx| {
                        d.show_at(files, ix, DiffSource::Commit, None, target, cx)
                    });
                    this.center = super::Center::Diff;
                    this.diff.read(cx).focus_handle(cx).focus(window, cx);
                    cx.notify();
                }
                Err(why) => this.say(why.to_string(), cx),
            });
        })
        .detach();
    }
}

/// The rows of the "Open with" list: every app the OS registers for the type, the default marked `\u{2022}`.
fn app_labels(found: &gitpoulpi_config::os_apps::Found) -> Vec<String> {
    found
        .apps
        .iter()
        .map(|a| {
            let mark = if a.default { "\u{2022} " } else { "  " };
            format!("{mark}{}", a.name)
        })
        .collect()
}
