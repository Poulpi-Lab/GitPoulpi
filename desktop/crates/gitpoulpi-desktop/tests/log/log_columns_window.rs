//! Headless tests of the Log's columns and filters: picking a column and moving, sizing, fitting and
//! scrolling it by keyboard, showing and hiding columns, the author filter, the tint-free Mermaid copy, on
//! the real main window with a fixture repository and a temporary config directory.

use crate::commit_ops_common;

use std::path::Path;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::log_table::LogColumn as C;
use gitpoulpi_core::domain::Oid;
use gitpoulpi_desktop::commands::picker;
use gitpoulpi_i18n::msg;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AppContext as _, TestAppContext};

/// main: initial, add a (Ada), add b (Zed), add c (Ada).
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .build();
    for (file, who) in [
        ("b.txt", "Zed <zed@example.org>"),
        ("c.txt", "Ada <ada@example.org>"),
    ] {
        std::fs::write(repo.root().join(file), "x\n").unwrap();
        repo.git(&["add", "--", file]);
        repo.git(&[
            "commit",
            "-q",
            "-m",
            &format!("add {file}"),
            "--author",
            who,
        ]);
    }
    repo
}

fn open_log_in(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    prefs: &Path,
) -> (
    gpui_kit::AnyWindowHandle,
    gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) {
    let (window, ws) = open(cx, repo.root(), prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 4
    });
    run(cx, window, "palette.focus_log");
    (window, ws)
}

fn shown(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
) -> Vec<C> {
    ws.read_with(cx, |ws, cx| ws.log.read(cx).shown_columns())
}

fn desktop_toml(prefs: &Path) -> String {
    std::fs::read_to_string(prefs.join("desktop.toml")).unwrap_or_default()
}

#[gpui_kit::test]
fn shift_c_picks_a_column_and_the_keys_move_size_and_fit_it(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open_log_in(cx, &repo, prefs.path());
    let picked =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).picked_column());
    assert_eq!(
        shown(cx, &ws),
        [C::Ref, C::Graph, C::Message, C::Author, C::Date, C::Sha]
    );
    press(cx, window, "shift-c");
    assert_eq!(picked(cx), Some(C::Ref));
    assert_eq!(notice(cx, &ws), msg::log_table::column_picked("Ref"));
    // Tab and Shift+Tab walk the shown columns.
    press(cx, window, "tab");
    assert_eq!(picked(cx), Some(C::Graph));
    press(cx, window, "tab");
    press(cx, window, "shift-tab");
    assert_eq!(picked(cx), Some(C::Graph));
    // `>` moves Graph right, past Message; the order is kept.
    press(cx, window, ">");
    assert_eq!(
        shown(cx, &ws),
        [C::Ref, C::Message, C::Graph, C::Author, C::Date, C::Sha]
    );
    assert_eq!(notice(cx, &ws), msg::log_table::column_moved_right("Graph"));
    assert!(desktop_toml(prefs.path()).contains("log_columns_order"));
    press(cx, window, "<");
    assert_eq!(
        shown(cx, &ws),
        [C::Ref, C::Graph, C::Message, C::Author, C::Date, C::Sha]
    );
    // `]` and `[` size the picked column by a step and keep it.
    let width = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).column_layout().graph_w)
    };
    // The shared default widths (the fit of Date, SHA and Author to their content would squeeze this narrow
    // test pane, and the drawn width starts every step).
    press(cx, window, "0");
    let before = width(cx);
    press(cx, window, "]");
    let wider = width(cx);
    assert!(wider > before, "wider: {before} -> {wider}");
    press(cx, window, "[");
    assert!(width(cx) < wider);
    // `=` fits it to what it holds.
    press(cx, window, "=");
    assert!(notice(cx, &ws).contains("fitted"), "{}", notice(cx, &ws));
    // Message takes what the others leave.
    press(cx, window, "tab");
    assert_eq!(picked(cx), Some(C::Message));
    press(cx, window, "]");
    assert_eq!(notice(cx, &ws), msg::log_table::COLUMN_FIT_MESSAGE.get());
    // `0` puts every width back, Esc leaves the mode.
    press(cx, window, "0");
    assert_eq!(notice(cx, &ws), msg::log_table::COLUMN_WIDTH_RESET.get());
    press(cx, window, "escape");
    assert_eq!(picked(cx), None);
    // Out of the mode the same keys are not the column keys.
    press(cx, window, "<");
    assert_eq!(
        shown(cx, &ws),
        [C::Ref, C::Graph, C::Message, C::Author, C::Date, C::Sha]
    );
}

