//! Real-gesture tests of the Log's column edges and of a row of columns wider than the pane (the `scroll`
//! layout): a double click on any column edge fits that column, Message included; Shift + the wheel (or a
//! sideways wheel) and the horizontal scrollbar scroll the columns; and no edge is drawn, or grabbed,
//! outside the Log. Every step is a mouse event on the drawn window, never a call into the panel.

use crate::commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_app::palette::vocab::log_table::LogColumn as C;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::prefs::Col;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    point, px, AnyWindowHandle, AppContext as _, Bounds, Entity, Modifiers, MouseButton, Pixels,
    Point, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
};

fn repo() -> FixtureRepo {
    isolate_process_env();
    FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file(
            "a.txt",
            "a\n",
            "add a, with a subject long enough to be wider than the Message column of the Log in a narrow pane",
        )
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build()
}

struct Win {
    window: AnyWindowHandle,
    ws: Entity<Workspace>,
    v: VisualTestContext,
    _repo: FixtureRepo,
}

/// Opens the Log in a `width` x 1000 window, with `desktop_toml` as the settings file.
fn open_drawn(cx: &mut TestAppContext, width: f32, desktop_toml: &str) -> Win {
    open_repo(cx, repo(), width, desktop_toml)
}

fn open_repo(cx: &mut TestAppContext, repo: FixtureRepo, width: f32, desktop_toml: &str) -> Win {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    std::fs::write(path.join("desktop.toml"), desktop_toml).unwrap();
    let (window, ws) = open(cx, repo.root(), &path);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    run(cx, window, "palette.focus_log");
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(width), px(1000.0)));
    let mut win = Win {
        window,
        ws,
        v,
        _repo: repo,
    };
    redraw(cx, &mut win);
    win
}

/// The `scroll` layout in a window whose Log is narrower than the default widths and Message's floor.
fn open_overflowing(cx: &mut TestAppContext) -> Win {
    open_drawn(cx, 1400.0, SCROLL)
}

const SCROLL: &str = "[ui]\nlog_columns_layout = \"scroll\"\n";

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

fn bounds(win: &mut Win, sel: &str) -> Bounds<Pixels> {
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    win.v
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel} is not on screen"))
}

fn drawn(win: &mut Win, sel: &str) -> bool {
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    win.v.debug_bounds(sel).is_some()
}

/// The preferred width of `col`.
fn pref(cx: &mut TestAppContext, win: &Win, col: Col) -> f32 {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs().get(col))
}

/// The Message column's drawn width.
fn message_w(cx: &mut TestAppContext, win: &Win) -> f32 {
    win.ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_layout().message_w)
}

/// A real double click: two presses and releases, the second with a click count of two, with frames in
/// between as on a screen.
fn double_click(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_move(at, None, Modifiers::default());
    redraw(cx, win);
    for count in [1, 2] {
        win.v.simulate_event(gpui_kit::MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
            first_mouse: false,
        });
        redraw(cx, win);
        win.v.simulate_event(gpui_kit::MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: count,
        });
        redraw(cx, win);
    }
}

/// A real drag: press on `from`, move in steps to `to`, release.
fn drag(cx: &mut TestAppContext, win: &mut Win, from: Point<Pixels>, to: Point<Pixels>) {
    win.v.simulate_mouse_move(from, None, Modifiers::default());
    redraw(cx, win);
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

/// The wheel over `at`: `dx` / `dy` pixels, with `modifiers` held.
fn wheel(
    cx: &mut TestAppContext,
    win: &mut Win,
    at: Point<Pixels>,
    dx: f32,
    dy: f32,
    m: Modifiers,
) {
    win.v.simulate_mouse_move(at, None, m);
    win.v.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(dx), px(dy))),
        modifiers: m,
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    redraw(cx, win);
}

fn shift() -> Modifiers {
    Modifiers {
        shift: true,
        ..Default::default()
    }
}

/// The left edge of the first header cell: where the row of columns starts (it moves left as the row is
/// scrolled sideways).
fn row_start(win: &mut Win) -> f32 {
    f32::from(bounds(win, "log-head-0").left())
}

/// The drawn width of `col` (Message's included).
fn width_of(cx: &mut TestAppContext, win: &Win, col: C) -> f32 {
    let l = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    match col {
        C::Ref => l.ref_w,
        C::Graph => l.graph_w,
        C::Author => l.author_w,
        C::Date => l.date_w,
        C::Sha => l.sha_w,
        C::Message => l.message_w,
        C::Changes => panic!("Changes is not shown here"),
    }
}

