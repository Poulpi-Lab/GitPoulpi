//! Branches, tags and stashes as link actions: what each command turns into, the questions that come
//! first and the name rules.
//!
//! The rules are the terminal UI's (`ref_menu/apply.rs`, `git_actions.rs`, `log_inline_ref.rs` and
//! `tag_delete_dialog.rs` keep them private to that crate, so they are restated here, over the shared
//! `gitpoulpi_app::refs_tree` helpers where those exist). Everything here is pure: it reads a
//! [`Snapshot`] of the refs and answers with a [`Plan`], which the window then carries out. One
//! submitted action is one journal entry.

use gitpoulpi_app::refs_tree::{remote_checkout_plan, RefRowKind, RemoteCheckout};
use gitpoulpi_core::domain::{Oid, Ref, RefKind, Stash, TagSelection, TagWhere};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::Action;

use super::Backend;
use crate::ref_target::RefTarget;

mod drop_menu;
mod names;
mod tags;
pub use drop_menu::*;
pub use names::*;
pub use tags::*;

/// The refs and stashes a command decides from.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub refs: Vec<Ref>,
    pub stashes: Vec<Stash>,
    /// The Log's loaded history: what tells a fast-forward from a diverged pair. `None`: not asked.
    pub graph: Option<gitpoulpi_core::domain::CommitGraph>,
    /// Whether a merge may fast-forward here (it words the Merge rows).
    pub merge_ff: gitpoulpi_core::domain::MergeFastForward,
    /// The remotes as the Refs pane read them, `None` until known: what tells a branch that can open a pull
    /// request from one that cannot (its menu row is grayed with the reason).
    pub remotes: Option<Vec<gitpoulpi_core::domain::Remote>>,
}

/// What a command does once decided.
#[derive(Clone, Debug, PartialEq)]
pub enum Plan {
    /// Submit now and say `said` in the status line.
    Submit { action: Action, said: String },
    /// Ask first, in the terminal UI's confirmation box: `word` names the confirming button (the shared
    /// `ConfirmWord`, the terminal UI's verb for the same action); `danger` colours it.
    Confirm {
        title: String,
        lines: Vec<String>,
        word: gitpoulpi_app::confirm_word::ConfirmWord,
        danger: bool,
        action: Action,
        said: String,
    },
    /// Nothing to submit: say why.
    Say(String),
    /// Open the interactive-rebase popup for a branch dropped on another (it builds its rows from the Log).
    InteractiveRebase(gitpoulpi_link::ref_drop::RebaseDrop),
    /// Open the Create pull request form for a pair of branches a drop named.
    PullRequest(gitpoulpi_link::ref_drop::PrDrop),
    /// A remote branch whose local branch exists: compare the two (one `AheadBehind` read), then land on the
    /// clicked commit (`gitpoulpi_link::remote_checkout`). The status line says what the plain checkout would.
    CompareRemote {
        local: String,
        upstream: String,
        local_tip: Oid,
        remote_tip: Oid,
        /// `local` is the checked-out branch.
        is_head: bool,
        said: String,
    },
    /// Submit the push; open the form for the pair once it succeeded (a failed push stops there).
    PushThenPullRequest {
        action: Action,
        said: String,
        pr: gitpoulpi_link::ref_drop::PrDrop,
    },
}

impl Plan {
    fn submit(action: Action, said: String) -> Plan {
        Plan::Submit { action, said }
    }
}

/// Where a tag lives and which remotes have it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagPlace {
    pub local: bool,
    /// Every remote that has the tag, at this commit or another one.
    pub remotes: Vec<String>,
    pub place: Option<TagWhere>,
    /// The remotes that have it at another commit.
    pub differs_on: Vec<String>,
}

/// One answer of the tag delete question.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagScope {
    Local,
    Remote(String),
    Both(String),
}

impl Snapshot {
    pub fn new(refs: Vec<Ref>, stashes: Vec<Stash>) -> Self {
        Self {
            refs,
            stashes,
            graph: None,
            merge_ff: Default::default(),
            remotes: None,
        }
    }

    /// With the remotes, for the rows that depend on where a branch is pushed.
    pub fn with_remotes(mut self, remotes: Vec<gitpoulpi_core::domain::Remote>) -> Self {
        self.remotes = Some(remotes);
        self
    }

