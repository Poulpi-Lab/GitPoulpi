//! The repository page draws few lines: the Log table has no frame and fills the centre, the Refs pane's and
//! the right pane's sub-panes have no box (one hairline between two of them), that hairline is the splitter
//! that resizes them (the resize arrows over it, a real drag moves it), and the sub-pane with the keyboard
//! has the lines around it lit in `ui.border_focused` (no frame of its own), its header looking the same
//! with or without the keyboard. Real gestures on the headless window.

use crate::commit_ops_common::{oid, open, open_log, run, select, wait_until};
use crate::gesture_common::*;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::util::splitter::{self, Line};
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{
    px, AnyWindowHandle, AppContext as _, Bounds, Entity, Focusable as _, Modifiers, Pixels, Point,
    TestAppContext, VisualTestContext,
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
/// The lines lit around the pane with the keyboard are left out (they are the focus, not a box).
fn box_sides(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    area: Bounds<Pixels>,
) -> Vec<Painted> {
    let focused = window_skin(cx).border_focused;
    let mut lines = border_lines(cx, window);
    lines.extend(fills(cx, window));
    lines
        .into_iter()
        .filter(|p| !same_color(p.color, focused))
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
    // The list with the keyboard is marked, the other not.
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

// -- the focus lights the lines around the pane, the headers stay as they are -------------------------------

/// Fills and border lines: a plain border is painted as fills, one strip per side.
fn painted(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Painted> {
    let mut all = fills(cx, window);
    all.extend(border_lines(cx, window));
    all
}

/// How far from a pane's side its bounding line may lie (`focus_mark::reach` at 100 %).
const REACH: f32 = 8.0;

/// A side of a pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}

const SIDES: [Side; 4] = [Side::Top, Side::Bottom, Side::Left, Side::Right];

/// Whether `b` runs up and down.
fn upright(b: &Bounds<Pixels>) -> bool {
    b.size.height > b.size.width
}

/// The colour seen at `at`: the last painted of the fills and border lines over it.
fn seen_at(all: &[Painted], at: Point<Pixels>) -> Option<gpui_kit::Hsla> {
    all.iter()
        .filter(|p| {
            p.bounds.left() <= at.x
                && at.x < p.bounds.right()
                && p.bounds.top() <= at.y
                && at.y < p.bounds.bottom()
        })
        .max_by_key(|p| (p.order, p.index))
        .map(|p| p.color)
}

/// The hairlines (1 px, longer than 20 px) running along `side` of `area`, at most [`REACH`] from it and
/// beside it, whatever their colour.
fn lines_along(all: &[Painted], area: Bounds<Pixels>, side: Side) -> Vec<Bounds<Pixels>> {
    let reach = px(REACH);
    all.iter()
        .map(|p| p.bounds)
        .filter(|b| (b.size.width.min(b.size.height) - px(1.0)).abs() <= px(0.05))
        .filter(|b| b.size.width.max(b.size.height) >= px(20.0))
        .filter(|b| match side {
            Side::Top | Side::Bottom => !upright(b),
            Side::Left | Side::Right => upright(b),
        })
        .filter(|b| match side {
            Side::Top | Side::Bottom => b.left() < area.right() && b.right() > area.left(),
            Side::Left | Side::Right => b.top() < area.bottom() && b.bottom() > area.top(),
        })
        .filter(|b| {
            let (mid, edge) = match side {
                Side::Top => (b.center().y, area.top()),
                Side::Bottom => (b.center().y, area.bottom()),
                Side::Left => (b.center().x, area.left()),
                Side::Right => (b.center().x, area.right()),
            };
            (mid - edge).abs() <= reach
        })
        .collect()
}

/// For the pane marked `name` (`<name>-focus`), focused: on every side but `edges` (the window's edges,
/// with no line), the line bounding it is seen in `ui.border_focused` at three points along the pane, its
/// middle and near its two ends; on `edges` no line runs along it. Every hairline painted in
/// `ui.border_focused` in the window is one of those: no frame of its own, nothing inside the pane, nothing
/// around a pane that had the keyboard before.
fn assert_lit_around(cx: &mut TestAppContext, window: AnyWindowHandle, name: &str, edges: &[Side]) {
    settle(cx, window);
    let sel = format!("{name}-focus");
    assert!(drawn(cx, window, &sel), "{name} has the keyboard");
    let area = bounds(cx, window, &sel);
    let skin = window_skin(cx);
    let all = painted(cx, window);
    let mut bounding = Vec::new();
    for side in SIDES {
        let lines = lines_along(&all, area, side);
        if edges.contains(&side) {
            assert!(
                lines.is_empty(),
                "{name}: no line along its {side:?} side (the window's edge): {lines:?}"
            );
            continue;
        }
        // The line seen there: the nearest one along the side.
        let edge = match side {
            Side::Top => area.top(),
            Side::Bottom => area.bottom(),
            Side::Left => area.left(),
            Side::Right => area.right(),
        };
        let line = lines
            .iter()
            .min_by_key(|b| {
                let mid = if upright(b) {
                    b.center().x
                } else {
                    b.center().y
                };
                ((mid - edge).abs().as_f32() * 100.0) as i64
            })
            .copied()
            .unwrap_or_else(|| {
                let near: Vec<_> = all
                    .iter()
                    .map(|p| p.bounds)
                    .filter(|b| b.size.width.min(b.size.height) <= px(2.5))
                    .filter(|b| b.intersects(&area.dilate(px(20.0))))
                    .collect();
                panic!("{name}: a line bounds its {side:?} side: {area:?}, lines near: {near:?}")
            });
        // Every line along the side bounds it (the panes' bottom edge and the toolbar's line lie
        // together): all are lit, the nearest is checked point by point.
        bounding.extend(lines.iter().map(|l| (side, *l)));
        // Three points along the stretch the line shares with the pane.
        let points: Vec<Point<Pixels>> = if upright(&line) {
            let (y0, y1) = (area.top().max(line.top()), area.bottom().min(line.bottom()));
            [y0 + px(2.0), (y0 + y1) / 2.0, y1 - px(2.0)]
                .into_iter()
                .map(|y| Point::new(line.center().x, y))
                .collect()
        } else {
            let (x0, x1) = (area.left().max(line.left()), area.right().min(line.right()));
            [x0 + px(2.0), (x0 + x1) / 2.0, x1 - px(2.0)]
                .into_iter()
                .map(|x| Point::new(x, line.center().y))
                .collect()
        };
        for at in points {
            let seen = seen_at(&all, at);
            assert!(
                seen.is_some_and(|c| same_color(c, skin.border_focused)),
                "{name}: its {side:?} line {line:?} is lit at {at:?}, seen {seen:?}"
            );
        }
    }
    // Every lit hairline (fills and border lines: a frame would be a border) is a stretch of one of those
    // lines, and over a line of the page in another colour (the separator at rest under it): the focus
    // colours lines that are there, it draws none of its own.
    let hairline = |b: &Bounds<Pixels>| {
        (b.size.width.min(b.size.height) - px(1.0)).abs() <= px(0.05)
            && b.size.width.max(b.size.height) >= px(20.0)
    };
    // `b` runs on the same line as `l`, within its run.
    let on = |b: &Bounds<Pixels>, l: &Bounds<Pixels>| {
        upright(l) == upright(b)
            && if upright(b) {
                (b.center().x - l.center().x).abs() <= px(0.5)
                    && b.top() >= l.top() - px(0.5)
                    && b.bottom() <= l.bottom() + px(0.5)
            } else {
                (b.center().y - l.center().y).abs() <= px(0.5)
                    && b.left() >= l.left() - px(0.5)
                    && b.right() <= l.right() + px(0.5)
            }
    };
    let at_rest: Vec<Bounds<Pixels>> = all
        .iter()
        .filter(|p| !same_color(p.color, skin.border_focused) && hairline(&p.bounds))
        .map(|p| p.bounds)
        .collect();
    let stray: Vec<Bounds<Pixels>> = all
        .iter()
        .filter(|p| same_color(p.color, skin.border_focused))
        .map(|p| p.bounds)
        // A hairline: one pixel thick (the soft edges of a rounded button in the accent are thinner).
        .filter(|b| hairline(b))
        .filter(|b| !bounding.iter().any(|(_, l)| on(b, l)) || !at_rest.iter().any(|l| on(b, l)))
        .collect();
    assert!(
        stray.is_empty(),
        "{name}: no other line in the focused border colour (a frame, a line inside, the last pane's): {stray:?}"
    );
}

/// The Log, a Refs section and the commit's files: each, with the keyboard, has the lines around it lit
/// in `ui.border_focused` (the pane dividers, the rules between sections, the tab row's line over the
/// centre, the line over the toolbar under it), and only them. The Refs pane's left side is the window's
/// edge: no line there.
///
/// Falsified: with the lines left at rest (`focus_mark::lit_stretch` returning `None`), every pane of the
/// four tests fails on its top line; with the former frame drawn over the pane (an outline in the focused
/// border colour, painted by `focus_mark::area`), every test fails (a lit line with no line under it, or a
/// line along the window's edge).
#[gpui_kit::test]
fn the_lines_around_the_log_a_refs_section_and_the_commit_files_light_with_the_keyboard(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = on_commit(cx, &repo);
    run(cx, window, "palette.focus_log");
    assert_lit_around(cx, window, "log", &[]);

    run(cx, window, "palette.focus_refs");
    assert!(!drawn(cx, window, "log-focus"), "the Log no longer");
    assert_lit_around(cx, window, "sec-0", &[Side::Left]);

    run(cx, window, "palette.focus_refs_section_tags");
    let tags = (0..8)
        .map(|i| format!("sec-{i}"))
        .find(|s| drawn(cx, window, &format!("{s}-focus")))
        .expect("a Refs section has the keyboard");
    assert_ne!(tags, "sec-0", "the Tags section, not the first");
    assert_lit_around(cx, window, &tags, &[Side::Left]);

    run(cx, window, "palette.focus_status");
    assert_lit_around(cx, window, "cfiles", &[Side::Right]);
}

/// The working changes: the Unstaged list, the Staged list and the all-files list, each lit on its
/// three sides with a line (the window's edge on its right), and only it.
///
/// Falsified as the test above.
#[gpui_kit::test]
fn the_lines_around_the_working_changes_lists_light_with_the_keyboard(cx: &mut TestAppContext) {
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
    run(cx, window, "palette.focus_status");
    let first = ws.read_with(cx, |ws, cx| ws.right.read(cx).active_section());
    let name = |s: StatusSection| match s {
        StatusSection::Unstaged => "wip-box-unstaged",
        StatusSection::Staged => "wip-box-staged",
    };
    assert_lit_around(cx, window, name(first), &[Side::Right]);
    // The other list.
    let other = match first {
        StatusSection::Unstaged => StatusSection::Staged,
        StatusSection::Staged => StatusSection::Unstaged,
    };
    for _ in 0..3 {
        if ws.read_with(cx, |ws, cx| ws.right.read(cx).active_section()) == other {
            break;
        }
        let delta = if other == StatusSection::Staged {
            1
        } else {
            -1
        };
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| r.move_cursor(delta, false, cx))
        });
        cx.run_until_parked();
    }
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.right.read(cx).active_section()),
        other
    );
    assert!(!drawn(cx, window, &format!("{}-focus", name(first))));
    assert_lit_around(cx, window, name(other), &[Side::Right]);
    // Every file of the tree in one list.
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| r.toggle_view_all(cx))
    });
    cx.run_until_parked();
    run(cx, window, "palette.focus_status");
    assert_lit_around(cx, window, "wip-all-box", &[Side::Right]);
}

