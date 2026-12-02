//! The notes under a file's diff: a code thread of the host (its comments, Reply, Resolve or Reopen,
//! fold), a pending comment (Edit, Delete) and a suggestion of the draft (Accept, Edit, Dismiss). A click
//! selects a card and shows its line in the diff; every button is also a key and a palette row.

use crate::zoom::zpx;
use gitpoulpi_hosting::ReviewThread;
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_link::review_model::Sev;
use gpui_kit::component::{h_flex, text::TextView, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::model::{self, Note, NoteKind};
use super::ReviewView;
use crate::panels::item::cards::{clean, when};
use crate::panels::item::render::button;
use crate::theme::Skin;

impl ReviewView {
    /// The panel under the diff: one card per note of the file, by line.
    pub(super) fn notes_panel(
        &self,
        notes: &[Note],
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let mut col = v_flex()
            .id("rv-notes-scroll")
            .track_scroll(&self.scroll_notes)
            .overflow_y_scroll()
            .max_h(zpx(260.0))
            .gap(zpx(6.0))
            .p(zpx(8.0));
        // The terminal's order: what sits on a line, by line; then the "outside the lines shown" heading with
        // the threads that have no line in the diff (outdated); then the "whole file" heading with the
        // suggestions that have no place.
        let outdated = |n: &Note| matches!(n.kind, NoteKind::Thread(_)) && n.line == 0;
        let file_level = |n: &Note| match n.kind {
            NoteKind::Suggestion(s) => self.ai.items.get(s).is_some_and(|i| i.place.is_none()),
            _ => false,
        };
        let heading = |id: &'static str, text: &str| {
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .pt(zpx(2.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.muted)
                .child(SharedString::from(text.to_string()))
        };
        let groups: [(Option<(&'static str, &str)>, Box<dyn Fn(&Note) -> bool + '_>); 3] = [
            (
                None,
                Box::new(|n: &Note| !outdated(n) && !file_level(n)),
            ),
            (
                Some(("rv-outdated-heading", msg::OUTDATED_HEADING.get())),
                Box::new(|n: &Note| outdated(n)),
            ),
            (
                Some((
                    "rv-file-level-heading",
                    gitpoulpi_i18n::msg::review_ai::FILE_LEVEL_HEADING.get(),
                )),
                Box::new(|n: &Note| file_level(n)),
            ),
        ];
        for (head, member) in groups {
            if let Some((id, text)) = head {
                if !notes.iter().any(|n| member(n)) {
                    continue;
                }
                col = col.child(heading(id, text));
            }
            for (ix, note) in notes.iter().enumerate().filter(|(_, n)| member(n)) {
                col = col.child(match note.kind {
                    NoteKind::Thread(t) => self.thread_card(ix, t, *note, skin, cx),
                    NoteKind::Pending(p) => self.pending_card(ix, p, *note, skin, cx),
                    NoteKind::Suggestion(s) => self.suggestion_card(ix, s, *note, skin, cx),
                });
            }
        }
        div()
            .flex_none()
            .border_t_1()
            .border_color(skin.border)
            .child(col)
            .into_any_element()
    }

    fn card_frame(
        &self,
        id: (&'static str, usize),
        note: Note,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let selected = self.note == Some(note.kind);
        let kind = note.kind;
        v_flex()
            .id(id)
            .gap(zpx(4.0))
            .p(zpx(8.0))
            .rounded(zpx(3.0))
            .border_1()
            .border_color(if selected {
                skin.border_focused
            } else {
                skin.border
            })
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| this.select_note(kind, cx)))
    }

    fn thread_card(
        &self,
        ix: usize,
        t: usize,
        note: Note,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(thread) = self.loaded.as_ref().and_then(|l| l.host.threads.get(t)) else {
            return div().into_any_element();
        };
        let folded = self.is_folded(&thread.id);
        let mut card = self.card_frame(("rv-thread", ix), note, skin, cx);
        card = card.child(thread_head(thread, note, skin));
        let shown = if folded { 1 } else { thread.comments.len() };
        for (i, c) in thread.comments.iter().take(shown).enumerate() {
            card = card.child(
                v_flex()
                    .gap(zpx(2.0))
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(format!(
                                "{}  {}",
                                clean(&c.author),
                                when(&c.created_at)
                            ))),
                    )
                    .child(if folded {
                        div()
                            .text_sm()
                            .truncate()
                            .text_color(skin.text)
                            .child(SharedString::from(clean(
                                c.body.lines().next().unwrap_or(""),
                            )))
                            .into_any_element()
                    } else {
                        TextView::markdown(("rv-comment", ix * 1000 + i), clean(&c.body))
                            .selectable(true)
                            .into_any_element()
                    }),
            );
        }
        let resolved = thread.resolved;
        let can_resolve = thread.resolvable
            && self
                .loaded
                .as_ref()
                .is_some_and(|l| l.host.detail.capabilities.resolve);
        card = card.child(
            h_flex()
                .gap(zpx(6.0))
                .child(
                    button(("rv-reply", ix), msg::REPLY.get().to_string(), skin).on_click(
                        cx.listener(move |this, _, window, cx| {
                            this.select_note(NoteKind::Thread(t), cx);
                            this.start_reply(window, cx)
                        }),
                    ),
                )
                .when(can_resolve, |d| {
                    d.child(
                        button(
                            ("rv-resolve", ix),
                            if resolved {
                                msg::REOPEN.get().to_string()
                            } else {
                                msg::RESOLVE.get().to_string()
                            },
                            skin,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_note(NoteKind::Thread(t), cx);
                            this.toggle_resolve(cx)
                        })),
                    )
                })
                .child(
                    button(
                        ("rv-fold", ix),
                        if folded { "\u{25b8}" } else { "\u{25be}" }.to_string(),
                        skin,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.select_note(NoteKind::Thread(t), cx);
                        this.toggle_fold(cx)
                    })),
                ),
        );
        card.into_any_element()
    }

    fn pending_card(
        &self,
        ix: usize,
        p: usize,
        note: Note,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(c) = self.draft.comments.get(p) else {
            return div().into_any_element();
        };
        self.card_frame(("rv-pending", ix), note, skin, cx)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.accent)
                    .child(SharedString::from(msg::pending_head(model::range_label(c)))),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(skin.text)
                    .child(SharedString::from(clean(&c.body))),
            )
            .child(
                h_flex()
                    .gap(zpx(6.0))
                    .child(
                        button(("rv-pedit", ix), msg::EDIT.get().to_string(), skin).on_click(
                            cx.listener(move |this, _, window, cx| {
                                this.select_note(NoteKind::Pending(p), cx);
                                this.start_edit(window, cx)
                            }),
                        ),
                    )
                    .child(
                        button(("rv-pdelete", ix), msg::DELETE.get().to_string(), skin)
                            .text_color(skin.danger)
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.select_note(NoteKind::Pending(p), cx);
                                this.delete_pending(cx)
                            })),
                    ),
            )
            .into_any_element()
    }

    fn suggestion_card(
        &self,
        ix: usize,
        s: usize,
        note: Note,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(item) = self.ai.items.get(s) else {
            return div().into_any_element();
        };
        let sev = match item.severity {
            Sev::Issue => gitpoulpi_i18n::msg::review_ai::SEV_ISSUE.get(),
            Sev::Warning => gitpoulpi_i18n::msg::review_ai::SEV_WARNING.get(),
            Sev::Info => gitpoulpi_i18n::msg::review_ai::SEV_INFO.get(),
        };
        let placed = item.place.is_some();
        self.card_frame(("rv-suggest", ix), note, skin, cx)
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.accent)
                    .child(SharedString::from(format!(
                        "\u{2726} {sev}  {}",
                        if note.line > 0 {
                            note.line.to_string()
                        } else {
                            String::new()
                        }
                    ))),
            )
            .child(
                div()
                    .text_sm()
                    .text_color(skin.text)
                    .child(SharedString::from(clean(&item.body))),
            )
            .child(
                h_flex()
                    .gap(zpx(6.0))
                    .when(placed, |d| {
                        d.child(
                            button(
                                ("rv-accept", ix),
                                gitpoulpi_i18n::msg::review_ai::ACCEPT.get().to_string(),
                                skin,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.select_note(NoteKind::Suggestion(s), cx);
                                    this.accept_suggestion(cx)
                                },
                            )),
                        )
                        .child(
                            button(("rv-sedit", ix), msg::EDIT.get().to_string(), skin).on_click(
                                cx.listener(move |this, _, window, cx| {
                                    this.select_note(NoteKind::Suggestion(s), cx);
                                    this.start_edit(window, cx)
                                }),
                            ),
                        )
                    })
                    .child(
                        button(
                            ("rv-dismiss", ix),
                            gitpoulpi_i18n::msg::review_ai::DISMISS.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select_note(NoteKind::Suggestion(s), cx);
                            this.dismiss_suggestion(cx)
                        })),
                    ),
            )
            .into_any_element()
    }
}

/// `line 12`, the chips (resolved, outdated) and nothing else: the head of a thread.
fn thread_head(t: &ReviewThread, note: Note, skin: &Skin) -> AnyElement {
    let range = match t.start_line {
        Some(s) if Some(s) != t.line => format!("{s}-{}", t.line.unwrap_or(note.line)),
        _ => note.line.to_string(),
    };
    h_flex()
        .gap(zpx(8.0))
        .items_center()
        .child(
            div()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.text)
                .child(SharedString::from(format!("{}:{range}", clean(&t.path)))),
        )
        .when(t.resolved, |d| {
            d.child(
                div()
                    .text_xs()
                    .text_color(skin.local)
                    .child(msg::CHIP_RESOLVED.get()),
            )
        })
        .when(t.outdated, |d| {
            d.child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::CHIP_OUTDATED.get()),
            )
        })
        .into_any_element()
}
