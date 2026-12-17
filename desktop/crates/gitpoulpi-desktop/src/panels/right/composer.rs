//! The commit form under the working changes: summary and description, the length guide, Amend and Skip
//! hooks, the author, and the commit button.
//!
//! The rules are the terminal UI's (see `daemon::staging`): the button says why it cannot commit yet,
//! the summary counts down from 72, the repository's template pre-fills an empty form and its comment
//! lines are dropped from the message. The form clears only once the commit succeeded; a refusal (a hook,
//! nothing staged) keeps what was typed and shows the daemon's message in the status line.

use crate::zoom::zpx;
use gitpoulpi_app::commit_form::{self, CommitPlan};
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_i18n::msg;
use gpui_kit::component::{
    h_flex,
    input::{Input, Textarea},
    v_flex,
};
use gpui_kit::{
    div, Context, Focusable as _, FontWeight, InteractiveElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::RightPanel;
use crate::commands::nav_badges::NavTarget;
use crate::daemon::staging::{self, summary_remaining, SUMMARY_WARN_REMAINING};
use crate::theme::Skin;
use gpui_kit::prelude::FluentBuilder as _;

/// The sparkle glyph of the AI buttons.
const SPARK: &str = "\u{2726}";

/// How the summary counter is painted: red past the limit, amber with few characters left, muted otherwise
/// (the terminal UI's `render_summary_row`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CounterTone {
    Muted,
    Warning,
    Danger,
}

pub fn counter_tone(remaining: i64) -> CounterTone {
    if remaining < 0 {
        CounterTone::Danger
    } else if remaining <= SUMMARY_WARN_REMAINING {
        CounterTone::Warning
    } else {
        CounterTone::Muted
    }
}

impl RightPanel {
    /// The tone the summary counter is painted in now.
    pub fn counter_tone(&self) -> CounterTone {
        counter_tone(summary_remaining(self.summary_len))
    }

    /// The words on the commit button now.
    pub fn commit_label_text(&self, cx: &gpui_kit::App) -> String {
        commit_form::commit_button_label(
            self.amend,
            self.section_len(StatusSection::Staged),
            self.merging,
            self.readiness(cx),
        )
        .to_string()
    }

    /// The number the counter shows: characters left of the 72 the summary may have.
    pub fn counter_text(&self) -> String {
        summary_remaining(self.summary_len).to_string()
    }

    // ---- state -------------------------------------------------------------------------------------

