//! The window's chrome driven by real keys and clicks: the Ctrl+G / Ctrl+N hint (the terminal UI's key list),
//! the title bar's logo (About), version (release notes) and Search button (workspace search), the Refs
//! pane's section and folder menus.

use crate::refs_ops_common as common;

use common::*;
use gitpoulpi_desktop::commands::keys::pending_hint;
use gpui_kit::AppContext as _;
use gpui_kit::{
    AnyWindowHandle, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Point, TestAppContext,
    VisualTestContext,
};

fn draw(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

fn center(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &'static str,
) -> Point<gpui_kit::Pixels> {
    draw(cx, window);
    VisualTestContext::from_window(window, cx)
        .debug_bounds(id)
        .unwrap_or_else(|| panic!("{id} is drawn"))
        .center()
}

fn click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
            first_mouse: false,
        },
    );
    sim(
        cx,
        window,
        MouseUpEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Left,
            click_count: 1,
        },
    );
}

fn right_click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<gpui_kit::Pixels>) {
    sim(
        cx,
        window,
        MouseDownEvent {
            position: at,
            modifiers: Modifiers::default(),
            button: MouseButton::Right,
            click_count: 1,
            first_mouse: false,
        },
    );
    cx.run_until_parked();
}

#[gpui_kit::test]
fn the_prefix_chords_show_the_terminal_uis_key_list_and_escape_cancels(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    draw(cx, window);
    assert!(cx.update(|cx| pending_hint(cx)).is_none());

    press(cx, window, "ctrl-g");
    let hint = cx
        .update(|cx| pending_hint(cx))
        .expect("Ctrl+G waits for a key");
    for part in [
        "Ctrl+G: ",
        "=stage",
        "=stage-all",
        "=pull",
        "=push",
        "=stash",
        "Esc",
    ] {
        assert!(hint.contains(part), "{part:?} is in {hint:?}");
    }
    draw(cx, window);
    assert!(
        VisualTestContext::from_window(window, cx)
            .debug_bounds("prefix-hint")
            .is_some(),
        "the hint is on screen"
    );
    press(cx, window, "escape");
    assert!(cx.update(|cx| pending_hint(cx)).is_none(), "Esc cancels");

    press(cx, window, "ctrl-n");
    let hint = cx
        .update(|cx| pending_hint(cx))
        .expect("Ctrl+N waits for a key");
    for part in [
        "Ctrl+N: ",
        "=theme",
        "=language",
        "=settings",
        "=about",
        "Esc",
    ] {
        assert!(hint.contains(part), "{part:?} is in {hint:?}");
    }
    press(cx, window, "escape");
    assert!(cx.update(|cx| pending_hint(cx)).is_none());
}

