//! The panes' chrome with real gestures on the headless window: the Refs pane's title row (one chevron, the
//! Filter row's framed field with its short hint), the pane dividers (a wide grab zone lit under the pointer and while
//! dragged) and the layout of a narrow or short window (the side panes yield before the centre).

use crate::gesture_common::{border_lines, bounds, drawn, fills, settle};
use crate::tabs_common::*;
use gitpoulpi_i18n::{msg, Lang};

use gpui_kit::{px, AnyWindowHandle, Modifiers, Pixels, Point, TestAppContext, VisualTestContext};

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn window_of(cx: &mut TestAppContext, w: f32, h: f32) -> Win {
    let repo = repo_with(2);
    let win = open_on(cx, repo.root()).keeping(repo);
    resize(cx, win.window, w, h);
    win
}

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
    settle(cx, window);
}

// -- the Refs pane's title row ------------------------------------------------------------------------------

#[gpui_kit::test]
fn the_refs_title_row_has_one_chevron_and_the_filter_is_a_framed_field_with_a_short_hint(
    cx: &mut TestAppContext,
) {
    let w = window_of(cx, 1400.0, 900.0);
    let window = w.window;
    // One chevron: the pane's collapse button at the end of the title row, centred on it, and nothing of
    // the row itself drawn where it is (the row used to end with a second, dead chevron).
    let header = bounds(cx, window, "refs-header");
    let end = bounds(cx, window, "refs-header-end");
    let chevron = bounds(cx, window, "refs-collapse");
    assert!(
        end.right() <= chevron.left(),
        "the row's content stops before the chevron: {end:?} {chevron:?}"
    );
    assert!(
        (chevron.center().y - header.center().y).abs() <= px(1.5),
        "centred on the title row: {chevron:?} {header:?}"
    );
    assert!(chevron.right() <= header.right() + px(1.0) && chevron.left() > header.left());
    // The Filter row: a framed text field across the row, as the right pane's Filter files field, its hint
    // the short desktop string (the field's name and its / shortcut), not the terminal UI's long one.
    let row = bounds(cx, window, "refs-filter-box");
    let field = bounds(cx, window, "refs-filter-field");
    assert!(field.bottom() <= row.bottom() && field.top() >= row.top());
    let near = |x: Pixels, at: Pixels| (x - at).abs() <= px(1.5);
    let sides: Vec<_> = border_lines(cx, window)
        .into_iter()
        .filter(|p| {
            p.bounds.size.width <= px(2.5)
                && p.bounds.top() <= field.top() + px(6.0)
                && p.bounds.bottom() >= field.bottom() - px(6.0)
                && p.bounds.top() >= field.top() - px(1.5)
        })
        .collect();
    assert!(
        sides.iter().any(|p| near(p.bounds.left(), field.left()))
            && sides.iter().any(|p| near(p.bounds.right(), field.right())),
        "the field is framed on both sides: {field:?} {sides:?}"
    );
    let hint = w
        .ws(cx, 0)
        .read_with(cx, |ws, cx| ws.refs.read(cx).filter_hint(cx));
    assert_eq!(hint, msg::sidebar::DESKTOP_FILTER_HINT.get_in(Lang::En));
    assert_eq!(
        hint, "Filter (/)",
        "the field and its shortcut, nothing more"
    );
    let rule = bounds(cx, window, "refs-filter-rule");
    assert!(
        rule.top() >= row.bottom() - px(1.0),
        "the hairline under the row: {rule:?} {row:?}"
    );
}

// -- the splitters ------------------------------------------------------------------------------------------

fn accent(cx: &mut TestAppContext) -> gpui_kit::Hsla {
    cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().accent)
}