/// The border on the right of header cell `i` (what the eye takes for that column's separator), scrolled
/// into the Log first with Shift + the wheel when it is not inside it.
fn border_right_of(cx: &mut TestAppContext, win: &mut Win, i: usize) -> Point<Pixels> {
    let centre = bounds(win, "pane-centre");
    let sel = format!("log-head-{i}");
    let inside = |win: &mut Win| {
        let b = bounds(win, &sel);
        let at = point(b.right(), b.center().y);
        (at.x > centre.left() + px(10.0) && at.x < centre.right() - px(10.0)).then_some(at)
    };
    if let Some(at) = inside(win) {
        return at;
    }
    let over = bounds(win, "log-row-1").center();
    wheel(cx, win, over, 5000.0, 0.0, Modifiers::default());
    for _ in 0..80 {
        if let Some(at) = inside(win) {
            return at;
        }
        wheel(cx, win, over, 0.0, -60.0, shift());
    }
    panic!("the border right of {sel} could not be scrolled into the Log");
}

/// The `scroll` layout with the columns wider than the pane, as the terminal UI's grips: the separator on
/// the right of each column, Message included, is that column's. A drag of it widens that column (the
/// separator follows the pointer), and a double click on it fits that column to its content again. The row
/// is scrolled with Shift + the wheel to reach the separators past the pane.
///
/// Falsified on the code before the fix: the separators right of Message were the next column's left
/// edges (Author's border fitted and dragged Date, Message had none), so the column's width did not follow
/// (red).
#[gpui_kit::test]
fn the_separator_right_of_each_column_drags_and_fits_that_column_in_the_scroll_layout(
    cx: &mut TestAppContext,
) {
    let mut win = open_overflowing(cx);
    let shown = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).shown_columns());
    assert!(
        shown.contains(&C::Message) && shown.contains(&C::Author),
        "{shown:?}"
    );
    for (i, col) in shown.iter().copied().enumerate() {
        let at = border_right_of(cx, &mut win, i);
        double_click(cx, &mut win, at);
        let fitted = width_of(cx, &win, col);
        let at = border_right_of(cx, &mut win, i);
        drag(cx, &mut win, at, at + point(px(60.0), px(0.0)));
        let dragged = width_of(cx, &win, col);
        assert!(
            (dragged - fitted - 60.0).abs() < 2.0,
            "{col:?}: dragging its right separator 60 px widens it as much: {fitted} -> {dragged}"
        );
        let at = border_right_of(cx, &mut win, i);
        double_click(cx, &mut win, at);
        let again = width_of(cx, &win, col);
        assert!(
            (again - fitted).abs() < 1.0,
            "{col:?}: a double click on its right separator fits it: fitted {fitted}, dragged {dragged}, now {again}"
        );
    }
}

/// A double click on every sized column's edge fits that column to its content, as the terminal UI's
/// double click on a column boundary: fitted once, dragged away from that width, fitted again, the column
/// comes back to the same width.
///
/// Falsified: with the edges' double press doing nothing, the second fit leaves the dragged width (red).
#[gpui_kit::test]
fn a_double_click_on_every_column_edge_fits_that_column(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, 1920.0, "");
    double_click_every_edge(cx, &mut win, "fit");
}

/// Where the edge drawn as `sel` is, once inside the Log: when it is not, the row is scrolled back to its
/// start and then right with Shift + the wheel until it is.
fn reveal(cx: &mut TestAppContext, win: &mut Win, sel: &str) -> Point<Pixels> {
    let centre = bounds(win, "pane-centre");
    let inside = |win: &mut Win| {
        let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
        win.v
            .debug_bounds(sel)
            .map(|b| b.center())
            .filter(|c| c.x > centre.left() + px(10.0) && c.x < centre.right() - px(10.0))
    };
    if let Some(at) = inside(win) {
        return at;
    }
    let over = bounds(win, "log-row-1").center();
    wheel(cx, win, over, 5000.0, 0.0, Modifiers::default());
    for _ in 0..80 {
        if let Some(at) = inside(win) {
            return at;
        }
        wheel(cx, win, over, 0.0, -60.0, shift());
    }
    panic!("{sel} could not be scrolled into the Log");
}

