//! The stuck-state strips and their commands: a stale `.git/index.lock` that makes every write fail
//! (Remove, asks first), and an auto-stash GitPoulpi made and has not put back. Its words and buttons follow
//! what is true now (`Situation`: the record and the working tree, as in the terminal UI); a narrow strip
//! folds its buttons into a `...`. Each button is a palette command, so the keyboard reaches them all.
//!
//! The lock comes with every refresh; the auto-stash record lives in the repository's state file, written
//! by the daemon, and is read again on every refresh and on its change event.

use gitpoulpi_app::autostash_banner::{self, AutoStashBannerButton, Situation};
use gitpoulpi_app::confirm_word::ConfirmWord;
use gitpoulpi_app::stuck_banner;
use gitpoulpi_core::domain::IndexLock;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState, RepoState};
use gpui_kit::{Context, Window};

use super::banner_strips::{Strip, StripAct, StripBtn};
use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::git_ops::StuckOp;
use crate::dialogs;
use crate::ref_target::RefTarget;

/// The pending auto-stash record of the repository at `root`, if any.
pub fn load_pending(root: &std::path::Path) -> Option<PendingAutoStash> {
    RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(root))
        .ok()
        .and_then(|s| s.pending_auto_stash)
}

/// The AI is built in and turned on (Resolve with AI is offered only then).
fn ai_on() -> bool {
    #[cfg(feature = "ai")]
    return crate::ai::enabled();
    #[cfg(not(feature = "ai"))]
    false
}

/// One button of a strip.
struct Button {
    id: &'static str,
    label: String,
    danger: bool,
    /// When the strip is too narrow: 0 is the last to fold into the `...`.
    priority: u8,
    op: StuckOp,
}

impl Workspace {
    /// The stale index lock, as the last refresh saw it.
    pub fn index_lock(&self) -> Option<&IndexLock> {
        self.index_lock.as_ref()
    }

    /// The pending auto-stash, as the state file said at the last refresh.
    pub fn pending_auto_stash(&self) -> Option<&PendingAutoStash> {
        self.pending_stash.as_ref()
    }

    /// The labels of the auto-stash strip's buttons, in order (none without a pending auto-stash).
    pub fn auto_stash_button_labels(&self, cx: &gpui_kit::App) -> Vec<String> {
        self.pending_buttons(cx)
            .into_iter()
            .map(|b| b.label)
            .collect()
    }

    /// What is true now, from the record, the conflicted files and the working tree (the terminal UI's
    /// `autostash_banner::situation`): a conflicted pop whose files were then discarded or reset says the
    /// stash is the only copy again. Until the first status arrives a conflicted record stays "conflicted".
    pub fn auto_stash_situation(
        &self,
        pending: &PendingAutoStash,
        cx: &gpui_kit::App,
    ) -> Situation {
        let Some(summary) = self.summary.as_ref() else {
            let conflicts = self.right.read(cx).conflict_count();
            return match pending.state {
                PendingAutoStashState::Conflicted => Situation::Conflicts(conflicts),
                _ => Situation::of(pending, conflicts, std::iter::empty()),
            };
        };
        let status = &summary.status;
        let conflicts = status
            .iter()
            .filter(|e| gitpoulpi_app::status_rows::entry_is_conflicted(e))
            .count();
        let changed: Vec<String> = status
            .iter()
            .filter(|f| f.index.is_some() || f.worktree.is_some())
            .map(|f| f.path.to_string_lossy().replace('\\', "/"))
            .collect();
        Situation::of(pending, conflicts, changed.iter().map(String::as_str))
    }

