//! The pull and push variants of the palette and the keys: a pull in one mode, Pull all branches, the
//! Pull button's options, Push to a chosen remote, Force push with lease (after the question), the grouped
//! push and pull (the daemon's plan, run with its suggested decisions), and Refresh all.
//!
//! Every command is one submitted action, so one undo entry. The rules are the shared ones
//! (`gitpoulpi_link::ref_drop`, `daemon::repo_ops::remote_of_branch`); this file only asks and submits.

use gitpoulpi_config::PullButtonMode;
use gitpoulpi_core::domain::OperationState;
use gitpoulpi_core::domain::{
    GroupMode, OperationKind, PullMode, PullOptions, Remote, RemoteGroupPlan,
    RemoteGroupPlanRequest, RemoteGroupStatus, TargetRef,
};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::ref_drop::{head_branch, pull_action, push_action, HeadBranch};
use gitpoulpi_link::Action;
use gpui_kit::{Context, Window};

use super::commit::BannerButton;
use super::Workspace;
use crate::app::actions::with_workspace;
use crate::commands::git_ops::GitOp;
use crate::commands::status;
use crate::daemon::repo_ops::remote_of_branch;
use crate::dialogs::{self, Choice, Spec};
use crate::form_dialog::{self, FormSpec};
use crate::push_plan;
use gpui_kit::{AppContext as _, Focusable as _};

/// The core pull mode a dropdown mode stands for.
pub fn core_pull_mode(mode: PullButtonMode) -> PullMode {
    match mode {
        PullButtonMode::Merge => PullMode::Merge,
        PullButtonMode::FfOnly => PullMode::FastForwardOnly,
        PullButtonMode::Rebase => PullMode::Rebase,
    }
}

/// The Pull button's mode from `config.toml` (read when used, as the terminal UI does).
pub(super) fn pull_setting() -> PullButtonMode {
    gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| s.config().git.pull_mode)
        .unwrap_or_default()
}

/// The question's spec: the terminal UI's `Confirm` box (or its menu), the first answer focused so that
/// Enter answers it whichever way the question was opened.
fn question(title: String, lines: Vec<String>, choices: Vec<Choice>, confirm: bool) -> Spec {
    Spec {
        title,
        lines,
        choices,
        hint: String::new(),
        highlight_first: true,
        yes_no_keys: confirm,
    }
}

