//! The repository page draws few lines: the Log table has no frame and fills the centre, the Refs pane's and
//! the right pane's sub-panes have no box (one hairline between two of them), that hairline is the splitter
//! that resizes them (the resize arrows over it, a real drag moves it), and the sub-pane with the keyboard
//! is marked by an accent bar over its header instead of a frame. Real gestures on the headless window.

use crate::commit_ops_common::{oid, open, open_log, run, select, wait_until};
use crate::gesture_common::*;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::util::splitter::{self, Line};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Bounds, Entity, Modifiers, Pixels, Point, TestAppContext,
    VisualTestContext,
};

type Opened = (AnyWindowHandle, Entity<Workspace>);

/// A few commits that each change files, two branches and a tag: every Refs section has rows.
fn repo() -> FixtureRepo {
    isolate_process_env();
    let mut b = FixtureRepoBuilder::new().unwrap().with_initial().unwrap();
    for i in 1..6 {
        b = b
            .commit_file(
                &format!("src/f{i}.txt"),
                &format!("{i}\n"),
                &format!("commit {i}\n\nThe description of commit {i}."),
            )
            .unwrap();
    }
    let repo = b.build();
    repo.git(&["branch", "side", "HEAD~2"]);
    repo.git(&["tag", "v1", "HEAD~1"]);
    repo
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

/// The window on `repo` with the commit `HEAD~1` shown in the right pane.
fn on_commit(cx: &mut TestAppContext, repo: &FixtureRepo) -> Opened {
    let (window, ws) = open_log(cx, repo, 5);
    resize(cx, window, 1400.0, 900.0);
    select(cx, &ws, oid(repo, "HEAD~1"));
    wait_until(cx, "the files", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).shows_commit() && !ws.right.read(cx).commit_file_paths().is_empty()
        })
    });
    settle(cx, window);
    (window, ws)
}

/// The side lines of a box drawn inside `area`: vertical lines taller than a field (a text field's frame
/// stays, a sub-pane's box does not), painted as a border or, for a square box, as the edge fills GPUI
/// draws instead. A line on the area's left edge is the divider's (the pane's first column), so only lines
/// right of it count; the area's right edge is still inside (the next divider is outside it).
fn box_sides(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    area: Bounds<Pixels>,
) -> Vec<Painted> {
    let mut lines = border_lines(cx, window);
    lines.extend(fills(cx, window));
    lines
        .into_iter()
        .filter(|p| {
            p.bounds.left() >= area.left() + px(0.5)
                && p.bounds.right() <= area.right() + px(0.01)
                && p.bounds.top() < area.bottom()
                && p.bounds.bottom() > area.top()
                && p.bounds.size.width <= px(2.5)
                && p.bounds.size.height >= px(40.0)
        })
        .collect()
}

fn same_color(a: gpui_kit::Hsla, b: gpui_kit::Hsla) -> bool {
    (a.h - b.h).abs() < 0.01 && (a.s - b.s).abs() < 0.01 && (a.l - b.l).abs() < 0.01
}

/// Whether a fill of `color` is painted across `area`.
fn painted_in(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    area: Bounds<Pixels>,
    color: gpui_kit::Hsla,
) -> bool {
    fills(cx, window)
        .iter()
        .any(|p| p.bounds.intersects(&area) && same_color(p.color, color))
}

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
    settle(cx, window);
}

/// The splitter the window shows the resize arrows of, with the pointer where it is.
fn arrows(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<Line> {
    cx.update_window(window, |_, w, _| splitter::hovered(w))
        .unwrap()
}

/// Press at `from`, move to `to` in steps with the button held, release there.
fn real_drag(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    from: Point<Pixels>,
    to: Point<Pixels>,
) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(from, None, m);
    v.simulate_mouse_down(from, gpui_kit::MouseButton::Left, m);
    for i in 1..=8 {
        let t = i as f32 / 8.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        v.simulate_mouse_move(p, gpui_kit::MouseButton::Left, m);
    }
    v.simulate_mouse_up(to, gpui_kit::MouseButton::Left, m);
    v.run_until_parked();
    settle(cx, window);
}

