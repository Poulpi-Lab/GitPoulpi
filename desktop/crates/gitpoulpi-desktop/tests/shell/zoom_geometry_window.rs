//! The zoom scales the geometry of the Log, the diff, the merge view and the blame, not only their text,
//! and every hit test reads the zoomed geometry the paint used: the same real gestures as at 100 % (a
//! column edge dragged, a header carried, a row clicked, a diff line and a text range selected, a merge
//! side taken, a blame entry clicked) work at 150 % and 200 %, and at 200 % the rows are twice as high
//! and nothing is clipped.

use crate::commit_ops_common;
use crate::gesture_common;

use commit_ops_common::*;
use gesture_common::*;
use gitpoulpi_app::merge_view::model::ConflictStatus;
use gitpoulpi_app::palette::vocab::log_table::LogColumn as C;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::diff::DiffPane;
use gitpoulpi_desktop::panels::merge::MergePanel;
use gitpoulpi_desktop::zoom::{self, ZoomStep};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    point, px, AnyWindowHandle, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext,
};

/// Zooms the window to `percent` (a multiple of 10 from 100 up) the way the keys do, and redraws.
fn zoom_to(cx: &mut TestAppContext, window: AnyWindowHandle, percent: u32) {
    while cx.update(|cx| zoom::percent(cx)) < percent {
        cx.update(|cx| zoom::run(ZoomStep::In, cx));
        settle(cx, window);
    }
    assert_eq!(cx.update(|cx| zoom::percent(cx)), percent);
    settle(cx, window);
}

/// A window big enough that the zoomed columns and panes are not squeezed into the minimums.
fn big_window(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(3000.0), px(1600.0)));
    settle(cx, window);
}

fn height(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> f32 {
    size_of(cx, window, sel).height.as_f32()
}

fn near(got: f32, want: f32, what: &str) {
    assert!((got - want).abs() <= 1.5, "{what}: {got} vs {want}");
}

// -- the Log -------------------------------------------------------------------------------------------

fn log_repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build()
}

struct LogWin {
    window: AnyWindowHandle,
    ws: Entity<Workspace>,
    _repo: FixtureRepo,
}

fn open_log_window(cx: &mut TestAppContext) -> LogWin {
    let repo = log_repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    let (window, ws) = open(cx, repo.root(), &path);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.focus_log");
    big_window(cx, window);
    LogWin {
        window,
        ws,
        _repo: repo,
    }
}

fn shown(cx: &mut TestAppContext, w: &LogWin) -> Vec<C> {
    w.ws.read_with(cx, |ws, cx| ws.log.read(cx).shown_columns())
}

fn graph_w(cx: &mut TestAppContext, w: &LogWin) -> f32 {
    w.ws.read_with(cx, |ws, cx| ws.log.read(cx).column_layout().graph_w)
}

fn head(cx: &mut TestAppContext, w: &LogWin, ix: usize) -> gpui_kit::Point<gpui_kit::Pixels> {
    centre(cx, w.window, &format!("log-head-{ix}"))
}

