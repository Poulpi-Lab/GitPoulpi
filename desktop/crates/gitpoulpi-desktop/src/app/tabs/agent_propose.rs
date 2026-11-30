//! An external agent's proposals (`ui propose ...`): the dialog or editor a click on the matching menu entry
//! opens, filled with the agent's text and marked "Proposed by <agent>", for the user to confirm, edit or
//! cancel. The terminal UI's `event_loop/window/agent_propose.rs` is the reference.
//!
//! Opening only sets what the user would have typed (`app/workspace/agent_propose.rs` per surface); nothing
//! here can submit anything. The surfaces' own confirm paths tell the proposal's `Mark` what the user
//! confirmed; [`Shell::agent_propose_tick`] settles the record once the surface is gone (confirmed, edited
//! then confirmed, or canceled). A proposed sequence run is a banner with Run and Dismiss: nothing runs until
//! the user presses Run.

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use gitpoulpi_ipc::ui::{sanitize_display, Proposal, ProposalStatus, UiOrigin, UiOutcome};
use gpui_kit::component::h_flex;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use super::agent::{en, Applied};
use super::Shell;
use crate::agent_view::proposal::{self, Active, Kind, Mark};
use crate::app::workspace::agent::AgentFail;
use crate::app::workspace::agent_propose::{ConflictProposal, Standing};
use crate::commands::status;
use crate::theme::Skin;

fn fail_to_applied(f: AgentFail) -> Applied {
    match f {
        AgentFail::NotFound(what) => Applied::Not(Box::new(UiOutcome::NotFound { what })),
        AgentFail::Refused(why) => Applied::Not(Box::new(UiOutcome::refused(why))),
    }
}

impl Shell {
    /// Records a proposal that could not open and answers why.
    fn propose_failed(&mut self, id: &str, kind: &str, client: &str, answer: Applied) -> Applied {
        self.agent
            .proposals
            .record(id, kind, client, ProposalStatus::Failed);
        answer
    }

