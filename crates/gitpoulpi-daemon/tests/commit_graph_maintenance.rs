//! The daemon keeps git's commit-graph file current for the repositories it
//! serves: a request schedules a pass shortly after it (never on its path),
//! the pass writes a missing file once, leaves a fresh one alone, writes it
//! again after new commits, and nothing runs while
//! `git.commit_graph_maintenance` is off (this binary's isolated environment
//! sets it off, as every test binary's does).

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{OperationKind, RepoId};
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::{
    commit_graph_counts_for_tests, set_commit_graph_maintenance_for_tests, Daemon,
};
use gitpoulpi_ipc::{Client, Request};
use gitpoulpi_testkit::TestRepoBuilder;
use serde_json::json;

async fn read(client: &mut Client, session: &str, repo: &RepoId, kind: OperationKind) {
    let resp = client
        .call(&Request {
            id: 1,
            session: session.into(),
            repo: Some(repo.clone()),
            command: kind,
            args: json!({}),
        })
        .await
        .unwrap();
    assert!(resp.result.is_ok(), "{kind:?}: {:?}", resp.result);
}

fn graph(root: &Path) -> Option<Vec<u8>> {
    std::fs::read(root.join(".git/objects/info/commit-graph")).ok()
}

/// Waits until `passes` passes ran in all (the counter is process-wide).
async fn wait_passes(passes: u64) -> (u64, u64) {
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        let counts = commit_graph_counts_for_tests();
        if counts.0 >= passes || Instant::now() > deadline {
            return counts;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn requests_keep_the_commit_graph_current_and_the_setting_turns_it_off() {
    let backends: Vec<(&str, Arc<dyn GitBackend>)> = vec![
        (
            "system",
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        ),
        ("git2", Arc::new(gitpoulpi_git2_backend::Git2Backend::new())),
    ];
    for (name, backend) in backends {
        // Off (the isolated environment's `false`, the real setting path):
        // requests schedule nothing.
        set_commit_graph_maintenance_for_tests(None, Some(Duration::from_millis(30)));
        let repo = TestRepoBuilder::new().commit("c1").commit("c2").build();
        let id = repo.repo_ref().id;
        let session = format!("commit-graph-{name}");
        let daemon = Daemon::new(&session).spawn(backend).await.unwrap();
        let mut client = Client::connect(&daemon.endpoint()).await.unwrap();
        let before = commit_graph_counts_for_tests();
        read(&mut client, &session, &id, OperationKind::Log).await;
        read(&mut client, &session, &id, OperationKind::Status).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert_eq!(commit_graph_counts_for_tests(), before, "{name}: no pass");
        assert_eq!(graph(repo.root()), None, "{name}: nothing written");

        // On: the first request's pass writes the missing file.
        set_commit_graph_maintenance_for_tests(Some(true), Some(Duration::from_millis(30)));
        read(&mut client, &session, &id, OperationKind::Log).await;
        let (passes, writes) = wait_passes(before.0 + 1).await;
        assert_eq!(writes, before.1 + 1, "{name}: written once");
        let first = graph(repo.root()).expect("the file is there");

        // Fresh: a later pass writes nothing.
        read(&mut client, &session, &id, OperationKind::Status).await;
        let (passes, again) = wait_passes(passes + 1).await;
        assert_eq!(again, writes, "{name}: a fresh file is not written again");
        assert_eq!(graph(repo.root()).as_ref(), Some(&first));

        // A commit made outside: the next request's pass writes it again.
        repo.git(&["commit", "-q", "--allow-empty", "-m", "c3"]);
        read(&mut client, &session, &id, OperationKind::Log).await;
        let (_, after) = wait_passes(passes + 1).await;
        assert_eq!(after, writes + 1, "{name}: written after the new commit");
        assert_ne!(graph(repo.root()).as_ref(), Some(&first));

        set_commit_graph_maintenance_for_tests(None, None);
        drop(client);
        daemon.shutdown().await.unwrap();
    }
}

gitpoulpi_testkit::isolate_binary!();
