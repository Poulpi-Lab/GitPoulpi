//! Hover tooltips under the terminal UI's rule (`tooltip.rs`): a tooltip is never drawn while a menu, a
//! picker or a popup has the keyboard (it owns the pointer, nothing behind it shows a tooltip), and one
//! that was showing when a dialog opened goes away with it. The rule is read every frame the tooltip is
//! drawn, as the terminal UI evaluates it at paint time, so a menu opening over a tooltip already shown
//! hides it at once.
//!
//! The rows of a menu that carry a tooltip of their own (a grayed row's reason) keep the plain toolkit
//! tooltip: they are the popup.

use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyView, App, AppContext as _, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, Window,
};

/// Whether a menu, a picker or a popup has the keyboard: the key contexts of the focused element say so
/// (every menu's context is named `GpMenu...`, the pickers' `GpPicker...`, the toolkit's popup menus
/// `PopupMenu`).
pub fn popup_open(window: &Window) -> bool {
    window
        .context_stack()
        .iter()
        .filter_map(|c| c.primary())
        .any(|c| {
            let name = c.key.as_ref();
            name.starts_with("GpMenu") || name.starts_with("GpPicker") || name == "PopupMenu"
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
    let in_dialog = window.has_active_dialog(cx);
    cx.new(|_| Guarded { inner, in_dialog }).into()
}

/// A tooltip builder for a plain `text`, under the rule.
pub fn text(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |window, cx| {
        let inner = Tooltip::new(text.clone()).build(window, cx);
        guard(inner, window, cx)
    }
}
