//! Executing one step of a run in the window: the part of `gitpoulpi_link::sequence_exec` only a window
//! can do. The decisions (which kind of step, which submitted action is its own, the template
//! variables, which need the frontend must serve) are the shared ones; here each need is served or
//! refused with a sentence:
//!
//! - served by the window: the AI request whose end the run waits for, the AI composer, the stash
//!   message prompt, the worktree (silently when the step never pauses, else its form prefilled), opening
//!   the worktree as a tab, a push (the remote of the step, else the branch's upstream, else `origin`:
//!   this window has no chooser), the force push's confirmation, the AI agent, an Open in entry and the
//!   terminal (both honour the user's `ui.terminal_launch` template).
//! - everything else runs as its palette command with the step's ticket armed.

use gitpoulpi_i18n::msg;
use std::path::{Path, PathBuf};

use gitpoulpi_app::palette::{unavailable_reason, PaletteCommand};
use gitpoulpi_config::sequences::PauseMode;
use gitpoulpi_config::AiAction;
use gitpoulpi_core::domain::{
    PushOptions, Ref, RefKind, Worktree, WorktreeAddOptions, WorktreeStart,
};
use gitpoulpi_i18n::msg::sequence_run as m;
use gitpoulpi_link::sequence_exec::{self as exec, Plan};
use gitpoulpi_link::sequence_machine::{DialogKind, ExecResult, Run, StepOptions};
use gitpoulpi_link::{Action, Ticket};
use gpui_kit::component::WindowExt as _;
use gpui_kit::{App, Window};

use crate::commands::{self, status, Command};

/// What a step reads of the window's repository.
pub(super) struct Facts {
    pub root: PathBuf,
    pub refs: Vec<Ref>,
    pub worktrees: Vec<Worktree>,
}

pub(super) fn facts(cx: &App) -> Option<Facts> {
    let ws = crate::app::workspace_of(cx)?;
    let ws = ws.read(cx);
    let panel = ws.refs.read(cx);
    Some(Facts {
        root: ws.backend().repo_root(),
        refs: panel.snapshot().refs,
        worktrees: panel.worktrees().to_vec(),
    })
}

fn head(refs: &[Ref]) -> Option<&Ref> {
    refs.iter()
        .find(|r| r.is_head && matches!(r.kind, RefKind::LocalBranch { .. }))
}

fn head_name(refs: &[Ref]) -> String {
    match head(refs).map(|r| &r.kind) {
        Some(RefKind::LocalBranch { name }) => name.clone(),
        _ => String::new(),
    }
}

fn branch_choices(
    refs: &[Ref],
    worktrees: &[Worktree],
) -> Vec<gitpoulpi_app::worktree_form::BranchChoice> {
    refs.iter()
        .filter_map(|r| match &r.kind {
            RefKind::LocalBranch { name } => Some(gitpoulpi_app::worktree_form::BranchChoice {
                name: name.clone(),
                busy: r.is_head || worktrees.iter().any(|w| w.branch.as_deref() == Some(name)),
            }),
            _ => None,
        })
        .collect()
}

/// A template (`name`, `message`) expanded; a name already used by a branch or a worktree folder gets
/// the next `${n}`.
pub(super) fn expanded(template: &str, facts: &Facts) -> String {
    let branches = branch_choices(&facts.refs, &facts.worktrees);
    let taken = |candidate: &str| {
        branches.iter().any(|b| b.name == candidate)
            || gitpoulpi_app::worktree_form::default_worktree_path(&facts.root, candidate).exists()
    };
    exec::expand(template, &head_name(&facts.refs), &taken)
}

