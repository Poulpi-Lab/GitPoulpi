//! The review in the window: opening the review of a request in the centre in place of the Log (from a
//! request's menu, Enter on its row, the conversation's palette or `Hosting: Review Request`), closing it,
//! and the `Review:` commands. The view is `panels::review`.

use gitpoulpi_app::palette::vocab::review::ReviewCmd;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::review_model::{DraftStore, ReviewTarget};
use gpui_kit::{AppContext as _, Context, Entity, Focusable as _, Window};

use super::{Center, Workspace};
use crate::hosting::HostingAct;
use crate::panels::review::worker::Code;
use crate::panels::review::{ReviewView, ReviewViewEvent};

impl Workspace {
    /// Opens the review of a request in the centre, in place of the Log.
    pub fn open_review(
        &mut self,
        target: ReviewTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.view_open() {
            // The merge view or the editor may hold unsaved work: it is closed on purpose, never hidden.
            self.say(msg::desktop::CLOSE_THE_VIEW_FIRST.get(), cx);
            return;
        }
        let factory = self.refs.read(cx).hosting().read(cx).ui().factory();
        let store = match target.repo_root.clone() {
            Some(root) => DraftStore::Repo(root),
            None => DraftStore::Remote(None),
        };
        // A request of this repository: its code is fetched and diffed by git, as the terminal UI's
        // `ReviewView::open` (`CodeSource::Git`).
        let code =
            if target.repo_root.is_some() && !crate::hosting::testing::reviews_code_from_host(cx) {
                Code::Git(self.backend.requester())
            } else {
                Code::Api
            };
        let view = cx.new(|cx| ReviewView::new(target, factory, code, store, window, cx));
        let session = self.backend.session().to_string();
        view.update(cx, |v, cx| v.set_session(&session, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &ReviewViewEvent, window, cx| match ev {
                ReviewViewEvent::Close => this.close_review(window, cx),
                ReviewViewEvent::Say(text) => this.say(text.clone(), cx),
                ReviewViewEvent::MetaSaved => this.refresh_hosting(window, cx),
                ReviewViewEvent::Checkout(number) => this.run_hosting_act(
                    HostingAct::CheckoutPullRequest { number: *number },
                    window,
                    cx,
                ),
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        // The review is in progress: the repository's marker says so until it is closed or submitted, and
        // follows its place while it is open (`panels::review::resume`).
        view.read(cx).save_resume_mark(cx);
        self.item = None;
        self.review = Some((view, sub));
        self.center = Center::Review;
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// The conversation's `Open Code`: the review of the request opens (the list's own row gives it the
    /// remote and the branches) on the Files page, on the thread's code.
    pub fn open_review_on_code(
        &mut self,
        given: ReviewTarget,
        code: gitpoulpi_app::palette::vocab::item::CodeRef,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let hosting = self.refs.read(cx).hosting().clone();
        let from_list = hosting.read(cx).ui().review_target(given.number);
        let target = from_list.unwrap_or(given);
        self.open_review(target, window, cx);
        if let Some((view, _)) = &self.review {
            view.update(cx, |v, cx| v.open_code(code, cx));
        }
    }

    /// Closes the review and goes back to the Log.
    pub fn close_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some((view, _)) = self.review.take() {
            // Closed by the reviewer: nothing to reopen.
            view.read(cx).forget_resume();
            // A review reached from the board leads back to the board.
            if let Some((board, _)) = &self.board {
                self.center = Center::Board;
                board.read(cx).focus_handle(cx).focus(window, cx);
            } else {
                self.center = Center::Log;
                self.log.read(cx).focus_handle(cx).focus(window, cx);
            }
            cx.notify();
        }
    }

    /// The open review, for tests and the commands.
    pub fn review(&self) -> Option<&Entity<ReviewView>> {
        self.review.as_ref().map(|(view, _)| view)
    }

    /// The review is on screen.
    pub fn review_is_open(&self) -> bool {
        self.center == Center::Review
    }

    /// A conversation, a review or the board is on screen: it takes the whole window below the title bar,
    /// as the terminal UI's full-window views (`RepoDialog::Review`, `RepoDialog::Board`, the item view).
    pub fn full_window(&self) -> bool {
        (self.center == Center::Item && self.item.is_some())
            || (self.center == Center::Review && self.review.is_some())
            || (self.center == Center::Board && self.board.is_some())
    }

    /// Runs a `Review:` command on the open review.
    pub(crate) fn run_review_cmd(
        &mut self,
        cmd: ReviewCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.review.as_ref().map(|(v, _)| v.clone()) {
            Some(view) => {
                view.update(cx, |v, cx| v.run_cmd(cmd, window, cx));
            }
            None => self.say(msg::review_view::WHY_NO_VIEW.get(), cx),
        }
    }
}

impl Workspace {
    /// The window shows the repository: the review its tab was left on reopens once the request list knows
    /// the request (the terminal UI's `review_resume_tick`), and its page and file come back once it is read.
    /// A request merged, closed or unlinked meanwhile leaves no broken view, only a status line. The wait is
    /// given up after `review_resume::WAIT` (the marker stays for the next start), or when the reviewer opens
    /// something else first.
    pub(super) fn start_review_resume(&mut self, cx: &mut Context<Self>) {
        let root = self.backend.repo_root();
        let Some(mark) = gitpoulpi_link::review_resume::repo_mark(&root) else {
            return;
        };
        let since = std::time::Instant::now();
        // Each time the sidebar's request list changes (read from the host, refreshed), one more look.
        let hosting = self.refs.read(cx).hosting().clone();
        self._review_resume = Some(cx.observe(&hosting, move |ws, _, cx| {
            if ws._review_resume.is_some() && ws.review_resume_step(&mark, since, cx) {
                ws._review_resume = None;
            }
        }));
    }

    /// One look at the request list for the saved review; `true` when the wait is over.
    fn review_resume_step(
        &mut self,
        mark: &gitpoulpi_session::ReviewResume,
        since: std::time::Instant,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.review.is_some()
            || self.center != Center::Log
            || since.elapsed() > gitpoulpi_link::review_resume::WAIT
        {
            return true;
        }
        let hosting = self.refs.read(cx).hosting().clone();
        let (target, ready) = {
            let ui = hosting.read(cx).ui();
            let target = ui.review_target(mark.number);
            let ready = target.is_some() || (ui.linked_snapshot().is_some() && !ui.busy());
            (target, ready)
        };
        if !ready {
            return false;
        }
        let target =
            target.filter(|t| t.project == mark.project && t.integration.id == mark.integration);
        let Some(target) = target else {
            // Merged, closed or unlinked meanwhile: no broken view.
            gitpoulpi_link::review_resume::clear_repo_mark(&self.backend.repo_root());
            self.say(
                msg::review_view::resume_gone(format!("{} {}", mark.label, mark.title)),
                cx,
            );
            return true;
        };
        let pos = mark.pos.clone();
        let me = cx.entity().downgrade();
        let window = self.window;
        cx.defer(move |cx| {
            let _ = window.update(cx, |_, window, cx| {
                let _ = me.update(cx, |ws, cx| {
                    ws.open_review(target, window, cx);
                    if let Some((view, _)) = &ws.review {
                        view.update(cx, |v, cx| v.restore_position(pos, cx));
                    }
                });
            });
        });
        true
    }
}
