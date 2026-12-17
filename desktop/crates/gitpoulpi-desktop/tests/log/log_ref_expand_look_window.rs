//! How the rows of the expanded `+N` refs look under the pointer: each row is a pill's band (the pill's
//! corner radius, no border), the row under the pointer takes the subtle hover tint and no other row
//! changes, and the pointer over a row is the open hand of a ref pill (a row is carried like a pill).

use crate::log_audit_common::*;

use gitpoulpi_desktop::panels::log::{POPUP_ANCHOR, POPUP_ROW_BASE};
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
                assert!(
                    now.color.l > before.color.l + 0.02,
                    "row {i}: the hover is lighter than at rest: {:?} over {:?}",
                    now.color,
                    before.color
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

/// The pill a Log row shows at rest, without its `+N` chip (the body the expanded refs start from).
fn pill_body_bounds(win: &mut Win, ci: usize) -> Bounds<Pixels> {
    bounds(win, &format!("log-pill-body-{ci}"))
}

/// The popup's first row: the row's own pill.
fn anchor_bounds(win: &mut Win) -> Bounds<Pixels> {
    bounds(win, &format!("log-pill-{POPUP_ANCHOR}"))
}

/// Falsified twice: with the hover tint left off the row's own pill (the first row) it keeps its rest
/// fill under the pointer; with its band square it does not have the pill's corner radius.
#[gpui_kit::test]
fn the_rows_own_pill_heads_the_list_rounded_and_lit_on_hover_like_the_other_rows(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, four_ref_repo(), 3);
    let pill = bounds(&mut win, "log-pill-1");
    let pill_fill = pill_body(&fills(cx, &mut win), pill);
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    assert!(on_screen(&mut win, "log-ref-popup"), "the list opened");
    // The first other ref under the pointer: the row's own pill rests.
    let row0 = row_bounds(&mut win, 0);
    move_to(cx, &mut win, row0.center());
    let (anchor_rest, row0_lit) = {
        let f = fills(cx, &mut win);
        (
            fill_of(&f, anchor_bounds(&mut win), "the row's own pill at rest"),
            fill_of(&f, row0, "row 0 under the pointer"),
        )
    };
    assert_eq!(
        anchor_rest.radius, pill_fill.radius,
        "the row's own pill: a pill's corner radius: {anchor_rest:?}"
    );
    assert!(!anchor_rest.bordered, "no border: {anchor_rest:?}");
    let anchor = anchor_bounds(&mut win);
    move_to(cx, &mut win, anchor.center());
    assert!(
        on_screen(&mut win, "log-ref-popup"),
        "the list stays open over the row's own pill"
    );
    let (anchor_lit, row0_rest) = {
        let f = fills(cx, &mut win);
        (
            fill_of(&f, anchor_bounds(&mut win), "the row's own pill lit"),
            fill_of(&f, row0, "row 0 at rest"),
        )
    };
    assert_eq!(anchor_lit.radius, pill_fill.radius, "still rounded");
    assert!(!anchor_lit.bordered, "still no border");
    assert_ne!(
        anchor_lit.color, anchor_rest.color,
        "under the pointer the row's own pill takes the hover fill"
    );
    assert_eq!(
        (anchor_rest.color, anchor_lit.color),
        (row0_rest.color, row0_lit.color),
        "the row's own pill rests and lights as the other rows do"
    );
    // The hover lights the pill up: lighter than at rest, never darker.
    assert!(
        anchor_lit.color.l > anchor_rest.color.l + 0.02,
        "the hover is lighter than the pill at rest: {:?} over {:?}",
        anchor_lit.color,
        anchor_rest.color
    );
    // Back on another row: the row's own pill is back to its rest fill.
    move_to(cx, &mut win, row0.center());
    let f = fills(cx, &mut win);
    let back = fill_of(&f, anchor_bounds(&mut win), "the row's own pill left");
    assert_eq!(back.color, anchor_rest.color, "unlit once the pointer left");
}

const LONG: &str = "feature/a-much-longer-branch-name";

/// `four_ref_repo` with a branch named `LONG` on the first row too: the list is wider than the Ref column.
fn long_ref_repo() -> FixtureRepo {
    let repo = four_ref_repo();
    repo.git(&["branch", LONG]);
    repo
}

