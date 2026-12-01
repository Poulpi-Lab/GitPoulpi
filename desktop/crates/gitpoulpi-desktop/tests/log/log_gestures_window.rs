//! Real-gesture headless tests of the Log's header: dragging a column edge to size it, dragging a header
//! to move it, the Changes column, the column chooser. Every step is a mouse event on the drawn window
//! (down / move / up, right click then click a row), never a call into the panel.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::log_table::LogColumn as C;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    point, px, AnyWindowHandle, AppContext as _, Bounds, Entity, MouseButton, Pixels, Point,
    TestAppContext, VisualTestContext,
};

fn repo() -> FixtureRepo {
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

struct Win {
    window: AnyWindowHandle,
    ws: Entity<Workspace>,
    v: VisualTestContext,
    prefs: std::path::PathBuf,
    _repo: FixtureRepo,
}

fn open_drawn(cx: &mut TestAppContext) -> Win {
    let repo = repo();
    let prefs = tempfile::tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    let (window, ws) = open(cx, repo.root(), &path);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.focus_log");
    let v = VisualTestContext::from_window(window, cx);
    // A real screen's width: the default test window is so narrow that the columns sit at their minimums.
    v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
    let mut win = Win {
        window,
        ws,
        v,
        prefs: path,
        _repo: repo,
    };
    redraw(cx, &mut win);
    win
}

fn redraw(cx: &mut TestAppContext, win: &mut Win) {
    for _ in 0..3 {
        cx.update_window(win.window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds(win: &mut Win, sel: &'static str) -> Bounds<Pixels> {
    win.v
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel} is not on screen"))
}

fn shown(cx: &mut TestAppContext, win: &Win) -> Vec<C> {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).shown_columns())
}

fn graph_w(cx: &mut TestAppContext, win: &Win) -> f32 {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_layout().graph_w)
}

/// A real drag: press on `from`, move in steps to `to`, release.
fn drag(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>, to: Point<Pixels>) {
    win.v
        .simulate_mouse_down(from, MouseButton::Left, Default::default());
    redraw(cx, win);
    let steps = 6;
    for i in 1..=steps {
        let t = i as f32 / steps as f32;
        let p = point(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        win.v
            .simulate_mouse_move(p, Some(MouseButton::Left), Default::default());
        redraw(cx, win);
    }
    win.v
        .simulate_mouse_up(to, MouseButton::Left, Default::default());
    redraw(cx, win);
}

#[gpui_kit::test]
fn dragging_a_column_edge_sizes_the_column_and_never_crashes(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx);
    let before = graph_w(cx, &win);
    let from = bounds(&mut win, "log-handle-1").center();
    drag(cx, &mut win, from, from + point(px(60.0), px(0.0)));
    let wider = graph_w(cx, &win);
    assert!(wider > before + 20.0, "wider: {before} -> {wider}");
    // Far past either end: clamped, no panic.
    let from = bounds(&mut win, "log-handle-1").center();
    drag(cx, &mut win, from, from + point(px(-5000.0), px(0.0)));
    let narrow = graph_w(cx, &win);
    assert!(narrow >= 1.0 && narrow < wider, "{narrow}");
    let from = bounds(&mut win, "log-handle-1").center();
    drag(cx, &mut win, from, from + point(px(9000.0), px(0.0)));
    assert!(graph_w(cx, &win).is_finite());
    let _ = (&win.prefs, shown(cx, &win));
}

/// What the settings file holds.
fn stored(win: &Win) -> String {
    std::fs::read_to_string(win.prefs.join("desktop.toml")).unwrap_or_default()
}

fn head_center(win: &mut Win, ix: usize) -> Point<Pixels> {
    let sel: &'static str = Box::leak(format!("log-head-{ix}").into_boxed_str());
    bounds(win, sel).center()
}

/// Presses on `from` and carries to `to` in steps, without releasing.
fn carry(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>, to: Point<Pixels>) {
    win.v
        .simulate_mouse_down(from, MouseButton::Left, Default::default());
    redraw(cx, win);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        win.v.simulate_mouse_move(
            point(from.x + (to.x - from.x) * t, from.y),
            Some(MouseButton::Left),
            Default::default(),
        );
        redraw(cx, win);
    }
}

