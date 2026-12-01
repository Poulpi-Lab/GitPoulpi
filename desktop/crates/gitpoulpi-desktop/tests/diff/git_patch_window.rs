//! Headless tests of the patch commands, the links to a branch or a commit on its remote, Delete file and
//! "Merge worktree branch into..." on the real main window.

use crate::gesture_common;
use crate::refs_ops_common;

use gitpoulpi_desktop::commands::refs_ops::RefOp;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::TestAppContext;
use refs_ops_common::*;

/// The window with the checked-out branch's commit selected in the Log.
fn open_with_commit(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let (window, ws) = open(cx, repo);
    run_op(cx, window, &ws, RefOp::Reveal, Some(local("main")));
    wait_until(cx, "a commit selected", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit().is_some())
    });
    (window, ws)
}

fn set_fields(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    folder: &str,
    name: &str,
) {
    wait_until(cx, "a form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    type_into(cx, window, 0, folder);
    type_into(cx, window, 1, name);
}

#[gpui_kit::test]
fn create_patch_from_the_selected_commit_writes_a_free_file_name(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open_with_commit(cx, &repo);
    let out = tempfile::tempdir().unwrap();
    run(cx, window, "palette.create_patch_at_selected_commit");
    set_fields(cx, window, &out.path().to_string_lossy(), "mine");
    type_into(cx, window, 1, "a/b");
    submit(cx, window);
    assert!(
        form_error(cx).is_some(),
        "a name with a folder in it is refused"
    );
    type_into(cx, window, 0, "/no/such/folder/here");
    type_into(cx, window, 1, "mine");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a missing folder is refused");
    type_into(cx, window, 0, &out.path().to_string_lossy());
    submit(cx, window);
    wait_until(cx, "the patch", |_| out.path().join("mine.patch").is_file());
    let text = std::fs::read_to_string(out.path().join("mine.patch")).unwrap();
    assert!(text.contains("Subject:"), "{text}");
    // The same name again does not overwrite it.
    run(cx, window, "palette.create_patch_at_selected_commit");
    set_fields(cx, window, &out.path().to_string_lossy(), "mine");
    submit(cx, window);
    wait_until(cx, "the second patch", |_| {
        out.path().join("mine-2.patch").is_file()
    });
}

#[gpui_kit::test]
fn a_patch_of_the_working_changes_is_applied_to_another_clone_of_the_file(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let out = tempfile::tempdir().unwrap();
    dirty(&repo);
    wait_until(cx, "the change seen", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 1
        })
    });
    run(cx, window, "palette.create_patch_from_wip");
    set_fields(cx, window, &out.path().to_string_lossy(), "wip");
    submit(cx, window);
    wait_until(cx, "the patch", |_| out.path().join("wip.patch").is_file());
    // Put the file back, then apply the patch from the palette.
    repo.git(&["checkout", "--", "a.txt"]);
    run(cx, window, "palette.apply_patch");
    wait_until(cx, "the form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
    type_into(cx, window, 0, "/no/such.patch");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a missing file is refused");
    type_into(
        cx,
        window,
        0,
        &out.path().join("wip.patch").to_string_lossy(),
    );
    submit(cx, window);
    wait_until(cx, "applied", |_| {
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap() == "changed\n"
    });
    undo(cx, window, &ws);
    wait_until(cx, "the apply undone", |_| {
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap() == "a\n"
    });
}

#[gpui_kit::test]
fn the_file_menu_creates_a_patch_and_deletes_a_file_after_asking(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    dirty(&repo);
    wait_until(cx, "the change seen", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .section_len(gitpoulpi_app::palette::vocab::status_pane::StatusSection::Unstaged)
                == 1
        })
    });
    // The WIP row of the Log puts the working changes in the right pane.
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(0, cx)));
    cx.run_until_parked();
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(
                "a.txt",
                gitpoulpi_desktop::ref_target::FileSide::Unstaged,
                cx,
            )
        })
    });
    let out = tempfile::tempdir().unwrap();
    run(cx, window, "palette.file_menu_create_patch");
    set_fields(cx, window, &out.path().to_string_lossy(), "afile");
    submit(cx, window);
    wait_until(cx, "the patch", |_| {
        out.path().join("afile.patch").is_file()
    });
    run(cx, window, "palette.file_menu_delete_file");
    assert!(dialog_open(cx, window), "Delete asks first");
    answer(cx, window, 1);
    assert!(repo.root().join("a.txt").exists(), "Cancel keeps the file");
    run(cx, window, "palette.file_menu_delete_file");
    answer(cx, window, 0);
    wait_until(cx, "deleted", |_| !repo.root().join("a.txt").exists());
    undo(cx, window, &ws);
    wait_until(cx, "the delete undone", |_| {
        repo.root().join("a.txt").exists()
    });
}

