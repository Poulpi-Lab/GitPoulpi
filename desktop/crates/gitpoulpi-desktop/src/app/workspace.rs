//! The main window's content: title bar, tab row, three panes (Refs sidebar | Log or file diff | right
//! pane), the toolbar row and the status line. Chrome lives in `chrome.rs`, the palette in `palette.rs`.

use crate::zoom::zpx;
use gpui_kit::prelude::FluentBuilder as _;
use std::time::Duration;

use gitpoulpi_app::keymap::Ctx;
use gitpoulpi_app::palette::vocab::commit_column::ColumnState;
use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gpui_kit::component::{
    resizable::{h_resizable, resizable_panel, ResizablePanelEvent, ResizableState},
    v_flex,
};
use gpui_kit::{
    div, px, AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Task, Window, WindowBounds,
};

/// Dragging a divider past this percentage of the width, from its own edge, collapses the pane (the
/// terminal UI's `DRAG_COLLAPSE_PERCENT`).
const DRAG_COLLAPSE_PERCENT: f32 = 4.0;

pub mod agent;
pub mod agent_propose;
#[cfg(feature = "ai")]
mod ai;
mod autostash;
mod banner_strips;
mod board;
mod branch_remotes;
mod commit;
mod commit_column;
#[cfg(feature = "ai")]
mod compose;
mod cool;
mod diff_menu;
pub mod encoding_menu;
mod guided;
mod narrow;
mod strips;
pub(in crate::app) mod transfer_menu;
mod view_bar;
pub use agent::CommitStep;
pub use banner_strips::badge_text;
pub use commit::{banner_text, banner_texts, BannerButton};
pub use file_views::FileTarget;
pub use nav::{SidePane, PANE_STEP};
pub(in crate::app) use view_bar::{fit_bar, Fit};
mod conflicts;
mod file_menu;
mod file_views;
mod flow;
mod folder_menu;
mod git_patch;
mod git_sync;
mod gone_tags;
pub mod group_strip;
mod stuck;
pub(in crate::app) use stuck::load_pending as load_pending_stash;
mod branch_sync;
mod history;
mod hosting;
mod issue_refs;
mod issue_watch;
mod nav;
mod nav_badges;
mod pane_menu;
mod profile_field;
mod ref_forms;
mod ref_menu_host;
mod refs;
mod refs_pane;
mod repo;
mod repo_lfs;
mod review;
mod rule_picker;
mod sequence_strip;
mod stage;
pub mod views;
mod worktree_form;
mod worktree_remove;

use super::live::LiveState;
use crate::commands::context::WindowState;
use crate::commands::nav_badges::NavTarget;
use crate::commands::status;
use crate::daemon::Shared;
use crate::menu::MenuBar;
use crate::panels::diff::{DiffPane, DiffPaneEvent, DiffSource};
use crate::panels::log::{LogEvent, LogPanel, Selection, Summary};
use crate::panels::refs::{RefsEvent, RefsPanel};
use crate::panels::right::{RightEvent, RightPanel};
use crate::prefs::{LayoutPrefs, PrefsStore, WindowPrefs};
use crate::theme::Skin;
use gitpoulpi_app::palette::vocab::undo::Avail;
use gitpoulpi_core::domain::Direction;

/// How long the window size must stay unchanged before it is written to the preferences.
const SAVE_WINDOW_AFTER: Duration = Duration::from_millis(600);
/// How many frames `Workspace::take_drawn_views` remembers.
const DRAWN_VIEWS_KEPT: usize = 64;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Center {
    Log,
    Diff,
    /// The conversation of an issue or a request.
    Item,
    /// The in-app review of a request (`workspace/review.rs`).
    Review,
    /// The Kanban board of the issue source (`workspace/board.rs`).
    Board,
    /// The merge conflict view (`views.rs`).
    Merge,
    /// The built-in text editor (`views.rs`).
    Editor,
    /// The split editor or the history-rewrite workbench (`history.rs`).
    Rewrite,
    /// The File History (`file_views.rs`).
    FileHistory,
    Insight,
    Image,
    /// The commit composer's review (`workspace/compose.rs`).
    #[cfg_attr(not(feature = "ai"), allow(dead_code))]
    Compose,
}

