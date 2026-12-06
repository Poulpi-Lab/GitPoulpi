//! The chips and the dropdowns of the window's chrome against the terminal UI, driven by real clicks and key
//! chords on the headless window: the toolbar's profile field and its list, the tab bar's workspace chip and
//! its list, the toolbar's Flow and LFS dropdowns and the tab menu opened by its key, each hanging from the
//! control it belongs to (never a centred chooser).

use crate::gesture_common::{click_at, settle};
use crate::tabs_common::*;

use gitpoulpi_i18n::msg;
use gpui_kit::{AnyWindowHandle, Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext};

fn resize(cx: &mut TestAppContext, window: AnyWindowHandle, w: f32, h: f32) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(h)));
    v.run_until_parked();
    settle(cx, window);
}

fn bounds(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Option<Bounds<Pixels>> {
    settle(cx, window);
    let sel: &'static str = Box::leak(sel.to_string().into_boxed_str());
    VisualTestContext::from_window(window, cx).debug_bounds(sel)
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) {
    settle(cx, window);
    let at = bounds(cx, window, sel)
        .unwrap_or_else(|| panic!("{sel} is drawn"))
        .center();
    click_at(cx, window, at, Modifiers::default());
    settle(cx, window);
}

fn keys(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes(keys);
    v.run_until_parked();
    settle(cx, window);
}

/// `list` hangs from `field`: on its top edge (above it) or its bottom edge (under it), its left edge
/// within the field's width.
fn hangs_from(list: Bounds<Pixels>, field: Bounds<Pixels>) -> bool {
    let touch = |a: Pixels, b: Pixels| (a - b).abs() <= gpui_kit::px(3.0);
    (touch(list.bottom(), field.top()) || touch(list.top(), field.bottom()))
        && list.left() >= field.left() - gpui_kit::px(3.0)
        && list.left() <= field.right()
}

fn no_centred_chooser(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| gitpoulpi_desktop::commands::picker::current(cx).is_none())
}

/// A config folder with two identity profiles, `work` the global default.
fn two_profiles() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(
        dir.path().join("config.toml"),
        r#"[general]
active_profile = "work"

[[profiles]]
id = "work"
name = "Work"
author_name = "Alice Martin"
author_email = "alice@example.com"

[[profiles]]
id = "oss"
name = "Open source"
author_name = "Alice M."
author_email = "alice@oss.example"
"#,
    )
    .unwrap();
    dir
}

#[gpui_kit::test]
fn the_profile_field_ends_the_toolbar_and_its_list_hangs_from_it(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on_in(cx, repo.root(), two_profiles());
    resize(cx, w.window, 1400.0, 900.0);
    let field = bounds(cx, w.window, "tb-profile").expect("the profile field is drawn");
    let bar = bounds(cx, w.window, "toolbar").expect("the toolbar");
    assert!(
        (bar.right() - field.right()).abs() <= gpui_kit::px(12.0),
        "the field ends the toolbar: {field:?} in {bar:?}"
    );
    click(cx, w.window, "tb-profile");
    let ws = w.ws(cx, 0);
    let combo = ws
        .read_with(cx, |ws, _| ws.profile_combo().cloned())
        .expect("a click opens the field's list");
    assert!(no_centred_chooser(cx), "no centred chooser");
    let list = bounds(cx, w.window, "tb-profile-list").expect("the list is drawn");
    assert!(hangs_from(list, field), "{list:?} hangs from {field:?}");
    let rows = combo.read_with(cx, |c, _| c.rows().to_vec());
    let labels: Vec<_> = rows.iter().map(|r| r.label.as_str()).collect();
    assert_eq!(
        labels,
        vec![
            msg::profile_bar::default_named("Work").as_str(),
            "Work",
            "Open source"
        ]
    );
    assert!(rows[0].current, "the default row is the choice in force");
    // A click on a row stores the choice in the repository's state.
    click(cx, w.window, "tb-profile-row-2");
    assert!(ws.read_with(cx, |ws, _| ws.profile_combo().is_none()));
    assert_eq!(
        gitpoulpi_desktop::profile::stored(repo.root()).as_deref(),
        Some("oss")
    );
    // `Repository: Change Profile...` opens the same list at the field.
    run(cx, w.window, "palette.change_profile");
    settle(cx, w.window);
    assert!(ws.read_with(cx, |ws, _| ws.profile_combo().is_some()));
    assert!(no_centred_chooser(cx));
}

