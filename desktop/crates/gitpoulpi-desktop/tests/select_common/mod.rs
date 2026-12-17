//! Text selection with a real mouse, shared by the window tests of the selectable read-only views (the
//! terminal UI's `screen_text` surfaces): where a run of text was painted is read back from
//! `util::select_text::painted`, the drag goes through the window like a mouse's, and `Ctrl+C` is a real
//! keystroke.
#![allow(dead_code)]

use gitpoulpi_desktop::util::select_text;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, FocusHandle, Keystroke, Modifiers, MouseButton, Pixels,
    Point, TestAppContext, VisualTestContext,
};

/// Redraws a few frames, so what a drag changed is painted (and read back).
pub fn frames(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// The point over byte `index` of the run `id` (the run must be painted).
pub fn point_in(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &str,
    index: usize,
) -> Point<Pixels> {
    frames(cx, window);
    select_text::painted(id)
        .unwrap_or_else(|| panic!("the run `{id}` was not painted"))
        .point_at(index)
        .unwrap_or_else(|| panic!("no byte {index} in `{id}`"))
}

/// Press at `from`, move to `to` in steps with the button held, release.
pub fn drag(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    from: Point<Pixels>,
    to: Point<Pixels>,
) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(from, None, m);
    v.simulate_mouse_down(from, MouseButton::Left, m);
    for i in 1..=6 {
        let t = i as f32 / 6.0;
        let p = Point::new(from.x + (to.x - from.x) * t, from.y + (to.y - from.y) * t);
        v.simulate_mouse_move(p, MouseButton::Left, m);
    }
    v.simulate_mouse_up(to, MouseButton::Left, m);
    v.run_until_parked();
    frames(cx, window);
}

/// Drags over bytes `range` of the run `id`: from the middle of its first glyph to the middle of its last.
pub fn drag_over(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    id: &str,
    range: std::ops::Range<usize>,
) {
    let from = point_in(cx, window, id, range.start);
    // Just inside the last glyph's right edge: the end of the selection lands after it.
    let next = point_in(cx, window, id, range.end);
    let to = Point::new(next.x - gpui_kit::px(2.0), next.y);
    drag(cx, window, from, to);
}

/// A plain click (press and release in place).
pub fn click(cx: &mut TestAppContext, window: AnyWindowHandle, at: Point<Pixels>) {
    let mut v = VisualTestContext::from_window(window, cx);
    let m = Modifiers::default();
    v.simulate_mouse_move(at, None, m);
    v.simulate_mouse_down(at, MouseButton::Left, m);
    v.simulate_mouse_up(at, MouseButton::Left, m);
    v.run_until_parked();
    frames(cx, window);
}

pub fn key(cx: &mut TestAppContext, window: AnyWindowHandle, key: &'static str) {
    let ks = Keystroke::parse(key).unwrap();
    cx.update_window(window, move |_, w, cx| {
        w.dispatch_keystroke(ks, cx);
    })
    .unwrap();
    cx.run_until_parked();
    frames(cx, window);
}

/// The copy key of the platform.
pub fn copy_key() -> &'static str {
    if cfg!(target_os = "macos") {
        "cmd-c"
    } else {
        "ctrl-c"
    }
}

/// What the window's text selection holds.
pub fn selected(cx: &mut TestAppContext, window: AnyWindowHandle) -> String {
    cx.update_window(window, |_, w, cx| {
        gpui_kit::base::TextSelection::selected_text(w, cx)
    })
    .unwrap()
}

pub fn clipboard(cx: &mut TestAppContext) -> Option<String> {
    cx.read_from_clipboard().and_then(|c| c.text())
}

/// Puts a marker on the clipboard, so a copy that did not happen shows.
pub fn mark_clipboard(cx: &mut TestAppContext) {
    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
        "<nothing copied>".into(),
    ));
}

pub fn status(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        gitpoulpi_desktop::commands::status::notice(cx)
            .map(|n| n.text)
            .unwrap_or_default()
    })
}

/// The focused element of the window.
pub fn focused(cx: &mut TestAppContext, window: AnyWindowHandle) -> Option<FocusHandle> {
    cx.update_window(window, |_, w, cx| w.focused(cx)).unwrap()
}

/// The runs painted with a selection, by id, with what they covered.
pub fn lit(cx: &mut TestAppContext, window: AnyWindowHandle) -> Vec<(String, String)> {
    select_text::forget_painted();
    frames(cx, window);
    select_text::painted_selections()
}

/// The id of the painted run (id starting with `prefix`) whose text contains `needle`.
pub fn run_with(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    prefix: &str,
    needle: &str,
) -> String {
    select_text::forget_painted();
    frames(cx, window);
    select_text::find_painted(prefix, needle)
        .unwrap_or_else(|| panic!("no painted `{prefix}*` run shows {needle:?}"))
}

/// The whole text of the painted run `id`.
pub fn run_text(id: &str) -> String {
    select_text::painted(id)
        .unwrap_or_else(|| panic!("the run `{id}` was not painted"))
        .text
}

/// The theme's text selection colour (`ui.text_selection_bg`).
pub fn selection_colour(cx: &mut TestAppContext) -> gpui_kit::Hsla {
    cx.update(|cx| cx.global::<gitpoulpi_desktop::theme::Skin>().text_selection)
}
