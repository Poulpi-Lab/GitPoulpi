//! Headless tests of worktrees, submodules, remotes and the push / pull / fetch rows of a branch's menu on
//! the real main window: the forms and their refusals, the questions (removing a worktree, removing a
//! remote), the menus of the rows, and undo after each mutation that is journaled.

use crate::gesture_common;
use crate::refs_ops_common;
use crate::repo_ops_common;

use gitpoulpi_desktop::commands::repo_ops::RepoOp;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_testkit::{FixtureRepo, FixtureRepoBuilder};
use gpui_kit::TestAppContext;
use refs_ops_common::*;
use repo_ops_common::*;

/// The repository of the tab on screen: opening a worktree or a submodule shows it in its own tab.
fn active_root(cx: &mut TestAppContext) -> std::path::PathBuf {
    cx.update(|cx| {
        let shell = gitpoulpi_desktop::app::tabs::shell_of(cx).expect("the shell");
        let ws = shell.read(cx).active_workspace().expect("a repository tab");
        ws.read(cx).backend().repo_root()
    })
}

fn tab_count(cx: &mut TestAppContext) -> usize {
    cx.update(|cx| {
        gitpoulpi_desktop::app::tabs::shell_of(cx)
            .unwrap()
            .read(cx)
            .tab_count()
    })
}

fn worktree_paths(repo: &FixtureRepo) -> Vec<String> {
    repo.git(&["worktree", "list", "--porcelain"])
        .lines()
        .filter_map(|l| l.strip_prefix("worktree ").map(str::to_string))
        .collect()
}

fn wait_worktree_row(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> String {
    wait_until(cx, "a worktree row", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).row_labels(SectionKind::Worktrees).len() >= 2
        })
    });
    ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .worktrees()
            .iter()
            .find(|w| !w.is_main)
            .unwrap()
            .path
            .to_string_lossy()
            .into_owned()
    })
}

// -- worktrees ----------------------------------------------------------------------------------------

/// The terminal UI keeps "Will create" whole on one line and cuts the path at its start (`tail_fit`): a long
/// folder does not make the line wrap.
#[gpui_kit::test]
fn the_will_create_line_stays_on_one_line_with_a_long_folder(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    run(cx, window, "palette.create_worktree_from_current_branch");
    wait_form(cx);
    let long = repo
        .root()
        .parent()
        .unwrap()
        .join("a-very-long-folder-name-for-the-worktree-that-will-not-fit".repeat(3));
    type_into(cx, window, 1, &long.to_string_lossy());
    let line = form(cx).read_with(cx, |f, cx| f.preview_line(cx)).unwrap();
    assert!(
        line.starts_with(gitpoulpi_i18n::msg::worktree::WILL_CREATE.get()),
        "{line}"
    );
    let preview = gesture_common::bounds(cx, window, "form-preview");
    assert!(
        preview.size.height < gpui_kit::px(24.0),
        "one line: {preview:?}"
    );
    let one_row = gesture_common::bounds(cx, window, "form-preview-rest");
    assert!(
        one_row.right() <= preview.right(),
        "{one_row:?} {preview:?}"
    );
}

#[gpui_kit::test]
fn a_worktree_is_created_from_the_current_branch_after_the_form_checks_the_entry(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let folder = repo.root().parent().unwrap().join("made-wt");
    run(cx, window, "palette.create_worktree_from_current_branch");
    // The current branch is checked out here: the form proposes a new branch.
    let proposed = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert!(proposed.text(3).starts_with("worktree-"), "{proposed:?}");
    type_into(cx, window, 1, "relative/dir");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a relative folder is refused");
    type_into(cx, window, 1, &folder.to_string_lossy());
    type_into(cx, window, 3, "main");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "main is checked out already");
    type_into(cx, window, 3, "not a branch");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a bad branch name is refused");
    type_into(cx, window, 3, "wt-branch");
    let f = form(cx);
    cx.update(|cx| f.update(cx, |f, cx| f.set_check(4, false, cx)));
    submit(cx, window);
    wait_until(cx, "the worktree", |_| folder.join(".git").exists());
    assert!(has_branch(&repo, "wt-branch"));
    assert!(worktree_paths(&repo).iter().any(|p| p.ends_with("made-wt")));
    // Not opened (the box was cleared): the window still shows the repository.
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.backend().repo_root()),
        repo.root()
    );
    wait_worktree_row(cx, &ws);
    // Not undoable: the daemon does not journal a worktree (its folder lives outside the repository).
    assert!(!ws.read_with(cx, |ws, _| ws
        .backend()
        .can_undo_redo(gitpoulpi_core::domain::Direction::Undo)));
    // The folder is not empty any more.
    run(cx, window, "palette.create_worktree_from_current_branch");
    wait_form(cx);
    type_into(cx, window, 1, &folder.to_string_lossy());
    submit(cx, window);
    assert!(form_error(cx).unwrap().contains("not empty"));
}

