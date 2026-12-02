//! The card of a conflicted file in the Diff view: git has no diff worth showing for it ("not possible"), so
//! the terminal UI (`draw/central.rs`) shows a card instead, centred in the pane: the title, the hint and a
//! primary `Merge editor` button. The Enter key (the one that stages lines) does the same as the button.

use gitpoulpi_i18n::msg::merge as tr;
use gpui_kit::component::v_flex;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::{DiffPane, DiffPaneEvent};
use crate::theme::Skin;
use crate::zoom::zpx;

impl DiffPane {
    /// Whether the file is conflicted (the window says so while it paints).
    pub fn conflicted(&self) -> bool {
        self.conflicted
    }

    /// The window tells whether the open file is conflicted.
    pub fn set_conflicted(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.conflicted != on {
            self.conflicted = on;
            cx.notify();
        }
    }

    /// Whether the card stands in for the diff: a conflicted file of the working tree (a commit's diff of a
    /// path that is conflicted now stays a diff, with the merge editor on its bar).
    pub fn card_shown(&self) -> bool {
        self.conflicted && self.source.is_working()
    }

    /// The card: title, hint, button.
    pub(super) fn conflict_card(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let (accent, on_accent) = (skin.accent, skin.on_accent);
        v_flex()
            .debug_selector(|| "conflict-card".to_string())
            .size_full()
            .items_center()
            .justify_center()
            .gap(zpx(6.0))
            .child(
                div()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(tr::CONFLICT_CARD_TITLE.get()),
            )
            .child(div().child(tr::CONFLICT_CARD_HINT.get()))
            .child(
                div()
                    .id("conflict-card-button")
                    .debug_selector(|| "conflict-card-button".to_string())
                    .mt(zpx(8.0))
                    .px(zpx(12.0))
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    .text_xs()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .bg(accent)
                    .text_color(on_accent)
                    .cursor_pointer()
                    .hover(|d| d.opacity(0.85))
                    .child(tr::BUTTON_MERGE_EDITOR.get())
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(DiffPaneEvent::MergeEditor))),
            )
            .into_any_element()
    }
}