    /// With the Log's history and the repository's fast-forward policy, for the rows that need them.
    pub fn with_history(
        mut self,
        graph: gitpoulpi_core::domain::CommitGraph,
        merge_ff: gitpoulpi_core::domain::MergeFastForward,
    ) -> Self {
        self.graph = Some(graph);
        self.merge_ff = merge_ff;
        self
    }

    /// The remotes that have a branch here, sorted.
    pub fn remote_names(&self) -> Vec<String> {
        let mut out: Vec<String> = self
            .refs
            .iter()
            .filter_map(|r| match &r.kind {
                RefKind::RemoteBranch { remote, .. } => Some(remote.clone()),
                _ => None,
            })
            .collect();
        out.sort();
        out.dedup();
        out
    }

    /// The checked-out branch and its commit.
    pub fn head(&self) -> Option<(&str, Oid)> {
        self.refs.iter().find_map(|r| match (&r.kind, r.is_head) {
            (RefKind::LocalBranch { name }, true) => Some((name.as_str(), r.target)),
            _ => None,
        })
    }

    pub fn find(&self, target: &RefTarget) -> Option<&Ref> {
        let kind = target.kind()?;
        let name = target.name();
        self.refs.iter().find(|r| match (&r.kind, kind) {
            (RefKind::LocalBranch { name: n }, RefRowKind::Local) => *n == name,
            (RefKind::RemoteBranch { remote, name: n }, RefRowKind::Remote) => {
                format!("{remote}/{n}") == name
            }
            (RefKind::Tag { name: n }, RefRowKind::Tag) => *n == name,
            _ => false,
        })
    }

    /// The commit a ref or stash points at.
    pub fn oid_of(&self, target: &RefTarget) -> Option<Oid> {
        match target {
            RefTarget::Stash(id) => self.stash(*id).and_then(|s| s.commit),
            other => self.find(other).map(|r| r.target),
        }
    }

    pub fn stash(&self, id: u32) -> Option<&Stash> {
        self.stashes.iter().find(|s| s.id.0 == id)
    }

    pub fn tag_place(&self, name: &str) -> TagPlace {
        let Some(r) = self.find(&RefTarget::Tag(name.to_string())) else {
            return TagPlace::default();
        };
        let sync = r.tag_sync.clone().unwrap_or_default();
        let mut remotes = sync.pushed_to.clone();
        remotes.extend(sync.differs_on.iter().cloned());
        remotes.sort();
        remotes.dedup();
        TagPlace {
            local: sync.local,
            place: r.tag_where(),
            remotes,
            differs_on: sync.differs_on,
        }
    }
}

// -- checkout ---------------------------------------------------------------------------------------

/// Checkout of a row: a local branch or a tag directly; a remote branch through the local branch that
/// tracks it, or an offer to create one (never a raw checkout of the remote ref, which would detach).
pub fn checkout_plan(target: &RefTarget, snap: &Snapshot) -> Plan {
    match target {
        RefTarget::Local(name) => Plan::submit(
            Action::CheckoutBranch(name.clone()),
            msg::input::checking_out(name),
        ),
        RefTarget::Tag(name) => {
            if snap.tag_place(name).place == Some(TagWhere::Remote) {
                let place = snap.tag_place(name);
                return Plan::Say(msg::tag_where::msg_not_local(
                    name,
                    place.remotes.join(", "),
                ));
            }
            Plan::submit(
                Action::CheckoutBranch(name.clone()),
                msg::input::checking_out(name),
            )
        }
        RefTarget::Remote(name) => {
            match remote_checkout_plan(name, &snap.refs, &snap.remote_names()) {
                RemoteCheckout::CheckoutLocal { local } => {
                    let said = msg::git_actions::checking_out_tracks(&local, name);
                    match compare_plan(snap, &local, name, false, &said) {
                        Some(plan) => plan,
                        None => Plan::submit(Action::CheckoutBranch(local), said),
                    }
                }
                RemoteCheckout::AlreadyOnIt { local } => {
                    let said = msg::git_actions::checking_out_tracks(&local, name);
                    compare_plan(snap, &local, name, true, &said)
                        .unwrap_or_else(|| Plan::Say(msg::git_actions::already_on(&local, name)))
                }
                RemoteCheckout::OfferCreate { local, upstream } => Plan::Confirm {
                    title: msg::git_actions::offer_create(&upstream, &local),
                    lines: Vec::new(),
                    word: gitpoulpi_app::confirm_word::ConfirmWord::CreateBranch,
                    danger: false,
                    said: msg::git_actions::creating_tracking(&local, &upstream),
                    action: Action::BranchCreateTracking {
                        local_name: local,
                        upstream,
                    },
                },
                RemoteCheckout::NameTaken { local, tracks } => Plan::Say(match tracks {
                    Some(other) => msg::git_actions::name_taken_other(&local, other, name),
                    None => msg::git_actions::name_taken_none(&local),
                }),
            }
        }
        _ => Plan::Say(msg::input::SELECT_REF_REFS.get().to_string()),
    }
}

