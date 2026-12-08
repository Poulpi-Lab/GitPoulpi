//! A slow File History read does not hold the repository: a mutation sent while one is running is answered
//! at once instead of waiting for the walk to end (the shared read lock would otherwise make it wait, and
//! every read behind it).

use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_cli_backend::SystemGitBackend;
use gitpoulpi_core::domain::{OperationKind, StageTarget};
use gitpoulpi_daemon::{Daemon, Hold};
use gitpoulpi_ipc::transport::{read_message, write_message};
use gitpoulpi_ipc::{Request, ServerMessage};
use gitpoulpi_testkit::FixtureRepoBuilder;

const SESSION: &str = "slow-history-read-test";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_mutation_is_answered_while_a_file_history_read_is_still_running() {
    let fixture = FixtureRepoBuilder::new()
        .unwrap()
        .commit("initial")
        .unwrap()
        .write_worktree("new.txt", b"hello\n")
        .unwrap()
        .build();
    let repo = fixture.repo_ref();
    let backend: Arc<dyn gitpoulpi_core::GitBackend> = Arc::new(SystemGitBackend::new());
    let handle = Daemon::new(SESSION).spawn(backend).await.unwrap();

    let hold = Hold::arm(OperationKind::FileHistory);
    let stream = gitpoulpi_ipc::Client::connect(&handle.endpoint())
        .await
        .unwrap()
        .into_stream();
    let (mut read_half, mut write_half) = stream.into_split();
    let head = fixture.git(&["rev-parse", "HEAD"]).trim().to_string();
    let request = |id, command, args| Request {
        id,
        session: SESSION.into(),
        repo: Some(repo.id.clone()),
        command,
        args,
    };
    write_message(
        &mut write_half,
        &request(
            1,
            OperationKind::FileHistory,
            serde_json::json!({ "path": "new.txt", "start": head, "skip": 0, "limit": 10 }),
        ),
    )
    .await
    .unwrap();
    tokio::task::block_in_place(|| hold.wait_reached());
    write_message(
        &mut write_half,
        &request(
            2,
            OperationKind::StageFile,
            serde_json::json!({ "target": StageTarget::File("new.txt".into()) }),
        ),
    )
    .await
    .unwrap();

    let answered = tokio::time::timeout(Duration::from_secs(10), async {
        loop {
            let message: ServerMessage = read_message(&mut read_half).await.unwrap().unwrap();
            if let ServerMessage::Response(r) = message {
                if r.request_id == 2 {
                    return r;
                }
            }
        }
    })
    .await;
    hold.release();
    let answer = answered.expect("the stage is answered while the history read is held");
    assert!(answer.result.is_ok(), "stage: {:?}", answer.result);
    handle.shutdown().await.unwrap();
}

// No test reads or writes the real config, data dir or credentials of whoever runs it.
gitpoulpi_testkit::isolate_binary!();
