//! Headless tests of the small palette commands (`commands/small_ops.rs`) on the real main window, with a
//! fixture repository, a local bare remote and a temporary config directory.

use crate::refs_ops_common;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::Oid;
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::AppContext as _;
use gpui_kit::Focusable as _;
use refs_ops_common::*;

/// A commit that changes two files, shown in the Log.
fn two_file_commit(
    cx: &mut gpui_kit::TestAppContext,
) -> (
    gpui_kit::AnyWindowHandle,
    Opened,
    gitpoulpi_testkit::FixtureRepo,
) {
    let repo = repo();
    std::fs::write(repo.root().join("b.txt"), "b\n").unwrap();
    std::fs::write(repo.root().join("c.txt"), "c\n").unwrap();
    repo.git(&["add", "b.txt", "c.txt"]);
    repo.git(&["commit", "-q", "-m", "two files"]);
    let head = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    let opened = open(cx, &repo);
    let (window, ws) = opened.clone();
    wait_until(cx, "the commit in the Log", |cx| {
        ws.update(cx, |ws, cx| {
            ws.log.update(cx, |l, cx| l.select_oid(head, cx));
            ws.log.read(cx).selected_commit() == Some(head)
        })
    });
    wait_until(cx, "its files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).commit_file_paths().len() == 2
        })
    });
    (window, opened, repo)
}

#[gpui_kit::test]
fn the_palette_sorts_the_commit_files_a_to_z_and_back(cx: &mut gpui_kit::TestAppContext) {
    let (window, (_, ws), _repo) = two_file_commit(cx);
    let paths = |cx: &mut gpui_kit::TestAppContext| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths())
    };
    assert_eq!(paths(cx), ["b.txt", "c.txt"], "A to Z by default");
    run(cx, window, "palette.toggle_commit_file_sort");
    assert_eq!(paths(cx), ["c.txt", "b.txt"]);
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::FILES_SORTED_DESC.get()
    );
    run(cx, window, "palette.toggle_commit_file_sort");
    assert_eq!(paths(cx), ["b.txt", "c.txt"]);
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::FILES_SORTED_ASC.get()
    );
}

/// `feat` and `main` both change a.txt after they forked; `feat` is checked out.
fn conflicting_repo() -> gitpoulpi_testkit::FixtureRepo {
    isolate_process_env();
    gitpoulpi_testkit::FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "base\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("feat")
        .unwrap()
        .commit_file("a.txt", "feat\n", "feat edits a")
        .unwrap()
        .checkout("main")
        .unwrap()
        .commit_file("a.txt", "main\n", "main edits a")
        .unwrap()
        .push("main")
        .unwrap()
        .checkout("feat")
        .unwrap()
        .build()
}

#[gpui_kit::test]
fn the_palette_lists_the_predicted_conflicts_and_merges_the_base_on_a_yes(
    cx: &mut gpui_kit::TestAppContext,
) {
    let repo = conflicting_repo();
    let (window, ws) = open_waiting(cx, &repo, "feat");
    run(cx, window, "palette.conflicts_show");
    wait_until(cx, "the popup", |cx| dialog_open(cx, window));
    let title = question_title(cx);
    assert_eq!(
        title,
        gitpoulpi_i18n::msg::conflict_prevention::POPUP_TITLE.get()
    );
    let lines = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().lines.clone());
    assert!(lines.iter().any(|l| l.contains("a.txt")), "{lines:?}");
    // Close changes nothing.
    answer(cx, window, 2);
    assert!(!repo.root().join(".git/MERGE_HEAD").exists());
    // Merge runs the branch menu's merge of the base into this branch: a conflict stops in the merge.
    run(cx, window, "palette.conflicts_show");
    wait_until(cx, "the popup again", |cx| dialog_open(cx, window));
    answer(cx, window, 0);
    wait_until(cx, "the merge to stop on the conflict", |_| {
        repo.root().join(".git/MERGE_HEAD").exists()
    });
    let _ = ws;
}

#[gpui_kit::test]
fn a_clean_merge_says_there_is_nothing_to_show(cx: &mut gpui_kit::TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.conflicts_show");
    wait_until(cx, "the note", |cx| {
        notice(cx, &ws) == gitpoulpi_i18n::msg::conflict_prevention::NONE_NOTE.get()
    });
    assert!(!dialog_open(cx, window));
}

