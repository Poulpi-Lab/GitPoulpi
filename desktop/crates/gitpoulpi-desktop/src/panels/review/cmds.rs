//! The review's commands: what the palette needs to gray a row out ([`ReviewAvail`], and the shared
//! `ReviewCmd::unavailable` says why) and what running each does. A row this view does not run (the
//! Commits page, a new AI run) is not mapped by `review_ops`, so
//! the dispatcher answers "not available yet" for it.

use gitpoulpi_app::palette::vocab::review::{ReviewAvail, ReviewCmd, Tab};
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::{App, ClipboardItem, Context, Window};

use super::model::NoteKind;
use super::{extra, ReviewView, ReviewViewEvent};
use crate::meta::MetaField;

impl ReviewView {
    /// What the palette needs to know to gray a `Review:` command out.
    pub fn avail(&self, cx: &App) -> ReviewAvail {
        let loaded = self.loaded.is_some();
        let diff = self.diff.read(cx);
        let note = self.note;
        let on_thread = matches!(note, Some(NoteKind::Thread(_)));
        let can_resolve = match (note, self.loaded.as_ref()) {
            (Some(NoteKind::Thread(i)), Some(l)) => {
                l.host.detail.capabilities.resolve
                    && l.host.threads.get(i).is_some_and(|t| t.resolvable)
            }
            _ => false,
        };
        let suggestions = self.ai.items.len();
        let on_overview_list = self.tab == Tab::Overview && suggestions > 0;
        ReviewAvail {
            tab: self.tab,
            loaded,
            diff_ready: !self.files.is_empty(),
            on_code: self.tab == Tab::Files && diff.review_anchor().is_some(),
            on_thread,
            can_resolve,
            on_pending: matches!(note, Some(NoteKind::Pending(_))),
            pending: self.draft.comments.len(),
            can_edit_meta: self.can_edit_meta(),
            assignment_blocked: self.assignment_blocked(),
            patch_sets: self.has_patch_sets(),
            can_submit: self
                .loaded
                .as_ref()
                .is_some_and(|l| l.host.detail.can_submit),
            can_abandon: self
                .loaded
                .as_ref()
                .is_some_and(|l| l.host.detail.can_abandon),
            busy: self.calling,
            // The suggestions an earlier run left in the draft can be decided with AI off; a new run needs it on.
            ai: self.ai_on() || suggestions > 0,
            ai_running: self.ai_run.is_some(),
            ai_ready: loaded && !self.files.is_empty(),
            suggestions,
            on_suggestion: matches!(note, Some(NoteKind::Suggestion(_))) || on_overview_list,
            has_summary: !self.ai.summary.trim().is_empty(),
            has_draft: self.has_ai_draft(),
            can_return: self.can_return(),
        }
    }

    /// Whether this view runs `cmd` (the rest answer "not available yet").
    pub fn implements(cmd: ReviewCmd) -> bool {
        use ReviewCmd as C;
        matches!(
            cmd,
            C::TabOverview
                | C::TabFiles
                | C::TabCommits
                | C::BackToComment
                | C::SubmitChange
                | C::AbandonChange
                | C::ChooseEncoding
                | C::AddComment
                | C::ConversationComment
                | C::Reply
                | C::ToggleResolve
                | C::ToggleThread
                | C::EditPending
                | C::DeletePending
                | C::ToggleViewed
                | C::NextFile
                | C::PrevFile
                | C::FinishReview
                | C::DiscardReview
                | C::Refresh
                | C::OpenBrowser
                | C::Checkout
                | C::Close
                | C::AcceptSuggestion
                | C::EditSuggestion
                | C::DismissSuggestion
                | C::AcceptAllSuggestions
                | C::DismissAllSuggestions
                | C::ToggleLayout
                | C::ToggleHunksOnly
                | C::ScrollLeft
                | C::ScrollRight
                | C::ToggleMinimap
                | C::ToggleWhitespace
                | C::ToggleIgnoreWhitespace
                | C::ToggleWrap
                | C::NextHunk
                | C::PrevHunk
                | C::CopyText
                | C::EditAssignees
                | C::EditReviewers
                | C::EditLabels
                | C::SetMilestone
                | C::PickPatchSet
                | C::ComparePatchSet
        ) || (cfg!(feature = "ai")
            && matches!(
                cmd,
                C::SuggestReview | C::UseSummary | C::UseDraft | C::EditDraftText | C::DiscardDraft
            ))
    }