#[gpui_kit::test]
fn a_worktree_made_from_a_commit_or_a_tag_opens_in_the_window(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // The + menu of the WORKTREES header: from the branch, from the selected commit, choosing one.
    run(cx, window, "palette.create_worktree_menu");
    let labels = menu_labels(cx, &ws);
    assert_eq!(labels.len(), 3, "{labels:?}");
    assert!(labels[0].contains("current branch") && labels[1].contains("selected commit"));
    press(cx, window, "escape");

    // A tag: detached start, no branch proposed; the form opens the worktree afterwards by default.
    let folder = repo.root().parent().unwrap().join("tag-wt");
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeFromRef,
        Some(RefTarget::Tag("v1".into())),
    );
    let values = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert!(values.check(4), "open after creating is on by default");
    type_into(cx, window, 1, &folder.to_string_lossy());
    type_into(cx, window, 3, "");
    submit(cx, window);
    wait_until(cx, "the worktree", |_| folder.join(".git").exists());
    wait_until(cx, "the worktree's own tab", |cx| {
        active_root(cx).ends_with("tag-wt")
    });
    // The repository's tab is still there, showing the repository.
    assert_eq!(tab_count(cx), 2);
    assert_eq!(
        ws.read_with(cx, |ws, _| ws.backend().repo_root()),
        repo.root()
    );
    assert!(repo.git(&["worktree", "list"]).contains("tag-wt"));
    assert!(
        repo.git(&["worktree", "list"]).contains("detached"),
        "a tag start is detached"
    );

    // From the selected commit, with the Log's selection: refused without one, accepted with a branch.
    run_repo(cx, window, &ws, RepoOp::WorktreeChoose, None);
    wait_form(cx);
    let chosen = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!(
        chosen.text(3),
        "",
        "Choose a branch starts with an empty branch field"
    );
}

#[gpui_kit::test]
fn a_worktree_opens_in_the_window_and_the_main_one_cannot_be_removed(cx: &mut TestAppContext) {
    let (builder, wt) = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("t.txt", "t\n", "topic work")
        .unwrap()
        .push("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .worktree("linked", "feature")
        .unwrap();
    let repo = builder.build();
    let (window, ws) = open(cx, &repo);
    let linked = wait_worktree_row(cx, &ws);
    assert!(linked.ends_with("linked"));
    // The menu of the linked row: open, open in, merge (not available), remove.
    let main_path = repo.root().to_string_lossy().into_owned();
    open_menu(cx, window, &ws, RefTarget::Worktree(linked.clone()));
    let labels = menu_labels(cx, &ws);
    assert!(
        labels.iter().any(|l| l.contains("Open in a new tab")),
        "{labels:?}"
    );
    assert!(
        labels.iter().any(|l| l.contains("Remove worktree")),
        "{labels:?}"
    );
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    // The main worktree's menu has no Remove that works.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(main_path)),
    );
    assert!(
        !dialog_open(cx, window),
        "nothing to ask for the main worktree"
    );
    assert!(notice(cx, &ws).contains("main worktree"));
    // Opening shows the worktree's folder in a tab of its own.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeOpen,
        Some(RefTarget::Worktree(linked.clone())),
    );
    wait_until(cx, "the worktree's tab", |cx| {
        gitpoulpi_desktop::ref_target::same_folder_text(&active_root(cx).to_string_lossy(), &linked)
    });
    assert_eq!(tab_count(cx), 2);
    drop(wt);
}

#[gpui_kit::test]
fn removing_a_clean_worktree_asks_once_and_a_dirty_one_offers_a_stash(cx: &mut TestAppContext) {
    let (builder, _) = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .worktree("clean", "clean-b")
        .unwrap();
    let (builder, _) = builder.worktree("dirty", "dirty-b").unwrap();
    let repo = builder.build();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "both worktrees", |cx| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).worktrees().len() >= 3)
    });
    let path_of = |cx: &mut TestAppContext, tail: &str| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .worktrees()
                .iter()
                .find(|w| w.path.ends_with(tail))
                .unwrap()
                .path
                .to_string_lossy()
                .into_owned()
        })
    };
    let (clean, dirty) = (path_of(cx, "clean"), path_of(cx, "dirty"));

    // Clean: one confirmation with the merged branch's box (ticked, the branch is merged into main); Cancel
    // keeps the folder.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(clean.clone())),
    );
    wait_form(cx);
    let f = form(cx);
    assert_eq!(
        f.read_with(cx, |f, _| f.spec().title.clone()),
        "Remove worktree clean"
    );
    assert!(f.read_with(cx, |f, _| f.spec().intro[0]
        .contains("Its folder is deleted")));
    assert!(
        f.read_with(cx, |f, cx| f.values(cx).check(0)),
        "delete the merged branch by default"
    );
    assert!(!f.read_with(cx, |f, _| f.check_disabled(0)));
    assert_eq!(
        check_label(cx, 0),
        "Also delete branch clean-b (merged into main)"
    );
    click_form(cx, window, "form-cancel");
    assert!(std::path::Path::new(&clean).exists());
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(clean.clone())),
    );
    wait_form(cx);
    click_form(cx, window, "form-submit");
    wait_until(cx, "the folder gone", |_| {
        !std::path::Path::new(&clean).exists()
    });
    wait_until(cx, "the merged branch gone with it", |_| {
        !has_branch(&repo, "clean-b")
    });
    // One Undo entry: the branch delete, which brings the branch back (the folder stays gone).
    undo_latest(cx, window, &ws);
    wait_until(cx, "the branch back", |_| has_branch(&repo, "clean-b"));
    assert!(!std::path::Path::new(&clean).exists());

    // Dirty: the changes are listed; Commit and remove needs a message; Stash and remove saves the changes.
    std::fs::write(std::path::Path::new(&dirty).join("a.txt"), "edited\n").unwrap();
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(dirty.clone())),
    );
    wait_form(cx);
    let f = form(cx);
    let intro = f.read_with(cx, |f, _| f.spec().intro.clone());
    assert!(intro[0].contains("1 uncommitted change"), "{intro:?}");
    assert!(intro.iter().any(|l| l.trim() == "~ a.txt"), "{intro:?}");
    assert_eq!(
        f.read_with(cx, |f, _| f.button_labels()),
        ["Stash and remove", "Open to commit", "Remove anyway"]
    );
    // The terminal UI's label column left of the commit message and the stash message.
    crate::gesture_common::assert_label_beside(cx, window, 0, true);
    crate::gesture_common::assert_label_beside(cx, window, 1, true);
    click_form(cx, window, "form-submit");
    assert_eq!(form_error(cx).as_deref(), Some("write a commit message"));
    // Remove anyway asks again; Back returns to the choices.
    click_form(cx, window, "form-button-2");
    wait_until(cx, "the second question", |cx| {
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .is_some()
    });
    assert_eq!(
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .unwrap()
            .read_with(cx, |q, _| q
                .spec()
                .choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>()),
        ["Discard changes and remove", "Back"]
    );
    answer(cx, window, 1);
    wait_form(cx);
    assert!(std::path::Path::new(&dirty).exists(), "nothing was removed");
    // Commit and remove: the work lands on the branch, which stays.
    type_into(cx, window, 0, "save my work");
    click_form(cx, window, "form-submit");
    wait_until(cx, "the dirty folder gone", |_| {
        !std::path::Path::new(&dirty).exists()
    });
    assert!(
        repo.git(&["log", "-1", "--format=%s", "dirty-b"])
            .contains("save my work"),
        "the changes were committed on the branch"
    );
    assert_eq!(stashes(&repo), 0);
}

