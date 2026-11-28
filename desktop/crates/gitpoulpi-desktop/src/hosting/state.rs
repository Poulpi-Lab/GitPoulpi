//! [`HostingUi`]: the state behind the PULL REQUESTS and ISSUES sections. Restated from the terminal UI's
//! `hosting_ui::sync` (worker, refresh policy, snapshot) and `picker` (the remembered sources), without
//! the pieces the desktop has no surface for yet (the Kanban board, local note writes, the issue query).

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_app::palette::vocab::hosting_command::HostingAvailability;
use gitpoulpi_config::Integration;
use gitpoulpi_core::domain::{Ref, RefKind, Remote};
use gitpoulpi_hosting::{PullRequestSummary, ResolveRemote};
use gitpoulpi_link::hosting_rows::{
    takes_issue_query, HostingList, HostingRow, PrGroup, RowsInput,
};
use gitpoulpi_link::hosting_task::{
    cache_path, load_cache, refs_signature, save_cache, start_projects, unix_now, ClientFactory,
    HostingRequest, HostingSnapshot, HostingWorker, IssueView, PrView, ProjectsReceiver,
    ProjectsState, RefreshPolicy,
};

use super::testing::Profiles;

mod sources;

/// What the last repository refresh said, as far as hosting cares.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Inputs {
    pub remotes: Vec<ResolveRemote>,
    pub head_branch: Option<String>,
    /// The checked-out branch has an upstream: it was pushed.
    pub head_pushed: bool,
    /// The checked-out branch as its remote spells it (the name after the remote), once pushed.
    pub head_source: Option<String>,
    /// The branch a new pull request merges into by default: `main` or `master` of the branch's remote.
    pub default_target: String,
}

/// A request in flight for longer than this shows "Loading..." in the sections it feeds.
pub const LOADING_AFTER: Duration = Duration::from_millis(150);

pub struct HostingUi {
    repo_root: PathBuf,
    worker: HostingWorker,
    factory: Arc<dyn ClientFactory>,
    profiles: Profiles,
    policy: RefreshPolicy,
    override_id: Option<String>,
    issues_source: Option<gitpoulpi_session::IssuesSource>,
    pulls_source: Option<gitpoulpi_session::IssuesSource>,
    inputs: Option<Inputs>,
    /// The refs the last repository refresh listed (a checkout looks its branch up here).
    refs: Vec<Ref>,
    snapshot: Option<HostingSnapshot>,
    /// False for a snapshot read from disk and not yet confirmed live.
    fresh: bool,
    pr_view: PrView,
    issue_view: IssueView,
    cache: Option<PathBuf>,
    pr_query: String,
    issue_query: String,
    collapsed: HashSet<PrGroup>,
    projects: HashMap<String, ProjectsState>,
    projects_rx: Vec<ProjectsReceiver>,
    in_flight: bool,
    in_flight_since: Option<Instant>,
    /// Something the status line should say (a failed project listing, a rate limit).
    notice: Option<String>,
    last_rate_note: Option<String>,
}

impl HostingUi {
    pub fn new(
        repo_root: &Path,
        interval: Option<Duration>,
        factory: Arc<dyn ClientFactory>,
        profiles: Profiles,
    ) -> Self {
        let state_dir = gitpoulpi_config::Settings::resolve_ambient()
            .map(|s| s.config().session.per_repo_state_dir.clone())
            .unwrap_or_else(|_| gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION.to_string());
        let state = gitpoulpi_session::RepoState::load(
            &gitpoulpi_link::repo_state_path::repo_state_path(repo_root),
        )
        .ok();
        let override_id = state.as_ref().and_then(|s| s.hosting_integration.clone());
        let issues_source = state.as_ref().and_then(|s| s.issues_source.clone());
        let pulls_source = state.and_then(|s| s.pulls_source);
        let mut ui = Self {
            repo_root: repo_root.to_path_buf(),
            worker: HostingWorker::spawn(factory.clone()),
            factory,
            profiles,
            policy: RefreshPolicy::new(interval),
            override_id,
            issues_source,
            pulls_source,
            inputs: None,
            refs: Vec::new(),
            snapshot: None,
            fresh: false,
            pr_view: PrView::default(),
            issue_view: IssueView::default(),
            cache: Some(cache_path(repo_root, &state_dir)),
            pr_query: String::new(),
            issue_query: String::new(),
            collapsed: HashSet::from([PrGroup::All]),
            projects: HashMap::new(),
            projects_rx: Vec::new(),
            in_flight: false,
            in_flight_since: None,
            notice: None,
            last_rate_note: None,
        };
        ui.load_cache();
        ui
    }