// -- no frames ----------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_log_table_has_no_frame_and_fills_the_centre(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = on_commit(cx, &repo);
    let centre = bounds(cx, window, "pane-centre");
    let sides = box_sides(cx, window, centre);
    assert!(sides.is_empty(), "no box side in the centre: {sides:?}");
    // The table's header row starts at the centre's left edge and at its top: no padding, no frame.
    let head = bounds(cx, window, "log-head-0");
    assert!(
        (head.left() - centre.left()).abs() <= px(1.0),
        "the header starts at the centre's left edge: {head:?} in {centre:?}"
    );
    assert!(
        (head.top() - centre.top()).abs() <= px(1.0),
        "the header starts at the centre's top: {head:?} in {centre:?}"
    );
}

#[gpui_kit::test]
fn the_refs_sections_and_the_commit_panes_have_no_box(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = on_commit(cx, &repo);
    for pane in ["pane-refs", "pane-right"] {
        let area = bounds(cx, window, pane);
        let sides = box_sides(cx, window, area);
        assert!(sides.is_empty(), "no box side in {pane}: {sides:?}");
    }
    // Each sub-pane takes its pane's whole width: a section's header spans the Refs pane, the files'
    // filter row the right pane (less the scrollbar's room at most).
    let refs = bounds(cx, window, "pane-refs");
    let head = bounds(cx, window, "sec-head-0");
    assert!(
        head.left() - refs.left() <= px(1.0) && refs.right() - head.right() <= px(16.0),
        "a section header spans the pane: {head:?} in {refs:?}"
    );
}

#[gpui_kit::test]
fn the_working_changes_boxes_have_no_box(cx: &mut TestAppContext) {
    isolate_process_env();
    let repo = repo();
    std::fs::write(repo.root().join("src/f1.txt"), "changed\n").unwrap();
    std::fs::write(repo.root().join("src/f2.txt"), "changed\n").unwrap();
    repo.git(&["add", "src/f2.txt"]);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    resize(cx, window, 1400.0, 900.0);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            let r = ws.right.read(cx);
            r.shows_working_changes()
                && r.section_len(StatusSection::Unstaged) == 1
                && r.section_len(StatusSection::Staged) == 1
        })
    });
    settle(cx, window);
    // The header, the controls and the two lists (the commit form's text field keeps its frame).
    let pane = bounds(cx, window, "pane-right");
    let lists = bounds(cx, window, "wip-boxes");
    let area = Bounds::new(
        pane.origin,
        gpui_kit::size(pane.size.width, lists.bottom() - pane.top()),
    );
    let sides = box_sides(cx, window, area);
    assert!(sides.is_empty(), "no box side in the WIP pane: {sides:?}");
    // One hairline between the two lists.
    let u = bounds(cx, window, "wip-box-unstaged");
    let s = bounds(cx, window, "wip-box-staged");
    let between = Bounds::new(
        Point::new(u.left(), u.bottom() - px(1.0)),
        gpui_kit::size(u.size.width, s.top() - u.bottom() + px(2.0)),
    );
    let skin = window_skin(cx);
    assert!(
        painted_in(cx, window, between, skin.border),
        "a hairline between Unstaged and Staged: {u:?} {s:?}"
    );
    // The list with the keyboard wears the accent bar over its header, the other not.
    run(cx, window, "palette.focus_status");
    settle(cx, window);
    let active = ws.read_with(cx, |ws, cx| ws.right.read(cx).active_section());
    let (on, off) = match active {
        StatusSection::Unstaged => ("wip-box-unstaged-focus", "wip-box-staged-focus"),
        StatusSection::Staged => ("wip-box-staged-focus", "wip-box-unstaged-focus"),
    };
    assert!(drawn(cx, window, on), "the focused list is marked");
    assert!(!drawn(cx, window, off), "the other one is not");
}

// -- the separators are the splitters -----------------------------------------------------------------------

