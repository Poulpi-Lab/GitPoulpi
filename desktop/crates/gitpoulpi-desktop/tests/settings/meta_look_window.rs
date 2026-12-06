//! The metadata picker drawn as the terminal UI's `meta_picker`: the title alone with what is edited on a
//! muted line under it, `[ ]` / `[x]` marks and a person's initials badge on each row, the cursor shown only
//! while the list has the keyboard, the "N selected" line, and filled Cancel / Apply cells with Apply on
//! the accent. Real keys on the real window, against a fake host.

use crate::gesture_common;
use crate::hosting_common;

use gitpoulpi_desktop::meta::view::{self, Status};
use gpui_kit::{AnyWindowHandle, AppContext as _, Hsla, TestAppContext};
use hosting_common::*;

fn fills_in(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Vec<Hsla> {
    // Past the dialog's fade-in, so its own fills are painted.
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(600));
    let b = gesture_common::bounds(cx, window, sel);
    gesture_common::fills(cx, window)
        .into_iter()
        .filter(|p| {
            gesture_common::within(&p.bounds, &b) && p.bounds.size.width >= b.size.width * 0.9
        })
        .map(|p| p.color)
        .collect()
}

fn framed(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> bool {
    let b = gesture_common::bounds(cx, window, sel);
    gesture_common::border_lines(cx, window)
        .into_iter()
        .any(|p| gesture_common::within(&p.bounds, &b))
}

fn press(cx: &mut TestAppContext, window: AnyWindowHandle, k: &'static str, typed: Option<&str>) {
    let mut ks = gpui_kit::Keystroke::parse(k).unwrap();
    if let Some(t) = typed {
        ks.key_char = Some(t.to_string());
    }
    cx.update_window(window, |_, w, cx| w.dispatch_keystroke(ks, cx))
        .unwrap();
    cx.run_until_parked();
}

/// Falsified: with the old look back (title and caption on one line, bordered buttons, the cursor shown
/// from the filter, no count line), the caption, fill, frame, cursor and note checks fail.
#[gpui_kit::test]
fn the_picker_is_drawn_as_the_terminal_uis(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_edit_assignees");
    choose(cx, window, "!1");
    let p = cx.update(|cx| view::current(cx)).expect("a picker is open");
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() == &Status::Ready)
    });
    let skin = cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().clone());
    gesture_common::settle(cx, window);
    // What is edited sits on its own line under the title.
    assert!(gesture_common::drawn(cx, window, "meta-caption"));
    // Ticked rows are counted under the list.
    let checked = p.read_with(cx, |p, _| p.checked().len());
    assert_eq!(
        p.read_with(cx, |p, _| p.note()),
        gitpoulpi_i18n::msg::meta_picker::selected(checked as u64)
    );
    // The filter has the keyboard: no row carries the cursor fill.
    assert!(
        !fills_in(cx, window, "meta-row-0").contains(&skin.selection),
        "no cursor while the filter has the keyboard"
    );
    // Cancel is the grey cell, Apply the accent one, neither framed.
    assert!(fills_in(cx, window, "meta-cancel").contains(&skin.button));
    assert!(fills_in(cx, window, "meta-apply").contains(&skin.accent));
    assert!(!framed(cx, window, "meta-cancel"), "no frame on Cancel");
    assert!(!framed(cx, window, "meta-apply"), "no frame on Apply");
    // Down puts the keyboard on the list: the cursor shows on the first row.
    press(cx, window, "down", None);
    assert!(
        fills_in(cx, window, "meta-row-0").contains(&skin.selection),
        "the cursor shows once the list has the keyboard"
    );
    // Space ticks a row and the count follows.
    let before = p.read_with(cx, |p, _| p.checked().len());
    press(cx, window, "space", Some(" "));
    let after = p.read_with(cx, |p, _| p.checked().len());
    assert_ne!(before, after);
    assert_eq!(
        p.read_with(cx, |p, _| p.note()),
        gitpoulpi_i18n::msg::meta_picker::selected(after as u64)
    );
    // Tab, Tab: Cancel has the keyboard and is the lighter grey.
    press(cx, window, "tab", None);
    press(cx, window, "tab", None);
    assert_eq!(p.read_with(cx, |p, _| p.focus()), view::Focus::Cancel);
    assert!(fills_in(cx, window, "meta-cancel").contains(&skin.button_hover));
}

/// The milestone is one choice in a box about half the lists' height, as the terminal UI's 11-row combo
/// dialog against the 22-row lists.
///
/// Falsified: with the milestone's box at the lists' 300 px, the height check fails.
#[gpui_kit::test]
fn the_milestone_box_is_the_compact_one(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    run(cx, window, "palette.hosting_set_milestone");
    choose(cx, window, "#11");
    let p = cx.update(|cx| view::current(cx)).expect("a picker is open");
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() == &Status::Ready)
    });
    gesture_common::settle(cx, window);
    let body = gesture_common::bounds(cx, window, "meta-body");
    assert!(
        body.size.height < gpui_kit::px(200.0),
        "the milestone's box is the compact one: {body:?}"
    );
    // Still every choice, "No milestone" first.
    assert_eq!(p.read_with(cx, |p, _| p.labels().len()), 3);
}