/// The label of the open form's check box `ix`.
fn check_label(cx: &mut TestAppContext, ix: usize) -> String {
    form(cx).read_with(cx, |f, _| match &f.spec().fields[ix] {
        gitpoulpi_desktop::form_dialog::Field::Check { label, .. } => label.clone(),
        other => panic!("field {ix} is no check box: {other:?}"),
    })
}

/// A repository with two linked worktrees, `<a>` on `<a>-b` and `<b>` on `<b>-b`, both at main's tip, open in
/// the window: their paths.
fn two_worktrees(
    cx: &mut TestAppContext,
    a: &str,
    b: &str,
) -> (
    FixtureRepo,
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    String,
    String,
) {
    let (builder, wa) = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .worktree(a, &format!("{a}-b"))
        .unwrap();
    let (builder, wb) = builder.worktree(b, &format!("{b}-b")).unwrap();
    let repo = builder.build();
    let (window, ws) = open_waiting(cx, &repo, &format!("{a}-b"));
    wait_until(cx, "both worktrees", |cx| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).worktrees().len() >= 3)
    });
    let s = |p: std::path::PathBuf| p.to_string_lossy().into_owned();
    (repo, window, ws, s(wa), s(wb))
}

/// Commits on the branch of the worktree at `wt`: the branch is no longer merged anywhere.
fn commit_in(repo: &FixtureRepo, wt: &str) {
    repo.git(&["-C", wt, "commit", "--allow-empty", "-m", "only here"]);
}

/// A branch with commits found nowhere else cannot go with its worktree: the box is off and disabled, its
/// label says why, a click does not tick it, and Remove keeps the branch.
#[gpui_kit::test]
fn an_unmerged_branch_box_is_off_and_disabled_with_its_reason(cx: &mut TestAppContext) {
    let (repo, window, ws, ahead, _) = two_worktrees(cx, "ahead", "other");
    commit_in(&repo, &ahead);
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(ahead.clone())),
    );
    wait_form(cx);
    let f = form(cx);
    assert!(f.read_with(cx, |f, _| f.check_disabled(0)));
    assert!(!f.read_with(cx, |f, cx| f.values(cx).check(0)));
    assert_eq!(
        check_label(cx, 0),
        "Also delete branch ahead-b (not merged: it stays)"
    );
    // A real click on the box: nothing ticks it.
    frames(cx, window, 3);
    click_form(cx, window, "form-check-0");
    assert!(!f.read_with(cx, |f, cx| f.values(cx).check(0)));
    click_form(cx, window, "form-submit");
    wait_until(cx, "the folder gone", |_| {
        !std::path::Path::new(&ahead).exists()
    });
    assert!(has_branch(&repo, "ahead-b"), "the unmerged branch stays");
}

/// The branch moved after the check (a commit only it has): the daemon refuses before anything is removed,
/// and the question offers the forced delete or the removal that keeps the branch.
#[gpui_kit::test]
fn a_refused_branch_delete_asks_delete_forced_or_keep_the_branch(cx: &mut TestAppContext) {
    let (repo, window, ws, keep, force) = two_worktrees(cx, "keep", "force");
    for (wt, row) in [
        (&keep, "Remove the worktree, keep the branch"),
        (&force, "Delete"),
    ] {
        run_repo(
            cx,
            window,
            &ws,
            RepoOp::WorktreeRemove,
            Some(RefTarget::Worktree(wt.clone())),
        );
        wait_form(cx);
        assert!(
            form(cx).read_with(cx, |f, cx| f.values(cx).check(0)),
            "merged when the dialog opened"
        );
        commit_in(&repo, wt);
        click_form(cx, window, "form-submit");
        wait_until(cx, "the question", |cx| question_menu(cx, &ws).is_some());
        let (caption, rows) = question_menu(cx, &ws).unwrap();
        let branch = format!(
            "{}-b",
            std::path::Path::new(wt)
                .file_name()
                .unwrap()
                .to_string_lossy()
        );
        assert!(caption.contains(&branch), "{caption}");
        assert_eq!(
            rows,
            [
                "Delete",
                "Remove the worktree, keep the branch",
                "",
                "Cancel"
            ]
        );
        assert!(std::path::Path::new(wt).exists(), "nothing was removed");
        assert!(has_branch(&repo, &branch));
        click_question_row(cx, window, &ws, row);
        wait_until(cx, "the folder gone", |_| {
            !std::path::Path::new(wt).exists()
        });
        if row == "Delete" {
            wait_until(cx, "the branch deleted", |_| !has_branch(&repo, &branch));
        } else {
            assert!(has_branch(&repo, &branch), "the branch is kept");
        }
    }
    // The forced delete is the journaled branch delete: Undo brings the branch back.
    undo_latest(cx, window, &ws);
    wait_until(cx, "the branch back", |_| has_branch(&repo, "force-b"));
}