#[gpui_kit::test]
fn links_to_a_branch_and_a_commit_use_the_hosts_own_paths(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["remote", "set-url", "origin", "git@github.com:me/thing.git"]);
    let (window, ws) = open_with_commit(cx, &repo);
    select(cx, &ws, local("topic"));
    run(cx, window, "palette.copy_selected_branch_link");
    wait_until(cx, "the branch link", |cx| {
        cx.read_from_clipboard()
            .and_then(|c| c.text())
            .is_some_and(|t| t == "https://github.com/me/thing/tree/topic")
    });
    run(cx, window, "palette.copy_selected_commit_link");
    let sha = repo.git(&["rev-parse", "main"]).trim().to_string();
    wait_until(cx, "the commit link", |cx| {
        cx.read_from_clipboard()
            .and_then(|c| c.text())
            .is_some_and(|t| t == format!("https://github.com/me/thing/commit/{sha}"))
    });
    // A host it does not know is refused rather than guessed.
    repo.git(&[
        "remote",
        "set-url",
        "origin",
        "ssh://git@nowhere.invalid/x/y.git",
    ]);
    run(cx, window, "palette.copy_selected_commit_link");
    wait_until(cx, "the refusal", |cx| {
        notice_text(cx, &ws).contains("not recognized")
    });
}

fn notice_text(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> String {
    notice(cx, ws)
}

/// A repository with a linked worktree `merge-wt` on the branch `wtb`, one commit ahead of `main`.
fn with_worktree() -> (gitpoulpi_testkit::FixtureRepo, std::path::PathBuf) {
    let repo = repo();
    let folder = repo.root().parent().unwrap().join("merge-wt");
    repo.git(&[
        "worktree",
        "add",
        "-q",
        "-b",
        "wtb",
        &folder.to_string_lossy(),
    ]);
    std::fs::write(folder.join("w.txt"), "w\n").unwrap();
    let wt_git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(args)
            .current_dir(&folder)
            .output()
            .unwrap();
        assert!(out.status.success(), "{args:?}");
    };
    wt_git(&["add", "w.txt"]);
    wt_git(&[
        "-c",
        "user.name=t",
        "-c",
        "user.email=t@t",
        "commit",
        "-q",
        "-m",
        "in the worktree",
    ]);
    (repo, folder)
}

fn wait_form(cx: &mut TestAppContext) {
    wait_until(cx, "a form", |cx| {
        cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
            .is_some()
    });
}

fn click(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle, sel: &str) {
    let at = gesture_common::centre(cx, window, sel);
    gesture_common::click_at(cx, window, at, gpui_kit::Modifiers::default());
}

fn wait_worktree(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) {
    wait_until(cx, "the worktree", |cx| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).worktrees().len() >= 2)
    });
}

#[gpui_kit::test]
fn the_standalone_merge_picks_a_local_branch_says_where_it_runs_and_keeps_the_worktree(
    cx: &mut TestAppContext,
) {
    let (repo, folder) = with_worktree();
    let (window, ws) = open(cx, &repo);
    wait_worktree(cx, &ws);
    select(
        cx,
        &ws,
        RefTarget::Worktree(folder.to_string_lossy().into_owned()),
    );
    run(cx, window, "palette.worktree_merge_selected");
    wait_form(cx);
    let f = form(cx);
    assert_eq!(
        f.read_with(cx, |f, _| f.spec().title.clone()),
        "Merge wtb into another branch"
    );
    // The main worktree's branch is proposed, every other local branch is listed, and the note says where
    // the merge runs.
    assert_eq!(
        f.read_with(cx, |f, cx| f.values(cx).texts[0].clone()),
        "main"
    );
    assert!(f.read_with(cx, |f, _| f
        .notes()
        .iter()
        .any(|n| n.starts_with("main is checked out in"))));
    // Standalone: Merge only (no "Merge and remove").
    assert!(f.read_with(cx, |f, _| f.button_labels().is_empty()));
    // A branch that no worktree has checked out is refused with the terminal UI's reason.
    type_into(cx, window, 0, "topic");
    assert!(f.read_with(cx, |f, _| f
        .notes()
        .iter()
        .any(|n| n.contains("topic is not checked out in any worktree"))));
    submit(cx, window);
    assert!(form_error(cx).is_some_and(|e| e.contains("check it out first")));
    assert!(!repo.root().join("w.txt").exists(), "nothing merged");
    type_into(cx, window, 0, "main");
    click(cx, window, "form-submit");
    wait_until(cx, "merged", |_| repo.root().join("w.txt").exists());
    assert!(folder.exists(), "the worktree stays");
}

#[gpui_kit::test]
fn a_worktree_removal_can_merge_first_with_merge_into_then_remove(cx: &mut TestAppContext) {
    let (repo, folder) = with_worktree();
    let (window, ws) = open(cx, &repo);
    wait_worktree(cx, &ws);
    run_op(
        cx,
        window,
        &ws,
        gitpoulpi_desktop::commands::refs_ops::RefOp::Repo(
            gitpoulpi_desktop::commands::repo_ops::RepoOp::WorktreeRemove,
        ),
        Some(RefTarget::Worktree(folder.to_string_lossy().into_owned())),
    );
    wait_form(cx);
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.button_labels()),
        ["Merge into... then remove"]
    );
    click(cx, window, "form-button-0");
    wait_until(cx, "the merge form", |cx| {
        let open = cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx));
        open.is_some_and(|f| f.read_with(cx, |f, _| f.spec().title.starts_with("Merge wtb")))
    });
    assert_eq!(
        form(cx).read_with(cx, |f, _| f.button_labels()),
        ["Merge and remove"]
    );
    click(cx, window, "form-button-0");
    wait_until(cx, "merged", |_| repo.root().join("w.txt").exists());
    wait_until(cx, "the worktree removed", |_| !folder.exists());
}