#[gpui_kit::test]
fn a_column_can_be_hidden_and_shown_and_the_choice_is_kept(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open_log_in(cx, &repo, prefs.path());
    run(cx, window, "palette.toggle_column_date");
    assert_eq!(
        shown(cx, &ws),
        [C::Ref, C::Graph, C::Message, C::Author, C::Sha]
    );
    assert_eq!(notice(cx, &ws), "Date column hidden");
    let file = desktop_toml(prefs.path());
    assert!(
        file.contains("log_columns_hidden") && file.contains("date"),
        "{file}"
    );
    // Message cannot go.
    run(cx, window, "palette.toggle_column_message");
    assert!(shown(cx, &ws).contains(&C::Message));
    run(cx, window, "palette.toggle_column_date");
    assert!(shown(cx, &ws).contains(&C::Date));
    // The chooser lists every drawn column with its state and keeps itself open on a toggle.
    run(cx, window, "palette.log_column_chooser");
    let labels = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_labels());
    assert!(labels.iter().any(|l| l == "[x] Author"), "{labels:?}");
    // Ref, Graph, then Author: the dimmed Message row is stepped over. Space flips the box.
    for _ in 0..3 {
        cx.update_window(window, |_, w, _| w.refresh()).ok();
        cx.run_until_parked();
    }
    press(cx, window, "down");
    press(cx, window, "down");
    press(cx, window, "space");
    assert!(!shown(cx, &ws).contains(&C::Author));
    assert!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_open()),
        "it stays open"
    );
    let labels = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_labels());
    assert!(labels.iter().any(|l| l == "[ ] Author"), "{labels:?}");
    press(cx, window, "escape");
    assert!(!ws.read_with(cx, |ws, cx| ws.log.read(cx).column_chooser_open()));
}

#[gpui_kit::test]
fn the_layout_key_switches_to_scroll_and_the_scroll_keys_need_it(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open_log_in(cx, &repo, prefs.path());
    // In the fit layout there is nothing to scroll.
    run(cx, window, "log.scroll_right");
    assert_eq!(notice(cx, &ws), msg::log_table::COLUMNS_FIT_PANE.get());
    press(cx, window, "shift-c");
    press(cx, window, "s");
    assert_eq!(notice(cx, &ws), msg::log_table::LAYOUT_NOW_SCROLL.get());
    assert!(desktop_toml(prefs.path()).contains("scroll"));
    // Widen a column far past the pane: the row now scrolls.
    for _ in 0..40 {
        press(cx, window, "]");
    }
    run(cx, window, "log.scroll_right");
    assert_ne!(notice(cx, &ws), msg::log_table::COLUMNS_FIT_PANE.get());
    press(cx, window, "s");
    assert_eq!(notice(cx, &ws), msg::log_table::LAYOUT_NOW_FIT.get());
}

#[gpui_kit::test]
fn shift_a_filters_the_log_by_author_dims_the_rest_and_keeps_the_choice(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open_log_in(cx, &repo, prefs.path());
    let on =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).author_filter_on());
    let hits =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).match_rows().len());
    assert!(!on(cx));
    press(cx, window, "shift-a");
    let list = cx
        .update(|cx| picker::current(cx))
        .expect("the author list");
    let labels: Vec<String> = list.read_with(cx, |p, _| {
        p.rows().iter().map(|r| r.label.to_string()).collect()
    });
    assert_eq!(labels[0], msg::author_filter::CLEAR.get());
    assert!(
        labels.iter().any(|l| l.contains("zed@example.org")),
        "{labels:?}"
    );
    cx.update_window(window, |_, w, cx| {
        list.update(cx, |p, cx| p.set_query("zed", w, cx));
        list.update(cx, |p, cx| p.confirm(w, cx));
    })
    .unwrap();
    cx.run_until_parked();
    assert!(on(cx));
    assert_eq!(hits(cx), 1, "Zed made one commit");
    assert_eq!(notice(cx, &ws), msg::author_filter::status_on(1));
    // The list came back for another author; the filter is on disk.
    assert!(cx.update(|cx| picker::current(cx)).is_some());
    let saved = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(repo.root()),
    )
    .unwrap();
    assert_eq!(saved.log_author_filter, ["zed@example.org"]);
    cx.update_window(window, |_, w, cx| {
        use gpui_kit::component::WindowExt as _;
        w.close_dialog(cx)
    })
    .unwrap();
    cx.run_until_parked();
    // Clearing from the palette drops it.
    run(cx, window, "palette.clear_author_filter");
    assert!(!on(cx));
    assert_eq!(hits(cx), 0);
    assert_eq!(notice(cx, &ws), msg::author_filter::STATUS_CLEARED.get());
    run(cx, window, "palette.clear_author_filter");
    assert_eq!(notice(cx, &ws), msg::author_filter::STATUS_NONE.get());
}

