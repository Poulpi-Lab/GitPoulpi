//! The timeline cards of the item view: a comment (with its reply, quote, edit and delete chips when
//! selected), a review, a code thread and an event line, and the small text helpers they share.

use crate::zoom::zpx;
use gitpoulpi_hosting::conversation::{Comment, Event, EventKind, TimelineEntry};
use gitpoulpi_hosting::ReviewState;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, text::TextView, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::render::button;
use super::ItemView;
use crate::theme::Skin;

/// Control characters out of a host's text.
pub(crate) fn clean(s: &str) -> String {
    s.chars()
        .filter(|c| !c.is_control() || *c == '\n')
        .collect()
}

/// `2026-09-29 10:00` out of an ISO stamp.
pub(crate) fn when(iso: &str) -> String {
    let clean = clean(iso);
    let mut out: String = clean.chars().take(16).collect();
    if out.len() > 10 && out.as_bytes().get(10) == Some(&b'T') {
        out.replace_range(10..11, " ");
    }
    out
}

pub(super) fn event_label(kind: &EventKind) -> String {
    use msg::conversation_ui as m;
    match kind {
        EventKind::Opened => m::EV_OPENED.get().to_string(),
        EventKind::Closed => m::EV_CLOSED.get().to_string(),
        EventKind::Reopened => m::EV_REOPENED.get().to_string(),
        EventKind::Merged => m::EV_MERGED.get().to_string(),
        EventKind::Labeled { added, removed } => match (added.is_empty(), removed.is_empty()) {
            (false, true) => m::ev_label_added(clean(&added.join(", "))),
            (true, false) => m::ev_label_removed(clean(&removed.join(", "))),
            _ => m::ev_label_changed(clean(&added.join(", ")), clean(&removed.join(", "))),
        },
        EventKind::Assigned { added, removed } => match (added.is_empty(), removed.is_empty()) {
            (false, true) => m::ev_assigned(clean(&added.join(", "))),
            (true, false) => m::ev_unassigned(clean(&removed.join(", "))),
            _ => m::ev_assignees_changed(clean(&added.join(", ")), clean(&removed.join(", "))),
        },
        EventKind::Renamed { from, to } => m::ev_renamed(clean(from), clean(to)),
        EventKind::CommitsPushed { count, head } => match head {
            Some(h) => m::ev_pushed_head(
                u64::from(*count),
                clean(&h.chars().take(8).collect::<String>()),
            ),
            None => m::ev_pushed(u64::from(*count)),
        },
        EventKind::CrossReferenced { from, .. } => m::ev_referenced(clean(from)),
        EventKind::StatusChanged { from, to } => m::ev_status(clean(from), clean(to)),
        EventKind::ReviewRequested { who } => m::ev_review_requested(clean(who)),
        EventKind::Other { text } => clean(text),
    }
}

pub(super) fn review_word(state: ReviewState) -> &'static str {
    use msg::conversation_ui as m;
    match state {
        ReviewState::Approved => m::REVIEW_APPROVED.get(),
        ReviewState::ChangesRequested => m::REVIEW_CHANGES.get(),
        ReviewState::Commented => m::REVIEW_COMMENTED.get(),
        ReviewState::Dismissed => m::REVIEW_DISMISSED.get(),
    }
}

