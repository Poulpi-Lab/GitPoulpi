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
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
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

/// Width of the line drawn in a column edge's band (1 px at rest, 2 px lit).
fn line_w(win: &mut Win, handle: &'static str) -> f32 {
    let sel: &'static str = Box::leak(format!("{handle}-line").into_boxed_str());
    f32::from(bounds(win, sel).size.width)
}

/// The Graph column's edges run over the header and the whole list, above the rows' graph canvases: a
/// real hover over a row lights the line, a press there grabs the edge (not the row), the drag sizes the
/// column and the line stays lit while held.
#[gpui_kit::test]
fn the_graph_columns_edges_light_up_over_the_whole_list_and_drag_from_the_rows(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx);
    let head = bounds(&mut win, "log-head-1");
    let graph = bounds(&mut win, "log-graph-0");
    let last_row = bounds(&mut win, "log-row-2");
    for handle in ["log-handle-0", "log-handle-1"] {
        let band = bounds(&mut win, handle);
        assert!(
            band.top() <= head.top(),
            "{handle} starts at the header: {band:?}"
        );
        assert!(
            band.bottom() >= last_row.bottom(),
            "{handle} runs over the list: {band:?}"
        );
        assert!(
            (f32::from(band.size.width) - 8.0).abs() < 0.5,
            "an 8 px band: {band:?}"
        );
    }
    // The Graph column's two edges: its left (the Ref column's right edge) and its right.
    let left = bounds(&mut win, "log-handle-0");
    let right = bounds(&mut win, "log-handle-1");
    assert!((f32::from(left.center().x) - f32::from(graph.left())).abs() < 0.5);
    assert!((f32::from(right.center().x) - f32::from(graph.right())).abs() < 0.5);

    // A real hover over the first row's graph, on the right edge: the line lights up.
    let on_row = point(right.center().x, graph.center().y);
    assert_eq!(line_w(&mut win, "log-handle-1"), 1.0, "at rest");
    win.v.simulate_mouse_move(on_row, None, Default::default());
    redraw(cx, &mut win);
    assert_eq!(line_w(&mut win, "log-handle-1"), 2.0, "lit on hover");

    // Pressed there, over the row: the edge is grabbed (the row is not clicked), held it stays lit, and
    // the drag widens the Graph column.
    let selected = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).selected_row());
    let before = graph_w(cx, &win);
    win.v
        .simulate_mouse_down(on_row, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    let moved = on_row + point(px(50.0), px(0.0));
    win.v
        .simulate_mouse_move(moved, Some(MouseButton::Left), Default::default());
    redraw(cx, &mut win);
    assert_eq!(line_w(&mut win, "log-handle-1"), 2.0, "lit while dragged");
    win.v
        .simulate_mouse_up(moved, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    let after = graph_w(cx, &win);
    assert!(after > before + 30.0, "{before} -> {after}");
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).selected_row()),
        selected,
        "the press went to the edge, not the row"
    );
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
    // Author (index 3) dropped before Message: its edge is now a right edge. Pressed on its label's
    // start: the funnel beside the label is a button of its own.
    let author = bounds(&mut win, "log-head-3");
    let from = point(author.origin.x + px(12.0), author.center().y);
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

/// The open chooser's rows without their boxes (`[x] Ref` is `Ref`), and the rows with a rule above.
fn chooser(cx: &mut TestAppContext, win: &Win) -> (Vec<String>, Vec<usize>) {
    win.ws.read_with(cx, |ws, cx| {
        let log = ws.log.read(cx);
        assert!(log.column_chooser_open(), "the column chooser is open");
        let labels = log
            .column_chooser_labels()
            .iter()
            .map(|l| {
                l.strip_prefix("[x] ")
                    .or_else(|| l.strip_prefix("[ ] "))
                    .unwrap_or(l)
                    .to_string()
            })
            .collect();
        (labels, log.column_chooser_rules())
    })
}

