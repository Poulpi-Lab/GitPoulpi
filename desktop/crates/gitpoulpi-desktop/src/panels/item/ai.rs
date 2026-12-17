//! "Write with AI" in the conversation's comment box (behind the `ai` feature): what the helper is told
//! about the item (its header, description and the entries of the timeline; the thread when answering
//! one), the panel under the mode buttons (`crate::ai::write`), and the two palette rows (`Markdown
//! Editor: Write with AI`, `Refresh the AI Context`). The draft fills the box in one undo step and the
//! preview shows it; nothing is sent until Send.

use std::rc::Rc;

use gitpoulpi_ai::hosting_reply::{convert, ReplyRequest, ReplyTarget};
use gitpoulpi_app::palette::vocab::composer::{ComposerAvail, ComposerCmd};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::md_ai::{AiContextSource, AiScope, ReplyTemplate};
use gpui_kit::{App, AppContext as _, Context, Entity, Focusable as _, Window};

use super::{Compose, ComposerMode, ItemView};
use crate::ai::write::{SourceOf, WriteAi, WriteEvent};

impl ItemView {
    /// The session the window's requests run in (the daemon the instructions and the repository are read from).
    pub fn set_session(&mut self, session: String) {
        self.session = Some(session);
    }

    /// What the helper is told: the item, the conversation shown, and what the text is for (a new comment,
    /// or an answer in the thread the reply is in).
    fn reply_template(&self) -> Result<ReplyTemplate, String> {
        let page = self
            .page
            .as_ref()
            .ok_or_else(|| msg::item_view::LOADING.get().to_string())?;
        let target = match &self.compose {
            Some(Compose::Reply {
                discussion: Some(thread),
                ..
            }) => ReplyTarget::ThreadReply {
                thread: thread.clone(),
            },
            Some(Compose::Reply { id, .. }) => ReplyTarget::ThreadReply { thread: id.clone() },
            _ => ReplyTarget::Comment,
        };
        let mut request = ReplyRequest::new(target);
        request.item = Some(convert::item_digest(&page.header));
        request.entries = convert::entries(&page.entries);
        request.flavor = convert::flavor_name(page.header.body.flavor).to_string();
        Ok(ReplyTemplate(request))
    }

    fn ai_scope(&self) -> AiScope {
        AiScope {
            session: self.session.clone().unwrap_or_else(|| {
                self.target
                    .repo_root
                    .as_deref()
                    .map(gitpoulpi_config::default_session_name_from_root)
                    .unwrap_or_default()
            }),
            root: self.target.repo_root.clone(),
        }
    }

