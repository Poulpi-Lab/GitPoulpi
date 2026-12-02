//! The stuck-state strips and their commands: a stale `.git/index.lock` that makes every write fail
//! (Remove, asks first), and an auto-stash GitPoulpi made and has not put back (Pop, Keep result, Show,
//! Start over, Drop). Each button is a palette command, so the keyboard reaches them all.
//!
//! The lock comes with every refresh; the auto-stash record lives in the repository's state file, written
//! by the daemon, and is read again on every refresh and on its change event.

use gitpoulpi_app::autostash_banner::{self, AutoStashBannerButton};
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
use crate::dialogs::{self, Choice, Spec};
use crate::ref_target::RefTarget;

/// The pending auto-stash record of the repository at `root`, if any.
pub fn load_pending(root: &std::path::Path) -> Option<PendingAutoStash> {
    RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(root))
        .ok()
        .and_then(|s| s.pending_auto_stash)
}

/// One button of a strip.
struct Button {
    id: &'static str,
    label: String,
    danger: bool,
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

    fn pending_buttons(&self, cx: &gpui_kit::App) -> Vec<Button> {
        let Some(pending) = self.pending_stash.as_ref() else {
            return Vec::new();
        };
        let conflicts = self.right.read(cx).conflict_count();
        autostash_banner::buttons(pending)
            .into_iter()
            // Resolve opens the merge editor: only while the pop left conflicts to resolve.
            .filter(|(b, _)| *b != AutoStashBannerButton::Resolve || conflicts > 0)
            .map(|(b, label)| {
                let (id, op) = match b {
                    AutoStashBannerButton::Resolve => ("stash-resolve", StuckOp::ResolveConflicts),
                    AutoStashBannerButton::Pop => ("stash-pop", StuckOp::AutoStashPop),
                    AutoStashBannerButton::Finish => ("stash-finish", StuckOp::AutoStashFinish),
                    AutoStashBannerButton::Show => ("stash-show", StuckOp::AutoStashShow),
                    AutoStashBannerButton::StartOver => ("stash-over", StuckOp::AutoStashStartOver),
                    AutoStashBannerButton::Drop => ("stash-drop", StuckOp::AutoStashDrop),
                };
                Button {
                    id,
                    label: label.to_string(),
                    danger: b.is_danger(),
                    op,
                }
            })
            .collect()
    }

    /// The strips over the Log, in the terminal UI's order: the pending auto-stash, then the stale lock.
    pub(in crate::app) fn stuck_strips(&self, cx: &mut Context<Self>) -> Vec<Strip> {
        let mut out = Vec::new();
        if let Some(pending) = self.pending_stash.as_ref() {
            out.push(Strip {
                id: "stuck-autostash",
                texts: vec![autostash_banner::banner_text(pending)],
                buttons: self
                    .pending_buttons(cx)
                    .into_iter()
                    .map(|b| StripBtn {
                        id: b.id,
                        label: b.label,
                        danger: b.danger,
                        act: StripAct::Stuck(b.op),
                    })
                    .collect(),
            });
        }
        if let Some(lock) = self.index_lock.as_ref().filter(|l| l.stale) {
            out.push(Strip {
                id: "stuck-lock",
                texts: vec![stuck_banner::lock_text(lock)],
                buttons: stuck_banner::lock_buttons()
                    .into_iter()
                    .map(|(b, label)| StripBtn {
                        id: "lock-remove",
                        label: label.to_string(),
                        danger: b.is_danger(),
                        act: StripAct::Stuck(StuckOp::IndexLockRemove),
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
                    msg::stuck_states::LOCK_REMOVE.get().to_string(),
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
                self.backend.submit(Action::UnstageAll);
                self.backend.submit(Action::AutoStashDrop(id, commit));
                self.say(msg::autostash::FINISHING.get(), cx);
            }
            StuckOp::AutoStashShow => {
                let stashes = self.snapshot(cx).stashes;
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
            StuckOp::AutoStashStartOver => self.ask(
                msg::input::START_OVER_AUTOSTASH.get().to_string(),
                msg::autostash::START_OVER.get().to_string(),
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
                    msg::autostash::DROP.get().to_string(),
                    Action::AutoStashDrop(id, commit),
                    window,
                    cx,
                );
            }
            StuckOp::IndexLockRemove | StuckOp::ResolveConflicts => {}
        }
    }

    /// A destructive question: `action` runs on the first answer only.
    fn ask(
        &mut self,
        title: String,
        yes: String,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = Spec {
            title,
            lines: Vec::new(),
            choices: vec![
                Choice::destructive(yes),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            hint: msg::footer::CONFIRM_HINT.get().trim().to_string(),
            highlight_first: false,
            yes_no_keys: true,
        };
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    with_workspace(cx, move |ws, _, cx| {
                        let said = action.activity_label();
                        ws.backend.submit(action);
                        ws.say(said, cx);
                    });
                }
            },
            || {},
        );
    }
}
