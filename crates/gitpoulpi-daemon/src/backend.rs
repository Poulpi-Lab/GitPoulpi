//! The one place a `GitBackend` implementation is chosen, per operation.
//!
//! Every frontend that can start a daemon (`gitpoulpi daemon run`, the
//! CLI's and the TUI's embedded daemon) calls in here, so which backend
//! serves a repo never depends on which frontend started its daemon first.
//! It lives here rather than in `gitpoulpi-config` because choosing a
//! backend means naming the backend crates, and `gitpoulpi-config` is a
//! leaf that must not depend on them.
//!
//! A daemon serves every request from a [`RoutedBackend`]: it holds both
//! implementations and asks, request by request, which one the Git backend
//! settings choose for that operation's family in that repository
//! (`gitpoulpi_config::backend_kind_for`: `[git_backend]` in `config.toml`,
//! the repository's `[preferences.git_backend]` in `repo-state.toml`). The
//! settings are read again when their file changed, at most every
//! [`RECHECK`], so a change in Settings (or `gitpoulpi config set`) applies to
//! the next request without restarting the daemon.
//!
//! What no setting changes: the families only a git program implements go
//! to a git program (the main backend when it is one: system git or git in
//! WSL, else system git), and `Git2Backend` keeps handing the cases it would
//! get wrong (an LFS repository, commit hooks, a path filter...) to system
//! git.
//!
//! **Git in WSL** (`BackendKind::Wsl`, Windows only) is a third slot: a
//! `SystemGitBackend` over a `WslRunner` (`gitpoulpi_cli_backend::wsl`), one
//! per distribution (`git_backend.wsl_distro`, a repository's own value
//! first), made on first use and kept for the daemon's life, so one
//! `wsl.exe` serves every request. Off Windows a `wsl` choice (a config
//! synced from a Windows machine) is answered by system git, with one
//! warning in the log. A repository whose index families are split between
//! git in WSL and a Windows implementation gets one warning too (each side
//! re-reads every file the other refreshed, see `gitpoulpi_config::mixes_wsl`).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use std::collections::HashSet;

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_config::{
    backend_kind_for, mixes_wsl, BackendKind, ConfigPaths, DefaultBackend, GitBackendConfig,
    OperationBackends, OperationFamily, Overrides, Settings,
};
use gitpoulpi_core::domain::rewrite::{
    Recipe, RewriteOutcome, RewritePlan, RewriteProgressSink, RunId,
};
use gitpoulpi_core::domain::*;
use gitpoulpi_core::{GitBackend, Result};
use gitpoulpi_git2_backend::Git2Backend;

/// How long a read of the Git backend settings is trusted before the files
/// are looked at again (one `stat` each when nothing changed).
pub const RECHECK: Duration = Duration::from_millis(250);

/// Constructs the backend a daemon will serve every request from.
///
/// `selection` is the main backend the starting command resolved (its
/// `--backend`, the environment, `config.toml`). When it differs from what
/// the settings say on their own, it came from a command-line flag: it is
/// pinned as this daemon's main backend. Otherwise the daemon follows the
/// settings live.
///
/// `Git2Backend` decorates `SystemGitBackend` (it dispatches what libgit2
/// does not do well back to the git binary), so choosing it does not
/// remove the dependency on an installed `git`. The contract suite in
/// `gitpoulpi-testkit` holds the two behaviorally identical.
pub fn backend_for(selection: DefaultBackend) -> Arc<dyn GitBackend> {
    let source = AmbientSource::new();
    let wanted = BackendKind::from(selection);
    // Compared as legacy words: that vocabulary has no WSL word, so a WSL
    // main reads as `system` and is not mistaken for a `--backend` pin.
    let pin = (source.global().main.legacy() != selection).then_some(wanted);
    Arc::new(RoutedBackend::production(Arc::new(source), pin))
}

/// `backend_for` with the selection resolved from `config.toml` plus the
/// `GITPOULPI_*` environment, for callers with no command-line layer (the
/// TUI). A config that cannot be parsed is reported rather than silently
/// replaced with the defaults.
pub fn backend_from_ambient_config() -> gitpoulpi_config::Result<Arc<dyn GitBackend>> {
    Settings::resolve(ConfigPaths::discover().as_ref(), &Overrides::default())?;
    Ok(Arc::new(RoutedBackend::production(
        Arc::new(AmbientSource::new()),
        None,
    )))
}

/// The global Git backend choices in force.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GlobalChoices {
    /// `Config::git_backend_main`.
    pub main: BackendKind,
    pub operations: OperationBackends,
    /// `git_backend.wsl_distro` (empty: WSL's default distribution).
    pub wsl_distro: String,
}

impl GlobalChoices {
    fn of(config: &gitpoulpi_config::Config) -> Self {
        Self {
            main: config.git_backend_main(),
            operations: config.git_backend.operations,
            wsl_distro: config.git_backend.wsl_distro.clone(),
        }
    }
}

/// Where a [`RoutedBackend`] reads the choices from.
pub trait RoutingSource: Send + Sync {
    /// The global choices.
    fn global(&self) -> GlobalChoices;
    /// `repo`'s own override, `None` when it has none.
    fn repo(&self, repo: &RepoRef) -> Option<GitBackendConfig>;
}

/// Fixed choices (tests, and a caller that wants one table).
#[derive(Debug, Default)]
pub struct FixedSource {
    pub global: Mutex<GlobalChoices>,
    pub repo: Mutex<Option<GitBackendConfig>>,
}

impl FixedSource {
    pub fn new(global: GlobalChoices) -> Self {
        Self {
            global: Mutex::new(global),
            repo: Mutex::new(None),
        }
    }

