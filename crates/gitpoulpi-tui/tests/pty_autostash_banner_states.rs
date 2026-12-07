//! The pending auto-stash banner follows what is true now, not only what the
//! record said when the pop failed. The scenario: a local bare origin; on
//! `feature` with an edit that conflicts with `origin/main`; double-clicking
//! `origin/main` checks `main` out and fast-forwards it, and the auto-stash
//! goes back with a conflict. If the person then discards or unstages the
//! put-back changes, the stash is the only copy left: the banner must say so
//! and must not offer a button that drops it as if the work were kept.
//! *Keep as stash* takes the partial apply out (backed up) and keeps the
//! stash entry; a narrow strip folds its buttons into a `⋯`.

mod common;

use common::{git_ok, git_try};

use std::time::Duration;

use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use xtask::pty::{Screen, Terminal};

const STEP: Duration = Duration::from_secs(30);
const SIDEBAR_RIGHT: u16 = 40;

/// `main` (tracking `origin/main`, a bare repository next to it) is one
/// commit behind; that commit edits line 1 of `a.txt`. HEAD is `feature`,
/// whose working tree edits line 1 too.
fn fixture() -> FixtureRepo {
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .commit_file("a.txt", "1\n2\n3\n4\n5\n", "base commit")
        .unwrap()
        .commit_file("a.txt", "1 upstream\n2\n3\n4\n5\n", "upstream edit")
        .unwrap()
        .with_origin()
        .unwrap()
        .build();
    repo.git(&["push", "-q", "-u", "origin", "main"]);
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    repo.git(&["checkout", "-q", "-b", "feature"]);
    std::fs::write(repo.root().join("a.txt"), "1 local\n2\n3\n4\n5\n").unwrap();
    repo
}

/// The `main` leaf under the REMOTE header (the LOCAL one is above it).
fn remote_main(screen: &Screen) -> Option<(u16, u16)> {
    let header = screen
        .find_all("REMOTE (")
        .into_iter()
        .find(|(col, _)| *col < SIDEBAR_RIGHT)?
        .1;
    screen
        .find_all("main")
        .into_iter()
        .filter(|(col, row)| *col < SIDEBAR_RIGHT && *row > header)
        .min_by_key(|(_, row)| *row)
}

fn launch(
    repo: &FixtureRepo,
    session: &str,
    width: u16,
    extra: &str,
) -> (Terminal, common::ConfigDir) {
    common::launch(repo.root())
        .session(session)
        .config(format!("[general]\nauto_stash = \"always\"\n{extra}"))
        .size(width, 50)
        .no_exit_pause()
        .ready_when("the fixture's log and its REMOTE tree", |s| {
            s.contains("upstream edit") && s.contains("base commit") && remote_main(s).is_some()
        })
        .start()
}