/// The terminal UI's popup: Commits, Detail and Direction dropdowns, the fence box, a live preview of the
/// exact text, Copy and Close. A click on the fence box changes the preview and is remembered; Copy copies
/// what the preview shows.
///
/// Falsified: with the old dialog (no form) the title and the fields are missing; without the edit hook
/// on the check box the preview keeps the old text.
#[gpui_kit::test]
fn shift_y_copies_the_selected_commits_as_a_mermaid_git_graph(cx: &mut TestAppContext) {
    use crate::gesture_common::{centre, click_at};
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open_log_in(cx, &repo, prefs.path());
    let head = oid(&repo, "HEAD");
    let parent = oid(&repo, "HEAD~1");
    select(cx, &ws, head);
    click_row(cx, &ws, window, parent, CTRL);
    press(cx, window, "shift-y");
    let form = cx
        .update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .expect("the Copy as Mermaid gitGraph form");
    let spec = form.read_with(cx, |f, _| f.spec().clone());
    assert_eq!(spec.title, msg::mermaid::TITLE.get());
    assert_eq!(spec.fields.len(), 4, "Commits, Detail, Direction, fence");
    assert_eq!(spec.submit, msg::mermaid::COPY_BUTTON.get());
    assert_eq!(spec.cancel, msg::mermaid::CLOSE_BUTTON.get());
    let v = form.read_with(cx, |f, cx| f.values(cx));
    assert_eq!(
        v.text(0),
        "selection",
        "two selected commits: the selection"
    );
    assert_eq!(v.text(1), "refs");
    assert_eq!(v.text(2), "lr");
    // The terminal UI's label column: Commits, Detail and Direction left of their dropdowns.
    for ix in 0..3 {
        crate::gesture_common::assert_label_beside(cx, window, ix, true);
    }
    // Copy comes first, as the terminal UI draws it.
    let (copy, close) = (
        centre(cx, window, "form-submit"),
        centre(cx, window, "form-cancel"),
    );
    assert!(copy.x < close.x, "Copy left of Close: {copy:?} {close:?}");
    let before = preview_of(cx);
    assert!(before.contains("gitGraph"), "{before}");
    assert!(!before.contains("```mermaid"), "{before}");
    // The fence box, clicked where it is drawn.
    let at = centre(cx, window, "form-check-3");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    cx.run_until_parked();
    let after = preview_of(cx);
    assert!(
        after.starts_with("```mermaid"),
        "the preview follows: {after}"
    );
    let saved = std::fs::read_to_string(prefs.path().join("config.toml")).unwrap_or_default();
    assert!(
        saved.contains("mermaid_fence = true"),
        "remembered: {saved}"
    );
    // Copy copies the preview.
    let at = centre(cx, window, "form-submit");
    click_at(cx, window, at, gpui_kit::Modifiers::default());
    cx.run_until_parked();
    let copied = cx
        .read_from_clipboard()
        .and_then(|c| c.text())
        .unwrap_or_default();
    assert_eq!(copied, after);
    assert!(notice(cx, &ws).starts_with("copied"), "{}", notice(cx, &ws));
    assert!(!dialog_open(cx, window));
    let _: Oid = head;
}

fn preview_of(cx: &mut TestAppContext) -> String {
    cx.update(|cx| gitpoulpi_desktop::panels::log::mermaid_preview(cx))
        .expect("the preview")
}

#[gpui_kit::test]
fn the_log_files_keys_fold_the_commits_folders_in_tree_mode(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("d/e/x.txt", "x\n", "add x")
        .unwrap()
        .commit_file("d/y.txt", "y\n", "add y")
        .unwrap()
        .build();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    select(cx, &ws, oid_of_head(&repo));
    run(cx, window, "log.toggle_file_mode");
    let files =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_file_paths());
    wait_until(cx, "the files", |cx| !files(cx).is_empty());
    run(cx, window, "log_files.collapse_all_folders");
    assert!(ws.read_with(cx, |ws, cx| ws.right.read(cx).commit_folded_count()) > 0);
    assert!(files(cx).is_empty(), "every file is under a folded folder");
    run(cx, window, "log_files.expand_all");
    assert!(!files(cx).is_empty());
    run(cx, window, "log_files.collapse_all");
    assert!(files(cx).is_empty());
    run(cx, window, "log_files.collapse_all");
    assert!(!files(cx).is_empty(), "z unfolds when some are folded");
}
