//! "Write with AI" in the review's comment box and Finish summary (behind the `ai` feature), as the terminal
//! UI's `review_view/ai_reply.rs`: what the helper is told about the request (its header and description,
//! the conversation and the code threads) and what the text is for (a comment on a line, an answer in one
//! thread, a conversation comment, the review summary), the panel under the box (`crate::ai::write`), its
//! button and `Alt+E`, and the two palette rows. The draft fills the box in one undo step; nothing is sent
//! until the box's own Post, Save or Submit.

#[cfg(feature = "ai")]
mod on {
    use std::rc::Rc;

    use gitpoulpi_ai::hosting_reply::{Entry, ItemDigest, ReplyRequest, ReplyTarget};
    use gitpoulpi_app::palette::vocab::composer::{ComposerAvail, ComposerCmd};
    use gitpoulpi_i18n::msg;
    use gitpoulpi_link::md_ai::{AiContextSource, AiScope, ReplyTemplate};
    use gpui_kit::{
        AnyElement, App, Context, Entity, Focusable as _, IntoElement as _,
        StatefulInteractiveElement as _, Window,
    };

    use crate::ai::write::{SourceOf, WriteAi, WriteEvent};
    use crate::panels::review::{Compose, ReviewView};
    use crate::theme::Skin;

    impl ReviewView {
        /// What the text is for, as the box is now open.
        fn reply_target(&self) -> ReplyTarget {
            match &self.compose {
                None | Some(Compose::DraftText) | Some(Compose::Finish) => {
                    ReplyTarget::ReviewSummary
                }
                Some(Compose::Reply { thread, .. }) => ReplyTarget::ThreadReply {
                    thread: thread.clone(),
                },
                Some(Compose::Line { path, anchor }) => ReplyTarget::LineComment {
                    path: path.clone(),
                    line: Some(anchor.line),
                    hunk: None,
                },
                Some(Compose::EditPending(i)) => match self.draft.comments.get(*i) {
                    Some(c) => ReplyTarget::LineComment {
                        path: c.path.clone(),
                        line: Some(c.line),
                        hunk: None,
                    },
                    None => ReplyTarget::Comment,
                },
                Some(Compose::EditSuggestion(_)) | Some(Compose::Conversation) => {
                    ReplyTarget::Comment
                }
            }
        }

        /// The request being reviewed and what the text is for; an error while it is not loaded.
        fn reply_template(&self) -> Result<ReplyTemplate, String> {
            let host = self
                .loaded
                .as_ref()
                .map(|l| &l.host)
                .ok_or_else(|| msg::review_view::NOT_LOADED.get().to_string())?;
            let summary = &host.detail.summary;
            let mut request = ReplyRequest::new(self.reply_target());
            request.item = Some(ItemDigest {
                summary: format!(
                    "Pull request {} \"{}\" ({:?}) by {}", // i18n-english: prompt text for the model, English like every prompt
                    summary.iid_label,
                    summary.title.trim(),
                    summary.state,
                    summary.author
                ),
                description: host.detail.body.clone(),
            });
            for c in &host.conversation {
                request.entries.push(Entry {
                    thread_ids: std::iter::once(c.id.clone())
                        .chain(c.in_reply_to.clone())
                        .collect(),
                    text: format!(
                        "Comment by {} on {}:\n{}", // i18n-english: prompt text for the model, English like every prompt
                        c.author,
                        c.created_at,
                        c.body.trim()
                    ),
                    thread_text: None,
                });
            }
            for t in &host.threads {
                let place = match t.line.or(t.original_line) {
                    Some(line) => format!("{}:{line}", t.path),
                    None => t.path.clone(),
                };
                let comments: Vec<String> = t
                    .comments
                    .iter()
                    .map(|c| {
                        format!(
                            "Comment by {} on {}:\n{}", // i18n-english: prompt text for the model, English like every prompt
                            c.author,
                            c.created_at,
                            c.body.trim()
                        )
                    })
                    .collect();
                let text = format!("Code thread on {place}\n{}", comments.join("\n\n")); // i18n-english: prompt text for the model, English like every prompt
                request.entries.push(Entry {
                    thread_ids: std::iter::once(t.id.clone())
                        .chain(t.comments.iter().map(|c| c.id.clone()))
                        .collect(),
                    text,
                    thread_text: None,
                });
            }
            Ok(ReplyTemplate(request))
        }

