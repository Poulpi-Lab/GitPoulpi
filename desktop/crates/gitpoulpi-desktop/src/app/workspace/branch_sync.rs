//! "Pull all branches", the question asked before the run when a branch that is behind its upstream is checked
//! out in another worktree (the terminal UI's `branch_sync_dialog`): update those worktrees too, skip them, or
//! cancel. With no such branch the run starts at once, as `worktrees: skip`.
//!
//! The candidates are the terminal UI's: a local branch (not the checked-out one) with an upstream whose tip
//! differs from the upstream's. The daemon says which are checked out elsewhere (`Worktrees`) and which are only
//! behind (the merge base of the branch and its upstream is the branch's own tip).

use gitpoulpi_core::domain::{
    FetchOptions, Oid, OperationKind, PullAllBranchesRequest, PullMode, Ref, RefKind, Worktree,
    WorktreePolicy,
};
use gitpoulpi_i18n::msg::branch_sync as m;
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::Workspace;
use crate::app::actions::with_workspace;
use crate::dialogs::{self, Choice, Spec};

/// The most branches listed before "and N more".
const MAX_LISTED: usize = 6;

/// A branch the refs say may be behind its upstream.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub branch: String,
    pub tip: Oid,
    pub upstream_tip: Oid,
}

/// The local branches (not the checked-out one) whose tip differs from their remote-tracking branch's: the
/// only ones that can be behind.
pub fn candidates(refs: &[Ref]) -> Vec<Candidate> {
    refs.iter()
        .filter(|r| !r.is_head)
        .filter_map(|r| {
            let RefKind::LocalBranch { name } = &r.kind else {
                return None;
            };
            let upstream = r.upstream.as_deref()?;
            let upstream_tip = refs.iter().find_map(|o| match &o.kind {
                RefKind::RemoteBranch { remote, name }
                    if format!("{remote}/{name}") == upstream =>
                {
                    Some(o.target)
                }
                _ => None,
            })?;
            (upstream_tip != r.target).then(|| Candidate {
                branch: name.clone(),
                tip: r.target,
                upstream_tip,
            })
        })
        .collect()
}

/// The answers, in the dialog's order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Update,
    Skip,
    Cancel,
}

pub const ANSWERS: [Answer; 3] = [Answer::Update, Answer::Skip, Answer::Cancel];

fn run(head_mode: Option<PullMode>, opts: FetchOptions, worktrees: WorktreePolicy) -> Action {
    Action::PullAllBranches(PullAllBranchesRequest {
        fetch: true,
        fetch_opts: opts,
        head_mode,
        worktrees,
    })
}

/// What an answer sends; nothing for Cancel.
pub fn answered(answer: Answer, head_mode: Option<PullMode>, opts: FetchOptions) -> Option<Action> {
    match answer {
        Answer::Update => Some(run(head_mode, opts, WorktreePolicy::Update)),
        Answer::Skip => Some(run(head_mode, opts, WorktreePolicy::Skip)),
        Answer::Cancel => None,
    }
}

/// The question's spec: the question and the branches with their worktrees, then the three answers, each
/// explained under the list while it is the selected one.
pub fn spec(list: &[(String, String)]) -> Spec {
    let shown = list.len().min(MAX_LISTED);
    let mut lines = vec![m::DLG_QUESTION.get().to_string(), String::new()];
    lines.extend(
        list.iter()
            .take(shown)
            .map(|(branch, path)| format!("  {}", m::row(branch, path))),
    );
    if list.len() > shown {
        lines.push(format!("  {}", m::more((list.len() - shown) as u64)));
    }
    let choice = |a: Answer| match a {
        Answer::Update => Choice::new(m::OPT_UPDATE.get()).detail(m::DETAIL_UPDATE.get()),
        Answer::Skip => Choice::new(m::OPT_SKIP.get()).detail(m::DETAIL_SKIP.get()),
        Answer::Cancel => Choice::new(m::OPT_CANCEL.get()).detail(m::DETAIL_CANCEL.get()),
    };
    Spec {
        title: m::DLG_TITLE.get().to_string(),
        lines,
        choices: ANSWERS.iter().map(|a| choice(*a)).collect(),
        hint: m::DLG_HINT.get().to_string(),
        highlight_first: true,
        yes_no_keys: false,
    }
}

/// The behind branches that are checked out in another worktree, sorted by name, with the folder.
pub fn elsewhere(
    candidates: &[Candidate],
    worktrees: &[Worktree],
    bases: &[(String, Option<Oid>)],
) -> Vec<(String, String)> {
    let mut list: Vec<(String, String)> = candidates
        .iter()
        .filter_map(|c| {
            let wt = worktrees
                .iter()
                .find(|w| w.branch.as_deref() == Some(c.branch.as_str()))?;
            let base = bases.iter().find(|(b, _)| *b == c.branch)?.1;
            // Only behind: the merge base is the branch's own tip.
            (base == Some(c.tip)).then(|| (c.branch.clone(), wt.path.display().to_string()))
        })
        .collect();
    list.sort();
    list
}

impl Workspace {
    /// Starts "Pull all branches": at once when no candidate exists, else after the worktree check (and the
    /// question, when a behind branch is checked out elsewhere).
    pub(super) fn start_pull_all_branches(
        &mut self,
        head_mode: Option<PullMode>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let opts = gitpoulpi_link::live_settings::fetch_options();
        let refs = self.refs_snapshot(cx).refs;
        let cands = candidates(&refs);
        if cands.is_empty() {
            self.backend
                .submit(run(head_mode, opts, WorktreePolicy::Skip));
            return;
        }
        let worktrees = self.backend.worktrees();
        let backend = self.backend.clone();
        cx.spawn_in(window, async move |this, cx| {
            let worktrees = worktrees.await.unwrap_or_default();
            let mut bases = Vec::new();
            for c in &cands {
                if worktrees
                    .iter()
                    .any(|w| w.branch.as_deref() == Some(c.branch.as_str()))
                {
                    let base = backend
                        .call::<Option<Oid>>(
                            OperationKind::MergeBase,
                            serde_json::json!({ "a": c.tip, "b": c.upstream_tip }),
                        )
                        .await
                        .ok()
                        .flatten();
                    bases.push((c.branch.clone(), base));
                }
            }
            let list = elsewhere(&cands, &worktrees, &bases);
            let _ = this.update_in(cx, |this, window, cx| {
                if list.is_empty() {
                    this.backend
                        .submit(run(head_mode, opts, WorktreePolicy::Skip));
                    return;
                }
                dialogs::open_list(
                    window,
                    cx,
                    spec(&list),
                    0,
                    move |ix, cx| {
                        let Some(action) = ANSWERS
                            .get(ix)
                            .and_then(|a| answered(*a, head_mode, opts.clone()))
                        else {
                            return;
                        };
                        with_workspace(cx, move |ws, _, _| ws.backend.submit(action));
                    },
                    || {},
                );
            });
        })
        .detach();
    }
}
