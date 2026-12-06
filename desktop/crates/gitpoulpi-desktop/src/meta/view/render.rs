//! Drawing the metadata picker: the title, the filter, the rows and the Apply / Cancel buttons.

use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::FrameFill as _;
use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, input::Input, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, rgb, uniform_list, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::{Closed, Focus, MetaView, Status, CONTEXT};
use crate::theme::Skin;

impl Render for MetaView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let single = self.field.is_single();
        let rows: Vec<(String, String, Option<u32>, bool)> = self
            .shown
            .iter()
            .map(|i| {
                let it = &self.items[*i];
                (
                    it.label.clone(),
                    it.detail.clone(),
                    it.color,
                    self.checked.contains(&it.value)
                        || (single && it.value.is_empty() && self.checked.is_empty()),
                )
            })
            .collect();
        let cursor = self.cursor;
        let list_focus = self.focus == Focus::List;
        let list = uniform_list("meta-rows", rows.len(), {
            let skin = skin.clone();
            let me = me.clone();
            move |range, _window, _cx| {
                range
                    .map(|ix| {
                        let (label, detail, color, on) = rows[ix].clone();
                        let me = me.clone();
                        let glyph = match (single, on) {
                            (true, true) => "\u{25C9}",
                            (true, false) => "\u{25CB}",
                            (false, true) => "\u{2611}",
                            (false, false) => "\u{2610}",
                        };
                        h_flex()
                            .id(("meta-row", ix))
                            .debug_selector(move || format!("meta-row-{ix}"))
                            .h(zpx(26.0))
                            .px_3()
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .text_color(skin.text)
                            .when(ix == cursor, |d| d.bg(skin.selection))
                            .when(ix == cursor && list_focus, |d| {
                                d.border_l_2().border_color(skin.accent)
                            })
                            .hover(|d| d.bg(skin.hover))
                            .cursor_pointer()
                            .child(div().flex_none().child(glyph))
                            .when_some(color, |d, c| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .size(zpx(10.0))
                                        .rounded(zpx(2.0))
                                        .bg(rgb(c)),
                                )
                            })
                            .child(div().flex_none().child(SharedString::from(label)))
                            .child(
                                div()
                                    .flex_1()
                                    .truncate()
                                    .text_xs()
                                    .text_color(skin.muted)
                                    .child(SharedString::from(detail)),
                            )
                            .on_click(move |_, _, cx| {
                                let _ = me.update(cx, |this, cx| this.toggle(ix, cx));
                            })
                            .nav_spot()
                    })
                    .collect()
            }
        })
        .flex_1()
        .min_h_0()
        .track_scroll(&self.scroll);
        let body = match &self.status {
            Status::Loading => centered(msg::meta_picker::LOADING.get().to_string(), &skin),
            Status::Failed(why) => centered(why.clone(), &skin),
            Status::Ready if self.shown.is_empty() => {
                centered(msg::meta_picker::EMPTY.get().to_string(), &skin)
            }
            Status::Ready => list.into_any_element(),
        };
        let focus = self.focus;
        let button = |id: &'static str, label: String, primary: bool| {
            let focused = matches!(
                (id, focus),
                ("meta-apply", Focus::Apply) | ("meta-cancel", Focus::Cancel)
            );
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if focused { skin.accent } else { skin.border })
                .when(focused, |d| d.bg(skin.selection))
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover({
                    let h = skin.button_hover(primary);
                    move |d| d.bg(h)
                })
                .when(primary, |d| crate::theme::primary_button(d, &skin))
                .when(primary && focused, |d| d.bg(skin.primary_hover()))
                .child(label)
                .nav_spot()
        };
        let (me_ok, me_cancel) = (me.clone(), me);
        // The keys the focus answers to, said while the footer has no message: Space only toggles in the list.
        let mut hints: Vec<(String, String)> = Vec::new();
        if !single && self.focus == Focus::List {
            hints.push((
                msg::meta_picker::KEY_SPACE.get().to_string(),
                msg::meta_picker::HINT_TOGGLE.get().to_string(),
            ));
        }
        hints.push((
            msg::meta_picker::KEY_ENTER.get().to_string(),
            msg::meta_picker::HINT_APPLY.get().to_string(),
        ));
        let hint_line = hints
            .iter()
            .map(|(k, what)| format!("{k} {what}"))
            .collect::<Vec<_>>()
            .join("   ");
        v_flex()
            .key_context(CONTEXT)
            .track_focus(&self.keys)
            .w_full()
            .fills_frame()
            .child(
                div()
                    .px_3()
                    .pt_2()
                    .pr(zpx(40.0))
                    .text_sm()
                    .text_color(skin.muted)
                    .child(SharedString::from(format!(
                        "{}: {}",
                        self.field.title(),
                        self.target.caption
                    ))),
            )
            .child(
                div().p_2().border_b_1().border_color(skin.border).child(
                    div()
                        .child(Input::new(&self.filter).cleanable(true))
                        .nav_spot(),
                ),
            )
            .child(
                div()
                    .debug_selector(|| "meta-body".to_string())
                    .frame_body(zpx(300.0))
                    .flex()
                    .child(body),
            )
            .child(
                h_flex()
                    .px_3()
                    .py_2()
                    .gap_2()
                    .items_center()
                    .border_t_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .id("meta-message")
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(skin.danger)
                            .child(SharedString::from(self.message.clone().unwrap_or_default())),
                    )
                    .child(
                        div()
                            .id("meta-hints")
                            .debug_selector(|| "meta-hints".to_string())
                            .flex_none()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(hint_line)),
                    )
                    .child(
                        button("meta-cancel", msg::dialog::CANCEL.get().to_string(), false)
                            .on_click(move |_, window, cx| {
                                let _ = me_cancel.update(cx, |_, cx| {
                                    cx.emit(Closed(String::new()));
                                });
                                window.close_dialog(cx);
                            }),
                    )
                    .child(
                        button(
                            "meta-apply",
                            if self.send_rx.is_some() {
                                msg::meta_picker::SAVING.get().to_string()
                            } else {
                                msg::meta_picker::APPLY.get().to_string()
                            },
                            true,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = me_ok.update(cx, |this, cx| this.apply(window, cx));
                        }),
                    ),
            )
    }
}

fn centered(text: String, skin: &Skin) -> gpui_kit::AnyElement {
    div()
        .flex_1()
        .p_3()
        .text_sm()
        .text_color(skin.muted)
        .child(SharedString::from(text))
        .into_any_element()
}
