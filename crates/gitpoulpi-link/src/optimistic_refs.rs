//! Optimistic display of ref actions (`general.optimistic_display`, off by
//! default): a branch delete removes its pill at once, a fast-forward moves
//! it, a new tag appears, before the daemon has answered.
//!
//! Display only, and never something to act on:
//!
//! * the frontend shows [`PendingRefs::view`] of the real refs: the real list
//!   with every pending action's expected change applied, plus the refs that
//!   are pending (drawn as such);
//! * an action that touches a pending ref is refused with a reason
//!   ([`PendingRefs::refusal`]) instead of being sent: a second action on a
//!   branch that is still being deleted, or on a tag that does not exist
//!   yet, would act on a guess;
//! * a pending action that the daemon answered stays pending until a refresh
//!   that started after the answer brings the real refs
//!   ([`PendingRefs::confirm`]); one that failed is taken back at once and
//!   the frontend says so ([`PendingRefs::take_rolled_back`]).
//!
//! The pure parts ([`expect`], [`touched`]) are what both frontends share.

use std::sync::atomic::{AtomicBool, Ordering};

use gitpoulpi_core::domain::{Oid, Ref, RefKind, RefVisibility};

use crate::client::Action;

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Publishes `general.optimistic_display` (start-up and every change; live).
pub fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// A ref by kind and name, as actions name them.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum RefKey {
    Local(String),
    Remote { remote: String, name: String },
    Tag(String),
}

impl RefKey {
    pub fn of(kind: &RefKind) -> Self {
        match kind {
            RefKind::LocalBranch { name } => Self::Local(name.clone()),
            RefKind::RemoteBranch { remote, name } => Self::Remote {
                remote: remote.clone(),
                name: name.clone(),
            },
            RefKind::Tag { name } => Self::Tag(name.clone()),
        }
    }

    /// How a message names it (`main`, `origin/main`, `v1.2`).
    pub fn label(&self) -> String {
        match self {
            Self::Local(name) | Self::Tag(name) => name.clone(),
            Self::Remote { remote, name } => format!("{remote}/{name}"),
        }
    }

    fn matches(&self, r: &Ref) -> bool {
        Self::of(&r.kind) == *self
    }
}

/// The refs `action` names: what it changes, and for the refusal check
/// what it reads. Actions that name no ref give none.
pub fn touched(action: &Action) -> Vec<RefKey> {
    use Action as A;
    let local = |n: &str| RefKey::Local(n.to_string());
    let tag = |n: &str| RefKey::Tag(n.to_string());
    let remote_branch = |remote: &str, name: &str| RefKey::Remote {
        remote: remote.to_string(),
        name: name.to_string(),
    };
    match action {
        A::BranchCreate { name, .. } | A::BranchDelete(name) | A::CheckoutBranch(name) => {
            vec![local(name)]
        }
        A::BranchCreateTracking { local_name, .. } => vec![local(local_name)],
        A::BranchRename { old_name, new_name } => vec![local(old_name), local(new_name)],
        A::BranchDeleteRemote {
            remote,
            name,
            and_local,
        } => {
            let mut keys = vec![remote_branch(remote, name)];
            keys.extend(and_local.as_deref().map(local));
            keys
        }
        A::FastForward { branch, .. } => vec![local(branch)],
        A::TagCreate { name, .. }
        | A::TagCreateAnnotated { name, .. }
        | A::TagDelete(name)
        | A::TagAnnotate { name, .. }
        | A::TagMove { name, .. }
        | A::TagMergeBranch { name, .. }
        | A::TagDeleteRemote { name, .. }
        | A::TagDeleteBoth { name, .. }
        | A::TagDeleteKeepRemote { name, .. }
        | A::TagFetch { name, .. }
        | A::TagTakeRemote { name, .. }
        | A::TagForcePush { name, .. } => vec![tag(name)],
        A::Merge(r) | A::Rebase(r) => vec![RefKey::of(&r.kind)],
        A::CheckoutThen { branch, then } => {
            let mut keys = vec![local(branch)];
            keys.extend(touched(then));
            keys
        }
        A::AutoStashed(inner) | A::AllowSensitive(inner) => touched(inner),
        _ => Vec::new(),
    }
}

