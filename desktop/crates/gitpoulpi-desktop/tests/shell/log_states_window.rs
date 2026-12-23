//! What the Log says when it has no rows to show, as the terminal UI's Log does: "Loading repository..."
//! until the first load lands, "(no commits yet)" on an empty repository. And the repository states that must not break it: a detached HEAD, a shallow clone.

use crate::commit_ops_common::*;
use crate::gesture_common::drawn;
use gitpoulpi_desktop::panels::log::notice::Notice;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder, TestRepoBuilder};
use gpui_kit::TestAppContext;

fn notice(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Option<Notice> {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).notice())
}

#[gpui_kit::test]
fn the_log_says_it_is_loading_until_the_first_load_lands(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    assert!(
        matches!(notice(cx, &ws), Some(Notice::Loading(_))),
        "before the daemon answers, the Log is loading, not empty"
    );
    wait_until(cx, "the first load", |cx| notice(cx, &ws).is_none());
    assert!(!drawn(cx, window, "log-loading"));
}

#[gpui_kit::test]
fn an_empty_repository_says_it_has_no_commits_yet(cx: &mut TestAppContext) {
    isolate_process_env();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let root = dir.path().join("empty");
    std::fs::create_dir_all(&root).unwrap();
    let ok = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&root)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, &root, prefs.path());
    wait_until(cx, "the empty history", |cx| {
        notice(cx, &ws) == Some(Notice::NoCommits)
    });
    assert!(drawn(cx, window, "log-no-commits"));
    assert!(
        drawn(cx, window, "right-select-a-commit"),
        "the right pane says what to do, not nothing"
    );
    assert!(
        !drawn(cx, window, "log-load-error"),
        "an unborn HEAD is no error"
    );
}

#[gpui_kit::test]
fn a_detached_head_and_a_shallow_clone_show_their_history(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    let dir = gitpoulpi_testkit::process_tempdir().unwrap();
    let shallow = dir.path().join("shallow");
    let url = format!("file://{}", repo.root().display());
    let ok = std::process::Command::new("git")
        .args([
            "clone",
            "-q",
            "--depth",
            "2",
            &url,
            shallow.to_str().unwrap(),
        ])
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let ok = std::process::Command::new("git")
        .args(["checkout", "-q", "--detach", "HEAD~1"])
        .current_dir(&shallow)
        .status()
        .unwrap()
        .success();
    assert!(ok);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, &shallow, prefs.path());
    wait_until(cx, "the shallow history", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) == 2
    });
    assert_eq!(notice(cx, &ws), None);
    assert!(!drawn(cx, window, "log-load-error"));
}

/// A repository whose object ids cannot be read is said to be one, not shown as an empty history.
#[gpui_kit::test]
fn a_sha256_repository_says_it_cannot_be_read(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = TestRepoBuilder::sha256().with_initial().build();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the refusal in the Log", |cx| {
        matches!(notice(cx, &ws), Some(Notice::Error(_)))
    });
    let Some(Notice::Error(text)) = notice(cx, &ws) else {
        unreachable!("just waited for it");
    };
    assert_eq!(
        text,
        "This repository uses SHA-256 object ids, which GitPoulpi cannot read yet. Your files are fine: \
         use git on the command line."
    );
    assert!(drawn(cx, window, "log-load-error"));
    assert!(!drawn(cx, window, "log-no-commits"));
}