fn log_gestures_at(cx: &mut TestAppContext, percent: u32) {
    let w = open_log_window(cx);
    let f = percent as f32 / 100.0;
    let row_100 = height(cx, w.window, "log-row-0");
    let head_100 = height(cx, w.window, "log-head-0");
    zoom_to(cx, w.window, percent);

    // Rows and the header grow with the zoom, and a row holds its text.
    near(height(cx, w.window, "log-row-0"), row_100 * f, "a Log row");
    near(
        height(cx, w.window, "log-head-0"),
        head_100 * f,
        "the header",
    );
    let font = cx.update(|cx| f32::from(gpui_kit::component::Theme::global(cx).font_size));
    assert!(
        height(cx, w.window, "log-row-0") >= font * 1.3,
        "no clipping"
    );

    // A column edge dragged by 60 screen pixels grows the column by 60 screen pixels.
    let before = graph_w(cx, &w);
    let from = centre(cx, w.window, "log-handle-1");
    drag(cx, w.window, from, from + point(px(60.0), px(0.0)));
    near(graph_w(cx, &w), before + 60.0, "the dragged column");
    // Far either way: clamped, finite, no panic.
    let from = centre(cx, w.window, "log-handle-1");
    drag(cx, w.window, from, from + point(px(-5000.0), px(0.0)));
    let narrow = graph_w(cx, &w);
    assert!(narrow >= 1.0 && narrow < before + 60.0, "{narrow}");
    let from = centre(cx, w.window, "log-handle-1");
    drag(cx, w.window, from, from + point(px(9000.0), px(0.0)));
    assert!(graph_w(cx, &w).is_finite());

    // A header carried over another lands there (SHA, index 5, before Ref).
    let from = head(cx, &w, 5);
    let to = point(
        centre(cx, w.window, "log-head-0").x - px(zoom::scale(30.0) / 2.0 + 2.0),
        from.y,
    );
    drag(cx, w.window, from, to);
    assert_eq!(
        shown(cx, &w),
        [C::Sha, C::Ref, C::Graph, C::Message, C::Author, C::Date],
        "the header was dropped on the slot under the pointer"
    );

    // A click on a row selects it (the row under the pointer, not the one a 100 % layout would hit).
    let last = w.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) - 1;
    let at = centre(cx, w.window, &format!("log-row-{last}"));
    click_at(cx, w.window, at, NONE);
    assert_eq!(
        w.ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()),
        last
    );
    let at = centre(cx, w.window, "log-row-1");
    click_at(cx, w.window, at, NONE);
    assert_eq!(
        w.ws.read_with(cx, |ws, cx| ws.log.read(cx).selected_row()),
        1
    );
}

#[gpui_kit::test]
fn the_log_gestures_work_at_150_percent(cx: &mut TestAppContext) {
    log_gestures_at(cx, 150);
}

#[gpui_kit::test]
fn the_log_gestures_work_at_200_percent(cx: &mut TestAppContext) {
    log_gestures_at(cx, 200);
}

#[gpui_kit::test]
fn at_200_percent_the_graph_column_and_the_rows_double(cx: &mut TestAppContext) {
    let w = open_log_window(cx);
    let graph_100 = graph_w(cx, &w);
    let (cw_100, ch_100) = (
        gitpoulpi_desktop::graph::cw(),
        gitpoulpi_desktop::graph::ch(),
    );
    let row_100 = height(cx, w.window, "log-row-0");
    zoom_to(cx, w.window, 200);
    near(graph_w(cx, &w), graph_100 * 2.0, "the Graph column");
    near(height(cx, w.window, "log-row-0"), row_100 * 2.0, "a row");
    // The lane cell is the Log row's height: the graph paints into rows it fits exactly.
    near(
        gitpoulpi_desktop::graph::cw(),
        cw_100 * 2.0,
        "a lane cell's width",
    );
    near(
        gitpoulpi_desktop::graph::ch(),
        ch_100 * 2.0,
        "a lane cell's height",
    );
    near(
        height(cx, w.window, "log-row-0"),
        gitpoulpi_desktop::graph::ch(),
        "row = cell",
    );
    near(
        gitpoulpi_desktop::graph::connector_y(),
        gitpoulpi_desktop::graph::ch() / 2.0,
        "the connector's pixel row",
    );
}

// -- the diff ------------------------------------------------------------------------------------------

const SOURCE: &str = "fn main() {\n    let total = 1;\n    println!(\"{total}\");\n}\n";

fn diff_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.rs", SOURCE, "add a")
        .unwrap()
        .build();
    std::fs::write(
        repo.root().join("a.rs"),
        SOURCE
            .replace("let total = 1;", "let total = compute(2); // changed")
            .replace("println!", "eprintln!"),
    )
    .unwrap();
    repo
}

fn open_diff(cx: &mut TestAppContext, repo: &FixtureRepo) -> (AnyWindowHandle, Entity<DiffPane>) {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    gitpoulpi_config::DesktopConfig::set_in_file(
        &gitpoulpi_config::ConfigPaths::for_dir(prefs.path()),
        "ui.diff_layout",
        "inline",
    )
    .unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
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
    (window, pane)
}

