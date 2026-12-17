//! Headless tests of the `Ctrl+N` commands: About, the Update panel, graph row tints, the Select Tab
//! list and the keys that size the panes, the Refs sections and the commit message block. Each runs on
//! the real main window with a fixture repository and a temporary config directory.

use crate::commit_ops_common;

use std::path::Path;

use commit_ops_common::*;
use gitpoulpi_desktop::prefs::PrefsStore;
use gitpoulpi_i18n::msg;
use gpui_kit::{AppContext as _, TestAppContext};

fn open_in(cx: &mut TestAppContext, prefs: &Path) -> (Opened, gitpoulpi_testkit::FixtureRepo) {
    let repo = repo_with_side();
    let opened = open(cx, repo.root(), prefs);
    let ws = opened.1.clone();
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, opened.0, "palette.focus_log");
    (opened, repo)
}

#[gpui_kit::test]
fn ctrl_n_a_opens_about_and_its_close_answer_closes_it(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let ((window, _ws), _repo) = open_in(cx, prefs.path());
    press(cx, window, "ctrl-n a");
    assert!(dialog_open(cx, window), "Ctrl+N a opens About");
    let about = cx
        .update(|cx| gitpoulpi_desktop::info::current(cx))
        .expect("the About window");
    assert_eq!(
        about.read_with(cx, |v, _| v.mode()),
        gitpoulpi_desktop::info::Mode::Facts
    );
    // The terminal UI's Esc closes it.
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    // The palette row is the same window.
    run(cx, window, "nav_prefix.about");
    assert!(dialog_open(cx, window));
}

#[gpui_kit::test]
fn ctrl_n_u_opens_the_update_panel_and_its_palette_twin_reuses_it(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let ((window, _ws), _repo) = open_in(cx, prefs.path());
    press(cx, window, "ctrl-n u");
    assert!(dialog_open(cx, window), "Ctrl+N u opens the panel");
    let panel = cx
        .update(|cx| gitpoulpi_desktop::updates::panel::current(cx))
        .expect("the Update panel");
    // Close is always there; what else depends on how this build was installed (see `updates_window`).
    let acts = panel.read_with(cx, |p, _| p.buttons());
    assert!(acts
        .iter()
        .any(|(a, _)| *a == gitpoulpi_desktop::updates::model::Act::Close));
    // The terminal UI's buttons name no key (its hint line does): no `[u]` chip on any of them.
    // Falsified: with `act.key()` back on the buttons, Close shows its key.
    crate::gesture_common::settle(cx, window);
    for (a, _) in &acts {
        let sel = format!("chip-key-{}", a.key());
        assert!(
            !crate::gesture_common::drawn(cx, window, &sel),
            "{a:?} shows its key"
        );
    }
    run(cx, window, "nav_prefix.updates");
    assert!(dialog_open(cx, window));
    press(cx, window, "q");
    assert!(!dialog_open(cx, window), "q closes it");
}

#[gpui_kit::test]
fn the_tint_key_flips_the_setting_and_the_status_line_says_which(cx: &mut TestAppContext) {
    use gitpoulpi_config::GraphLaneBackground as B;
    let prefs = tempfile::tempdir().unwrap();
    let ((window, ws), _repo) = open_in(cx, prefs.path());
    let now =
        |cx: &mut TestAppContext| cx.update(|cx| PrefsStore::get(cx).ui().graph_lane_background);
    assert_eq!(now(cx), B::Off);
    press(cx, window, "ctrl-n shift-y");
    assert_eq!(now(cx), B::RowTint);
    assert_eq!(
        notice(cx, &ws),
        "ui.graph_lane_background = row_tint",
        "the TUI's wording"
    );
    // On disk, so the next start has it too.
    let file = std::fs::read_to_string(prefs.path().join("desktop.toml")).unwrap();
    assert!(file.contains("row_tint"), "{file}");
    run(cx, window, "palette.toggle_graph_row_tints");
    assert_eq!(now(cx), B::Off);
    // In the Log, Shift+Y alone is not this command.
    press(cx, window, "shift-y");
    assert_eq!(now(cx), B::Off);
}

#[gpui_kit::test]
fn the_section_keys_grow_and_shrink_the_active_refs_section_and_keep_it(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    // A second open section (TAGS) for LOCAL to take its row from: the open sections fill the pane.
    let repo = repo_with_side();
    repo.git(&["tag", "v1"]);
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the TAGS section", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .shown_sections()
                .contains(&gitpoulpi_desktop::panels::refs::SectionKind::Tags)
        })
    });
    run(cx, window, "palette.focus_log");
    let session = ws.read_with(cx, |ws, _| ws.backend().session().to_string());
    let heights = |session: &str| gitpoulpi_link::session_store::layout(session).sidebar_heights;
    assert!(heights(&session).iter().all(|h| *h == 0));
    press(cx, window, "ctrl-n =");
    let after = heights(&session);
    assert!(after.iter().any(|h| *h > 2), "{after:?}");
    let rows = *after.iter().find(|h| **h > 2).unwrap() - 2;
    assert!(
        notice(cx, &ws).contains(&rows.to_string()),
        "{}",
        notice(cx, &ws)
    );
    // Drawn at the pane's own height (the prefix's hint shortened it), then one row less.
    let draw = |cx: &mut TestAppContext| {
        for _ in 0..3 {
            cx.update_window(window, |_, w, cx| {
                w.refresh();
                w.draw(cx).clear(cx);
            })
            .ok();
            cx.run_until_parked();
        }
    };
    let shown = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .section_rows_shown(gitpoulpi_desktop::panels::refs::SectionKind::Local)
        })
    };
    draw(cx);
    let before = shown(cx);
    run(cx, window, "nav_prefix.shrink_section");
    draw(cx);
    assert_eq!(shown(cx), before - 1);
    let shrunk = *heights(&session).iter().find(|h| **h > 2).unwrap() - 2;
    assert_eq!(shrunk, before - 1, "and kept");
    // The palette's reset gives every section its automatic height back.
    run(cx, window, "palette.reset_refs_section_sizes");
    assert!(heights(&session).iter().all(|h| *h == 0));
}

