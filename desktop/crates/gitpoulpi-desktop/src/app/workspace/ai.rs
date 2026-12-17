//! What the window does about the AI commands: start a request for the repository it shows and apply the
//! answer here, in the window that asked (`crate::ai`). The commit form takes a drafted message, the
//! stash form a drafted name, an explanation opens in a popup, a plan opens the review of the composer,
//! and a resolution goes into the merge view's Output.

use gitpoulpi_i18n::msg;
use gpui_kit::{Context, Entity, Window};

use super::Workspace;

/// Files the "Resolve the conflicts first" box names before "and N more".
const CONFLICTS_LISTED: usize = 8;

/// One letter for a button: the first character of its catalogue word, lowercased (the terminal UI's
/// `guide_dialog::key_of`).
fn key_of(m: gitpoulpi_i18n::M) -> char {
    m.get()
        .chars()
        .next()
        .unwrap_or(' ')
        .to_lowercase()
        .next()
        .unwrap_or(' ')
}

/// "Send anyway (S)": the label with its key.
fn labelled(label: &str, key: char) -> String {
    format!("{label} ({})", key.to_uppercase())
}
use crate::ai::{self, AiAnswer, AiOutcome, AiRequest, ExplainTarget};
use crate::commands::ai_ops::AiOp;
use crate::form_dialog::FormView;

impl Workspace {
    /// Runs an AI command on this window.
    pub fn run_ai_op(&mut self, op: AiOp, window: &mut Window, cx: &mut Context<Self>) {
        if !ai::enabled() {
            return self.say(msg::input::AI_OFF.get(), cx);
        }
        match op {
            AiOp::CommitMessage => self.start_ai(AiRequest::CommitMessage, window, cx),
            AiOp::StashMessage => {
                // The command opens the stash form and fills its field once the answer is there.
                self.start_stash(window, cx);
                self.start_ai(AiRequest::StashMessage, window, cx);
            }
            AiOp::Explain => match self.log.read(cx).selected_commit() {
                Some(_) => self.explain_commit(window, cx),
                None => self.explain_wip(window, cx),
            },
            AiOp::ExplainWip => self.explain_wip(window, cx),
            AiOp::ExplainCommit => self.explain_commit(window, cx),
            AiOp::Compose => {
                if !self.command_state(window, cx).has_wip {
                    return self.say(msg::input::NO_CHANGES_TO_SPLIT.get(), cx);
                }
                self.start_ai(AiRequest::Compose, window, cx)
            }
            AiOp::MergeSuggest => self.suggest_resolution(window, cx),
            AiOp::SplitCommit => self.ai_split_selected(window, cx),
            AiOp::ComposeApply
            | AiOp::PopupCopy
            | AiOp::EditProfile
            | AiOp::InsertPromptVariable => {}
        }
    }

    /// "AI: Split Selected Commit": asks for a plan for the selected commit; the answer opens the split editor
    /// on it (see `apply_ai`).
    fn ai_split_selected(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(oid) = self.log.read(cx).selected_commit() else {
            return self.say(msg::worktree_manage::SELECT_A_COMMIT.get(), cx);
        };
        let (graph, refs) = self.log.read(cx).history_facts();
        if let Err(why) = gitpoulpi_app::reword::split_precheck(&graph, &refs, oid) {
            return self.say(why, cx);
        }
        let short = crate::daemon::commit_ops::short(oid);
        self.start_ai(AiRequest::SplitCommit { oid, short }, window, cx);
    }

    fn explain_wip(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.command_state(window, cx).has_wip {
            return self.say(msg::input::NO_CHANGES_TO_EXPLAIN.get(), cx);
        }
        self.start_ai(AiRequest::Explain(ExplainTarget::Wip), window, cx);
    }

