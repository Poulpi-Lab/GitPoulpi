//! The rest of the review's commands: the Commits page (the request's commits, newest first, and what the
//! selected one changed), the way back to the comment of the Overview the code was opened from, the
//! Gerrit "Submit" and "Abandon" (asked first: outward, nothing in GitPoulpi undoes them) and the encoding
//! choice (which needs a clone: a review read through the host's API says so).
//!
//! The commits and a commit's diff come from where the rest of the review's code does: git with a clone
//! (the commits the fetch found), else the host's API; a host that cannot list the commits still gets the
//! Files page and says so on this one.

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

use super::worker::{self, Call, Loaded};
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
            // With a clone the fetch already read them (the terminal UI's `GitData::commits`).
            let fetched = self
                .loaded
                .as_ref()
                .and_then(|l| l.git.as_ref())
                .map(worker::git_commits);
            if let Some(list) = fetched {
                self.take_commits(Ok(list));
            } else {
                if self.commits.rx.is_none() && self.commits.err.is_none() {
                    self.commits.rx =
                        Some(worker::commits(self.factory.clone(), self.target.clone()));
                }
                return;
            }
        }
        self.ensure_commit_diff(cx);
    }

    fn ensure_commit_diff(&mut self, cx: &mut Context<Self>) {
        if self.comparing() {
            if self.commits.shown.as_deref() != Some("compare") {
                self.commits.shown = Some("compare".to_string());
                let files = self.files.clone();
                let at = self.loaded.as_ref().map(Loaded::head_at);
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
                self.code.clone(),
                sha,
            ));
        }
    }

    // ---- the whole-file layout -------------------------------------------------------------------------

    /// A pane asked for `path`'s text at `at` (the Hunks toggle off): read from the clone, else through the
    /// host, as the terminal UI's review does (`whole.rs`).
    pub(super) fn read_whole(&mut self, commits: bool, at: String, path: String) {
        let rx = worker::file_text(
            self.factory.clone(),
            self.target.clone(),
            self.code.clone(),
            at,
            path,
        );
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

    /// A pane asked for `path` read in `charset`, its new side at `at`: both sides from the clone, else
    /// through the host. The old side is the request's base on the Files page (and for a comparison), the
    /// commit's first parent on the Commits page, as the terminal UI's `sides_of`; an added file has no old
    /// side to read, a deleted one no new side (its `recode::Key`).
    pub(super) fn read_recoded(
        &mut self,
        commits: bool,
        at: String,
        path: String,
        charset: gitpoulpi_core::textconv::Charset,
    ) {
        let base = self.loaded.as_ref().map(Loaded::base_at);
        let parent = commits
            .then(|| {
                self.commits
                    .list
                    .as_ref()?
                    .iter()
                    .find(|c| c.sha == at)
                    .map(|c| c.parents.first().cloned())
            })
            .flatten();
        let status = if commits {
            self.commits.diffs.get(&at).and_then(|files| {
                files
                    .iter()
                    .find(|f| f.path.to_string_lossy() == path.as_str())
                    .map(|f| f.status)
            })
        } else {
            self.files
                .iter()
                .find(|f| f.path.to_string_lossy() == path.as_str())
                .map(|f| f.status)
        };
        use gitpoulpi_core::domain::FileStatus as S;
        let old_wanted = !matches!(status, Some(S::Added | S::Untracked));
        let new_wanted = status != Some(S::Deleted);
        let old = match parent {
            Some(parent) => parent,
            None => base,
        }
        .filter(|_| old_wanted);
        let rx = worker::recoded(
            self.factory.clone(),
            self.target.clone(),
            self.code.clone(),
            old,
            at,
            new_wanted,
            path,
            charset,
        );
        self.recodes.push((commits, rx));
    }

    /// Hands each file read in another encoding to the pane that asked for it.
    pub(super) fn drain_recodes(&mut self, cx: &mut Context<Self>) {
        let mut came = Vec::new();
        self.recodes.retain(|(commits, rx)| match rx.try_recv() {
            Ok(read) => {
                came.push((*commits, read));
                false
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => true,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => false,
        });
        for (commits, (at, path, charset, read)) in came {
            let pane = if commits {
                self.commit_diff.clone()
            } else {
                self.diff.clone()
            };
            pane.update(cx, |d, cx| d.give_recoded(&at, &path, charset, read, cx));
        }
    }

    /// Takes what the Commits page's workers answered.
    pub(super) fn drain_commits(&mut self, cx: &mut Context<Self>) {
        if let Some(result) = self.commits.rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            self.commits.rx = None;
            self.take_commits(result);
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

    /// Keeps the request's commits (oldest first, as the host lists them): newest first; compared with an
    /// older patch set only the head one.
    fn take_commits(&mut self, result: Result<Vec<ApiCommit>, String>) {
        match result {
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
            let at = self.code_at.clone();
            div()
                .flex_1()
                .min_h_0()
                .relative()
                .child(self.commit_diff.clone())
                .child(
                    gpui_kit::canvas(move |b, _, _| at.set(b), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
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

    /// `E` (or the bar's encoding button): the encoding list, hung under the button (or under the `⋯` that
    /// hides it), for the open file on the Files page or the shown file on the Commits page, as the terminal
    /// UI's review of a cloned repository (`open_encoding_menu`). Auto-detect leads, then the editor's
    /// encodings, the one in force marked. The file's two sides are then read from the host in that encoding.
    pub fn choose_encoding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::{AppContext as _, Focusable as _};
        let commits = match self.tab {
            Tab::Files => false,
            Tab::Commits if self.commits.shown.is_some() => true,
            _ => return self.say(msg::WHY_NOT_ON_CODE.get(), cx),
        };
        let pane = if commits {
            self.commit_diff.clone()
        } else {
            self.diff.clone()
        };
        if pane.read(cx).current_path().is_none() {
            return self.say(msg::WHY_NOT_ON_CODE.get(), cx);
        }
        let current = pane.read(cx).encoding();
        let mut rows = vec![crate::combo_popup::ComboRow::new(
            gitpoulpi_i18n::msg::diff_view::ENC_AUTO_DETECT.get(),
            "",
            current.is_none(),
        )];
        rows.extend(
            gitpoulpi_core::textconv::ALL.iter().map(|c| {
                crate::combo_popup::ComboRow::new(c.name(), c.name(), current == Some(*c))
            }),
        );
        let field = [self.bar_enc_at.get(), self.bar_more_at.get()]
            .into_iter()
            .find(|b| !commits && b.size.width > gpui_kit::px(0.0))
            .unwrap_or(self.code_at.get());
        let back_to = window.focused(cx);
        let view = cx.new(|cx| crate::combo_popup::ComboPopup::new(rows, field, "rv-encoding", cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            move |this, _, ev: &crate::combo_popup::ComboEvent, window, cx| {
                let ev = ev.clone();
                this.close_encoding(window, cx);
                let crate::combo_popup::ComboEvent::Picked(value) = ev else {
                    return;
                };
                let pick = if value.is_empty() {
                    None
                } else {
                    match gitpoulpi_core::textconv::Charset::from_name(&value) {
                        Some(c) => Some(c),
                        None => return,
                    }
                };
                let pane = if commits {
                    this.commit_diff.clone()
                } else {
                    this.diff.clone()
                };
                let said = pane.update(cx, |d, cx| d.set_encoding(pick, cx));
                this.say(said, cx);
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.enc_menu = Some(crate::combo_popup::Open {
            view,
            target: commits,
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    fn close_encoding(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.enc_menu.take() {
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
        }
    }

    /// The encoding list while it is open.
    pub(super) fn encoding_overlay(
        &self,
        window: &Window,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        self.enc_menu
            .as_ref()
            .map(|o| crate::combo_popup::overlay(&o.view, window, cx))
    }

    /// The encoding list's labels while it is open (tests).
    pub fn encoding_labels(&self, cx: &gpui_kit::App) -> Option<Vec<String>> {
        self.enc_menu.as_ref().map(|o| {
            o.view
                .read(cx)
                .rows()
                .iter()
                .map(|r| r.label.clone())
                .collect()
        })
    }
}
