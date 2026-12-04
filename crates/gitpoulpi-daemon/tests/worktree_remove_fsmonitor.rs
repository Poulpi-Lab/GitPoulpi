//! Removing a worktree whose checkout runs git's built-in file system
//! monitor (`core.fsmonitor = true`). On Windows an older git's monitor
//! daemon held the folder; git 2.56 lets it go but stays running, watching a
//! folder that is gone. The removal stops it first: the folder is deleted
//! and no monitor daemon of it is left behind. Skipped where git has no
//! built-in monitor.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_core::domain::{OperationKind, WorktreeRemoveOptions};
use gitpoulpi_core::GitBackend;
use gitpoulpi_daemon::Daemon;
use gitpoulpi_ipc::{Client, Request};
use gitpoulpi_testkit::FixtureRepoBuilder;
use serde_json::json;

fn git(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap()
}

/// The process ids of every running `git fsmonitor--daemon`.
fn monitor_daemons() -> BTreeSet<u32> {
    #[cfg(windows)]
    let out = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-CimInstance Win32_Process -Filter \"Name='git.exe'\" | \
             Where-Object { $_.CommandLine -like '*fsmonitor--daemon*' } | \
             ForEach-Object { \"$($_.ProcessId) $($_.CommandLine)\" }",
        ])
        .output()
        .unwrap();
    #[cfg(not(windows))]
    let out = Command::new("ps")
        .args(["-axo", "pid=,command="])
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter(|l| l.contains("fsmonitor--daemon") && l.contains(" run"))
        .filter_map(|l| l.split_whitespace().next()?.parse().ok())
        .collect()
}

#[tokio::test]
async fn a_worktree_with_the_file_system_monitor_on_is_removed_and_its_monitor_stopped() {
    let probe = FixtureRepoBuilder::new().unwrap().build();
    let build = git(probe.root(), &["version", "--build-options"]);
    if !String::from_utf8_lossy(&build.stdout).contains("feature: fsmonitor--daemon") {
        eprintln!("SKIPPED: this git has no built-in file system monitor");
        return;
    }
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
            .worktree("watched", "watched-b")
            .unwrap();
        let repo = builder.build();
        // Turned on after the checkouts, so no monitor starts for the main
        // one; whatever runs already (other programs' ones) is not ours.
        assert!(git(repo.root(), &["config", "core.fsmonitor", "true"])
            .status
            .success());
        let before = monitor_daemons();
        // A status in the worktree starts its monitor daemon.
        assert!(git(&wt, &["status", "--short"]).status.success());
        let watching = (0..50).any(|_| {
            let up = git(&wt, &["fsmonitor--daemon", "status"]).status.success();
            if !up {
                std::thread::sleep(Duration::from_millis(100));
            }
            up
        });
        assert!(watching, "{name}: the monitor daemon of the worktree runs");
        let started: BTreeSet<u32> = monitor_daemons().difference(&before).copied().collect();
        assert!(!started.is_empty(), "{name}: the daemon is listed");

        let session = format!("wt-fsmonitor-{name}");
        let daemon = Daemon::new(&session).spawn(backend).await.unwrap();
        let mut client = Client::connect(&daemon.endpoint()).await.unwrap();
        let removed = client
            .call(&Request {
                id: 1,
                session: session.clone(),
                repo: Some(repo.repo_ref().id.clone()),
                command: OperationKind::WorktreeRemove,
                args: json!({ "path": wt, "opts": WorktreeRemoveOptions::default() }),
            })
            .await
            .unwrap();
        assert!(removed.result.is_ok(), "{name}: {:?}", removed.result);
        assert!(!wt.exists(), "{name}: the folder is gone");

        // The worktree's monitor is stopped, not left watching nothing, and
        // the removal started no other one (`git worktree remove` runs a
        // status in the worktree, which would start it again).
        let deadline = Instant::now() + Duration::from_secs(10);
        let mut left: BTreeSet<u32> = started.clone();
        while Instant::now() < deadline {
            left = monitor_daemons().difference(&before).copied().collect();
            if left.is_empty() {
                break;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
        assert!(
            left.is_empty(),
            "{name}: a monitor daemon still runs after the removal: {left:?} \
             (the worktree's: {started:?})"
        );
        daemon.shutdown().await.unwrap();
        let _ = git(repo.root(), &["fsmonitor--daemon", "stop"]);
    }
}

gitpoulpi_testkit::isolate_binary!();