    fn pending_buttons(&self, cx: &gpui_kit::App) -> Vec<Button> {
        let Some(pending) = self.pending_stash.as_ref() else {
            return Vec::new();
        };
        let situation = self.auto_stash_situation(pending, cx);
        autostash_banner::buttons(situation, ai_on())
            .into_iter()
            .map(|(b, label)| {
                let (id, op) = match b {
                    AutoStashBannerButton::Resolve => ("stash-resolve", StuckOp::ResolveConflicts),
                    AutoStashBannerButton::AiResolve => {
                        ("stash-ai-resolve", StuckOp::AutoStashAiResolve)
                    }
                    AutoStashBannerButton::Pop => ("stash-pop", StuckOp::AutoStashPop),
                    AutoStashBannerButton::Finish => ("stash-finish", StuckOp::AutoStashFinish),
                    AutoStashBannerButton::Keep => ("stash-keep", StuckOp::AutoStashKeep),
                    AutoStashBannerButton::Show => ("stash-show", StuckOp::AutoStashShow),
                    AutoStashBannerButton::StartOver => ("stash-over", StuckOp::AutoStashStartOver),
                    AutoStashBannerButton::Drop => ("stash-drop", StuckOp::AutoStashDrop),
                };
                Button {
                    id,
                    label: label.to_string(),
                    danger: b.is_danger(),
                    priority: autostash_banner::priority(b),
                    op,
                }
            })
            .collect()
    }

    /// The strips over the Log, in the terminal UI's order: the pending auto-stash, then the stale lock.
    pub(in crate::app) fn stuck_strips(&self, cx: &mut Context<Self>) -> Vec<Strip> {
        let mut out = Vec::new();
        if let Some(pending) = self.pending_stash.as_ref() {
            let buttons = self.pending_buttons(cx);
            out.push(Strip {
                id: "stuck-autostash",
                tip: None,
                fold: buttons.iter().map(|b| b.priority).collect(),
                texts: vec![autostash_banner::banner_text(
                    pending,
                    self.auto_stash_situation(pending, cx),
                )],
                buttons: buttons
                    .into_iter()
                    .map(|b| StripBtn {
                        id: b.id,
                        label: b.label,
                        danger: b.danger,
                        act: StripAct::Stuck(b.op),
                        disabled: false,
                    })
                    .collect(),
            });
        }
        if let Some(lock) = self.index_lock.as_ref().filter(|l| l.stale) {
            out.push(Strip {
                id: "stuck-lock",
                tip: None,
                fold: Vec::new(),
                texts: vec![stuck_banner::lock_text(lock)],
                buttons: stuck_banner::lock_buttons()
                    .into_iter()
                    .map(|(b, label)| StripBtn {
                        id: "lock-remove",
                        label: label.to_string(),
                        danger: b.is_danger(),
                        act: StripAct::Stuck(StuckOp::IndexLockRemove),
                        disabled: false,
                    })
                    .collect(),
            });
        }
        out
    }

    /// Runs a stuck-state command.
    pub fn run_stuck_op(&mut self, op: StuckOp, window: &mut Window, cx: &mut Context<Self>) {
        match op {
            StuckOp::IndexLockRemove => match self.index_lock.clone() {
                Some(lock) if lock.stale => self.ask(
                    msg::stuck_states::LOCK_CONFIRM.get().to_string(),
                    ConfirmWord::Remove,
                    true,
                    Action::IndexLockRemove,
                    window,
                    cx,
                ),
                Some(_) => self.say(
                    msg::stuck_states::lock_fresh(gitpoulpi_core::domain::STALE_INDEX_LOCK_SECS),
                    cx,
                ),
                None => self.say(msg::stuck_states::LOCK_NONE.get(), cx),
            },
            StuckOp::ResolveConflicts => {
                self.open_view(super::views::View::Merge(None), window, cx)
            }
            _ => self.run_auto_stash_op(op, window, cx),
        }
    }

