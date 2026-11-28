//! The Radar worker's production wiring: reads each repository's own state, its remotes and the configured
//! integrations from the disk, and the account-wide plan. The worker itself (`gitpoulpi_link::radar::worker`)
//! only sees the `Prepare` trait. The terminal UI keeps this wiring in its own crate (`radar/worker_fs.rs`,
//! `radar/account_fs.rs`), so it is restated here, reading the config folder it is given instead of the
//! ambient one.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use gitpoulpi_app::features::kind_built;
use gitpoulpi_config::{ApiFamily, Config, Integration};
use gitpoulpi_hosting::account::{self, AccountQuery};
use gitpoulpi_hosting::ResolveRemote;
use gitpoulpi_link::hosting_task::{cache_path, HostingRequest, IssueView, PrView};
use gitpoulpi_link::radar::account::{AccountJob, AccountPlan, CloneIndex, Offer};
use gitpoulpi_link::radar::worker::{lists_requests, PerRound, Prepare, Prepared};

use super::scope;

/// The most clones read for the index: a home folder must not turn into thousands of `.git/config` reads.
const MAX_CLONES: usize = 600;

/// The path of the `config` file git reads for the repository at `root` (a work tree, a linked worktree or
/// a bare repository).
pub fn git_config_path(root: &Path) -> Option<PathBuf> {
    let dot_git = root.join(".git");
    if dot_git.is_dir() {
        return Some(dot_git.join("config"));
    }
    if dot_git.is_file() {
        let pointer = std::fs::read_to_string(&dot_git).ok()?;
        let gitdir = root.join(pointer.trim().strip_prefix("gitdir:")?.trim());
        let common = match std::fs::read_to_string(gitdir.join("commondir")) {
            Ok(rel) => gitdir.join(rel.trim()),
            Err(_) => gitdir,
        };
        return Some(common.join("config"));
    }
    let bare = root.join("config");
    bare.is_file().then_some(bare)
}

/// Every `[remote "name"]` section's `url`, in file order (section headers and `url` keys only).
pub fn parse_remote_urls(config: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut current: Option<String> = None;
    for line in config.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            current = line
                .strip_prefix("[remote \"")
                .and_then(|rest| rest.strip_suffix("\"]"))
                .map(str::to_string);
            continue;
        }
        let Some(name) = &current else { continue };
        if let Some((key, value)) = line.split_once('=') {
            if key.trim().eq_ignore_ascii_case("url") {
                out.push((name.clone(), value.trim().trim_matches('"').to_string()));
            }
        }
    }
    out
}

/// The profiles of `<dir>/config.toml`.
pub fn integrations_in(dir: &Path) -> Vec<Integration> {
    Config::load(&dir.join("config.toml"))
        .map(|c| c.integrations)
        .unwrap_or_default()
}

/// Reads each repository's own state, remotes and the configured providers.
pub struct FsPrepare {
    /// The providers and the state directory: `config.toml` is read once for the round, not twice per
    /// repository.
    config: PerRound<(Vec<Integration>, String)>,
    /// Where the Radar's own files live (recents, workspaces, the account cache).
    dir: Option<PathBuf>,
}

impl FsPrepare {
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self {
            config: PerRound::default(),
            dir,
        }
    }

    fn integrations(&self) -> Vec<Integration> {
        self.dir.as_deref().map(integrations_in).unwrap_or_default()
    }
}

impl Prepare for FsPrepare {
    fn begin_round(&self) {
        self.config.reset();
    }

    fn accounts(&self) -> AccountPlan {
        plan_of(self.integrations(), self.dir.as_deref())
    }

    fn known_clones(&self, scope_repos: &[PathBuf]) -> CloneIndex {
        known_clones(scope_repos, self.dir.as_deref())
    }

    fn prepare(&self, repo: &Path) -> Prepared {
        let state = gitpoulpi_session::RepoState::load(
            &gitpoulpi_link::repo_state_path::repo_state_path(repo),
        )
        .ok();
        let remotes = git_config_path(repo)
            .and_then(|config| std::fs::read_to_string(config).ok())
            .map(|raw| parse_remote_urls(&raw))
            .unwrap_or_default()
            .into_iter()
            .map(|(name, url)| ResolveRemote::new(name, url))
            .collect();
        let config = self.config.get(|| {
            let integrations: Vec<Integration> = self
                .integrations()
                .into_iter()
                .filter(|i| lists_requests(i.kind) || i.kind.family() == ApiFamily::LocalMarkdown)
                .collect();
            let state_dir = self
                .dir
                .as_deref()
                .and_then(|d| Config::load(&d.join("config.toml")).ok())
                .map(|c| c.session.per_repo_state_dir.clone())
                .unwrap_or_else(|| gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION.to_string());
            (integrations, state_dir)
        });
        let (integrations, state_dir) = (config.0.clone(), config.1.as_str());
        let issues_source = gitpoulpi_link::hosting_task::resolve_local_source(
            repo,
            &integrations,
            state.as_ref().and_then(|s| s.issues_source.clone()),
        );
        Prepared {
            request: HostingRequest {
                remotes,
                integrations,
                override_id: state.as_ref().and_then(|s| s.hosting_integration.clone()),
                head_branch: None,
                pr_view: PrView::Open,
                issue_view: IssueView::Open,
                issues_source,
                pulls_source: state.and_then(|s| s.pulls_source),
                repo_root: repo.to_path_buf(),
            },
            cache: Some(cache_path(repo, state_dir)),
        }
    }
}