pub struct Workspace {
    pub(super) backend: Shared,
    pub refs: Entity<RefsPanel>,
    pub log: Entity<LogPanel>,
    pub right: Entity<RightPanel>,
    pub diff: Entity<DiffPane>,
    /// The commit column beside a commit's file view (`commit_column.rs`).
    pub column: Entity<crate::panels::commit_column::CommitColumn>,
    center: Center,
    /// The file and commit the remembered `File` list was last applied to (`commit_column.rs`).
    list_applied_to: Option<(std::path::PathBuf, gitpoulpi_core::domain::Oid)>,
    show_left: bool,
    /// While a sub-mode (diff, merge, file view, ...) holds the centre, the Refs pane is collapsed for
    /// room: the Log's own state, which comes back (and is what is saved) when the Log returns.
    left_in_log: Option<bool>,
    /// The right pane's state before the merge editor opened, while the editor holds it collapsed.
    right_before_merge: Option<bool>,
    /// The side pane whose divider the last press was nearest to (the drag that may collapse it).
    pressed_divider: Option<SidePane>,
    show_right: bool,
    panes: Entity<ResizableState>,
    menu_bar: Entity<MenuBar>,
    selected_commit: bool,
    /// The merge, cherry-pick, revert or rebase stopped in the repository (from the last refresh).
    pub(super) operation: Option<gitpoulpi_core::domain::OperationState>,
    /// The `.git/index.lock` the last refresh found (`stuck.rs`).
    pub(super) index_lock: Option<gitpoulpi_core::domain::IndexLock>,
    /// Why the daemon link stopped, while it is stopped (the terminal UI's `link_failure`): the Log says
    /// so in place of its rows, and Refresh starts a fresh link.
    pub(super) link_failure: Option<String>,
    /// The auto-stash the daemon has not put back, from the repository's state file.
    pub(super) pending_stash: Option<gitpoulpi_session::PendingAutoStash>,
    /// A grouped push or pull paused on conflicts (`group_strip.rs`).
    pub(super) group_strip: group_strip::GroupStrip,
    /// The proactive conflict badge's answer (`banner_strips.rs`).
    pub(super) badge: banner_strips::ConflictBadge,
    /// An "Open with" / "Edit image in" waiting for the bytes of a commit's version (`pane_menu.rs`).
    pub(super) pending_copy: Option<pane_menu::PendingCopy>,
    /// The conversation of an issue or a request, while one is open.
    item: Option<(Entity<crate::panels::item::ItemView>, Subscription)>,
    /// The review of a request, while one is open.
    review: Option<(Entity<crate::panels::review::ReviewView>, Subscription)>,
    /// The Kanban board, while it is open (it stays parked while one of its cards is read).
    board: Option<(Entity<crate::panels::board::BoardView>, Subscription)>,
    /// The ref menu, while one is open.
    ref_menu: Option<ref_menu_host::OpenMenu>,
    /// The width the view bar was last painted at: which buttons fit is decided from it (`view_bar.rs`).
    bar_width: std::rc::Rc<std::cell::Cell<f32>>,
    /// The encoding list open under the Diff bar's button, where that button was painted last, and when a
    /// click away last closed the list.
    encoding_menu: Option<encoding_menu::OpenEncoding>,
    encoding_anchor: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    encoding_closed_at: Option<std::time::Instant>,
    /// The room the toolbar was last painted in (its width in a row, its height in a column): which buttons
    /// fit is decided from it (`toolbar.rs`).
    pub(super) toolbar_room: std::rc::Rc<std::cell::Cell<f32>>,
    /// The width the banner strips over the Log were last painted in (`workspace/banner_strips.rs`).
    pub(super) strip_room: std::rc::Rc<std::cell::Cell<f32>>,
    /// The rows of the toolbar arrow menu the `...` menu last offered (`RefOp::TransferRow` picks one).
    pub(super) pending_transfer: Vec<transfer_menu::Act>,
    /// The ticket a question menu of the link holds (`autostash.rs`), and the refused operation its
    /// auto-stash answers send again.
    pub(super) question_ticket: Option<gitpoulpi_link::Ticket>,
    pub(super) pending_autostash: Option<gitpoulpi_link::Action>,
    /// The steps of the open guided question's rows (`guided.rs`), in row order.
    pub(super) pending_guided: Vec<gitpoulpi_link::guided::Step>,
    /// Where the toolbar's Push button was drawn: the question menus open at it.
    pub(super) push_bounds: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    /// Where the toolbar itself, its profile field and its dropdown buttons (`tb-lfs`, `tb-flow`, `tb-more`)
    /// were drawn: a list opened from the keyboard hangs from them as a click would.
    pub(super) toolbar_bounds: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    pub(super) profile_bounds: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    pub(super) bar_buttons: std::rc::Rc<
        std::cell::RefCell<
            std::collections::HashMap<&'static str, gpui_kit::Bounds<gpui_kit::Pixels>>,
        >,
    >,
    /// The profile field's open list, and the field's inputs read from disk (`profile_field.rs`).
    pub(super) profile_combo: Option<crate::combo_popup::Open<()>>,
    pub(super) profile_side: std::cell::RefCell<Option<crate::profile::RepoSide>>,
    /// A drop on a multi-ref Log row whose target is being picked (`RefOp::DropPick` picks one).
    pub(super) pending_drop_pick: Option<ref_menu_host::DropPick>,
    /// What the worktree, remote, LFS and file commands remember (`workspace/repo.rs`).
    pub(super) repo: repo::RepoState,
    pub(super) summary: Option<Summary>,
    pub(super) live: LiveState,
    /// The merge view and the editor (`views.rs`).
    pub(super) views: views::Views,
    /// The split editor and the rewrite workbench (`history.rs`).
    pub(super) hist: history::HistoryViews,
    /// The commit composer's review (`compose.rs`).
    #[cfg(feature = "ai")]
    pub(super) compose: compose::ComposeState,
    /// What the tab remembers of an agent's proposal it shows (`agent_propose.rs`).
    pub(super) agent_prop: agent_propose::State,
    /// The branching workflow's report (`flow.rs`).
    pub(super) flow: flow::FlowState,
    /// Watched issues whose branch a fetch brought (`issue_watch.rs`).
    pub(super) issue_watch: issue_watch::Watch,
    pub(super) _pump: Option<Task<()>>,
    /// Follows `redraw::poke` for the ref actions shown in advance (`live::check_pending_refs`).
    pub(super) _poke_pump: Option<Task<()>>,
    /// Ends a status message once it is old enough for the refresh that came too soon (`live.rs`).
    pub(super) _stale_message: Option<Task<()>>,
    /// The auto-fetch timer (`fetch_policy.rs`).
    pub(super) _auto_fetch: Option<Task<()>>,
    /// The window this workspace is shown in: where the link's questions (the sensitive-files one) go.
    pub(super) window: AnyWindowHandle,
    /// Watches the request list to reopen the review the tab was left on (`review.rs`).
    pub(super) _review_resume: Option<Subscription>,
    _save_window: Option<Task<()>>,
    _subs: Vec<Subscription>,
    /// The tab is the one on screen. An inactive tab keeps its state but does no work: the link's news is
    /// folded into `deferred` and applied when it comes back (`live.rs`).
    pub(super) active: bool,
    pub(super) deferred: super::live::Drained,
    /// How many times the tab was drawn (tests: an inactive tab is never drawn).
    renders: std::cell::Cell<u64>,
    /// What the last frames drew in the centre and beside it (tests: no frame of another view while a
    /// view changes).
    drawn_views: std::cell::RefCell<std::collections::VecDeque<(&'static str, ColumnState)>>,
    /// What of the window's width is not the panes (strips, a toolbar at a side), and the window's width,
    /// as last laid out: the panes' width now is the window's minus that (`narrow`).
    pane_chrome: std::cell::Cell<(f32, f32)>,
    /// The workspace's own notifies and the look globals it observes: every change made here draws the
    /// side panes afresh (`util::pane_cache`).
    changes: u64,
    /// The side panes' caches (`util::pane_cache`).
    refs_gate: crate::util::pane_cache::Gate,
    right_gate: crate::util::pane_cache::Gate,
    /// The next redraw of the jobs indicator while a job runs: its spinner turns and its time ticks
    /// (`chrome::jobs_indicator`, the terminal UI's `jobs_ui::SPIN`).
    pub(super) jobs_tick: std::cell::RefCell<Option<Task<()>>>,
    /// What the jobs indicator last drew while jobs ran, `None` when it drew none (tests).
    pub(super) jobs_drawn: std::cell::RefCell<Option<String>>,
}

/// What the tab bar marks on a repository tab.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TabMarks {
    pub dirty: bool,
    /// A merge, cherry-pick, revert or rebase is stopped in the repository.
    pub operation: bool,
    /// Background jobs of the repository's link are running.
    pub busy: bool,
    /// News arrived while the tab was not on screen.
    pub pending: bool,
}

/// What a workspace tells the tab bar.
pub enum TabNote {
    /// News arrived for the tab while it was not on screen.
    Pending,
}

impl gpui_kit::EventEmitter<TabNote> for Workspace {}