    fn run_auto_stash_op(&mut self, op: StuckOp, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_stash.clone() else {
            return self.say(msg::input::NO_AUTOSTASH.get(), cx);
        };
        let (id, commit) = (pending.stash_id, pending.stash_commit);
        match op {
            StuckOp::AutoStashPop => {
                self.backend.submit(Action::AutoStashPop(id, commit));
                self.say(msg::input::popping_autostash(id.0), cx);
            }
            StuckOp::AutoStashFinish => {
                // A conflicted pop already put the changes back: once the conflicts are resolved the stash
                // is only a copy. Unstaged, as a clean pop leaves them; then the drop.
                if pending.state != PendingAutoStashState::Conflicted {
                    return self.say(msg::autostash::NOT_BACK_YET.get(), cx);
                }
                let left = self.right.read(cx).conflict_count();
                if left > 0 {
                    return self.say(msg::autostash::finish_conflicts_left(left), cx);
                }
                // Never once the stash's files were discarded or reset: the stash is then the only copy.
                if self.auto_stash_situation(&pending, cx) == Situation::Discarded {
                    return self.say(msg::autostash::FINISH_NOTHING_BACK.get(), cx);
                }
                self.backend.submit(Action::UnstageAll);
                self.backend.submit(Action::AutoStashDrop(id, commit));
                self.say(msg::autostash::FINISHING.get(), cx);
            }
            StuckOp::AutoStashShow => {
                let stashes = self.refs_snapshot(cx).stashes;
                let at = stashes.iter().find(|s| match commit {
                    Some(c) => s.commit == Some(c),
                    None => s.id == id,
                });
                match at {
                    Some(s) => {
                        let target = RefTarget::Stash(s.id.0);
                        self.show_left = true;
                        self.refs.update(cx, |r, cx| r.select_target(&target, cx));
                        self.say(msg::input::autostash_selected(id.0), cx);
                    }
                    None => self.say(msg::input::autostash_gone(id.0), cx),
                }
            }
            // Keep as a stash: asks first when the working tree holds the stash's partial apply (it is taken
            // out, backed up); otherwise only the record goes and nothing needs a question.
            StuckOp::AutoStashKeep => {
                if self.auto_stash_situation(&pending, cx).tree_holds_changes() {
                    self.ask(
                        msg::autostash::keep_confirm(id.0),
                        ConfirmWord::KeepAsStash,
                        false,
                        Action::AutoStashKeep { confirmed: true },
                        window,
                        cx,
                    );
                } else {
                    let action = Action::AutoStashKeep { confirmed: false };
                    let said = action.activity_label();
                    self.backend.submit(action);
                    self.say(said, cx);
                }
            }
            // Resolve with AI: the merge view on the first conflicted file, and the AI's suggestion for its
            // first conflict once it is open (the view's own request, privacy pipeline and review).
            StuckOp::AutoStashAiResolve => {
                if self.right.read(cx).conflict_count() == 0 {
                    self.say(msg::autostash::AI_NO_CONFLICTS.get(), cx);
                } else if !ai_on() {
                    self.say(msg::merge::MSG_AI_OFF.get(), cx);
                } else {
                    self.views.suggest_on_open = true;
                    self.open_view(super::views::View::Merge(None), window, cx);
                }
            }
            StuckOp::AutoStashStartOver => self.ask(
                msg::input::START_OVER_AUTOSTASH.get().to_string(),
                ConfirmWord::StartOver,
                false,
                Action::AutoStashStartOver { confirmed: true },
                window,
                cx,
            ),
            StuckOp::AutoStashDrop => {
                let prompt = match pending.state {
                    PendingAutoStashState::Conflicted => {
                        msg::input::DROP_AUTOSTASH_CONFLICTED.get().to_string()
                    }
                    PendingAutoStashState::PopFailed => {
                        msg::input::DROP_AUTOSTASH_POP_FAILED.get().to_string()
                    }
                    PendingAutoStashState::Applied => msg::input::drop_autostash(id.0),
                };
                self.ask(
                    prompt,
                    ConfirmWord::AutoStashDrop,
                    true,
                    Action::AutoStashDrop(id, commit),
                    window,
                    cx,
                );
            }
            StuckOp::IndexLockRemove | StuckOp::ResolveConflicts => {}
        }
    }

    /// The terminal UI's confirmation of `word`: `action` runs on the confirming answer only.
    fn ask(
        &mut self,
        prompt: String,
        word: ConfirmWord,
        destructive: bool,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        dialogs::confirm(window, cx, prompt, word, destructive, move |cx| {
            with_workspace(cx, move |ws, _, cx| {
                let said = action.activity_label();
                ws.backend.submit(action);
                ws.say(said, cx);
            });
        });
    }
}