#[gpui_kit::test]
fn a_refs_separator_is_a_hairline_with_resize_arrows_and_a_drag_resizes(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let skin = window_skin(cx);
    let line = bounds(cx, window, "sec-split-0-line");
    assert!(
        painted_in(cx, window, line, skin.border),
        "the separator is drawn at rest"
    );
    let head1 = bounds(cx, window, "sec-head-1");
    assert!(
        line.bottom() <= head1.top() + px(1.0),
        "the separator sits between LOCAL and the next section: {line:?} {head1:?}"
    );
    // The pointer on the line: the window shows the up/down arrows.
    let at = Point::new(line.center().x, line.center().y);
    hover(cx, window, at);
    assert_eq!(arrows(cx, window), Some(Line::Horizontal));
    let rows = |cx: &mut TestAppContext| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .section_rows_shown(gitpoulpi_desktop::panels::refs::SectionKind::Local)
        })
    };
    let before = rows(cx);
    real_drag(cx, window, at, Point::new(at.x, at.y + px(48.0)));
    assert_eq!(rows(cx), before + 2, "48 px down is two more rows");
    // Away from it, no arrows.
    let away = centre(cx, window, "sec-head-0");
    hover(cx, window, away);
    assert_eq!(arrows(cx, window), None);
}

#[gpui_kit::test]
fn the_details_files_separator_is_a_hairline_with_resize_arrows_and_a_drag_resizes(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let skin = window_skin(cx);
    let line = bounds(cx, window, "detail-message-split-line");
    assert!(
        painted_in(cx, window, line, skin.border),
        "the separator is drawn at rest"
    );
    let message = bounds(cx, window, "detail-message");
    let filter = bounds(cx, window, "detail-filter");
    assert!(
        line.top() >= message.bottom() - px(1.0) && line.bottom() <= filter.top(),
        "between the details and the files: {message:?} {line:?} {filter:?}"
    );
    // It runs across the whole pane.
    let pane = bounds(cx, window, "pane-right");
    assert!(
        line.left() - pane.left() <= px(1.0) && pane.right() - line.right() <= px(1.0),
        "the separator spans the pane: {line:?} in {pane:?}"
    );
    let at = line.center();
    hover(cx, window, at);
    assert_eq!(arrows(cx, window), Some(Line::Horizontal));
    let rows =
        |cx: &mut TestAppContext| ws.read_with(cx, |ws, cx| ws.right.read(cx).message_rows());
    assert_eq!(rows(cx), 0, "automatic at first");
    real_drag(cx, window, at, Point::new(at.x, at.y + px(54.0)));
    let after = rows(cx);
    assert!(after > 0, "the drag gave the message rows of its own");
    let message2 = bounds(cx, window, "detail-message");
    assert!(
        message2.size.height > message.size.height + px(30.0),
        "the details grew: {message:?} -> {message2:?}"
    );
}

// -- the focus without a frame ------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_sub_pane_with_the_keyboard_wears_the_accent_bar(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = on_commit(cx, &repo);
    let skin = window_skin(cx);
    run(cx, window, "palette.focus_log");
    settle(cx, window);
    assert!(drawn(cx, window, "log-focus"), "the Log is marked");
    let bar = bounds(cx, window, "log-focus");
    let centre = bounds(cx, window, "pane-centre");
    assert!(
        bar.size.width >= centre.size.width - px(2.0),
        "the bar spans the Log: {bar:?} {centre:?}"
    );
    assert!(painted_in(cx, window, bar, skin.accent), "in the accent");
    assert!(!drawn(cx, window, "sec-head-0-focus"));
    assert!(!drawn(cx, window, "cfiles-focus"));

    run(cx, window, "palette.focus_refs");
    settle(cx, window);
    assert!(
        drawn(cx, window, "sec-head-0-focus"),
        "the Refs section is marked"
    );
    assert!(!drawn(cx, window, "log-focus"), "the Log no longer");

    run(cx, window, "palette.focus_status");
    settle(cx, window);
    assert!(
        drawn(cx, window, "cfiles-focus"),
        "the changed files are marked"
    );
    assert!(!drawn(cx, window, "sec-head-0-focus"));
    assert!(!drawn(cx, window, "log-focus"));
}
