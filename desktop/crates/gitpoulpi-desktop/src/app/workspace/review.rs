//! The review in the window: opening the review of a request in the centre in place of the Log (from a
//! request's menu, Enter on its row, the conversation's palette or `Hosting: Review Request`), closing it,
//! and the `Review:` commands. The view is `panels::review`.

use gitpoulpi_app::palette::vocab::review::ReviewCmd;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::review_model::{DraftStore, ReviewTarget};
use gpui_kit::{AppContext as _, Context, Entity, Focusable as _, Window};

use super::{Center, Workspace};
use crate::hosting::HostingAct;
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
            self.say(crate::strings::CLOSE_THE_VIEW_FIRST, cx);
            return;
        }
        let factory = self.refs.read(cx).hosting().read(cx).ui().factory();
        let store = match target.repo_root.clone() {
            Some(root) => DraftStore::Repo(root),
            None => DraftStore::Remote(None),
        };
        let view = cx.new(|cx| ReviewView::new(target, factory, store, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &ReviewViewEvent, window, cx| match ev {
                ReviewViewEvent::Close => this.close_review(window, cx),
                ReviewViewEvent::Say(text) => this.say(text.clone(), cx),
                ReviewViewEvent::Checkout(number) => this.run_hosting_act(
                    HostingAct::CheckoutPullRequest { number: *number },
                    window,
                    cx,
                ),
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.item = None;
        self.review = Some((view, sub));
        self.center = Center::Review;
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Closes the review and goes back to the Log.
    pub fn close_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.review.take().is_some() {
            self.center = Center::Log;
            self.log.read(cx).focus_handle(cx).focus(window, cx);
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
