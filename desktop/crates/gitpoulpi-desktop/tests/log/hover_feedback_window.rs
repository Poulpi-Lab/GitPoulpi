//! The small buttons of the changes pane's header and the title bar light up under the pointer, as the
//! other desktop buttons do: a band in the hover colour is painted over the element.

use crate::commit_ops_common;
use crate::gesture_common::{bounds, fills, settle, window_skin};

use commit_ops_common::*;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, Modifiers, TestAppContext, VisualTestContext};

/// Whether a quad in the hover colour `sel` lights up in covers its middle: the theme's, or the toolbar
/// buttons' for a control of the title bar.
fn lit(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> bool {
    let skin = window_skin(cx);
    let hover = if sel.starts_with("title-") {
        skin.tb_bg_hover
    } else {
        skin.hover
    };
    let b = bounds(cx, window, sel);
    fills(cx, window).into_iter().any(|p| {
        (p.color.h - hover.h).abs() < 0.01
            && (p.color.s - hover.s).abs() < 0.01
            && (p.color.l - hover.l).abs() < 0.01
            && p.bounds.contains(&b.center())
            && p.bounds.size.width <= b.size.width + gpui_kit::px(40.0)
    })
}

fn over(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    let at = bounds(cx, window, sel).center();
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(
        gpui_kit::point(at.x + gpui_kit::px(40.0), at.y + gpui_kit::px(40.0)),
        None,
        Modifiers::default(),
    );
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
    settle(cx, window);
}

#[gpui_kit::test]
fn the_discard_cross_the_path_tree_toggle_and_the_about_button_light_up_under_the_pointer(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    std::fs::write(repo.root().join("new.txt"), "x\n").unwrap();
    let (window, _ws) = open_log(cx, &repo, 1);
    settle(cx, window);
    for sel in ["discard-all", "title-about"] {
        assert!(
            !lit(cx, window, sel),
            "{sel} is plain with the pointer away"
        );
        over(cx, window, sel);
        assert!(lit(cx, window, sel), "{sel} lights up under the pointer");
    }
    // The Path / Tree toggle: the segment that is off lights up (the one on keeps its accent fill).
    let mut any = false;
    for sel in ["m-path", "m-tree"] {
        over(cx, window, sel);
        any |= lit(cx, window, sel);
    }
    assert!(any, "the segment that is off lights up under the pointer");
}
