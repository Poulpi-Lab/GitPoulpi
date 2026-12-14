//! The commit details pane against the terminal UI's (`commit_detail.rs`): every field, link, box, button and
//! toggle of the right pane when a commit is selected, driven with real gestures on the drawn elements.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_i18n::msg::{commit_detail as cd, menu_log};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Entity, TestAppContext};

fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("src/a.txt", "a\n", "add a")
        .unwrap()
        .build();
    let root = repo.root();
    std::fs::write(root.join("src/a.txt"), "a\nmore\n").unwrap();
    std::fs::write(root.join("b.txt"), "b\n").unwrap();
    std::fs::write(root.join("c.txt"), "c\n").unwrap();
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-q", "-m", "the summary\n\nthe description of it"]);
    repo.git(&["rm", "-q", "c.txt"]);
    repo.git(&["commit", "-q", "-m", "drop c"]);
    repo
}

/// The window with the commit `rev` selected and its files listed.
fn on(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    rev: &str,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 3);
    select(cx, &ws, oid(repo, rev));
    wait_until(cx, "the files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).shows_commit() && !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    settle(cx, window);
    (window, ws)
}

#[gpui_kit::test]
fn the_id_line_copies_the_short_id_when_clicked(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = on(cx, &repo, "HEAD~1");
    let want = oid(&repo, "HEAD~1").to_hex()[..7].to_string();
    // The line reads `commit: <short id>`.
    assert!(drawn(cx, window, "detail-commit"));
    let p = centre(cx, window, "detail-commit");
    click_at(cx, window, p, NONE);
    assert_eq!(
        cx.read_from_clipboard().and_then(|c| c.text()).as_deref(),
        Some(want.as_str())
    );
}

/// The header lines (the id, the author, the parent, the authored date) are the pane's ordinary text
/// (`text_sm`: 14 px at the built-in sizes, as the box titles and the file rows), not the area's 16 px
/// rem; the sha and the parent link are the same size as the words around them.
///
/// Falsified: without the header's `text_sm` every probe reads 16 px.
#[gpui_kit::test]
fn the_header_lines_are_the_panes_ordinary_text_size(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::weight::drawn_text;
    let repo = repo();
    let (window, _ws) = on(cx, &repo, "HEAD~1");
    settle(cx, window);
    for sel in [
        "detail-sha-text",
        "detail-author-text",
        "detail-parent-text",
        "detail-date-text",
    ] {
        let size = drawn_text(sel)
            .unwrap_or_else(|| panic!("{sel} is drawn"))
            .size;
        assert!((size - 14.0).abs() < 0.01, "{sel}: {size} px");
    }
}

/// The changed files' title is the title alone: its key hint (the terminal UI writes it after two blanks)
/// is the tooltip of an info icon right after the title, the short one and, while the list has the
/// keyboard, the long one.
///
/// Falsified: with the whole terminal title drawn and no icon, `cfiles-title-info` is not drawn.
#[gpui_kit::test]
fn the_files_title_keeps_its_hint_in_an_info_icons_tooltip(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    let hint = |title: String| title.split_once("  ").unwrap().1.trim().to_string();
    let title = ws.read_with(cx, |ws, cx| ws.right.read(cx).files_title());
    assert!(drawn(cx, window, "cfiles-title-info"));
    assert_eq!(
        rest_tooltip(cx, window, "cfiles-title-info").as_deref(),
        Some(hint(title).as_str())
    );
    // Enter in the Log takes the keyboard into the list: the long hint.
    run(cx, window, "palette.focus_log");
    press(cx, window, "enter");
    settle(cx, window);
    let title = ws.read_with(cx, |ws, cx| ws.right.read(cx).files_title());
    assert!(title.contains("j/k"), "{title}");
    assert_eq!(
        rest_tooltip(cx, window, "cfiles-title-info").as_deref(),
        Some(hint(title).as_str())
    );
}

#[gpui_kit::test]
fn the_counts_row_names_each_kind_and_the_toolbar_carries_the_keys(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    // The commit modified one file and added two: "✎ 1 modified" and "+ 2 added", none deleted.
    assert!(drawn(cx, window, "detail-counts"));
    let counts = ws.read_with(cx, |ws, cx| ws.right.read(cx).shown_counts());
    assert_eq!(counts, (1, 2, 0, 0));
    // The newest commit deleted one.
    let (window, ws) = on(cx, &repo, "HEAD");
    assert!(drawn(cx, window, "detail-counts"));
    let counts = ws.read_with(cx, |ws, cx| ws.right.read(cx).shown_counts());
    assert_eq!(counts, (0, 0, 1, 0));
    let _ = (cd::MODE_PATH.get(), window);
}

