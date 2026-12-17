//! The window's side of the file views (`panels::file_views`): opening the File History, the File View,
//! Blame and the image view on a file, finding the file a command means, routing the link's answers to
//! the open view, and what a view asks of the window (select a commit in the Log, open a commit's diff of
//! a file, restore a version, edit). The commands are `commands/view_ops.rs`.

use gitpoulpi_link::history_model::ViewMode;
use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_app::image_view::info::has_image_extension;
use gitpoulpi_core::domain::{FileDiff, FileStatus, Oid};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::{
    Action, CommitFilesOutcome, DiffContentSide, FileInsightOutcome, WorkingDiffOutcome,
};
use gpui_kit::{AppContext as _, Context, Focusable as _, Window};

use super::views::View;
use super::{Center, Workspace};
use crate::app::actions::with_workspace;
use crate::commands::view_ops::{InsightOp, OpenKind, ViewOp};
use crate::dialogs;
use crate::panels::diff::DiffSource;
use crate::panels::file_views::history::HistoryPanel;
use crate::panels::file_views::image::{ImagePanel, ImageSpec};
use crate::panels::file_views::insight::{InsightPanel, Mode, Target};
use crate::panels::file_views::{FileViewFacts, ViewEvent};
use crate::ref_target::FileSide;

const UNBORN: Oid = Oid([0; 20]);

/// The file a command means and which revision of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileTarget {
    pub path: PathBuf,
    /// The revision (HEAD for the working changes; the zero oid while HEAD is unborn).
    pub at: Oid,
    pub worktree: bool,
    pub staged: bool,
}

impl FileTarget {
    fn insight(&self) -> Target {
        Target {
            path: self.path.clone(),
            at: self.at,
            worktree: self.worktree,
            staged: self.staged,
        }
    }
}

impl Workspace {
    // -- which file ------------------------------------------------------------------------------------

    /// HEAD's commit, else the zero oid (an unborn branch): the revision the working changes are read at.
    fn head_or_unborn(&self, cx: &gpui_kit::App) -> Oid {
        self.refs_snapshot(cx).head().map_or(UNBORN, |(_, at)| at)
    }

    /// The file of `side` in the working changes or the selected commit.
    pub(in crate::app) fn target_of(
        &self,
        path: PathBuf,
        side: FileSide,
        cx: &gpui_kit::App,
    ) -> Option<FileTarget> {
        Some(match side {
            FileSide::Unstaged | FileSide::Staged => FileTarget {
                path,
                at: self.head_or_unborn(cx),
                worktree: true,
                staged: side == FileSide::Staged,
            },
            FileSide::Commit => FileTarget {
                path,
                at: self.log.read(cx).selected_commit()?,
                worktree: false,
                staged: false,
            },
        })
    }

    /// The file the file commands act on: the open diff's, else the Status pane's selected one.
    pub(in crate::app) fn file_target(&self, cx: &gpui_kit::App) -> Option<FileTarget> {
        if self.diff_is_open() {
            let path = self.diff.read(cx).current_path()?;
            let source = self.diff.read(cx).source();
            // A commit's diff is blamed and viewed at that commit, whatever the Log has selected now.
            if let (DiffSource::Commit, Some(at)) = (source, self.diff.read(cx).single_commit()) {
                return Some(FileTarget {
                    path,
                    at,
                    worktree: false,
                    staged: false,
                });
            }
            let side = match source {
                DiffSource::Commit => FileSide::Commit,
                DiffSource::Staged => FileSide::Staged,
                DiffSource::Unstaged => FileSide::Unstaged,
            };
            return self.target_of(path, side, cx);
        }
        let (path, side) = self.right.read(cx).current_file()?;
        self.target_of(path.into(), side, cx)
    }

    // -- opening ---------------------------------------------------------------------------------------

    /// The File History of `target` (renames followed), with the cursor on `want` when it is given.
    pub fn open_history(
        &mut self,
        path: PathBuf,
        at: Oid,
        want: Option<Oid>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_history_in(path, at, want, ViewMode::Diff, window, cx)
    }

