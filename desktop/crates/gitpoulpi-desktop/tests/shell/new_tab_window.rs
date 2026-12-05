//! `+` > New tab and Alt+T open the terminal UI's transient "New tab": a tab of its own after the repository
//! tabs, lit (the Home tab is not), on the repository list titled "New tab" with the keyboard in its search.
//! Its cross goes back to the tab that was on screen; the Home tab's own button drops it. Real key presses
//! and clicks through the window.

use crate::commit_ops_common::press;
use crate::tabs_common;

use gitpoulpi_desktop::app::tabs::model::Which;
use gpui_kit::{AppContext as _, Modifiers, Point, TestAppContext, VisualTestContext};
use tabs_common::*;

fn at(cx: &mut TestAppContext, w: &Win, id: &'static str) -> Option<Point<gpui_kit::Pixels>> {
    frames(cx, w);
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.debug_bounds(id).map(|b| b.center())
}

fn click(cx: &mut TestAppContext, w: &Win, p: Point<gpui_kit::Pixels>) {
    let mut v = VisualTestContext::from_window(w.window, cx);
    v.simulate_click(p, Modifiers::default());
    v.run_until_parked();
}

fn new_tab_shown(cx: &mut TestAppContext, w: &Win) -> bool {
    w.shell.read_with(cx, |s, _| s.new_tab_open())
}

#[gpui_kit::test]
fn alt_t_opens_a_new_tab_of_its_own_and_its_cross_goes_back(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    let names = w.names(cx);
    assert_eq!(w.active(cx), Which::Repo(0));
    assert!(at(cx, &w, "tab-newtab").is_none());

    press(cx, w.window, "alt-t");
    frames(cx, &w);
    assert!(new_tab_shown(cx, &w), "a New tab is open");
    assert_eq!(w.names(cx), names, "no repository tab was added or removed");
    let tab = at(cx, &w, "tab-newtab").expect("the New tab is drawn in the bar");
    let repo_tab = at(cx, &w, "tab-0").unwrap();
    let plus = at(cx, &w, "tab-new").unwrap();
    assert!(
        repo_tab.x < tab.x && tab.x < plus.x,
        "after the repository tabs, before the `+`"
    );
    // The list is titled "New tab" and the search has the keyboard (the footer's search keys).
    let (title_new, searching) = cx
        .update_window(w.window, |_, window, cx| {
            let home = w.shell.read(cx).home().read(cx);
            (home.is_new_tab(), home.search_focused(window, cx))
        })
        .unwrap();
    assert!(title_new);
    assert!(searching, "the search has the keyboard");

    // Its cross: back to the repository tab, the New tab gone.
    let cross = at(cx, &w, "tab-newtab-close").unwrap();
    click(cx, &w, cross);
    assert_eq!(w.active(cx), Which::Repo(0));
    assert!(!new_tab_shown(cx, &w));
    assert!(at(cx, &w, "tab-newtab").is_none());

    // The Home tab's own button while a New tab shows: the plain Home, no New tab.
    press(cx, w.window, "alt-t");
    assert!(new_tab_shown(cx, &w));
    let home = at(cx, &w, "tab-home").expect("the Home tab is drawn");
    click(cx, &w, home);
    assert_eq!(w.active(cx), Which::Home);
    assert!(!new_tab_shown(cx, &w));
}
