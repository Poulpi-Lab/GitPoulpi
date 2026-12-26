//! The Refs sidebar: Filter box, then the LOCAL, REMOTE, WORKTREES, STASHES and TAGS sections, each a
//! boxed list with a chevron, an icon, its title and a count, folders split on `/`, a check mark on the
//! checked-out branch, an arrow on tags that are also on the remote. Colours follow the theme
//! (`refs.local` / `refs.remote` / `refs.tag`).
//!
//! The rows are the shared `gitpoulpi_app::refs_tree` ones (see `model`); hiding a ref from the graph
//! and soloing it are the terminal UI's own sets, kept in the repository's `repo-state.toml` through the
//! daemon (`SetRefVisibility`), so both frontends agree. The Log reads the same sets
//! (`LogPanel::set_visibility`, fed by [`RefsEvent::VisibilityChanged`]).
//!
//! Everything the mouse does has a plain method: [`RefsPanel::move_selection`], [`activate`](
//! RefsPanel::activate), [`toggle_hidden`](RefsPanel::toggle_hidden), [`toggle_solo`](
//! RefsPanel::toggle_solo) and friends, which the keys below call and a shared keymap can call too.

mod commands;
pub(crate) mod drop_lit;
pub(crate) mod fit;
pub mod folds;
mod model;
mod navigation;
mod ops;
pub mod order;
mod rename;
mod rows;
mod section_menu;
mod size;
mod visibility;

use crate::zoom::zpx;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::refs_tree::{
    hide_folder, load_collapsed, load_ref_visibility, refs_title, refs_under_folder,
    save_collapsed, split_hidden, toggle_folder_membership, toggle_hide_ref, CollapsedFolders,
    FolderHide, RefRowKind,
};
use gitpoulpi_app::tag_where::{snapshot_of, tooltip_lines, TagInfo};
use gitpoulpi_core::domain::{
    Oid, OperationKind, Ref, RefKind, Stash, Submodule, SubmoduleState, TagWhere, Worktree,
};
use gitpoulpi_i18n::msg;
use gpui_kit::assets::IconName as AssetIcon;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::Scrollbar,
    v_flex, Icon, Sizable as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    actions, canvas, div, uniform_list, AnyElement, App, AppContext as _, Context, Entity,
    EventEmitter, FocusHandle, Focusable, FontWeight, Hsla, InteractiveElement as _, IntoElement,
    KeyBinding, MouseButton, ParentElement as _, Render, ScrollStrategy, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, UniformListScrollHandle,
    WeakEntity, Window,
};
use model::{Inputs, Kind, Row, RowKind, Section};
pub(crate) use ops::DraggedRef;
pub use ops::{target_of, RowBounds};
pub use section_menu::SectionMenuState;

use crate::daemon::Shared;
use crate::theme::Skin;

actions!(
    gp_refs,
    [
        RowUp,
        RowDown,
        RowLeft,
        RowRight,
        Activate,
        ToggleSection,
        FilterApply,
        FilterCancel,
        FilterDown,
        MoveSectionUp,
        MoveSectionDown
    ]
);

/// Key context of the rows; the Filter box sits outside it so typing a letter there stays typing.
const CONTEXT: &str = "GpRefs";

/// Key context of the Filter box: its Enter and Esc win over the one-line input's own.
const FILTER_CONTEXT: &str = "GpRefsFilter > Input";

/// Only the keys that move around: the arrows and `h`/`j`/`k`/`l`, Enter, and Space for a section. The
/// commands (solo, clear solo, show all hidden, hide, expand all, collapse all) have no binding here:
/// the shared keymap resolves their keys and `commands::run` runs them, the same way for the toolbar,
/// the menus and the palette.
pub fn init(cx: &mut App) {
    rename::init(cx);
    cx.bind_keys([
        KeyBinding::new("up", RowUp, Some(CONTEXT)),
        KeyBinding::new("k", RowUp, Some(CONTEXT)),
        KeyBinding::new("down", RowDown, Some(CONTEXT)),
        KeyBinding::new("j", RowDown, Some(CONTEXT)),
        KeyBinding::new("left", RowLeft, Some(CONTEXT)),
        KeyBinding::new("h", RowLeft, Some(CONTEXT)),
        KeyBinding::new("right", RowRight, Some(CONTEXT)),
        KeyBinding::new("l", RowRight, Some(CONTEXT)),
        KeyBinding::new("enter", Activate, Some(CONTEXT)),
        KeyBinding::new("space", ToggleSection, Some(CONTEXT)),
        // The keyboard twin of a section header's drag and its menu's Move up / Move down: the section with
        // the selection swaps places with its neighbour (`order.rs`).
        KeyBinding::new("alt-up", MoveSectionUp, Some(CONTEXT)),
        KeyBinding::new("alt-down", MoveSectionDown, Some(CONTEXT)),
        // The terminal UI's `FilteringRefs`: Enter applies the typed filter, Esc drops it; both hand the
        // keyboard back to the rows.
        KeyBinding::new("enter", FilterApply, Some(FILTER_CONTEXT)),
        KeyBinding::new("escape", FilterCancel, Some(FILTER_CONTEXT)),
        // Down applies it too and selects the first row it leaves (nothing left: the box keeps the
        // keyboard); Up on that first row comes back (`move_selection`).
        KeyBinding::new("down", FilterDown, Some(FILTER_CONTEXT)),
    ]);
}