    /// [`Self::open_history`] with the right side starting on `mode`.
    pub fn open_history_in(
        &mut self,
        path: PathBuf,
        at: Oid,
        want: Option<Oid>,
        mode: ViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let backend = self.backend.clone();
        let diff = self.diff.clone();
        let log = self.log.clone();
        let origin = self.handed_over(&path, at, mode, cx);
        let panel = cx.new(|cx| {
            let panel = HistoryPanel::new(backend, path, at, want, diff, log, cx);
            match (mode, origin) {
                (ViewMode::Diff, _) => panel,
                (mode, None) => panel.starting_in(mode),
                (mode, Some(origin)) => panel.starting_in(mode).adopting(origin, cx),
            }
        });
        // Built: the rows come from the cache in this very frame when it holds them, else in the background.
        panel.update(cx, |p, cx| p.start(cx));
        self.views.subs.clear();
        self.views.subs.push(cx.subscribe_in(
            &panel,
            window,
            |this, _, ev: &ViewEvent, window, cx| this.on_view_event(ev, window, cx),
        ));
        self.views.insight = None;
        self.views.image = None;
        let list = panel.read(cx).focus_handle(cx);
        list.focus(window, cx);
        self.views.history = Some(panel);
        self.enter(Center::FileHistory);
        cx.notify();
    }

    /// The File View or Blame open on `path` at `at` in `mode`, which a History opened on that very file at
    /// that very commit takes over as it is (the terminal UI's `handed_over`): reading it again was a
    /// second read, and the History then re-pointed to its newest row, an older commit with the same file.
    fn handed_over(
        &self,
        path: &std::path::Path,
        at: Oid,
        mode: ViewMode,
        cx: &gpui_kit::App,
    ) -> Option<gpui_kit::Entity<InsightPanel>> {
        let wanted = match mode {
            ViewMode::File => Mode::File,
            ViewMode::Blame => Mode::Blame,
            ViewMode::Diff => return None,
        };
        let panel = self.views.insight.clone()?;
        let p = panel.read(cx);
        let t = p.target();
        (!t.worktree && t.path == path && t.at == at && p.mode() == wanted).then_some(panel)
    }

    /// The File View or Blame of `target`: a picture opens in the image view instead.
    pub fn open_file_view(
        &mut self,
        target: FileTarget,
        mode: Mode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if mode == Mode::File && self.wants_image(&target.path, cx) {
            let spec = ImageSpec::file(target.path, target.at, target.worktree, target.staged);
            return self.open_image(spec, window, cx);
        }
        let backend = self.backend.clone();
        let log = self.log.clone();
        let panel = cx.new(|cx| InsightPanel::new(backend, target.insight(), mode, false, log, cx));
        self.views.subs.clear();
        self.views.subs.push(cx.subscribe_in(
            &panel,
            window,
            |this, _, ev: &ViewEvent, window, cx| this.on_view_event(ev, window, cx),
        ));
        self.views.history = None;
        self.views.image = None;
        let focus = panel.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        self.views.insight = Some(panel);
        self.enter(Center::Insight);
        cx.notify();
    }

