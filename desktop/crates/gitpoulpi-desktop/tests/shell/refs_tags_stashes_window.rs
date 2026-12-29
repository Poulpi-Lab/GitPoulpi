//! Headless tests of tags and stashes on the real main window: annotated and lightweight tags, pushing and
//! deleting them (locally or on the remote), stash push / pop / apply / drop and showing a stash.

use crate::refs_ops_common;

use gitpoulpi_desktop::commands::refs_ops::RefOp;
use gitpoulpi_desktop::ref_target::RefTarget;
use gitpoulpi_desktop::{dialogs, panels::refs::SectionKind};
use gpui_kit::{AppContext as _, TestAppContext};
use refs_ops_common::*;

// -- tags

#[gpui_kit::test]
fn tags_are_created_lightweight_or_annotated_and_undo_removes_them(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // Named inline in the Log, as the terminal UI does: a lightweight tag at HEAD.
    // An existing lightweight tag's name is no refusal: the guided question offers to move the tag here.
    let v1 = repo.git(&["rev-parse", "refs/tags/v1"]);
    run(cx, window, "git_prefix.new_tag");
    name_inline(cx, window, "v1");
    wait_until(cx, "the move-the-tag question", |cx| {
        question_menu(cx, &ws).is_some()
    });
    assert!(!inline_open(cx, &ws), "the box closed");
    assert_eq!(
        question_menu(cx, &ws).unwrap().0,
        gitpoulpi_i18n::msg::guided::tag_exists("v1")
    );
    press(cx, window, "escape");
    assert_eq!(
        repo.git(&["rev-parse", "refs/tags/v1"]),
        v1,
        "Esc moved nothing"
    );
    run(cx, window, "git_prefix.new_tag");
    name_inline(cx, window, "v2");
    wait_until(cx, "the tag", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v2"]).is_some()
    });
    assert_eq!(
        repo.git(&["cat-file", "-t", "refs/tags/v2"]).trim(),
        "commit"
    );
    undo(cx, window, &ws);
    wait_until(cx, "the tag gone", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v2"]).is_none()
    });

    // An annotated tag, the terminal UI's two steps: the name inline, then the message in its own dialog.
    let annotated = || {
        gitpoulpi_desktop::commands::Command::Palette(
            gitpoulpi_app::palette::PaletteCommand::CreateAnnotatedTagAtSelectedCommit,
        )
    };
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::run(annotated(), w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    assert!(inline_open(cx, &ws), "the name is asked inline");
    name_inline(cx, window, "v4");
    assert!(dialog_open(cx, window), "then the message");
    let fields = form(cx).read_with(cx, |f, _| f.spec().fields.len());
    assert_eq!(fields, 1, "the message only");
    // The terminal UI's tag message box is a bare text area: no "Message" label over it.
    frames(cx, window, 2);
    let label = gpui_kit::VisualTestContext::from_window(window, cx).debug_bounds("form-label-0");
    assert_eq!(label, None, "no label over the message");
    type_into(cx, window, 0, "release four");
    submit(cx, window);
    wait_until(cx, "the inline annotated tag", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v4"]).is_some()
    });
    assert_eq!(repo.git(&["cat-file", "-t", "refs/tags/v4"]).trim(), "tag");

    // The name box (no Ref column for the inline one) asks for the name only, as the terminal UI's.
    run(cx, window, "palette.toggle_column_ref");
    run(cx, window, "git_prefix.new_tag");
    let fields = form(cx).read_with(cx, |f, _| f.spec().fields.len());
    assert_eq!(fields, 1, "the name only: a lightweight tag");
    type_into(cx, window, 0, "v5");
    submit(cx, window);
    wait_until(cx, "the boxed tag", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v5"]).is_some()
    });
    assert_eq!(
        repo.git(&["cat-file", "-t", "refs/tags/v5"]).trim(),
        "commit"
    );
    // The annotated one from the box: name, then message.
    cx.update_window(window, |_, w, cx| {
        gitpoulpi_desktop::commands::run(annotated(), w, cx)
    })
    .unwrap();
    cx.run_until_parked();
    type_into(cx, window, 0, "v3");
    submit(cx, window);
    assert!(dialog_open(cx, window), "the message dialog");
    type_into(cx, window, 0, "release three");
    submit(cx, window);
    wait_until(cx, "the annotated tag", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v3"]).is_some()
    });
    assert_eq!(repo.git(&["cat-file", "-t", "refs/tags/v3"]).trim(), "tag");
    undo(cx, window, &ws);
    wait_until(cx, "the annotated tag gone", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v3"]).is_none()
    });
}

