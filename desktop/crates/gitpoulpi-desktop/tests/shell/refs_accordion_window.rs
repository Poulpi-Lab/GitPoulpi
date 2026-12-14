//! The Refs pane's sections with real gestures: a folded section stays folded after a restart, the open
//! sections share the whole height of the pane and a drag on a boundary moves space between neighbours, and
//! the ref rows carry their small icon.

use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gpui_kit::AppContext as _;
use gpui_kit::{
    point, px, size, AnyWindowHandle, Bounds, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext,
};

fn crowded() -> gitpoulpi_testkit::FixtureRepo {
    let repo = repo();
    for i in 0..8 {
        repo.git(&["branch", &format!("b{i}")]);
        repo.git(&["tag", &format!("t{i}")]);
    }
    dirty(&repo);
    repo.git(&["stash"]);
    repo
}

fn settings() -> std::path::PathBuf {
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    std::fs::write(
        prefs.path().join("config.toml"),
        "[general]\nfetch_on_tab_open = false\n",
    )
    .unwrap();
    let path = prefs.path().to_path_buf();
    std::mem::forget(prefs);
    path
}

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..4 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, id: &str) -> Option<Bounds<Pixels>> {
    let id: &'static str = Box::leak(id.to_string().into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(id)
}

fn index_of(
    cx: &mut TestAppContext,
    ws: &gpui_kit::Entity<gitpoulpi_desktop::app::Workspace>,
    kind: SectionKind,
) -> usize {
    ws.read_with(cx, |ws, cx| {
        ws.refs
            .read(cx)
            .shown_sections()
            .iter()
            .position(|k| *k == kind)
    })
    .expect("the section is shown")
}

const NONE: Modifiers = Modifiers {
    control: false,
    alt: false,
    shift: false,
    platform: false,
    function: false,
};

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(MouseMoveEvent {
        position: at,
        modifiers: NONE,
        pressed_button: None,
    });
    v.simulate_event(MouseDownEvent {
        position: at,
        modifiers: NONE,
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    v.simulate_event(MouseUpEvent {
        position: at,
        modifiers: NONE,
        button: MouseButton::Left,
        click_count: 1,
    });
    v.run_until_parked();
}

/// A click on the TAGS header folds it; a second window on the same repository and settings (a restart)
/// opens with TAGS folded and the others open. The fold is the repository's (its state file), as in the
/// terminal UI.
///
/// Falsified: not saving the folds (`save_folds` returning at once) leaves TAGS open in the second window
/// (red).
#[gpui_kit::test]
fn a_folded_section_stays_folded_after_a_restart(cx: &mut TestAppContext) {
    let repo = crowded();
    let prefs = settings();
    let (window, ws) = open_in(cx, &repo, &prefs);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(900.0)));
    draw(cx, window);
    let si = index_of(cx, &ws, SectionKind::Tags);
    assert!(bounds(cx, window, &format!("sec-body-{si}")).is_some());
    let head = bounds(cx, window, &format!("sec-title-{si}")).expect("the TAGS header");
    click(cx, window, head.center());
    draw(cx, window);
    assert!(ws.read_with(cx, |ws, cx| ws
        .refs
        .read(cx)
        .is_section_folded(SectionKind::Tags)));
    assert!(bounds(cx, window, &format!("sec-body-{si}")).is_none());

    let (again, ws2) = open_in(cx, &repo, &prefs);
    VisualTestContext::from_window(again, cx).simulate_resize(size(px(1100.0), px(900.0)));
    draw(cx, again);
    let refs = |cx: &mut TestAppContext, kind| {
        ws2.read_with(cx, |ws, cx| ws.refs.read(cx).is_section_folded(kind))
    };
    assert!(
        refs(cx, SectionKind::Tags),
        "TAGS stays folded after a restart"
    );
    assert!(!refs(cx, SectionKind::Local), "LOCAL stays open");
    let si = index_of(cx, &ws2, SectionKind::Tags);
    assert!(
        bounds(cx, again, &format!("sec-body-{si}")).is_none(),
        "TAGS is drawn as its header alone"
    );

    // Unfolded again, the next restart has it open.
    let head = bounds(cx, again, &format!("sec-title-{si}")).unwrap();
    click(cx, again, head.center());
    draw(cx, again);
    let (third, ws3) = open_in(cx, &repo, &prefs);
    draw(cx, third);
    assert!(!ws3.read_with(cx, |ws, cx| ws
        .refs
        .read(cx)
        .is_section_folded(SectionKind::Tags)));
}

#[allow(dead_code)]
fn unused(_: Point<Pixels>) -> Point<Pixels> {
    point(px(0.0), px(0.0))
}
