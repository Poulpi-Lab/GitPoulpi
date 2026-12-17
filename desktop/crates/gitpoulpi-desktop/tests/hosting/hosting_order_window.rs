//! The PULL REQUESTS and ISSUES lists move among the Refs pane's sections like any other section (the
//! terminal UI arranges them with the others, `gitpoulpi_app::sections_order`): a drag of their header onto
//! the line between two sections (the faded copy and the drop line on that line), Alt+Up / Alt+Down and the
//! palette's Move Section rows while they have the keyboard, the order saved for the repository and read
//! back by a second window, and "Reset section order".

use crate::hosting_common;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_desktop::app::Workspace;
use gpui_kit::{
    point, px, size, AnyWindowHandle, AppContext as _, Bounds, Entity, Modifiers, MouseButton,
    Pixels, Point, TestAppContext, VisualTestContext,
};
use hosting_common::*;

use SidebarSection::{Issues, Local, PullRequests, Remote};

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

/// The sections of the pane in drawing order, the hosting lists included.
fn stack(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<SidebarSection> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).shown_stack(cx))
}

fn place(cx: &mut TestAppContext, ws: &Entity<Workspace>, s: SidebarSection) -> usize {
    stack(cx, ws)
        .iter()
        .position(|x| *x == s)
        .unwrap_or_else(|| panic!("{s:?} is shown"))
}

fn saved_order(repo: &gitpoulpi_testkit::FixtureRepo) -> Vec<String> {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    gitpoulpi_session::RepoState::load(&path)
        .unwrap_or_default()
        .sidebar_sections_order
}

/// Presses on the title of `head` (a header's selector), carries it in steps to `to` and draws; the button
/// stays down.
fn carry(cx: &mut TestAppContext, window: AnyWindowHandle, head: &str, to: Point<Pixels>) {
    draw(cx, window);
    let b = bounds(cx, window, head).expect("the header is drawn");
    let from = point(b.left() + px(40.0), b.center().y);
    let m = Modifiers::default();
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_move(from, None, m);
        v.simulate_mouse_down(from, MouseButton::Left, m);
        for i in 1..=8 {
            let t = i as f32 / 8.0;
            let p = point(from.x, from.y + (to.y - from.y) * t);
            v.simulate_mouse_move(p, MouseButton::Left, m);
        }
        v.run_until_parked();
    }
    draw(cx, window);
}

fn let_go(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    {
        let mut v = VisualTestContext::from_window(window, cx);
        v.simulate_mouse_up(at, MouseButton::Left, Modifiers::default());
        v.run_until_parked();
    }
    draw(cx, window);
}

/// The ISSUES header carried over the upper half of LOCAL: the faded copy follows the pointer, the drop line
/// lies on the stack's top edge; let go, ISSUES is drawn first, above LOCAL, and the order is saved. Then
/// the PULL REQUESTS header carried over the lower half of ISSUES: the drop line lies on the line under
/// ISSUES (its hairline, within a pixel), and PULL REQUESTS lands second. A second window on the repository
/// opens with that order.
///
/// Falsified: the hosting lists left out of the stack's order (`order::RefsPanel::stack` not sorting them)
/// keeps ISSUES under the Refs sections after the drop (red); the header without its drag
/// (`hosting/render.rs`) shows no faded copy (red).
#[gpui_kit::test]
fn a_hosting_header_dragged_onto_a_line_lands_there(cx: &mut TestAppContext) {
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    let start = stack(cx, &ws);
    assert_eq!(start[0], Local, "{start:?}");
    assert!(
        place(cx, &ws, Issues) > place(cx, &ws, Remote),
        "the built-in order: the hosting lists under the Refs sections: {start:?}"
    );

    // ISSUES above LOCAL.
    let local = bounds(cx, window, "sec-box-0").expect("LOCAL's box");
    let to = point(local.center().x, local.top() + px(6.0));
    carry(cx, window, "hosting-head-1", to);
    assert!(
        bounds(cx, window, gitpoulpi_desktop::util::drag_copy::SELECTOR).is_some(),
        "the faded copy follows the pointer"
    );
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_drop_gap()),
        Some(0)
    );
    let line = bounds(cx, window, "sec-drop-line").expect("the drop line is drawn");
    assert!(
        (line.top() - local.top()).abs() < px(1.0),
        "on the stack's top edge: {line:?} / {local:?}"
    );
    let_go(cx, window, to);
    assert_eq!(stack(cx, &ws)[0], Issues, "{:?}", stack(cx, &ws));
    let issues = bounds(cx, window, "hosting-box-1").expect("ISSUES is drawn");
    let local = bounds(cx, window, "sec-box-0").expect("LOCAL's box");
    assert!(
        issues.bottom() <= local.top() + px(0.5),
        "ISSUES is drawn above LOCAL: {issues:?} / {local:?}"
    );
    assert!(
        bounds(cx, window, "sec-drop-line").is_none(),
        "the line is gone"
    );
    wait_until(cx, "the order saved", |_| {
        saved_order(&repo).first().map(String::as_str) == Some("ISSUES")
    });

    // PULL REQUESTS under ISSUES: the drop line on the line between ISSUES and LOCAL.
    let issues = bounds(cx, window, "hosting-box-1").unwrap();
    let to = point(issues.center().x, issues.bottom() - px(6.0));
    carry(cx, window, "hosting-head-0", to);
    assert_eq!(
        ws.read_with(cx, |ws, cx| ws.refs.read(cx).section_drop_gap()),
        Some(1)
    );
    let line = bounds(cx, window, "sec-drop-line").expect("the drop line is drawn");
    let hair = bounds(cx, window, "sec-split-0-line")
        .or_else(|| bounds(cx, window, "sec-rule-0"))
        .expect("the line under ISSUES");
    assert!(
        (line.center().y - hair.center().y).abs() <= px(1.0),
        "on the line under ISSUES: {line:?} / {hair:?}"
    );
    let_go(cx, window, to);
    assert_eq!(
        stack(cx, &ws)[..3],
        [Issues, PullRequests, Local],
        "{:?}",
        stack(cx, &ws)
    );
    wait_until(cx, "the second move saved", |_| {
        saved_order(&repo).get(1).map(String::as_str) == Some("PULL REQUESTS")
    });

    // A restart: a second window on the same repository opens with that order (its lists are linked
    // already: linking them again would write a fresh state file).
    let (again, ws2) = open(cx, &repo, &host, false);
    draw(cx, again);
    wait_until(cx, "the second window's lists", |cx| {
        stack(cx, &ws2).contains(&Issues) && stack(cx, &ws2).contains(&Local)
    });
    assert_eq!(stack(cx, &ws2)[..3], [Issues, PullRequests, Local]);
}