/// The worktree a step adds, from its options: `name` is the (expanded) name and so the folder,
/// `reference` where it starts (a branch; none: the current branch for "from current", a chosen one for
/// "choose"). A start that is checked out elsewhere gets a branch of its own named like the worktree.
pub(super) fn plan_worktree(
    facts: &Facts,
    choose: bool,
    name: &str,
    reference: Option<&str>,
) -> Result<(PathBuf, WorktreeAddOptions), String> {
    use gitpoulpi_app::worktree_form::{
        default_worktree_path, seed_from_head, seed_to_choose, WorktreeFields,
    };
    let Some(seed) = (if choose {
        seed_to_choose(&facts.refs, &facts.worktrees)
    } else {
        seed_from_head(&facts.refs, &facts.worktrees)
    }) else {
        return Err(gitpoulpi_i18n::msg::worktree_manage::NO_HEAD
            .get()
            .to_string());
    };
    let branches = branch_choices(&facts.refs, &facts.worktrees);
    let (start, busy) = match reference {
        Some(r) => (
            WorktreeStart::Branch(r.to_string()),
            branches
                .iter()
                .find(|b| b.name == r)
                .is_some_and(|b| b.busy),
        ),
        None => (seed.start.clone(), seed.branch_busy),
    };
    let branch = match (reference, busy) {
        (Some(r), false) => r.to_string(),
        _ => name.to_string(),
    };
    let path = default_worktree_path(&facts.root, name);
    WorktreeFields {
        name,
        path: &path.to_string_lossy(),
        branch: &branch,
        start: &start,
        seed: &seed,
        start_busy: busy,
        branches: &branches,
    }
    .plan()
}

/// Where a push of the checked-out branch goes: (remote, branch, set the upstream). The step's `remote`
/// when it names one, else the remote of the branch's upstream, else `origin`, else the only remote.
pub(super) fn push_target(
    refs: &[Ref],
    remote: Option<&str>,
) -> Result<(String, String, bool), String> {
    let head = head(refs).ok_or_else(|| msg::desktop::PUSH_DETACHED.get().to_string())?;
    let RefKind::LocalBranch { name: branch } = &head.kind else {
        return Err(msg::desktop::PUSH_DETACHED.get().to_string());
    };
    let known: Vec<(&str, String)> = refs
        .iter()
        .filter_map(|r| match &r.kind {
            RefKind::RemoteBranch { remote, name } => {
                Some((remote.as_str(), format!("{remote}/{name}")))
            }
            _ => None,
        })
        .collect();
    let set_upstream = head.upstream.is_none();
    if let Some(remote) = remote {
        return Ok((remote.to_string(), branch.clone(), set_upstream));
    }
    if let Some(up) = &head.upstream {
        if let Some((remote, _)) = known.iter().find(|(_, full)| full == up) {
            return Ok(((*remote).to_string(), branch.clone(), false));
        }
    }
    let mut names: Vec<&str> = known.iter().map(|(r, _)| *r).collect();
    names.sort_unstable();
    names.dedup();
    let remote = if names.contains(&"origin") {
        "origin"
    } else if names.len() == 1 {
        names[0]
    } else if names.is_empty() {
        return Err(msg::desktop::PUSH_NO_REMOTE.get().to_string());
    } else {
        return Err(msg::desktop::PUSH_CHOOSE_REMOTE.get().to_string());
    };
    Ok((remote.to_string(), branch.clone(), set_upstream))
}

fn push_action(remote: String, branch: String, set_upstream: bool, lease: bool) -> Action {
    Action::Push {
        remote,
        opts: PushOptions {
            branch: Some(branch),
            set_upstream,
            force_with_lease: lease,
            ..PushOptions::default()
        },
    }
}

/// Submits `action` under the step's ticket.
fn submit_as(cx: &App, ticket: Ticket, action: Action) {
    if let Some(ws) = crate::app::workspace_of(cx) {
        ws.read(cx)
            .backend()
            .submitting(|l| l.submit_as(Some(ticket), action));
    }
}

fn refusal(label: &str, cx: &App) -> ExecResult {
    ExecResult::Refused(
        status::current(cx)
            .map(|s| s.to_string())
            .unwrap_or_else(|| m::step_failed_start(label)),
    )
}