#[gpui_kit::test]
fn a_tag_is_pushed_and_deleted_locally_or_on_the_remote_after_asking(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.push_selected_tag");
    wait_until(cx, "the tag on the remote", |_| {
        remote_has(&repo, "refs/tags/v1")
    });
    wait_until(cx, "the sidebar to know", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs.read(cx).snapshot().tag_place("v1").remotes == vec!["origin".to_string()]
        })
    });

    // On a remote too: the delete asks where, the first row selected like the terminal UI.
    run(cx, window, "git_prefix.delete_ref");
    assert!(dialog_open(cx, window));
    let q = cx.update(|cx| dialogs::current(cx)).unwrap();
    let (choices, selected) = q.read_with(cx, |q, _| (q.spec().choices.len(), q.highlighted()));
    assert_eq!(choices, 3, "locally, on the remote, both");
    assert_eq!(selected, Some(0), "row 1 is preselected");
    // The remote only: a second question names the remote, then the local tag stays.
    answer(cx, window, 1);
    assert!(dialog_open(cx, window), "the remote delete is confirmed");
    assert!(question_title(cx).contains("origin"));
    answer(cx, window, 0);
    wait_until(cx, "gone from the remote", |_| {
        !remote_has(&repo, "refs/tags/v1")
    });
    assert!(repo.try_git(&["rev-parse", "refs/tags/v1"]).is_some());

    // A tag only here is deleted after one confirmation, and undo restores it.
    wait_until(cx, "the sidebar to know", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .snapshot()
                .tag_place("v1")
                .remotes
                .is_empty()
        })
    });
    run(cx, window, "git_prefix.delete_ref");
    assert!(dialog_open(cx, window));
    answer(cx, window, 1);
    assert!(
        repo.try_git(&["rev-parse", "refs/tags/v1"]).is_some(),
        "cancel keeps it"
    );
    run(cx, window, "git_prefix.delete_ref");
    answer(cx, window, 0);
    wait_until(cx, "deleted", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v1"]).is_none()
    });
    undo(cx, window, &ws);
    wait_until(cx, "restored", |_| {
        repo.try_git(&["rev-parse", "refs/tags/v1"]).is_some()
    });
}

fn tag_oid(repo: &gitpoulpi_testkit::FixtureRepo, name: &str) -> String {
    repo.git(&["rev-parse", &format!("refs/tags/{name}^{{commit}}")])
        .trim()
        .to_string()
}

fn wait_place(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    window: gpui_kit::AnyWindowHandle,
    name: &'static str,
    want: gitpoulpi_core::domain::TagWhere,
) {
    // A fetch refreshes the mirror of what the remotes have.
    run(cx, window, "global.refresh_all");
    run(cx, window, "palette.refresh");
    wait_until(cx, "the tag's place", |cx| {
        ws.read_with(cx, |ws, cx| {
            let p = ws.refs.read(cx).snapshot().tag_place(name);
            p.place == Some(want)
        })
    });
}

#[gpui_kit::test]
fn a_tag_moves_to_the_selected_commit_and_undo_puts_it_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let before = tag_oid(&repo, "v1");
    let topic = repo.git(&["rev-parse", "topic"]).trim().to_string();
    // No commit selected on the WIP row: it says so.
    select(cx, &ws, RefTarget::Tag("v1".into()));
    let oid = gitpoulpi_core::domain::Oid::from_hex(&topic).unwrap();
    ws.update(cx, |ws, cx| {
        ws.log.update(cx, |l, cx| l.select_oid(oid, cx))
    });
    cx.run_until_parked();
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.move_selected_tag_to_selected_commit");
    wait_until(cx, "the tag moved", |_| tag_oid(&repo, "v1") == topic);
    undo(cx, window, &ws);
    wait_until(cx, "the move undone", |_| tag_oid(&repo, "v1") == before);
}

#[gpui_kit::test]
fn a_differing_tag_is_taken_from_the_remote_or_force_pushed_after_asking(cx: &mut TestAppContext) {
    use gitpoulpi_core::domain::TagWhere;
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    let main = tag_oid(&repo, "v1");
    // Pushing a tag from the app is what sets the remote's tag mirror up.
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.push_selected_tag");
    wait_until(cx, "v1 on the remote", |_| {
        remote_has(&repo, "refs/tags/v1")
    });

    // A tag that differs from the remote's: use the remote's version (one undo entry) ...
    repo.git(&["tag", "-f", "v1", "topic"]);
    wait_place(cx, &ws, window, "v1", TagWhere::Differs);
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.take_remote_selected_tag");
    wait_until(cx, "the remote's version", |_| tag_oid(&repo, "v1") == main);
    undo(cx, window, &ws);
    wait_until(cx, "the take undone", |_| tag_oid(&repo, "v1") != main);

    // ... or replace the remote's: asks first, nothing is sent before the answer.
    wait_place(cx, &ws, window, "v1", TagWhere::Differs);
    select(cx, &ws, RefTarget::Tag("v1".into()));
    run(cx, window, "palette.force_push_selected_tag");
    assert!(
        dialog_open(cx, window),
        "replacing the remote's tag asks first"
    );
    answer(cx, window, 1);
    let remote_tag = |repo: &gitpoulpi_testkit::FixtureRepo| {
        repo.git(&["ls-remote", "origin", "refs/tags/v1"])
            .split_whitespace()
            .next()
            .map(str::to_string)
    };
    assert_eq!(
        remote_tag(&repo),
        Some(main.clone()),
        "cancel sends nothing"
    );
    run(cx, window, "palette.force_push_selected_tag");
    answer(cx, window, 0);
    wait_until(cx, "the remote's tag replaced", |_| {
        remote_tag(&repo) == Some(tag_oid(&repo, "v1"))
    });
}