/// The comparison a double click on a remote branch starts, or `None` when the two are the same commit (or a
/// tip is unknown) and the plain thing is all there is.
fn compare_plan(
    snap: &Snapshot,
    local: &str,
    upstream: &str,
    is_head: bool,
    said: &str,
) -> Option<Plan> {
    let (local_tip, remote_tip) =
        gitpoulpi_link::remote_checkout::tips_to_compare(&snap.refs, local, upstream)?;
    Some(Plan::CompareRemote {
        local: local.to_string(),
        upstream: upstream.to_string(),
        local_tip,
        remote_tip,
        is_head,
        said: said.to_string(),
    })
}

// -- integrate --------------------------------------------------------------------------------------

fn local_ref<'a>(snap: &'a Snapshot, name: &str) -> Option<&'a Ref> {
    snap.find(&RefTarget::Local(name.to_string()))
}

/// Merge the local branch `name` into the checked-out one.
pub fn merge_plan(snap: &Snapshot, name: &str) -> Plan {
    match local_ref(snap, name) {
        Some(from) => Plan::submit(Action::Merge(from.clone()), msg::menu_ref::merging(name)),
        None => Plan::Say(msg::git_actions::NO_SUCH_LOCAL_BRANCH.get().to_string()),
    }
}

/// Rebase the checked-out branch onto the local branch `name`.
pub fn rebase_plan(snap: &Snapshot, name: &str) -> Plan {
    match local_ref(snap, name) {
        Some(onto) => Plan::submit(
            Action::Rebase(onto.clone()),
            msg::menu_ref::rebasing_onto(name),
        ),
        None => Plan::Say(msg::git_actions::NO_SUCH_LOCAL_BRANCH.get().to_string()),
    }
}

/// Why a fast-forward row is grayed out, from what the loaded refs already say.
pub fn ff_refusal(moving: &str, moving_at: Oid, to_at: Oid) -> Option<String> {
    let _ = moving;
    (moving_at == to_at).then(|| msg::menu_ref::FF_ALREADY_THERE.get().to_string())
}

/// Fast-forward `target` (a local branch, not the checked-out one) to the checked-out branch
/// (`to_current`), or the checked-out branch to `target` (a local or remote branch).
pub fn ff_plan(snap: &Snapshot, target: &RefTarget, to_current: bool) -> Plan {
    let Some((head_name, head_at)) = snap.head() else {
        return Plan::Say(msg::menu_ref::FF_DETACHED.get().to_string());
    };
    let name = target.name();
    let Some(this_at) = snap.oid_of(target) else {
        return Plan::Say(msg::git_actions::gone(&name, ""));
    };
    let (branch, to_at, label) = if to_current {
        (name.clone(), head_at, head_name.to_string())
    } else {
        (head_name.to_string(), this_at, name.clone())
    };
    let moving_at = if to_current { this_at } else { head_at };
    if let Some(why) = ff_refusal(&branch, moving_at, to_at) {
        return Plan::Say(why);
    }
    let said = msg::menu_ref::fast_forwarding(&branch, &label);
    Plan::submit(
        Action::FastForward {
            branch,
            target: to_at,
            target_label: label,
            checkout: false,
            commits: 0,
        },
        said,
    )
}

// -- delete -----------------------------------------------------------------------------------------

pub use gitpoulpi_app::ref_rules::DeleteTargets;

/// The branch's counterpart on the other side (the shared rule): what a Delete row acts on.
pub fn delete_targets(snap: &Snapshot, target: &RefTarget) -> DeleteTargets {
    match target.kind() {
        Some(kind) if kind != RefRowKind::Tag => {
            gitpoulpi_app::ref_rules::delete_targets(&snap.refs, kind, &target.name())
        }
        _ => DeleteTargets::default(),
    }
}

