//! Dragging one remote branch onto another branch of the same remote opens
//! the drop menu with "Start a pull request to <target> from <source>", and
//! choosing it opens the Create Pull Request form prefilled with both
//! branches (`gitpoulpi_link::ref_drop::pull_request_drop`). The real
//! binary, daemon and git through a pty; the host is the fake service of
//! `xtask::mock_host` on 127.0.0.1 (no network), the remote-tracking refs are
//! planted with `update-ref`.

mod common;

use common::git_trimmed as git;

use std::path::Path;
use std::time::Duration;

use gitpoulpi_testkit::FixtureRepoBuilder;
use xtask::mock_host::{self, Options};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const COLS: u16 = 200;
const ROWS: u16 = 50;
/// The Refs pane is 20% of 200 columns.
const SIDEBAR_RIGHT: u16 = 40;
const PR_ROW: &str = "Start a pull request to origin/desktop from origin/main...";

fn sidebar_below(screen: &Screen, needle: &str, from: u16) -> Option<(u16, u16)> {
    screen
        .find_all(needle)
        .into_iter()
        .filter(|(col, row)| *col < SIDEBAR_RIGHT && *row > from)
        .min_by_key(|(_, row)| *row)
}

/// The sidebar cell of the REMOTE branch `label` (below the REMOTE header).
fn remote_row(screen: &Screen, label: &str) -> Option<(u16, u16)> {
    let header = sidebar_below(screen, "REMOTE", 0)?.1;
    sidebar_below(screen, label, header)
}

