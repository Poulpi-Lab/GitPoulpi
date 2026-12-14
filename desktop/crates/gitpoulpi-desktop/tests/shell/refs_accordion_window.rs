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

/// The boxes of the shown sections, top to bottom.
fn boxes(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<Bounds<Pixels>> {
    (0..12)
        .map_while(|i| bounds(cx, window, &format!("sec-box-{i}")))
        .collect()
}

/// The sections fill the stack from its top to its bottom: nothing is left blank under the last one.
fn assert_fills(cx: &mut TestAppContext, window: AnyWindowHandle, what: &str) -> Vec<f32> {
    let stack = bounds(cx, window, "refs-sections").expect("the stack");
    let b = boxes(cx, window);
    assert!(b.len() >= 4, "{what}: the sections are drawn: {b:?}");
    let first = b.first().unwrap();
    let last = b.last().unwrap();
    assert!(
        (first.top() - stack.top()).abs() < px(1.0),
        "{what}: the first section starts at the top: {first:?} in {stack:?}"
    );
    assert!(
        (last.bottom() - stack.bottom()).abs() < px(1.0),
        "{what}: the last section ends at the bottom of the pane: {last:?} in {stack:?}"
    );
    // The sections and the lines between them add up to the pane's height.
    let lines: f32 = b
        .windows(2)
        .map(|w| (w[1].top() - w[0].bottom()).as_f32())
        .sum();
    let total: f32 = b.iter().map(|r| r.size.height.as_f32()).sum::<f32>() + lines;
    assert!(
        (total - stack.size.height.as_f32()).abs() < 1.0,
        "{what}: {total} = {:?}",
        stack.size.height
    );
    b.iter().map(|r| r.size.height.as_f32()).collect()
}

fn drag(cx: &mut TestAppContext, window: AnyWindowHandle, from: Point<Pixels>, dy: f32) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_event(MouseMoveEvent {
        position: from,
        modifiers: NONE,
        pressed_button: None,
    });
    v.simulate_event(MouseDownEvent {
        position: from,
        modifiers: NONE,
        button: MouseButton::Left,
        click_count: 1,
        first_mouse: false,
    });
    let steps = 4;
    for s in 1..=steps {
        v.simulate_event(MouseMoveEvent {
            position: Point::new(from.x, from.y + px(dy * s as f32 / steps as f32)),
            modifiers: NONE,
            pressed_button: Some(MouseButton::Left),
        });
    }
    v.simulate_event(MouseUpEvent {
        position: Point::new(from.x, from.y + px(dy)),
        modifiers: NONE,
        button: MouseButton::Left,
        click_count: 1,
    });
    v.run_until_parked();
}

/// The open sections split the whole height of the pane; a drag on the line under LOCAL grows LOCAL and
/// shrinks REMOTE by as much, the total unchanged; dragged far down, REMOTE stops at its header and a row
/// and the next sections give the rest; a folded section shrinks to its header and the others take its
/// room. Nothing is ever left blank under the last section.
///
/// Falsified: the open sections drawn at a fixed height (`flex_none`) leave the pane's bottom blank (red at
/// "the last section ends at the bottom"); a `cascade` that grows the section above without taking from the
/// ones below (red at "LOCAL grew by the drag").
#[gpui_kit::test]
fn the_open_sections_fill_the_pane_and_a_drag_moves_space_between_neighbours(
    cx: &mut TestAppContext,
) {
    let repo = crowded();
    let (window, ws) = open_in(cx, &repo, &settings());
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    let before = assert_fills(cx, window, "at first");

    // Down 60 px: LOCAL takes them from REMOTE.
    let line = bounds(cx, window, "sec-split-0").expect("a line under LOCAL");
    drag(cx, window, line.center(), 60.0);
    draw(cx, window);
    assert!(!ws.read_with(cx, |ws, cx| ws.refs.read(cx).is_splitting()));
    let after = assert_fills(cx, window, "after a drag");
    assert!(
        (after[0] - before[0] - 60.0).abs() < 1.0,
        "LOCAL grew by the drag: {before:?} -> {after:?}"
    );
    assert!(
        (before[1] - after[1] - 60.0).abs() < 1.0,
        "REMOTE gave it: {before:?} -> {after:?}"
    );
    for i in 2..after.len() {
        assert!(
            (after[i] - before[i]).abs() < 1.0,
            "the others stay: {before:?} -> {after:?}"
        );
    }

    // Far down, past the window: REMOTE goes to its least (its header and a row), the next ones give the rest.
    let line = bounds(cx, window, "sec-split-0").unwrap();
    drag(cx, window, line.center(), 2000.0);
    draw(cx, window);
    let far = assert_fills(cx, window, "after a long drag");
    assert!(
        far[1] < after[1] - 20.0 && far[1] <= 28.0 + 24.0 + 8.0 + 1.0,
        "{far:?}"
    );
    assert!(
        far[2] < after[2] - 1.0,
        "the next one gave too: {after:?} -> {far:?}"
    );

    // A folded section is its header; the others take its room.
    let si = index_of(cx, &ws, SectionKind::Tags);
    let head = bounds(cx, window, &format!("sec-title-{si}")).unwrap();
    click(cx, window, head.center());
    draw(cx, window);
    let folded = assert_fills(cx, window, "with TAGS folded");
    assert!(
        (folded[si] - 28.0).abs() < 1.0,
        "TAGS is its header: {folded:?}"
    );
}

