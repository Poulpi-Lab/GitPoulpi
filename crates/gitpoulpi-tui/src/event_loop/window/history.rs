//! The File History view's per-tick work: promoting the History intent,
//! paging, pointing the diff at the selection, and leaving for the Log.

use crate::event_loop::*;
use crate::history_view::{HistoryView, ViewMode as HistoryViewMode};
use init::WindowState;

impl WindowState {
    /// Runs before the frame is settled and drawn.
    pub(in crate::event_loop) fn tick_history(&mut self) {
        self.apply_remembered_list();
        self.promote_history_intent();
        // The view lives as long as its diff does: closing the diff, or
        // opening another file's, ends it.
        if self
            .history
            .as_ref()
            .is_some_and(|_| !self.diff_view_state.as_ref().is_some_and(HistoryView::owns))
        {
            self.history = None;
        }
        let now = Instant::now();
        let Some(history) = self.history.as_mut() else {
            return;
        };
        let viewport = history.viewport_rows();
        if let Some(request) = history.next_request(viewport) {
            self.link.request_file_insight(request);
        }
        // The right side's mode is whatever the window shows: a File View or
        // Blame of this file's commits (opened from the control, a key, a tab
        // or a menu) is the File / Blame mode; no such view is the diff.
        let shown = self
            .file_insight
            .as_ref()
            .filter(|f| history.owns_insight(&f.request))
            .and_then(|f| HistoryViewMode::of_kind(f.request.kind));
        history.mode = shown.unwrap_or(HistoryViewMode::Diff);
        if history.mode == HistoryViewMode::Diff {
            history.sync_diff(&mut self.diff_view_state, now);
        } else if now >= history.changed_at() + crate::history_view::DEBOUNCE {
            // Follow the cursor row, once it has stood still a moment.
            if let Some(request) = history.insight_request(history.mode) {
                if self.file_insight.as_ref().map(|f| &f.request) != Some(&request) {
                    self.link.request_file_insight(request.clone());
                    self.file_insight = Some(FileInsight::loading(request));
                }
            }
        }
    }

    /// The bar's `File | All` pick is remembered (`commit_column_mode`): a
    /// commit's file opened while the column is wanted and `File` is the
    /// remembered list opens as that file's History, the way a click on `File`
    /// would, instead of the graph. Once per opened file: leaving the History
    /// for the graph (or a click on `All`) sets the mode to `All`, so this
    /// does not fight the user.
    fn apply_remembered_list(&mut self) {
        let viewed = crate::commit_column::viewed_commit(
            self.central_view,
            self.diff_view_state.as_ref(),
            self.file_insight.as_ref(),
        );
        let Some(commit) = viewed else {
            self.list_applied_to = None;
            return;
        };
        let width = crossterm::terminal::size().map_or(0, |(w, _)| w);
        if self.commit_col.mode != crate::commit_column::ColumnMode::File
            || !self.commit_col.wanted(width)
        {
            return;
        }
        let refs = self.refs_result.as_deref().unwrap_or(&[]);
        let request = match (self.central_view, &self.file_insight, &self.diff_view_state) {
            (CentralView::File, Some(f), _) => {
                // The file's content (or blame) was asked for: the History
                // keeps that mode instead of starting on the diff.
                self.history_origin = Some(f.request.clone());
                FileInsightRequest {
                    kind: FileInsightKind::History,
                    ..f.request.clone()
                }
            }
            (CentralView::Diff, _, Some(s)) => {
                self.history_origin = None;
                crate::diff_actions::diff_insight_request(s, FileInsightKind::History, refs)
            }
            _ => return,
        };
        let key = (request.path.clone(), commit);
        if self.list_applied_to.as_ref() == Some(&key) {
            return;
        }
        self.list_applied_to = Some(key);
        crate::diff_actions::open_insight_request(request, &self.link, &mut self.file_insight);
    }

    /// Every place that opens a History creates a `FileInsightKind::History`
    /// request over the File View; it becomes the split view here, with the
    /// diff of the first row on the right.
    fn promote_history_intent(&mut self) {
        let Some(request) = self
            .file_insight
            .as_ref()
            .filter(|f| f.request.kind == FileInsightKind::History)
            .map(|f| f.request.clone())
        else {
            return;
        };
        self.file_insight = None;
        // The mode the file was opened in (File View, Blame), when this History
        // is the remembered File list's answer to that very open.
        let origin = self.history_origin.take().filter(|o| {
            matches!(o.kind, FileInsightKind::Content | FileInsightKind::Blame)
                && !o.worktree
                && o.path == request.path
                && o.at == request.at
        });
        let same = self
            .history
            .as_ref()
            .is_some_and(|h| h.path == request.path && h.start == request.at);
        if !same {
            let pct = crate::session_store::layout(&self.session).history_split_pct;
            let mut view = HistoryView::promote(&request, pct);
            if let Some(o) = &origin {
                view.want = Some(o.at);
            }
            self.diff_view_state = Some(view.initial_state());
            self.history = Some(view);
        }
        self.central_view = CentralView::Diff;
        if let Some(o) = origin {
            crate::diff_actions::open_insight_request(o, &self.link, &mut self.file_insight);
        }
    }

    /// "Show in Log" found its row: the Log takes the central column back
    /// with that commit selected.
    pub(in crate::event_loop) fn leave_history_for_log(&mut self, commit: Oid) {
        select_log_commit(
            &self.log_result,
            &self.log_order,
            &mut self.log_state,
            commit,
        );
        self.history = None;
        self.diff_view_state = None;
        self.file_insight = None;
        self.central_view = CentralView::Log;
        self.focus = Focus::Log;
        self.right_panel = RightPanel::CommitDetail;
    }
}