fn click_pick_row(cx: &mut TestAppContext, win: &mut Win, ix: usize) {
    let sel: &'static str = Box::leak(format!("log-chooser-row-{ix}").into_boxed_str());
    let at = bounds(win, sel).center();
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
        "Ref".to_string(),
        "Graph".to_string(),
        format!("Message {always}"),
        "Author".to_string(),
        "Date".to_string(),
        "Changes".to_string(),
        "SHA".to_string(),
        m::COLUMN_MENU_SCROLL.get().to_string(),
        m::column_menu_fit("Author"),
        m::COLUMN_MENU_FIT_ALL.get().to_string(),
        m::COLUMN_MENU_RESET.get().to_string(),
    ]
    .to_vec();
    assert_eq!(labels, expected);
    // The rule sits between the last column toggle and the first action, and nowhere else.
    assert_eq!(rules, [7]);
    assert!(win.v.debug_bounds("log-chooser-row-7").is_some());
}

#[gpui_kit::test]
fn the_changes_column_is_shown_from_the_menu_with_the_files_and_lines_of_each_commit(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx);
    assert!(!shown(cx, &win).contains(&C::Changes), "hidden by default");
    let (labels, _) = right_click_head(cx, &mut win, 3);
    let ix = labels.iter().position(|l| l == "Changes").unwrap();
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
    let ix = labels.iter().position(|l| l == "Changes").unwrap();
    click_pick_row(cx, &mut win, ix);
    assert!(!shown(cx, &win).contains(&C::Changes));
}

// -- the controls inside the header and the column edges at rest ------------------------------------------

fn held(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_gesture_held())
}

/// Whether the author filter popup (the funnel's) is open.
fn author_list_open(cx: &mut TestAppContext, win: &Win) -> bool {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).author_popup_open())
}

/// A press on the Author header's funnel is the funnel's: released where it was pressed, it opens the
/// author filter; moved past the carry distance first, it still carries nothing. No column is picked,
/// moved or sized, and no header or edge gesture is ever held.
#[gpui_kit::test]
fn a_press_on_the_author_funnel_opens_the_filter_and_never_drags_the_column(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx);
    let order = shown(cx, &win);
    let widths = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    let at = bounds(&mut win, "author-funnel").center();

    // Press and release on the funnel.
    win.v
        .simulate_mouse_down(at, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    assert!(!held(cx, &win), "a press on the funnel holds no header");
    win.v
        .simulate_mouse_up(at, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    assert!(
        author_list_open(cx, &win),
        "the funnel opens the author filter"
    );
    assert!(!held(cx, &win));
    assert_eq!(shown(cx, &win), order);
    let picked = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).picked_column());
    assert_eq!(picked, None, "the funnel does not pick the column");
    win.v.simulate_keystrokes("escape");
    redraw(cx, &mut win);
    assert!(!author_list_open(cx, &win), "Esc closes the list");

    // Pressed, then moved a few pixels (past the carry distance) with the button down: nothing is carried.
    let at = bounds(&mut win, "author-funnel").center();
    win.v
        .simulate_mouse_down(at, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    for dx in [3.0, 6.0, 12.0, 30.0] {
        win.v.simulate_mouse_move(
            at + point(px(dx), px(0.0)),
            Some(MouseButton::Left),
            Default::default(),
        );
        redraw(cx, &mut win);
        assert!(!held(cx, &win), "moved {dx} px: no header held");
        assert!(win.v.debug_bounds("log-head-marker").is_none(), "no marker");
        assert!(win.v.debug_bounds("log-head-ghost").is_none(), "no ghost");
    }
    win.v.simulate_mouse_up(
        at + point(px(30.0), px(0.0)),
        MouseButton::Left,
        Default::default(),
    );
    redraw(cx, &mut win);
    assert_eq!(shown(cx, &win), order, "the column order is unchanged");
    let after = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    assert_eq!(after, widths, "the column widths are unchanged");
    assert!(!stored(&win).contains("log_columns_order"), "nothing saved");
}