#[gpui_kit::test]
fn the_logo_opens_about_the_version_the_release_notes_and_search_the_workspace_search(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);

    let at = center(cx, window, "title-about");
    click(cx, window, at);
    assert!(dialog_open(cx, window), "the logo opens a dialog");
    let about = cx
        .update(|cx| gitpoulpi_desktop::info::current(cx))
        .expect("it is the About window");
    assert_eq!(
        about.read_with(cx, |v, _| v.mode()),
        gitpoulpi_desktop::info::Mode::Facts
    );
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));

    let at = center(cx, window, "title-version");
    click(cx, window, at);
    assert!(
        !dialog_open(cx, window),
        "the version opens the Release notes tab, not a dialog"
    );
    assert!(gitpoulpi_desktop::updates::notes::is_open());
    press(cx, window, "escape");
    assert!(!gitpoulpi_desktop::updates::notes::is_open());

    // Search is the workspace search, not the command palette (which has the palette's own hint).
    let at = center(cx, window, "title-search");
    click(cx, window, at);
    assert!(dialog_open(cx, window), "the search button opens a dialog");
    let palette_open = cx.update(|cx| {
        gitpoulpi_desktop::commands::picker::current(cx).is_some_and(|p| p.read(cx).is_palette())
    });
    assert!(!palette_open, "it is not the command palette");
    // The terminal UI's popup: 86 % x 72 % of the window, over its centre, the kind chips on one line.
    draw(cx, window);
    let room = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    let popup = gpui_kit::VisualTestContext::from_window(window, cx)
        .debug_bounds("dialog-0")
        .expect("the popup is drawn");
    assert!(
        popup.size.width.as_f32() >= room.width.as_f32() * 0.8
            && popup.size.height.as_f32() >= room.height.as_f32() * 0.65,
        "a large popup: {popup:?} in {room:?}"
    );
    let mid = popup.center();
    assert!(
        (mid.x.as_f32() - room.width.as_f32() / 2.0).abs() < 4.0,
        "centred across the window: {popup:?} in {room:?}"
    );
    let first = center(cx, window, "ws-search-chip-0");
    let last = center(cx, window, "ws-search-chip-7");
    assert_eq!(first.y, last.y, "the chips on one line");
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn a_right_click_on_a_section_header_and_on_a_folder_open_the_terminal_uis_menus(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    repo.git(&["branch", "feat/a"]);
    repo.git(&["branch", "feat/b"]);
    let (window, ws) = open(cx, &repo);
    frames(cx, window, 3);
    draw(cx, window);

    // The section header: Expand all, Collapse all, a rule, Maximize, a rule, Hide all, Show all, a rule, Move
    // up, Move down, a rule, the sections checklist (the terminal UI's section menu and the desktop's order rows).
    let at = center(cx, window, "sec-head-0");
    right_click(cx, window, at);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a right click on the header opens the section menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(labels.len(), 12, "{labels:?}");
    assert!(
        labels[0].contains("Expand all") && labels[1].contains("Collapse all"),
        "{labels:?}"
    );
    assert!(
        labels[2].is_empty()
            && labels[4].is_empty()
            && labels[7].is_empty()
            && labels[10].is_empty(),
        "rules between the groups: {labels:?}"
    );
    assert!(labels[3].contains("Maximize"), "{labels:?}");
    assert!(labels[11].contains("sections"), "{labels:?}");
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));

    // A folder row: hide / solo everything under it, a rule, fold below it.
    for _ in 0..8 {
        let on_folder = ws.read_with(cx, |ws, cx| {
            let r = ws.refs.read(cx);
            r.selected_row_origin().is_some() && r.selected_target().is_none()
        });
        if on_folder {
            break;
        }
        ws.update(cx, |ws, cx| {
            ws.refs.update(cx, |r, cx| r.move_selection(1, cx))
        });
        frames(cx, window, 2);
        draw(cx, window);
    }
    let origin = ws
        .read_with(cx, |ws, cx| ws.refs.read(cx).selected_row_origin())
        .expect("a folder row is selected and drawn");
    let at = Point::new(origin.x, origin.y - gpui_kit::px(10.0));
    right_click(cx, window, at);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a right click on a folder opens its menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(labels.len(), 5, "{labels:?}");
    assert!(labels[0].contains("all in graph"), "{labels:?}");
    assert!(labels[2].is_empty(), "a rule: {labels:?}");
    assert!(labels[3].contains("subfolders"), "{labels:?}");
}

#[gpui_kit::test]
fn the_open_in_button_lists_the_entries_with_the_default_marked_and_configure_opens_settings(
    cx: &mut TestAppContext,
) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    // Room for the whole path and the button, however long the temp folder makes the fixture's path.
    crate::gesture_common::widen_for(cx, window, repo.root());
    let at = center(cx, window, "title-open-in");
    click(cx, window, at);
    let shell = cx.update(|cx| gitpoulpi_desktop::app::tabs::shell_of(cx).expect("the shell"));
    let menu = shell
        .read_with(cx, |s, _| s.open_in_combo().cloned())
        .expect("the button opens the Open in popup");
    let labels: Vec<String> = menu.read_with(cx, |m, _| {
        m.rows().iter().map(|r| r.label.clone()).collect()
    });
    let last = labels.last().expect("at least the Configure row");
    assert!(last.contains("Configure"), "{labels:?}");
    // Every entry row carries the default mark or its blank (the terminal UI's popup).
    for l in &labels[..labels.len() - 1] {
        assert!(l.starts_with("\u{2022} ") || l.starts_with("  "), "{l:?}");
    }
    if labels.len() > 1 {
        assert_eq!(
            labels.iter().filter(|l| l.starts_with('\u{2022}')).count(),
            1,
            "exactly one default: {labels:?}"
        );
    }
    // Down to the last row, Enter: Settings opens on the Open in page.
    for _ in 0..labels.len() {
        press(cx, window, "down");
    }
    press(cx, window, "enter");
    let page = cx
        .update(|cx| gitpoulpi_desktop::settings::current(cx))
        .map(|v| v.read_with(cx, |v, _| v.page()));
    assert_eq!(page, Some(gitpoulpi_app::settings::Page::OpenIn));
}

#[gpui_kit::test]
fn the_prefix_hint_is_the_status_lines_row_and_names_the_badge_key(cx: &mut TestAppContext) {
    use gitpoulpi_app::keymap::{self, Ctx};
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    draw(cx, window);
    press(cx, window, "ctrl-n");
    draw(cx, window);
    let hint = cx.update(|cx| pending_hint(cx)).expect("Ctrl+N waits");
    // The terminal UI's own row, from the shared function: the badge item sits after the collapse keys.
    assert_eq!(
        hint,
        gitpoulpi_app::prefix_hint::prefix_hint(&keymap::current(), Ctx::NavPrefix, false)
    );
    assert!(
        hint.contains(&format!(
            "<badge>={}",
            gitpoulpi_i18n::msg::footer_hint::FOCUS_SUBPANE.get()
        )),
        "{hint}"
    );
    // It replaces the status line: the bottom row of the window, no strip above the toolbar.
    let bounds = VisualTestContext::from_window(window, cx)
        .debug_bounds("prefix-hint")
        .expect("the hint is drawn");
    let viewport = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    assert!(
        (f32::from(viewport.height - (bounds.origin.y + bounds.size.height))).abs() < 4.0,
        "{bounds:?} in {viewport:?}"
    );
    press(cx, window, "escape");
}