    /// Changes the global choices (what a Settings edit does to the file).
    pub fn set(&self, global: GlobalChoices) {
        *self.global.lock().unwrap_or_else(|e| e.into_inner()) = global;
    }
}

impl RoutingSource for FixedSource {
    fn global(&self) -> GlobalChoices {
        self.global
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    fn repo(&self, _repo: &RepoRef) -> Option<GitBackendConfig> {
        self.repo.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }
}

/// A file's modification time and size: what tells a changed file.
type Stamp = Option<(SystemTime, u64)>;

fn stamp(path: &Path) -> Stamp {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.modified().ok()?, meta.len()))
}

struct GlobalCache {
    checked: Option<Instant>,
    stamp: Stamp,
    choices: GlobalChoices,
    state_dir: String,
}

struct RepoCache {
    checked: Instant,
    path: PathBuf,
    stamp: Stamp,
    choices: Option<GitBackendConfig>,
}

type Env = Box<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// The real files: `config.toml` (through the whole `Settings` ladder, so the
/// `GITPOULPI_*` variables apply) and each repository's `repo-state.toml`,
/// re-read when they changed.
pub struct AmbientSource {
    file: Option<PathBuf>,
    env: Env,
    recheck: Duration,
    global: Mutex<GlobalCache>,
    repos: Mutex<HashMap<PathBuf, RepoCache>>,
}

impl AmbientSource {
    /// The config directory `ConfigPaths::discover` names, the process
    /// environment.
    pub fn new() -> Self {
        Self::with_file(
            ConfigPaths::discover().map(|p| p.config_file()),
            Box::new(|name| std::env::var(name).ok()),
            RECHECK,
        )
    }

    /// `file` as `config.toml`, `env` as the environment (tests).
    pub fn with_file(file: Option<PathBuf>, env: Env, recheck: Duration) -> Self {
        Self {
            file,
            env,
            recheck,
            global: Mutex::new(GlobalCache {
                checked: None,
                stamp: None,
                choices: GlobalChoices::default(),
                state_dir: gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION.to_string(),
            }),
            repos: Mutex::new(HashMap::new()),
        }
    }

    /// The global choices and the per-repository data location, re-read
    /// when `config.toml` changed.
    fn fresh_global(&self) -> (GlobalChoices, String) {
        let mut cache = self.global.lock().unwrap_or_else(|e| e.into_inner());
        let due = cache.checked.is_none_or(|at| at.elapsed() >= self.recheck);
        if due {
            let now = self.file.as_deref().and_then(stamp);
            if cache.checked.is_none() || now != cache.stamp {
                match Settings::resolve_from(self.file.as_deref(), &self.env, &Overrides::default())
                {
                    Ok(settings) => {
                        cache.choices = GlobalChoices::of(settings.config());
                        cache.state_dir = settings.config().session.per_repo_state_dir.clone();
                    }
                    // Kept as they were: a half-written or mistyped file must
                    // not flip every request to another backend.
                    Err(err) => tracing::warn!(
                        "git backend settings: {err}; keeping the choices in force" // i18n-english
                    ),
                }
                cache.stamp = now;
            }
            cache.checked = Some(Instant::now());
        }
        (cache.choices.clone(), cache.state_dir.clone())
    }
}

impl Default for AmbientSource {
    fn default() -> Self {
        Self::new()
    }
}

impl RoutingSource for AmbientSource {
    fn global(&self) -> GlobalChoices {
        self.fresh_global().0
    }

    fn repo(&self, repo: &RepoRef) -> Option<GitBackendConfig> {
        let (_, state_dir) = self.fresh_global();
        let path = gitpoulpi_session::RepoState::path_for(&repo.root, &state_dir);
        let mut repos = self.repos.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(cached) = repos.get(&repo.root) {
            if cached.path == path && cached.checked.elapsed() < self.recheck {
                return cached.choices.clone();
            }
        }
        let now = stamp(&path);
        if let Some(cached) = repos.get_mut(&repo.root) {
            if cached.path == path && cached.stamp == now {
                cached.checked = Instant::now();
                return cached.choices.clone();
            }
        }
        let choices = gitpoulpi_session::RepoState::load(&path)
            .ok()
            .map(|s| s.preferences.git_backend)
            .filter(|c| !c.is_empty());
        repos.insert(
            repo.root.clone(),
            RepoCache {
                checked: Instant::now(),
                path,
                stamp: now,
                choices: choices.clone(),
            },
        );
        choices
    }
}

/// Makes the git-in-WSL backend of one distribution (empty: the default).
pub type WslFactory = Box<dyn Fn(&str) -> Arc<dyn GitBackend> + Send + Sync>;

/// A `GitBackend` that sends each operation to the implementation the Git
/// backend settings choose for its family (see the module docs).
pub struct RoutedBackend {
    libgit2: Arc<dyn GitBackend>,
    system: Arc<dyn GitBackend>,
    /// Git in WSL, one backend per distribution, made on first use.
    wsl: Mutex<HashMap<String, Arc<dyn GitBackend>>>,
    wsl_factory: WslFactory,
    /// Whether git in WSL can run here (Windows; or a test's factory).
    wsl_here: bool,
    /// What was already said once in the log: `wsl` off Windows, and the
    /// repositories split between WSL and Windows.
    warned: Mutex<HashSet<PathBuf>>,
    source: Arc<dyn RoutingSource>,
    /// A `--backend` the daemon was started with: the main backend,
    /// whatever the settings say.
    pin: Option<BackendKind>,
    /// The last routing decision, for the tests.
    #[cfg(test)]
    last: Mutex<Option<(OperationFamily, BackendKind)>>,
}

