//! `Ctrl+N` over a dialog against the terminal UI's `dialog_kit::frame` (`arm_prefix`, `top_badges`,
//! `inject_click`): every control of the dialog on top wears a badge (its close cross, its fields, buttons
//! and check boxes; a picker's filter and first row), the badge's key presses that control as a click does,
//! `m` arranges the dialog, Esc and any other key cancel; and the arrange mode of a picker that is not the
//! palette, from `Alt+G` and from `Ctrl+N m`. Real keys on the headless window.

use crate::gesture_common::{bounds, drawn, settle};
use crate::refs_ops_common::*;

use gitpoulpi_desktop::commands::{dialog_badges, keys, status};
use gitpoulpi_i18n::msg;
use gpui_kit::{px, AnyWindowHandle, Bounds, Pixels, TestAppContext, VisualTestContext};

/// Every character a badge can carry, in the order they are handed out.
const BADGES: &str = "123456789abcdefghijklmnopqrstuvwxyz";

/// Real keystrokes, as the platform sends them.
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

/// The badges drawn, in order.
fn shown(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<char> {
    BADGES
        .chars()
        .filter(|c| badge_bounds(cx, window, *c).is_some())
        .collect()
}

/// The badge that stands on the control drawn as `sel` (on its top left corner).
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

fn press_badge(cx: &mut TestAppContext, window: AnyWindowHandle, c: char) {
    let key: &'static str = Box::leak(c.to_string().into_boxed_str());
    keys_in(cx, window, key);
}

fn status_text(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        status::current(cx)
            .map(|s| s.to_string())
            .unwrap_or_default()
    })
}

fn armed(cx: &mut TestAppContext) -> bool {
    cx.update(|cx| dialog_badges::armed(cx))
}

/// The palette: `Ctrl+N` puts a badge on its close cross, its filter and its first row (the terminal's
/// `offer_list_popup`), the line under the window says what the keys do, the panes under it wear none; Esc
/// and a key no badge carries cancel and keep the palette; the cross's badge closes it.
#[gpui_kit::test]
fn ctrl_n_over_the_palette_badges_its_cross_filter_and_first_row(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    roomy(cx, window);
    keys_in(cx, window, "ctrl-p");
    assert!(dialog_open(cx, window), "the palette is open");
    keys_in(cx, window, "ctrl-n");
    assert!(armed(cx));
    assert_eq!(shown(cx, window), vec!['1', '2', '3']);
    assert_eq!(
        cx.update(|cx| keys::pending_hint(cx)),
        Some(dialog_badges::hint())
    );
    assert!(
        !cx.update(|cx| keys::nav_pending(cx)),
        "the panes under the dialog wear no badges"
    );
    // 1 the close cross (top right of the surface), 2 the filter, 3 the first row.
    let surface = bounds(cx, window, "dialog-0");
    let cross = badge_bounds(cx, window, '1').unwrap();
    assert!(
        cross.origin.x > surface.right() - px(60.0),
        "{cross:?} {surface:?}"
    );
    assert!(
        cross.origin.y < surface.top() + px(30.0),
        "{cross:?} {surface:?}"
    );
    assert_eq!(badge_on(cx, window, "pick-row-0"), '3');
    let filter = badge_bounds(cx, window, '2').unwrap();
    assert!(
        filter.origin.y > cross.origin.y
            && filter.origin.y < bounds(cx, window, "pick-row-0").top()
    );
    // Esc cancels: the badges go, the palette stays.
    keys_in(cx, window, "escape");
    assert!(!armed(cx));
    assert!(shown(cx, window).is_empty());
    assert!(
        dialog_open(cx, window),
        "Esc took the badges, not the palette"
    );
    assert_eq!(status_text(cx), msg::input::CANCELED.get());
    // A key no badge carries says so.
    keys_in(cx, window, "ctrl-n 9");
    assert_eq!(status_text(cx), msg::input::NAVIGATION_CANCELED.get());
    assert!(dialog_open(cx, window));
    // The cross's badge closes the palette, as a click on the cross does.
    keys_in(cx, window, "ctrl-n 1");
    assert!(!dialog_open(cx, window), "the cross was pressed");
}