        fn write_scope(&self) -> AiScope {
            AiScope {
                session: if self.ai_session.is_empty() {
                    self.target
                        .repo_root
                        .as_deref()
                        .map(gitpoulpi_config::default_session_name_from_root)
                        .unwrap_or_default()
                } else {
                    self.ai_session.clone()
                },
                root: self.target.repo_root.clone(),
            }
        }

        /// The panel, made when the comment box is open and AI is on.
        fn ensure_write(
            &mut self,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) -> Option<Entity<WriteAi>> {
            if !crate::ai::enabled() || self.compose.is_none() {
                return None;
            }
            if let Some(panel) = &self.write_ai {
                return Some(panel.clone());
            }
            let me = cx.entity().downgrade();
            let source_of: SourceOf = Rc::new(move |cx: &App| {
                let view = me
                    .upgrade()
                    .ok_or_else(|| msg::item_view::WHY_NO_VIEW.get().to_string())?;
                let template = view.read(cx).reply_template()?;
                Ok(Box::new(template) as Box<dyn AiContextSource>)
            });
            let composer = self.composer.clone();
            let text_of: Rc<dyn Fn(&App) -> String> =
                Rc::new(move |cx: &App| composer.read(cx).value().to_string());
            let text_focus = self.composer.read(cx).focus_handle(cx);
            let (panel, sub) = crate::ai::attach::attach(
                self.write_scope(),
                source_of,
                self.target.repo_root.is_some(),
                text_of,
                text_focus,
                window,
                cx,
                |this: &mut Self, ev, window, cx| match ev {
                    WriteEvent::Drafted(draft) => {
                        this.composer
                            .update(cx, |c, cx| c.replace_all(draft.clone(), window, cx));
                        cx.notify();
                    }
                    WriteEvent::Closed => cx.notify(),
                    WriteEvent::Say(text) => this.say(text.clone(), cx),
                },
            );
            self._write_sub = Some(sub);
            self.write_ai = Some(panel.clone());
            Some(panel)
        }

        /// `Alt+E` / `Markdown Editor: Write with AI`: opens or closes the panel.
        pub fn toggle_write_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
            if !crate::ai::enabled() {
                return self.say(msg::ai_ui::OFF.get(), cx);
            }
            let Some(panel) = self.ensure_write(window, cx) else {
                return self.say(msg::md_editor::WHY_NO_COMPOSER.get(), cx);
            };
            panel.update(cx, |p, cx| p.toggle(window, cx));
            cx.notify();
        }

        /// `Markdown Editor: Refresh the AI Context`.
        pub fn refresh_write_context(&mut self, cx: &mut Context<Self>) {
            let Some(panel) = self.write_ai.clone() else {
                return self.say(msg::md_editor::WHY_NO_REPO_READ.get(), cx);
            };
            if let Some(why) = panel.read(cx).refresh_reason() {
                return self.say(why, cx);
            }
            panel.update(cx, |p, cx| p.refresh_context(cx));
            self.say(msg::md_editor::AI_REFRESHED.get(), cx);
        }

        /// What the palette may ask of the help (`None`: no comment box is open, or AI is off).
        pub fn composer_avail(&self, cx: &App) -> Option<ComposerAvail> {
            if !crate::ai::enabled() {
                return None;
            }
            // No comment box of the review's own: the Overview conversation's New comment, if open.
            if self.compose.is_none() {
                return self.conversation.read(cx).composer_avail(cx);
            }
            let refresh = match &self.write_ai {
                Some(panel) => panel.read(cx).refresh_reason(),
                None => Some(msg::md_editor::WHY_NO_REPO_READ.get()),
            };
            Some(ComposerAvail {
                refresh,
                modal: false,
            })
        }

