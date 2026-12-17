//! The zoom scales the whole layout, not only the text: row heights, paddings and gaps are sized in zoomed
//! pixels, so at 200 % no row is shorter than its text.

use crate::gesture_common;
use crate::tabs_common;

use gesture_common::settle;
use gpui_kit::component::Theme;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Pixels, TestAppContext, VisualTestContext,
};
use tabs_common::*;

fn height_of(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Option<f32> {
    settle(cx, window);
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    let b: Option<Bounds<Pixels>> = VisualTestContext::from_window(window, cx).debug_bounds(sel);
    b.map(|b| b.size.height.as_f32())
}

/// The first Refs row that is drawn (the sections number their rows by a million per section).
fn first_ref_row(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<f32> {
    (1..=8).find_map(|k| height_of(cx, window, &format!("ref-row-{}", k * 1_000_000)))
}

fn zoom(cx: &mut TestAppContext, window: AnyWindowHandle, steps: usize, key: &'static str) {
    for _ in 0..steps {
        press(cx, window, key);
    }
}

#[gpui_kit::test]
fn at_200_percent_the_rows_grow_with_the_text_and_none_is_clipped(cx: &mut TestAppContext) {
    let repo = repo_with(3);
    for i in 0..4 {
        repo.git(&["branch", &format!("b{i}")]);
    }
    let w = open_on(cx, repo.root());
    let window = w.window;
    settle(cx, window);
    let ref_100 = first_ref_row(cx, window).expect("a Refs row is drawn at 100 %");
    let tab_100 = height_of(cx, window, "tab-0").expect("a tab is drawn at 100 %");

    zoom(cx, window, 10, "ctrl-=");
    assert_eq!(cx.update(|cx| gitpoulpi_desktop::zoom::percent(cx)), 200);
    let font = cx.update(|cx| f32::from(Theme::global(cx).font_size));
    assert!(font >= 25.0, "the text is doubled: {font}");

    let ref_200 = first_ref_row(cx, window).expect("a Refs row is drawn at 200 %");
    let tab_200 = height_of(cx, window, "tab-0").expect("a tab is drawn at 200 %");
    assert!(
        (ref_200 - 2.0 * ref_100).abs() <= 1.0,
        "a Refs row doubles: {ref_100} -> {ref_200}"
    );
    assert!(
        tab_200 >= 1.9 * tab_100,
        "a tab doubles: {tab_100} -> {tab_200}"
    );
    // Not clipped: every row holds a line of the zoomed text.
    assert!(
        ref_200 >= font * 1.4,
        "a Refs row ({ref_200}) holds its text ({font})"
    );
    assert!(
        tab_200 >= font * 1.4,
        "a tab ({tab_200}) holds its text ({font})"
    );

    // The palette's rows and the Clone dialog's rows too.
    cx.update_window(window, |_, win, cx| {
        gitpoulpi_desktop::commands::palette::open(win, cx)
    })
    .unwrap();
    cx.run_until_parked();
    let pick = height_of(cx, window, "pick-row-0").expect("a palette row is drawn");
    assert!(
        pick >= font * 1.4,
        "a palette row ({pick}) holds its text ({font})"
    );
    press(cx, window, "escape");
    w.run(cx, "global.clone");
    let source = height_of(cx, window, "clone-source-0").expect("a Clone source is drawn");
    assert!(
        source >= font * 1.4,
        "a Clone source row ({source}) holds its text ({font})"
    );
    let name = height_of(cx, window, "clone-full-path").expect("the full path line is drawn");
    assert!(
        name >= font * 0.7,
        "the full path line ({name}) is as tall as its text"
    );
    press(cx, window, "escape");

    // Back to 100 %: the rows are what they were.
    zoom(cx, window, 10, "ctrl--");
    assert_eq!(cx.update(|cx| gitpoulpi_desktop::zoom::percent(cx)), 100);
    let again = first_ref_row(cx, window).unwrap();
    assert!((again - ref_100).abs() < 0.6, "{ref_100} {again}");
}