#[gpui_kit::test]
fn dragging_a_header_moves_the_column_and_keeps_the_order(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx);
    assert_eq!(
        shown(cx, &win),
        [C::Ref, C::Graph, C::Message, C::Author, C::Date, C::Sha]
    );
    // Grab SHA (index 5) and carry it over the left half of Ref (index 0).
    let from = head_center(&mut win, 5);
    let to = point(bounds(&mut win, "log-head-0").origin.x + px(6.0), from.y);
    win.v
        .simulate_mouse_down(from, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    // A press that has not moved is no drag: no marker yet.
    assert!(win.v.debug_bounds("log-head-marker").is_none());
    win.v
        .simulate_mouse_up(from, MouseButton::Left, Default::default());
    carry(cx, &mut win, from, to);
    // While carried: the insertion bar and the ghost are drawn, nothing moved yet.
    assert!(win.v.debug_bounds("log-head-marker").is_some(), "marker");
    assert!(win.v.debug_bounds("log-head-ghost").is_some(), "ghost");
    assert_eq!(shown(cx, &win)[0], C::Ref);
    win.v
        .simulate_mouse_up(to, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    assert_eq!(
        shown(cx, &win),
        [C::Sha, C::Ref, C::Graph, C::Message, C::Author, C::Date]
    );
    assert!(win.v.debug_bounds("log-head-marker").is_none());
    let toml = stored(&win);
    assert!(toml.contains("log_columns_order"), "{toml}");
    let pos = |n: &str| toml.find(&format!("\"{n}\"")).unwrap_or(usize::MAX);
    assert!(pos("sha") < pos("ref"), "{toml}");
}

#[gpui_kit::test]
fn escape_while_carrying_a_header_moves_nothing(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx);
    let from = head_center(&mut win, 5);
    let to = point(bounds(&mut win, "log-head-0").origin.x + px(6.0), from.y);
    carry(cx, &mut win, from, to);
    assert!(win.v.debug_bounds("log-head-ghost").is_some());
    press(cx, win.window, "escape");
    redraw(cx, &mut win);
    assert!(win.v.debug_bounds("log-head-ghost").is_none());
    win.v
        .simulate_mouse_up(to, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    assert_eq!(
        shown(cx, &win),
        [C::Ref, C::Graph, C::Message, C::Author, C::Date, C::Sha]
    );
}

#[gpui_kit::test]
fn a_resize_after_a_reorder_still_follows_the_edge_it_holds(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx);
    // Author (index 3) dropped before Message: its edge is now a right edge.
    let from = head_center(&mut win, 3);
    let to = point(bounds(&mut win, "log-head-2").origin.x + px(6.0), from.y);
    drag(cx, &mut win, from, to);
    assert_eq!(
        shown(cx, &win),
        [C::Ref, C::Graph, C::Author, C::Message, C::Date, C::Sha]
    );
    let author_w = |cx: &mut TestAppContext, win: &Win| {
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).column_layout().author_w)
    };
    let before = author_w(cx, &win);
    let handle = bounds(&mut win, "log-handle-2").center();
    drag(cx, &mut win, handle, handle + point(px(40.0), px(0.0)));
    let after = author_w(cx, &win);
    assert!(after > before + 20.0, "{before} -> {after}");
}

/// Right-clicks the header cell `ix` and returns the labels of the chooser it opens, with the rows that
/// carry a rule above them.
fn right_click_head(
    cx: &mut TestAppContext,
    win: &mut Win,
    ix: usize,
) -> (Vec<String>, Vec<usize>) {
    let at = head_center(win, ix);
    win.v
        .simulate_mouse_down(at, MouseButton::Right, Default::default());
    win.v
        .simulate_mouse_up(at, MouseButton::Right, Default::default());
    redraw(cx, win);
    chooser(cx, win)
}

