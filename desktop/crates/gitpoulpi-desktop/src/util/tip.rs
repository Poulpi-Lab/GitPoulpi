//! Hover tooltips under the terminal UI's rule (`tooltip.rs`): a tooltip is never drawn while a menu, a
//! picker or a popup has the keyboard (it owns the pointer, nothing behind it shows a tooltip), and one
//! that was showing when a dialog opened goes away with it. The rule is read every frame the tooltip is
//! drawn, as the terminal UI evaluates it at paint time, so a menu opening over a tooltip already shown
//! hides it at once. A dialog opened by a click leaves the pointer resting on the control behind it: that
//! control's tooltip, asked for while the pointer has not moved since the press, is not the dialog's own.
//!
//! The rows of a menu that carry a tooltip of their own (a grayed row's reason) keep the plain toolkit
//! tooltip: they are the popup.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyView, App, AppContext as _, Context, Global, InteractiveElement as _, IntoElement,
    MouseDownEvent, ParentElement as _, Pixels, Point, Render, SharedString, Styled as _, Window,
};

/// A tooltip of `text`. The toolkit draws tooltips outside the window's root, so it carries the fallback
/// fonts itself: every tooltip of the window is made here or in [`element`].
pub fn tooltip(text: impl Into<gpui_kit::component::text::Text>) -> Tooltip {
    crate::cjk_font::with_fallbacks(Tooltip::new(text))
}

/// [`tooltip`] of an element.
pub fn element<E: IntoElement>(builder: impl Fn(&mut Window, &mut App) -> E + 'static) -> Tooltip {
    crate::cjk_font::with_fallbacks(Tooltip::element(builder))
}

/// Where the window's last button press was.
struct LastPress(Point<Pixels>);
impl Global for LastPress {}

/// An empty element recording every button press of the window (one per window, in its title bar).
pub fn press_tracker() -> impl IntoElement {
    gpui_kit::canvas(
        |_, _, _| {},
        |_, _, window, _| {
            window.on_mouse_event(|e: &MouseDownEvent, phase, _, cx| {
                if phase.capture() {
                    cx.set_global(LastPress(e.position));
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// The pointer has not moved since the last press.
fn resting_since_press(window: &Window, cx: &App) -> bool {
    cx.try_global::<LastPress>()
        .is_some_and(|p| p.0 == window.mouse_position())
}

/// Whether a menu, a picker or a popup has the keyboard: the key contexts of the focused element say so
/// (every menu's context is named `GpMenu...`, the pickers' `GpPicker...`, a question that keeps the
/// global keys (`Ctrl+N` badges) `GpPopup...`, the toolkit's popup menus `PopupMenu`).
pub fn popup_open(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .filter_map(|c| c.primary())
        .any(|c| {
            let name = c.key.as_ref();
            name.starts_with("GpMenu")
                || name.starts_with("GpPicker")
                || name.starts_with("GpPopup")
                || name == "PopupMenu"
        })
}

/// A tooltip view that hides itself while the rule says so.
struct Guarded {
    inner: AnyView,
    /// A dialog was already open when the tooltip was asked for: it is one of the dialog's own.
    in_dialog: bool,
}

impl Render for Guarded {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let hidden = popup_open(window) || (!self.in_dialog && window.has_active_dialog(cx));
        div().when(!hidden, |d| {
            d.debug_selector(|| "gp-tooltip".to_string())
                .child(self.inner.clone())
        })
    }
}

/// `inner` (a built tooltip) under the rule.
pub fn guard(inner: AnyView, window: &mut Window, cx: &mut App) -> AnyView {
    // Asked for with a dialog open: the dialog's own, unless the pointer still rests where the press that
    // opened the dialog left it (then it is the control behind).
    let in_dialog = window.has_active_dialog(cx) && !resting_since_press(window, cx);
    cx.new(|_| Guarded { inner, in_dialog }).into()
}

/// A tooltip builder for a plain `text`, under the rule.
pub fn text(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |window, cx| {
        let inner = tooltip(text.clone()).build(window, cx);
        guard(inner, window, cx)
    }
}
