//! The undo history, Activity Log, background jobs and grouped push commands: which registry ids the
//! desktop implements as an [`ActivityOp`] and how one is run. Following `refs_ops.rs`: the ids map to an
//! op here, `ops.rs` carries one dispatch line per direction and `exec.rs` one line to run it. The panels
//! are `panels::activity`; this file only opens them and forwards what the person asked.

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::activity_log::LevelCmd;
use gitpoulpi_app::palette::vocab::jobs_ui::JobsCmd;
use gitpoulpi_app::palette::vocab::safety_cmd::SafetyCmd;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::undo_label::offer_of;
use gitpoulpi_log::Level;
use gpui_kit::{App, AppContext as _, Window};

use super::status;
use crate::app::workspace_of;
use crate::panels::activity::log_model::{Levels, LogTab, Scope};
use crate::panels::activity::safety_model::{Act, Tab};
use crate::panels::activity::{self, activity_log, group, jobs, resolve, safety};

/// The generated families this module implements: `Jobs: Cancel <job>`, one palette row per job that can
/// be cancelled now (`panels/activity/families.rs`), run as [`ActivityOp::CancelJob`].
pub const FAMILIES_DONE: &[&str] = &["jobs.*"];

/// What an undo-history, Activity Log, jobs or grouped-push command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityOp {
    /// Opens the undo-safety panel on a view (the Reflog of HEAD).
    Safety(Tab),
    /// The Reflog of the branch selected in the Refs sidebar.
    ReflogSelected,
    /// A row action or a control of the open undo-safety panel.
    SafetyCmd(SafetyCmd),
    /// Moves the branch back to where the blocked action left it (confirmed).
    UndoOffer,
    /// Drops the blocked newest undo entry (confirmed).
    UndoForget,
    /// Undoes the newest entries when one sequence run made them.
    UndoSequence,
    /// Opens the Activity Log; `global` shows every repository.
    OpenLog {
        global: bool,
    },
    /// A level, tab, scope or scroll command of the Activity Log (opens it when closed).
    Level(LevelCmd),
    CopyLastError,
    OpenLastError,
    /// `View: Copy Diagnostics`: the environment, the latest problem and the log tail to the clipboard.
    CopyDiagnostics,
    /// `Activity Log: Run the Suggested Action` of the last error.
    RunLastErrorRemedy,
    ShowJobs,
    CancelJob(u64),
    CancelAllJobs,
    ShowGroupedPush,
    /// `Ctrl+N m`: the arrange mode on the dialog on top.
    ArrangeDialog,
    /// `Dialog: Reset Position and Size` of the dialog on top.
    ResetDialog,
}

