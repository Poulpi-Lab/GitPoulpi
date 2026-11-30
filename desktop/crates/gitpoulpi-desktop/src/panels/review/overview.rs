//! The Overview page: who opened the request, its branches, checks and merge state, its size, the
//! description and the conversation (the comments that are not on code), with the button for a new
//! conversation comment (posted at once).

use crate::zoom::zpx;
use gitpoulpi_hosting::{ChecksState, MergeState};
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{text::TextView, v_flex};
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::ReviewView;
use crate::panels::item::cards::{clean, when};
use crate::panels::item::render::button;
use crate::theme::Skin;

impl ReviewView {
    pub(super) fn overview_page(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(loaded) = self.loaded.as_ref() else {
            return div().into_any_element();
        };
        let d = &loaded.host.detail;
        let line = |text: String, color| {
            div()
                .text_xs()
                .text_color(color)
                .child(SharedString::from(text))
        };
        let checks = d.checks.map(|c| match c {
            ChecksState::Passing => msg::CHECKS_PASSING.get(),
            ChecksState::Failing => msg::CHECKS_FAILING.get(),
            ChecksState::Pending => msg::CHECKS_PENDING.get(),
        });
        let merge = match d.merge_state {
            MergeState::Clean => Some(msg::MERGE_CLEAN.get()),
            MergeState::Conflicting => Some(msg::MERGE_CONFLICTS.get()),
            MergeState::Blocked => Some(msg::MERGE_BLOCKED.get()),
            _ => None,
        };
        let size = msg::size(
            d.additions.unwrap_or(0) as u64,
            d.deletions.unwrap_or(0) as u64,
            d.changed_files.unwrap_or(self.files.len() as u32) as u64,
        );
        let mut col = v_flex()
            .id("rv-overview-scroll")
            .track_scroll(&self.scroll_overview)
            .overflow_y_scroll()
            .size_full()
            .gap(zpx(6.0))
            .p(zpx(12.0))
            .child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(format!(
                        "{} {}",
                        self.target.iid_label,
                        clean(&d.summary.title)
                    ))),
            )
            .child(line(msg::by_author(clean(&d.summary.author)), skin.muted))
            .child(line(
                format!(
                    "{} \u{2192} {}",
                    d.summary.source_branch, d.summary.target_branch
                ),
                skin.muted,
            ))
            .child(line(
                [checks, merge]
                    .into_iter()
                    .flatten()
                    .collect::<Vec<_>>()
                    .join("  "),
                skin.muted,
            ))
            .child(line(size, skin.muted));
        if let Some(meta) = loaded.host.meta.as_ref() {
            let chips = [
                (msg::CHIP_ASSIGNEES.get(), &meta.assignees),
                (msg::CHIP_REVIEWERS.get(), &meta.reviewers),
                (msg::CHIP_LABELS.get(), &meta.labels),
            ];
            for (name, list) in chips {
                let text = if list.is_empty() {
                    msg::NONE.get().to_string()
                } else {
                    clean(&list.join(", "))
                };
                col = col.child(line(format!("{name}: {text}"), skin.accent));
            }
        }
        if self.has_ai_draft() {
            col = col.child(self.draft_card(skin, cx));
        }
        // The picker of each field the provider takes (the palette's `Review: Edit ...` rows).
        if self.can_edit_meta() {
            let mut row = div().flex().flex_wrap().gap(zpx(6.0)).pt(zpx(2.0));
            for (i, field) in self.meta_fields().into_iter().enumerate() {
                row = row.child(
                    button(("rv-meta", i), field.menu_label().to_string(), skin).on_click(
                        cx.listener(move |this, _, window, cx| this.edit_meta(field, window, cx)),
                    ),
                );
            }
            col = col.child(row);
        }
        col = col.child(div().pt(zpx(6.0)).child(if d.body.trim().is_empty() {
            div()
                .text_sm()
                .text_color(skin.muted)
                .child(gitpoulpi_i18n::msg::item_view::NO_DESCRIPTION.get())
                .into_any_element()
        } else {
            TextView::markdown("rv-description", clean(&d.body))
                .selectable(true)
                .into_any_element()
        }));
        col = col.child(
            div()
                .pt(zpx(8.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.muted)
                .child(msg::OVERVIEW_TITLE.get()),
        );
        for (i, c) in loaded.host.conversation.iter().enumerate() {
            col = col.child(
                v_flex()
                    .gap(zpx(2.0))
                    .p(zpx(8.0))
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(3.0))
                    .child(line(
                        format!("{}  {}", clean(&c.author), when(&c.created_at)),
                        skin.muted,
                    ))
                    .child(TextView::markdown(("rv-conv", i), clean(&c.body)).selectable(true)),
            );
        }
        col.child(
            div().pt(zpx(6.0)).child(
                button(
                    "rv-new-comment",
                    gitpoulpi_i18n::msg::item_view::NEW_COMMENT
                        .get()
                        .to_string(),
                    skin,
                )
                .on_click(cx.listener(|this, _, window, cx| this.start_conversation(window, cx))),
            ),
        )
        .into_any_element()
    }

    /// The ✦ draft: the review text, the verdict it recommends, the suggestions and what to do with them.
    fn draft_card(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        use gitpoulpi_i18n::msg::review_ai as ai;
        let spark = crate::agent_view::SPARK;
        let d = &self.ai;
        let mut card = v_flex()
            .id("rv-draft-card")
            .gap(zpx(4.0))
            .p(zpx(8.0))
            .border_1()
            .border_color(skin.accent)
            .rounded(zpx(3.0))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.accent)
                    .child(SharedString::from(format!(
                        "{spark} {}",
                        ai::DRAFT_TITLE.get()
                    ))),
            );
        if self.ai_draft_stale() {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(skin.danger)
                    .child(ai::DRAFT_STALE.get()),
            );
        }
        for note in &d.notes {
            card = card.child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(note.clone())),
            );
        }
        if !d.body.trim().is_empty() {
            card = card
                .child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(SharedString::from(format!(
                            "{}  {}",
                            ai::DRAFT_TEXT_LABEL.get(),
                            super::render::verdict_label(d.verdict)
                        ))),
                )
                .child(TextView::markdown("rv-draft-body", clean(&d.body)).selectable(true));
        }
        if !d.items.is_empty() {
            card = card.child(
                div()
                    .pt(zpx(4.0))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.muted)
                    .child(SharedString::from(ai::suggestions_heading(
                        d.items.len() as u64
                    ))),
            );
            for (i, s) in d.items.iter().enumerate() {
                let first = s.body.lines().next().unwrap_or_default();
                card = card.child(
                    div()
                        .id(("rv-draft-item", i))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(skin.text)
                        .truncate()
                        .on_click(cx.listener(move |this, _, _, cx| this.show_suggestion(i, cx)))
                        .child(SharedString::from(format!(
                            "{}:{}  {}",
                            s.path,
                            s.line,
                            clean(first)
                        ))),
                );
            }
        }
        let mut row = div().flex().flex_wrap().gap(zpx(6.0)).pt(zpx(4.0));
        row = row
            .child(
                button(
                    "rv-draft-use",
                    format!("{spark} {}", ai::USE_DRAFT.get()),
                    skin,
                )
                .on_click(cx.listener(|this, _, window, cx| this.use_draft(window, cx))),
            )
            .child(
                button("rv-draft-edit", ai::EDIT_DRAFT.get().to_string(), skin)
                    .on_click(cx.listener(|this, _, window, cx| this.edit_draft_text(window, cx))),
            );
        if !d.items.is_empty() {
            row = row
                .child(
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
                );
        }
        // The cross of the card: throws the draft away (the key is `N`).
        row = row.child(
            button(
                "rv-draft-discard",
                ai::DISCARD_DRAFT.get().to_string(),
                skin,
            )
            .text_color(skin.danger)
            .on_click(cx.listener(|this, _, _, cx| this.discard_draft(cx))),
        );
        card.child(row).into_any_element()
    }
}