/// `refs` as they will be once `action` has run, or `None` for an action
/// shown only when its answer comes (anything that touches files, the
/// network side of a remote branch, or a ref that is not in `refs`).
pub fn expect(refs: &[Ref], action: &Action) -> Option<Vec<Ref>> {
    use Action as A;
    let mut out = refs.to_vec();
    let find = |out: &[Ref], key: &RefKey| out.iter().position(|r| key.matches(r));
    match action {
        A::BranchDelete(name) => {
            let i = find(&out, &RefKey::Local(name.clone()))?;
            if out[i].is_head {
                return None; // git refuses; never show it gone
            }
            out.remove(i);
        }
        A::BranchDeleteRemote {
            remote,
            name,
            and_local,
        } => {
            let i = find(
                &out,
                &RefKey::Remote {
                    remote: remote.clone(),
                    name: name.clone(),
                },
            )?;
            out.remove(i);
            if let Some(local) = and_local {
                if let Some(j) = find(&out, &RefKey::Local(local.clone())) {
                    if !out[j].is_head {
                        out.remove(j);
                    }
                }
            }
        }
        A::BranchRename { old_name, new_name } => {
            if find(&out, &RefKey::Local(new_name.clone())).is_some() {
                return None;
            }
            let i = find(&out, &RefKey::Local(old_name.clone()))?;
            out[i].kind = RefKind::LocalBranch {
                name: new_name.clone(),
            };
        }
        A::BranchCreate { name, at } => {
            if find(&out, &RefKey::Local(name.clone())).is_some() {
                return None;
            }
            out.push(new_ref(RefKind::LocalBranch { name: name.clone() }, *at));
        }
        A::TagCreate { name, at } | A::TagCreateAnnotated { name, at, .. } => {
            if find(&out, &RefKey::Tag(name.clone())).is_some() {
                return None;
            }
            out.push(new_ref(RefKind::Tag { name: name.clone() }, *at));
        }
        A::TagDelete(name)
        | A::TagDeleteBoth { name, .. }
        | A::TagDeleteKeepRemote { name, .. } => {
            let i = find(&out, &RefKey::Tag(name.clone()))?;
            out.remove(i);
        }
        A::TagMove { name, target, .. } => {
            let i = find(&out, &RefKey::Tag(name.clone()))?;
            out[i].target = *target;
        }
        A::FastForward {
            branch,
            target,
            checkout,
            ..
        } => {
            let i = find(&out, &RefKey::Local(branch.clone()))?;
            out[i].target = *target;
            if *checkout {
                for r in &mut out {
                    r.is_head = false;
                }
                out[i].is_head = true;
            }
        }
        _ => return None,
    }
    Some(out)
}

/// Whether `action` is one [`expect`] can show in advance (whatever the refs).
pub fn supported(action: &Action) -> bool {
    use Action as A;
    matches!(
        action,
        A::BranchDelete(_)
            | A::BranchDeleteRemote { .. }
            | A::BranchRename { .. }
            | A::BranchCreate { .. }
            | A::TagCreate { .. }
            | A::TagCreateAnnotated { .. }
            | A::TagDelete(_)
            | A::TagDeleteBoth { .. }
            | A::TagDeleteKeepRemote { .. }
            | A::TagMove { .. }
            | A::FastForward { .. }
    )
}

fn new_ref(kind: RefKind, target: Oid) -> Ref {
    Ref {
        kind,
        target,
        visibility: RefVisibility::Shown,
        is_head: false,
        upstream: None,
        tag_sync: None,
        multi_remote: None,
    }
}

struct Entry {
    action: Action,
    label: String,
    keys: Vec<RefKey>,
    /// The link operation running it, once it started.
    op: Option<u64>,
    /// The generation at which its successful answer was taken in.
    answered_at: Option<u64>,
}

/// The actions shown in advance and not yet confirmed (held by the link's
/// `Activity`).
#[derive(Default)]
pub struct PendingRefs {
    entries: Vec<Entry>,
    /// Moves on every change, so the frontend knows to recompute its view.
    generation: u64,
    rolled_back: Vec<String>,
}

