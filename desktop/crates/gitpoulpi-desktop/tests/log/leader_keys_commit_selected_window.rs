//! The leader keys with a Log commit selected (not the working-changes row), as the terminal UI's
//! (`event_loop/input/keys_prefix.rs`): `Ctrl+G c` / `Ctrl+G Enter` go to the commit message of the working
//! changes, `Ctrl+G x` asks to discard every unstaged change, `Ctrl+G r` and `Ctrl+G d` act on the Refs
//! pane's selection, which before any click is the first local branch. None of them asks for a file or a
//! Refs selection.
//!
//! Falsified: with the `show_working_changes` call of `commands::exec` removed, the test fails at "Ctrl+G c
//! shows the working changes"; with `discard_all` requiring the working changes again, at "Ctrl+G x asks";
//! with `key_target` replaced by `selected_target` in `run_ref_op`, at "Ctrl+G d acts on the Refs selection".

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::dialogs;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};

fn dialog_text(cx: &mut gpui_kit::TestAppContext) -> String {
    cx.update(|cx| dialogs::current(cx))
        .map(|d| {
            cx.read(|cx| {
                let spec = d.read(cx).spec();
                format!("{} {}", spec.title, spec.lines.join(" "))
            })
        })
        .unwrap_or_default()
}

#[gpui_kit::test]
fn the_leader_keys_act_with_a_log_commit_selected(cx: &mut gpui_kit::TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .build();
    std::fs::write(repo.root().join("a.txt"), "two\n").unwrap();
    let branch = repo
        .git(&["rev-parse", "--abbrev-ref", "HEAD"])
        .trim()
        .to_string();
    let (window, ws) = open_log(cx, &repo, 3);
    let head = oid_of_head(&repo);
    let shows_wip = |cx: &mut gpui_kit::TestAppContext| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    };

    // ---- Ctrl+G c: the working changes and their message field, the reason in the status line.
    select(cx, &ws, head);
    assert!(!shows_wip(cx), "a commit is selected");
    press(cx, window, "ctrl-g c");
    assert!(shows_wip(cx), "Ctrl+G c shows the working changes");
    assert_eq!(notice(cx, &ws), msg::composer::NEED_STAGED.get());

    // ---- Ctrl+G Enter: the same.
    select(cx, &ws, head);
    press(cx, window, "ctrl-g enter");
    assert!(shows_wip(cx), "Ctrl+G Enter shows the working changes");

    // ---- Ctrl+G x: the discard question for the unstaged file.
    select(cx, &ws, head);
    press(cx, window, "ctrl-g x");
    assert!(
        dialog_open(cx, window),
        "Ctrl+G x asks: {}",
        notice(cx, &ws)
    );
    assert!(dialog_text(cx).contains("1 file"), "{}", dialog_text(cx));
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));

    // ---- Ctrl+G d: deleting the first local branch (the Refs pane's selection before any click).
    select(cx, &ws, head);
    press(cx, window, "ctrl-g d");
    assert_ne!(
        notice(cx, &ws),
        msg::input::NO_REF_TO_DELETE.get(),
        "Ctrl+G d acts on the Refs selection"
    );
    // The only branch is the checked-out one: the shared rule refuses it by name (another one is asked).
    let said = format!("{} {}", dialog_text(cx), notice(cx, &ws));
    assert!(said.contains(&branch), "Ctrl+G d names the branch: {said}");
    if dialog_open(cx, window) {
        press(cx, window, "escape");
    }

    // ---- Ctrl+G r: rebasing onto that branch, not a request to select one.
    select(cx, &ws, head);
    press(cx, window, "ctrl-g r");
    assert_ne!(
        notice(cx, &ws),
        msg::input::SELECT_LOCAL_BRANCH_REBASE.get(),
        "Ctrl+G r acts on the Refs selection"
    );
}

/// A clean tree has no working-changes row to show: `Ctrl+G c` and `Ctrl+G Enter` with a commit selected
/// answer that nothing is staged, as the terminal UI's composer (always there) does, not a request to
/// select a file.
///
/// Falsified: with `commit_now` saying `SELECT_FILE_STATUS_OR_COMMIT` again off the working changes, the
/// notice is the file request.
#[gpui_kit::test]
fn the_commit_keys_on_a_clean_tree_say_nothing_is_staged(cx: &mut gpui_kit::TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "one\n", "add a")
        .unwrap()
        .build();
    let (window, ws) = open_log(cx, &repo, 2);
    let head = oid_of_head(&repo);
    for key in ["ctrl-g c", "ctrl-g enter"] {
        select(cx, &ws, head);
        press(cx, window, key);
        assert_eq!(
            notice(cx, &ws),
            msg::composer::NEED_STAGED.get(),
            "{key} on a clean tree"
        );
    }
}