    /// The panel, made when the comment box is open and AI is on.
    fn ensure_ai(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<WriteAi>> {
        if !crate::ai::enabled() || !self.embedded || self.compose.is_none() {
            return None;
        }
        if let Some(panel) = &self.ai {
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
        let scope = self.ai_scope();
        let panel =
            cx.new(|cx| WriteAi::new(scope, source_of, true, text_of, text_focus, window, cx));
        self._ai_sub = Some(cx.subscribe_in(
            &panel,
            window,
            |this, _, ev: &WriteEvent, window, cx| match ev {
                WriteEvent::Drafted(draft) => this.take_draft(draft, window, cx),
                WriteEvent::Closed => cx.notify(),
                WriteEvent::Say(text) => this.say(text.clone(), cx),
            },
        ));
        self.ai = Some(panel.clone());
        Some(panel)
    }

    /// The draft replaces the text as one edit of the box's history (`Ctrl+Z` gives the previous text
    /// back) and the preview shows it, to be read before it is sent.
    fn take_draft(&mut self, draft: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.composer
            .update(cx, |c, cx| c.replace_all(draft.to_string(), window, cx));
        self.mode = ComposerMode::Preview;
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// `Alt+E` / `Markdown Editor: Write with AI`: opens or closes the panel. Only the conversation inside a
    /// review's Overview has the help, as the terminal UI's (`review_view/overview.rs` binds it there and
    /// nowhere else): a conversation on its own does nothing.
    pub fn toggle_ai(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.embedded {
            return;
        }
        if !crate::ai::enabled() {
            return self.say(msg::ai_ui::OFF.get().to_string(), cx);
        }
        let Some(panel) = self.ensure_ai(window, cx) else {
            return self.say(msg::md_editor::WHY_NO_COMPOSER.get().to_string(), cx);
        };
        // A preview has no text box to write into: the text comes back first.
        if self.mode == ComposerMode::Preview {
            self.mode = ComposerMode::Write;
        }
        panel.update(cx, |p, cx| p.toggle(window, cx));
        cx.notify();
    }

    /// `Markdown Editor: Refresh the AI Context`.
    pub fn refresh_ai_context(&mut self, cx: &mut Context<Self>) {
        let Some(panel) = self.ai.clone() else {
            return self.say(msg::md_editor::WHY_NO_REPO_READ.get().to_string(), cx);
        };
        if let Some(why) = panel.read(cx).refresh_reason() {
            return self.say(why.to_string(), cx);
        }
        panel.update(cx, |p, cx| p.refresh_context(cx));
        self.say(msg::md_editor::AI_REFRESHED.get().to_string(), cx);
    }

    /// What the palette may ask of the help (`None`: no text box with the help is open).
    pub fn composer_avail(&self, cx: &App) -> Option<ComposerAvail> {
        if !crate::ai::enabled() || !self.embedded || self.compose.is_none() {
            return None;
        }
        let refresh = match &self.ai {
            Some(panel) => panel.read(cx).refresh_reason(),
            None => Some(msg::md_editor::WHY_NO_REPO_READ.get()),
        };
        Some(ComposerAvail {
            refresh,
            // The palette is the window's own over this view.
            modal: false,
        })
    }

    /// Runs a palette row on the help.
    pub fn run_composer(&mut self, cmd: ComposerCmd, window: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            ComposerCmd::WriteWithAi => self.toggle_ai(window, cx),
            ComposerCmd::RefreshContext => self.refresh_ai_context(cx),
        }
    }

    /// The panel, when it is open.
    pub(super) fn ai_panel_element(&self) -> Option<gpui_kit::AnyElement> {
        use gpui_kit::IntoElement as _;
        let panel = self.ai.as_ref()?;
        Some(panel.clone().into_any_element())
    }

    /// The button beside the mode buttons (`Alt+E` is its key), only while AI is on and only in a review's
    /// Overview (the terminal UI's conversation on its own has no help).
    pub(super) fn ai_button(
        &self,
        skin: &crate::theme::Skin,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        use gpui_kit::InteractiveElement as _;
        use gpui_kit::IntoElement as _;
        use gpui_kit::StatefulInteractiveElement as _;
        if !crate::ai::enabled() || !self.embedded {
            return None;
        }
        let open = self.ai.as_ref().is_some_and(|p| p.read(cx).is_open());
        let label = format!(
            "{}{} {}",
            if open { "\u{25CF} " } else { "" },
            crate::agent_view::SPARK,
            msg::md_editor::AI_BUTTON.get()
        );
        Some(
            super::render::button("item-ai", label, skin)
                .debug_selector(|| "item-ai".into())
                .on_click(cx.listener(|this, _, window, cx| this.toggle_ai(window, cx)))
                .into_any_element(),
        )
    }

    /// The panel is open (tests, the buttons row).
    pub fn ai_panel(&self) -> Option<&Entity<WriteAi>> {
        self.ai.as_ref()
    }

    /// The comment box went away: the panel goes with it, a run stops.
    pub(super) fn dismiss_ai(&mut self, cx: &mut Context<Self>) {
        if let Some(panel) = &self.ai {
            panel.update(cx, |p, cx| p.dismiss(cx));
        }
    }

    /// Esc while the keyboard is in the helper's panel: the panel's (stop a run, else close). False when
    /// the keyboard is elsewhere.
    pub(crate) fn ai_escape(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(panel) = self.ai.clone() else {
            return false;
        };
        if !panel.read(cx).has_focus(window, cx) {
            return false;
        }
        panel.update(cx, |p, cx| p.escape(window, cx));
        true
    }

    /// Whether the keyboard is in the helper's panel.
    pub fn ai_focused(&self, window: &Window, cx: &App) -> bool {
        self.ai
            .as_ref()
            .is_some_and(|p| p.read(cx).has_focus(window, cx))
    }
}