/// Runs `command` with `ticket` armed for the action it submits. `true`: the ticket was used.
fn run_armed(
    command: PaletteCommand,
    ticket: Ticket,
    plan: Plan,
    window: &mut Window,
    cx: &mut App,
) -> bool {
    gitpoulpi_link::arm(ticket, exec::accepts(plan));
    status::clear(cx);
    commands::run(Command::Palette(command), window, cx);
    gitpoulpi_link::armed() != Some(ticket)
}

fn dialog_open(window: &mut Window, cx: &mut App) -> bool {
    window.has_active_dialog(cx) || commands::picker::current(cx).is_some()
}

/// Executes step `index` of `run`.
pub(super) fn execute(
    run: &Run,
    index: usize,
    ticket: Ticket,
    command: Option<PaletteCommand>,
    options: &StepOptions,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    let step = &run.steps[index];
    let label = step.label.clone();
    let Some(command) = command else {
        return ExecResult::Refused(m::step_unknown(&label));
    };
    let plan = exec::plan(&step.id);
    // A push finds its own remote from the refs (and says why it cannot): the palette's context does not
    // know the remotes of this window.
    let ctx = commands::context::window_state(window, cx).palette_context();
    if !matches!(plan, Plan::Push | Plan::ForcePush) {
        if let Some(reason) = unavailable_reason(command, ctx) {
            return ExecResult::Refused(m::step_unavailable(&label, reason));
        }
    }
    let never = step.pause == PauseMode::Never;
    gitpoulpi_link::disarm();
    match plan {
        Plan::Stage | Plan::Action | Plan::StashMessage => {
            if commands::ops::op_for(Command::Palette(command)).is_none() {
                return ExecResult::Refused(commands::exec::why_no_op(Command::Palette(command)));
            }
            if run_armed(command, ticket, plan, window, cx) {
                ExecResult::Submitted
            } else if dialog_open(window, cx) {
                // A form or prompt of the command: its submit takes the armed ticket.
                ExecResult::Dialog(DialogKind::Other)
            } else {
                gitpoulpi_link::disarm();
                refusal(&label, cx)
            }
        }
        Plan::Instant => instant(&step.id, run, cx),
        Plan::Commit => commit(command, ticket, options, &label, window, cx),
        Plan::Ai(kind) => ai(command, ticket, plan, kind, &label, window, cx),
        Plan::Compose => ai(
            command,
            ticket,
            plan,
            AiAction::CommitComposer,
            &label,
            window,
            cx,
        ),
        Plan::Push => push(ticket, options, never, &label, window, cx),
        Plan::ForcePush => force_push(ticket, options, &label, window, cx),
        Plan::Worktree { choose } => worktree(ticket, options, never, choose, &label, window, cx),
        Plan::OpenWorktreeInTab => {
            // The run's next steps act in that tab: the window follows it (`super::follow_target`).
            if let Some(path) = run.ctx.last_worktree.clone() {
                crate::app::tabs::open_in_tab(path, cx);
            }
            ExecResult::Instant
        }
        Plan::AgentHere => agent(options, &run.ctx.target_root, cx),
        Plan::OpenInLabel => {
            let config = crate::prefs::PrefsStore::get(cx).common().clone();
            match crate::launch::open_in_label(
                &config,
                options.text("label").unwrap_or(""),
                &run.ctx.target_root,
            ) {
                Ok(said) => {
                    status::set(cx, said);
                    ExecResult::Instant
                }
                Err(why) => ExecResult::Refused(why),
            }
        }
    }
}

/// Opening a terminal or the default Open in entry on the run's tab: returns at once.
fn instant(id: &str, run: &Run, cx: &mut App) -> ExecResult {
    let folder = &run.ctx.target_root;
    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    let result = if id == "tab_dir_terminal" {
        crate::launch::terminal_here(&config, folder)
    } else {
        let entries = crate::commands::file_ops::open_in_entries(
            &crate::commands::file_ops::External::of(&config),
        );
        match entries.first() {
            Some(entry) => gitpoulpi_link::open_in::run_entry(
                entry,
                folder,
                crate::launch::repo_info_for(&config, folder),
                crate::launch::report_late,
            ),
            None => Err(gitpoulpi_i18n::msg::open_in_run::no_entry(1)),
        }
    };
    match result {
        Ok(said) => {
            status::set(cx, said);
            ExecResult::Instant
        }
        Err(why) => ExecResult::Refused(why),
    }
}

