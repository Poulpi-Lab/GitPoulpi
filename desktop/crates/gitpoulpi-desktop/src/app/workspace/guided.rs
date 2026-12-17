//! Refusals with proposed actions (`gitpoulpi_link::guided`), asked as the terminal UI asks them: the
//! question menu at the Push button (`autostash.rs`'s), its caption the refusal's first line, a row per
//! proposed action (the ones that lose something drawn as dangerous), then Cancel; the status line says
//! the whole refusal.
//!
//! The link leaves the offer keyed by the repository ([`gitpoulpi_link::guided::take`]): the wake takes it
//! (`live.rs`), and so do the window's own refusals that leave one (a push on a detached HEAD or with no
//! remote, an undo while a merge is stopped, an existing tag name, a submodule not cloned yet).
//!
//! A branch delete's count (`Action::BranchDeleteCheck`) is no question: it opens the delete confirmation,
//! with the warning when the branch has commits found nowhere else (the terminal UI's `open_guided`).
//!
//! Every row carries out the step the link built, as the terminal UI's `run_guided_step` does: most submit
//! an action (each its own undo entry), a few open a form of the window's own.

use gitpoulpi_core::domain::guided::Guidance;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::guided::{self, GuidedOffer, Step};
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::autostash::QuestionRow;
use super::transfer_menu::Act;
use super::Workspace;
use crate::app::actions::with_workspace;
use crate::daemon::refs_ops::{self as rules, NewRef};
use crate::dialogs;
use crate::form_dialog::{self, Field, FormSpec};