impl Workspace {
    pub fn new(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let layout = PrefsStore::get(cx).layout();
        let refs = cx.new(|cx| RefsPanel::new_awaiting_first_load(backend.clone(), window, cx));
        let log = cx.new(|cx| LogPanel::new_awaiting_first_load(backend.clone(), window, cx));
        let right = cx.new(|cx| RightPanel::new(backend.clone(), window, cx));
        right.update(cx, |r, _| r.set_log(log.clone()));
        let diff = cx.new(|cx| DiffPane::new(window, cx));
        {
            use gpui_kit::Focusable as _;
            let keys = diff.read(cx).focus_handle(cx);
            right.update(cx, |r, _| r.set_diff_focus(keys));
        }
        let column = cx.new(|cx| {
            crate::panels::commit_column::CommitColumn::new(log.clone(), backend.session(), cx)
        });
        let panes = cx.new(|_| ResizableState::default());
        let menu_bar = cx.new(MenuBar::new);
        crate::menu::register(&menu_bar, cx);
        let hosting = refs.read(cx).hosting().clone();
        {
            let log = log.downgrade();
            hosting.update(cx, |h, _| {
                h.set_subject_source(std::rc::Rc::new(move |cx| {
                    log.upgrade().and_then(|l| l.read(cx).top_subject())
                }))
            });
        }
        let ref_sections = refs.read(cx).hosting().clone();
        let subs = vec![
            // The WIP row shows the commit form's summary as it is typed (the terminal UI's WIP field is
            // the composer's summary).
            cx.observe_in(&right, window, |this, right, window, cx| {
                let summary = right.read(cx).summary_text(cx);
                this.log
                    .update(cx, |l, cx| l.set_wip_summary(summary, window, cx));
            }),
            // The linked sources decide which `#123` of a commit message is a link.
            cx.observe(&ref_sections, |this, sections, cx| {
                let ctx = sections.read(cx).ui().ref_context();
                this.right.update(cx, |r, cx| r.set_ref_context(ctx, cx));
            }),
            cx.subscribe_in(
                &hosting,
                window,
                |this, _, ev: &crate::panels::hosting::HostingEvent, window, cx| {
                    this.on_hosting_event(ev, window, cx)
                },
            ),
            cx.subscribe_in(&log, window, |this, _, ev: &LogEvent, window, cx| {
                if let LogEvent::NameRef {
                    kind,
                    at,
                    at_commit,
                    old,
                    name,
                } = ev
                {
                    let old = old.clone();
                    this.name_ref_inline(*kind, *at, *at_commit, old, name, window, cx);
                }
                // The WIP row's field is the commit form's Summary (`panels/log/wip_field.rs`).
                match ev {
                    LogEvent::WipSummaryTyped(text) => {
                        let text = text.clone();
                        this.right
                            .update(cx, |r, cx| r.set_summary_text(&text, window, cx));
                    }
                    LogEvent::WipEnter { secondary } => {
                        let secondary = *secondary;
                        this.right
                            .update(cx, |r, cx| r.summary_enter(secondary, window, cx));
                    }
                    _ => {}
                }
                this.on_log_event(ev, cx);
                if let LogEvent::Selected(Selection::Commit(node)) = ev {
                    this.follow_column(node.id, window, cx);
                }
            }),
            cx.subscribe_in(
                &column,
                window,
                |this, _, ev: &crate::panels::commit_column::ColumnEvent, window, cx| {
                    this.on_column_event(ev, window, cx)
                },
            ),
            cx.subscribe_in(
                &refs,
                window,
                |this, _, ev: &RefsEvent, window, cx| match ev {
                    // Reveal in graph, as the terminal UI's: the Log comes to the front, scrolls to the
                    // commit and flashes its row; the selection stays where it is.
                    RefsEvent::Selected(oid) => {
                        this.show_log(cx);
                        this.log.update(cx, |l, cx| l.select_oid(*oid, cx));
                    }
                    // A single click reveals only with `ui.reveal_on_ref_click`, and only over the Log (a
                    // diff or file open in the centre is left alone).
                    RefsEvent::Clicked(oid) => {
                        if PrefsStore::get(cx).ui().reveal_on_ref_click
                            && matches!(this.center, Center::Log)
                        {
                            this.log.update(cx, |l, cx| l.reveal_oid(*oid, cx));
                        }
                    }
                    RefsEvent::PaneMenu { menu, at } => {
                        this.open_pane_menu(menu.clone(), *at, window, cx)
                    }
                    RefsEvent::Menu { target, at } => {
                        this.open_ref_menu(target.clone(), *at, window, cx)
                    }
                    RefsEvent::Open(target) => this.open_ref_row(target.clone(), window, cx),
                    RefsEvent::Dropped {
                        source,
                        target,
                        combined,
                        at,
                    } => this.open_drop_menu(
                        source.clone(),
                        target.clone(),
                        *combined,
                        *at,
                        window,
                        cx,
                    ),
                    RefsEvent::Rename { old, new } => {
                        this.rename_in_refs(old.clone(), new.clone(), window, cx)
                    }
                    RefsEvent::VisibilityChanged { hidden, solo } => {
                        let (hidden, solo) = (hidden.clone(), solo.clone());
                        this.log
                            .update(cx, |l, cx| l.set_visibility(hidden, solo, cx));
                    }
                    RefsEvent::WorktreesListed(listed) => {
                        crate::app::tabs::note_worktrees(listed.clone(), cx);
                        // Sent once per landed reload: the tags a remote deleted follow the refs.
                        this.sync_gone_tags(cx);
                    }
                },
            ),
            cx.subscribe_in(
                &right,
                window,
                |this, _, ev: &RightEvent, window, cx| match ev {
                    RightEvent::Open {
                        files,
                        ix,
                        source,
                        toggle,
                    } => {
                        // A click on the file already showing goes back out to the Log.
                        if *toggle
                            && this.diff_is_open()
                            && this.diff.read(cx).source() == *source
                            && this
                                .diff
                                .read(cx)
                                .current_path()
                                .is_some_and(|p| files.get(*ix).is_some_and(|f| f.path == p))
                        {
                            return this.close_diff(window, cx);
                        }
                        // The File History's diff (the column's File list, the default) is that commit's own
                        // diff of the file: its row counts as showing, a click on it closes the view.
                        let (shown, _) = this.right.read(cx).shown_target();
                        // While its rows are still read it stands for the file and commit it was opened on, so
                        // the click closes it at once instead of waiting for the read.
                        if *toggle
                            && *source == DiffSource::Commit
                            && this.history_view().is_some_and(|h| {
                                let h = h.read(cx);
                                h.mode() == gitpoulpi_link::history_model::ViewMode::Diff
                                    && shown.is_some_and(|commit| {
                                        files
                                            .get(*ix)
                                            .is_some_and(|f| h.stands_for(commit, &f.path))
                                    })
                            })
                        {
                            // The History replaced the open diff: both go, back to the Log.
                            this.close_view(window, cx);
                            if this.diff_is_open() {
                                this.close_diff(window, cx);
                            }
                            return;
                        }
                        if !this.make_room_for_diff(window, cx) {
                            return;
                        }
                        if this.open_image_diff(files, *ix, *source, window, cx) {
                            return;
                        }
                        this.item = None;
                        this.review = None;
                        let (commit, target) = this.right.read(cx).shown_target();
                        this.diff.update(cx, |d, cx| {
                            d.show_at(files.clone(), *ix, *source, commit, target, cx)
                        });
                        this.center = Center::Diff;
                        this.diff.read(cx).focus_handle(cx).focus(window, cx);
                        cx.notify();
                    }
                    RightEvent::ViewFile { path, at } => {
                        let target = file_views::FileTarget {
                            path: path.clone(),
                            at: *at,
                            worktree: false,
                            staged: false,
                        };
                        this.open_file_view(
                            target,
                            crate::panels::file_views::insight::Mode::File,
                            window,
                            cx,
                        )
                    }
                    RightEvent::MergeFile(path) => {
                        this.open_view(views::View::Merge(Some(path.clone())), window, cx)
                    }
                    RightEvent::Say(text) => this.say(text.clone(), cx),
                    RightEvent::GoToRow(ix) => this.log.update(cx, |l, cx| l.go_to_row(*ix, cx)),
                    RightEvent::SwapCompare => this.log.update(cx, |l, cx| l.swap_compare(cx)),
                    RightEvent::SelectParent(oid) => {
                        this.reveal_parent(*oid, std::time::Instant::now(), cx)
                    }
                    RightEvent::FileMenu { path, side, at } => {
                        this.open_file_menu(path.clone(), *side, *at, window, cx)
                    }
                    RightEvent::FolderMenu { path, list, at } => {
                        this.open_folder_menu(path.clone(), *list, *at, window, cx)
                    }
                    RightEvent::AmendMenu { scope, at } => {
                        let palette = this.command_state(window, cx).palette_context();
                        this.log.update(cx, |l, cx| {
                            l.open_amend_menu(*scope, *at, palette, window, cx)
                        });
                    }
                    RightEvent::FilesEmptyMenu { at } => {
                        this.open_files_empty_menu(*at, window, cx)
                    }
                    RightEvent::SelectionMenu { list, at } => {
                        if !this.open_selection_menu(*list, *at, window, cx) {
                            // Not (any more) a multi-selection: nothing to show.
                        }
                    }
                    RightEvent::BarOverflow { rows, at } => {
                        this.open_bar_overflow(rows.clone(), *at, window, cx)
                    }
                    RightEvent::WipAllMenu {
                        kind,
                        paths,
                        folder,
                        at,
                    } => this.open_wip_all_menu(
                        *kind,
                        paths.clone(),
                        folder.clone(),
                        *at,
                        window,
                        cx,
                    ),
                    RightEvent::StatusEmptyMenu { list, at } => {
                        this.open_status_empty_menu(*list, *at, window, cx)
                    }
                    RightEvent::StatusBulkMenu { list, at } => {
                        this.open_status_bulk_menu(*list, *at, window, cx)
                    }
                    RightEvent::CreateFile { folder, name } => {
                        this.create_file_inline(folder.clone(), name.clone(), window, cx)
                    }
                },
            ),
            cx.subscribe_in(
                &diff,
                window,
                |this, _, ev: &DiffPaneEvent, window, cx| match ev {
                    DiffPaneEvent::Close => this.close_diff(window, cx),
                    DiffPaneEvent::CloseToGraph => {
                        this.close_view(window, cx);
                        this.close_diff(window, cx);
                    }
                    DiffPaneEvent::Rebuilt => {}
                    DiffPaneEvent::Part(req) => this.on_part(req.clone(), window, cx),
                    DiffPaneEvent::Say(text) => this.say(text.clone(), cx),
                    DiffPaneEvent::MergeEditor => this.open_view(
                        crate::app::View::Merge(this.diff.read(cx).current_path()),
                        window,
                        cx,
                    ),
                    DiffPaneEvent::Menu { row, at } => this.open_diff_menu(*row, *at, window, cx),
                    DiffPaneEvent::Read(request) => {
                        let request = request.clone();
                        this.backend.with_link(|l| l.request_file_insight(request));
                    }
                    // The window's own diff pane reads through the link, never through its owner.
                    DiffPaneEvent::WantWhole { .. } | DiffPaneEvent::WantRecoded { .. } => {}
                },
            ),
            cx.subscribe(&panes, |this, _, _: &ResizablePanelEvent, cx| {
                this.save_pane_sizes(cx)
            }),
            cx.observe_window_bounds(window, |this, window, cx| this.window_resized(window, cx)),
            // Every change the workspace makes, and every change of the look, draws the side panes afresh
            // (`util::pane_cache`).
            cx.observe_self(|this, _| this.changes += 1),
            cx.observe_global::<Skin>(|this, _| this.changes += 1),
            cx.observe_global::<PrefsStore>(|this, _| this.changes += 1),
            cx.observe_global::<crate::theme::CurrentTheme>(|this, _| this.changes += 1),
            cx.observe_global::<crate::theme::LaneTheme>(|this, _| this.changes += 1),
            cx.observe_global::<crate::theme::InputColor>(|this, _| this.changes += 1),
            cx.observe_global::<gpui_kit::component::Theme>(|this, _| this.changes += 1),
        ];
        cx.defer_in(window, |this, window, cx| {
            this.log.read(cx).focus_handle(cx).focus(window, cx);
            this.refresh_lfs(window, cx);
        });
        let mut this = Self {
            backend,
            refs,
            log,
            right,
            diff,
            column,
            center: Center::Log,
            list_applied_to: None,
            show_left: layout.show_left,
            left_in_log: None,
            right_before_merge: None,
            pressed_divider: None,
            show_right: layout.show_right,
            panes,
            menu_bar,
            selected_commit: false,
            operation: None,
            index_lock: None,
            link_failure: None,
            pending_stash: None,
            badge: Default::default(),
            group_strip: Default::default(),
            pending_copy: None,
            item: None,
            review: None,
            board: None,
            ref_menu: None,
            bar_width: Default::default(),
            encoding_menu: None,
            encoding_anchor: Default::default(),
            encoding_closed_at: None,
            toolbar_room: Default::default(),
            strip_room: Default::default(),
            pending_transfer: Vec::new(),
            question_ticket: None,
            pending_autostash: None,
            pending_guided: Vec::new(),
            push_bounds: Default::default(),
            toolbar_bounds: Default::default(),
            profile_bounds: Default::default(),
            bar_buttons: Default::default(),
            profile_combo: None,
            profile_side: Default::default(),
            pending_drop_pick: None,
            repo: Default::default(),
            summary: None,
            live: LiveState::default(),
            views: Default::default(),
            hist: Default::default(),
            #[cfg(feature = "ai")]
            compose: Default::default(),
            agent_prop: Default::default(),
            flow: Default::default(),
            issue_watch: Default::default(),
            _pump: None,
            _poke_pump: None,
            _stale_message: None,
            _auto_fetch: None,
            window: window.window_handle(),
            _review_resume: None,
            _save_window: None,
            _subs: subs,
            active: true,
            deferred: Default::default(),
            renders: std::cell::Cell::new(0),
            drawn_views: Default::default(),
            jobs_tick: std::cell::RefCell::new(None),
            jobs_drawn: std::cell::RefCell::new(None),
            pane_chrome: std::cell::Cell::new((0.0, 0.0)),
            changes: 0,
            refs_gate: Default::default(),
            right_gate: Default::default(),
        };
        this.start_pump(cx);
        this.ask_flow_report(cx);
        this.fetch_on_open(cx);
        this.start_auto_fetch(cx);
        this.start_review_resume(cx);
        this
    }

