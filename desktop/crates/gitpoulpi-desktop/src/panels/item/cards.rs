//! The timeline cards of the item view: a comment (with its Reply, Quote, Edit, Delete and Links buttons
//! on its head row when selected), a review, a code thread and an event line, and the small text helpers they share.

use crate::zoom::zpx;
use gitpoulpi_hosting::conversation::{Comment, Event, EventKind, TimelineEntry};
use gitpoulpi_hosting::ReviewState;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{h_flex, text::TextView, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    SharedString, StatefulInteractiveElement as _, Styled as _,
};

use gitpoulpi_hosting::conversation::Markup;
use gitpoulpi_link::conversation_tasks::TaskOwner;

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

/// An entry's head as the terminal UI draws it (`conversation_ui/paint.rs`): the author bold in the text
/// colour, then the rest plain and dim, then "new" bold in the accent when the entry is unread. `sel` names
/// the author part for the window tests.
pub(super) fn entry_head(
    sel: String,
    unread: bool,
    author: String,
    rest: String,
    skin: &Skin,
) -> gpui_kit::Div {
    let tag = format!("{sel}-new");
    h_flex()
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_xs()
        .text_color(skin.muted)
        .child(
            crate::weight::set(div(), sel, true)
                .flex_none()
                .text_color(skin.text)
                .child(SharedString::from(author)),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(SharedString::from(rest.trim_end().to_string())),
        )
        .when(unread, |d| d.child(new_tag(tag, skin)))
}

/// The terminal UI's unread tag (`conversation_ui/paint.rs`): "new" bold in the accent after the head.
fn new_tag(sel: String, skin: &Skin) -> gpui_kit::Div {
    crate::weight::set(div(), sel, true)
        .flex_none()
        .ml(zpx(12.0))
        .text_color(skin.accent)
        .child(SharedString::from(msg::conversation_ui::NEW.get()))
}

