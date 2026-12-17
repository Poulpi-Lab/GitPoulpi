//! A carried ref lights where it may land (the terminal UI's lit drop target): while a branch pill is
//! dragged, every pill and Refs row that can take it wears the accent frame, the one under the pointer the
//! strong accent fill; the pill picked up and a tag (a branch is never dropped on a tag) stay dark; nothing
//! is lit once the button is up. Real pointer events on the headless window.

use crate::gesture_common;
use crate::log_audit_common;

use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{point, MouseButton, TestAppContext};
use log_audit_common::*;

/// Three commits: the tag `v1` on the oldest, the branch `side` on the next, the checked-out `main` on the
/// newest, so each ref is alone in its row and shows as a pill (rows 2, 1 and 0).
fn three_refs() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .commit_file("b.txt", "b\n", "add b")
        .unwrap()
        .commit_file("c.txt", "c\n", "add c")
        .unwrap()
        .build();
    repo.git(&["tag", "v1", "HEAD~2"]);
    repo.git(&["branch", "side", "HEAD~1"]);
    repo
}

/// The `drop-lit-` overlay of `sel`, if it is drawn.
fn lit(win: &mut Win, sel: &str) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    let sel: &'static str = Box::leak(format!("drop-lit-{sel}").into_boxed_str());
    win.v.debug_bounds(sel)
}

/// The strong fill (the accent at half strength, never a pill's own opaque colour) painted over `b`.
fn strong_over(
    cx: &mut TestAppContext,
    win: &Win,
    b: gpui_kit::Bounds<gpui_kit::Pixels>,
    accent: gpui_kit::Hsla,
) -> bool {
    gesture_common::fills(cx, win.window).iter().any(|p| {
        gesture_common::within(&p.bounds, &b)
            && p.bounds.size.width * 2.0 > b.size.width
            && (p.color.h - accent.h).abs() < 0.02
            && p.color.a > 0.4
            && p.color.a < 0.6
    })
}

#[gpui_kit::test]
fn a_carried_branch_lights_the_refs_that_can_take_it_and_the_one_under_the_pointer_strongly(
    cx: &mut TestAppContext,
) {
    let mut win = open_drawn(cx, three_refs(), 3);
    let accent = gesture_common::window_skin(cx).accent;
    let refs_main = {
        let labels = win
            .ws
            .read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(SectionKind::Local));
        let ix = labels.iter().position(|l| l == "main").expect("a main row");
        let ki = SectionKind::ALL
            .iter()
            .position(|k| *k == SectionKind::Local)
            .unwrap();
        format!("ref-row-{}", (ki + 1) * 1_000_000 + ix)
    };
    // At rest nothing is lit.
    assert!(
        lit(&mut win, "log-pill-0").is_none(),
        "nothing carried, nothing lit"
    );

    // `side` (row 1) picked up and carried right, the button still down.
    let from = bounds(&mut win, "log-pill-1").center();
    win.v.simulate_mouse_down(from, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    for dx in [6.0, 14.0, 40.0, 120.0] {
        win.v.simulate_mouse_move(
            point(from.x + gpui_kit::px(dx), from.y + gpui_kit::px(dx / 4.0)),
            Some(MouseButton::Left),
            NO_MODS,
        );
        redraw(cx, &mut win);
    }
    assert!(cx.update(|cx| cx.has_active_drag()), "the pill is carried");
    let main_lit = lit(&mut win, "log-pill-0").expect("main's pill can take the branch: lit");
    assert!(
        lit(&mut win, &refs_main).is_some(),
        "main's Refs row can take it: lit"
    );
    assert!(
        lit(&mut win, "log-pill-1").is_none(),
        "the pill carried stays dark"
    );
    assert!(
        lit(&mut win, "log-pill-2").is_none(),
        "a branch is never dropped on a tag: dark"
    );
    assert!(
        !strong_over(cx, &win, main_lit, accent),
        "away from the pointer: the soft frame only"
    );

    // Over main's pill: that one strongly.
    let over = bounds(&mut win, "log-pill-0").center();
    for t in [0.5, 0.9, 1.0] {
        let at = point(
            from.x + (over.x - from.x) * t,
            from.y + (over.y - from.y) * t,
        );
        win.v
            .simulate_mouse_move(at, Some(MouseButton::Left), NO_MODS);
        redraw(cx, &mut win);
    }
    let main_lit = lit(&mut win, "log-pill-0").expect("still lit");
    assert!(
        strong_over(cx, &win, main_lit, accent),
        "under the pointer: the strong fill"
    );

    // Let go away from every ref: nothing lit any more.
    let away = point(over.x + gpui_kit::px(300.0), over.y + gpui_kit::px(200.0));
    win.v
        .simulate_mouse_move(away, Some(MouseButton::Left), NO_MODS);
    win.v.simulate_mouse_up(away, MouseButton::Left, NO_MODS);
    redraw(cx, &mut win);
    assert!(lit(&mut win, "log-pill-0").is_none(), "let go: dark again");
    assert!(lit(&mut win, &refs_main).is_none());
}