fn diff_gestures_at(cx: &mut TestAppContext, percent: u32) {
    let repo = diff_repo();
    let (window, pane) = open_diff(cx, &repo);
    let changed = pane.read_with(cx, |p, _| p.changed_rows());
    big_window(cx, window);
    assert!(changed.len() >= 2, "{changed:?}");
    let (first, last) = (changed[0], *changed.last().unwrap());
    let row_100 = height(cx, window, &format!("drow-{first}"));
    zoom_to(cx, window, percent);
    near(
        height(cx, window, &format!("drow-{first}")),
        row_100 * percent as f32 / 100.0,
        "a diff line",
    );

    // Line selection: a click then a shift click.
    let p = left_of(cx, window, &format!("drow-{first}"), 4.0);
    click_at(cx, window, p, NONE);
    assert_eq!(pane.read_with(cx, |p, _| p.cursor_row()), first);
    let to = left_of(cx, window, &format!("drow-{last}"), 4.0);
    drag(cx, window, p, to);
    assert_eq!(
        pane.read_with(cx, |p, _| p.selection()),
        Some((first, last))
    );

    // Text selection: a drag from column 4 to column 9 of the added line selects exactly those cells.
    let row = (0..pane.read_with(cx, |p, _| p.row_count()))
        .find(|&r| {
            pane.read_with(cx, |p, cx| {
                p.row_pieces(r, 0, cx)
                    .iter()
                    .map(|(t, ..)| t.as_str())
                    .collect::<String>()
                    .contains("compute")
            })
        })
        .expect("the added line");
    let (from, to) = pane.read_with(cx, |p, _| {
        (
            p.text_point(row, 4, 0).unwrap(),
            p.text_point(row, 9, 0).unwrap(),
        )
    });
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    v.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    v.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    assert_eq!(
        pane.read_with(cx, |p, _| p.selected_text()).as_deref(),
        Some("let t"),
        "the cells under the pointer at {percent} %"
    );
}

#[gpui_kit::test]
fn diff_lines_and_text_select_at_150_percent(cx: &mut TestAppContext) {
    diff_gestures_at(cx, 150);
}

#[gpui_kit::test]
fn diff_lines_and_text_select_at_200_percent(cx: &mut TestAppContext) {
    diff_gestures_at(cx, 200);
}

// -- the merge view ------------------------------------------------------------------------------------

const BASE: &str = "fn one() {}\nfn two() {}\nfn three() {}\nfn four() {}\nfn five() {}\nfn six() {}\nfn seven() {}\n";

fn variant(tag: &str) -> String {
    BASE.replace("fn two()", &format!("fn two_{tag}()"))
        .replace("fn six()", &format!("fn six_{tag}()"))
}

fn conflicting() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("app.rs", BASE, "add app")
        .unwrap()
        .build();
    let main = repo.git(&["branch", "--show-current"]).trim().to_string();
    repo.git(&["checkout", "-q", "-b", "side"]);
    git_commit(&repo, "app.rs", &variant("side"), "side edits app");
    repo.git(&["checkout", "-q", &main]);
    git_commit(&repo, "app.rs", &variant("main"), "main edits app");
    assert!(repo.try_git(&["merge", "side"]).is_none());
    repo
}

fn merge_gestures_at(cx: &mut TestAppContext, percent: u32) {
    let repo = conflicting();
    let (window, ws) = open_log(cx, &repo, 3);
    wait_until(cx, "the stopped operation", |cx| {
        ws.read_with(cx, |ws, cx| {
            matches!(ws.operation(), Some(OperationState::Merge { .. }))
                && ws.right.read(cx).conflict_count() == 1
        })
    });
    big_window(cx, window);
    zoom_to(cx, window, percent);
    let p = centre(cx, window, "op-resolve");
    click_at(cx, window, p, NONE);
    wait_until(cx, "the merge view", |cx| {
        ws.read_with(cx, |ws, _| ws.merge_view().is_some() && ws.view_open())
    });
    settle(cx, window);
    let panel: Entity<MergePanel> = ws.read_with(cx, |ws, _| ws.merge_view().cloned()).unwrap();
    let click = |cx: &mut TestAppContext, sel: &str| {
        let p = centre(cx, window, sel);
        click_at(cx, window, p, NONE);
        settle(cx, window);
    };
    let status =
        |cx: &mut TestAppContext, c: usize| panel.read_with(cx, |p, _| p.model().status(c));
    let output = |cx: &mut TestAppContext| panel.read_with(cx, |p, _| p.output_text());

    // The header's chunk boxes: all of A for the first conflict, all of B for the second.
    click(cx, "chunk-a-0");
    assert_eq!(status(cx, 0), Some(ConflictStatus::Picked));
    assert!(output(cx).contains("fn two_main()"));
    click(cx, "chunk-b-1");
    let out = output(cx);
    assert!(out.contains("fn six_side()") && !out.contains("fn six_main()"));
    // A line of a side by its gutter: picked, then dropped.
    // B dropped again: nothing picked, then a line of A by its gutter.
    click(cx, "chunk-b-1");
    click(cx, "mgutter-1-1-0");
    assert!(output(cx).contains("fn six_main()"), "line picked");
    click(cx, "mgutter-1-1-0");
    assert!(!output(cx).contains("fn six_main()"), "line dropped");
}