/// The question an integration with its lists on is asked. Drafts are always fetched: the Radar's own
/// `Drafts` checkbox hides them, so toggling it needs no new round.
pub fn query_of(integration: &Integration) -> AccountQuery {
    let radar = integration.radar_options();
    AccountQuery {
        review_requests: radar.review_requests,
        open_requests: radar.open_requests,
        assigned_issues: radar.assigned_issues,
        include_drafts: true,
        namespaces: radar.namespaces,
        namespaces_regex: radar.namespaces_regex,
        limit: 0,
    }
}

/// Whether the Radar can list account-wide rows for `integration`.
fn askable(integration: &Integration) -> bool {
    integration.enabled && account::supports(integration.kind) && kind_built(integration.kind)
}

/// Jobs for the integrations with a list on, offers for the other code hosts.
pub fn plan_of(integrations: Vec<Integration>, dir: Option<&Path>) -> AccountPlan {
    let mut jobs = Vec::new();
    let mut offers = Vec::new();
    for integration in integrations.iter().filter(|i| askable(i)) {
        let label = integration.display_name().to_string();
        if integration.radar_options().any_list() {
            jobs.push(AccountJob {
                integration: integration.clone(),
                query: query_of(integration),
                label,
            });
        } else {
            offers.push(Offer {
                id: integration.id.clone(),
                label,
            });
        }
    }
    AccountPlan {
        all: integrations,
        jobs,
        offers,
        cache: dir.map(account::cache_path),
    }
}

/// Every clone this machine knows: the scope's repositories, the recent ones, the workspaces' and what the
/// folder scans found, indexed by remote.
pub fn known_clones(scope_repos: &[PathBuf], dir: Option<&Path>) -> CloneIndex {
    let mut candidates: Vec<PathBuf> = scope_repos.to_vec();
    if let Some(dir) = dir {
        candidates.extend(
            gitpoulpi_session::RecentRepos::load(&gitpoulpi_session::RecentRepos::file_in(dir))
                .repos
                .into_iter()
                .map(|r| r.path),
        );
        candidates.extend(
            gitpoulpi_session::Workspaces::load(&gitpoulpi_session::Workspaces::file_in(dir))
                .workspaces
                .into_iter()
                .flat_map(|w| w.repos),
        );
        for folder in [scope::CLONE_FOLDER, scope::BROWSE_FOLDER] {
            if let Some(found) =
                scope::folder_of(dir, folder).and_then(|root| scope::cached_repos(&root))
            {
                candidates.extend(found);
            }
        }
    }
    let mut seen = HashSet::new();
    let mut index = CloneIndex::default();
    for path in candidates
        .into_iter()
        .filter(|p| seen.insert(gitpoulpi_session::repo_path_key(p)))
        .take(MAX_CLONES)
    {
        let Some(config) = git_config_path(&path) else {
            continue;
        };
        let Ok(raw) = std::fs::read_to_string(config) else {
            continue;
        };
        for (_, url) in parse_remote_urls(&raw) {
            index.add_remote(&url, &path);
        }
    }
    index
}

/// Writes `integrations.radar.review_requests = true` for the profile `id` in `<dir>/config.toml`, leaving
/// the profile's other Radar options as they are.
pub fn turn_on_review_requests(dir: &Path, id: &str) -> Result<(), String> {
    let file = dir.join("config.toml");
    let mut list = Config::load(&file).map_err(|e| e.to_string())?.integrations;
    let integration = list
        .iter_mut()
        .find(|i| i.id == id)
        .ok_or_else(|| gitpoulpi_i18n::msg::radar::why_no_integration(id))?;
    let mut radar = integration.radar_options();
    radar.review_requests = true;
    integration.radar = Some(radar);
    gitpoulpi_config::set_list_in_file(&file, "integrations", &list).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_remote_urls_of_a_git_config_are_read_in_order() {
        let raw = "[core]\n\tbare = false\n[remote \"origin\"]\n\turl = https://example.com/a/b.git\n[remote \"up\"]\n\turl = git@example.com:c/d.git\n";
        assert_eq!(
            parse_remote_urls(raw),
            [
                (
                    "origin".to_string(),
                    "https://example.com/a/b.git".to_string()
                ),
                ("up".to_string(), "git@example.com:c/d.git".to_string())
            ]
        );
    }

    #[test]
    fn a_linked_worktree_reads_the_config_of_its_repository() {
        let dir = tempfile::tempdir().unwrap();
        let main = dir.path().join("main");
        std::fs::create_dir_all(main.join(".git/worktrees/w")).unwrap();
        std::fs::write(main.join(".git/worktrees/w/commondir"), "../..\n").unwrap();
        let wt = dir.path().join("w");
        std::fs::create_dir_all(&wt).unwrap();
        std::fs::write(
            wt.join(".git"),
            format!(
                "gitdir: {}\n",
                main.join(".git/worktrees/w").to_string_lossy()
            ),
        )
        .unwrap();
        let found = git_config_path(&wt).unwrap();
        assert!(found.ends_with("config"));
        assert!(
            found.starts_with(main.join(".git/worktrees/w")) && found.ends_with("../../config")
        );
    }
}