impl Workspace {
    /// Runs a pull, push or refresh command on the window's repository.
    pub fn run_git_op(&mut self, op: GitOp, window: &mut Window, cx: &mut Context<Self>) {
        let refs = self.snapshot(cx).refs;
        let head = head_branch(&refs);
        match op {
            GitOp::RefreshAll => {
                self.backend.submit(Action::FetchAll);
                self.refs.update(cx, |r, cx| r.reload(cx));
                self.log.update(cx, |l, cx| l.reload(cx));
                self.refresh_hosting(window, cx);
                self.say(msg::remotes::FETCHING_ALL.get(), cx);
            }
            // Sent whatever the state, as the terminal UI does: with no rebase stopped, git's own refusal
            // ("cannot rebase: no rebase is in progress") is the answer.
            GitOp::RebaseSkip | GitOp::RebaseAbort => {
                let (action, said) = if op == GitOp::RebaseSkip {
                    (Action::RebaseSkip, msg::input::SKIPPING.get())
                } else {
                    (Action::RebaseAbort, msg::input::ABORTING_REBASE.get())
                };
                self.backend.submit(action);
                self.say(said, cx);
            }
            GitOp::AmContinue | GitOp::AmSkip | GitOp::AmAbort => {
                if !matches!(self.operation(), Some(OperationState::Am { .. })) {
                    return self.say(msg::stuck_states::NO_AM.get(), cx);
                }
                let button = match op {
                    GitOp::AmContinue => BannerButton::Continue,
                    GitOp::AmSkip => BannerButton::Skip,
                    _ => BannerButton::Abort,
                };
                self.banner_click(button, window, cx);
            }
            GitOp::Stuck(op) => self.run_stuck_op(op, window, cx),
            GitOp::EditWipMessage => {
                // The WIP row, then the commit form's summary (a merge with nothing changed has none).
                self.log.update(cx, |l, cx| l.select(0, cx));
                self.right.update(cx, |r, cx| {
                    r.fill_empty_with_merge_message(window, cx);
                    r.focus_summary(window, cx)
                });
            }
            GitOp::PatchAtCommit => self.patch_at_commit(window, cx),
            GitOp::PatchToHead => self.patch_to_head(window, cx),
            GitOp::PatchFromWip => self.patch_from_wip(window, cx),
            GitOp::ApplyPatch => self.start_apply_patch(window, cx),
            GitOp::CopyBranchLink => self.copy_branch_link(None, cx),
            GitOp::CopyCommitLink => self.copy_commit_link(cx),
            GitOp::WorktreeMerge => self.start_worktree_merge(None, window, cx),
            GitOp::PullAllBranches(mode) => {
                self.start_pull_all_branches(mode.map(core_pull_mode), window, cx);
                self.say(msg::remotes::PULLING_ALL_BRANCHES.get(), cx);
            }
            GitOp::PullOptions => self.pull_options(window, cx),
            GitOp::GroupRetry => {
                let started = crate::panels::activity::group::retry(&self.backend);
                let text = if started {
                    msg::push_group::RUN_GOING.get()
                } else {
                    msg::palette::WHY_NO_GROUPED_PUSH.get()
                };
                self.say(text, cx);
            }
            GitOp::GroupContinue | GitOp::GroupAbort => {
                let Some(run) = self.backend.host().group_run() else {
                    return self.say(msg::palette::WHY_NO_GROUPED_PUSH.get(), cx);
                };
                let expect_run_id = run.run_id.clone();
                if op == GitOp::GroupAbort {
                    // The terminal UI's `PendingDestructive::GroupAbort` confirmation.
                    let prompt = msg::push_group::abort_confirm(
                        &run.branch,
                        run.rows.last().map_or("", |r| r.remote.as_str()),
                    );
                    return dialogs::confirm(
                        window,
                        cx,
                        prompt,
                        gitpoulpi_app::confirm_word::ConfirmWord::GroupAbort,
                        true,
                        move |cx| {
                            with_workspace(cx, move |ws, _, cx| {
                                let action = Action::RemoteGroupAbort { expect_run_id };
                                let said = action.activity_label();
                                ws.backend.submit(action);
                                ws.say(said, cx);
                            });
                        },
                    );
                }
                let action = Action::RemoteGroupContinue {
                    expect_run_id,
                    targets: Vec::new(),
                    prefer_rebase: pull_setting() == PullButtonMode::Rebase,
                };
                let said = action.activity_label();
                self.backend.submit(action);
                self.say(said, cx);
            }
            GitOp::PullMode(mode) => self.list_remotes(cx, move |this, remotes, _, cx| {
                let default = remote_of_branch(&refs, &remotes, head_name(&head));
                match pull_action(mode, head.as_ref(), default.as_deref()) {
                    Ok((action, said)) => {
                        this.backend.submit(action);
                        this.say(said, cx);
                    }
                    Err(why) => status::set_error(cx, why),
                }
            }),
            GitOp::PushToRemote => {
                let Some(head) = head else {
                    return self.say(msg::remotes::DETACHED_PUSH.get(), cx);
                };
                let name = head.name.clone();
                self.list_remotes(cx, move |this, remotes, window, cx| {
                    this.choose_remote(
                        msg::remotes::push_to_title(&head.name),
                        &refs,
                        &remotes,
                        &name,
                        window,
                        cx,
                        move |this, remote, cx| {
                            this.backend.submit(push_action(&remote, &head, false));
                            this.say(msg::remotes::pushing_to(&head.name, &remote), cx);
                        },
                    )
                });
            }
            GitOp::PullFromOne => {
                let Some(head) = head else {
                    return self.say(msg::remotes::DETACHED_PULL.get(), cx);
                };
                let name = head.name.clone();
                self.list_remotes(cx, move |this, remotes, window, cx| {
                    this.choose_remote(
                        msg::remotes::PULL_TITLE.get().to_string(),
                        &refs,
                        &remotes,
                        &name,
                        window,
                        cx,
                        move |this, remote, cx| {
                            let from = format!("{remote}/{}", head.name);
                            this.backend.submit(Action::Pull(PullOptions {
                                mode: core_pull_mode(pull_setting()),
                                remote: Some(remote),
                                remote_branch: Some(head.name.clone()),
                            }));
                            this.say(msg::remotes::pulling_from(from, &head.name), cx);
                        },
                    )
                });
            }
            GitOp::ForcePushWithLease => {
                let Some(head) = head else {
                    return self.say(msg::remotes::DETACHED_PUSH.get(), cx);
                };
                self.list_remotes(cx, move |this, remotes, window, cx| match remote_of_branch(
                    &refs, &remotes, &head.name,
                ) {
                    Some(remote) => this.confirm_force_push(head, remote, window, cx),
                    None => this.say(msg::remotes::NO_REMOTE_ADD.get(), cx),
                });
            }
            GitOp::PushToAllTargets => match head {
                Some(head) => self.grouped(GroupMode::Push, head.name, None, true, window, cx),
                None => self.say(msg::remotes::DETACHED_PUSH.get(), cx),
            },
            GitOp::PullFromAllSources => match head {
                Some(head) => self.grouped(GroupMode::Pull, head.name, None, true, window, cx),
                None => self.say(msg::remotes::DETACHED_PULL.get(), cx),
            },
            GitOp::PushToSelected => {
                let Some(head) = head else {
                    return self.say(msg::remotes::DETACHED_PUSH.get(), cx);
                };
                self.push_to_selected_of(head.name, cx);
            }
        }
    }

