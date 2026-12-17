//! The Overview page: the request's conversation as the shared timeline with its docked composer (the
//! issue's view, embedded) and above it, only after a run of the AI, the AI block (the draft card, the
//! summary and the suggestions the reviewer accepts or dismisses).

use crate::zoom::zpx;
use gitpoulpi_hosting::ReviewEvent;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{h_flex, text::TextView, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::ReviewView;
use crate::panels::item::cards::clean;
use crate::panels::item::render::button as framed_button;
use crate::theme::Skin;

impl ReviewView {
    /// The Overview: the ✦ block (after a run only) over the request's conversation, the embedded view an
    /// issue has (the "Posting as" line, the timeline with its Reply / Links, the docked New comment
    /// editor), as the terminal's `review_view/overview.rs`.
    pub(super) fn overview_page(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let mut col = v_flex().size_full();
        if self.has_ai_draft() || !self.ai.items.is_empty() || self.ai.done {
            // In a frame titled "Description and conversation" (the terminal's `paint_strip`).
            col = col.child(
                div()
                    .relative()
                    .flex_none()
                    .m(zpx(4.0))
                    .pt(zpx(10.0))
                    .child(crate::util::titled_frame::border(
                        "rv-overview-frame",
                        div()
                            .debug_selector(|| "rv-overview-title".to_string())
                            .h(zpx(18.0))
                            .px(zpx(6.0))
                            .text_xs()
                            .text_color(skin.accent)
                            .child(msg::OVERVIEW_TITLE.get()),
                        zpx(18.0),
                        zpx(16.0),
                        skin.accent,
                        zpx(6.0),
                    ))
                    .child(
                        div()
                            .id("rv-overview-scroll")
                            .track_scroll(&self.scroll_overview)
                            .overflow_y_scroll()
                            .max_h(zpx(320.0))
                            .px(zpx(8.0))
                            .pb(zpx(8.0))
                            .child(self.draft_card(skin, cx)),
                    ),
            );
        }
        col.child(
            div()
                .debug_selector(|| "rv-conversation".to_string())
                .flex_1()
                .min_h_0()
                .child(self.conversation.clone()),
        )
        .into_any_element()
    }

    /// The ✦ block of the Overview, the terminal's (`review_view/overview.rs` `strip_lines`): the draft
    /// ("✦ AI review draft", its verdict chip with ✦ Use draft... / Edit text... / Discard draft, the review
    /// text), then "✦ AI review - Suggestions (n)" with Accept all / Dismiss all, the summary when it is not
    /// the review text, the notes, and each suggestion as "✦ <severity> - <path>:<line>" in its severity's
    /// colour with its own Accept / Edit / Dismiss, its words under a dotted bar. The keyboard acts on the
    /// first suggestion, which carries the selected background.
    pub(super) fn draft_card(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        use gitpoulpi_i18n::msg::review_ai as ai;
        use gitpoulpi_link::review_model::Sev;
        let spark = crate::agent_view::SPARK;
        let d = &self.ai;
        let heading = |text: String| {
            div()
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(skin.ai)
                .child(SharedString::from(text))
        };
        let dim = |text: String| {
            div()
                .text_xs()
                .text_color(skin.muted)
                .child(SharedString::from(text))
        };
        let mut card = v_flex()
            .id("rv-draft-card")
            .debug_selector(|| "rv-draft-card".to_string())
            .gap(zpx(4.0));
        if self.has_ai_draft() {
            card = card.child(
                h_flex()
                    .gap(zpx(8.0))
                    .child(heading(format!("{spark} {}", ai::DRAFT_TITLE.get())))
                    .when(self.ai_draft_stale(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(skin.danger)
                                .child(ai::DRAFT_STALE.get()),
                        )
                    }),
            );
            let (word, color) = match d.verdict {
                ReviewEvent::Approve => (msg::EVENT_APPROVE.get(), skin.success),
                ReviewEvent::RequestChanges => (msg::EVENT_REQUEST_CHANGES.get(), skin.danger),
                ReviewEvent::Comment => (msg::EVENT_COMMENT.get(), skin.muted),
            };
            card = card.child(
                h_flex()
                    .debug_selector(|| "rv-draft-bar".to_string())
                    .gap(zpx(6.0))
                    .items_center()
                    .flex_wrap()
                    .child(
                        div()
                            .debug_selector(|| "rv-draft-verdict".to_string())
                            .px(zpx(6.0))
                            .h(zpx(22.0))
                            .flex()
                            .items_center()
                            .rounded(zpx(3.0))
                            .bg(color)
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(skin.on_bright)
                            .child(word),
                    )
                    .child(
                        button(
                            "rv-draft-use",
                            format!("{spark} {}", ai::USE_DRAFT.get()),
                            skin,
                        )
                        .bg(skin.accent)
                        .text_color(skin.on_accent)
                        .on_click(cx.listener(|this, _, window, cx| this.use_draft(window, cx))),
                    )
                    .child(
                        button("rv-draft-edit", ai::EDIT_DRAFT.get().to_string(), skin).on_click(
                            cx.listener(|this, _, window, cx| this.edit_draft_text(window, cx)),
                        ),
                    )
                    .child(
                        button(
                            "rv-draft-discard",
                            ai::DISCARD_DRAFT.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.discard_draft(cx))),
                    ),
            );
            if !d.body.trim().is_empty() {
                card = card
                    .child(dim(ai::DRAFT_TEXT_LABEL.get().to_string()))
                    .child(
                        crate::util::select_text::keep_focus(div().pl(zpx(12.0))).child(
                            TextView::markdown(
                                "rv-draft-body",
                                crate::util::md_alerts::labelled(&clean(&d.body)).into_owned(),
                            )
                            .selectable(true),
                        ),
                    );
            }
            card = card.child(div().h(zpx(8.0)));
        }
        // The suggestions' heading, Accept all / Dismiss all at its right end.
        card = card.child(
            h_flex()
                .debug_selector(|| "rv-sug-heading".to_string())
                .items_center()
                .gap(zpx(6.0))
                .child(div().flex_1().child(heading(format!(
                    "{spark} {} - {}",
                    ai::AI_TITLE.get(),
                    ai::suggestions_heading(d.items.len() as u64)
                ))))
                .when(!d.items.is_empty(), |row| {
                    row.child(
                        button(
                            "rv-draft-accept-all",
                            ai::ACCEPT_ALL.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.accept_all_suggestions(cx))),
                    )
                    .child(
                        button(
                            "rv-draft-dismiss-all",
                            ai::DISMISS_ALL.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.dismiss_all_suggestions(cx))),
                    )
                }),
        );
        if !d.summary.trim().is_empty() && d.summary.trim() != d.body.trim() {
            card = card.child(dim(ai::SUMMARY_LABEL.get().to_string())).child(
                crate::util::select_text::keep_focus(div().pl(zpx(12.0))).child(
                    TextView::markdown(
                        "rv-draft-summary",
                        crate::util::md_alerts::labelled(&clean(&d.summary)).into_owned(),
                    )
                    .selectable(true),
                ),
            );
        }
        for note in &d.notes {
            card = card.child(dim(note.clone()));
        }
        if d.items.is_empty() {
            card = card.child(dim(ai::NOTHING.get().to_string()));
        }
        for (i, s) in d.items.iter().enumerate() {
            let color = match s.severity {
                Sev::Info => skin.ai,
                Sev::Warning => skin.warning,
                Sev::Issue => skin.danger,
            };
            let place = if s.line > 0 {
                format!("{}:{}", s.path, s.line)
            } else {
                s.path.clone()
            };
            let head = h_flex()
                .items_center()
                .gap(zpx(6.0))
                .child(
                    div()
                        .id(("rv-draft-item", i))
                        .debug_selector(move || format!("rv-sug-head-{i}"))
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .cursor_pointer()
                        .text_xs()
                        .font_weight(FontWeight::BOLD)
                        .text_color(color)
                        .on_click(cx.listener(move |this, _, _, cx| this.show_suggestion(i, cx)))
                        .child(SharedString::from(format!(
                            "{spark} {} - {place}",
                            s.severity.word()
                        ))),
                )
                .child(
                    button(("rv-sug-accept", i), ai::ACCEPT.get().to_string(), skin)
                        .debug_selector(move || format!("rv-sug-accept-{i}"))
                        .on_click(cx.listener(move |this, _, _, cx| this.accept_at(i, None, cx))),
                )
                .child(
                    button(("rv-sug-edit", i), ai::EDIT_ACCEPT.get().to_string(), skin)
                        .debug_selector(move || format!("rv-sug-edit-{i}"))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.edit_suggestion_at(i, window, cx)
                        })),
                )
                .child(
                    button(("rv-sug-dismiss", i), ai::DISMISS.get().to_string(), skin)
                        .debug_selector(move || format!("rv-sug-dismiss-{i}"))
                        .on_click(cx.listener(move |this, _, _, cx| this.dismiss_at(i, cx))),
                );
            let words = h_flex()
                .items_start()
                .gap(zpx(6.0))
                .pl(zpx(4.0))
                .child(div().text_xs().text_color(skin.ai).child("\u{250A}"))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_xs()
                        .text_color(skin.text)
                        .child(SharedString::from(clean(&s.body))),
                );
            card = card.child(
                v_flex()
                    .debug_selector(move || format!("rv-sug-{i}"))
                    .gap(zpx(2.0))
                    .px(zpx(4.0))
                    .py(zpx(2.0))
                    .rounded(zpx(3.0))
                    // The keyboard's `y` / `n` act on the first one.
                    .when(i == 0, |d| d.bg(skin.selection))
                    .child(head)
                    .child(words),
            );
        }
        card.into_any_element()
    }
}

/// A button of the AI review draft: a filled cell, no frame, as the terminal UI's `dialog_kit::button`.
fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    framed_button(id, label, skin)
        .bg(skin.button)
        .text_color(skin.on_button)
        .border_color(gpui_kit::transparent_black())
}
