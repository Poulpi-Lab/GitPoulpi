//! The request chooser and the metadata picker against the terminal UI's dialog frame: `Alt+G` and `Ctrl+N m`
//! arrange each of them (the arrows move it, Enter keeps the place), and `Ctrl+N` badges the metadata
//! picker's controls (the cross, the filter, every row shown, Cancel, Apply), each badge pressing its control
//! as a click does. Real keys on the headless window, against a fake host.

use crate::gesture_common::{bounds, drawn, settle};
use crate::hosting_common::*;

use gitpoulpi_desktop::meta::view::{self, Status};
use gpui_kit::{px, AnyWindowHandle, Bounds, Pixels, TestAppContext, VisualTestContext};

const BADGES: &str = "123456789abcdefghijklmnopqrstuvwxyz";

fn keys_in(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes(keys);
    v.run_until_parked();
}

fn roomy(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
    v.run_until_parked();
}

fn surface(cx: &mut TestAppContext, window: AnyWindowHandle) -> Bounds<Pixels> {
    bounds(cx, window, "dialog-0")
}

fn arranging(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    drawn(cx, window, "dialog-arrange-banner")
}

fn badge_bounds(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    c: char,
) -> Option<Bounds<Pixels>> {
    settle(cx, window);
    let mut v = VisualTestContext::from_window(window, cx);
    let sel: &'static str = Box::leak(format!("nav-badge-{c}").into_boxed_str());
    v.debug_bounds(sel)
}

fn badge_on(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> char {
    let target = bounds(cx, window, sel);
    BADGES
        .chars()
        .find(|c| {
            badge_bounds(cx, window, *c).is_some_and(|b| {
                (b.origin.x - target.origin.x).abs() <= px(1.0)
                    && (b.origin.y - target.origin.y).abs() <= px(1.0)
            })
        })
        .unwrap_or_else(|| panic!("no badge on `{sel}`"))
}

fn press_char(cx: &mut TestAppContext, window: AnyWindowHandle, c: char) {
    let key: &'static str = Box::leak(c.to_string().into_boxed_str());
    keys_in(cx, window, key);
}

/// The arrange mode from both keys on the dialog on top: Alt+G, two steps right, Enter; then Ctrl+N m, one
/// step down, Enter. The dialog stays open and keeps where it was put.
fn arrange_with_both_keys(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let start = surface(cx, window);
    keys_in(cx, window, "alt-g");
    assert!(arranging(cx, window), "Alt+G started the mode");
    keys_in(cx, window, "right right");
    keys_in(cx, window, "enter");
    assert!(!arranging(cx, window));
    assert!(
        dialog_open(cx, window),
        "Enter left the mode, the dialog stays"
    );
    let moved = surface(cx, window);
    assert!(
        (moved.left() - (start.left() + px(32.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    keys_in(cx, window, "ctrl-n m");
    assert!(arranging(cx, window), "Ctrl+N m started the mode");
    keys_in(cx, window, "down");
    keys_in(cx, window, "enter");
    assert!(!arranging(cx, window));
    assert!(dialog_open(cx, window));
    let kept = surface(cx, window);
    assert!(
        (kept.left() - moved.left()).abs() <= px(1.0),
        "{moved:?} {kept:?}"
    );
    assert!(
        (kept.top() - (moved.top() + px(18.0))).abs() <= px(1.0),
        "{moved:?} {kept:?}"
    );
    // Later frames keep it there.
    settle(cx, window);
    assert_eq!(surface(cx, window), kept);
}

#[gpui_kit::test]
fn the_request_chooser_and_the_metadata_picker_arrange_from_alt_g_and_ctrl_n_m(
    cx: &mut TestAppContext,
) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    roomy(cx, window);
    run(cx, window, "palette.hosting_edit_assignees");
    assert!(
        drawn(cx, window, "dialog-bar-picker"),
        "the chooser's frame"
    );
    arrange_with_both_keys(cx, window);
    choose(cx, window, "!1");
    let p = cx
        .update(|cx| view::current(cx))
        .expect("the metadata picker");
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() != &Status::Loading)
    });
    assert!(
        drawn(cx, window, "dialog-bar-meta_picker"),
        "the picker's frame"
    );
    arrange_with_both_keys(cx, window);
}

/// `Ctrl+N` over the metadata picker: a badge on the cross, the filter, each row and both buttons, in that
/// order; a row's badge ticks it, Apply's sends the choice.
#[gpui_kit::test]
fn ctrl_n_badges_the_metadata_pickers_rows_and_buttons_and_presses_them(cx: &mut TestAppContext) {
    gitpoulpi_desktop::process_lock::exclusive();
    let repo = repo();
    let host = Host::new();
    let (window, _ws) = open(cx, &repo, &host, true);
    roomy(cx, window);
    run(cx, window, "palette.hosting_edit_assignees");
    choose(cx, window, "!1");
    let p = cx
        .update(|cx| view::current(cx))
        .expect("the metadata picker");
    wait_until(cx, "the candidates", |cx| {
        p.read_with(cx, |p, _| p.status() != &Status::Loading)
    });
    assert_eq!(p.read_with(cx, |p, _| p.checked().to_vec()), vec!["kai"]);
    keys_in(cx, window, "ctrl-n");
    let shown: Vec<char> = BADGES
        .chars()
        .filter(|c| badge_bounds(cx, window, *c).is_some())
        .collect();
    assert_eq!(shown, vec!['1', '2', '3', '4', '5', '6', '7']);
    assert_eq!(badge_on(cx, window, "meta-row-0"), '3');
    assert_eq!(badge_on(cx, window, "meta-row-2"), '5');
    assert_eq!(badge_on(cx, window, "meta-cancel"), '6');
    assert_eq!(badge_on(cx, window, "meta-apply"), '7');
    // lee's badge ticks lee.
    let lee = badge_on(cx, window, "meta-row-1");
    press_char(cx, window, lee);
    assert_eq!(
        p.read_with(cx, |p, _| p.checked().to_vec()),
        vec!["kai", "lee"]
    );
    assert!(dialog_open(cx, window));
    // Apply's badge sends it.
    keys_in(cx, window, "ctrl-n");
    let apply = badge_on(cx, window, "meta-apply");
    press_char(cx, window, apply);
    wait_until(cx, "the edit", |_| host.saw("update_pr") == 1);
    assert!(host
        .calls()
        .iter()
        .any(|c| c.starts_with("update_pr g/p 1 assignees=Some([\"kai\", \"lee\"])")));
}
