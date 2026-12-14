//! How the rows of the expanded `+N` refs look under the pointer: each row is a pill's band (the pill's
//! corner radius, no border), the row under the pointer takes the subtle hover tint and no other row
//! changes, and the pointer over a row is the open hand of a ref pill (a row is carried like a pill).

use crate::log_audit_common::*;

use gitpoulpi_desktop::panels::log::POPUP_ROW_BASE;
use gitpoulpi_desktop::util::grab;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{px, AppContext as _, Bounds, Hsla, Pixels, Point, TestAppContext};

/// `initial`, `add a` (`side`), `add b` (`main` checked out, `other`, `zeta` and the tag `v2`): the first
/// row shows `main` and a `+3` chip, the second `side` alone.
fn four_ref_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .build();
    repo.git(&["branch", "side", "HEAD~1"]);
    repo.git(&["branch", "other"]);
    repo.git(&["branch", "zeta"]);
    repo.git(&["tag", "v2"]);
    repo
}

/// A painted fill: its bounds, colour and corner radius (logical pixels), and whether it has a border.
#[derive(Debug, Clone, Copy)]
struct Fill {
    bounds: Bounds<Pixels>,
    color: Hsla,
    radius: [f32; 4],
    bordered: bool,
}

/// What the last frame painted. No frame is forced: a hover the window is not told about (no repaint
/// asked) shows here as it shows on screen, not at all.
fn fills(cx: &mut TestAppContext, win: &mut Win) -> Vec<Fill> {
    cx.run_until_parked();
    cx.update_window(win.window, |_, w, _| {
        let s = w.scale_factor();
        let l = |b: Bounds<gpui_kit::ScaledPixels>| {
            Bounds::new(
                gpui_kit::point(px(b.origin.x.0 / s), px(b.origin.y.0 / s)),
                gpui_kit::size(px(b.size.width.0 / s), px(b.size.height.0 / s)),
            )
        };
        w.painted_quads()
            .into_iter()
            .filter_map(|q| {
                let color = q.background.as_solid().filter(|c| c.a > 0.05)?;
                let r = &q.corner_radii;
                let e = &q.border_widths;
                Some(Fill {
                    bounds: l(q.bounds),
                    color,
                    radius: [
                        r.top_left.0 / s,
                        r.top_right.0 / s,
                        r.bottom_right.0 / s,
                        r.bottom_left.0 / s,
                    ],
                    bordered: q.border_color.a > 0.05
                        && (e.top.0 + e.right.0 + e.bottom.0 + e.left.0) > 0.0,
                })
            })
            .collect()
    })
    .unwrap()
}

fn near(a: Pixels, b: Pixels) -> bool {
    (f32::from(a) - f32::from(b)).abs() <= 0.5
}

/// The topmost fill painted exactly over `b` (the band of a row, the body of a pill).
fn fill_of(fills: &[Fill], b: Bounds<Pixels>, what: &str) -> Fill {
    *fills
        .iter()
        .rev()
        .find(|f| {
            near(f.bounds.left(), b.left())
                && near(f.bounds.right(), b.right())
                && near(f.bounds.top(), b.top())
                && near(f.bounds.bottom(), b.bottom())
        })
        .unwrap_or_else(|| panic!("{what}: no fill painted over {b:?}"))
}

/// The pill's own body: the rounded fill inside the pill element (the label's band).
fn pill_body(fills: &[Fill], pill: Bounds<Pixels>) -> Fill {
    *fills
        .iter()
        .rev()
        .find(|f| pill.contains(&f.bounds.center()) && f.radius[0] > 0.0 && !f.bordered)
        .unwrap_or_else(|| panic!("no rounded fill in the pill {pill:?}"))
}

fn row_bounds(win: &mut Win, i: usize) -> Bounds<Pixels> {
    bounds(win, &format!("log-pill-{}", POPUP_ROW_BASE + i))
}

fn cursor(cx: &mut TestAppContext, win: &Win) -> Option<gpui_kit::CursorStyle> {
    cx.update_window(win.window, |_, w, cx| grab::under_pointer(w, cx))
        .unwrap()
}

/// The pointer moved to `at`: only the frames the window asks for itself are drawn.
fn move_to(cx: &mut TestAppContext, win: &mut Win, at: Point<Pixels>) {
    win.v.simulate_mouse_move(at, None, NO_MODS);
    cx.run_until_parked();
}

/// Falsified four times: with the rows' bands square (no radius) the radius check fails; with no hover
/// fill the hovered row keeps the rest fill; with the hover left to a paint-time hover style (no repaint
/// asked as the pointer goes from row to row, as seen in a real window) the first row entered stays lit
/// with the pointer on the next; with the rows' pointing hand (`point_drag`) the cursor over a row is not
/// the pill's open hand.
#[gpui_kit::test]
fn the_expanded_refs_are_rounded_like_pills_lit_on_hover_and_show_the_open_hand(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, four_ref_repo(), 3);
    // The second row's single pill: the radius and the cursor every ref pill has.
    let pill = bounds(&mut win, "log-pill-1");
    move_to(cx, &mut win, pill.center());
    let pill_cursor = cursor(cx, &win);
    assert_eq!(pill_cursor, Some(grab::HOVER), "a ref pill: the open hand");
    let pill_fill = pill_body(&fills(cx, &mut win), pill);
    assert!(
        pill_fill.radius[0] > 0.0,
        "the pill is rounded: {pill_fill:?}"
    );

    // The first row's `+3`, expanded from its chip.
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    let n = 3;
    let rest: Vec<Fill> = {
        let f = fills(cx, &mut win);
        (0..n)
            .map(|i| fill_of(&f, row_bounds(&mut win, i), &format!("row {i} at rest")))
            .collect()
    };
    for (i, f) in rest.iter().enumerate() {
        assert_eq!(
            f.radius, pill_fill.radius,
            "row {i}: the pill's corner radius ({:?}), got {f:?}",
            pill_fill.radius
        );
        assert!(!f.bordered, "row {i}: no border: {f:?}");
    }

    // The pointer walks from the chip down into the list, onto each row in turn.
    for hovered in 0..n {
        let at = row_bounds(&mut win, hovered).center();
        move_to(cx, &mut win, at);
        assert!(
            on_screen(&mut win, "log-ref-popup"),
            "the list stays open over row {hovered}"
        );
        assert_eq!(
            cursor(cx, &win),
            pill_cursor,
            "over row {hovered}: the pill's cursor (the open hand)"
        );
        let f = fills(cx, &mut win);
        for (i, before) in rest.iter().enumerate() {
            let now = fill_of(&f, row_bounds(&mut win, i), &format!("row {i}"));
            assert_eq!(now.radius, pill_fill.radius, "row {i}: still rounded");
            assert!(!now.bordered, "row {i}: still no border");
            if i == hovered {
                assert_ne!(
                    now.color, before.color,
                    "row {i} under the pointer takes the hover fill"
                );
            } else {
                assert_eq!(
                    now.color, before.color,
                    "row {i}, not under the pointer ({hovered} is), keeps its fill"
                );
            }
        }
    }
}
