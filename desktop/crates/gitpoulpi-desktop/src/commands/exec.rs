//! Runs commands. Every command goes through [`run`]: the ones the desktop implements run as their
//! [`Op`]; the others (terminal-only commands, features a build leaves out) answer why in the status
//! line (never a silent no-op).

use gitpoulpi_app::palette::vocab::diff_view::DiffViewMode;
use gitpoulpi_app::palette::vocab::radar::RadarCommand;
use gitpoulpi_app::palette::vocab::tree_fold::TreeFold;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Focusable as _, Window};

use super::catalog::{command_for_id, Command};
use super::keys;
use super::ops::{op_for, Op, StatusOp};
use super::staging;
use super::{palette, status};
use crate::app::{workspace_of, Workspace};
use crate::strings;

/// What running a command did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The command ran.
    Done,
    /// The command has no desktop form (a terminal-only command, or a feature this build leaves out);
    /// the status line says which.
    Declined,
}

/// The label of a command in the UI language, for messages.
pub fn label_of(command: Command) -> String {
    use gitpoulpi_app::keymap::STATIC_ACTIONS;
    match command {
        Command::Action(a) => STATIC_ACTIONS
            .iter()
            .find(|d| d.action == a)
            .map(|d| d.display_label().into_owned())
            .or_else(|| {
                gitpoulpi_app::palette::palette_entry(a).map(|e| e.display_label().into_owned())
            })
            .unwrap_or_default(),
        Command::Palette(c) => super::catalog::entry_of(c)
            .map(|e| e.display_label().into_owned())
            .unwrap_or_default(),
    }
}

/// Why a command with no [`Op`] has none: its feature is not in this build, else it is the terminal's.
pub fn why_no_op(command: Command) -> String {
    use gitpoulpi_app::features::offered;
    let label = label_of(command);
    let left_out = match command {
        Command::Palette(c) => super::catalog::entry_of(c).is_some_and(|e| !offered(e.requires)),
        Command::Action(_) => false,
    };
    if left_out {
        strings::not_in_build(&label)
    } else {
        strings::terminal_only(&label)
    }
}

/// Runs the command with this id (`global.quit`, `palette.refresh`, ...).
pub fn run_id(id: &str, window: &mut Window, cx: &mut App) -> Outcome {
    match command_for_id(id) {
        Some(command) => run(command, window, cx),
        None => {
            status::set(cx, strings::not_offered(id));
            Outcome::Declined
        }
    }
}

/// A recorder of the commands that reach [`run`], for the keyboard coverage tests: installed as a global,
/// it notes every command and, when `dry`, answers `Done` without running it (so a test can press every
/// default chord of the registry without opening a dialog or quitting).
#[derive(Default)]
pub struct DispatchLog {
    pub seen: std::rc::Rc<std::cell::RefCell<Vec<Command>>>,
    pub dry: bool,
}
impl gpui_kit::Global for DispatchLog {}

thread_local! {
    /// How many commands have run: a command may change what a side pane shows without notifying it,
    /// so each one draws the side panes afresh (`util::pane_cache`).
    static COMMANDS_RUN: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// How many commands have run on this thread (the UI thread).
pub fn commands_run() -> u64 {
    COMMANDS_RUN.with(std::cell::Cell::get)
}

/// Runs a command, or says why the desktop has none for it.
pub fn run(command: Command, window: &mut Window, cx: &mut App) -> Outcome {
    if let Some(log) = cx.try_global::<DispatchLog>() {
        log.seen.borrow_mut().push(command);
        if log.dry {
            return Outcome::Done;
        }
    }
    match op_for(command) {
        Some(op) => {
            execute(op, window, cx);
            COMMANDS_RUN.with(|c| c.set(c.get() + 1));
            Outcome::Done
        }
        None => {
            status::set(cx, why_no_op(command));
            Outcome::Declined
        }
    }
}

/// [`run`] once the event being handled is over. A click handler made with `cx.listener` runs inside its
/// entity's update, and most commands read the window state (every pane, the right column included), so
/// running one there panics on a double lease: such a handler calls this instead.
pub fn run_later(command: Command, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        run(command, window, cx);
    });
}