    /// The saved copy of the last answer, shown at once and marked stale until the host answers.
    fn load_cache(&mut self) {
        let Some(mut snapshot) = self.cache.as_deref().and_then(load_cache) else {
            return;
        };
        // What was cached may predate an unlink: an unlinked section shows nothing from it.
        if self.pulls_source.is_none() && self.override_id.is_none() {
            snapshot.profile_id = None;
            snapshot.pulls_target = None;
            snapshot.prs.clear();
            snapshot.head_pr = None;
            snapshot.can_pulls = false;
        }
        if self.issues_source.is_none() {
            snapshot.issues_target = None;
            snapshot.issues.clear();
        }
        self.pr_view = snapshot.pr_view;
        self.issue_view = snapshot.issue_view;
        self.snapshot = Some(snapshot);
        self.fresh = false;
    }

    pub fn repo_root(&self) -> &Path {
        &self.repo_root
    }

    pub fn factory(&self) -> Arc<dyn ClientFactory> {
        self.factory.clone()
    }

    pub fn profiles(&self) -> Vec<Integration> {
        (self.profiles)()
    }

    pub fn snapshot(&self) -> Option<&HostingSnapshot> {
        self.snapshot.as_ref()
    }

    pub fn refs(&self) -> &[Ref] {
        &self.refs
    }

    pub fn inputs(&self) -> Option<&Inputs> {
        self.inputs.as_ref()
    }

    /// Takes the line the status line should say, once.
    pub fn take_notice(&mut self) -> Option<String> {
        self.notice.take()
    }

    // -- refresh ------------------------------------------------------------

    /// A repository refresh landed: decide whether the host needs asking.
    pub fn on_refresh(&mut self, now: Instant, remotes: &[Remote], refs: &[Ref]) {
        let head = refs.iter().find_map(|r| match &r.kind {
            RefKind::LocalBranch { name } if r.is_head => Some((name.clone(), r.upstream.clone())),
            _ => None,
        });
        let names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
        let upstream = head
            .as_ref()
            .and_then(|(_, up)| up.as_deref())
            .and_then(|up| gitpoulpi_core::domain::split_remote_ref(up, &names));
        let remote = upstream
            .as_ref()
            .map(|(r, _)| r.to_string())
            .or_else(|| names.iter().find(|n| *n == "origin").cloned())
            .or_else(|| names.first().cloned());
        let default_target = remote
            .as_deref()
            .and_then(|remote| {
                ["main", "master"].into_iter().find(|b| {
                    refs.iter().any(|r| {
                        matches!(&r.kind, RefKind::RemoteBranch { remote: rm, name }
                            if rm == remote && name == b)
                    })
                })
            })
            .unwrap_or("main")
            .to_string();
        let inputs = Inputs {
            remotes: remotes
                .iter()
                .map(|r| ResolveRemote::new(r.name.clone(), r.fetch_url.clone()))
                .collect(),
            head_branch: head.as_ref().map(|(name, _)| name.clone()),
            head_pushed: head.as_ref().is_some_and(|(_, up)| up.is_some()),
            head_source: upstream.map(|(_, b)| b.to_string()),
            default_target,
        };
        let head_name = inputs.head_branch.clone();
        self.inputs = Some(inputs);
        self.refs = refs.to_vec();
        let observed = self
            .policy
            .observe(head_name.as_deref(), refs_signature(refs));
        if self.policy.should_send(now, observed).is_some() {
            self.send();
        }
    }

    /// When the periodic refresh falls due, for the window to wake at.
    pub fn next_due(&self) -> Option<Instant> {
        self.inputs.as_ref().and_then(|_| self.policy.next_due())
    }

    /// Per tick: the periodic timer and a pending demand.
    pub fn tick(&mut self, now: Instant) {
        if self.inputs.is_some() && self.policy.should_send(now, None).is_some() {
            self.send();
        }
    }

    /// The user asked for a refresh (palette, filter change, a source change). The next tick sends it.
    pub fn demand(&mut self) {
        self.policy.demand();
    }

    pub fn set_interval(&mut self, interval: Option<Duration>) {
        self.policy.set_interval(interval);
    }

    /// Whether the window has to keep polling: a request or a project list is out.
    pub fn busy(&self) -> bool {
        self.in_flight || !self.projects_rx.is_empty()
    }

    fn send(&mut self) {
        let Some(inputs) = &self.inputs else {
            return;
        };
        let integrations = (self.profiles)();
        self.worker.request(HostingRequest {
            remotes: inputs.remotes.clone(),
            integrations: integrations.clone(),
            override_id: self.override_id.clone(),
            head_branch: inputs.head_branch.clone(),
            pr_view: self.pr_view,
            issue_view: self.issue_view,
            issues_source: gitpoulpi_link::hosting_task::resolve_local_source(
                &self.repo_root,
                &integrations,
                self.issues_source.clone(),
            ),
            pulls_source: self.pulls_source.clone(),
            repo_root: self.repo_root.clone(),
        });
        if !self.in_flight {
            self.in_flight_since = Some(Instant::now());
        }
        self.in_flight = true;
    }

