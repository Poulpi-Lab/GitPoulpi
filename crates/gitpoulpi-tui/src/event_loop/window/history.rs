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
            // Follow the cursor row, once it has stood still a moment. A
            // row the File View already shows is not read again: that would
            // drop what is on screen (a picture's loaded bytes) for the same
            // file.
            let mode = history.mode;
            let shown = self.file_insight.as_ref().map(|f| &f.request);
            if let Some(request) = history.insight_request(mode) {
                if !shown.is_some_and(|s| history.stands_for_cursor(s, mode)) {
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
            (CentralView::File, Some(f), _) => FileInsightRequest {
                kind: FileInsightKind::History,
                ..f.request.clone()
            },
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
        // The file's content (or blame) was asked for: the History keeps
        // that mode instead of starting on the diff, and keeps the view
        // itself (its read in flight, or what it already shows), so the file
        // is not read a second time.
        self.history_origin = match self.central_view {
            CentralView::File => self.file_insight.take(),
            _ => None,
        };
        // The History intent is promoted at once (`promote_history_intent`)
        // and never sent to the daemon.
        self.file_insight = Some(FileInsight::loading(request));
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
        let origin = handed_over(self.history_origin.take(), &request);
        let same = self
            .history
            .as_ref()
            .is_some_and(|h| h.path == request.path && h.start == request.at);
        if !same {
            let pct = crate::session_store::layout(&self.session).history_split_pct;
            let mut view = HistoryView::promote(&request, pct);
            if let Some(o) = &origin {
                view.want = Some(o.request.at);
            }
            self.diff_view_state = Some(view.initial_state());
            self.history = Some(view);
        }
        self.central_view = CentralView::Diff;
        // The File View the History was opened from goes back on the right
        // side as it is: re-asking for it was a second read whose answer
        // replaced the first one and reset a picture's pane.
        if let Some(o) = origin {
            self.file_insight = Some(o);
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

/// The File View / Blame a History was opened from, when it is that very
/// file at that very commit: it goes on the History's right side as it is
/// (its read in flight, or the data it shows), never read again.
fn handed_over(origin: Option<FileInsight>, history: &FileInsightRequest) -> Option<FileInsight> {
    origin.filter(|o| {
        let o = &o.request;
        matches!(o.kind, FileInsightKind::Content | FileInsightKind::Blame)
            && !o.worktree
            && o.path == history.path
            && o.at == history.at
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Blob, BlobContent, BlobSource};

    fn content_at(path: &str, at: u8) -> FileInsightRequest {
        FileInsightRequest {
            path: path.into(),
            at: Oid([at; 20]),
            kind: FileInsightKind::Content,
            worktree: false,
            staged: false,
        }
    }

    /// The remembered File list turns a File View into its History: the
    /// view itself is handed over, with what it already shows and the same
    /// load (the image pane keys on it), instead of a second read whose
    /// answer replaced the first and reset a picture's pane.
    #[test]
    fn the_file_view_a_history_opens_from_is_handed_over_as_it_is() {
        let request = content_at("pic.png", 1);
        let mut shown = FileInsight::loading(request.clone());
        shown.accept(
            &request,
            daemon_link::FileInsightPayload::Content(Blob {
                path: "pic.png".into(),
                source: BlobSource::Commit(Oid([1; 20])),
                size: 3,
                content: BlobContent::Binary,
                image: None,
            }),
        );
        let load = shown.load_id;
        assert_ne!(load, 0);
        let history = FileInsightRequest {
            kind: FileInsightKind::History,
            ..request.clone()
        };
        let kept = handed_over(Some(shown), &history).expect("the same file");
        assert_eq!(kept.request, request);
        assert_eq!(kept.load_id, load, "not read again");
        assert!(matches!(
            kept.data,
            crate::file_view::FileInsightData::Content(_)
        ));
        // A read still in flight is handed over too: its answer lands there.
        let pending = FileInsight::loading(request.clone());
        let kept = handed_over(Some(pending), &history).expect("in flight");
        assert!(matches!(
            kept.data,
            crate::file_view::FileInsightData::Loading
        ));
        // Another file, another commit, the working tree: not this History's.
        for other in [
            content_at("else.png", 1),
            content_at("pic.png", 2),
            FileInsightRequest {
                worktree: true,
                ..request.clone()
            },
        ] {
            assert!(handed_over(Some(FileInsight::loading(other)), &history).is_none());
        }
    }
}
