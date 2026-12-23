//! A SHA-256 repository through the daemon: every request on it gets the one typed refusal, whichever
//! backend is behind, before the journal, the caches or the search index look at it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_core::{GitBackend, TypedError};
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request};
use gitpoulpi_testkit::TestRepoBuilder;
use serde_json::json;

fn all_files(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut out = BTreeMap::new();
    let mut dirs = vec![root.to_path_buf()];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
            } else {
                let bytes = std::fs::read(&path).unwrap();
                out.insert(path, bytes);
            }
        }
    }
    out
}

#[tokio::test]
async fn every_request_on_a_sha256_repository_gets_the_same_typed_refusal() {
    let backends: [(&str, Arc<dyn GitBackend>); 2] = [
        (
            "sha256-system",
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        ),
        (
            "sha256-git2",
            Arc::new(gitpoulpi_git2_backend::Git2Backend::new()),
        ),
    ];
    for (session, backend) in backends {
        let repo = TestRepoBuilder::sha256()
            .with_initial()
            .write_worktree("staged.txt", b"staged\n")
            .stage("staged.txt")
            .build();
        let before = all_files(repo.root());
        let daemon = Daemon::new(session).spawn(backend).await.unwrap();
        let mut client = Client::connect(&daemon.endpoint()).await.unwrap();

        let id = Some(repo.repo_ref().id);
        let search = json!({ "query": "initial" });
        let requests = [
            (OperationKind::Log, id.clone(), json!({})),
            (OperationKind::Refs, id.clone(), json!({})),
            (OperationKind::Status, id.clone(), json!({})),
            (OperationKind::Search, id.clone(), search),
            (OperationKind::JournalState, id.clone(), json!({})),
            (OperationKind::Commit, id.clone(), json!({ "message": "x" })),
            (OperationKind::Undo, id.clone(), json!({})),
            (OperationKind::Fetch, id.clone(), json!({ "remote": "o" })),
            (OperationKind::Pull, id, json!({})),
            (
                OperationKind::Discover,
                None,
                json!({ "path": repo.root() }),
            ),
            (OperationKind::Init, None, json!({ "path": repo.root() })),
        ];
        for (command, target, args) in requests {
            let answer = client
                .call(&Request {
                    id: 1,
                    session: session.into(),
                    repo: target,
                    command,
                    args,
                })
                .await
                .unwrap();
            let error = answer
                .result
                .expect_err(&format!("{session} {command:?} was answered"));
            assert_eq!(
                error.kind,
                Some(TypedError::UnsupportedObjectFormat {
                    format: "sha256".into()
                }),
                "{session} {command:?}: {}",
                error.message
            );
            assert!(error.message.contains("SHA-256"), "{}", error.message);
        }
        assert_eq!(all_files(repo.root()), before, "{session}");
        daemon.shutdown().await.unwrap();
    }
}

// No test reads or writes the real config, data dir or credentials of whoever runs it.
gitpoulpi_testkit::isolate_binary!();
