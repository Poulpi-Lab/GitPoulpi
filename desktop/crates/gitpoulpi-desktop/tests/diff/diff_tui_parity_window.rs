//! The Diff view the way the terminal UI draws and drives it, with real gestures: the encoding list hanging
//! under its button, a conflicted file's card and the Merge editor button, the hunk menu that moves nothing,
//! the row tint drawn behind the text only, the minimap, and the File View's header.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::{open, press, run, wait_until, NONE};
use gesture_common::*;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::{DiffWant, Workspace};
use gitpoulpi_desktop::panels::diff::DiffPane;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AnyWindowHandle, AppContext as _, Entity, TestAppContext, VisualTestContext};

fn body() -> String {
    let mut s = String::from("one\ntwo\n");
    for i in 3..=70 {
        s.push_str(&format!("line {i}\n"));
    }
    s.push_str("fifteen\nlast\n");
    s
}

/// a.txt edited in two places far apart (two hunks), the second line very long.
fn dirty() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", &body(), "add a")
        .unwrap()
        .build();
    let edited = body()
        .replace("two\n", "TWO\n")
        .replace("fifteen\n", &format!("FIFTEEN {}\n", "x".repeat(300)));
    std::fs::write(repo.root().join("a.txt"), edited).unwrap();
    repo
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn open_diff(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    minimap: bool,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<DiffPane>) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let paths = gitpoulpi_config::ConfigPaths::for_dir(prefs.path());
    gitpoulpi_config::DesktopConfig::set_in_file(&paths, "ui.diff_layout", "inline").unwrap();
    if minimap {
        gitpoulpi_config::DesktopConfig::set_in_file(&paths, "ui.minimap", "true").unwrap();
    }
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    resize(cx, window, 1920.0, 1200.0);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
            && ws.read_with(cx, |ws, cx| ws.right.read(cx).shows_working_changes())
    });
    let p = centre(cx, window, "wip-row-ufiles-0");
    click_at(cx, window, p, NONE);
    let pane = ws.read_with(cx, |ws, _| ws.diff.clone());
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
            && pane.read_with(cx, |p, _| p.row_count() > 3 && !p.hunk_rows().is_empty())
    });
    settle(cx, window);
    (window, ws, pane)
}

fn near(a: gpui_kit::Pixels, b: gpui_kit::Pixels) -> bool {
    (a - b).abs() < px(3.0)
}

// -- Auto ▾ -----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_encoding_list_hangs_under_its_button_and_a_click_on_the_button_toggles_it(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo, false);
    let open_menu = |cx: &mut TestAppContext| ws.read_with(cx, |ws, _| ws.encoding_menu().cloned());
    assert!(open_menu(cx).is_none());
    let button = bounds(cx, window, "view-bar-encoding");
    click_at(cx, window, button.center(), NONE);
    let menu = open_menu(cx).expect("the list opens");
    settle(cx, window);
    // A dropdown, not a dialog: under the button, from its left edge.
    let list = bounds(cx, window, "encoding-menu");
    assert!(
        near(list.origin.x, button.origin.x),
        "{list:?} vs {button:?}"
    );
    assert!(
        near(list.origin.y, button.bottom()),
        "{list:?} vs {button:?}"
    );
    assert!(
        cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx))
            .is_none(),
        "no centred picker"
    );
    // The terminal's combobox: a search line, Auto-detect first, the current one marked.
    assert!(drawn(cx, window, "encoding-search"));
    assert!(drawn(cx, window, "encoding-row-0"));
    assert_eq!(
        menu.read_with(cx, |m, _| m.labels()[0].clone()),
        gitpoulpi_i18n::msg::diff_view::ENC_AUTO_DETECT.get()
    );
    assert_eq!(menu.read_with(cx, |m, _| m.highlighted()), 0);
    // As tall as the room below allows, as the terminal's combobox: every encoding shows, none scrolled off.
    let rows = menu.read_with(cx, |m, _| m.labels().len());
    let last = bounds(cx, window, &format!("encoding-row-{}", rows - 1));
    let shown = bounds(cx, window, "encoding-list");
    assert!(
        last.bottom() <= shown.bottom() + px(1.0),
        "the last of {rows} rows {last:?} is cut by the list {shown:?}"
    );
    // Typing narrows it (real keys), Backspace widens it again.
    press(cx, window, "w");
    assert_eq!(menu.read_with(cx, |m, _| m.query().to_string()), "w");
    press(cx, window, "backspace");
    assert_eq!(menu.read_with(cx, |m, _| m.query().to_string()), "");
    // The pointer picks a row: a click on a UTF-16 row (second row), the file is read that way.
    let second = bounds(cx, window, "encoding-row-1");
    let label = menu.read_with(cx, |m, _| m.labels()[1].clone());
    click_at(cx, window, second.center(), NONE);
    assert!(open_menu(cx).is_none(), "a pick closes the list");
    assert_eq!(
        pane.read_with(cx, |p, _| p.encoding().map(|c| c.name().to_string())),
        Some(label)
    );
    // Escape closes without a pick; a click away closes it and is consumed (on the button too).
    settle(cx, window);
    let button = bounds(cx, window, "view-bar-encoding");
    click_at(cx, window, button.center(), NONE);
    assert!(open_menu(cx).is_some());
    press(cx, window, "escape");
    assert!(open_menu(cx).is_none());
    settle(cx, window);
    let button = bounds(cx, window, "view-bar-encoding");
    click_at(cx, window, button.center(), NONE);
    assert!(open_menu(cx).is_some());
    click_at(cx, window, button.center(), NONE);
    assert!(open_menu(cx).is_none(), "the click on the button closes it");
}

