//! Every page's footer ends with the Activity button, as the terminal UI's (`paint_status_button` on Home,
//! Radar and Workspaces too): a click opens the Activity Log, on every repository from a page that has none
//! in front. The Workspaces page also has its title row and its key line.

use crate::gesture_common::{centre, click_at, drawn};
use crate::tabs_common;

use gitpoulpi_desktop::app::tabs::model::Which;
use gitpoulpi_desktop::panels::activity::activity_log;
use gitpoulpi_desktop::panels::activity::log_model::Scope;
use gpui_kit::{Modifiers, TestAppContext};
use tabs_common::*;

fn open_from(cx: &mut TestAppContext, w: &Win, button: &str) {
    frames(cx, w);
    assert!(drawn(cx, w.window, button), "{button} is drawn");
    let at = centre(cx, w.window, button);
    click_at(cx, w.window, at, Modifiers::default());
    let view = cx
        .update(|cx| activity_log::current(cx))
        .unwrap_or_else(|| panic!("{button} opened the Activity Log"));
    assert_eq!(
        view.read_with(cx, |v, _| v.scope.clone()),
        Scope::All,
        "{button}: every repository"
    );
    use gpui_kit::component::WindowExt as _;
    use gpui_kit::AppContext as _;
    cx.update_window(w.window, |_, window, cx| window.close_dialog(cx))
        .unwrap();
    cx.run_until_parked();
}

#[gpui_kit::test]
fn home_radar_and_workspaces_end_their_footer_with_the_activity_button(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    w.activate(cx, Which::Home);
    open_from(cx, &w, "home-activity");
    w.activate(cx, Which::Radar);
    open_from(cx, &w, "radar-activity");
    w.with(cx, |s, window, cx| s.open_workspaces(window, cx));
    assert_eq!(w.active(cx), Which::Workspaces);
    frames(cx, &w);
    assert!(drawn(cx, w.window, "ws-title"), "the Workspaces title row");
    assert!(
        crate::gesture_common::is_bold(cx, w.window, "ws-title"),
        "bold as the terminal UI's page title"
    );
    assert!(
        drawn(cx, w.window, "ws-hint-Enter") && drawn(cx, w.window, "ws-hint-Esc"),
        "the key line"
    );
    open_from(cx, &w, "ws-activity");
    // A repository tab keeps its own: this repository.
    w.activate(cx, Which::Repo(0));
    frames(cx, &w);
    let at = centre(cx, w.window, "status-activity");
    click_at(cx, w.window, at, Modifiers::default());
    let view = cx.update(|cx| activity_log::current(cx)).unwrap();
    assert_eq!(view.read_with(cx, |v, _| v.scope.clone()), Scope::ThisRepo);
}
