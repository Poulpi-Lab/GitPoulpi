//! What the review does with files and with the notes of a file: moving between them, the viewed marks,
//! resolving and folding threads, deleting a pending comment, accepting or dismissing the suggestions of
//! the draft, and applying what the host answered. Every one of them has a key and a palette row.

use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_link::review_model::item_to_session;
use gpui_kit::Context;

use super::model::{self, Note, NoteKind};
use super::worker::{self, Call, Done};
use super::{ReviewView, ReviewViewEvent};

impl ReviewView {
    pub(super) fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        let text = text.into();
        self.message = Some(text.clone());
        cx.emit(ReviewViewEvent::Say(text));
        cx.notify();
    }

    /// The notes of the file the diff shows, by line.
    pub fn notes(&self, cx: &gpui_kit::App) -> Vec<Note> {
        let (Some(path), Some(loaded)) = (self.current_path(cx), self.loaded.as_ref()) else {
            return Vec::new();
        };
        model::notes_for(&path, &loaded.host.threads, &self.draft, &self.ai)
    }

    pub fn selected_note(&self) -> Option<NoteKind> {
        self.note
    }

    /// Puts the keyboard on a note and shows its line in the diff.
    pub fn select_note(&mut self, kind: NoteKind, cx: &mut Context<Self>) {
        self.note = Some(kind);
        let at = self.notes(cx).into_iter().find(|n| n.kind == kind);
        if let Some(n) = at.filter(|n| n.line > 0) {
            self.diff.update(cx, |d, cx| {
                d.go_to_line(n.side, n.line, cx);
            });
        }
        cx.notify();
    }

    /// Tab / Shift+Tab: the next or previous note of the file (wraps).
    pub fn step_note(&mut self, delta: isize, cx: &mut Context<Self>) {
        let notes = self.notes(cx);
        if notes.is_empty() {
            return self.say(gitpoulpi_i18n::msg::desktop::REVIEW_NO_NOTES.get(), cx);
        }
        let at = self
            .note
            .and_then(|k| notes.iter().position(|n| n.kind == k))
            .map_or(if delta >= 0 { 0 } else { notes.len() - 1 }, |i| {
                (i as isize + delta).rem_euclid(notes.len() as isize) as usize
            });
        self.select_note(notes[at].kind, cx);
    }

    /// `]` / `[`: the next or previous file.
    pub fn step_file(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.tab == gitpoulpi_app::palette::vocab::review::Tab::Commits {
            return self.step_commit(delta, cx);
        }
        self.diff.update(cx, |d, cx| d.step(delta, cx));
    }

    /// Opens file `ix` in the diff.
    pub fn select_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        let files = self.files.clone();
        self.diff.update(cx, |d, cx| {
            d.show(files, ix, crate::panels::diff::DiffSource::Commit, cx)
        });
    }

    /// `v`: marks the file as viewed, or takes the mark back.
    pub fn toggle_viewed(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.current_path(cx) {
            self.toggle_viewed_path(&path, cx);
        }
    }

    /// The viewed mark of `path` (a click on a file's box).
    pub fn toggle_viewed_path(&mut self, path: &str, cx: &mut Context<Self>) {
        let path = path.to_string();
        if let Some(at) = self.draft.viewed.iter().position(|p| *p == path) {
            self.draft.viewed.remove(at);
        } else {
            self.draft.viewed.push(path);
        }
        self.save();
        cx.notify();
    }

    fn thread_at(&self, ix: usize) -> Option<&gitpoulpi_hosting::ReviewThread> {
        self.loaded.as_ref()?.host.threads.get(ix)
    }

    /// `x`: resolves the selected thread, or reopens it (posted at once).
    pub fn toggle_resolve(&mut self, cx: &mut Context<Self>) {
        let Some(NoteKind::Thread(ix)) = self.note else {
            return self.say(msg::WHY_NOT_ON_THREAD.get(), cx);
        };
        let allowed = self
            .loaded
            .as_ref()
            .is_some_and(|l| l.host.detail.capabilities.resolve);
        let Some(t) = self.thread_at(ix).filter(|t| t.resolvable && allowed) else {
            return self.say(msg::WHY_NO_RESOLVE.get(), cx);
        };
        let call = Call::Resolve {
            thread_id: t.id.clone(),
            resolved: !t.resolved,
        };
        self.send_call(call, cx);
    }

    /// `z`: folds the selected thread to its first comment, or opens it again.
    pub fn toggle_fold(&mut self, cx: &mut Context<Self>) {
        let Some(NoteKind::Thread(ix)) = self.note else {
            return self.say(msg::WHY_NOT_ON_THREAD.get(), cx);
        };
        if let Some(id) = self.thread_at(ix).map(|t| t.id.clone()) {
            if !self.folded.remove(&id) {
                self.folded.insert(id);
            }
        }
        cx.notify();
    }

    pub fn is_folded(&self, thread_id: &str) -> bool {
        self.folded.contains(thread_id)
    }

    /// `d`: deletes the selected pending comment (it is only kept here; nothing was sent).
    pub fn delete_pending(&mut self, cx: &mut Context<Self>) {
        let Some(NoteKind::Pending(ix)) = self.note else {
            return self.say(msg::WHY_NOT_ON_PENDING.get(), cx);
        };
        if ix < self.draft.comments.len() {
            self.draft.comments.remove(ix);
        }
        self.note = None;
        self.save();
        let n = self.draft.comments.len() as u64;
        self.say(msg::pending_deleted(n), cx);
        cx.notify();
    }

    /// Sends a call to the host; two never overlap.
    pub(super) fn send_call(&mut self, call: Call, cx: &mut Context<Self>) {
        if self.calling {
            return self.say(msg::BUSY_CALL.get(), cx);
        }
        self.calling = true;
        self.call_rx = Some(worker::call(
            self.factory.clone(),
            self.target.clone(),
            call,
        ));
        self.say(msg::SENDING.get(), cx);
        cx.notify();
    }

    /// What the host answered to a call.
    pub(super) fn apply(&mut self, done: Done, cx: &mut Context<Self>) {
        match done {
            Done::Reply { thread_id, comment } => {
                if let Some(t) = self
                    .loaded
                    .as_mut()
                    .and_then(|l| l.host.threads.iter_mut().find(|t| t.id == thread_id))
                {
                    t.comments.push(comment);
                }
                self.compose = None;
                self.dismiss_write(cx);
                self.say(msg::REPLY_POSTED.get(), cx);
            }
            Done::Resolved {
                thread_id,
                resolved,
            } => {
                if let Some(t) = self
                    .loaded
                    .as_mut()
                    .and_then(|l| l.host.threads.iter_mut().find(|t| t.id == thread_id))
                {
                    t.resolved = resolved;
                }
                // Resolving folds the thread to one line, reopening unfolds it (the terminal UI's).
                if resolved {
                    self.folded.insert(thread_id.clone());
                } else {
                    self.folded.remove(&thread_id);
                }
                self.say(
                    if resolved {
                        msg::THREAD_RESOLVED.get()
                    } else {
                        msg::THREAD_REOPENED.get()
                    },
                    cx,
                );
            }
            Done::Submitted(outcome) => {
                // Sent: nothing to come back to. The comments are the host's now; read them again.
                self.over();
                self.draft.comments.clear();
                self.ai.clear();
                self.compose = None;
                self.dismiss_write(cx);
                self.save();
                self.load();
                // The review is an entry of the conversation now.
                self.conversation.update(cx, |c, cx| c.reload(cx));
                self.say(msg::review_submitted(outcome.comments as u64), cx);
            }
            Done::ChangeSubmitted | Done::ChangeAbandoned => {
                self.over();
                let id = self.target.iid_label.clone();
                self.say(
                    if matches!(done, Done::ChangeSubmitted) {
                        msg::change_submitted(&id)
                    } else {
                        msg::change_abandoned(&id)
                    },
                    cx,
                );
                self.load();
                // The host changed the request: the lists of requests are out of date.
                cx.emit(ReviewViewEvent::MetaSaved);
            }
            Done::Posted => {
                self.compose = None;
                self.dismiss_write(cx);
                self.load();
                self.conversation.update(cx, |c, cx| c.reload(cx));
                self.say(msg::REPLY_POSTED.get(), cx);
            }
        }
    }

    // -- the suggestions of the draft ------------------------------------------------------------------

    /// The suggestion the keys act on: the selected one, else (on the Overview) the first of the list.
    fn suggestion_ix(&self) -> Option<usize> {
        match self.note {
            Some(NoteKind::Suggestion(i)) => Some(i),
            _ if self.tab == gitpoulpi_app::palette::vocab::review::Tab::Overview => {
                (!self.ai.items.is_empty()).then_some(0)
            }
            _ => None,
        }
    }

    /// `y`: the selected suggestion becomes a pending comment.
    pub fn accept_suggestion(&mut self, cx: &mut Context<Self>) {
        match self.suggestion_ix() {
            Some(i) => self.accept_at(i, None, cx),
            None => self.say(gitpoulpi_i18n::msg::review_ai::WHY_NO_SUGGESTION.get(), cx),
        }
    }

    /// Accepts suggestion `i`, with `words` instead of the model's when given.
    pub(super) fn accept_at(&mut self, i: usize, words: Option<&str>, cx: &mut Context<Self>) {
        let Some(item) = self.ai.items.get(i).cloned() else {
            return;
        };
        let Some(comment) = model::accepted(&item_to_session(&item), words) else {
            return self.say(msg::thread_not_in_diff(&item.path), cx);
        };
        self.draft.comments.push(comment);
        self.ai.dismiss(i);
        self.note = None;
        self.save();
        let n = self.draft.comments.len() as u64;
        self.say(msg::pending_added(n), cx);
        cx.notify();
    }

    /// `n`: dismisses the selected suggestion.
    pub fn dismiss_suggestion(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.suggestion_ix() else {
            return self.say(gitpoulpi_i18n::msg::review_ai::WHY_NO_SUGGESTION.get(), cx);
        };
        self.ai.dismiss(i);
        self.note = None;
        self.save();
        cx.notify();
    }

    /// A suggestion's own Dismiss (the Overview's ✦ block).
    pub fn dismiss_at(&mut self, i: usize, cx: &mut Context<Self>) {
        if i >= self.ai.items.len() {
            return;
        }
        self.ai.dismiss(i);
        self.note = None;
        self.save();
        cx.notify();
    }

    /// A suggestion's own Edit: its words in the box, accepted with the change on save.
    pub fn edit_suggestion_at(
        &mut self,
        i: usize,
        window: &mut gpui_kit::Window,
        cx: &mut Context<Self>,
    ) {
        let Some(body) = self.ai.items.get(i).map(|s| s.body.clone()) else {
            return;
        };
        self.open_composer(super::Compose::EditSuggestion(i), &body, window, cx);
    }

    /// `Shift+A`: every suggestion that has a place becomes a pending comment.
    pub fn accept_all_suggestions(&mut self, cx: &mut Context<Self>) {
        if self.ai.items.is_empty() {
            return self.say(gitpoulpi_i18n::msg::review_ai::WHY_NO_SUGGESTION.get(), cx);
        }
        let items = std::mem::take(&mut self.ai.items);
        let mut left = Vec::new();
        for item in items {
            match model::accepted(&item_to_session(&item), None) {
                Some(c) => self.draft.comments.push(c),
                None => left.push(item),
            }
        }
        self.ai.items = left;
        self.note = None;
        self.save();
        let n = self.draft.comments.len() as u64;
        self.say(msg::pending_added(n), cx);
        cx.notify();
    }

    /// `Shift+N`: dismisses every suggestion.
    pub fn dismiss_all_suggestions(&mut self, cx: &mut Context<Self>) {
        if self.ai.items.is_empty() {
            return self.say(gitpoulpi_i18n::msg::review_ai::WHY_NO_SUGGESTION.get(), cx);
        }
        self.ai.items.clear();
        self.note = None;
        self.save();
        cx.notify();
    }
}
