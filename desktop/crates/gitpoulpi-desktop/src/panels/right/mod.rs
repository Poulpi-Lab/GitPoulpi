//! The right pane: it follows the Log's selection. A commit shows **Commit details** (hash, author,
//! parent, date, change counts, message) above the **Changed files** list with its controls; the WIP
//! row shows the working changes (Unstaged / Staged Files) over the commit form.
//!
//! | Module     | Role |
//! |------------|------|
//! | `status`   | the working-tree lists and their selection as plain data |
//! | `stage`    | stage, unstage, discard and the selection gestures (each one submitted action = one undo entry) |
//! | `wip`      | the working-changes view: the two lists with their buttons, drag and drop |
//! | `composer` | the commit form: rules, commit, amend, skip hooks, the template |
//! | `commit`   | the selected commit's details and files |

/// The pane's padding above its first title row and below its last sub-pane (the sub-panes span its width).
pub const PANE_PAD: f32 = 6.0;
/// The height of the pane's first title row (the working changes' header, the first box's title row).
pub const TITLE_ROW_H: f32 = 26.0;
/// The collapse chevron's square, the Refs pane's size.
pub const CHEVRON_SIZE: f32 = 14.0;
/// The chevron's gap to the pane's frame line on its side (the first box's left border line when the view
/// is boxed, else the divider, drawn as the pane's first column): the Refs chevron's gap to the divider at
/// its pane's edge, so the two mirror each other and the glyph is never on a line, outside it, or in the gap
/// between the panes.
pub const CHEVRON_INSET: f32 = PANE_PAD;
/// What the `›` glyph is moved by so its ink mirrors the `‹`'s: centred in their squares, the `‹` ink
/// stands 1 px further from its square's outer side than the `›` ink from its own (measured on Windows:
/// 5 px against 4).
pub const CHEVRON_GLYPH_SKEW: f32 = 1.0;
/// The divider between the centre and this pane: the pane's first column.
pub const DIVIDER_W: f32 = 1.0;
/// From the frame line to where the first title starts: the chevron and the 2 px the Refs pane leaves
/// between its title row and its chevron (the terminal UI's `>` before the pane's title).
pub const CHEVRON_ROOM: f32 = CHEVRON_INSET + CHEVRON_GLYPH_SKEW + CHEVRON_SIZE + 2.0;
/// The selector of the pane's first title row, whichever view the pane shows (tests measure the chevron
/// against it).
pub const FIRST_TITLE: &str = "right-first-title";

mod cfold;
mod commit;
pub use commit::{init as init_commit_filter, message_style, split_message};
pub use files::status_glyph;
mod commit_sel;
mod compare;
mod composer;
mod file_menu;
mod file_views;
mod files;
mod folds;
mod message;
mod nav;
pub mod new_file;
mod stage;
mod status;
mod view_all;
mod widgets;
mod wip;
mod wip_all;

use crate::zoom::zpx;
use std::collections::HashSet;
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::status_pane::StatusSection;
use gitpoulpi_core::domain::{CommitNode, FileDiff, Oid, StatusEntry, WorkingTree};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::commit_settings::CommitSettings;
use gpui_kit::component::input::{InputEvent, InputState, TextareaState};
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, Styled as _, Subscription,
    Task, UniformListScrollHandle, Window,
};

pub use composer::{counter_tone, CounterTone};
pub use stage::DraggedFiles;

use super::diff::DiffSource;
use super::log::Selection as LogSelection;
use crate::daemon::Shared;
use crate::strings;
use crate::theme::Skin;
use files::{count_lines, tree_rows, FileRow};
use status::Selection;

