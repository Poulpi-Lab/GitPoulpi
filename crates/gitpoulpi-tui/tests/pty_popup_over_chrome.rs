//! A popup drawn over the chrome (the tab bar, the status line, the toolbar)
//! owns every mouse event inside its rectangle: the chrome strip underneath
//! never sees the press, the hover or the wheel. The terminal is short so that
//! a context menu with no room below or above is clamped to the top of the
//! window, its first entry on the tab bar's row.
//!
//! Every wait names the state it waits for; nothing is located by a hard-coded
//! coordinate.

mod common;

use std::path::PathBuf;
use std::time::Duration;

use gitpoulpi_session::GlobalSession;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const TABS: [&str; 3] = [
    "orbit-repository-one",
    "comet-repository-two",
    "nova-repository-three",
];

struct Rig {
    term: Terminal,
    repo: PathBuf,
    _keep: Vec<FixtureRepo>,
    _config: tempfile::TempDir,
}

/// Three repository tabs; the first has `main` (one commit only on `main`) and
/// `other` (one commit not on `main`), `main` checked out.
fn rig(session: &str, rows: u16) -> Rig {
    rig_sized(session, 150, rows)
}

fn rig_sized(session: &str, cols: u16, rows: u16) -> Rig {
    let mut keep = Vec::new();
    let mut roots = Vec::new();
    for (name, subject) in TABS.iter().zip(["sub-one", "sub-two", "sub-three"]) {
        let fx = FixtureRepoBuilder::new()
            .unwrap()
            .commit_file("f.txt", "x\n", subject)
            .unwrap()
            .build();
        let root = fx.root().parent().unwrap().join(name);
        std::fs::rename(fx.root(), &root).unwrap();
        keep.push(fx);
        roots.push(root);
    }
    let repo = roots[0].clone();
    common::git_ok(&repo, &["checkout", "-q", "-b", "other"]);
    std::fs::write(repo.join("other.txt"), "o\n").unwrap();
    common::git_ok(&repo, &["add", "other.txt"]);
    common::git_ok(&repo, &["commit", "-q", "-m", "on-other"]);
    common::git_ok(&repo, &["checkout", "-q", "main"]);
    common::git_ok(
        &repo,
        &["commit", "-q", "--allow-empty", "-m", "on-main-only"],
    );
    let config = tempfile::tempdir().unwrap();
    let file = config
        .path()
        .join("sessions")
        .join(format!("{session}.toml"));
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    let mut s = GlobalSession::default();
    for r in &roots {
        s.open(r);
    }
    s.activate(0);
    s.save(&file).unwrap();
    let term = common::launch(&repo)
        .session(session)
        .config_dir(config.path())
        .size(cols, rows)
        .no_exit_pause()
        .ready("on-other")
        .mouse_capture()
        .spawn();
    Rig {
        term,
        repo,
        _keep: keep,
        _config: config,
    }
}

/// Opens the commit menu of `on-other` (cherry-pickable onto `main`), by a
/// right-click on the commit's graph node: the menu hangs from there, over the
/// second tab.
fn open_commit_menu(term: &mut Terminal) -> Screen {
    open_commit_menu_at(term, None)
}

/// [`open_commit_menu`], from the column `col` of the commit's row when given.
fn open_commit_menu_at(term: &mut Terminal, col: Option<u16>) -> Screen {
    common::retry_until(
        term,
        "the commit menu",
        8,
        Duration::from_secs(4),
        |t| {
            let s = t.screen();
            if let Some((c, r)) = s.find("on-other") {
                let node = s
                    .line(r)
                    .chars()
                    .position(|ch| ch == '\u{25CF}')
                    .map_or(c, |p| p as u16);
                t.right_click(col.unwrap_or(node), r).unwrap();
            }
        },
        |s| s.contains("Cherry-pick onto main"),
    )
}

fn at(s: &Screen, needle: &str) -> (u16, u16) {
    s.find(needle)
        .unwrap_or_else(|| panic!("{needle:?} on the screen:\n{}", s.text()))
}