/// The Refs pane's own menus (not a ref's).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PaneMenu {
    /// A plain folder row: hide or solo everything under it, fold below it. `path` is the menu's caption.
    Folder {
        path: String,
        all_hidden: bool,
        all_soloed: bool,
    },
    /// The header of a section, or the empty area under a ref section's rows: fold the folders, maximize,
    /// hide or show all its refs in the graph, the way on to the sections checklist. The section's name is
    /// the menu's caption.
    Section {
        kind: Kind,
        state: section_menu::SectionMenuState,
    },
    /// The show/hide checklist of sections: a right click on the pane outside every section.
    Sections,
}

pub enum RefsEvent {
    /// A right click on a folder row, a section header or an empty area: the window opens the pane's menu.
    PaneMenu {
        menu: PaneMenu,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A right click on a row: the window opens the ref menu there.
    Menu {
        target: crate::ref_target::RefTarget,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// A double click on a row: check the branch out (a stash: show its changes).
    Open(crate::ref_target::RefTarget),
    /// A ref dropped on another row: the window opens the drop menu.
    Dropped {
        source: crate::ref_target::RefTarget,
        target: crate::ref_target::RefTarget,
        /// Which side is a combined Log pill (only the dragged one can be, a sidebar row never is).
        combined: crate::daemon::refs_ops::Combined,
        at: gpui_kit::Point<gpui_kit::Pixels>,
    },
    /// Reveal this commit in the Log (Enter, Reveal in graph).
    Selected(Oid),
    /// A single click on a ref or stash row: revealed in the Log when `ui.reveal_on_ref_click` is on and
    /// the Log is the central view.
    Clicked(Oid),
    /// Enter in the rename box over a LOCAL row: the window checks `new` and renames `old`.
    Rename { old: String, new: String },
    /// The hidden or soloed refs changed; the Log re-reads its walk.
    VisibilityChanged {
        hidden: HashSet<String>,
        solo: HashSet<String>,
    },
    /// The worktrees were read again: the window closes the tabs of a removed one.
    WorktreesListed(Vec<Worktree>),
}

/// The parts of the link's first refresh the Refs pane is made of; `None` where a read failed.
pub struct FirstRefs {
    pub refs: Option<Vec<Ref>>,
    pub remotes: Option<Vec<gitpoulpi_core::domain::Remote>>,
    pub stashes: Option<Vec<Stash>>,
    pub submodules: Option<Vec<Submodule>>,
}

pub struct RefsPanel {
    backend: Shared,
    refs: Vec<Ref>,
    /// The refs as the daemon last read them; `refs` is them with the ref actions shown in advance
    /// applied (`general.optimistic_display`, [`crate::pending_refs`]).
    refs_real: Vec<Ref>,
    stashes: Vec<Stash>,
    worktrees: Vec<Worktree>,
    /// The repository has at least one remote (the palette's remote-gated commands).
    has_remotes: bool,
    /// The remotes as last read (the toolbar's Push menu lists them).
    remotes: Vec<gitpoulpi_core::domain::Remote>,
    /// The remote list has been read: before that every remote namespace would look like a leftover.
    remotes_loaded: bool,
    /// The first load has landed. Before it the pane holds nothing to count: it keeps its loading look
    /// instead of sections that say "(0)" and "(none)" (`rebuild` builds none until then).
    loaded: bool,
    submodules: Vec<Submodule>,
    /// Where each tag lives, for the place marker and its tooltip.
    tags: Arc<HashMap<String, TagInfo>>,
    /// `ui.sidebar_sections_hidden`.
    hidden_sections: HashSet<SidebarSection>,
    /// `ui.ref_tree`: folders on `/`.
    hierarchical: bool,
    collapsed: CollapsedFolders,
    hidden: HashSet<String>,
    solo: HashSet<String>,
    /// Sections the user folded away (the row list is skipped, the header stays). Remembered per
    /// repository with the hosting lists' folds (`folds.rs`).
    closed: HashSet<Kind>,
    /// Writes the folds when they change (`folds.rs`).
    fold_saver: folds::Saver,
    /// The sections' own heights (`size.rs`).
    heights: Vec<u16>,
    /// The user's order of the sections, whole: the hosting lists and the hidden sections included
    /// (`order.rs`).
    order: Vec<gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection>,
    /// While a section header is carried: the gap between two sections of the stack it would land in, where
    /// the drop line is drawn (`rows.rs`, `size.rs`).
    section_drop: Option<(
        gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection,
        usize,
    )>,
    sections: Vec<Arc<Section>>,
    scrolls: HashMap<Kind, UniformListScrollHandle>,
    /// The whole stack of sections scrolls when they do not fit (every section stays reachable).
    pane_scroll: gpui_kit::ScrollHandle,
    /// The maximized section and the folds to put back (`section_menu.rs`).
    maximized: Option<section_menu::Maximized>,
    /// The open sections' parts of the pane, shared with the hosting lists (`fit.rs`).
    fitted: fit::Fitted,
    /// This session's sizes of the sections the user sized, in pixels at 100 % (`size.rs`).
    sizes: HashMap<fit::Slot, f32>,
    /// Each section's whole height as last drawn (a drag starts from it).
    drawn: fit::Drawn,
    /// Each open section's body height as last drawn (its list fills it; the status line counts its whole rows).
    bodies: fit::Drawn,
    /// A line between two sections being dragged.
    split: Option<size::SplitDrag>,
    /// The selected row: its section and `Row::key`, so a rebuild keeps it.
    cursor: Option<(Kind, String)>,
    /// Whether the pane had the keyboard when it was last drawn (the selected row's bold).
    pane_focused: bool,
    /// Whether the active section wears the focus mark (the pane has the keys, not a hosting list).
    mark_sections: bool,
    /// Whether the hosting lists had the keyboard when the pane was last drawn (the order keys act on them).
    hosting_had_focus: bool,
    /// A line the last action wants to say (a hide that did nothing, and why).
    note: Option<String>,
    /// Bumped by every change made here: a read of the stored sets taken under an older value is
    /// stale (the user changed something while it ran) and is thrown away.
    vis_gen: u64,
    /// `SetRefVisibility` calls this panel sent that the daemon has not answered. While any is out,
    /// the stored sets are mid-write, so what another frontend's event says cannot be told from our
    /// own echo and is not applied.
    vis_pending: usize,
    /// An event arrived while calls were out: re-read once the last one is answered.
    vis_stale: bool,
    /// Where the selected row was drawn (a menu opened by the keyboard appears there).
    row_bounds: RowBounds,
    /// Where the whole pane was drawn (the show/hide checklist opened by the palette hangs from its top left).
    pane_bounds: RowBounds,
    /// The width of the sections' body in cells, as last painted: the remotes badge picks its form from it.
    body_cells: std::rc::Rc<std::cell::Cell<usize>>,
    filter: Entity<InputState>,
    query: String,
    /// The PULL REQUESTS and ISSUES sections, drawn among the ref sections in the user's order (`order.rs`).
    hosting: Entity<super::hosting::HostingSections>,
    /// A branch renamed in place over its LOCAL row (`rename.rs`).
    rename: Option<rename::Rename>,
    focus: FocusHandle,
    _task: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl EventEmitter<RefsEvent> for RefsPanel {}

fn section_icon(kind: Kind) -> AssetIcon {
    match kind {
        Kind::Local => AssetIcon::Laptop,
        Kind::Remote => AssetIcon::Globe,
        Kind::Worktrees => AssetIcon::Leaf,
        Kind::Stashes => AssetIcon::Package,
        Kind::Tags => AssetIcon::Tag,
        Kind::Submodules => AssetIcon::Folder,
    }
}

/// A row's height in pixels at the current zoom (the rows, the section bodies and the splitter's row
/// arithmetic all follow it).
fn row_h() -> f32 {
    crate::zoom::scale(24.0)
}

/// Records the height its parent is drawn at in `map` under `slot`; a change draws the pane again (the
/// hosting lists use it too).
pub(crate) fn probe<V: 'static>(
    map: fit::Drawn,
    slot: fit::Slot,
    cx: &mut Context<V>,
) -> impl IntoElement {
    let me = cx.entity().downgrade();
    canvas(
        move |b, window, cx| {
            let h = b.size.height.as_f32();
            let old = map.borrow_mut().insert(slot, h);
            if old.is_none_or(|o| (o - h).abs() > 0.25) {
                let me = me.clone();
                window.defer(cx, move |_, cx| {
                    let _ = me.update(cx, |_, cx| cx.notify());
                });
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The colours a row is drawn with.
#[derive(Clone)]
struct Palette {
    text: Hsla,
    muted: Hsla,
    folder: Hsla,
    warning: Hsla,
    success: Hsla,
    danger: Hsla,
    accent: Hsla,
    selection: Hsla,
    hover: Hsla,
    input_bg: Hsla,
    border_focused: Hsla,
    bg: Hsla,
    section: [Hsla; 6],
}

impl RefsPanel {
    /// The filter field's hint (it follows the interface language).
    pub fn filter_hint(&self, cx: &App) -> String {
        self.filter
            .read(cx)
            .presentation()
            .placeholder()
            .to_string()
    }

    pub fn new(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self::unloaded(backend, window, cx);
        this.reload(cx);
        this
    }

    /// A pane that reads nothing yet: the window feeds it the link's first refresh ([`Self::load_first`]), or
    /// reads it the ordinary way ([`Self::reload`]) when that cannot stand in.
    pub fn new_awaiting_first_load(
        backend: Shared,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self::unloaded(backend, window, cx)
    }

    fn unloaded(backend: Shared, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filter = cx.new(|cx| {
            InputState::new(window, cx).placeholder(msg::sidebar::DESKTOP_FILTER_HINT.get())
        });
        crate::hints::follow(
            &filter,
            || msg::sidebar::DESKTOP_FILTER_HINT.get().to_string(),
            cx,
        );
        // As in the terminal UI the rows follow the filter once it is applied (Enter), not while it is typed;
        // leaving the box another way (a click elsewhere) applies it too, as the terminal UI's outside click.
        let subs = vec![cx.subscribe(&filter, |this, input, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Blur) {
                let typed = input.read(cx).value().to_string();
                this.apply_query(typed, cx);
            }
        })];
        let root = backend.repo_root();
        let (hidden, solo) = load_ref_visibility(&root);
        let heights = gitpoulpi_link::session_store::layout(backend.session()).sidebar_heights;
        let fitted: fit::Fitted = Default::default();
        let drawn: fit::Drawn = Default::default();
        let folded = folds::load(&root);
        let hosting_folded = super::hosting::folded_keys(&folded);
        let hosting = cx.new(|cx| {
            super::hosting::HostingSections::new(backend.clone(), window, cx)
                .with_fitted(fitted.clone(), drawn.clone())
                .with_closed(hosting_folded)
        });
        let mut this = Self {
            backend,
            refs: Vec::new(),
            refs_real: Vec::new(),
            stashes: Vec::new(),
            worktrees: Vec::new(),
            has_remotes: false,
            remotes: Vec::new(),
            remotes_loaded: false,
            loaded: false,
            submodules: Vec::new(),
            tags: Arc::default(),
            hidden_sections: HashSet::new(),
            hierarchical: true,
            collapsed: load_collapsed(&root),
            hidden,
            solo,
            closed: Kind::ALL
                .into_iter()
                .filter(|k| folded.contains(&k.section()))
                .collect(),
            fold_saver: folds::Saver::new(root.clone(), &folded),
            heights,
            order: order::load(&root),
            section_drop: None,
            sections: Vec::new(),
            scrolls: HashMap::new(),
            pane_scroll: gpui_kit::ScrollHandle::new(),
            maximized: None,
            fitted,
            sizes: HashMap::new(),
            drawn,
            bodies: Default::default(),
            split: None,
            cursor: None,
            pane_focused: false,
            mark_sections: false,
            hosting_had_focus: false,
            note: None,
            vis_gen: 0,
            vis_pending: 0,
            vis_stale: false,
            row_bounds: RowBounds::default(),
            pane_bounds: RowBounds::default(),
            body_cells: Default::default(),
            filter,
            query: String::new(),
            hosting,
            rename: None,
            focus: cx.focus_handle(),
            _task: None,
            _subs: subs,
        };
        this.share_hosting_order(cx);
        // The hosting lists are drawn in this pane's stack: a change of theirs redraws it.
        let hosting = this.hosting.clone();
        this._subs
            .push(cx.observe(&hosting, |_, _, cx| cx.notify()));
        this
    }

    /// The first load has landed (before it the pane shows its loading look, no counts).
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// How many stashes the repository has (the toolbar's Pop is dimmed at zero).
    pub fn stash_count(&self) -> usize {
        self.stashes.len()
    }

    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let refs = self.backend.refs();
        let stashes = self.backend.stashes();
        let worktrees = self.backend.worktrees();
        let submodules = self.backend.submodules();
        let remotes = self.backend.remotes();
        self._task = Some(cx.spawn(async move |this, cx| {
            let refs = refs.await.unwrap_or_default();
            let remotes = remotes.await.unwrap_or_default();
            let stashes = stashes.await.unwrap_or_default();
            let worktrees = worktrees.await.unwrap_or_default();
            let submodules = submodules.await.unwrap_or_default();
            let _ = this.update(cx, |this, cx| {
                this.land(refs, remotes, stashes, worktrees, submodules, true, cx)
            });
        }));
    }

    /// Takes the first load from the link's first refresh (it carries the refs, remotes and stashes; the
    /// worktrees and submodules follow in its second outcome, which reloads this pane). Does nothing once
    /// the pane has loaded; `false` when a part of the refresh failed (the caller reads it the ordinary way).
    pub fn load_first(&mut self, first: FirstRefs, cx: &mut Context<Self>) -> bool {
        if self.loaded {
            return true;
        }
        let (Some(refs), Some(remotes), Some(stashes)) = (first.refs, first.remotes, first.stashes)
        else {
            return false;
        };
        self.land(
            refs,
            remotes,
            stashes,
            Vec::new(),
            first.submodules.unwrap_or_default(),
            false,
            cx,
        );
        true
    }

    /// A load's answer reaches the pane. The worktrees are announced only when they were read: a first
    /// load without them must not look like every linked worktree was removed.
    #[allow(clippy::too_many_arguments)]
    fn land(
        &mut self,
        refs: Vec<Ref>,
        remotes: Vec<gitpoulpi_core::domain::Remote>,
        stashes: Vec<Stash>,
        worktrees: Vec<Worktree>,
        submodules: Vec<Submodule>,
        worktrees_read: bool,
        cx: &mut Context<Self>,
    ) {
        let ui = crate::prefs::PrefsStore::get(cx).ui();
        self.hierarchical = ui.ref_tree;
        self.hidden_sections = crate::prefs::sidebar::effective(cx, &self.backend.repo_root());
        let shown = self.hidden_sections.clone();
        self.hosting.update(cx, |h, cx| h.set_hidden(shown, cx));
        self.tags = Arc::new(snapshot_of(&refs));
        self.hosting
            .update(cx, |h, cx| h.on_repo_refresh(&remotes, &refs, cx));
        self.has_remotes = !remotes.is_empty();
        self.remotes = remotes;
        self.remotes_loaded = true;
        self.loaded = true;
        crate::open_trace::mark(crate::open_trace::Mark::RefsLoaded);
        self.refs = crate::pending_refs::shown(&self.backend, &refs);
        self.refs_real = refs;
        self.stashes = stashes;
        self.worktrees = worktrees.clone();
        self.submodules = submodules;
        self.rebuild(cx);
        if worktrees_read {
            cx.emit(RefsEvent::WorktreesListed(worktrees));
        }
    }

    /// The ref actions shown in advance changed: the shown refs are built again from the real ones.
    pub fn reapply_pending_refs(&mut self, cx: &mut Context<Self>) {
        self.refs = crate::pending_refs::shown(&self.backend, &self.refs_real);
        self.rebuild(cx);
    }

    /// Builds the rows again from what is held (the workflow's grouping changed).
    pub fn rebuild(&mut self, cx: &mut Context<Self>) {
        if !self.loaded {
            cx.notify();
            return;
        }
        let filter = self.query.clone();
        self.sections = model::build_sections(&Inputs {
            refs: &self.refs,
            stashes: &self.stashes,
            worktrees: &self.worktrees,
            submodules: &self.submodules,
            hidden_sections: &self.hidden_sections,
            filter: &filter,
            hierarchical: self.hierarchical,
            collapsed: &self.collapsed,
        })
        .into_iter()
        .map(Arc::new)
        .collect();
        self.apply_order();
        if let Some((kind, key)) = &self.cursor {
            let kept = self
                .section(*kind)
                .is_some_and(|s| s.rows.iter().any(|r| &r.key == key));
            if !kept {
                self.cursor = None;
            }
        }
        cx.notify();
    }

    /// The PULL REQUESTS and ISSUES sections.
    pub fn hosting(&self) -> &Entity<super::hosting::HostingSections> {
        &self.hosting
    }

    pub fn focus_filter(&self, window: &mut Window, cx: &mut App) {
        self.filter.read(cx).focus_handle(cx).focus(window, cx);
    }

    // -- what is shown, for callers and tests ---------------------------------

    /// The hidden refs (a hidden remote is its name with a trailing `/`).
    pub fn hidden(&self) -> &HashSet<String> {
        &self.hidden
    }

    pub fn solo(&self) -> &HashSet<String> {
        &self.solo
    }

    /// Whether another frontend's change is waiting for this panel's own writes to be answered.
    pub fn visibility_event_deferred(&self) -> bool {
        self.vis_stale
    }

    /// The labels of the rows shown in a section, folds applied.
    pub fn row_labels(&self, kind: Kind) -> Vec<String> {
        self.section(kind)
            .map(|s| s.rows.iter().map(|r| r.label.clone()).collect())
            .unwrap_or_default()
    }

    /// The state glyph drawn before each submodule row of `kind` (empty for the rows that have none).
    pub fn row_marks(&self, kind: Kind) -> Vec<&'static str> {
        self.section(kind)
            .map(|s| {
                s.rows
                    .iter()
                    .map(|r| match r.kind {
                        RowKind::Submodule(state) => model::submodule_glyph(state),
                        _ => "",
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The section titles with their counts, in order.
    pub fn section_titles(&self) -> Vec<String> {
        self.sections
            .iter()
            .map(|s| format!("{} ({})", s.kind.title(), s.count))
            .collect()
    }

    /// The label of the selected row.
    pub fn selected_label(&self) -> Option<String> {
        let (section, row) = self.cursor_row()?;
        let _ = section;
        Some(row.label.clone())
    }

    fn section(&self, kind: Kind) -> Option<&Arc<Section>> {
        self.sections.iter().find(|s| s.kind == kind)
    }

    fn cursor_row(&self) -> Option<(Arc<Section>, Row)> {
        let (kind, key) = self.cursor.as_ref()?;
        let section = self.section(*kind)?.clone();
        let row = section.rows.iter().find(|r| &r.key == key)?.clone();
        Some((section, row))
    }

    /// Open sections' rows in display order, as `(section, row index)`.
    fn visible(&self) -> Vec<(Kind, usize)> {
        self.sections
            .iter()
            .filter(|s| !self.closed.contains(&s.kind))
            .flat_map(|s| (0..s.rows.len()).map(move |i| (s.kind, i)))
            .collect()
    }

    // -- drawing --------------------------------------------------------------

    /// The pane's title and the label of its button, from the shared rule (`refs_title`).
    fn title_parts(&self) -> (String, Option<&'static str>) {
        let total: usize = self
            .sections
            .iter()
            .filter(|s| s.kind.ref_kind().is_some())
            .map(|s| s.count)
            .sum();
        let remote_names: Vec<String> = self
            .section(Kind::Remote)
            .map(|s| s.names.clone())
            .unwrap_or_default();
        let hidden = model::hidden_count(&self.hidden, &remote_names);
        let (title, button) = refs_title(self.solo.len(), total, hidden);
        (title.trim().to_string(), button)
    }
}

impl Focusable for RefsPanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for RefsPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::util::render_count::note(crate::util::render_count::Pane::Refs);
        let skin = cx.global::<Skin>().clone();
        let pal = Palette {
            text: skin.text,
            muted: skin.muted,
            folder: skin.warning,
            warning: skin.warning,
            success: skin.success,
            danger: skin.danger,
            input_bg: skin.input_bg,
            border_focused: skin.border_focused,
            bg: skin.bg,
            accent: skin.accent,
            selection: skin.selection,
            hover: skin.hover,
            section: [
                skin.local,
                skin.remote,
                skin.local,
                skin.warning,
                skin.tag,
                skin.muted,
            ],
        };
        // The sections are stacked in a column that scrolls when they do not fit, with a splitter under each
        // one (child `2 * p` is the stack's place `p`, `2 * p + 1` its splitter: `reveal_section` relies on
        // it).
        self.fit_sections(cx);
        self.save_folds(cx);
        // The terminal UI bolds the selected row only while the pane has the keyboard.
        self.pane_focused = self.focus.contains_focused(window, cx);
        // The hosting lists sit inside the same keyboard area: while one of them has the keys, the Refs
        // section is not the one marked.
        self.hosting_had_focus = self.hosting.read(cx).has_focus(window, cx);
        self.mark_sections = self.pane_focused && !self.hosting_had_focus;
        // A header carried and let go elsewhere (or the drag cancelled) leaves no drop line behind.
        if !cx.has_active_drag() {
            self.section_drop = None;
        }
        let mut stack = v_flex()
            .id("refs-sections")
            .debug_selector(|| "refs-sections".into())
            .size_full()
            .overflow_y_scroll()
            .track_scroll(&self.pane_scroll)
            // A carried section header (`order.rs`): out of the stack, no drop line; let go over it, the
            // section lands where the line is.
            .on_drag_move::<order::DraggedSection>(cx.listener(
                |this, ev: &gpui_kit::DragMoveEvent<order::DraggedSection>, _, cx| {
                    if !ev.bounds.contains(&ev.event.position) && this.section_drop.is_some() {
                        this.section_drop = None;
                        cx.notify();
                    }
                },
            ))
            .on_drop(
                cx.listener(|this, _: &order::DraggedSection, _, cx| this.end_section_drop(cx)),
            );
        // Every section of the stack in the user's order, the hosting lists among them (`order.rs`).
        let entries = if self.loaded {
            self.stack(cx)
        } else {
            Vec::new()
        };
        let n = entries.len();
        let pane = cx.entity().downgrade();
        for (pos, (section, entry)) in entries.into_iter().enumerate() {
            // The drop line of a gap with no line between two sections: the stack's top edge (above the
            // first) and its bottom edge (under the last). Every other gap is drawn on its line (`size.rs`).
            let edge = match self.section_drop {
                Some((_, 0)) if pos == 0 => Some(true),
                Some((_, gap)) if gap == n && pos + 1 == n => Some(false),
                _ => None,
            };
            let item = match entry {
                order::Entry::Refs(si) => self
                    .section_box(si, pos, edge, &pal, skin.border, cx)
                    .into_any_element(),
                order::Entry::Hosting(list) => {
                    let last = pos + 1 == n;
                    let pane = pane.clone();
                    self.hosting.update(cx, |h, cx| {
                        h.list_box(list, section, pos, edge, last, pane, window, cx)
                    })
                }
            };
            stack = stack.child(item);
            stack = stack.child(self.section_splitter(pos, cx));
        }
        if !self.loaded {
            stack = stack.child(
                div()
                    .id("refs-loading")
                    .debug_selector(|| "refs-loading".into())
                    .flex_none()
                    .h(gpui_kit::px(row_h()))
                    .px(zpx(8.0))
                    .flex()
                    .items_center()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::central::LOADING.get().to_string()),
            );
        }
        let sections = div()
            .relative()
            .flex_1()
            .min_h_0()
            .child(stack)
            .child(Scrollbar::vertical(&self.pane_scroll));
        let (title, button) = self.title_parts();
        let soloing = !self.solo.is_empty();
        let button = button.map(|label| (label, soloing));
        let pane_bounds = self.pane_bounds.clone();
        v_flex()
            .size_full()
            .relative()
            .bg(skin.side_bg)
            // The title row and the note keep a margin; the filter and the sections span the pane, one
            // hairline between two of them (no box around any).
            .pt(zpx(6.0))
            .child(
                canvas(
                    move |b, _, _| {
                        *pane_bounds.borrow_mut() = Some(b);
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(
                h_flex()
                    .debug_selector(|| "refs-header".into())
                    .flex_none()
                    .h(zpx(22.0))
                    .pl(zpx(6.0))
                    .mb(zpx(6.0))
                    // The pane's collapse button (the workspace's, at the top right corner like the
                    // terminal UI's) sits at the end of this row: the row's own content stops before it.
                    .pr(zpx(22.0))
                    .items_center()
                    .justify_between()
                    .gap(zpx(6.0))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            // Plain, as the terminal UI's pane title.
                            .text_color(skin.text)
                            .child(title),
                    )
                    .child(
                        h_flex()
                            .debug_selector(|| "refs-header-end".into())
                            .flex_none()
                            .gap(zpx(6.0))
                            .items_center()
                            .when_some(button, |d, (label, solo)| {
                                let hover = skin.hover;
                                d.child(
                                    div()
                                        .id("refs-title-button")
                                        .px(zpx(6.0))
                                        .h(zpx(18.0))
                                        .flex()
                                        .items_center()
                                        .rounded(zpx(3.0))
                                        .text_xs()
                                        .text_color(skin.accent)
                                        .cursor_pointer()
                                        .hover(move |d| d.bg(hover))
                                        .child(label.trim().to_string())
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            if solo {
                                                this.clear_solo(cx)
                                            } else {
                                                this.show_all_hidden(cx)
                                            }
                                        })),
                                )
                            }),
                    ),
            )
            .when_some(self.note.clone(), |d, note| {
                d.child(
                    div()
                        .flex_none()
                        .px(zpx(10.0))
                        .pb(zpx(6.0))
                        .text_xs()
                        .text_color(skin.muted)
                        .child(note),
                )
            })
            // The filter: a framed text field across the row, as the right pane's Filter files field. Its
            // hint names it and its / shortcut; the field's own frame lights while it is edited.
            .child(
                h_flex()
                    .debug_selector(|| "refs-filter-box".into())
                    .relative()
                    .flex_none()
                    .px(zpx(8.0))
                    .pb(zpx(6.0))
                    .gap(zpx(6.0))
                    .items_center()
                    .child(
                        div()
                            .debug_selector(|| "refs-filter-field".into())
                            .key_context("GpRefsFilter")
                            .flex_1()
                            .min_w_0()
                            .on_action(cx.listener(|this, _: &FilterApply, window, cx| {
                                this.apply_filter(window, cx)
                            }))
                            .on_action(cx.listener(|this, _: &FilterCancel, window, cx| {
                                this.cancel_filter(window, cx)
                            }))
                            .on_action(cx.listener(|this, _: &FilterDown, window, cx| {
                                this.filter_down(window, cx)
                            }))
                            // No clear button: Esc in the pane clears the filter, as in the terminal UI.
                            .child(Input::new(&self.filter).small()),
                    )
                    .children(
                        crate::commands::nav_badges::char_for(
                            crate::commands::nav_badges::NavTarget::RefsFilter,
                            cx,
                        )
                        .map(|c| crate::commands::nav_badges::chip(c, &skin)),
                    ),
            )
            .child(crate::util::splitter::rule("refs-filter-rule", &skin).h(gpui_kit::px(1.0)))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .flex_col()
                    // While a branch is renamed in place its field has the keyboard: the rows' letter keys
                    // (`j`, `k`, `h`, `l`, Space) stay typing.
                    .when(self.rename.is_none(), |d| d.key_context(CONTEXT))
                    .track_focus(&self.focus)
                    .on_action(cx.listener(|this, _: &RowUp, window, cx| {
                        let n = crate::commands::count::take(cx);
                        if !this.up_to_filter(window, cx) {
                            this.move_selection(-n, cx)
                        }
                    }))
                    .on_action(cx.listener(|this, _: &RowDown, _, cx| {
                        let n = crate::commands::count::take(cx);
                        this.move_selection(n, cx)
                    }))
                    .on_action(cx.listener(|this, _: &RowLeft, _, cx| this.collapse_selected(cx)))
                    .on_action(cx.listener(|this, _: &RowRight, _, cx| this.expand_selected(cx)))
                    .on_action(cx.listener(|this, _: &Activate, _, cx| this.activate(cx)))
                    .on_action(cx.listener(|this, _: &ToggleSection, _, cx| {
                        this.toggle_selected_section(cx)
                    }))
                    .on_action(|_: &MoveSectionUp, window: &mut Window, cx: &mut App| {
                        crate::commands::refs_pane_ops::run(
                            crate::commands::refs_pane_ops::RefsPaneOp::MoveSection {
                                section: None,
                                delta: -1,
                            },
                            window,
                            cx,
                        )
                    })
                    .on_action(|_: &MoveSectionDown, window: &mut Window, cx: &mut App| {
                        crate::commands::refs_pane_ops::run(
                            crate::commands::refs_pane_ops::RefsPaneOp::MoveSection {
                                section: None,
                                delta: 1,
                            },
                            window,
                            cx,
                        )
                    })
                    // No frame when the pane has the keyboard: the active section's header wears the
                    // accent bar (`section_box`).
                    .child(sections),
            )
            .on_mouse_down(MouseButton::Left, |_, _, _| {})
            // The terminal UI: a right click on the pane outside every section (its title row, the filter box)
            // opens the show/hide checklist. The open sections fill the pane, so there is no gap under them.
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(|_, ev: &gpui_kit::MouseDownEvent, _, cx| {
                    cx.emit(RefsEvent::PaneMenu {
                        menu: PaneMenu::Sections,
                        at: ev.position,
                    });
                }),
            )
            // A held line follows the pointer anywhere in the window (`size.rs`).
            .child(self.drag_tracker(cx))
    }
}

/// The kind of section a ref belongs to, for callers that hold a [`Ref`].
pub fn kind_of(r: &Ref) -> Kind {
    match r.kind {
        RefKind::LocalBranch { .. } => Kind::Local,
        RefKind::RemoteBranch { .. } => Kind::Remote,
        RefKind::Tag { .. } => Kind::Tags,
    }
}

pub use model::tag_glyph;
pub use model::Kind as SectionKind;
