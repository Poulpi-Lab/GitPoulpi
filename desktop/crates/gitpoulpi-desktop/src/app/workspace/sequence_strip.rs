//! The run strip: while a user's sequence runs (or failed and waits to be dismissed) a strip above the panes
//! says where it is, with Continue when the run waits for it and a cross that cancels it (and dismisses a
//! failed run). Both are the requests `Sequence: Continue` and `Sequence: Cancel` make from the palette and
//! their keys, so the strip adds no second path; the terminal UI shows the same strip text.

use gitpoulpi_i18n::msg::sequence_run as m;
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _,
};

use super::Workspace;
use crate::sequence_run;
use crate::theme::Skin;

impl Workspace {
    /// The strip above the panes while a sequence is on screen.
    pub(in crate::app) fn sequence_strip(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let strip = sequence_run::strip()?;
        let skin = cx.global::<Skin>().clone();
        Some(
            h_flex()
                .id("sequence-strip")
                .flex_none()
                .h(px(30.0))
                .px(px(10.0))
                .gap(px(8.0))
                .items_center()
                .border_b_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(if strip.failed {
                    skin.danger
                } else {
                    skin.accent
                })
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("\u{25B6} {}", strip.text)),
                )
                .when(strip.can_continue, |d| {
                    d.child(
                        div()
                            .id("sequence-continue")
                            .flex_none()
                            .px(px(10.0))
                            .h(px(22.0))
                            .flex()
                            .items_center()
                            .rounded(px(3.0))
                            .cursor_pointer()
                            .bg(skin.accent)
                            .text_color(skin.on_button)
                            .text_xs()
                            .child(m::BUTTON_CONTINUE.get())
                            .on_click(|_, _, _| sequence_run::request_continue()),
                    )
                })
                .child(
                    div()
                        .id("sequence-cancel")
                        .flex_none()
                        .px(px(8.0))
                        .h(px(22.0))
                        .flex()
                        .items_center()
                        .rounded(px(3.0))
                        .cursor_pointer()
                        .text_color(skin.text)
                        .hover({
                            let h = skin.hover;
                            move |d| d.bg(h)
                        })
                        .child("\u{2715}")
                        .on_click(|_, _, _| sequence_run::request_cancel()),
                )
                .into_any_element(),
        )
    }
}