fn double_click_every_edge(cx: &mut TestAppContext, win: &mut Win, layout: &str) {
    for col in Col::ALL {
        let sel = format!("log-handle-{}", col as usize);
        let at = reveal(cx, win, &sel);
        double_click(cx, win, at);
        let fitted = pref(cx, win, col);
        // Away from the fitted width: in the `fit` layout a column right of Message holds its edge on its
        // left, so the way that widens it is to the left; whichever way moves it.
        let at = reveal(cx, win, &sel);
        drag(cx, win, at, at + point(px(60.0), px(0.0)));
        if (pref(cx, win, col) - fitted).abs() < 20.0 {
            let at = reveal(cx, win, &sel);
            drag(cx, win, at, at - point(px(120.0), px(0.0)));
        }
        let dragged = pref(cx, win, col);
        assert!(
            (dragged - fitted).abs() > 20.0,
            "{layout} {col:?}: the drag moved the edge: {fitted} -> {dragged}"
        );
        let at = reveal(cx, win, &sel);
        double_click(cx, win, at);
        let again = pref(cx, win, col);
        assert!(
            (again - fitted).abs() < 1.0,
            "{layout} {col:?}: the double click fits the column again: fitted {fitted}, dragged {dragged}, now {again}"
        );
        assert!(
            !win.ws
                .read_with(cx, |ws, cx| ws.log.read(cx).column_gesture_held()),
            "{layout} {col:?}: nothing is held after the double click"
        );
    }
}

/// The Message column's own edge (the one on its right, in the `scroll` layout where every column keeps its
/// width) fits Message to its content on a double click, as the terminal UI's: the long subject is drawn
/// whole and the row grows. A drag of that edge sizes Message. The keys are its twin: `Shift+C` then `Tab`
/// to Message, `[` narrows it, `=` fits it.
///
/// Falsified: with Message given no edge of its own, the first assertion fails (red); with its double
/// press doing nothing, the fit is not seen (red).
#[gpui_kit::test]
fn a_double_click_on_the_message_columns_edge_fits_message(cx: &mut TestAppContext) {
    let mut win = open_drawn(cx, 1920.0, "[ui]\nlog_columns_layout = \"scroll\"\n");
    assert!(
        drawn(&mut win, "log-handle-message"),
        "Message has its own edge in the scroll layout"
    );
    let before = message_w(cx, &win);
    let at = reveal(cx, &mut win, "log-handle-message");
    double_click(cx, &mut win, at);
    let fitted = message_w(cx, &win);
    assert!(
        (fitted - before).abs() > 20.0,
        "the double click fitted Message to the long subject: {before} -> {fitted}"
    );
    let at = reveal(cx, &mut win, "log-handle-message");
    drag(cx, &mut win, at, at + point(px(-80.0), px(0.0)));
    let dragged = message_w(cx, &win);
    assert!(
        (fitted - 80.0 - dragged).abs() < 2.0,
        "the drag sized Message: {fitted} -> {dragged}"
    );
    let at = reveal(cx, &mut win, "log-handle-message");
    double_click(cx, &mut win, at);
    assert!(
        (message_w(cx, &win) - fitted).abs() < 1.0,
        "fitted again: {}",
        message_w(cx, &win)
    );

    // The keys: Message picked, `[` narrows it, `=` fits it again.
    press(cx, win.window, "shift-c");
    for _ in 0..6 {
        let picked = win
            .ws
            .read_with(cx, |ws, cx| ws.log.read(cx).picked_column());
        if picked == Some(C::Message) {
            break;
        }
        press(cx, win.window, "tab");
    }
    press(cx, win.window, "[");
    redraw(cx, &mut win);
    let narrower = message_w(cx, &win);
    assert!(
        narrower < fitted - 5.0,
        "`[` narrowed Message: {fitted} -> {narrower}"
    );
    press(cx, win.window, "=");
    redraw(cx, &mut win);
    assert!(
        (message_w(cx, &win) - fitted).abs() < 1.0,
        "`=` fitted Message: {}",
        message_w(cx, &win)
    );
}