#[gpui_kit::test]
fn the_workspace_chip_opens_its_list_under_it(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    resize(cx, w.window, 1400.0, 900.0);
    let mut all = gitpoulpi_link::workspaces_store::load_in(&w.prefs);
    all.create("Space").add_repo(repo.root(), None);
    assert!(gitpoulpi_link::workspaces_store::save_in(&w.prefs, &all));
    w.with(cx, |s, _, cx| s.refresh_ws_chip(cx));
    settle(cx, w.window);
    let chip = bounds(cx, w.window, "tab-ws-chip").expect("the chip is drawn");
    click(cx, w.window, "tab-ws-chip");
    let combo = w
        .shell
        .read_with(cx, |s, _| s.ws_combo().cloned())
        .expect("a click opens the chip's list");
    assert!(no_centred_chooser(cx), "no centred chooser");
    let list = bounds(cx, w.window, "ws-chip-list").expect("the list is drawn");
    assert!(hangs_from(list, chip), "{list:?} hangs under {chip:?}");
    let rows = combo.read_with(cx, |c, _| c.rows().to_vec());
    assert_eq!(rows.len(), 3, "No workspace, Space, Manage workspaces...");
    assert!(rows[0].current, "No workspace is the one in force");
    assert!(rows[1].swatch.is_some(), "a workspace row has its colour");
    click(cx, w.window, "ws-chip-row-1");
    assert!(w.shell.read_with(cx, |s, _| s.ws_combo().is_none()));
    assert!(
        w.shell.read_with(cx, |s, _| s.chip().active.is_some()),
        "the pick switched to the workspace"
    );
}

/// A repository with a workflow, so the toolbar has its Flow button.
fn repo_with_flow() -> gitpoulpi_testkit::FixtureRepo {
    let repo = repo_with(2);
    let dir = repo.root().join(".gitpoulpi");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("workflow.toml"),
        r#"template = "github-flow"

[[base]]
name = "main"
protected = true

[[topic]]
id = "feature"
label = "Feature"
pattern = "feature/{slug}"
parent = "main"
finish = [{ into = "main", merge = "merge" }]
"#,
    )
    .unwrap();
    repo
}

#[gpui_kit::test]
fn the_flow_and_lfs_dropdowns_and_the_tab_menu_hang_from_their_controls(cx: &mut TestAppContext) {
    let repo = repo_with_flow();
    let w = open_on(cx, repo.root());
    resize(cx, w.window, 1400.0, 900.0);
    let ws = w.ws(cx, 0);
    for _ in 0..20 {
        settle(cx, w.window);
        if bounds(cx, w.window, "tb-flow").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let flow = bounds(cx, w.window, "tb-flow").expect("the Flow button");
    click(cx, w.window, "tb-flow");
    assert!(
        no_centred_chooser(cx),
        "the Flow menu is not a centred chooser"
    );
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the Flow dropdown");
    assert_eq!(
        menu.read_with(cx, |m, _| m.caption()),
        Some(msg::flow::TOOLBAR.get().to_string())
    );
    let drawn = bounds(cx, w.window, "ref-menu").expect("the menu is drawn");
    assert!(hangs_from(drawn, flow), "{drawn:?} hangs from {flow:?}");
    press(cx, w.window, "escape");

    // Ctrl+G l: the LFS dropdown, the terminal UI's five rows, at the toolbar's start when the bar has no
    // LFS button.
    keys(cx, w.window, "ctrl-g l");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the LFS dropdown");
    assert_eq!(menu.read_with(cx, |m, _| m.labels()).len(), 5);
    let drawn = bounds(cx, w.window, "ref-menu").expect("the menu is drawn");
    let bar = bounds(cx, w.window, "toolbar").expect("the toolbar");
    assert!(
        drawn.left() <= bar.left() + gpui_kit::px(16.0)
            && ((drawn.bottom() - bar.top()).abs() <= gpui_kit::px(8.0)
                || (drawn.top() - bar.bottom()).abs() <= gpui_kit::px(8.0)),
        "{drawn:?} hangs from the toolbar's start {bar:?}"
    );
    press(cx, w.window, "escape");

    // Ctrl+T: the tab's menu, under the tab.
    let tab = bounds(cx, w.window, "tab-0").expect("the tab");
    keys(cx, w.window, "ctrl-t");
    assert!(w.shell.read_with(cx, |s, _| s.tab_menu().is_some()));
    let drawn = bounds(cx, w.window, "pop-menu").expect("the tab menu is drawn");
    assert!(
        (drawn.top() - tab.bottom()).abs() <= gpui_kit::px(3.0)
            && (drawn.left() - tab.left()).abs() <= gpui_kit::px(3.0),
        "{drawn:?} hangs under {tab:?}"
    );
}

/// Rests the pointer at `at` long enough for a tooltip to come.
fn rest(cx: &mut TestAppContext, window: AnyWindowHandle, at: gpui_kit::Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_mouse_move(at, None, Modifiers::default());
    v.run_until_parked();
    for _ in 0..2 {
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(900));
        settle(cx, window);
    }
}

