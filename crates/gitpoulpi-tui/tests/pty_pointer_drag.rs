//! The pointer shapes of a drag and drop (OSC 22): an item that can only be
//! dragged (a name in the Log's header) shows the open hand (`grab`), an item
//! that is dragged and clicked (a tab, a ref pill) the pointing hand
//! (`pointer`), and every carried item the closed hand (`grabbing`) from the
//! moment the drag starts until it is dropped or canceled: on the ordinary
//! mouse path (a header, a ref) as on the surfaces that own the mouse (the tab
//! bar, the interactive rebase's steps).
//!
//! Real binary through a pty; temp config dirs and fixture repositories.
//! Nothing is located by a hard-coded coordinate.

mod common;

use common::git_trimmed as git;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use gitpoulpi_session::GlobalSession;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STARTUP: Duration = Duration::from_secs(60);
const STEP: Duration = Duration::from_secs(30);
/// The Refs pane is 20% of 200 columns.
const SIDEBAR_RIGHT: u16 = 40;

/// Every `OSC 22` pointer shape the program asked for, in order ("" is the
/// reset).
fn pointer_shapes(term: &Terminal) -> Vec<String> {
    let raw = String::from_utf8_lossy(&term.raw_output()).to_string();
    raw.split("\x1b]22;")
        .skip(1)
        .map(|s| s.split("\x1b\\").next().unwrap_or("").to_string())
        .collect()
}

/// Waits until the last shape requested satisfies `ok`.
fn wait_shape(term: &Terminal, what: &str, ok: impl Fn(&str) -> bool) {
    let deadline = Instant::now() + STEP;
    while !pointer_shapes(term).last().is_some_and(|s| ok(s)) && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert!(
        pointer_shapes(term).last().is_some_and(|s| ok(s)),
        "{what}: {:?}\n{}",
        pointer_shapes(term),
        term.text()
    );
}

fn wait_last(term: &Terminal, what: &str, want: &str) {
    wait_shape(term, what, |s| s == want);
}

/// Column of `title` on the Log's header row (the row of `Message`).
fn header(s: &Screen, title: &str) -> Option<(u16, u16)> {
    let (_, row) = s.find_all("Message").into_iter().next()?;
    s.find_all(title).into_iter().find(|(_, r)| *r == row)
}

/// The sidebar cell of the LOCAL branch `label`.
fn local_row(screen: &Screen, label: &str) -> Option<(u16, u16)> {
    let below = |needle: &str, from: u16| {
        screen
            .find_all(needle)
            .into_iter()
            .filter(|(col, row)| *col < SIDEBAR_RIGHT && *row > from)
            .min_by_key(|(_, row)| *row)
    };
    let header = below("LOCAL (", 0)?.1;
    below(label, header)
}

/// The Log pill `label` on the row of `commit`.
fn pill(screen: &Screen, commit: &str, label: &str) -> Option<(u16, u16)> {
    let (_, row) = screen
        .find_all(commit)
        .into_iter()
        .find(|(col, _)| *col > SIDEBAR_RIGHT)?;
    screen
        .find_all(label)
        .into_iter()
        .find(|(col, r)| *r == row && *col > SIDEBAR_RIGHT)
}

fn wait<T>(term: &Terminal, what: &str, find: impl Fn(&Screen) -> Option<T>) -> T {
    term.wait_for(what, STEP, |s| find(s).is_some())
        .map(|s| find(&s).unwrap())
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()))
}

fn two_commits() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "a\n", "drag base commit")
        .unwrap()
        .commit_file("b.txt", "b\n", "drag tip commit")
        .unwrap()
        .build();
    git(repo.root(), &["branch", "topic-drag"]);
    repo
}

fn launch(repo: &Path, session: &str, config: &Path) -> Terminal {
    common::launch(repo)
        .session(session)
        .config_dir(config)
        .size(200, 50)
        .no_exit_pause()
        .ready_when("the Log", |s| {
            s.contains("drag tip commit") && header(s, "Author").is_some()
        })
        .mouse_capture()
        .spawn()
}

/// A name in the Log's header: the open hand at rest (a click there does
/// nothing), the closed hand once it is carried, and neither after the drop.
#[test]
fn a_header_name_shows_the_open_hand_then_the_closed_hand_while_carried() {
    let repo = two_commits();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "pty-pointer-drag-header", config.path());
    let (x, row) = header(&term.screen(), "Author").unwrap();
    term.move_to(x + 1, row).unwrap();
    wait_last(&term, "over the Author header", "grab");
    term.press(x + 1, row).unwrap();
    term.drag_to(x + 3, row).unwrap();
    term.drag_to(x + 6, row).unwrap();
    wait_last(&term, "carrying the Author header", "grabbing");
    term.release(x + 6, row).unwrap();
    wait_shape(&term, "after the drop", |s| s != "grabbing");
    term.stop().unwrap();
}