    /// "Push to selected remotes..." of a branch's menu: the tick form for that branch.
    /// The remotes and the branch's configured targets (`RemoteGroupStatus`) are read first, so the form
    /// opens with the terminal UI's ticks.
    pub(in crate::app) fn push_to_selected_of(&mut self, branch: String, cx: &mut Context<Self>) {
        let status = self.backend.call_typed::<RemoteGroupStatus>(
            OperationKind::RemoteGroupStatus,
            serde_json::json!({ "branch": branch }),
        );
        self.list_remotes(cx, move |_, remotes, _, cx| {
            cx.spawn(async move |this, cx| {
                let status = status.await.ok();
                let _ = this.update(cx, |_, cx| {
                    with_workspace(cx, move |ws, window, cx| {
                        ws.select_remotes_form(branch, remotes, status, window, cx)
                    })
                });
            })
            .detach();
        });
    }

    /// Reads the remotes, then runs `then` with them.
    pub(super) fn list_remotes(
        &mut self,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<Remote>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let remotes = self.backend.remotes();
        cx.spawn(async move |this, cx| {
            let remotes = remotes.await;
            let _ = this.update(cx, |_, cx| match remotes {
                Ok(list) => with_workspace(cx, move |ws, window, cx| then(ws, list, window, cx)),
                Err(why) => status::set_error(cx, why),
            });
        })
        .detach();
    }

