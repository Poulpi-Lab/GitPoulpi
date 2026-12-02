//! Drawing the review: the bar (title, pages, Finish review, refresh, browser, check out, the close
//! cross), the Files page (file list, the diff pane, the notes under it), and the composer / Finish
//! panel at the bottom. The Overview page is `overview.rs`, the cards of the notes `cards`.

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::review::{ReviewCmd, Tab};
use gitpoulpi_hosting::ReviewEvent;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{h_flex, input::Textarea, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::model::VERDICTS;
use super::*;
use crate::panels::item::render::button;
use crate::theme::Skin;

impl ReviewView {
    /// The last row: the keys of the page, in the terminal's order and words (`review_view/draw.rs`
    /// `footer`): the Overview has an issue's keys, the Files page the line comment ones, the Commits page
    /// the open-diff one; a host that cannot resolve has no `x`, AI on adds its keys after the second.
    pub fn footer_pairs(&self) -> Vec<(String, String)> {
        use gitpoulpi_i18n::msg::item_view as item_msg;
        let tabs_key = "Alt+1-3".to_string();
        let esc = msg::KEY_ESC.get().to_string();
        let t = |k: &str, w: &str| (k.to_string(), w.to_string());
        let mv = t("\u{2191}\u{2193}", item_msg::HINT_MOVE.get());
        let mv_review = t("\u{2191}\u{2193}", msg::HINT_MOVE.get());
        let mut pairs: Vec<(String, String)> = match self.tab {
            Tab::Overview => vec![
                mv,
                t("r", item_msg::HINT_REPLY.get()),
                t("c", item_msg::HINT_COMMENT.get()),
                t("f", msg::HINT_FINISH.get()),
                t("o", msg::HINT_BROWSER.get()),
                (tabs_key, msg::HINT_TABS.get().to_string()),
                (esc, msg::HINT_CLOSE.get().to_string()),
            ],
            Tab::Files => vec![
                mv_review,
                t("c", msg::HINT_COMMENT_LINE.get()),
                t("r", msg::HINT_REPLY.get()),
                t("x", msg::HINT_RESOLVE.get()),
                t("v", msg::HINT_VIEWED.get()),
                t("f", msg::HINT_FINISH.get()),
                (tabs_key, msg::HINT_TABS.get().to_string()),
                // After a jump from a comment, Esc goes back to it.
                (
                    esc,
                    if self.can_return() {
                        item_msg::HINT_BACK.get().to_string()
                    } else {
                        msg::HINT_CLOSE.get().to_string()
                    },
                ),
            ],
            Tab::Commits => vec![
                mv_review,
                t("Enter", msg::HINT_OPEN_DIFF.get()),
                (tabs_key, msg::HINT_TABS.get().to_string()),
                (esc, msg::HINT_CLOSE.get().to_string()),
            ],
        };
        // The host cannot resolve (Forgejo, Gerrit's patch sets): no `x` hint.
        let can_resolve = self
            .loaded
            .as_ref()
            .is_none_or(|l| l.host.detail.capabilities.resolve);
        if !can_resolve {
            pairs.retain(|(key, _)| key != "x");
        }
        // The ✦ hints (AI on only), right after the page's first one.
        if self.ai_on() && self.tab != Tab::Commits {
            use gitpoulpi_i18n::msg::review_ai as ai_msg;
            let mut ai = vec![t("s", ai_msg::BUTTON.get())];
            if self.has_ai_draft() {
                ai.push(t("u", ai_msg::USE_DRAFT.get()));
            }
            if !self.ai.items.is_empty() {
                ai.push(t("y", ai_msg::ACCEPT.get()));
                ai.push(t("n", ai_msg::DISMISS.get()));
            }
            let at = 2.min(pairs.len());
            pairs.splice(at..at, ai);
        }
        pairs
    }

    fn footer(&self, skin: &Skin) -> AnyElement {
        let row = h_flex()
            .id("review-footer")
            .debug_selector(|| "review-footer".into())
            .flex_none()
            .h(zpx(22.0))
            .px(zpx(15.0))
            .items_center()
            .overflow_hidden()
            .whitespace_nowrap();
        let (accent, muted) = (skin.accent, skin.muted);
        let mut row = row;
        for (i, (key, what)) in self.footer_pairs().into_iter().enumerate() {
            let sep = if i == 0 { "" } else { " \u{00b7} " };
            row = row
                .child(div().text_color(muted).child(sep))
                .child(
                    div()
                        .text_color(accent)
                        .child(SharedString::from(format!("{key} "))),
                )
                .child(div().text_color(muted).child(SharedString::from(what)));
        }
        row.into_any_element()
    }

    fn bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let title = msg::title(&self.target.iid_label);
        let pending = self.draft.comments.len() as u64;
        let tab = |id: &'static str, label: &str, on: bool| {
            button(id, label.to_string(), skin)
                .when(on, |d| d.bg(skin.hover).text_color(skin.accent))
        };
        h_flex()
            .flex_none()
            .min_h(zpx(34.0))
            .px(zpx(8.0))
            .gap(zpx(6.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.border)
            .child(
                div()
                    .flex_1()
                    .min_w(zpx(160.0))
                    .truncate()
                    .text_sm()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.text)
                    .child(SharedString::from(format!(
                        "{} {}",
                        title, self.target.title
                    ))),
            )
            // The state of the request, a chip on its colour (the terminal's row 1).
            .children(self.state_look(skin).map(|(word, color)| {
                div()
                    .id("rv-state")
                    .debug_selector(|| "rv-state".to_string())
                    .flex_none()
                    .px(zpx(6.0))
                    .rounded(zpx(3.0))
                    .bg(color)
                    .text_xs()
                    .font_weight(FontWeight::BOLD)
                    .text_color(skin.on_bright)
                    .child(word)
            }))
            .child(
                tab(
                    "rv-tab-overview",
                    msg::TAB_OVERVIEW.get(),
                    self.tab == Tab::Overview,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Overview, cx))),
            )
            .when(self.can_return(), |d| {
                // After a jump from a comment: the way back, before the tabs.
                d.child(
                    button(
                        "rv-back",
                        format!("\u{2039} {}", msg::BACK_TO_OVERVIEW.get()),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.back_to_comment(cx))),
                )
            })
            .child(
                tab("rv-tab-files", msg::TAB_FILES.get(), self.tab == Tab::Files)
                    .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Files, cx))),
            )
            .child(
                tab(
                    "rv-tab-commits",
                    msg::TAB_COMMITS.get(),
                    self.tab == Tab::Commits,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Commits, cx))),
            )
            .when(self.has_patch_sets(), |d| {
                d.child(
                    button("rv-patch-set", self.patch_set_label(), skin).on_click(
                        cx.listener(|this, _, window, cx| this.open_patch_sets(window, cx)),
                    ),
                )
                .child(
                    button(
                        "rv-compare",
                        self.target.compare_patch_set.map_or_else(
                            || msg::COMPARE_BASE.get().to_string(),
                            |k| msg::compare_item(u64::from(k)),
                        ),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_compare(window, cx))),
                )
            })
            .when(self.ai_on() && self.ai_run.is_none(), |d| {
                d.child(
                    button(
                        "rv-draft",
                        format!(
                            "{} {}",
                            crate::agent_view::SPARK,
                            gitpoulpi_i18n::msg::review_ai::BUTTON.get()
                        ),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.run_cmd(ReviewCmd::SuggestReview, window, cx);
                    })),
                )
            })
            .when(self.ai_run.is_some(), |d| {
                d.child(
                    button("rv-draft-cancel", msg::CANCEL.get().to_string(), skin).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.cancel_suggest(cx);
                        }),
                    ),
                )
            })
            // Gerrit: only what the server says this user can do right now.
            .when(
                self.loaded
                    .as_ref()
                    .is_some_and(|l| l.host.detail.can_submit),
                |d| {
                    d.child(
                        button(
                            "rv-submit-change",
                            msg::SUBMIT_BUTTON.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ask_change(extra::Change::Submit, window, cx)
                        })),
                    )
                },
            )
            .when(
                self.loaded
                    .as_ref()
                    .is_some_and(|l| l.host.detail.can_abandon),
                |d| {
                    d.child(
                        button(
                            "rv-abandon-change",
                            msg::ABANDON_BUTTON.get().to_string(),
                            skin,
                        )
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.ask_change(extra::Change::Abandon, window, cx)
                        })),
                    )
                },
            )
            .child(
                button(
                    "rv-finish",
                    if pending > 0 {
                        msg::finish_with(pending)
                    } else {
                        msg::FINISH.get().to_string()
                    },
                    skin,
                )
                .on_click(cx.listener(|this, _, window, cx| this.start_finish(window, cx))),
            )
            .child(
                button("rv-checkout", msg::CHECK_OUT.get().to_string(), skin).on_click(
                    cx.listener(|this, _, _, cx| {
                        cx.emit(ReviewViewEvent::Checkout(this.target.number))
                    }),
                ),
            )
            .child(
                button("rv-refresh", msg::REFRESH.get().to_string(), skin)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
            .child(
                button("rv-browser", msg::OPEN_BROWSER.get().to_string(), skin)
                    .on_click(cx.listener(|this, _, _, cx| this.open_browser(cx))),
            )
            // The close cross: the same as Esc.
            .child(
                button("rv-close", "\u{2715}".to_string(), skin)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ReviewViewEvent::Close))),
            )
            .into_any_element()
    }

    /// The files, each with its viewed box and how many notes hang on it.
    fn file_list(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let current = self.diff.read(cx).selected_index();
        let viewed = self.viewed_count() as u64;
        let title = msg::files_title(self.files.len() as u64, viewed);
        let loaded = self.loaded.as_ref();
        let mut col = v_flex()
            .id("rv-files-scroll")
            .track_scroll(&self.scroll_files)
            .overflow_y_scroll()
            .flex_1()
            .min_h_0();
        for (ix, f) in self.files.iter().enumerate() {
            let path = f.path.to_string_lossy().into_owned();
            let (adds, dels) = loaded
                .and_then(|l| l.diffs.get(ix))
                .map_or((0, 0), |d| (d.additions, d.deletions));
            let seen = self.is_viewed(&path);
            let threads = loaded.map_or(0, |l| {
                l.host.threads.iter().filter(|t| t.path == path).count()
            });
            let pending = self
                .draft
                .comments
                .iter()
                .filter(|c| c.path == path)
                .count();
            let toggle_path = path.clone();
            col =
                col.child(
                    h_flex()
                        .id(("rv-file", ix))
                        .px(zpx(6.0))
                        .min_h(zpx(24.0))
                        .gap(zpx(6.0))
                        .items_center()
                        .cursor_pointer()
                        .when(ix == current, |d| d.bg(skin.hover))
                        .hover({
                            let h = skin.hover;
                            move |d| d.bg(h)
                        })
                        .on_click(cx.listener(move |this, _, _, cx| this.select_file(ix, cx)))
                        .child(
                            div()
                                .id(("rv-viewed", ix))
                                .cursor_pointer()
                                .text_color(if seen { skin.local } else { skin.muted })
                                .child(if seen { "\u{2611}" } else { "\u{2610}" })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.toggle_viewed_path(&toggle_path, cx)
                                })),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(if seen { skin.muted } else { skin.text })
                                .child(SharedString::from(path)),
                        )
                        .when(threads + pending > 0, |d| {
                            d.child(div().text_xs().text_color(skin.accent).child(
                                SharedString::from(format!("\u{25cf}{}", threads + pending)),
                            ))
                        })
                        .child(
                            div()
                                .text_xs()
                                .text_color(skin.success)
                                .child(SharedString::from(format!("+{adds}"))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(skin.danger)
                                .child(SharedString::from(format!("-{dels}"))),
                        ),
                );
        }
        v_flex()
            .flex_none()
            .w(zpx(260.0))
            .h_full()
            .border_r_1()
            .border_color(skin.border)
            .child(
                div()
                    .flex_none()
                    .px(zpx(8.0))
                    .py(zpx(6.0))
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(skin.muted)
                    .border_b_1()
                    .border_color(skin.border)
                    .child(SharedString::from(title)),
            )
            .child(col)
            .into_any_element()
    }

    fn files_page(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let empty = self.files.is_empty();
        let notes = self.notes(cx);
        self.sync_trailer(cx);
        h_flex()
            .size_full()
            .child(self.file_list(skin, cx))
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(if empty {
                        div()
                            .flex_1()
                            .p(zpx(12.0))
                            .text_sm()
                            .text_color(skin.muted)
                            .child(msg::NO_FILES.get())
                            .into_any_element()
                    } else {
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(self.diff.clone())
                            .into_any_element()
                    })
                    .when(!self.anchored_notes(&notes).is_empty(), |d| {
                        d.child(self.notes_panel(&notes, skin, cx))
                    }),
            )
            .into_any_element()
    }

    fn composer_area(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let mode = self.compose.clone()?;
        let (title, note) = match &mode {
            Compose::Line { anchor, .. } => (
                msg::COMPOSE_TITLE_LINE.get().to_string(),
                format!("{}  {}", anchor_label(anchor), msg::GOES_TO_PENDING.get()),
            ),
            Compose::EditPending(_) => (
                msg::COMPOSE_TITLE_EDIT.get().to_string(),
                msg::GOES_TO_PENDING.get().to_string(),
            ),
            Compose::EditSuggestion(_) => (
                msg::COMPOSE_TITLE_EDIT.get().to_string(),
                msg::GOES_TO_PENDING.get().to_string(),
            ),
            Compose::DraftText => (
                gitpoulpi_i18n::msg::review_ai::COMPOSE_TITLE_DRAFT
                    .get()
                    .to_string(),
                String::new(),
            ),
            Compose::Reply { who, .. } => (
                msg::COMPOSE_TITLE_REPLY.get().to_string(),
                format!(
                    "{}  {}",
                    msg::reply_about(crate::panels::item::cards::clean(who)),
                    msg::POSTS_AT_ONCE.get()
                ),
            ),
            Compose::Conversation => (
                gitpoulpi_i18n::msg::item_view::NEW_COMMENT
                    .get()
                    .to_string(),
                msg::POSTS_AT_ONCE.get().to_string(),
            ),
            Compose::Finish => (
                msg::FINISH_TITLE.get().to_string(),
                msg::pending_summary(self.draft.comments.len() as u64),
            ),
        };
        let finishing = mode == Compose::Finish;
        let blocked = self.send_blocked(cx);
        let send_label = match &mode {
            Compose::Line { .. }
            | Compose::EditPending(_)
            | Compose::EditSuggestion(_)
            | Compose::DraftText => msg::SAVE_COMMENT.get(),
            Compose::Finish if self.calling => msg::SUBMITTING.get(),
            Compose::Finish => msg::SUBMIT_REVIEW.get(),
            _ if self.calling => msg::SENDING.get(),
            _ => msg::POST.get(),
        };
        let caps = self.loaded.as_ref().map(|l| l.host.detail.capabilities);
        let mut verdicts = h_flex().gap(zpx(6.0)).items_center().flex_wrap();
        if finishing {
            verdicts = verdicts.child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::FIELD_VERDICT.get()),
            );
            for (ix, event) in VERDICTS.into_iter().enumerate() {
                if !caps.is_some_and(|c| c.allows(event)) {
                    continue;
                }
                let on = self.verdict == event;
                verdicts = verdicts.child(
                    button(("rv-verdict", ix), verdict_label(event).to_string(), skin)
                        .when(on, |d| d.bg(skin.hover).text_color(skin.accent))
                        .on_click(cx.listener(move |this, _, _, cx| this.set_verdict(event, cx))),
                );
            }
        }
        Some(
            v_flex()
                .flex_none()
                .key_context(COMPOSE_CONTEXT)
                .on_action(cx.listener(|this, _: &CancelCompose, window, cx| {
                    if !this.write_escape(window, cx) {
                        this.cancel_compose(window, cx)
                    }
                }))
                .gap(zpx(6.0))
                .p(zpx(8.0))
                .border_t_1()
                .border_color(skin.border)
                .child(
                    h_flex()
                        .gap(zpx(8.0))
                        .items_center()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(skin.text)
                                .child(SharedString::from(title)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(SharedString::from(note)),
                        ),
                )
                .child(Textarea::new(&self.composer))
                .children(self.write_panel_element())
                .child(verdicts)
                .child(
                    h_flex()
                        .gap(zpx(8.0))
                        .items_center()
                        .child(
                            button("rv-send", send_label.to_string(), skin)
                                .when(blocked.is_some(), |d| d.text_color(skin.muted))
                                .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                        )
                        .child(
                            button("rv-cancel", msg::CANCEL.get().to_string(), skin).on_click(
                                cx.listener(|this, _, window, cx| this.cancel_compose(window, cx)),
                            ),
                        )
                        .children(self.write_button(skin, cx))
                        .when(finishing, |d| {
                            d.child(
                                button("rv-discard", msg::DISCARD_REVIEW.get().to_string(), skin)
                                    .text_color(skin.danger)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.discard_review(window, cx)
                                    })),
                            )
                        })
                        .children(blocked.map(|why| {
                            div()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(SharedString::from(why))
                        })),
                )
                .into_any_element(),
        )
    }

    fn body(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        match &self.phase {
            Phase::Loading => div()
                .p(zpx(12.0))
                .text_sm()
                .text_color(skin.muted)
                .child(msg::LOADING.get())
                .into_any_element(),
            Phase::Failed(why) => v_flex()
                .p(zpx(12.0))
                .gap(zpx(6.0))
                .child(
                    div()
                        .text_sm()
                        .text_color(skin.danger)
                        .child(SharedString::from(msg::load_failed(why))),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(msg::RETRY_HINT.get()),
                )
                .into_any_element(),
            Phase::Ready => match self.tab {
                Tab::Files => self.files_page(skin, cx),
                Tab::Commits => self.commits_page(skin, cx),
                _ => self.overview_page(skin, cx),
            },
        }
    }
}