#[gpui_kit::test]
fn a_dirty_worktree_can_be_stashed_or_opened_instead_of_removed(cx: &mut TestAppContext) {
    let (builder, _) = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .worktree("busy", "busy-b")
        .unwrap();
    let repo = builder.build();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the worktree", |cx| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).worktrees().len() >= 2)
    });
    let busy = ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .worktrees()
            .iter()
            .find(|w| w.path.ends_with("busy"))
            .unwrap()
            .path
            .to_string_lossy()
            .into_owned()
    });
    std::fs::write(std::path::Path::new(&busy).join("a.txt"), "edited\n").unwrap();
    // Open to commit: the worktree opens in a tab, nothing is removed.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(busy.clone())),
    );
    wait_form(cx);
    click_form(cx, window, "form-button-1");
    wait_until(cx, "the worktree's tab", |cx| {
        active_root(cx).ends_with("busy")
    });
    assert!(std::path::Path::new(&busy).exists());
    // Stash and remove.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(busy.clone())),
    );
    wait_form(cx);
    click_form(cx, window, "form-button-0");
    wait_until(cx, "the folder gone", |_| {
        !std::path::Path::new(&busy).exists()
    });
    assert_eq!(stashes(&repo), 1, "the changes were stashed");
    // The worktree's tab went with it, and the window is back on the repository.
    wait_until(cx, "the worktree's tab closed", |cx| tab_count(cx) == 1);
    assert_eq!(active_root(cx), repo.root());
}

/// The workspace of the tab showing `tail`.
fn tab_on(
    cx: &mut TestAppContext,
    tail: &str,
) -> Option<gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>> {
    cx.update(|cx| {
        let shell = gitpoulpi_desktop::app::tabs::shell_of(cx).unwrap();
        let shell = shell.read(cx);
        (0..shell.tab_count())
            .filter_map(|i| shell.workspace_at(i))
            .find(|ws| ws.read(cx).backend().repo_root().ends_with(tail))
    })
}

/// A worktree open in a tab of its own, and the window back on the repository's tab (a click on it).
fn worktree_open_in_a_tab(
    cx: &mut TestAppContext,
) -> (
    FixtureRepo,
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    std::path::PathBuf,
) {
    let (builder, _) = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .worktree("held", "held-b")
        .unwrap();
    let repo = builder.build();
    let (window, ws) = open(cx, &repo);
    let held = std::path::PathBuf::from(wait_worktree_row(cx, &ws));
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeOpen,
        Some(RefTarget::Worktree(held.to_string_lossy().into_owned())),
    );
    wait_until(cx, "the worktree's tab", |cx| {
        active_root(cx).ends_with("held")
    });
    assert_eq!(tab_count(cx), 2);
    click_form(cx, window, "tab-0");
    wait_until(cx, "back on the repository", |cx| {
        active_root(cx) == repo.root()
    });
    (repo, window, ws, held)
}

#[gpui_kit::test]
fn removing_a_worktree_open_in_another_tab_closes_that_tab(cx: &mut TestAppContext) {
    let (repo, window, ws, held) = worktree_open_in_a_tab(cx);
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(held.to_string_lossy().into_owned())),
    );
    wait_form(cx);
    click_form(cx, window, "form-submit");
    wait_until(cx, "the folder gone", |_| !held.exists());
    wait_until(cx, "the worktree's tab closed", |cx| tab_count(cx) == 1);
    assert!(tab_on(cx, "held").is_none());
    assert_eq!(active_root(cx), repo.root());
    assert!(!worktree_paths(&repo).iter().any(|p| p.ends_with("held")));
}

/// A repository with two linked worktrees, `held` (branch `held-b`) and `other` (branch `other-b`), both
/// open in tabs of their own after the repository's: the tabs read repository, other, held, and the window
/// shows `held`'s tab. The repository's workspace, `held`'s and `held`'s folder come back.
fn two_worktree_tabs(
    cx: &mut TestAppContext,
) -> (
    FixtureRepo,
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    std::path::PathBuf,
) {
    let (builder, _) = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .worktree("other", "other-b")
        .unwrap()
        .0
        .worktree("held", "held-b")
        .unwrap();
    let repo = builder.build();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "both worktree rows", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).row_labels(SectionKind::Worktrees).len() >= 3
        })
    });
    let path_of = |cx: &mut TestAppContext, tail: &str| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .worktrees()
                .iter()
                .find(|w| w.path.ends_with(tail))
                .unwrap()
                .path
                .clone()
        })
    };
    let (other, held) = (path_of(cx, "other"), path_of(cx, "held"));
    for (path, tail) in [(&other, "other"), (&held, "held")] {
        run_repo(
            cx,
            window,
            &ws,
            RepoOp::WorktreeOpen,
            Some(RefTarget::Worktree(path.to_string_lossy().into_owned())),
        );
        wait_until(cx, "the worktree's tab", |cx| {
            active_root(cx).ends_with(tail)
        });
    }
    assert_eq!(tab_count(cx), 3);
    let held_ws = tab_on(cx, "held").expect("held's tab");
    wait_until(cx, "held's own worktree rows", |cx| {
        held_ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(SectionKind::Worktrees)
                .iter()
                .any(|l| l == "held-b")
        })
    });
    (repo, window, ws, held_ws, held)
}

