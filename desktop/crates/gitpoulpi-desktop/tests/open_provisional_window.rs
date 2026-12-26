//! Opening a very large repository without a commit-graph file: the Log shows the link's provisional first
//! page (a walk by date) while the exact one is walked, asks no later page while it is held, and swaps
//! it for the exact one when that lands, the selected commit staying selected. The daemon's test seam
//! (`GITPOULPI_TEST_HOLD_EXACT_LOG`) holds the exact walk until a file exists, so the provisional page
//! stays for as long as the test wants. Process-wide environment: this test has a binary of its own.
//!
//! Fixture: `main` holds 5,560 commits (`commit-00001` .. `commit-05560`, dates rising) and `side` holds 40
//! commits forked from `commit-05520` with dates far older than any on `main`. With 5,000 commits asked
//! for (the default), the walk by date gives `commit-05560` .. `commit-00561` and no side commit; the
//! exact order gives `commit-05560` .. `commit-05521`, the side branch, then `commit-05520` onward.

mod commit_ops_common;
mod gesture_common;

use commit_ops_common::*;
use gesture_common::settle;
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::TestAppContext;
use std::io::Write as _;
use std::process::{Command, Stdio};

fn git(dir: &std::path::Path, args: &[&str]) {
    let mut cmd = Command::new("git");
    cmd.args(args).current_dir(dir);
    assert!(cmd.status().unwrap().success(), "git {args:?}");
}

fn repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    let mut stream = String::new();
    let mut commit = |branch: &str, mark: usize, from: Option<usize>, msg: &str, when: usize| {
        stream.push_str(&format!(
            "commit refs/heads/{branch}\nmark :{mark}\ncommitter T <t@example.com> {when} +0000\ndata {}\n{msg}\n",
            msg.len()
        ));
        if let Some(from) = from {
            stream.push_str(&format!("from :{from}\n"));
        }
        stream.push_str(&format!(
            "M 100644 inline f.txt\ndata {}\n{msg}\n\n",
            msg.len()
        ));
    };
    for n in 1..=5560 {
        commit(
            "main",
            n,
            (n > 1).then(|| n - 1),
            &format!("commit-{n:05}"),
            1_600_000_000 + n * 60,
        );
    }
    for i in 1..=40 {
        commit(
            "side",
            1000 + i,
            Some(if i == 1 { 5520 } else { 1000 + i - 1 }),
            &format!("side-{i:02}"),
            1_000_000_000 + i,
        );
    }
    let mut child = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(dir.path())
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(stream.as_bytes())
        .unwrap();
    assert!(child.wait().unwrap().success());
    git(dir.path(), &["reset", "-q", "--hard", "main"]);
    dir
}

fn oid_of(dir: &std::path::Path, summary: &str) -> gitpoulpi_core::domain::Oid {
    let out = Command::new("git")
        .args(["log", "--all", "--format=%H", "--grep"])
        .arg(format!("^{summary}$"))
        .current_dir(dir)
        .output()
        .unwrap();
    let hex = String::from_utf8_lossy(&out.stdout).trim().to_string();
    gitpoulpi_core::domain::Oid::from_hex(&hex).unwrap()
}

#[gpui_kit::test]
fn the_provisional_page_is_held_without_paging_and_swapped_for_the_exact_one(
    cx: &mut TestAppContext,
) {
    isolate_process_env();
    let repo = repo();
    let hold = tempfile::tempdir().unwrap();
    let release = hold.path().join("release");
    std::env::set_var("GITPOULPI_TEST_HOLD_EXACT_LOG", &release);
    std::env::set_var("GITPOULPI_LOG_PROVISIONAL_AFTER_MS", "50");
    std::env::set_var("GITPOULPI_GIT_COMMIT_GRAPH_MAINTENANCE", "false");
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.path(), prefs.path());

    // The provisional page is on screen: 5000 rows, flagged, the exact walk still held.
    wait_until(cx, "the provisional page", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 5000
    });
    let (provisional, loaded) = ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        (log.is_provisional(), log.loaded_commits())
    });
    assert!(provisional, "the first page is the provisional one");
    assert_eq!(loaded, 5000);
    let side = oid_of(repo.path(), "side-01");
    assert!(
        !ws.read_with(cx, |ws, cx| ws.log.read(cx).holds_commit(side)),
        "a walk by date reaches no side commit in 5000 rows"
    );

    // Select a row both pages disagree about, then ask for a later page: none is read.
    let kept = oid_of(repo.path(), "commit-05470");
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(90, cx)));
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(kept)
    );
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.request_page(cx)));
    for _ in 0..10 {
        settle(cx, window);
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).loaded_commits()),
        5000,
        "a page was appended to the provisional one"
    );

    // The exact walk is let go: the exact page replaces it, the selected commit still selected.
    std::fs::write(&release, b"").unwrap();
    wait_until(cx, "the exact page", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.log.read(cx).is_provisional() && ws.log.read(cx).holds_commit(side)
        })
    });
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(kept),
        "the selection follows its commit"
    );
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()),
        130,
        "commit-05470 is on row 130 of the exact order"
    );

    // Paging works again once the exact page is in.
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.request_page(cx)));
    wait_until(cx, "the next page", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).loaded_commits()) > 5000
    });
}