#[cfg(feature = "ai")]
fn agent(options: &StepOptions, folder: &Path, cx: &mut App) -> ExecResult {
    let config = crate::prefs::PrefsStore::get(cx).common().clone();
    match crate::launch::agent_here(&config, options.text("profile").unwrap_or(""), folder) {
        Ok(said) => {
            status::set(cx, said);
            ExecResult::Instant
        }
        Err(why) => ExecResult::Refused(why),
    }
}

#[cfg(not(feature = "ai"))]
fn agent(_: &StepOptions, _: &Path, _: &mut App) -> ExecResult {
    ExecResult::Refused(crate::strings::not_in_build(
        gitpoulpi_i18n::msg::ai_page::OPEN_AGENT.get(),
    ))
}

fn commit(
    command: PaletteCommand,
    ticket: Ticket,
    options: &StepOptions,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    if let (Some(template), Some(ws), Some(facts)) = (
        options.text("message"),
        crate::app::workspace_of(cx),
        facts(cx),
    ) {
        let text = expanded(template, &facts);
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| {
                if r.summary_text(cx).trim().is_empty() {
                    let description = r.description_text(cx);
                    r.set_message(&text, &description, window, cx);
                }
            })
        });
    }
    if run_armed(command, ticket, Plan::Commit, window, cx) {
        return ExecResult::Submitted;
    }
    // Not committed: no message is the usual reason, and the run waits for the person to give one (the
    // commit then takes the armed ticket).
    let empty = crate::app::workspace_of(cx).is_some_and(|ws| {
        ws.read(cx)
            .right
            .read(cx)
            .summary_text(cx)
            .trim()
            .is_empty()
    });
    if empty && !dialog_open(window, cx) {
        return ExecResult::EmptyCommit;
    }
    if dialog_open(window, cx) {
        return ExecResult::Dialog(DialogKind::Other);
    }
    gitpoulpi_link::disarm();
    // The composer's own reason (it says it on the status line a moment later, too late for the run).
    let blocker =
        crate::app::workspace_of(cx).and_then(|ws| ws.read(cx).right.read(cx).commit_blocker(cx));
    match blocker {
        Some(why) => ExecResult::Refused(why.to_string()),
        None => refusal(label, cx),
    }
}

fn ai(
    command: PaletteCommand,
    ticket: Ticket,
    plan: Plan,
    kind: AiAction,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    if commands::ops::op_for(Command::Palette(command)).is_none() {
        return ExecResult::Refused(commands::exec::why_no_op(Command::Palette(command)));
    }
    // An end left over from an earlier request is not this step's.
    while gitpoulpi_app::ai_state::take_finished(kind).is_some() {}
    run_armed(command, ticket, plan, window, cx);
    gitpoulpi_link::disarm();
    #[cfg(feature = "ai")]
    if crate::ai::running() {
        return ExecResult::AiStarted;
    }
    refusal(label, cx)
}

fn push(
    ticket: Ticket,
    options: &StepOptions,
    never: bool,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    let remote = options.text("remote");
    if never && remote.is_none() {
        return ExecResult::Refused(m::step_needs_option(label, "remote"));
    }
    let Some(facts) = facts(cx) else {
        return ExecResult::Refused(msg::desktop::OPEN_A_REPOSITORY_FIRST.get().to_string());
    };
    let _ = window;
    match push_target(&facts.refs, remote) {
        Ok((remote, branch, set_upstream)) => {
            status::set(
                cx,
                gitpoulpi_i18n::msg::remotes::pushing_to(&branch, &remote),
            );
            submit_as(cx, ticket, push_action(remote, branch, set_upstream, false));
            ExecResult::Submitted
        }
        Err(why) => ExecResult::Refused(why),
    }
}