/// `line 12`, `lines 10-12` of the side a comment goes on.
fn anchor_label(a: &crate::panels::diff::review::Anchor) -> String {
    let range = match a.start_line {
        Some(s) if s != a.line => format!("{s}-{}", a.line),
        _ => a.line.to_string(),
    };
    msg::pending_head(&range)
}

pub(super) fn verdict_label(event: ReviewEvent) -> &'static str {
    match event {
        ReviewEvent::Comment => msg::EVENT_COMMENT.get(),
        ReviewEvent::Approve => msg::EVENT_APPROVE.get(),
        ReviewEvent::RequestChanges => msg::EVENT_REQUEST_CHANGES.get(),
    }
}

impl Render for ReviewView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let focused = self.focus.contains_focused(window, cx);
        let bar = self.bar(&skin, cx);
        let header = self.header(&skin, cx);
        let body = self.body(&skin, cx);
        let composer = self.composer_area(&skin, cx);
        v_flex()
            .size_full()
            .bg(skin.bg)
            .child(bar)
            .children(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .key_context(CONTEXT)
                    .track_focus(&self.focus)
                    .on_action(cx.listener(|this, _: &Close, _, cx| {
                        // Esc while a draft is being made stops it instead of closing; on the code a comment of
                        // the Overview opened it goes back to that comment.
                        if this.cancel_suggest(cx) {
                        } else if this.can_return() {
                            this.back_to_comment(cx)
                        } else {
                            cx.emit(ReviewViewEvent::Close)
                        }
                    }))
                    .on_action(cx.listener(|this, _: &NextFile, _, cx| this.step_file(1, cx)))
                    .on_action(cx.listener(|this, _: &PrevFile, _, cx| this.step_file(-1, cx)))
                    .on_action(cx.listener(|this, _: &NextNote, _, cx| this.step_note(1, cx)))
                    .on_action(cx.listener(|this, _: &PrevNote, _, cx| this.step_note(-1, cx)))
                    .on_action(
                        cx.listener(|this, _: &Comment, window, cx| this.start_comment(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &ConversationComment, window, cx| {
                        this.start_conversation(window, cx)
                    }))
                    .on_action(
                        cx.listener(|this, _: &Reply, window, cx| this.start_reply(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Resolve, _, cx| this.toggle_resolve(cx)))
                    .on_action(cx.listener(|this, _: &Fold, _, cx| this.toggle_fold(cx)))
                    .on_action(
                        cx.listener(|this, _: &Edit, window, cx| this.start_edit(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Delete, _, cx| this.delete_pending(cx)))
                    .on_action(cx.listener(|this, _: &Viewed, _, cx| this.toggle_viewed(cx)))
                    .on_action(
                        cx.listener(|this, _: &Finish, window, cx| this.start_finish(window, cx)),
                    )
                    .on_action(cx.listener(|this, _: &Refresh, _, cx| this.refresh(cx)))
                    .on_action(cx.listener(|this, _: &Browser, _, cx| this.open_browser(cx)))
                    .on_action(cx.listener(|this, _: &Checkout, _, cx| {
                        cx.emit(ReviewViewEvent::Checkout(this.target.number))
                    }))
                    .on_action(
                        cx.listener(|this, _: &TabOverview, _, cx| this.set_tab(Tab::Overview, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &TabFiles, _, cx| this.set_tab(Tab::Files, cx)),
                    )
                    .on_action(
                        cx.listener(|this, _: &TabCommits, _, cx| this.set_tab(Tab::Commits, cx)),
                    )
                    .on_action(cx.listener(|this, _: &SubmitChange, window, cx| {
                        this.run_cmd(ReviewCmd::SubmitChange, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &AbandonChange, window, cx| {
                        this.run_cmd(ReviewCmd::AbandonChange, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &ChooseEncoding, window, cx| {
                        this.run_cmd(ReviewCmd::ChooseEncoding, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &Accept, _, cx| this.accept_suggestion(cx)))
                    .on_action(cx.listener(|this, _: &Dismiss, _, cx| this.dismiss_suggestion(cx)))
                    .on_action(
                        cx.listener(|this, _: &AcceptAll, _, cx| this.accept_all_suggestions(cx)),
                    )
                    .on_action(cx.listener(|this, _: &DismissAll, _, cx| {
                        // `N` throws the whole ✦ draft away when there is one.
                        if this.has_ai_draft() {
                            this.discard_draft(cx)
                        } else {
                            this.dismiss_all_suggestions(cx)
                        }
                    }))
                    .on_action(cx.listener(|this, _: &Suggest, window, cx| {
                        this.run_cmd(ReviewCmd::SuggestReview, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &UseSummary, window, cx| {
                        this.run_cmd(ReviewCmd::UseSummary, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &UseDraft, window, cx| {
                        this.run_cmd(ReviewCmd::UseDraft, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &EditDraft, window, cx| {
                        this.run_cmd(ReviewCmd::EditDraftText, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &PatchSets, window, cx| {
                        this.run_cmd(ReviewCmd::PickPatchSet, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &ComparePatchSets, window, cx| {
                        this.run_cmd(ReviewCmd::ComparePatchSet, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &Layout, _, cx| {
                        this.diff.update(cx, |d, cx| d.toggle_layout(cx))
                    }))
                    .on_action(cx.listener(|this, _: &Whitespace, _, cx| {
                        this.diff.update(cx, |d, cx| d.toggle_whitespace(cx))
                    }))
                    .on_action(cx.listener(|this, _: &Wrap, _, cx| {
                        this.diff.update(cx, |d, cx| d.toggle_wrap(cx))
                    }))
                    .on_action(cx.listener(|this, _: &NextHunk, _, cx| {
                        this.diff.update(cx, |d, cx| d.step_hunk(true, cx))
                    }))
                    .on_action(cx.listener(|this, _: &PrevHunk, _, cx| {
                        this.diff.update(cx, |d, cx| d.step_hunk(false, cx))
                    }))
                    .on_action(cx.listener(|this, _: &Copy, window, cx| {
                        this.run_cmd(
                            gitpoulpi_app::palette::vocab::review::ReviewCmd::CopyText,
                            window,
                            cx,
                        );
                    }))
                    .border_1()
                    .border_color(if focused {
                        skin.border_focused
                    } else {
                        gpui_kit::transparent_black()
                    })
                    .child(body),
            )
            .children(composer)
            .child(self.footer(&skin))
    }
}