/// Columns wider than the pane (the `scroll` layout): Shift + the vertical wheel and a sideways wheel scroll
/// the header and the rows together, never past either end; a plain wheel does not. A horizontal scrollbar
/// sits on the Log's bottom edge and its thumb drags the row; with the columns fitting the pane there is none.
#[gpui_kit::test]
fn shift_wheel_and_the_horizontal_scrollbar_scroll_overflowing_columns(cx: &mut TestAppContext) {
    let mut win = open_overflowing(cx);
    let start = row_start(&mut win);
    let over = bounds(&mut win, "log-row-1").center();

    // A plain vertical wheel leaves the columns where they are.
    wheel(cx, &mut win, over, 0.0, -120.0, Modifiers::default());
    assert_eq!(
        row_start(&mut win),
        start,
        "a vertical wheel scrolls no column"
    );

    // Shift + the wheel down: the row goes left (scrolled right), the header with it.
    wheel(cx, &mut win, over, 0.0, -120.0, shift());
    let after = row_start(&mut win);
    assert!(
        after < start - 50.0,
        "Shift+wheel scrolled sideways: {start} -> {after}"
    );
    let row_cell = bounds(&mut win, "log-row-1");
    assert!(row_cell.left() <= bounds(&mut win, "pane-centre").left() + px(2.0));

    // A sideways wheel (a trackpad, a tilt wheel) back to the start, and never past it.
    wheel(cx, &mut win, over, 400.0, 0.0, Modifiers::default());
    assert_eq!(
        row_start(&mut win),
        start,
        "back at the start, never past it"
    );

    // Never past the end: the last column's right end stays inside the Log.
    for _ in 0..30 {
        wheel(cx, &mut win, over, 0.0, -240.0, shift());
    }
    let end = row_start(&mut win);
    assert!(end < start - 100.0, "{start} -> {end}");
    wheel(cx, &mut win, over, 0.0, -240.0, shift());
    assert_eq!(row_start(&mut win), end, "stops at the end");

    // The horizontal scrollbar: on the Log's bottom edge, inside the Log; its thumb dragged left brings the
    // row back towards the start.
    assert!(drawn(&mut win, "log-hscrollbar"), "a horizontal scrollbar");
    let bar = bounds(&mut win, "log-hscrollbar");
    let centre = bounds(&mut win, "pane-centre");
    assert!(
        bar.left() >= centre.left() - px(1.0) && bar.right() <= centre.right() + px(1.0),
        "the bar is inside the Log: {bar:?} vs {centre:?}"
    );
    let thumb = point(bar.right() - px(20.0), bar.center().y);
    drag(cx, &mut win, thumb, thumb - point(px(200.0), px(0.0)));
    let dragged = row_start(&mut win);
    assert!(
        dragged > end + 50.0,
        "the thumb dragged the row: {end} -> {dragged}"
    );

    // The fit layout: the columns fit the pane, no scrollbar, the wheel scrolls nothing sideways.
    run(cx, win.window, "log_columns.layout");
    redraw(cx, &mut win);
    assert!(
        !drawn(&mut win, "log-hscrollbar"),
        "no scrollbar while the columns fit"
    );
    let fit_start = row_start(&mut win);
    wheel(cx, &mut win, over, 0.0, -120.0, shift());
    assert_eq!(row_start(&mut win), fit_start);
}

/// The thin solid fills (column lines and ticks) of the last frame on the header row, outside `inside`.
fn lines_outside(
    cx: &mut TestAppContext,
    win: &mut Win,
    inside: Bounds<Pixels>,
) -> Vec<crate::gesture_common::Painted> {
    let head = bounds(win, "log-head-0");
    crate::gesture_common::fills(cx, win.window)
        .into_iter()
        .filter(|p| {
            p.bounds.size.width <= px(2.5)
                && p.bounds.size.height >= px(6.0)
                && p.bounds.top() < head.bottom()
                && p.bounds.bottom() > head.top()
                // The pane splitters on either side of the centre pane are lines of their own.
                && (p.bounds.left() > inside.right() + px(4.0)
                    || p.bounds.right() < inside.left() - px(4.0))
        })
        .collect()
}