#[gpui_kit::test]
fn create_file_asks_for_a_name_refuses_a_bad_one_and_opens_the_new_file(
    cx: &mut gpui_kit::TestAppContext,
) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.create_file");
    type_into(cx, window, 0, "bad*name.txt");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "a character no platform allows");
    assert!(!repo.root().join("bad*name.txt").exists());
    type_into(cx, window, 0, "a.txt");
    submit(cx, window);
    assert!(form_error(cx).is_some(), "an existing file is refused");
    type_into(cx, window, 0, "docs/new.md");
    submit(cx, window);
    assert!(repo.root().join("docs/new.md").is_file());
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::created("docs/new.md")
    );
    wait_until(cx, "the file in the built-in editor", |cx| {
        ws.read_with(cx, |ws, _| ws.view_open())
    });
    wait_until(cx, "the untracked file", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right
                .read(cx)
                .row_paths(StatusSection::Unstaged)
                .contains(&"docs/new.md".to_string())
        })
    });
}

/// Runs row `ix` of the open menu (what a click on it does).
fn pick(
    cx: &mut gpui_kit::TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    ix: usize,
) {
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the folder menu is open");
    menu.update(cx, |m, cx| m.activate(ix, cx));
    cx.run_until_parked();
}

/// Two untracked files in `sub/`, shown as a tree whose cursor is on the `sub` folder row.
fn folder_row(
    cx: &mut gpui_kit::TestAppContext,
) -> (
    gitpoulpi_testkit::FixtureRepo,
    Opened,
    gpui_kit::AnyWindowHandle,
) {
    let repo = repo();
    std::fs::create_dir_all(repo.root().join("sub")).unwrap();
    std::fs::write(repo.root().join("sub/one.txt"), "1\n").unwrap();
    std::fs::write(repo.root().join("sub/two.txt"), "2\n").unwrap();
    let opened = open(cx, &repo);
    let (window, ws) = opened.clone();
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged) == 2
        })
    });
    // The working changes open in Tree (the terminal UI's default), the folder has its row already.
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(StatusSection::Unstaged, 0, Default::default(), cx)
        })
    });
    wait_until(cx, "the cursor on the folder", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).cursor_folder() == Some(("sub".into(), StatusSection::Unstaged))
        })
    });
    (repo, opened, window)
}

#[gpui_kit::test]
fn the_folder_menu_stages_the_folder_as_one_undo_entry_and_discard_asks_first(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (repo, (_, ws), window) = folder_row(cx);
    let lens = |cx: &mut gpui_kit::TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            let r = ws.right.read(cx);
            (
                r.section_len(StatusSection::Unstaged),
                r.section_len(StatusSection::Staged),
            )
        })
    };
    run(cx, window, "palette.open_folder_menu");
    // The terminal UI's folder menu opens (a menu, not a dialog).
    pick(cx, &ws, 1); // Discard: asks, and No keeps the files.
    assert!(dialog_open(cx, window), "the confirmation");
    answer(cx, window, 1);
    assert!(repo.root().join("sub/one.txt").exists());
    // Stage folder (first row).
    run(cx, window, "palette.open_folder_menu");
    pick(cx, &ws, 0);
    wait_until(cx, "both files staged", |cx| lens(cx) == (0, 2));
    // One action, one undo entry.
    undo(cx, window, &ws);
    wait_until(cx, "both files back", |cx| lens(cx) == (2, 0));
}

#[gpui_kit::test]
fn the_folder_menu_makes_a_file_in_the_folder_and_says_so_without_a_folder_row(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (repo, (_, ws), window) = folder_row(cx);
    run(cx, window, "palette.open_folder_menu");
    // Create a file in this folder: named inline in the Unstaged list, under the folder's row.
    pick(cx, &ws, 9);
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).new_file_open()));
    name_inline(cx, window, "three.txt");
    assert!(repo.root().join("sub/three.txt").is_file());
    // Without a folder row selected the menu says what to do: the click unfolds the folder, the next
    // one selects a file in it.
    for ix in [0, 1] {
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| {
                r.click_row(StatusSection::Unstaged, ix, Default::default(), cx)
            })
        });
    }
    run(cx, window, "palette.open_folder_menu");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::SELECT_FOLDER_ROW.get()
    );
}