pub enum RightEvent {
    /// Open file `ix` of this diff set in the centre pane.
    Open {
        files: Arc<Vec<FileDiff>>,
        ix: usize,
        source: DiffSource,
        /// A click: on the file already showing it goes back out to the Log (the terminal UI's
        /// `file_row_click`), instead of opening it again.
        toggle: bool,
    },
    /// A conflicted file was opened (Enter, double click): the merge view takes it.
    MergeFile(std::path::PathBuf),
    /// A line for the status line (why a command did nothing, what it started).
    Say(String),
    /// A comparison card was clicked: the Log cursor goes to that display row.
    GoToRow(usize),
    /// The comparison's Swap button.
    SwapCompare,
    /// A parent of the shown commit was clicked: select it in the Log.
    SelectParent(Oid),
    /// A file this commit left as it was (View all files): the File View at the commit.
    ViewFile { path: std::path::PathBuf, at: Oid },
    /// A right click (or the menu key) on a file row: the window opens the file menu there.
    FileMenu {
        path: String,
        side: crate::ref_target::FileSide,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A right click (or the menu key) on a folder row of a file list (Tree mode).
    FolderMenu {
        path: String,
        list: crate::pane_menu::PaneList,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A right click on the summary, the description or the author of the commit details.
    AmendMenu {
        scope: gitpoulpi_app::palette::vocab::reword_ui::AmendScope,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A right click on the empty area of the commit's file list.
    FilesEmptyMenu {
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A right click on a row inside a multi-selection of a working-changes list.
    SelectionMenu {
        list: crate::pane_menu::PaneList,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A right click on a row (or the empty area) of the working tree's View all files list that has no
    /// working-changes menu of its own: a folder, an unchanged file, a selection, the area under the rows.
    WipAllMenu {
        kind: crate::pane_menu::PaneKind,
        paths: Vec<String>,
        folder: Option<String>,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// The `...` of the working-changes row: the controls that did not fit, as `(id, label)`.
    BarOverflow {
        rows: Vec<(&'static str, String)>,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// Enter in the new-file box: the name to check and create in `folder` (`new_file.rs`).
    CreateFile { folder: String, name: String },
    /// A right click on a working-changes box outside any row (its header included).
    StatusEmptyMenu {
        list: crate::pane_menu::PaneList,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A click on a box's `⋯`, the bulk button folded for want of room: its one-row menu.
    StatusBulkMenu {
        list: crate::pane_menu::PaneList,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
}

enum Mode {
    Empty,
    Wip,
    /// A commit, with the stash label when the selection is a stash.
    Commit(CommitNode, Option<String>),
    /// Two or more selected Log rows compared.
    Compare(crate::panels::log::compare::CompareSpec),
}

pub struct RightPanel {
    backend: Shared,
    mode: Mode,
    files: Arc<Vec<FileDiff>>,
    /// The commit's (or comparison's) diff: `None` while it is read, `Some(Err)` when it failed (the list
    /// says so instead of looking like a commit that changed nothing).
    files_loaded: Option<Result<(), String>>,
    rows: Vec<FileRow>,
    status: WorkingTree,
    /// The working tree as the daemon sent it; `status` is this minus what "LFS only" hides.
    raw_status: WorkingTree,
    /// "LFS only": the files (repository-relative, `/`) the working-changes lists keep.
    lfs_only: Option<std::collections::HashSet<String>>,
    branch: String,
    /// Path or Tree for the commit's changed files (the terminal UI's `commit_list_mode`, default Path).
    tree: bool,
    /// Path or Tree for the working-changes lists (`status_list_mode`, default Tree).
    status_tree: bool,
    sort_az: bool,
    view_all: bool,
    /// The four choices above as last saved for the repository (`file_views`): written again only on a
    /// change.
    saved_file_views: file_views::FileViews,
    /// "View all files": the whole tree of the commit on show, with the commit it was listed at.
    tree_paths: Option<(Oid, Arc<Vec<std::path::PathBuf>>)>,
    filter: Entity<InputState>,
    summary: Entity<InputState>,
    description: Entity<TextareaState>,
    summary_len: usize,
    amend: bool,
    /// A merge is stopped: its commit needs nothing staged.
    merging: bool,
    /// The operation git has stopped in (`None`: none), whose merge message fills the form.
    operation: Option<gitpoulpi_core::domain::OperationState>,
    /// The merge message offered to the form for the merge in progress, and what it filled
    /// (`gitpoulpi_link::commit_settings::merge_fill_step`).
    merge_fill: Option<gitpoulpi_link::commit_settings::MergeFill>,
    skip_hooks: bool,
    /// The repository's commit settings and the identity the commit is made as.
    settings: CommitSettings,
    author: Option<String>,
    template_applied: bool,
    /// The `SQUASH_MSG` already offered to the form, by modification time (one offer per squash merge).
    squash_seen: Option<std::time::SystemTime>,
    /// The commit that was sent and has not been answered yet.
    commit_ticket: Option<gitpoulpi_link::Ticket>,
    /// The ticket of the sequence step that asked for this commit.
    run_ticket: Option<gitpoulpi_link::Ticket>,
    /// An agent's proposal filled the form in: it hears the message the user commits (`composer.rs`).
    proposal: Option<crate::agent_view::proposal::Mark>,
    selection: Selection,
    /// The multi-selection of the commit's changed files (Ctrl or Shift click).
    commit_sel: gitpoulpi_app::file_selection::FileSelection,
    /// What `#123` / `!45` / `ABC-12` in a commit message mean for this repository (only when its issues or
    /// requests are linked): the tokens that resolve are links.
    ref_ctx: gitpoulpi_hosting::refs::RefContext,
    /// Folders folded in the working-changes lists, as `status::fold_key`s (each list folds on its own).
    collapsed: HashSet<String>,
    /// The lists folded to their title (a click on a list's title).
    collapsed_sections: HashSet<StatusSection>,
    /// `ui.tree_folders_first`: a folder is listed before its sibling files.
    folders_first: bool,
    /// The files stored with Git LFS, and who holds the lock on a locked one (`LfsUi::is_lfs` / `lock_on`).
    lfs_files: HashSet<String>,
    lfs_locks: Vec<(String, String)>,
    /// "LFS only" is offered: the repository has LFS files.
    lfs_has_files: bool,
    /// The `LFS only` box is in its short form (`[ ] LFS`): the filter row is too narrow for the full label
    /// (decided while painting, `commit.rs`).
    lfs_short: std::rc::Rc<std::cell::Cell<bool>>,
    /// "Git LFS is not installed" for a repository that uses it (the terminal UI's banner strip).
    lfs_banner: Option<String>,
    /// The commit the working tree is on, and the tree of it (the WIP "View all files" list).
    head: Option<Oid>,
    head_tree: Option<(Oid, Vec<std::path::PathBuf>)>,
    /// The cursor of the WIP "View all files" list and its scroll.
    all_cursor: Option<usize>,
    /// The width the working-changes row was last painted in, for what fits on it.
    wip_room: std::rc::Rc<std::cell::Cell<f32>>,
    /// The height the Unstaged / Staged band was last painted in, for its halves (`wip.rs`).
    wip_band: std::rc::Rc<std::cell::Cell<f32>>,
    /// Whether each box's bulk button (Unstaged, Staged) is folded into its `⋯`: its label did not fit
    /// beside the box's title when the band was last painted (the terminal UI's `status_bulk_button_layout`).
    bulk_more: std::rc::Rc<std::cell::Cell<[bool; 2]>>,
    /// The multi-selection of the working tree's View all files list (Ctrl or Shift click).
    all_sel: gitpoulpi_app::file_selection::FileSelection,
    scroll_all: UniformListScrollHandle,
    /// Folders folded in the commit's changed files (`cfold.rs`).
    commit_collapsed: HashSet<String>,
    /// The commit message block's own height in rows, `0` for automatic (`message.rs`).
    message_rows: u16,
    /// The scroll of the message block (`message.rs`).
    message_scroll: gpui_kit::ScrollHandle,
    /// Where the message block was drawn last (`message.rs`: the drag of its bottom border measures from it).
    message_bounds: std::rc::Rc<std::cell::Cell<Option<gpui_kit::Bounds<gpui_kit::Pixels>>>>,
    /// The message block's bottom border is being dragged (`message.rs`).
    message_drag: bool,
    selected: Option<usize>,
    scroll: UniformListScrollHandle,
    scroll_staged: UniformListScrollHandle,
    revision: u64,
    focus: FocusHandle,
    /// The Log, whose pictures the author's avatar in the details comes from.
    log: Option<Entity<crate::panels::log::LogPanel>>,
    /// The pane has the keyboard (painted last): the changed files' title shows the longer hint.
    files_focused: bool,
    /// The summary or the description has the keyboard: the form's box takes the focused border.
    composer_has_focus: bool,
    /// The diff's keyboard (set by the workspace) and whether it has it: a row a plain click opened stays lit
    /// while its diff has the keyboard, as the terminal UI's Status cursor stays lit with the diff open.
    diff_focus: Option<gpui_kit::FocusHandle>,
    diff_has_keys: bool,
    /// A plain click on a Status file opened its diff: the Status list stays the focused pane (its title and
    /// border in the accent) while that diff has the keys, as the terminal UI keeps `Focus::Status` after the
    /// click and lets the fresh diff own the keys. Dropped once the keyboard is in neither.
    status_held: bool,
    /// The new-file name box over the Unstaged list (`new_file.rs`).
    new_file: Option<new_file::NewFile>,
    /// The generation of the last file opened from the lists: a working-tree diff read for an older click
    /// is dropped when it answers, so a late answer never replaces the file clicked after it.
    open_generation: u64,
    /// The working-tree file whose diff is being read for the last click (path, staged), until it answers.
    opening: Option<(String, bool)>,
    _task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<RightEvent> for RightPanel {}

impl RightPanel {
    pub fn new(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| InputState::new(window, cx));
        let summary =
            cx.new(|cx| InputState::new(window, cx).placeholder(msg::composer::SUMMARY.get()));
        crate::hints::follow(&summary, || msg::composer::SUMMARY.get().to_string(), cx);
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(3, 3)
                .placeholder(msg::composer::DESCRIPTION.get())
        });
        crate::hints::follow_area(
            &description,
            || msg::composer::DESCRIPTION.get().to_string(),
            cx,
        );
        let subs = vec![
            cx.subscribe(&filter, |this, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.refilter_rows(cx);
                }
            }),
            cx.subscribe_in(
                &summary,
                window,
                |this, s, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        this.summary_len = s.read(cx).value().chars().count();
                        cx.notify();
                    }
                    InputEvent::PressEnter { secondary, .. } => {
                        this.summary_enter(*secondary, window, cx)
                    }
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &description,
                window,
                |this, _, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter {
                        secondary: true, ..
                    } = ev
                    {
                        this.commit(window, cx);
                    }
                },
            ),
        ];
        let message_rows =
            gitpoulpi_link::session_store::layout(backend.session()).commit_message_rows;
        let (folded, folded_sections) = folds::load(&backend.repo_root());
        // Path / Tree, the sort and View all files as this repository last had them.
        let views = file_views::load(&backend.repo_root());
        Self {
            open_generation: 0,
            opening: None,
            backend,
            mode: Mode::Empty,
            files: Arc::default(),
            files_loaded: None,
            rows: Vec::new(),
            status: WorkingTree::default(),
            raw_status: WorkingTree::default(),
            lfs_only: None,
            branch: String::new(),
            tree: views.commit_tree,
            status_tree: views.status_tree,
            sort_az: views.sort_az,
            view_all: views.view_all,
            saved_file_views: views,
            tree_paths: None,
            filter,
            summary,
            description,
            summary_len: 0,
            amend: false,
            merging: false,
            operation: None,
            merge_fill: None,
            skip_hooks: false,
            settings: CommitSettings::default(),
            author: None,
            template_applied: false,
            squash_seen: None,
            commit_ticket: None,
            run_ticket: None,
            proposal: None,
            selection: Selection::default(),
            commit_sel: Default::default(),
            ref_ctx: Default::default(),
            collapsed: folded,
            collapsed_sections: folded_sections,
            folders_first: Self::folders_first_setting(cx),
            lfs_files: HashSet::new(),
            lfs_locks: Vec::new(),
            lfs_has_files: false,
            lfs_short: Default::default(),
            lfs_banner: None,
            head: None,
            head_tree: None,
            all_cursor: None,
            wip_room: Default::default(),
            wip_band: Default::default(),
            bulk_more: Default::default(),
            all_sel: Default::default(),
            scroll_all: UniformListScrollHandle::new(),
            commit_collapsed: HashSet::new(),
            message_rows,
            message_scroll: gpui_kit::ScrollHandle::new(),
            message_bounds: Default::default(),
            message_drag: false,
            selected: None,
            scroll: UniformListScrollHandle::new(),
            scroll_staged: UniformListScrollHandle::new(),
            revision: 0,
            focus: cx.focus_handle(),
            files_focused: false,
            composer_has_focus: false,
            diff_focus: None,
            diff_has_keys: false,
            status_held: false,
            new_file: None,
            log: None,
            _task: None,
            _subs: subs,
        }
    }

    /// `ui.tree_folders_first` (default on, `schema/ui.rs`).
    fn folders_first_setting(cx: &App) -> bool {
        cx.try_global::<crate::prefs::PrefsStore>()
            .is_none_or(|p| p.ui().tree_folders_first)
    }

    /// Tells the pane which Log's pictures to draw authors with.
    pub fn set_log(&mut self, log: Entity<crate::panels::log::LogPanel>) {
        self.log = Some(log);
    }

    /// The checked-out branch for the header; without one (a detached HEAD) the terminal UI's
    /// "(detached)".
    pub fn set_branch(&mut self, branch: Option<String>) {
        self.branch =
            branch.unwrap_or_else(|| gitpoulpi_i18n::msg::sidebar::DETACHED.get().to_string());
    }

    /// What the repository's LFS state paints on the lists: the files stored with LFS, who holds a lock,
    /// whether the repository has LFS files ("LFS only" is offered) and the "not installed" banner.
    /// The linked sources' reading of issue and request references (the Workspace pushes it when hosting
    /// changes).
    pub fn set_ref_context(
        &mut self,
        ctx: gitpoulpi_hosting::refs::RefContext,
        cx: &mut Context<Self>,
    ) {
        if self.ref_ctx != ctx {
            self.ref_ctx = ctx;
            cx.notify();
        }
    }

    pub fn set_lfs(
        &mut self,
        files: HashSet<String>,
        locks: Vec<(String, String)>,
        banner: Option<String>,
        cx: &mut Context<Self>,
    ) {
        self.lfs_has_files = !files.is_empty();
        self.lfs_files = files;
        self.lfs_locks = locks;
        self.lfs_banner = banner;
        cx.notify();
    }

    /// Whether the working changes are what the pane shows.
    pub fn shows_working_changes(&self) -> bool {
        matches!(self.mode, Mode::Wip)
    }

    fn say(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        cx.emit(RightEvent::Say(text.into()));
    }

    /// Shows what the Log's selection stands for.
    pub fn show(&mut self, sel: LogSelection, status: &[StatusEntry], cx: &mut Context<Self>) {
        self.set_status(status);
        self.selected = None;
        match sel {
            LogSelection::Wip => {
                self.mode = Mode::Wip;
                self.files = Arc::default();
                // "View all files" on (toggled on a commit, or remembered): the whole working tree.
                if self.view_all {
                    self.load_head_tree(cx);
                }
                self.rebuild_rows(cx);
                self.load_commit_context(cx);
            }
            LogSelection::Commit(node) => {
                self.message_scroll
                    .set_offset(gpui_kit::point(gpui_kit::px(0.0), gpui_kit::px(0.0)));
                self.load_commit(node.id, Mode::Commit(node, None), cx)
            }
            LogSelection::Stash(st) => {
                if let Some(c) = st.commit {
                    let stand_in = CommitNode {
                        id: c,
                        parents: vec![],
                        summary: st.message.clone(),
                        message: st.message.clone(),
                        author_name: String::new(),
                        author_email: String::new(),
                        timestamp: st.timestamp,
                        refs: vec![],
                    };
                    self.load_commit(
                        c,
                        Mode::Commit(stand_in, Some(strings::stash_name(st.id.0))),
                        cx,
                    );
                }
            }
        }
        cx.notify();
    }

    /// The settings files changed: dates and the other displayed settings are read again.
    pub fn settings_changed(&mut self, cx: &mut Context<Self>) {
        self.folders_first = Self::folders_first_setting(cx);
        cx.notify();
    }

    pub fn update_status(&mut self, status: &[StatusEntry], cx: &mut Context<Self>) {
        self.set_status(status);
        if matches!(self.mode, Mode::Wip) {
            self.rebuild_rows(cx);
        }
        self.offer_squash_message(cx);
        self.offer_merge_message(cx);
        self.settle(cx);
    }

    /// Takes a fresh working tree: the selection drops what left its list, and the link learns which
    /// files are one rename.
    fn set_status(&mut self, status: &[StatusEntry]) {
        self.raw_status = WorkingTree {
            files: status.to_vec(),
            ..WorkingTree::default()
        };
        self.apply_status_filter();
        self.backend.set_rename_pairs(&self.raw_status.files);
        let status = &self.status;
        self.selection
            .retain(|section| status::section_paths(status, section));
    }

    fn load_commit(&mut self, oid: Oid, mode: Mode, cx: &mut Context<Self>) {
        let fut = self.backend.commit_diff(oid);
        self.load_with(mode, fut, cx);
        if self.view_all {
            self.load_tree(oid, cx);
        }
    }

    /// Shows `mode` and fills the file list from `fut` (a commit's diff or a comparison's).
    fn load_with(
        &mut self,
        mode: Mode,
        fut: impl std::future::Future<Output = Result<Vec<FileDiff>, String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.mode = mode;
        self.revision += 1;
        let rev = self.revision;
        self.files = Arc::default();
        self.commit_sel.clear();
        self.files_loaded = None;
        self.rows.clear();
        self._task = Some(cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                if this.revision != rev {
                    return;
                }
                this.files_loaded = Some(answer.as_ref().map(|_| ()).map_err(Clone::clone));
                this.files = Arc::new(answer.unwrap_or_default());
                this.rebuild_rows(cx);
            });
        }));
        cx.notify();
    }