/// Runs the palette row `label` in `window`.
fn palette(cx: &mut TestAppContext, window: AnyWindowHandle, label: &str) {
    let label = label.to_string();
    cx.update_window(window, |_, w, cx| {
        let ctx = gitpoulpi_desktop::commands::context::window_state(w, cx).palette_context();
        let row = gitpoulpi_desktop::commands::palette::rows(&label, ctx)
            .into_iter()
            .find(|r| r.label.as_ref() == label)
            .unwrap_or_else(|| panic!("no palette row {label:?}"));
        (row.run)(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// With the keyboard on an issue, Alt+Up moves ISSUES above PULL REQUESTS and keeps the keyboard there;
/// Alt+Down puts it back; `Ctrl+N Shift+Up` and the palette's Move Section Up move it again, up to the top;
/// "Reset section order" puts the built-in order back.
///
/// Falsified: `RefsPaneOp::MoveSection` acting on the Refs section with the selection whatever has the
/// keyboard (`refs_pane.rs`) moves LOCAL, not ISSUES (red).
#[gpui_kit::test]
fn the_keys_and_the_palette_move_the_hosting_list_with_the_keyboard(cx: &mut TestAppContext) {
    use gitpoulpi_i18n::msg::palette as p;
    let repo = repo();
    let host = Host::new();
    let (window, ws) = open(cx, &repo, &host, true);
    VisualTestContext::from_window(window, cx).simulate_resize(size(px(1100.0), px(1000.0)));
    draw(cx, window);
    let n = stack(cx, &ws).len();
    assert_eq!(stack(cx, &ws)[n - 2..], [PullRequests, Issues]);
    focus_sections(cx, window, &ws);
    select_item(cx, &ws, "#10");
    draw(cx, window);

    key(cx, window, "alt-up");
    draw(cx, window);
    assert_eq!(stack(cx, &ws)[n - 2..], [Issues, PullRequests]);
    let h = hosting(cx, &ws);
    assert!(
        cx.update_window(window, |_, w, cx| h.read(cx).has_focus(w, cx))
            .unwrap(),
        "the keyboard stays on the hosting lists"
    );
    key(cx, window, "alt-down");
    draw(cx, window);
    assert_eq!(stack(cx, &ws)[n - 2..], [PullRequests, Issues]);

    key(cx, window, "ctrl-n shift-up");
    draw(cx, window);
    assert_eq!(stack(cx, &ws)[n - 2..], [Issues, PullRequests]);
    // The palette's row, grayed by the list with the keyboard, not by LOCAL (first, it could not go up).
    for _ in 0..n {
        focus_sections(cx, window, &ws);
        draw(cx, window);
        if place(cx, &ws, Issues) == 0 {
            break;
        }
        palette(cx, window, p::REFS_MOVE_SECTION_UP.get());
        draw(cx, window);
    }
    assert_eq!(stack(cx, &ws)[0], Issues, "{:?}", stack(cx, &ws));

    palette(cx, window, p::REFS_RESET_SECTION_ORDER.get());
    draw(cx, window);
    assert_eq!(stack(cx, &ws)[n - 2..], [PullRequests, Issues]);
    assert_eq!(stack(cx, &ws)[0], Local);
}