fn chooser(cx: &mut TestAppContext, win: &Win) -> (Vec<String>, Vec<usize>) {
    win.ws.read_with(cx, |ws, cx| {
        let menu = ws
            .log
            .read(cx)
            .menu()
            .expect("the column chooser is open")
            .read(cx);
        let mut labels = Vec::new();
        let mut rules = Vec::new();
        for item in menu.items() {
            match item.kind {
                gitpoulpi_desktop::panels::log::menu_items::Kind::Rule => rules.push(labels.len()),
                _ => labels.push(item.label.clone()),
            }
        }
        (labels, rules)
    })
}

/// Clicks the `ix`th row of the open chooser (rules not counted).
fn click_pick_row(cx: &mut TestAppContext, win: &mut Win, ix: usize) {
    let (_, rules) = chooser(cx, win);
    let at_ix = ix + rules.iter().filter(|r| **r <= ix).count();
    let sel: &'static str = Box::leak(format!("log-menu-row-{at_ix}").into_boxed_str());
    let at = bounds(win, sel).center();
    win.v.simulate_mouse_move(at, None, Default::default());
    win.v.simulate_click(at, Default::default());
    redraw(cx, win);
}

#[gpui_kit::test]
fn the_column_menu_has_the_terminal_uis_rows_with_a_separator_after_the_toggles(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_i18n::msg::log_draw as m;
    let mut win = open_drawn(cx);
    // Author is header 3.
    let (labels, rules) = right_click_head(cx, &mut win, 3);
    let always = m::ALWAYS_SHOWN.get();
    let expected: Vec<String> = [
        "[x] Ref".to_string(),
        "[x] Graph".to_string(),
        format!("[x] Message {always}"),
        "[x] Author".to_string(),
        "[x] Date".to_string(),
        "[ ] Changes".to_string(),
        "[x] SHA".to_string(),
        format!("[ ] {}", m::COLUMN_MENU_SCROLL.get()),
        m::column_menu_fit("Author"),
        m::COLUMN_MENU_FIT_ALL.get().to_string(),
        m::COLUMN_MENU_RESET.get().to_string(),
    ]
    .to_vec();
    assert_eq!(labels, expected);
    // The rule sits between the last column toggle and the first action, and nowhere else.
    assert_eq!(rules, [7]);
    assert!(win.v.debug_bounds("log-menu-row-8").is_some());
}

#[gpui_kit::test]
fn the_changes_column_is_shown_from_the_menu_with_the_files_and_lines_of_each_commit(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx);
    assert!(!shown(cx, &win).contains(&C::Changes), "hidden by default");
    let (labels, _) = right_click_head(cx, &mut win, 3);
    let ix = labels.iter().position(|l| l == "[ ] Changes").unwrap();
    click_pick_row(cx, &mut win, ix);
    // The chooser stays open on a toggle and the column appears, right of Date.
    assert_eq!(
        shown(cx, &win),
        [
            C::Ref,
            C::Graph,
            C::Message,
            C::Author,
            C::Date,
            C::Changes,
            C::Sha
        ]
    );
    assert!(stored(&win).contains("changes"), "{}", stored(&win));
    // Its header is drawn and each commit row asks the daemon for its numbers.
    assert!(win.v.debug_bounds("log-head-5").is_some());
    let oid = oid_of_head(&win._repo);
    wait_until(cx, "the commit's statistics", |cx| {
        cx.update_window(win.window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).commit_stat(oid).is_some())
    });
    redraw(cx, &mut win);
    let stat = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).commit_stat(oid))
        .unwrap();
    assert_eq!((stat.files, stat.insertions, stat.deletions), (1, 1, 0));
    let shown_cell = (0..4).any(|i| {
        let sel: &'static str = Box::leak(format!("log-changes-{i}").into_boxed_str());
        win.v.debug_bounds(sel).is_some()
    });
    assert!(shown_cell, "a Changes cell is on screen");
    // Hiding it again from the same menu.
    let (labels, _) = chooser(cx, &win);
    let ix = labels.iter().position(|l| l == "[x] Changes").unwrap();
    click_pick_row(cx, &mut win, ix);
    assert!(!shown(cx, &win).contains(&C::Changes));
}
