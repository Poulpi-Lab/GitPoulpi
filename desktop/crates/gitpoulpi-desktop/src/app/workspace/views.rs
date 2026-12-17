//! The views that take the centre of the window beside the Log and the file diff: the merge conflict view
//! and the built-in text editor. [`Workspace::open_view`] is the one entry point (a conflicted file in the
//! working changes, the banner's Resolve, the file menu, the palette), so that a repository tab can later
//! host the views itself; this file is also where the window talks to the daemon for the merge view
//! (`MergeRequest` / `MergeReply` of the link) and where a view's events become status lines, saves and
//! the next conflicted file.

use gitpoulpi_i18n::msg;
use std::path::PathBuf;

use gitpoulpi_app::merge_view::model::{MergeModel, PicksCache};
use gitpoulpi_app::palette::vocab::merge_view::MergeCmd;
use gitpoulpi_core::domain::{
    ConflictEntry, ConflictResolution, ConflictSide, MergeDocument, ResolveOptions,
    WorktreeFileState,
};
use gitpoulpi_i18n::msg::merge as tr;
use gitpoulpi_link::{MergeReply, MergeRequest};
use gpui_kit::{AppContext as _, Context, Entity, Focusable as _, Subscription, Window};

use super::{Center, Workspace};
use crate::commands::file_ops;
use crate::panels::editor::{self, EditorEvent, EditorPanel};
use crate::panels::merge::{MergeEvent, MergePanel, Saved, Step, Strip, Then};

/// What a view shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum View {
    /// The merge view on a conflicted file (repository-relative); `None`: the selected one, else the first.
    Merge(Option<PathBuf>),
    /// The built-in editor on a working-tree file (repository-relative).
    Editor(PathBuf),
}

/// The views of the window and what they remember.
#[derive(Default)]
pub struct Views {
    pub merge: Option<Entity<MergePanel>>,
    pub editor: Option<Entity<EditorPanel>>,
    /// The File History, the File View / Blame and the image view (`file_views.rs`).
    pub history: Option<Entity<crate::panels::file_views::history::HistoryPanel>>,
    pub insight: Option<Entity<crate::panels::file_views::insight::InsightPanel>>,
    pub image: Option<Entity<crate::panels::file_views::image::ImagePanel>>,
    /// The file the daemon is reading for the merge view.
    pub(super) opening: Option<PathBuf>,
    /// Picks and Output of files left with work in them, restored when the same stages are opened again.
    cache: PicksCache,
    /// "Full file" stays on for the session.
    full_file: bool,
    /// What the open view replaced (the Log or a file diff): closing goes back to it.
    pub(super) under: Option<Center>,
    /// An agent's `ui show conflict` waiting for the file to open: the path and the 0-based conflict, and
    /// afterwards whether that conflict existed (`agent.rs`).
    pub(super) agent_conflict: Option<(PathBuf, Option<usize>)>,
    pub(super) agent_conflict_done: Option<bool>,
    /// The diff an agent asked for and how its opening stands (`agent.rs`).
    pub(super) agent_diff: Option<super::agent::DiffWish>,
    pub(super) subs: Vec<Subscription>,
    /// The auto-stash strip's Resolve with AI: the next file the merge view opens asks the AI for its
    /// first conflict (the terminal UI's `merge_flow.suggest_on_open`).
    pub(super) suggest_on_open: bool,
}

impl Workspace {
    /// Opens `view` in the centre. The single-repository layout shows one view at a time over the Log; a
    /// repository tab can host the same call later.
    pub fn open_view(&mut self, view: View, window: &mut Window, cx: &mut Context<Self>) {
        match view {
            View::Editor(path) => self.open_editor(path, window, cx),
            View::Merge(path) => {
                let path = path.or_else(|| self.selected_conflict(cx));
                match path {
                    Some(path) => self.request_merge_file(path, cx),
                    None => self.say(tr::MSG_NO_CONFLICTS.get(), cx),
                }
            }
        }
    }

    /// The conflicted file the Status pane has selected, else the open diff's when it is conflicted, else
    /// the first conflicted file.
    pub fn selected_conflict(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        let right = self.right.read(cx);
        let selected = right
            .current_file()
            .map(|(p, _)| p)
            .filter(|p| right.is_conflicted(p))
            .map(PathBuf::from);
        let in_diff = self
            .diff_is_open()
            .then(|| self.diff.read(cx).current_path())
            .flatten()
            .filter(|p| right.is_conflicted(&p.to_string_lossy()));
        selected
            .or(in_diff)
            .or_else(|| right.conflicted_paths().into_iter().next())
    }

