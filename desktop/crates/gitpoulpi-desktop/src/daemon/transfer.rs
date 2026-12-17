//! The first writes: Fetch, Pull, Push, Undo and Redo as link actions.
//!
//! One press is one submitted action, so one journal entry for Undo to take back. The link reports
//! progress on its receivers and through the host; this file only decides *what* to submit.

use gitpoulpi_config::PushBehavior;
use gitpoulpi_core::domain::{Direction, PullOptions, Ref, Remote};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::ref_drop::{default_remote, head_branch, push_plan, PushPlan};
use gitpoulpi_link::Action;

use super::Backend;

/// What a toolbar button or shortcut asks for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transfer {
    Fetch,
    Pull,
    Push,
    Undo,
    Redo,
}

/// Where a push of the checked-out branch goes: the shared plan (`gitpoulpi_link::ref_drop::push_plan`),
/// always the direct one. The branch's upstream remote when it has one, else `origin` or the only remote
/// (the upstream set so the next push needs no choice). Errors are status-line texts; with several
/// remotes and no default the answer is to choose one (the Push to... command asks).
pub fn push_action(refs: &[Ref], remotes: &[Remote]) -> Result<Action, String> {
    push_action_with(None, refs, remotes)
}

/// [`push_action`] with the default remote the user chose for the repository, if any.
pub fn push_action_with(
    chosen: Option<&str>,
    refs: &[Ref],
    remotes: &[Remote],
) -> Result<Action, String> {
    let names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
    let head = head_branch(refs);
    let default = default_remote(chosen, refs, &names);
    match push_plan(
        PushBehavior::Direct,
        head.as_ref(),
        default.as_deref(),
        !remotes.is_empty(),
    ) {
        PushPlan::Direct(action, _) => Ok(action),
        PushPlan::Ask => Err(msg::desktop::PUSH_CHOOSE_REMOTE.get().to_string()),
        PushPlan::Refuse(why) => Err(why),
    }
}

impl Backend {
    /// Starts `what` and returns the status-line text for it: what started, or why nothing did. A
    /// refusal changes nothing. The outcome arrives later (see `app::live`).
    pub async fn start_transfer(&self, what: Transfer) -> Result<String, String> {
        if let Some(started) = self.start_transfer_now(what) {
            return started;
        }
        match what {
            Transfer::Push => {
                let refs = self.refs().await?;
                let remotes: Vec<Remote> = self
                    .call(
                        gitpoulpi_core::domain::OperationKind::Remotes,
                        serde_json::json!({}),
                    )
                    .await?;
                let chosen = super::default_remote::load(&self.repo_root());
                match push_action_with(chosen.as_deref(), &refs, &remotes) {
                    Ok(action) => Ok(self.submit_labelled(action)),
                    Err(why) => {
                        self.offer_push_guidance(&refs, &remotes);
                        Err(why)
                    }
                }
            }
            _ => unreachable!("start_transfer_now starts every other transfer"),
        }
    }

    /// Starts `what` at once when it needs nothing from the daemon first (everything but Push), so the
    /// action is submitted before the caller returns: a sequence step armed for it sees its ticket taken
    /// (`sequence_run::steps::run_armed`). `None`: Push, which reads the refs first.
    pub fn start_transfer_now(&self, what: Transfer) -> Option<Result<String, String>> {
        match what {
            Transfer::Fetch => Some(Ok(self.submit_labelled(Action::FetchAll))),
            Transfer::Pull => Some(Ok(
                self.submit_labelled(Action::Pull(PullOptions::default()))
            )),
            Transfer::Push => None,
            Transfer::Undo => Some(self.start_undo_redo(Direction::Undo)),
            Transfer::Redo => Some(self.start_undo_redo(Direction::Redo)),
        }
    }

    /// Submits `action` and returns the link's own label for it ("fetching...").
    fn submit_labelled(&self, action: Action) -> String {
        let label = action.activity_label();
        self.submitting(|link| link.submit_action(action));
        label
    }

