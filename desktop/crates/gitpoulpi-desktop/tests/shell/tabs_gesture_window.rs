//! The tab bar driven with the mouse: a click switches, the cross and a middle click close (after asking),
//! a drag onto another tab moves it, a right click opens the tab menu.

use crate::tabs_common;

use gitpoulpi_desktop::app::tabs::model::Which;
use gpui_kit::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Point, TestAppContext,
    VisualTestContext,
};
use tabs_common::*;

fn at(cx: &mut TestAppContext, w: &Win, id: &'static str) -> Point<gpui_kit::Pixels> {
    frames(cx, w);
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center()
}

fn event<E: gpui_kit::InputEvent>(cx: &mut TestAppContext, w: &Win, e: E) {
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.simulate_event(e);
    v.run_until_parked();
}

fn down(p: Point<gpui_kit::Pixels>, button: MouseButton) -> MouseDownEvent {
    MouseDownEvent {
        position: p,
        modifiers: Modifiers::default(),
        button,
        click_count: 1,
        first_mouse: false,
    }
}

fn up(p: Point<gpui_kit::Pixels>, button: MouseButton) -> MouseUpEvent {
    MouseUpEvent {
        position: p,
        modifiers: Modifiers::default(),
        button,
        click_count: 1,
    }
}

fn click(cx: &mut TestAppContext, w: &Win, p: Point<gpui_kit::Pixels>, button: MouseButton) {
    event(cx, w, down(p, button));
    event(cx, w, up(p, button));
}

#[gpui_kit::test]
fn the_tab_bar_answers_clicks_the_cross_a_middle_click_a_drag_and_a_right_click(
    cx: &mut TestAppContext,
) {
    let (a, b, c) = (repo_with(2), repo_with(2), repo_with(2));
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    w.open_path(cx, c.root());
    let names = w.names(cx);
    assert_eq!(w.active(cx), Which::Repo(2));

    // A click on a tab switches to it.
    let p = at(cx, &w, "tab-0");
    click(cx, &w, p, MouseButton::Left);
    assert_eq!(w.active(cx), Which::Repo(0));

    // A right click opens the tab menu, Escape closes it.
    let p = at(cx, &w, "tab-1");
    event(cx, &w, down(p, MouseButton::Right));
    assert!(
        w.shell.read_with(cx, |s, _| s.tab_menu().is_some()),
        "a right click opens the tab menu"
    );
    press(cx, w.window, "escape");
    assert!(w.shell.read_with(cx, |s, _| s.tab_menu().is_none()));

    // A drag of the first tab onto the last one moves it there.
    let from = at(cx, &w, "tab-0");
    let to = at(cx, &w, "tab-2");
    event(cx, &w, down(from, MouseButton::Left));
    for step in 1..=4 {
        let t = step as f32 / 4.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y);
        event(
            cx,
            &w,
            MouseMoveEvent {
                position: p,
                modifiers: Modifiers::default(),
                pressed_button: Some(MouseButton::Left),
            },
        );
    }
    event(cx, &w, up(to, MouseButton::Left));
    frames(cx, &w);
    assert_eq!(
        w.names(cx),
        [names[1].clone(), names[2].clone(), names[0].clone()],
        "the drag moved the first tab to the end"
    );

    // The cross asks, Cancel keeps the tab; a middle click asks too and closes on the answer.
    let p = at(cx, &w, "tab-close-1");
    click(cx, &w, p, MouseButton::Left);
    assert!(dialog_open(cx, w.window), "the cross asks first");
    answer(cx, w.window, 1);
    assert_eq!(w.names(cx).len(), 3, "Cancel keeps the tab");

    let p = at(cx, &w, "tab-1");
    click(cx, &w, p, MouseButton::Middle);
    assert!(dialog_open(cx, w.window), "a middle click asks first");
    answer(cx, w.window, 0);
    assert_eq!(w.names(cx).len(), 2, "the answer closed the tab");
}

