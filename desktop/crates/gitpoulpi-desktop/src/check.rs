//! The checkbox of every desktop dialog and of Settings: the terminal UI's `[x]` / `[ ]` as a box whose edge
//! always shows. The toolkit's checkbox draws an unticked box in the input colour, which a dark theme hides
//! (a switch that is off then looks like a line without a control). Same builder as the toolkit's
//! (`new`, `label`, `checked`, `on_click` with the new state), so a call site only changes its import.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, ElementId, Hsla, InteractiveElement as _, IntoElement, ParentElement as _,
    RenderOnce, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::theme::Skin;
use crate::zoom::zpx;

/// The edge and the fill of a box: the accent when ticked; unticked, the input fill inside an edge in the
/// muted text colour, which every theme keeps readable on its background.
pub fn colors(on: bool, skin: &Skin) -> (Hsla, Hsla) {
    if on {
        (skin.accent, skin.accent)
    } else {
        (skin.muted, skin.input_bg)
    }
}

/// The box alone (16 px), ticked or not: for a row that handles the click itself.
pub fn mark(on: bool, skin: &Skin) -> gpui_kit::Div {
    let (edge, fill) = colors(on, skin);
    div()
        .flex_none()
        .size(zpx(16.0))
        .rounded(zpx(3.0))
        .border_1()
        .border_color(edge)
        .bg(fill)
        .flex()
        .items_center()
        .justify_center()
        .text_xs()
        .text_color(skin.on_accent)
        .when(on, |d| d.child("\u{2713}"))
}

type ClickFn = Box<dyn Fn(&bool, &mut Window, &mut App) + 'static>;
type SharedClick = std::rc::Rc<dyn Fn(&bool, &mut Window, &mut App)>;

/// A checkbox with an optional label; a click anywhere on it flips it (`on_click` gets the new state).
#[derive(IntoElement)]
pub struct Checkbox {
    id: ElementId,
    label: Option<SharedString>,
    checked: bool,
    disabled: bool,
    on_click: Option<ClickFn>,
}

impl Checkbox {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            label: None,
            checked: false,
            disabled: false,
            on_click: None,
        }
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn checked(mut self, checked: bool) -> Self {
        self.checked = checked;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn on_click(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl RenderOnce for Checkbox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let next = !self.checked;
        // Like the toolkit's box, it takes the keyboard when clicked (a text area left that way writes what
        // it holds) and Space flips it while it has the keyboard.
        let focus = window
            .use_keyed_state(self.id.clone(), cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        // `check-<id>`: where the box itself is drawn (tests aim at it).
        let selector = format!("check-{}", self.id);
        let on_click: Option<SharedClick> = self
            .on_click
            .filter(|_| !self.disabled)
            .map(|f| std::rc::Rc::from(f));
        let on_key = on_click.clone();
        let key_focus = focus.clone();
        div()
            .id(self.id)
            .track_focus(&focus)
            .flex()
            .flex_row()
            .items_center()
            .gap(zpx(8.0))
            .text_color(skin.text)
            .when(!self.disabled, |d| d.cursor_pointer())
            .when(self.disabled, |d| d.opacity(0.5))
            .child(mark(self.checked, &skin).debug_selector(move || selector.clone()))
            .when_some(self.label, |d, label| d.child(label))
            .when(on_click.is_some(), |d| {
                // As the toolkit's box: the press does not take the keyboard from a field (which would
                // leave without writing what it holds); the click hands it over after the flip.
                d.on_mouse_down(gpui_kit::MouseButton::Left, |_, window, _| {
                    window.prevent_default()
                })
            })
            .when_some(on_click, |d, f| {
                d.on_click(move |_, window, cx| {
                    cx.stop_propagation();
                    // The flip first, then the keyboard: a field that still had it writes what it holds
                    // before the flip is applied (Settings does so for its text areas).
                    f(&next, window, cx);
                    focus.focus(window, cx);
                })
            })
            .when_some(on_key, |d, f| {
                d.on_key_down(move |ev: &gpui_kit::KeyDownEvent, window, cx| {
                    if ev.keystroke.key == "space" && key_focus.is_focused(window) {
                        cx.stop_propagation();
                        f(&next, window, cx)
                    }
                })
            })
    }
}