    /// The tab came on screen or went away. Going away only stops the work; coming back applies what the
    /// link said meanwhile, so the panels are up to date before they are drawn.
    pub fn set_active(&mut self, active: bool, cx: &mut Context<Self>) {
        if self.active == active {
            return;
        }
        self.active = active;
        if !active && self.center == Center::Diff {
            // The terminal UI's window starts over on each tab it shows, so a file diff left open is gone
            // when its tab comes back: the Log is shown.
            self.center = Center::Log;
        }
        if active {
            // A tab back from out of the warm set (`cool`): its link reads everything again.
            self.backend.wake_link();
            self.fetch_on_open(cx);
            self.show_flow_report();
            self.on_link_wake(cx);
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    /// Something arrived while the tab was not on screen and has not been applied yet.
    pub fn has_pending(&self) -> bool {
        !self.deferred.is_empty()
    }

    /// How many times the tab was drawn.
    pub fn renders(&self) -> u64 {
        self.renders.get()
    }

    /// What each of the last frames drew in the centre (`agent_central`'s names, `log` for a view that
    /// fell back to the Log) and the commit column's state beside it, oldest first, and forgets them.
    pub fn take_drawn_views(&self) -> Vec<(&'static str, ColumnState)> {
        self.drawn_views.borrow_mut().drain(..).collect()
    }

    /// What the tab bar marks on the tab: uncommitted changes, an operation stopped, jobs running.
    pub fn marks(&self) -> TabMarks {
        TabMarks {
            dirty: self.summary.as_ref().is_some_and(|s| !s.status.is_empty()),
            operation: self.operation.is_some(),
            busy: !self.backend.host().live_jobs().is_empty(),
            pending: self.has_pending(),
        }
    }

    fn on_log_event(&mut self, ev: &LogEvent, cx: &mut Context<Self>) {
        match ev {
            LogEvent::Selected(sel) => {
                self.selected_commit = matches!(sel, Selection::Commit(_));
                let status = self
                    .summary
                    .as_ref()
                    .map(|s| s.status.clone())
                    .unwrap_or_default();
                let sel = sel.clone();
                self.right.update(cx, |r, cx| r.show(sel, &status, cx));
            }
            LogEvent::Compare(spec) => {
                self.selected_commit = false;
                let spec = spec.clone();
                self.right.update(cx, |r, cx| r.show_compare(spec, cx));
            }
            LogEvent::Say(text) => self.say(text.clone(), cx),
            // Handled with the window (`name_ref_inline`, the WIP row's field).
            LogEvent::NameRef { .. } | LogEvent::WipSummaryTyped(_) | LogEvent::WipEnter { .. } => {
            }
            LogEvent::Loaded(s) => {
                let status = s.status.clone();
                let branch = s.branch.clone();
                let head = gitpoulpi_app::ref_rules::head_oid(&self.refs_snapshot(cx).refs);
                self.right.update(cx, |r, cx| {
                    r.set_branch(branch);
                    r.set_head(head, cx);
                    r.update_status(&status, cx);
                });
                self.live.refreshes += 1;
                self.on_log_loaded_for_trace(cx);
                self.summary = Some(Summary {
                    loaded: s.loaded,
                    total: s.total,
                    branch: s.branch.clone(),
                    ms: s.ms,
                    status: s.status.clone(),
                });
                cx.notify();
            }
        }
    }

    /// Closes the file diff and returns to the Log.
    pub(crate) fn close_diff(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.center == Center::FileHistory {
            // Esc in the File History's right half: a File / Blame side goes back to the diff, the diff goes
            // straight back to the graph (the terminal UI's Esc closes the diff and the History together).
            if let Some(h) = self.views.history.clone() {
                if h.update(cx, |h, cx| h.escape_from_right(cx)) {
                    return;
                }
            }
            return self.leave_to_graph(window, cx);
        }
        if self.center == Center::Diff {
            self.center = Center::Log;
            self.log.read(cx).focus_handle(cx).focus(window, cx);
            cx.notify();
        }
    }

    /// Esc out of a file's view: the view (the File History, a File View, a Blame) and the diff under it close,
    /// the Log has the keyboard.
    pub(crate) fn leave_to_graph(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close_view(window, cx);
        if self.center == Center::Diff {
            self.close_diff(window, cx);
        }
    }

    fn show_log(&mut self, cx: &mut Context<Self>) {
        if self.center != Center::Log {
            self.item = None;
            self.review = None;
            self.board = None;
            #[cfg(feature = "ai")]
            {
                self.compose.view = None;
            }
            self.center = Center::Log;
            cx.notify();
        }
    }

    /// Tab / Shift+Tab: the keyboard goes to the next (or previous) of Refs, Log and Working Changes,
    /// skipping a pane that is folded away. Without one of them focused it starts from the Log.
    pub fn cycle_focus(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        #[derive(Clone, Copy, PartialEq)]
        enum Pane {
            Refs,
            Log,
            Status,
        }
        let mut panes = Vec::new();
        if self.show_left {
            panes.push(Pane::Refs);
        }
        panes.push(Pane::Log);
        if self.show_right {
            panes.push(Pane::Status);
        }
        let on = |handle: gpui_kit::FocusHandle| handle.contains_focused(window, cx);
        let here = if on(self.refs.read(cx).focus_handle(cx)) {
            Pane::Refs
        } else if on(self.right.read(cx).focus_handle(cx)) {
            Pane::Status
        } else {
            Pane::Log
        };
        let at = panes.iter().position(|p| *p == here).unwrap_or(0);
        let n = panes.len();
        let next = panes[if back { (at + n - 1) % n } else { (at + 1) % n }];
        match next {
            Pane::Refs => {
                self.refs.update(cx, |r, cx| r.ensure_cursor(cx));
                self.refs.read(cx).focus_handle(cx).focus(window, cx)
            }
            Pane::Log => self.focus_log(window, cx),
            Pane::Status => self.right.read(cx).focus_handle(cx).focus(window, cx),
        }
    }

    /// Enter or `l` in the Log on a commit: the keyboard goes into its changed files (the terminal UI's
    /// "Enter to browse"). `false` when the commit has none (or the WIP row is selected).
    pub(crate) fn browse_commit_files(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.right.update(cx, |r, cx| r.browse_files(cx)) {
            return false;
        }
        self.right.read(cx).focus_handle(cx).focus(window, cx);
        true
    }

    pub(crate) fn focus_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.show_log(cx);
        self.log.read(cx).focus_handle(cx).focus(window, cx);
    }

    /// The Log is what the centre shows.
    pub(crate) fn log_in_centre(&self) -> bool {
        self.center == Center::Log
    }

    /// The open diff replaces the Log in the centre.
    pub fn diff_is_open(&self) -> bool {
        self.center == Center::Diff
    }

    /// Puts a line in the status line.
    pub(crate) fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        status::set(cx, text);
        cx.notify();
    }

