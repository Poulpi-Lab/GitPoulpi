//! Windows: removing a worktree that another tab has open. Each tab has its own
//! session daemon in the same process; the worktree's tab reads its folder, and
//! Windows refuses to delete a folder while something holds it. The removal waits
//! out a short hold (the tab's refresh) and refuses a lasting one up front, typed,
//! with nothing saved or deleted.
#![cfg(windows)]

use std::os::windows::fs::OpenOptionsExt;
use std::path::Path;
use std::sync::Arc;

use gitpoulpi_core::domain::{OperationKind, RepoRef, WorktreeRemoveOptions};
use gitpoulpi_core::{GitBackend, TypedError};
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request, Response};
use gitpoulpi_testkit::FixtureRepoBuilder;
use serde_json::json;

async fn call(
    client: &mut Client,
    session: &str,
    repo: &RepoRef,
    command: OperationKind,
    args: serde_json::Value,
) -> Response {
    client
        .call(&Request {
            id: 1,
            session: session.into(),
            repo: Some(repo.id.clone()),
            command,
            args,
        })
        .await
        .unwrap()
}

/// What a program whose current folder it is holds: reads and writes shared,
/// deletion not.
fn hold(dir: &Path) -> std::fs::File {
    std::fs::OpenOptions::new()
        .read(true)
        .share_mode(1 | 2)
        .custom_flags(0x0200_0000) // FILE_FLAG_BACKUP_SEMANTICS
        .open(dir)
        .unwrap()
}

#[tokio::test]
async fn a_worktree_open_in_another_tab_is_removed_or_refused_whole() {
    let backends: Vec<(&str, Arc<dyn GitBackend>)> = vec![
        (
            "system",
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        ),
        ("git2", Arc::new(gitpoulpi_git2_backend::Git2Backend::new())),
    ];
    for (name, backend) in backends {
        let (builder, wt) = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("a.txt", "a\n", "add a")
            .unwrap()
            .worktree("busy", "busy-b")
            .unwrap();
        let repo = builder.build();
        let wt_ref = RepoRef::from_root(&wt);
        let main = Daemon::new("wt-open-main")
            .spawn(backend.clone())
            .await
            .unwrap();
        let tab = Daemon::new("wt-open-busy").spawn(backend).await.unwrap();
        let mut c_main = Client::connect(&main.endpoint()).await.unwrap();
        let mut c_tab = Client::connect(&tab.endpoint()).await.unwrap();
        for kind in [
            OperationKind::Status,
            OperationKind::Log,
            OperationKind::Refs,
        ] {
            let read = call(&mut c_tab, "wt-open-busy", &wt_ref, kind, json!({})).await;
            assert!(read.result.is_ok(), "{name} {kind:?}: {:?}", read.result);
        }
        std::fs::write(wt.join("a.txt"), "edited\n").unwrap();
        let remove = json!({
            "path": wt,
            "opts": WorktreeRemoveOptions { stash: Some("save".into()), ..Default::default() },
        });

        // Held for good: refused, typed, the change neither stashed nor deleted.
        let held = hold(&wt);
        let refused = call(
            &mut c_main,
            "wt-open-main",
            &repo.repo_ref(),
            OperationKind::WorktreeRemove,
            remove.clone(),
        )
        .await;
        drop(held);
        let kind = refused.result.as_ref().err().and_then(|e| e.kind.clone());
        assert!(
            matches!(kind, Some(TypedError::WorktreeInUse { .. })),
            "{name}: {:?}",
            refused.result
        );
        assert_eq!(
            std::fs::read_to_string(wt.join("a.txt")).unwrap(),
            "edited\n",
            "{name}"
        );

        // Held for a moment, as by the tab's own refresh: waited out.
        let held = hold(&wt);
        let release = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(300));
            drop(held);
        });
        let removed = call(
            &mut c_main,
            "wt-open-main",
            &repo.repo_ref(),
            OperationKind::WorktreeRemove,
            remove,
        )
        .await;
        release.join().unwrap();
        assert!(removed.result.is_ok(), "{name}: {:?}", removed.result);
        assert!(!wt.exists(), "{name}: the folder is gone");

        drop(c_tab);
        tab.shutdown().await.unwrap();
        main.shutdown().await.unwrap();
    }
}

gitpoulpi_testkit::isolate_binary!();
