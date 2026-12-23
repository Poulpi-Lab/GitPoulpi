//! The strip over the Log while a grouped push (or pull) is paused on the conflicts of one remote, as the
//! terminal UI's (`push_group_ui::strip`): "Grouped push paused (origin): resolve and conclude, then
//! Continue." with Continue (greyed until the daemon says the resolution is concluded, and never pressed for
//! you) and Abort group (asked first). The state comes from the daemon's `RemoteGroupStatus`: asked about
//! every second while a run is paused, once per branch otherwise (a run left by an earlier session or another
//! frontend), and again when the link reports a grouped run that changed.

use std::time::{Duration, Instant};

use gitpoulpi_config::PullButtonMode;
use gitpoulpi_core::domain::{GroupMode, OperationKind, RemoteGroupStatus};
use gitpoulpi_i18n::msg::push_group as msg;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Task, Window};

use super::banner_strips::{Strip, StripAct, StripBtn};
use super::Workspace;
use crate::app::actions::with_workspace;
use crate::dialogs;

/// How often a paused group's readiness is asked again (the terminal UI's `POLL_EVERY`).
const POLL_EVERY: Duration = Duration::from_millis(1000);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GroupBtn {
    Continue,
    Abort,
}

/// A grouped run waiting on conflicts.
#[derive(Debug, Clone, PartialEq)]
pub struct Paused {
    pub branch: String,
    pub run_id: String,
    pub remote: String,
    pub ready: bool,
    pub mode: GroupMode,
}

/// The strip's state: the paused run, the request in flight, the last ask and what was asked already.
#[derive(Default)]
pub struct GroupStrip {
    pub paused: Option<Paused>,
    asking: Option<Task<()>>,
    last_poll: Option<Instant>,
    /// The branch whose saved run was looked up already, and the grouped run the link reported then.
    probed: Option<(String, String)>,
}

/// The words of the strip for `p` (the terminal UI's `strip::text`).
pub fn strip_text(p: &Paused) -> String {
    match (p.mode, p.ready) {
        (GroupMode::Push, true) => msg::strip_ready(&p.remote),
        (GroupMode::Push, false) => msg::strip_waiting(&p.remote),
        (GroupMode::Pull, true) => msg::strip_ready_pull(&p.remote),
        (GroupMode::Pull, false) => msg::strip_waiting_pull(&p.remote),
    }
}

/// What a status answer says: a run stopped on conflicts, or none.
fn paused_of(status: &RemoteGroupStatus) -> Option<Paused> {
    let p = status.pending.as_ref()?;
    let stopped = p.stopped.as_ref()?;
    Some(Paused {
        branch: p.branch.clone(),
        run_id: p.run_id.clone(),
        remote: stopped.remote.clone(),
        ready: p.ready_to_continue,
        mode: p.mode,
    })
}

impl Workspace {
    /// The paused group, if any (tests).
    pub fn paused_group(&self) -> Option<Paused> {
        self.group_strip.paused.clone()
    }

    /// Upkeep of the paused strip, run with every refresh and once a second while a run is paused: asks
    /// (never blocking) whether the saved run can continue now, and finds one an earlier session left.
    pub(in crate::app) fn tick_group_strip(&mut self, cx: &mut Context<Self>) {
        if self.group_strip.asking.is_some() {
            return;
        }
        let head = gitpoulpi_link::ref_drop::head_branch(&self.refs_snapshot(cx).refs);
        // What the link last said of a grouped run: a new run, or one that ended, is asked about at once.
        let run = self
            .backend
            .host()
            .group_run()
            .map(|r| format!("{:?}{:?}", r.run_id, r.phase))
            .unwrap_or_default();
        let gs = &mut self.group_strip;
        let branch = match (&gs.paused, head) {
            (Some(p), _) => Some(p.branch.clone()),
            (None, Some(head)) => {
                let key = (head.name.clone(), run);
                if gs.probed.as_ref() == Some(&key) {
                    None
                } else {
                    gs.probed = Some(key);
                    Some(head.name)
                }
            }
            _ => None,
        };
        let due = gs.paused.is_none() || gs.last_poll.is_none_or(|t| t.elapsed() >= POLL_EVERY);
        let (Some(branch), true) = (branch, due) else {
            return;
        };
        gs.last_poll = Some(Instant::now());
        let status = self.backend.call_typed::<RemoteGroupStatus>(
            OperationKind::RemoteGroupStatus,
            serde_json::json!({ "branch": branch }),
        );
        self.group_strip.asking = Some(cx.spawn(async move |this, cx| {
            let answer = status.await;
            let again = this
                .update(cx, |ws, cx| {
                    ws.group_strip.asking = None;
                    if let Ok(status) = answer {
                        let paused = paused_of(&status);
                        if ws.group_strip.paused != paused {
                            ws.group_strip.paused = paused;
                            cx.notify();
                        }
                    }
                    ws.group_strip.paused.is_some()
                })
                .unwrap_or(false);
            // A paused run is asked about again in a second, refresh or not.
            if again {
                cx.background_executor().timer(POLL_EVERY).await;
                let _ = this.update(cx, |ws, cx| ws.tick_group_strip(cx));
            }
        }));
    }

    /// The strip of the paused run: its words, Continue (greyed until ready) and Abort group.
    pub(in crate::app) fn group_strip(&self) -> Option<Strip> {
        let p = self.group_strip.paused.as_ref()?;
        Some(Strip {
            id: "group-strip",
            tip: None,
            fold: Vec::new(),
            texts: vec![strip_text(p)],
            buttons: vec![
                StripBtn {
                    id: "group-continue",
                    label: msg::STRIP_CONTINUE.get().to_string(),
                    danger: false,
                    act: StripAct::Group(GroupBtn::Continue),
                    disabled: !p.ready,
                },
                StripBtn {
                    id: "group-abort",
                    label: msg::STRIP_ABORT.get().to_string(),
                    danger: true,
                    act: StripAct::Group(GroupBtn::Abort),
                    disabled: false,
                },
            ],
        })
    }

    /// A press on a strip button (the terminal UI's `strip::click`): Continue sends the run on when the
    /// resolution is concluded, Abort group asks first.
    pub(in crate::app) fn group_strip_click(
        &mut self,
        button: GroupBtn,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(paused) = self.group_strip.paused.clone() else {
            return;
        };
        match button {
            GroupBtn::Continue => {
                if !paused.ready {
                    return;
                }
                let action = Action::RemoteGroupContinue {
                    expect_run_id: Some(paused.run_id),
                    targets: Vec::new(),
                    prefer_rebase: super::git_sync::pull_setting() == PullButtonMode::Rebase,
                };
                let said = action.activity_label();
                self.backend.submit(action);
                self.say(said, cx);
            }
            GroupBtn::Abort => dialogs::confirm(
                window,
                cx,
                msg::abort_confirm(&paused.branch, &paused.remote),
                gitpoulpi_app::confirm_word::ConfirmWord::GroupAbort,
                true,
                move |cx| {
                    with_workspace(cx, move |ws, _, cx| {
                        let action = Action::RemoteGroupAbort {
                            expect_run_id: Some(paused.run_id),
                        };
                        let said = action.activity_label();
                        ws.backend.submit(action);
                        ws.say(said, cx);
                    });
                },
            ),
        }
    }
}