/// The thin solid fills (at most 2.5 px wide, a few rows tall) of the last frame that cross `area`: the
/// vertical lines drawn there.
fn vertical_lines_in(
    cx: &mut TestAppContext,
    win: &Win,
    area: Bounds<Pixels>,
) -> Vec<crate::gesture_common::Painted> {
    crate::gesture_common::fills(cx, win.window)
        .into_iter()
        .filter(|p| {
            p.bounds.size.width <= px(2.5)
                && p.bounds.size.height >= px(6.0)
                && p.bounds.intersects(&area)
        })
        .collect()
}

/// The handles of the column edges drawn, with their bands.
fn handles(win: &mut Win) -> Vec<(&'static str, Bounds<Pixels>)> {
    (0..6)
        .filter_map(|i| {
            let sel: &'static str = Box::leak(format!("log-handle-{i}").into_boxed_str());
            win.v.debug_bounds(sel).map(|b| (sel, b))
        })
        .collect()
}

/// A 3 px strip down the middle of a band, from `top` to `bottom`.
fn line_strip(band: Bounds<Pixels>, top: Pixels, bottom: Pixels) -> Bounds<Pixels> {
    Bounds::new(
        point(band.center().x - px(1.5), top),
        gpui_kit::size(px(3.0), bottom - top),
    )
}

/// The terminal UI's column edges (`ui.column_resize = "line"`): at rest a muted tick in the header's gap
/// cell and nothing down the body rows; the hovered edge lit as an accent line down the whole table. So
/// the idle Log shows each edge on the header row only, hovering a header (not an edge) changes nothing,
/// and the edge under the pointer lights over the list too.
#[gpui_kit::test]
fn the_column_edges_rest_as_header_ticks_and_light_down_the_list_only_when_hovered(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx);
    let head = bounds(&mut win, "log-head-0");
    let last_row = bounds(&mut win, "log-row-2");
    let list_top = head.bottom() + px(2.0);
    let edges = handles(&mut win);
    assert!(edges.len() >= 3, "{edges:?}");
    let accent = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().accent);
    let is_accent = move |c: gpui_kit::Hsla| {
        (c.h - accent.h).abs() < 0.01
            && (c.s - accent.s).abs() < 0.01
            && (c.l - accent.l).abs() < 0.01
    };

    let check_rest = |cx: &mut TestAppContext, win: &mut Win, when: &str| {
        for (sel, band) in &edges {
            let in_list = line_strip(*band, list_top, last_row.bottom());
            let lines = vertical_lines_in(cx, win, in_list);
            assert!(
                lines.is_empty(),
                "{when}: {sel} draws a line down the list: {lines:?}"
            );
            let in_head = line_strip(*band, head.top() + px(2.0), head.bottom() - px(2.0));
            let ticks = vertical_lines_in(cx, win, in_head);
            assert!(
                !ticks.is_empty(),
                "{when}: {sel} has its tick on the header row"
            );
            assert!(
                ticks.iter().all(|t| !is_accent(t.color)),
                "{when}: {sel}'s resting tick is not lit: {ticks:?}"
            );
        }
    };
    check_rest(cx, &mut win, "idle");

    // The pointer over the middle of the widest header (no edge there): still no line down the list.
    let widest = (0..8)
        .filter_map(|i| {
            let sel: &'static str = Box::leak(format!("log-head-{i}").into_boxed_str());
            win.v.debug_bounds(sel)
        })
        .max_by(|a, b| a.size.width.partial_cmp(&b.size.width).unwrap())
        .unwrap();
    win.v
        .simulate_mouse_move(widest.center(), None, Default::default());
    redraw(cx, &mut win);
    check_rest(cx, &mut win, "header hovered");

    // The pointer on an edge, over a row: that edge lights down the whole list, the others stay at rest.
    let (sel, band) = edges[1];
    let on_row = point(band.center().x, bounds(&mut win, "log-row-1").center().y);
    win.v.simulate_mouse_move(on_row, None, Default::default());
    redraw(cx, &mut win);
    let lit = vertical_lines_in(cx, &win, line_strip(band, list_top, last_row.bottom()));
    assert!(
        lit.iter().any(|p| is_accent(p.color)
            && p.bounds.top() <= list_top
            && p.bounds.bottom() >= last_row.bottom() - px(1.0)),
        "{sel} lights down the list: {lit:?}"
    );
    for (other, band) in edges.iter().filter(|(s, _)| *s != sel) {
        let lines = vertical_lines_in(cx, &win, line_strip(*band, list_top, last_row.bottom()));
        assert!(
            lines.is_empty(),
            "{other} stays dark while {sel} is hovered: {lines:?}"
        );
    }
}