/// Falsified three times: with the list hung from the Ref cell's left edge (as before) its x is not the
/// pill's; with Log-row-tall rows their height is not the pill's; with the list the Ref column's width it
/// is not the widest ref's.
#[gpui_kit::test]
fn the_list_starts_where_the_pill_rests_its_rows_are_pill_tall_and_it_is_as_wide_as_the_widest_ref(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::ref_target::RefTarget;
    let mut win = open_drawn(cx, long_ref_repo(), 3);
    let at = message_point(&mut win, 0);
    click_at(cx, &mut win, at, NO_MODS);
    let log = win.ws.read_with(cx, |ws, _| ws.log.clone());
    let commit = log
        .read_with(cx, |l, _| l.selected_commit())
        .expect("the first row is selected");
    let original = log.read_with(cx, |l, _| l.column_prefs());
    // Each ref's own width: shown at rest in a Ref column wide enough for any of them.
    let mut wide = original;
    wide.ref_w = 900.0;
    cx.update(|cx| log.update(cx, |l, cx| l.set_column_prefs(wide, cx)));
    redraw(cx, &mut win);
    let targets = [
        RefTarget::Local("main".into()),
        RefTarget::Local(LONG.into()),
        RefTarget::Local("other".into()),
        RefTarget::Local("zeta".into()),
        RefTarget::Tag("v2".into()),
    ];
    let mut widest = px(0.0);
    for t in &targets {
        let t = t.clone();
        cx.update(|cx| {
            log.update(cx, |l, cx| {
                l.pick_pill(commit, t);
                cx.notify()
            })
        });
        redraw(cx, &mut win);
        widest = widest.max(pill_body_bounds(&mut win, 0).size.width);
    }
    // Back as it was: `main` shown, the column its own width.
    cx.update(|cx| {
        log.update(cx, |l, cx| {
            l.pick_pill(commit, RefTarget::Local("main".into()));
            l.set_column_prefs(original, cx)
        })
    });
    redraw(cx, &mut win);
    let body = pill_body_bounds(&mut win, 0);
    let cell = bounds(&mut win, "log-ref-cell-0");
    let chip = bounds(&mut win, "log-chip-0").center();
    move_to(cx, &mut win, chip);
    assert!(on_screen(&mut win, "log-ref-popup"), "the list opened");
    let list = bounds(&mut win, "log-ref-popup");
    let anchor = anchor_bounds(&mut win);
    assert!(
        near(anchor.left(), body.left()) && near(anchor.top(), body.top()),
        "the row's own pill stays where it rests: {anchor:?} vs {body:?}"
    );
    assert!(
        near(list.left(), body.left()) && near(list.top(), body.top()),
        "the list starts at the pill: {list:?} vs {body:?}"
    );
    assert!(
        near(list.size.width, widest),
        "the list is as wide as the widest ref ({widest:?}): {list:?}"
    );
    assert!(
        list.right() > cell.right(),
        "a ref wider than the Ref column takes the room it needs: {list:?} vs {cell:?}"
    );
    let n = 4;
    let rows: Vec<Bounds<Pixels>> = std::iter::once(anchor)
        .chain((0..n).map(|i| row_bounds(&mut win, i)))
        .collect();
    for (i, r) in rows.iter().enumerate() {
        assert!(
            near(r.size.height, body.size.height),
            "row {i}: as tall as the pill at rest ({:?}): {r:?}",
            body.size.height
        );
        assert!(
            near(r.left(), list.left()) && near(r.size.width, list.size.width),
            "row {i}: the list's width: {r:?} vs {list:?}"
        );
    }
    for pair in rows.windows(2) {
        assert!(pair[1].top() >= pair[0].bottom(), "rows in order: {pair:?}");
    }
}

/// Under the pointer every row of the list, the row's own pill first, is lighter than at rest, on the dark
/// theme as on the light one (the owner's call: the hover lights the pill up, it never darkens it).
///
/// Falsified: with the Log rows' hover colour laid over the pill (as before) the dark theme's hover is
/// darker than the pill at rest.
#[gpui_kit::test]
fn on_every_theme_the_hover_lights_a_row_up_never_darker(cx: &mut TestAppContext) {
    for theme in ["dark", "light"] {
        let mut win = open_drawn(cx, four_ref_repo(), 3);
        cx.update(|cx| gitpoulpi_desktop::app::set_theme(theme, cx));
        redraw(cx, &mut win);
        let chip = bounds(&mut win, "log-chip-0").center();
        move_to(cx, &mut win, chip);
        assert!(
            on_screen(&mut win, "log-ref-popup"),
            "{theme}: the list opened"
        );
        let row0 = row_bounds(&mut win, 0);
        let anchor = anchor_bounds(&mut win);
        // Each row at rest (the pointer on the other), then under the pointer.
        move_to(cx, &mut win, row0.center());
        let f = fills(cx, &mut win);
        let (anchor_rest, row0_lit) = (
            fill_of(&f, anchor, "the row's own pill at rest"),
            fill_of(&f, row0, "row 0 lit"),
        );
        move_to(cx, &mut win, anchor.center());
        let f = fills(cx, &mut win);
        let (anchor_lit, row0_rest) = (
            fill_of(&f, anchor, "the row's own pill lit"),
            fill_of(&f, row0, "row 0 at rest"),
        );
        for (what, rest, lit) in [
            ("the row's own pill", anchor_rest, anchor_lit),
            ("row 0", row0_rest, row0_lit),
        ] {
            assert!(
                lit.color.l > rest.color.l + 0.02,
                "{theme}, {what}: the hover {:?} is lighter than the rest {:?}",
                lit.color,
                rest.color
            );
        }
    }
}