/// Removes the worktree on branch `branch` the way a hand does: a right click on its row in `ws`'s
/// WORKTREES section, a click on "Remove worktree...", a click on the dialog's Remove.
fn remove_by_hand(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    branch: &str,
) {
    let at = gesture_common::refs_row_centre(cx, window, ws, SectionKind::Worktrees, branch);
    gesture_common::right_click_at(cx, window, at);
    let labels = menu_labels(cx, ws);
    let remove = labels
        .iter()
        .position(|l| l.contains("Remove worktree"))
        .unwrap_or_else(|| panic!("a Remove row in {labels:?}"));
    click_form(cx, window, &format!("ref-menu-row-{remove}"));
    wait_form(cx);
    click_form(cx, window, "form-submit");
}

/// What the status line has said so far (its serial), to read what it says from now on.
fn said_now(cx: &mut TestAppContext) -> u64 {
    cx.update(|cx| gitpoulpi_desktop::commands::status::serial(cx))
}

/// No question, no form and no error line about the worktree's folder once it is gone (since `since`, a
/// moment given for a late one).
fn nothing_about_the_vanished_folder(cx: &mut TestAppContext, since: u64) {
    cx.run_until_parked();
    std::thread::sleep(std::time::Duration::from_millis(300));
    cx.run_until_parked();
    let errors: Vec<String> = cx
        .update(|cx| gitpoulpi_desktop::commands::status::said_since(cx, since))
        .into_iter()
        .filter(|n| n.error)
        .map(|n| n.text)
        .collect();
    assert!(errors.is_empty(), "no error line: {errors:?}");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .is_none(),
        "no question is left open"
    );
    assert!(
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_none(),
        "no form is left open"
    );
}

/// Removing a worktree from its own tab (its row in that tab's WORKTREES section) closes that tab and shows
/// the repository's tab, not the tab beside it.
#[gpui_kit::test]
fn removing_a_worktree_from_its_own_tab_closes_it_and_shows_the_repository(
    cx: &mut TestAppContext,
) {
    let (repo, window, _ws, held_ws, held) = two_worktree_tabs(cx);
    let since = said_now(cx);
    remove_by_hand(cx, window, &held_ws, "held-b");
    wait_until(cx, "the folder gone", |_| !held.exists());
    wait_until(cx, "the worktree's tab closed", |cx| tab_count(cx) == 2);
    assert!(tab_on(cx, "held").is_none());
    assert!(tab_on(cx, "other").is_some(), "the other worktree stays");
    assert_eq!(active_root(cx), repo.root());
    nothing_about_the_vanished_folder(cx, since);
    assert!(!worktree_paths(&repo).iter().any(|p| p.ends_with("held")));
}

