//! The caret of the fields this crate draws itself (the search line of a combo list, the About picker, the
//! key capture), the same as the toolkit's `Input` draws: a thin vertical line that blinks while its field
//! has the keyboard, at the platform's rate ([`blink`]), and is gone when the field loses it.
//!
//! Trap: a blink is a repaint. The timer only runs while the field is focused (and the window active); the
//! first tick after the focus left ends it without a notify, so a still window with no focused field draws
//! nothing (`tests/diff/idle_frames_window.rs`). Never draw a caret as a `\u{2588}` block in the text.

use std::time::Duration;

use gpui_kit::component::input::CursorBlink;
use gpui_kit::{
    canvas, div, fill, px, App, Div, ElementId, FocusHandle, Hsla, InteractiveElement as _,
    ParentElement as _, SharedString, Styled as _, Task, Window,
};

use crate::zoom::zpx;

/// The line's width, the toolkit's `Input` caret (`CURSOR_WIDTH`).
pub const WIDTH: f32 = 1.0;

/// Half a blink cycle on this platform: Windows' caret blink time (`GetCaretBlinkTime`, a steady caret
/// when the user turned blinking off), else 500 ms (the toolkit's, Qt's and KDE's rate).
fn platform_interval() -> Option<Duration> {
    #[cfg(windows)]
    {
        // SAFETY: no arguments, reads a user setting.
        let ms = unsafe { windows::Win32::UI::WindowsAndMessaging::GetCaretBlinkTime() };
        if ms == 0 || ms == u32::MAX {
            return None;
        }
        Some(Duration::from_millis(u64::from(ms.clamp(100, 5_000))))
    }
    #[cfg(not(windows))]
    {
        Some(Duration::from_millis(500))
    }
}

/// The blink every caret of the window follows, the toolkit's `Input` included (`theme::kit` hands it to
/// the toolkit's theme).
pub fn blink() -> CursorBlink {
    match platform_interval() {
        Some(every) => CursorBlink::blinking(every),
        None => CursorBlink::steady(),
    }
}

/// One caret's blink: whether the line is lit, whether its timer runs, and what the field held when the
/// phase began (typing shows the line again, as in the toolkit's field).
struct Blink {
    lit: bool,
    running: bool,
    stamp: u64,
    _timer: Task<()>,
}

fn stamp_of(text: &str) -> u64 {
    use std::hash::{Hash as _, Hasher as _};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    h.finish()
}

/// The caret line of a field whose keyboard is `focus`, after (or before) its `text`: lit while focused,
/// blinking at [`blink`]'s rate, an empty slot of the same width otherwise. `id` keeps its blink between
/// frames (one per field). The blink is kept and painted while the frame is drawn, so a caller needs no
/// window to place one.
pub fn caret(id: impl Into<ElementId>, focus: &FocusHandle, text: &str, color: Hsla) -> Div {
    let id: ElementId = id.into();
    let selector = format!("caret-{id}");
    let focus = focus.clone();
    let stamp = stamp_of(text);
    div()
        .debug_selector(move || selector.clone())
        .flex_none()
        .w(px(WIDTH))
        .h(zpx(15.0))
        .child(
            canvas(
                move |_, window, cx| lit_now(id, &focus, stamp, window, cx),
                move |bounds, lit, window, _| {
                    if lit {
                        window.paint_quad(fill(bounds, color));
                    }
                },
            )
            .size_full(),
        )
}

/// Whether the caret `id` is lit in this frame; starts its blink when its field just took the keyboard
/// (or its text changed).
fn lit_now(
    id: ElementId,
    focus: &FocusHandle,
    stamp: u64,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    let blink = window.use_keyed_state(id, cx, |_, _| Blink {
        lit: true,
        running: false,
        stamp: 0,
        _timer: Task::ready(()),
    });
    let focused = focus.is_focused(window) && window.is_window_active();
    if !focused {
        return false;
    }
    let every = blink_interval(cx);
    let restart = {
        let b = blink.read(cx);
        !b.running || b.stamp != stamp
    };
    if restart {
        let focus = focus.clone();
        blink.update(cx, |b, cx| {
            b.lit = true;
            b.stamp = stamp;
            b.running = every.is_some();
            b._timer = match every {
                Some(every) => cx.spawn_in(window, async move |this, cx| loop {
                    cx.background_executor().timer(every).await;
                    let go = this.update_in(cx, |b, window, cx| {
                        if focus.is_focused(window) && window.is_window_active() {
                            b.lit = !b.lit;
                            cx.notify();
                            true
                        } else {
                            // Gone from the field: no repaint, the next focus starts lit.
                            b.running = false;
                            b.lit = true;
                            false
                        }
                    });
                    if !matches!(go, Ok(true)) {
                        break;
                    }
                }),
                None => Task::ready(()),
            };
        });
    }
    blink.read(cx).lit
}

/// The search line of a list that types its own filter (the combo lists, the About picker): the search
/// mark, then the typed `filter` and the caret after it, or, with nothing typed, the caret before the
/// muted `hint` (as a field shows its placeholder). The caller sizes and fills the line.
pub fn search_line(
    id: impl Into<ElementId>,
    focus: &FocusHandle,
    filter: &str,
    hint: &str,
    skin: &crate::theme::Skin,
) -> Div {
    let line = caret(id, focus, filter, skin.text);
    let row = div()
        .flex()
        .flex_row()
        .min_w_0()
        .items_center()
        .gap(zpx(4.0))
        .child(div().flex_none().text_color(skin.muted).child("\u{2315}"));
    if filter.is_empty() {
        row.child(line).child(
            div()
                .min_w_0()
                .truncate()
                .text_color(skin.muted)
                .child(SharedString::from(hint.to_string())),
        )
    } else {
        row.child(
            div()
                .min_w_0()
                .truncate()
                .text_color(skin.text)
                .child(SharedString::from(filter.to_string())),
        )
        .child(line)
    }
}

/// The half cycle in force (the toolkit theme's, which [`blink`] set), `None` for a steady caret.
fn blink_interval(cx: &App) -> Option<Duration> {
    gpui_kit::component::Theme::global(cx)
        .cursor_blink
        .interval()
}