#[gpui_kit::test]
fn merge_takes_work_at_150_percent(cx: &mut TestAppContext) {
    merge_gestures_at(cx, 150);
}

#[gpui_kit::test]
fn merge_takes_work_at_200_percent(cx: &mut TestAppContext) {
    merge_gestures_at(cx, 200);
}

// -- the blame -----------------------------------------------------------------------------------------

fn commit_as(repo: &FixtureRepo, who: &str, date: &str, text: &str, message: &str) {
    std::fs::write(repo.root().join("f.txt"), text).unwrap();
    repo.git(&["add", "--", "f.txt"]);
    let name = format!("user.name={who}");
    let email = format!("user.email={}@example.com", who.to_lowercase());
    let date = format!("--date={date}T12:00:00");
    repo.git(&[
        "-c", &name, "-c", &email, "commit", "-q", &date, "-m", message,
    ]);
}

fn blame_gestures_at(cx: &mut TestAppContext, percent: u32) {
    use gitpoulpi_desktop::ref_target::FileSide;
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    commit_as(
        &repo,
        "Ada",
        "2020-01-01",
        "one\ntwo\nthree\nfour\n",
        "Ada writes",
    );
    commit_as(
        &repo,
        "Ben",
        "2021-01-01",
        "one\ntwo\nthree\nFOUR\n",
        "Ben shouts four",
    );
    commit_as(
        &repo,
        "Ada",
        "2022-01-01",
        "one\ntwo\nthree\nFOUR\nfive\nsix\n",
        "Ada adds five and six",
    );
    let (window, ws) = open_log(cx, &repo, 4);
    remember_all(cx, &ws);
    select(cx, &ws, oid_of_head(&repo));
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("f.txt", FileSide::Commit, cx))
    });
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    let panel = ws
        .read_with(cx, |ws, _| ws.insight_view().cloned())
        .unwrap();
    settle(cx, window);
    big_window(cx, window);
    let row_100 = height(cx, window, "blame-ann-1");
    zoom_to(cx, window, percent);
    // The annotation entries are as high as the zoomed lines: a hunk entry spans its rows.
    assert!(
        height(cx, window, "blame-ann-1") >= row_100 * percent as f32 / 100.0 - 1.5,
        "a blame entry grows"
    );
    let p = centre(cx, window, "blame-ann-1");
    click_at(cx, window, p, NONE);
    assert_eq!(panel.read_with(cx, |p, _| p.cursor()), 1);
    assert!(panel.read_with(cx, |p, _| p.card_open()), "details shown");
    let p = centre(cx, window, "blame-ann-3");
    double_click_at(cx, window, p);
    wait_until(cx, "the Log shows the commit", |cx| {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(60));
        ws.read_with(cx, |ws, cx| {
            ws.insight_view().is_none() && ws.log.read(cx).selected_commit().is_some()
        })
    });
    let want = repo
        .git(&["log", "--format=%H", "--grep=Ben shouts four"])
        .trim()
        .to_string();
    let got = ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).selected_commit().unwrap().to_hex()
    });
    assert_eq!(got, want, "the double click went to Ben's commit");
    let _ = (px(0.0), point(px(0.0), px(0.0)));
}

#[gpui_kit::test]
fn blame_clicks_work_at_150_percent(cx: &mut TestAppContext) {
    blame_gestures_at(cx, 150);
}

#[gpui_kit::test]
fn blame_clicks_work_at_200_percent(cx: &mut TestAppContext) {
    blame_gestures_at(cx, 200);
}
