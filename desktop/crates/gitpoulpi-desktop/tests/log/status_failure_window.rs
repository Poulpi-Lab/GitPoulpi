//! A failed operation in the status line, as the terminal UI's footer shows it: one line in the error
//! style, "error: <operation> failed: <reason>", in place of the key hints; never git's own lines drawn
//! over the toolbar. Driven by the real gestures: a right click on a commit, a click on "Revert commit...",
//! Enter on the confirmation.
//!
//! Local changes in the way are no failure any more: `general.auto_stash` (ask by default) turns them
//! into the shared auto-stash question, checked here too.

use crate::log_audit_common::*;

use gitpoulpi_i18n::msg;
use gpui_kit::TestAppContext;

/// Right click on the commit under the WIP row, "Revert commit...", Enter on the confirmation.
fn revert_second_commit(cx: &mut TestAppContext, win: &mut Win) {
    let ix = 2; // a commit under the WIP row
    let at = message_point(win, ix);
    right_click_at(cx, win, at);
    let rows = menu_rows(cx, win).expect("the commit menu is open");
    let revert = menu_ix(&rows, msg::menu_log::REVERT.get());
    click_menu_row(cx, win, revert);
    press_key(cx, win, "enter");
}

fn question(cx: &mut TestAppContext, win: &Win) -> Option<(String, Vec<String>)> {
    win.ws.read_with(cx, |ws, cx| {
        ws.ref_menu().map(|m| {
            let m = m.read(cx);
            (m.title().unwrap_or("").to_string(), m.labels())
        })
    })
}

#[gpui_kit::test]
fn a_failed_revert_says_why_on_one_line_of_the_status_line(cx: &mut TestAppContext) {
    let repo = small_repo();
    let mut win = open_drawn(cx, repo, 3);
    // A clean tree, but another git program holds the index: the revert cannot write it.
    let lock = win.repo.root().join(".git").join("index.lock");
    std::fs::write(&lock, "").unwrap();
    revert_second_commit(cx, &mut win);
    let want = "error: Revert failed: Another git process is using this repository.";
    let ws = win.ws.clone();
    crate::commit_ops_common::wait_until(cx, "the failure", |cx| {
        ws.read_with(cx, |ws, cx| ws.notice(cx).is_some_and(|n| n.error))
    });
    redraw(cx, &mut win);
    let text = ws.read_with(cx, |ws, cx| {
        ws.notice(cx).map(|n| n.text).unwrap_or_default()
    });
    assert_eq!(text, want);
    assert!(
        question(cx, &win).is_none(),
        "a lock is no question to answer"
    );
    // One line, inside the status line: nothing climbs over the toolbar.
    let line = bounds(&mut win, "status-message");
    let toolbar_push = bounds(&mut win, "tb-push");
    assert!(
        line.top() >= toolbar_push.bottom(),
        "the message stays under the toolbar: {line:?} {toolbar_push:?}"
    );
    assert!(line.size.height < px_(24.0), "one line: {line:?}");
    std::fs::remove_file(&lock).unwrap();
}

/// A revert blocked by local changes asks the auto-stash question (the default `ask`), as a checkout
/// does: caption "Local changes block the revert", the status line asking to stash them; Cancel leaves
/// everything as it was, "Stash changes and continue" reverts.
#[gpui_kit::test]
fn a_revert_blocked_by_local_changes_asks_to_stash_them(cx: &mut TestAppContext) {
    let repo = small_repo();
    // Local changes to the files of the commits block the revert.
    std::fs::write(repo.root().join("a.txt"), "local\n").unwrap();
    std::fs::write(repo.root().join("b.txt"), "local\n").unwrap();
    let mut win = open_drawn(cx, repo, 3);
    let head_before = win.repo.git(&["rev-parse", "HEAD"]);
    revert_second_commit(cx, &mut win);
    crate::commit_ops_common::wait_until(cx, "the auto-stash question", |cx| {
        question(cx, &win).is_some()
    });
    let (title, rows) = question(cx, &win).unwrap();
    assert_eq!(title, msg::remotes::autostash_title("revert"));
    assert!(
        rows.iter()
            .any(|r| r.ends_with(msg::remotes::AUTOSTASH_CONTINUE.get())),
        "{rows:?}"
    );
    let ws = win.ws.clone();
    let text = ws.read_with(cx, |ws, cx| {
        ws.notice(cx).map(|n| n.text).unwrap_or_default()
    });
    assert_eq!(text, msg::remotes::autostash_message("revert"));

    press_key(cx, &mut win, "escape");
    assert!(question(cx, &win).is_none(), "Esc closes the question");
    assert_eq!(win.repo.git(&["rev-parse", "HEAD"]), head_before);
    assert_eq!(
        std::fs::read_to_string(win.repo.root().join("a.txt")).unwrap(),
        "local\n",
        "Cancel changes nothing"
    );

    revert_second_commit(cx, &mut win);
    crate::commit_ops_common::wait_until(cx, "the question again", |cx| {
        question(cx, &win).is_some()
    });
    let (_, rows) = question(cx, &win).unwrap();
    let ix = rows
        .iter()
        .position(|r| r.ends_with(msg::remotes::AUTOSTASH_CONTINUE.get()))
        .unwrap();
    redraw(cx, &mut win);
    let at = bounds(&mut win, &format!("question-row-{ix}")).center();
    click_at(cx, &mut win, at, NO_MODS);
    let repo = &win.repo;
    crate::commit_ops_common::wait_until(cx, "the revert", |_| {
        repo.git(&["log", "-1", "--format=%s"])
            .starts_with("Revert \"add a\"")
    });
}