/// Columns wider than the pane: the edges past the Log's right end are neither drawn over the commit
/// details pane nor grabbed there (a press on the details pane holds no column edge), and the edges
/// scrolled past its left end are not drawn over the Refs pane.
#[gpui_kit::test]
fn the_column_edges_stay_inside_the_log_when_the_columns_overflow(cx: &mut TestAppContext) {
    let mut win = open_overflowing(cx);
    let centre = bounds(&mut win, "pane-centre");
    let right = bounds(&mut win, "pane-right");
    // Where the header cells laid out past the Log end: column edges with nothing of the Log under them.
    let past: Vec<Pixels> = (0..8)
        .filter_map(|i| {
            let sel: &'static str = Box::leak(format!("log-head-{i}").into_boxed_str());
            win.v.debug_bounds(sel)
        })
        .map(|b| b.right())
        .filter(|x| *x > right.left() + px(10.0) && *x < right.right() - px(10.0))
        .collect();
    assert!(
        !past.is_empty(),
        "some column edges lie on the details pane"
    );
    let stray = lines_outside(cx, &mut win, centre);
    assert!(stray.is_empty(), "lines drawn outside the Log: {stray:?}");

    // A press where an edge past the Log would be, on the details pane: no edge is held, no width changes.
    let on_details = point(past[0], right.top() + px(40.0));
    assert!(
        right.contains(&on_details),
        "{on_details:?} is on the details pane"
    );
    let before = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs());
    win.v
        .simulate_mouse_move(on_details, None, Default::default());
    redraw(cx, &mut win);
    win.v
        .simulate_mouse_down(on_details, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    assert!(
        !win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).column_gesture_held()),
        "a press on the details pane holds no column edge"
    );
    win.v
        .simulate_mouse_up(on_details, MouseButton::Left, Default::default());
    redraw(cx, &mut win);
    assert_eq!(
        win.ws
            .read_with(cx, |ws, cx| ws.log.read(cx).column_prefs()),
        before
    );

    // Scrolled to the end: the first edges lie left of the Log, and draw nothing over the Refs pane.
    let over = bounds(&mut win, "log-row-1").center();
    for _ in 0..30 {
        wheel(cx, &mut win, over, 0.0, -240.0, shift());
    }
    let stray = lines_outside(cx, &mut win, centre);
    assert!(
        stray.is_empty(),
        "lines drawn outside the Log once scrolled: {stray:?}"
    );
}

/// A Log of `n` commits.
fn long_repo(n: usize) -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 0..n {
        b = b
            .commit_file("f.txt", &format!("{i}\n"), &format!("change {i}"))
            .unwrap();
    }
    b.build()
}

/// With the columns overflowing and the horizontal scrollbar over the list: a sideways wheel and Shift + the
/// wheel scroll the columns and no row, the plain wheel still scrolls the rows (and nothing sideways), and
/// the list still follows the selection moved by the keys, with the row scrolled sideways.
///
/// Falsified: with the sideways wheel caught after the list (the bubble phase), the list scrolls the rows
/// down five rows too (red).
#[gpui_kit::test]
fn the_wheel_and_the_selection_still_scroll_the_rows_when_the_columns_overflow(
    cx: &mut TestAppContext,
) {
    let mut win = open_repo(cx, long_repo(80), 1400.0, SCROLL);
    wait_until(cx, "every commit", |cx| {
        win.ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 80
    });
    redraw(cx, &mut win);
    assert!(drawn(&mut win, "log-hscrollbar"), "the columns overflow");
    let over = bounds(&mut win, "log-row-3").center();
    let top = bounds(&mut win, "log-row-0").top();
    // A sideways wheel, then Shift + the wheel: the columns scroll, the rows stay where they are (the list
    // used to take a sideways delta as a vertical scroll of its own).
    let before = row_start(&mut win);
    wheel(cx, &mut win, over, -120.0, 0.0, Modifiers::default());
    wheel(cx, &mut win, over, 0.0, -120.0, shift());
    let start = row_start(&mut win);
    assert!(
        start < before - 100.0,
        "scrolled sideways: {before} -> {start}"
    );
    assert_eq!(
        win.v.debug_bounds("log-row-0").map(|b| b.top()),
        Some(top),
        "the rows did not scroll"
    );
    wheel(cx, &mut win, over, 0.0, -400.0, Modifiers::default());
    let moved = win
        .v
        .debug_bounds("log-row-0")
        .is_none_or(|b| b.top() < top - px(100.0));
    assert!(moved, "the wheel scrolled the rows down");
    assert_eq!(row_start(&mut win), start, "and nothing sideways");

    // The keys move the selection far down: the list follows it.
    wheel(cx, &mut win, over, 0.0, 4000.0, Modifiers::default());
    let first = bounds(&mut win, "log-row-0").center();
    crate::gesture_common::click_at(cx, win.window, first, Modifiers::default());
    redraw(cx, &mut win);
    for _ in 0..60 {
        press(cx, win.window, "down");
    }
    redraw(cx, &mut win);
    let selected = win
        .ws
        .read_with(cx, |ws, cx| ws.log.read(cx).selected_row());
    assert!(selected >= 50, "the selection moved down: {selected}");
    let row = bounds(&mut win, &format!("log-row-{selected}"));
    let centre = bounds(&mut win, "pane-centre");
    assert!(
        row.top() >= centre.top() && row.bottom() <= centre.bottom(),
        "the selected row is in view: {row:?} in {centre:?}"
    );
    assert_eq!(
        row_start(&mut win),
        start,
        "still scrolled sideways as it was"
    );
}