/// The op of a key action, if the desktop implements it here.
pub fn for_action(action: Action) -> Option<ActivityOp> {
    Some(match action {
        Action::GlobalUndoHistory => ActivityOp::Safety(Tab::History),
        // The terminal UI tests the Undo history's chord first and leniently (`Alt+Z` is a subset of
        // `Alt+Shift+Z`, `keys_normal.rs`): the offer's key opens the history there. The palette row
        // `Undo: Restore the Branch...` still asks for the offer.
        Action::GlobalUndoOffer => ActivityOp::Safety(Tab::History),
        Action::NavOpenActivityLog => ActivityOp::OpenLog { global: false },
        Action::NavOpenGlobalLog => ActivityOp::OpenLog { global: true },
        Action::NavShowJobs => ActivityOp::ShowJobs,
        Action::NavArrangeDialog | Action::PaletteArrange => ActivityOp::ArrangeDialog,
        Action::ActivityLogScrollLeft => ActivityOp::Level(LevelCmd::ScrollLeft),
        Action::ActivityLogScrollRight => ActivityOp::Level(LevelCmd::ScrollRight),
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it here.
pub fn for_palette(command: PaletteCommand) -> Option<ActivityOp> {
    use PaletteCommand as C;
    Some(match command {
        C::UndoHistory => ActivityOp::Safety(Tab::History),
        C::ReflogHead => ActivityOp::Safety(Tab::Reflog),
        C::LostCommits => ActivityOp::Safety(Tab::Lost),
        C::ReflogSelectedBranch => ActivityOp::ReflogSelected,
        C::UndoOffer => ActivityOp::UndoOffer,
        C::UndoForget => ActivityOp::UndoForget,
        C::UndoSequence => ActivityOp::UndoSequence,
        // The dialog frame (`crate::movable`): the arrange mode and the reset of the dialog on top.
        C::Safety(SafetyCmd::ArrangeDialog) => ActivityOp::ArrangeDialog,
        C::Safety(SafetyCmd::ResetDialog) => ActivityOp::ResetDialog,
        C::Safety(cmd) => ActivityOp::SafetyCmd(cmd),
        C::OpenActivityLog => ActivityOp::OpenLog { global: false },
        C::OpenGlobalLog => ActivityOp::OpenLog { global: true },
        C::ActivityLevel(cmd) => ActivityOp::Level(cmd),
        C::CopyLastError => ActivityOp::CopyLastError,
        C::OpenLastError => ActivityOp::OpenLastError,
        C::CopyDiagnostics => ActivityOp::CopyDiagnostics,
        C::RunLastErrorRemedy => ActivityOp::RunLastErrorRemedy,
        C::Jobs(JobsCmd::Show) => ActivityOp::ShowJobs,
        C::Jobs(JobsCmd::Cancel(id)) => ActivityOp::CancelJob(id),
        C::Jobs(JobsCmd::CancelAll) => ActivityOp::CancelAllJobs,
        C::ShowGroupedPush => ActivityOp::ShowGroupedPush,
        _ => return None,
    })
}

/// The panel action a `Safety: ...` row stands for.
fn act_of(cmd: SafetyCmd) -> Option<Act> {
    Some(match cmd {
        SafetyCmd::UndoTo => Act::UndoTo,
        SafetyCmd::RedoTo => Act::RedoTo,
        SafetyCmd::UndoSequence => Act::UndoSequence,
        SafetyCmd::RestoreOnly => Act::RestoreOnly,
        SafetyCmd::Offer => Act::Offer,
        SafetyCmd::ReflogShow => Act::ShowInLog,
        SafetyCmd::ReflogBranch | SafetyCmd::LostBranch => Act::CreateBranch,
        SafetyCmd::ReflogTag | SafetyCmd::LostTag => Act::CreateTag,
        SafetyCmd::ReflogApply | SafetyCmd::LostApply => Act::ApplyToWorktree,
        SafetyCmd::ReflogStash | SafetyCmd::LostStash => Act::SaveAsStash,
        SafetyCmd::ReflogRestore => Act::RestoreRef,
        SafetyCmd::ReflogMore => Act::LoadMore,
        SafetyCmd::LostPick => Act::CherryPick,
        _ => return None,
    })
}

/// Runs `op`.
pub fn run(op: ActivityOp, window: &mut Window, cx: &mut App) {
    use msg::dialog_frame as frame;
    match op {
        ActivityOp::ArrangeDialog => {
            let said = if crate::movable::arrange_top(window, cx) {
                frame::ARRANGING.get()
            } else {
                frame::WHY_NO_DIALOG.get()
            };
            return status::set(cx, said);
        }
        ActivityOp::ResetDialog => {
            let said = if crate::movable::reset_top(window, cx) {
                frame::RESET_DONE.get()
            } else {
                frame::WHY_NO_DIALOG.get()
            };
            return status::set(cx, said);
        }
        // The Activity Log opens from any page, a repository in front or not (Home, Radar, Workspaces).
        ActivityOp::OpenLog { global } => {
            let scope = if global { Scope::All } else { Scope::ThisRepo };
            activity::open_activity(LogTab::Git, scope, window, cx);
            return;
        }
        _ => {}
    }
    let Some(ws) = workspace_of(cx) else {
        return;
    };
    let backend = ws.read(cx).backend().clone();
    match op {
        ActivityOp::Safety(tab) => {
            let name = (tab == Tab::Reflog).then(|| "HEAD".to_string());
            activity::open_safety(tab, name, window, cx);
        }
        ActivityOp::ReflogSelected => match ws.read(cx).refs.read(cx).selected_target() {
            Some(crate::ref_target::RefTarget::Local(name)) => {
                activity::open_safety(Tab::Reflog, Some(name), window, cx);
            }
            _ => status::set(cx, msg::input::SELECT_BRANCH_REFS.get()),
        },
        ActivityOp::SafetyCmd(SafetyCmd::Close) => {
            use gpui_kit::component::WindowExt as _;
            if safety::current(cx).is_some() {
                window.close_dialog(cx);
            }
        }
        ActivityOp::SafetyCmd(cmd) => {
            let Some(view) = safety::current(cx) else {
                return status::set(cx, msg::undo_safety::WHY_OPEN_HISTORY.get());
            };
            // The rows that need the panes of the Reflog and Lost work views say why they cannot run
            // (the terminal's `run_command`).
            if let Some(why) = cmd.unavailable(Some(view.read(cx).tab)) {
                return status::set(cx, why);
            }
            view.update(cx, |v, cx| match (cmd, act_of(cmd)) {
                (SafetyCmd::NextPane, _) => v.cycle_focus(true, cx),
                (SafetyCmd::PathTree, _) => v.toggle_mode(cx),
                (SafetyCmd::ResetPanes, _) => v.reset_dividers(cx),
                (_, Some(act)) => v.run(act, cx),
                (SafetyCmd::HistoryRefresh, _) => reload(v, Tab::History, cx),
                (SafetyCmd::ReflogRefresh, _) => reload(v, Tab::Reflog, cx),
                (SafetyCmd::LostRefresh, _) => reload(v, Tab::Lost, cx),
                _ => {}
            });
        }
        ActivityOp::UndoOffer => {
            let state = backend.with_link(|l| l.journal_state());
            match offer_of(&state) {
                Some((name, oid, _)) => confirm_restore(name, oid, backend, window, cx),
                None => status::set(cx, msg::undo_safety::WHY_NO_OFFER.get()),
            }
        }
        ActivityOp::UndoForget => {
            if let Err(why) = resolve::ask_forget(backend, window, cx) {
                status::set(cx, why);
            }
        }
        ActivityOp::UndoSequence => {
            let said = backend.with_link(|l| l.start_undo_sequence());
            status::set(cx, said);
        }
        ActivityOp::OpenLog { .. } => {}
        ActivityOp::Level(cmd) => run_level(cmd, window, cx),
        ActivityOp::CopyLastError => match backend.host().last_error() {
            Some(entry) => {
                let text = entry.to_text();
                let preview: String = text.chars().filter(|c| !c.is_control()).take(40).collect();
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                status::set(
                    cx,
                    msg::input::copied(msg::activity_log::WHAT_ERROR.get(), preview),
                );
            }
            None => status::set(cx, msg::activity_log::WHY_NO_LAST_ERROR.get()),
        },
        ActivityOp::OpenLastError => {
            if backend.host().last_error().is_none() {
                return status::set(cx, msg::activity_log::WHY_NO_LAST_ERROR.get());
            }
            if let Some(view) = activity::open_activity(LogTab::Git, Scope::ThisRepo, window, cx) {
                view.update(cx, |v, cx| {
                    v.set_levels(Levels::default(), cx);
                    v.set_tab(LogTab::Git, cx);
                    if let Some(i) = (0..v.len()).find(|&i| v.level_of(i) == Level::Error) {
                        v.select(i, cx);
                    }
                });
            }
        }
        ActivityOp::CopyDiagnostics => copy_diagnostics(&backend, window, cx),
        ActivityOp::RunLastErrorRemedy => run_last_error_remedy(&backend, window, cx),
        ActivityOp::ShowJobs => {
            jobs::open(window, cx);
        }
        ActivityOp::CancelJob(id) => jobs::cancel(&backend, id, cx),
        ActivityOp::CancelAllJobs => {
            if jobs::cancel_all(&backend, cx) == 0 {
                status::set(cx, msg::jobs::PALETTE_NONE.get());
            }
        }
        ActivityOp::ArrangeDialog | ActivityOp::ResetDialog => {}
        ActivityOp::ShowGroupedPush => {
            if group::open(window, cx).is_none() {
                status::set(cx, msg::palette::WHY_NO_GROUPED_PUSH.get());
            }
        }
    }
}

/// Copies the diagnostics block. Reading the log files and asking git for its version wait on I/O, so the
/// text is made on the background executor and the clipboard is written when it is ready.
pub(crate) fn copy_diagnostics(backend: &crate::daemon::Shared, window: &mut Window, cx: &mut App) {
    let size = window.viewport_size();
    let facts = Some((
        size.width.as_f32(),
        size.height.as_f32(),
        window.scale_factor(),
    ));
    let latest = backend.host().last_error();
    // The level the open log is set to (the Level box); Info when it is closed.
    let level = activity_log::current(cx).map_or(Level::Info, |v| v.read(cx).view_level);
    window
        .spawn(cx, async move |cx| {
            let text = cx
                .background_spawn(async move {
                    let (records, _) =
                        crate::daemon::activity::app_records(crate::daemon::activity::APP_RECORDS);
                    activity::diagnostics::text(facts, latest.as_ref(), records, level)
                })
                .await;
            let _ = cx.update(|_, cx| {
                let first = text.lines().next().unwrap_or_default().to_string();
                cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(text));
                status::set(
                    cx,
                    msg::input::copied(msg::activity_log::WHAT_DIAGNOSTICS.get(), first),
                );
            });
        })
        .detach();
}

/// Carries out the first remedy of the newest error: a retry runs on the link in front, the Settings
/// pages open.
fn run_last_error_remedy(backend: &crate::daemon::Shared, window: &mut Window, cx: &mut App) {
    use gitpoulpi_link::friendly::RemedyStep;
    let remedy = backend
        .host()
        .last_error()
        .and_then(|e| e.remedies().into_iter().next());
    let Some(remedy) = remedy else {
        return status::set(cx, msg::activity_log::WHY_NO_REMEDY.get());
    };
    match remedy.step() {
        RemedyStep::Submit(action) => {
            backend.submit(action);
        }
        RemedyStep::OpenIntegrations => {
            crate::settings::open_integrations(None, false, window, cx);
        }
        RemedyStep::OpenRepoAuth => {
            crate::settings::open(Some(gitpoulpi_app::settings::Page::RepoAuth), window, cx);
        }
    }
}

fn reload(v: &mut safety::SafetyView, tab: Tab, cx: &mut gpui_kit::Context<safety::SafetyView>) {
    v.set_tab(tab, cx);
    v.reload_current(cx);
}

/// "Restore `name` to where the blocked action left it?", then the reflog restore (one undo entry).
fn confirm_restore(
    name: String,
    oid: gitpoulpi_core::domain::Oid,
    backend: crate::daemon::Shared,
    window: &mut Window,
    cx: &mut App,
) {
    use crate::dialogs::{self, Choice, Spec};
    let spec = Spec {
        title: msg::undo_safety::restore_confirm_ref(&name),
        lines: Vec::new(),
        choices: vec![
            Choice::new(msg::undo_safety::MENU_OFFER.get()),
            Choice::new(msg::dialog::CANCEL.get()),
        ],
        hint: String::new(),
        highlight_first: true,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        move |ix, cx| {
            if ix == 0 {
                backend.submit(gitpoulpi_link::Action::ReflogRestore {
                    refname: name.clone(),
                    oid,
                });
                status::set(cx, msg::undo_safety::restored_ref(&name, undo_key()));
            }
        },
        || {},
    );
}

fn undo_key() -> String {
    let key = gitpoulpi_app::keymap::current().shown(Action::GlobalUndo);
    if key.is_empty() {
        "Ctrl+Z".to_string()
    } else {
        key
    }
}

fn run_level(cmd: LevelCmd, window: &mut Window, cx: &mut App) {
    // The terminal UI's `level_cmd_open`: the Git operations tab for the Scope box, the tab switch and the
    // sideways scroll, the Application tab for everything else.
    let on_git = matches!(
        cmd,
        LevelCmd::Scope | LevelCmd::GitTab | LevelCmd::ScrollLeft | LevelCmd::ScrollRight
    );
    let keeps = matches!(
        cmd,
        LevelCmd::ScrollLeft
            | LevelCmd::ScrollRight
            | LevelCmd::ShowOperation
            | LevelCmd::NextProblem
            | LevelCmd::PrevProblem
    );
    let was_open = activity_log::current(cx).is_some();
    let tab = if on_git { LogTab::Git } else { LogTab::App };
    let Some(view) = activity_log::current(cx)
        .or_else(|| activity::open_activity(tab, Scope::ThisRepo, window, cx))
    else {
        return;
    };
    if !on_git && !(keeps && was_open) {
        view.update(cx, |v, cx| v.set_tab(LogTab::App, cx));
    }
    view.update(cx, |v, cx| match cmd {
        LevelCmd::Toggle(level) => v.toggle_level(level, cx),
        LevelCmd::All => v.set_levels(Levels::all(), cx),
        LevelCmd::Clear => v.set_levels(Levels::none(), cx),
        LevelCmd::ClearLog => {
            v.set_tab(LogTab::App, cx);
            v.ask_clear(cx);
        }
        LevelCmd::ShowOperation => v.show_operation(cx),
        LevelCmd::NextProblem => v.step_problem(true, cx),
        LevelCmd::PrevProblem => v.step_problem(false, cx),
        LevelCmd::Scope => v.open_scope_list(cx),
        LevelCmd::GitTab => v.set_tab(LogTab::Git, cx),
        LevelCmd::AppTab => v.set_tab(LogTab::App, cx),
        LevelCmd::ScrollLeft => v.scroll_by(-64.0, cx),
        LevelCmd::ScrollRight => v.scroll_by(64.0, cx),
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_known_ids_map_to_ops() {
        assert_eq!(
            for_action(Action::GlobalUndoHistory),
            Some(ActivityOp::Safety(Tab::History))
        );
        assert_eq!(
            for_palette(PaletteCommand::Jobs(JobsCmd::Cancel(7))),
            Some(ActivityOp::CancelJob(7))
        );
        assert_eq!(for_palette(PaletteCommand::Refresh), None);
    }

    #[test]
    fn the_dialog_frame_rows_have_an_op_like_the_panes_ones() {
        assert_eq!(
            for_palette(PaletteCommand::Safety(SafetyCmd::ArrangeDialog)),
            Some(ActivityOp::ArrangeDialog)
        );
        assert_eq!(
            for_palette(PaletteCommand::Safety(SafetyCmd::ResetDialog)),
            Some(ActivityOp::ResetDialog)
        );
        assert!(for_palette(PaletteCommand::Safety(SafetyCmd::NextPane)).is_some());
        assert!(for_palette(PaletteCommand::Safety(SafetyCmd::PathTree)).is_some());
        assert!(for_palette(PaletteCommand::Safety(SafetyCmd::ResetPanes)).is_some());
        assert!(for_palette(PaletteCommand::Safety(SafetyCmd::UndoTo)).is_some());
    }
}