    /// Whether the open diff's file is conflicted in the working tree.
    pub(super) fn diff_path_conflicted(&self, cx: &gpui_kit::App) -> bool {
        self.diff
            .read(cx)
            .current_path()
            .is_some_and(|p| self.right.read(cx).is_conflicted(&p.to_string_lossy()))
    }

    /// Which view is open, if any.
    pub fn view_open(&self) -> bool {
        matches!(
            self.center,
            Center::Merge | Center::Editor | Center::FileHistory | Center::Insight | Center::Image
        )
    }

    pub fn merge_view(&self) -> Option<&Entity<MergePanel>> {
        self.views.merge.as_ref()
    }

    pub fn editor_view(&self) -> Option<&Entity<EditorPanel>> {
        self.views.editor.as_ref()
    }

    /// The centre pane of an open view.
    pub(super) fn view_element(&self) -> Option<gpui_kit::AnyElement> {
        use gpui_kit::IntoElement as _;
        match self.center {
            Center::Merge => self.views.merge.clone().map(|m| m.into_any_element()),
            Center::Editor => self.views.editor.clone().map(|e| e.into_any_element()),
            Center::FileHistory => self.views.history.clone().map(|e| e.into_any_element()),
            Center::Insight => self.views.insight.clone().map(|e| e.into_any_element()),
            Center::Image => self.views.image.clone().map(|e| e.into_any_element()),
            _ => None,
        }
    }

    /// A file's diff takes the centre from the merge view or the editor: a view with nothing unsaved is closed
    /// first (the diff then opens as it does over the Log); one holding unsaved work stays, the status line
    /// says so, and nothing opens (it is never hidden behind the diff). `true`: the diff may open.
    pub(super) fn make_room_for_diff(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !matches!(self.center, Center::Merge | Center::Editor) {
            return true;
        }
        let dirty = self
            .views
            .editor
            .as_ref()
            .is_some_and(|e| e.read(cx).is_dirty())
            || self
                .views
                .merge
                .as_ref()
                .is_some_and(|m| m.read(cx).is_dirty());
        if dirty {
            self.say(msg::desktop::CLOSE_THE_VIEW_FIRST.get(), cx);
            return false;
        }
        self.close_view(window, cx);
        true
    }

    pub(super) fn enter(&mut self, center: Center) {
        if !self.view_open() {
            self.views.under = Some(self.center);
        }
        self.center = center;
    }