        /// Runs a palette row on the help.
        pub fn run_composer(
            &mut self,
            cmd: ComposerCmd,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) {
            if self.compose.is_none() && self.conversation.read(cx).composing().is_some() {
                let conversation = self.conversation.clone();
                conversation.update(cx, |c, cx| c.run_composer(cmd, window, cx));
                return;
            }
            match cmd {
                ComposerCmd::WriteWithAi => self.toggle_write_ai(window, cx),
                ComposerCmd::RefreshContext => self.refresh_write_context(cx),
            }
        }

        /// Escape while the keyboard is in the panel belongs to the panel (stop, then close), not to the
        /// comment box's own cancel. False when the keyboard is elsewhere.
        pub(in crate::panels::review) fn write_escape(
            &mut self,
            window: &mut Window,
            cx: &mut Context<Self>,
        ) -> bool {
            let Some(panel) = self.write_ai.clone() else {
                return false;
            };
            if !panel.read(cx).has_focus(window, cx) {
                return false;
            }
            panel.update(cx, |p, cx| p.escape(window, cx));
            true
        }

        /// The panel (tests).
        pub fn write_panel(&self) -> Option<&Entity<WriteAi>> {
            self.write_ai.as_ref()
        }

        /// The comment box went away: the panel goes with it, a run stops.
        pub(in crate::panels::review) fn dismiss_write(&mut self, cx: &mut Context<Self>) {
            if let Some(panel) = &self.write_ai {
                panel.update(cx, |p, cx| p.dismiss(cx));
            }
        }

        /// The panel, under the box.
        pub(in crate::panels::review) fn write_panel_element(&self) -> Option<AnyElement> {
            Some(self.write_ai.as_ref()?.clone().into_any_element())
        }

        /// The button beside Post (`Alt+E` is its key), only while AI is on.
        pub(in crate::panels::review) fn write_button(
            &self,
            skin: &Skin,
            cx: &mut Context<Self>,
        ) -> Option<AnyElement> {
            if !crate::ai::enabled() {
                return None;
            }
            let open = self.write_ai.as_ref().is_some_and(|p| p.read(cx).is_open());
            let label = format!(
                "{}{} {}",
                if open { "\u{25CF} " } else { "" },
                crate::agent_view::SPARK,
                msg::md_editor::AI_BUTTON.get()
            );
            Some(
                crate::panels::item::render::button("rv-write-ai", label, skin)
                    .on_click(cx.listener(|this, _, window, cx| this.toggle_write_ai(window, cx)))
                    .into_any_element(),
            )
        }
    }
}

/// A build without AI has no helper.
#[cfg(not(feature = "ai"))]
use super::ReviewView;

#[cfg(not(feature = "ai"))]
impl ReviewView {
    pub fn composer_avail(
        &self,
        _: &gpui_kit::App,
    ) -> Option<gitpoulpi_app::palette::vocab::composer::ComposerAvail> {
        None
    }

    pub fn run_composer(
        &mut self,
        _: gitpoulpi_app::palette::vocab::composer::ComposerCmd,
        _: &mut gpui_kit::Window,
        _: &mut gpui_kit::Context<Self>,
    ) {
    }

    pub fn toggle_write_ai(&mut self, _: &mut gpui_kit::Window, _: &mut gpui_kit::Context<Self>) {}

    pub(super) fn dismiss_write(&mut self, _: &mut gpui_kit::Context<Self>) {}

    pub(super) fn write_escape(
        &mut self,
        _: &mut gpui_kit::Window,
        _: &mut gpui_kit::Context<Self>,
    ) -> bool {
        false
    }

    pub(super) fn write_panel_element(&self) -> Option<gpui_kit::AnyElement> {
        None
    }

    pub(super) fn write_button(
        &self,
        _: &crate::theme::Skin,
        _: &mut gpui_kit::Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        None
    }
}