    /// "Show in file" of the sensitive-files question: the File View of `path` in the working tree, the
    /// cursor on `line` once the file is read.
    pub fn show_sensitive_file(
        &mut self,
        path: String,
        line: Option<u32>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let target = FileTarget {
            path: PathBuf::from(path),
            at: self.head_or_unborn(cx),
            worktree: true,
            staged: false,
        };
        self.open_file_view(target, Mode::File, window, cx);
        let (Some(line), Some(panel)) = (line, self.views.insight.clone()) else {
            return;
        };
        // The file is read in the background: the cursor goes to the line once its rows are there.
        let panel = panel.downgrade();
        cx.spawn(async move |_, cx| {
            for _ in 0..200 {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(25))
                    .await;
                let landed = panel
                    .update(cx, |p, cx| {
                        let at = (line as usize).saturating_sub(1);
                        if p.rows() > at {
                            p.select(at, cx);
                            true
                        } else {
                            false
                        }
                    })
                    .unwrap_or(true);
                if landed {
                    break;
                }
            }
        })
        .detach();
    }

    /// The image view on `spec`.
    pub fn open_image(&mut self, spec: ImageSpec, window: &mut Window, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        let panel = cx.new(|cx| ImagePanel::new(backend, spec, cx));
        self.views.subs.clear();
        self.views.subs.push(cx.subscribe_in(
            &panel,
            window,
            |this, _, ev: &ViewEvent, window, cx| this.on_view_event(ev, window, cx),
        ));
        self.views.history = None;
        self.views.insight = None;
        let focus = panel.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        self.views.image = Some(panel);
        self.enter(Center::Image);
        cx.notify();
    }

    /// Whether a picture of this name opens in the image view: the build has it and `ui.image_view` is on.
    fn wants_image(&self, path: &std::path::Path, cx: &gpui_kit::App) -> bool {
        gitpoulpi_app::features::IMAGE_VIEW
            && crate::prefs::PrefsStore::get(cx).common().ui.image_view
            && has_image_extension(path)
    }

    /// A diff of a picture opens as the before and after pictures. `true` when it did.
    pub(in crate::app) fn open_image_diff(
        &mut self,
        files: &Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(file) = files.get(ix) else {
            return false;
        };
        if !file.hunks.is_empty() || !self.wants_image(&file.path, cx) {
            return false;
        }
        let new = matches!(file.status, FileStatus::Added | FileStatus::Untracked);
        let gone = file.status == FileStatus::Deleted;
        let (at, before, after) = match source {
            DiffSource::Commit => {
                let Some(commit) = self.log.read(cx).selected_commit() else {
                    return false;
                };
                (commit, DiffContentSide::Parent, DiffContentSide::Commit)
            }
            DiffSource::Staged => (
                self.head_or_unborn(cx),
                DiffContentSide::Head,
                DiffContentSide::Index,
            ),
            DiffSource::Unstaged => (
                self.head_or_unborn(cx),
                DiffContentSide::Index,
                DiffContentSide::WorkingTree,
            ),
        };
        let spec = ImageSpec::diff(
            file.path.clone(),
            at,
            (!new).then_some(before),
            (!gone).then_some(after),
        );
        self.open_image(spec, window, cx);
        true
    }

    // -- what the views ask ----------------------------------------------------------------------------

    fn on_view_event(&mut self, ev: &ViewEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            ViewEvent::Close => {
                // The File History's cross is the commit column's: it turns the column off, so the next
                // commit's file opens on its own instead of as its History again (the terminal UI's
                // `HistoryHit::Close`, `set_state(Off)`).
                if self.center == Center::FileHistory {
                    self.column.update(cx, |c, cx| {
                        c.set_pref(crate::panels::commit_column::Pref::Off, None, cx)
                    });
                }
                // The File View's, the Blame's and the picture's cross is the Diff's: it goes back to the
                // graph, not to the diff it was opened from (the terminal UI's `HitTarget::CloseDiff`).
                let to_graph = matches!(self.center, Center::Insight | Center::Image);
                self.close_view(window, cx);
                if to_graph && self.center == Center::Diff {
                    self.close_diff(window, cx);
                }
                // The sensitive-files question stepped aside for this file: it comes back.
                crate::sensitive::peek_closed(self.backend.clone(), window, cx);
            }
            ViewEvent::LeaveToGraph => self.leave_to_graph(window, cx),
            ViewEvent::Say(text) => self.say(text.clone(), cx),
            ViewEvent::ShowInLog(commit) => {
                self.close_view(window, cx);
                self.show_log(cx);
                self.log.update(cx, |l, cx| l.select_oid(*commit, cx));
                self.focus_log(window, cx);
            }
            ViewEvent::ShowDiff { commit, path } => {
                self.show_commit_diff(*commit, path.clone(), window, cx)
            }
            ViewEvent::OpenHistory { path, at } => {
                self.open_history(path.clone(), *at, None, window, cx)
            }
            ViewEvent::Edit(path) => self.open_view(View::Editor(path.clone()), window, cx),
            ViewEvent::Restore { commit, path } => {
                self.ask_restore(*commit, path.clone(), window, cx)
            }
            ViewEvent::BlameAt { at, path } => {
                let target = FileTarget {
                    path: path.clone(),
                    at: *at,
                    worktree: false,
                    staged: false,
                };
                self.open_file_view(target, Mode::Blame, window, cx);
            }
        }
    }

    /// "Show this commit's diff for the file": the commit is selected in the Log and its files loaded
    /// before the diff opens from them by path (`gitpoulpi_link::blame_pending`, the shared wish).
    fn show_commit_diff(
        &mut self,
        commit: Oid,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        gitpoulpi_link::blame_pending::want_diff(commit, path);
        self.close_view(window, cx);
        self.show_log(cx);
        self.log.update(cx, |l, cx| l.select_oid(commit, cx));
        let files = self.backend.commit_diff(commit);
        cx.spawn_in(window, async move |this, cx| {
            let files = files.await;
            let _ = this.update_in(cx, |this, window, cx| {
                let outcome = CommitFilesOutcome {
                    commit,
                    files: files.map_err(gitpoulpi_core::Error::Backend),
                    tree: None,
                    hunks_pending: false,
                    lfs: None,
                };
                this.settle_diff_wish(outcome, window, cx);
            });
        })
        .detach();
    }

    fn settle_diff_wish(
        &mut self,
        outcome: CommitFilesOutcome,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use gitpoulpi_link::blame_pending::{settle, Ready};
        match settle(Some(&outcome)) {
            Some(Ready::Open { file_index, .. }) => {
                if let Ok(files) = outcome.files {
                    // As any commit's file: the image of a picture as before and after, and the diff knows
                    // its commit, so the commit column stays beside it (the terminal UI keeps it there).
                    self.show_commit_file_diff(
                        Arc::new(files),
                        file_index,
                        outcome.commit,
                        window,
                        cx,
                    );
                }
            }
            Some(Ready::Refused(why)) => self.say(why.get(), cx),
            None => {}
        }
    }

    /// Restore asks first: it overwrites the file on disk (Undo puts it back).
    pub(in crate::app) fn ask_restore(
        &mut self,
        commit: Oid,
        path: PathBuf,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // The terminal UI's `PendingDestructive::RestoreFiles` confirmation.
        dialogs::confirm(
            window,
            cx,
            msg::pane_menu::restore_prompt(path.display(), gitpoulpi_core::domain::short(commit)),
            gitpoulpi_app::confirm_word::ConfirmWord::Restore,
            true,
            move |cx| {
                with_workspace(cx, move |ws, _, cx| {
                    ws.backend.submit(Action::RestoreFiles {
                        paths: vec![path.clone()],
                        source: commit,
                    });
                    cx.notify();
                });
            },
        );
    }

    // -- the link's answers ----------------------------------------------------------------------------

    /// Hands what the link answered for file reads to the open view.
    pub(in crate::app) fn on_insight_news(
        &mut self,
        outcomes: Vec<FileInsightOutcome>,
        cx: &mut Context<Self>,
    ) {
        for mut outcome in outcomes {
            // Git's binary answer for a menu's "Treat as" row, and the bytes of an "Open with" copy.
            match self.take_menu_reads(outcome, cx) {
                Some(rest) => outcome = rest,
                None => continue,
            }
            // The diff in the centre asks for the file's text and its other encodings.
            match self.diff.update(cx, |d, cx| d.offer(outcome, cx)) {
                Some(rest) => outcome = rest,
                None => continue,
            }
            // The pictures of a picture conflict in the merge view.
            if let Some(m) = self.views.merge.clone() {
                match m.update(cx, |m, cx| m.offer_thumb(outcome, cx)) {
                    Some(rest) => outcome = rest,
                    None => continue,
                }
            }
            if let Some(h) = self.views.history.clone() {
                match h.update(cx, |h, cx| h.offer(outcome, cx)) {
                    Some(rest) => outcome = rest,
                    None => continue,
                }
            }
            if let Some(i) = self.views.insight.clone() {
                match i.update(cx, |i, cx| i.offer(outcome, cx)) {
                    Some(rest) => outcome = rest,
                    None => continue,
                }
            }
            if let Some(i) = self.views.image.clone() {
                let _ = i.update(cx, |i, cx| i.offer(outcome, cx));
            }
        }
    }

    /// Hands the diff the link answered for the History's selection to the open History.
    pub(in crate::app) fn on_history_diffs(
        &mut self,
        outcomes: Vec<WorkingDiffOutcome>,
        cx: &mut Context<Self>,
    ) {
        let Some(h) = self.views.history.clone() else {
            return;
        };
        for outcome in outcomes {
            h.update(cx, |h, cx| h.offer_diff(outcome, cx));
        }
    }

    // -- facts -----------------------------------------------------------------------------------------

    /// The open File History, when it is the centre view.
    pub fn history_view(&self) -> Option<&gpui_kit::Entity<HistoryPanel>> {
        self.views
            .history
            .as_ref()
            .filter(|_| self.center == Center::FileHistory)
    }

    /// The open File View or Blame, when it is the centre view.
    pub fn insight_view(&self) -> Option<&gpui_kit::Entity<InsightPanel>> {
        self.views
            .insight
            .as_ref()
            .filter(|_| self.center == Center::Insight)
    }

    /// The open image view, when it is the centre view.
    pub fn image_view(&self) -> Option<&gpui_kit::Entity<ImagePanel>> {
        self.views
            .image
            .as_ref()
            .filter(|_| self.center == Center::Image)
    }

    /// The File View, Blame or History in the centre (`None`: none is).
    pub(crate) fn open_insight(
        &self,
        cx: &gpui_kit::App,
    ) -> Option<gpui_kit::Entity<InsightPanel>> {
        match self.center {
            Center::Insight => self.views.insight.clone(),
            Center::FileHistory => self
                .views
                .history
                .as_ref()
                .and_then(|h| h.read(cx).insight().cloned()),
            _ => None,
        }
    }

    /// Text is dragged over in the open diff, File View, Blame or History (the palette's `Copy Selected Text`).
    pub(crate) fn has_text_selection(&self, cx: &gpui_kit::App) -> bool {
        match self.center {
            Center::Diff => self.diff.read(cx).text_selection().is_some(),
            _ => self
                .open_insight(cx)
                .is_some_and(|i| i.read(cx).text_selection().is_some()),
        }
    }

    pub(crate) fn file_view_facts(&self, cx: &gpui_kit::App) -> FileViewFacts {
        let blame = match self.center {
            Center::Insight => self
                .views
                .insight
                .as_ref()
                .is_some_and(|i| i.read(cx).blame_shown()),
            Center::FileHistory => self
                .views
                .history
                .as_ref()
                .and_then(|h| h.read(cx).insight().cloned())
                .is_some_and(|i| i.read(cx).blame_shown()),
            _ => false,
        };
        let image = self.center == Center::Image && self.views.image.is_some();
        FileViewFacts {
            open: matches!(
                self.center,
                Center::FileHistory | Center::Insight | Center::Image
            ),
            history: self.center == Center::FileHistory,
            blame,
            image,
            image_diff: image
                && self
                    .views
                    .image
                    .as_ref()
                    .is_some_and(|i| i.read(cx).is_diff()),
        }
    }

    /// The key context of the file view that has the keyboard.
    pub(crate) fn file_views_pane(
        &self,
        window: &Window,
        cx: &gpui_kit::App,
    ) -> Option<gitpoulpi_app::keymap::Ctx> {
        use gitpoulpi_app::keymap::Ctx;
        match self.center {
            Center::FileHistory => {
                let h = self.views.history.as_ref()?.read(cx);
                if h.list_focused(window, cx) {
                    return Some(Ctx::History);
                }
                h.insight()
                    .is_some_and(|i| i.read(cx).contains_focus(window, cx))
                    .then_some(Ctx::FileInsight)
            }
            Center::Insight => self
                .views
                .insight
                .as_ref()?
                .read(cx)
                .contains_focus(window, cx)
                .then_some(Ctx::FileInsight),
            Center::Image => self
                .views
                .image
                .as_ref()?
                .read(cx)
                .contains_focus(window, cx)
                .then_some(Ctx::Image),
            _ => None,
        }
    }

    /// The File View / Blame panel the Blame and File View commands act on.
    pub fn active_insight(&self, cx: &gpui_kit::App) -> Option<gpui_kit::Entity<InsightPanel>> {
        match self.center {
            Center::Insight => self.views.insight.clone(),
            Center::FileHistory => self.views.history.as_ref()?.read(cx).insight().cloned(),
            _ => None,
        }
    }

    // -- commands --------------------------------------------------------------------------------------

    /// Opens `kind` on `target`.
    pub(in crate::app) fn open_kind(
        &mut self,
        kind: OpenKind,
        target: FileTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match kind {
            OpenKind::History => self.open_history(target.path, target.at, None, window, cx),
            OpenKind::Blame => self.open_file_view(target, Mode::Blame, window, cx),
            OpenKind::FileView => self.open_file_view(target, Mode::File, window, cx),
        }
    }

    /// Runs one command of the file views.
    pub fn run_view_op(&mut self, op: ViewOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            ViewOp::Open(kind) => match self.file_target(cx) {
                Some(target) => self.open_kind(kind, target, window, cx),
                None => self.say(msg::desktop::SELECT_FILE.get(), cx),
            },
            ViewOp::History(action) => match self
                .views
                .history
                .clone()
                .filter(|_| self.center == Center::FileHistory)
            {
                Some(h) => h.update(cx, |h, cx| h.run(action, window, cx)),
                None => self.say(msg::history_view::NOT_OPEN.get(), cx),
            },
            ViewOp::Insight(op) => self.run_insight_op(op, window, cx),
            ViewOp::Blame(op) => match self.active_insight(cx) {
                Some(i) => i.update(cx, |i, cx| i.run_blame(op, window, cx)),
                None => self.say(msg::blame_view::WHY_NO_BLAME.get(), cx),
            },
            ViewOp::Image(op) => match self
                .views
                .image
                .clone()
                .filter(|_| self.center == Center::Image)
            {
                Some(i) => i.update(cx, |i, cx| i.run(op, window, cx)),
                None => self.say(msg::palette::WHY_NO_IMAGE.get(), cx),
            },
        }
    }

    fn run_insight_op(&mut self, op: InsightOp, window: &mut Window, cx: &mut Context<Self>) {
        // `q` closes the File View, the Blame or the File History and the diff under it, back to the Log
        // (the terminal UI's `close_file_panel`).
        if op == InsightOp::Close {
            if matches!(self.center, Center::Insight | Center::FileHistory) {
                self.close_view(window, cx);
                if self.center == Center::Diff {
                    self.close_diff(window, cx);
                }
            }
            return;
        }
        // The File History's list: the terminal UI's generic File View keys, after the History's own.
        if let Some(history) =
            self.views.history.clone().filter(|h| {
                self.center == Center::FileHistory && h.read(cx).list_focused(window, cx)
            })
        {
            match op {
                InsightOp::LastRow => history.update(cx, |h, cx| {
                    let last = h.model().entries.len().saturating_sub(1);
                    h.set_cursor(last, false, cx)
                }),
                // The right half's line: the File View's or the Blame's, else the diff's.
                InsightOp::Copy => match self.active_insight(cx) {
                    Some(panel) => panel.update(cx, |p, cx| p.copy_row(cx)),
                    None => self.diff.update(cx, |d, cx| d.copy(d.yank_what(), cx)),
                },
                InsightOp::Edit => match self.active_insight(cx) {
                    Some(panel) => panel.update(cx, |p, cx| p.edit(cx)),
                    None => {
                        let path = history.read(cx).model().path.clone();
                        self.open_view(View::Editor(path), window, cx);
                    }
                },
                InsightOp::Close | InsightOp::OpenCommit => {}
            }
            return;
        }
        let Some(panel) = self.active_insight(cx) else {
            return self.say(msg::blame_view::WHY_NO_BLAME.get(), cx);
        };
        match op {
            InsightOp::Close => {}
            InsightOp::Edit => panel.update(cx, |p, cx| p.edit(cx)),
            InsightOp::Copy => panel.update(cx, |p, cx| p.copy_row(cx)),
            InsightOp::LastRow => panel.update(cx, |p, cx| p.last_row(cx)),
            InsightOp::OpenCommit => panel.update(cx, |p, cx| p.open_commit(cx)),
        }
    }

    /// Split or Inline for an open image diff (the palette's `Diff: Split` / `Inline`). `true` when the
    /// image view took it.
    pub(crate) fn set_image_layout(&mut self, split: Option<bool>, cx: &mut Context<Self>) -> bool {
        match self
            .views
            .image
            .clone()
            .filter(|_| self.center == Center::Image)
        {
            Some(i) => {
                i.update(cx, |i, cx| i.set_split(split, cx));
                true
            }
            None => false,
        }
    }
}