    /// Opens `proposal`'s dialog pre-filled (the window already is on its repository's tab).
    pub(super) fn agent_apply_propose(
        &mut self,
        id: &str,
        proposal: &Proposal,
        origin: &UiOrigin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Applied {
        let client = sanitize_display(&origin.client);
        let kind_name = proposal.kind();
        if let Some(open) = self.agent.proposals.active() {
            let why = en(|| msg::agent_reason::proposal_pending(&open.id));
            return self.propose_failed(
                id,
                kind_name,
                &client,
                Applied::Not(Box::new(UiOutcome::refused(why))),
            );
        }
        let mut proposal = proposal.clone();
        // Defence in depth: the daemon and the commands layer did it too.
        proposal.sanitize();
        if let Some(why) = proposal.problem() {
            return self.propose_failed(
                id,
                kind_name,
                &client,
                Applied::Not(Box::new(UiOutcome::refused(why))),
            );
        }
        let Some(ws) = self.active_workspace() else {
            let why = en(|| msg::agent_reason::NOT_SUPPORTED.get().to_string());
            return self.propose_failed(
                id,
                kind_name,
                &client,
                Applied::Not(Box::new(UiOutcome::refused(why))),
            );
        };
        let repo = self.active_path().unwrap_or_default();
        let mark = Mark::new(&client);
        let mut sequence_name = None;
        let opened: Result<Kind, Applied> = match &proposal {
            Proposal::Reword { commit, message } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_reword(*commit, message, mark.clone(), window, cx)
                })
                .map(|()| Kind::Reword(*commit)),
            Proposal::Branch { name, start_point } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_branch(name, *start_point, mark.clone(), window, cx)
                })
                .map(|()| Kind::Branch(*start_point)),
            Proposal::Tag {
                name,
                target,
                message,
            } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_tag(name, *target, message.as_deref(), mark.clone(), window, cx)
                })
                .map(|()| Kind::Tag(*target)),
            Proposal::CommitMessage { summary, body } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_message(summary, body, mark.clone(), window, cx)
                })
                .map(|()| Kind::CommitMessage),
            Proposal::SplitCommit { commit, parts } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_split(*commit, parts.clone(), mark.clone(), window, cx)
                })
                .map(|()| Kind::Split(*commit)),
            #[cfg(feature = "history-rewrite")]
            Proposal::Rewrite { recipe } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_rewrite((**recipe).clone(), mark.clone(), window, cx)
                })
                .map(|()| Kind::Rewrite),
            #[cfg(not(feature = "history-rewrite"))]
            Proposal::Rewrite { .. } => Err(AgentFail::Refused(en(|| {
                msg::typed_error::not_built("history-rewrite")
            }))),
            Proposal::ConflictResolution {
                path,
                expected,
                picks,
                content,
            } => ws
                .update(cx, |w, cx| {
                    w.agent_propose_conflict(
                        ConflictProposal {
                            path: std::path::PathBuf::from(path),
                            expected: *expected,
                            picks: picks.clone(),
                            content: content.clone(),
                            mark: mark.clone(),
                        },
                        cx,
                    )
                })
                .map(|()| Kind::Conflict),
            Proposal::SequenceRun { id: sequence } => {
                if crate::sequence_run::active() {
                    Err(AgentFail::Refused(en(|| {
                        msg::agent_reason::SEQUENCE_RUNNING.get().to_string()
                    })))
                } else {
                    // Only a sequence the user could start from the palette: valid, and trusted when the
                    // repository's.
                    match crate::sequence_run::find_def(sequence, cx)
                        .filter(|def| gitpoulpi_config::sequences::validate(def).is_empty())
                    {
                        Some(def) => {
                            sequence_name = Some(def.name.clone());
                            mark.set_proposed(sequence);
                            Ok(Kind::Sequence)
                        }
                        None => Err(AgentFail::Refused(en(|| {
                            msg::agent_reason::sequence_gone(sequence)
                        }))),
                    }
                }
            }
        }
        .map_err(fail_to_applied);
        let kind = match opened {
            Ok(kind) => kind,
            Err(answer) => return self.propose_failed(id, kind_name, &client, answer),
        };
        self.agent.proposals.open(Active {
            id: id.to_string(),
            client: client.clone(),
            what: crate::agent_view::describe_proposal(&proposal, sequence_name.as_deref()),
            kind,
            repo,
            mark,
        });
        self.agent
            .proposals
            .record(id, kind_name, &client, ProposalStatus::Open);
        Applied::Proposed(id.to_string())
    }

    /// Once per tick: settles the open proposal when its surface has closed (confirmed, edited then
    /// confirmed, or canceled), or could not open after all.
    pub(super) fn agent_propose_tick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.agent.proposals.active() else {
            return;
        };
        let (kind, repo, mark) = (active.kind, active.repo.clone(), active.mark.clone());
        if mark.confirmed().is_none() {
            let standing = if kind == Kind::Sequence {
                Standing::Open
            } else {
                match self.index_of(&repo).and_then(|i| self.workspace_at(i)) {
                    Some(ws) => ws.update(cx, |w, cx| w.agent_proposal_standing(kind, window, cx)),
                    None => Standing::Closed,
                }
            };
            match standing {
                Standing::Open => return,
                Standing::Failed(why) => {
                    if let Some(done) = self.agent.proposals.close() {
                        self.agent
                            .proposals
                            .settle(&done.id, ProposalStatus::Failed);
                    }
                    status::set_error(cx, why);
                    cx.notify();
                    return;
                }
                Standing::Closed => {}
            }
        }
        let Some(done) = self.agent.proposals.close() else {
            return;
        };
        let status = match mark.confirmed() {
            Some(text) => proposal::verdict(&mark.proposed(), &text),
            None => ProposalStatus::Rejected,
        };
        self.agent.proposals.settle(&done.id, status);
        cx.notify();
    }

    // ---- a proposed sequence run ---------------------------------------------------------------------------

    /// Run was pressed (the banner's button, `Ctrl+N Enter`): the user's go-ahead starts the sequence, now.
    pub fn agent_proposal_run(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.agent.proposals.sequence_pending() {
            return;
        }
        let Some(active) = self.agent.proposals.active() else {
            return;
        };
        let (id, mark) = (active.id.clone(), active.mark.clone());
        let sequence = mark.proposed();
        let started = match crate::sequence_run::find_def(&sequence, cx) {
            Some(def) => crate::sequence_run::start_def(&def, window, cx),
            None => Err(en(|| msg::agent_reason::sequence_gone(&sequence))),
        };
        match started {
            Ok(()) => mark.confirm(&sequence),
            Err(why) => {
                self.agent.proposals.close();
                self.agent.proposals.settle(&id, ProposalStatus::Failed);
                status::set_error(cx, why);
            }
        }
        self.agent_propose_tick(window, cx);
        cx.notify();
    }

    /// Dismiss was pressed (the banner's cross, Esc, the palette): nothing runs.
    pub fn agent_proposal_dismiss(&mut self, cx: &mut Context<Self>) {
        if !self.agent.proposals.sequence_pending() {
            return;
        }
        if let Some(done) = self.agent.proposals.close() {
            self.agent
                .proposals
                .settle(&done.id, ProposalStatus::Rejected);
        }
        cx.notify();
    }

    // ---- the banner ----------------------------------------------------------------------------------------

    /// The "Proposed by" line drawn while a proposal's surface is open, with Run and Dismiss for a sequence.
    pub(crate) fn agent_proposal_banner(
        &self,
        cx: &mut Context<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        use gitpoulpi_app::keymap::{current, Action};
        let active = self.agent.proposals.active()?;
        let sequence = self.agent.proposals.sequence_pending();
        let km = current();
        let text = match active.kind {
            Kind::Sequence => msg::ui_intent::banner_sequence(
                &active.client,
                &active.what,
                format!(
                    "{} {}",
                    km.shown(Action::GlobalNavPrefix),
                    km.shown_key(Action::NavAgentShow)
                ),
            ),
            Kind::CommitMessage => msg::ui_intent::banner(
                &active.client,
                &active.what,
                msg::ui_intent::ACCEPTS_COMMIT.get(),
            ),
            kind => {
                let confirm = match kind {
                    Kind::Reword(_) => msg::ui_intent::accepts_key(km.shown(Action::RewordApply)),
                    Kind::Split(_) => msg::ui_intent::accepts_key(km.shown(Action::ComposeApply)),
                    Kind::Conflict => {
                        msg::ui_intent::accepts_key(km.shown(Action::MergeSaveResolve))
                    }
                    Kind::Rewrite => msg::ui_intent::accepts_key(km.shown(Action::RewriteApply)),
                    _ => msg::ui_intent::ACCEPTS_ENTER.get().to_string(),
                };
                msg::ui_intent::banner_esc(&active.client, &active.what, confirm)
            }
        };
        let skin = cx.global::<Skin>().clone();
        let button = |id: &'static str, label: String, accent: bool| {
            div()
                .id(id)
                .flex_none()
                .px(zpx(10.0))
                .h(zpx(22.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .cursor_pointer()
                .text_xs()
                .when(accent, |d| d.bg(skin.accent).text_color(skin.on_button))
                .when(!accent, |d| {
                    d.border_1()
                        .border_color(skin.border)
                        .hover(|h| h.bg(skin.hover))
                })
                .child(label)
        };
        Some(
            h_flex()
                .id("agent-proposal")
                .flex_none()
                .min_h(zpx(30.0))
                .px(zpx(10.0))
                .gap(zpx(8.0))
                .items_center()
                .border_b_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.accent)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(format!("{} {text}", crate::agent_view::SPARK)),
                )
                .when(sequence, |d| {
                    d.child(
                        button(
                            "agent-proposal-run",
                            msg::ui_intent::BUTTON_RUN.get().to_string(),
                            true,
                        )
                        .on_click(
                            cx.listener(|this, _, window, cx| this.agent_proposal_run(window, cx)),
                        ),
                    )
                    .child(
                        button(
                            "agent-proposal-dismiss",
                            format!("\u{2715} {}", msg::ui_intent::BUTTON_DISMISS.get()),
                            false,
                        )
                        .on_click(cx.listener(|this, _, _, cx| this.agent_proposal_dismiss(cx))),
                    )
                })
                .into_any_element(),
        )
    }
}