impl RoutedBackend {
    /// Routes between `libgit2` and `system` (normally a `Git2Backend` whose
    /// own fallback is `system`).
    pub fn new(
        libgit2: Arc<dyn GitBackend>,
        system: Arc<dyn GitBackend>,
        source: Arc<dyn RoutingSource>,
        pin: Option<BackendKind>,
    ) -> Self {
        Self {
            libgit2,
            system,
            wsl: Mutex::new(HashMap::new()),
            wsl_factory: Box::new(|distro| {
                Arc::new(SystemGitBackend::with_runner(Arc::new(
                    gitpoulpi_cli_backend::wsl::WslRunner::new(distro),
                )))
            }),
            wsl_here: cfg!(windows),
            warned: Mutex::new(HashSet::new()),
            source,
            pin,
            #[cfg(test)]
            last: Mutex::new(None),
        }
    }

    /// Git in WSL made by `factory` (tests: an in-process helper), usable on
    /// any platform.
    pub fn with_wsl(mut self, factory: WslFactory) -> Self {
        self.wsl_factory = factory;
        self.wsl_here = true;
        self
    }

    /// The real pair: one `SystemGitBackend`, shared by the routing and by
    /// `Git2Backend`'s own fallbacks.
    pub fn production(source: Arc<dyn RoutingSource>, pin: Option<BackendKind>) -> Self {
        let system = Arc::new(SystemGitBackend::new());
        let libgit2 = Arc::new(Git2Backend::with_system(Arc::clone(&system)));
        Self::new(libgit2, system, source, pin)
    }

    /// Which kind answers `family` in `repo` (`None`: no repository yet).
    pub fn kind_for(&self, repo: Option<&RepoRef>, family: OperationFamily) -> BackendKind {
        self.decide(repo, family).0
    }

    /// The kind, and for git in WSL the distribution (the repository's own
    /// `wsl_distro`, else the global one).
    fn decide(&self, repo: Option<&RepoRef>, family: OperationFamily) -> (BackendKind, String) {
        let global = self.source.global();
        let own = repo.and_then(|r| self.source.repo(r));
        let main = self.pin.unwrap_or(global.main);
        let kind = backend_kind_for(family, main, &global.operations, own.as_ref());
        if kind != BackendKind::Wsl {
            return (kind, String::new());
        }
        if let Some(r) = repo {
            if mixes_wsl(main, &global.operations, own.as_ref()) {
                self.warn_once(
                    r.root.clone(),
                    "this repository's index operations are split between git in WSL and a Windows backend: each re-reads every file the other refreshed (Settings > Git backend)", // i18n-english
                );
            }
        }
        let distro = own
            .map(|o| o.wsl_distro)
            .filter(|d| !d.trim().is_empty())
            .unwrap_or(global.wsl_distro);
        (kind, distro)
    }

    fn warn_once(&self, key: PathBuf, text: &str) {
        let mut warned = self.warned.lock().unwrap_or_else(|e| e.into_inner());
        if warned.insert(key.clone()) {
            tracing::warn!("{}: {text}", key.display()); // i18n-english
        }
    }

    /// The main backend in force outside any repository.
    pub fn main(&self) -> BackendKind {
        self.pin.unwrap_or_else(|| self.source.global().main)
    }

    fn slot(&self, kind: BackendKind, distro: &str) -> Arc<dyn GitBackend> {
        match kind {
            BackendKind::Libgit2 => Arc::clone(&self.libgit2),
            BackendKind::SystemGit => Arc::clone(&self.system),
            BackendKind::Wsl if !self.wsl_here => {
                self.warn_once(
                    PathBuf::from("git_backend"),
                    "git in WSL is only available on Windows; system git answers instead", // i18n-english
                );
                Arc::clone(&self.system)
            }
            BackendKind::Wsl => {
                let mut map = self.wsl.lock().unwrap_or_else(|e| e.into_inner());
                let key = distro.trim().to_string();
                Arc::clone(
                    map.entry(key.clone())
                        .or_insert_with(|| (self.wsl_factory)(&key)),
                )
            }
        }
    }

    fn route(&self, repo: Option<&RepoRef>, family: OperationFamily) -> Arc<dyn GitBackend> {
        let (kind, distro) = self.decide(repo, family);
        self.note(family, kind);
        self.slot(kind, &distro)
    }

    /// Records the decision for whoever times this call
    /// (`gitpoulpi_core::route_tag`), and for the tests.
    fn note(&self, family: OperationFamily, kind: BackendKind) {
        gitpoulpi_core::route_tag::record(gitpoulpi_core::route_tag::RouteTag {
            family: family.id(),
            backend: kind.as_str(),
        });
        #[cfg(test)]
        {
            *self.last.lock().unwrap_or_else(|e| e.into_inner()) = Some((family, kind));
        }
    }

    /// The implementation of a locked family's async call (network, LFS
    /// transfers, a rewritten push): the git program the settings point at.
    fn sys(&self, repo: Option<&RepoRef>, family: OperationFamily) -> Arc<dyn GitBackend> {
        self.route(repo, family)
    }

    fn pick(&self, repo: &RepoRef, family: OperationFamily) -> Arc<dyn GitBackend> {
        self.route(Some(repo), family)
    }

