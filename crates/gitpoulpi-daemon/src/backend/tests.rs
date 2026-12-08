//! The per-operation routing: a forced family goes to the forced backend, a
//! family only system git implements always goes there, libgit2's own
//! correctness fallbacks still apply when libgit2 is forced, and a change of
//! the settings applies to the next request.

use super::*;
use gitpoulpi_config::OperationBackend;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};

fn repo() -> FixtureRepo {
    FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .build()
}

fn choices(main: BackendKind, forced: &[(OperationFamily, OperationBackend)]) -> GlobalChoices {
    let mut operations = OperationBackends::default();
    for (family, choice) in forced {
        assert!(operations.set(*family, *choice), "{family:?} has a choice");
    }
    GlobalChoices {
        main,
        operations,
        ..Default::default()
    }
}

fn router(source: &Arc<FixedSource>) -> RoutedBackend {
    RoutedBackend::production(Arc::clone(source) as Arc<dyn RoutingSource>, None)
}

#[test]
fn the_selection_actually_changes_which_implementation_is_built() {
    let git2 = backend_for(DefaultBackend::Git2);
    let system = backend_for(DefaultBackend::System);
    assert_eq!(git2.name(), "git2");
    assert_eq!(system.name(), "system");
}

#[test]
fn a_forced_family_goes_to_the_forced_backend_and_the_others_inherit() {
    let repo = repo();
    let r = repo.repo_ref();
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::Libgit2,
        &[(OperationFamily::Status, OperationBackend::SystemGit)],
    )));
    let backend = router(&source);
    backend.status(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Status, BackendKind::SystemGit))
    );
    backend.refs(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Refs, BackendKind::Libgit2))
    );
    assert_eq!(backend.name(), "git2");

    // The other way round: system git main, one family forced to libgit2.
    source.set(choices(
        BackendKind::SystemGit,
        &[(OperationFamily::Refs, OperationBackend::Libgit2)],
    ));
    backend.refs(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Refs, BackendKind::Libgit2))
    );
    backend.status(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Status, BackendKind::SystemGit))
    );
    assert_eq!(backend.name(), "system");
}

#[test]
fn the_kind_picks_the_implementation_of_that_kind() {
    let source = Arc::new(FixedSource::new(GlobalChoices::default()));
    let backend = router(&source);
    assert_eq!(backend.slot(BackendKind::Libgit2, "").name(), "git2");
    assert_eq!(backend.slot(BackendKind::SystemGit, "").name(), "system");
}

#[test]
fn a_family_only_system_git_implements_is_always_system_git() {
    let repo = repo();
    let r = repo.repo_ref();
    let every_family_libgit2: Vec<_> = OperationFamily::BOTH
        .iter()
        .map(|f| (*f, OperationBackend::Libgit2))
        .collect();
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::Libgit2,
        &every_family_libgit2,
    )));
    *source.repo.lock().unwrap() = Some(GitBackendConfig {
        main: Some(BackendKind::Libgit2),
        operations: OperationBackends::default(),
        ..Default::default()
    });
    let backend = router(&source);
    for family in OperationFamily::LOCKED {
        assert_eq!(
            backend.kind_for(Some(&r), *family),
            BackendKind::SystemGit,
            "{family:?}"
        );
    }
    backend.operation_state(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Recovery, BackendKind::SystemGit))
    );
    let head = backend.resolve(&r, "HEAD").unwrap();
    backend
        .file_history(&r, Path::new("README.md"), head, 0, 10)
        .unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::FileHistory, BackendKind::SystemGit))
    );
    backend.stash_push(&r, None, false).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Stash, BackendKind::SystemGit))
    );
}

/// libgit2 runs no hooks, so `Git2Backend` commits through system git in a
/// repository that has one: forcing libgit2 for commits must not skip it.
#[cfg(unix)]
#[test]
fn a_correctness_fallback_still_applies_when_libgit2_is_forced() {
    use std::os::unix::fs::PermissionsExt;
    let repo = repo();
    let r = repo.repo_ref();
    let hooks = repo.root().join(".git").join("hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    let hook = hooks.join("pre-commit");
    let marker = repo.root().join(".git").join("hook-ran");
    std::fs::write(
        &hook,
        format!("#!/bin/sh\ntouch '{}'\nexit 0\n", marker.display()),
    )
    .unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::SystemGit,
        &[
            (OperationFamily::Commit, OperationBackend::Libgit2),
            (OperationFamily::Stage, OperationBackend::Libgit2),
        ],
    )));
    let backend = router(&source);
    std::fs::write(repo.root().join("new.txt"), "hello").unwrap();
    backend
        .stage(&r, &StageTarget::File("new.txt".into()))
        .unwrap();
    backend
        .commit(&r, "with a hook", &CommitOptions::default())
        .unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Commit, BackendKind::Libgit2)),
        "the commit went to the libgit2 side"
    );
    assert!(
        marker.exists(),
        "the hook ran: Git2Backend handed the commit to system git"
    );
}

