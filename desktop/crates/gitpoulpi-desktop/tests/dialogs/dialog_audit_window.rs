//! The input dialogs of the desktop against the terminal UI's, driven by what a person does: typing into the
//! focused field, key chords, clicks at the drawn bounds. "Remotes of <branch>" (what "Set upstream..."
//! opens): the upstream in a searchable list over the table of the remotes.

use crate::gesture_common;
use crate::refs_ops_common;

use gesture_common::{centre, click_at};
use gpui_kit::{AppContext as _, Modifiers, TestAppContext};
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
    assert_eq!(
        listed.first().map(String::as_str),
        Some("origin/topic"),
        "{listed:?}"
    );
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
    assert_eq!(
        repo.git(&["config", "branch.topic.merge"]).trim(),
        "refs/heads/topic"
    );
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
    // A press on the field puts the open list away, the table is under it.
    click(cx, window, "form-field-0");
    click(cx, window, "remotes-push-0");
    click(cx, window, "form-submit");
    wait_until(cx, "the push target", |_| {
        repo.git(&["config", "--get-all", "branch.topic.gitpoulpi-push-to"])
            .contains("origin")
    });
    undo(cx, window, &ws);
    wait_until(cx, "the push target undone", |_| {
        repo.try_git(&["config", "--get-all", "branch.topic.gitpoulpi-push-to"])
            .is_none()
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
    click(cx, window, "form-field-0");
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

// -- Create worktree --------------------------------------------------------------------------------

fn texts(cx: &mut TestAppContext) -> Vec<String> {
    form(cx).read_with(cx, |f, cx| f.values(cx).texts)
}

/// The real thing: the keyboard goes to the field and the text is typed there.
fn typed(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, ix: usize, text: &str) {
    let f = form(cx);
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| {
            f.set_text(ix, "", w, cx);
            f.focus_field(ix, w, cx);
        })
    })
    .unwrap();
    cx.run_until_parked();
    cx.simulate_input(window, text);
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_worktree_form_has_the_terminals_fields_and_the_folder_follows_the_name(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    let f = form(cx);
    let spec = f.read_with(cx, |f, _| format!("{:?}", f.spec().fields));
    for label in [
        "Name",
        "Folder",
        "Ref",
        "Worktree branch",
        "Open the new worktree as a tab",
    ] {
        assert!(spec.contains(label), "{label} in {spec}");
    }
    assert_eq!(
        f.read_with(cx, |f, _| f.button_labels()),
        Vec::<String>::new(),
        "no AI button while AI is off (Name after branch and Regenerate sit right of their fields)"
    );
    let t = texts(cx);
    assert!(
        t[0].starts_with("worktree-") && t[0].len() == "worktree-".len() + 8,
        "{t:?}"
    );
    // The checked-out branch cannot be checked out twice: a new branch with the same generated name.
    assert_eq!(t[3], t[0], "{t:?}");
    assert!(t[1].ends_with(&format!("-{}", t[0])), "{t:?}");
    assert_eq!(t[2], "b:main");
    // Typing a name moves the Folder with it.
    typed(cx, window, 0, "mine");
    assert_eq!(texts(cx)[0], "mine");
    assert!(texts(cx)[1].ends_with("-mine"), "{:?}", texts(cx));
    // Editing the Folder cuts the link.
    typed(cx, window, 1, "/tmp/elsewhere-wt");
    typed(cx, window, 0, "other");
    assert_eq!(texts(cx)[1], "/tmp/elsewhere-wt");
}

#[gpui_kit::test]
fn name_after_branch_and_regenerate_follow_the_terminals_rules(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    // The terminal UI's layout: Name after branch right of the Name, Browse... right of the Folder,
    // Regenerate right of the branch, each with its key.
    let f = form(cx);
    assert_eq!(
        f.read_with(cx, |f, _| f.beside_labels(0)),
        ["Name after branch  Alt+N"]
    );
    assert_eq!(f.read_with(cx, |f, _| f.beside_labels(1)), ["Browse..."]);
    assert_eq!(
        f.read_with(cx, |f, _| f.beside_labels(3)),
        ["Regenerate  Alt+R"]
    );
    // "Name after branch": the Name becomes worktree-<branch>, the Folder follows.
    typed(cx, window, 3, "feat-x");
    click(cx, window, "form-beside-0");
    assert_eq!(texts(cx)[0], "worktree-feat-x");
    assert!(
        texts(cx)[1].ends_with("-worktree-feat-x"),
        "{:?}",
        texts(cx)
    );
    // An empty branch says what is missing.
    typed(cx, window, 3, "");
    click(cx, window, "form-beside-0");
    assert_eq!(
        form_error(cx).as_deref(),
        Some("type or pick a branch first")
    );
    // Regenerate replaces the Name it made, but never a branch that was typed.
    typed(cx, window, 3, "feat-y");
    let before = texts(cx);
    click(cx, window, "form-beside-1");
    let after = texts(cx);
    assert_ne!(after[0], before[0], "the name the form made is replaced");
    assert_eq!(after[3], "feat-y", "a typed branch stays");
    // A name typed by hand stays, too.
    typed(cx, window, 0, "keep-me");
    click(cx, window, "form-beside-1");
    assert_eq!(texts(cx)[0], "keep-me");
}

