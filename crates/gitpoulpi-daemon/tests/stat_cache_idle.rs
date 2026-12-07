//! A status that refreshes stale stat data writes the index once; the polls
//! after it leave the index alone and nothing is broadcast, so the refresh
//! cannot feed a refresh loop (a status is a read: it never announces a
//! change, and the daemon watches refs, not the index).

use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request, ServerMessage};
use gitpoulpi_testkit::contract::{restamp_tracked_files, stat_dirty};
use gitpoulpi_testkit::FixtureRepoBuilder;

fn index_state(root: &std::path::Path) -> (Vec<u8>, std::time::SystemTime) {
    let path = root.join(".git/index");
    (
        std::fs::read(&path).unwrap(),
        std::fs::metadata(&path).unwrap().modified().unwrap(),
    )
}

#[tokio::test]
async fn polling_a_restamped_repository_writes_the_index_once_and_broadcasts_nothing() {
    let backends: [(&str, Arc<dyn GitBackend>); 2] = [
        ("git2", Arc::new(gitpoulpi_git2_backend::Git2Backend::new())),
        (
            "system",
            Arc::new(gitpoulpi_cli_backend::SystemGitBackend::new()),
        ),
    ];
    for (name, backend) in backends {
        let mut builder = FixtureRepoBuilder::new().unwrap();
        for i in 0..20 {
            builder = builder
                .commit_file(&format!("f{i}.txt"), &format!("file {i}\n"), "c")
                .unwrap();
        }
        let repo = builder.build();
        let repo_ref = repo.repo_ref();
        let git = |args: &[&str]| repo.git(args);
        restamp_tracked_files(repo.root(), git);
        assert_eq!(stat_dirty(git).len(), 20, "{name}: precondition");

        let session = format!("stat-cache-idle-{name}");
        let daemon = Daemon::new(&session);
        let handle = daemon.spawn(backend).await.unwrap();
        let mut watcher = Client::connect(&handle.endpoint())
            .await
            .unwrap()
            .into_stream();
        let mut poller = Client::connect(&handle.endpoint()).await.unwrap();
        let poll = |id: u64| Request {
            id,
            session: session.clone(),
            repo: Some(repo_ref.id.clone()),
            command: OperationKind::Status,
            args: serde_json::json!({}),
        };

        let first = poller.call(&poll(1)).await.unwrap();
        let first = first.result.expect("status answers");
        assert!(
            stat_dirty(git).is_empty(),
            "{name}: the first poll refreshes"
        );
        let after_first = index_state(repo.root());

        for id in 2..6 {
            let resp = poller.call(&poll(id)).await.unwrap();
            assert_eq!(resp.result.ok().as_ref(), Some(&first), "{name}: poll {id}");
        }
        assert_eq!(
            index_state(repo.root()),
            after_first,
            "{name}: the later polls do not write the index"
        );

        // Nothing announced: a client has no reason to read again.
        let event = tokio::time::timeout(
            Duration::from_millis(500),
            gitpoulpi_ipc::transport::read_message::<_, ServerMessage>(&mut watcher),
        )
        .await;
        if let Ok(Ok(Some(ServerMessage::Event(event)))) = event {
            panic!("{name}: a status poll broadcast {event:?}");
        }
        handle.shutdown().await.unwrap();
    }
}