#[test]
fn a_repository_override_wins_over_the_global_choices() {
    let repo = repo();
    let r = repo.repo_ref();
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::Libgit2,
        &[(OperationFamily::Diff, OperationBackend::Libgit2)],
    )));
    *source.repo.lock().unwrap() = Some(GitBackendConfig {
        main: Some(BackendKind::SystemGit),
        operations: OperationBackends::default(),
        ..Default::default()
    });
    let backend = router(&source);
    assert_eq!(
        backend.kind_for(Some(&r), OperationFamily::Diff),
        BackendKind::SystemGit
    );
    // Outside a repository only the global choices apply.
    assert_eq!(
        backend.kind_for(None, OperationFamily::Repository),
        BackendKind::Libgit2
    );
}

#[test]
fn a_pin_replaces_the_main_backend_only() {
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::Libgit2,
        &[(OperationFamily::Status, OperationBackend::Libgit2)],
    )));
    let backend = RoutedBackend::production(
        Arc::clone(&source) as Arc<dyn RoutingSource>,
        Some(BackendKind::SystemGit),
    );
    assert_eq!(backend.name(), "system");
    assert_eq!(
        backend.kind_for(None, OperationFamily::Diff),
        BackendKind::SystemGit
    );
    assert_eq!(
        backend.kind_for(None, OperationFamily::Status),
        BackendKind::Libgit2
    );
}

fn ambient(file: &Path) -> AmbientSource {
    AmbientSource::with_file(Some(file.to_path_buf()), Box::new(|_| None), Duration::ZERO)
}

#[test]
fn the_ambient_source_follows_the_config_file_live() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("config.toml");
    let source = ambient(&file);
    // No file: the defaults.
    assert_eq!(source.global(), GlobalChoices::default());
    std::fs::write(
        &file,
        "[git_backend]\nmain = \"system-git\"\n[git_backend.operations]\nblame = \"libgit2\"\n",
    )
    .unwrap();
    let now = source.global();
    assert_eq!(now.main, BackendKind::SystemGit);
    assert_eq!(now.operations.blame, OperationBackend::Libgit2);
    // The older key alone still chooses the main backend.
    std::fs::write(&file, "[general]\ndefault_backend = \"system\"\n").unwrap();
    assert_eq!(source.global().main, BackendKind::SystemGit);
    assert_eq!(source.global().operations, OperationBackends::default());
    // A broken file keeps the choices in force.
    std::fs::write(&file, "[git_backend]\nmain = \"mercurial-and-more\"\n").unwrap();
    assert_eq!(source.global().main, BackendKind::SystemGit);
    std::fs::write(&file, "[git_backend]\nmain = \"libgit2\"\n").unwrap();
    assert_eq!(source.global().main, BackendKind::Libgit2);
}

#[test]
fn the_ambient_source_reads_a_repositorys_own_choices() {
    let repo = repo();
    let r = repo.repo_ref();
    let dir = tempfile::tempdir().unwrap();
    let source = ambient(&dir.path().join("config.toml"));
    assert_eq!(source.repo(&r), None);
    let path = gitpoulpi_session::RepoState::path_for(
        &r.root,
        gitpoulpi_config::DEFAULT_REPO_DATA_LOCATION,
    );
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state.preferences.git_backend.main = Some(BackendKind::SystemGit);
    state.save(&path).unwrap();
    assert_eq!(
        source.repo(&r).and_then(|c| c.main),
        Some(BackendKind::SystemGit)
    );
    state.preferences.git_backend = GitBackendConfig::default();
    state.save(&path).unwrap();
    assert_eq!(source.repo(&r), None);
}

/// Each routed call leaves its decision for the code that times git calls
/// (`gitpoulpi_core::route_tag`), on the calling thread.
#[test]
fn every_routed_call_leaves_its_route_tag() {
    let repo = repo();
    let r = repo.repo_ref();
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::Libgit2,
        &[(OperationFamily::Status, OperationBackend::SystemGit)],
    )));
    let backend = router(&source);
    let _ = gitpoulpi_core::route_tag::take();
    backend.status(&r).unwrap();
    assert_eq!(
        gitpoulpi_core::route_tag::take(),
        Some(gitpoulpi_core::route_tag::RouteTag {
            family: "status",
            backend: "system-git",
        })
    );
    backend.refs(&r).unwrap();
    assert_eq!(
        gitpoulpi_core::route_tag::take().map(|t| (t.family, t.backend)),
        Some(("refs", "libgit2"))
    );
}