/// A commit's file in the Blame with the commit column beside it, then in the File View and the Diff: the
/// column and each view, with the keyboard, have the lines around them lit (the bar's line over them, the
/// column's splitter between them, the pane dividers, the toolbar's line under them), and only them.
///
/// Falsified as the tests above.
#[gpui_kit::test]
fn the_lines_around_the_commit_column_and_the_file_views_light_with_the_keyboard(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    crate::commit_ops_common::remember_all(cx, &ws);
    let file = ws.read_with(cx, |ws, cx| {
        ws.right.read(cx).commit_file_paths()[0].clone()
    });
    crate::commit_ops_common::select_commit_file(cx, &ws, &file);
    run(cx, window, "palette.blame");
    wait_until(cx, "the blame", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_some())
        })
    });
    run(cx, window, "palette.commit_column_set_graph");
    run(cx, window, "palette.commit_column_focus");
    assert_lit_around(cx, window, "commit-column", &[]);

    let focus_insight = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| {
            let h = ws
                .read(cx)
                .insight_view()
                .map(|i| i.read(cx).focus_handle_of().clone());
            if let Some(h) = h {
                h.focus(w, cx);
            }
        })
        .unwrap();
        cx.run_until_parked();
    };
    focus_insight(cx);
    assert!(!drawn(cx, window, "commit-column-focus"));
    assert_lit_around(cx, window, "insight", &[]);

    run(cx, window, "palette.file_view");
    wait_until(cx, "the File View", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.insight_view()
                .is_some_and(|i| i.read(cx).blame_state().is_none())
        })
    });
    focus_insight(cx);
    assert_lit_around(cx, window, "insight", &[]);

    run(cx, window, "palette.open_diff");
    wait_until(cx, "the Diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    cx.update_window(window, |_, w, cx| {
        let d = ws.read(cx).diff.clone();
        let h = d.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    assert_lit_around(cx, window, "diff", &[]);
}

