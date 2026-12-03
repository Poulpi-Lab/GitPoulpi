//! The `Ctrl+N` badges of a dialog as a test reads them: real keystrokes, the badges drawn (`nav-badge-<c>`)
//! and the badge that stands on a control.
#![allow(dead_code)]

use crate::gesture_common::settle;
use gpui_kit::{px, AnyWindowHandle, Bounds, Pixels, TestAppContext, VisualTestContext};

/// Every character a badge can carry, in the order they are handed out.
pub const BADGES: &str = "123456789abcdefghijklmnopqrstuvwxyz";

/// Real keystrokes, as the platform sends them.
pub fn keys_in(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &str) {
    let mut v = VisualTestContext::from_window(window, cx);
    v.simulate_keystrokes(keys);
    v.run_until_parked();
}

/// A window roomy enough for the frame to move a dialog around in.
pub fn roomy(cx: &mut TestAppContext, window: AnyWindowHandle) {
    let v = VisualTestContext::from_window(window, cx);
    v.simulate_resize(gpui_kit::size(px(1920.0), px(1200.0)));
    v.run_until_parked();
}

pub fn badge_bounds(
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
pub fn shown(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<char> {
    BADGES
        .chars()
        .filter(|c| badge_bounds(cx, window, *c).is_some())
        .collect()
}

/// The badge that stands on the control drawn as `sel` (on its top left corner), if any (none when `sel`
/// is not drawn).
pub fn badge_at(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> Option<char> {
    settle(cx, window);
    let leaked: &'static str = Box::leak(sel.to_string().into_boxed_str());
    let target = VisualTestContext::from_window(window, cx).debug_bounds(leaked)?;
    BADGES.chars().find(|c| {
        badge_bounds(cx, window, *c).is_some_and(|b| {
            (b.origin.x - target.origin.x).abs() <= px(1.0)
                && (b.origin.y - target.origin.y).abs() <= px(1.0)
        })
    })
}

/// The badge that stands on the control drawn as `sel`.
pub fn badge_on(cx: &mut TestAppContext, window: AnyWindowHandle, sel: &str) -> char {
    crate::gesture_common::bounds(cx, window, sel);
    badge_at(cx, window, sel).unwrap_or_else(|| panic!("no badge on `{sel}`"))
}

/// Types badge `c`.
pub fn press_char(cx: &mut TestAppContext, window: AnyWindowHandle, c: char) {
    let key: &'static str = Box::leak(c.to_string().into_boxed_str());
    keys_in(cx, window, key);
}

/// Whether a badge stands on the dialog's close cross (the top right corner of the surface on top).
pub fn cross_badged(cx: &mut TestAppContext, window: AnyWindowHandle) -> bool {
    let surface = crate::gesture_common::bounds(cx, window, "dialog-0");
    shown(cx, window).into_iter().any(|c| {
        badge_bounds(cx, window, c).is_some_and(|b| {
            b.origin.x > surface.right() - px(60.0) && b.origin.y < surface.top() + px(30.0)
        })
    })
}