    /// Runs a `Review:` command. `false` for one this view does not implement.
    pub fn run_cmd(&mut self, cmd: ReviewCmd, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use ReviewCmd as C;
        if !Self::implements(cmd) {
            return false;
        }
        // The palette grays a row out with the shared reason; a key reaches here regardless.
        if let Some(why) = cmd.unavailable(Some(self.avail(cx))) {
            self.say(why, cx);
            return true;
        }
        match cmd {
            C::TabOverview => self.set_tab(Tab::Overview, cx),
            C::TabFiles => self.set_tab(Tab::Files, cx),
            C::TabCommits => self.set_tab(Tab::Commits, cx),
            C::BackToComment => self.back_to_comment(cx),
            C::SubmitChange => self.ask_change(extra::Change::Submit, window, cx),
            C::AbandonChange => self.ask_change(extra::Change::Abandon, window, cx),
            C::ChooseEncoding => self.choose_encoding(window, cx),
            C::AddComment => self.start_comment(window, cx),
            C::ConversationComment => self.start_conversation(window, cx),
            C::Reply => self.start_reply(window, cx),
            C::ToggleResolve => self.toggle_resolve(cx),
            C::ToggleThread => self.toggle_fold(cx),
            C::EditPending | C::EditSuggestion => self.start_edit(window, cx),
            C::DeletePending => self.delete_pending(cx),
            C::ToggleViewed => self.toggle_viewed(cx),
            C::NextFile => self.step_file(1, cx),
            C::PrevFile => self.step_file(-1, cx),
            C::FinishReview => self.start_finish(window, cx),
            C::DiscardReview => self.discard_review(window, cx),
            C::Refresh => self.refresh(cx),
            C::OpenBrowser => self.open_browser(cx),
            C::Checkout => cx.emit(ReviewViewEvent::Checkout(self.target.number)),
            C::Close => cx.emit(ReviewViewEvent::Close),
            C::AcceptSuggestion => self.accept_suggestion(cx),
            C::DismissSuggestion => self.dismiss_suggestion(cx),
            C::AcceptAllSuggestions => self.accept_all_suggestions(cx),
            C::DismissAllSuggestions => self.dismiss_all_suggestions(cx),
            C::ToggleLayout => self.diff.update(cx, |d, cx| d.toggle_layout(cx)),
            C::ToggleWhitespace => self.diff.update(cx, |d, cx| d.toggle_whitespace(cx)),
            C::ToggleIgnoreWhitespace => {
                self.diff.update(cx, |d, cx| d.toggle_ignore_whitespace(cx))
            }
            C::ToggleWrap => self.diff.update(cx, |d, cx| d.toggle_wrap(cx)),
            C::ToggleHunksOnly => self.diff.update(cx, |d, cx| d.toggle_hunks_only(cx)),
            C::ScrollLeft => self.diff.update(cx, |d, cx| d.scroll_x(-64.0, cx)),
            C::ScrollRight => self.diff.update(cx, |d, cx| d.scroll_x(64.0, cx)),
            C::ToggleMinimap => {
                // The settings re-read every window, which cannot happen while this one is updating.
                cx.defer(|cx| {
                    let next = !crate::prefs::PrefsStore::get(cx).ui().minimap;
                    if let Err(why) = crate::prefs::PrefsStore::set_setting(
                        cx,
                        "desktop.ui.minimap",
                        &next.to_string(),
                    ) {
                        crate::commands::status::set(cx, format!("ui.minimap: {why}"));
                    }
                });
            }
            C::CopyText => self.copy_text(cx),
            C::EditAssignees => self.edit_meta(MetaField::Assignees, window, cx),
            C::EditReviewers => self.edit_meta(MetaField::Reviewers, window, cx),
            C::EditLabels => self.edit_meta(MetaField::Labels, window, cx),
            C::SetMilestone => self.edit_meta(MetaField::Milestone, window, cx),
            C::PickPatchSet => self.open_patch_sets(window, cx),
            C::ComparePatchSet => self.open_compare(window, cx),
            C::SuggestReview => self.suggest_review(window, cx),
            C::UseSummary => self.use_ai_summary(window, cx),
            C::UseDraft => self.use_draft(window, cx),
            C::EditDraftText => self.edit_draft_text(window, cx),
            C::DiscardDraft => self.discard_draft(cx),
            _ => return false,
        }
        true
    }

    pub fn set_tab(&mut self, tab: Tab, cx: &mut Context<Self>) {
        // Leaving the code a comment opened: the way back is spent.
        if tab != Tab::Files {
            self.goto = None;
            self.ov_return = None;
        }
        if self.tab != tab {
            self.tab = tab;
            self.ensure_commits(cx);
            cx.notify();
        }
    }

    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.load_rx.is_some() {
            return;
        }
        self.load();
        self.conversation.update(cx, |c, cx| c.reload(cx));
        self.say(msg::REFRESHING.get(), cx);
        cx.notify();
    }

    pub fn open_browser(&mut self, cx: &mut Context<Self>) {
        let url = self.target.web_url.clone();
        if url.is_empty() {
            return self.say(gitpoulpi_i18n::msg::item_view::WHY_NO_URL.get(), cx);
        }
        cx.open_url(&url);
        self.say(msg::opened_in_browser(&self.target.iid_label), cx);
    }

    /// Ctrl+C: the selected text of the diff, else the line under the cursor.
    fn copy_text(&mut self, cx: &mut Context<Self>) {
        let what = self.diff.read(cx).yank_what();
        match self.diff.read(cx).copy_text(what) {
            Ok((noun, text)) => {
                let preview: String = text.chars().take(24).collect();
                cx.write_to_clipboard(ClipboardItem::new_string(text));
                self.say(gitpoulpi_i18n::msg::input::copied(noun, preview), cx);
            }
            Err(why) => self.say(why, cx),
        }
    }
}
