//! The rest of the review's commands: the Commits page (the request's commits, newest first, and what the
//! selected one changed), the way back to the comment of the Overview the code was opened from, the
//! Gerrit "Submit" and "Abandon" (asked first: outward, nothing in GitPoulpi undoes them) and the encoding
//! choice (which needs a clone: a review read through the host's API says so).
//!
//! The commits and a commit's diff come from the host's API, like the rest of the review; a host that
//! cannot list the commits still gets the Files page and says so on this one.

use crate::zoom::zpx;
use std::collections::HashMap;
use std::sync::{mpsc, Arc};

use gitpoulpi_app::palette::vocab::review::Tab;
use gitpoulpi_core::domain::FileDiff;
use gitpoulpi_hosting::review::ApiCommit;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    ScrollHandle, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::worker::{self, Call};
use super::{Phase, ReviewView};
use crate::dialogs::{self, Choice, Spec};
use crate::panels::diff::DiffSource;
use crate::theme::Skin;

/// A commit's id and what it changed, as the reading thread sends it.
type DiffAnswer = (
    String,
    Result<Vec<gitpoulpi_hosting::review::ApiFileDiff>, String>,
);

/// What the Commits page knows.
#[derive(Default)]
pub(super) struct CommitsState {
    /// The request's commits, newest first (`None`: not read yet).
    list: Option<Vec<ApiCommit>>,
    err: Option<String>,
    rx: Option<mpsc::Receiver<Result<Vec<ApiCommit>, String>>>,
    pub(super) sel: usize,
    /// What each commit changed, by id, once read.
    diffs: HashMap<String, Arc<Vec<FileDiff>>>,
    diff_rx: Option<mpsc::Receiver<DiffAnswer>>,
    diff_err: Option<String>,
    /// The commit the second diff pane shows now.
    shown: Option<String>,
    scroll: ScrollHandle,
}

/// What a Gerrit change command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Submit,
    Abandon,
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

impl ReviewView {
    // ---- the Commits page ------------------------------------------------------------------------------

    /// The request's commits, newest first, once they are read.
    pub fn commit_list(&self) -> Option<&[ApiCommit]> {
        self.commits.list.as_deref()
    }

    /// The commit the Commits page has selected.
    pub fn commit_selected(&self) -> usize {
        self.commits.sel
    }

    /// Why the Commits page has no list, when it has none.
    pub fn commits_error(&self) -> Option<&str> {
        self.commits.err.as_deref()
    }

    /// The commit whose diff the page shows now.
    pub fn commit_shown(&self) -> Option<&str> {
        self.commits.shown.as_deref()
    }

    /// The Commits page's diff pane (what the selected commit changed).
    pub fn commit_pane(&self) -> &gpui_kit::Entity<crate::panels::diff::DiffPane> {
        &self.commit_diff
    }

    /// Compared with an older patch set the Commits page shows the head one alone, whose diff is the
    /// difference between the two.
    fn comparing(&self) -> bool {
        self.target.compare_patch_set.is_some()
    }

    /// Forgets what was read (the request is read again).
    pub(super) fn reset_commits(&mut self, cx: &mut Context<Self>) {
        let sel = self.commits.sel;
        self.commits = CommitsState {
            sel,
            ..CommitsState::default()
        };
        if self.tab == Tab::Commits {
            self.ensure_commits(cx);
        }
    }

    /// Starts reading what the open Commits page needs: the list, then the selected commit's diff.
    pub(super) fn ensure_commits(&mut self, cx: &mut Context<Self>) {
        if self.tab != Tab::Commits || self.phase != Phase::Ready {
            return;
        }
        if self.commits.list.is_none() {
            if self.commits.rx.is_none() && self.commits.err.is_none() {
                self.commits.rx = Some(worker::commits(self.factory.clone(), self.target.clone()));
            }
            return;
        }
        self.ensure_commit_diff(cx);
    }

