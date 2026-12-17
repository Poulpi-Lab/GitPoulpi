//! Gaps a side by side capture against the terminal UI found in the shell: where the palette's show/hide
//! checklist of the Refs sections hangs, where the keyboard stays after a right click on a Refs row, and
//! `Alt+W` with no workspace. Every test goes through the window: keys, the palette and real clicks.

use crate::gesture_common::{bounds, refs_row_centre, right_click_at};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::panels::refs::SectionKind;
use gpui_kit::{AppContext as _, Focusable as _, TestAppContext};

/// The palette's "Left pane: Show/Hide Sections..." opens the checklist under the pane's top left corner,
/// as the terminal UI does (`refs_area.x + 2, refs_area.y + 1`), not at the selected row.
#[gpui_kit::test]
fn the_palettes_sections_checklist_hangs_from_the_top_of_the_refs_pane(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    // A row well down the pane is selected: the old place was under it.
    select(cx, &ws, local("topic"));
    let tag = refs_row_centre(cx, window, &ws, SectionKind::Tags, "v1");
    press(cx, window, "ctrl-p");
    cx.simulate_input(window, "Show/Hide Sections");
    cx.run_until_parked();
    press(cx, window, "enter");
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("the checklist is open");
    let at = menu.read_with(cx, |m, _| m.position);
    let header = bounds(cx, window, "refs-header");
    assert!(
        at.y <= header.bottom() + gpui_kit::px(16.0) && at.y >= header.top(),
        "under the pane's title: {at:?} {header:?}"
    );
    assert!(
        at.x <= header.left() + gpui_kit::px(24.0),
        "at the pane's left: {at:?} {header:?}"
    );
    assert!(at.y < tag.y, "not down at the rows: {at:?} {tag:?}");
}

/// While `Ctrl+N` waits, the About key's flag hangs under the logo, wholly below the title bar (the bar
/// clips what it holds: the flag was cut in half), on the tab row as the terminal UI's row 1.
#[gpui_kit::test]
fn the_about_flag_hangs_under_the_title_bar_whole(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    press(cx, window, "ctrl-n");
    let flag = bounds(cx, window, "nav-badge-a");
    let bar = bounds(cx, window, "title-left");
    let logo = bounds(cx, window, "title-about");
    assert!(
        flag.top() >= bar.bottom() - gpui_kit::px(0.5),
        "below the bar: {flag:?} {bar:?}"
    );
    assert!(
        flag.size.height > gpui_kit::px(8.0),
        "the flag has its height: {flag:?}"
    );
    assert!(
        flag.left() >= logo.left() - gpui_kit::px(8.0) && flag.left() <= logo.right(),
        "under the logo: {flag:?} {logo:?}"
    );
    press(cx, window, "escape");
}

/// Where the dialog on top was drawn, whether it is centred in the window, and the window's size. (The
/// headless window lays a dialog out at the window's edge margin whatever its anchor, so the frame's own
/// record is read: what the toolkit was asked for and the size drawn.)
fn top_dialog(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
) -> ((f32, f32, f32, f32), bool, gpui_kit::Size<gpui_kit::Pixels>) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| w.draw(cx).clear(cx))
            .unwrap();
        cx.run_until_parked();
    }
    let (rect, centred) = cx
        .update(gitpoulpi_desktop::movable::top_place)
        .expect("a framed dialog is open");
    let view = cx
        .update_window(window, |_, w, _| w.viewport_size())
        .unwrap();
    (rect, centred, view)
}

/// About (a click on the octopus), a form (the palette's Add Remote) and the folder picker (Create Patch)
/// are centred in the window, as the terminal UI draws them (`dialog_kit::centered`); the picker is as tall
/// as the terminal UI's (the window less two rows, up to 32 rows), so the open folder's children show.
#[gpui_kit::test]
fn about_the_forms_and_the_folder_picker_are_centred(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let logo = bounds(cx, window, "title-about").center();
    crate::gesture_common::click_at(cx, window, logo, Default::default());
    assert!(dialog_open(cx, window), "About opened");
    let (_, centred, _) = top_dialog(cx, window);
    assert!(centred, "About is centred");
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window));

    press(cx, window, "ctrl-p");
    cx.simulate_input(window, "Remote: Add Remote");
    cx.run_until_parked();
    press(cx, window, "enter");
    assert!(form_open(cx), "the Add remote form opened");
    let (_, centred, _) = top_dialog(cx, window);
    assert!(centred, "the form is centred");
    press(cx, window, "escape");

    // The update panel (`Ctrl+N u`).
    press(cx, window, "ctrl-n u");
    let (_, centred, _) = top_dialog(cx, window);
    assert!(centred, "the update panel is centred");
    press(cx, window, "escape");

    run(cx, window, "palette.create_patch_from_wip");
    assert!(
        cx.update(|cx| gitpoulpi_desktop::folder_picker::current(cx))
            .is_some(),
        "the picker opened"
    );
    let (rect, centred, view) = top_dialog(cx, window);
    assert!(centred, "the folder picker is centred");
    let want = (view.height.as_f32() - 36.0).min(576.0);
    assert!(
        rect.3 >= want - 40.0,
        "the picker takes the terminal UI's height: {rect:?} in {view:?}"
    );
}

