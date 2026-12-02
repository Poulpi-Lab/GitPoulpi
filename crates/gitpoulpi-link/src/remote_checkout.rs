//! Double click (or `Enter`) on a remote-tracking branch whose local branch exists: land on the commit that
//! was clicked, not just on the local branch. The decision both frontends share; the comparison itself (one
//! `AheadBehind` read) and what is done with the verdict are the frontend's.
//!
//! - **behind** (fast-forwardable): one `FastForward` with `checkout`, so the checkout and the move are one
//!   journal entry and one Undo; already on the branch, a plain fast-forward;
//! - **diverged**: the branch is checked out (same rules as any checkout), then merge or rebase is asked;
//!   nothing is ever reset silently;
//! - **up to date or ahead**: the plain checkout.

use gitpoulpi_core::domain::{Oid, Ref, RefKind};

/// The tips of the local branch `local` and of the remote-tracking branch `upstream` (`origin/x`), when
/// there is something to compare: `None` when either is unknown or both are the same commit (the caller
/// does the plain thing).
pub fn tips_to_compare(refs: &[Ref], local: &str, upstream: &str) -> Option<(Oid, Oid)> {
    let local_tip = refs.iter().find_map(|r| match &r.kind {
        RefKind::LocalBranch { name } if name == local => Some(r.target),
        _ => None,
    })?;
    let remote_tip = refs.iter().find_map(|r| match &r.kind {
        RefKind::RemoteBranch { remote, name } if format!("{remote}/{name}") == upstream => {
            Some(r.target)
        }
        _ => None,
    })?;
    (local_tip != remote_tip).then_some((local_tip, remote_tip))
}

/// What to do once the two are compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    /// Fast-forward the local branch to the remote one, checking it out first (one journal entry) unless it
    /// is checked out already; `commits` is how many commits it moves.
    FastForward { checkout: bool, commits: u32 },
    /// The two each have commits the other lacks: ask merge or rebase, after checking the branch out first
    /// when `checkout_first` (it is not the checked-out one).
    Diverged { checkout_first: bool },
    /// Up to date or ahead: check the branch out (`checkout`), or say it already is.
    Plain { checkout: bool },
}

/// The verdict for a local branch `ahead` / `behind` its remote-tracking branch; `is_head`: the local branch
/// is the checked-out one.
pub fn next(ahead: u32, behind: u32, is_head: bool) -> Next {
    if behind > 0 && ahead == 0 {
        return Next::FastForward {
            checkout: !is_head,
            commits: behind,
        };
    }
    if behind > 0 {
        return Next::Diverged {
            checkout_first: !is_head,
        };
    }
    Next::Plain { checkout: !is_head }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn branch(kind: RefKind, at: u8) -> Ref {
        Ref {
            kind,
            target: Oid([at; 20]),
            visibility: Default::default(),
            is_head: false,
            upstream: None,
            tag_sync: None,
            multi_remote: None,
        }
    }

    #[test]
    fn only_behind_fast_forwards_with_the_checkout_unless_already_there() {
        assert_eq!(
            next(0, 2, false),
            Next::FastForward {
                checkout: true,
                commits: 2
            }
        );
        assert_eq!(
            next(0, 2, true),
            Next::FastForward {
                checkout: false,
                commits: 2
            }
        );
    }

    #[test]
    fn diverged_asks_and_up_to_date_or_ahead_is_a_plain_checkout() {
        assert_eq!(
            next(1, 3, false),
            Next::Diverged {
                checkout_first: true
            }
        );
        assert_eq!(
            next(1, 3, true),
            Next::Diverged {
                checkout_first: false
            }
        );
        assert_eq!(next(0, 0, false), Next::Plain { checkout: true });
        assert_eq!(next(4, 0, true), Next::Plain { checkout: false });
    }

    #[test]
    fn the_tips_are_compared_only_when_they_differ() {
        let local = branch(RefKind::LocalBranch { name: "x".into() }, 1);
        let remote = |at| {
            branch(
                RefKind::RemoteBranch {
                    remote: "origin".into(),
                    name: "x".into(),
                },
                at,
            )
        };
        assert_eq!(
            tips_to_compare(&[local.clone(), remote(2)], "x", "origin/x"),
            Some((Oid([1; 20]), Oid([2; 20])))
        );
        assert_eq!(
            tips_to_compare(&[local.clone(), remote(1)], "x", "origin/x"),
            None
        );
        assert_eq!(tips_to_compare(&[local], "x", "origin/x"), None);
    }
}