/// The repository's tab was closed: removing the worktree from its own tab opens it again and shows it.
#[gpui_kit::test]
fn removing_a_worktree_from_its_own_tab_opens_the_repository_when_its_tab_is_closed(
    cx: &mut TestAppContext,
) {
    use gpui_kit::AppContext as _;
    let (repo, window, _ws, held_ws, held) = two_worktree_tabs(cx);
    let base = cx.update(|cx| {
        gitpoulpi_desktop::app::tabs::shell_of(cx)
            .unwrap()
            .read(cx)
            .index_of(repo.root())
            .unwrap()
    });
    cx.update_window(window, |_, w, cx| {
        let shell = gitpoulpi_desktop::app::tabs::shell_of(cx).unwrap();
        shell.update(cx, |s, cx| s.close_now(vec![base], w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert_eq!(tab_count(cx), 2);
    assert!(active_root(cx).ends_with("held"));
    let since = said_now(cx);
    remove_by_hand(cx, window, &held_ws, "held-b");
    wait_until(cx, "the folder gone", |_| !held.exists());
    wait_until(cx, "the repository shown", |cx| {
        tab_on(cx, "held").is_none() && active_root(cx) == repo.root()
    });
    assert_eq!(tab_count(cx), 2, "the repository's tab and other's");
    nothing_about_the_vanished_folder(cx, since);
}

/// Removing from the repository's tab, the worktree's tab in the background: that tab goes, the
/// repository's stays on screen.
#[gpui_kit::test]
fn removing_a_worktree_from_the_repository_tab_closes_its_background_tab(cx: &mut TestAppContext) {
    let (repo, window, ws, _held_ws, held) = two_worktree_tabs(cx);
    click_form(cx, window, "tab-0");
    wait_until(cx, "back on the repository", |cx| {
        active_root(cx) == repo.root()
    });
    let since = said_now(cx);
    remove_by_hand(cx, window, &ws, "held-b");
    wait_until(cx, "the folder gone", |_| !held.exists());
    wait_until(cx, "the worktree's tab closed", |cx| tab_count(cx) == 2);
    assert!(tab_on(cx, "held").is_none());
    assert_eq!(active_root(cx), repo.root());
    nothing_about_the_vanished_folder(cx, since);
}

/// A removal the window did not send (the command line or an agent, through the daemon) closes the
/// worktree's tab too, and shows the repository's.
#[gpui_kit::test]
fn a_worktree_removed_by_another_client_closes_its_tab(cx: &mut TestAppContext) {
    let (repo, _window, ws, _held_ws, held) = two_worktree_tabs(cx);
    assert!(active_root(cx).ends_with("held"));
    let since = said_now(cx);
    ws.read_with(cx, |ws, _| {
        ws.backend().submit(gitpoulpi_link::Action::WorktreeRemove {
            path: held.clone(),
            opts: Box::default(),
            delete_branch: None,
            force_branch: false,
        })
    });
    wait_until(cx, "the folder gone", |_| !held.exists());
    wait_until(cx, "the worktree's tab closed", |cx| {
        tab_on(cx, "held").is_none()
    });
    assert_eq!(active_root(cx), repo.root());
    assert_eq!(tab_count(cx), 2);
    nothing_about_the_vanished_folder(cx, since);
}

/// The parent folder of a worktree made read-only: its folder can be neither renamed nor deleted, as a
/// folder a program holds on Windows (the contract suite's `Held::dir`). Undone on drop.
#[cfg(unix)]
struct HeldFolder(std::path::PathBuf);

#[cfg(unix)]
impl HeldFolder {
    fn new(dir: &std::path::Path) -> HeldFolder {
        use std::os::unix::fs::PermissionsExt;
        let parent = dir.parent().unwrap().to_path_buf();
        std::fs::set_permissions(&parent, std::fs::Permissions::from_mode(0o555)).unwrap();
        HeldFolder(parent)
    }
}

#[cfg(unix)]
impl Drop for HeldFolder {
    fn drop(&mut self) {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&self.0, std::fs::Permissions::from_mode(0o755));
    }
}

#[cfg(unix)]
#[gpui_kit::test]
fn a_worktree_folder_in_use_asks_to_retry_and_retry_removes_it(cx: &mut TestAppContext) {
    let (repo, window, ws, held) = worktree_open_in_a_tab(cx);
    let tab = tab_on(cx, "held").expect("the worktree's tab");
    let hold = HeldFolder::new(&held);
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::WorktreeRemove,
        Some(RefTarget::Worktree(held.to_string_lossy().into_owned())),
    );
    wait_form(cx);
    click_form(cx, window, "form-submit");
    // While the removal runs (it waits out a short hold first), the worktree's tab reads nothing of it.
    assert!(
        tab.read_with(cx, |t, _| t.backend().is_parked()),
        "the worktree's tab is parked while the removal runs"
    );
    wait_until(cx, "the Retry question", |cx| {
        cx.update(|cx| gitpoulpi_desktop::dialogs::current(cx))
            .is_some()
    });
    assert_eq!(question_title(cx), "Remove worktree held");
    let (lines, choices) = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| {
            (
                q.spec().lines.clone(),
                q.spec()
                    .choices
                    .iter()
                    .map(|c| c.label.clone())
                    .collect::<Vec<_>>(),
            )
        });
    assert!(
        lines[0].contains("a program is using the worktree folder"),
        "{lines:?}"
    );
    assert_eq!(choices, ["Retry", "Cancel"]);
    // Nothing was removed, and the tab is live again.
    assert!(held.join("a.txt").exists());
    assert_eq!(tab_count(cx), 2);
    assert!(!tab.read_with(cx, |t, _| t.backend().is_parked()));
    // Whatever held it lets go; Retry sends the removal again, which removes it and closes the tab.
    drop(hold);
    click_form(cx, window, "choice-0");
    wait_until(cx, "the folder gone", |_| !held.exists());
    wait_until(cx, "the worktree's tab closed", |cx| tab_count(cx) == 1);
    assert_eq!(active_root(cx), repo.root());
}

// -- submodules ---------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_submodule_updates_initializes_and_opens(cx: &mut TestAppContext) {
    let builder = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .with_origin()
        .unwrap()
        .with_submodule("vendor/lib")
        .unwrap();
    let repo = builder.build();
    repo.git(&["submodule", "deinit", "-f", "vendor/lib"]);
    let (window, ws) = open_plain(cx, &repo);
    wait_until(cx, "the submodule row", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.refs
                .read(cx)
                .row_labels(SectionKind::Submodules)
                .is_empty()
        })
    });
    let sub = RefTarget::Submodule("vendor/lib".into());
    // Not cloned: its menu is the terminal UI's (Update, Init, Open all live; Open says why when run).
    open_menu(cx, window, &ws, sub.clone());
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert!(labels.iter().any(|l| l.contains("Update")), "{labels:?}");
    let open_row = labels.iter().position(|l| l.contains("Open")).unwrap();
    assert!(menu.read_with(cx, |m, _| m.refusal(open_row)).is_none());
    press(cx, window, "escape");
    // Open of an uncloned submodule changes nothing and proposes to update it (the guided question).
    run_repo(cx, window, &ws, RepoOp::SubmoduleOpen, Some(sub.clone()));
    wait_until(cx, "the question", |cx| question_menu(cx, &ws).is_some());
    let (title, rows) = question_menu(cx, &ws).unwrap();
    assert_eq!(
        title,
        gitpoulpi_i18n::msg::guided::submodule_not_initialised("vendor/lib")
    );
    assert!(
        rows.iter()
            .any(|r| r == gitpoulpi_i18n::msg::guided::CHOICE_UPDATE_SUBMODULE.get()),
        "{rows:?}"
    );
    press(cx, window, "escape");
    assert_eq!(tab_count(cx), 1, "nothing opened");
    run_repo(cx, window, &ws, RepoOp::SubmoduleUpdate, Some(sub.clone()));
    wait_until(cx, "the submodule cloned", |_| {
        repo.root().join("vendor/lib/lib.txt").exists()
    });
    wait_until(cx, "the row to know", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .submodules()
                .iter()
                .all(|s| s.state != gitpoulpi_core::domain::SubmoduleState::Uninitialized)
        })
    });
    // Now it opens in a tab of its own.
    run_repo(cx, window, &ws, RepoOp::SubmoduleOpen, Some(sub));
    wait_until(cx, "the submodule's tab", |cx| {
        active_root(cx).ends_with("vendor/lib")
    });
    assert_eq!(tab_count(cx), 2);
}

// -- remotes ------------------------------------------------------------------------------------------

fn remote_names(repo: &FixtureRepo) -> Vec<String> {
    repo.git(&["remote"]).lines().map(str::to_string).collect()
}

