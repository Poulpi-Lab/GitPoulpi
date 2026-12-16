//! Tags deleted on the remote and still here: after the fetch that learns
//! it, a notice over the Log ("2 tags were deleted on origin and are still
//! here"); its Review... button (or the palette) opens the list, every tag
//! ticked; Delete locally deletes the ticked ones as one undo entry and keeps
//! the others; Keep all keeps every one, and nothing asks again.
//!
//! Real binary, real daemon, real `git`; the remote is a local bare
//! repository and its tags are deleted there with plain git.

mod common;

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::Terminal;

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
const NOTICE: &str = "2 tags were deleted on origin and are still here";

/// The sidebar row of a tag only here (`name <up arrow>`).
fn row(name: &str) -> String {
    format!("{name} \u{2B06}")
}

/// `old-a`, `old-b` and `kept` on `origin`, known to the app's first fetch;
/// then `old-a` and `old-b` deleted on the remote and a second fetch.
fn launched(session: &str) -> (FixtureRepo, Terminal, common::ConfigDir) {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit("base commit")
        .unwrap()
        .with_origin()
        .unwrap()
        .tag("old-a")
        .unwrap()
        .tag("old-b")
        .unwrap()
        .tag("kept")
        .unwrap()
        .push("main")
        .unwrap()
        .push("refs/tags/old-a")
        .unwrap()
        .push("refs/tags/old-b")
        .unwrap()
        .push("refs/tags/kept")
        .unwrap()
        .build();
    let config = tempfile::tempdir().expect("temp config dir");
    let mut term = common::launch(repo.root())
        .session(session)
        .config_dir(config.path())
        .size(200, 50)
        .mouse_capture()
        .spawn();
    let config = common::share(&term, config);
    term.wait_for("the fixture loaded", STARTUP, |s| s.contains("base commit"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    fetch(&mut term);
    term.wait_for("the tags on both sides", STEP, |s| {
        s.contains("old-a \u{2194}") && s.contains("old-b \u{2194}")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!term.text().contains(NOTICE), "nothing deleted yet");

    repo.git_in_remote(&["tag", "-d", "old-a", "old-b"]);
    // The status line still says the first fetch's words: wait on the notice.
    common::retry_until(
        &mut term,
        "the notice",
        3,
        Duration::from_secs(15),
        |t| {
            t.send_keys("C-g").unwrap();
            t.send_keys("f").unwrap();
        },
        |s| s.contains(NOTICE),
    );
    (repo, term, config)
}

fn tag_exists(repo: &FixtureRepo, name: &str) -> bool {
    !repo.git(&["tag", "--list", name]).trim().is_empty()
}

#[test]
fn review_by_mouse_deletes_the_ticked_tags_as_one_undo_entry() {
    let (repo, mut term, _config) = launched("pty-tags-deleted-on-remote-mouse");
    let (col, row_y) = term.screen().find("Review...").expect("the Review button");
    term.click(col + 1, row_y).unwrap();
    term.wait_for("the list, every tag ticked", STEP, |s| {
        s.contains("Tags deleted on the remote")
            && s.contains("[x] old-a")
            && s.contains("[x] old-b")
            && !s.contains("[x] kept")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    // Untick old-b with a click on its row, then Delete locally.
    let (col, row_y) = term.screen().find("[x] old-b").unwrap();
    term.click(col + 1, row_y).unwrap();
    term.wait_for("old-b unticked", STEP, |s| s.contains("[ ] old-b"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // The intro names the button too: the button is the lowest match.
    let (col, row_y) = term
        .screen()
        .find_all("Delete locally")
        .into_iter()
        .max_by_key(|(_, r)| *r)
        .unwrap();
    term.click(col + 1, row_y).unwrap();
    term.wait_for("old-a deleted, old-b kept", STEP, |s| {
        !s.contains("Tags deleted on the remote")
            && !s.contains(&row("old-a"))
            && s.contains(&row("old-b"))
            && !s.contains(NOTICE)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!tag_exists(&repo, "old-a"));
    assert!(tag_exists(&repo, "old-b"));

    // One Ctrl+Z brings old-a back.
    for _ in 0..20 {
        term.send_keys("C-z").unwrap();
        std::thread::sleep(Duration::from_millis(500));
        if tag_exists(&repo, "old-a") {
            break;
        }
    }
    assert!(
        tag_exists(&repo, "old-a"),
        "Ctrl+Z never restored it:\n{}",
        term.text()
    );
    // Undo brings the question back for old-a only: old-b was kept.
    term.wait_for("the notice for old-a alone", STEP, |s| {
        s.contains("1 tag was deleted on origin and is still here")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

#[test]
fn the_palette_and_keys_keep_every_tag() {
    let (repo, mut term, _config) = launched("pty-tags-deleted-on-remote-keys");
    term.send_keys("C-p").unwrap();
    term.send_text("review tags deleted").unwrap();
    term.wait_for("the palette entry", STEP, |s| {
        s.contains("Git: Review Tags Deleted on the Remote...")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("Enter").unwrap();
    term.wait_for("the list", STEP, |s| s.contains("[x] old-a"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Space unticks the selected row, A ticks all again, K keeps all.
    term.send_keys("Space").unwrap();
    term.wait_for("old-a unticked", STEP, |s| s.contains("[ ] old-a"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("a").unwrap();
    term.wait_for("all ticked", STEP, |s| {
        s.contains("[x] old-a") && s.contains("[x] old-b")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("k").unwrap();
    term.wait_for("both kept", STEP, |s| {
        s.contains("Kept 2 tags")
            && !s.contains("Tags deleted on the remote")
            && s.contains(&row("old-a"))
            && s.contains(&row("old-b"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(tag_exists(&repo, "old-a") && tag_exists(&repo, "old-b"));

    // Nothing waits any more: the palette command is grayed with its reason.
    term.send_keys("C-p").unwrap();
    term.send_text("review tags deleted").unwrap();
    term.wait_for("the grayed entry", STEP, |s| {
        s.contains("no local tag was deleted on its remote")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

fn fetch(term: &mut Terminal) {
    // Retried: under load the chord's second key can arrive before the git
    // mode is armed, and a second fetch is harmless.
    common::retry_until(
        term,
        "the fetch's result",
        3,
        Duration::from_secs(15),
        |t| {
            t.send_keys("C-g").unwrap();
            t.send_keys("f").unwrap();
        },
        |s| s.contains("fetched every remote"),
    );
}
