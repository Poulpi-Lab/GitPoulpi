//! The provisional Log page (`LogOptions::provisional`) is git's own streaming walk, not the exact
//! topological one: no `--topo-order`, which is what makes the exact page wait for the whole history
//! where git has no generation numbers.

use gitpoulpi_cli_backend::{recording_spawns, SystemGitBackend};
use gitpoulpi_core::domain::LogOptions;
use gitpoulpi_core::GitBackend;
use gitpoulpi_testkit::FixtureRepoBuilder;

fn log_args(backend: &SystemGitBackend, opts: &LogOptions) -> String {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("first")
        .unwrap()
        .commit("second")
        .unwrap()
        .build();
    let (graph, calls) = recording_spawns(|| backend.log(&repo.repo_ref(), opts).unwrap());
    assert_eq!(graph.nodes.len(), 2);
    calls
        .iter()
        .map(|c| c.args.clone())
        .find(|a| a.starts_with("log "))
        .expect("a `git log`")
}

#[test]
fn a_provisional_page_does_not_ask_git_for_the_topological_order() {
    let backend = SystemGitBackend::new();
    let exact = LogOptions {
        all_refs: true,
        limit: Some(10),
        ..LogOptions::default()
    };
    let quick = LogOptions {
        provisional: true,
        ..exact.clone()
    };
    assert!(log_args(&backend, &exact).contains("--topo-order"));
    let args = log_args(&backend, &quick);
    assert!(!args.contains("--topo-order"), "{args}");
    assert!(!args.contains("--date-order"), "{args}");
}

#[test]
fn a_later_page_is_always_walked_in_the_exact_order() {
    let backend = SystemGitBackend::new();
    let quick = LogOptions {
        provisional: true,
        skip: 1,
        all_refs: true,
        limit: Some(10),
        ..LogOptions::default()
    };
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("first")
        .unwrap()
        .commit("second")
        .unwrap()
        .build();
    let (_, calls) = recording_spawns(|| backend.log(&repo.repo_ref(), &quick).unwrap());
    let args = calls
        .iter()
        .map(|c| c.args.clone())
        .find(|a| a.starts_with("log "))
        .unwrap();
    assert!(args.contains("--topo-order"), "{args}");
}