/// The tag form: its badges press its controls. A field's badge puts the keyboard in that field, the
/// Cancel button's badge asks the discard question, and the question's own buttons wear badges too.
#[gpui_kit::test]
fn a_badge_presses_the_forms_fields_and_buttons_and_the_questions_answers(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    roomy(cx, window);
    run(cx, window, "git_prefix.new_tag");
    wait_until(cx, "the form", |cx| dialog_open(cx, window));
    cx.simulate_input(window, "v2");
    // Tab to the message, then the first field's badge brings the keyboard back to the name.
    keys_in(cx, window, "tab");
    cx.simulate_input(window, "y");
    keys_in(cx, window, "ctrl-n");
    // In reading order: the cross, the name, the message, Cancel, the confirming button.
    assert_eq!(shown(cx, window), vec!['1', '2', '3', '4', '5']);
    assert_eq!(badge_on(cx, window, "form-cancel"), '4');
    assert_eq!(badge_on(cx, window, "form-submit"), '5');
    keys_in(cx, window, "2");
    cx.simulate_input(window, "x");
    let texts = form(cx).read_with(cx, |f, cx| f.values(cx).texts);
    assert_eq!(
        texts[..2],
        ["v2x".to_string(), "y".to_string()],
        "the name field had the keyboard"
    );
    // Cancel's badge: the form asks before throwing the typed name away.
    keys_in(cx, window, "ctrl-n");
    let cancel = badge_on(cx, window, "form-cancel");
    press_badge(cx, window, cancel);
    assert_eq!(question_title(cx), "Discard changes?");
    // The question on top wears its own badges; "Discard" closes everything.
    keys_in(cx, window, "ctrl-n");
    let discard = badge_on(cx, window, "choice-1");
    press_badge(cx, window, discard);
    wait_until(cx, "the dialogs to close", |cx| !dialog_open(cx, window));
    assert!(repo.git(&["tag", "--list", "v2x"]).trim().is_empty());
}

fn surface(cx: &mut TestAppContext, window: AnyWindowHandle) -> Bounds<Pixels> {
    bounds(cx, window, "dialog-0")
}

fn arranging(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    drawn(cx, window, "dialog-arrange-banner")
}

/// A picker that is not the palette (the theme picker, `Ctrl+N t`): `Alt+G` and `Ctrl+N m` start the
/// arrange mode, the arrows move it, Enter leaves the mode and the picker keeps the new place.
#[gpui_kit::test]
fn alt_g_and_ctrl_n_m_arrange_the_theme_picker_and_enter_keeps_the_place(cx: &mut TestAppContext) {
    let repo = repo();
    let (window, _ws) = open(cx, &repo);
    roomy(cx, window);
    keys_in(cx, window, "ctrl-n t");
    assert!(dialog_open(cx, window), "the theme picker is open");
    assert!(drawn(cx, window, "dialog-bar-picker"), "the picker frame");
    let start = surface(cx, window);
    keys_in(cx, window, "alt-g");
    assert!(arranging(cx, window), "Alt+G started the mode");
    keys_in(cx, window, "right down");
    keys_in(cx, window, "enter");
    assert!(!arranging(cx, window));
    assert!(
        dialog_open(cx, window),
        "Enter left the mode, the picker stays"
    );
    let moved = surface(cx, window);
    assert!(
        (moved.left() - (start.left() + px(16.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    assert!(
        (moved.top() - (start.top() + px(18.0))).abs() <= px(1.0),
        "{start:?} {moved:?}"
    );
    keys_in(cx, window, "ctrl-n m");
    assert!(arranging(cx, window), "Ctrl+N m started the mode");
    keys_in(cx, window, "right right");
    keys_in(cx, window, "enter");
    assert!(!arranging(cx, window));
    let again = surface(cx, window);
    assert!(
        (again.left() - (moved.left() + px(32.0))).abs() <= px(1.0),
        "{moved:?} {again:?}"
    );
    assert!((again.top() - moved.top()).abs() <= px(1.0));
    // Kept: the picker opens there the next time.
    keys_in(cx, window, "escape");
    assert!(!dialog_open(cx, window));
    keys_in(cx, window, "ctrl-n t");
    let reopened = surface(cx, window);
    assert!(
        (reopened.left() - again.left()).abs() <= px(1.0),
        "{again:?} {reopened:?}"
    );
}
