//! The few controls the panels of this area share: a button chip and a tab chip.

use crate::zoom::zpx;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, ElementId, InteractiveElement as _, ParentElement as _, SharedString, Stateful,
    Styled as _,
};

use crate::theme::Skin;

/// A bordered button with an optional key hint (`[u]`); dimmed and inert when `enabled` is off, red when
/// `danger`. The caller adds `.on_click`.
pub fn chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    key: &str,
    enabled: bool,
    danger: bool,
    skin: &Skin,
) -> Stateful<gpui_kit::Div> {
    let color = if !enabled {
        skin.muted
    } else if danger {
        skin.danger
    } else {
        skin.text
    };
    let key = key.to_string();
    h_flex()
        .id(id)
        .h(zpx(26.0))
        .px_2()
        .gap_1()
        .items_center()
        .rounded(zpx(3.0))
        .border_1()
        .border_color(skin.border)
        .text_sm()
        .text_color(color)
        .when(enabled, |d| d.cursor_pointer().hover(|d| d.bg(skin.hover)))
        .child(div().child(label.into()))
        .when(!key.is_empty(), |d| {
            let sel = format!("chip-key-{key}");
            d.child(
                div()
                    .debug_selector(move || sel.clone())
                    .text_xs()
                    .text_color(skin.muted)
                    .child(format!("[{key}]")),
            )
        })
}

/// The fill and the text of a [`button_tab`]: the terminal UI's `ButtonState::Primary` for the lit tab (the
/// accent), `ButtonState::Normal` for the others (a filled grey button).
pub fn button_tab_colors(active: bool, skin: &Skin) -> (gpui_kit::Hsla, gpui_kit::Hsla) {
    if active {
        (skin.accent, skin.on_accent)
    } else {
        (skin.button, skin.on_button)
    }
}

/// A tab drawn as a row of buttons, the terminal UI's Undo history panel tabs (`dialog_kit::button_row`):
/// every tab a filled button, the lit one on the accent and bold.
pub fn button_tab(
    id: &'static str,
    label: impl Into<SharedString>,
    active: bool,
    skin: &Skin,
) -> Stateful<gpui_kit::Div> {
    let (fill, text) = button_tab_colors(active, skin);
    // Says the tab is drawn as a filled button (the window tests read it; colours are not readable there).
    let filled = format!("{id}-filled");
    let hover = if active {
        skin.button_hover(true)
    } else {
        skin.button_hover
    };
    h_flex()
        .id(id)
        .h(zpx(24.0))
        .px_2()
        .items_center()
        .rounded(zpx(3.0))
        .text_sm()
        .cursor_pointer()
        .bg(fill)
        .text_color(text)
        .when(active, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
        .hover(move |d| d.bg(hover))
        .debug_selector(move || filled.clone())
        .child(label.into())
}

/// A tab of a panel: the active one is highlighted.
pub fn tab_chip(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    active: bool,
    skin: &Skin,
) -> Stateful<gpui_kit::Div> {
    h_flex()
        .id(id)
        .h(zpx(26.0))
        .px_3()
        .items_center()
        .rounded(zpx(3.0))
        .text_sm()
        .cursor_pointer()
        // The terminal UI's lit tab is bold (`panel_paint.rs`).
        .when(active, |d| {
            d.bg(skin.selection)
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(skin.text)
                .border_b_2()
                .border_color(skin.accent)
        })
        .when(!active, |d| {
            d.text_color(skin.muted).hover(|d| d.bg(skin.hover))
        })
        .child(label.into())
}
