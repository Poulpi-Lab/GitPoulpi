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

/// What the diff's own row list carries after the hunks.
pub(super) enum Loose {
    /// A heading line (its test id and its words).
    Heading(&'static str, &'static str),
    /// The card of note `n` (its place in the file's notes).
    Note(usize, Note),
}

impl ReviewView {
    /// A thread the host has no line for (outdated) is listed after the hunks under its heading.
    fn is_outdated(n: &Note) -> bool {
        matches!(n.kind, NoteKind::Thread(_)) && n.line == 0
    }

    /// A suggestion about the whole file (no place in the diff).
    fn is_file_level(&self, n: &Note) -> bool {
        match n.kind {
            NoteKind::Suggestion(s) => self.ai.items.get(s).is_some_and(|i| i.place.is_none()),
            _ => false,
        }
    }

    /// The notes that sit on a line of the diff (shown in the panel under it).
    pub(super) fn anchored_notes(&self, notes: &[Note]) -> Vec<(usize, Note)> {
        notes
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| !Self::is_outdated(n) && !self.is_file_level(n))
            .collect()
    }

    /// The terminal's `trailing` rows of the diff: the "outside the lines shown" heading with the threads
    /// that have no line, then the "whole file" heading with the suggestions that have no place.
    pub(super) fn loose_items(&self, notes: &[Note]) -> Vec<Loose> {
        let mut out = Vec::new();
        let outdated: Vec<_> = notes
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| Self::is_outdated(n))
            .collect();
        if !outdated.is_empty() {
            out.push(Loose::Heading(
                "rv-outdated-heading",
                msg::OUTDATED_HEADING.get(),
            ));
            out.extend(outdated.into_iter().map(|(i, n)| Loose::Note(i, n)));
        }
        let whole: Vec<_> = notes
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| self.is_file_level(n))
            .collect();
        if !whole.is_empty() {
            out.push(Loose::Heading(
                "rv-file-level-heading",
                gitpoulpi_i18n::msg::review_ai::FILE_LEVEL_HEADING.get(),
            ));
            out.extend(whole.into_iter().map(|(i, n)| Loose::Note(i, n)));
        }
        out
    }

    /// Hands the diff pane the loose notes as rows after its hunks (when their number or the closure
    /// changed; a repaint alone leaves the pane alone).
    pub(super) fn sync_trailer(&self, cx: &mut Context<Self>) {
        let notes = self.notes(cx);
        let count = self.loose_items(&notes).len();
        let me = cx.weak_entity();
        let trailer = (count > 0).then(|| crate::panels::diff::Trailer {
            count,
            render: std::rc::Rc::new(move |k, _window, cx| {
                me.update(cx, |this, cx| this.loose_row(k, cx))
                    .unwrap_or_else(|_| div().into_any_element())
            }),
        });
        let had = self.diff.read(cx).trailer_count();
        if had != count || count > 0 {
            self.diff.update(cx, |d, cx| d.set_trailer(trailer, cx));
        }
    }

    /// Row `k` after the diff's last line: a heading or the card of a loose note.
    fn loose_row(&self, k: usize, cx: &mut Context<Self>) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let notes = self.notes(cx);
        let items = self.loose_items(&notes);
        let inner = match items.get(k) {
            Some(Loose::Heading(id, text)) => div()
                .id(*id)
                .debug_selector(move || (*id).to_string())
                .pt(zpx(6.0))
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(skin.muted)
                .child(SharedString::from(text.to_string()))
                .into_any_element(),
            Some(Loose::Note(ix, note)) => self.note_card(*ix, *note, &skin, cx),
            None => div().into_any_element(),
        };
        div()
            .w_full()
            .px(zpx(8.0))
            .py(zpx(3.0))
            .child(inner)
            .into_any_element()
    }

    fn note_card(&self, ix: usize, note: Note, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        match note.kind {
            NoteKind::Thread(t) => self.thread_card(ix, t, note, skin, cx),
            NoteKind::Pending(p) => self.pending_card(ix, p, note, skin, cx),
            NoteKind::Suggestion(s) => self.suggestion_card(ix, s, note, skin, cx),
        }
    }

    /// The panel under the diff: one card per note that sits on a line of the file, by line.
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
        for (ix, note) in self.anchored_notes(notes) {
            col = col.child(self.note_card(ix, note, skin, cx));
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