/// The terminal UI's unread bar: "▌" in the accent down the left edge of every row of an unread entry.
pub(super) fn unread_bar(ix: usize, el: AnyElement, skin: &Skin) -> AnyElement {
    div()
        .relative()
        .child(el)
        .child(
            div()
                .debug_selector(move || format!("item-unread-bar-{ix}"))
                .absolute()
                .left_0()
                .top_0()
                .bottom_0()
                .w(zpx(4.0))
                .bg(skin.accent),
        )
        .into_any_element()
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
        // In a thread the tag is on the thread's head row, as the terminal UI's.
        let unread = sub == 0 && self.is_unread_at(ix);
        let rest = format!("  {}  {}", when(&c.created_at), tags.join(" \u{00B7} "));
        let head = entry_head(
            format!("item-entry-author-{}", ix * 100 + sub),
            unread,
            clean(&c.author.display),
            rest,
            skin,
        );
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
                h_flex()
                    .items_center()
                    .gap(zpx(6.0))
                    .child(head)
                    .when(selected, |d| {
                        d.children(self.entry_buttons(ix * 100 + sub, c, skin, cx))
                    }),
            )
            .child(
                crate::util::select_text::conversation(div())
                    .debug_selector(move || format!("item-body-text-{ix}-{sub}"))
                    .children(self.markdown_with_diagrams(
                        &format!("item-body-{ix}-{sub}"),
                        ix * 100 + sub,
                        &c.body,
                        Some((
                            TaskOwner::Comment {
                                id: c.id.clone(),
                                can_edit: c.can_edit,
                            },
                            Some(ix),
                        )),
                        skin,
                        cx,
                    )),
            )
            .into_any_element()
    }

    /// The buttons of the selected comment, right-aligned on its head row as the terminal UI paints them
    /// (`conversation_ui/paint.rs` `paint_buttons`): Reply (grayed when it cannot be answered), Quote for an
    /// answer in a discussion, Edit and Delete only for a comment that can be, Links when it has some.
    pub(super) fn entry_buttons(
        &self,
        key: usize,
        c: &Comment,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        use msg::conversation_ui as m;
        let avail = self.avail(cx);
        let chip = |id: &'static str, label: String, enabled: bool| {
            let b = button((id, key), label, skin).debug_selector(move || id.to_string());
            if enabled {
                b
            } else {
                b.opacity(0.5).cursor_default()
            }
        };
        let mut out = vec![chip(
            "item-reply",
            m::BTN_REPLY.get().to_string(),
            avail.reply.is_none(),
        )
        .on_click(cx.listener(|this, _, window, cx| this.start_reply(false, window, cx)))
        .into_any_element()];
        if self.caps.as_ref().is_some_and(|k| k.comment) && c.discussion_id.is_some() {
            out.push(
                chip(
                    "item-quote",
                    m::BTN_QUOTE.get().to_string(),
                    avail.quote.is_none(),
                )
                .on_click(cx.listener(|this, _, window, cx| this.start_reply(true, window, cx)))
                .into_any_element(),
            );
        }
        if avail.edit.is_none() {
            out.push(
                chip("item-edit", m::BTN_EDIT.get().to_string(), !self.sending)
                    .on_click(cx.listener(|this, _, window, cx| this.start_edit(window, cx)))
                    .into_any_element(),
            );
        }
        if avail.delete.is_none() {
            out.push(
                chip(
                    "item-delete",
                    m::BTN_DELETE.get().to_string(),
                    !self.sending,
                )
                .on_click(cx.listener(|this, _, window, cx| this.delete_selected(window, cx)))
                .into_any_element(),
            );
        }
        if avail.has_links {
            out.push(
                chip("item-links", m::BTN_LINKS.get().to_string(), true)
                    .on_click(cx.listener(|this, _, window, cx| this.open_links(window, cx)))
                    .into_any_element(),
            );
        }
        out
    }

    /// A text's Markdown with "Open diagram" right under each of its Mermaid blocks, whether or not the
    /// entry is selected (the terminal's `md_render` puts the button on the line after the block): the text
    /// is cut after each block, so the paragraphs that follow come under the button.
    ///
    /// `tasks` names whose text it is (and the entry, `None` for the description): its task boxes answer a
    /// click (the tick, or the reason it cannot be), and a text whose boxes cannot be ticked says why under
    /// it (`tasks.rs`).
    pub(super) fn markdown_with_diagrams(
        &self,
        id: &str,
        key: usize,
        body: &Markup,
        tasks: Option<(TaskOwner, Option<usize>)>,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let text = body.text.as_str();
        let mut out = Vec::new();
        // The boxes of the parts before this one: box N of the text is box N - before of its part.
        let mut before = 0;
        let me = cx.entity().downgrade();
        for (n, (part, diagram)) in split_at_diagrams(text).into_iter().enumerate() {
            if !part.trim().is_empty() {
                let source = crate::util::md_alerts::labelled(&part).into_owned();
                let boxes = gitpoulpi_core::task_list::items(&source);
                let mut view = TextView::markdown(
                    SharedString::from(if n == 0 {
                        id.to_string()
                    } else {
                        format!("{id}-{n}")
                    }),
                    source,
                )
                .selectable(true);
                if let (Some((owner, entry)), false) = (&tasks, boxes.is_empty()) {
                    let (owner, entry, me, offset) = (owner.clone(), *entry, me.clone(), before);
                    let markers: Vec<usize> = boxes.iter().map(|b| b.marker.start).collect();
                    view = view.on_task_toggle(move |event, _, cx| {
                        // The clicked box by where its `[ ]` is in the part's text.
                        let Some(local) = markers
                            .iter()
                            .position(|m| *m == event.marker_range().start)
                        else {
                            return;
                        };
                        let owner = owner.clone();
                        let _ = me.update(cx, |this, cx| {
                            this.click_task(entry, owner, offset + local, cx)
                        });
                    });
                }
                before += boxes.len();
                out.push(view.into_any_element());
            }
            if let Some(source) = diagram {
                out.push(
                    div()
                        .flex()
                        .pb(zpx(6.0))
                        .child(
                            button(
                                ("item-diagram", key * 10 + n),
                                msg::item_view::OPEN_DIAGRAM.get().to_string(),
                                skin,
                            )
                            .debug_selector(move || format!("item-diagram-{key}-{n}"))
                            .bg(skin.accent)
                            .text_color(skin.on_accent)
                            .on_click(cx.listener(
                                move |_, _, window, cx| {
                                    super::extras::show_diagram(source.clone(), window, cx)
                                },
                            )),
                        )
                        .into_any_element(),
                );
            }
        }
        // A text whose boxes cannot be ticked says why (a write on its way out is no reason to show).
        if let Some((owner, _)) = &tasks {
            let why = (before > 0)
                .then(|| self.task_reason(owner, body))
                .flatten()
                .filter(|w| *w != msg::item_view::WHY_SENDING.get());
            if let Some(why) = why {
                out.push(
                    div()
                        .debug_selector(move || format!("item-task-reason-{key}"))
                        .text_xs()
                        .italic()
                        .text_color(skin.muted)
                        .child(SharedString::from(why))
                        .into_any_element(),
                );
            }
        }
        out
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
                .child(entry_head(
                    format!("item-entry-author-{}", ix * 100),
                    self.is_unread_at(ix),
                    clean(&r.author.display),
                    format!("  {}  {}", review_word(r.state), when(&r.submitted_at)),
                    skin,
                ))
                .when(!r.body.text.trim().is_empty(), |d| {
                    d.child(
                        crate::util::select_text::conversation(div()).child(
                            TextView::markdown(
                                SharedString::from(format!("item-review-{ix}")),
                                crate::util::md_alerts::labelled(&r.body.text).into_owned(),
                            )
                            .selectable(true),
                        ),
                    )
                })
                .into_any_element(),
            TimelineEntry::Thread(t) => {
                use msg::conversation_ui as m;
                // The terminal's `paint_thread_head`: "Thread" in the accent, the place (a link to the code in
                // the review's Overview), "resolved" in green, "unresolved" (only for a thread the host can
                // resolve) in the warning colour, "outdated" muted.
                let state = if t.resolved {
                    Some((m::RESOLVED.get(), skin.success))
                } else if t.resolvable {
                    Some((m::UNRESOLVED.get(), skin.warning))
                } else {
                    None
                };
                let place = match t.line {
                    Some(l) => format!("{}:{l}", t.path),
                    None => t.path.clone(),
                };
                let link = self.embedded && !t.path.is_empty();
                let accent = skin.accent;
                let mut place_el = div()
                    .id(("item-thread-place", ix))
                    .debug_selector(move || format!("item-thread-place-{ix}"))
                    .child(SharedString::from(place));
                place_el = if link {
                    place_el
                        .text_color(accent)
                        .underline()
                        .cursor_pointer()
                        .hover(|d| d.font_weight(gpui_kit::FontWeight::BOLD))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.select(ix, cx);
                            this.open_code(cx);
                        }))
                } else {
                    place_el.text_color(skin.text)
                };
                let mut col = v_flex()
                    .id(("item-entry", ix * 100))
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        h_flex()
                            .px(zpx(10.0))
                            .py(zpx(4.0))
                            .gap(zpx(8.0))
                            .text_xs()
                            .child(
                                div()
                                    .text_color(accent)
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .child(SharedString::from(m::THREAD.get())),
                            )
                            .child(place_el)
                            .when_some(state, |d, (word, color)| {
                                d.child(
                                    div()
                                        .debug_selector(move || format!("item-thread-state-{ix}"))
                                        .text_color(color)
                                        .child(SharedString::from(word)),
                                )
                            })
                            .when(t.outdated, |d| {
                                d.child(
                                    div()
                                        .text_color(skin.muted)
                                        .child(SharedString::from(m::OUTDATED.get())),
                                )
                            })
                            .when(self.is_unread_at(ix), |d| {
                                d.child(new_tag(format!("item-thread-{ix}-new"), skin))
                            }),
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
            .flex()
            .whitespace_nowrap()
            .child(SharedString::from(format!(
                "{who} {}  {}",
                event_label(&e.kind),
                when(&e.at)
            )))
            .when(self.is_unread_at(ix), |d| {
                d.child(new_tag(format!("item-event-{ix}-new"), skin))
            })
            .into_any_element()
    }
}