impl ItemView {
    pub(super) fn comment_card(
        &self,
        ix: usize,
        sub: usize,
        c: &Comment,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        use msg::conversation_ui as m;
        let mut tags = Vec::new();
        if c.edited {
            tags.push(m::EDITED.get().to_string());
        }
        if c.internal {
            tags.push(m::INTERNAL.get().to_string());
        }
        let head = format!(
            "{}{}  {}  {}",
            if sub <= 1 && self.is_unread_at(ix) {
                "\u{25CF} "
            } else {
                ""
            },
            clean(&c.author.display),
            when(&c.created_at),
            tags.join(" \u{00B7} ")
        );
        let avail = self.avail(cx);
        let chip = |id: &'static str, label: String, enabled: bool| {
            let b = button((id, ix * 100 + sub), label, skin);
            if enabled {
                b
            } else {
                b.opacity(0.5)
            }
        };
        v_flex()
            .id(("item-entry", ix * 100 + sub))
            .gap(zpx(4.0))
            .px(zpx(10.0))
            .py(zpx(6.0))
            .border_b_1()
            .border_color(skin.border)
            .cursor_pointer()
            .when(selected, |d| d.bg(skin.selection))
            .on_click(cx.listener(move |this, _, window, cx| {
                // A drag over the words selects them: it is not the click that picks the entry.
                if !crate::util::select_text::dragged(window, cx) {
                    this.select(ix, cx)
                }
            }))
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.muted)
                    .child(SharedString::from(head)),
            )
            .child(
                crate::util::select_text::conversation(div())
                    .debug_selector(move || format!("item-body-text-{ix}-{sub}"))
                    .child(
                        TextView::markdown(
                            SharedString::from(format!("item-body-{ix}-{sub}")),
                            c.body.text.clone(),
                        )
                        .selectable(true),
                    ),
            )
            .when(selected, |d| {
                d.child(
                    h_flex()
                        .gap(zpx(6.0))
                        .child(
                            chip(
                                "item-reply",
                                m::BTN_REPLY.get().to_string(),
                                avail.reply.is_none(),
                            )
                            .on_click(cx.listener(
                                |this, _, window, cx| this.start_reply(false, window, cx),
                            )),
                        )
                        .child(
                            chip(
                                "item-quote",
                                msg::conversation_ui::BTN_QUOTE.get().to_string(),
                                avail.quote.is_none(),
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.start_reply(true, window, cx)
                                }),
                            ),
                        )
                        .child(
                            chip(
                                "item-edit",
                                m::BTN_EDIT.get().to_string(),
                                avail.edit.is_none(),
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.start_edit(window, cx)),
                            ),
                        )
                        .child(
                            chip(
                                "item-delete",
                                m::BTN_DELETE.get().to_string(),
                                avail.delete.is_none(),
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.delete_selected(window, cx)),
                            ),
                        ),
                )
            })
            .into_any_element()
    }

    pub(super) fn entry(
        &self,
        ix: usize,
        entry: &TimelineEntry,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let selected = self.cursor == Some(ix);
        match entry {
            TimelineEntry::Comment(c) => self.comment_card(ix, 0, c, selected, skin, cx),
            TimelineEntry::Review(r) => div()
                .id(("item-entry", ix * 100))
                .px(zpx(10.0))
                .py(zpx(6.0))
                .border_b_1()
                .border_color(skin.border)
                .cursor_pointer()
                .when(selected, |d| d.bg(skin.selection))
                .on_click(cx.listener(move |this, _, window, cx| {
                    // A drag over the words selects them: it is not the click that picks the entry.
                    if !crate::util::select_text::dragged(window, cx) {
                        this.select(ix, cx)
                    }
                }))
                .child(
                    div()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(skin.muted)
                        .child(SharedString::from(format!(
                            "{}{}  {}  {}",
                            if self.is_unread_at(ix) {
                                "\u{25CF} "
                            } else {
                                ""
                            },
                            clean(&r.author.display),
                            review_word(r.state),
                            when(&r.submitted_at)
                        ))),
                )
                .when(!r.body.text.trim().is_empty(), |d| {
                    d.child(
                        crate::util::select_text::conversation(div()).child(
                            TextView::markdown(
                                SharedString::from(format!("item-review-{ix}")),
                                r.body.text.clone(),
                            )
                            .selectable(true),
                        ),
                    )
                })
                .into_any_element(),
            TimelineEntry::Thread(t) => {
                use msg::conversation_ui as m;
                let state = if t.resolved {
                    m::RESOLVED.get()
                } else {
                    m::UNRESOLVED.get()
                };
                let place = match t.line {
                    Some(l) => format!("{}:{l}", t.path),
                    None => t.path.clone(),
                };
                let mut col = v_flex()
                    .id(("item-entry", ix * 100))
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .px(zpx(10.0))
                            .py(zpx(4.0))
                            .text_xs()
                            .text_color(skin.accent)
                            .child(SharedString::from(format!(
                                "{}  {place}  {state}{}",
                                m::THREAD.get(),
                                if t.outdated {
                                    format!("  {}", m::OUTDATED.get())
                                } else {
                                    String::new()
                                }
                            ))),
                    );
                let last = t.comments.len().saturating_sub(1);
                for (sub, c) in t.comments.iter().enumerate() {
                    col = col.child(div().pl(zpx(14.0)).child(self.comment_card(
                        ix,
                        sub + 1,
                        c,
                        selected && sub == last,
                        skin,
                        cx,
                    )));
                }
                col.into_any_element()
            }
            TimelineEntry::Event(e) => self.event_line(ix, e, selected, skin, cx),
        }
    }

    fn event_line(
        &self,
        ix: usize,
        e: &Event,
        selected: bool,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let who = e
            .actor
            .as_ref()
            .map(|a| clean(&a.display))
            .unwrap_or_default();
        div()
            .id(("item-entry", ix * 100))
            .px(zpx(10.0))
            .py(zpx(3.0))
            .text_xs()
            .text_color(skin.muted)
            .cursor_pointer()
            .when(selected, |d| d.bg(skin.selection))
            .on_click(cx.listener(move |this, _, window, cx| {
                // A drag over the words selects them: it is not the click that picks the entry.
                if !crate::util::select_text::dragged(window, cx) {
                    this.select(ix, cx)
                }
            }))
            .child(SharedString::from(format!(
                "{who} {}  {}",
                event_label(&e.kind),
                when(&e.at)
            )))
            .into_any_element()
    }
}