    /// The last routing decision (tests).
    #[cfg(test)]
    fn last(&self) -> Option<(OperationFamily, BackendKind)> {
        *self.last.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Generates the synchronous methods that take the repository first: each
/// goes to [`RoutedBackend::pick`] for its family. (Async methods cannot be
/// generated here: `async_trait` expands before this macro does; every one
/// of them is network or LFS, written out below.)
macro_rules! routed {
    ($(
        $family:ident => fn $name:ident(&self, $repo:ident: &RepoRef $(, $arg:ident: $ty:ty)* $(,)?) -> $ret:ty;
    )*) => {
        $(
            fn $name(&self, $repo: &RepoRef $(, $arg: $ty)*) -> $ret {
                self.pick($repo, OperationFamily::$family).$name($repo $(, $arg)*)
            }
        )*
    };
}

#[async_trait::async_trait]
impl GitBackend for RoutedBackend {
    /// The main backend's name (`git2` or `system`), what `daemon status`
    /// reports.
    fn name(&self) -> &'static str {
        let main = self.main();
        if main == BackendKind::Wsl {
            // Without starting WSL to ask.
            return if self.wsl_here {
                "wsl"
            } else {
                self.system.name()
            };
        }
        self.slot(main, "").name()
    }
    fn log_engine(&self, repo: &RepoRef) -> &'static str {
        let (kind, distro) = self.decide(Some(repo), OperationFamily::Log);
        self.slot(kind, &distro).log_engine(repo)
    }
    fn discover(&self, path: &Path) -> Result<DiscoveredRepo> {
        self.route(None, OperationFamily::Repository).discover(path)
    }
    fn init(&self, path: &Path, opts: &InitOptions) -> Result<RepoRef> {
        self.route(None, OperationFamily::Repository)
            .init(path, opts)
    }
    fn set_network_auth(&self, repo: &RepoRef, auth: Option<NetworkAuth>) {
        self.pick(repo, OperationFamily::Network)
            .set_network_auth(repo, auth)
    }