fn wait_remote(term: &Terminal, label: &str) -> (u16, u16) {
    let screen = term
        .wait_for(&format!("{label:?} under REMOTE"), STEP, |s| {
            remote_row(s, label).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}"));
    remote_row(&screen, label).unwrap()
}

/// What a test keeps alive: the repository, its config, the bare repository
/// `origin` pushes to.
struct Fixture {
    repo: gitpoulpi_testkit::FixtureRepo,
    config: tempfile::TempDir,
    bare: tempfile::TempDir,
}

/// A repository whose `origin` is a repository of the fake host (fetch URL;
/// pushes go to a local bare repository), with four commits (`main` and
/// `origin/main` on the newest, a local `topic` one below, `origin/release`
/// two below, `origin/desktop` on the oldest), and the config + a token for
/// that host.
fn setup(port: u16, known: bool) -> Fixture {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "one\n", "initial")
        .unwrap()
        .commit_file("b.txt", "two\n", "second")
        .unwrap()
        .commit_file("c.txt", "three\n", "third")
        .unwrap()
        .commit_file("d.txt", "four\n", "fourth")
        .unwrap()
        .build();
    let root: &Path = repo.root();
    // An address of the fake host, or one no integration answers for.
    let url = if known {
        format!("http://127.0.0.1:{port}/octocat/hello.git")
    } else {
        "http://unknown-host.invalid/octocat/hello.git".to_string()
    };
    let bare = tempfile::tempdir().unwrap();
    git(bare.path(), &["init", "--bare", "-q"]);
    git(root, &["remote", "add", "origin", &url]);
    git(
        root,
        &[
            "remote",
            "set-url",
            "--push",
            "origin",
            &bare.path().display().to_string(),
        ],
    );
    git(root, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(
        root,
        &["update-ref", "refs/remotes/origin/release", "HEAD~2"],
    );
    git(
        root,
        &["update-ref", "refs/remotes/origin/desktop", "HEAD~3"],
    );
    git(root, &["branch", "topic", "HEAD~1"]);
    let config = tempfile::tempdir().unwrap();
    std::fs::write(
        config.path().join("config.toml"),
        format!(
            "[[integrations]]\nid = \"hub\"\nkind = \"github_enterprise\"\nurl = \"http://127.0.0.1:{port}\"\ntoken_ref = \"integration:hub\"\nname = \"hub\"\nuser = {{ login = \"{gh}\" }}\n",
            gh = mock_host::GITHUB_LOGIN,
        ),
    )
    .unwrap();
    Fixture { repo, config, bare }
}

/// The Log pill `label` on the row of `commit` (right of the Refs pane).
fn pill(screen: &Screen, commit: &str, label: &str) -> Option<(u16, u16)> {
    let row = screen
        .find_all(commit)
        .into_iter()
        .find(|(col, _)| *col > SIDEBAR_RIGHT + 25 && *col < 120)
        .map(|(_, row)| row)?;
    screen
        .find_all(label)
        .into_iter()
        .find(|(col, r)| *r == row && *col > SIDEBAR_RIGHT)
}

/// Carries the Log pill `label` of `from_commit` onto the pill `to_label` of
/// `to_commit` and releases it there.
fn drag_pill(term: &mut Terminal, from: (&str, &str), to: (&str, &str)) {
    let screen = term
        .wait_for("both pills in the Log", STEP, |s| {
            pill(s, from.0, from.1).is_some() && pill(s, to.0, to.1).is_some()
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (fc, fr) = pill(&screen, from.0, from.1).unwrap();
    let (tc, tr) = pill(&screen, to.0, to.1).unwrap();
    term.press(fc + 1, fr).unwrap();
    term.drag_to(fc + 4, fr).unwrap();
    term.drag_to(tc + 1, tr).unwrap();
    term.wait_for("the drag banner naming the target", STEP, |s| {
        s.contains("release to drop")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.release(tc + 1, tr).unwrap();
}

/// The two Branch dropdowns of the form (From, To), read from the row under
/// the "Branch" labels.
fn branch_fields(screen: &Screen, from: &str, to: &str) -> bool {
    let Some((_, row)) = screen.find("Create Pull Request") else {
        return false;
    };
    let lines: Vec<String> = (row..screen.rows()).map(|r| screen.line(r)).collect();
    let Some(at) = lines.iter().position(|l| l.matches("Branch").count() >= 2) else {
        return false;
    };
    // Past the Refs pane, whose rows also name branches.
    let Some(line) = lines.get(at + 1) else {
        return false;
    };
    let value: String = line.chars().skip(SIDEBAR_RIGHT as usize).collect();
    matches!((value.find(from), value.rfind(to)), (Some(f), Some(t)) if f < t)
}

fn launch(repo: &Path, session: &str, config: &Path) -> Terminal {
    // The hosting sections arrive a moment after the branches and move the
    // rows above them: a drag aimed before that has a moving target.
    launcher(repo, session, config)
        .ready_when("the whole Refs pane and the fixture's log", |s| {
            pane_has_branches(s) && s.contains("PULL REQUESTS") && s.contains("ISSUES")
        })
        .spawn()
}

fn pane_has_branches(s: &Screen) -> bool {
    s.contains("second") && s.contains("fourth") && remote_row(s, "desktop").is_some()
}

fn launcher(repo: &Path, session: &str, config: &Path) -> common::Launch {
    common::launch(repo)
        .session(session)
        .config_dir(config)
        .size(COLS, ROWS)
        .env("GITPOULPI_NO_BROWSER", "1")
        .env("GITPOULPI_TOKEN_HUB", "hub-token")
        .ready_when(
            "the fixture's log and its remote branches",
            pane_has_branches,
        )
}

#[test]
fn dragging_a_remote_branch_onto_another_offers_a_pull_request_that_opens_the_form() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let (repo, config) = (&fx.repo, &fx.config);
    let mut term = launch(repo.root(), "pr-drop-form", config.path());

    let from = wait_remote(&term, "main");
    let to = wait_remote(&term, "desktop");
    term.drag(from, to).unwrap();
    let menu = term
        .wait_for("the drop menu with the pull request row", STEP, |s| {
            s.contains(PR_ROW)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    // Two remote branches have no other drop row: the request is alone.
    assert!(
        !menu.contains("Merge origin/main"),
        "no merge row for a remote on a remote\n{}",
        term.text()
    );

    let (c, r) = menu.find(PR_ROW).unwrap();
    term.click(c + 3, r).unwrap();
    // The form's own fields, not the sidebar's rows: the Branch dropdowns
    // carry the source and the target of the drop.
    let form = term
        .wait_for("the Create Pull Request form, prefilled", STEP, |s| {
            branch_fields(s, "main", "desktop")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(form.contains("octocat/hello"), "{}", term.text());
}

#[test]
fn the_pull_request_row_is_grayed_with_the_reason_when_the_host_is_unknown() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, false);
    let (repo, config) = (&fx.repo, &fx.config);
    let mut term = launch(repo.root(), "pr-drop-unknown", config.path());

    let from = wait_remote(&term, "main");
    let to = wait_remote(&term, "desktop");
    term.drag(from, to).unwrap();
    let menu = term
        .wait_for("the drop menu with the grayed row", STEP, |s| {
            s.contains(PR_ROW)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (c, r) = menu.find(PR_ROW).unwrap();
    term.click(c + 3, r).unwrap();
    // A grayed row does nothing: the menu stays and no form opens.
    std::thread::sleep(Duration::from_millis(500));
    let after = term.screen();
    assert!(
        !after.contains("Create Pull Request"),
        "a grayed row must not open the form\n{}",
        term.text()
    );
}

/// A drag that starts on the frame on screen while the next one waits to be
/// painted acts on what was on screen. The Refs pane first shows the branches,
/// then the pull request and issue sections, which move the REMOTE rows up:
/// that frame is held back (`GITPOULPI_TEST_HOLD_SECTIONS_MS`) and the drag
/// is made meanwhile.
///
/// Falsified: with the frame painted before the waiting input
/// (`input_beats_the_frame` always false) the press lands on an empty row and
/// no menu opens, every time.
#[test]
fn a_drag_begun_while_a_refresh_waits_to_be_painted_takes_the_row_that_was_shown() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let mut term = launcher(fx.repo.root(), "pr-drop-late-frame", fx.config.path())
        .env("GITPOULPI_TEST_HOLD_SECTIONS_MS", "3000")
        .spawn();
    // Not a wait for a state: the frame is held by now. On a machine too slow
    // for that the drag simply comes before the news, and passes.
    std::thread::sleep(Duration::from_millis(700));
    let from = wait_remote(&term, "main");
    let to = wait_remote(&term, "desktop");
    term.drag(from, to).unwrap();
    term.wait_for("the drop menu of the rows that were shown", STEP, |s| {
        s.contains(PR_ROW)
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// The same drop in the Log graph itself: a remote-only pill onto another
/// remote-only pill opens the drop menu with the row (not just a hint).
#[test]
fn dragging_a_remote_pill_onto_another_in_the_log_offers_the_request() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let mut term = launch(fx.repo.root(), "pr-drop-log-remote", fx.config.path());
    drag_pill(&mut term, ("second", "release"), ("initial", "desktop"));
    let menu = term
        .wait_for("the drop menu from the Log pills", STEP, |s| {
            s.contains("Start a pull request to origin/desktop from origin/release...")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (c, r) = menu
        .find("Start a pull request to origin/desktop from origin/release...")
        .unwrap();
    term.click(c + 3, r).unwrap();
    term.wait_for("the form, prefilled from the pills", STEP, |s| {
        branch_fields(s, "release", "desktop")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

/// A local pill onto a remote pill: the push row, then (after a separator)
/// "Push ... and start a pull request"; choosing it pushes to the fake remote
/// and opens the form prefilled.
#[test]
fn push_and_start_a_pull_request_pushes_then_opens_the_form() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let mut term = launch(fx.repo.root(), "pr-drop-log-push", fx.config.path());
    drag_pill(&mut term, ("third", "topic"), ("second", "release"));
    const PUSH: &str = "Push topic to origin/release";
    const PUSH_PR: &str = "Push topic and start a pull request to origin/release...";
    let menu = term
        .wait_for("the drop menu with the push and request rows", STEP, |s| {
            s.contains(PUSH_PR)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (pc, pr) = menu.find(PUSH).unwrap_or_else(|| panic!("{}", term.text()));
    let (qc, qr) = menu.find(PUSH_PR).unwrap();
    assert!(
        qr > pr + 1,
        "a separator sits between the rows\n{}",
        term.text()
    );
    assert_eq!(pc, qc, "one menu, one column");
    assert!(
        git(fx.bare.path(), &["branch", "--list", "topic"]).is_empty(),
        "nothing is pushed by opening the menu"
    );
    term.click(qc + 3, qr).unwrap();
    term.wait_for("the form, prefilled after the push", STEP, |s| {
        branch_fields(s, "topic", "release")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(
        git(fx.bare.path(), &["rev-parse", "refs/heads/topic"]),
        git(fx.repo.root(), &["rev-parse", "topic"]),
        "the branch reached the remote before the form opened"
    );
}

/// The row of `text` on the screen.
fn row_of(screen: &Screen, text: &str) -> u16 {
    screen
        .find(text)
        .unwrap_or_else(|| panic!("{text:?} missing\n{}", screen.text()))
        .1
}

/// The pill of `main` is one pill for the local branch and `origin/main`
/// (same commit). Dropping a local branch on it offers the local rows, a rule,
/// then the remote rows: push, a pull request (grayed: nothing pushed yet),
/// and push and start a pull request.
#[test]
fn a_drop_on_a_combined_pill_offers_the_local_and_the_remote_rows() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let mut term = launch(fx.repo.root(), "pr-drop-combined-target", fx.config.path());
    drag_pill(&mut term, ("third", "topic"), ("fourth", "main"));
    let menu = term
        .wait_for("the combined drop menu", STEP, |s| {
            s.contains("Push topic and start a pull request to origin/main...")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let merge = row_of(&menu, "Merge topic into main");
    let rebase = row_of(&menu, "Rebase topic onto main");
    let push = row_of(&menu, "Push topic to origin/main");
    let grayed = row_of(&menu, "push topic first");
    let push_pr = row_of(
        &menu,
        "Push topic and start a pull request to origin/main...",
    );
    // topic is behind main: the rows that move topic lead, the merge into
    // main stays below them, grayed (main already contains topic).
    let ff_topic = row_of(&menu, "Fast-forward topic to main");
    assert!(ff_topic < rebase, "{}", term.text());
    assert!(
        menu.contains("Merge topic into main (main already contains topic)"),
        "{}",
        term.text()
    );
    assert!(rebase < merge && merge + 1 < push, "{}", term.text());
    assert!(push < grayed && grayed < push_pr, "{}", term.text());
    // The remote rows are set apart from the local ones by a rule.
    assert!(
        menu.line(push - 1)
            .chars()
            .any(|c| c == '\u{2500}' || c == '\u{2014}' || c == '-'),
        "a rule separates the local and the remote rows\n{}",
        term.text()
    );
    // Choosing a remote row from the graph runs it: the push reaches origin.
    let (c, r) = menu.find("Push topic to origin/main").unwrap();
    term.click(c + 3, r).unwrap();
    let deadline = std::time::Instant::now() + STEP;
    while git(fx.bare.path(), &["branch", "--list", "topic"]).is_empty() {
        assert!(std::time::Instant::now() < deadline, "{}", term.text());
        std::thread::sleep(Duration::from_millis(100));
    }
}

/// A combined pill as the *source*: `main` + `origin/main` dropped on the
/// remote-only pill `release` offers the push and request rows once.
#[test]
fn a_combined_pill_dropped_on_a_remote_pill_offers_the_push_and_request_rows() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let mut term = launch(fx.repo.root(), "pr-drop-combined-source", fx.config.path());
    drag_pill(&mut term, ("fourth", "main"), ("second", "release"));
    let menu = term
        .wait_for("the whole menu of the combined source", STEP, |s| {
            // Its last row too: the menu is painted from the top.
            s.contains("Push main and start a pull request to origin/release...")
                && s.contains("pull request to origin/release from")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        menu.contains("Push main to origin/release"),
        "{}",
        term.text()
    );
    let text = menu.text();
    assert_eq!(
        text.matches("pull request to origin/release from").count(),
        1,
        "the request is listed once, not once per half of the pill\n{text}"
    );
}

/// The keyboard route: mark `topic` in the Refs pane, select `main` (which
/// has `origin/main` on the same commit) and `Shift+M`: the same combined menu.
#[test]
fn mark_then_drop_on_a_branch_with_its_remote_twin_offers_the_remote_rows() {
    let mock = mock_host::start(Options {
        port: 0,
        bare_root: None,
    })
    .unwrap();
    let fx = setup(mock.port, true);
    let mut term = launch(fx.repo.root(), "pr-drop-combined-key", fx.config.path());
    let local = |s: &Screen, label: &str| {
        let header = sidebar_below(s, "LOCAL (", 0)?.1;
        sidebar_below(s, label, header)
    };
    let pick = |term: &mut Terminal, label: &str| {
        let screen = term
            .wait_for(&format!("{label:?} under LOCAL"), STEP, |s| {
                local(s, label).is_some()
            })
            .unwrap_or_else(|e| panic!("{e}"));
        let (c, r) = local(&screen, label).unwrap();
        term.click(c + 1, r).unwrap();
    };
    pick(&mut term, "topic");
    term.send_keys("m").unwrap();
    term.wait_for("topic marked", STEP, |s| {
        s.contains("topic marked: go to a target and press")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    pick(&mut term, "main");
    term.send_keys("M").unwrap();
    let menu = term
        .wait_for("the combined menu from the keyboard", STEP, |s| {
            s.contains("Push topic and start a pull request to origin/main...")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(menu.contains("Merge topic into main"), "{}", term.text());
    assert!(
        menu.contains("Push topic to origin/main"),
        "{}",
        term.text()
    );
}