#[gpui_kit::test]
fn ctrl_n_flags_the_panes_and_a_badge_key_focuses_its_pane(cx: &mut TestAppContext) {
    use gitpoulpi_app::keymap::Ctx;
    use gitpoulpi_desktop::commands::context::window_state;
    use gitpoulpi_desktop::commands::nav_badges::{char_for, NavTarget};
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    draw(cx, window);
    let pane = |cx: &mut TestAppContext| {
        cx.update_window(window, |_, w, cx| window_state(w, cx).pane)
            .unwrap()
    };
    // No flags until the prefix waits.
    assert!(cx.update(|cx| char_for(NavTarget::Log, cx)).is_none());
    press(cx, window, "ctrl-n");
    draw(cx, window);
    let log = cx
        .update(|cx| char_for(NavTarget::Log, cx))
        .expect("the Log has a flag");
    let filter = cx
        .update(|cx| char_for(NavTarget::RefsFilter, cx))
        .expect("the Refs filter has one");
    assert_eq!(filter, '1', "badges start at 1, as in the terminal UI");
    // Each flag is on screen, the Log's right of the Refs'.
    let at = |cx: &mut TestAppContext, c: char| {
        let id: &'static str = Box::leak(format!("nav-badge-{c}").into_boxed_str());
        VisualTestContext::from_window(window, cx)
            .debug_bounds(id)
            .unwrap_or_else(|| panic!("flag {c} is drawn"))
    };
    assert!(at(cx, log).origin.x > at(cx, filter).origin.x);
    // The flag under the octopus: `Ctrl+N a` opens About.
    let about = at(cx, 'a');
    let logo = VisualTestContext::from_window(window, cx)
        .debug_bounds("title-about")
        .expect("the logo is drawn");
    assert!(about.origin.y > logo.origin.y, "{about:?} under {logo:?}");
    // A section's badge lands in the Refs, and the flags go.
    let local = cx
        .update(|cx| {
            char_for(
                NavTarget::Refs(gitpoulpi_desktop::panels::refs::SectionKind::Local),
                cx,
            )
        })
        .expect("the Local section has a flag");
    let key: &'static str = Box::leak(local.to_string().into_boxed_str());
    press(cx, window, key);
    assert_eq!(pane(cx), Ctx::Refs, "a section's badge focuses the Refs");
    draw(cx, window);
    assert!(cx.update(|cx| char_for(NavTarget::Log, cx)).is_none());
    // The Log's badge brings the keyboard back to the Log.
    press(cx, window, "ctrl-n");
    draw(cx, window);
    let key: &'static str = Box::leak(log.to_string().into_boxed_str());
    press(cx, window, key);
    assert_eq!(pane(cx), Ctx::Log, "the Log's badge focuses the Log");
    // Esc cancels: no hint, no flags.
    press(cx, window, "ctrl-n");
    press(cx, window, "escape");
    draw(cx, window);
    assert!(cx.update(|cx| pending_hint(cx)).is_none());
    assert!(cx.update(|cx| char_for(NavTarget::Log, cx)).is_none());
}

#[gpui_kit::test]
fn the_menu_key_in_the_refs_opens_the_same_menu_as_a_right_click_on_the_row(
    cx: &mut TestAppContext,
) {
    use gitpoulpi_desktop::commands::nav_badges::{char_for, NavTarget};
    let repo = repo();
    let (window, ws) = open_waiting(cx, &repo, "main");
    draw(cx, window);
    // The keyboard goes to the Refs through the Local section's badge.
    press(cx, window, "ctrl-n");
    draw(cx, window);
    let badge = cx
        .update(|cx| {
            char_for(
                NavTarget::Refs(gitpoulpi_desktop::panels::refs::SectionKind::Local),
                cx,
            )
        })
        .expect("the Local section has a flag");
    let key: &'static str = Box::leak(badge.to_string().into_boxed_str());
    press(cx, window, key);
    select(cx, &ws, local("topic"));
    draw(cx, window);

    press(cx, window, "shift-f10");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("Shift+F10 opened the ref menu");
    let by_key = menu.read_with(cx, |m, _| m.labels());
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));

    let at = row_point(cx, window, &ws, local("topic"));
    right_click(cx, window, at);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the right click opened the ref menu");
    let by_click = menu.read_with(cx, |m, _| m.labels());
    assert!(!by_key.is_empty());
    assert_eq!(by_key, by_click, "the key and the click give one menu");
}