    /// Closes the open view and goes back to what it replaced.
    pub fn close_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.views.suggest_on_open = false;
        if let Some(panel) = self.views.merge.take() {
            let model = panel.read(cx).model();
            self.views.cache.forget(model);
        }
        let from_editor = self.views.editor.take().is_some();
        if self.views.history.take().is_some() {
            self.diff.update(cx, |d, cx| d.set_embedded(false, cx));
        }
        self.views.insight = None;
        self.views.image = None;
        self.views.subs.clear();
        if self.view_open() {
            self.center = self.views.under.take().unwrap_or(Center::Log);
            match self.center {
                Center::Diff => {
                    // Back from the editor the terminal UI's diff starts over at its top row.
                    if from_editor {
                        self.diff.update(cx, |d, cx| d.set_cursor(0, false, cx));
                    }
                    self.diff.read(cx).focus_handle(cx).focus(window, cx)
                }
                _ => self.log.read(cx).focus_handle(cx).focus(window, cx),
            }
        }
        cx.notify();
    }

    // -- the editor --------------------------------------------------------------------------------

    fn open_editor(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let root = self.backend.repo_root();
        let (abs, doc) = match editor::load(&root, &path) {
            Ok(loaded) => loaded,
            Err(why) => return crate::commands::status::set_error(cx, why),
        };
        self.views.merge = None;
        self.views.subs.clear();
        let panel = cx.new(|cx| EditorPanel::from_loaded(path, abs, doc, cx));
        self.views.subs.push(cx.subscribe_in(
            &panel,
            window,
            |this, _, ev: &EditorEvent, window, cx| match ev {
                EditorEvent::Close => this.close_view(window, cx),
                EditorEvent::Saved => {
                    this.backend.with_link(|l| l.request_refresh());
                    // An already modified file stays modified: the refresh may not report the working
                    // tree as changed, so the diff under the editor is read again here.
                    this.refresh_working_diff(cx);
                }
                EditorEvent::Say(text) => this.say(text.clone(), cx),
            },
        ));
        let focus = panel.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        self.views.editor = Some(panel);
        self.enter(Center::Editor);
        cx.notify();
    }

    // -- the merge view: opening -----------------------------------------------------------------------

    pub(super) fn request_merge_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.views.opening.is_some() {
            return;
        }
        self.say(tr::msg_opening(path.display()), cx);
        self.views.opening = Some(path.clone());
        self.backend
            .with_link(|l| l.request_merge(MergeRequest::Show { path }));
    }

    /// What the link delivered for the merge view, and the newest conflicted files of a refresh.
    pub(in crate::app) fn on_merge_news(
        &mut self,
        replies: Vec<MergeReply>,
        conflicts: Option<Vec<ConflictEntry>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for reply in replies {
            self.on_merge_reply(reply, window, cx);
        }
        if let Some(entries) = conflicts {
            if let Some(panel) = self.views.merge.clone() {
                panel.update(cx, |p, cx| p.on_conflicts(&entries, cx));
            }
            if self.operation.is_none() {
                self.views.cache.clear();
            }
        }
    }

    fn on_merge_reply(&mut self, reply: MergeReply, window: &mut Window, cx: &mut Context<Self>) {
        match reply {
            MergeReply::Opened { path, result, disk } => {
                if self.views.opening.as_ref() == Some(&path) {
                    self.views.opening = None;
                }
                match result {
                    Ok(doc) => self.build_merge_view(path, *doc, disk, window, cx),
                    Err(e) => crate::commands::status::set_error(
                        cx,
                        tr::msg_open_failed(path.display(), e.to_string()),
                    ),
                }
            }
            MergeReply::Saved {
                path,
                stage,
                result,
            } => self.on_merge_saved(path, stage, result, window, cx),
            MergeReply::Unresolved { path, result } => match result {
                Ok(()) => self.request_merge_file(path, cx),
                Err(e) => {
                    let repo = self.backend.repo_root();
                    crate::problem::report(
                        cx,
                        crate::problem::Source::Save,
                        &tr::msg_save_failed(path.display(), e.to_string()),
                        Some(&repo),
                    )
                }
            },
        }
    }

    /// Builds the model off the UI thread (a big file's alignment is a pass over the whole text), then
    /// puts the view in front.
    fn build_merge_view(
        &mut self,
        path: PathBuf,
        doc: MergeDocument,
        disk: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let edited_outside = matches!(doc.worktree, WorktreeFileState::EditedNoMarkers { .. });
        let job = self.views.cache.prepare(doc);
        cx.spawn_in(window, async move |this, cx| {
            let model = cx.background_spawn(async move { job() }).await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.finish_merge_view(path, model, disk, edited_outside, window, cx)
            });
        })
        .detach();
    }

    fn finish_merge_view(
        &mut self,
        path: PathBuf,
        model: MergeModel,
        disk: Option<String>,
        edited_outside: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let conflicted = self.right.read(cx).conflicted_paths();
        let n = conflicted.len().max(1);
        let k = conflicted
            .iter()
            .position(|p| *p == path)
            .map_or(1, |i| i + 1);
        let full_file = self.views.full_file;
        let session = self.backend.session().to_string();
        let panel = cx.new(|cx| {
            let mut p = MergePanel::new(model, cx);
            p.remember_sizes_in(&session);
            p.file_pos = (k, n);
            if full_file && !p.full_file() {
                p.set_full_file(true);
            }
            p
        });
        // The file on disk was edited by something else: offer to continue from it, unless what the cache
        // restored is exactly what is there.
        if edited_outside && !panel.read(cx).has_card() {
            let same = disk.as_deref().is_some_and(|d| {
                d.replace("\r\n", "\n")
                    == panel
                        .read(cx)
                        .model()
                        .output_file()
                        .text
                        .replace("\r\n", "\n")
            });
            if !same {
                panel.update(cx, |p, cx| {
                    p.set_strip(Some(Strip::EditedOutside { disk }), cx)
                });
            }
        }
        // A picture conflict shows each side's picture: the reads go to the link, the answers come back
        // through `on_insight_news`.
        for request in panel.update(cx, |p, cx| p.thumb_requests(cx)) {
            self.backend.with_link(|l| l.request_file_insight(request));
        }
        // Moving from one file to the next keeps the previous panel's screen state: only the model differs.
        self.views.editor = None;
        self.views.subs.clear();
        self.views.subs.push(cx.subscribe_in(
            &panel,
            window,
            |this, _, ev: &MergeEvent, window, cx| this.on_merge_event(ev.clone(), window, cx),
        ));
        self.views.merge = Some(panel.clone());
        self.enter(Center::Merge);
        // An agent's `ui propose resolution`: its picks or content go into the Output.
        self.agent_take_conflict_proposal(&path, &panel, cx);
        // An agent's `ui show conflict`: the conflict it named is the current one.
        if let Some((wanted, conflict)) = self.views.agent_conflict.take() {
            if wanted == path {
                let ok = conflict.is_none_or(|c| panel.update(cx, |p, cx| p.agent_go_to(c, cx)));
                self.views.agent_conflict_done = Some(ok);
            } else {
                self.views.agent_conflict = Some((wanted, conflict));
            }
        }
        crate::commands::status::clear(cx);
        let focus = panel.read(cx).focus_handle(cx);
        focus.focus(window, cx);
        if std::mem::take(&mut self.views.suggest_on_open) {
            #[cfg(feature = "ai")]
            self.run_ai_op(crate::commands::ai_ops::AiOp::MergeSuggest, window, cx);
        }
        cx.notify();
    }

    // -- the merge view: its events ---------------------------------------------------------------------

    fn on_merge_event(&mut self, ev: MergeEvent, window: &mut Window, cx: &mut Context<Self>) {
        match ev {
            MergeEvent::Close => self.close_view(window, cx),
            MergeEvent::Say(text) => crate::commands::status::set(cx, text),
            MergeEvent::Save {
                path,
                resolution,
                stage,
                expected,
            } => {
                self.say(tr::msg_saving(path.display()), cx);
                self.backend.with_link(|l| {
                    l.request_merge(MergeRequest::Resolve {
                        path,
                        resolution,
                        stage,
                        expected,
                    })
                });
            }
            MergeEvent::Whole {
                path,
                resolution,
                expected,
            } => {
                self.say(tr::msg_saving(path.display()), cx);
                self.backend.with_link(|l| {
                    l.request_merge(MergeRequest::Resolve {
                        path,
                        resolution,
                        stage: true,
                        expected,
                    })
                });
            }
            MergeEvent::Goto(step) => self.goto_conflicted(step, cx),
            MergeEvent::Unresolve => {
                if let Some(path) = self.merge_path(cx) {
                    self.say(tr::msg_unresolving(path.display()), cx);
                    self.backend
                        .with_link(|l| l.request_merge(MergeRequest::Unresolve { path }));
                }
            }
            MergeEvent::Reload => {
                if let Some(path) = self.merge_path(cx) {
                    self.request_merge_file(path, cx);
                }
            }
            MergeEvent::ExternalTool => self.external_merge_tool(cx),
            #[cfg(feature = "ai")]
            MergeEvent::AiSuggest => {
                self.run_ai_op(crate::commands::ai_ops::AiOp::MergeSuggest, window, cx)
            }
            // Without the AI feature the command has no op, so the view never emits it.
            #[cfg(not(feature = "ai"))]
            MergeEvent::AiSuggest => {}
            MergeEvent::TogglePanes => {
                // Both side panels off for the full width, or both back.
                let hide = self.show_left && self.show_right;
                if self.show_left == hide {
                    self.toggle_left(cx);
                }
                if self.show_right == hide {
                    self.toggle_right(cx);
                }
            }
        }
    }

    fn merge_path(&self, cx: &gpui_kit::App) -> Option<PathBuf> {
        self.views
            .merge
            .as_ref()
            .map(|p| p.read(cx).path().to_path_buf())
    }

    /// The previous / next conflicted file, wrapping.
    fn goto_conflicted(&mut self, step: Step, cx: &mut Context<Self>) {
        let Some(current) = self.merge_path(cx) else {
            return;
        };
        let all = self.right.read(cx).conflicted_paths();
        if all.iter().all(|p| *p == current) {
            return self.say(tr::MSG_ONE_FILE.get(), cx);
        }
        let n = all.len();
        let at = all.iter().position(|p| *p == current).unwrap_or(0);
        let target = match step {
            Step::Next => (at + 1) % n,
            Step::Prev => (at + n - 1) % n,
        };
        self.request_merge_file(all[target].clone(), cx);
    }

    fn external_merge_tool(&mut self, cx: &mut Context<Self>) {
        let Some(path) = self.merge_path(cx) else {
            return;
        };
        let root = self.backend.repo_root();
        let template = file_ops::External::current(cx).merge_tool;
        // A template waits for the tool and stages its result: off the render thread.
        cx.spawn(async move |this, cx| {
            let shown = path.clone();
            let done = cx
                .background_executor()
                .spawn(async move { file_ops::open_external_merge(&root, &path, &template) })
                .await;
            let _ = this.update(cx, |this, cx| match done {
                Ok(()) => this.say(tr::msg_external_started(shown.display()), cx),
                Err(why) => crate::commands::status::set_error(
                    cx,
                    tr::ext_start_failed("git mergetool", why),
                ),
            });
        })
        .detach();
    }

    fn on_merge_saved(
        &mut self,
        path: PathBuf,
        stage: bool,
        result: Result<(), gitpoulpi_core::Error>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = self.views.merge.clone() else {
            return;
        };
        let saved = panel.update(cx, |p, cx| p.on_saved(stage, result, cx));
        match saved {
            Saved::Staged => {
                let left = self
                    .right
                    .read(cx)
                    .conflicted_paths()
                    .iter()
                    .filter(|p| **p != path)
                    .count();
                self.close_view(window, cx);
                self.say(
                    if left == 0 {
                        tr::msg_resolved(path.display())
                    } else {
                        tr::msg_resolved_left(left as u64, path.display())
                    },
                    cx,
                );
            }
            Saved::Kept(then) => {
                // Remember the picks: reopening the same stages restores them, where the file on disk
                // alone could not.
                self.views.cache.store(panel.read(cx).model());
                panel.update(cx, |p, cx| p.mark_saved(cx));
                self.say(tr::msg_saved(path.display()), cx);
                match then {
                    Then::Close => self.close_view(window, cx),
                    Then::File(step) => self.goto_conflicted(step, cx),
                    Then::Stay => {}
                }
            }
            Saved::Stale => self.say(tr::msg_stale(path.display()), cx),
            Saved::Failed(why) => {
                let repo = self.backend.repo_root();
                crate::problem::report(
                    cx,
                    crate::problem::Source::Save,
                    &tr::msg_save_failed(path.display(), why),
                    Some(&repo),
                )
            }
        }
    }

    // -- commands ---------------------------------------------------------------------------------------

    /// Runs one command of the open merge view.
    pub fn run_merge_cmd(&mut self, cmd: MergeCmd, window: &mut Window, cx: &mut Context<Self>) {
        match self.views.merge.clone() {
            Some(panel) => {
                if cmd == MergeCmd::ToggleFullFile {
                    self.views.full_file = !panel.read(cx).full_file();
                }
                panel.update(cx, |p, cx| p.run_cmd(cmd, window, cx));
            }
            None => self.say(tr::REASON_NO_EDITOR.get(), cx),
        }
    }

    /// Resolves a conflicted file by taking one side whole (no editor).
    pub fn resolve_with(&mut self, path: PathBuf, side: ConflictSide, cx: &mut Context<Self>) {
        self.backend
            .submit(gitpoulpi_link::Action::ResolveConflict {
                path: path.clone(),
                side,
            });
        self.say(tr::msg_saving(path.display()), cx);
    }

    /// What `ResolveOptions` the open file would be written with (for tests).
    pub fn merge_expected(
        &self,
        cx: &gpui_kit::App,
    ) -> Option<[Option<gitpoulpi_core::domain::Oid>; 3]> {
        self.views
            .merge
            .as_ref()
            .map(|p| ResolveOptions::oids_of(&p.read(cx).model().merge().entry))
    }

    /// A refused whole-file resolution: the resolution a menu row names, for the status line.
    pub fn resolution_word(side: ConflictSide) -> ConflictResolution {
        ConflictResolution::TakeSide(side)
    }
}

