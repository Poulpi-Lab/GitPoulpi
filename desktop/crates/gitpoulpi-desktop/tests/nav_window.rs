//! Headless tests of the `Ctrl+N` commands: About, the Update panel, graph row tints, the Select Tab
//! list and the keys that size the panes, the Refs sections and the commit message block. Each runs on
//! the real main window with a fixture repository and a temporary config directory.

mod commit_ops_common;

use std::path::Path;

use commit_ops_common::*;
use gitpoulpi_desktop::dialogs;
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

fn question(cx: &mut TestAppContext) -> gitpoulpi_desktop::dialogs::Spec {
    cx.update(|cx| dialogs::current(cx))
        .expect("a question is open")
        .read_with(cx, |q, _| q.spec().clone())
}

#[gpui_kit::test]
fn ctrl_n_a_opens_about_and_its_close_answer_closes_it(cx: &mut TestAppContext) {
    let prefs = tempfile::tempdir().unwrap();
    let ((window, _ws), _repo) = open_in(cx, prefs.path());
    press(cx, window, "ctrl-n a");
    assert!(dialog_open(cx, window), "Ctrl+N a opens About");
    let spec = question(cx);
    assert_eq!(spec.title, msg::about::TITLE.get());
    let text = spec.lines.join("\n");
    assert!(
        text.contains(&msg::about::version(env!("CARGO_PKG_VERSION"))),
        "{text}"
    );
    assert!(text.contains(&msg::about::license("MIT")), "{text}");
    // The last answer closes it; the two before open the addresses.
    assert_eq!(spec.choices.len(), 3);
    answer(cx, window, 2);
    assert!(!dialog_open(cx, window));
    // The palette row is the same window.
    run(cx, window, "nav_prefix.about");
    assert!(dialog_open(cx, window));
}

#[gpui_kit::test]
fn ctrl_n_u_shows_the_update_panel_with_what_the_last_check_knew(cx: &mut TestAppContext) {
    use gitpoulpi_hosting::updates::{Release, UpdateState};
    let prefs = tempfile::tempdir().unwrap();
    let ((window, _ws), _repo) = open_in(cx, prefs.path());
    press(cx, window, "ctrl-n u");
    let spec = question(cx);
    assert_eq!(spec.title, msg::updates::PANEL_TITLE.get());
    assert!(spec
        .lines
        .contains(&msg::updates::head_current(env!("CARGO_PKG_VERSION"))));
    assert_eq!(spec.choices.len(), 1, "nothing to download");
    answer(cx, window, 0);
    // A newer release in the cache (the file the terminal UI keeps too) is announced with a Download.
    let state = UpdateState {
        checked_at: 1,
        latest: Some(Release {
            tag: "v99.0.0".into(),
            version: "99.0.0".into(),
            prerelease: false,
            notes: String::new(),
            page_url: "https://example.org/releases/v99.0.0".into(),
            asset: None,
            checksum: None,
        }),
        ..UpdateState::default()
    };
    let data = gitpoulpi_config::ConfigPaths::for_dir(prefs.path()).data_dir();
    state.save(&data.join("updates.json")).unwrap();
    run(cx, window, "nav_prefix.updates");
    let spec = question(cx);
    assert!(
        spec.lines.contains(&msg::updates::head_available("99.0.0")),
        "{:?}",
        spec.lines
    );
    assert_eq!(spec.choices.len(), 2);
    assert_eq!(spec.choices[0].label, msg::updates::BTN_DOWNLOAD.get());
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
    let ((window, ws), _repo) = open_in(cx, prefs.path());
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
    run(cx, window, "nav_prefix.shrink_section");
    let shrunk = *heights(&session).iter().find(|h| **h > 2).unwrap() - 2;
    assert_eq!(shrunk, rows - 1);
    // The palette's reset gives every section its automatic height back.
    run(cx, window, "palette.reset_refs_section_sizes");
    assert!(heights(&session).iter().all(|h| *h == 0));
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
