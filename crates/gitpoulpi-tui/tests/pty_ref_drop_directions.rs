//! Dropping a branch on another branch (`ref_drop`): which ref of a
//! multi-ref Log row is the target, and which side the menu offers to move,
//! from the ancestry of the pair. End to end through a pty (`xtask::pty`):
//! the real binary, the real daemon, real `git`.
//!
//! Nothing is located by a hard-coded coordinate.

mod common;

use common::git_trimmed as git;

use std::path::Path;
use std::time::{Duration, Instant};

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(20);
const COLS: u16 = 200;
const ROWS: u16 = 50;
/// The Refs pane is 20% of 200 columns.
const SIDEBAR_RIGHT: u16 = 40;

/// `main`: first, second. `test` (checked out, clean) on `first`;
/// `fix_mentions`, `main` and `master` all on `second`, so that Log row
/// shows one pill and a `+2` badge. `side` branches off `first` with a
/// commit of its own (diverged from `master`).
fn fixture() -> gitpoulpi_testkit::FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "first")
        .unwrap()
        .branch("side")
        .unwrap()
        .commit_file("side.txt", "side\n", "side work")
        .unwrap()
        .checkout("main")
        .unwrap()
        .commit_file("b.txt", "two\n", "second")
        .unwrap()
        .build();
    let root = repo.root().to_path_buf();
    git(&root, &["branch", "fix_mentions"]);
    git(&root, &["branch", "master"]);
    git(&root, &["branch", "test", "HEAD~1"]);
    git(&root, &["checkout", "-q", "test"]);
    repo
}

fn launch(repo: &Path, session: &str, config: &Path) -> Terminal {
    common::launch(repo)
        .session(session)
        .config_dir(config)
        .size(COLS, ROWS)
        .ready_when("the fixture's log and its branches", |s| {
            s.contains("second") && s.contains("side work") && s.contains("fix_mentions")
        })
        .spawn()
}

/// The Log row whose message is `commit` (not the sidebar).
fn log_row(screen: &Screen, commit: &str) -> Option<u16> {
    screen
        .find_all(commit)
        .into_iter()
        .find(|(col, _)| *col > SIDEBAR_RIGHT && *col < 140)
        .map(|(_, row)| row)
}

/// The Log pill `label` on the row of `commit`.
fn pill(screen: &Screen, commit: &str, label: &str) -> Option<(u16, u16)> {
    let row = log_row(screen, commit)?;
    screen
        .find_all(label)
        .into_iter()
        .find(|(col, r)| *r == row && *col > SIDEBAR_RIGHT)
}

