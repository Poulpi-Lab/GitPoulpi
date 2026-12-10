//! Headless tests of the commit column beside a commit's file view, on the real main window with a fixture
//! repository and a temporary config directory: shown beside a Blame or a Diff, the view following the
//! commit picked in it, its three states and the cross, the keys while it has the keyboard (picking a part,
//! moving, sizing, fitting, resetting), showing and hiding parts (kept in `desktop.toml`), its menu and the
//! File History as its other list.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_core::domain::Oid;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::commit_column::ColumnEvent;
use gitpoulpi_desktop::panels::log::order::LogColumn;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Focusable as _, TestAppContext};

fn commit_as(repo: &FixtureRepo, date: &str, file: &str, text: &str, message: &str) {
    std::fs::write(repo.root().join(file), text).unwrap();
    repo.git(&["add", "--", file]);
    let date = format!("--date={date}T12:00:00");
    repo.git(&["commit", "-q", &date, "-m", message]);
}

/// f.txt written, rewritten and extended; g.txt added in between (a commit that leaves f.txt alone).
fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    commit_as(&repo, "2020-01-01", "f.txt", "alpha\nbeta\n", "write f");
    commit_as(&repo, "2021-01-01", "g.txt", "other\n", "add g");
    commit_as(&repo, "2022-01-01", "f.txt", "alpha\nBETA\n", "shout beta");
    repo
}

fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn state(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) -> ColumnState {
    cx.update_window(window, |_, w, cx| ws.read(cx).column_state(w, cx))
        .unwrap()
}

/// Blame of f.txt at HEAD with the column forced on.
fn blame_with_column(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
) -> (AnyWindowHandle, Entity<Workspace>) {
    let (window, ws) = open_log(cx, repo, 4);
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(repo));
    crate::commit_ops_common::select_commit_file(cx, &ws, "f.txt");
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    run(cx, window, "palette.commit_column_set_graph");
    paint(cx, window);
    (window, ws)
}

fn click_in_column(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    oid: Oid,
) {
    cx.update_window(window, |_, w, cx| {
        ws.update(cx, |ws, cx| {
            let focus = ws.column.read(cx).focus_handle(cx);
            ws.log.update(cx, |l, cx| {
                let ix = l.row_of(oid).expect("the commit is in the Log");
                l.click_row_in(ix, NONE, Some(focus), w, cx)
            })
        })
    })
    .unwrap();
    cx.run_until_parked();
}