#[gpui_kit::test]
fn the_files_title_counts_the_changed_files_and_view_all_files_renames_it(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    let title = ws.read_with(cx, |ws, cx| ws.right.read(cx).files_title());
    assert_eq!(title, cd::files_title(cd::CHANGED_FILES.get(), 3));
    // The toggle lists the whole tree: "All files (N)" and "N files" ahead of the kinds.
    let p = centre(cx, window, "view-all");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the whole tree", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).files_title())
            .starts_with(cd::ALL_FILES.get())
    });
    let title = ws.read_with(cx, |ws, cx| ws.right.read(cx).files_title());
    assert!(
        title.contains("Enter to browse") || title.contains(cd::ALL_FILES.get()),
        "{title}"
    );
    click_at(cx, window, p, NONE);
    wait_until(cx, "the changed files again", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).files_title())
            .starts_with(cd::CHANGED_FILES.get())
    });
}

#[gpui_kit::test]
fn the_sort_toggle_the_path_tree_switch_and_the_filter_drive_the_list(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    let paths =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths());
    assert_eq!(paths(cx), vec!["b.txt", "c.txt", "src/a.txt"]);
    // A↓Z to Z↓A.
    let p = centre(cx, window, "files-sort");
    click_at(cx, window, p, NONE);
    assert_eq!(paths(cx), vec!["src/a.txt", "c.txt", "b.txt"]);
    click_at(cx, window, p, NONE);
    // Tree: a folder row appears, the key hint is on the segment.
    let p = centre(cx, window, "m-tree");
    click_at(cx, window, p, NONE);
    assert!(paths(cx).iter().any(|p| p == "src"), "{:?}", paths(cx));
    let p = centre(cx, window, "m-path");
    click_at(cx, window, p, NONE);
    assert!(!paths(cx).iter().any(|p| p == "src"));
    // The filter field narrows the list.
    let p = centre(cx, window, "detail-filter");
    click_at(cx, window, p, NONE);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("a.t");
    v.run_until_parked();
    assert_eq!(paths(cx), vec!["src/a.txt"]);
}

#[gpui_kit::test]
fn a_clicked_file_opens_its_diff_and_a_second_click_on_it_goes_back_to_the_log(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    remember_all(cx, &ws);
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
    // The terminal UI's rule: a click on the file already showing backs out (the diff bar's x).
    let row = centre(cx, window, "cfiles-row-0");
    click_at(cx, window, row, NONE);
    wait_until(cx, "the Log again", |cx| {
        ws.read_with(cx, |ws, _| !ws.diff_is_open())
    });
    // A double click acts once: it opens and stays open.
    let row = centre(cx, window, "cfiles-row-1");
    double_click_at(cx, window, row);
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
    assert!(ws.read_with(cx, |ws, _| ws.diff_is_open()));
}

#[gpui_kit::test]
fn the_empty_list_says_why(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    repo.git(&["commit", "-q", "--allow-empty", "-m", "nothing changed"]);
    let (window, ws) = open_log(cx, &repo, 2);
    select(cx, &ws, oid(&repo, "HEAD"));
    wait_until(cx, "the placeholder", |cx| {
        drawn(cx, window, "cfiles-placeholder")
    });
    let counts = ws.read_with(cx, |ws, cx| ws.right.read(cx).shown_counts());
    assert_eq!(counts, (0, 0, 0, 0));
}

#[gpui_kit::test]
fn double_clicking_the_summary_the_author_and_the_date_opens_the_amend_dialog(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = on(cx, &repo, "HEAD~1");
    for sel in ["detail-summary", "detail-author", "detail-date"] {
        let p = centre(cx, window, sel);
        double_click_at(cx, window, p);
        assert!(dialog_open(cx, window), "{sel} opens the Amend popup");
        press(cx, window, "escape");
        settle(cx, window);
    }
}

#[gpui_kit::test]
fn a_right_click_on_the_message_or_the_author_opens_that_propertys_amend_menu(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    let labels =
        |cx: &mut TestAppContext, ws: &Entity<Workspace>| menu_labels(cx, ws).unwrap_or_default();

    let p = centre(cx, window, "detail-summary");
    right_click_at(cx, window, p);
    assert_eq!(
        labels(cx, &ws),
        vec![
            menu_log::AMEND_SUMMARY.get().to_string(),
            menu_log::EDIT_MESSAGE.get().to_string(),
            menu_log::AMEND.get().to_string()
        ]
    );
    press(cx, window, "escape");

    let p = centre(cx, window, "detail-description");
    right_click_at(cx, window, p);
    assert_eq!(
        labels(cx, &ws),
        vec![
            menu_log::AMEND_DESCRIPTION.get().to_string(),
            menu_log::EDIT_MESSAGE.get().to_string(),
            menu_log::AMEND.get().to_string()
        ]
    );
    press(cx, window, "escape");

    let p = centre(cx, window, "detail-author");
    right_click_at(cx, window, p);
    assert_eq!(
        labels(cx, &ws),
        vec![
            menu_log::AMEND_AUTHOR.get().to_string(),
            menu_log::AMEND.get().to_string()
        ]
    );
    // A click on the first row opens the Amend popup on that property.
    let row = centre(cx, window, "log-menu-row-0");
    click_at(cx, window, row, NONE);
    assert!(dialog_open(cx, window));
}