fn wait_pill(term: &Terminal, commit: &str, label: &str) -> (u16, u16) {
    term.wait_for(&format!("the {label} pill on {commit}"), STEP, |s| {
        pill(s, commit, label).is_some()
    })
    .map(|s| pill(&s, commit, label).unwrap())
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

fn sidebar_below(screen: &Screen, needle: &str, from: u16) -> Option<(u16, u16)> {
    screen
        .find_all(needle)
        .into_iter()
        .filter(|(col, row)| *col < SIDEBAR_RIGHT && *row > from)
        .min_by_key(|(_, row)| *row)
}

/// The sidebar cell of the LOCAL branch `label`.
fn local_row(screen: &Screen, label: &str) -> Option<(u16, u16)> {
    let header = sidebar_below(screen, "LOCAL (", 0)?.1;
    sidebar_below(screen, label, header)
}

fn wait_local(term: &Terminal, label: &str) -> (u16, u16) {
    term.wait_for(&format!("{label:?} under LOCAL"), STEP, |s| {
        local_row(s, label).is_some()
    })
    .map(|s| local_row(&s, label).unwrap())
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

/// Carries `from` to `to` and releases it there, waiting for the drag
/// banner to name `target` first.
fn carry(term: &mut Terminal, from: (u16, u16), to: (u16, u16), target: &str) {
    term.press(from.0, from.1).unwrap();
    term.drag_to(from.0 + 2, from.1).unwrap();
    term.drag_to(to.0, to.1).unwrap();
    term.wait_for("the drag banner naming the target", STEP, |s| {
        s.contains(&format!("{target} - release to drop"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.release(to.0, to.1).unwrap();
}

fn wait_until(what: &str, term: &Terminal, mut ok: impl FnMut() -> bool) {
    let deadline = Instant::now() + STEP;
    while !ok() {
        assert!(Instant::now() < deadline, "{what}\n{}", term.text());
        std::thread::sleep(Duration::from_millis(200));
    }
}

/// `test` is behind the row `fix_mentions +2` (fix_mentions, main, master).
/// The drop asks which ref is meant; master picked, the menu is titled
/// with it and offers "Fast-forward test to master" first and enabled; it
/// moves the checked-out `test`, and one undo puts it back.
#[test]
fn a_drop_on_a_multi_ref_row_picks_the_target_and_fast_forwards_the_dragged_branch() {
    let repo = fixture();
    let root = repo.root().to_path_buf();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(&root, "drop-pick-target", config.path());
    let first = git(&root, &["rev-parse", "test"]);
    let tip = git(&root, &["rev-parse", "master"]);

    let target = wait_pill(&term, "second", "fix_mentions");
    let source = wait_pill(&term, "first", "test");
    carry(&mut term, source, target, "fix_mentions");

    // The first step: every ref of the row, the dropped-on pill first.
    let picker = term
        .wait_for("the target picker", STEP, |s| {
            s.contains("Drop test on which ref?")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let title_row = picker.find("Drop test on which ref?").unwrap().1;
    let rows: Vec<(u16, String)> = (title_row + 1..title_row + 4)
        .map(|r| (r, picker.line(r)))
        .collect();
    for (name, (_, line)) in ["fix_mentions", "main", "master"].iter().zip(&rows) {
        assert!(line.contains(name), "picker row for {name}: {rows:?}");
    }
    let master_row = rows[2].0;
    // `find_all` keeps one hit per row (the sidebar's `master` is first):
    // the picker row carries the pill's icon.
    let (col, _) = picker
        .find_all("master \u{1F4BB}")
        .into_iter()
        .find(|(c, r)| *r == master_row && *c > SIDEBAR_RIGHT)
        .unwrap_or_else(|| panic!("no master row\n{}", term.text()));
    term.click(col + 1, master_row).unwrap();

    // The drop menu for master: the real target in the title, the dragged
    // branch's fast-forward first and offered.
    let menu = term
        .wait_for("the drop menu for master", STEP, |s| {
            s.contains("test \u{25B8} master")
                && s.contains("Fast-forward test to master")
                && s.contains("(master is already ahead)")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        menu.contains("Fast-forward master to test (master is already ahead)"),
        "the other direction stays, grayed with the reason\n{}",
        term.text()
    );
    assert!(
        !menu.contains("Fast-forward fix_mentions"),
        "fix_mentions is not the target\n{}",
        term.text()
    );
    // It is the first row, offered (not grayed), so selected: Enter runs it.
    let title = menu.find("test \u{25B8} master").unwrap().1;
    let first_row = menu.line(title + 1);
    assert!(
        first_row.contains("Fast-forward test to master")
            && !first_row.contains("Fast-forward test to master ("),
        "the dragged branch's fast-forward leads, offered\n{}",
        term.text()
    );
    term.send_keys("Enter").unwrap();
    term.wait_for("the fast-forward reported", STEP, |s| {
        s.contains("fast-forwarded test to master")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    wait_until("test fast-forwarded to master", &term, || {
        git(&root, &["rev-parse", "test"]) == tip
    });
    assert_eq!(git(&root, &["rev-parse", "master"]), tip);
    assert_eq!(git(&root, &["rev-parse", "fix_mentions"]), tip);
    term.wait_for("the Log redrawn with test on the tip", STEP, |s| {
        log_row(s, "second")
            .is_some_and(|row| s.line(row).contains("test") || s.line(row).contains("+3"))
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));

    // One undo entry: Ctrl+Z puts test back.
    let deadline = Instant::now() + STEP;
    while git(&root, &["rev-parse", "test"]) != first {
        assert!(
            Instant::now() < deadline,
            "undo did not restore test\n{}",
            term.text()
        );
        term.send_keys("C-z").unwrap();
        std::thread::sleep(Duration::from_millis(800));
    }
    assert_eq!(git(&root, &["rev-parse", "master"]), tip);
    term.stop().unwrap();
}

/// The target behind the dragged branch (`fix_mentions` dropped on
/// `test`): moving the target leads, the dragged branch's own moves are
/// grayed with their reasons.
#[test]
fn a_drop_on_a_branch_behind_offers_to_move_the_target() {
    let repo = fixture();
    let root = repo.root().to_path_buf();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(&root, "drop-target-behind", config.path());

    let from = wait_local(&term, "fix_mentions");
    let to = wait_local(&term, "test");
    carry(&mut term, from, to, "test");
    // The whole menu: a frame read while the popup is still being written
    // has its first rows and not the last ones (seen under load).
    let menu = term
        .wait_for("the drop menu", STEP, |s| {
            s.contains("Rebase fix_mentions onto test")
                && s.contains("(fix_mentions is already ahead)")
                && s.contains("(fix_mentions already contains test)")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let title = menu.find("fix_mentions \u{25B8} test").unwrap().1;
    assert!(
        menu.line(title + 1)
            .contains("Merge fix_mentions into test"),
        "the merge into the target leads\n{}",
        term.text()
    );
    for row in [
        "Fast-forward test to fix_mentions",
        "Fast-forward fix_mentions to test (fix_mentions is already ahead)",
        "Merge test into fix_mentions",
        "(fix_mentions already contains test)",
    ] {
        assert!(menu.contains(row), "lacks {row:?}\n{}", term.text());
    }
    assert!(
        !menu.contains("Fast-forward test to fix_mentions ("),
        "the target's fast-forward is offered, not grayed\n{}",
        term.text()
    );
    term.stop().unwrap();
}

/// Diverged branches (`side` dropped on `master`): both merges and both
/// rebases are offered, both fast-forwards grayed as diverged.
#[test]
fn a_drop_between_diverged_branches_offers_both_merges() {
    let repo = fixture();
    let root = repo.root().to_path_buf();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(&root, "drop-diverged", config.path());

    let from = wait_local(&term, "side");
    let to = wait_local(&term, "master");
    carry(&mut term, from, to, "master");
    let menu = term
        .wait_for("the drop menu", STEP, |s| {
            s.contains("Rebase side onto master")
                && s.contains("Merge master into side")
                && s.contains("Fast-forward master to side (diverged")
                && s.contains("Fast-forward side to master (diverged")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    for row in [
        "Merge side into master",
        "Merge master into side",
        "Rebase side onto master",
        "Fast-forward master to side (diverged",
        "Fast-forward side to master (diverged",
    ] {
        assert!(menu.contains(row), "lacks {row:?}\n{}", term.text());
    }
    assert!(
        !menu.contains("already contains"),
        "neither side contains the other\n{}",
        term.text()
    );
    term.stop().unwrap();
}