    fn ensure_commit_diff(&mut self, cx: &mut Context<Self>) {
        if self.comparing() {
            if self.commits.shown.as_deref() != Some("compare") {
                self.commits.shown = Some("compare".to_string());
                let files = self.files.clone();
                let at = self.loaded.as_ref().map(|l| l.host.detail.head_sha.clone());
                self.commit_diff.update(cx, |d, cx| {
                    d.read_whole_from_owner(at, cx);
                    d.show(files, 0, DiffSource::Commit, cx)
                });
            }
            return;
        }
        let Some(sha) = self
            .commits
            .list
            .as_ref()
            .and_then(|l| l.get(self.commits.sel))
            .map(|c| c.sha.clone())
        else {
            return;
        };
        if self.commits.shown.as_deref() == Some(sha.as_str()) {
            return;
        }
        if let Some(files) = self.commits.diffs.get(&sha).cloned() {
            self.commits.shown = Some(sha.clone());
            self.commits.diff_err = None;
            // The whole-file layout reads the commit's files at the commit.
            self.commit_diff.update(cx, |d, cx| {
                d.read_whole_from_owner(Some(sha), cx);
                d.show(files, 0, DiffSource::Commit, cx)
            });
            return;
        }
        if self.commits.diff_rx.is_none() {
            self.commits.diff_err = None;
            self.commits.diff_rx = Some(worker::commit_diff(
                self.factory.clone(),
                self.target.clone(),
                sha,
            ));
        }
    }

    // ---- the whole-file layout -------------------------------------------------------------------------

    /// A pane asked for `path`'s text at `at` (the Hunks toggle off): read through the host, as the terminal
    /// UI's review without a clone does (`whole.rs`).
    pub(super) fn read_whole(&mut self, commits: bool, at: String, path: String) {
        let rx = worker::file_text(self.factory.clone(), self.target.clone(), at, path);
        self.wholes.push((commits, rx));
    }