#[gpui_kit::test]
fn the_ref_list_moves_the_start_and_an_existing_branch_is_checked_out_as_it_is(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    let f = form(cx);
    // Choose `topic` in the Ref list with the mouse.
    cx.update_window(window, |_, w, cx| {
        f.update(cx, |f, cx| f.focus_field(2, w, cx))
    })
    .unwrap();
    press(cx, window, "down");
    cx.run_until_parked();
    let rows = f.read_with(cx, |f, cx| f.combo_rows(2, cx));
    let at = rows
        .iter()
        .position(|r| r == "topic")
        .unwrap_or_else(|| panic!("{rows:?}"));
    click(cx, window, &format!("form-combo-2-{at}"));
    assert_eq!(texts(cx)[2], "b:topic");
    let notes = f.read_with(cx, |f, _| f.notes());
    assert!(
        notes.iter().any(|n| n == "new branch from topic"),
        "{notes:?}"
    );
    // An existing free branch in the branch field: checked out as it is, the Ref says it is unused.
    typed(cx, window, 3, "topic");
    let notes = f.read_with(cx, |f, _| f.notes());
    assert!(
        notes.iter().any(|n| n == "checks out this branch"),
        "{notes:?}"
    );
    assert!(notes.iter().any(|n| n.starts_with("not used")), "{notes:?}");
    let folder = repo.root().parent().unwrap().join("topic-wt");
    typed(cx, window, 1, &folder.to_string_lossy());
    cx.update(|cx| f.update(cx, |f, cx| f.set_check(4, false, cx)));
    click(cx, window, "form-submit");
    wait_until(cx, "the worktree", |_| folder.join(".git").exists());
    assert!(repo.git(&["worktree", "list"]).contains("[topic]"));
}

// -- the discard guard ------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_message_form_asks_before_it_throws_typed_work_away(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    // The name box (the inline one needs the Ref column).
    run(cx, window, "palette.toggle_column_ref");
    run(cx, window, "git_prefix.new_tag");
    wait_until(cx, "the form", |cx| dialog_open(cx, window));
    // Nothing typed: Escape closes at once.
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "an untouched form just closes");
    // The annotated tag's message dialog (after its name box).
    annotated_tag_message_dialog(cx, window, "v2");
    typed(cx, window, 0, "a message nobody wants to lose");
    // Escape asks; "Keep editing" (the safe default) goes back to the form with its text.
    press(cx, window, "escape");
    assert_eq!(question_title(cx), "Discard changes?");
    answer(cx, window, 0);
    assert!(dialog_open(cx, window));
    assert_eq!(texts(cx)[0], "a message nobody wants to lose");
    // The Cancel button asks the same; Discard closes the form and nothing was created.
    click(cx, window, "form-cancel");
    assert_eq!(question_title(cx), "Discard changes?");
    answer(cx, window, 1);
    assert!(!dialog_open(cx, window), "discarded");
    assert!(repo.git(&["tag", "--list", "v2"]).trim().is_empty());
}

#[gpui_kit::test]
fn a_one_line_form_ignores_a_click_outside_while_it_holds_typed_work(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.toggle_column_ref");
    run(cx, window, "git_prefix.new_branch");
    wait_until(cx, "the form", |cx| dialog_open(cx, window));
    typed(cx, window, 0, "half-typed");
    let outside = gpui_kit::Point::new(gpui_kit::px(2.0), gpui_kit::px(400.0));
    click_at(cx, window, outside, Modifiers::default());
    assert!(
        dialog_open(cx, window),
        "a click outside is ignored while dirty"
    );
    // Escape still closes a one-line form (it is cheap to retype).
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
}

/// The worktree form's Ref and branch are the terminal UI's dropdowns: each carries a ▾ that a click
/// opens the list with.
#[gpui_kit::test]
fn the_worktree_forms_dropdown_arrow_opens_its_list(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    let f = form(cx);
    assert!(f.read_with(cx, |f, cx| f.combo_rows(2, cx)).is_empty());
    click(cx, window, "form-combo-arrow-2");
    let listed = f.read_with(cx, |f, cx| f.combo_rows(2, cx));
    assert!(
        listed.iter().any(|r| r == "topic"),
        "the Ref list opened: {listed:?}"
    );
}