/// Git in WSL is a third slot: one backend per distribution (the
/// repository's own `wsl_distro` first), its calls tagged `wsl`, and the
/// locked families follow a WSL main. The test's factory serves the helper
/// in process (Unix), so the routing is exercised off Windows too.
#[cfg(unix)]
#[test]
fn git_in_wsl_is_its_own_slot_per_distribution_and_tagged_wsl() {
    let repo = repo();
    let r = repo.repo_ref();
    let made = Arc::new(Mutex::new(Vec::<String>::new()));
    let seen = Arc::clone(&made);
    let source = Arc::new(FixedSource::new(GlobalChoices {
        main: BackendKind::Libgit2,
        operations: {
            let mut o = OperationBackends::default();
            o.set(OperationFamily::Log, OperationBackend::Wsl);
            o
        },
        wsl_distro: "Ubuntu".into(),
    }));
    let backend = router(&source).with_wsl(Box::new(move |distro| {
        seen.lock().unwrap().push(distro.to_string());
        Arc::new(SystemGitBackend::with_runner(Arc::new(
            gitpoulpi_cli_backend::wsl::WslRunner::in_process(),
        )))
    }));
    let _ = gitpoulpi_core::route_tag::take();
    let log = backend.log(&r, &LogOptions::default()).unwrap();
    assert!(!log.nodes.is_empty());
    assert_eq!(
        gitpoulpi_core::route_tag::take().map(|t| (t.family, t.backend)),
        Some(("log", "wsl"))
    );
    backend.log(&r, &LogOptions::default()).unwrap();
    assert_eq!(*made.lock().unwrap(), ["Ubuntu"], "one backend, kept");
    // The repository's own distribution wins.
    *source.repo.lock().unwrap() = Some(GitBackendConfig {
        wsl_distro: "Debian".into(),
        ..Default::default()
    });
    backend.log(&r, &LogOptions::default()).unwrap();
    assert_eq!(*made.lock().unwrap(), ["Ubuntu", "Debian"]);
    // A WSL main takes the families only a git program does.
    source.set(GlobalChoices {
        main: BackendKind::Wsl,
        ..Default::default()
    });
    *source.repo.lock().unwrap() = None;
    backend.stashes(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Refs, BackendKind::Wsl))
    );
    assert_eq!(
        backend.kind_for(Some(&r), OperationFamily::Merge),
        BackendKind::Wsl
    );
    assert_eq!(backend.name(), "wsl");
}

/// A family only a git program does has its own choice: git in WSL for the Stash family alone (a libgit2
/// main), the other such families staying on system git, the repository's own choice winning, and libgit2
/// never being an answer for them.
#[cfg(unix)]
#[test]
fn a_family_only_a_git_program_does_follows_its_own_choice() {
    let repo = repo();
    let r = repo.repo_ref();
    let source = Arc::new(FixedSource::new(choices(
        BackendKind::Libgit2,
        &[
            (OperationFamily::Stash, OperationBackend::Wsl),
            (OperationFamily::Merge, OperationBackend::Libgit2),
        ],
    )));
    let backend = router(&source).with_wsl(Box::new(|_| {
        Arc::new(SystemGitBackend::with_runner(Arc::new(
            gitpoulpi_cli_backend::wsl::WslRunner::in_process(),
        )))
    }));
    assert_eq!(
        backend.kind_for(Some(&r), OperationFamily::Stash),
        BackendKind::Wsl
    );
    backend.stash_push(&r, None, false).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Stash, BackendKind::Wsl))
    );
    for family in [OperationFamily::Merge, OperationFamily::Network] {
        assert_eq!(
            backend.kind_for(Some(&r), family),
            BackendKind::SystemGit,
            "{family:?}"
        );
    }
    // The repository's own choice wins over the global one.
    let mut own = GitBackendConfig::default();
    own.operations
        .set(OperationFamily::Stash, OperationBackend::SystemGit);
    *source.repo.lock().unwrap() = Some(own);
    assert_eq!(
        backend.kind_for(Some(&r), OperationFamily::Stash),
        BackendKind::SystemGit
    );
}

/// Off Windows (no test factory), a `wsl` choice synced from a Windows
/// machine is answered by system git.
#[cfg(not(windows))]
#[test]
fn off_windows_a_wsl_choice_is_answered_by_system_git() {
    let repo = repo();
    let r = repo.repo_ref();
    let source = Arc::new(FixedSource::new(GlobalChoices {
        main: BackendKind::Wsl,
        ..Default::default()
    }));
    let backend = router(&source);
    backend.status(&r).unwrap();
    assert_eq!(
        backend.last(),
        Some((OperationFamily::Status, BackendKind::Wsl))
    );
    assert_eq!(backend.name(), "system");
}

/// A `--backend` flag cannot say `wsl`: a WSL main in the settings reads as
/// `system` in that vocabulary and is not taken for a pin.
#[test]
fn a_wsl_main_is_not_mistaken_for_a_backend_flag() {
    assert_eq!(BackendKind::Wsl.legacy(), DefaultBackend::System);
}