/// [`run_id`] once the event being handled is over (see [`run_later`]).
pub fn run_id_later(id: &'static str, window: &mut Window, cx: &mut App) {
    window.defer(cx, move |window, cx| {
        run_id(id, window, cx);
    });
}

/// Runs `f` on the main window's workspace.
pub(super) fn with_workspace(
    window: &mut Window,
    cx: &mut App,
    f: impl FnOnce(&mut Workspace, &mut Window, &mut gpui_kit::Context<Workspace>),
) {
    match workspace_of(cx) {
        Some(ws) => ws.update(cx, |ws, cx| f(ws, window, cx)),
        // The Home tab is on screen: a command of a repository has nothing to act on.
        None => status::set(cx, msg::desktop::OPEN_A_REPOSITORY_FIRST.get()),
    }
}

/// Does what `op` says. Whatever the status line showed before is no longer true afterwards.
pub fn execute(op: Op, window: &mut Window, cx: &mut App) {
    if !matches!(op, Op::Prefix(_)) {
        status::clear(cx);
    }
    match op {
        Op::Quit => cx.quit(),
        Op::OpenPalette => palette::open(window, cx),
        Op::Prefix(ctx) => keys::begin_prefix(ctx, cx),
        Op::Keybindings => {
            crate::help::open(window, cx);
        }
        Op::ChangeTheme => palette::open_theme_picker(window, cx),
        Op::ChangeLanguage => palette::open_language_picker(window, cx),
        Op::ChangeGraphColors => palette::open_lane_picker(window, cx),
        Op::FindInLog => with_workspace(window, cx, |ws, window, cx| {
            ws.focus_log(window, cx);
            ws.log.update(cx, |l, cx| l.open_search(window, cx));
        }),
        Op::Refresh if super::radar_ops::radar_showing(cx) => super::radar_ops::run(
            super::radar_ops::RadarOp::Command(RadarCommand::Refresh),
            window,
            cx,
        ),
        Op::Refresh => with_workspace(window, cx, |ws, window, cx| {
            // `r` is Remove (or Refresh) on the list of a workbench analysis tab that has the keys.
            if ws.rewrite_list_key("r", window, cx) {
                return;
            }
            // Retry, while the link has stopped: a refresh would go to a link that has ended.
            if ws.reconnect_if_lost(cx) {
                return;
            }
            ws.refs.update(cx, |r, cx| r.reload(cx));
            ws.log.update(cx, |l, cx| l.reload(cx));
            ws.refresh_hosting(window, cx);
        }),
        Op::ToggleRefsPane => with_workspace(window, cx, |ws, _, cx| ws.toggle_left(cx)),
        Op::ToggleStatusPane => with_workspace(window, cx, |ws, _, cx| ws.toggle_right(cx)),
        Op::FocusRefs => with_workspace(window, cx, |ws, window, cx| {
            ws.refs.update(cx, |r, cx| r.ensure_cursor(cx));
            ws.refs.read(cx).focus_handle(cx).focus(window, cx)
        }),
        Op::FocusRefsFilter => with_workspace(window, cx, |ws, window, cx| {
            ws.focus_refs_filter(window, cx)
        }),
        Op::FocusLog => with_workspace(window, cx, |ws, window, cx| ws.focus_log(window, cx)),
        Op::FocusStatus => with_workspace(window, cx, |ws, window, cx| {
            ws.right.update(cx, |r, cx| r.focus_pane(window, cx))
        }),
        Op::FitColumns => with_workspace(window, cx, |ws, window, cx| {
            ws.log.update(cx, |l, cx| l.fit_all(window, cx));
            ws.say(gitpoulpi_i18n::msg::log_table::COLUMNS_FITTED_ALL.get(), cx);
        }),
        Op::ResetColumns => with_workspace(window, cx, |ws, _, cx| {
            ws.log.update(cx, |l, cx| l.reset_widths(cx));
            ws.say(gitpoulpi_i18n::msg::log_table::COLUMN_WIDTH_RESET.get(), cx);
        }),
        Op::Git(crate::daemon::transfer::Transfer::Push) => {
            with_workspace(window, cx, |ws, window, cx| ws.push_button(window, cx))
        }
        Op::Git(what) => with_workspace(window, cx, move |ws, _, cx| ws.transfer(what, cx)),
        Op::RefsToggleHide => with_workspace(window, cx, |ws, _, cx| {
            ws.refs.update(cx, |r, cx| r.toggle_hidden_selected(cx))
        }),
        Op::RefsToggleSolo => with_workspace(window, cx, |ws, window, cx| {
            // On a request or an issue row the Refs' solo key opens the row in the browser.
            let hosting = ws.refs.read(cx).hosting().clone();
            if hosting.read(cx).has_focus(window, cx) {
                return hosting.update(cx, |h, cx| h.open_row_in_browser(cx));
            }
            ws.refs.update(cx, |r, cx| r.toggle_solo_selected(cx))
        }),
        Op::RefsClearSolo => with_workspace(window, cx, |ws, _, cx| {
            ws.refs.update(cx, |r, cx| r.clear_solo(cx))
        }),
        Op::RefsShowAllHidden => with_workspace(window, cx, |ws, _, cx| {
            ws.refs.update(cx, |r, cx| r.show_all_hidden(cx))
        }),
        Op::RefsFold(fold) => with_workspace(window, cx, move |ws, window, cx| match fold {
            // The selection's section, as the terminal UI's active section.
            TreeFold::ExpandAll => ws.refs.update(cx, |r, cx| r.expand_all_in(None, cx)),
            TreeFold::CollapseAll => ws.refs.update(cx, |r, cx| r.collapse_all_in(None, cx)),
            TreeFold::ExpandBelow | TreeFold::CollapseBelow => ws.run_refs_pane_op(
                super::refs_pane_ops::RefsPaneOp::FoldBelow {
                    expand: fold == TreeFold::ExpandBelow,
                },
                window,
                cx,
            ),
        }),
        Op::RefsToggleSection => with_workspace(window, cx, |ws, _, cx| {
            ws.refs.update(cx, |r, cx| r.toggle_selected_section(cx))
        }),
        Op::RefsScroll { right } => with_workspace(window, cx, move |ws, _, cx| {
            ws.refs.update(cx, |r, cx| r.scroll_sideways(right, cx))
        }),
        Op::DiffClose => with_workspace(window, cx, |ws, window, cx| ws.close_diff(window, cx)),
        Op::DiffCloseKey => with_workspace(window, cx, |ws, window, cx| {
            if ws.diff_is_open() {
                ws.diff.update(cx, |d, cx| d.leave(false, cx));
            } else {
                ws.close_diff(window, cx);
            }
        }),
        Op::DiffLayout(mode) => with_workspace(window, cx, move |ws, _, cx| {
            // An open image diff takes the layout itself.
            if ws.set_image_layout(mode.map(|m| m == DiffViewMode::Split), cx) {
                return;
            }
            let split = ws.diff.update(cx, |d, cx| {
                if mode.is_none_or(|m| d.is_split() != (m == DiffViewMode::Split)) {
                    d.toggle_layout(cx)
                }
                d.is_split()
            });
            // The status line says what the toggle did, in the terminal UI's words.
            if ws.diff_is_open() {
                let said = if split {
                    gitpoulpi_i18n::msg::input::DIFF_LAYOUT_SPLIT
                } else {
                    gitpoulpi_i18n::msg::input::DIFF_LAYOUT_INLINE
                };
                ws.say(said.get(), cx);
            }
        }),
        Op::DiffToggleWrap => with_workspace(window, cx, |ws, _, cx| {
            let on = ws.diff.update(cx, |d, cx| {
                d.toggle_wrap(cx);
                d.wraps()
            });
            if ws.diff_is_open() {
                let said = if on {
                    gitpoulpi_i18n::msg::input::WORD_WRAP_ON
                } else {
                    gitpoulpi_i18n::msg::input::WORD_WRAP_OFF
                };
                ws.say(said.get(), cx);
            }
        }),
        Op::DiffToggleWhitespace => with_workspace(window, cx, |ws, _, cx| {
            let shown = ws.diff.update(cx, |d, cx| {
                d.toggle_whitespace(cx);
                d.shows_whitespace()
            });
            if ws.diff_is_open() {
                let said = if shown {
                    gitpoulpi_i18n::msg::input::WHITESPACE_SHOWN
                } else {
                    gitpoulpi_i18n::msg::input::WHITESPACE_HIDDEN
                };
                ws.say(said.get(), cx);
            }
        }),
        Op::DiffToggleIgnoreWhitespace => with_workspace(window, cx, |ws, _, cx| {
            let ignored = ws.diff.update(cx, |d, cx| {
                d.toggle_ignore_whitespace(cx);
                d.ignores_whitespace()
            });
            if ws.diff_is_open() {
                let said = if ignored {
                    gitpoulpi_i18n::msg::input::IGNORE_WHITESPACE_ON
                } else {
                    gitpoulpi_i18n::msg::input::IGNORE_WHITESPACE_OFF
                };
                ws.say(said.get(), cx);
            }
        }),
        Op::DiffStepHunk { forward } => with_workspace(window, cx, move |ws, _, cx| {
            ws.diff.update(cx, |d, cx| d.step_hunk(forward, cx))
        }),
        Op::Status(op) => with_workspace(window, cx, move |ws, window, cx| {
            // The commit form is the working changes' (the terminal UI's is always there): `Ctrl+G c` and
            // `Ctrl+G Enter` with a commit selected show the working changes first.
            if matches!(op, StatusOp::CommitNow) {
                ws.show_working_changes(cx);
            }
            ws.right
                .update(cx, |r, cx| staging::run_status(r, op, window, cx))
        }),
        Op::Commit(op) => super::commit_ops::run(op, window, cx),
        Op::Refs(op) => super::refs_ops::run(op, window, cx),
        Op::Activity(op) => super::activity_ops::run(op, window, cx),
        Op::Sync(op) => super::git_ops::run(op, window, cx),
        Op::RefsPane(op) => super::refs_pane_ops::run(op, window, cx),
        Op::Repo(op) => super::repo_ops::run(op, window, cx),
        Op::Tab(op) => super::tab_ops::run(op, window, cx),
        Op::Hosting(op) => super::hosting_ops::run(op, window, cx),
        Op::Radar(op) => super::radar_ops::run(op, window, cx),
        Op::Workspaces(op) => super::workspace_ops::run(op, window, cx),
        Op::Merge(op) => super::merge_ops::run(op, window, cx),
        Op::Editor(op) => super::editor_ops::run(op, window, cx),
        Op::Settings(op) => super::settings_ops::run(op, window, cx),
        Op::Review(op) => super::review_ops::run(op, window, cx),
        Op::History(op) => super::history_ops::run(op, window, cx),
        Op::Views(op) => super::view_ops::run(op, window, cx),
        Op::Nav(op) => super::nav_ops::run(op, window, cx),
        Op::DiffToggle(op) => super::diff_ops::run(op, window, cx),
        Op::LogView(op) => super::log_ops::run(op, window, cx),
        Op::Ai(op) => super::ai_ops::run(op, window, cx),
        Op::Sequence(op) => super::sequence_ops::run(op, window, cx),
        Op::Launch(op) => super::launch_ops::run(op, window, cx),
        Op::Host(op) => super::host_ops::run(op, window, cx),
        Op::Small(op) => super::small_ops::run(op, window, cx),
        Op::Extra(op) => super::extra_ops::run(op, window, cx),
        Op::CommitColumn(cmd) => super::commit_column_ops::run(cmd, window, cx),
        Op::Flow(op) => super::flow_ops::run(op, window, cx),
        Op::Agent(op) => super::agent_ops::run(op, window, cx),
        Op::FolderPicker(key) => crate::folder_picker::run_key(key, window, cx),
        Op::DiffPart(op) => with_workspace(window, cx, move |ws, _, cx| {
            if !ws.diff_is_open() {
                let why = gitpoulpi_i18n::msg::palette::WHY_THE_DIFF_VIEW_ISN_T_OPEN.get();
                return ws.say(why, cx);
            }
            ws.diff.update(cx, |d, cx| staging::run_part(d, op, cx))
        }),
    }
}