/// A click on a menu entry drawn over the tab bar runs the entry; the tab
/// underneath stays unfocused.
#[test]
fn a_menu_entry_over_the_tab_bar_takes_the_click() {
    let mut rig = rig("pty-popup-chrome-click", 14);
    let s = open_commit_menu(&mut rig.term);
    let (c, r) = at(&s, "Cherry-pick onto main");
    assert_eq!(
        r,
        // The tab bar's row, found by its Home tab: the window title above it
        // holds the repository's path, which ends in the first tab's name
        // (and, on Windows, is long enough to show it).
        at(&s, "Radar").1,
        "the entry sits on the tab bar's row:\n{}",
        s.text()
    );
    // The third tab is drawn under the menu: its name is gone from the bar.
    assert!(
        !s.contains(TABS[2]),
        "the menu covers the third tab:\n{}",
        s.text()
    );
    // A cell of the entry's own text, where the third tab's name was.
    rig.term.click(c + 10, r).unwrap();
    rig.term
        .wait_for("the menu closed", STEP, |s| {
            !s.contains("Cherry-pick onto main")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", rig.term.text()));
    // The cherry-pick runs in the daemon: wait for it to land on `main`.
    let repo = rig.repo.clone();
    let landed = (0..300).any(|_| {
        std::thread::sleep(Duration::from_millis(100));
        common::git_trimmed(&repo, &["log", "-1", "--format=%s", "main"]) == "on-other"
    });
    assert!(landed, "the entry ran: on-other cherry-picked onto main");
    let s = rig.term.screen();
    assert!(
        s.contains(TABS[0]) && s.contains(TABS[1]) && s.contains("on-main-only"),
        "still the first tab:\n{}",
        s.text()
    );
    rig.term.stop().unwrap();
}

/// A press on the status line's Activity button, under a menu entry, is the
/// menu's: the narrow window pushes the menu over the button.
#[test]
fn a_menu_entry_over_the_status_line_takes_the_click() {
    let mut rig = rig_sized("pty-popup-chrome-status", 90, 14);
    let before = rig.term.screen();
    let (act_col, status_row) = at(&before, "Activity");
    let s = open_commit_menu_at(&mut rig.term, Some(50));
    let entry = at(&s, "Create annotated tag here...");
    assert_eq!(
        entry.1,
        status_row,
        "the entry sits on the status line:\n{}",
        s.text()
    );
    assert!(
        entry.0 < act_col + 1 && act_col + 1 < entry.0 + 30,
        "the Activity button is under the entry ({act_col} vs {}):\n{}",
        entry.0,
        s.text()
    );
    rig.term.click(act_col + 1, status_row).unwrap();
    rig.term
        .wait_for("the annotated tag dialog", STEP, |s| {
            !s.contains("Cherry-pick onto main") && s.contains("nnotated")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", rig.term.text()));
    rig.term.stop().unwrap();
}

/// Hovering a menu entry over the tab bar lights the entry and no tab: the
/// second tab is half covered, its visible half must go back to idle when the
/// pointer moves from it onto the menu.
#[test]
fn hovering_a_menu_entry_over_the_tab_bar_lights_no_tab() {
    let mut rig = rig("pty-popup-chrome-hover", 14);
    let s = open_commit_menu(&mut rig.term);
    let (c, r) = at(&s, "Cherry-pick onto main");
    let (tab_col, _) = at(&s, "comet-rep");
    let idle = s.cell(tab_col + 2, r).unwrap().bg;
    // Over the tab itself: it lights.
    rig.term.move_to(tab_col + 2, r).unwrap();
    let (lit_col, lit_row) = (tab_col + 2, r);
    rig.term
        .wait_for("the visible tab lit", STEP, |s| {
            s.cell(lit_col, lit_row).unwrap().bg != idle
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", rig.term.text()));
    // Over the menu entry, still inside the tab's band: no tab lit.
    rig.term.move_to(c - 2, r).unwrap();
    rig.term
        .wait_for("the tab idle again", STEP, |s| {
            s.cell(lit_col, lit_row).unwrap().bg == idle
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", rig.term.text()));
    rig.term.stop().unwrap();
}

/// A submenu of the menu (drawn beside it, the menu staying) is a popup like
/// the menu: its entry drawn over the status line's Activity button takes the
/// click. The commit carries `other`, so the menu ends on an `other ›`
/// submenu: `End` brings it down to the status line and `Right` opens it
/// there. The menu hangs from a column that puts the submenu, on the menu's
/// right, over the button; its last row on screen, on the status line, is
/// `Create worktree from other...`.
#[test]
fn a_submenu_entry_over_the_status_line_takes_the_click() {
    let mut rig = rig_sized("pty-popup-chrome-sub", 160, 9);
    let before = rig.term.screen();
    let (act_col, status_row) = at(&before, "Activity");
    open_commit_menu_at(&mut rig.term, Some(act_col.saturating_sub(90)));
    rig.term.send_keys("End").unwrap();
    rig.term.send_keys("Right").unwrap();
    let entry = "Create worktree from other...";
    let s = rig
        .term
        .wait_for("the other submenu", STEP, |s| {
            s.contains("Check out other") && s.contains(entry)
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", rig.term.text()));
    let (ec, er) = at(&s, entry);
    assert_eq!(
        er,
        status_row,
        "the entry sits on the status line:\n{}",
        s.text()
    );
    assert!(
        ec <= act_col && act_col + 1 < ec + 56,
        "the Activity button is under the entry ({act_col} vs {ec}):\n{}",
        s.text()
    );
    rig.term.click(act_col + 1, status_row).unwrap();
    rig.term
        .wait_for("the menu closed by its entry", STEP, |s| {
            !s.contains("Check out other")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", rig.term.text()));
    let s = rig
        .term
        .wait_for_stable(Duration::from_millis(500), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        !s.contains("Activity Log"),
        "the press reached the Activity button under the entry:\n{}",
        s.text()
    );
    rig.term.stop().unwrap();
}