// -- the hunk menu ----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_hunk_menu_acts_on_its_own_hunk_and_moves_neither_the_cursor_nor_the_selection(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, ws, pane) = open_diff(cx, &repo, false);
    let headers = pane.read_with(cx, |p, _| p.hunk_rows());
    assert_eq!(headers.len(), 2, "two hunks");
    let cursor = pane.read_with(cx, |p, _| p.cursor_row());
    assert_eq!(cursor, headers[0], "the cursor starts on the first hunk");
    // Right click on a row of the second hunk.
    let row = headers[1] + 1;
    let at = centre(cx, window, &format!("drow-{row}"));
    right_click_at(cx, window, at);
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some()),
        "the hunk menu opens"
    );
    assert_eq!(
        pane.read_with(cx, |p, _| p.cursor_row()),
        cursor,
        "opening the menu moved the cursor"
    );
    assert!(pane.read_with(cx, |p, _| p.selection().is_none()));
    assert_eq!(pane.read_with(cx, |p, _| p.menu_target()), Some((row, row)));
    // Its first row (Stage hunk) stages the hunk it was opened on, not the cursor's.
    settle(cx, window);
    let first = centre(cx, window, "ref-menu-row-0");
    click_at(cx, window, first, NONE);
    wait_until(cx, "the hunk staged", |_| {
        repo.git(&["diff", "--cached"]).contains("FIFTEEN")
    });
    let staged = repo.git(&["diff", "--cached"]);
    assert!(
        !staged.contains("TWO"),
        "the cursor's hunk stays out:\n{staged}"
    );
}

// -- the row tint -----------------------------------------------------------------------------------------

#[gpui_kit::test]
fn an_added_line_is_tinted_behind_its_text_only(cx: &mut TestAppContext) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo, false);
    let ix = pane.read_with(cx, |p, _| p.changed_rows())[0];
    let row = bounds(cx, window, &format!("drow-{ix}"));
    let text = bounds(cx, window, &format!("dtext-{ix}-0"));
    // Not behind the line-number gutter, and not out to the edge of the pane.
    assert!(
        text.origin.x > row.origin.x + px(60.0),
        "the gutter is untinted: {text:?} in {row:?}"
    );
    assert!(
        text.size.width < row.size.width / 2.0,
        "the tint stops with the text: {text:?} in {row:?}"
    );
}

// -- the minimap ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_minimap_is_ten_cells_wide_left_out_of_a_narrow_body_and_a_click_centres_the_line(
    cx: &mut TestAppContext,
) {
    let repo = dirty();
    let (window, _ws, pane) = open_diff(cx, &repo, true);
    // Whole file: more rows than the view shows.
    let p = centre(cx, window, "view-bar-hunks");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the whole file", |cx| {
        pane.read_with(cx, |p, _| p.row_count()) > 60
    });
    settle(cx, window);
    let map = bounds(cx, window, "diff-minimap");
    assert!(
        map.size.width > px(60.0) && map.size.width < px(100.0),
        "ten cells: {map:?}"
    );
    // A click at the top shows the top, a click near the bottom of the picture scrolls down.
    click_at(
        cx,
        window,
        gpui_kit::point(map.center().x, map.top() + px(2.0)),
        NONE,
    );
    assert_eq!(pane.read_with(cx, |p, _| p.top_row()), 0);
    click_at(
        cx,
        window,
        gpui_kit::point(map.center().x, map.top() + map.size.height * 0.6),
        NONE,
    );
    assert!(pane.read_with(cx, |p, _| p.top_row()) > 0);
    // A narrow body has no room for it (the terminal UI's rule).
    resize(cx, window, 800.0, 700.0);
    assert!(!drawn(cx, window, "diff-minimap"), "left out when narrow");
    resize(cx, window, 1920.0, 1200.0);
    assert!(drawn(cx, window, "diff-minimap"));
}

// -- a conflicted file ------------------------------------------------------------------------------------

