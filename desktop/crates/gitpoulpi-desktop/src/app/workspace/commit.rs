//! What the window does about the Log's commit operations: running one (the commands of
//! `commands::commit_ops`), the comparison the right pane shows for several selected rows, and the
//! banner of a merge, cherry-pick or revert stopped on conflicts (Resolve / Continue / Skip / Abort).
//!
//! The daemon's operation state arrives with every refresh; the banner and the status line are a
//! function of it and of the conflicted files, as in the terminal UI's `operation_banner.rs`.

use gitpoulpi_core::domain::OperationState;
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::merge as tr;
use gpui_kit::{App, Context, Focusable as _, Window};

use super::banner_strips::{Strip, StripAct, StripBtn};
use super::Workspace;
use crate::commands::commit_ops::CommitOp;
use crate::daemon::commit_ops::{abort_action, short, skip_action};
use crate::dialogs::{self, Choice, Spec};

/// The banner's buttons, in the order they are drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BannerButton {
    /// The merge view on the first (or selected) conflicted file.
    Resolve,
    /// Commit (or continue) once nothing is left to resolve: the commit form takes it from here.
    Continue,
    Skip,
    Abort,
}

/// Whether a banner is shown for `state`: every stopped operation has one, `git am` included.
pub fn has_banner(_state: &OperationState) -> bool {
    true
}

/// The rebase strip's words, as the terminal UI draws them.
fn rebase_text(state: &gitpoulpi_core::domain::RebaseState) -> String {
    use msg::rebase_banner as rb;
    let head = state.head_name.as_deref().unwrap_or("HEAD");
    let onto = short(state.onto);
    match state.stopped_at {
        Some(at) => rb::stopped(
            head,
            onto,
            state.step,
            state.total,
            short(at),
            if state.conflicted {
                rb::KIND_CONFLICT
            } else {
                rb::KIND_EDIT
            },
        ),
        None => rb::running(head, onto, state.step, state.total),
    }
}

/// The banner's words: the operation and what is left to resolve (the shared wording). A rebase and a
/// `git am` have their own strips, with their own text (no conflict tail), as in the terminal UI.
pub fn banner_text(state: &OperationState, conflicts: usize) -> String {
    use gitpoulpi_app::operation_banner as shared;
    match state {
        OperationState::Rebase(rebase) => rebase_text(rebase),
        OperationState::Am { .. } => gitpoulpi_app::stuck_banner::am_text(state),
        _ => shared::banner_text(state, conflicts),
    }
}

/// The banner's words at every length it can be drawn at, longest first (the terminal UI's `banner_texts`):
/// a merge, cherry-pick or revert also has the shorter forms, a rebase and an `am` the one text.
pub fn banner_texts(state: &OperationState, conflicts: usize) -> Vec<String> {
    match state {
        OperationState::Rebase(_) | OperationState::Am { .. } => {
            vec![banner_text(state, conflicts)]
        }
        _ => gitpoulpi_app::operation_banner::banner_texts(state, conflicts),
    }
}

/// The buttons that make sense now, as the terminal UI's strips list them: a merge, cherry-pick or revert
/// has the shared list (Resolve while files are conflicted, Commit or Continue once none is, Skip for a
/// pick or revert, Abort); a rebase has Resolve (only while it stopped on a conflict), Continue, Skip,
/// Abort; a `git am` has the stuck-state strip's set.
pub fn banner_buttons(state: &OperationState, conflicts: usize) -> Vec<(BannerButton, String)> {
    use gitpoulpi_app::operation_banner::{self as shared, OperationBannerButton as B};
    use gitpoulpi_app::stuck_banner::{am_buttons, StuckBannerButton as S};
    match state {
        OperationState::Am { .. } => am_buttons(conflicts)
            .into_iter()
            .map(|(b, label)| {
                let button = match b {
                    S::AmResolve => BannerButton::Resolve,
                    S::AmContinue => BannerButton::Continue,
                    S::AmSkip => BannerButton::Skip,
                    S::AmAbort | S::RemoveLock => BannerButton::Abort,
                };
                (button, label.to_string())
            })
            .collect(),
        OperationState::Rebase(rebase) => {
            let mut out = vec![
                (
                    BannerButton::Continue,
                    tr::BANNER_CONTINUE.get().to_string(),
                ),
                (
                    BannerButton::Skip,
                    msg::rebase_banner::SKIP.get().to_string(),
                ),
                (BannerButton::Abort, tr::BANNER_ABORT.get().to_string()),
            ];
            if rebase.conflicted {
                out.insert(
                    0,
                    (BannerButton::Resolve, tr::BANNER_RESOLVE.get().to_string()),
                );
            }
            out
        }
        _ => shared::buttons(state, conflicts)
            .into_iter()
            .map(|(button, label)| {
                let button = match button {
                    B::Resolve => BannerButton::Resolve,
                    B::Commit => BannerButton::Continue,
                    B::Skip => BannerButton::Skip,
                    B::Abort => BannerButton::Abort,
                };
                (button, label)
            })
            .collect(),
    }
}

