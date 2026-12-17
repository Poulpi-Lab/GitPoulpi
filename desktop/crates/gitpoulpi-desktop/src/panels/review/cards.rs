//! The notes under a file's diff: a code thread of the host (its comments, Reply, Resolve or Reopen,
//! fold), a pending comment (Edit, Delete) and a suggestion of the draft (Accept, Edit, Dismiss). A click
//! selects a card and shows its line in the diff; every button is also a key and a palette row.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg::review_view as msg;
use gitpoulpi_link::review_model::Sev;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use super::model::{self, Note, NoteKind};
use super::ReviewView;
use crate::panels::item::cards::clean;
use crate::panels::item::render::button;
use crate::theme::Skin;
use crate::util::select_text;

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

    /// Whether the note hangs under its line: it has one and the rows shown carry it (the terminal UI
    /// places a note after the first row that has its line, and lists the others after the hunks).
    fn is_placed(&self, n: &Note, cx: &gpui_kit::App) -> bool {
        !Self::is_outdated(n)
            && !self.is_file_level(n)
            && n.line > 0
            && self.diff.read(cx).shows_line(n.side, n.line)
    }

    /// The notes that sit under a line of the diff, with their place in the file's notes.
    pub(super) fn placed_notes(&self, notes: &[Note], cx: &gpui_kit::App) -> Vec<(usize, Note)> {
        notes
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| self.is_placed(n, cx))
            .collect()
    }

    /// The terminal's `trailing` rows of the diff: the "outside the lines shown" heading with the threads
    /// and pending comments that have no line in it, then the "whole file" heading with the suggestions
    /// that have no place.
    pub(super) fn loose_items(&self, notes: &[Note], cx: &gpui_kit::App) -> Vec<Loose> {
        let mut out = Vec::new();
        let loose: Vec<_> = notes
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, n)| !self.is_placed(n, cx))
            .collect();
        let outdated: Vec<_> = loose
            .iter()
            .copied()
            .filter(|(_, n)| !matches!(n.kind, NoteKind::Suggestion(_)))
            .collect();
        if !outdated.is_empty() {
            out.push(Loose::Heading(
                "rv-outdated-heading",
                msg::OUTDATED_HEADING.get(),
            ));
            out.extend(outdated.into_iter().map(|(i, n)| Loose::Note(i, n)));
        }
        let whole: Vec<_> = loose
            .into_iter()
            .filter(|(_, n)| matches!(n.kind, NoteKind::Suggestion(_)))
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

    /// Hangs the notes that sit on a line under it in the diff pane's own rows (the terminal's annotation
    /// rows).
    pub(super) fn sync_inline(&self, notes: &[Note], cx: &mut Context<Self>) {
        let placed = self.placed_notes(notes, cx);
        let me = cx.weak_entity();
        let inline = (!placed.is_empty()).then(|| crate::panels::diff::InlineNotes {
            anchors: placed.iter().map(|(_, n)| (n.side, n.line)).collect(),
            render: std::rc::Rc::new(move |k, _window, cx| {
                me.update(cx, |this, cx| this.inline_row(k, cx))
                    .unwrap_or_else(|_| div().into_any_element())
            }),
        });
        self.diff.update(cx, |d, cx| d.set_inline(inline, cx));
    }

    /// Hands the diff pane the loose notes as rows after its hunks (when their number or the closure
    /// changed; a repaint alone leaves the pane alone).
    pub(super) fn sync_trailer(&self, notes: &[Note], cx: &mut Context<Self>) {
        let count = self.loose_items(notes, cx).len();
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

    /// The card of the `k`th note that hangs under a line, in the diff's list.
    fn inline_row(&self, k: usize, cx: &mut Context<Self>) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let notes = self.notes(cx);
        let inner = match self.placed_notes(&notes, cx).get(k) {
            Some((ix, note)) => self.note_card(*ix, *note, &skin, cx),
            None => div().into_any_element(),
        };
        div()
            .w_full()
            .px(zpx(8.0))
            .py(zpx(3.0))
            .child(inner)
            .into_any_element()
    }

    /// Row `k` after the diff's last line: a heading or the card of a loose note.
    fn loose_row(&self, k: usize, cx: &mut Context<Self>) -> AnyElement {
        let skin = cx.global::<Skin>().clone();
        let notes = self.notes(cx);
        let items = self.loose_items(&notes, cx);
        let inner = match items.get(k) {
            Some(Loose::Heading(id, text)) => div()
                .id(*id)
                .debug_selector(move || (*id).to_string())
                .pt(zpx(6.0))
                .text_xs()
                .font_weight(FontWeight::BOLD)
                .text_color(heading_color(&skin))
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

    /// A note's band under its line, as the terminal's diff pane draws it (`review_view/diffpane.rs`): no
    /// frame, the selection's background when it is the selected note.
    fn card_frame(
        &self,
        id: (&'static str, usize),
        note: Note,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Stateful<gpui_kit::Div> {
        let selected = self.note == Some(note.kind);
        let kind = note.kind;
        let selector = format!("rv-note-{}", id.1);
        v_flex()
            .id(id)
            .debug_selector(move || selector.clone())
            .px(zpx(8.0))
            .py(zpx(2.0))
            .when(selected, |d| d.bg(skin.selection))
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, window, cx| {
                if !select_text::dragged(window, cx) {
                    this.select_note(kind, cx)
                }
            }))
    }

    /// The head row of a band: its words at the left, its buttons at the right.
    fn band_head(left: Vec<AnyElement>, buttons: Vec<AnyElement>) -> AnyElement {
        h_flex()
            .gap(zpx(6.0))
            .items_center()
            .min_h(zpx(22.0))
            .children(left)
            .child(div().flex_1())
            .children(buttons)
            .into_any_element()
    }

    /// The text of a band, line by line after its bar (`│` for a thread or a pending comment, `┊` for a
    /// suggestion), as the host wrote it.
    #[allow(clippy::too_many_arguments)]
    fn band_body(
        ix: usize,
        key: &str,
        order: u64,
        text: &str,
        bar: &'static str,
        bar_color: gpui_kit::Hsla,
        italic: bool,
        skin: &Skin,
    ) -> AnyElement {
        let mut col = v_flex();
        for (n, line) in clean(text).lines().enumerate() {
            col = col.child(
                h_flex()
                    .gap(zpx(6.0))
                    .child(div().flex_none().text_sm().text_color(bar_color).child(bar))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .text_color(skin.text)
                            .when(italic, |d| d.italic())
                            .child(
                                select_text::line(
                                    format!("rv-note-text-{ix}-{key}-{n}"),
                                    line.to_string(),
                                )
                                .order(order + n as u64),
                            ),
                    ),
            );
        }
        col.into_any_element()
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
        let Some(first) = thread.comments.first() else {
            return div().into_any_element();
        };
        let folded = self.is_folded(&thread.id);
        let resolved = thread.resolved;
        let can_resolve = thread.resolvable
            && self
                .loaded
                .as_ref()
                .is_some_and(|l| l.host.detail.capabilities.resolve);
        // Folded, the head is the first comment's author and the start of its text (`thread_rows`).
        let head = if folded {
            format!(
                "{}: {}",
                clean(&first.author),
                clean(first.body.lines().next().unwrap_or(""))
            )
        } else {
            who(&first.author, &first.created_at)
        };
        let mut left = vec![
            div()
                .id(("rv-fold", ix))
                .debug_selector(move || format!("rv-fold-{ix}"))
                .flex_none()
                .text_sm()
                .text_color(skin.accent)
                .child(if folded { "\u{25B8}" } else { "\u{25BE}" })
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select_note(NoteKind::Thread(t), cx);
                    this.toggle_fold(cx)
                }))
                .into_any_element(),
            div()
                .min_w_0()
                .truncate()
                .text_sm()
                .font_weight(FontWeight::BOLD)
                .text_color(skin.text)
                .child(
                    select_text::line(format!("rv-note-text-{ix}-head"), head)
                        .order(ix as u64 * 1000),
                )
                .into_any_element(),
        ];
        for (on, word, bg) in [
            (thread.resolved, msg::CHIP_RESOLVED.get(), skin.success),
            (thread.outdated, msg::CHIP_OUTDATED.get(), skin.warning),
        ] {
            if on {
                left.push(
                    div()
                        .px(zpx(4.0))
                        .text_xs()
                        .bg(bg)
                        .text_color(skin.on_bright)
                        .child(word)
                        .into_any_element(),
                );
            }
        }
        let mut buttons = vec![button(("rv-reply", ix), msg::REPLY.get().to_string(), skin)
            .debug_selector(move || format!("rv-reply-{ix}"))
            .on_click(cx.listener(move |this, _, window, cx| {
                cx.stop_propagation();
                this.select_note(NoteKind::Thread(t), cx);
                this.start_reply(window, cx)
            }))
            .into_any_element()];
        if can_resolve {
            buttons.push(
                button(
                    ("rv-resolve", ix),
                    if resolved {
                        msg::REOPEN.get().to_string()
                    } else {
                        msg::RESOLVE.get().to_string()
                    },
                    skin,
                )
                .debug_selector(move || format!("rv-resolve-{ix}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select_note(NoteKind::Thread(t), cx);
                    this.toggle_resolve(cx)
                }))
                .into_any_element(),
            );
        }
        let mut card = self
            .card_frame(("rv-thread", ix), note, skin, cx)
            .child(Self::band_head(left, buttons));
        if !folded {
            for (i, c) in thread.comments.iter().enumerate() {
                let order = ix as u64 * 1000 + i as u64 * 100 + 1;
                if i > 0 {
                    // A later comment's author and date, bold and muted after the bar.
                    card = card.child(
                        h_flex()
                            .gap(zpx(6.0))
                            .child(div().text_sm().text_color(skin.border).child("\u{2502}"))
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::BOLD)
                                    .text_color(skin.muted)
                                    .child(
                                        select_text::line(
                                            format!("rv-note-text-{ix}-{i}-who"),
                                            who(&c.author, &c.created_at),
                                        )
                                        .order(order),
                                    ),
                            ),
                    );
                }
                card = card.child(Self::band_body(
                    ix,
                    &i.to_string(),
                    order + 1,
                    &c.body,
                    "\u{2502}",
                    skin.border,
                    false,
                    skin,
                ));
            }
        }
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
        let left = vec![div()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(skin.warning)
            .child(
                select_text::line(
                    format!("rv-note-text-{ix}-head"),
                    format!("\u{25CF} {}", msg::pending_head(model::range_label(c))),
                )
                .order(ix as u64 * 1000),
            )
            .into_any_element()];
        let buttons = vec![
            button(("rv-pedit", ix), msg::EDIT.get().to_string(), skin)
                .debug_selector(move || format!("rv-pedit-{ix}"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.select_note(NoteKind::Pending(p), cx);
                    this.start_edit(window, cx)
                }))
                .into_any_element(),
            button(("rv-pdelete", ix), msg::DELETE.get().to_string(), skin)
                .debug_selector(move || format!("rv-pdelete-{ix}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select_note(NoteKind::Pending(p), cx);
                    this.delete_pending(cx)
                }))
                .into_any_element(),
        ];
        self.card_frame(("rv-pending", ix), note, skin, cx)
            .child(Self::band_head(left, buttons))
            .child(Self::band_body(
                ix,
                "body",
                ix as u64 * 1000 + 1,
                &c.body,
                "\u{2502}",
                skin.warning,
                false,
                skin,
            ))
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
        use gitpoulpi_i18n::msg::review_ai as ai;
        let Some(item) = self.ai.items.get(s) else {
            return div().into_any_element();
        };
        let (sev, color) = match item.severity {
            Sev::Issue => (ai::SEV_ISSUE.get(), skin.danger),
            Sev::Warning => (ai::SEV_WARNING.get(), skin.warning),
            Sev::Info => (ai::SEV_INFO.get(), skin.info),
        };
        // `<severity> - line <range>` / `- about line <n>` / the severity alone (`ghost_rows`).
        let head = match (item.anchored, item.place) {
            (true, Some(place)) => {
                let range = place
                    .start_line
                    .filter(|s| *s != place.line)
                    .map_or_else(|| place.line.to_string(), |s| format!("{s}-{}", place.line));
                ai::ghost_head(sev, &range)
            }
            _ if item.line > 0 => ai::ghost_head_about(sev, u64::from(item.line)),
            _ => sev.to_string(),
        };
        let placed = item.place.is_some();
        let left = vec![div()
            .text_sm()
            .font_weight(FontWeight::BOLD)
            .text_color(color)
            .child(
                select_text::line(
                    format!("rv-note-text-{ix}-head"),
                    format!("\u{2726} {head}"),
                )
                .order(ix as u64 * 1000),
            )
            .into_any_element()];
        let mut buttons = Vec::new();
        if placed {
            buttons.push(
                button(("rv-accept", ix), ai::ACCEPT.get().to_string(), skin)
                    .debug_selector(move || format!("rv-accept-{ix}"))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        this.select_note(NoteKind::Suggestion(s), cx);
                        this.accept_suggestion(cx)
                    }))
                    .into_any_element(),
            );
            buttons.push(
                button(("rv-sedit", ix), ai::EDIT_ACCEPT.get().to_string(), skin)
                    .debug_selector(move || format!("rv-sedit-{ix}"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.select_note(NoteKind::Suggestion(s), cx);
                        this.start_edit(window, cx)
                    }))
                    .into_any_element(),
            );
        }
        buttons.push(
            button(("rv-dismiss", ix), ai::DISMISS.get().to_string(), skin)
                .debug_selector(move || format!("rv-dismiss-{ix}"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.select_note(NoteKind::Suggestion(s), cx);
                    this.dismiss_suggestion(cx)
                }))
                .into_any_element(),
        );
        self.card_frame(("rv-suggest", ix), note, skin, cx)
            .child(Self::band_head(left, buttons))
            .child(Self::band_body(
                ix,
                "body",
                ix as u64 * 1000 + 1,
                &item.body,
                "\u{250A}",
                skin.ai,
                true,
                skin,
            ))
            .into_any_element()
    }
}

/// `author · date` (the date's day only), the head of a thread band (`diffrows::who`).
fn who(author: &str, created: &str) -> String {
    let created = clean(created);
    let date = created.get(..10).unwrap_or(&created);
    if date.is_empty() {
        clean(author)
    } else {
        format!("{} \u{b7} {date}", clean(author))
    }
}

/// The colour of the diff's trailing headings ("Comments outside the lines shown", "On the whole file"):
/// the terminal UI's heading rows, bold in the warning colour (`review_view/diffpane.rs`).
pub fn heading_color(skin: &Skin) -> gpui_kit::Hsla {
    skin.warning
}