/// The focus frames drawn over the panes beside the splitters (`util::focus_mark`).
fn focus_frames(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<gpui_kit::Bounds<Pixels>> {
    let mut names = vec!["log-focus".to_string(), "commit-column-focus".to_string()];
    names.extend((0..8).map(|i| format!("sec-{i}-focus")));
    let mut frames = Vec::new();
    for n in &names {
        if drawn(cx, window, n) {
            frames.push(bounds(cx, window, n));
        }
    }
    frames
}

/// Whether an accent fill is painted inside `area` (a lit splitter line). The sides of a focus frame
/// next to it (`ui.border_focused`, which may be the accent) are the keyboard's mark, not a lit line.
fn lit_in(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    area: gpui_kit::Bounds<Pixels>,
) -> bool {
    let accent = accent(cx);
    let frames = focus_frames(cx, window);
    let near = |a: Pixels, b: Pixels| (a - b).abs() <= px(0.5);
    let frame_side = |b: &gpui_kit::Bounds<Pixels>| {
        frames.iter().any(|f| {
            (b.size.width <= px(1.5) && (near(b.left(), f.left()) || near(b.right(), f.right())))
                || (b.size.height <= px(1.5)
                    && (near(b.top(), f.top()) || near(b.bottom(), f.bottom())))
        })
    };
    fills(cx, window).iter().any(|p| {
        p.bounds.intersects(&area)
            && !frame_side(&p.bounds)
            && (p.color.h - accent.h).abs() < 0.01
            && (p.color.s - accent.s).abs() < 0.01
            && (p.color.l - accent.l).abs() < 0.01
    })
}

/// A thin strip of `width` around the vertical line at `x`, `top..bottom`.
fn strip_at(x: Pixels, top: Pixels, bottom: Pixels, width: f32) -> gpui_kit::Bounds<Pixels> {
    gpui_kit::Bounds::new(
        Point::new(x - px(width / 2.0), top),
        gpui_kit::size(px(width), bottom - top),
    )
}

fn press_move(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    from: Point<Pixels>,
    to: Point<Pixels>,
) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(from, None, m);
    v.simulate_mouse_down(from, gpui_kit::MouseButton::Left, m);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        v.simulate_mouse_move(p, gpui_kit::MouseButton::Left, m);
    }
    v.run_until_parked();
    settle(cx, window);
}

fn release(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_up(at, gpui_kit::MouseButton::Left, Modifiers::default());
    v.run_until_parked();
    settle(cx, window);
}

#[gpui_kit::test]
fn a_pane_divider_lights_under_the_pointer_and_while_dragged_from_beside_its_line(
    cx: &mut TestAppContext,
) {
    let w = window_of(cx, 1400.0, 900.0);
    let window = w.window;
    let ws = w.ws(cx, 0);
    // The Refs / centre divider: the Refs pane's right edge (its collapse button sits 6 px inside it).
    let refs = bounds(cx, window, "refs-collapse");
    let x = refs.right() + px(6.0);
    let y = refs.bottom() + px(200.0);
    let line = strip_at(x, y - px(20.0), y + px(20.0), 4.0);
    assert!(
        !lit_in(cx, window, line),
        "at rest the divider is the hairline"
    );
    // 3 px beside the line is still the divider: lit, with the pointer anywhere along it.
    let beside = Point::new(x + px(3.0), y);
    hover(cx, window, beside);
    assert!(lit_in(cx, window, line), "lit under the pointer");
    // Dragged from there: the Refs pane follows and the line stays lit while held.
    let before = ws.read_with(cx, |ws, cx| ws.pane_widths(cx))[0];
    let to = Point::new(beside.x + px(60.0), y);
    press_move(cx, window, beside, to);
    let held = strip_at(x + px(60.0), y - px(20.0), y + px(20.0), 6.0);
    assert!(lit_in(cx, window, held), "lit while dragged");
    release(cx, window, to);
    let after = ws.read_with(cx, |ws, cx| ws.pane_widths(cx))[0];
    assert!(
        (after - before - 60.0).abs() <= 4.0,
        "the drag from beside the line moved it: {before} -> {after}"
    );
    // The pointer gone, back to the hairline.
    hover(cx, window, Point::new(x + px(300.0), y));
    let rest = strip_at(x + px(60.0), y - px(20.0), y + px(20.0), 4.0);
    assert!(!lit_in(cx, window, rest), "unlit once the pointer left");
}

#[gpui_kit::test]
fn a_section_splitter_grabs_beside_its_line_and_lights_while_dragged(cx: &mut TestAppContext) {
    let w = window_of(cx, 1400.0, 900.0);
    let window = w.window;
    let ws = w.ws(cx, 0);
    let band = bounds(cx, window, "sec-split-0");
    assert!(
        band.size.height >= px(8.0),
        "the band is wide enough to aim at: {band:?}"
    );
    let line = bounds(cx, window, "sec-split-0-line");
    assert!(!lit_in(cx, window, line), "the hairline at rest, not lit");
    // 3.5 px below the line's centre: the band (8 px, centred) still holds it.
    let at = Point::new(band.center().x, band.center().y + px(3.5));
    hover(cx, window, at);
    let line = bounds(cx, window, "sec-split-0-line");
    assert!(lit_in(cx, window, line), "lit under the pointer");
    let before = ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .section_rows_shown(gitpoulpi_desktop::panels::refs::SectionKind::Local)
    });
    let to = Point::new(at.x, at.y + px(48.0));
    press_move(cx, window, at, to);
    let line = bounds(cx, window, "sec-split-0-line");
    assert!(lit_in(cx, window, line), "lit while dragged");
    release(cx, window, to);
    let after = ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .section_rows_shown(gitpoulpi_desktop::panels::refs::SectionKind::Local)
    });
    assert_eq!(after, before + 2, "48 px is two rows: {before} -> {after}");
}