impl PendingRefs {
    pub fn generation(&self) -> u64 {
        self.generation
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Records a submitted action, when the setting is on and it is one that
    /// can be shown in advance.
    pub fn submitted(&mut self, action: &Action, label: String) {
        if !enabled() || !supported(action) {
            return;
        }
        self.entries.push(Entry {
            action: action.clone(),
            label,
            keys: touched(action),
            op: None,
            answered_at: None,
        });
        self.generation += 1;
    }

    /// Ties the link operation `op` to the oldest unbound entry for `action`.
    pub fn started(&mut self, action: &Action, op: u64) {
        if let Some(e) = self
            .entries
            .iter_mut()
            .find(|e| e.op.is_none() && e.action == *action)
        {
            e.op = Some(op);
        }
    }

    /// Operation `op` was answered. Success keeps the entry until a refresh
    /// from `generation` on confirms it; a failure takes it back now.
    pub fn finished(&mut self, op: u64, ok: bool, generation: u64) {
        let Some(i) = self.entries.iter().position(|e| e.op == Some(op)) else {
            return;
        };
        if ok {
            self.entries[i].answered_at = Some(generation);
        } else {
            let entry = self.entries.remove(i);
            self.rolled_back.push(entry.label);
        }
        self.generation += 1;
    }

    /// A refresh started at `generation` brought the real refs: every action
    /// answered at or before it is now shown for real.
    pub fn confirm(&mut self, generation: u64) {
        let before = self.entries.len();
        self.entries
            .retain(|e| e.answered_at.is_none_or(|at| at > generation));
        if self.entries.len() != before {
            self.generation += 1;
        }
    }

    /// The labels of the actions taken back since the last call.
    pub fn take_rolled_back(&mut self) -> Vec<String> {
        std::mem::take(&mut self.rolled_back)
    }

    /// Why `action` must wait: it names a ref a pending action changes.
    /// Returns `(ref, pending action's label)`.
    pub fn refusal(&self, action: &Action) -> Option<(String, String)> {
        let wanted = touched(action);
        self.entries.iter().find_map(|e| {
            e.keys
                .iter()
                .find(|k| wanted.contains(k))
                .map(|k| (k.label(), e.label.clone()))
        })
    }

    /// `real` with every pending action's change applied, and the refs that
    /// are pending. `None` when nothing is pending.
    pub fn view(&self, real: &[Ref]) -> Option<(Vec<Ref>, Vec<RefKey>)> {
        if self.entries.is_empty() {
            return None;
        }
        let mut shown = real.to_vec();
        let mut keys = Vec::new();
        for e in &self.entries {
            // A change the real refs already show (or that no longer
            // applies) is left as it is; the ref still reads as pending.
            if let Some(next) = expect(&shown, &e.action) {
                shown = next;
            }
            keys.extend(e.keys.iter().cloned());
        }
        Some((shown, keys))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> Oid {
        Oid([n; 20])
    }

    fn branch(name: &str, at: u8, head: bool) -> Ref {
        Ref {
            is_head: head,
            ..new_ref(RefKind::LocalBranch { name: name.into() }, oid(at))
        }
    }

    fn refs() -> Vec<Ref> {
        vec![
            branch("main", 1, true),
            branch("feature", 2, false),
            Ref {
                ..new_ref(
                    RefKind::RemoteBranch {
                        remote: "origin".into(),
                        name: "feature".into(),
                    },
                    oid(3),
                )
            },
        ]
    }

    fn names(refs: &[Ref]) -> Vec<String> {
        refs.iter()
            .map(|r| format!("{}@{}", RefKey::of(&r.kind).label(), r.target.0[0]))
            .collect()
    }

    #[test]
    fn the_expected_refs_of_each_supported_action() {
        let r = refs();
        let del = expect(&r, &Action::BranchDelete("feature".into())).unwrap();
        assert_eq!(names(&del), ["main@1", "origin/feature@3"]);
        assert!(
            expect(&r, &Action::BranchDelete("main".into())).is_none(),
            "the checked-out branch is never shown deleted"
        );
        let ff = expect(
            &r,
            &Action::FastForward {
                branch: "feature".into(),
                target: oid(3),
                target_label: "origin/feature".into(),
                checkout: false,
                commits: 1,
            },
        )
        .unwrap();
        assert_eq!(names(&ff), ["main@1", "feature@3", "origin/feature@3"]);
        let tag = expect(
            &r,
            &Action::TagCreate {
                name: "v1".into(),
                at: oid(1),
            },
        )
        .unwrap();
        assert_eq!(names(&tag).last().unwrap(), "v1@1");
        let remote = expect(
            &r,
            &Action::BranchDeleteRemote {
                remote: "origin".into(),
                name: "feature".into(),
                and_local: Some("feature".into()),
            },
        )
        .unwrap();
        assert_eq!(names(&remote), ["main@1"]);
        assert!(expect(&r, &Action::StageAll).is_none());
    }

    #[test]
    fn a_pending_ref_refuses_a_second_action_and_a_failure_takes_it_back() {
        set_enabled(true);
        let mut pending = PendingRefs::default();
        let delete = Action::BranchDelete("feature".into());
        pending.submitted(&delete, "Deleting feature".into());
        pending.started(&delete, 7);
        let (shown, keys) = pending.view(&refs()).unwrap();
        assert_eq!(names(&shown), ["main@1", "origin/feature@3"]);
        assert_eq!(keys, [RefKey::Local("feature".into())]);
        assert_eq!(
            pending.refusal(&Action::CheckoutBranch("feature".into())),
            Some(("feature".into(), "Deleting feature".into()))
        );
        assert!(pending
            .refusal(&Action::CheckoutBranch("main".into()))
            .is_none());
        pending.finished(7, false, 10);
        assert!(pending.view(&refs()).is_none(), "taken back");
        assert_eq!(pending.take_rolled_back(), ["Deleting feature"]);
    }

    #[test]
    fn an_answered_action_stays_pending_until_a_later_refresh() {
        set_enabled(true);
        let mut pending = PendingRefs::default();
        let delete = Action::BranchDelete("feature".into());
        pending.submitted(&delete, "Deleting feature".into());
        pending.started(&delete, 3);
        pending.finished(3, true, 20);
        pending.confirm(19);
        assert!(!pending.is_empty(), "a refresh from before the answer");
        pending.confirm(20);
        assert!(pending.is_empty());
    }
}