    fn explain_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (oid, message) = {
            let log = self.log.read(cx);
            (log.selected_commit(), log.selected_message())
        };
        let Some(oid) = oid else {
            return self.say(msg::worktree_manage::SELECT_A_COMMIT.get(), cx);
        };
        let short = crate::daemon::commit_ops::short(oid);
        let target = ExplainTarget::Commit {
            oid,
            message: message.unwrap_or_default(),
            short,
        };
        self.start_ai(AiRequest::Explain(target), window, cx);
    }

    fn suggest_resolution(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use msg::merge as tr;
        let Some(view) = self.merge_view().cloned() else {
            return self.say(tr::REASON_NO_EDITOR.get(), cx);
        };
        let Some((conflict, context)) = view.read(cx).ai_context() else {
            return self.say(tr::MSG_AI_NO_TEXT.get(), cx);
        };
        let (bytes, limit) = (
            context.size(),
            ai::config().limits.conflict_bytes_in_force(),
        );
        let request = AiRequest::ResolveConflict {
            path: context.path.clone(),
            conflict,
            context: Box::new(context),
            oversize_ok: false,
        };
        if bytes > limit {
            return self.ask_oversize_conflict(request, bytes, limit, window, cx);
        }
        self.start_ai(request, window, cx);
    }

    /// A conflict over `ai.limits.conflict_bytes` asks before it is sent: the terminal UI's "Conflict too
    /// large to send" box, with a letter on each button (Send anyway (S), Open setting (O), Cancel (C)).
    /// The focus lands on "Open setting": sending data out is never one Enter away.
    fn ask_oversize_conflict(
        &mut self,
        request: AiRequest,
        bytes: usize,
        limit: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::dialogs::{self, Choice, Spec};
        use msg::ai_limits as m;
        let AiRequest::ResolveConflict {
            path,
            conflict,
            context,
            ..
        } = request
        else {
            return;
        };
        let body = m::too_large_body(
            &path,
            ai::questions::size_text(bytes),
            ai::questions::size_text(limit),
            "ai.limits.conflict_bytes",
        );
        let (send, open, cancel) = (
            key_of(m::KEY_SEND),
            key_of(m::KEY_OPEN),
            key_of(m::KEY_CANCEL),
        );
        let this = cx.entity().downgrade();
        // Esc, the cross and a click outside answer Cancel, as the terminal's box does.
        let dismissed = this.clone();
        let dismiss = crate::dialogs::dismissed_with(cx, move |cx| {
            let _ = dismissed.update(cx, |ws, cx| ws.say(msg::input::CANCELED.get(), cx));
        });
        dialogs::open_buttons(
            window,
            cx,
            Spec {
                title: m::TOO_LARGE_TITLE.get().to_string(),
                lines: vec![body],
                choices: vec![
                    Choice::new(labelled(m::SEND_ANYWAY.get(), send)).key(send),
                    Choice::new(labelled(m::OPEN_SETTING.get(), open)).key(open),
                    Choice::new(labelled(msg::dialog::CANCEL.get(), cancel)).key(cancel),
                ],
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            1,
            move |ix, cx| {
                let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied())
                else {
                    return;
                };
                // The answer runs inside the dialog's own window update: the window is touched once
                // that is done.
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| match ix {
                        0 => {
                            let request = AiRequest::ResolveConflict {
                                path,
                                conflict,
                                context,
                                oversize_ok: true,
                            };
                            let _ = this.update(cx, |ws, cx| ws.start_ai(request, window, cx));
                        }
                        1 => {
                            crate::settings::open_key("ai.limits.conflict_bytes", window, cx);
                        }
                        _ => {
                            let _ =
                                this.update(cx, |ws, cx| ws.say(msg::input::CANCELED.get(), cx));
                        }
                    });
                });
            },
            dismiss,
        );
    }

    /// The files that still have conflicts, `/`-separated, in the merge editor's order.
    fn conflicted_files(&self, cx: &Context<Self>) -> Vec<String> {
        self.right
            .read(cx)
            .conflicted_paths()
            .iter()
            .map(|p| p.to_string_lossy().replace('\\', "/"))
            .collect()
    }

    /// The AI commit composer cannot split changes while files have conflicts: the terminal UI's "Resolve
    /// the conflicts first" box lists them (eight at most, then "and N more") with Resolve conflicts (R),
    /// which opens the merge editor, and Cancel (C). True when the box is up and the request stops here.
    fn block_on_conflicts(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        use crate::dialogs::{self, Choice, Spec};
        use msg::conflict_guard as m;
        let files = self.conflicted_files(cx);
        if files.is_empty() {
            return false;
        }
        let mut lines = vec![m::count(files.len() as u64), String::new()];
        lines.extend(
            files
                .iter()
                .take(CONFLICTS_LISTED)
                .map(|f| format!("  {f}")),
        );
        if files.len() > CONFLICTS_LISTED {
            lines.push(format!(
                "  {}",
                m::more((files.len() - CONFLICTS_LISTED) as u64)
            ));
        }
        lines.push(String::new());
        lines.push(m::COMPOSE_HINT.get().to_string());
        let (resolve, cancel) = (key_of(m::KEY_RESOLVE), key_of(m::KEY_CANCEL));
        let this = cx.entity().downgrade();
        // Esc, the cross and a click outside answer Cancel, as the terminal's box does.
        let dismissed = this.clone();
        let dismiss = crate::dialogs::dismissed_with(cx, move |cx| {
            let _ = dismissed.update(cx, |ws, cx| ws.say(msg::input::CANCELED.get(), cx));
        });
        dialogs::open_buttons(
            window,
            cx,
            Spec {
                title: m::TITLE.get().to_string(),
                lines,
                choices: vec![
                    Choice::new(labelled(m::RESOLVE.get(), resolve)).key(resolve),
                    Choice::new(labelled(msg::dialog::CANCEL.get(), cancel)).key(cancel),
                ],
                hint: String::new(),
                highlight_first: false,
                yes_no_keys: false,
            },
            0,
            move |ix, cx| {
                let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied())
                else {
                    return;
                };
                // The answer runs inside the dialog's own window update: the window is touched once
                // that is done.
                cx.defer(move |cx| {
                    let _ = window.update(cx, |_, window, cx| {
                        let _ = this.update(cx, |ws, cx| match ix {
                            0 => ws.open_view(crate::app::View::Merge(None), window, cx),
                            _ => ws.say(msg::input::CANCELED.get(), cx),
                        });
                    });
                });
            },
            dismiss,
        );
        true
    }

    /// Starts `request`; the answer is applied here when it comes.
    pub fn start_ai(&mut self, request: AiRequest, window: &mut Window, cx: &mut Context<Self>) {
        // The composer waits for the conflicts to be resolved: the box explains it, nothing is sent.
        if ai::enabled()
            && matches!(request, AiRequest::Compose)
            && self.block_on_conflicts(window, cx)
        {
            return;
        }
        match self.try_start_ai(request, window, cx) {
            // A running request is named by the status line until its answer lands.
            Ok(line) => self.say(line, cx),
            Err(why) => self.say(why, cx),
        }
    }

    /// Starts `request` like [`Self::start_ai`] but hands the refusal (AI off, busy, no profile) back to a
    /// caller that says it somewhere else than the status line.
    pub fn try_start_ai(
        &mut self,
        request: AiRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let this = cx.entity().downgrade();
        let backend = self.backend.clone();
        ai::start(request, &backend, window, cx, move |outcome, window, cx| {
            let _ = this.update(cx, |ws, cx| ws.apply_ai(outcome, window, cx));
        })
    }

    /// Applies what a request answered, in this window.
    fn apply_ai(&mut self, outcome: AiOutcome, window: &mut Window, cx: &mut Context<Self>) {
        use msg::window as w;
        let (request, answer) = match outcome {
            AiOutcome::Canceled(request) => {
                if let AiRequest::ResolveConflict { .. } = request {
                    if let Some(view) = self.merge_view().cloned() {
                        view.update(cx, |v, cx| {
                            v.set_ai_note(msg::merge::MSG_AI_CANCELED.get().to_string(), cx)
                        });
                    }
                }
                if let AiRequest::PullRequest { .. } = request {
                    crate::hosting::pull_ai::generated(Err("canceled".into()), window, cx);
                }
                if let AiRequest::WorktreeName { .. } = request {
                    super::worktree_form::ai_failed("canceled", cx);
                }
                return self.say(w::AI_CANCELED.get(), cx);
            }
            AiOutcome::Done(request, answer) => (request, answer),
        };
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => {
                if let AiRequest::PullRequest { .. } = request {
                    crate::hosting::pull_ai::generated(Err(why), window, cx);
                    return crate::commands::status::clear(cx);
                }
                // The terminal UI's explanation popup says why there is none, in the danger colour and
                // with no hint, and the status line stays empty (`tick.rs`, `fill_popup(Err)`).
                if let AiRequest::Explain(target) = &request {
                    ai::apply::show_error(explain_title(target), &why, window, cx);
                    return crate::commands::status::clear(cx);
                }
                if let AiRequest::WorktreeName { .. } = request {
                    super::worktree_form::ai_failed(&why, cx);
                    return crate::commands::status::clear(cx);
                }
                // The changes could not be read for the AI: the plain editor asks again and says why if it
                // fails too.
                if let AiRequest::SplitCommit { oid, .. } = &request {
                    self.open_split(*oid, None, window, cx);
                }
                if let AiRequest::ResolveConflict { .. } = request {
                    if let Some(view) = self.merge_view().cloned() {
                        view.update(cx, |v, cx| {
                            v.set_ai_note(msg::merge::msg_ai_failed(&why), cx)
                        });
                    }
                }
                // The status line already shows the failure (`ai::run`).
                return cx.notify();
            }
        };
        match (request, answer) {
            (_, AiAnswer::CommitMessage(message)) => {
                self.right.update(cx, |r, cx| {
                    r.set_message(&message.summary, &message.description, window, cx);
                    r.focus_summary(window, cx);
                });
                self.say(w::AI_WROTE_COMMIT.get(), cx);
            }
            (AiRequest::Explain(target), AiAnswer::Explanation(text)) => {
                ai::apply::show_text(explain_title(&target), text, window, cx);
                self.say(w::AI_EXPLANATION_READY.get(), cx);
            }
            (_, AiAnswer::StashMessage(text)) => {
                // Only when the stash form is still open: nothing else wants the text.
                if let Some(form) = crate::form_dialog::current(cx) {
                    form.update(cx, |f, cx| f.set_text(0, &text, window, cx));
                    self.say(w::AI_WROTE_STASH.get(), cx);
                }
            }
            (_, AiAnswer::Plan(plan)) => {
                let this = cx.entity().downgrade();
                let view =
                    ai::compose::build(plan, self.backend.clone(), cx, move |commits, _, cx| {
                        let _ = this.update(cx, |ws, cx| ws.create_composed(commits, cx));
                    });
                self.show_compose(view, window, cx);
                self.say(w::AI_PROPOSED_PLAN.get(), cx);
            }
            (AiRequest::ResolveConflict { path, conflict, .. }, AiAnswer::Resolution(lines)) => {
                use msg::merge as tr;
                let shown = self
                    .merge_view()
                    .cloned()
                    .filter(|v| v.read(cx).path().to_string_lossy().replace('\\', "/") == path);
                let line = match shown {
                    Some(view) => {
                        let put = view.update(cx, |v, cx| v.put_suggestion(conflict, &lines, cx));
                        if put {
                            tr::msg_ai_done(conflict as u64 + 1)
                        } else {
                            tr::MSG_AI_DROPPED.get().to_string()
                        }
                    }
                    None => tr::MSG_AI_DROPPED.get().to_string(),
                };
                if let Some(view) = self.merge_view().cloned() {
                    view.update(cx, |v, cx| v.set_ai_note(line.clone(), cx));
                }
                self.say(line, cx);
            }
            (_, AiAnswer::Split { source, plan }) => self.open_ai_split(*source, plan, window, cx),
            // The Create pull request form's "Generate title and description".
            (_, AiAnswer::PullRequest(text)) => {
                crate::hosting::pull_ai::generated(Ok((text.title, text.description)), window, cx);
                self.say(w::AI_WROTE_PR.get(), cx);
            }
            // The Create worktree form's "Name with AI": the open form takes the names.
            (_, AiAnswer::WorktreeName(names)) => {
                super::worktree_form::ai_named(names, window, cx);
                crate::commands::status::clear(cx);
            }
            // The rules answer is the workbench's (it asked itself, `history::rewrite::ai_rules`); the
            // rest are the pull-request, worktree-name, script and sequence drafts of other areas.
            _ => {}
        }
    }

    /// The reviewed plan, as ONE undo entry: unstage everything, then per commit stage its files and
    /// commit. A failure part-way stops and the link says how many commits were made.
    fn create_composed(&mut self, commits: Vec<(String, Vec<String>)>, _cx: &mut Context<Self>) {
        let commits = commits
            .into_iter()
            .map(|(message, files)| gitpoulpi_link::ComposedCommit {
                message,
                paths: files.into_iter().map(std::path::PathBuf::from).collect(),
            })
            .collect();
        self.backend
            .submit(gitpoulpi_link::Action::ComposeCommits { commits });
    }

    /// The stash form gets the AI button (and `Ctrl+G`) while AI is on.
    pub(super) fn offer_ai_stash_message(
        &mut self,
        form: &Entity<FormView>,
        cx: &mut Context<Self>,
    ) {
        if !ai::enabled() {
            return;
        }
        let this = cx.entity().downgrade();
        form.update(cx, |f, cx| {
            f.set_extra(
                msg::desktop::AI_STASH_BUTTON.get().to_string(),
                std::rc::Rc::new(move |window, cx| {
                    let _ = this.update(cx, |ws, cx| {
                        ws.start_ai(AiRequest::StashMessage, window, cx)
                    });
                }),
                cx,
            )
        });
    }
}

/// The explanation popup's title: the commit's, or the working changes'.
fn explain_title(target: &ExplainTarget) -> String {
    match target {
        ExplainTarget::Commit { short, .. } => msg::ai_ui::explain_commit_title(short),
        ExplainTarget::Wip => msg::ai_ui::EXPLAIN_WIP_TITLE.get().to_string(),
    }
}