/// The force push asks first, whatever the step's pause: the question is the one of the terminal UI.
fn force_push(
    ticket: Ticket,
    options: &StepOptions,
    _label: &str,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    use crate::dialogs::{self, Choice, Spec};
    let Some(facts) = facts(cx) else {
        return ExecResult::Refused(msg::desktop::OPEN_A_REPOSITORY_FIRST.get().to_string());
    };
    let (remote, branch, _) = match push_target(&facts.refs, options.text("remote")) {
        Ok(t) => t,
        Err(why) => return ExecResult::Refused(why),
    };
    // The answer takes the step's ticket: Yes submits under it, a dismissal ends the run (the
    // dialog closing with the ticket still armed).
    gitpoulpi_link::arm(ticket, exec::accepts(Plan::ForcePush));
    let lines: Vec<String> = gitpoulpi_i18n::msg::remotes::force_confirm(&branch, &remote)
        .lines()
        .map(str::to_string)
        .collect();
    dialogs::open(
        window,
        cx,
        Spec {
            title: gitpoulpi_i18n::msg::confirm_button::FORCE_PUSH
                .get()
                .to_string(),
            lines,
            choices: vec![
                Choice::destructive(gitpoulpi_i18n::msg::confirm_button::FORCE_PUSH.get()),
                Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
            ],
            hint: String::new(),
            // The terminal UI's `Confirm` of a force push: Force push is focused, `y` / Enter confirm.
            highlight_first: true,
            yes_no_keys: true,
        },
        move |ix, cx| {
            if ix == 0 {
                status::set(
                    cx,
                    gitpoulpi_i18n::msg::remotes::pushing_to(&branch, &remote),
                );
                submit_as(cx, ticket, push_action(remote, branch, false, true));
                gitpoulpi_link::disarm();
            }
        },
        || {},
    );
    ExecResult::Dialog(DialogKind::Confirm)
}

fn worktree(
    ticket: Ticket,
    options: &StepOptions,
    never: bool,
    choose: bool,
    label: &str,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    let Some(facts) = facts(cx) else {
        return ExecResult::Refused(msg::desktop::OPEN_A_REPOSITORY_FIRST.get().to_string());
    };
    let name = options.text("name").map(|t| expanded(t, &facts));
    let reference = options.text("branch").map(str::to_string);
    if never {
        let Some(name) = name else {
            return ExecResult::Refused(m::step_needs_option(label, "name"));
        };
        return match plan_worktree(&facts, choose, &name, reference.as_deref()) {
            Ok((path, opts)) => {
                status::set(
                    cx,
                    gitpoulpi_i18n::msg::repo_dialogs::creating_worktree(path.display()),
                );
                submit_as(
                    cx,
                    ticket,
                    crate::daemon::repo_ops::worktree_add_action(path, opts),
                );
                ExecResult::Submitted
            }
            Err(why) => ExecResult::Refused(why),
        };
    }
    worktree_form(ticket, facts, choose, name, reference, window, cx)
}