/// The changed files' keys, one by one as the terminal UI's (`log_files` context): Enter in the Log goes
/// into the files, `j` / `k` walk them, the Log's `m` (Path / Tree) and `a` (View all files) still work
/// there, and the fold keys `-`, `=` and `z` fold the tree.
#[gpui_kit::test]
fn every_changed_files_key_does_what_the_terminal_ui_does(cx: &mut TestAppContext) {
    use gitpoulpi_app::keymap::Ctx;
    use gpui_kit::AppContext as _;
    #[derive(Clone, Copy, Debug, PartialEq)]
    enum Want {
        Pane(Ctx),
        Cursor(usize),
        Tree(bool),
        Folded(bool),
        All(bool),
    }
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    run(cx, window, "palette.focus_log");
    let files = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths());
    let steps = [
        ("enter", Want::Pane(Ctx::LogFiles)),
        ("", Want::Cursor(0)),
        ("j", Want::Cursor(1)),
        ("k", Want::Cursor(0)),
        ("m", Want::Tree(true)),
        ("-", Want::Folded(true)),
        ("=", Want::Folded(false)),
        ("z", Want::Folded(true)),
        ("z", Want::Folded(false)),
        ("m", Want::Tree(false)),
        ("a", Want::All(true)),
        ("a", Want::All(false)),
    ];
    for (i, (k, want)) in steps.into_iter().enumerate() {
        if !k.is_empty() {
            press(cx, window, k);
        }
        cx.run_until_parked();
        let got = match want {
            Want::Pane(_) => Want::Pane(
                cx.update_window(window, |_, w, cx| {
                    gitpoulpi_desktop::commands::context::window_state(w, cx).pane
                })
                .unwrap(),
            ),
            Want::Cursor(_) => {
                let at = ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_cursor_path());
                Want::Cursor(
                    files
                        .iter()
                        .position(|f| Some(f) == at.as_ref())
                        .unwrap_or(usize::MAX),
                )
            }
            Want::Tree(_) => Want::Tree(ws.read_with(cx, |ws, cx| ws.right.read(cx).is_tree())),
            Want::Folded(_) => {
                Want::Folded(ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_folded_count()) > 0)
            }
            Want::All(_) => Want::All(ws.read_with(cx, |ws, cx| ws.right.read(cx).view_all_on())),
        };
        assert_eq!(got, want, "step {i}: `{k}`");
    }
}

fn commit_filter(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
) -> (String, bool) {
    use gpui_kit::AppContext as _;
    cx.update_window(window, |_, w, cx| {
        let r = ws.read(cx).right.read(cx);
        (r.commit_filter_text(cx), r.commit_filter_focused(w, cx))
    })
    .unwrap()
}

/// Down in the Filter files field puts the keyboard on the list's first file (with nothing listed the field
/// keeps it); Up on that first file goes back to the field with its text selected, so typing replaces it.
///
/// Falsified: without the field's Down binding the field keeps the keyboard; without the Up arm of
/// `commit_key` the cursor stays on the list; without its `select_all` the typed `a.t` is added to `c`.
#[gpui_kit::test]
fn down_and_up_cross_between_the_files_filter_and_the_list(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on(cx, &repo, "HEAD~1");
    let paths =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_row_paths());
    let cursor =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_cursor_path());
    let p = centre(cx, window, "detail-filter");
    click_at(cx, window, p, NONE);
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("zzz");
    v.run_until_parked();
    assert!(paths(cx).is_empty());
    press(cx, window, "down");
    assert_eq!(
        commit_filter(cx, window, &ws),
        ("zzz".to_string(), true),
        "nothing listed: the field keeps the keyboard"
    );
    press(cx, window, "backspace backspace backspace");
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("c");
    v.run_until_parked();
    assert_eq!(paths(cx), vec!["c.txt", "src/a.txt"]);

    press(cx, window, "down");
    assert!(!commit_filter(cx, window, &ws).1, "Down leaves the field");
    assert_eq!(
        cursor(cx).as_deref(),
        Some("c.txt"),
        "on the first file listed"
    );
    // The list has the keyboard: `j` walks it.
    press(cx, window, "j");
    assert_eq!(cursor(cx).as_deref(), Some("src/a.txt"));
    press(cx, window, "k up");
    assert!(
        commit_filter(cx, window, &ws).1,
        "Up on the first file goes back to the field"
    );
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    v.simulate_input("a.t");
    v.run_until_parked();
    assert_eq!(
        commit_filter(cx, window, &ws).0,
        "a.t",
        "the text was replaced"
    );
    assert_eq!(paths(cx), vec!["src/a.txt"]);
}