#[gpui_kit::test]
fn the_plus_opens_the_new_menu_and_the_tab_menu_is_the_terminal_uis_with_its_title(
    cx: &mut TestAppContext,
) {
    let a = repo_with(2);
    let w = open_on(cx, a.root());
    w.activate(cx, Which::Repo(0));
    let radar_row = gitpoulpi_i18n::msg::tab_bar::PLUS_RADAR.get();
    let ws_row = gitpoulpi_i18n::msg::workspaces::PAGE_WORKSPACES.get();
    let new_row = gitpoulpi_i18n::msg::tab_bar::PLUS_NEW_TAB.get();

    // A right click on the tab: titled with the repository's name, New tab and the close group, a rule
    // between the groups, and no Radar or Workspaces row (those belong to the `+` menu).
    let p = at(cx, &w, "tab-0");
    event(cx, &w, down(p, MouseButton::Right));
    let menu = w
        .shell
        .read_with(cx, |s, _| s.tab_menu().cloned())
        .expect("the tab menu opened");
    let (title, labels, rules) = menu.read_with(cx, |m, _| {
        (
            m.title().map(str::to_string),
            m.labels(),
            m.rows().iter().filter(|r| r.separator).count(),
        )
    });
    assert_eq!(title.as_deref(), Some(w.names(cx)[0].as_str()));
    assert_eq!(labels[0], new_row);
    assert!(
        !labels.iter().any(|l| l == radar_row || l == ws_row),
        "{labels:?}"
    );
    assert!(rules >= 3, "the groups are told apart by rules");
    press(cx, w.window, "escape");

    // The `+` opens the small menu under it: New tab, and the Workspaces row while that tab is closed (the
    // Radar tab is open, so no Radar row).
    let p = at(cx, &w, "tab-new");
    click(cx, &w, p, MouseButton::Left);
    let menu = w
        .shell
        .read_with(cx, |s, _| s.tab_menu().cloned())
        .expect("the `+` menu opened");
    let (title, l) = menu.read_with(cx, |m, _| (m.title().map(str::to_string), m.labels()));
    assert_eq!(
        title.as_deref(),
        Some(gitpoulpi_i18n::msg::tab_bar::PLUS_MENU_TITLE.get())
    );
    assert_eq!(l[0], new_row);
    assert!(!l.iter().any(|x| x == radar_row), "{l:?}");
    assert!(l.iter().any(|x| x == ws_row), "{l:?}");
    press(cx, w.window, "escape");

    // With the Radar tab closed its row is there and reopens it; the Workspaces row opens its tab and is
    // gone while it is open.
    w.run(cx, "palette.radar_close_tab");
    let p = at(cx, &w, "tab-new");
    click(cx, &w, p, MouseButton::Left);
    let menu = w.shell.read_with(cx, |s, _| s.tab_menu().cloned()).unwrap();
    let l = menu.read_with(cx, |m, _| m.labels());
    let ix = l
        .iter()
        .position(|x| x == radar_row)
        .unwrap_or_else(|| panic!("a Radar row in {l:?}"));
    cx.update(|cx| menu.update(cx, |m, cx| m.activate(ix, cx)));
    cx.run_until_parked();
    assert_eq!(w.active(cx), Which::Radar);
    let p = at(cx, &w, "tab-new");
    click(cx, &w, p, MouseButton::Left);
    let menu = w.shell.read_with(cx, |s, _| s.tab_menu().cloned()).unwrap();
    let l = menu.read_with(cx, |m, _| m.labels());
    let ix = l.iter().position(|x| x == ws_row).unwrap();
    cx.update(|cx| menu.update(cx, |m, cx| m.activate(ix, cx)));
    cx.run_until_parked();
    assert_eq!(w.active(cx), Which::Workspaces);
    let p = at(cx, &w, "tab-new");
    click(cx, &w, p, MouseButton::Left);
    let menu = w.shell.read_with(cx, |s, _| s.tab_menu().cloned()).unwrap();
    let l = menu.read_with(cx, |m, _| m.labels());
    assert!(!l.iter().any(|x| x == ws_row), "{l:?}");
    // New tab: a fresh Home.
    cx.update(|cx| menu.update(cx, |m, cx| m.activate(0, cx)));
    cx.run_until_parked();
    assert_eq!(w.active(cx), Which::Home);
}

#[gpui_kit::test]
fn a_file_diff_left_open_is_gone_when_its_tab_comes_back(cx: &mut TestAppContext) {
    // The terminal UI's window starts over on each tab it shows: back on the tab, the Log, not the diff.
    use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
    let (a, b) = (repo_with(2), repo_with(2));
    std::fs::write(a.root().join("f1.txt"), "changed\n").unwrap();
    let w = open_on(cx, a.root());
    w.open_path(cx, b.root());
    let p = at(cx, &w, "tab-0");
    click(cx, &w, p, MouseButton::Left);
    let ws = w.ws(cx, 0);
    wait_until(cx, "the working changes", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.right.read(cx).section_len(StatusSection::Unstaged)
        }) == 1
    });
    ws.update(cx, |ws, cx| {
        ws.right.update(cx, |r, cx| {
            r.click_row(StatusSection::Unstaged, 0, Modifiers::default(), cx)
        })
    });
    w.run(cx, "status.open_diff");
    wait_until(cx, "the diff", |cx| {
        ws.read_with(cx, |ws, _| ws.diff_is_open())
    });
    let p = at(cx, &w, "tab-1");
    click(cx, &w, p, MouseButton::Left);
    assert_eq!(w.active(cx), Which::Repo(1));
    let p = at(cx, &w, "tab-0");
    click(cx, &w, p, MouseButton::Left);
    assert_eq!(w.active(cx), Which::Repo(0));
    assert!(
        ws.read_with(cx, |ws, _| !ws.diff_is_open()),
        "the Log is back, not the diff"
    );
}