    /// A push the plan refused on a repository with refs: the guided question (the terminal UI's
    /// `run_push_button`), a branch to create on a detached HEAD, else a remote to add. The window asks it
    /// (`Workspace::take_guided`).
    fn offer_push_guidance(&self, refs: &[Ref], remotes: &[Remote]) {
        use gitpoulpi_core::domain::guided::Guidance;
        let guidance = if refs.is_empty() {
            return;
        } else if head_branch(refs).is_none() {
            Guidance::DetachedHead {
                operation: "push".into(),
            }
        } else if remotes.is_empty() {
            Guidance::NoRemote {
                operation: "push".into(),
            }
        } else {
            return;
        };
        gitpoulpi_link::guided::offer(
            &self.repo_root(),
            gitpoulpi_link::guided::GuidedOffer {
                guidance,
                action: None,
                ticket: None,
            },
        );
    }

    /// The link's own check first: a refusal (nothing to undo, busy, blocked) is an `Err` with its
    /// sentence and sends nothing. A merge, rebase, cherry-pick or revert stopped leaves the guided
    /// question too (finish or abort it, then the undo): the link's `start_undo_redo` offers it.
    fn start_undo_redo(&self, direction: Direction) -> Result<String, String> {
        self.with_link(|link| {
            let state = link.journal_state();
            match gitpoulpi_link::undo_ui::reason(&state, direction, link.undo_busy()) {
                Some(_) => Err(link.start_undo_redo(direction)),
                None => Ok(link.start_undo_redo(direction)),
            }
        })
    }

    /// Whether Undo (or Redo) has an entry to act on right now: the toolbar button's enabled state.
    pub fn can_undo_redo(&self, direction: Direction) -> bool {
        self.with_link(|link| {
            gitpoulpi_link::undo_ui::reason(&link.journal_state(), direction, link.undo_busy())
                .is_none()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Oid, PushOptions, RefKind, RefVisibility};
    use gitpoulpi_i18n::msg::remotes as shared;

    fn branch(name: &str, head: bool, upstream: Option<&str>) -> Ref {
        Ref {
            kind: RefKind::LocalBranch { name: name.into() },
            target: Oid([0; 20]),
            visibility: RefVisibility::Shown,
            is_head: head,
            upstream: upstream.map(str::to_string),
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn remote(name: &str) -> Remote {
        Remote {
            name: name.into(),
            fetch_url: String::new(),
            push_url: None,
        }
    }

    fn pushed(action: Result<Action, String>) -> (String, PushOptions) {
        match action.unwrap() {
            Action::Push { remote, opts } => (remote, opts),
            other => panic!("not a push: {other:?}"),
        }
    }

    #[test]
    fn a_branch_with_an_upstream_pushes_there() {
        let refs = [
            branch("main", true, Some("grp/sub/main")),
            branch("x", false, None),
        ];
        let remotes = [remote("grp"), remote("grp/sub"), remote("origin")];
        let (remote, opts) = pushed(push_action(&refs, &remotes));
        assert_eq!(
            remote, "grp/sub",
            "the longest remote name that prefixes it"
        );
        assert_eq!(opts.branch.as_deref(), Some("main"));
        assert!(!opts.set_upstream);
    }

    #[test]
    fn a_branch_without_an_upstream_goes_to_origin_and_sets_it() {
        let refs = [branch("topic", true, None)];
        let (to, opts) = pushed(push_action(&refs, &[remote("up"), remote("origin")]));
        assert_eq!(to, "origin");
        assert!(opts.set_upstream);
        let (only, _) = pushed(push_action(&refs, &[remote("up")]));
        assert_eq!(only, "up", "the only remote is the one");
    }

    #[test]
    fn nothing_to_push_to_is_said_not_guessed() {
        let refs = [branch("topic", true, None)];
        assert_eq!(
            push_action(&refs, &[]).unwrap_err(),
            shared::NO_REMOTE_ADD.get()
        );
        assert_eq!(
            push_action(&refs, &[remote("a"), remote("b")]).unwrap_err(),
            msg::desktop::PUSH_CHOOSE_REMOTE.get()
        );
        assert_eq!(
            push_action(&[branch("m", false, None)], &[remote("origin")]).unwrap_err(),
            shared::DETACHED_PUSH.get()
        );
    }
}