/// The wheel exactly as Windows delivers it (`gpui-pre-windows`): no pointer move with it, `Lines` deltas.
/// A tilt wheel or a touchpad's sideways swipe right (`WM_MOUSEHWHEEL`, +120) is `x: -3` lines; Shift + the
/// wheel down (`WM_MOUSEWHEEL`, -120, Shift held) is `x: -3` lines with Shift set (the toolkit swaps the axes).
fn windows_wheel(
    cx: &mut TestAppContext,
    win: &mut Win,
    at: Point<Pixels>,
    lines_x: f32,
    shift_held: bool,
) {
    let m = if shift_held {
        shift()
    } else {
        Modifiers::default()
    };
    win.v.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Lines(point(lines_x, 0.0)),
        modifiers: m,
        touch_phase: gpui_kit::TouchPhase::Moved,
        source: gpui_kit::ScrollSource::Pointer,
    });
    redraw(cx, win);
}

/// After a key press the wheel still scrolls the columns, over the rows and over the header, with the event
/// shapes Windows sends and no pointer move in between (a wheel notch or a touchpad swipe moves none).
///
/// Falsified: with the catcher guarded by `is_hovered` (true only once the pointer moved after the last key),
/// none of these scrolled anything, which is what the owner saw on Windows.
#[gpui_kit::test]
fn after_a_key_the_windows_wheel_shapes_scroll_the_columns_over_the_rows_and_the_header(
    cx: &mut TestAppContext,
) {
    let mut win = open_overflowing(cx);
    let start = row_start(&mut win);
    let over_rows = bounds(&mut win, "log-row-1").center();
    let over_head = bounds(&mut win, "log-head-1").center();
    // The pointer rests over the rows; then a key in the Log (the selection moves down).
    win.v
        .simulate_mouse_move(over_rows, None, Modifiers::default());
    redraw(cx, &mut win);
    press(cx, win.window, "down");
    redraw(cx, &mut win);
    let first_row = bounds(&mut win, "log-row-0").top();

    // A sideways swipe right over the rows.
    windows_wheel(cx, &mut win, over_rows, -3.0, false);
    let swiped = row_start(&mut win);
    assert!(
        swiped < start - 20.0,
        "the sideways wheel scrolled: {start} -> {swiped}"
    );
    assert_eq!(
        bounds(&mut win, "log-row-0").top(),
        first_row,
        "no row scrolled up or down"
    );

    // Shift + the wheel down over the rows: further right.
    windows_wheel(cx, &mut win, over_rows, -3.0, true);
    let shifted = row_start(&mut win);
    assert!(
        shifted < swiped - 20.0,
        "Shift+wheel scrolled: {swiped} -> {shifted}"
    );

    // Another key, then the same over the header, back left (a swipe left, Shift + the wheel up).
    press(cx, win.window, "down");
    windows_wheel(cx, &mut win, over_head, 3.0, false);
    let back = row_start(&mut win);
    assert!(
        back > shifted + 20.0,
        "the sideways wheel over the header: {shifted} -> {back}"
    );
    windows_wheel(cx, &mut win, over_head, 3.0, true);
    windows_wheel(cx, &mut win, over_head, 30.0, true);
    assert_eq!(
        row_start(&mut win),
        start,
        "back at the start over the header"
    );
    assert_eq!(
        bounds(&mut win, "log-row-0").top(),
        first_row,
        "no row scrolled up or down"
    );
}