    /// Drains the workers. True when something on screen changed.
    pub fn poll(&mut self) -> bool {
        let mut changed = false;
        while let Some(snapshot) = self.worker.try_recv() {
            // A refresh answered `304 Not Modified` for everything comes back identical.
            let was_fresh = self.fresh;
            let same = self.snapshot.as_ref().is_some_and(|old| {
                let mut probe = snapshot.clone();
                probe.fetched_at = old.fetched_at;
                *old == probe
            });
            self.apply(snapshot);
            changed |= !(same && was_fresh);
            let note = gitpoulpi_hosting::shared_rate_note();
            if note != self.last_rate_note {
                if note.is_some() {
                    self.notice = note.clone();
                }
                self.last_rate_note = note;
            }
        }
        let mut landed = Vec::new();
        self.projects_rx.retain(|rx| match rx.try_recv() {
            Some(answer) => {
                landed.push(answer);
                false
            }
            None => true,
        });
        for answer in landed {
            self.projects.insert(
                answer.profile_id.clone(),
                match answer.result {
                    Ok(list) => ProjectsState::Ready(list),
                    Err(why) => {
                        self.notice = Some(why.clone());
                        ProjectsState::Failed(why)
                    }
                },
            );
            changed = true;
        }
        changed
    }

    /// Folds a worker answer into the current snapshot. A failed fetch keeps the previous lists (stale
    /// beats blank) and records the problem; a good one replaces everything and is cached.
    pub fn apply(&mut self, mut new: HostingSnapshot) {
        self.in_flight = false;
        self.in_flight_since = None;
        if new.problem.is_some() {
            if let Some(old) = self
                .snapshot
                .as_ref()
                .filter(|o| o.profile_id == new.profile_id)
            {
                if new.prs.is_empty() && old.pr_view == new.pr_view {
                    new.prs = old.prs.clone();
                }
                if new.head_pr.is_none() && old.head_branch == new.head_branch {
                    new.head_pr = old.head_pr.clone();
                }
                new.fetched_at = old.fetched_at;
            }
        }
        if new.issues_problem.is_some() {
            if let Some(old) = self
                .snapshot
                .as_ref()
                .filter(|o| o.issues_target == new.issues_target)
            {
                if new.issues.is_empty() && old.issue_view == new.issue_view {
                    new.issues = old.issues.clone();
                }
                new.fetched_at = old.fetched_at;
            }
        }
        if new.problem.is_none() && new.issues_problem.is_none() {
            if let Some(path) = &self.cache {
                save_cache(path, &new);
            }
        }
        self.fresh = true;
        self.snapshot = Some(new);
    }

    // -- what is listed -----------------------------------------------------