/// The File History's list, with the keyboard, has the lines around it lit (the bar's line over it, the
/// divider between it and its diff, the pane dividers, the toolbar's line under it), and only them.
///
/// Falsified as the tests above.
#[gpui_kit::test]
fn the_lines_around_the_file_history_list_light_with_the_keyboard(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = on_commit(cx, &repo);
    let file = ws.read_with(cx, |ws, cx| {
        ws.right.read(cx).commit_file_paths()[0].clone()
    });
    crate::commit_ops_common::select_commit_file(cx, &ws, &file);
    run(cx, window, "palette.history");
    wait_until(cx, "the history", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.history_view()
                .is_some_and(|h| !h.read(cx).model().entries.is_empty())
        })
    });

    cx.update_window(window, |_, w, cx| {
        let h = ws.read(cx).history_view().cloned();
        if let Some(h) = h {
            h.read(cx).focus_handle(cx).focus(w, cx);
        }
    })
    .unwrap();
    cx.run_until_parked();
    assert_lit_around(cx, window, "history-list", &[]);
}

/// What is painted across `area` (fills and border lines, cut to it), the lit lines around the focused
/// pane `frame` left out (they are the focus, not the header): their place and colour, rounded, in order.
fn look_of(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    area: Bounds<Pixels>,
    frame: Option<Bounds<Pixels>>,
) -> Vec<String> {
    let focused = window_skin(cx).border_focused;
    // A lit line around the pane: a strip one pixel thick, in the focused border colour, along one of its
    // sides, at most `REACH` from it.
    let on_frame = |p: &Painted| {
        let b = p.bounds;
        frame.is_some_and(|f| {
            let near = |a: Pixels, c: Pixels| (a - c).abs() <= px(REACH);
            let across = b.size.height <= px(1.5)
                && (near(b.top(), f.top()) || near(b.bottom(), f.bottom()));
            let down =
                b.size.width <= px(1.5) && (near(b.left(), f.left()) || near(b.right(), f.right()));
            same_color(p.color, focused) && (across || down)
        })
    };
    let mut look: Vec<String> = painted(cx, window)
        .into_iter()
        .filter(|p| p.bounds.intersects(&area) && !on_frame(p))
        .map(|p| {
            let b = p.bounds.intersect(&area);
            let c = p.color;
            format!(
                "{:.1},{:.1} {:.1}x{:.1} hsla({:.2},{:.2},{:.2},{:.2})",
                b.left().as_f32(),
                b.top().as_f32(),
                b.size.width.as_f32(),
                b.size.height.as_f32(),
                c.h,
                c.s,
                c.l,
                c.a
            )
        })
        .collect();
    look.sort();
    look.dedup();
    look
}