/// The text cut after each Mermaid block (the same fences `extras::links_of` finds): each part with the
/// block's source when it ends on one.
pub(super) fn split_at_diagrams(text: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
    let mut part = String::new();
    let mut fence: Option<Vec<&str>> = None;
    for line in text.split_inclusive('\n') {
        part.push_str(line);
        let trimmed = line.trim_start();
        if let Some(lines) = fence.as_mut() {
            if trimmed.starts_with("```") {
                let source = lines.join("").trim_end_matches('\n').to_string();
                out.push((std::mem::take(&mut part), Some(source)));
                fence = None;
            } else {
                lines.push(line);
            }
        } else if trimmed.starts_with("```mermaid") {
            fence = Some(Vec::new());
        }
    }
    if !part.is_empty() || out.is_empty() {
        out.push((part, None));
    }
    out
}

#[cfg(test)]
mod split_tests {
    use super::split_at_diagrams;

    #[test]
    fn the_text_is_cut_right_after_each_diagram() {
        let parts = split_at_diagrams("Intro\n```mermaid\ngraph TD\nA-->B\n```\nAfter.\n");
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].0, "Intro\n```mermaid\ngraph TD\nA-->B\n```\n");
        assert_eq!(parts[0].1.as_deref(), Some("graph TD\nA-->B"));
        assert_eq!(parts[1], ("After.\n".to_string(), None));
        assert_eq!(
            split_at_diagrams("plain"),
            vec![("plain".to_string(), None)]
        );
    }
}