    /// The palette's Toggle Commit File Sort: A-Z or Z-A, said in words.
    pub fn toggle_sort(&mut self, cx: &mut Context<Self>) -> &'static str {
        self.sort_az = !self.sort_az;
        self.rebuild_rows(cx);
        if self.sort_az {
            gitpoulpi_i18n::msg::input::FILES_SORTED_ASC.get()
        } else {
            gitpoulpi_i18n::msg::input::FILES_SORTED_DESC.get()
        }
    }

    /// The files filter changed: the rows are built again and the cursor keeps its row, not its file, as the
    /// terminal UI's list keeps its selected index (clamped to the rows left). A folder row there gives the
    /// cursor to the first file below it (the desktop's cursor is always on a file).
    fn refilter_rows(&mut self, cx: &mut Context<Self>) {
        let at = matches!(self.mode, Mode::Commit(..) | Mode::Compare(..))
            .then(|| self.commit_cursor_row())
            .flatten();
        self.rebuild_rows(cx);
        let Some(at) = at else { return };
        if self.rows.is_empty() {
            return;
        }
        let at = at.min(self.rows.len() - 1);
        let file = self.rows[at..]
            .iter()
            .chain(self.rows[..at].iter().rev())
            .find(|r| !r.folder)
            .map(|r| r.ix);
        if let Some(ix) = file {
            self.selected = Some(ix);
            cx.notify();
        }
    }

    fn rebuild_rows(&mut self, cx: &mut Context<Self>) {
        let q = self.filter.read(cx).value().to_lowercase();
        let mut rows: Vec<FileRow> = Vec::new();
        if matches!(self.mode, Mode::Commit(..) | Mode::Compare(..)) {
            for (ix, f) in self.files.iter().enumerate() {
                let path = f.path.to_string_lossy().into_owned();
                if !q.is_empty() && !path.to_lowercase().contains(&q) {
                    continue;
                }
                // "LFS only" is one setting for every file list: the commit's files too.
                if self
                    .lfs_only
                    .as_ref()
                    .is_some_and(|only| !only.contains(&path.replace('\\', "/")))
                {
                    continue;
                }
                let (adds, dels) = count_lines(f);
                rows.push(FileRow::file(path, f.status, adds, dels, ix));
            }
            // "View all files": the rest of the tree at this revision follows the changed files; a file the
            // listing does not have (a deleted one) keeps its changed row.
            if let Some(tree) = self.tree_on_show() {
                let changed: HashSet<String> = rows.iter().map(|r| r.path.clone()).collect();
                let mut next = self.files.len();
                for p in tree.iter() {
                    let path = p.to_string_lossy().into_owned();
                    if changed.contains(&path)
                        || (!q.is_empty() && !path.to_lowercase().contains(&q))
                        || self
                            .lfs_only
                            .as_ref()
                            .is_some_and(|only| !only.contains(&path.replace('\\', "/")))
                    {
                        continue;
                    }
                    rows.push(FileRow::untouched(path, next));
                    next += 1;
                }
            }
        }
        rows.sort_by(|a, b| a.path.cmp(&b.path));
        if !self.sort_az {
            rows.reverse();
        }
        if self.tree {
            rows = tree_rows(rows);
        }
        self.rows = rows;
        if self.tree {
            self.apply_commit_folds();
        }
        cx.notify();
    }

    /// A newer click: a working-tree diff still read for an older one is dropped when it answers.
    fn newer_open(&mut self) -> u64 {
        self.open_generation += 1;
        self.opening = None;
        self.open_generation
    }

    fn open_commit_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.newer_open();
        self.selected = Some(ix);
        // A file the commit did not change (View all files): there is no diff, its content at the revision.
        if ix >= self.files.len() {
            if let (Some(row), Mode::Commit(node, _)) = (
                self.rows.iter().find(|r| r.ix == ix && !r.folder),
                &self.mode,
            ) {
                cx.emit(RightEvent::ViewFile {
                    path: row.path.clone().into(),
                    at: node.id,
                });
            }
            cx.notify();
            return;
        }
        cx.emit(RightEvent::Open {
            files: self.files.clone(),
            ix,
            source: DiffSource::Commit,
            toggle: false,
        });
        cx.notify();
    }

    /// A click on a changed file's row: opens its diff, or closes it when it is the one showing.
    pub(super) fn click_commit_file(&mut self, ix: usize, cx: &mut Context<Self>) {
        if ix < self.files.len() {
            self.newer_open();
            self.selected = Some(ix);
            cx.emit(RightEvent::Open {
                files: self.files.clone(),
                ix,
                source: DiffSource::Commit,
                toggle: true,
            });
            cx.notify();
        } else {
            self.open_commit_file(ix, cx);
        }
    }

    /// Opens the diff of a working-tree file: the unstaged half or the staged one.
    fn open_working(&mut self, path: String, staged: bool, toggle: bool, cx: &mut Context<Self>) {
        // A conflicted file opens in the merge view, not in a diff.
        if self.is_conflicted(&path) {
            self.newer_open();
            cx.emit(RightEvent::MergeFile(path.into()));
            return;
        }
        // A second click on the file whose diff is still read: that read is dropped and nothing opens, at
        // once (the toggle does not wait for the read it cancels).
        let again = toggle && self.opening.as_ref() == Some(&(path.clone(), staged));
        let generation = self.newer_open();
        if again {
            return;
        }
        self.opening = Some((path.clone(), staged));
        let fut = self.backend.working_diff(staged);
        let source = if staged {
            DiffSource::Staged
        } else {
            DiffSource::Unstaged
        };
        cx.spawn(async move |this, cx| {
            let mut files = fut.await.unwrap_or_default();
            // An untracked file is not in the daemon's diff: it opens as a new file (a picture is
            // previewed as one) instead of showing another file's diff.
            let ix = match files.iter().position(|f| f.path.to_string_lossy() == path) {
                Some(ix) => ix,
                None => {
                    files.push(gitpoulpi_core::domain::FileDiff {
                        renamed_from: None,
                        similarity: None,
                        path: path.clone().into(),
                        status: gitpoulpi_core::domain::FileStatus::Added,
                        hunks: Vec::new(),
                    });
                    files.len() - 1
                }
            };
            let _ = this.update(cx, |this, cx| {
                // Read for an older click: a newer file was opened since.
                if this.open_generation != generation {
                    return;
                }
                this.opening = None;
                cx.emit(RightEvent::Open {
                    files: Arc::new(files),
                    ix,
                    source,
                    toggle,
                })
            });
        })
        .detach();
    }
}