// -- a narrow or short window -------------------------------------------------------------------------------

/// The widths the three panes are drawn at (Refs, centre, right pane).
fn widths(cx: &mut TestAppContext, w: &Win) -> Vec<f32> {
    settle(cx, w.window);
    let mut out = Vec::new();
    for sel in ["pane-refs", "pane-centre", "pane-right"] {
        if crate::gesture_common::drawn(cx, w.window, sel) {
            out.push(bounds(cx, w.window, sel).size.width.as_f32());
        }
    }
    out
}

fn saved(cx: &mut TestAppContext) -> (f32, f32) {
    cx.update(|cx| {
        let l = gitpoulpi_desktop::prefs::PrefsStore::get(cx).layout();
        (l.left_width, l.right_width)
    })
}

#[gpui_kit::test]
fn a_narrow_window_shrinks_the_side_panes_before_the_centre_and_hides_nothing(
    cx: &mut TestAppContext,
) {
    let w = window_of(cx, 1400.0, 900.0);
    let wide = widths(cx, &w);
    let stored = saved(cx);
    assert_eq!(wide.len(), 3, "Refs, centre, right pane: {wide:?}");
    assert!((wide[0] - stored.0).abs() < 1.0 && (wide[2] - stored.1).abs() < 1.0);

    for (width, height) in [(900.0, 600.0), (700.0, 500.0)] {
        resize(cx, w.window, width, height);
        let now = widths(cx, &w);
        assert_eq!(now.len(), 3, "{width}: nothing hidden: {now:?}");
        // The centre keeps its width first; the sides shrink, never below their floors.
        assert!(now[1] >= 300.0, "{width}: the centre stays usable: {now:?}");
        assert!(
            now[0] >= 139.0 && now[2] >= 259.0,
            "{width}: floors: {now:?}"
        );
        assert!(
            now[0] < wide[0] && now[2] < wide[2],
            "{width}: the sides yielded: {now:?}"
        );
        let total: f32 = now.iter().sum();
        assert!(
            total <= width,
            "{width}: everything fits in the window: {now:?}"
        );
        // Both dividers are still on screen, apart, where a pointer can take them.
        let refs = bounds(cx, w.window, "refs-collapse");
        let status = bounds(cx, w.window, "status-collapse");
        assert!(
            refs.right() < status.left() && status.right() <= px(width),
            "{width}: {refs:?} {status:?}"
        );
        // Short: the Log still shows rows, inside the window.
        let row = bounds(cx, w.window, "log-row-0");
        assert!(row.bottom() < px(height), "{height}: {row:?}");
        // Nothing saved changed: the user's widths are the panes' wish, the window only caps them.
        assert_eq!(saved(cx), stored, "{width}: the saved widths stay");
    }

    // Wide again: the chosen widths are back.
    resize(cx, w.window, 1400.0, 900.0);
    let back = widths(cx, &w);
    assert!(
        (back[0] - stored.0).abs() < 1.0 && (back[2] - stored.1).abs() < 1.0,
        "{back:?} {stored:?}"
    );
}

#[gpui_kit::test]
fn in_a_narrow_window_a_side_pane_still_resizes_from_its_divider(cx: &mut TestAppContext) {
    let w = window_of(cx, 900.0, 600.0);
    let window = w.window;
    let before = widths(cx, &w);
    let refs = bounds(cx, window, "refs-collapse");
    let x = refs.right() + px(6.0);
    let y = refs.bottom() + px(150.0);
    let from = Point::new(x, y);
    // The centre keeps 45 % of a 900 px window, so the Refs pane is squeezed close to its least width:
    // a short drag still narrows it.
    let to = Point::new(x - px(16.0), y);
    press_move(cx, window, from, to);
    release(cx, window, to);
    let after = widths(cx, &w);
    assert!(
        (before[0] - after[0] - 16.0).abs() <= 4.0,
        "the Refs pane narrowed by the drag: {before:?} -> {after:?}"
    );
    assert!(after[1] > before[1], "the centre took the room: {after:?}");
}