#[gpui_kit::test]
fn the_remote_rows_copy_the_link_choose_the_default_and_hide_the_remote_from_the_graph(
    cx: &mut gpui_kit::TestAppContext,
) {
    let repo = repo();
    repo.git(&["remote", "add", "up", "https://github.com/acme/widget.git"]);
    repo.git(&["update-ref", "refs/remotes/up/main", "HEAD"]);
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the second remote", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(gitpoulpi_desktop::panels::refs::SectionKind::Remote)
                .iter()
                .any(|l| l.starts_with("up"))
        })
    });
    select(
        cx,
        &ws,
        gitpoulpi_desktop::ref_target::RefTarget::RemoteNode("up".into()),
    );
    // The link is the remote's web page.
    run(cx, window, "palette.copy_remote_link");
    wait_until(cx, "the link", |cx| {
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref()
            == Some("https://github.com/acme/widget")
    });
    // A remote that is a folder has no web page.
    select(
        cx,
        &ws,
        gitpoulpi_desktop::ref_target::RefTarget::RemoteNode("origin".into()),
    );
    run(cx, window, "palette.copy_remote_link");
    wait_until(cx, "the refusal", |cx| {
        notice(cx, &ws).contains("not a web-hosted URL")
    });
    // The default: kept in the repository's state file, where Push reads it.
    select(
        cx,
        &ws,
        gitpoulpi_desktop::ref_target::RefTarget::RemoteNode("up".into()),
    );
    run(cx, window, "palette.set_default_remote");
    assert_eq!(
        gitpoulpi_desktop::daemon::default_remote::load(repo.root()).as_deref(),
        Some("up")
    );
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::remotes::default_now("up")
    );
    // Hide and show the whole remote in the graph.
    run(cx, window, "palette.hide_remote_in_graph");
    assert!(ws.read_with(cx, |ws, cx| ws.refs.read(cx).remote_is_hidden("up")));
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::remotes::remote_hidden("up")
    );
    run(cx, window, "palette.show_remote_in_graph");
    assert!(!ws.read_with(cx, |ws, cx| ws.refs.read(cx).remote_is_hidden("up")));
}

#[test]
fn push_goes_to_the_chosen_default_remote() {
    use gitpoulpi_core::domain::{Oid, Ref, RefKind, RefVisibility, Remote};
    let head = Ref {
        kind: RefKind::LocalBranch {
            name: "topic".into(),
        },
        target: Oid([0; 20]),
        visibility: RefVisibility::Shown,
        is_head: true,
        upstream: None,
        tag_sync: None,
        multi_remote: None,
    };
    let remote = |n: &str| Remote {
        name: n.into(),
        fetch_url: String::new(),
        push_url: None,
    };
    let remotes = [remote("origin"), remote("up")];
    let to = |chosen: Option<&str>| match gitpoulpi_desktop::daemon::transfer::push_action_with(
        chosen,
        std::slice::from_ref(&head),
        &remotes,
    )
    .unwrap()
    {
        gitpoulpi_link::Action::Push { remote, .. } => remote,
        other => panic!("{other:?}"),
    };
    assert_eq!(to(None), "origin");
    assert_eq!(to(Some("up")), "up");
}