impl Focusable for RightPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl RightPanel {
    /// The diff's keyboard, so a row whose diff has it stays lit.
    pub fn set_diff_focus(&mut self, focus: gpui_kit::FocusHandle) {
        self.diff_focus = Some(focus);
    }

    /// Where the centre of the pane's first title row is, down from the pane's top edge (unzoomed px): the
    /// collapse chevron is centred on it, as the Refs pane's is on its title row. No sub-pane has a frame,
    /// so the first title row starts at the pane's top padding.
    pub fn first_title_center(&self) -> f32 {
        PANE_PAD + TITLE_ROW_H / 2.0
    }

    /// Where the collapse chevron starts, right of the pane's left edge (unzoomed px): `CHEVRON_INSET`
    /// inside the divider, the glyph moved by `CHEVRON_GLYPH_SKEW`.
    pub fn chevron_left(&self) -> f32 {
        DIVIDER_W + CHEVRON_INSET + CHEVRON_GLYPH_SKEW
    }
}

impl Render for RightPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::util::render_count::note(crate::util::render_count::Pane::Right);
        let skin = cx.global::<Skin>().clone();
        self.persist_file_views();
        self.composer_has_focus = self.composer_focused(window, cx);
        self.files_focused = self.focus.contains_focused(window, cx) && !self.composer_has_focus;
        self.diff_has_keys = self
            .diff_focus
            .as_ref()
            .is_some_and(|f| f.contains_focused(window, cx));
        if !self.files_focused && !self.diff_has_keys {
            self.status_held = false;
        }
        let body = match &self.mode {
            // Nothing to show (an empty repository): the commit details' title and what to do, as the
            // terminal UI's right pane says it.
            Mode::Empty => gpui_kit::component::v_flex()
                .debug_selector(|| "right-select-a-commit".to_string())
                .gap_1()
                .child(
                    // The pane's first title row: it leaves the collapse chevron its room.
                    div()
                        .debug_selector(|| FIRST_TITLE.to_string())
                        .flex_none()
                        .h(zpx(TITLE_ROW_H))
                        .pl(zpx(DIVIDER_W + CHEVRON_ROOM))
                        .flex()
                        .items_center()
                        .child(gitpoulpi_i18n::msg::commit_detail::TITLE.get().to_string()),
                )
                .child(
                    div().px(zpx(8.0)).text_color(skin.muted).child(
                        gitpoulpi_i18n::msg::commit_detail::SELECT_A_COMMIT
                            .get()
                            .to_string(),
                    ),
                )
                .into_any_element(),
            Mode::Wip => self.wip_view(window, &skin, cx).into_any_element(),
            Mode::Commit(node, stash) => {
                let (node, stash) = (node.clone(), stash.clone());
                self.commit_view(&node, &stash, &skin, cx)
                    .into_any_element()
            }
            Mode::Compare(spec) => {
                let spec = spec.clone();
                self.compare_view(&spec, &skin, cx).into_any_element()
            }
        };
        div()
            .id("right-pane")
            .size_full()
            // Top and bottom only: the sub-panes span the pane's width (no box, a hairline between two).
            .py(zpx(PANE_PAD))
            .bg(skin.side_bg)
            .key_context("GpStatusPane")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key_down(ev, window, cx)))
            // The message block's border held: the pointer anywhere over the pane moves it, a release ends it.
            .on_mouse_move(cx.listener(|this, ev: &gpui_kit::MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(gpui_kit::MouseButton::Left) {
                    this.drag_message(ev.position.y, cx);
                } else {
                    this.end_message_drag(cx);
                }
            }))
            .on_mouse_up(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, ev: &gpui_kit::MouseUpEvent, _, cx| {
                    this.drag_message(ev.position.y, cx);
                    this.end_message_drag(cx);
                }),
            )
            .on_mouse_up_out(
                gpui_kit::MouseButton::Left,
                cx.listener(|this, ev: &gpui_kit::MouseUpEvent, _, cx| {
                    this.drag_message(ev.position.y, cx);
                    this.end_message_drag(cx);
                }),
            )
            .child(body)
    }
}