    routed! {
        Status => fn status(&self, repo: &RepoRef) -> Result<WorkingTree>;
        Status => fn rebase_state(&self, repo: &RepoRef) -> Result<Option<RebaseState>>;

        Log => fn log(&self, repo: &RepoRef, opts: &LogOptions) -> Result<CommitGraph>;
        // Both implementations count with system git; the in-process count
        // is `log.commit_count`'s, answered by the daemon itself.
        Log => fn count_commits(&self, repo: &RepoRef, opts: &LogOptions) -> Result<u64>;
        Log => fn maintain_commit_graph(&self, repo: &RepoRef) -> Result<CommitGraphOutcome>;
        Repository => fn repo_tuning(&self, repo: &RepoRef) -> Result<RepoTuning>;
        Log => fn commit_nodes(&self, repo: &RepoRef, ids: &[Oid], use_mailmap: bool) -> Result<Vec<CommitNode>>;
        Log => fn commit_stats(&self, repo: &RepoRef, ids: &[Oid]) -> Result<Vec<CommitStat>>;
        Log => fn commit_messages(&self, repo: &RepoRef, query: &CommitMessagesQuery) -> Result<CommitMessages>;
        Log => fn reflog(&self, repo: &RepoRef, refname: &str, skip: usize, limit: usize) -> Result<ReflogPage>;
        Log => fn mailmap_resolve(&self, repo: &RepoRef, idents: &[gitpoulpi_core::domain::rewrite::Ident]) -> Result<Vec<gitpoulpi_core::domain::rewrite::Ident>>;

        Diff => fn diff(&self, repo: &RepoRef, target: DiffTarget) -> Result<Vec<FileDiff>>;
        Diff => fn diff_files(&self, repo: &RepoRef, target: DiffTarget) -> Result<DiffFileList>;
        Diff => fn diff_paths(&self, repo: &RepoRef, target: DiffTarget, paths: &[PathBuf]) -> Result<Vec<FileDiff>>;

        Blame => fn blame(&self, repo: &RepoRef, path: &Path, at: Oid) -> Result<Blame>;

        Files => fn read_blob(&self, repo: &RepoRef, path: &Path, source: &BlobSource) -> Result<Blob>;
        Files => fn read_blob_bytes(&self, repo: &RepoRef, path: &Path, source: &BlobSource, max: u64) -> Result<BlobBytes>;
        Files => fn list_tree(&self, repo: &RepoRef, at: Oid) -> Result<Vec<PathBuf>>;
        Files => fn grep_tree(&self, repo: &RepoRef, at: Oid, terms: &[String], max_hits: usize) -> Result<Vec<GrepHit>>;
        Files => fn blob_bytes(&self, repo: &RepoRef, oid: Oid) -> Result<Vec<u8>>;
        Files => fn lfs_files(&self, repo: &RepoRef, at: Option<Oid>) -> Result<Vec<LfsFile>>;

        Refs => fn refs(&self, repo: &RepoRef) -> Result<Vec<Ref>>;
        Refs => fn resolve(&self, repo: &RepoRef, rev: &str) -> Result<Oid>;
        Refs => fn merge_base(&self, repo: &RepoRef, a: Oid, b: Oid) -> Result<Option<Oid>>;
        Refs => fn ahead_behind(&self, repo: &RepoRef, tip: Oid, base: Oid) -> Result<(u32, u32)>;
        Refs => fn remotes(&self, repo: &RepoRef) -> Result<Vec<Remote>>;
        Refs => fn stashes(&self, repo: &RepoRef) -> Result<Vec<Stash>>;
        Refs => fn worktrees(&self, repo: &RepoRef) -> Result<Vec<Worktree>>;
        Refs => fn submodules(&self, repo: &RepoRef) -> Result<Vec<Submodule>>;

        Conflicts => fn conflicts(&self, repo: &RepoRef) -> Result<Vec<ConflictSet>>;
        Conflicts => fn conflict_entries(&self, repo: &RepoRef) -> Result<Vec<ConflictEntry>>;
        Conflicts => fn merge_document(&self, repo: &RepoRef, path: &Path) -> Result<MergeDocument>;
        Conflicts => fn predict_merge_conflicts(&self, repo: &RepoRef, ours: Oid, theirs: Oid) -> Result<Vec<String>>;

        Stage => fn stage(&self, repo: &RepoRef, target: &StageTarget) -> Result<()>;
        Stage => fn unstage(&self, repo: &RepoRef, target: &StageTarget) -> Result<()>;
        Stage => fn discard(&self, repo: &RepoRef, paths: &[String]) -> Result<()>;

        Commit => fn commit(&self, repo: &RepoRef, message: &str, opts: &CommitOptions) -> Result<Oid>;

        Branches => fn branch_create(&self, repo: &RepoRef, name: &str, at: Oid) -> Result<()>;
        Branches => fn branch_delete(&self, repo: &RepoRef, name: &str) -> Result<()>;
        Branches => fn branch_rename(&self, repo: &RepoRef, old_name: &str, new_name: &str) -> Result<()>;
        Branches => fn branch_set_upstream(&self, repo: &RepoRef, branch: &str, upstream: Option<&str>) -> Result<()>;
        Branches => fn fast_forward(&self, repo: &RepoRef, branch: &str, target: Oid) -> Result<FastForwardOutcome>;

        Tags => fn tag_create(&self, repo: &RepoRef, name: &str, at: Oid, annotated_message: Option<&str>) -> Result<()>;
        Tags => fn tag_delete(&self, repo: &RepoRef, name: &str) -> Result<()>;
        Tags => fn tag_annotate(&self, repo: &RepoRef, name: &str, message: &str) -> Result<()>;
        Tags => fn tag_move(&self, repo: &RepoRef, name: &str, to: Oid, force: bool) -> Result<()>;
        Tags => fn tag_merge_branch(&self, repo: &RepoRef, name: &str, branch: &str, message: Option<&str>) -> Result<Oid>;

        Reset => fn reset(&self, repo: &RepoRef, target: Oid, mode: ResetMode) -> Result<()>;

        Reword => fn reword(&self, repo: &RepoRef, commit: Oid, message: &str) -> Result<RewordOutcome>;
        Reword => fn amend_commit(&self, repo: &RepoRef, commit: Oid, amend: &CommitAmend) -> Result<RewordOutcome>;

        Config => fn config_section(&self, repo: &RepoRef, section: &str) -> Result<Vec<(String, String)>>;
        Config => fn config_sections(&self, repo: &RepoRef, sections: &[String]) -> Result<Vec<(String, Vec<(String, String)>)>>;
        Config => fn set_config_section(&self, repo: &RepoRef, section: &str, entries: &[(String, String)]) -> Result<()>;
        Config => fn remote_dependents(&self, repo: &RepoRef, remote: &str) -> Result<Vec<String>>;
        Config => fn ssh_command(&self, repo: &RepoRef) -> Result<Option<String>>;
        Config => fn set_ssh_command(&self, repo: &RepoRef, command: Option<&str>) -> Result<()>;
        Config => fn repo_config(&self, repo: &RepoRef, key: &str) -> Result<Option<String>>;
        Config => fn set_repo_config(&self, repo: &RepoRef, key: &str, value: Option<&str>) -> Result<()>;
        Config => fn config_entries(&self, repo: &RepoRef, prefixes: &[&str]) -> Result<Vec<(String, String)>>;
        Config => fn remote_set_url(&self, repo: &RepoRef, name: &str, url: &str) -> Result<()>;
        Config => fn remote_set_push_url(&self, repo: &RepoRef, name: &str, url: Option<&str>) -> Result<()>;

        Snapshots => fn ref_snapshot(&self, repo: &RepoRef, scope: &RefScope) -> Result<RefSnapshot>;
        Snapshots => fn update_refs(&self, repo: &RepoRef, updates: &[RefUpdate], reflog_message: &str) -> Result<()>;
        Snapshots => fn index_tree(&self, repo: &RepoRef) -> Result<Oid>;
        Snapshots => fn index_restore(&self, repo: &RepoRef, tree: Oid) -> Result<()>;
        Snapshots => fn snapshot_create(&self, repo: &RepoRef, paths: &[String]) -> Result<Snapshot>;
        Snapshots => fn snapshot_restore(&self, repo: &RepoRef, snapshot: Oid, paths: &[String]) -> Result<()>;
        Snapshots => fn path_hashes(&self, repo: &RepoRef, paths: &[String]) -> Result<Vec<PathHash>>;

        // -- only system git implements these ------------------------------

        Network => fn tag_take_remote(&self, repo: &RepoRef, remote: &str, name: &str) -> Result<()>;
        Tags => fn tag_keep_deleted_on_remote(&self, repo: &RepoRef, names: &[String]) -> Result<()>;

        Checkout => fn checkout(&self, repo: &RepoRef, target: &CheckoutTarget) -> Result<()>;
        Checkout => fn branch_create_tracking(&self, repo: &RepoRef, local_name: &str, upstream: &str) -> Result<()>;
        Checkout => fn move_head_keep(&self, repo: &RepoRef, branch: &str, from: Oid, to: Oid) -> Result<()>;

        Merge => fn merge(&self, repo: &RepoRef, from: &Ref, opts: &MergeOptions) -> Result<MergeOutcome>;

        Rebase => fn rebase(&self, repo: &RepoRef, onto: &Ref, opts: &RebaseOptions) -> Result<RebaseOutcome>;
        Rebase => fn rebase_plan(&self, repo: &RepoRef, upstream: Option<Oid>) -> Result<RebasePlanDraft>;
        Rebase => fn rebase_interactive(&self, repo: &RepoRef, req: &InteractiveRebase) -> Result<RebaseOutcome>;
        Rebase => fn rebase_continue(&self, repo: &RepoRef) -> Result<RebaseOutcome>;
        Rebase => fn rebase_skip(&self, repo: &RepoRef) -> Result<RebaseOutcome>;
        Rebase => fn rebase_abort(&self, repo: &RepoRef) -> Result<()>;

        CherryPickRevert => fn cherry_pick(&self, repo: &RepoRef, commits: &[Oid], opts: &CherryPickOptions) -> Result<CherryPickOutcome>;
        CherryPickRevert => fn revert(&self, repo: &RepoRef, commit: Oid, mainline: Option<u32>) -> Result<RevertOutcome>;

        Stash => fn stash_push(&self, repo: &RepoRef, message: Option<&str>, include_untracked: bool) -> Result<Option<StashId>>;
        Stash => fn stash_push_paths(&self, repo: &RepoRef, message: Option<&str>, paths: &[String]) -> Result<Option<StashId>>;
        Stash => fn stash_pop(&self, repo: &RepoRef, id: StashId) -> Result<()>;
        Stash => fn stash_apply(&self, repo: &RepoRef, id: StashId) -> Result<()>;
        Stash => fn stash_drop(&self, repo: &RepoRef, id: StashId) -> Result<()>;
        Stash => fn stash_store(&self, repo: &RepoRef, commit: Oid, message: &str) -> Result<()>;
        Stash => fn stash_from_commit(&self, repo: &RepoRef, commit: Oid, message: Option<&str>) -> Result<Oid>;
        Stash => fn stash_paths(&self, repo: &RepoRef, commit: Oid) -> Result<Vec<String>>;

        Worktrees => fn worktree_add(&self, repo: &RepoRef, path: &Path, opts: &WorktreeAddOptions) -> Result<Worktree>;
        Worktrees => fn worktree_changes(&self, repo: &RepoRef, path: &Path) -> Result<Vec<WorktreeChange>>;
        Worktrees => fn worktree_remove(&self, repo: &RepoRef, path: &Path, opts: &WorktreeRemoveOptions) -> Result<WorktreeRemoved>;

        Submodules => fn submodule_init(&self, repo: &RepoRef, paths: &[String]) -> Result<()>;
        Submodules => fn submodule_update(&self, repo: &RepoRef, opts: &SubmoduleUpdateOptions) -> Result<()>;

        Rewrite => fn split_source(&self, repo: &RepoRef, commit: Oid) -> Result<SplitSource>;
        Rewrite => fn split_commit(&self, repo: &RepoRef, req: &SplitCommit) -> Result<SplitOutcome>;
        Rewrite => fn rewrite_preview(&self, repo: &RepoRef, recipe: &Recipe, progress: RewriteProgressSink<'_>) -> Result<RewritePlan>;
        Rewrite => fn rewrite_apply(&self, repo: &RepoRef, plan: &RewritePlan) -> Result<RewriteOutcome>;
        Rewrite => fn rewrite_extract(&self, repo: &RepoRef, plan: &RewritePlan, target: &Path) -> Result<RewriteOutcome>;
        Rewrite => fn rewrite_discard(&self, repo: &RepoRef, run: &RunId) -> Result<()>;
        Rewrite => fn rewrite_load(&self, repo: &RepoRef, run: &RunId) -> Result<Option<RewritePlan>>;
        Rewrite => fn rewrite_record(&self, repo: &RepoRef, run: &RunId) -> Result<gitpoulpi_core::domain::rewrite::RewriteRecord>;
        Rewrite => fn rewrite_maps(&self, repo: &RepoRef, run: &RunId, out: Option<&Path>) -> Result<gitpoulpi_core::domain::rewrite::RewriteMaps>;
        Rewrite => fn rewrite_purge(&self, repo: &RepoRef, req: &gitpoulpi_core::domain::rewrite::PurgeRequest, progress: gitpoulpi_core::domain::rewrite::PurgeProgressSink<'_>) -> Result<gitpoulpi_core::domain::rewrite::PurgeOutcome>;
        Rewrite => fn rewrite_blob_diff(&self, repo: &RepoRef, run: &RunId, commit: Oid, path: &str) -> Result<gitpoulpi_core::domain::rewrite::BlobChange>;
        Rewrite => fn rewrite_script_check(&self, repo: &RepoRef, script: &gitpoulpi_core::domain::rewrite::ScriptRef, policy: &gitpoulpi_core::domain::rewrite::ScriptPolicy) -> Result<gitpoulpi_core::domain::rewrite::script::ScriptCheck>;
        Rewrite => fn rewrite_script_test(&self, repo: &RepoRef, script: &gitpoulpi_core::domain::rewrite::ScriptRef, policy: &gitpoulpi_core::domain::rewrite::ScriptPolicy, commits: &[Oid]) -> Result<Vec<gitpoulpi_core::domain::rewrite::script::ScriptTestRow>>;
        Rewrite => fn rewrite_scan_secrets(&self, repo: &RepoRef, scope: &gitpoulpi_core::domain::rewrite::Scope, progress: RewriteProgressSink<'_>) -> Result<gitpoulpi_core::domain::rewrite::SecretScan>;
        Rewrite => fn rewrite_analyze(&self, repo: &RepoRef, scope: &gitpoulpi_core::domain::rewrite::Scope, top: u32, progress: RewriteProgressSink<'_>) -> Result<gitpoulpi_core::domain::rewrite::SizeAnalysis>;
        Rewrite => fn rewrite_tools(&self, repo: &RepoRef, fresh: bool) -> Result<gitpoulpi_core::domain::rewrite::RewriteTools>;
        Rewrite => fn rewrite_check_signing(&self, repo: &RepoRef) -> Result<gitpoulpi_core::domain::rewrite::SigningCheck>;
        Rewrite => fn mailmap_identities(&self, repo: &RepoRef, scope: &gitpoulpi_core::domain::rewrite::Scope, options: &gitpoulpi_core::domain::rewrite::ScopeOptions) -> Result<gitpoulpi_core::domain::rewrite::IdentityList>;
        Rewrite => fn mailmap_add(&self, repo: &RepoRef, canonical: &gitpoulpi_core::domain::rewrite::Ident, from: &[gitpoulpi_core::domain::rewrite::Ident], file: Option<&str>) -> Result<gitpoulpi_core::domain::rewrite::MailmapAdded>;

        Lfs => fn lfs_status(&self, repo: &RepoRef) -> Result<LfsRepoStatus>;
        Lfs => fn lfs_install(&self, repo: &RepoRef, scope: LfsInstallScope) -> Result<()>;
        Lfs => fn lfs_track(&self, repo: &RepoRef, patterns: &[String], opts: &LfsTrackOptions) -> Result<Vec<LfsPattern>>;
        Lfs => fn lfs_untrack(&self, repo: &RepoRef, patterns: &[String]) -> Result<Vec<LfsPattern>>;
        Lfs => fn lfs_prune(&self, repo: &RepoRef) -> Result<()>;

        Patches => fn patch_create(&self, repo: &RepoRef, source: &PatchSource, dest: &Path) -> Result<PatchCreated>;
        Patches => fn patch_apply(&self, repo: &RepoRef, patch: &Path) -> Result<PatchApplied>;
        Patches => fn patch_files(&self, repo: &RepoRef, patch: &Path) -> Result<Vec<String>>;
        Patches => fn apply_commit_to_worktree(&self, repo: &RepoRef, commit: Oid) -> Result<PatchApplied>;
        Patches => fn discard_part(&self, repo: &RepoRef, target: &DiscardTarget) -> Result<()>;
        Patches => fn am_continue(&self, repo: &RepoRef) -> Result<AmOutcome>;
        Patches => fn am_skip(&self, repo: &RepoRef) -> Result<AmOutcome>;
        Patches => fn am_abort(&self, repo: &RepoRef) -> Result<()>;

        FileHistory => fn file_history(&self, repo: &RepoRef, path: &Path, start: Oid, skip: usize, limit: usize) -> Result<FileHistoryPage>;

        PatchIds => fn cherry_counts(&self, repo: &RepoRef, local: Oid, remote: Oid) -> Result<(u32, u32)>;

        Remotes => fn remote_add(&self, repo: &RepoRef, name: &str, url: &str) -> Result<()>;
        Remotes => fn remote_remove(&self, repo: &RepoRef, name: &str) -> Result<()>;
        Remotes => fn remote_rename(&self, repo: &RepoRef, old_name: &str, new_name: &str) -> Result<()>;
        Remotes => fn leftover_remotes(&self, repo: &RepoRef) -> Result<Vec<String>>;

        ConflictResolution => fn resolve_conflict(&self, repo: &RepoRef, path: &Path, resolution: ConflictResolution, opts: &ResolveOptions) -> Result<()>;
        ConflictResolution => fn unresolve_conflict(&self, repo: &RepoRef, path: &Path, entry: &ConflictEntry) -> Result<()>;

        SparseCheckout => fn sparse_checkout_status(&self, repo: &RepoRef) -> Result<SparseState>;
        SparseCheckout => fn sparse_checkout_set(&self, repo: &RepoRef, dirs: &[String]) -> Result<()>;
        SparseCheckout => fn sparse_checkout_disable(&self, repo: &RepoRef) -> Result<()>;

        FileEdits => fn delete_files(&self, repo: &RepoRef, paths: &[String]) -> Result<()>;
        FileEdits => fn convert_files(&self, repo: &RepoRef, paths: &[String], op: gitpoulpi_core::textconv::ConvertOp) -> Result<gitpoulpi_core::textconv::ConvertReport>;
        FileEdits => fn gitignore_add(&self, repo: &RepoRef, pattern: &str, file: Option<&str>) -> Result<bool>;
        FileEdits => fn gitattributes_treat(&self, repo: &RepoRef, paths: &[String], scope: RuleScope, file: Option<&str>, treat: Treat) -> Result<AttributesWrite>;
        FileEdits => fn binary_paths(&self, repo: &RepoRef, paths: &[String]) -> Result<Vec<bool>>;

        Recovery => fn lost_commits(&self, repo: &RepoRef, opts: &LostCommitOptions) -> Result<LostCommitsPage>;
        Recovery => fn operation_state(&self, repo: &RepoRef) -> Result<Option<OperationState>>;
        Recovery => fn operation_abort(&self, repo: &RepoRef) -> Result<()>;
        Recovery => fn operation_skip(&self, repo: &RepoRef) -> Result<()>;
        Recovery => fn index_lock(&self, repo: &RepoRef) -> Result<Option<IndexLock>>;
        Recovery => fn index_lock_remove(&self, repo: &RepoRef) -> Result<()>;
    }

    // -- network and LFS transfers: system git, always ----------------------

    async fn tag_push(
        &self,
        repo: &RepoRef,
        remote: &str,
        selection: &TagSelection,
    ) -> Result<PushOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .tag_push(repo, remote, selection)
            .await
    }
    async fn tag_delete_remote(&self, repo: &RepoRef, remote: &str, name: &str) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Network)
            .tag_delete_remote(repo, remote, name)
            .await
    }
    async fn tag_fetch(&self, repo: &RepoRef, remote: &str, name: &str) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Network)
            .tag_fetch(repo, remote, name)
            .await
    }
    async fn tag_force_push(&self, repo: &RepoRef, remote: &str, name: &str) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Network)
            .tag_force_push(repo, remote, name)
            .await
    }
    async fn branch_delete_remote(&self, repo: &RepoRef, remote: &str, name: &str) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Network)
            .branch_delete_remote(repo, remote, name)
            .await
    }
    async fn remote_ref_value(
        &self,
        repo: &RepoRef,
        remote: &str,
        full_ref: &str,
    ) -> Result<Option<Oid>> {
        self.sys(Some(repo), OperationFamily::Network)
            .remote_ref_value(repo, remote, full_ref)
            .await
    }
    async fn remote_ref_update(
        &self,
        repo: &RepoRef,
        remote: &str,
        full_ref: &str,
        new: Option<Oid>,
        expect: Option<Oid>,
    ) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Network)
            .remote_ref_update(repo, remote, full_ref, new, expect)
            .await
    }
    async fn push_rewritten(
        &self,
        repo: &RepoRef,
        req: &gitpoulpi_core::domain::rewrite::PushRewritten,
    ) -> Result<gitpoulpi_core::domain::rewrite::PushRewrittenOutcome> {
        self.sys(Some(repo), OperationFamily::Rewrite)
            .push_rewritten(repo, req)
            .await
    }
    async fn remote_access_check(
        &self,
        repo: &RepoRef,
        remote: &str,
        opts: &RemoteAccessOptions,
    ) -> Result<RemoteAccessReport> {
        self.sys(Some(repo), OperationFamily::Network)
            .remote_access_check(repo, remote, opts)
            .await
    }
    async fn fetch(
        &self,
        repo: &RepoRef,
        remote: &str,
        opts: &FetchOptions,
    ) -> Result<FetchOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .fetch(repo, remote, opts)
            .await
    }
    async fn fetch_all(&self, repo: &RepoRef, opts: &FetchOptions) -> Result<FetchOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .fetch_all(repo, opts)
            .await
    }
    async fn fetch_ref_as_branch(
        &self,
        repo: &RepoRef,
        remote: &str,
        remote_ref: &str,
        branch: &str,
    ) -> Result<FetchOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .fetch_ref_as_branch(repo, remote, remote_ref, branch)
            .await
    }
    async fn fetch_refspec(
        &self,
        repo: &RepoRef,
        remote: &str,
        refspec: &str,
    ) -> Result<FetchOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .fetch_refspec(repo, remote, refspec)
            .await
    }
    async fn pull(&self, repo: &RepoRef, opts: &PullOptions) -> Result<PullOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .pull(repo, opts)
            .await
    }
    async fn pull_fetch(&self, repo: &RepoRef, opts: &PullOptions) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Network)
            .pull_fetch(repo, opts)
            .await
    }
    async fn pull_integrate(&self, repo: &RepoRef, opts: &PullOptions) -> Result<PullOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .pull_integrate(repo, opts)
            .await
    }
    async fn push(&self, repo: &RepoRef, remote: &str, opts: &PushOptions) -> Result<PushOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .push(repo, remote, opts)
            .await
    }
    async fn push_for_review(
        &self,
        repo: &RepoRef,
        remote: &str,
        branch: &str,
        topic: Option<&str>,
    ) -> Result<PushOutcome> {
        self.sys(Some(repo), OperationFamily::Network)
            .push_for_review(repo, remote, branch, topic)
            .await
    }
    async fn clone(&self, url: &str, dest: &Path, opts: &CloneOptions) -> Result<RepoRef> {
        GitBackend::clone(&*self.sys(None, OperationFamily::Network), url, dest, opts).await
    }
    async fn clone_with_progress(
        &self,
        url: &str,
        dest: &Path,
        opts: &CloneOptions,
        progress: CloneProgressSink<'_>,
    ) -> Result<RepoRef> {
        self.sys(None, OperationFamily::Network)
            .clone_with_progress(url, dest, opts, progress)
            .await
    }
    async fn lfs_fetch(
        &self,
        repo: &RepoRef,
        remote: &str,
        opts: &LfsFetchOptions,
        progress: LfsProgressSink<'_>,
    ) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_fetch(repo, remote, opts, progress)
            .await
    }
    async fn lfs_pull(
        &self,
        repo: &RepoRef,
        remote: &str,
        progress: LfsProgressSink<'_>,
    ) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_pull(repo, remote, progress)
            .await
    }
    async fn lfs_checkout(
        &self,
        repo: &RepoRef,
        paths: &[PathBuf],
        progress: LfsProgressSink<'_>,
    ) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_checkout(repo, paths, progress)
            .await
    }
    async fn lfs_push(
        &self,
        repo: &RepoRef,
        remote: &str,
        opts: &LfsPushOptions,
        progress: LfsProgressSink<'_>,
    ) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_push(repo, remote, opts, progress)
            .await
    }
    async fn lfs_locks(&self, repo: &RepoRef, remote: &str) -> Result<Vec<LfsLock>> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_locks(repo, remote)
            .await
    }
    async fn lfs_lock(&self, repo: &RepoRef, remote: &str, path: &Path) -> Result<LfsLock> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_lock(repo, remote, path)
            .await
    }
    async fn lfs_unlock(
        &self,
        repo: &RepoRef,
        remote: &str,
        path: &Path,
        force: bool,
    ) -> Result<()> {
        self.sys(Some(repo), OperationFamily::Lfs)
            .lfs_unlock(repo, remote, path, force)
            .await
    }
}

#[cfg(test)]
mod tests;