fn blamed_at(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Oid> {
    ws.read_with(cx, |ws, cx| {
        ws.insight_view().map(|i| i.read(cx).target().at)
    })
}

fn desktop_toml(prefs: &std::path::Path) -> String {
    std::fs::read_to_string(prefs.join("desktop.toml")).unwrap_or_default()
}

fn column_has_keys(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
) -> bool {
    cx.update_window(window, |_, w, cx| {
        ws.read(cx)
            .column
            .read(cx)
            .focus_handle(cx)
            .contains_focused(w, cx)
    })
    .unwrap()
}

fn picked(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> LogColumn {
    ws.read_with(cx, |ws, cx| ws.column.read(cx).part())
}

fn shown(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<LogColumn> {
    ws.read_with(cx, |ws, cx| ws.column.read(cx).shown_parts())
}

#[gpui_kit::test]
fn the_column_is_drawn_beside_a_blame_and_the_blame_follows_the_picked_commit(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    let head = oid_of_head(&repo);
    let first = oid(&repo, "HEAD~2");
    assert_eq!(blamed_at(cx, &ws), Some(head));
    // A click on a row of the column picks the Log's selection, and the Blame is of that commit now.
    click_in_column(cx, window, &ws, first);
    wait_until(cx, "the blame to follow", |cx| {
        blamed_at(cx, &ws) == Some(first)
    });
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(first)
    );
    // The keyboard stayed in the column, which still sits beside the view.
    assert!(column_has_keys(cx, window, &ws));
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
}

#[gpui_kit::test]
fn a_diff_follows_the_column_and_falls_back_to_the_file_when_the_commit_left_it_alone(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    let head = oid_of_head(&repo);
    let add_g = oid(&repo, "HEAD~1");
    // The menu's row: the commit's diff of the file.
    run(cx, window, "palette.commit_column_show_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    let diff_commit =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.diff.read(cx).single_commit());
    assert_eq!(diff_commit(cx), Some(head));
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    // A commit that changed f.txt: its diff.
    let first = oid(&repo, "HEAD~2");
    click_in_column(cx, window, &ws, first);
    wait_until(cx, "the diff to follow", |cx| {
        diff_commit(cx) == Some(first)
    });
    // A commit that did not touch f.txt: the file as it was there (a File View, the column still beside it).
    click_in_column(cx, window, &ws, add_g);
    wait_until(cx, "the file view", |cx| blamed_at(cx, &ws) == Some(add_g));
    assert!(!ws.read_with(cx, |ws, _| ws.diff_is_open()));
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    // And back to a commit that changed it: the diff again.
    click_in_column(cx, window, &ws, head);
    wait_until(cx, "the diff again", |cx| diff_commit(cx) == Some(head));
}

#[gpui_kit::test]
fn the_three_states_the_toggle_and_the_cross(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    run(cx, window, "palette.commit_column_set_off");
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
    // Alt+C brings it back with the list last chosen.
    press(cx, window, "alt-c");
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    // The cross is the same as Off.
    let column = ws.read_with(cx, |ws, _| ws.column.clone());
    column.update(cx, |_, cx| cx.emit(ColumnEvent::Close));
    cx.run_until_parked();
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
    run(cx, window, "palette.commit_column_set_graph");
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
    // File: the open file's own commits are the File History.
    run(cx, window, "palette.commit_column_set_file");
    // Loaded, not only open: leaving it for the Log needs its current row.
    wait_until(cx, "the file history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| h.read(cx).model().current().is_some())
        })
    });
    assert_eq!(state(cx, window, &ws), ColumnState::File);
    // And All leaves it for the Log's commits beside the file's diff.
    run(cx, window, "palette.commit_column_set_graph");
    wait_until(cx, "the diff of the row", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    assert_eq!(state(cx, window, &ws), ColumnState::Graph);
}

#[gpui_kit::test]
fn without_a_commit_view_the_commands_say_where_the_column_shows(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open_log(cx, &repo, 4);
    assert_eq!(state(cx, window, &ws), ColumnState::Off);
    run(cx, window, "palette.commit_column_widen");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::commit_column::NOT_OPEN.get()
    );
    run(cx, window, "palette.commit_column_focus");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::commit_column::NOT_OPEN.get()
    );
}

#[gpui_kit::test]
fn the_keys_of_the_column_pick_move_size_fit_and_reset_a_part(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    run(cx, window, "palette.commit_column_focus");
    assert!(column_has_keys(cx, window, &ws));
    assert_eq!(picked(cx, &ws), LogColumn::Graph);
    // Tab: the next shown part (graph, message, author, date).
    press(cx, window, "tab");
    assert_eq!(picked(cx, &ws), LogColumn::Message);
    press(cx, window, "tab");
    assert_eq!(picked(cx, &ws), LogColumn::Author);
    // `>` moves the part right, `<` back.
    let default = [
        LogColumn::Graph,
        LogColumn::Message,
        LogColumn::Author,
        LogColumn::Date,
    ];
    assert_eq!(shown(cx, &ws), default);
    press(cx, window, ">");
    assert_eq!(
        shown(cx, &ws),
        [
            LogColumn::Graph,
            LogColumn::Message,
            LogColumn::Date,
            LogColumn::Author
        ]
    );
    assert!(notice(cx, &ws).contains("Author"), "{}", notice(cx, &ws));
    press(cx, window, "<");
    assert_eq!(shown(cx, &ws), default);
    // `]` and `[` size it: the status line names the width. A narrow column draws Author at its layout
    // floor, under the least a drag gives it: the first `]` lifts it to that least, the second widens it.
    press(cx, window, "]");
    press(cx, window, "]");
    let wider = notice(cx, &ws);
    press(cx, window, "[");
    assert_ne!(wider, notice(cx, &ws));
    // `=` fits it, `+` fits all, `0` puts every width back.
    press(cx, window, "=");
    assert!(notice(cx, &ws).contains("fitted"), "{}", notice(cx, &ws));
    press(cx, window, "+");
    press(cx, window, "0");
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::commit_column::WIDTHS_RESET.get()
    );
    // Up and Down pick the Log's commit, and the view follows.
    let row = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row());
    let before = row(cx);
    press(cx, window, "down");
    assert_eq!(row(cx), before + 1);
    press(cx, window, "up");
    assert_eq!(row(cx), before);
    // Esc gives the keyboard back to the view.
    press(cx, window, "escape");
    assert!(!column_has_keys(cx, window, &ws));
}