/// A ref is dragged and clicked: the pointing hand over its pill, the closed
/// hand while it is carried (from the Refs pane here), gone once `Esc`
/// cancels the drag.
#[test]
fn a_ref_shows_the_pointing_hand_then_the_closed_hand_while_carried() {
    let repo = two_commits();
    let config = tempfile::tempdir().unwrap();
    let mut term = launch(repo.root(), "pty-pointer-drag-ref", config.path());
    // The tip carries `main` and `topic-drag`: one pill, `main +1`.
    let at = wait(&term, "the main pill", |s| {
        pill(s, "drag tip commit", "main")
    });
    term.move_to(at.0 + 1, at.1).unwrap();
    wait_last(&term, "over the main pill", "pointer");
    let from = wait(&term, "the topic-drag row", |s| local_row(s, "topic-drag"));
    term.press(from.0 + 1, from.1).unwrap();
    term.drag_to(from.0 + 3, from.1).unwrap();
    term.drag_to(from.0 + 3, from.1 + 2).unwrap();
    wait_last(&term, "carrying topic-drag", "grabbing");
    term.send_keys("Escape").unwrap();
    wait_shape(&term, "after Esc", |s| s != "grabbing");
    term.release(from.0 + 3, from.1 + 2).unwrap();
    term.stop().unwrap();
}

/// A repository tab is dragged and clicked: the pointing hand at rest, the
/// closed hand while it is carried along the bar, gone after the drop.
#[test]
fn a_tab_shows_the_pointing_hand_then_the_closed_hand_while_carried() {
    const SESSION: &str = "pty-pointer-drag-tab";
    let mut keep = Vec::new();
    let mut repo = |name: &str, subject: &str| -> PathBuf {
        let fx = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("a.txt", "x\n", subject)
            .unwrap()
            .build();
        let root = fx.root().parent().unwrap().join(name);
        std::fs::rename(fx.root(), &root).unwrap();
        keep.push(fx);
        root
    };
    let orbit = repo("orbit", "orbit-only-commit");
    let comet = repo("comet", "comet-only-commit");
    let config = tempfile::tempdir().unwrap();
    let file = config
        .path()
        .join("sessions")
        .join(format!("{SESSION}.toml"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut s = GlobalSession::default();
    s.open(&orbit);
    s.open(&comet);
    s.activate(0);
    s.save(&file).unwrap();
    let mut term = common::launch(&orbit)
        .session(SESSION)
        .config_dir(config.path())
        .size(200, 50)
        .no_exit_pause()
        .mouse_capture()
        .spawn();
    term.wait_for("the window", STARTUP, |s| {
        s.contains("orbit-only-commit") && s.line(1).contains("comet")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let tab = |term: &Terminal, name: &str| {
        term.screen()
            .find_all(name)
            .into_iter()
            .find(|(_, r)| *r == 1)
            .unwrap_or_else(|| panic!("no {name} tab\n{}", term.text()))
    };
    let (ox, row) = tab(&term, "orbit");
    let (cx, _) = tab(&term, "comet");
    term.move_to(ox + 1, row).unwrap();
    wait_last(&term, "over the orbit tab", "pointer");
    term.press(ox + 1, row).unwrap();
    term.drag_to(ox + 4, row).unwrap();
    term.drag_to(cx + 8, row).unwrap();
    wait_last(&term, "carrying the orbit tab", "grabbing");
    term.release(cx + 8, row).unwrap();
    wait_shape(&term, "after the drop", |s| s != "grabbing");
    term.stop().unwrap();
}

/// A step of the interactive rebase is a row (the arrow at rest); while it is
/// carried up or down the plan, the closed hand, and the shape for where the
/// pointer is after the release.
#[test]
fn a_rebase_step_shows_the_closed_hand_while_carried() {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "a\n", "c1 base")
        .unwrap()
        .commit_file("b.txt", "b\n", "c2 second")
        .unwrap()
        .commit_file("c.txt", "c\n", "c3 third")
        .unwrap()
        .build();
    let config = tempfile::tempdir().unwrap();
    let mut term = common::launch(repo.root())
        .session("pty-pointer-drag-rebase")
        .config_dir(config.path())
        .size(200, 50)
        .no_exit_pause()
        .ready_when("the fixture loaded", |s| {
            s.contains("c3 third") && s.contains("c1 base")
        })
        .mouse_capture()
        .spawn();
    let (col, row) = term.wait_for_text("c1 base", STEP).unwrap();
    term.right_click(col + 1, row).expect("right-click");
    let menu = term
        .wait_for("the commit menu", STEP, |s| {
            s.contains("Interactively rebase from here...")
        })
        .unwrap_or_else(|e| panic!("{e}"));
    let (c, r) = menu.find("Interactively rebase from here...").unwrap();
    term.click(c + 1, r).expect("click the entry");
    let view = term
        .wait_for("the rebase view", STEP, |s| s.contains("Start rebase"))
        .unwrap_or_else(|e| panic!("{e}"));
    // Rows newest first: c3, then c2.
    let (c3x, c3y) = view.find("c3 third").unwrap();
    let (_, c2y) = view.find("c2 second").unwrap();
    term.press(c3x + 1, c3y).unwrap();
    term.drag_to(c3x + 2, c2y).unwrap();
    wait_last(&term, "carrying the c3 step", "grabbing");
    term.release(c3x + 2, c2y).unwrap();
    wait_shape(&term, "after the release", |s| s != "grabbing");
    term.stop().unwrap();
}