    /// Whether a text field of the pane (summary, description, filter) has the keyboard.
    pub fn field_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        [
            self.summary.read(cx).focus_handle(cx),
            self.description.read(cx).focus_handle(cx),
            self.filter.read(cx).focus_handle(cx),
        ]
        .iter()
        .any(|h| h.is_focused(window))
            || self.new_file_focused(window, cx)
    }

    /// Whether the summary or the description has the keyboard (the key context `Composer`).
    pub fn composer_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        [
            self.summary.read(cx).focus_handle(cx),
            self.description.read(cx).focus_handle(cx),
        ]
        .iter()
        .any(|h| h.is_focused(window))
    }

    /// Types `reference` at the caret of the commit message field that was last used (the description when
    /// it has the keyboard, else the summary), as a word of its own, and gives the keyboard back to it.
    pub fn insert_issue_ref(
        &mut self,
        reference: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let in_description = self
            .description
            .read(cx)
            .focus_handle(cx)
            .is_focused(window);
        if in_description {
            let (text, at) = {
                let d = self.description.read(cx);
                (d.value().to_string(), d.cursor())
            };
            let typed = crate::hosting::refs::insertion(&text, at, reference);
            self.description
                .update(cx, |d, cx| d.insert(typed, window, cx));
            let handle = self.description.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        } else {
            let (text, at) = {
                let s = self.summary.read(cx);
                (s.value().to_string(), s.cursor())
            };
            let typed = crate::hosting::refs::insertion(&text, at, reference);
            self.summary.update(cx, |s, cx| s.insert(typed, window, cx));
            let handle = self.summary.read(cx).focus_handle(cx);
            handle.focus(window, cx);
        }
    }

    /// The hints of the summary and description fields (they follow the interface language).
    pub fn composer_hints(&self, cx: &gpui_kit::App) -> (String, String) {
        (
            self.summary
                .read(cx)
                .presentation()
                .placeholder()
                .to_string(),
            self.description
                .read(cx)
                .presentation()
                .placeholder()
                .to_string(),
        )
    }

    pub fn summary_text(&self, cx: &gpui_kit::App) -> String {
        self.summary.read(cx).value().to_string()
    }

    pub fn description_text(&self, cx: &gpui_kit::App) -> String {
        self.description.read(cx).value().to_string()
    }

    /// Types into the form (tests, and a template).
    pub fn set_message(
        &mut self,
        summary: &str,
        description: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.summary
            .update(cx, |s, cx| s.set_value(summary.to_string(), window, cx));
        self.description
            .update(cx, |s, cx| s.set_value(description.to_string(), window, cx));
        self.summary_len = summary.chars().count();
        cx.notify();
    }

    /// An agent's proposal: `summary` and `description` are typed into the form and the keyboard goes to the
    /// summary. Nothing is committed: the user's own commit is the only confirm; emptying the form rejects.
    pub fn agent_propose_message(
        &mut self,
        summary: &str,
        description: &str,
        mark: crate::agent_view::proposal::Mark,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_message(summary, description, window, cx);
        mark.set_proposed(&format!("{summary}\n\n{description}"));
        self.proposal = Some(mark);
        self.focus_summary(window, cx);
    }

    /// Whether the form holds any text (a proposal is rejected once it does not).
    pub fn has_message(&self, cx: &gpui_kit::App) -> bool {
        !self.summary.read(cx).value().trim().is_empty() || self.has_description(cx)
    }

    /// The agent whose proposal filled the form in, while the form still holds text.
    pub fn proposed_by(&self, cx: &gpui_kit::App) -> Option<String> {
        self.proposal
            .as_ref()
            .filter(|_| self.has_message(cx))
            .map(|m| m.client())
    }

    pub fn is_amending(&self) -> bool {
        self.amend
    }

    pub fn skips_hooks(&self) -> bool {
        self.skip_hooks
    }

    /// The identity the commit is made as, when the repository configures one.
    pub fn author(&self) -> Option<&str> {
        self.author.as_deref()
    }

    pub fn toggle_amend(&mut self, cx: &mut Context<Self>) {
        self.amend = !self.amend;
        cx.notify();
    }

    pub fn toggle_skip_hooks(&mut self, cx: &mut Context<Self>) {
        self.skip_hooks = !self.skip_hooks;
        cx.notify();
    }

    /// `Path` or `Tree` for the lists (`m`).
    pub fn toggle_tree(&mut self, cx: &mut Context<Self>) {
        self.set_tree(!self.is_tree(), cx);
    }

    /// Path (`false`) or Tree for what the pane shows: the working-changes lists have their own setting
    /// (default Tree), the commit's changed files theirs (default Path).
    pub fn set_tree(&mut self, tree: bool, cx: &mut Context<Self>) {
        if matches!(self.mode, super::Mode::Wip) {
            self.status_tree = tree;
            cx.notify();
        } else {
            self.tree = tree;
            self.rebuild_rows(cx);
        }
    }

    pub fn is_tree(&self) -> bool {
        if matches!(self.mode, super::Mode::Wip) {
            self.status_tree
        } else {
            self.tree
        }
    }

    /// What the summary says: the WIP row's field typed it (`panels/log/wip_field.rs`). The text is copied
    /// without a change event, so it never comes back to the field it came from.
    pub fn set_summary_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.summary.read(cx).value() == text {
            return;
        }
        self.summary
            .update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        self.summary_len = text.chars().count();
        cx.notify();
    }

    /// Enter in the summary (or the WIP row's field) moves on to the description; `Ctrl+Enter` commits.
    pub fn summary_enter(&mut self, secondary: bool, window: &mut Window, cx: &mut Context<Self>) {
        if secondary {
            self.commit(window, cx);
        } else {
            self.description.read(cx).focus_handle(cx).focus(window, cx);
        }
    }

    /// `c`: the keyboard goes to the summary.
    pub fn focus_summary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.summary.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// The operation git has stopped in: a stopped merge is committed with nothing staged, and its message
    /// fills the form (`offer_merge_message`).
    pub fn set_operation(
        &mut self,
        state: Option<gitpoulpi_core::domain::OperationState>,
        cx: &mut Context<Self>,
    ) {
        if self.operation == state {
            return;
        }
        self.merging = matches!(
            state,
            Some(gitpoulpi_core::domain::OperationState::Merge { .. })
        );
        self.operation = state;
        self.offer_merge_message(cx);
        cx.notify();
    }

    /// A merge in progress (stopped on conflicts, or `--no-commit`) offers its message (`MERGE_MSG`, else
    /// git's wording) to the form once, and only to an empty form or one still holding an earlier fill:
    /// typed text is never replaced. When the merge ends, a fill nobody touched is cleared. The terminal
    /// UI's rule (`merge_fill_step`), read again on every refresh; the file read is off the render thread.
    pub(super) fn offer_merge_message(&mut self, cx: &mut Context<Self>) {
        if !self.merging && self.merge_fill.is_none() {
            return;
        }
        let root = self.backend.repo_root();
        let state = self.operation.clone();
        let comment_char = self.settings.comment_char;
        cx.spawn(async move |this, cx| {
            let read = state.clone();
            let message = cx
                .background_executor()
                .spawn(async move {
                    gitpoulpi_link::commit_settings::merge_commit_message(
                        &root,
                        &read,
                        comment_char,
                    )
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                // The operation moved on meanwhile: its own offer follows.
                if this.operation != state {
                    return;
                }
                let (summary, description) = (this.summary_text(cx), this.description_text(cx));
                let step = gitpoulpi_link::commit_settings::merge_fill_step(
                    &mut this.merge_fill,
                    message,
                    (&summary, &description),
                    this.amend,
                );
                use gitpoulpi_link::commit_settings::ComposerFill;
                match step {
                    ComposerFill::Keep => {
                        if !this.merging {
                            this.apply_template(cx);
                        }
                    }
                    ComposerFill::Fill(summary, description) => {
                        this.with_window(cx, move |this, window, cx| {
                            this.set_message(&summary, &description, window, cx)
                        });
                    }
                    // The merge is over: the form is empty again, and an empty form takes the template.
                    ComposerFill::Clear => this.with_window(cx, |this, window, cx| {
                        this.set_message("", "", window, cx);
                        this.apply_template(cx);
                    }),
                }
            });
        })
        .detach();
    }

    /// Commit merge (the banner's Continue, Edit WIP message): an empty summary takes the merge's message,
    /// the one the form was offered (`offer_merge_message`), else git's wording from the merge's names.
    pub fn fill_empty_with_merge_message(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(gitpoulpi_core::domain::OperationState::Merge {
            head_name,
            their_label,
        }) = &self.operation
        else {
            return;
        };
        if !self.summary_text(cx).trim().is_empty() {
            return;
        }
        let message = self
            .merge_fill
            .as_ref()
            .map(|f| f.message.clone())
            .unwrap_or_else(|| {
                gitpoulpi_link::commit_settings::default_merge_message(
                    their_label,
                    head_name.as_deref(),
                )
            });
        let (summary, description) = gitpoulpi_session::split_template(&message);
        let description = if self.has_description(cx) {
            self.description_text(cx)
        } else {
            description
        };
        self.set_message(&summary, &description, window, cx);
    }

    /// Whether the form is ready to commit, the shared rule (`gitpoulpi_app::commit_form`).
    fn readiness(&self, cx: &gpui_kit::App) -> Result<(), gitpoulpi_i18n::M> {
        commit_form::commit_readiness(
            self.summary.read(cx).value().as_ref(),
            self.amend,
            self.section_len(StatusSection::Staged),
            self.merging,
            self.conflict_count(),
        )
    }

    /// Why the button cannot commit yet (`None`: it can), the terminal UI's order.
    pub fn commit_blocker(&self, cx: &gpui_kit::App) -> Option<&'static str> {
        self.readiness(cx).err().map(|m| m.get())
    }

    // ---- the repository's settings -----------------------------------------------------------------

    /// Reads the settings the form depends on (template, comment character, identity) and pre-fills an
    /// empty form with the template when the repository asks for it.
    pub(super) fn load_commit_context(&mut self, cx: &mut Context<Self>) {
        let fut = self.backend.repo_config();
        let root = self.backend.repo_root();
        cx.spawn(async move |this, cx| {
            let config = fut.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.settings = staging::commit_settings(&root, &config);
                this.author = staging::author_line(&config);
                if !this.template_applied {
                    this.skip_hooks = this.settings.skip_hooks_default;
                }
                this.apply_template(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn apply_template(&mut self, cx: &mut Context<Self>) {
        let empty = self.summary.read(cx).value().is_empty() && !self.has_description(cx);
        // A merge's message comes first (`offer_merge_message`): the template waits for the merge to end.
        if !self.settings.template_apply || self.template_applied || !empty || self.merging {
            return;
        }
        let (summary, description) = self.settings.template_fields();
        if summary.is_empty() && description.is_empty() {
            return;
        }
        self.template_applied = true;
        self.with_window(cx, move |this, window, cx| {
            this.set_message(&summary, &description, window, cx)
        });
    }

    /// A squash merge left git's message (`SQUASH_MSG`): an empty form opens with it, once per squash (the user
    /// may then empty it on purpose). The terminal UI offers it on every refresh the same way; the read is
    /// off the render thread.
    pub(super) fn offer_squash_message(&mut self, cx: &mut Context<Self>) {
        let empty = self.summary.read(cx).value().is_empty() && !self.has_description(cx);
        if self.amend || self.composer_has_focus || !empty {
            return;
        }
        let root = self.backend.repo_root();
        let seen = self.squash_seen;
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { gitpoulpi_link::commit_settings::squash_message(&root) })
                .await;
            let Some((stamp, message)) = found else {
                return;
            };
            if seen == Some(stamp) {
                return;
            }
            let _ = this.update(cx, |this, cx| {
                let empty = this.summary.read(cx).value().is_empty() && !this.has_description(cx);
                if this.amend
                    || this.composer_has_focus
                    || !empty
                    || this.squash_seen == Some(stamp)
                {
                    return;
                }
                this.squash_seen = Some(stamp);
                let (summary, description) = gitpoulpi_session::split_template(&message);
                this.with_window(cx, move |this, window, cx| {
                    this.set_message(&summary, &description, window, cx)
                });
            });
        })
        .detach();
    }

    fn has_description(&self, cx: &gpui_kit::App) -> bool {
        !self.description.read(cx).value().is_empty()
    }

    /// Runs `f` with the window once the current update is over (a link wake has no window of its own).
    fn with_window(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let me = cx.weak_entity();
        cx.defer(move |cx| {
            let Some(window) = cx.windows().first().copied() else {
                return;
            };
            let _ = window.update(cx, move |_, window, cx| {
                let _ = me.update(cx, |this, cx| f(this, window, cx));
            });
        });
    }

    // ---- committing --------------------------------------------------------------------------------

    /// The commit button, `Ctrl+Enter` in a field: commits the staged changes with the form's message.
    /// When it cannot, the status line (and the button) says why; nothing is sent.
    pub fn commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.commit_ticket.is_some() {
            return;
        }
        if let Some(why) = self.commit_blocker(cx) {
            if self.summary.read(cx).value().trim().is_empty() {
                self.focus_summary(window, cx);
            }
            return self.say(why, cx);
        }
        let summary = self.summary_text(cx);
        let description = self.description_text(cx);
        let strip = self
            .settings
            .strip_comments
            .then_some(self.settings.comment_char);
        let (message, sent) =
            match commit_form::plan_commit(&summary, &description, self.amend, strip) {
                CommitPlan::Rejected(error) => return self.say(error, cx),
                CommitPlan::Commit { message, status } => (message, status),
            };
        if let Some(mark) = &self.proposal {
            mark.confirm(&format!("{summary}\n\n{description}"));
        }
        let action = staging::commit_action(message, self.amend, self.skip_hooks, &self.settings);
        // A sequence run armed its commit step: the outcome is reported under its ticket too, and the
        // commit carries the run's mark so the journal groups it with the run's other steps.
        self.run_ticket = gitpoulpi_link::take_armed_for_dialog();
        let ticket = gitpoulpi_link::issue();
        if self.run_ticket.is_some() {
            if let Some(origin) = crate::sequence_run::current_origin() {
                gitpoulpi_link::set_origin(ticket, origin);
            }
        }
        self.backend
            .submitting(|link| link.submit_as(Some(ticket), action));
        self.commit_ticket = Some(ticket);
        self.say(sent, cx);
        cx.notify();
    }

    /// `Ctrl+G Enter` and `Ctrl+G c`: commit when the form is ready, else take the keyboard to the
    /// summary and say what is missing (the terminal UI's behaviour).
    pub fn commit_now(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The command shows the working changes first when there are any: still on a commit, the tree is
        // clean, and the terminal UI's composer (always there) answers that nothing is staged.
        if !self.shows_working_changes() {
            return self.say(msg::composer::NEED_STAGED.get(), cx);
        }
        match self.readiness(cx) {
            Ok(()) => self.commit(window, cx),
            Err(why) => {
                self.focus_summary(window, cx);
                // Missing staged files is said as is; else the shortcut that commits from the field.
                if why == msg::composer::NEED_STAGED {
                    self.say(why.get(), cx);
                } else {
                    let key = gitpoulpi_app::keymap::current()
                        .shown_labels(gitpoulpi_app::keymap::Action::ComposerCommit)
                        .into_iter()
                        .next()
                        .unwrap_or_default();
                    self.say(msg::input::commit_now_hint(key), cx);
                }
            }
        }
    }

    /// Reads what became of the commit that was sent: on success the form clears (and the Log, which the
    /// daemon's refresh reloads, shows the new commit); on a failure the text stays for another try.
    pub fn settle(&mut self, cx: &mut Context<Self>) {
        use gitpoulpi_link::StepOutcome;
        let Some(ticket) = self.commit_ticket else {
            return;
        };
        for outcome in gitpoulpi_link::take_for(ticket) {
            if outcome.is_final() {
                if let Some(run) = self.run_ticket.take() {
                    gitpoulpi_link::report_ticket(Some(run), outcome.clone());
                }
            }
            match outcome {
                StepOutcome::Ok(_) => {
                    self.commit_ticket = None;
                    self.template_applied = false;
                    self.with_window(cx, |this, window, cx| {
                        this.set_message("", "", window, cx);
                        this.amend = false;
                        this.skip_hooks = this.settings.skip_hooks_default;
                        cx.notify();
                    });
                }
                StepOutcome::Failed { .. } | StepOutcome::Canceled => self.commit_ticket = None,
                StepOutcome::NeedsUser(_) => {}
            }
        }
        cx.notify();
    }

    /// Whether a commit was sent and has no answer yet.
    pub fn commit_pending(&self) -> bool {
        self.commit_ticket.is_some()
    }

    // ---- the view ----------------------------------------------------------------------------------

    /// The "compose commits" button at the right end of the options row, and the sparkle that drafts the
    /// message in the summary row; both absent while AI is off. They run the same commands as the palette
    /// and the keys.
    #[cfg(feature = "ai")]
    fn ai_on(&self) -> bool {
        crate::ai::enabled()
    }

    #[cfg(not(feature = "ai"))]
    fn ai_on(&self) -> bool {
        false
    }

    /// The summary row's buttons and counter: `#` (an issue reference), the sparkle (draft the message) and
    /// the characters left (the terminal UI's `render_summary_row`).
    fn summary_tail(&self, skin: &Skin, staged: usize, cx: &mut Context<Self>) -> gpui_kit::Div {
        let remaining = summary_remaining(self.summary_len);
        let counter_color = match counter_tone(remaining) {
            CounterTone::Danger => skin.danger,
            CounterTone::Warning => skin.warning,
            CounterTone::Muted => skin.muted,
        };
        h_flex()
            .flex_none()
            .gap(zpx(6.0))
            .items_center()
            // The `#` button: types an issue reference into the message (Alt+R).
            .child(
                div()
                    .debug_selector(|| "composer-issue-ref".to_string())
                    .id("issue-ref")
                    .px_1()
                    .rounded(zpx(2.0))
                    .text_xs()
                    .text_color(skin.accent)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.hover))
                    .child("#\u{25BE}")
                    .on_click(cx.listener(|_, _, window, cx| {
                        crate::commands::run_later(
                            crate::commands::Command::Action(
                                gitpoulpi_app::keymap::Action::ComposerInsertIssueRef,
                            ),
                            window,
                            cx,
                        );
                    })),
            )
            .when(self.ai_on(), |d| {
                d.child(
                    div()
                        .debug_selector(|| "composer-ai-message".to_string())
                        .id("ai-message")
                        .px_1()
                        .rounded(zpx(2.0))
                        .text_xs()
                        .text_color(if staged > 0 { skin.ai } else { skin.muted })
                        .cursor_pointer()
                        .hover(|d| d.bg(skin.hover))
                        .child(SPARK)
                        .on_click(cx.listener(|_, _, window, cx| {
                            crate::commands::run_later(
                                crate::commands::Command::Palette(
                                    gitpoulpi_app::palette::PaletteCommand::AiGenerateCommitMessage,
                                ),
                                window,
                                cx,
                            );
                        })),
                )
            })
            .child(
                div()
                    .debug_selector(|| "summary-counter".to_string())
                    .id("summary-counter")
                    .text_xs()
                    .text_color(counter_color)
                    .child(format!("{remaining}")),
            )
    }

    /// The commit form, laid out as the terminal UI's composer: a rule, "[ ] Amend previous commit" (the AI
    /// compose button at its right end), "[ ] Skip hooks", the box holding Summary (with `#`, the sparkle and
    /// the counter) over Description, and the full-width commit button.
    /// "Compose commits with AI" at a width, the terminal UI's `render_compose_button`: the long label when
    /// it fits after the whole Amend label, then the short one, then the sparkle alone (the Amend label
    /// keeps its words; the button shrinks, never the other way round).
    fn compose_label(&self, window: &gpui_kit::Window) -> String {
        let room = self.wip_room.get();
        let style = window.text_style();
        let measure = |text: &str, size: f32| -> f32 {
            let run = gpui_kit::TextRun {
                len: text.len(),
                font: style.font(),
                color: gpui_kit::Hsla::default(),
                background_color: None,
                underline: None,
                strikethrough: None,
            };
            window
                .text_system()
                .shape_line(text.to_string().into(), zpx(size), &[run], None)
                .width
                .as_f32()
        };
        let amend =
            measure("[x]", 14.0) + zpx(6.0).as_f32() + measure(msg::composer::AMEND.get(), 14.0);
        let fits = |label: &str| {
            room <= 0.0
                || amend + zpx(12.0).as_f32() + measure(label, 12.0) + zpx(8.0).as_f32() <= room
        };
        let long = format!("{SPARK} {}", msg::composer::COMPOSE_LONG.get());
        let short = format!("{SPARK} {}", msg::composer::COMPOSE_SHORT.get());
        if fits(&long) {
            long
        } else if fits(&short) {
            short
        } else {
            SPARK.to_string()
        }
    }

    pub(super) fn composer_view(
        &self,
        window: &gpui_kit::Window,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::Div {
        let compose_text = self.compose_label(window);
        let staged = self.section_len(StatusSection::Staged);
        let blocker = self.commit_blocker(cx);
        let ready = blocker.is_none() && self.commit_ticket.is_none();
        let label =
            commit_form::commit_button_label(self.amend, staged, self.merging, self.readiness(cx));
        let check = |id: &'static str, on: bool, text: &str| {
            h_flex()
                .debug_selector(move || format!("composer-{id}"))
                .id(id)
                .min_w_0()
                .overflow_hidden()
                .gap(zpx(6.0))
                .text_sm()
                .text_color(if on { skin.warning } else { skin.muted })
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(div().flex_none().child(if on { "[x]" } else { "[ ]" }))
                .child(div().min_w_0().truncate().child(text.to_string()))
        };
        let focused = self.composer_has_focus;
        v_flex()
            .flex_none()
            .gap(zpx(4.0))
            .child(div().h(zpx(1.0)).w_full().bg(skin.muted))
            .child(
                h_flex()
                    .justify_between()
                    .items_center()
                    .child(
                        check("amend", self.amend, msg::composer::AMEND.get())
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_amend(cx))),
                    )
                    .when(self.ai_on(), |d| {
                        d.child(
                            div()
                                .debug_selector(|| "composer-ai-compose".to_string())
                                .id("ai-compose")
                                .flex_none()
                                .px_1()
                                .rounded(zpx(2.0))
                                .text_xs()
                                .text_color(skin.ai)
                                .cursor_pointer()
                                .hover(|d| d.bg(skin.hover))
                                .child(compose_text)
                                .on_click(cx.listener(|_, _, window, cx| {
                                    crate::commands::run_later(
                                        crate::commands::Command::Palette(
                                            gitpoulpi_app::palette::PaletteCommand::AiComposeCommits,
                                        ),
                                        window,
                                        cx,
                                    );
                                })),
                        )
                    }),
            )
            .child(
                check("hooks", self.skip_hooks, msg::composer::SKIP_HOOKS.get())
                    .on_click(cx.listener(|this, _, _, cx| this.toggle_skip_hooks(cx))),
            )
            .child(
                v_flex()
                    .debug_selector(|| "composer-box".to_string())
                    .border_1()
                    .border_color(if focused { skin.border_focused } else { skin.muted })
                    .rounded(zpx(3.0))
                    .child(
                        h_flex()
                            .debug_selector(|| "composer-summary".to_string())
                            .relative()
                            .items_center()
                            .child(
                                div().flex_1().min_w_0().child(
                                    Input::new(&self.summary).appearance(false).bordered(false),
                                ),
                            )
                            .child(self.summary_tail(skin, staged, cx))
                            .children(self.badge_of(NavTarget::ComposerSummary, skin, cx)),
                    )
                    .child(div().h(zpx(1.0)).w_full().bg(skin.muted))
                    .child(
                        div()
                            .debug_selector(|| "composer-description".to_string())
                            .child(Textarea::new(&self.description).appearance(false).bordered(false)),
                    ),
            )
            .child(
                div()
                    .debug_selector(|| "composer-commit".to_string())
                    .id("commit")
                    .h(zpx(28.0))
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .font_weight(FontWeight::BOLD)
                    .bg(if ready { skin.local } else { skin.tb_disabled_bg })
                    .text_color(if ready { skin.on_accent } else { skin.disabled })
                    .when(ready, |d| d.cursor_pointer())
                    .child(label)
                    .on_click(cx.listener(|this, _, window, cx| this.commit(window, cx))),
            )
    }
}