impl Workspace {
    /// Runs one editor command (or a diff copy).
    pub fn run_editor_op(
        &mut self,
        op: crate::commands::editor_ops::EditorOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::commands::editor_ops::EditorOp as E;
        if let E::Open = op {
            // The terminal UI's refusals (`edit_target`): the editor (or the merge editor) already has the
            // centre, or the File View shows Blame (Edit opens the file's own bytes, not that view).
            use gitpoulpi_i18n::msg::file_panel as fp;
            match self.center {
                Center::Editor | Center::Merge => return self.say(fp::EDITOR_OPEN.get(), cx),
                Center::Insight
                    if self.views.insight.as_ref().is_some_and(|i| {
                        i.read(cx).mode() != crate::panels::file_views::insight::Mode::File
                    }) =>
                {
                    return self.say(fp::EDIT_OVERLAY.get(), cx);
                }
                _ => {}
            }
            // The terminal UI's order (`PaletteCommand::EditInWorkingDirectory`): the file the centre shows
            // (the File View's, else the diff's, a commit's diff included), else the file the Status pane or
            // the commit points at, else a diff under a view. Always the working-tree copy of that path.
            let shown = match self.center {
                Center::Diff => self.diff.read(cx).current_path(),
                Center::Insight => self
                    .views
                    .insight
                    .as_ref()
                    .map(|i| i.read(cx).target().path.clone()),
                _ => None,
            };
            let path = shown
                .or_else(|| {
                    self.right
                        .read(cx)
                        .current_file()
                        .map(|(p, _)| PathBuf::from(p))
                })
                .or_else(|| {
                    self.diff_is_open()
                        .then(|| self.diff.read(cx).current_path())
                        .flatten()
                });
            return match path {
                Some(path) => self.open_view(View::Editor(path), window, cx),
                None => self.say(msg::desktop::SELECT_FILE.get(), cx),
            };
        }
        if let E::Copy(what) = op {
            use crate::panels::diff::CopyWhat;
            // As the terminal UI: text dragged over in the commit message block first, then the File View,
            // Blame or History (Copy Line: the cursor line; the others: the selection or the line), then the
            // diff.
            if what == Some(CopyWhat::Selection)
                && crate::util::select_text::copy(
                    gitpoulpi_i18n::msg::diff_view::WHAT_SELECTION.get(),
                    window,
                    cx,
                )
            {
                return;
            }
            if let Some(panel) = self.open_insight(cx) {
                return panel.update(cx, |p, cx| match what {
                    Some(CopyWhat::Line) => p.copy_line(cx),
                    _ => p.copy_row(cx),
                });
            }
            if !self.diff_is_open() {
                let why = gitpoulpi_i18n::msg::palette::WHY_THE_DIFF_VIEW_ISN_T_OPEN.get();
                return self.say(why, cx);
            }
            return self.diff.update(cx, |d, cx| {
                let what = what.unwrap_or_else(|| d.yank_what());
                d.copy(what, cx)
            });
        }
        if let E::ToggleFollow = op {
            let path = crate::prefs::PrefsStore::get(cx)
                .paths()
                .map(|p| p.config_file());
            let said = gitpoulpi_app::editor_prefs::toggle_follow_selection(&path);
            return self.say(said, cx);
        }
        let Some(panel) = self
            .views
            .editor
            .clone()
            .filter(|_| self.center == Center::Editor)
        else {
            return self.say(gitpoulpi_i18n::msg::editor::REASON_CLOSED.get(), cx);
        };
        panel.update(cx, |p, cx| match op {
            E::Save => p.save(window, cx),
            E::Undo => p.undo_edit(cx),
            E::Redo => p.redo_edit(cx),
            E::Find => p.open_find(window, cx),
            E::FindNext => p.find_step(true, window, cx),
            E::FindPrev => p.find_step(false, window, cx),
            E::Paste => p.paste_clipboard(cx),
            E::GoToLine => p.open_goto(window, cx),
            E::Menu(menu) => p.open_menu(menu, window, cx),
            E::Open | E::ToggleFollow | E::Copy(_) | E::ToggleMinimap | E::Prompt(_) => {}
        });
    }

    /// The file menu's rows that open a view (the paths are repository-relative).
    pub(in crate::app) fn run_view_file_op(
        &mut self,
        op: file_ops::FileOp,
        path: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use file_ops::FileOp as F;
        match op {
            F::EditFile | F::OpenInBuiltinEditor => {
                self.open_view(View::Editor(PathBuf::from(path)), window, cx)
            }
            F::OpenMergeEditor => {
                self.open_view(View::Merge(Some(PathBuf::from(path))), window, cx)
            }
            F::ResolveUsing(side) => self.resolve_with(PathBuf::from(path), side, cx),
            _ => {}
        }
    }
}
