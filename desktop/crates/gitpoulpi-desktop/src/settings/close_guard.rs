//! The Settings close guard, as the terminal UI's (`preferences/close_guard.rs`): closing the screen (Esc,
//! the cross) asks first when something would be lost or left half done, most costly first:
//!
//! * the Workflow draft was edited and not saved,
//! * the commit template was edited and not saved,
//! * the repository's SSH & credentials page was edited and not saved,
//! * a profile has no author email (a warning, not lost work).
//!
//! The question: [Go to it] shows the page (and the profile), [Discard and close] (or [Close anyway] for a
//! warning) closes, [Cancel] (Esc) keeps Settings as it is. [`may_close`] returns `false` (the panel stays)
//! while it asks. The terminal UI's fifth case, an open sequence proposal of the AI, needs no entry here:
//! the proposal is a dialog of its own over Settings and asks before it drops its text.

use gitpoulpi_app::settings::Page;
use gitpoulpi_i18n::msg::settings_screen as screen;
use gpui_kit::{App, Window};

use super::lists::ListKind;
use super::view::{current, SettingsView};
use crate::dialogs::{self, Choice, Spec};

/// What stops Settings from closing quietly (the terminal UI's `CloseIssue`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseIssue {
    Workflow,
    Template,
    RepoAuth,
    /// The profile at this index has no author email.
    Profile(usize),
}

impl CloseIssue {
    /// Unsaved work (discarding loses it) as opposed to a warning.
    fn loses_work(self) -> bool {
        !matches!(self, CloseIssue::Profile(_))
    }

    fn body(self) -> &'static str {
        match self {
            CloseIssue::Workflow => screen::CLOSE_WORKFLOW.get(),
            CloseIssue::Template => screen::CLOSE_TEMPLATE.get(),
            CloseIssue::RepoAuth => gitpoulpi_i18n::msg::repo_auth::CLOSE_BODY.get(),
            CloseIssue::Profile(_) => screen::CLOSE_PROFILE.get(),
        }
    }

    fn page(self) -> Page {
        match self {
            CloseIssue::Workflow => Page::Workflow,
            CloseIssue::Template => Page::CommitTemplate,
            CloseIssue::RepoAuth => Page::RepoAuth,
            CloseIssue::Profile(_) => Page::Profiles,
        }
    }
}

impl SettingsView {
    /// The first thing that closing now would lose or leave undone.
    pub fn close_issue(&self, cx: &App) -> Option<CloseIssue> {
        if self.workflow_dirty(cx) {
            return Some(CloseIssue::Workflow);
        }
        if self.extras.repo.as_ref().is_some_and(|s| s.template.dirty) {
            return Some(CloseIssue::Template);
        }
        if self.extras.auth.dirty() {
            return Some(CloseIssue::RepoAuth);
        }
        crate::prefs::PrefsStore::get(cx)
            .common()
            .profiles
            .iter()
            .position(|p| p.author_email.trim().is_empty())
            .map(CloseIssue::Profile)
    }

    /// Drops the unsaved edits `issue` is about.
    fn discard(&mut self, issue: CloseIssue) {
        match issue {
            CloseIssue::Workflow => self.drop_workflow_draft(),
            CloseIssue::Template => {
                if let Some(s) = self.extras.repo.as_mut() {
                    s.follow_template(true);
                }
            }
            CloseIssue::RepoAuth => {
                let ra = &mut self.extras.auth;
                ra.draft = ra.baseline.clone();
            }
            CloseIssue::Profile(_) => {}
        }
    }
}

/// Whether Settings may close now. `false`: the question is up (or the draft is being kept).
pub fn may_close(window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return true;
    };
    let Some(issue) = view.read(cx).close_issue(cx) else {
        return true;
    };
    let leave = if issue.loses_work() {
        Choice::destructive(screen::CLOSE_DISCARD.get())
    } else {
        Choice::new(screen::CLOSE_ANYWAY.get())
    };
    let handle = window.window_handle();
    dialogs::open(
        window,
        cx,
        Spec {
            title: screen::CLOSE_TITLE.get().to_string(),
            lines: vec![issue.body().to_string()],
            choices: vec![
                Choice::new(screen::CLOSE_GO_TO.get()),
                leave,
                Choice::new(screen::CANCEL.get()),
            ],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: false,
        },
        move |ix, cx| {
            let Some(view) = current(cx) else { return };
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, window, cx| match ix {
                    0 => view.update(cx, |v, cx| {
                        v.set_page(issue.page(), window, cx);
                        if let CloseIssue::Profile(index) = issue {
                            if v.list_kind() == Some(ListKind::Profiles) {
                                v.select_list_item(index, cx);
                            }
                        }
                    }),
                    1 => {
                        view.update(cx, |v, _| v.discard(issue));
                        // The question closes itself with its choice.
                        super::view::close(window, cx);
                    }
                    _ => {}
                });
            });
        },
        || {},
    );
    false
}
