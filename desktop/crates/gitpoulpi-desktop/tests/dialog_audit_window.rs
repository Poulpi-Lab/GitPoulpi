//! The input dialogs of the desktop against the terminal UI's, driven by what a person does: typing into the
//! focused field, key chords, clicks at the drawn bounds. "Remotes of <branch>" (what "Set upstream..."
//! opens): the upstream in a searchable list over the table of the remotes.

mod gesture_common;
mod refs_ops_common;

use gesture_common::{centre, click_at};
use gpui_kit::{Modifiers, TestAppContext};
use refs_ops_common::*;

fn click(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) {
    let at = centre(cx, window, sel);
    click_at(cx, window, at, Modifiers::default());
}

fn rows(cx: &mut TestAppContext) -> Vec<String> {
    form(cx).read_with(cx, |f, cx| f.combo_rows(0, cx))
}

fn wait_table(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) {
    wait_until(cx, "the table of remotes", |cx| {
        gesture_common::drawn(cx, window, "remotes-row-0")
    });
}

#[gpui_kit::test]
fn the_remotes_dialog_lists_the_branch_first_and_sets_the_upstream_from_the_keyboard(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.set_upstream");
    wait_until(cx, "the dialog", |cx| dialog_open(cx, window));
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.spec().title.clone()),
        "Remotes of topic"
    );
    wait_table(cx, window);
    // No upstream yet: the list is open with the dialog, the same-named branch first, no HEAD.
    let listed = rows(cx);
    assert_eq!(listed.first().map(String::as_str), Some("origin/topic"), "{listed:?}");
    assert!(listed.iter().all(|r| !r.ends_with("/HEAD")), "{listed:?}");
    // Typing filters the list.
    cx.simulate_input(window, "remote-o");
    cx.run_until_parked();
    assert_eq!(rows(cx), ["origin/remote-only"]);
    // Down then Enter picks; the list closes; the next Enter applies.
    type_into(cx, window, 0, "");
    press(cx, window, "down");
    press(cx, window, "up");
    press(cx, window, "enter");
    assert!(rows(cx).is_empty(), "the list closed on the pick");
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx).texts[0].clone()),
        "origin/topic"
    );
    assert!(dialog_open(cx, window), "a pick does not apply");
    press(cx, window, "enter");
    wait_until(cx, "the upstream", |_| {
        repo.try_git(&["config", "branch.topic.remote"]).is_some()
    });
    assert_eq!(repo.git(&["config", "branch.topic.merge"]).trim(), "refs/heads/topic");
}

#[gpui_kit::test]
fn a_typed_upstream_names_a_known_remote_or_is_refused(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.set_upstream");
    wait_table(cx, window);
    type_into(cx, window, 0, "nowhere/topic");
    submit(cx, window);
    assert_eq!(
        form_error(cx).as_deref(),
        Some("No remote named 'nowhere'"),
        "the terminal UI's wording"
    );
    assert!(repo.try_git(&["config", "branch.topic.remote"]).is_none());
}

#[gpui_kit::test]
fn the_push_and_pull_boxes_apply_as_one_undoable_entry_and_unset_drops_the_upstream(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.set_upstream");
    wait_table(cx, window);
    // Click the Push box of the origin row, then Apply (Enter in the box would pick: the list is open).
    click(cx, window, "remotes-push-0");
    click(cx, window, "form-submit");
    wait_until(cx, "the push target", |_| {
        repo.git(&["config", "--get-all", "branch.topic.gitpoulpi-push-to"])
            .contains("origin")
    });
    undo(cx, window, &ws);
    wait_until(cx, "the push target undone", |_| {
        repo.try_git(&["config", "--get-all", "branch.topic.gitpoulpi-push-to"]).is_none()
    });
    // Give the branch an upstream, reopen: the Unset button exists now and drops it.
    repo.git(&["branch", "--set-upstream-to=origin/topic", "topic"]);
    wait_until(cx, "the refs to know the upstream", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .snapshot()
                .refs
                .iter()
                .any(|r| r.upstream.as_deref() == Some("origin/topic"))
        })
    });
    run(cx, window, "palette.set_upstream");
    wait_table(cx, window);
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.button_labels()),
        ["Rename on remote...", "Unset upstream"]
    );
    click(cx, window, "form-button-1");
    wait_until(cx, "the upstream removed", |_| {
        repo.try_git(&["config", "branch.topic.remote"]).is_none()
    });
}

#[gpui_kit::test]
fn rename_on_remote_asks_for_the_name_on_the_selected_row(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.set_upstream");
    wait_table(cx, window);
    click(cx, window, "remotes-row-0");
    click(cx, window, "form-button-0");
    let nested = form(cx);
    assert_eq!(
        nested.read_with(cx, |f, _| f.spec().title.clone()),
        "Branch name on origin"
    );
    type_into(cx, window, 0, "other-name");
    submit(cx, window);
    cx.run_until_parked();
    // The dialog under it is still there; its row now pushes under the new name.
    assert!(dialog_open(cx, window));
    click(cx, window, "form-submit");
    wait_until(cx, "the renamed push target", |_| {
        repo.git(&["config", "--get-all", "branch.topic.gitpoulpi-push-to"])
            .contains("origin:other-name")
    });
}