#[gpui_kit::test]
fn the_width_widens_and_narrows_by_a_step_and_never_below_its_least(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    let width = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.column.read(cx).width());
    let before = width(cx);
    run(cx, window, "palette.commit_column_widen");
    assert_eq!(width(cx), before + 40.0);
    run(cx, window, "palette.commit_column_narrow");
    run(cx, window, "palette.commit_column_narrow");
    assert_eq!(width(cx), before - 40.0);
    for _ in 0..20 {
        run(cx, window, "palette.commit_column_narrow");
    }
    assert_eq!(
        width(cx),
        gitpoulpi_desktop::panels::commit_column::MIN_WIDTH
    );
}

#[gpui_kit::test]
fn the_parts_are_shown_and_hidden_and_kept_in_desktop_toml(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 4
    });
    assert_eq!(
        shown(cx, &ws),
        [
            LogColumn::Graph,
            LogColumn::Message,
            LogColumn::Author,
            LogColumn::Date
        ]
    );
    run(cx, window, "palette.commit_column_toggle_shown_sha");
    assert_eq!(shown(cx, &ws).last(), Some(&LogColumn::Sha));
    assert!(notice(cx, &ws).contains("SHA"), "{}", notice(cx, &ws));
    run(cx, window, "palette.commit_column_toggle_shown_date");
    run(cx, window, "palette.commit_column_toggle_shown_refs");
    assert_eq!(
        shown(cx, &ws),
        [
            LogColumn::Ref,
            LogColumn::Graph,
            LogColumn::Message,
            LogColumn::Author,
            LogColumn::Sha
        ]
    );
    wait_until(cx, "desktop.toml", |_| {
        desktop_toml(prefs.path()).contains("commit_column_columns_visible")
    });
    // Changes too, as in the terminal UI: shown at its place in the order, and said.
    run(cx, window, "palette.commit_column_toggle_shown_changes");
    assert!(shown(cx, &ws).contains(&LogColumn::Changes));
    assert_eq!(notice(cx, &ws), "Commit column: Changes shown");
}

#[gpui_kit::test]
fn the_changes_part_draws_the_numbers_of_the_commits_in_the_column(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    let head = oid_of_head(&repo);
    // The Log's own Changes column is hidden: only the commit column can ask for the numbers.
    assert!(ws.read_with(cx, |ws, cx| ws.log.read(cx).commit_stat(head).is_none()));
    run(cx, window, "palette.commit_column_toggle_shown_changes");
    paint(cx, window);
    wait_until(cx, "the numbers of the commits on screen", |cx| {
        paint(cx, window);
        ws.read_with(cx, |ws, cx| ws.log.read(cx).commit_stat(head).is_some())
    });
}

#[gpui_kit::test]
fn reset_layout_puts_the_sizes_the_user_chose_back(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    let width = |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.column.read(cx).width());
    let default = width(cx);
    run(cx, window, "palette.commit_column_widen");
    run(cx, window, "palette.commit_column_focus");
    press(cx, window, "]");
    assert_ne!(width(cx), default);
    let left = |cx: &mut TestAppContext| {
        cx.update(|cx| {
            gitpoulpi_desktop::prefs::PrefsStore::get(cx)
                .layout()
                .left_width
        })
    };
    run(cx, window, "palette.reset_layout");
    assert_eq!(width(cx), default);
    assert_eq!(
        notice(cx, &ws),
        gitpoulpi_i18n::msg::input::LAYOUT_RESET.get()
    );
    assert_eq!(
        left(cx),
        gitpoulpi_config::DesktopUiConfig::default().left_pane_width as f32
    );
}

#[gpui_kit::test]
fn the_menu_of_the_selected_commit_starts_with_the_columns_rows(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    run(cx, window, "palette.commit_column_menu");
    let labels = menu_labels(cx, &ws).expect("the menu is open");
    assert_eq!(
        labels[0],
        gitpoulpi_i18n::msg::history_view::ACTION_SHOW_IN_LOG.get()
    );
    assert!(labels.len() > 4, "{labels:?}");
    press(cx, window, "escape");
    assert!(menu_labels(cx, &ws).is_none());
    // Show in the Log leaves the view for the Log, on that commit.
    run(cx, window, "palette.commit_column_show_show_in_log");
    assert!(!ws.read_with(cx, |ws, _| ws.view_open()));
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_commit()),
        Some(oid_of_head(&repo))
    );
}