/// Which of Refs (0), Log (1) and Working Changes (2) holds the keyboard.
fn pane_with_focus(
    cx: &mut gpui_kit::TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> usize {
    cx.update_window(window, |_, w, cx| {
        let ws = ws.read(cx);
        let has = |h: gpui_kit::FocusHandle| h.contains_focused(w, cx);
        if has(ws.refs.read(cx).focus_handle(cx)) {
            0
        } else if has(ws.right.read(cx).focus_handle(cx)) {
            2
        } else {
            1
        }
    })
    .unwrap()
}

#[gpui_kit::test]
fn tab_walks_refs_log_and_status_and_skips_a_folded_pane(cx: &mut gpui_kit::TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.focus_log");
    assert_eq!(pane_with_focus(cx, window, &ws), 1);
    run(cx, window, "palette.cycle_focus");
    assert_eq!(pane_with_focus(cx, window, &ws), 2);
    run(cx, window, "palette.cycle_focus");
    assert_eq!(pane_with_focus(cx, window, &ws), 0, "wraps to Refs");
    run(cx, window, "palette.cycle_focus_back");
    assert_eq!(pane_with_focus(cx, window, &ws), 2, "and back");
    // With the right pane folded away the walk is Refs and Log.
    run(cx, window, "palette.toggle_status_pane_collapsed");
    run(cx, window, "palette.focus_log");
    run(cx, window, "palette.cycle_focus");
    assert_eq!(pane_with_focus(cx, window, &ws), 0);
    run(cx, window, "palette.cycle_focus");
    assert_eq!(pane_with_focus(cx, window, &ws), 1);
}

#[gpui_kit::test]
fn open_link_in_message_asks_before_opening_and_says_when_there_is_none(
    cx: &mut gpui_kit::TestAppContext,
) {
    let repo = repo();
    std::fs::write(repo.root().join("l.txt"), "l\n").unwrap();
    repo.git(&["add", "l.txt"]);
    repo.git(&[
        "commit",
        "-q",
        "-m",
        "see https://example.com/one and (https://example.com/two).",
    ]);
    let head = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the commit selected", |cx| {
        ws.update(cx, |ws, cx| {
            ws.log.update(cx, |l, cx| l.select_oid(head, cx));
            ws.log.read(cx).selected_commit() == Some(head)
        })
    });
    run(cx, window, "palette.open_message_link");
    // Two addresses: a list first, then the question about the chosen one.
    assert_eq!(
        question_title(cx),
        gitpoulpi_i18n::msg::link_confirm::TITLE.get()
    );
    answer(cx, window, 1);
    let lines = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().lines.clone());
    assert!(
        lines.iter().any(|l| l == "https://example.com/two"),
        "{lines:?}"
    );
    answer(cx, window, 1);
    // A message without an address says so.
    ws.update(cx, |ws, cx| {
        ws.log
            .update(cx, |l, cx| l.select(l.selected_row() + 1, cx))
    });
    wait_until(cx, "another commit", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit() != Some(head))
    });
    run(cx, window, "palette.open_message_link");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::link_confirm::NONE.get()
    );
}

/// A web address typed in the commit message is a link in the Commit details pane, and its click asks
/// "Open this link?" with the address first, as the terminal UI's click does (the message is untrusted).
/// Real clicks along the description line until the link is hit.
///
/// Falsified: with the addresses left out of the marked-up message, no click asks (red).
#[gpui_kit::test]
fn a_click_on_a_web_address_in_the_message_asks_before_opening(cx: &mut gpui_kit::TestAppContext) {
    let repo = repo();
    std::fs::write(repo.root().join("l.txt"), "l\n").unwrap();
    repo.git(&["add", "l.txt"]);
    repo.git(&[
        "commit",
        "-q",
        "-m",
        "docs: link",
        "-m",
        "https://example.com/guide",
    ]);
    let head = Oid::from_hex(repo.git(&["rev-parse", "HEAD"]).trim()).unwrap();
    let (window, ws) = open(cx, &repo);
    wait_until(cx, "the commit selected", |cx| {
        ws.update(cx, |ws, cx| {
            ws.log.update(cx, |l, cx| l.select_oid(head, cx));
            ws.log.read(cx).selected_commit() == Some(head)
        })
    });
    crate::gesture_common::settle(cx, window);
    let line = crate::gesture_common::bounds(cx, window, "detail-description");
    let mut x = line.left() + gpui_kit::px(4.0);
    while x < line.right() && !dialog_open(cx, window) {
        let at = gpui_kit::point(x, line.top() + gpui_kit::px(8.0));
        crate::gesture_common::click_at(cx, window, at, Default::default());
        x += gpui_kit::px(8.0);
    }
    assert!(dialog_open(cx, window), "a click on the address asked");
    assert_eq!(
        question_title(cx),
        gitpoulpi_i18n::msg::link_confirm::TITLE.get()
    );
    let lines = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .unwrap()
        .read_with(cx, |q, _| q.spec().lines.clone());
    assert!(
        lines.iter().any(|l| l == "https://example.com/guide"),
        "{lines:?}"
    );
}

#[gpui_kit::test]
fn the_files_menu_row_opens_the_menu_of_the_selected_file(cx: &mut gpui_kit::TestAppContext) {
    let repo = repo();
    dirty(&repo);
    let (window, ws) = open(cx, &repo);
    run(cx, window, "palette.files_open_menu");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::desktop::SELECT_FILE.get()
    );
    wait_until(cx, "the change", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged) == 1
        })
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.select_file(
                "a.txt",
                gitpoulpi_desktop::ref_target::FileSide::Unstaged,
                cx,
            )
        })
    });
    run(cx, window, "palette.files_open_menu");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_some()));
}
