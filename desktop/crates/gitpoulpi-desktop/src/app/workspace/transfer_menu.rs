//! The dropdowns of the toolbar's Pull and Push arrows, the terminal UI's own lists (`remotes_ui/groups.rs`):
//! group-aware rows for a branch with extra push targets or pull sources, one row per remote otherwise, Fetch
//! All and the pull modes, Pull all branches. The rows are plain data ([`rows`]) so the order and wording can
//! be asserted; [`Workspace::run_transfer`] runs one.

use gitpoulpi_config::PullButtonMode;
use gitpoulpi_core::domain::{
    PullOptions, PushOptions, Ref, RefKind, RemoteTargetState, TargetRole,
};
use gitpoulpi_i18n::msg::remotes as m;
use gitpoulpi_link::ref_drop::{default_remote, head_branch, push_action};
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::git_sync::{core_pull_mode, pull_setting};
use super::Workspace;
use crate::commands::git_ops::GitOp;

/// Which arrow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::app) enum Menu {
    Pull,
    Push,
}

/// What a row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum Act {
    FetchAll,
    PullMode(PullButtonMode),
    PullAllBranches(Option<PullButtonMode>),
    PullAllSources,
    PullOne {
        remote: String,
        branch: String,
    },
    PushAllTargets,
    PushOne {
        remote: String,
        branch: String,
    },
    PushTo(String),
    PushSelected,
    RemotesOf(String),
    /// The identity line: opens the SSH & credentials page that chose it.
    OpenRepoAuth,
    /// The answers of the questions the link raises (`autostash.rs`): the refused operation again with
    /// the auto-stash, the same and `general.auto_stash = always`, a pull then the push, the force push
    /// after a fetch (confirmed first), or nothing.
    AutoStashContinue,
    AutoStashAlways,
    PullThenPush {
        remote: String,
        branch: String,
    },
    ForcePushAfterFetch {
        remote: String,
        branch: String,
    },
    /// A row of a guided question (`guided.rs`): the step at this index of `pending_guided`.
    Guided(usize),
    Cancel,
}

impl Act {
    /// What hovering this row explains (the terminal UI's `RemoteUiAction::tooltip`); the group rows and the
    /// dialogs' rows say it all in their label.
    pub(in crate::app) fn tip(&self) -> Option<String> {
        Some(match self {
            Act::FetchAll => m::TIP_FETCH_ALL.get().into(),
            Act::PullMode(PullButtonMode::Merge) => m::TIP_PULL_MERGE.get().into(),
            Act::PullMode(PullButtonMode::FfOnly) => m::TIP_PULL_FF_ONLY.get().into(),
            Act::PullMode(PullButtonMode::Rebase) => m::TIP_PULL_REBASE.get().into(),
            Act::PullAllBranches(None) => m::TIP_PULL_ALL_BRANCHES.get().into(),
            Act::PullAllBranches(Some(PullButtonMode::Merge)) => {
                m::TIP_PULL_ALL_BRANCHES_MERGE.get().into()
            }
            Act::PullAllBranches(Some(PullButtonMode::FfOnly)) => {
                m::TIP_PULL_ALL_BRANCHES_FF_ONLY.get().into()
            }
            Act::PullAllBranches(Some(PullButtonMode::Rebase)) => {
                m::TIP_PULL_ALL_BRANCHES_REBASE.get().into()
            }
            Act::PushTo(remote) => m::tip_push_to(remote),
            _ => return None,
        })
    }
}

/// One row of a dropdown.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::app) enum Row {
    Item(String, Act),
    Separator,
}

fn item(glyph: &str, text: impl std::fmt::Display, act: Act) -> Row {
    Row::Item(format!("{glyph} {text}"), act)
}

/// The remotes of a branch that has `gitpoulpi-push-to` or `gitpoulpi-pull-from` entries.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Group {
    /// `(remote, branch there)` a push goes to: the upstream first, then the extra targets.
    push: Vec<(String, String)>,
    extra_push: bool,
    primary: Option<String>,
    pull_sources: Vec<String>,
    /// Every remote of the group, for the one-off "Pull from <remote> only" rows.
    pull_one: Vec<(String, String)>,
}