    /// Hands each text that came to the pane that asked for it.
    pub(super) fn drain_wholes(&mut self, cx: &mut Context<Self>) {
        let mut came = Vec::new();
        self.wholes.retain(|(commits, rx)| match rx.try_recv() {
            Ok(text) => {
                came.push((*commits, text));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        for (commits, (at, path, lines)) in came {
            let pane = if commits {
                self.commit_diff.clone()
            } else {
                self.diff.clone()
            };
            pane.update(cx, |d, cx| d.give_whole(&at, &path, lines, cx));
        }
    }

    /// Takes what the Commits page's workers answered.
    pub(super) fn drain_commits(&mut self, cx: &mut Context<Self>) {
        if let Some(result) = self.commits.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.commits.rx = None;
            match result {
                // Newest first; compared with an older patch set only the head one.
                Ok(mut list) => {
                    list.reverse();
                    if self.comparing() {
                        list.truncate(1);
                    }
                    self.commits.sel = self.commits.sel.min(list.len().saturating_sub(1));
                    self.commits.list = Some(list);
                }
                Err(why) => self.commits.err = Some(why),
            }
            cx.notify();
            self.ensure_commits(cx);
        }
        if let Some((sha, result)) = self
            .commits
            .diff_rx
            .as_ref()
            .and_then(|rx| rx.try_recv().ok())
        {
            self.commits.diff_rx = None;
            match result {
                Ok(files) => {
                    let files: Vec<FileDiff> = files.into_iter().map(|f| f.diff).collect();
                    self.commits.diffs.insert(sha, Arc::new(files));
                }
                Err(why) => self.commits.diff_err = Some(why),
            }
            cx.notify();
            // The selection may have moved while it was read.
            self.ensure_commits(cx);
        }
    }

    /// Selects commit `ix` of the Commits page.
    pub fn select_commit(&mut self, ix: usize, cx: &mut Context<Self>) {
        let last = self
            .commits
            .list
            .as_ref()
            .map_or(0, |l| l.len().saturating_sub(1));
        self.commits.sel = ix.min(last);
        self.commits.diff_err = None;
        self.ensure_commits(cx);
        cx.notify();
    }

    /// `[` and `]` on the Commits page: the previous or next commit.
    pub(super) fn step_commit(&mut self, delta: isize, cx: &mut Context<Self>) {
        let at = (self.commits.sel as isize + delta).max(0) as usize;
        self.select_commit(at, cx);
    }

    pub(super) fn commits_page(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let list = self.commits.list.as_deref();
        let n = list.map_or(0, <[ApiCommit]>::len);
        let mut col = v_flex()
            .id("rv-commits-scroll")
            .track_scroll(&self.commits.scroll)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0();
        if let Some(list) = list {
            for (ix, c) in list.iter().enumerate() {
                col = col.child(
                    h_flex()
                        .id(("rv-commit", ix))
                        .px(zpx(6.0))
                        .min_h(zpx(24.0))
                        .gap(zpx(6.0))
                        .items_center()
                        .cursor_pointer()
                        .when(ix == self.commits.sel, |d| d.bg(skin.hover))
                        .hover({
                            let h = skin.hover;
                            move |d| d.bg(h)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.select_commit(ix, cx)))
                        .child(
                            div()
                                .text_xs()
                                .text_color(skin.accent)
                                .child(SharedString::from(short(&c.sha))),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(skin.text)
                                .child(SharedString::from(c.summary.clone())),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(SharedString::from(c.author.clone())),
                        ),
                );
            }
        }
        let note = |text: String, color| {
            div()
                .p(zpx(12.0))
                .text_sm()
                .text_color(color)
                .child(SharedString::from(text))
        };
        let left = v_flex()
            .flex_none()
            .w(zpx(300.0))
            .h_full()
            .border_r_1()
            .border_color(skin.border)
            // The terminal UI's block title (`review_view/draw.rs` `block`): plain, the text colour.
            .child(
                div()
                    .flex_none()
                    .px(zpx(8.0))
                    .py(zpx(6.0))
                    .text_xs()
                    .text_color(skin.text)
                    .border_b_1()
                    .border_color(skin.border)
                    .child(SharedString::from(msg::commits_title(n as u64))),
            )
            .child(col);
        let right: AnyElement = if let Some(why) = &self.commits.err {
            note(why.clone(), skin.danger).into_any_element()
        } else if list.is_none() {
            note(msg::FETCHING.get().to_string(), skin.muted).into_any_element()
        } else if n == 0 {
            note(msg::NO_COMMITS.get().to_string(), skin.muted).into_any_element()
        } else if let Some(why) = &self.commits.diff_err {
            note(why.clone(), skin.danger).into_any_element()
        } else if self.commits.shown.is_none() {
            note(msg::FETCHING.get().to_string(), skin.muted).into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .child(self.commit_diff.clone())
                .into_any_element()
        };
        h_flex()
            .size_full()
            .child(left)
            .child(v_flex().flex_1().min_w_0().h_full().child(right))
            .into_any_element()
    }

    // ---- back to the comment ---------------------------------------------------------------------------

    /// The Files page was reached from a comment of the Overview.
    pub fn can_return(&self) -> bool {
        self.ov_return.is_some() && self.tab == Tab::Files
    }

    /// `Esc` on the code a comment of the Overview opened: back to the Overview.
    pub fn back_to_comment(&mut self, cx: &mut Context<Self>) {
        if !self.can_return() {
            return self.say(msg::WHY_NO_RETURN.get(), cx);
        }
        self.set_tab(Tab::Overview, cx);
    }

    // ---- Gerrit: submit and abandon --------------------------------------------------------------------

    /// Asks before merging or abandoning the change: outward, and nothing here undoes it. The answer that
    /// does it is never highlighted before a key.
    pub fn ask_change(&mut self, what: Change, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.target.iid_label.clone();
        let (prompt, yes) = match what {
            Change::Submit => (msg::submit_prompt(&id), msg::SUBMIT_YES.get()),
            Change::Abandon => (msg::abandon_prompt(&id), msg::ABANDON_YES.get()),
        };
        let me = cx.entity().downgrade();
        let spec = Spec {
            // The title is the verb: "Discard review" over a submit would be a lie.
            title: yes.to_string(),
            lines: vec![prompt],
            choices: vec![
                Choice::destructive(yes.to_string()),
                Choice::new(msg::CANCEL.get()),
            ],
            hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
                .get()
                .to_string(),
            highlight_first: false,
            yes_no_keys: true,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    let _ = me.update(cx, |this, cx| this.send_change(what, cx));
                }
            },
            || {},
        );
    }

    fn send_change(&mut self, what: Change, cx: &mut Context<Self>) {
        self.send_call(
            match what {
                Change::Submit => Call::SubmitChange,
                Change::Abandon => Call::AbandonChange,
            },
            cx,
        );
    }

    // ---- the encoding ----------------------------------------------------------------------------------

    /// `E`: a file of a review read through the host's API cannot be read in another encoding (it needs a
    /// clone).
    pub fn choose_encoding(&mut self, cx: &mut Context<Self>) {
        self.say(msg::NO_CLONE_ENCODING.get(), cx);
    }
}