    /// The menu bar.
    pub fn menu_bar(&self) -> &Entity<MenuBar> {
        &self.menu_bar
    }

    /// What the command layer needs to know: the pane with the keyboard and a few facts for the palette.
    pub(crate) fn command_state(&self, window: &Window, cx: &App) -> WindowState {
        let has = |handle: gpui_kit::FocusHandle| handle.contains_focused(window, cx);
        let right = self.right.read(cx);
        let merge = self
            .views
            .merge
            .as_ref()
            .filter(|_| self.center == Center::Merge)
            .map(|m| m.read(cx));
        let editor_open = self.center == Center::Editor && self.views.editor.is_some();
        let pane = if let Some(ctx) = self.file_views_pane(window, cx) {
            ctx
        } else if let Some(m) = merge.filter(|m| m.contains_focus(window, cx)) {
            m.key_ctx()
        } else if let Some(ctx) = self.history_key_context(window, cx) {
            ctx
        } else if editor_open
            && self
                .views
                .editor
                .as_ref()
                .is_some_and(|e| e.read(cx).focus_handle(cx).contains_focused(window, cx))
        {
            Ctx::Editor
        } else if self
            .item
            .as_ref()
            .is_some_and(|(v, _)| v.read(cx).composer_focused(window, cx))
            || self
                .review
                .as_ref()
                .is_some_and(|(v, _)| v.read(cx).conversation_composer_focused(window, cx))
        {
            // The conversation's comment box is the Markdown editor of the shared keymap.
            Ctx::MdEditor
        } else if right.composer_focused(window, cx)
            || self.log.read(cx).wip_field_focused(window, cx)
        {
            // The WIP row's field is the commit form's Summary: the same keys (`Ctrl+Enter` commits).
            Ctx::Composer
        } else if has(self.column.read(cx).focus_handle(cx)) {
            Ctx::CommitColumn
        } else if has(self.refs.read(cx).focus_handle(cx)) {
            Ctx::Refs
        } else if has(self.log.read(cx).focus_handle(cx)) {
            // While a column is picked its keys (Tab, `<`, `[` ...) come first, then the Log's.
            if self.log.read(cx).picked_column().is_some() {
                Ctx::LogColumns
            } else {
                Ctx::Log
            }
        } else if has(self.right.read(cx).focus_handle(cx)) {
            if self.right.read(cx).shows_commit() {
                Ctx::LogFiles
            } else {
                Ctx::Status
            }
        } else if has(self.diff.read(cx).focus_handle(cx)) {
            Ctx::Diff
        } else {
            Ctx::Global
        };
        let right = self.right.read(cx);
        let source = self.diff.read(cx).source();
        let diff_open = self.center == Center::Diff;
        let (hosting, item) = self.hosting_facts(cx);
        WindowState {
            hosting,
            item,
            composer: self
                .item
                .as_ref()
                .and_then(|(v, _)| v.read(cx).composer_avail(cx))
                .or_else(|| {
                    self.review
                        .as_ref()
                        .and_then(|(v, _)| v.read(cx).composer_avail(cx))
                }),
            review: self.review.as_ref().map(|(v, _)| v.read(cx).avail(cx)),
            pane,
            unstaged_selected: right.selected_in(StatusSection::Unstaged),
            staged_selected: right.selected_in(StatusSection::Staged),
            has_conflicts: right.conflict_count() > 0,
            conflicted_files: right.conflict_count(),
            conflicted_file_selected: right
                .current_file()
                .is_some_and(|(p, _)| right.is_conflicted(&p)),
            merge: merge.map(|m| m.palette_facts()),
            files: self.file_view_facts(cx),
            commit_file_selected: right
                .current_file()
                .is_some_and(|(_, side)| side == crate::ref_target::FileSide::Commit),
            editor_open,
            operation: self.operation.as_ref().map(|o| {
                use gitpoulpi_core::domain::OperationState as O;
                (
                    matches!(o, O::Merge { .. } | O::CherryPick { .. } | O::Revert { .. }),
                    matches!(o, O::CherryPick { .. } | O::Revert { .. }),
                    matches!(o, O::Merge { .. }),
                )
            }),
            stageable_diff: diff_open && source.is_working(),
            diff_stages: diff_open && source == DiffSource::Unstaged,
            diff_open,
            selected_commit: self.selected_commit,
            has_wip: self.summary.as_ref().is_some_and(|s| !s.status.is_empty()),
            refs: self.refs.read(cx).selection_facts(),
            undo: self.undo_avail(Direction::Undo),
            redo: self.undo_avail(Direction::Redo),
            safety_tab: crate::panels::activity::open_safety_tab(cx),
            undo_offer: self
                .backend
                .with_link(|l| gitpoulpi_link::undo_label::offer_of(&l.journal_state()).is_some()),
            undo_sequence: self
                .backend
                .with_link(|l| l.journal_state().sequence.is_some()),
            group: crate::panels::activity::group_state(&self.backend),
            board: self.board_facts(cx),
            lfs: self.lfs_facts(),
            refs_order: self.refs.read(cx).order_facts(cx),
            ref_marked: self.repo.ref_mark.is_some(),
            ref_popup_row: self.log.read(cx).popup_from_keyboard(),
            text_selection: self.has_text_selection(cx),
            auto_stash_pending: self.pending_auto_stash().is_some(),
            tags_deleted_on_remote: !crate::gone_tags::pending(&self.backend.repo_root())
                .is_empty(),
            ..WindowState::default()
        }
    }