/// The refusal for deleting the checked-out branch.
pub fn checked_out_refusal(snap: &Snapshot, branch: &str) -> Option<String> {
    gitpoulpi_app::ref_rules::checked_out_refusal(&snap.refs, branch)
}

fn confirm(
    title: String,
    word: gitpoulpi_app::confirm_word::ConfirmWord,
    action: Action,
    said: String,
) -> Plan {
    Plan::Confirm {
        title,
        lines: Vec::new(),
        word,
        danger: true,
        action,
        said,
    }
}

fn delete_label() -> gitpoulpi_app::confirm_word::ConfirmWord {
    gitpoulpi_app::confirm_word::ConfirmWord::Delete
}

/// Delete a local branch: the daemon counts what the delete would lose first (`BranchDeleteCheck`, nothing
/// deleted); its answer opens the confirmation, with the warning when commits would be lost, or the
/// question for the checked-out branch (check out another one, then delete). The terminal UI's
/// `RefContextAction::DeleteBranch`.
pub fn delete_branch_plan(_snap: &Snapshot, name: &str) -> Plan {
    Plan::submit(Action::BranchDeleteCheck(name.to_string()), String::new())
}

/// Delete the remote twin of a branch, and with `both` the local branch as well.
pub fn delete_remote_plan(snap: &Snapshot, target: &RefTarget, both: bool) -> Plan {
    let name = target.name();
    let t = delete_targets(snap, target);
    match (t.local, t.remote) {
        (_, None) => Plan::Say(msg::menu_ref::no_remote_branch(&name)),
        (None, Some(_)) if both => Plan::Say(msg::menu_ref::no_local_branch(&name)),
        (local, Some((remote, branch))) => {
            if let Some(why) = both
                .then(|| local.as_deref().and_then(|l| checked_out_refusal(snap, l)))
                .flatten()
            {
                return Plan::Say(why);
            }
            let and_local = both.then_some(local).flatten();
            let prompt = match &and_local {
                Some(l) => msg::menu_ref::confirm_delete_both(l, &remote, &branch),
                None => msg::menu_ref::confirm_delete_remote(&branch, &remote),
            };
            let said = msg::menu_ref::fetching(&remote);
            confirm(
                prompt,
                delete_label(),
                Action::BranchDeleteRemote {
                    remote,
                    name: branch,
                    and_local,
                },
                said,
            )
        }
    }
}

/// The rows of the tag delete question, as the terminal UI orders them: local first, then per remote its
/// remote-only and its both-places delete. A tag with no local ref has no local rows.
pub fn tag_scopes(has_local: bool, remotes: &[String]) -> Vec<TagScope> {
    let mut out = Vec::new();
    if has_local {
        out.push(TagScope::Local);
    }
    for r in remotes {
        out.push(TagScope::Remote(r.clone()));
        if has_local {
            out.push(TagScope::Both(r.clone()));
        }
    }
    out
}

/// What deleting a tag asks. A tag only here is deleted after a plain confirm; a tag on one remote and
/// nowhere local goes straight to that remote's confirm; every other case asks where first (`Err`
/// carries the rows). `want_remote` (the palette's "delete from remote") starts on the remote row.
pub enum TagDelete {
    Say(String),
    Plan(Box<Plan>),
    /// Ask where: the rows, and the index of the one to select first.
    Ask(Vec<TagScope>, usize),
}

pub fn tag_delete_start(snap: &Snapshot, name: &str, want_remote: bool) -> TagDelete {
    let place = snap.tag_place(name);
    match (place.local, place.remotes.as_slice()) {
        (true, []) => TagDelete::Plan(Box::new(tag_scope_plan(snap, name, &TagScope::Local, &[]))),
        (false, []) => TagDelete::Say(msg::menu_ref::no_remote_has(name)),
        (false, [only]) => TagDelete::Plan(Box::new(tag_scope_plan(
            snap,
            name,
            &TagScope::Remote(only.clone()),
            &place.remotes,
        ))),
        _ => {
            let rows = tag_scopes(place.local, &place.remotes);
            let first = if want_remote {
                rows.iter()
                    .position(|o| matches!(o, TagScope::Remote(_)))
                    .unwrap_or(0)
            } else {
                0
            };
            TagDelete::Ask(rows, first)
        }
    }
}

