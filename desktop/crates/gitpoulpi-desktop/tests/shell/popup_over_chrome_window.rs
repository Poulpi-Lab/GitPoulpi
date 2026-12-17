//! A popup drawn over the chrome (the tab bar, the status line) owns every mouse event inside its rectangle:
//! the tab or the status button underneath never sees the press or the hover. The terminal UI's own tests
//! are `crates/gitpoulpi-tui/tests/pty_popup_over_chrome.rs`; these are the same with real gestures on the
//! desktop: a context menu, a submenu and a dropdown, over the tab bar and over the status line, in a window
//! short enough that a menu has no room and is pushed over them.

use crate::gesture_common::{bounds, centre, click_at, drawn, right_click_at, settle};
use crate::tabs_common::*;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::panels::log::menu_items::Kind;
use gitpoulpi_desktop::panels::refs::SectionKind;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{
    px, AnyWindowHandle, Bounds, Entity, Modifiers, Pixels, Point, TestAppContext,
    VisualTestContext,
};

struct Rig {
    w: Win,
    ws: Entity<Workspace>,
    _keep: Vec<FixtureRepo>,
}

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(w), px(h)));
    v.run_until_parked();
    settle(cx, window);
}

/// Three repository tabs, the first active with a branch `other`, in a `width` x `height` window.
fn rig(cx: &mut TestAppContext, width: f32, height: f32) -> Rig {
    let a = repo_with(3);
    a.git(&["branch", "other"]);
    let (b, c) = (repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    w.activate(cx, Which::Repo(0));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
    resize(cx, w.window, width, height);
    Rig {
        w,
        ws,
        _keep: vec![a, b, c],
    }
}

fn try_bounds(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    sel: &str,
) -> Option<Bounds<Pixels>> {
    let mut v = VisualTestContext::from_window(window, cx);
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    v.debug_bounds(sel)
}

fn hover(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
}

/// The first of `rows` (selector prefix and count) whose rectangle holds `at`.
fn row_over(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    prefix: &str,
    n: usize,
    at: Point<Pixels>,
) -> Option<usize> {
    (0..n).find(|ix| {
        try_bounds(cx, window, &format!("{prefix}{ix}")).is_some_and(|b| b.contains(&at))
    })
}

fn hovered_tab(cx: &mut TestAppContext, r: &Rig) -> Option<usize> {
    r.w.shell.read_with(cx, |s, _| s.hovered_tab())
}

// -- the tab bar ------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_context_menu_over_the_tab_bar_takes_the_click_and_the_hover(cx: &mut TestAppContext) {
    let r = rig(cx, 1100.0, 380.0);
    let window = r.w.window;
    // The tab bar answers a hover when nothing is over it (the probe of this test).
    let tab_at = |cx: &mut TestAppContext, k: usize| {
        try_bounds(cx, window, &format!("tab-{k}")).map(|b| b.center())
    };
    let (t1, t2) = (tab_at(cx, 1).expect("tab 1"), tab_at(cx, 2).expect("tab 2"));
    hover(cx, window, t1);
    assert_eq!(hovered_tab(cx, &r), Some(1), "a bare tab is hovered");
    // The branch's menu: no room below, it is pushed to the top of the window, over the tabs. The
    // window is so short that LOCAL keeps one row in view (the sections share the pane): its first.
    let row = crate::gesture_common::refs_row_centre(cx, window, &r.ws, SectionKind::Local, "main");
    right_click_at(cx, window, row);
    let menu =
        r.ws.read_with(cx, |ws, _| ws.ref_menu().cloned())
            .expect("the branch menu opens");
    settle(cx, window);
    let n = menu.read_with(cx, |m, _| m.labels().len());
    // Which tab is under a row of the menu.
    let (_k, at, _ix) = [(1, t1), (2, t2)]
        .into_iter()
        .find_map(|(k, at)| row_over(cx, window, "ref-menu-row-", n, at).map(|ix| (k, at, ix)))
        .unwrap_or_else(|| panic!("a tab is under the menu: tabs {t1:?} {t2:?}"));
    // The pointer moves from the bare tab onto the menu row over it: no tab is lit any more.
    hover(cx, window, at);
    // A click on it is the menu's: the tab stays unfocused.
    let before = r.w.active(cx);
    click_at(cx, window, at, Modifiers::default());
    assert_eq!(r.w.active(cx), before, "the click did not reach the tab");
}

// -- the status line --------------------------------------------------------------------------------------

/// The Log's commit menu over the status line's Activity button: a narrow, short window pushes it there.
fn open_commit_menu(cx: &mut TestAppContext, r: &Rig) {
    let window = r.w.window;
    let p = centre(cx, window, "log-row-0");
    right_click_at(cx, window, p);
    assert!(
        menu_labels(cx, &r.ws).is_some(),
        "the commit menu opens on a right click"
    );
    settle(cx, window);
}

fn menu_labels(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Vec<String>> {
    ws.read_with(cx, |ws, cx| {
        ws.log.read(cx).menu().map(|m| m.read(cx).labels())
    })
}

fn activity_is_under_the_menu(cx: &mut TestAppContext, r: &Rig) -> Point<Pixels> {
    let window = r.w.window;
    let act = bounds(cx, window, "status-activity").center();
    let n =
        r.ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().map(|m| m.read(cx).items().len())
        })
        .unwrap_or(0);
    // The deepest level's rows: a submenu opens beside its parent.
    let prefix =
        r.ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().map(|m| match m.read(cx).depth() {
                0 => "log-menu-row-".to_string(),
                d => format!("log-menu-row-{d}-"),
            })
        })
        .unwrap_or_default();
    let ix = row_over(cx, window, &prefix, n, act);
    assert!(
        ix.is_some(),
        "the Activity button {act:?} is under a menu row"
    );
    act
}

