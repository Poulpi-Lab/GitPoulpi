//! Headless tests of the author avatars in the Log: `ui.avatars = graph` puts a picture inside each
//! commit circle (the nodes grow to hold it), `author` puts a round one at the start of the Author
//! column, `off` draws none; both fit the row height.

mod commit_ops_common;

use commit_ops_common::*;
use gitpoulpi_desktop::graph::{AVATAR_NODE_R, CH};
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::{px, AppContext as _, TestAppContext, VisualTestContext};

fn open_with(
    cx: &mut TestAppContext,
    placement: &str,
    fallback: &str,
) -> (gpui_kit::AnyWindowHandle, VisualTestContext) {
    isolate_process_env();
    let repo = repo_with_side();
    let prefs = tempfile::tempdir().unwrap();
    let paths = gitpoulpi_config::ConfigPaths::for_dir(prefs.path());
    for (k, v) in [("ui.avatars", placement), ("ui.avatar_fallback", fallback)] {
        gitpoulpi_config::DesktopConfig::set_in_file(&paths, k, v).unwrap();
    }
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    std::mem::forget(repo);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
    let v = VisualTestContext::from_window(window, cx);
    (window, v)
}

fn bounds(
    v: &mut VisualTestContext,
    sel: &'static str,
) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    v.debug_bounds(sel)
}

#[gpui_kit::test]
fn avatars_sit_in_the_commit_circles_with_the_graph_placement(cx: &mut TestAppContext) {
    for fallback in ["identicon", "initials"] {
        let (_w, mut v) = open_with(cx, "graph", fallback);
        let b = bounds(&mut v, "log-avatar-graph-0").expect("an avatar in the first circle");
        assert!(
            b.size.width > px(8.0) && b.size.width < px(2.0 * AVATAR_NODE_R),
            "inside the ring: {b:?}"
        );
        assert!(b.size.height < px(CH), "fits the row height: {b:?}");
        assert!(
            bounds(&mut v, "log-avatar-author-0").is_none(),
            "none in the Author column"
        );
    }
}

#[gpui_kit::test]
fn the_author_placement_puts_a_round_picture_at_the_start_of_the_column(cx: &mut TestAppContext) {
    let (_w, mut v) = open_with(cx, "author", "initials");
    let b = bounds(&mut v, "log-avatar-author-0").expect("an avatar in the Author column");
    assert!(b.size.height <= px(CH) && b.size.width == b.size.height);
    assert!(
        bounds(&mut v, "log-avatar-graph-0").is_none(),
        "none in the circles"
    );
}

#[gpui_kit::test]
fn no_avatar_is_drawn_when_they_are_off(cx: &mut TestAppContext) {
    let (_w, mut v) = open_with(cx, "off", "identicon");
    assert!(bounds(&mut v, "log-avatar-graph-0").is_none());
    assert!(bounds(&mut v, "log-avatar-author-0").is_none());
}