/// The message block's bottom border is a splitter, as the terminal UI's `CommitMessageBoundary`: a real
/// drag of it down gives the block more rows, up fewer, and the release keeps the height in the session's
/// layout.
///
/// Falsified: the border's press starting no drag (red).
#[gpui_kit::test]
fn dragging_the_message_border_resizes_the_block_and_keeps_its_height(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, drag, settle};
    let prefs = tempfile::tempdir().unwrap();
    let ((window, ws), repo) = open_in(cx, prefs.path());
    let session = ws.read_with(cx, |ws, _| ws.backend().session().to_string());
    let rows =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).message_rows());
    select(cx, &ws, oid_of_head(&repo));
    wait_until(cx, "the commit details", |cx| {
        ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_commit())
    });
    settle(cx, window);
    assert_eq!(rows(cx), 0, "automatic at first");
    let block = bounds(cx, window, "detail-message");
    let grip = bounds(cx, window, "detail-message-split").center();
    let line = gitpoulpi_desktop::zoom::scale(18.0);
    // Down to six rows below the block's top.
    let to = gpui_kit::point(grip.x, block.top() + gpui_kit::px(6.0 * line));
    drag(cx, window, grip, to);
    assert_eq!(rows(cx), 6);
    assert!(!ws.read_with(cx, |ws, cx| ws.right.read(cx).is_dragging_message()));
    assert_eq!(
        gitpoulpi_link::session_store::layout(&session).commit_message_rows,
        6
    );
    settle(cx, window);
    let block = bounds(cx, window, "detail-message");
    assert!(
        (block.size.height.as_f32() - 6.0 * line).abs() < 1.5,
        "{block:?}"
    );
    // Up to two rows.
    let grip = bounds(cx, window, "detail-message-split").center();
    let to = gpui_kit::point(grip.x, block.top() + gpui_kit::px(2.0 * line));
    drag(cx, window, grip, to);
    assert_eq!(rows(cx), 2);
}

#[gpui_kit::test]
fn the_message_keys_need_a_commit_then_grow_and_shrink_its_block(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let ((window, ws), repo) = open_in(cx, prefs.path());
    let session = ws.read_with(cx, |ws, _| ws.backend().session().to_string());
    let rows =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).message_rows());
    // The WIP row is not a commit: with changes in the working tree the top row is the WIP row.
    std::fs::write(repo.root().join("wip.txt"), "wip\n").unwrap();
    wait_until(cx, "the WIP row", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 6
    });
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(0, cx)));
    cx.run_until_parked();
    press(cx, window, "ctrl-n ]");
    assert_eq!(notice(cx, &ws), msg::input::SELECT_COMMIT_RESIZE.get());
    assert_eq!(rows(cx), 0);
    select(cx, &ws, oid_of_head(&repo));
    press(cx, window, "ctrl-n ]");
    let grown = rows(cx);
    assert!(grown > 1, "{grown}");
    assert_eq!(
        gitpoulpi_link::session_store::layout(&session).commit_message_rows,
        grown
    );
    run(cx, window, "nav_prefix.shrink_message");
    assert_eq!(rows(cx), grown - 1);
    run(cx, window, "palette.reset_commit_message_size");
    assert_eq!(rows(cx), 0);
}

#[gpui_kit::test]
fn the_pane_keys_move_the_edges_and_keep_the_widths(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let ((window, ws), _repo) = open_in(cx, prefs.path());
    let widths = |cx: &mut TestAppContext| {
        let l = cx.update(|cx| PrefsStore::get(cx).layout());
        (l.left_width, l.right_width)
    };
    // Draw the panes once so they report their sizes.
    cx.update_window(window, |_, w, _| w.refresh()).unwrap();
    cx.run_until_parked();
    let (left, right) = widths(cx);
    press(cx, window, "ctrl-n right");
    let (left2, right2) = widths(cx);
    assert!(left2 > left, "Refs wider: {left} -> {left2}");
    assert_eq!(right2, right);
    assert!(notice(cx, &ws).contains('%'), "{}", notice(cx, &ws));
    run(cx, window, "nav_prefix.refs_narrower");
    assert_eq!(widths(cx).0, left);
    press(cx, window, "ctrl-n shift-left");
    assert!(widths(cx).1 > right, "Status wider");
    run(cx, window, "nav_prefix.status_narrower");
    assert_eq!(widths(cx).1, right);
}

#[gpui_kit::test]
fn ctrl_n_tab_opens_the_tab_list(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let ((window, _ws), _repo) = open_in(cx, prefs.path());
    press(cx, window, "ctrl-n tab");
    assert!(dialog_open(cx, window), "the searchable list of the tabs");
}
