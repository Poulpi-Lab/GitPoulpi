//! The questions the link raises after a refused operation, asked as the terminal UI asks them: a menu at
//! the Push button (`remotes_ui::push_anchor`), its caption naming what happened, a row per answer, Esc or
//! a click away to cancel.
//!
//! - an operation refused because local changes are in the way (every operation the daemon's auto-stash
//!   covers: a checkout, a branch created and checked out, merge, rebase, pull, cherry-pick, revert,
//!   stash pop/apply): "Stash changes and continue", "Always stash automatically", Cancel
//!   (`remotes_ui::autostash_entries`), the status line saying what will happen
//!   (`autostash_banner::question_line`);
//! - a push the remote refused because it moved on: "Pull (merge), then push", "Force push (with
//!   lease)...", Cancel (`remotes_ui::diverged_entries`); the force push has its own confirmation;
//! - a refusal with proposed actions (`gitpoulpi_link::guided`, a stale lease among them): the rows the link
//!   builds, then Cancel (`guided.rs`).
//!
//! A ticket held for the operation (a sequence waits on it) goes on with the answer, and ends as cancelled
//! when the menu is closed without one.

use gitpoulpi_core::domain::PushRejectReason;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::{Action, Ticket};
use gpui_kit::{Context, Window};

use super::transfer_menu::Act;
use super::Workspace;
use crate::dialogs::{self, Choice, Spec};

/// One row of a question menu: its label, what it does, whether it is the dangerous one.
pub(super) type QuestionRow = Option<(String, Act, bool)>;