/// The Log's column header row and the Refs section's header look the same with the keyboard on their
/// pane and away from it: no bar, no tint, no line comes with the focus (a line over the Log's header row
/// and over a Refs section's header read as a highlight of the header). The focus is the lines around the
/// pane, lit.
///
/// Falsified: with a tint over the Log's header row while the Log has the keyboard, the Log comparison fails
/// (and, before, with the former accent bar and tint over both headers, both comparisons failed).
#[gpui_kit::test]
fn the_headers_look_the_same_with_and_without_the_keyboard(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = on_commit(cx, &repo);
    let centre = bounds(cx, window, "pane-centre");
    let cell = bounds(cx, window, "log-head-0");
    let log_head = Bounds::new(
        centre.origin,
        gpui_kit::size(centre.size.width, cell.bottom() - centre.top() - px(0.5)),
    );
    let sec_head = bounds(cx, window, "sec-head-0");

    run(cx, window, "palette.focus_log");
    settle(cx, window);
    let log_frame = bounds(cx, window, "log-focus");
    let log_focused = look_of(cx, window, log_head, Some(log_frame));
    let refs_away = look_of(cx, window, sec_head, None);

    run(cx, window, "palette.focus_refs");
    settle(cx, window);
    assert!(drawn(cx, window, "sec-0-focus"));
    let sec_frame = bounds(cx, window, "sec-0-focus");
    let log_away = look_of(cx, window, log_head, None);
    let refs_focused = look_of(cx, window, sec_head, Some(sec_frame));

    assert!(!log_away.is_empty(), "the header row is painted");
    assert_eq!(
        log_focused, log_away,
        "the Log's header row is the same with the keyboard"
    );
    assert_eq!(
        refs_focused, refs_away,
        "the Refs section's header is the same with the keyboard"
    );
}
