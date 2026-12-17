//! The passive half of host-driven flows at the tab: the issues a flow made are remembered
//! (`RepoState::watched_issues`); after every change of the refs (a fetch) the remote branches are matched
//! against the workflow's `branch_from_issue`, and a branch that appeared for a watched issue is offered on
//! a card with Pick up. The matching is the shared `gitpoulpi_link::flow::issue_watch` (the terminal UI's
//! rules); it reads the state file on a worker, so nothing here waits on a disk, and nothing asks a host.

use std::time::Duration;

use gitpoulpi_link::flow::issue_watch::IssueWatch;
use gpui_kit::component::WindowExt as _;
use gpui_kit::{Context, Window};

use super::Workspace;

/// How often the worker's answer is looked for, and how many times (the answer lands on a thread of its own).
const POLL_EVERY: Duration = Duration::from_millis(100);
const POLLS: u32 = 50;

/// What the tab remembers between two looks.
#[derive(Default)]
pub(in crate::app) struct Watch {
    /// What the branches were when the shared watch was last asked (their names, hashed): the panels
    /// load the refs after the daemon says they moved, so the names are what tells a new set from the old.
    generation: u64,
    watch: IssueWatch,
    /// A task is looking for the worker's answer.
    polling: bool,
    left: u32,
}

impl Workspace {
    /// The refs changed and the workflow report is fresh: look for the branch of a watched issue (for a few
    /// seconds, while the panels catch up with the refs and the worker answers).
    pub(super) fn issue_watch_asked(&mut self, cx: &mut Context<Self>) {
        self.issue_watch.left = POLLS;
        if std::mem::replace(&mut self.issue_watch.polling, true) {
            return;
        }
        let window = self.window;
        cx.spawn(async move |this, cx| loop {
            let again = window
                .update(cx, |_, window, cx| {
                    this.update(cx, |this, cx| this.issue_watch_tick(window, cx))
                        .unwrap_or(false)
                })
                .unwrap_or(false);
            if !again {
                let _ = this.update(cx, |this, _| this.issue_watch.polling = false);
                break;
            }
            cx.background_executor().timer(POLL_EVERY).await;
        })
        .detach();
    }

    /// One look: asks again when the refs moved, offers the next appeared branch once nothing is in the
    /// way. `true` while the worker's answer may still come.
    fn issue_watch_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let can_show = self.is_active() && !window.has_active_dialog(cx);
        let view = self.flow_view().filter(|v| v.configured());
        let state_path =
            gitpoulpi_link::repo_state_path::repo_state_path(&self.backend.repo_root());
        let (_, remote_branches, local) = crate::flow::issue::flow_branches(self, cx);
        let generation = {
            use std::hash::{Hash, Hasher};
            let mut hasher = std::collections::hash_map::DefaultHasher::new();
            (&remote_branches, &local).hash(&mut hasher);
            hasher.finish()
        };
        self.issue_watch.generation = generation;
        let found = self.issue_watch.watch.tick(generation, can_show, || {
            let view = view?;
            Some((
                view.report.workflow.clone(),
                state_path,
                remote_branches,
                local,
            ))
        });
        if let Some(a) = found {
            crate::flow::issue::open_appeared(self, a.number, a.branches, window, cx);
            return false;
        }
        self.issue_watch.left = self.issue_watch.left.saturating_sub(1);
        self.issue_watch.left > 0
    }
}
