//! Sideways scrolling by the wheel, the terminal UI's gestures (`mouse_scroll.rs`): a horizontal wheel or a
//! touchpad's sideways swipe, and Shift + the vertical wheel.
//!
//! What the toolkit delivers: on Windows a `WM_MOUSEHWHEEL` (a tilt wheel, a touchpad's sideways swipe) is a
//! `ScrollEvent` of `Lines { x: -notches * scroll_chars, y: 0 }`, and Shift + `WM_MOUSEWHEEL` is turned into
//! `Lines { x: notches * scroll_chars, y: 0 }` with `shift` set (X11 and Wayland swap the axes the same way,
//! macOS does it for a mouse). So the sideways part is `delta.x`; `delta.y` with Shift held is read too, for
//! a source that does not swap.
//!
//! **The catcher asks `should_handle_scroll`, never `is_hovered`.** `is_hovered` is `false` whenever the last
//! input was a key press, and only a pointer move sets it back: a wheel notch or a touchpad swipe moves no
//! pointer, so after any key (the arrows in the Log, a shortcut) a catcher guarded by `is_hovered` let every
//! sideways wheel through untouched. That is what the owner's Windows machine showed while headless tests,
//! which never pressed a key first, passed.
//!
//! The catch happens in the capture phase: a vertical list under it (the toolkit's `list` and
//! `uniform_list`) would otherwise take a sideways delta for a vertical scroll of its own.

use gpui_kit::{App, IntoElement, Pixels, ScrollEvent, Styled as _, Window};

/// The sideways part of a wheel event, in pixels: positive when the wheel or the swipe goes left (the view
/// moves towards the start), as the toolkit's deltas are. `0.0` for a plain vertical wheel.
pub fn sideways(ev: &ScrollEvent, line: Pixels) -> f32 {
    let delta = ev.delta.pixel_delta(line);
    if delta.x.as_f32() != 0.0 {
        delta.x.as_f32()
    } else if ev.modifiers.shift {
        delta.y.as_f32()
    } else {
        0.0
    }
}

/// A layer over its parent (place it absolute, first, so the parent's rows draw over it) catching the wheel
/// before anything under the pointer does. `on(dx, window, cx)` gets [`sideways`] of every wheel event over
/// it that has a sideways part, and returns whether it scrolled: then nothing else sees the event (the list
/// under it does not scroll its rows too). A popup that blocks the mouse over it keeps its wheel.
pub fn catcher(on: impl Fn(f32, &mut Window, &mut App) -> bool + 'static) -> impl IntoElement {
    let on = std::rc::Rc::new(on);
    gpui_kit::canvas(
        |bounds, window, _| window.insert_hitbox(bounds, gpui_kit::HitboxBehavior::Normal),
        move |_, hitbox, window, _| {
            let on = on.clone();
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if !phase.capture() || !hitbox.should_handle_scroll(window) {
                    return;
                }
                let dx = sideways(ev, window.line_height());
                if dx != 0.0 && on(dx, window, cx) {
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::{point, px, Modifiers, ScrollDelta, TouchPhase};

    fn ev(delta: ScrollDelta, shift: bool) -> ScrollEvent {
        ScrollEvent {
            position: point(px(0.0), px(0.0)),
            delta,
            modifiers: Modifiers {
                shift,
                ..Default::default()
            },
            touch_phase: TouchPhase::Moved,
            ..Default::default()
        }
    }

    /// The shapes Windows delivers (`gpui-pre-windows` `handle_mouse_horizontal_wheel_msg` and
    /// `handle_mouse_wheel_msg`, 3 characters a notch): a tilt / swipe right is `x: -3` lines, Shift + the
    /// wheel down is `x: -3` lines with Shift; a plain wheel is vertical only.
    #[test]
    fn the_sideways_part_is_x_shift_y_and_nothing_for_a_plain_wheel() {
        let line = px(20.0);
        assert_eq!(
            sideways(&ev(ScrollDelta::Lines(point(-3.0, 0.0)), false), line),
            -60.0
        );
        assert_eq!(
            sideways(&ev(ScrollDelta::Lines(point(-3.0, 0.0)), true), line),
            -60.0
        );
        assert_eq!(
            sideways(&ev(ScrollDelta::Lines(point(0.0, -3.0)), true), line),
            -60.0
        );
        assert_eq!(
            sideways(&ev(ScrollDelta::Lines(point(0.0, -3.0)), false), line),
            0.0
        );
        assert_eq!(
            sideways(
                &ev(ScrollDelta::Pixels(point(px(12.0), px(0.0))), false),
                line
            ),
            12.0
        );
    }
}