/// The Create worktree form, prefilled from the step's options: the person confirms (the submit takes the
/// armed ticket).
fn worktree_form(
    ticket: Ticket,
    facts: Facts,
    choose: bool,
    name: Option<String>,
    reference: Option<String>,
    window: &mut Window,
    cx: &mut App,
) -> ExecResult {
    use crate::form_dialog::{self, Field, FormSpec};
    use gitpoulpi_i18n::msg;
    let name = name.unwrap_or_else(crate::daemon::repo_ops::generated_worktree_name);
    let (path, opts) = match plan_worktree(&facts, choose, &name, reference.as_deref()) {
        Ok(p) => p,
        Err(why) => return ExecResult::Refused(why),
    };
    let branch = opts
        .new_branch
        .clone()
        .or(match &opts.start {
            WorktreeStart::Branch(b) => Some(b.clone()),
            _ => None,
        })
        .unwrap_or_default();
    let spec = FormSpec {
        title: msg::worktree::title(&name),
        intro: Vec::new(),
        fields: vec![
            Field::text(
                msg::worktree::FOLDER.get(),
                msg::worktree::FOLDER_HINT,
                &path.to_string_lossy(),
            ),
            Field::text(
                msg::desktop::WORKTREE_BRANCH_LABEL.get(),
                msg::worktree::NEED_BRANCH,
                &branch,
            ),
        ],
        submit: msg::dialog::CREATE.get().to_string(),
        cancel: msg::dialog::CANCEL.get().to_string(),
    };
    let seed = match if choose {
        gitpoulpi_app::worktree_form::seed_to_choose(&facts.refs, &facts.worktrees)
    } else {
        gitpoulpi_app::worktree_form::seed_from_head(&facts.refs, &facts.worktrees)
    } {
        Some(seed) => seed,
        None => return ExecResult::Refused(msg::worktree_manage::NO_HEAD.get().to_string()),
    };
    let (refs, worktrees) = (facts.refs.clone(), facts.worktrees.clone());
    let check = {
        let (seed, refs, worktrees) = (seed.clone(), refs.clone(), worktrees.clone());
        move |v: &form_dialog::Values| {
            crate::daemon::repo_ops::plan_worktree(&seed, v.text(0), v.text(1), &refs, &worktrees)
                .map(|_| ())
        }
    };
    gitpoulpi_link::arm(ticket, exec::accepts(Plan::Action));
    let form = form_dialog::open_sized(
        window,
        cx,
        spec,
        form_dialog::WIDE_FORM,
        check,
        move |v, _, cx| {
            if let Ok((path, opts)) = crate::daemon::repo_ops::plan_worktree(
                &seed,
                v.text(0),
                v.text(1),
                &refs,
                &worktrees,
            ) {
                status::set(cx, msg::repo_dialogs::creating_worktree(path.display()));
                submit_as(
                    cx,
                    ticket,
                    crate::daemon::repo_ops::worktree_add_action(path, opts),
                );
                gitpoulpi_link::disarm();
            }
        },
    );
    // The terminal UI's worktree dialog: labels left of the fields, at least fourteen wide.
    form.update(cx, |f, cx| f.set_beside(14, cx));
    ExecResult::Dialog(DialogKind::Other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::{Oid, RefVisibility};

    fn r(kind: RefKind, is_head: bool, upstream: Option<&str>) -> Ref {
        Ref {
            kind,
            target: Oid::from_hex(&"1".repeat(40)).unwrap(),
            visibility: RefVisibility::Shown,
            is_head,
            upstream: upstream.map(str::to_string),
            tag_sync: None,
            multi_remote: None,
        }
    }

    fn local(name: &str, head: bool, up: Option<&str>) -> Ref {
        r(RefKind::LocalBranch { name: name.into() }, head, up)
    }

    fn rb(remote: &str, name: &str) -> Ref {
        r(
            RefKind::RemoteBranch {
                remote: remote.into(),
                name: name.into(),
            },
            false,
            None,
        )
    }

    #[test]
    fn a_push_goes_where_the_step_says_else_to_the_upstream_else_origin() {
        let refs = [
            local("main", true, Some("up/main")),
            rb("up", "main"),
            rb("origin", "main"),
        ];
        assert_eq!(push_target(&refs, Some("other")).unwrap().0, "other");
        let (remote, branch, set) = push_target(&refs, None).unwrap();
        assert_eq!(
            (remote.as_str(), branch.as_str(), set),
            ("up", "main", false)
        );
        let refs = [
            local("main", true, None),
            rb("origin", "main"),
            rb("up", "main"),
        ];
        let (remote, _, set) = push_target(&refs, None).unwrap();
        assert_eq!(
            (remote.as_str(), set),
            ("origin", true),
            "a first push sets the upstream"
        );
        let refs = [local("main", true, None), rb("a", "x"), rb("b", "x")];
        assert!(push_target(&refs, None).unwrap_err().contains("remote"));
        let refs = [local("main", false, None)];
        assert!(push_target(&refs, None).is_err(), "detached");
    }
}