impl Workspace {
    /// Asks the auto-stash question for each operation the daemon refused because local changes are in the
    /// way (one menu: a second refusal of the same operation, a double click, asks nothing more).
    pub(in crate::app) fn ask_autostash(
        &mut self,
        needed: Vec<gitpoulpi_link::AutoStashNeeded>,
        cx: &mut Context<Self>,
    ) {
        let window = self.window;
        let this = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = window.update(cx, move |_, window, cx| {
                let _ = this.update(cx, move |ws, cx| {
                    for n in needed {
                        ws.ask_autostash_one(n, window, cx);
                    }
                });
            });
        });
    }

    fn ask_autostash_one(
        &mut self,
        needed: gitpoulpi_link::AutoStashNeeded,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::remotes as m;
        let gitpoulpi_link::AutoStashNeeded {
            operation,
            action,
            ticket,
        } = needed;
        if self.ref_menu.is_some() && self.pending_autostash.as_ref() == Some(&action) {
            if let Some(ticket) = ticket {
                gitpoulpi_link::cancel_ticket(ticket);
            }
            return self.say(
                gitpoulpi_app::autostash_banner::question_line(&operation),
                cx,
            );
        }
        let rows = vec![
            Some((
                format!("\u{21E9} {}", m::AUTOSTASH_CONTINUE.get()),
                Act::AutoStashContinue,
                false,
            )),
            Some((
                format!("\u{21BB} {}", m::AUTOSTASH_ALWAYS.get()),
                Act::AutoStashAlways,
                false,
            )),
            None,
            Some((msg::dialog::CANCEL.get().to_string(), Act::Cancel, false)),
        ];
        self.open_question_menu(m::autostash_title(&operation), rows, ticket, window, cx);
        self.pending_autostash = Some(action);
        self.say(
            gitpoulpi_app::autostash_banner::question_line(&operation),
            cx,
        );
    }

    /// A push the remote refused: a diverged branch is asked about (a menu at the Push button); any other
    /// refusal is the status line's words and ends the held ticket. Returns whether a menu opened.
    pub(in crate::app) fn ask_rejected_push(
        &mut self,
        notice: gitpoulpi_link::PushRejectedNotice,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        use msg::remotes as m;
        let gitpoulpi_link::PushRejectedNotice { rejection, ticket } = notice;
        let (remote, branch) = (rejection.remote.clone(), rejection.branch.clone());
        // No question to wait on: the refusal is the answer (the status line already words it, from
        // `rejection_text`), and a tracked push ends as refused with those words (the terminal UI's
        // `report_ticket(.., Failed)`).
        let refused = |text: String| {
            gitpoulpi_link::report_ticket(ticket, gitpoulpi_link::StepOutcome::Failed { text });
        };
        // A branch with extra targets answers a refused push in the push group dialog (every remote at
        // once, one decision each), as the terminal UI's `notices.rs` does.
        let grouped = matches!(
            rejection.reason,
            PushRejectReason::NonFastForward | PushRejectReason::StaleLease
        ) && self
            .refs
            .read(cx)
            .multi_remote_targets()
            .get(&branch)
            .is_some_and(|states| {
                states
                    .iter()
                    .any(|s| !s.missing && s.role == gitpoulpi_core::domain::TargetRole::PushTo)
            });
        if grouped {
            self.open_push_group_plan(branch.clone(), window, cx);
            let line = m::diverged_title(&remote, &branch);
            refused(line.clone());
            self.say(line, cx);
            return false;
        }
        // A stale lease: the guided question, fetch then the push again (its own confirmation shows
        // what the fetch brought), as the terminal UI's `on_push_rejected`.
        if rejection.reason == PushRejectReason::StaleLease {
            refused(crate::daemon::host::rejection_line(&rejection));
            self.open_guided(
                gitpoulpi_link::guided::GuidedOffer {
                    guidance: gitpoulpi_core::domain::guided::Guidance::StaleLease {
                        remote,
                        branch,
                    },
                    action: None,
                    ticket: None,
                },
                window,
                cx,
            );
            return true;
        }
        if rejection.reason != PushRejectReason::NonFastForward {
            refused(crate::daemon::host::rejection_line(&rejection));
            return false;
        }
        let rows = vec![
            Some((
                format!("\u{21E9} {}", m::PULL_THEN_PUSH.get()),
                Act::PullThenPush {
                    remote: remote.clone(),
                    branch: branch.clone(),
                },
                false,
            )),
            Some((
                format!("\u{21E7} {}", m::FORCE_PUSH_LEASE.get()),
                Act::ForcePushAfterFetch {
                    remote: remote.clone(),
                    branch: branch.clone(),
                },
                true,
            )),
            None,
            Some((msg::dialog::CANCEL.get().to_string(), Act::Cancel, false)),
        ];
        self.open_question_menu(
            m::diverged_title(&remote, &branch),
            rows,
            ticket,
            window,
            cx,
        );
        self.say(m::diverged_message(&remote, &branch), cx);
        true
    }

    /// Opens a question menu at the Push button (above it when the toolbar is at the bottom), holding
    /// `ticket` until an answer or the menu's close.
    pub(super) fn open_question_menu(
        &mut self,
        title: String,
        rows: Vec<QuestionRow>,
        ticket: Option<Ticket>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::commands::refs_ops::RefOp;
        use crate::ref_menu::Item;
        let mut acts = Vec::new();
        let items = rows
            .into_iter()
            .map(|row| match row {
                None => Item::Separator,
                Some((label, act, danger)) => {
                    acts.push(act);
                    let op = RefOp::TransferRow((acts.len() - 1) as u8);
                    if danger {
                        Item::danger(label, op)
                    } else {
                        Item::act(label, op)
                    }
                }
            })
            .collect::<Vec<_>>();
        let (at, corner) = self.push_anchor(window);
        self.show_menu(
            move |cx| {
                crate::ref_menu::RefMenu::new(items, at, cx)
                    .with_title(title)
                    .with_anchor(corner)
                    .with_selectors("question")
            },
            crate::ref_target::RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
        self.pending_transfer = acts;
        self.question_ticket = ticket;
    }

    /// Where a question menu opens: the Push button's corner that faces the window (the window's middle
    /// when the toolbar is not drawn).
    pub(in crate::app) fn push_anchor(
        &self,
        window: &Window,
    ) -> (gpui_kit::Point<gpui_kit::Pixels>, gpui_kit::Anchor) {
        let b = self.push_bounds.get();
        let view = window.viewport_size();
        if b.size.width <= gpui_kit::px(0.0) {
            let at = gpui_kit::point(view.width / 2.0, view.height / 2.0);
            return (at, gpui_kit::Anchor::TopLeft);
        }
        if b.center().y > view.height / 2.0 {
            (b.origin, gpui_kit::Anchor::BottomLeft)
        } else {
            (b.bottom_left(), gpui_kit::Anchor::TopLeft)
        }
    }

    /// The question menu closed without an answer: the held ticket ends as cancelled.
    pub(in crate::app) fn drop_question_ticket(&mut self) {
        self.pending_autostash = None;
        self.pending_guided.clear();
        if let Some(ticket) = self.question_ticket.take() {
            gitpoulpi_link::cancel_ticket(ticket);
        }
    }

    /// Runs one answer of a question menu.
    pub(in crate::app) fn run_question(
        &mut self,
        act: Act,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use msg::remotes as m;
        let ticket = self.question_ticket.take();
        match act {
            Act::AutoStashContinue => {
                if let Some(action) = self.pending_autostash.take() {
                    let again = Action::AutoStashed(Box::new(action));
                    self.backend
                        .submitting(|link| link.submit_as(ticket, again));
                    self.say(m::STASHING_CONTINUING.get(), cx);
                }
            }
            // The daemon reads `general.auto_stash` on every blocked operation: the file is all there is to
            // change. This operation goes out wrapped, whether the write worked or not.
            Act::AutoStashAlways => {
                if let Some(action) = self.pending_autostash.take() {
                    let saved = match gitpoulpi_config::ConfigPaths::discover() {
                        Some(paths) => gitpoulpi_config::set_in_file(
                            &paths.config_file(),
                            "general.auto_stash",
                            "always",
                        )
                        .map(|_| ())
                        .map_err(|err| err.to_string()),
                        None => Err(msg::settings_screen::NO_CONFIG_DIR.get().to_string()),
                    };
                    let again = Action::AutoStashed(Box::new(action));
                    self.backend
                        .submitting(|link| link.submit_as(ticket, again));
                    match saved {
                        Ok(()) => self.say(m::AUTOSTASH_ALWAYS_SAVED.get(), cx),
                        Err(err) => crate::commands::status::set_error(
                            cx,
                            m::autostash_always_not_saved(err),
                        ),
                    }
                }
            }
            Act::PullThenPush { remote, branch } => {
                let line = m::pulling_then_pushing(&remote, &branch);
                self.backend.submitting(|link| {
                    link.submit_as(ticket, Action::PullThenPush { remote, branch })
                });
                self.say(line, cx);
            }
            Act::ForcePushAfterFetch { remote, branch } => {
                self.confirm_force_after_fetch(remote, branch, ticket, window, cx)
            }
            Act::Guided(i) => {
                let steps = std::mem::take(&mut self.pending_guided);
                if let Some(step) = steps.into_iter().nth(i) {
                    self.run_guided_step(step, window, cx);
                }
            }
            Act::Cancel => {
                self.pending_autostash = None;
                self.pending_guided.clear();
                if let Some(ticket) = ticket {
                    gitpoulpi_link::cancel_ticket(ticket);
                }
            }
            _ => {}
        }
    }

    /// The force push's own confirmation (the terminal UI's `Confirm` of `PendingDestructive::ForcePush`
    /// after a fetch): it replaces the remote's branch for everyone who uses it.
    pub(super) fn confirm_force_after_fetch(
        &mut self,
        remote: String,
        branch: String,
        ticket: Option<Ticket>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let word = gitpoulpi_app::confirm_word::ConfirmWord::ForcePush;
        let spec = Spec {
            title: msg::overlays::CONFIRM_TITLE.get().to_string(),
            lines: vec![msg::remotes::force_confirm_fetch(&branch, &remote)],
            choices: vec![
                Choice::destructive(word.get()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            hint: String::new(),
            highlight_first: true,
            yes_no_keys: true,
        };
        let backend = self.backend.clone();
        let release = move || {
            if let Some(ticket) = ticket {
                gitpoulpi_link::cancel_ticket(ticket);
            }
        };
        dialogs::open_buttons(
            window,
            cx,
            spec,
            0,
            move |ix, _| {
                if ix == 0 {
                    backend.submitting(|link| {
                        link.submit_as(ticket, Action::FetchThenForcePush { remote, branch })
                    });
                } else if let Some(ticket) = ticket {
                    gitpoulpi_link::cancel_ticket(ticket);
                }
            },
            release,
        );
    }
}