fn conflicted(cx: &mut TestAppContext) -> (FixtureRepo, AnyWindowHandle, Entity<Workspace>) {
    let repo = crate::gesture_merge_window::conflicting_merge();
    let (window, ws) = commit_ops_common::open_log(cx, &repo, 3);
    wait_until(cx, "the stopped merge", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    settle(cx, window);
    (repo, window, ws)
}

fn show(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>, want: DiffWant) {
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            ws.agent_open_diff(want, "app.rs".into(), w, cx)
        })
    })
    .unwrap();
    let wish = ws.read_with(cx, |ws, _| format!("{:?}", ws.agent_diff_wish()));
    wait_until(cx, &format!("the diff ({wish})"), |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    settle(cx, window);
}

#[gpui_kit::test]
fn the_diff_of_a_conflicted_file_is_a_card_whose_button_opens_the_merge_editor(
    cx: &mut TestAppContext,
) {
    let (_repo, window, ws) = conflicted(cx);
    show(cx, window, &ws, DiffWant::Unstaged);
    settle(cx, window);
    wait_until(cx, "the card", |cx| {
        settle(cx, window);
        drawn(cx, window, "conflict-card")
    });
    assert!(drawn(cx, window, "conflict-card-button"));
    assert!(
        !drawn(cx, window, "view-bar-diff-view"),
        "the card has no bar, as in the terminal UI"
    );
    let b = centre(cx, window, "conflict-card-button");
    click_at(cx, window, b, NONE);
    wait_until(cx, "the merge editor", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
}

#[gpui_kit::test]
fn enter_on_the_card_opens_the_merge_editor_like_the_button(cx: &mut TestAppContext) {
    let (_repo, window, ws) = conflicted(cx);
    show(cx, window, &ws, DiffWant::Unstaged);
    wait_until(cx, "the card", |cx| {
        settle(cx, window);
        drawn(cx, window, "conflict-card")
    });
    press(cx, window, "enter");
    wait_until(cx, "the merge editor", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
}

#[gpui_kit::test]
fn a_commits_diff_of_a_conflicted_file_keeps_its_diff_and_the_bar_has_the_merge_editor_button(
    cx: &mut TestAppContext,
) {
    let (repo, window, ws) = conflicted(cx);
    resize(cx, window, 1920.0, 1200.0);
    let head = commit_ops_common::oid_of_head(&repo);
    commit_ops_common::remember_all(cx, &ws);
    commit_ops_common::select(cx, &ws, head);
    show(cx, window, &ws, DiffWant::Commit(head));
    wait_until(cx, "the bar", |cx| {
        settle(cx, window);
        drawn(cx, window, "view-bar-merge-editor")
    });
    assert!(
        !drawn(cx, window, "conflict-card"),
        "a commit's diff stays a diff"
    );
    // Right-aligned on the bar, primary.
    let b = bounds(cx, window, "view-bar-merge-editor");
    let end = cx
        .update_window(window, |_, w, _| w.viewport_size().width)
        .unwrap();
    assert!(
        b.origin.x > end / 2.0,
        "right-aligned: {b:?} in a window {end:?} wide"
    );
    click_at(cx, window, b.center(), NONE);
    wait_until(cx, "the merge editor", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
}

// -- the File View header ---------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_blame_header_puts_its_legend_at_the_right_and_drops_it_when_the_title_leaves_no_room(
    cx: &mut TestAppContext,
) {
    let repo = {
        isolate_process_env();
        let repo = FixtureRepoBuilder::new()
            .unwrap()
            .with_initial()
            .unwrap()
            .build();
        for (i, text) in ["one\n", "one\ntwo\n", "one\ntwo\nthree\n"]
            .iter()
            .enumerate()
        {
            std::fs::write(repo.root().join("f.txt"), text).unwrap();
            repo.git(&["add", "--", "f.txt"]);
            repo.git(&[
                "-c",
                "user.name=Ada",
                "-c",
                "user.email=ada@example.com",
                "commit",
                "-q",
                "-m",
                &format!("Ada writes f {i}"),
            ]);
        }
        repo
    };
    let (window, _ws, _panel) = crate::gesture_blame_window::open_blame(cx, &repo);
    resize(cx, window, 1920.0, 1200.0);
    // The title first, the Enter hint's info icon right after it, then the legend at the right.
    let bar = bounds(cx, window, "insight-title");
    let title = bounds(cx, window, "insight-title-text");
    let legend = bounds(cx, window, "insight-legend");
    let hint = bounds(cx, window, "insight-hint");
    assert!(
        title.right() <= hint.left()
            && hint.left() - title.right() < gpui_kit::px(12.0)
            && hint.right() <= legend.left(),
        "title {title:?}, hint {hint:?}, legend {legend:?}"
    );
    assert!(
        legend.center().x > bar.center().x,
        "at the right: {legend:?} in {bar:?}"
    );
    resize(cx, window, 700.0, 700.0);
    assert!(
        !drawn(cx, window, "insight-legend"),
        "no room: the legend is left out"
    );
    let _ = run;
}