    /// What the journal offers, for the commands' availability (toolbar, menus, palette).
    pub(crate) fn undo_avail(&self, d: Direction) -> Avail {
        let (state, busy) = self
            .backend
            .with_link(|l| (l.journal_state(), l.undo_busy()));
        gitpoulpi_link::undo_ui::avail(&state, d, busy)
    }

    /// Whether the centre shows something other than the Log (a diff, the merge editor, a file view,
    /// the blame, a file's history, a review, the rewrite workbench): the views that want the width.
    /// The issue conversation and the board keep the Refs pane, as they are lists beside the Log; so do the
    /// history views (the interactive rebase, the split editor, the rewrite workbench), which the terminal UI
    /// paints over the Log's column only.
    fn center_takes_the_width(&self) -> bool {
        !matches!(
            self.center,
            Center::Log | Center::Item | Center::Board | Center::Rewrite | Center::Compose
        )
    }

    /// The Refs pane follows the centre as the terminal UI's does: the first frame in a sub-mode
    /// records the Log's state and collapses the pane, going back to the Log puts that state back.
    /// A toggle made inside the sub-mode stands until the sub-mode is left. The collapse is never
    /// saved as the user's own choice (`left_persisted`).
    fn sync_left_auto(&mut self) {
        match (self.center_takes_the_width(), self.left_in_log) {
            (true, None) => {
                self.left_in_log = Some(self.show_left);
                self.show_left = false;
            }
            (false, Some(before)) => {
                self.show_left = before;
                self.left_in_log = None;
            }
            _ => {}
        }
    }

    /// The merge editor takes the whole width, as the terminal UI's: its first frame records the right
    /// pane's state and collapses it, closing the editor puts that state back. A toggle made inside the
    /// editor stands until it closes; the collapse is never saved as the user's own choice.
    fn sync_right_auto(&mut self) {
        match (self.center == Center::Merge, self.right_before_merge) {
            (true, None) => {
                self.right_before_merge = Some(self.show_right);
                self.show_right = false;
            }
            (false, Some(before)) => {
                self.show_right = before;
                self.right_before_merge = None;
            }
            _ => {}
        }
    }

    /// The Refs pane as the Log has it: what is saved, whatever the sub-mode did to the pane.
    fn left_persisted(&self) -> bool {
        self.left_in_log.unwrap_or(self.show_left)
    }

    /// The widths of the panes as laid out now: Refs (when shown), the centre, the right pane (when shown).
    pub fn pane_widths(&self, cx: &gpui_kit::App) -> Vec<f32> {
        self.panes
            .read(cx)
            .sizes()
            .iter()
            .map(|s| s.as_f32())
            .collect()
    }

    /// Whether a pane divider is being dragged now (tests).
    pub fn dividers_resizing(&self, cx: &gpui_kit::App) -> bool {
        self.panes.read(cx).is_resizing()
    }

    /// Whether the Refs pane is on screen now (tests, agent state).
    pub fn left_pane_shown(&self) -> bool {
        self.show_left
    }

    /// Whether the Status (details) pane is on screen now (tests, agent state).
    pub fn right_pane_shown(&self) -> bool {
        self.show_right
    }

    /// The widths the panes were last laid out with, left to right (tests, agent state).
    pub fn pane_sizes(&self, cx: &gpui_kit::App) -> Vec<f32> {
        self.panes
            .read(cx)
            .sizes()
            .iter()
            .map(|s| s.as_f32())
            .collect()
    }