impl Workspace {
    /// Takes the offer the link (or the window itself) left for this repository and asks it once the
    /// current update is over. `true` when there was one.
    pub(in crate::app) fn take_guided(&mut self, cx: &mut Context<Self>) -> bool {
        let Some(offer) = guided::take(&self.backend.repo_root()) else {
            return false;
        };
        let window = self.window;
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = window.update(cx, move |_, window, cx| {
                let _ = this.update(cx, move |ws, cx| ws.open_guided(offer, window, cx));
            });
        });
        true
    }

    /// Leaves `guidance` for this repository and asks it (a refusal the window found itself).
    pub(in crate::app) fn offer_guided(&mut self, guidance: Guidance, cx: &mut Context<Self>) {
        guided::offer(
            &self.backend.repo_root(),
            GuidedOffer {
                guidance,
                action: None,
                ticket: None,
            },
        );
        self.take_guided(cx);
    }

    /// Shows an offer: the delete confirmation for a branch delete's count, else the question menu (or
    /// only the status line when nothing can be proposed).
    pub(in crate::app) fn open_guided(
        &mut self,
        offer: GuidedOffer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A branch delete asked with a worktree removal (`worktree` set) is a question of its own: delete it
        // anyway or keep it (the link's rows).
        if let Guidance::DeleteUnmerged {
            branch,
            commits,
            worktree: None,
            ..
        } = &offer.guidance
        {
            return self.confirm_branch_delete(branch.clone(), *commits, window, cx);
        }
        let refs = self.refs_snapshot(cx).refs;
        let Some(question) = guided::question(&offer.guidance, offer.action.as_ref(), &refs) else {
            if let Some(ticket) = offer.ticket {
                gitpoulpi_link::cancel_ticket(ticket);
            }
            return self.say(guided::line(&offer.guidance), cx);
        };
        if question.choices.is_empty() {
            if let Some(ticket) = offer.ticket {
                gitpoulpi_link::cancel_ticket(ticket);
            }
            return self.say(question.title, cx);
        }
        let mut rows: Vec<QuestionRow> = question
            .choices
            .iter()
            .enumerate()
            .map(|(i, c)| Some((c.label.clone(), Act::Guided(i), c.danger)))
            .collect();
        rows.push(None);
        rows.push(Some((
            msg::dialog::CANCEL.get().to_string(),
            Act::Cancel,
            false,
        )));
        // The question names the case on its own; the caption is its first line.
        let caption = question
            .title
            .lines()
            .next()
            .unwrap_or_default()
            .to_string();
        self.open_question_menu(caption, rows, offer.ticket, window, cx);
        self.pending_guided = question.choices.into_iter().map(|c| c.step).collect();
        self.say(question.title.replace('\n', " "), cx);
    }

    /// The delete confirmation once the daemon counted what the delete would lose: the warning with the
    /// count when commits are found in neither HEAD nor the branch's upstream, the plain question otherwise.
    fn confirm_branch_delete(
        &mut self,
        branch: String,
        commits: u32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = if commits > 0 {
            msg::guided::delete_unmerged(u64::from(commits), &branch)
        } else {
            msg::menu_ref::confirm_delete_branch(&branch)
        };
        dialogs::confirm(
            window,
            cx,
            prompt,
            gitpoulpi_app::confirm_word::ConfirmWord::Delete,
            true,
            move |cx| {
                with_workspace(cx, move |ws, _, cx| {
                    let said = msg::input::delete_branch(&branch);
                    ws.backend.submit(Action::BranchDelete(branch));
                    ws.say(said, cx);
                });
            },
        );
    }

    /// Carries out one row of a guided question.
    pub(in crate::app) fn run_guided_step(
        &mut self,
        step: Step,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match step {
            // A worktree removal again (forced, or keeping the branch): parks and closes the worktree's
            // tabs as the dialog's own removal does.
            Step::Submit(action @ Action::WorktreeRemove { .. }) => {
                self.send_worktree_remove(action, cx)
            }
            Step::Submit(action) => {
                let said = action.activity_label();
                self.backend.submit(action);
                self.say(said, cx);
            }
            Step::CreateBranchHere => self.branch_here_form(window, cx),
            Step::OtherTrackingName { upstream } => self.tracking_name_form(upstream, window, cx),
            Step::OpenRepo(path) => self.open_repo(&path, cx),
            // The message that concludes the merge, cherry-pick or revert takes the keyboard.
            Step::CommitToFinish => self.edit_wip_message(window, cx),
            Step::AddRemote => self.start_remote_add(None, window, cx),
            Step::ForcePushAfterFetch { remote, branch } => {
                self.confirm_force_after_fetch(remote, branch, None, window, cx)
            }
        }
    }

    /// "Create a branch here...": the name of a new branch at HEAD, checked out at once
    /// (`Action::BranchCreateAtHead`, the terminal UI's `RefNameOp::NewBranchSwitch`).
    fn branch_here_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use msg::menu_inline as m;
        let refs = self.refs_snapshot(cx).refs;
        let spec = FormSpec {
            title: m::BOX_NEW_BRANCH.get().to_string(),
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::desktop::NAME_LABEL.get(),
                m::PLACEHOLDER_BRANCH,
                "",
            )],
            submit: m::CREATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        form_dialog::open(
            window,
            cx,
            spec,
            move |v| rules::validate_new_ref(NewRef::Branch, v.text(0), &refs).map(|_| ()),
            move |v, _, cx| {
                let name = v.text(0).trim().to_string();
                with_workspace(cx, move |ws, _, cx| {
                    let said = msg::input::creating_branch(&name);
                    ws.backend.submit(Action::BranchCreateAtHead(name));
                    ws.say(said, cx);
                });
            },
        );
    }

    /// "Choose another name...": a new local branch tracking `upstream` under another name (the terminal
    /// UI's `RefNameOp::NewTrackingBranch`), the remote branch's own name typed.
    fn tracking_name_form(
        &mut self,
        upstream: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::menu_inline as m;
        let refs = self.refs_snapshot(cx).refs;
        let typed = upstream
            .split_once('/')
            .map(|(_, b)| b.to_string())
            .unwrap_or_default();
        let spec = FormSpec {
            title: format!("{} ({upstream})", m::BOX_NEW_BRANCH.get()),
            intro: Vec::new(),
            fields: vec![Field::text(
                msg::desktop::NAME_LABEL.get(),
                m::PLACEHOLDER_BRANCH,
                &typed,
            )],
            submit: m::CREATE_BUTTON.get().to_string(),
            cancel: msg::dialog::CANCEL.get().to_string(),
        };
        form_dialog::open(
            window,
            cx,
            spec,
            move |v| rules::validate_new_ref(NewRef::Branch, v.text(0), &refs).map(|_| ()),
            move |v, _, cx| {
                let local_name = v.text(0).trim().to_string();
                with_workspace(cx, move |ws, _, cx| {
                    let said = msg::input::creating_branch(&local_name);
                    ws.backend.submit(Action::BranchCreateTracking {
                        local_name,
                        upstream,
                    });
                    ws.say(said, cx);
                });
            },
        );
    }
}