/// Double-clicks `origin/main` until the conflicted banner shows (a double
/// click the TUI read as two single ones only selects the row; repeating
/// once `main` is checked out is refused, never a second effect), then
/// dismisses whatever dialog the failed pop opened.
fn checkout_main_with_conflicted_pop(repo: &FixtureRepo, term: &mut Terminal) {
    term.act_until(
        "the conflicted banner",
        Duration::from_secs(5),
        STEP,
        |t| {
            let screen = t.wait_for("origin/main in the REMOTE section", STEP, |s| {
                remote_main(s).is_some()
            })?;
            let (col, row) = remote_main(&screen).unwrap();
            t.double_click(col + 1, row)
        },
        |s| s.contains("Auto-stash pending") && s.contains("conflict"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        git_try(repo.root(), &["rev-parse", "--abbrev-ref", "HEAD"])
            .unwrap_or_default()
            .trim(),
        "main"
    );
    assert_eq!(
        git_try(repo.root(), &["rev-parse", "main"]),
        git_try(repo.root(), &["rev-parse", "origin/main"]),
        "fast-forwarded"
    );
    // A failure dialog, if the answer opened one, is modal: close it.
    std::thread::sleep(Duration::from_millis(300));
    if term.screen().contains("failed") && !term.screen().contains("Resolve conflicts") {
        term.send_keys("Escape").unwrap();
    }
    term.wait_for_settled_text("Resolve conflicts", Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
}

fn stash_count(repo: &FixtureRepo) -> usize {
    git_try(repo.root(), &["stash", "list"]).map_or(0, |l| l.lines().count())
}

/// The reported stuck state: after the conflicted pop the person throws the
/// put-back changes away (unstage everything, discard). The banner used to
/// keep saying "conflicted" with "Keep result" as the only way out, which
/// dropped the stash - by then the only copy of the work. Now it says the
/// changes are only in the stash, offers to apply it again or keep it as a
/// stash, and Keep as stash clears the banner with the stash still listed.
#[test]
fn after_discarding_the_partial_apply_the_banner_says_the_stash_is_the_only_copy() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-autostash-states-discard", 360, "");
    checkout_main_with_conflicted_pop(&repo, &mut term);
    assert_eq!(stash_count(&repo), 1);

    git_ok(repo.root(), &["reset", "-q"]);
    git_ok(repo.root(), &["checkout", "--", "a.txt"]);
    term.send_keys("r").unwrap();
    let screen = term
        .wait_for("the banner follows the discard", STEP, |s| {
            s.contains("are no longer in the working") && s.contains("Keep as stash")
        })
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(!screen.contains("Keep changes"), "{}", screen.text());
    assert!(screen.contains("Apply stash again"), "{}", screen.text());

    let (col, row) = term
        .wait_for_settled_text("Keep as stash", Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}"));
    term.click(col + 1, row).unwrap();
    term.wait_for("the banner gone", STEP, |s| {
        !s.contains("Auto-stash pending")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(stash_count(&repo), 1, "the stash stays in the list");
    assert!(
        git_try(repo.root(), &["status", "--porcelain"]).is_some_and(|s| s.trim().is_empty()),
        "nothing touched"
    );
}

/// Keep as stash with the conflicted partial apply still in the tree, from
/// the palette: it asks first (nothing changes before the answer), then the
/// tree is clean, the conflict gone, a backup ref kept, the stash listed.
#[test]
fn keep_as_stash_from_the_palette_asks_then_takes_the_partial_apply_out() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-autostash-states-keep", 360, "");
    checkout_main_with_conflicted_pop(&repo, &mut term);

    term.send_keys("C-p").unwrap();
    term.send_text("Keep pending").unwrap();
    term.wait_for("the palette entry", STEP, |s| {
        s.contains("Banner: Keep Pending Auto-Stash as a Stash")
    })
    .unwrap_or_else(|e| panic!("{e}"));
    term.send_keys("Enter").unwrap();
    term.wait_for("the confirmation", STEP, |s| s.contains("Keep as stash?"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        git_try(repo.root(), &["diff", "--name-only", "--diff-filter=U"])
            .is_some_and(|l| l.contains("a.txt")),
        "nothing changed before the answer"
    );
    term.send_keys("y").unwrap();
    term.wait_for("the banner gone", STEP, |s| {
        !s.contains("Auto-stash pending")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert!(
        git_try(repo.root(), &["status", "--porcelain"]).is_some_and(|s| s.trim().is_empty()),
        "the partial apply is out"
    );
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "1 upstream\n2\n3\n4\n5\n"
    );
    assert_eq!(stash_count(&repo), 1);
    assert!(
        git_try(repo.root(), &["for-each-ref", "refs/gitpoulpi-backup/"])
            .is_some_and(|l| l.contains("autostash-keep")),
        "a backup of the discarded files is kept"
    );
}

/// A narrow window loses no button: what does not fit is behind a `⋯`,
/// and its menu runs the same command (here Undo and re-apply's question).
#[test]
fn a_narrow_banner_folds_its_buttons_into_a_more_menu() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-autostash-states-narrow", 160, "");
    checkout_main_with_conflicted_pop(&repo, &mut term);
    let screen = term.screen();
    assert!(!screen.contains("Undo and re-apply"), "{}", screen.text());
    let banner_row = screen.find("Resolve conflicts").unwrap().1;
    let (col, row) = screen
        .find_all("\u{22EF}")
        .into_iter()
        .find(|(_, r)| *r == banner_row)
        .unwrap_or_else(|| panic!("a ⋯ on the banner row\n{}", screen.text()));
    term.click(col, row).unwrap();
    let screen = term
        .wait_for("the menu", STEP, |s| s.contains("Undo and re-apply"))
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    let (col, row) = screen.find("Undo and re-apply").unwrap();
    term.click(col + 1, row).unwrap();
    term.wait_for("Undo and re-apply's question", STEP, |s| {
        s.contains("Undo and re-apply?")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.send_keys("n").unwrap();
    assert_eq!(stash_count(&repo), 1);
}

/// Resolve with AI: shown only with AI on; it opens the merge editor on the
/// conflicted file and asks the AI for its conflict (the editor's own flow:
/// the agent is called, the suggestion is offered for review).
#[cfg(feature = "ai")]
#[test]
fn resolve_with_ai_opens_the_editor_and_asks_the_agent() {
    let repo = fixture();
    let (mut term, _config) = launch(&repo, "pty-autostash-states-noai", 360, "");
    checkout_main_with_conflicted_pop(&repo, &mut term);
    assert!(!term.screen().contains("Resolve with AI"));
    drop(term);

    let repo = fixture();
    let bin = tempfile::tempdir().unwrap();
    let agent = gitpoulpi_testkit::fake_agent::write_fake_agent(
        bin.path(),
        &["```", "resolved by the agent", "```"],
    );
    let ai = gitpoulpi_testkit::fake_agent::ai_config_toml(&agent);
    let (mut term, _config) = launch(&repo, "pty-autostash-states-ai", 360, &ai);
    checkout_main_with_conflicted_pop(&repo, &mut term);
    let (col, row) = term
        .wait_for_settled_text("Resolve with AI", Duration::from_millis(300), STEP)
        .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.click(col + 1, row).unwrap();
    term.wait_for("the agent called", STEP, |_| {
        gitpoulpi_testkit::fake_agent::agent_calls(&agent) > 0
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    term.wait_for("the editor with the suggestion", STEP, |s| {
        s.contains("Conflict 1 / 1") && s.contains("resolved by the agent")
    })
    .unwrap_or_else(|e| panic!("{e}\n{}", term.text()));
    assert_eq!(gitpoulpi_testkit::fake_agent::agent_calls(&agent), 1);
    assert!(
        std::fs::read_to_string(repo.root().join("a.txt"))
            .unwrap()
            .contains("<<<<<<<"),
        "nothing saved: the suggestion waits for review"
    );
}