    /// The keyboard in the Refs filter (the terminal UI's `InputMode::FilteringRefs`): a hidden Refs pane
    /// comes back first.
    pub(crate) fn focus_refs_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.show_left {
            self.toggle_left(cx);
        }
        self.refs.update(cx, |r, cx| r.focus_filter(window, cx));
    }

    pub fn toggle_left(&mut self, cx: &mut Context<Self>) {
        self.show_left = !self.show_left;
        self.save_panes(cx);
        cx.notify();
    }

    pub fn toggle_right(&mut self, cx: &mut Context<Self>) {
        self.show_right = !self.show_right;
        self.save_panes(cx);
        cx.notify();
    }

    /// Opens the repository enclosing `path` in its own tab (or focuses the tab it already has): a worktree,
    /// a submodule or a chosen folder never replaces this tab's repository.
    pub fn open_repo(&mut self, path: &std::path::Path, cx: &mut Context<Self>) {
        super::tabs::open_in_tab(path.to_path_buf(), cx);
    }

    /// Writes which side panes are shown and how wide they are. The panel order is Refs (if shown), the
    /// centre, the right pane (if shown); a width the panes did not report stays what was stored.
    fn save_panes(&mut self, cx: &mut Context<Self>) {
        let sizes: Vec<f32> = self
            .panes
            .read(cx)
            .sizes()
            .iter()
            .map(|s| s.as_f32())
            .collect();
        let stored = PrefsStore::get(cx).layout();
        let left = self
            .show_left
            .then(|| sizes.first().copied())
            .flatten()
            .unwrap_or(stored.left_width);
        let right = self
            .show_right
            .then(|| sizes.last().copied())
            .flatten()
            .filter(|_| sizes.len() >= 2)
            .unwrap_or(stored.right_width);
        let right_shown = self.right_before_merge.unwrap_or(self.show_right);
        PrefsStore::set_panes(cx, self.left_persisted(), right_shown, left, right);
    }

    /// The terminal UI's collapse on drag: a divider dragged to the far edge (below `DRAG_COLLAPSE_PERCENT`
    /// of the width from the left edge, above its complement from the right one) ends the drag and
    /// collapses that side pane instead of leaving it pinned at its minimum width.
    fn drag_watch(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        gpui_kit::canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                // A carried ref lights its drop targets until the button goes up; a new press starts a new
                // gesture.
                window.on_mouse_event(|_: &gpui_kit::MouseUpEvent, phase, _, _| {
                    if phase.bubble() {
                        crate::panels::refs::drop_lit::forget();
                    }
                });
                let press_me = me.clone();
                window.on_mouse_event(move |e: &gpui_kit::MouseDownEvent, phase, _, cx| {
                    if !phase.bubble() {
                        crate::panels::refs::drop_lit::forget();
                    }
                    if phase.bubble() {
                        let x = (e.position.x - bounds.left()).as_f32();
                        let width = bounds.size.width.as_f32();
                        let _ = press_me.update(cx, |this, _| this.note_press(x, width));
                    }
                });
                let me = me.clone();
                window.on_mouse_event(move |e: &gpui_kit::MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() || !cx.has_active_drag() {
                        return;
                    }
                    let width = bounds.size.width.as_f32();
                    if width <= 0.0 {
                        return;
                    }
                    let pct = (e.position.x - bounds.left()).as_f32() / width * 100.0;
                    let collapsed = me
                        .update(cx, |this, cx| this.collapse_on_drag(pct, cx))
                        .unwrap_or(false);
                    if collapsed {
                        // The divider this drag held is gone: end the drag (the group closes its
                        // resize after the frame).
                        cx.stop_active_drag(window);
                    }
                });
            },
        )
        .absolute()
        .size_full()
    }

    /// The side panes' size ranges for the window's width now: the schema's while there is room, else
    /// narrower, so the centre keeps its width first (`narrow`).
    fn side_ranges(
        &self,
        layout: &LayoutPrefs,
        window: &Window,
        cx: &App,
    ) -> ((f32, f32), (f32, f32)) {
        let viewport = window.viewport_size().width.as_f32();
        let measured = self.panes.read(cx).container_size().as_f32();
        let (_, last_viewport) = self.pane_chrome.get();
        let chrome = if measured > 0.0 && last_viewport > 0.0 {
            (last_viewport - measured).max(0.0)
        } else {
            self.pane_chrome.get().0
        };
        self.pane_chrome.set((chrome, viewport));
        let (left, right) = (LayoutPrefs::left_range(), LayoutPrefs::right_range());
        let (l, r) = narrow::side_ranges(
            viewport - chrome,
            self.show_left.then_some((layout.left_width, left)),
            self.show_right.then_some((layout.right_width, right)),
            crate::zoom::live_factor(),
        );
        (l.unwrap_or(left), r.unwrap_or(right))
    }

    /// A press at `x` in a panes area `width` wide: the divider a drag from here holds is the Refs one on
    /// the left half, the right pane's on the right half (the drag only counts while a divider is held).
    fn note_press(&mut self, x: f32, width: f32) {
        self.pressed_divider = Some(if x < width / 2.0 {
            SidePane::Refs
        } else {
            SidePane::Status
        });
    }

    /// `pct` is where the pointer is, as a percentage of the panes' width, while a divider is dragged.
    fn collapse_on_drag(&mut self, pct: f32, cx: &mut Context<Self>) -> bool {
        if !self.panes.read(cx).is_resizing() {
            return false;
        }
        let collapse = if self.pressed_divider == Some(SidePane::Refs)
            && self.show_left
            && pct < DRAG_COLLAPSE_PERCENT
        {
            self.show_left = false;
            true
        } else if self.pressed_divider == Some(SidePane::Status)
            && self.show_right
            && pct > 100.0 - DRAG_COLLAPSE_PERCENT
        {
            self.show_right = false;
            true
        } else {
            false
        };
        if collapse {
            self.save_panes(cx);
            cx.notify();
        }
        collapse
    }

    /// Writes the side panes' widths once a resize settles.
    fn save_pane_sizes(&mut self, cx: &mut Context<Self>) {
        self.save_panes(cx);
    }

    /// Remembers the window's size, position and whether it is maximized shortly after the user stops
    /// moving or resizing it.
    fn window_resized(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (bounds, maximized) = match window.window_bounds() {
            WindowBounds::Maximized(b) => (b, true),
            WindowBounds::Windowed(b) | WindowBounds::Fullscreen(b) => (b, false),
        };
        let saved = WindowPrefs {
            width: bounds.size.width.as_f32(),
            height: bounds.size.height.as_f32(),
            position: Some((bounds.origin.x.as_f32(), bounds.origin.y.as_f32())),
            maximized,
        };
        self._save_window = Some(cx.spawn(async move |_this, cx| {
            cx.background_executor().timer(SAVE_WINDOW_AFTER).await;
            cx.update(|cx| PrefsStore::set_window(cx, saved));
        }));
    }

    /// The settings files changed on disk (or were re-read): what the panels keep from them is taken again.
    /// Retry after the daemon link stopped (Refresh, `r`): a fresh link (and daemon), the panels reloaded
    /// from it. `false` while the link runs.
    pub fn reconnect_if_lost(&mut self, cx: &mut Context<Self>) -> bool {
        if self.link_failure.take().is_none() {
            return false;
        }
        self.backend.reconnect();
        crate::commands::status::set(cx, gitpoulpi_i18n::msg::window::RECONNECTING.get());
        self.refs.update(cx, |r, cx| r.reload(cx));
        self.log.update(cx, |l, cx| l.reload(cx));
        cx.notify();
        true
    }

    /// Why the daemon link stopped, while it is stopped.
    pub fn link_failure(&self) -> Option<&str> {
        self.link_failure.as_deref()
    }

    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        // A switch or the Base branches may have changed what the conflict badge predicted.
        self.badge.forget();
        self.refs.update(cx, |r, cx| r.reload(cx));
        self.log.update(cx, |l, cx| l.settings_changed(cx));
        self.column.update(cx, |c, cx| c.settings_changed(cx));
        let ui = PrefsStore::get(cx).ui().clone();
        self.diff.update(cx, |d, cx| d.apply_settings(&ui, cx));
        self.right.update(cx, |r, cx| r.settings_changed(cx));
        self.menu_bar.update(cx, |m, cx| m.refresh(cx));
        cx.notify();
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::panels::log::pictures::set_device_scale(window.scale_factor());
        // The focus light starts over (`util::focus_mark`): nothing is laid out yet this frame.
        crate::util::focus_mark::new_frame(window);
        self.renders.set(self.renders.get() + 1);
        crate::open_trace::mark(crate::open_trace::Mark::FirstFrame);
        // Git timings: a traced refresh is shown by this frame.
        self.finish_refresh_trace();
        self.sync_left_auto();
        self.sync_right_auto();
        // `ui.pr_terminology = auto`: the shown repository's linked host decides the wording, as the
        // terminal UI's tick does.
        let gitlab = self
            .refs
            .read(cx)
            .hosting()
            .read(cx)
            .ui()
            .linked_snapshot()
            .and_then(|s| s.kind)
            .is_some_and(|k| k.family() == gitpoulpi_config::ApiFamily::Gitlab);
        if crate::terminology::set_host(gitlab) {
            window.refresh();
        }
        if !self.show_left
            && self
                .refs
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx)
        {
            // The pane that had the keyboard is gone: it goes to the Log.
            let log = self.log.read(cx).focus_handle(cx);
            window.defer(cx, move |window, cx| log.focus(window, cx));
        }
        let skin = cx.global::<Skin>().clone();
        let layout = PrefsStore::get(cx).layout();
        // Opening a commit's file with `File` remembered turns it into the file's History before this frame
        // chooses what the centre draws: never one frame of the diff beside the Log's commits first.
        self.apply_remembered_list(window, cx);
        // A view that is gone falls back to the Log (recorded for `drawn_views`).
        let fell_back = std::cell::Cell::new(false);
        let log = || {
            fell_back.set(true);
            self.log.clone().into_any_element()
        };
        let center = match self.center {
            // A link that stopped before the Log's first load: what happened and how to get out of it,
            // in place of the rows (the terminal UI's `pane_notice`). Rows already loaded stay; the
            // status line says the link was lost.
            Center::Log if self.link_failure.is_some() && !self.log.read(cx).loaded() => {
                link_lost_notice(self.link_failure.as_deref().unwrap_or_default(), &skin)
            }
            Center::Log => self.log.clone().into_any_element(),
            Center::Diff => self.diff.clone().into_any_element(),
            Center::Item => match &self.item {
                Some((view, _)) => view.clone().into_any_element(),
                None => log(),
            },
            Center::Review => match &self.review {
                Some((view, _)) => view.clone().into_any_element(),
                None => log(),
            },
            Center::Board => match &self.board {
                Some((view, _)) => view.clone().into_any_element(),
                None => log(),
            },
            Center::Merge
            | Center::Editor
            | Center::FileHistory
            | Center::Insight
            | Center::Image => self.view_element().unwrap_or_else(log),
            Center::Rewrite => self.history_element().unwrap_or_else(log),
            Center::Compose => self.compose_element().unwrap_or_else(log),
        };
        let drawn = if fell_back.get() {
            "log"
        } else {
            self.agent_central()
        };
        // The Diff of a conflicted file is a card offering the merge editor: the pane is told (the status
        // changes under it).
        if self.center == Center::Diff {
            let want = self.diff_path_conflicted(cx);
            if self.diff.read(cx).conflicted() != want {
                let diff = self.diff.clone();
                cx.defer(move |cx| diff.update(cx, |d, cx| d.set_conflicted(want, cx)));
            }
        }
        // The badges a pending Ctrl+N hands the panes: the panes read theirs while they paint, so they are
        // published first.
        let nav_targets = self.nav_targets(window, cx);
        crate::commands::nav_badges::publish(&nav_targets, cx);
        let outside = crate::util::pane_cache::Outside::now(
            self.changes,
            self.log.read(cx).pictures().landed(),
            window,
            cx,
        );
        // The composer's review lists the selected proposal's files in the right pane; else the right
        // pane, from its cache when nothing it reads changed (`util::pane_cache`).
        let right_pane = self.compose_pane(cx).unwrap_or_else(|| {
            let holds = self
                .right
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx);
            self.right_gate
                .element(&self.right, holds, outside.clone(), window, cx)
        });
        let center = self.with_column(center, window, cx);
        let center = if matches!(self.center, Center::Log) {
            self.with_log_strips(center, window, cx)
        } else {
            center
        };
        let column_state = self.column_state(window, cx);
        {
            let mut seen = self.drawn_views.borrow_mut();
            if seen.len() == DRAWN_VIEWS_KEPT {
                seen.pop_front();
            }
            seen.push_back((drawn, column_state));
        }
        // Beside the commit column the view's own flag sits on the view (`with_column`).
        let log_badge = (column_state != ColumnState::Graph)
            .then(|| crate::commands::nav_badges::char_for(NavTarget::Log, cx))
            .flatten();
        // An issue or a request's conversation, and a review, take the whole window, as the terminal UI's
        // item view and review do: no side panes, no toolbar, no status line (the shell hides the tabs).
        let full_window = self.full_window();
        let (center, full_centre) = if full_window {
            let whole = div()
                .debug_selector(|| "pane-centre".into())
                .size_full()
                .p(zpx(4.0))
                .child(center)
                .into_any_element();
            (div().into_any_element(), Some(whole))
        } else {
            (center, None)
        };
        let unframed_centre = matches!(self.center, Center::Log | Center::FileHistory);
        let (left_range, right_range) = self.side_ranges(&layout, window, cx);
        let refs_pane = {
            let holds = self
                .refs
                .read(cx)
                .focus_handle(cx)
                .contains_focused(window, cx);
            self.refs_gate
                .element(&self.refs, holds, outside, window, cx)
        };
        let mut panes = h_resizable("gp-panes")
            .with_state(&self.panes)
            .with_handle_appearance(crate::util::splitter::pane_handle());
        // The side panes keep their slot when hidden (the group gives a hidden panel no room and keeps
        // its size), so the centre does not inherit a neighbour's width when one is collapsed.
        panes = panes
            .child(
                resizable_panel()
                    .visible(self.show_left)
                    .size(px(layout.left_width))
                    .fixed()
                    .size_range(px(left_range.0)..px(left_range.1))
                    .child(
                        div()
                            .debug_selector(|| "pane-refs".into())
                            .relative()
                            .size_full()
                            .child(self.refs_gate.slot_probe())
                            .child(crate::fonts::scope(
                                gitpoulpi_config::FontArea::Sidebar,
                                refs_pane,
                            ))
                            .child(self.collapse_button(false, cx)),
                    ),
            )
            .child(
                resizable_panel().child(
                    div()
                        .debug_selector(|| "pane-centre".into())
                        .relative()
                        .size_full()
                        // The Log and the file history have no frame: they take the centre whole, up to
                        // the pane dividers and the toolbar. The other views keep their margin.
                        .when(!unframed_centre, |d| d.p(zpx(4.0)))
                        .child(center)
                        .children(log_badge.map(|c| crate::commands::nav_badges::chip(c, &skin))),
                ),
            )
            .child(
                resizable_panel()
                    .visible(self.show_right)
                    .size(px(layout.right_width))
                    .fixed()
                    .size_range(px(right_range.0)..px(right_range.1))
                    .child(
                        div()
                            .debug_selector(|| "pane-right".into())
                            .relative()
                            .size_full()
                            .bg(skin.side_bg)
                            .child(self.right_gate.slot_probe())
                            .child(crate::fonts::scope(
                                gitpoulpi_config::FontArea::Sidebar,
                                right_pane,
                            ))
                            .child(self.collapse_button(true, cx)),
                    ),
            );
        let edge = self.toolbar_edge(window, cx);
        let toolbar = self.toolbar(window, cx);
        let status_top = crate::prefs::PrefsStore::get(cx).ui().statusbar_position
            == gitpoulpi_config::StatusbarPosition::Top;
        let status = self.status_line(status_top, window, cx);
        // As in the terminal UI, a top status line is the window's first row, above the tab bar: with
        // the tab bar on top the shell draws it (`Shell::render`), so it is not drawn here.
        let tabs_on_top =
            crate::app::tabs::Shell::tabs_position(cx) == gitpoulpi_config::TabsPosition::Top;
        let (status_first, status_last) = if full_window {
            (None, None)
        } else if status_top {
            ((!tabs_on_top).then_some(status), None)
        } else {
            (None, Some(status))
        };
        let body = div()
            .flex_1()
            .min_h_0()
            .relative()
            .border_b_1()
            .border_color(skin.border)
            .child(crate::util::focus_mark::border_in(
                crate::util::focus_mark::Side::Bottom,
                "chrome",
            ))
            .child({
                // The hidden side panes leave their restore strips at the window's edges.
                let (left, right) = (self.refs_strip(cx), self.status_strip(cx));
                if let Some(full) = full_centre {
                    full
                } else if left.is_none() && right.is_none() {
                    panes.into_any_element()
                } else {
                    div()
                        .flex()
                        .size_full()
                        .children(left)
                        .child(div().flex_1().min_w_0().h_full().child(panes))
                        .children(right)
                        .into_any_element()
                }
            })
            .child(self.drag_watch(cx));
        let (row_top, row_bottom, column) = match edge {
            _ if full_window => (None, None, None),
            gitpoulpi_config::ToolbarPosition::Top => (Some(toolbar), None, None),
            gitpoulpi_config::ToolbarPosition::Bottom => (None, Some(toolbar), None),
            _ => (None, None, Some(toolbar)),
        };
        let middle = match column {
            Some(column) if edge == gitpoulpi_config::ToolbarPosition::Left => div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(column)
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(body),
                )
                .into_any_element(),
            Some(column) => div()
                .flex()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .flex()
                        .flex_col()
                        .child(body),
                )
                .child(column)
                .into_any_element(),
            None => body.into_any_element(),
        };
        v_flex()
            .id("workspace")
            .size_full()
            .bg(skin.bg)
            .text_color(skin.text)
            .children(status_first)
            .children(row_top)
            .child(middle)
            .children(row_bottom)
            .children(status_last)
            // The lines of the toolbar, the status line and the panes' bottom edge, lit along the
            // sub-pane with the keyboard (`util::focus_mark`), under the overlays.
            .child(crate::util::focus_mark::painter("chrome"))
            .children(self.menu_overlay(cx))
            .children(self.profile_overlay(window, cx))
            .children(self.encoding_overlay())
    }
}

/// The Log's notice while the daemon link is stopped: that it stopped, the real reason, and the key that
/// retries, centred (`ui_kit::link_failure_lines` in the terminal UI).
fn link_lost_notice(reason: &str, skin: &Skin) -> gpui_kit::AnyElement {
    use gitpoulpi_i18n::msg::pane_notice;
    v_flex()
        .debug_selector(|| "log-link-lost".to_string())
        .size_full()
        .items_center()
        .justify_center()
        .gap_1()
        .px_4()
        .text_color(skin.danger)
        .child(pane_notice::LINK_LOST.get())
        .child(reason.to_string())
        .child(pane_notice::RETRY.get())
        .into_any_element()
}

/// Without the AI features there is no commit composer: the centre and the right pane stay the Log's.
#[cfg(not(feature = "ai"))]
impl Workspace {
    fn compose_element(&self) -> Option<gpui_kit::AnyElement> {
        None
    }

    fn compose_pane(&self, _cx: &mut Context<Self>) -> Option<gpui_kit::AnyElement> {
        None
    }
}