impl Group {
    fn of(states: &[RemoteTargetState]) -> Group {
        let mut g = Group::default();
        for s in states.iter().filter(|s| !s.missing) {
            match s.role {
                TargetRole::Primary => {
                    g.primary = Some(s.remote.clone());
                    g.push.push((s.remote.clone(), s.branch.clone()));
                }
                TargetRole::PushTo => {
                    g.extra_push = true;
                    g.push.push((s.remote.clone(), s.branch.clone()));
                    if s.pull {
                        g.pull_sources.push(s.remote.clone());
                    }
                }
                TargetRole::PullFrom => g.pull_sources.push(s.remote.clone()),
            }
            g.pull_one.push((s.remote.clone(), s.branch.clone()));
        }
        g
    }

    fn push_names(&self) -> String {
        self.push
            .iter()
            .map(|(r, _)| r.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn pull_names(&self) -> String {
        self.primary
            .iter()
            .chain(self.pull_sources.iter())
            .map(String::as_str)
            .collect::<Vec<_>>()
            .join(" + ")
    }
}

fn group_of(refs: &[Ref], branch: &str) -> Option<Group> {
    refs.iter().find_map(|r| match (&r.kind, &r.multi_remote) {
        (RefKind::LocalBranch { name }, Some(states)) if name == branch => Some(Group::of(states)),
        _ => None,
    })
}

fn pull_mode_label(mode: PullButtonMode) -> gitpoulpi_i18n::M {
    match mode {
        PullButtonMode::Merge => m::PULL_MERGE,
        PullButtonMode::FfOnly => m::PULL_FF_ONLY,
        PullButtonMode::Rebase => m::PULL_REBASE,
    }
}

fn pull_all_branches_label(mode: Option<PullButtonMode>) -> gitpoulpi_i18n::M {
    match mode {
        None => m::PULL_ALL_BRANCHES,
        Some(PullButtonMode::Merge) => m::PULL_ALL_BRANCHES_MERGE,
        Some(PullButtonMode::FfOnly) => m::PULL_ALL_BRANCHES_FF_ONLY,
        Some(PullButtonMode::Rebase) => m::PULL_ALL_BRANCHES_REBASE,
    }
}

/// The rows of the Pull dropdown: the group's pull first when there are sources, Fetch All and the modes,
/// Pull all branches in the button's mode and in each other, then one-off pulls from each remote of the group.
pub(in crate::app) fn pull_rows(refs: &[Ref], current: PullButtonMode) -> Vec<Row> {
    let head = head_branch(refs);
    let group = head.as_ref().and_then(|h| group_of(refs, &h.name));
    let mut rows = Vec::new();
    if let Some(g) = group.as_ref().filter(|g| !g.pull_sources.is_empty()) {
        rows.push(item(
            "\u{21E9}",
            m::pull_from_all(g.pull_names()),
            Act::PullAllSources,
        ));
        rows.push(Row::Separator);
    }
    rows.push(item("\u{21BB}", m::FETCH_ALL.get(), Act::FetchAll));
    for mode in PullButtonMode::ALL.iter().copied() {
        rows.push(item(
            "\u{21E9}",
            pull_mode_label(mode).get(),
            Act::PullMode(mode),
        ));
    }
    rows.push(Row::Separator);
    rows.push(item(
        "\u{21CA}",
        pull_all_branches_label(None).get(),
        Act::PullAllBranches(None),
    ));
    for mode in PullButtonMode::ALL
        .iter()
        .copied()
        .filter(|mode| *mode != current)
    {
        rows.push(item(
            "\u{21CA}",
            pull_all_branches_label(Some(mode)).get(),
            Act::PullAllBranches(Some(mode)),
        ));
    }
    if let Some(g) = group.filter(|g| !g.pull_one.is_empty()) {
        rows.push(Row::Separator);
        for (remote, branch) in g.pull_one {
            rows.push(item(
                "\u{21E9}",
                m::pull_from_only(&remote),
                Act::PullOne { remote, branch },
            ));
        }
    }
    rows
}

/// The rows of the Push dropdown, or why there is none: with extra targets "Push to all (...)" and "Push to
/// <r> only" per remote, else every remote of the repository with the default first; whatever the branch
/// "Push to selected remotes..." and the branch's Remotes dialog; last, who the push signs in as when the
/// repository's profile is not all default (`identity`, a row that opens the page that chose it).
pub(in crate::app) fn push_rows(
    refs: &[Ref],
    remotes: &[String],
    identity: Option<String>,
) -> Result<Vec<Row>, String> {
    let Some(head) = head_branch(refs) else {
        return Err(m::DETACHED_PUSH.get().to_string());
    };
    if remotes.is_empty() {
        return Err(m::NO_REMOTE_ADD.get().to_string());
    }
    let default = default_remote(None, refs, remotes);
    let mut rows = match group_of(refs, &head.name).filter(|g| g.extra_push) {
        Some(g) => {
            let mut rows = vec![
                item(
                    "\u{21E7}",
                    m::push_to_all(g.push_names()),
                    Act::PushAllTargets,
                ),
                Row::Separator,
            ];
            rows.extend(g.push.into_iter().map(|(remote, branch)| {
                item(
                    "\u{21E7}",
                    m::push_to_only(&remote),
                    Act::PushOne { remote, branch },
                )
            }));
            rows
        }
        None => {
            let mut ordered: Vec<&String> = remotes.iter().collect();
            ordered.sort_by_key(|r| Some(r.as_str()) != default.as_deref());
            ordered
                .into_iter()
                .map(|r| {
                    let label = if Some(r.as_str()) == default.as_deref() {
                        format!("\u{21E7} {r}  {}", m::DEFAULT_MARK.get())
                    } else {
                        format!("\u{21E7} {r}")
                    };
                    Row::Item(label, Act::PushTo(r.clone()))
                })
                .collect()
        }
    };
    rows.push(Row::Separator);
    rows.push(item(
        "\u{21E7}",
        m::PUSH_TO_SELECTED.get(),
        Act::PushSelected,
    ));
    rows.push(item(
        "\u{21C5}",
        m::remotes_of(&head.name),
        Act::RemotesOf(head.name),
    ));
    if let Some(line) = identity {
        rows.push(Row::Separator);
        rows.push(Row::Item(line, Act::OpenRepoAuth));
    }
    Ok(rows)
}

impl Workspace {
    /// The rows of the toolbar arrow's dropdown, or why there is none.
    pub(in crate::app) fn transfer_rows(
        &self,
        menu: Menu,
        cx: &gpui_kit::App,
    ) -> Result<Vec<Row>, String> {
        let refs = self.refs_snapshot(cx).refs;
        match menu {
            Menu::Pull => Ok(pull_rows(&refs, pull_setting())),
            Menu::Push => {
                let names: Vec<String> = self
                    .refs
                    .read(cx)
                    .remotes()
                    .iter()
                    .map(|r| r.name.clone())
                    .collect();
                let identity = self.backend.host().identity_line(&self.backend.repo_root());
                push_rows(&refs, &names, identity)
            }
        }
    }

    /// "Push <branch> to <remote> only" of a branch's menu: the `i`th push target of its group, once.
    pub(in crate::app) fn push_branch_to_target(
        &mut self,
        branch: &str,
        i: usize,
        cx: &mut Context<Self>,
    ) {
        let refs = self.refs_snapshot(cx).refs;
        let Some((remote, there)) = group_of(&refs, branch).and_then(|g| g.push.get(i).cloned())
        else {
            return;
        };
        let upstream = refs.iter().any(|r| {
            matches!(&r.kind, RefKind::LocalBranch { name } if name == branch)
                && r.upstream.is_some()
        });
        self.backend.submit(Action::Push {
            remote: remote.clone(),
            opts: PushOptions {
                set_upstream: !upstream,
                branch: Some(branch.to_string()),
                remote_branch: (there != branch).then_some(there),
                ..PushOptions::default()
            },
        });
        self.say(m::pushing_to(branch, &remote), cx);
    }

    /// "Pull from <remote> only" of the checked-out branch's menu: the `i`th remote of its group, once.
    pub(in crate::app) fn pull_from_target(
        &mut self,
        branch: &str,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let refs = self.refs_snapshot(cx).refs;
        if let Some((remote, branch)) =
            group_of(&refs, branch).and_then(|g| g.pull_one.get(i).cloned())
        {
            self.run_transfer(Act::PullOne { remote, branch }, window, cx);
        }
    }

    /// The Push button, its key and the palette's Git: Push, as the terminal UI's `run_push_button`: a
    /// branch with extra push targets pushes to all of them, and `git.push_behavior = ask` opens the Push
    /// dropdown at the button instead of pushing.
    pub fn push_button(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let behavior = crate::prefs::PrefsStore::get(cx).common().git.push_behavior;
        let refs = self.refs_snapshot(cx).refs;
        let extra = head_branch(&refs)
            .and_then(|h| group_of(&refs, &h.name))
            .is_some_and(|g| g.extra_push);
        match behavior {
            gitpoulpi_config::PushBehavior::Ask => {
                let (at, corner) = self.push_anchor(window);
                self.open_transfer_menu(Menu::Push, at, corner, window, cx);
            }
            _ if extra => self.run_git_op(GitOp::PushToAllTargets, window, cx),
            _ => self.transfer(crate::daemon::transfer::Transfer::Push, cx),
        }
    }

    /// Runs one row of a dropdown.
    pub(in crate::app) fn run_transfer(
        &mut self,
        act: Act,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let refs = self.refs_snapshot(cx).refs;
        let head = head_branch(&refs);
        match act {
            Act::FetchAll => {
                // The dropdown's Fetch All only fetches.
                self.backend.submit(Action::FetchAll);
                self.say(m::FETCHING_ALL.get(), cx);
            }
            Act::PullMode(mode) => self.run_git_op(GitOp::PullMode(mode), window, cx),
            Act::PullAllBranches(mode) => self.run_git_op(GitOp::PullAllBranches(mode), window, cx),
            Act::PullAllSources => self.run_git_op(GitOp::PullFromAllSources, window, cx),
            Act::PushAllTargets => self.run_git_op(GitOp::PushToAllTargets, window, cx),
            Act::PushSelected => self.run_git_op(GitOp::PushToSelected, window, cx),
            Act::PullOne { remote, branch } => {
                self.backend.submit(Action::Pull(PullOptions {
                    mode: core_pull_mode(pull_setting()),
                    remote: Some(remote.clone()),
                    remote_branch: Some(branch.clone()),
                }));
                let local = head.map_or(branch.clone(), |h| h.name);
                self.say(m::pulling_from(format!("{remote}/{branch}"), local), cx);
            }
            Act::PushTo(remote) => match head {
                Some(head) => {
                    self.backend.submit(push_action(&remote, &head, false));
                    self.say(m::pushing_to(&head.name, &remote), cx);
                }
                None => self.say(m::DETACHED_PUSH.get(), cx),
            },
            Act::PushOne { remote, branch } => match head {
                Some(head) => {
                    self.backend.submit(Action::Push {
                        remote: remote.clone(),
                        opts: PushOptions {
                            set_upstream: head.upstream.is_none(),
                            branch: Some(head.name.clone()),
                            remote_branch: (branch != head.name).then_some(branch),
                            ..PushOptions::default()
                        },
                    });
                    self.say(m::pushing_to(&head.name, &remote), cx);
                }
                None => self.say(m::DETACHED_PUSH.get(), cx),
            },
            // Settings reads the window's workspace, which this row's click is updating: opened after.
            Act::OpenRepoAuth => window.defer(cx, |window, cx| {
                let _ = crate::settings::open(
                    Some(gitpoulpi_app::settings::Page::RepoAuth),
                    window,
                    cx,
                );
            }),
            Act::AutoStashContinue
            | Act::AutoStashAlways
            | Act::PullThenPush { .. }
            | Act::ForcePushAfterFetch { .. }
            | Act::Guided(_)
            | Act::Cancel => self.run_question(act, window, cx),
            Act::RemotesOf(name) => self.run_ref_op(
                crate::commands::refs_ops::RefOp::SetUpstream,
                Some(crate::ref_target::RefTarget::Local(name)),
                window,
                cx,
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Oid, RefVisibility, RemoteRelation};

    fn head(upstream: Option<&str>, group: Option<Vec<RemoteTargetState>>) -> Ref {
        Ref {
            kind: RefKind::LocalBranch {
                name: "feature".into(),
            },
            target: Oid::from_hex("0123456789012345678901234567890123456789").unwrap(),
            visibility: RefVisibility::Shown,
            is_head: true,
            upstream: upstream.map(str::to_string),
            tag_sync: None,
            multi_remote: group,
        }
    }

    fn state(remote: &str, role: TargetRole, pull: bool) -> RemoteTargetState {
        RemoteTargetState {
            remote: remote.into(),
            branch: "feature".into(),
            role,
            pull,
            tracking: None,
            relation: RemoteRelation::UpToDate,
            missing: false,
        }
    }

    fn labels(rows: &[Row]) -> Vec<String> {
        rows.iter()
            .map(|r| match r {
                Row::Item(l, _) => l.clone(),
                Row::Separator => "-".into(),
            })
            .collect()
    }

    #[test]
    fn a_plain_pull_menu_is_fetch_all_the_modes_and_pull_all_branches() {
        let rows = pull_rows(&[head(Some("origin/feature"), None)], PullButtonMode::Merge);
        let acts: Vec<&Act> = rows
            .iter()
            .filter_map(|r| match r {
                Row::Item(_, a) => Some(a),
                Row::Separator => None,
            })
            .collect();
        assert_eq!(acts[0], &Act::FetchAll);
        assert_eq!(acts[1], &Act::PullMode(PullButtonMode::Merge));
        assert_eq!(acts[2], &Act::PullMode(PullButtonMode::FfOnly));
        assert_eq!(acts[3], &Act::PullMode(PullButtonMode::Rebase));
        assert_eq!(acts[4], &Act::PullAllBranches(None));
        // The other modes follow, the button's own does not repeat.
        assert!(acts.contains(&&Act::PullAllBranches(Some(PullButtonMode::Rebase))));
        assert!(!acts.contains(&&Act::PullAllBranches(Some(PullButtonMode::Merge))));
        assert!(!acts
            .iter()
            .any(|a| matches!(a, Act::PullAllSources | Act::PullOne { .. })));
    }

    #[test]
    fn a_grouped_branch_pulls_from_all_sources_first_and_from_each_remote_last() {
        let group = vec![
            state("origin", TargetRole::Primary, false),
            state("gitlab", TargetRole::PullFrom, false),
        ];
        let rows = pull_rows(
            &[head(Some("origin/feature"), Some(group))],
            PullButtonMode::Merge,
        );
        let l = labels(&rows);
        assert!(l[0].contains("origin + gitlab"), "{l:?}");
        assert_eq!(l[1], "-");
        assert!(l.iter().any(|s| s.contains("gitlab only")), "{l:?}");
        assert!(matches!(
            rows.last(),
            Some(Row::Item(_, Act::PullOne { .. }))
        ));
    }

    #[test]
    fn the_push_menu_lists_the_default_remote_first_and_always_the_selected_and_remotes_rows() {
        let refs = [head(Some("origin/feature"), None)];
        let rows = push_rows(&refs, &["backup".into(), "origin".into()], None).unwrap();
        match &rows[0] {
            Row::Item(l, Act::PushTo(r)) => {
                assert_eq!(r, "origin");
                assert!(l.contains("(default)"), "{l}");
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(&rows[1], Row::Item(_, Act::PushTo(r)) if r == "backup"));
        assert!(matches!(
            rows[rows.len() - 2],
            Row::Item(_, Act::PushSelected)
        ));
        assert!(matches!(&rows[rows.len() - 1], Row::Item(_, Act::RemotesOf(b)) if b == "feature"));
    }

    #[test]
    fn a_branch_with_extra_targets_pushes_to_all_or_to_one_remote_only() {
        let group = vec![
            state("origin", TargetRole::Primary, false),
            state("gitlab", TargetRole::PushTo, false),
        ];
        let rows = push_rows(
            &[head(Some("origin/feature"), Some(group))],
            &["origin".into(), "gitlab".into()],
            None,
        )
        .unwrap();
        let l = labels(&rows);
        assert!(l[0].contains("origin, gitlab"), "{l:?}");
        assert!(matches!(rows[0], Row::Item(_, Act::PushAllTargets)));
        assert_eq!(l[1], "-");
        assert!(
            matches!(&rows[2], Row::Item(_, Act::PushOne { remote, .. }) if remote == "origin")
        );
        assert!(
            matches!(&rows[3], Row::Item(_, Act::PushOne { remote, .. }) if remote == "gitlab")
        );
    }

    #[test]
    fn the_identity_line_closes_the_push_menu_and_opens_the_credentials_page() {
        let refs = [head(Some("origin/feature"), None)];
        let line = "Signs in as: work (token, integration default)".to_string();
        let rows = push_rows(&refs, &["origin".into()], Some(line.clone())).unwrap();
        assert_eq!(rows[rows.len() - 2], Row::Separator);
        assert_eq!(rows[rows.len() - 1], Row::Item(line, Act::OpenRepoAuth));
        let plain = push_rows(&refs, &["origin".into()], None).unwrap();
        assert!(!plain
            .iter()
            .any(|r| matches!(r, Row::Item(_, Act::OpenRepoAuth))));
    }

    #[test]
    fn no_remote_and_a_detached_head_give_a_reason_instead_of_a_menu() {
        assert!(push_rows(&[head(None, None)], &[], None).is_err());
        let mut detached = head(None, None);
        detached.is_head = false;
        assert!(push_rows(&[detached], &["origin".into()], None).is_err());
    }
}

#[cfg(test)]
mod tip_tests {
    use super::*;

    /// The terminal UI's `RemoteUiAction::tooltip`: the dropdown rows that need one have one, the group
    /// rows say it all in their label.
    #[test]
    fn the_pull_and_push_rows_carry_the_terminals_tooltips() {
        assert_eq!(Act::FetchAll.tip().as_deref(), Some(m::TIP_FETCH_ALL.get()));
        assert_eq!(
            Act::PullMode(PullButtonMode::Rebase).tip().as_deref(),
            Some(m::TIP_PULL_REBASE.get())
        );
        assert_eq!(
            Act::PullAllBranches(None).tip().as_deref(),
            Some(m::TIP_PULL_ALL_BRANCHES.get())
        );
        assert_eq!(
            Act::PullAllBranches(Some(PullButtonMode::FfOnly))
                .tip()
                .as_deref(),
            Some(m::TIP_PULL_ALL_BRANCHES_FF_ONLY.get())
        );
        assert_eq!(
            Act::PushTo("origin".into()).tip(),
            Some(m::tip_push_to("origin"))
        );
        assert_eq!(Act::PushAllTargets.tip(), None);
        assert_eq!(Act::PushSelected.tip(), None);
        assert_eq!(Act::RemotesOf("main".into()).tip(), None);
    }

    /// A remote menu's Fetch and Set as default rows are the ones with a tooltip, found by their label.
    #[test]
    fn a_remotes_menu_tips_name_rows_that_exist() {
        let items = crate::repo_menu::remote_items("origin", false, false, false);
        let labels: Vec<String> = items
            .iter()
            .filter_map(|i| match i {
                crate::ref_menu::Item::Action { label, .. } => Some(label.clone()),
                _ => None,
            })
            .collect();
        let tips = crate::repo_menu::remote_tips("origin");
        assert_eq!(tips.len(), 2);
        for (label, tip) in tips {
            assert!(labels.contains(&label), "{label} is a row of the menu");
            assert!(tip.contains("origin"));
        }
    }
}