#[gpui_kit::test]
fn the_palette_knows_whether_the_repository_has_a_remote(cx: &mut TestAppContext) {
    let with = repo();
    let (_window, ws) = open(cx, &with);
    wait_until(cx, "the remotes", |cx| {
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).selection_facts().has_remotes)
    });
    let state = gitpoulpi_desktop::commands::context::WindowState {
        refs: ws.read_with(cx, |ws, cx| ws.refs.read(cx).selection_facts()),
        ..Default::default()
    };
    assert!(state.palette_context().has_remotes, "Push is offered");
}

#[gpui_kit::test]
fn a_repository_without_a_remote_does_not_offer_remote_commands(cx: &mut TestAppContext) {
    let repo = repo();
    let (_window, ws) = open(cx, &repo);
    repo.git(&["remote", "remove", "origin"]);
    ws.update(cx, |ws, cx| ws.refs.update(cx, |r, cx| r.reload(cx)));
    wait_until(cx, "no remote", |cx| {
        ws.read_with(cx, |ws, cx| !ws.refs.read(cx).selection_facts().has_remotes)
    });
}

// -- stashes ----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn stash_push_message_pop_apply_and_drop_each_undo(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    dirty(&repo);
    run(cx, window, "git_prefix.stash_push");
    // `git stash` writes the stash before it cleans the work tree: wait for both.
    wait_until(cx, "stashed and clean", |_| {
        stashes(&repo) == 1 && repo.git(&["status", "--porcelain"]).trim().is_empty()
    });
    undo_latest(cx, window, &ws);
    wait_until(cx, "stash undone", |_| stashes(&repo) == 0);
    assert_eq!(
        std::fs::read_to_string(repo.root().join("a.txt")).unwrap(),
        "changed\n"
    );

    // With a message, through the form.
    run(cx, window, "git_prefix.stash_message");
    assert!(dialog_open(cx, window));
    type_into(cx, window, 0, "half done");
    submit(cx, window);
    wait_until(cx, "stashed with a message", |_| stashes(&repo) == 1);
    assert!(repo.git(&["stash", "list"]).contains("half done"));
    wait_until(cx, "the sidebar to list it", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.refs.read(cx).row_labels(SectionKind::Stashes).is_empty()
        })
    });

    // Apply keeps the stash; pop removes it.
    run(cx, window, "palette.stash_apply");
    wait_until(cx, "applied", |_| {
        // Not there for an instant while git replaces it.
        std::fs::read_to_string(repo.root().join("a.txt")).is_ok_and(|t| t == "changed\n")
    });
    assert_eq!(stashes(&repo), 1, "apply keeps the stash");
    // Written back by hand: git may still hold the index for the apply, and a checkout would fail on it.
    std::fs::write(repo.root().join("a.txt"), "a\n").unwrap();
    run(cx, window, "git_prefix.stash_pop");
    wait_until(cx, "popped", |_| stashes(&repo) == 0);
    undo_latest(cx, window, &ws);
    wait_until(cx, "pop undone", |cx| {
        stashes(&repo) == 1
            && ws.read_with(cx, |ws, cx| {
                !ws.refs.read(cx).row_labels(SectionKind::Stashes).is_empty()
            })
    });

    // Dropping asks first and undo restores the stash.
    run(cx, window, "palette.stash_drop");
    assert!(dialog_open(cx, window));
    answer(cx, window, 1);
    assert_eq!(stashes(&repo), 1, "cancel keeps it");
    run(cx, window, "palette.stash_drop");
    answer(cx, window, 0);
    wait_until(cx, "dropped", |_| stashes(&repo) == 0);
    undo_latest(cx, window, &ws);
    wait_until(cx, "drop undone", |_| stashes(&repo) == 1);
}

#[gpui_kit::test]
fn a_stash_shows_its_changes_in_the_diff_pane(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    crate::commit_ops_common::remember_all(cx, &ws);
    dirty(&repo);
    run(cx, window, "git_prefix.stash_push");
    wait_until(cx, "stashed", |_| stashes(&repo) == 1);
    wait_until(cx, "the sidebar to list it", |cx| {
        ws.read_with(cx, |ws, cx| {
            !ws.refs.read(cx).row_labels(SectionKind::Stashes).is_empty()
        })
    });
    run_op(cx, window, &ws, RefOp::StashShow, Some(RefTarget::Stash(0)));
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
}

// -- the menu ---------------------------------------------------------------------------------------