fn form_open(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| gitpoulpi_desktop::form_dialog::current(cx))
        .is_some()
}

/// The title bar's "Global search" gives way first, as the terminal UI's: in a window too narrow for the
/// whole title and its words it is the magnifier alone (still a button), in a wide one it has its words.
#[gpui_kit::test]
fn global_search_shrinks_to_its_icon_when_the_title_leaves_no_room(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    let resize = |cx: &mut TestAppContext, w: f32| {
        let v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.simulate_resize(gpui_kit::size(gpui_kit::px(w), gpui_kit::px(800.0)));
        v.run_until_parked();
    };
    resize(cx, 2400.0);
    let wide = bounds(cx, window, "global-search");
    resize(cx, 700.0);
    let narrow = bounds(cx, window, "global-search");
    assert!(
        wide.size.width > gpui_kit::px(60.0),
        "the words in a wide window: {wide:?}"
    );
    assert!(
        narrow.size.width < gpui_kit::px(40.0),
        "the icon alone in a narrow one: {narrow:?}"
    );
}

/// A right click on a branch row opens its menu without taking the keyboard to the Refs pane (the terminal
/// UI keeps its focus for a ref, stash, submodule or worktree row): after Esc, Shift+F10 opens the menu of
/// the pane that had the keyboard (the Log's WIP row), not the branch's again.
#[gpui_kit::test]
fn a_right_click_on_a_branch_row_leaves_the_keyboard_where_it_was(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, ws) = open(cx, &repo);
    cx.update_window(window, |_, w, cx| {
        let handle = ws.read(cx).log.read(cx).focus_handle(cx);
        handle.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
    let row = refs_row_centre(cx, window, &ws, SectionKind::Local, "topic");
    right_click_at(cx, window, row);
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_some()),
        "the branch's menu opened"
    );
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.ref_menu().is_none()));
    let (refs_focused, log_focused) = cx
        .update_window(window, |_, w, cx| {
            let ws = ws.read(cx);
            (
                ws.refs.read(cx).focus_handle(cx).contains_focused(w, cx),
                ws.log.read(cx).focus_handle(cx).contains_focused(w, cx),
            )
        })
        .unwrap();
    assert!(!refs_focused, "the Refs pane did not take the keyboard");
    assert!(log_focused, "the Log keeps it");
    press(cx, window, "shift-f10");
    assert!(
        ws.read_with(cx, |ws, _| ws.ref_menu().is_none()),
        "Shift+F10 does not reopen the branch's menu"
    );
}

/// `Ctrl+W` asks before closing the tab, under the terminal UI's title for every confirmation ("Confirm"),
/// with "Close tab" and "Cancel".
#[gpui_kit::test]
fn ctrl_w_asks_under_the_confirm_title(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    press(cx, window, "ctrl-w");
    let ask = cx
        .update(|cx| gitpoulpi_desktop::dialogs::current(cx))
        .expect("the confirmation");
    let (title, choices) = ask.read_with(cx, |a, _| {
        let s = a.spec();
        (
            s.title.clone(),
            s.choices
                .iter()
                .map(|c| c.label.clone())
                .collect::<Vec<_>>(),
        )
    });
    use gitpoulpi_i18n::msg::{dialog, menu_repo, overlays};
    assert_eq!(title, overlays::CONFIRM_TITLE.get());
    assert_eq!(choices, [menu_repo::CLOSE_TAB.get(), dialog::CANCEL.get()]);
}

/// The About opened from the keyboard (`Ctrl+N a`) takes its own keys at once: `c` opens its color list.
#[gpui_kit::test]
fn the_about_opened_by_its_key_takes_c_at_once(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    press(cx, window, "ctrl-n");
    press(cx, window, "a");
    assert!(dialog_open(cx, window), "About opened");
    press(cx, window, "c");
    let about = cx
        .update(|cx| gitpoulpi_desktop::info::current(cx))
        .expect("the About");
    assert!(
        about.read_with(cx, |v, _| v.picker().is_some()),
        "c opened the color list"
    );
    // Typed letters search it; Esc closes the list, a second Esc the About.
    press(cx, window, "e");
    press(cx, window, "escape");
    assert!(
        about.read_with(cx, |v, _| v.picker().is_none()),
        "Esc closed the color list"
    );
    press(cx, window, "escape");
    assert!(!dialog_open(cx, window), "the second Esc closed the About");
}
