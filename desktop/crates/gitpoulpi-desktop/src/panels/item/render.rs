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
    Back, Browser, Close, Code, CopyLink, Delete, Diagram, Down, Edit, Events, ItemView, Links,
    NewComment, NextTask, NextUnread, Older, Phase, Quote, Refresh, Reply, ToggleTask, Up, CONTEXT,
};
use crate::theme::Skin;

fn checks_word(checks: Option<ChecksState>) -> Option<&'static str> {
    match checks? {
        ChecksState::Passing => Some("\u{2713}"),
        ChecksState::Failing => Some("\u{2717}"),
        ChecksState::Pending => Some("\u{2026}"),
    }
}

/// The host's markup, as the composer footer names it (the terminal's `flavor_name`). Product names are
/// not translated.
fn flavor_name(flavor: gitpoulpi_hosting::conversation::MarkupFlavor) -> &'static str {
    use gitpoulpi_hosting::conversation::MarkupFlavor as F;
    match flavor {
        F::Gfm => "Markdown (GitHub)", // i18n-english: the markup language's own name
        F::GitlabMd => "Markdown (GitLab)", // i18n-english: the markup language's own name
        F::GiteaMd => "Markdown (Gitea)", // i18n-english: the markup language's own name
        F::AzureMd => "Markdown (Azure DevOps)", // i18n-english: the markup language's own name
        F::BitbucketMd => "Markdown (Bitbucket)", // i18n-english: the markup language's own name
        F::YoutrackMd => "Markdown (YouTrack)", // i18n-english: the markup language's own name
        F::TrelloMd => "Markdown (Trello)", // i18n-english: the markup language's own name
        F::ObsidianMd => "Markdown (Obsidian)", // i18n-english: the markup language's own name
        F::CommonMark => "Markdown",   // i18n-english
        F::JiraWiki => "Jira wiki markup", // i18n-english: the markup language's own name
        F::Textile => "Textile",       // i18n-english
        F::Html => "HTML",             // i18n-english
        F::PlainText => msg::item_view::FLAVOR_PLAIN_TEXT.get(),
    }
}

/// A small button, as the terminal UI's `dialog_kit::button`: a filled cell with no frame, a hand cursor and
/// a lighter fill under the pointer, `label`.
pub(crate) fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    lit_button(id, label, false, skin)
}