#[gpui_kit::test]
fn a_context_menu_over_the_status_line_takes_the_click(cx: &mut TestAppContext) {
    let r = rig(cx, 520.0, 300.0);
    let window = r.w.window;
    open_commit_menu(cx, &r);
    let act = activity_is_under_the_menu(cx, &r);
    click_at(cx, window, act, Modifiers::default());
    settle(cx, window);
    assert!(
        !drawn(cx, window, "log-tab-git"),
        "the press on Activity under the menu was the menu's"
    );
}

#[gpui_kit::test]
fn a_submenu_over_the_status_line_takes_the_click(cx: &mut TestAppContext) {
    let r = rig(cx, 820.0, 300.0);
    let window = r.w.window;
    // Opened near the Log's left end: the submenu opens on the menu's right, over the Activity button.
    let row = bounds(cx, window, "log-row-0");
    right_click_at(
        cx,
        window,
        Point::new(row.left() + px(10.0), row.center().y),
    );
    assert!(menu_labels(cx, &r.ws).is_some(), "the commit menu opens");
    settle(cx, window);
    // Open the biggest submenu whose row is on screen: it opens beside the menu.
    let rows: Vec<(usize, usize)> =
        r.ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().map(|m| {
                m.read(cx)
                    .items()
                    .iter()
                    .enumerate()
                    .filter_map(|(ix, i)| match &i.kind {
                        Kind::Sub(rows) => Some((rows.len(), ix)),
                        _ => None,
                    })
                    .collect()
            })
        })
        .expect("the commit menu is open");
    let height = 300.0;
    let sub = rows
        .into_iter()
        .filter(|(_, ix)| {
            try_bounds(cx, window, &format!("log-menu-row-{ix}"))
                .is_some_and(|b| b.center().y < px(height - 30.0))
        })
        .max()
        .map(|(_, ix)| ix)
        .expect("a submenu row is on screen");
    let p = centre(cx, window, &format!("log-menu-row-{sub}"));
    click_at(cx, window, p, Modifiers::default());
    settle(cx, window);
    assert_eq!(
        r.ws.read_with(cx, |ws, cx| ws
            .log
            .read(cx)
            .menu()
            .map(|m| m.read(cx).depth())),
        Some(1),
        "the submenu is open"
    );
    // The window is cut to the submenu's last row: the status line is now under it.
    let last =
        r.ws.read_with(cx, |ws, cx| {
            ws.log.read(cx).menu().map(|m| m.read(cx).items().len())
        })
        .unwrap()
            - 1;
    let end = bounds(cx, window, &format!("log-menu-row-1-{last}")).bottom();
    resize(cx, window, 820.0, end.as_f32() + 5.0);
    let act = activity_is_under_the_menu(cx, &r);
    click_at(cx, window, act, Modifiers::default());
    settle(cx, window);
    assert!(
        !drawn(cx, window, "log-tab-git"),
        "the press on Activity under the submenu was the menu's"
    );
}

// -- a dropdown -------------------------------------------------------------------------------------------

#[gpui_kit::test]
fn a_dropdown_over_the_tab_bar_takes_the_click_and_the_hover(cx: &mut TestAppContext) {
    let a = repo_with(3);
    std::fs::write(a.root().join("f1.txt"), "changed\n").unwrap();
    let (b, c) = (repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    w.activate(cx, Which::Repo(0));
    let ws = w.ws(cx, 0);
    wait_commits(cx, &ws, 3);
    let window = w.window;
    resize(cx, window, 1400.0, 800.0);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
    });
    let row = centre(cx, window, "wip-row-ufiles-0");
    click_at(cx, window, row, Modifiers::default());
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    // A short window: the list, at its least height, has no room below its button and is pushed to the top,
    // over the tab bar.
    // A narrow window: the button is behind the `...`, where the list hangs from; then the window is cut
    // short, the list has no room and is pushed to the top, over the tab bar.
    resize(cx, window, 640.0, 800.0);
    let tab = |cx: &mut TestAppContext, k: usize| {
        try_bounds(cx, window, &format!("tab-{k}")).map(|b| b.center())
    };
    let more = bounds(cx, window, "view-bar-more").center();
    click_at(cx, window, more, Modifiers::default());
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the more menu");
    let ix = menu
        .read_with(cx, |m, _| {
            // The terminal UI's overflow label: `Encoding ▾`, not the encoding in force.
            m.labels()
                .iter()
                .position(|l| l.contains(gitpoulpi_i18n::msg::diff_view::B_ENCODING.get()))
        })
        .expect("the encoding row");
    let p = centre(cx, window, &format!("ref-menu-row-{ix}"));
    click_at(cx, window, p, Modifiers::default());
    assert!(
        ws.read_with(cx, |ws, _| ws.encoding_menu().is_some()),
        "the dropdown opens"
    );
    resize(cx, window, 640.0, 120.0);
    settle(cx, window);
    let list = bounds(cx, window, "encoding-menu");
    // A tab under the list, other than the active one.
    let (k, at) = [1, 2]
        .into_iter()
        .filter_map(|k| tab(cx, k).map(|t| (k, t)))
        .find(|(_, t)| list.contains(t))
        .unwrap_or_else(|| panic!("a tab is under the dropdown {list:?}"));
    hover(cx, window, at);
    assert_eq!(
        w.shell.read_with(cx, |s, _| s.hovered_tab()),
        None,
        "tab {k} is not lit under the dropdown"
    );
    let before = w.active(cx);
    click_at(cx, window, at, Modifiers::default());
    assert_eq!(w.active(cx), before, "the click did not reach tab {k}");
}