/// The chip's tooltip does not stay painted over its open list (the terminal UI draws no tooltip while a
/// list has the keyboard).
#[gpui_kit::test]
fn the_profile_field_says_nothing_over_its_open_list(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on_in(cx, repo.root(), two_profiles());
    resize(cx, w.window, 1400.0, 900.0);
    let field = bounds(cx, w.window, "tb-profile").expect("the profile field is drawn");
    rest(cx, w.window, field.center());
    assert!(
        bounds(cx, w.window, "gp-tooltip").is_some(),
        "the field's tooltip shows"
    );
    click(cx, w.window, "tb-profile");
    rest(cx, w.window, field.center());
    let ws = w.ws(cx, 0);
    assert!(ws.read_with(cx, |ws, _| ws.profile_combo().is_some()));
    assert!(
        bounds(cx, w.window, "gp-tooltip").is_none(),
        "no tooltip over the open list"
    );
}

/// Below 1000 px the side panes give way so the Log keeps the columns the terminal UI keeps at the same
/// window width: Ref goes first, then Date; Graph, Message, Author and SHA stay.
///
/// Falsified: with the Author floor back at 4 cells less its padding (40 px), the Author column is 40 px at
/// 800 px and the last assertion fails.
#[gpui_kit::test]
fn a_narrow_window_keeps_the_terminal_uis_log_columns(cx: &mut TestAppContext) {
    let repo = repo_with(2);
    let w = open_on(cx, repo.root());
    let ws = w.ws(cx, 0);
    resize(cx, w.window, 1000.0, 700.0);
    let l = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    assert!(l.ref_w == 0.0, "Ref is given up at 1000 px: {l:?}");
    assert!(
        l.date_w > 0.0 && l.graph_w > 0.0 && l.author_w > 0.0 && l.sha_w > 0.0,
        "Graph, Author, Date and SHA stay at 1000 px: {l:?}"
    );
    resize(cx, w.window, 800.0, 600.0);
    let l = ws.read_with(cx, |ws, cx| ws.log.read(cx).column_layout());
    assert!(
        l.ref_w == 0.0 && l.date_w == 0.0,
        "Ref and Date go at 800 px: {l:?}"
    );
    assert!(
        l.graph_w > 0.0 && l.author_w > 0.0 && l.sha_w > 0.0 && l.message_w > 0.0,
        "Graph, Message, Author and SHA stay at 800 px: {l:?}"
    ); // The terminal UI's 4 Author cells show 4 letters of the name ("Dana"): past its two paddings (16 px)
       // the desktop's column keeps 4 cells of text, not an ellipsis alone.
    assert!(
        l.author_w >= 4.0 * 10.0 + 16.0 - 0.5,
        "Author keeps 4 letters past its padding at 800 px: {l:?}"
    );
}
