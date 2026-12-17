//! Drawing the review: the bar (title, pages, Finish review, refresh, browser, check out, the close
//! cross), the Files page (file list, the diff pane, the notes under it), and the composer / Finish
//! panel at the bottom. The Overview page is `overview.rs`, the cards of the notes `cards`.

use crate::zoom::zpx;
use gitpoulpi_app::palette::vocab::review::{ReviewCmd, Tab};
use gitpoulpi_hosting::ReviewEvent;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement, ParentElement as _, Render,
    SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::*;
use crate::panels::item::render::{button, lit_button};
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

    /// The first row, the terminal's top border (`review_view/draw.rs` `top_border`): "Review #n" at the
    /// left, the pages (and the way back after a jump from a comment, Gerrit's patch-set pickers) and the
    /// close cross at the right.
    fn bar(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let title = msg::title(&self.target.iid_label);
        let tab = |id: &'static str, label: &str, on: bool| {
            // The lit page keeps the accent under the pointer, as the terminal's lit tab.
            lit_button(id, label.to_string(), on, skin).debug_selector(move || id.to_string())
        };
        h_flex()
            .flex_none()
            .min_h(zpx(30.0))
            .px(zpx(8.0))
            .gap(zpx(4.0))
            .items_center()
            .flex_wrap()
            .border_b_1()
            .border_color(skin.accent)
            .child(
                // The terminal UI's panel title (`dialog_kit::panel`): bold.
                crate::weight::set(div(), "rv-title", true)
                    .flex_1()
                    .min_w(zpx(120.0))
                    .truncate()
                    .text_sm()
                    .text_color(skin.text)
                    .child(SharedString::from(title)),
            )
            .when(self.can_return(), |d| {
                // After a jump from a comment: the way back, before the pages.
                d.child(
                    button(
                        "rv-back",
                        format!("\u{2039} {}", msg::BACK_TO_OVERVIEW.get()),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, _, cx| this.back_to_comment(cx))),
                )
            })
            // Compare, then the patch set, as the terminal UI's title bar; each opens its list under it.
            .when(self.has_patch_sets(), |d| {
                let (cmp_at, ps_at) = (self.compare_at.clone(), self.patch_set_at.clone());
                d.child(
                    button(
                        "rv-compare",
                        format!(
                            "{} \u{25BE}",
                            self.target.compare_patch_set.map_or_else(
                                || msg::COMPARE_BASE.get().to_string(),
                                |k| msg::compare_item(u64::from(k)),
                            )
                        ),
                        skin,
                    )
                    .relative()
                    .child(
                        gpui_kit::canvas(move |b, _, _| cmp_at.set(b), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_compare(window, cx))),
                )
                .child(
                    button(
                        "rv-patch-set",
                        format!("{} \u{25BE}", self.patch_set_label()),
                        skin,
                    )
                    .relative()
                    .child(
                        gpui_kit::canvas(move |b, _, _| ps_at.set(b), |_, _, _, _| {})
                            .absolute()
                            .inset_0(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.open_patch_sets(window, cx))),
                )
            })
            .child(
                tab(
                    "rv-tab-overview",
                    msg::TAB_OVERVIEW.get(),
                    self.tab == Tab::Overview,
                )
                .on_click(cx.listener(|this, _, _, cx| this.set_tab(Tab::Overview, cx))),
            )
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
            // The close cross: the same as Esc.
            .child(
                button("rv-close", "\u{00d7}".to_string(), skin)
                    .on_click(cx.listener(|_, _, _, cx| cx.emit(ReviewViewEvent::Close))),
            )
            .into_any_element()
    }

    /// The header's last row (the terminal's row 4): Check out, Open in browser, Refresh, the ✦ draft (its
    /// Cancel while it runs), Gerrit's Submit / Abandon, and Finish review as the primary button.
    pub(super) fn action_row(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let pending = self.draft.comments.len() as u64;
        h_flex()
            .debug_selector(|| "rv-actions".to_string())
            .gap(zpx(6.0))
            .items_center()
            .flex_wrap()
            .child(
                button("rv-checkout", msg::CHECK_OUT.get().to_string(), skin).on_click(
                    cx.listener(|this, _, _, cx| {
                        cx.emit(ReviewViewEvent::Checkout(this.target.number))
                    }),
                ),
            )
            .child(
                button("rv-browser", msg::OPEN_BROWSER.get().to_string(), skin)
                    .on_click(cx.listener(|this, _, _, cx| this.open_browser(cx))),
            )
            .child(
                button("rv-refresh", msg::REFRESH.get().to_string(), skin)
                    .on_click(cx.listener(|this, _, _, cx| this.refresh(cx))),
            )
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
                    button(
                        "rv-draft-cancel",
                        format!("{} {}", crate::agent_view::SPARK, msg::CANCEL.get()),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.cancel_suggest(cx);
                    })),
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
                .bg(skin.accent)
                .text_color(skin.on_accent)
                .on_click(cx.listener(|this, _, window, cx| this.start_finish(window, cx))),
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
            // The row is the host's file list's (the terminal UI's `h.files`): its status and counts, also when
            // the code came from git; the counts of the code read when the host's list lacks the file.
            let host_file = loaded.and_then(|l| l.host.files.iter().find(|h| h.path == path));
            let (adds, dels) = host_file
                .map(|h| (h.additions, h.deletions))
                .or_else(|| {
                    loaded.and_then(|l| l.diffs.get(ix).map(|d| (d.additions, d.deletions)))
                })
                .unwrap_or((0, 0));
            let status = host_file.map_or(f.status, |h| super::worker::bare_file(h).status);
            let seen = self.is_viewed(&path);
            let threads = loaded.map_or(0, |l| {
                l.host
                    .threads
                    .iter()
                    .filter(|t| t.path == path && !t.resolved)
                    .count()
            });
            let pending = self
                .draft
                .comments
                .iter()
                .filter(|c| c.path == path)
                .count();
            let toggle_path = path.clone();
            let (status_letter, status_color) = {
                use gitpoulpi_core::domain::FileStatus as S;
                match status {
                    S::Added | S::Untracked => ("A", skin.success),
                    S::Deleted => ("D", skin.danger),
                    S::Renamed => ("R", skin.info),
                    _ => ("M", skin.warning),
                }
            };
            let mut tail = String::new();
            if threads > 0 {
                tail.push_str(&format!("\u{25CF}{threads} "));
            }
            if pending > 0 {
                tail.push_str(&format!("\u{270E}{pending} "));
            }
            tail.push_str(&format!("+{adds} -{dels}"));
            col = col.child(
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
                            .debug_selector(move || format!("rv-viewed-{ix}"))
                            .cursor_pointer()
                            .text_xs()
                            .text_color(if seen { skin.success } else { skin.text })
                            .child(if seen { "[x]" } else { "[ ]" })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.toggle_viewed_path(&toggle_path, cx)
                            })),
                    )
                    // The change's letter, coloured as the terminal's file list (`draw.rs`).
                    .child(
                        div()
                            .debug_selector(move || format!("rv-file-status-{ix}"))
                            .text_xs()
                            .text_color(crate::weight::note_color(
                                &format!("rv-file-status-{ix}"),
                                status_color,
                            ))
                            .child(status_letter),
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
                    // `●<threads> ✎<pending> +a -d`, muted, at the right.
                    .child(
                        div()
                            .debug_selector(move || format!("rv-file-tail-{ix}"))
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(tail)),
                    ),
            );
        }
        v_flex()
            .flex_none()
            .w(zpx(260.0))
            .h_full()
            .border_r_1()
            .border_color(skin.border)
            // The terminal UI's block title (`review_view/draw.rs` `block`): plain, the text colour.
            .child(
                crate::weight::set(div(), "rv-files-title", false)
                    .flex_none()
                    .px(zpx(8.0))
                    .py(zpx(6.0))
                    .text_xs()
                    .text_color(skin.text)
                    .border_b_1()
                    .border_color(skin.border)
                    .child(SharedString::from(title)),
            )
            .child(col)
            .into_any_element()
    }

    fn files_page(&self, skin: &Skin, window: &Window, cx: &mut Context<Self>) -> AnyElement {
        let empty = self.files.is_empty();
        let notes = self.notes(cx);
        self.sync_inline(&notes, cx);
        self.sync_trailer(&notes, cx);
        let right = if let Some(why) = self.code_err() {
            // The code could not be read: the host's files still list, and why shows in red where the code
            // goes, under the file's name and without the diff's bar (the terminal UI's diff pane `waiting`).
            self.code_missing_frame(why, skin, cx)
        } else if empty {
            div()
                .flex_1()
                .p(zpx(12.0))
                .text_sm()
                .text_color(skin.muted)
                .child(msg::NO_FILES.get())
                .into_any_element()
        } else {
            self.code_frame(skin, window, cx)
        };
        h_flex()
            .size_full()
            .child(self.file_list(skin, cx))
            .child(v_flex().flex_1().min_w_0().h_full().child(right))
            .into_any_element()
    }

    fn body(&self, skin: &Skin, window: &Window, cx: &mut Context<Self>) -> AnyElement {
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
                Tab::Files => self.files_page(skin, window, cx),
                Tab::Commits => self.commits_page(skin, cx),
                _ => self.overview_page(skin, cx),
            },
        }
    }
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
        self.track_resume_focus(window, cx);
        // The Overview's keys are the conversation's: the keyboard goes to it there, and back to the review
        // on the other pages.
        let conv_focus = self.conversation.read(cx).focus_handle(cx);
        if self.tab == Tab::Overview && self.phase == Phase::Ready && self.focus.is_focused(window)
        {
            window.defer(cx, move |window, cx| conv_focus.focus(window, cx));
        } else if self.tab != Tab::Overview && conv_focus.contains_focused(window, cx) {
            let own = self.focus.clone();
            window.defer(cx, move |window, cx| own.focus(window, cx));
        }
        let bar = self.bar(&skin, cx);
        let header = self.header(&skin, cx);
        let body = self.body(&skin, window, cx);
        let bar_more = self.bar_more_overlay(window, cx);
        let encoding = self.encoding_overlay(window, cx);
        let patch_list = self.patch_list_overlay(window, cx);
        let finish = self.compose_overlay(&skin, window, cx);
        v_flex()
            .relative()
            .size_full()
            .bg(skin.bg)
            .child(bar)
            .children(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    // What the page holds never paints over the status row and the keys below it.
                    .overflow_hidden()
                    .key_context(CONTEXT)
                    .track_focus(&self.focus)
                    .on_action(cx.listener(|this, _: &Close, window, cx| {
                        // Esc while a draft is being made stops it instead of closing; on the code a comment of
                        // the Overview opened it goes back to that comment. In the Overview conversation's
                        // "Write with AI" panel it is the panel's (stop a run, then close the panel).
                        let conversation = this.conversation.clone();
                        if conversation.update(cx, |c, cx| c.ai_escape(window, cx))
                            || this.cancel_suggest(cx)
                        {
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
                    // On the Overview with no suggestion `y` and `n` are the conversation's.
                    .on_action(cx.listener(|this, _: &Accept, _, cx| {
                        if this.tab == Tab::Overview && this.ai.items.is_empty() {
                            return cx.propagate();
                        }
                        this.accept_suggestion(cx)
                    }))
                    .on_action(cx.listener(|this, _: &Dismiss, _, cx| {
                        if this.tab == Tab::Overview && this.ai.items.is_empty() {
                            return cx.propagate();
                        }
                        this.dismiss_suggestion(cx)
                    }))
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
                    .on_action(cx.listener(|this, _: &IgnoreWhitespace, _, cx| {
                        this.diff.update(cx, |d, cx| d.toggle_ignore_whitespace(cx))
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
                    // No frame around the body, focused or not: the terminal UI draws none there.
                    .child(body),
            )
            .child(self.message_row(&skin))
            .child(self.footer(&skin))
            .children(finish)
            .children(bar_more)
            .children(encoding)
            .children(patch_list)
    }
}

impl ReviewView {
    /// The status row above the keys (the terminal's `status_line`): the call in flight, else what the view
    /// said last.
    fn message_row(&self, skin: &Skin) -> AnyElement {
        // With nothing else to say, a request whose code could not be read says so in the warning colour
        // (the terminal UI's status line: `git_failed`).
        let mut color = skin.accent;
        let text = if self.calling {
            Some(msg::SENDING.get().to_string())
        } else if self.message.is_some() {
            self.message.clone()
        } else {
            self.code_err().map(|why| {
                color = skin.warning;
                msg::git_failed(why)
            })
        };
        div()
            .id("review-message")
            .debug_selector(|| "review-message".into())
            // Its own full-height row: a long text wraps and the row grows, nothing overlaps it.
            .flex_none()
            .min_h(zpx(20.0))
            .px(zpx(15.0))
            .py(zpx(2.0))
            .flex()
            .items_center()
            .text_xs()
            .text_color(color)
            .children(text.map(|t| SharedString::from(crate::panels::item::cards::clean(&t))))
            .into_any_element()
    }
}
