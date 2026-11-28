//! Items for the tests of this module: the real board, folded from one
//! cloned repository (`/repos/app`) with a request and an issue assigned to
//! the viewer, so a test changes the public
//! fields it is about and nothing else.

use std::path::PathBuf;

use gitpoulpi_hosting::{IssueSummary, PullRequestState, PullRequestSummary};
use gitpoulpi_session::RadarState;

use super::account::CloneIndex;
use super::model::{Board, BoardInput, Item, ItemKind};
use super::worker::{empty_snapshot, RepoAnswer};
use crate::hosting_task::{IssuesTarget, ProfileRef};

/// The request `#1` and the issue `#2` of `acme/app`, as the Radar lists them.
pub(crate) fn items() -> Vec<Item> {
    let mut snap = empty_snapshot();
    snap.can_pulls = true;
    snap.project = "acme/app".into();
    snap.prs = vec![PullRequestSummary {
        number: 1,
        iid_label: "#1".into(),
        title: "Change 1".into(),
        state: PullRequestState::Open,
        source_branch: "feat-1".into(),
        target_branch: "main".into(),
        source_project: None,
        author: "ann".into(),
        web_url: "https://github.com/acme/app/pull/1".into(),
        updated_at: "2026-10-05T00:00:00Z".into(),
        review_requested: false,
        assignees: vec![],
        reviewers: vec![],
        checks: None,
        has_conflicts: None,
    }];
    snap.issues = vec![IssueSummary {
        number: 2,
        iid_label: "#2".into(),
        reference: "#2".into(),
        title: "Issue 2".into(),
        author: "ann".into(),
        assignees: vec!["kai".into()],
        updated_at: "2026-10-01T00:00:00Z".into(),
        ..IssueSummary::default()
    }];
    snap.issues_target = Some(IssuesTarget {
        profile: ProfileRef {
            id: "gh".into(),
            label: "GitHub".into(),
            kind: gitpoulpi_config::IntegrationKind::Github,
        },
        project: "acme/app".into(),
        chosen: true,
    });
    let answers = [RepoAnswer {
        path: PathBuf::from("/repos/app"),
        name: "app".into(),
        host: "github.com".into(),
        me: "kai".into(),
        snapshot: snap,
        cached: false,
        round: 1,
        paused: None,
    }];
    let state = RadarState::default();
    let mut board = Board::build(&BoardInput {
        answers: &answers,
        accounts: &[],
        clones: &CloneIndex::default(),
        wips: &[],
        state: &state,
        now: 1_790_000_000,
    });
    board.items.sort_by_key(|i| i.number);
    board.items
}

/// The request.
pub(crate) fn request() -> Item {
    items()
        .into_iter()
        .find(|i| i.kind == ItemKind::Pr)
        .expect("a request")
}

/// The issue.
pub(crate) fn issue() -> Item {
    items()
        .into_iter()
        .find(|i| i.kind == ItemKind::Issue)
        .expect("an issue")
}