/// A button that is `lit` sits on the accent and keeps it under the pointer (a lit page or mode, as the
/// terminal's lit tab); the others are [`button`]s.
pub(crate) fn lit_button(
    id: impl Into<gpui_kit::ElementId>,
    label: String,
    lit: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let hover = if lit { skin.accent } else { skin.button_hover };
    let id: gpui_kit::ElementId = id.into();
    let name = id.clone();
    let el = div()
        .id(id)
        // Tests find a button by its id.
        .debug_selector(move || name.to_string())
        .flex_none()
        .px(zpx(8.0))
        .h(zpx(24.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .bg(skin.button)
        .text_xs()
        .text_color(skin.on_button)
        .cursor_pointer()
        .hover(move |d| d.bg(hover))
        .child(SharedString::from(label));
    if lit {
        crate::theme::primary_button(el, skin)
    } else {
        el
    }
}

/// "Posting as ..." for `id`: who a post would be made as, always shown (the terminal's `identity_line`).
pub(crate) fn identity_line(id: &gitpoulpi_hosting::conversation::PostingIdentity) -> String {
    use gitpoulpi_hosting::conversation::{IdentityKind, TokenSource};
    use msg::item_view as m;
    let name = clean(&id.display);
    match id.kind {
        IdentityKind::LocalAuthor => return m::writing_as_local(name),
        IdentityKind::AppBot if id.login.is_none() => {
            return m::POSTING_APP_BOT_UNKNOWN.get().to_string();
        }
        IdentityKind::AppBot => return m::posting_as_app_bot(name),
        IdentityKind::ProjectOrGroupBot if !name.is_empty() => {
            return m::posting_as_project_bot(name);
        }
        _ => {}
    }
    if name.is_empty() {
        return m::POSTING_UNKNOWN.get().to_string();
    }
    match id.source {
        TokenSource::RepoTokenCommand => m::posting_as_command(name),
        TokenSource::Profile { .. } => m::posting_as_profile(name),
    }
}

/// A button of the bar: the terminal's ` Label ` on the button fill, grayed when it cannot run.
fn bar_button(
    id: &'static str,
    label: String,
    enabled: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    let (bg, hover, fg, muted) = (skin.button, skin.button_hover, skin.on_button, skin.muted);
    div()
        .id(id)
        .debug_selector(move || id.to_string())
        .flex_none()
        .px(zpx(7.5))
        .h(zpx(24.0))
        .flex()
        .items_center()
        .bg(bg)
        .when(!enabled, move |d| d.text_color(muted))
        .when(enabled, move |d| {
            d.text_color(fg)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
        })
        .child(SharedString::from(label))
}

impl ItemView {
    /// The head, as the terminal's: the title line with its close cross, the info line (state chip, who
    /// opened it and when, the labels, the comment count), the bar (Back, Refresh, Browser, Show events) and
    /// the "Posting as" row.
    fn bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        use msg::item_view as m;
        let (reference, name) = match self.page.as_ref() {
            Some(p) => (&p.header.reference, &p.header.title),
            None => (&self.target.reference, &self.target.title),
        };
        let title = format!("{}  {}", clean(reference), clean(name));
        let (muted, text) = (skin.muted, skin.text);
        let title_line = h_flex()
            .flex_none()
            .h(zpx(28.0))
            .px(zpx(15.0))
            .items_center()
            .child(
                div()
                    .id("item-title")
                    .debug_selector(|| "item-title".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::BOLD)
                    .text_color(text)
                    .child(SharedString::from(title.trim().to_string())),
            )
            .child(
                div()
                    .id("item-close")
                    .debug_selector(|| "item-close".into())
                    .flex_none()
                    .px(zpx(6.0))
                    .text_color(muted)
                    .cursor_pointer()
                    .hover(move |d| d.text_color(text))
                    .child("\u{00d7}")
                    .on_click(cx.listener(|this, _, window, cx| this.request_close(window, cx))),
            );
        // The info line.
        let info = match self.page.as_ref().map(|p| &p.header) {
            Some(h) => {
                let (word, color) = if h.open {
                    (msg::hosting_ui::STATE_OPEN.get().to_string(), skin.local)
                } else if h.state_label == "merged" {
                    (msg::hosting_ui::STATE_MERGED.get().to_string(), skin.stash)
                } else if h.state_label == "closed" {
                    (msg::hosting_ui::STATE_CLOSED.get().to_string(), skin.danger)
                } else {
                    (clean(&h.state_label), muted)
                };
                let comments = self
                    .page
                    .as_ref()
                    .map(|p| {
                        p.entries
                            .iter()
                            .filter(|e| matches!(e, TimelineEntry::Comment(_)))
                            .count()
                    })
                    .unwrap_or(0) as u64;
                let mut line = m::opened_by(clean(&h.author.display), when(&h.created_at));
                if !h.labels.is_empty() {
                    line.push_str("   ");
                    line.push_str(&clean(&h.labels.join("  ")));
                }
                line.push_str("   ");
                line.push_str(&m::comments_n(comments));
                h_flex()
                    .gap(zpx(15.0))
                    .items_center()
                    .child(
                        div()
                            .font_weight(FontWeight::BOLD)
                            .text_color(color)
                            .child(SharedString::from(format!("\u{25CF} {word}"))),
                    )
                    .child(div().text_color(text).child(SharedString::from(line)))
                    .into_any_element()
            }
            None => div().into_any_element(),
        };
        let info_line = h_flex()
            .id("item-info")
            .debug_selector(|| "item-info".into())
            .flex_none()
            .h(zpx(24.0))
            .px(zpx(15.0))
            .items_center()
            .child(info)
            .when(self.loading_older, move |d| {
                d.child(div().flex_1())
                    .child(
                        div()
                            .text_color(skin.accent)
                            .child(SharedString::from(format!(
                                "\u{2026} {}",
                                m::REFRESHING.get()
                            ))),
                    )
            });
        // The bar: Back (grayed: no link was followed), Refresh, Browser, and the Show events checkbox
        // when the provider has events.
        let events = self.caps.as_ref().is_some_and(|c| c.events);
        let bar = h_flex()
            .flex_none()
            .h(zpx(26.0))
            .px(zpx(15.0))
            .gap(zpx(7.5))
            .items_center()
            .child(
                bar_button(
                    "item-back",
                    format!(" {} ", m::BTN_BACK.get()),
                    !self.stack.is_empty(),
                    skin,
                )
                .when(!self.stack.is_empty(), |d| {
                    d.on_click(cx.listener(|this, _, _, cx| this.back(cx)))
                }),
            )
            .child(
                bar_button(
                    "item-refresh",
                    format!(" {} ", m::BTN_REFRESH.get()),
                    true,
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
            .child(
                bar_button(
                    "item-browser",
                    format!(" {} ", m::BTN_BROWSER.get()),
                    true,
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.open_browser(cx))),
            )
            .when(events, |d| {
                d.child(
                    div()
                        .id("item-events")
                        .debug_selector(|| "item-events".into())
                        .flex_none()
                        .ml(zpx(7.5))
                        .text_color(text)
                        .cursor_pointer()
                        .child(SharedString::from(format!(
                            "{} {}",
                            if self.show_events { "[x]" } else { "[ ]" },
                            m::SHOW_EVENTS.get()
                        )))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_events(cx))),
                )
            });
        // The posting identity (or the read-only note).
        let who = match (self.caps.as_ref(), self.identity.as_ref()) {
            (Some(c), _) if !c.comment => m::READ_ONLY_NOTE.get().to_string(),
            (_, Some(id)) => identity_line(id),
            _ => String::new(),
        };
        let identity = div()
            .id("item-identity")
            .debug_selector(|| "item-identity".into())
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(15.0))
            .flex()
            .items_center()
            .text_color(muted)
            .child(SharedString::from(who));
        // Inside the review: the "Posting as" line only (the terminal's `render_embedded`).
        if self.embedded {
            return identity.into_any_element();
        }
        v_flex()
            .flex_none()
            .child(title_line)
            .child(info_line)
            .child(bar)
            .child(identity)
            .into_any_element()
    }

    /// The last row: what just happened, else the keys of the view (the terminal's order and words).
    fn footer(&self, skin: &Skin) -> AnyElement {
        use msg::item_view as m;
        let row = h_flex()
            .id("item-footer")
            .debug_selector(|| "item-footer".into())
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(15.0))
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap();
        if let Some(message) = &self.message {
            return row
                .text_color(skin.warning)
                .child(SharedString::from(clean(message)))
                .into_any_element();
        }
        let pairs = [
            ("\u{2191}\u{2193}".to_string(), m::HINT_MOVE.get()),
            ("r".to_string(), m::HINT_REPLY.get()),
            ("c".to_string(), m::HINT_COMMENT.get()),
            ("l".to_string(), m::HINT_LINKS.get()),
            ("n".to_string(), m::HINT_UNREAD.get()),
            ("o".to_string(), m::HINT_BROWSER.get()),
            ("Alt+Left".to_string(), m::HINT_BACK.get()),
            ("Esc".to_string(), m::HINT_CLOSE.get()),
        ];
        let (accent, muted) = (skin.accent, skin.muted);
        let mut row = row;
        for (i, (key, what)) in pairs.into_iter().enumerate() {
            let sep = if i == 0 { "" } else { " \u{00b7} " };
            row = row
                .child(div().text_color(muted).child(sep))
                .child(
                    div()
                        .text_color(accent)
                        .child(SharedString::from(format!("{key} "))),
                )
                .child(div().text_color(muted).child(what));
        }
        row.into_any_element()
    }

    /// A request's branches and checks, above the timeline (an issue has none).
    fn header(&self, skin: &Skin) -> Option<AnyElement> {
        let pr = self.request.as_ref()?;
        Some(
            div()
                .p(zpx(10.0))
                .border_b_1()
                .border_color(skin.border)
                .text_xs()
                .text_color(skin.muted)
                .child(SharedString::from(format!(
                    "{} \u{2192} {}  {}",
                    pr.source_branch,
                    pr.target_branch,
                    checks_word(pr.checks).unwrap_or("")
                )))
                .into_any_element(),
        )
    }

    /// The timeline's first entry, as the terminal UI draws it: "<author>  opened this  <date>", the
    /// description (or "No description."), "Open diagram" under its Mermaid blocks. It is the item selected
    /// when the conversation opens (the terminal's `sel: 0`): then it carries the selection's background
    /// and, right-aligned on its head row, Reply (a new comment quoting it) and Links when it has some.
    fn opening(&self, h: &ItemHeader, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let head = super::cards::entry_head(
            "item-opening-author".into(),
            false,
            clean(&h.author.display),
            format!(
                "  {}  {}",
                msg::item_view::OPENED_THIS.get(),
                when(&h.created_at)
            ),
            skin,
        );
        let selected = self.opening_selected();
        let links = selected && !self.selected_links().is_empty();
        v_flex()
            .id("item-opening")
            .debug_selector(|| "item-opening".into())
            .gap(zpx(4.0))
            .px(zpx(10.0))
            .py(zpx(6.0))
            .border_b_1()
            .border_color(skin.border)
            .cursor_pointer()
            .when(selected, |d| d.bg(skin.selection))
            .on_click(cx.listener(|this, _, window, cx| {
                if !crate::util::select_text::dragged(window, cx) {
                    this.select_opening(cx)
                }
            }))
            .child(
                h_flex()
                    .items_center()
                    .gap(zpx(6.0))
                    .child(head)
                    .when(selected, |d| {
                        d.child(
                            button(
                                "item-opening-reply",
                                msg::conversation_ui::BTN_REPLY.get().to_string(),
                                skin,
                            )
                            .debug_selector(|| "item-opening-reply".into())
                            .on_click(
                                cx.listener(|this, _, window, cx| {
                                    this.reply_to_opening(window, cx)
                                }),
                            ),
                        )
                    })
                    .when(links, |d| {
                        d.child(
                            button(
                                "item-opening-links",
                                msg::conversation_ui::BTN_LINKS.get().to_string(),
                                skin,
                            )
                            .debug_selector(|| "item-opening-links".into())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.open_links(window, cx)),
                            ),
                        )
                    }),
            )
            .child(if h.body.text.trim().is_empty() {
                div()
                    .text_sm()
                    .italic()
                    .text_color(skin.muted)
                    .child(msg::item_view::NO_DESCRIPTION.get())
                    .into_any_element()
            } else {
                crate::util::select_text::conversation(div())
                    .children(self.markdown_with_diagrams(
                        "item-description",
                        9_999_999,
                        &h.body,
                        Some((
                            gitpoulpi_link::conversation_tasks::TaskOwner::Description,
                            None,
                        )),
                        skin,
                        cx,
                    ))
                    .into_any_element()
            })
            .into_any_element()
    }

    /// The comment box, docked under the timeline as the terminal docks it: the rule with its title, the
    /// text, and a footer with the markup the host takes, the length against its limit, the internal-note
    /// switch, the modes, Cancel and Send (grayed with its reason). A host that takes no comments has no box;
    /// the "Posting as" row says why.
    fn composer_area(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let caps = self.caps.as_ref()?;
        if !caps.comment {
            return None;
        }
        let mode = self.compose.clone().unwrap_or(super::Compose::New);
        let title = match &mode {
            super::Compose::New => msg::item_view::NEW_COMMENT.get().to_string(),
            super::Compose::Reply { who, .. } => msg::item_view::composer_reply_title(clean(who)),
            super::Compose::Edit { .. } => msg::item_view::COMPOSER_EDIT_TITLE.get().to_string(),
        };
        let title = if self.sending {
            format!("{title} - {}", msg::item_view::SENDING.get())
        } else {
            title
        };
        let internal = caps.internal_notes && matches!(mode, super::Compose::New);
        let send_reason = self.avail(cx).send;
        let count = caps.max_body.map(|max| {
            let used = self.composer.read(cx).value().chars().count();
            (format!("{used} / {max}"), used > max)
        });
        let send_label = match &mode {
            super::Compose::New => msg::item_view::BTN_SEND.get().to_string(),
            super::Compose::Reply { .. } => msg::conversation_ui::BTN_REPLY.get().to_string(),
            super::Compose::Edit { .. } => msg::item_view::BTN_SAVE.get().to_string(),
        };
        let muted = skin.muted;
        let danger = skin.danger;
        Some(
            v_flex()
                .id("item-dock")
                .debug_selector(|| "item-dock".into())
                .flex_none()
                .gap(zpx(6.0))
                .p(zpx(8.0))
                .border_t_1()
                .border_color(skin.border)
                // Esc in the text goes back to the list and keeps the text (the terminal's
                // `composer_key`); a second Esc is the list's (close). The helper's panel keeps its own.
                .on_key_down(
                    cx.listener(|this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                        let ks = &ev.keystroke;
                        if ks.key == "escape"
                            && !ks.modifiers.modified()
                            && !this.ai_focused(window, cx)
                        {
                            this.focus.focus(window, cx);
                            cx.stop_propagation();
                            cx.notify();
                        }
                    }),
                )
                // The rule with its title, as the terminal's `─ New comment ───`.
                .child(
                    h_flex()
                        .items_center()
                        .gap(zpx(6.0))
                        .child(div().w(zpx(10.0)).h(zpx(1.0)).bg(skin.border))
                        .child(
                            div()
                                .id("item-dock-title")
                                .debug_selector(|| "item-dock-title".into())
                                .text_xs()
                                .font_weight(FontWeight::BOLD)
                                .text_color(skin.text)
                                .child(SharedString::from(title)),
                        )
                        .child(div().flex_1().h(zpx(1.0)).bg(skin.border)),
                )
                // Over the text: the modes at the left, ✦ Write with AI at the right (the terminal's
                // `MdEditor` bar).
                .child(
                    h_flex()
                        .debug_selector(|| "item-dock-modes".into())
                        .gap(zpx(8.0))
                        .items_center()
                        .child(self.mode_buttons(skin, cx))
                        .child(div().flex_1())
                        .children(self.ai_button(skin, cx)),
                )
                .child(self.composer_body(skin, cx))
                .children(self.ai_panel_element())
                // Under it: the markup the host takes (and the length, the internal-note switch) at the
                // left; the send key, Cancel and Send at the right.
                .child(
                    h_flex()
                        .debug_selector(|| "item-dock-footer".into())
                        .gap(zpx(8.0))
                        .items_center()
                        .flex_wrap()
                        .child(
                            div()
                                .id("item-flavor")
                                .debug_selector(|| "item-flavor".into())
                                .text_xs()
                                .text_color(muted)
                                .child(SharedString::from(flavor_name(caps.write_flavor))),
                        )
                        .children(count.map(|(text, over)| {
                            div()
                                .id("item-count")
                                .debug_selector(|| "item-count".into())
                                .text_xs()
                                .text_color(if over { danger } else { muted })
                                .child(SharedString::from(text))
                        }))
                        .when(internal, |d| {
                            // A plain check box, `[ ] Internal note`, as the terminal UI draws it.
                            d.child(
                                div()
                                    .id("item-internal")
                                    .debug_selector(|| "item-internal".into())
                                    .text_xs()
                                    .text_color(skin.text)
                                    .cursor_pointer()
                                    .hover(|d| d.text_color(skin.accent))
                                    .child(SharedString::from(format!(
                                        "{} {}",
                                        if self.internal { "[x]" } else { "[ ]" },
                                        msg::item_view::INTERNAL_NOTE.get()
                                    )))
                                    .on_click(
                                        cx.listener(|this, _, _, cx| this.run_cmd_internal(cx)),
                                    ),
                            )
                        })
                        .child(div().flex_1())
                        .child(
                            div()
                                .debug_selector(|| "item-send-key".into())
                                .text_xs()
                                .text_color(skin.accent)
                                .child(SharedString::from(
                                    gitpoulpi_app::keymap::current()
                                        .shown(gitpoulpi_app::keymap::Action::MdEditorSubmit),
                                )),
                        )
                        .child(
                            button(
                                "item-cancel",
                                msg::item_view::BTN_CANCEL.get().to_string(),
                                skin,
                            )
                            .debug_selector(|| "item-cancel".into())
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_compose(window, cx)),
                            ),
                        )
                        .child(
                            button("item-send", send_label, skin)
                                .debug_selector(|| "item-send".into())
                                .when(send_reason.is_some(), move |d| {
                                    d.text_color(muted).cursor_default()
                                })
                                .when(send_reason.is_none(), |d| {
                                    d.bg(skin.accent).text_color(skin.on_accent)
                                })
                                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                        ),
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
                crate::util::select_text::keep_focus(div())
                    .child(
                        TextView::markdown(
                            "item-preview",
                            crate::util::md_alerts::labelled(&text).into_owned(),
                        )
                        .selectable(true),
                    )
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
        // The lit mode sits on the accent, as the terminal's `MdEditor` tabs.
        h_flex()
            .gap(zpx(4.0))
            .child(
                lit_button(
                    "item-mode-write",
                    msg::md_editor::MODE_WRITE.get().to_string(),
                    on(super::ComposerMode::Write),
                    skin,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.set_mode(super::ComposerMode::Write, cx)),
                ),
            )
            .child(
                lit_button(
                    "item-mode-preview",
                    msg::md_editor::MODE_PREVIEW.get().to_string(),
                    on(super::ComposerMode::Preview),
                    skin,
                )
                .on_click(cx.listener(|this, _, _, cx| this.toggle_preview(cx))),
            )
            .child(
                lit_button(
                    "item-mode-split",
                    msg::md_editor::MODE_SPLIT.get().to_string(),
                    on(super::ComposerMode::Split),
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
                if !self.embedded {
                    col = col.children(self.header(skin));
                }
                // The banners above the timeline, as the terminal UI's: the saved copy is on show (the
                // warning colour), then the notice of a failed refresh (the danger colour).
                if let Some(text) = self.offline_banner() {
                    col = col.child(
                        div()
                            .debug_selector(|| "item-offline".into())
                            .px(zpx(8.0))
                            .pt(zpx(4.0))
                            .text_sm()
                            .text_color(skin.warning)
                            .child(SharedString::from(text)),
                    );
                }
                if let Some(text) = self.notice() {
                    col = col.child(
                        div()
                            .debug_selector(|| "item-notice".into())
                            .px(zpx(8.0))
                            .pt(zpx(4.0))
                            .text_sm()
                            .text_color(skin.danger)
                            .child(SharedString::from(text.replace(['\n', '\r'], " "))),
                    );
                }
                let opening = page.header.clone();
                // "Load older" comes first, above the opening post, as in the terminal UI; its count is
                // what is not loaded yet (the host's total less the entries held).
                if page.older.is_some() {
                    let label = match self.older_count() {
                        Some(n) => msg::item_view::load_older_n(u64::from(n)),
                        None => msg::item_view::LOAD_OLDER.get().to_string(),
                    };
                    col = col.child(
                        // As wide as its words, as the terminal UI's button.
                        div().p(zpx(8.0)).flex().child(
                            button("item-older", label, skin)
                                .on_click(cx.listener(|this, _, _, cx| this.load_older(cx))),
                        ),
                    );
                }
                col = col.child(self.opening(&opening, skin, cx));
                let shown: Vec<TimelineEntry> = self.shown().into_iter().cloned().collect();
                for (ix, entry) in shown.iter().enumerate() {
                    let el = self.entry(ix, entry, skin, cx);
                    col = col.child(if self.is_unread_at(ix) {
                        super::cards::unread_bar(ix, el, skin)
                    } else {
                        el
                    });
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
        if std::mem::take(&mut self.clear_composer) {
            self.composer
                .update(cx, |c, cx| c.set_value(String::new(), window, cx));
        }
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
                    .on_action(
                        cx.listener(|this, _: &Close, window, cx| this.request_close(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh(cx)))
                    .on_action(cx.listener(|this, _: &NextUnread, _, cx| this.next_unread(cx)))
                    .on_action(
                        cx.listener(|this, _: &Links, window, cx| this.open_links(window, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &Diagram, window, cx| this.open_diagram(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Code, _, cx| this.open_code(cx)))
                    .on_action(cx.listener(|this, _: &Back, _, cx| this.back(cx)))
                    // `Space` and `T` are the task boxes' only on an item that has some.
                    .on_action(cx.listener(|this, _: &ToggleTask, _, cx| {
                        if !this.toggle_focused_task(cx) {
                            cx.propagate();
                        }
                    }))
                    .on_action(cx.listener(|this, _: &NextTask, _, cx| {
                        if !this.next_task(cx) {
                            cx.propagate();
                        }
                    }))
                    .border_1()
                    // Inside a review the terminal UI draws no frame around the timeline.
                    .border_color(if focused && !self.embedded {
                        skin.border_focused
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .child(body),
            )
            .children(composer)
            .when(!self.embedded, |d| d.child(self.footer(&skin)))
    }
}