/// `Ctrl+N +` grows the section the cursor is in by a row taken from the next one, the total unchanged.
///
/// Falsified: a `cascade` that grows the section without taking from the next one (red).
#[gpui_kit::test]
fn ctrl_n_plus_takes_a_row_from_the_next_section(cx: &mut TestAppContext) {
    let repo = crowded();
    let (window, _ws) = open_in(cx, &repo, &settings());
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    run(cx, window, "palette.focus_refs_section_local");
    draw(cx, window);
    let before = assert_fills(cx, window, "at first");
    press(cx, window, "ctrl-n +");
    draw(cx, window);
    let after = assert_fills(cx, window, "after Ctrl+N +");
    // The prefix's hint shortens the pane while it shows: the row is taken from what was drawn then, and
    // the pane's height comes back to every section in proportion, a pixel or two each.
    assert!(
        (after[0] - before[0] - 24.0).abs() < 3.0,
        "{before:?} -> {after:?}"
    );
    assert!(
        (before[1] - after[1] - 24.0).abs() < 3.0,
        "{before:?} -> {after:?}"
    );
    assert!(
        ((after[0] + after[1]) - (before[0] + before[1])).abs() < 2.0,
        "the row came from the next section: {before:?} -> {after:?}"
    );
}

/// Every branch row of LOCAL and REMOTE starts with the branch icon and every tag row with the tag icon,
/// right before its name; a folder row (`feature`, the remote's own `origin`) has none, only its folder.
///
/// Falsified: no icon on ref rows (`ref_icon` always `None`) (red at "a branch icon"); the icon on every row
/// (red at "no icon on a folder").
#[gpui_kit::test]
fn branch_and_tag_rows_carry_their_icon_and_folders_do_not(cx: &mut TestAppContext) {
    let repo = repo();
    repo.git(&["branch", "feature/one"]);
    repo.git(&["branch", "feature/two"]);
    let (window, ws) = open_in(cx, &repo, &settings());
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1200.0), px(1000.0)));
    wait_until(cx, "the folder", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .row_labels(SectionKind::Local)
                .iter()
                .any(|l| l.starts_with("feature"))
        })
    });
    draw(cx, window);
    let folders = ["feature", "feature/", "origin", "origin/"];
    let mut seen = (0, 0, 0);
    for (kind, icon) in [
        (SectionKind::Local, "ref-icon-branch"),
        (SectionKind::Remote, "ref-icon-branch"),
        (SectionKind::Tags, "ref-icon-tag"),
    ] {
        let ki = [
            SectionKind::Local,
            SectionKind::Remote,
            SectionKind::Worktrees,
            SectionKind::Stashes,
            SectionKind::Tags,
        ]
        .iter()
        .position(|k| *k == kind)
        .unwrap();
        let salt = (ki + 1) * 1_000_000;
        let labels = ws.read_with(cx, |ws, cx| ws.refs.read(cx).row_labels(kind));
        assert!(!labels.is_empty(), "{kind:?} lists rows");
        for (ix, label) in labels.iter().enumerate() {
            let id = salt + ix;
            let name = bounds(cx, window, &format!("ref-label-{id}"))
                .unwrap_or_else(|| panic!("{kind:?} row {label} is drawn"));
            let drawn = bounds(cx, window, &format!("{icon}-{id}"));
            let other = bounds(cx, window, &format!("ref-icon-branch-{id}"))
                .or_else(|| bounds(cx, window, &format!("ref-icon-tag-{id}")));
            if folders.contains(&label.as_str()) {
                assert!(other.is_none(), "no icon on a folder: {kind:?} {label}");
                seen.0 += 1;
            } else {
                let icon_at =
                    drawn.unwrap_or_else(|| panic!("a branch icon / tag icon on {kind:?} {label}"));
                assert!(
                    icon_at.right() <= name.left() + px(0.5)
                        && name.left() - icon_at.right() < px(10.0),
                    "the icon sits right before the name: {icon_at:?} {name:?}"
                );
                assert!(icon_at.size.width >= px(12.0) && icon_at.size.width <= px(16.0));
                if kind == SectionKind::Tags {
                    seen.2 += 1;
                } else {
                    seen.1 += 1;
                }
            }
        }
    }
    assert!(
        seen.0 >= 2 && seen.1 >= 4 && seen.2 >= 1,
        "folders, branches, tags: {seen:?}"
    );
}

#[allow(dead_code)]
fn unused(_: Point<Pixels>) -> Point<Pixels> {
    point(px(0.0), px(0.0))
}