/// The desktop has no "Column resizing" setting any more: a `desktop.toml` an older build wrote with
/// `column_resize = "header"` is ignored and the edges stay the line ones (a resting tick in the header's
/// gap), still dragged to size a column.
#[gpui_kit::test]
fn an_old_header_column_resize_value_is_ignored_and_the_edges_stay_lines(cx: &mut TestAppContext) {
    let repo = repo();
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    std::fs::write(
        path.join("desktop.toml"),
        "[ui]\ncolumn_resize = \"header\"\n",
    )
    .unwrap();
    let (window, ws) = open(cx, repo.root(), &path);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
    let mut win = Win {
        window,
        ws,
        v,
        prefs: path,
        _repo: repo,
    };
    redraw(cx, &mut win);
    let band = bounds(&mut win, "log-handle-1");
    assert!(
        win.v.debug_bounds("log-handle-1-tick").is_some(),
        "the line mode's resting tick is there: {band:?}"
    );
    let before = graph_w(cx, &win);
    let from = band.center();
    drag(cx, &mut win, from, from + point(px(60.0), px(0.0)));
    let wider = graph_w(cx, &win);
    assert!(wider > before + 20.0, "wider: {before} -> {wider}");
}

/// A click on a column header (the Graph one here) has no action, as in the terminal UI: no column is picked,
/// nothing stays lit, and the pointer moved afterwards with the button up carries nothing (a quick click used
/// to leave the header armed, so the next move picked it up).
#[gpui_kit::test]
fn a_click_on_a_column_header_lights_nothing_and_carries_nothing(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx);
    let order = shown(cx, &win);
    let at = head_center(&mut win, 1);
    win.v.simulate_mouse_move(at, None, Default::default());
    redraw(cx, &mut win);
    win.v
        .simulate_mouse_down(at, MouseButton::Left, Default::default());
    win.v
        .simulate_mouse_up(at, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    let picked = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).picked_column());
    assert_eq!(picked, None, "a click picks no column");
    // The pointer still on the header after the click: no fill under it (the terminal UI's header has no
    // hover fill, it has no click action).
    let head = bounds(&mut win, "log-head-1");
    let hover = crate::gesture_common::window_skin(cx).hover;
    let lit: Vec<_> = crate::gesture_common::fills(cx, win.window)
        .into_iter()
        .filter(|p| {
            crate::gesture_common::within(&p.bounds, &head)
                && p.bounds.size.width * 2.0 > head.size.width
                && p.color == hover
        })
        .collect();
    assert!(lit.is_empty(), "the hovered header is lit: {lit:?}");
    for dx in [20.0, 60.0, 200.0] {
        win.v
            .simulate_mouse_move(at + point(px(dx), px(30.0)), None, Default::default());
        redraw(cx, &mut win);
        assert!(!held(cx, &win), "moved {dx} px, button up: no header held");
        assert!(win.v.debug_bounds("log-head-ghost").is_none(), "no ghost");
    }
    assert_eq!(shown(cx, &win), order, "the column order is unchanged");
}
