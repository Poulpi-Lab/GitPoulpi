//! Drawing the item view: the bar (back, title, refresh, browser, events, check out), the header and
//! description, the timeline cards, Load older and the composer.

use crate::zoom::zpx;
use gitpoulpi_hosting::conversation::{ItemHeader, TimelineEntry};
use gitpoulpi_hosting::ChecksState;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, input::Textarea, text::TextView, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    ParentElement as _, Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::cards::{clean, when};
use super::{
    Browser, Close, Code, CopyLink, Delete, Diagram, Down, Edit, Events, ItemEvent, ItemView,
    Links, NewComment, NextUnread, Older, Phase, Quote, Refresh, Reply, Up, CONTEXT,
};
use crate::theme::Skin;

fn checks_word(checks: Option<ChecksState>) -> Option<&'static str> {
    match checks? {
        ChecksState::Passing => Some("\u{2713}"),
        ChecksState::Failing => Some("\u{2717}"),
        ChecksState::Pending => Some("\u{2026}"),
    }
}

/// A small button: a hand cursor, a hover fill, `label`.
pub(crate) fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = skin.hover;
    div()
        .id(id)
        .flex_none()
        .px(zpx(8.0))
        .h(zpx(24.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .border_1()
        .border_color(skin.border)
        .text_xs()
        .text_color(skin.text)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(SharedString::from(label))
}

impl ItemView {
    fn bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let title = format!("{} {}", self.target.reference, self.target.title);
        let is_request = self.request.is_some();
        h_flex()
            .flex_none()
            .h(zpx(34.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .border_b_1()
            .border_color(skin.border)
            .child(
                button(
                    "item-back",
                    msg::item_view::BTN_BACK.get().to_string(),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.leave(cx))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(title)),
            )
            .when(is_request, |d| {
                let number = self.target.key.number;
                d.child(
                    button(
                        "item-checkout",
                        msg::hosting_ui::CHECKOUT_SOURCE.get().to_string(),
                        skin,
                    )
                    .on_click(cx.listener(move |_, _, _, cx| cx.emit(ItemEvent::Checkout(number)))),
                )
            })
            .when(!self.meta_fields().is_empty(), |d| {
                d.child(
                    button(
                        "item-meta",
                        msg::desktop::ITEM_EDIT_METADATA.get().to_string(),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.meta_menu(window, cx))),
                )
            })
            .child(
                button(
                    "item-refresh",
                    msg::item_view::BTN_REFRESH.get().to_string(),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
            .child(
                button(
                    "item-browser",
                    msg::item_view::BTN_BROWSER.get().to_string(),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_browser(cx))),
            )
            .child(
                button(
                    "item-events",
                    format!(
                        "{} {}",
                        if self.show_events {
                            "\u{2611}"
                        } else {
                            "\u{2610}"
                        },
                        msg::item_view::SHOW_EVENTS.get()
                    ),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_events(cx))),
            )
            // The close cross: the same as Back and Esc.
            .child(
                button("item-close", "\u{2715}".to_string(), skin)
                    .on_click(cx.listener(|this, _, _, cx| this.leave(cx))),
            )
            .into_any_element()
    }

    fn header(&self, h: &ItemHeader, skin: &Skin) -> AnyElement {
        let by = msg::item_view::opened_by(clean(&h.author.display), when(&h.created_at));
        v_flex()
            .gap(zpx(4.0))
            .p(zpx(10.0))
            .border_b_1()
            .border_color(skin.border)
            .child(
                h_flex()
                    .gap(zpx(8.0))
                    .items_center()
                    .child(
                        div()
                            .text_color(if h.open { skin.local } else { skin.muted })
                            .text_sm()
                            .child(SharedString::from(clean(&h.state_label))),
                    )
                    .child(
                        div()
                            .text_color(skin.text)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(SharedString::from(format!(
                                "{} {}",
                                h.reference,
                                clean(&h.title)
                            ))),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(by)),
            )
            .when_some(self.request.as_ref(), |d, pr| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(SharedString::from(format!(
                            "{} \u{2192} {}  {}",
                            pr.source_branch,
                            pr.target_branch,
                            checks_word(pr.checks).unwrap_or("")
                        ))),
                )
            })
            .when(!h.labels.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(skin.accent)
                        .child(SharedString::from(clean(&h.labels.join(", ")))),
                )
            })
            .child(div().pt(zpx(4.0)).child(if h.body.text.trim().is_empty() {
                div()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(msg::item_view::NO_DESCRIPTION.get())
                    .into_any_element()
            } else {
                TextView::markdown("item-description", h.body.text.clone())
                    .selectable(true)
                    .into_any_element()
            }))
            .into_any_element()
    }

    fn composer_area(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let caps = self.caps.as_ref()?;
        if !caps.comment {
            return Some(
                div()
                    .flex_none()
                    .p(zpx(8.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::item_view::READ_ONLY_NOTE.get())
                    .into_any_element(),
            );
        }
        let posting = self.identity.as_ref().map(|i| match i.login.as_deref() {
            Some(_) => msg::item_view::posting_as_profile(clean(&i.display)),
            None => msg::item_view::POSTING_UNKNOWN.get().to_string(),
        });
        let Some(mode) = self.compose.clone() else {
            return Some(
                h_flex()
                    .flex_none()
                    .p(zpx(8.0))
                    .gap(zpx(8.0))
                    .items_center()
                    .border_t_1()
                    .border_color(skin.border)
                    .child(
                        button(
                            "item-new",
                            msg::item_view::NEW_COMMENT.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(|this, _, window, cx| this.start_new(window, cx))),
                    )
                    .children(posting.map(|p| {
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(p))
                    }))
                    .into_any_element(),
            );
        };
        let title = match &mode {
            super::Compose::New => msg::item_view::NEW_COMMENT.get().to_string(),
            super::Compose::Reply { who, .. } => msg::item_view::composer_reply_title(clean(who)),
            super::Compose::Edit { .. } => msg::item_view::COMPOSER_EDIT_TITLE.get().to_string(),
        };
        let internal = caps.internal_notes && matches!(mode, super::Compose::New);
        Some(
            v_flex()
                .flex_none()
                .gap(zpx(6.0))
                .p(zpx(8.0))
                .border_t_1()
                .border_color(skin.border)
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(skin.text)
                        .child(SharedString::from(title)),
                )
                .child(self.composer_body(skin, cx))
                .children(self.ai_panel_element())
                .child(
                    h_flex()
                        .gap(zpx(8.0))
                        .items_center()
                        .flex_wrap()
                        .child(
                            button(
                                "item-send",
                                if self.sending {
                                    msg::item_view::SENDING.get().to_string()
                                } else {
                                    msg::item_view::BTN_SEND.get().to_string()
                                },
                                skin,
                            )
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                        )
                        .child(self.mode_buttons(skin, cx))
                        .children(self.ai_button(skin, cx))
                        .child(
                            button(
                                "item-cancel",
                                msg::item_view::BTN_CANCEL.get().to_string(),
                                skin,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_compose(window, cx)),
                            ),
                        )
                        .when(internal, |d| {
                            d.child(
                                button(
                                    "item-internal",
                                    format!(
                                        "{} {}",
                                        if self.internal {
                                            "\u{2611}"
                                        } else {
                                            "\u{2610}"
                                        },
                                        msg::item_view::INTERNAL_NOTE.get()
                                    ),
                                    skin,
                                )
                                .on_click(cx.listener(|this, _, _, cx| this.run_cmd_internal(cx))),
                            )
                        })
                        .children(posting.map(|p| {
                            div()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(SharedString::from(p))
                        })),
                )
                .into_any_element(),
        )
    }

    /// The composer: the text field, the text as the host will show it, or both side by side.
    fn composer_body(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let editor = Textarea::new(&self.composer);
        let text = self.composer_text(cx);
        let preview = || {
            let body = if text.trim().is_empty() {
                div()
                    .text_sm()
                    .text_color(skin.muted)
                    .child(msg::md_editor::PREVIEW_EMPTY.get())
                    .into_any_element()
            } else {
                TextView::markdown("item-preview", text.clone())
                    .selectable(true)
                    .into_any_element()
            };
            div()
                .id("item-preview-box")
                .flex_1()
                .min_w_0()
                .p(zpx(6.0))
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .child(body)
        };
        match self.mode {
            super::ComposerMode::Write => editor.into_any_element(),
            super::ComposerMode::Preview => preview().into_any_element(),
            super::ComposerMode::Split => h_flex()
                .gap(zpx(8.0))
                .items_start()
                .child(div().flex_1().min_w_0().child(editor))
                .child(preview())
                .into_any_element(),
        }
    }

    /// Write, Preview and Split: the buttons of `Alt+P` and `Alt+L`.
    fn mode_buttons(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let on = |mode: super::ComposerMode| self.mode == mode;
        let mark = |label: &str, active: bool| {
            if active {
                format!("\u{25CF} {label}")
            } else {
                label.to_string()
            }
        };
        h_flex()
            .gap(zpx(4.0))
            .child(
                button(
                    "item-mode-write",
                    mark(
                        msg::md_editor::MODE_WRITE.get(),
                        on(super::ComposerMode::Write),
                    ),
                    skin,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.set_mode(super::ComposerMode::Write, cx)),
                ),
            )
            .child(
                button(
                    "item-mode-preview",
                    mark(
                        msg::md_editor::MODE_PREVIEW.get(),
                        on(super::ComposerMode::Preview),
                    ),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_preview(cx))),
            )
            .child(
                button(
                    "item-mode-split",
                    mark(
                        msg::md_editor::MODE_SPLIT.get(),
                        on(super::ComposerMode::Split),
                    ),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_split(cx))),
            )
            .into_any_element()
    }

    fn body(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        match &self.phase {
            Phase::Loading => div()
                .p(zpx(12.0))
                .text_sm()
                .text_color(skin.muted)
                .child(msg::item_view::LOADING.get())
                .into_any_element(),
            Phase::Failed(f) => v_flex()
                .p(zpx(12.0))
                .gap(zpx(6.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(skin.danger)
                        .child(SharedString::from(msg::item_view::load_failed(f.text()))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(msg::item_view::RETRY_HINT.get()),
                )
                .into_any_element(),
            Phase::Ready => {
                let Some(page) = self.page.as_ref() else {
                    return div().into_any_element();
                };
                let mut col = v_flex()
                    .id("item-scroll")
                    .track_scroll(&self.scroll)
                    .overflow_y_scroll()
                    .size_full();
                col = col.child(self.header(&page.header, skin));
                if let Some(cursor) = page.older.as_ref() {
                    let _ = cursor;
                    let label = match page.total_hint {
                        Some(n) => msg::item_view::load_older_n(n as u64),
                        None => msg::item_view::LOAD_OLDER.get().to_string(),
                    };
                    col = col.child(
                        div().p(zpx(8.0)).child(
                            button("item-older", label, skin)
                                .on_click(cx.listener(|this, _, _, cx| this.load_older(cx))),
                        ),
                    );
                }
                let shown: Vec<TimelineEntry> = self.shown().into_iter().cloned().collect();
                for (ix, entry) in shown.iter().enumerate() {
                    col = col.child(self.entry(ix, entry, skin, cx));
                }
                col.into_any_element()
            }
        }
    }

    fn run_cmd_internal(&mut self, cx: &mut Context<Self>) {
        self.internal = !self.internal;
        cx.notify();
    }
}

impl Render for ItemView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let focused = self.focus.contains_focused(window, cx);
        let bar = self.bar(&skin, cx);
        let body = self.body(&skin, cx);
        let composer = self.composer_area(&skin, cx);
        let bg: Hsla = skin.bg;
        v_flex()
            .size_full()
            .bg(bg)
            .child(bar)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .key_context(CONTEXT)
                    .track_focus(&self.focus)
                    .on_action(cx.listener(|this, _: &Up, _, cx| this.move_cursor(-1, cx)))
                    .on_action(cx.listener(|this, _: &Down, _, cx| this.move_cursor(1, cx)))
                    .on_action(cx.listener(|this, _: &Reply, window, cx| {
                        this.start_reply(false, window, cx)
                    }))
                    .on_action(
                        cx.listener(|this, _: &Quote, window, cx| {
                            this.start_reply(true, window, cx)
                        }),
                    )
                    .on_action(
                        cx.listener(|this, _: &NewComment, window, cx| this.start_new(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Older, _, cx| this.load_older(cx)))
                    .on_action(cx.listener(|this, _: &Browser, _, cx| this.open_browser(cx)))
                    .on_action(
                        cx.listener(|this, _: &Edit, window, cx| this.start_edit(window, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &Delete, window, cx| {
                            this.delete_selected(window, cx)
                        }),
                    )
                    .on_action(cx.listener(|this, _: &Events, _, cx| this.toggle_events(cx)))
                    .on_action(cx.listener(|this, _: &CopyLink, _, cx| this.copy_link(cx)))
                    .on_action(cx.listener(|this, _: &Close, _, cx| this.leave(cx)))
                    .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh(cx)))
                    .on_action(cx.listener(|this, _: &NextUnread, _, cx| this.next_unread(cx)))
                    .on_action(
                        cx.listener(|this, _: &Links, window, cx| this.open_links(window, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &Diagram, window, cx| this.open_diagram(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Code, _, cx| this.open_code(cx)))
                    .border_1()
                    .border_color(if focused {
                        skin.border_focused
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .child(body),
            )
            .children(composer)
    }
}