/// The parts' boundaries are dragged with the pointer, as in the terminal UI's commit column
/// (`commit_column::drag_boundary`, `column_resize`): a part left of Message holds its grab on its right
/// edge, a part right of it on its left edge; the drag sizes that part only, a double press fits it to its
/// content (`=`'s twin). The grab has a resting tick on the header.
///
/// Falsified: with no boundary grips in the column, the drags size nothing (red).
#[gpui_kit::test]
fn a_parts_boundary_is_dragged_wider_and_a_double_press_fits_it(cx: &mut TestAppContext) {
    use crate::gesture_common::{bounds, double_click_at, drag, drawn};
    use gitpoulpi_desktop::prefs::Col;
    use gpui_kit::{point, px};
    let repo = repo();
    let (window, ws) = blame_with_column(cx, &repo);
    let width = |cx: &mut TestAppContext, col: Col| {
        ws.read_with(cx, |ws, cx| ws.column.read(cx).part_width(col))
    };
    let edge = |col: Col| format!("commit-col-edge-{}", col as usize);
    // The column widened first (its splitter): every part fits it, so no boundary falls past its end, where
    // none is drawn or grabbed.
    let at = bounds(cx, window, "commit-column-splitter").center();
    drag(cx, window, at, point(at.x + px(300.0), at.y));
    paint(cx, window);
    assert!(
        drawn(cx, window, &format!("{}-tick", edge(Col::Graph))),
        "a resting tick on the header"
    );
    let (graph, author) = (width(cx, Col::Graph), width(cx, Col::Author));
    // The Graph's right edge, 40 px to the right: the Graph is that much wider, Author is left alone.
    let at = bounds(cx, window, &edge(Col::Graph)).center();
    drag(cx, window, at, point(at.x + px(40.0), at.y));
    paint(cx, window);
    let wider = width(cx, Col::Graph);
    assert!((wider - graph - 40.0).abs() < 2.0, "{graph} -> {wider}");
    assert!((width(cx, Col::Author) - author).abs() < 0.5);
    // Author is right of Message: its grab is its left edge, and a drag to the left widens it.
    let at = bounds(cx, window, &edge(Col::Author)).center();
    drag(cx, window, at, point(at.x - px(30.0), at.y));
    paint(cx, window);
    let author_wider = width(cx, Col::Author);
    assert!(
        (author_wider - author - 30.0).abs() < 2.0,
        "{author} -> {author_wider}"
    );
    assert!(
        (width(cx, Col::Graph) - wider).abs() < 0.5,
        "the Graph keeps its width"
    );
    // A double press fits the part to its content and says so.
    let at = bounds(cx, window, &edge(Col::Author)).center();
    double_click_at(cx, window, at);
    paint(cx, window);
    assert!(said(cx, |t| t.contains("fitted")));
    assert_eq!(
        picked(cx, &ws),
        LogColumn::Author,
        "the keys size the part last grabbed"
    );
}

/// Parts dragged wider than the column (it then scrolls sideways): the boundaries past its right end are
/// neither drawn over the view beside it nor grabbed there, as the Log's.
///
/// Falsified: with every boundary drawn wherever it falls, the dragged Graph boundary is drawn over the blame
/// (red).
#[gpui_kit::test]
fn the_parts_boundaries_past_the_column_are_not_drawn_over_the_view_beside_it(
    cx: &mut TestAppContext,
) {
    use crate::gesture_common::{bounds, drag};
    use gitpoulpi_desktop::prefs::Col;
    use gpui_kit::{point, px};
    let repo = repo();
    let (window, _ws) = blame_with_column(cx, &repo);
    let at = bounds(
        cx,
        window,
        &format!("commit-col-edge-{}", Col::Graph as usize),
    )
    .center();
    drag(cx, window, at, point(at.x + px(700.0), at.y));
    paint(cx, window);
    let end = bounds(cx, window, "commit-column-splitter").center().x;
    let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
    let stray: Vec<_> = Col::ALL
        .into_iter()
        .filter_map(|c| {
            let sel: &'static str =
                Box::leak(format!("commit-col-edge-{}", c as usize).into_boxed_str());
            v.debug_bounds(sel).map(|b| (c, b))
        })
        .filter(|(_, b)| b.right() > end + px(1.0))
        .collect();
    assert!(
        stray.is_empty(),
        "boundaries drawn past the column (it ends at {end:?}): {stray:?}"
    );
}
