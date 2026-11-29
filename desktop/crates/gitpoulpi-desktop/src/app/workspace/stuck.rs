//! The stuck-state strips and their commands: a stale `.git/index.lock` that makes every write fail
//! (Remove, asks first), and an auto-stash GitPoulpi made and has not put back (Pop, Keep result, Show,
//! Start over, Drop). Each button is a palette command, so the keyboard reaches them all.
//!
//! The lock comes with every refresh; the auto-stash record lives in the repository's state file, written
//! by the daemon, and is read again on every refresh and on its change event.

use gitpoulpi_core::domain::{IndexLock, OperationKind};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;
use gitpoulpi_session::{PendingAutoStash, PendingAutoStashState, RepoState};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::git_ops::StuckOp;
use crate::dialogs::{self, Choice, Spec};
use crate::ref_target::RefTarget;
use crate::theme::Skin;

/// The pending auto-stash record of the repository at `root`, if any.
pub fn load_pending(root: &std::path::Path) -> Option<PendingAutoStash> {
    RepoState::load(&gitpoulpi_link::repo_state_path::repo_state_path(root))
        .ok()
        .and_then(|s| s.pending_auto_stash)
}

fn reason_word(reason: OperationKind) -> &'static str {
    use msg::autostash as m;
    match reason {
        OperationKind::Checkout => m::REASON_CHECKOUT,
        OperationKind::Merge => m::REASON_MERGE,
        OperationKind::Rebase => m::REASON_REBASE,
        OperationKind::Pull => m::REASON_PULL,
        _ => m::REASON_OPERATION,
    }
    .get()
}

/// The auto-stash strip's words.
pub fn pending_text(pending: &PendingAutoStash) -> String {
    let word = reason_word(pending.reason);
    let id = pending.stash_id.0;
    match pending.state {
        PendingAutoStashState::Conflicted => msg::autostash::banner_conflicted(word, id),
        PendingAutoStashState::PopFailed => {
            let text = msg::autostash::banner_pop_failed(word, id);
            match pending
                .error
                .as_deref()
                .map(str::trim)
                .filter(|e| !e.is_empty())
            {
                Some(reason) => format!("{text} ({})", reason.lines().next().unwrap_or(reason)),
                None => text,
            }
        }
        PendingAutoStashState::Applied => msg::autostash::banner_applied(word, id),
    }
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
        let conflicted = pending.state == PendingAutoStashState::Conflicted;
        let pop = if pending.state == PendingAutoStashState::PopFailed {
            msg::autostash::RETRY_POP.get()
        } else {
            msg::autostash::POP_NOW.get()
        };
        let mut out = vec![
            Button {
                id: "stash-pop",
                label: pop.to_string(),
                danger: false,
                op: StuckOp::AutoStashPop,
            },
            Button {
                id: "stash-show",
                label: msg::autostash::SHOW_STASH.get().to_string(),
                danger: false,
                op: StuckOp::AutoStashShow,
            },
            Button {
                id: "stash-over",
                label: msg::autostash::START_OVER.get().to_string(),
                danger: false,
                op: StuckOp::AutoStashStartOver,
            },
            Button {
                id: "stash-drop",
                label: msg::autostash::DROP.get().to_string(),
                danger: true,
                op: StuckOp::AutoStashDrop,
            },
        ];
        if conflicted {
            out.insert(
                0,
                Button {
                    id: "stash-finish",
                    label: msg::autostash::FINISH.get().to_string(),
                    danger: false,
                    op: StuckOp::AutoStashFinish,
                },
            );
            if self.right.read(cx).conflict_count() > 0 {
                out.insert(
                    0,
                    Button {
                        id: "stash-resolve",
                        label: msg::merge::BANNER_RESOLVE.get().to_string(),
                        danger: false,
                        op: StuckOp::ResolveConflicts,
                    },
                );
            }
        }
        out
    }

    /// The strips above the panes: the stale lock, the pending auto-stash.
    pub(in crate::app) fn stuck_banners(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let skin = cx.global::<Skin>().clone();
        let mut out = Vec::new();
        if let Some(lock) = self.index_lock.as_ref().filter(|l| l.stale) {
            let text = msg::stuck_states::lock_banner(lock.age_secs);
            let buttons = vec![Button {
                id: "lock-remove",
                label: msg::stuck_states::LOCK_REMOVE.get().to_string(),
                danger: true,
                op: StuckOp::IndexLockRemove,
            }];
            out.push(strip("stuck-lock", text, buttons, &skin, cx));
        }
        if let Some(pending) = self.pending_stash.as_ref() {
            let buttons = self.pending_buttons(cx);
            out.push(strip(
                "stuck-autostash",
                pending_text(pending),
                buttons,
                &skin,
                cx,
            ));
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

/// A strip like the operation banner's: the words, then the buttons.
fn strip(
    id: &'static str,
    text: String,
    buttons: Vec<Button>,
    skin: &Skin,
    cx: &mut Context<Workspace>,
) -> AnyElement {
    h_flex()
        .id(id)
        .flex_none()
        .min_h(px(30.0))
        .px(px(10.0))
        .gap(px(8.0))
        .items_center()
        .flex_wrap()
        .border_b_1()
        .border_color(skin.border)
        .text_sm()
        .text_color(skin.warning)
        .child(div().flex_1().min_w_0().child(text))
        .children(buttons.into_iter().map(|b| {
            let op = b.op;
            div()
                .id(b.id)
                .flex_none()
                .px(px(10.0))
                .h(px(22.0))
                .flex()
                .items_center()
                .rounded(px(3.0))
                .cursor_pointer()
                .bg(if b.danger { skin.danger } else { skin.accent })
                .text_color(skin.on_button)
                .text_xs()
                .when(b.danger, |d| d.font_weight(gpui_kit::FontWeight::SEMIBOLD))
                .child(b.label)
                .on_click(cx.listener(move |this, _, window, cx| this.run_stuck_op(op, window, cx)))
        }))
        .into_any_element()
}