#[gpui_kit::test]
fn a_remote_is_added_edited_fetched_and_removed_after_asking(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let other = repo.root().parent().unwrap().join("other.git");
    repo.git(&["init", "--bare", &other.to_string_lossy()]);

    // Add: the name and the URL are checked before anything is submitted.
    run(cx, window, "refs.add_remote");
    wait_form(cx);
    type_into(cx, window, 0, "origin");
    type_into(cx, window, 1, &other.to_string_lossy());
    submit(cx, window);
    assert!(form_error(cx).unwrap().contains("already exists"));
    type_into(cx, window, 0, "up stream");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a name with a space is refused");
    type_into(cx, window, 0, "second");
    type_into(cx, window, 1, "nonsense");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a URL that is none is refused");
    type_into(cx, window, 1, &other.to_string_lossy());
    submit(cx, window);
    wait_until(cx, "the remote", |_| {
        remote_names(&repo).contains(&"second".to_string())
    });
    undo_latest(cx, window, &ws);
    wait_until(cx, "the remote gone", |_| {
        !remote_names(&repo).contains(&"second".to_string())
    });
    // Undo can be taken back.
    run(cx, window, "global.redo");
    wait_until(cx, "the remote again", |_| {
        remote_names(&repo).contains(&"second".to_string())
    });

    // Edit: rename and a new URL, each only when it changed.
    let node = RefTarget::RemoteNode("second".into());
    run_repo(cx, window, &ws, RepoOp::RemoteEdit, Some(node));
    wait_form(cx);
    assert_eq!(
        form(cx).read_with(cx, |f, cx| f.values(cx)).text(0),
        "second"
    );
    type_into(cx, window, 0, "origin");
    submit(cx, window);
    assert!(form_error(cx).unwrap().contains("already exists"));
    type_into(cx, window, 0, "renamed");
    submit(cx, window);
    wait_until(cx, "renamed", |_| {
        remote_names(&repo).contains(&"renamed".to_string())
    });
    undo_latest(cx, window, &ws);
    wait_until(cx, "the old name back", |_| {
        remote_names(&repo).contains(&"second".to_string())
    });

    // Fetch one remote.
    repo.git(&["push", "second", "HEAD:refs/heads/side"]);
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::RemoteFetch,
        Some(RefTarget::RemoteNode("second".into())),
    );
    wait_until(cx, "fetched", |_| {
        repo.try_git(&["rev-parse", "refs/remotes/second/side"])
            .is_some()
    });

    // Remove: asks first in the terminal UI's confirmation box, its Remove focused (y / Enter confirm);
    // Cancel keeps it, the other answer removes it.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::RemoteRemove,
        Some(RefTarget::RemoteNode("second".into())),
    );
    assert!(dialog_open(cx, window));
    let preset = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().highlight_first);
    assert!(preset);
    answer(cx, window, 1);
    assert!(remote_names(&repo).contains(&"second".to_string()));
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::RemoteRemove,
        Some(RefTarget::RemoteNode("second".into())),
    );
    answer(cx, window, 0);
    wait_until(cx, "removed", |_| {
        !remote_names(&repo).contains(&"second".to_string())
    });
    undo_latest(cx, window, &ws);
    wait_until(cx, "restored", |_| {
        remote_names(&repo).contains(&"second".to_string())
    });
}

#[gpui_kit::test]
fn a_remote_has_a_menu_with_the_rows_in_the_terminal_uis_order(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::RemoteActions,
        Some(RefTarget::RemoteNode("origin".into())),
    );
    let labels = menu_labels(cx, &ws);
    let at = |needle: &str| {
        labels
            .iter()
            .position(|l| l.contains(needle))
            .unwrap_or_else(|| panic!("{needle} in {labels:?}"))
    };
    assert!(at("Fetch origin") < at("Copy remote name"));
    assert!(at("Copy remote name") < at("Edit origin"));
    assert!(at("Edit origin") < at("Remove origin"));
    // The link and the graph rows are there and live; origin is the default remote, so it is not offered.
    assert!(
        !labels.iter().any(|l| l.contains("default remote")),
        "{labels:?}"
    );
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    for needle in ["Copy link", "Hide remote"] {
        assert!(
            menu.read_with(cx, |m, _| m.refusal(at(needle))).is_none(),
            "{needle}"
        );
    }
    press(cx, window, "escape");
    // Copy puts the name on the clipboard.
    run_repo(
        cx,
        window,
        &ws,
        RepoOp::RemoteCopyName,
        Some(RefTarget::RemoteNode("origin".into())),
    );
    let text = cx.update(|cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(text.as_deref(), Some("origin"));
}