/// The plan of one scope answer. Local never asks when no remote has the tag; with a remote involved it
/// goes through a confirm naming the remote (outward-facing, not undoable on the remote side).
pub fn tag_scope_plan(_snap: &Snapshot, name: &str, scope: &TagScope, on: &[String]) -> Plan {
    use msg::tag_where as t;
    match scope {
        TagScope::Local if on.is_empty() => confirm(
            msg::menu_ref::confirm_delete_tag(name),
            delete_label(),
            Action::TagDelete(name.to_string()),
            msg::input::delete_tag(name),
        ),
        // Runs at once: it loses no work (Undo restores it, a fetch can bring it back). The link's own
        // action says where the tag is still, as the terminal UI's `TagDeleteKeepRemote`.
        TagScope::Local => Plan::submit(
            Action::TagDeleteKeepRemote {
                name: name.to_string(),
                remotes: on.to_vec(),
            },
            t::msg_deleted_local_still(name, on.join(", ")),
        ),
        TagScope::Remote(remote) => confirm(
            t::confirm_remote(name, remote),
            delete_label(),
            Action::TagDeleteRemote {
                remote: remote.clone(),
                name: name.to_string(),
            },
            t::msg_deleted_remote(name, remote),
        ),
        TagScope::Both(remote) => confirm(
            t::confirm_both(name, remote),
            delete_label(),
            Action::TagDeleteBoth {
                remote: remote.clone(),
                name: name.to_string(),
            },
            t::msg_deleted_both(name, remote),
        ),
    }
}

/// What one answer of the tag delete question does, in words (shown under the choices).
pub fn tag_scope_detail(scope: &TagScope, on: &[String]) -> String {
    use msg::tag_where as t;
    match scope {
        TagScope::Local => t::detail_local(on.join(", ")),
        TagScope::Remote(r) => t::detail_remote(r),
        TagScope::Both(r) => t::detail_both(r),
    }
}

/// The label of one answer of the tag delete question.
pub fn tag_scope_label(scope: &TagScope) -> String {
    use msg::tag_where as t;
    match scope {
        TagScope::Local => t::OPT_LOCAL.get().to_string(),
        TagScope::Remote(r) => t::opt_remote(r),
        TagScope::Both(r) => t::opt_both(r),
    }
}

// -- the calls --------------------------------------------------------------------------------------

impl Backend {
    /// Submits a plan's action (the caller has asked first when the plan said to).
    pub fn run_plan_action(&self, action: Action) {
        self.submit(action);
    }

    /// Creates the branch `name` at `at` and checks it out, as the terminal UI does (the link action
    /// creates, then checks out).
    pub fn create_branch_and_checkout(&self, name: String, at: Oid) {
        self.submit(Action::BranchCreate { name, at });
    }

    /// Creates the branch `name` at `at` and leaves HEAD where it is: the daemon operation itself, which
    /// the daemon journals like any other (Undo removes the branch).
    pub fn create_branch_only(
        &self,
        name: &str,
        at: Oid,
    ) -> impl std::future::Future<Output = Result<(), String>> + Send + 'static {
        let call = self.call::<serde_json::Value>(
            gitpoulpi_core::domain::OperationKind::BranchCreate,
            serde_json::json!({ "name": name, "at": at }),
        );
        async move { call.await.map(|_| ()) }
    }

    /// Creates a tag: lightweight, or annotated when `message` is given.
    pub fn create_tag(&self, name: String, at: Oid, message: Option<String>) {
        self.submit(match message {
            Some(message) => Action::TagCreateAnnotated { name, at, message },
            None => Action::TagCreate { name, at },
        });
    }

    /// Stashes the working changes (untracked files included, as the terminal UI does), with a message
    /// when one is given.
    pub fn stash_push(&self, message: Option<String>) {
        self.submit(match message {
            Some(message) => Action::StashPushWith { message },
            None => Action::StashPush,
        });
    }

    /// Sets (or with `None` unsets) a branch's upstream.
    pub fn set_upstream(&self, branch: String, upstream: Option<String>) {
        self.submit(Action::BranchSetUpstream { branch, upstream });
    }
}

#[cfg(test)]
mod tests;
