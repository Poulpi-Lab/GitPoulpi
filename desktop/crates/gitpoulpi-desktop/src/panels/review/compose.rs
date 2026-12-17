//! Writing in the review: the composer for a comment on code (pending), a reply and a conversation
//! comment (both posted at once), an edit of a pending comment or of a suggestion, and the Finish review
//! panel (the summary, the verdict, send). Discarding the pending review asks first.

use gitpoulpi_hosting::{PendingComment, ReviewEvent, ReviewSubmission};
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::{Context, Focusable as _, Window};

use super::model::{self, NoteKind};
use super::worker::Call;
use super::{Compose, ReviewView, ReviewViewEvent};

impl ReviewView {
    fn focus_composer(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.composer.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    /// Types into the composer (tests, and a template).
    pub fn set_composer_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |c, cx| c.set_value(text.to_string(), window, cx));
    }

    pub(super) fn open_composer(
        &mut self,
        mode: Compose,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.compose = Some(mode);
        self.compose_initial = text.to_string();
        self.finish_note = None;
        self.dismiss_write(cx);
        self.set_composer_text(text, window, cx);
        self.focus_composer(window, cx);
        cx.notify();
    }

    /// `c`: a comment on the cursor line or the selected lines; it joins the pending review.
    pub fn start_comment(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(path), Some(anchor)) =
            (self.current_path(cx), self.diff.read(cx).review_anchor())
        else {
            return self.say(msg::WHY_NOT_ON_CODE.get(), cx);
        };
        self.open_composer(Compose::Line { path, anchor }, "", window, cx);
    }

    /// `Shift+C`: a comment of the conversation, posted at once.
    pub fn start_conversation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.loaded.is_none() {
            return self.say(msg::NOT_LOADED.get(), cx);
        }
        self.open_composer(Compose::Conversation, "", window, cx);
    }

    /// `r`: a reply to the selected thread, posted at once.
    pub fn start_reply(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(NoteKind::Thread(ix)) = self.note else {
            return self.say(msg::WHY_NOT_ON_THREAD.get(), cx);
        };
        let Some(t) = self.loaded.as_ref().and_then(|l| l.host.threads.get(ix)) else {
            return;
        };
        let who = t
            .comments
            .last()
            .map(|c| c.author.clone())
            .unwrap_or_default();
        let thread = t.id.clone();
        self.open_composer(Compose::Reply { thread, who }, "", window, cx);
    }

    /// `e`: changes the selected pending comment, or the words of the selected suggestion.
    pub fn start_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.note {
            Some(NoteKind::Pending(ix)) => {
                let Some(body) = self.draft.comments.get(ix).map(|c| c.body.clone()) else {
                    return;
                };
                self.open_composer(Compose::EditPending(ix), &body, window, cx);
            }
            Some(NoteKind::Suggestion(ix)) => {
                let Some(body) = self.ai.items.get(ix).map(|i| i.body.clone()) else {
                    return;
                };
                self.open_composer(Compose::EditSuggestion(ix), &body, window, cx);
            }
            _ => self.say(msg::WHY_NOT_ON_PENDING.get(), cx),
        }
    }

    /// `f`: the Finish review panel.
    pub fn start_finish(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(loaded) = self.loaded.as_ref() else {
            return self.say(msg::NOT_LOADED.get(), cx);
        };
        if !loaded.host.detail.capabilities.review {
            return self.say(msg::WHY_NO_REVIEW.get(), cx);
        }
        if !loaded.host.detail.capabilities.allows(self.verdict) {
            self.verdict = ReviewEvent::Comment;
        }
        self.finish_error = None;
        self.verdict_open = false;
        self.finish_mode = super::SummaryMode::Write;
        self.open_composer(Compose::Finish, "", window, cx);
    }

    /// Chooses the verdict of the review being finished.
    pub fn set_verdict(&mut self, event: ReviewEvent, cx: &mut Context<Self>) {
        let allowed = self
            .loaded
            .as_ref()
            .is_some_and(|l| l.host.detail.capabilities.allows(event));
        if allowed {
            self.verdict = event;
            cx.notify();
        }
    }

    /// Esc, the cross and Cancel of the box: text that differs from what the box opened with asks first
    /// (the terminal's `ComposeBox::request_close` with `Guard::ConfirmWhenDirty`), else the box closes.
    pub fn cancel_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let dirty =
            self.compose.is_some() && self.composer_text(cx).trim() != self.compose_initial.trim();
        if !dirty {
            return self.close_compose(window, cx);
        }
        let me = cx.entity().downgrade();
        crate::dialogs::ask_discard(window, cx, move |window, cx| {
            let _ = me.update(cx, |this, cx| this.close_compose(window, cx));
        });
    }

    /// Closes the box and throws its text away.
    pub fn close_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compose = None;
        self.dismiss_write(cx);
        self.set_composer_text("", window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Whether the composer's text may be sent now, else why not.
    pub fn send_blocked(&self, cx: &gpui_kit::App) -> Option<&'static str> {
        let empty = self.composer_text(cx).trim().is_empty();
        match self.compose {
            None => Some(gitpoulpi_i18n::msg::desktop::REVIEW_NO_COMPOSER.get()),
            Some(Compose::Finish) => {
                (empty && self.draft.comments.is_empty() && self.verdict != ReviewEvent::Approve)
                    .then_some(msg::NOTHING_TO_SUBMIT.get())
            }
            Some(_) => empty.then_some(msg::NOTHING_TO_SUBMIT.get()),
        }
    }

    /// Sends what the composer holds, as the mode says: a pending comment is only kept; a reply, a
    /// conversation comment and the review itself go to the host at once (nothing is journaled).
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = self.send_blocked(cx) {
            return self.say(why, cx);
        }
        let body = self.composer_text(cx).trim().to_string();
        match self.compose.clone() {
            Some(Compose::Line { path, anchor }) => {
                let ranges = self
                    .loaded
                    .as_ref()
                    .is_some_and(|l| l.host.detail.capabilities.line_ranges);
                if anchor.start_line.is_some() && !ranges {
                    return self.say(msg::NO_RANGES.get(), cx);
                }
                let previous = self.loaded.as_ref().and_then(|l| {
                    l.diffs
                        .iter()
                        .find(|d| d.diff.path.to_string_lossy() == path)
                        .and_then(|d| d.previous_path.clone())
                });
                self.draft.comments.push(model::draft_of(&PendingComment {
                    path,
                    previous_path: previous,
                    line: anchor.line,
                    side: anchor.side,
                    start_line: anchor.start_line,
                    other_line: anchor.other_line,
                    body,
                }));
                self.save();
                let n = self.draft.comments.len() as u64;
                self.finish_compose(window, cx);
                self.say(msg::pending_added(n), cx);
            }
            Some(Compose::EditPending(ix)) => {
                if let Some(c) = self.draft.comments.get_mut(ix) {
                    c.body = body;
                }
                self.save();
                self.finish_compose(window, cx);
                self.say(msg::PENDING_EDITED.get(), cx);
            }
            Some(Compose::EditSuggestion(ix)) => {
                self.accept_at(ix, Some(&body), cx);
                self.finish_compose(window, cx);
            }
            Some(Compose::DraftText) => {
                self.ai.set_body(&body);
                self.save();
                self.finish_compose(window, cx);
                self.say(gitpoulpi_i18n::msg::review_ai::DRAFT_TEXT_SAVED.get(), cx);
            }
            Some(Compose::Reply { thread, .. }) => {
                self.send_call(
                    Call::Reply {
                        thread_id: thread,
                        body,
                    },
                    cx,
                );
                self.focus.focus(window, cx);
            }
            Some(Compose::Conversation) => {
                self.send_call(Call::Post { body }, cx);
                self.focus.focus(window, cx);
            }
            Some(Compose::Finish) => {
                let Some(loaded) = self.loaded.as_ref() else {
                    return;
                };
                let review = ReviewSubmission {
                    event: self.verdict,
                    body,
                    comments: self.draft.comments.iter().map(model::pending_of).collect(),
                    head_sha: Some(loaded.host.detail.head_sha.clone()).filter(|s| !s.is_empty()),
                    votes: Vec::new(),
                };
                self.finish_error = None;
                self.send_call(Call::Submit(review), cx);
            }
            None => {}
        }
    }

    fn finish_compose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.compose = None;
        self.dismiss_write(cx);
        self.set_composer_text("", window, cx);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Throws the pending comments away, after asking (they are only kept here, so nothing on the host
    /// changes, and there is no taking it back).
    pub fn discard_review(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.draft.comments.len() as u64;
        if n == 0 {
            return self.say(msg::WHY_NO_PENDING.get(), cx);
        }
        use crate::dialogs::{self, Choice, Spec};
        let me = cx.entity().downgrade();
        let spec = Spec {
            title: msg::CONFIRM_TITLE.get().to_string(),
            lines: vec![msg::discard_prompt(n)],
            choices: vec![
                Choice::destructive(msg::DISCARD_YES.get().to_string()),
                Choice::new(msg::KEEP.get()),
            ],
            hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
                .get()
                .to_string(),
            // A destructive answer is never the default: a stray Enter answers nothing.
            highlight_first: false,
            yes_no_keys: true,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    let _ = me.update(cx, |this, cx| this.confirm_discard(cx));
                }
            },
            || {},
        );
    }

    fn confirm_discard(&mut self, cx: &mut Context<Self>) {
        self.draft.comments.clear();
        self.note = None;
        self.save();
        cx.emit(ReviewViewEvent::Say(msg::DISCARDED.get().to_string()));
        cx.notify();
    }
}