impl Workspace {
    /// The merge, cherry-pick or revert stopped in the repository, as the last refresh saw it.
    pub fn operation(&self) -> Option<&OperationState> {
        self.operation.as_ref()
    }

    /// The status line's words for it.
    pub fn operation_status(&self, cx: &App) -> Option<String> {
        let state = self.operation.as_ref().filter(|s| has_banner(s))?;
        Some(banner_text(state, self.right.read(cx).conflict_count()))
    }

    /// The labels of the banner's buttons, in order (none while no operation is stopped).
    pub fn banner_button_labels(&self, cx: &App) -> Vec<String> {
        match self.operation.as_ref().filter(|s| has_banner(s)) {
            Some(state) => banner_buttons(state, self.right.read(cx).conflict_count())
                .into_iter()
                .map(|(_, label)| label)
                .collect(),
            None => Vec::new(),
        }
    }

    /// Does what a Log command says.
    pub fn run_commit_op(&mut self, op: CommitOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            CommitOp::CherryPick => {
                // Several commits: the interactive view (reorder, reword, squash, drop), like the terminal
                // UI; one commit is applied at once.
                let commits = self.log.read(cx).target_commits();
                if commits.len() > 1 {
                    let (graph, refs) = self.log.read(cx).history_facts();
                    // Newest first, as the rows are drawn.
                    let newest_first: Vec<_> = commits.into_iter().rev().collect();
                    if let Some(view) = crate::history::rebase::start_cherry_pick(
                        cx,
                        self.backend.clone(),
                        &graph,
                        &refs,
                        &newest_first,
                    ) {
                        self.show_rebase(view, window, cx);
                    }
                } else {
                    self.log.update(cx, |l, cx| l.cherry_pick(cx))
                }
            }
            CommitOp::Revert => self.log.update(cx, |l, cx| l.revert(window, cx)),
            CommitOp::Reset(mode) => self.log.update(cx, |l, cx| l.reset(mode, window, cx)),
            CommitOp::Checkout => self.log.update(cx, |l, cx| l.checkout_commit(cx)),
            CommitOp::Copy(field) => self.log.update(cx, |l, cx| l.copy_field(field, cx)),
            CommitOp::GoToParent => self.go_to_parent(cx),
            CommitOp::OpenMenu => self.open_context_menu(window, cx),
            CommitOp::CompareSwap => self.log.update(cx, |l, cx| l.swap_compare(cx)),
            CommitOp::CompareNext => self.log.update(cx, |l, cx| l.next_compared(cx)),
            CommitOp::CompareSelection => {
                if self.log.read(cx).marked_count() < 2 {
                    return self.say(msg::compare::SELECT_MORE.get(), cx);
                }
                self.right.read(cx).focus_handle(cx).focus(window, cx);
                self.say(msg::compare::COMPARING.get(), cx);
            }
            CommitOp::Abort => self.ask_operation(true, window, cx),
            CommitOp::Skip => self.ask_operation(false, window, cx),
        }
    }

    /// "Go to Parent" (and a click on the details' `parent: <id>`): selects the selected commit's first
    /// parent in the Log, paging the Log in as far as it takes; a root commit says so in the status line.
    pub fn go_to_parent(&mut self, cx: &mut Context<Self>) {
        let log = self.log.read(cx);
        let Some(commit) = log.selected_commit() else {
            return;
        };
        match log.first_parent_of(commit) {
            Some(parent) => self.reveal_parent(parent, std::time::Instant::now(), cx),
            None => self.say(msg::commit_detail::NO_PARENT.get(), cx),
        }
    }

    /// One look at the Log for `parent`; while it is still on its way another page is asked for and the
    /// look is repeated (the terminal UI's `request_commit_select`).
    pub(crate) fn reveal_parent(
        &mut self,
        parent: gitpoulpi_core::domain::Oid,
        since: std::time::Instant,
        cx: &mut Context<Self>,
    ) {
        use super::agent::CommitStep;
        match self.agent_commit_step(parent, cx) {
            CommitStep::Selected => {}
            CommitStep::Missing => self.say(msg::menu_log::not_loaded(short(parent)), cx),
            CommitStep::Waiting if since.elapsed() > std::time::Duration::from_secs(20) => {
                self.say(msg::menu_log::not_loaded(short(parent)), cx)
            }
            CommitStep::Waiting => {
                cx.spawn(async move |this, cx| {
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(100))
                        .await;
                    let _ = this.update(cx, |this, cx| this.reveal_parent(parent, since, cx));
                })
                .detach();
            }
        }
    }

    /// The menu key: the context menu of the pane that has the keyboard. In the Refs it is the ref menu
    /// of the selected row; in the Log, the ref menu when a ref pill of the selected commit was picked
    /// (a click on it), else the commit menu. This is the one place the key is dispatched.
    fn open_context_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The Diff has the keyboard: the hunk menu of its cursor row.
        if self.center == super::Center::Diff
            && self
                .diff
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
        {
            return self.open_diff_menu_at_cursor(window, cx);
        }
        if self
            .refs
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
        {
            return self.open_menu_for_selection(window, cx);
        }
        if self
            .log
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
        {
            if let Some(target) = self.log.read(cx).picked_pill() {
                let at = self.log.read(cx).selected_row_origin();
                let palette = self.command_state(window, cx).palette_context();
                if let Some(commit) = self.log.read(cx).selected_commit() {
                    return self.log.update(cx, |l, cx| {
                        l.open_pill_menu(commit, target, at, palette, window, cx)
                    });
                }
                return self.open_ref_menu(target, at, window, cx);
            }
            let palette = self.command_state(window, cx).palette_context();
            self.log
                .update(cx, |l, cx| l.open_menu(palette, window, cx));
        } else if self
            .right
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
        {
            // The right pane: the menu of the file under the cursor (the rows of a commit's files or
            // of the working changes), at the same place the Log's keyboard menus open.
            match self.right.read(cx).current_file() {
                Some((path, side)) => {
                    let at = self.log.read(cx).selected_row_origin();
                    self.open_file_menu(path, side, at, window, cx);
                }
                None => self.say(msg::input::NOTHING_FOR_MENU.get(), cx),
            }
        } else {
            // The keyboard is on the toolbar, the tab bar or a view that has no menu of its own.
            self.say(msg::input::NOTHING_FOR_MENU.get(), cx);
        }
    }

    /// The banner's Abort or Skip: asks first, then runs as one action.
    fn ask_operation(&mut self, abort: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(state) = self.operation.clone() else {
            return self.say(tr::MSG_NO_OPERATION.get(), cx);
        };
        let prompt = match (&state, abort) {
            (OperationState::Am { .. }, true) => msg::stuck_states::AM_ABORT_CONFIRM.get(),
            (OperationState::Am { .. }, false) => {
                self.backend.submit(gitpoulpi_link::Action::AmSkip);
                return self.say(msg::stuck_states::AM_SKIPPING.get(), cx);
            }
            (OperationState::Merge { .. }, true) => tr::ABORT_CONFIRM_MERGE.get(),
            (OperationState::CherryPick { .. }, true) => tr::ABORT_CONFIRM_PICK.get(),
            (OperationState::Revert { .. }, true) => tr::ABORT_CONFIRM_REVERT.get(),
            (OperationState::Rebase(_), true) => msg::input::ABORT_REBASE_CONFIRM.get(),
            (OperationState::CherryPick { .. }, false) => tr::SKIP_CONFIRM_PICK.get(),
            (OperationState::Revert { .. }, false) => tr::SKIP_CONFIRM_REVERT.get(),
            // A rebase's Skip does not ask (the terminal UI's strip does not either).
            (OperationState::Rebase(_), false) => {
                self.backend.submit(gitpoulpi_link::Action::RebaseSkip);
                return self.say(msg::input::SKIPPING.get(), cx);
            }
            (_, false) => return self.say(tr::REASON_NOT_SKIPPABLE.get(), cx),
        };
        let rebase = matches!(state, OperationState::Rebase(_));
        let am = matches!(state, OperationState::Am { .. });
        let backend = self.backend.clone();
        let label = if abort {
            tr::BANNER_ABORT.get()
        } else {
            tr::BANNER_SKIP.get()
        };
        dialogs::open(
            window,
            cx,
            Spec {
                title: prompt.to_string(),
                lines: Vec::new(),
                choices: vec![
                    Choice::destructive(label.to_string()),
                    Choice::new(msg::dialog::CANCEL.get()),
                ],
                hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
                highlight_first: true,
                yes_no_keys: true,
            },
            move |ix, _| {
                if ix == 0 {
                    backend.submit(match (rebase, abort) {
                        _ if am => gitpoulpi_link::Action::AmAbort,
                        (true, true) => gitpoulpi_link::Action::RebaseAbort,
                        (true, false) => gitpoulpi_link::Action::RebaseSkip,
                        (false, true) => abort_action(),
                        (false, false) => skip_action(),
                    });
                }
            },
            || {},
        );
    }

    /// A click on a banner button.
    pub fn banner_click(
        &mut self,
        button: BannerButton,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match button {
            BannerButton::Resolve => self.open_view(super::views::View::Merge(None), window, cx),
            BannerButton::Continue if matches!(self.operation, Some(OperationState::Am { .. })) => {
                self.backend.submit(gitpoulpi_link::Action::AmContinue);
                self.say(msg::stuck_states::AM_CONTINUING.get(), cx);
            }
            BannerButton::Continue if matches!(self.operation, Some(OperationState::Rebase(_))) => {
                self.backend.submit(gitpoulpi_link::Action::RebaseContinue);
                self.say(msg::input::CONTINUING_REBASE.get(), cx);
            }
            BannerButton::Continue => {
                // Committing concludes a merge, a cherry-pick and a revert alike: the WIP row's commit
                // form takes it from here (git refuses an empty pick: say so, and point to Skip).
                let has_wip = self.summary.as_ref().is_some_and(|s| !s.status.is_empty());
                if !has_wip && !matches!(self.operation, Some(OperationState::Merge { .. })) {
                    return self.say(tr::MSG_EMPTY_PICK.get(), cx);
                }
                self.log.update(cx, |l, cx| l.select(0, cx));
                self.right.update(cx, |r, cx| {
                    r.fill_empty_with_merge_message(window, cx);
                    r.focus_summary(window, cx)
                });
            }
            BannerButton::Skip => self.ask_operation(false, window, cx),
            BannerButton::Abort => self.ask_operation(true, window, cx),
        }
    }

    /// The strip over the Log while an operation is stopped.
    pub(in crate::app) fn operation_strip(&self, cx: &mut Context<Self>) -> Option<Strip> {
        let state = self.operation.as_ref().filter(|s| has_banner(s))?;
        let conflicts = self.right.read(cx).conflict_count();
        let buttons = banner_buttons(state, conflicts)
            .into_iter()
            .map(|(button, label)| StripBtn {
                id: match button {
                    BannerButton::Resolve => "op-resolve",
                    BannerButton::Continue => "op-continue",
                    BannerButton::Skip => "op-skip",
                    BannerButton::Abort => "op-abort",
                },
                label,
                danger: button == BannerButton::Abort,
                act: StripAct::Banner(button),
            })
            .collect();
        Some(Strip {
            id: "operation-banner",
            texts: banner_texts(state, conflicts),
            buttons,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::Oid;

    fn pick() -> OperationState {
        OperationState::CherryPick {
            commit: Oid([0xab; 20]),
        }
    }

    #[test]
    fn the_banner_names_the_operation_and_what_is_left() {
        let text = banner_text(&pick(), 2);
        assert!(text.contains("abababa") && text.contains('2'), "{text}");
        assert!(banner_text(&pick(), 0).contains(tr::BANNER_ALL_RESOLVED.get()));
    }

    #[test]
    fn the_buttons_follow_the_conflicts() {
        let kinds = |s: &OperationState, n| {
            banner_buttons(s, n)
                .into_iter()
                .map(|(b, _)| b)
                .collect::<Vec<_>>()
        };
        assert_eq!(
            kinds(&pick(), 1),
            [
                BannerButton::Resolve,
                BannerButton::Skip,
                BannerButton::Abort
            ]
        );
        assert_eq!(
            kinds(&pick(), 0),
            [
                BannerButton::Continue,
                BannerButton::Skip,
                BannerButton::Abort
            ]
        );
        let merge = OperationState::Merge {
            head_name: None,
            their_label: "x".into(),
        };
        assert!(!kinds(&merge, 0).contains(&BannerButton::Skip));
    }
}