#[gpui_kit::test]
fn a_namespace_without_a_remote_is_a_leftover_with_its_own_menu_form_and_question(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::remotes as m;
    let repo = repo();
    repo.git(&["update-ref", "refs/remotes/ghost/main", "HEAD"]);
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the leftover to be known", |cx| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).is_leftover_remote("ghost"))
    });
    assert!(!ws.read_with(cx, |ws, cx| ws.refs.read(cx).is_leftover_remote("origin")));
    let node = RefTarget::RemoteNode("ghost".into());
    // The menu: copy the name, add it as a remote, hide it, remove the leftover branches (the terminal UI's rows).
    run_repo(cx, window, &ws, RepoOp::RemoteActions, Some(node.clone()));
    let labels: Vec<String> = menu_labels(cx, &ws)
        .into_iter()
        .filter(|l| !l.is_empty())
        .collect();
    let want = [
        m::COPY_NAME.get().to_string(),
        m::add_as_remote("ghost"),
        m::HIDE_REMOTE_IN_GRAPH.get().to_string(),
        m::REMOVE_LEFTOVER.get().to_string(),
    ];
    assert_eq!(labels.len(), want.len(), "{labels:?}");
    for (label, want) in labels.iter().zip(&want) {
        assert!(label.contains(want.as_str()), "{label:?} vs {want:?}");
    }
    press(cx, window, "escape");
    // Edit opens the Add form with the name filled in.
    run_repo(cx, window, &ws, RepoOp::RemoteEdit, Some(node.clone()));
    wait_form(cx);
    let values = form(cx).read_with(cx, |f, cx| f.values(cx));
    assert_eq!(values.text(0), "ghost");
    assert_eq!(values.text(1), "");
    press(cx, window, "escape");
    // Remove asks with the leftover wording, then only the remote-tracking branches go.
    run_repo(cx, window, &ws, RepoOp::RemoteRemove, Some(node));
    assert!(dialog_open(cx, window));
    assert_eq!(question_title(cx), m::remove_leftover_confirm("ghost"));
    answer(cx, window, 0);
    wait_until(cx, "the leftover branches gone", |_| {
        repo.try_git(&["rev-parse", "refs/remotes/ghost/main"])
            .is_none()
    });
}

// -- push, pull and fetch of a branch -----------------------------------------------------------------

#[gpui_kit::test]
fn a_branch_menu_pushes_pulls_and_fetches_its_remote(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // A new commit on topic is pushed from the branch's own row (HEAD stays on main).
    repo.git(&["checkout", "-q", "topic"]);
    std::fs::write(repo.root().join("t2.txt"), "t2\n").unwrap();
    repo.git(&["add", "t2.txt"]);
    repo.git(&["commit", "-q", "-m", "more topic"]);
    repo.git(&["checkout", "-q", "main"]);
    run_repo(cx, window, &ws, RepoOp::BranchPush, Some(local("topic")));
    wait_until(cx, "pushed", |_| {
        repo.git(&["ls-remote", "origin", "refs/heads/topic"])
            .split_whitespace()
            .next()
            == Some(repo.git(&["rev-parse", "topic"]).trim())
    });
    undo(cx, window, &ws);
    wait_until(cx, "the push undone", |_| {
        repo.git(&["ls-remote", "origin", "refs/heads/topic"])
            .split_whitespace()
            .next()
            != Some(repo.git(&["rev-parse", "topic"]).trim())
    });
    // Fetch the branch's remote: a commit made elsewhere arrives.
    repo.push_from_elsewhere("main", "from elsewhere");
    run_repo(cx, window, &ws, RepoOp::BranchFetch, Some(local("main")));
    wait_until(cx, "fetched", |_| {
        repo.git(&["log", "-1", "--format=%s", "origin/main"])
            .trim()
            == "from elsewhere"
    });
    // Pull the checked-out branch.
    run_repo(cx, window, &ws, RepoOp::BranchPull, Some(local("main")));
    wait_until(cx, "pulled", |_| {
        repo.git(&["log", "-1", "--format=%s", "main"]).trim() == "from elsewhere"
    });
    // The menu rows are enabled now.
    ws.update(cx, |_, _| {});
    open_menu(cx, window, &ws, local("topic"));
    let menu = ws.read_with(cx, |ws, _| ws.ref_menu().cloned()).unwrap();
    let labels = menu.read_with(cx, |m, _| m.labels());
    for needle in ["Push topic", "worktree"] {
        let ix = labels.iter().position(|l| l.contains(needle)).unwrap();
        assert!(
            menu.read_with(cx, |m, _| m.refusal(ix)).is_none(),
            "{needle}"
        );
    }
}

// -- how the WORKTREES and SUBMODULES rows read -------------------------------------------------------

#[gpui_kit::test]
fn worktree_and_submodule_rows_read_as_in_the_terminal_ui(cx: &mut TestAppContext) {
    let builder = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .with_origin()
        .unwrap()
        .with_submodule("vendor/lib")
        .unwrap();
    let repo = builder.build();
    let linked = repo.root().with_extension("linked-folder");
    repo.git(&["worktree", "add", linked.to_str().unwrap(), "-b", "other"]);
    let (_window, ws) = open_plain(cx, &repo);
    wait_until(cx, "the worktree and submodule rows", |cx| {
        ws.read_with(cx, |ws, cx| {
            let refs = ws.refs.read(cx);
            refs.row_labels(SectionKind::Worktrees).len() == 2
                && !refs.row_labels(SectionKind::Submodules).is_empty()
        })
    });
    let (worktrees, subs, marks) = ws.read_with(cx, |ws, cx| {
        let refs = ws.refs.read(cx);
        (
            refs.row_labels(SectionKind::Worktrees),
            refs.row_labels(SectionKind::Submodules),
            refs.row_marks(SectionKind::Submodules),
        )
    });
    // A linked worktree by its branch, not its folder; the main one marked.
    assert!(worktrees.iter().any(|l| l == "other"), "{worktrees:?}");
    assert!(
        worktrees.iter().all(|l| !l.contains("linked-folder")),
        "{worktrees:?}"
    );
    // A submodule: its path and its short SHA, after the state glyph (a tick: where the repository records it).
    let sha = repo.git(&["rev-parse", "--short=7", "HEAD:vendor/lib"]);
    assert_eq!(subs, vec![format!("vendor/lib  {}", sha.trim())]);
    assert_eq!(marks, vec!["\u{2713}"]);
    let _ = std::fs::remove_dir_all(&linked);
}

fn click_form(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) {
    let at = gesture_common::centre(cx, window, sel);
    gesture_common::click_at(cx, window, at, gpui_kit::Modifiers::default());
}