    /// The Pull button's dropdown as a question: the three modes, Fetch All and Pull all branches.
    fn pull_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use msg::remotes as m;
        let rows: [(String, GitOp); 5] = [
            (
                m::PULL_MERGE.get().to_string(),
                GitOp::PullMode(PullButtonMode::Merge),
            ),
            (
                m::PULL_FF_ONLY.get().to_string(),
                GitOp::PullMode(PullButtonMode::FfOnly),
            ),
            (
                m::PULL_REBASE.get().to_string(),
                GitOp::PullMode(PullButtonMode::Rebase),
            ),
            (
                m::PULL_ALL_BRANCHES.get().to_string(),
                GitOp::PullAllBranches(None),
            ),
            (m::FETCH_ALL.get().to_string(), GitOp::RefreshAll),
        ];
        let spec = question(
            m::PULL_TITLE.get().to_string(),
            Vec::new(),
            rows.iter().map(|(l, _)| Choice::new(l.clone())).collect(),
            false,
        );
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                let op = rows[ix].1;
                if op == GitOp::RefreshAll {
                    // The dropdown's Fetch All only fetches.
                    with_workspace(cx, |ws, _, cx| {
                        ws.backend.submit(Action::FetchAll);
                        ws.say(msg::remotes::FETCHING_ALL.get(), cx);
                    });
                } else {
                    with_workspace(cx, move |ws, window, cx| ws.run_git_op(op, window, cx));
                }
            },
            || {},
        );
    }

    /// A question listing the remotes (the branch's own marked as the default); `then` runs on the
    /// chosen one.
    #[allow(clippy::too_many_arguments)]
    fn choose_remote(
        &mut self,
        title: String,
        refs: &[gitpoulpi_core::domain::Ref],
        remotes: &[Remote],
        branch: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, String, &mut Context<Self>) + 'static,
    ) {
        if remotes.is_empty() {
            return self.say(msg::remotes::NO_REMOTE_ADD.get(), cx);
        }
        let default = remote_of_branch(refs, remotes, branch);
        let names: Vec<String> = remotes.iter().map(|r| r.name.clone()).collect();
        let choices = names
            .iter()
            .map(|n| {
                if default.as_deref() == Some(n.as_str()) {
                    Choice::new(format!("{n} {}", msg::remotes::DEFAULT_MARK.get()))
                } else {
                    Choice::new(n.clone())
                }
            })
            .collect();
        dialogs::open(
            window,
            cx,
            question(title, Vec::new(), choices, false),
            move |ix, cx| {
                let remote = names[ix].clone();
                with_workspace(cx, move |ws, _, cx| then(ws, remote, cx));
            },
            || {},
        );
    }

    /// Force push with lease: asks first, nothing is highlighted before a key is pressed.
    fn confirm_force_push(
        &mut self,
        head: HeadBranch,
        remote: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = question(
            msg::remotes::FORCE_PUSH_LEASE.get().to_string(),
            msg::remotes::force_confirm(&head.name, &remote)
                .lines()
                .map(str::to_string)
                .collect(),
            vec![
                Choice::destructive(msg::remotes::FORCE_PUSH_LEASE.get()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            true,
        );
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    with_workspace(cx, move |ws, _, cx| {
                        ws.backend.submit(push_action(&remote, &head, true));
                        ws.say(msg::remotes::pushing_to(&head.name, &remote), cx);
                    });
                }
            },
            || {},
        );
    }

    /// The one-off "Push to selected remotes", the terminal UI's selection step: a tick per remote with the
    /// branch's name there (the branch's upstream and push targets ticked, the only remote when none is),
    /// "Remember for this branch", then Next asks the plan for the ticked ones. Remember writes the ticked
    /// remotes that are not the upstream as the branch's push targets (one `BranchSetRemotes`, the pull
    /// sources kept).
    fn select_remotes_form(
        &mut self,
        branch: String,
        remotes: Vec<Remote>,
        status: Option<RemoteGroupStatus>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if remotes.is_empty() {
            return self.say(msg::remotes::NO_REMOTE_ADD.get(), cx);
        }
        let rows = select_rows(&branch, &remotes, status.as_ref());
        let table = cx.new(|cx| push_plan::SelectTable::new(rows, cx));
        let spec = FormSpec {
            title: msg::push_group::title_select(&branch),
            intro: vec![msg::push_group::SELECT_HINT.get().to_string()],
            fields: Vec::new(),
            submit: msg::push_group::BTN_NEXT.get().to_string(),
            cancel: msg::push_group::BTN_CANCEL.get().to_string(),
        };
        let ok = table.read(cx).ok.clone();
        let chosen = table.clone();
        // Centred in the window, as the terminal UI's push group dialog (`push_group_ui/render.rs`).
        let form = form_dialog::open_framed(
            window,
            cx,
            spec,
            PUSH_DIALOG_WIDTH,
            crate::movable::Frame::movable("push_group").centered(),
            move |_| {
                if ok.get() {
                    Ok(())
                } else {
                    Err(msg::push_group::SELECT_NONE.get().to_string())
                }
            },
            move |_, _, cx| {
                let (ticked, remember) = {
                    let t = chosen.read(cx);
                    let remember = t
                        .remember
                        .then(|| remember_action(&branch, &t.rows, status.as_ref()))
                        .flatten();
                    (t.ticked(), remember)
                };
                with_workspace(cx, move |ws, window, cx| {
                    if let Some(action) = remember {
                        ws.backend.submit(action);
                    }
                    ws.grouped(GroupMode::Push, branch, Some(ticked), false, window, cx)
                });
            },
        );
        let weak = form.downgrade();
        table.update(cx, |t, _| {
            t.on_enter = Some(std::rc::Rc::new(move |window, cx| {
                if let Some(form) = weak.upgrade() {
                    form.update(cx, |f, cx| f.submit(window, cx));
                }
            }));
        });
        form.update(cx, |f, cx| {
            f.set_body(table.clone().into(), cx);
            f.set_submit_first(cx);
            f.set_hints_below(cx);
            f.set_hints(
                || {
                    vec![(
                        msg::push_group::HINT_SELECT.get().to_string(),
                        String::new(),
                    )]
                },
                cx,
            );
        });
        let focus = table.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    /// The plan step of `branch`'s grouped push, left open to decide (the terminal UI's
    /// `PushGroupUi::open_plan`): a refused push of a branch with extra targets lands here.
    pub(super) fn open_push_group_plan(
        &mut self,
        branch: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.grouped(GroupMode::Push, branch, None, false, window, cx);
    }

    /// The grouped push or pull of `branch`: asks the daemon for the plan, then shows the plan step (the
    /// terminal UI's `Step::Plan`). With `auto_run` (the Push and Pull buttons on a branch with extra
    /// remotes) a plan whose every row needs no decision runs at once, as the terminal UI's does.
    fn grouped(
        &mut self,
        mode: GroupMode,
        branch: String,
        targets: Option<Vec<TargetRef>>,
        auto_run: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prefer_rebase = pull_setting() == PullButtonMode::Rebase;
        let ff_only = pull_setting() == PullButtonMode::FfOnly;
        let table = cx
            .new(|cx| push_plan::PlanTable::new(branch, mode, targets, prefer_rebase, ff_only, cx));
        if !auto_run {
            self.plan_form(table.clone(), window, cx);
        }
        self.ask_plan(table, auto_run, cx);
    }

    /// Asks the daemon for `table`'s plan and fills it; with `auto_run` it then runs an unattended plan, or
    /// shows the plan step for the decisions.
    fn ask_plan(
        &mut self,
        table: gpui_kit::Entity<push_plan::PlanTable>,
        auto_run: bool,
        cx: &mut Context<Self>,
    ) {
        let request = {
            let t = table.read(cx);
            RemoteGroupPlanRequest {
                branch: t.branch.clone(),
                mode: t.mode,
                targets: t.targets.clone(),
                preflight: true,
                prefer_rebase: t.prefer_rebase,
                refused: Vec::new(),
            }
        };
        table.update(cx, |t, cx| {
            t.reload();
            cx.notify();
        });
        let plan = self.backend.call_typed::<RemoteGroupPlan>(
            OperationKind::RemoteGroupPlan,
            serde_json::to_value(&request).unwrap_or_default(),
        );
        cx.spawn(async move |_, cx| {
            let plan = plan.await.map_err(|e| e.to_string());
            table.update(cx, |t, cx| {
                t.fill(plan);
                cx.notify();
            });
            if auto_run {
                cx.update(|cx| {
                    let unattended = table.read(cx).unattended();
                    with_workspace(cx, move |ws, window, cx| {
                        if unattended {
                            ws.run_group(&table, window, cx);
                        } else {
                            ws.plan_form(table, window, cx);
                        }
                    });
                });
            }
        })
        .detach();
    }

    /// The plan step in the form dialog: the table, Fetch again, Skip problems, Cancel and Run.
    fn plan_form(
        &mut self,
        table: gpui_kit::Entity<push_plan::PlanTable>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let spec = FormSpec {
            title: plan_title(table.read(cx)),
            intro: Vec::new(),
            fields: Vec::new(),
            submit: msg::push_group::BTN_RUN.get().to_string(),
            cancel: msg::push_group::BTN_CANCEL.get().to_string(),
        };
        let ok = table.read(cx).ok.clone();
        let run = table.clone();
        // Centred in the window, as the terminal UI's push group dialog (`push_group_ui/render.rs`).
        let form = form_dialog::open_framed(
            window,
            cx,
            spec,
            PUSH_DIALOG_WIDTH,
            crate::movable::Frame::movable("push_group").centered(),
            move |_| {
                if ok.get() {
                    Ok(())
                } else {
                    Err(msg::push_group::LOADING.get().to_string())
                }
            },
            move |_, _, cx| {
                with_workspace(cx, move |ws, window, cx| ws.run_group(&run, window, cx));
            },
        );
        push_plan::set_current(&table, cx);
        let weak = form.downgrade();
        let again: form_dialog::ExtraRun = {
            let table = table.downgrade();
            std::rc::Rc::new(move |_, cx| {
                if let Some(table) = table.upgrade() {
                    with_workspace(cx, move |ws, _, cx| ws.ask_plan(table, false, cx));
                }
            })
        };
        let skip: form_dialog::ExtraRun = {
            let table = table.downgrade();
            std::rc::Rc::new(move |_, cx| {
                if let Some(table) = table.upgrade() {
                    table.update(cx, |t, cx| {
                        t.skip_problems();
                        cx.notify();
                    });
                }
            })
        };
        table.update(cx, |t, _| {
            t.on_again = Some(again.clone());
            t.on_run = Some(std::rc::Rc::new(move |window, cx| {
                if let Some(form) = weak.upgrade() {
                    form.update(cx, |f, cx| f.submit(window, cx));
                }
            }));
        });
        form.update(cx, |f, cx| {
            f.set_body(table.clone().into(), cx);
            f.set_hints_below(cx);
            f.add_button(
                msg::push_group::BTN_FETCH_AGAIN.get().to_string(),
                again,
                cx,
            );
            f.add_button(
                msg::push_group::BTN_SKIP_PROBLEMS.get().to_string(),
                skip,
                cx,
            );
            f.set_hints(
                || vec![(msg::push_group::HINT_PLAN.get().to_string(), String::new())],
                cx,
            );
        });
        // The title says how many remotes once the plan is in.
        let title_form = form.downgrade();
        cx.observe(&table, move |_, table, cx| {
            let title = plan_title(table.read(cx));
            if let Some(form) = title_form.upgrade() {
                form.update(cx, |f, cx| f.set_title(title, cx));
            }
        })
        .detach();
        let focus = table.read(cx).focus_handle(cx);
        window.defer(cx, move |window, cx| focus.focus(window, cx));
    }

    /// Run: the decisions go to the daemon (after the force question when a row force-pushes), and the
    /// progress of the run shows (the terminal UI's `Step::Run`).
    fn run_group(
        &mut self,
        table: &gpui_kit::Entity<push_plan::PlanTable>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (request, force, branch, remotes, mode) = {
            let t = table.read(cx);
            (
                t.request(),
                t.force_rows(),
                t.branch.clone(),
                t.rows
                    .iter()
                    .map(|r| r.t.remote.clone())
                    .collect::<Vec<_>>(),
                t.mode,
            )
        };
        let said = match mode {
            GroupMode::Push => msg::remotes::pushing_to_all(&branch, remotes.join(", ")),
            GroupMode::Pull => msg::remotes::pulling_from_all(&branch, remotes.join(", ")),
        };
        let submit = move |ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>| {
            let before = ws.backend.host().group_run().and_then(|r| r.run_id);
            ws.backend.submit(Action::RemoteGroupRun(Box::new(request)));
            ws.say(said, cx);
            ws.show_group_progress(before, window, cx);
        };
        if force.is_empty() {
            return submit(self, window, cx);
        }
        let total: u32 = force.iter().map(|(_, n)| *n).sum();
        let names = force
            .iter()
            .map(|(r, _)| r.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let spec = question(
            msg::remotes::FORCE_PUSH_LEASE.get().to_string(),
            msg::push_group::force_confirm(u64::from(total), &branch, names)
                .lines()
                .map(str::to_string)
                .collect(),
            vec![
                Choice::destructive(msg::remotes::FORCE_PUSH_LEASE.get()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            true,
        );
        dialogs::open(
            window,
            cx,
            spec,
            move |ix, cx| {
                if ix == 0 {
                    with_workspace(cx, submit);
                }
            },
            || {},
        );
    }

    /// Opens the grouped run's progress once the daemon has started it (a run other than `before`, the one
    /// the host knew when Run was pressed).
    fn show_group_progress(
        &mut self,
        before: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let backend = self.backend.clone();
        cx.spawn_in(window, async move |_, cx| {
            for _ in 0..50 {
                let started = backend
                    .host()
                    .group_run()
                    .is_some_and(|r| r.going() || (r.run_id.is_some() && r.run_id != before));
                if started {
                    let _ = cx.update(|window, cx| {
                        crate::panels::activity::group::open(window, cx);
                    });
                    return;
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
            }
        })
        .detach();
    }
}

/// The grouped push dialogs are wider than a form: the plan is a table (the terminal UI's is 100 columns).
const PUSH_DIALOG_WIDTH: f32 = 640.0;

/// The plan step's title: how many remotes once the plan is in, the branch alone before.
fn plan_title(t: &push_plan::PlanTable) -> String {
    let n = t.rows.len() as u64;
    match t.mode {
        GroupMode::Push if n > 0 => msg::push_group::title_plan(n, &t.branch),
        GroupMode::Pull if n > 0 => msg::push_group::title_pull_plan(n, &t.branch),
        _ => msg::push_group::title_run(&t.branch),
    }
}

fn head_name(head: &Option<HeadBranch>) -> &str {
    head.as_ref().map(|h| h.name.as_str()).unwrap_or("")
}

/// The terminal UI's `Select::poll`: a remote the branch is configured for (upstream or push target)
/// starts ticked with that branch name; with none configured, a single remote starts ticked.
fn select_rows(
    branch: &str,
    remotes: &[Remote],
    status: Option<&RemoteGroupStatus>,
) -> Vec<push_plan::SelRow> {
    let configured = |name: &str| -> Option<&TargetRef> {
        let s = status?;
        s.remotes
            .primary
            .iter()
            .chain(s.remotes.push_to.iter())
            .find(|t| t.remote == name)
    };
    let mut rows: Vec<push_plan::SelRow> = remotes
        .iter()
        .map(|r| {
            let t = configured(&r.name);
            push_plan::SelRow {
                remote: r.name.clone(),
                dest: t.map_or_else(|| branch.to_string(), |t| t.branch.clone()),
                checked: t.is_some(),
                primary: status
                    .and_then(|s| s.remotes.primary.as_ref())
                    .is_some_and(|p| p.remote == r.name),
            }
        })
        .collect();
    if rows.iter().all(|r| !r.checked) && rows.len() == 1 {
        rows[0].checked = true;
    }
    rows
}

/// What "Remember for this branch" writes (the terminal UI's `Select::remember_action`).
fn remember_action(
    branch: &str,
    rows: &[push_plan::SelRow],
    status: Option<&RemoteGroupStatus>,
) -> Option<Action> {
    let status = status?;
    let push_to = rows
        .iter()
        .filter(|r| r.checked && !r.primary)
        .map(|r| {
            TargetRef {
                remote: r.remote.clone(),
                branch: r.dest.clone(),
            }
            .to_value(branch)
        })
        .collect();
    let pull_from = status
        .remotes
        .pull_from
        .iter()
        .map(|t| t.to_value(branch))
        .collect();
    Some(Action::BranchSetRemotes {
        branch: branch.to_string(),
        upstream: None,
        push_to,
        pull_from,
    })
}
