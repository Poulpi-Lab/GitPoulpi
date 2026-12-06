//! Coming back to a review in progress, as the terminal UI's `review_view::resume`: while the review is open
//! its place (page, file, commit, whether the diff had the keys) is written as the repository's marker
//! (`gitpoulpi_link::review_resume`), and closing or submitting it clears the marker. The window that shows
//! the repository again reopens the request (`Workspace::start_review_resume`) and [`ReviewView::restore_position`]
//! puts the page and the file back once the request is read. A request merged or closed meanwhile, or a host
//! that does not answer, leaves no broken view: the review closes with a status line and the marker goes.

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_hosting::PullRequestState;
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_link::review_resume as rr;
use gitpoulpi_session::{ResumePos, ReviewResume};
use gpui_kit::{App, Context, Focusable as _, Window};

use super::{ReviewView, ReviewViewEvent};

impl ReviewView {
    /// The place to come back to, `None` once the review is over (submitted).
    pub fn resume_mark(&self, cx: &App) -> Option<ReviewResume> {
        if self.submitted {
            return None;
        }
        let pos = ResumePos {
            tab: rr::tab_word(self.tab).to_string(),
            diff_focus: self.diff_had_keys.get(),
            file: self.current_path(cx).unwrap_or_default(),
            commit: self.commits.sel,
            cursor: 0,
            offset: 0,
        };
        Some(rr::mark_for(&self.target, pos))
    }

    /// Writes the marker now (the review was just opened). A view still waiting to restore an
    /// earlier position keeps what is on file.
    pub fn save_resume_mark(&self, cx: &App) {
        if self.resume.is_some() {
            return;
        }
        match self.resume_mark(cx) {
            Some(mark) => rr::save(&self.store, mark),
            None => self.forget_resume(),
        }
    }

    /// The review is over (closed, submitted, gone): nothing to reopen.
    pub fn forget_resume(&self) {
        rr::forget(&self.store);
    }

    /// The review was submitted: it is not reopened.
    pub(super) fn over(&mut self) {
        self.submitted = true;
        self.forget_resume();
    }

    /// Asks the view to put the page and the file back once the request has loaded (a reopened review).
    pub fn restore_position(&mut self, pos: ResumePos, cx: &mut Context<Self>) {
        self.resume = Some(pos);
        if self.loaded.is_some() {
            self.land_resume(cx);
        }
    }

    /// Whether a reopened review still waits to land its position.
    pub fn resume_pending(&self) -> bool {
        self.resume.is_some()
    }

    /// The request was read: lands the position, or gives the view up when the request cannot be reviewed
    /// any more.
    pub(super) fn land_resume(&mut self, cx: &mut Context<Self>) {
        let Some(pos) = self.resume.take() else {
            return;
        };
        let Some(loaded) = self.loaded.as_ref() else {
            self.resume = Some(pos);
            return;
        };
        if matches!(
            loaded.host.detail.summary.state,
            PullRequestState::Merged | PullRequestState::Closed
        ) {
            self.forget_resume();
            cx.emit(ReviewViewEvent::Say(msg::resume_gone(
                self.target.caption(),
            )));
            cx.emit(ReviewViewEvent::Close);
            return;
        }
        let tab = rr::tab_of(&pos.tab);
        let file_at = self
            .files
            .iter()
            .position(|f| f.path.to_string_lossy() == pos.file.as_str());
        self.set_tab(tab, cx);
        match tab {
            Tab::Files => {
                if let Some(at) = file_at {
                    self.select_file(at, cx);
                }
            }
            Tab::Commits => self.select_commit(pos.commit, cx),
            Tab::Overview => {}
        }
        self.focus_diff_on_paint = pos.diff_focus && tab != Tab::Overview;
        cx.notify();
    }

    /// The request could not be read for a reopened review: no broken view.
    pub(super) fn resume_failed(&mut self, why: &str, cx: &mut Context<Self>) -> bool {
        if self.resume.take().is_none() {
            return false;
        }
        self.forget_resume();
        cx.emit(ReviewViewEvent::Say(msg::resume_unreachable(
            self.target.caption(),
            why,
        )));
        cx.emit(ReviewViewEvent::Close);
        true
    }

    /// Per paint: what the marker needs to know about the keyboard, and the diff focus a landed position
    /// asked for.
    pub(super) fn track_resume_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let diff = match self.tab {
            Tab::Commits => self.commit_diff.read(cx).focus_handle(cx),
            _ => self.diff.read(cx).focus_handle(cx),
        };
        if std::mem::take(&mut self.focus_diff_on_paint) {
            diff.focus(window, cx);
        }
        self.diff_had_keys.set(diff.contains_focused(window, cx));
        // The marker follows the place: whichever way the window ends (quit, a closed tab, a crash), the
        // review comes back where it was. Written only when the place changed.
        if self.resume.is_none() && !self.submitted && self.loaded.is_some() {
            let mark = self.resume_mark(cx);
            if mark != self.last_mark {
                if let Some(mark) = &mark {
                    rr::save(&self.store, mark.clone());
                }
                self.last_mark = mark;
            }
        }
    }
}