    /// The rows' inputs, borrowed from this state: what both frontends list comes from
    /// `gitpoulpi_link::hosting_rows`.
    pub fn view(&self) -> RowsInput<'_> {
        let spinner = |on: bool| {
            let long = self
                .in_flight_since
                .is_some_and(|at| at.elapsed() >= LOADING_AFTER);
            (on && self.in_flight && long).then_some('\u{2026}')
        };
        RowsInput {
            snapshot: self.snapshot.as_ref(),
            collapsed: &self.collapsed,
            pr_query: &self.pr_query,
            issue_query: &self.issue_query,
            loading_pulls: spinner(true),
            loading_issues: spinner(true),
            fresh: self.fresh,
            now: unix_now(),
        }
    }

    pub fn rows(&self, list: HostingList) -> Vec<HostingRow> {
        self.view().rows(list)
    }

    pub fn linked_snapshot(&self) -> Option<&HostingSnapshot> {
        self.snapshot.as_ref().filter(|s| s.linked())
    }

    pub fn data_len(&self, list: HostingList) -> usize {
        self.view().data_len(list)
    }

    pub fn query(&self, list: HostingList) -> &str {
        match list {
            HostingList::Pulls => &self.pr_query,
            HostingList::Issues => &self.issue_query,
        }
    }

    /// Sets a list's search text (the rows follow at once; nothing is asked of the host).
    pub fn set_query(&mut self, list: HostingList, text: &str) {
        match list {
            HostingList::Pulls => self.pr_query = text.to_string(),
            HostingList::Issues => self.issue_query = text.to_string(),
        }
    }

    pub fn is_folded(&self, group: PrGroup) -> bool {
        self.collapsed.contains(&group)
    }

    pub fn toggle_group(&mut self, group: PrGroup) {
        if !self.collapsed.remove(&group) {
            self.collapsed.insert(group);
        }
    }

    pub fn pr_view(&self) -> PrView {
        self.pr_view
    }

    pub fn issue_view(&self) -> IssueView {
        self.issue_view
    }

    pub fn set_pr_view(&mut self, view: PrView) {
        self.pr_view = view;
        self.demand();
    }

    pub fn set_issue_view(&mut self, view: IssueView) {
        self.issue_view = view;
        self.demand();
    }

    /// The request that represents the checked-out branch.
    pub fn head_pr(&self) -> Option<&PullRequestSummary> {
        let snap = self.linked_snapshot()?;
        let head = self.inputs.as_ref()?.head_branch.as_ref()?;
        if snap.head_branch.as_ref() != Some(head) {
            return None;
        }
        snap.head_pr.as_ref()
    }

    pub fn issues_family(&self) -> Option<gitpoulpi_config::ApiFamily> {
        self.snapshot
            .as_ref()
            .and_then(|s| s.issues_target.as_ref())
            .map(|t| t.profile.kind.family())
    }

    pub fn issues_local(&self) -> bool {
        self.snapshot
            .as_ref()
            .and_then(|s| s.issues_target.as_ref())
            .is_some_and(|t| t.profile.kind.capabilities().local_folder)
    }

    pub fn gerrit_pulls(&self) -> bool {
        self.linked_snapshot()
            .and_then(|s| s.kind)
            .is_some_and(|k| k.family() == gitpoulpi_config::ApiFamily::Gerrit)
    }

    /// What the palette needs to gray a hosting command out.
    pub fn availability(&self) -> HostingAvailability {
        let linked = self.linked_snapshot().is_some();
        let snap = self.snapshot.as_ref();
        let github_or_gitlab = |kind: Option<gitpoulpi_config::IntegrationKind>| {
            kind.is_some_and(|k| {
                matches!(
                    k.family(),
                    gitpoulpi_config::ApiFamily::Github | gitpoulpi_config::ApiFamily::Gitlab
                )
            })
        };
        HostingAvailability {
            linked,
            head_pr: self.head_pr().is_some(),
            has_prs: self.data_len(HostingList::Pulls) > 0,
            has_issues: self.data_len(HostingList::Issues) > 0,
            has_commit_references: false,
            issues_linked: snap
                .and_then(|s| s.issues_target.as_ref())
                .is_some_and(|t| !t.project.is_empty()),
            has_profiles: linked
                || !self.profiles().is_empty()
                || snap.is_some_and(|s| !s.issue_profiles.is_empty()),
            has_issue_profiles: snap.is_some_and(|s| !s.issue_profiles.is_empty()),
            issue_provider: snap.is_some_and(|s| s.issues_target.is_some()),
            issue_repo: snap
                .and_then(|s| s.issues_target.as_ref())
                .is_some_and(|t| !t.project.is_empty()),
            issue_query: self.issues_family().is_some_and(takes_issue_query),
            issues_pinned: self.issues_source.is_some(),
            has_pull_profiles: snap.is_some_and(|s| !s.pull_profiles.is_empty()),
            pull_provider: snap.is_some_and(|s| s.pulls_target.is_some()),
            pulls_pinned: self.pulls_source.is_some() || self.override_id.is_some(),
            profile_pinned: self.override_id.is_some(),
            meta_prs: github_or_gitlab(self.linked_snapshot().and_then(|s| s.kind))
                && self.data_len(HostingList::Pulls) > 0,
            meta_issues: github_or_gitlab(
                snap.and_then(|s| s.issues_target.as_ref())
                    .map(|t| t.profile.kind),
            ) && self.data_len(HostingList::Issues) > 0,
            assignment_blocked: false,
            local_issues: self.issues_local(),
            gerrit_pulls: self.gerrit_pulls(),
        }
    }

    // -- the project lists (the repository dropdowns) -------------------------

    /// Starts listing `profile_id`'s projects unless that is under way or done.
    pub fn ensure_projects(&mut self, profile_id: &str) {
        if matches!(
            self.projects.get(profile_id),
            Some(ProjectsState::Loading | ProjectsState::Ready(_))
        ) {
            return;
        }
        let all = self.profiles();
        let Some(integration) = all.iter().find(|i| i.id == profile_id).cloned() else {
            return;
        };
        self.projects
            .insert(profile_id.to_string(), ProjectsState::Loading);
        self.projects_rx
            .push(start_projects(self.factory.clone(), integration, all, None));
    }

    pub fn projects_of(&self, profile_id: &str) -> Option<&ProjectsState> {
        self.projects.get(profile_id)
    }
}
