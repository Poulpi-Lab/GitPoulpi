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
        type Row = (String, String, Option<u32>, Option<(String, u32)>, bool);
        let rows: Vec<Row> = self
            .shown
            .iter()
            .map(|i| {
                let it = &self.items[*i];
                (
                    it.label.clone(),
                    it.detail.clone(),
                    it.color,
                    it.badge.clone(),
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
                        let (label, detail, color, badge, on) = rows[ix].clone();
                        let me = me.clone();
                        let glyph = match (single, on) {
                            // The milestone is one choice: the terminal UI's combo ticks it.
                            (true, true) => "\u{2713}",
                            (true, false) => " ",
                            // The terminal UI's checkbox marks.
                            (false, true) => "[x]",
                            (false, false) => "[ ]",
                        };
                        h_flex()
                            .id(("meta-row", ix))
                            .debug_selector(move || format!("meta-row-{ix}"))
                            .h(zpx(26.0))
                            .w_full()
                            .px_3()
                            .gap_2()
                            .items_center()
                            .text_sm()
                            .text_color(skin.text)
                            // The cursor shows while the list has the keyboard, as the terminal UI's.
                            .when(ix == cursor && list_focus, |d| {
                                d.bg(skin.selection).border_l_2().border_color(skin.accent)
                            })
                            .hover(|d| d.bg(skin.hover))
                            .cursor_pointer()
                            .child(
                                div()
                                    .flex_none()
                                    .when(single, |d| d.w(zpx(12.0)))
                                    .child(glyph),
                            )
                            .when_some(color, |d, c| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .size(zpx(10.0))
                                        .rounded(zpx(2.0))
                                        .bg(rgb(c)),
                                )
                            })
                            .when_some(badge, |d, (initials, c)| {
                                d.child(
                                    div()
                                        .flex_none()
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(rgb(c))
                                        .child(SharedString::from(initials)),
                                )
                            })
                            .child(
                                div()
                                    .flex_none()
                                    .when(on, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                                    .child(SharedString::from(label)),
                            )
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
        let ready = self.status == Status::Ready && self.send_rx.is_none();
        // The terminal UI's `dialog_kit::button`: a filled cell, lighter when focused; Apply is the primary
        // one on the accent, greyed until the candidates are in.
        let button = |id: &'static str, label: String, primary: bool| {
            let focused = matches!(
                (id, focus),
                ("meta-apply", Focus::Apply) | ("meta-cancel", Focus::Cancel)
            );
            let (fill, fg, lifted) = if primary && !ready {
                (skin.tb_disabled_bg, skin.disabled, skin.tb_disabled_bg)
            } else if primary {
                (
                    skin.accent,
                    skin.on_accent,
                    skin.accent.blend(skin.on_accent.opacity(0.12)),
                )
            } else {
                (skin.button, skin.on_button, skin.button_hover)
            };
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .bg(if focused { lifted } else { fill })
                .when(focused || (primary && ready), |d| {
                    d.font_weight(gpui_kit::FontWeight::BOLD)
                })
                .text_sm()
                .text_color(fg)
                .cursor_pointer()
                .hover(move |d| d.bg(lifted))
                .child(label)
                .nav_spot()
        };
        let note = self.note();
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
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(self.field.title())),
            )
            // What is edited, on its own muted line under the title (the terminal UI's caption).
            .child(
                div()
                    .id("meta-caption")
                    .debug_selector(|| "meta-caption".to_string())
                    .px_3()
                    .pr(zpx(40.0))
                    .truncate()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(SharedString::from(self.target.caption.clone())),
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
                    // The milestone's box is about half the lists' (the terminal UI's 11 rows against 22).
                    .frame_body(zpx(if single { 156.0 } else { 300.0 }))
                    .flex()
                    .child(body),
            )
            // The line under the list (the problem, else the count), then the keys at the left of the
            // buttons' row, as the terminal UI's footer.
            .child(
                div()
                    .id("meta-message")
                    .debug_selector(|| "meta-message".to_string())
                    .px_3()
                    .pt_2()
                    // Kept one line high when empty (loading, the milestone), as the terminal UI's line.
                    .min_h(zpx(24.0))
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .border_t_1()
                    .border_color(skin.border)
                    .when(self.message.is_some(), |d| d.text_color(skin.danger))
                    .when(self.message.is_none(), |d| d.text_color(skin.muted))
                    .child(SharedString::from(note)),
            )
            .child(
                h_flex()
                    .px_3()
                    .pb_2()
                    .pt_1()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .id("meta-hints")
                            .debug_selector(|| "meta-hints".to_string())
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .child(crate::form_dialog::key_line(&hints, &skin)),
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
