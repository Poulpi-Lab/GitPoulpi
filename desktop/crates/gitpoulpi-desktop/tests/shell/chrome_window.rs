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

    // The section header: Expand all, Collapse all, a rule, the sections checklist.
    let at = center(cx, window, "sec-head-0");
    right_click(cx, window, at);
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a right click on the header opens the section menu");
    let labels = menu.read_with(cx, |m, _| m.labels());
    assert_eq!(labels.len(), 4, "{labels:?}");
    assert!(
        labels[0].contains("Expand all") && labels[1].contains("Collapse all"),
        "{labels:?}"
    );
    assert!(
        labels[2].is_empty(),
        "a rule between the folds and the checklist: {labels:?}"
    );
    assert!(labels[3].contains("sections"), "{labels:?}");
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
    let at = center(cx, window, "title-open-in");
    click(cx, window, at);
    let shell = cx.update(|cx| gitpoulpi_desktop::app::tabs::shell_of(cx).expect("the shell"));
    let menu = shell
        .read_with(cx, |s, _| s.tab_menu().cloned())
        .expect("the button opens the Open in popup");
    let labels = menu.read_with(cx, |m, _| m.labels());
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
