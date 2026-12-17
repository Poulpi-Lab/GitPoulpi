//! The folder picker: GitPoulpi's own "choose a folder" dialog, the terminal UI's (`folder_picker`), behind
//! "Open a repository" (Browse) and every Browse button of a dialog. Three zones: the path field with its
//! Up button, the left column (QUICK ACCESS places and the FOLDERS tree down to the open folder), the open
//! folder's content (folders, then files dimmed); under them the "Selected:" line, the two toggles, the
//! new-folder button, the filter, and the footer with the keys and the two buttons.
//!
//! Keyboard: `Tab` / `Shift+Tab` go round the zones in the terminal UI's order (path, filter, left column,
//! folder list); `Up` / `Down` / `Home` / `End` / `PageUp` / `PageDown` in a list (the left column's cursor
//! skips its headings); `Enter` or `Right` opens the highlighted folder (on the path field `Enter` goes to the
//! typed folder, even one that cannot be read, its whole path then selected, or chooses the folder shown);
//! `Enter` or `Down` in the filter moves into the list onto the first match, `Up` goes to the path field;
//! `Backspace` / `Left` / `Alt+Up` goes up; `Ctrl+S` (or `Ctrl+Enter`) selects; `Alt+N` makes a new folder;
//! `Alt+H` shows hidden folders; `Alt+S` shows sibling folders; `Ctrl+F` or `/` goes to the filter; `Esc`
//! clears the filter (in the filter, an empty one leaves for the list), then closes the path's dropdown,
//! then cancels; in the new-folder field it closes the field and gives the keyboard back to the zone it was
//! opened from. These are the registry's `folder_picker.*` keys, rebindable in `[keybindings]`; while the
//! new-folder field is open it takes every key, as in the terminal UI. The folders are read off
//! the UI thread (`gitpoulpi_link::folder_listing::read_folder`), the newest request wins.

use crate::check::Checkbox;
use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::{FrameFill as _, Movable as _};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use gitpoulpi_app::dir_picker::DirEntryInfo;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::folder_listing::{
    quick_places, read_folder, FolderListing, Place, FOLDER_LIMIT,
};
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::{
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, Disableable as _, Sizable as _, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, uniform_list, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, ScrollStrategy,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, UniformListScrollHandle,
    WeakEntity, Window,
};

use crate::theme::Skin;
use crate::zoom::zpx;

const ROW_H: f32 = 24.0;
/// How many completions the dropdown under the path field shows at once.
const DROPDOWN_ROWS: usize = 8;
/// The most sub-folders one level of the left tree lists when siblings are shown.
const SIBLING_CAP: usize = 500;
/// The left column's default width and its limits; one `Alt+Left` / `Alt+Right` moves it by `SPLIT_STEP`.
const LEFT_W: f32 = 220.0;
const LEFT_MIN: f32 = 120.0;
const CONTENT_MIN: f32 = 160.0;
const SPLIT_STEP: f32 = 16.0;

thread_local! {
    /// The left column's width the next picker opens with (the last one a drag or the keys left).
    static SPLIT: Cell<Option<f32>> = const { Cell::new(None) };
    /// The session file the width is saved in (the terminal UI keeps it as `picker_split_permille`).
    static SESSION: std::cell::RefCell<Option<crate::app::tabs::store::SessionStore>> =
        const { std::cell::RefCell::new(None) };
}

/// Tells the pickers which session file keeps their splitter width (a share of the pane row, so another
/// window width scales it).
pub fn install_session(store: crate::app::tabs::store::SessionStore) {
    SESSION.with(|s| *s.borrow_mut() = Some(store));
}

fn saved_permille() -> Option<u16> {
    SESSION.with(|s| s.borrow().as_ref().and_then(|s| s.picker_split_permille()))
}

fn save_permille(permille: u16) {
    SESSION.with(|s| {
        if let Some(s) = s.borrow().as_ref() {
            s.set_picker_split_permille(permille);
        }
    });
}

gpui_kit::actions!(
    gp_picker,
    [
        PathUp,
        PathDown,
        PathTab,
        ZoneNext,
        ZonePrev,
        IntoList,
        FilterDown,
        FilterUp,
        PickerEscape,
        SplitLeft,
        SplitRight
    ]
);

/// The keys of the path field's dropdown, of the filter field, of the zones and of the splitter (they win
/// over the one-line input's own): the terminal UI's `path_key`, `filter_key` and `cycle_zone`.
pub fn init(cx: &mut App) {
    let path = Some("GpPathBox > Input");
    let filter = Some("GpFilterBox > Input");
    let root = Some("GpFolderPicker");
    let under = Some("GpFolderPicker > Input");
    cx.bind_keys([
        gpui_kit::KeyBinding::new("up", PathUp, path),
        gpui_kit::KeyBinding::new("down", PathDown, path),
        gpui_kit::KeyBinding::new("tab", PathTab, path),
        gpui_kit::KeyBinding::new("shift-tab", ZonePrev, path),
        gpui_kit::KeyBinding::new("escape", PickerEscape, path),
        // Enter and Down in the filter: into the folder list, on its first match (Down only when there is
        // one: with nothing matching, the filter keeps the keyboard).
        gpui_kit::KeyBinding::new("enter", IntoList, filter),
        gpui_kit::KeyBinding::new("down", FilterDown, filter),
        gpui_kit::KeyBinding::new("up", FilterUp, filter),
        gpui_kit::KeyBinding::new("tab", ZoneNext, filter),
        gpui_kit::KeyBinding::new("shift-tab", ZonePrev, filter),
        gpui_kit::KeyBinding::new("escape", PickerEscape, filter),
        gpui_kit::KeyBinding::new("tab", ZoneNext, root),
        gpui_kit::KeyBinding::new("shift-tab", ZonePrev, root),
        gpui_kit::KeyBinding::new("escape", PickerEscape, root),
        gpui_kit::KeyBinding::new("escape", PickerEscape, under),
    ]);
    for ctx in [root, under, path, filter] {
        cx.bind_keys([
            gpui_kit::KeyBinding::new("alt-left", SplitLeft, ctx),
            gpui_kit::KeyBinding::new("alt-right", SplitRight, ctx),
        ]);
    }
}

/// The picker's four keyboard zones, in the terminal UI's `Tab` order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Zone {
    Path,
    Filter,
    Left,
    Content,
}

/// The dialog that is open, for the tests.
struct Open(WeakEntity<FolderPicker>);
impl Global for Open {}

/// The open picker, if any.
pub fn current(cx: &App) -> Option<Entity<FolderPicker>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Whether the picker chooses a folder or a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    #[default]
    Folder,
    File,
}

/// What the picker asks: its title, the confirming button, folder or file.
#[derive(Debug, Clone)]
pub struct Spec {
    pub title: String,
    pub confirm: String,
    pub mode: Mode,
}

impl Spec {
    /// "Open a repository" / "Open": what Browse on the Home tab asks.
    pub fn open_repository() -> Self {
        Self {
            title: msg::folder_picker::TITLE_OPEN.get().to_string(),
            confirm: msg::folder_picker::CONFIRM_OPEN.get().to_string(),
            mode: Mode::Folder,
        }
    }

    /// A folder for a dialog's field ("Select folder").
    pub fn select_folder(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            confirm: msg::folder_picker::CONFIRM_SELECT.get().to_string(),
            mode: Mode::Folder,
        }
    }

    /// A file ("Apply patch" and the like).
    pub fn select_file(title: impl Into<String>, confirm: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            confirm: confirm.into(),
            mode: Mode::File,
        }
    }
}

/// A row of the left column.
#[derive(Debug, Clone, PartialEq, Eq)]
enum LeftRow {
    Heading(String),
    Place(usize),
    Tree {
        path: PathBuf,
        name: String,
        depth: usize,
        current: bool,
        is_repo: bool,
    },
}

/// A row of the content pane.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ContentRow {
    Parent(PathBuf),
    Dir(usize),
    File(usize),
}

type Chosen = Box<dyn FnOnce(PathBuf, &mut Window, &mut App)>;

/// The picker's registry keys (`folder_picker.*`): what the picker's own key handler and the command
/// dispatcher run, the same code for both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerKey {
    Choose,
    NewFolder,
    Filter,
    Siblings,
    Hidden,
}

impl PickerKey {
    /// The picker key of a registry action, if it is one.
    pub fn of(action: gitpoulpi_app::keymap::Action) -> Option<Self> {
        use gitpoulpi_app::keymap::Action as A;
        Some(match action {
            A::FolderPickerChoose => Self::Choose,
            A::FolderPickerNewFolder => Self::NewFolder,
            A::FolderPickerFilter => Self::Filter,
            A::FolderPickerSiblings => Self::Siblings,
            A::FolderPickerHidden => Self::Hidden,
            _ => return None,
        })
    }
}

/// Runs `key` on the open picker; nothing when none is open.
pub fn run_key(key: PickerKey, window: &mut Window, cx: &mut App) {
    if let Some(picker) = current(cx) {
        picker.update(cx, |p, cx| p.run_key(key, window, cx));
    }
}

pub struct FolderPicker {
    spec: Spec,
    dir: PathBuf,
    listing: Option<FolderListing>,
    places: Vec<Place>,
    path_in: Entity<InputState>,
    filter_in: Entity<InputState>,
    new_in: Entity<InputState>,
    /// The new-folder field is open.
    new_folder: bool,
    /// The zone that had the keyboard when the new-folder field opened: Esc gives it back (the terminal UI's
    /// field leaves its `zone` alone).
    new_from: Option<Zone>,
    show_hidden: bool,
    /// The left tree lists the sub-folders of every level of the path, not only of the open folder.
    show_siblings: bool,
    /// What was listed of the folders above the open one (their sub-folders are the siblings) and of the
    /// folders the path field completes in.
    cache: HashMap<PathBuf, FolderListing>,
    asked: HashSet<PathBuf>,
    /// The left column's width once a drag or the keys set it.
    splitter: Option<f32>,
    /// The share of the pane row (per mille) the session file remembers, before a drag sets a width.
    restored: Option<u16>,
    dragging: bool,
    panes: Rc<Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    /// The path field was typed in since the last navigation: its dropdown shows.
    typing: bool,
    /// The highlighted completion.
    completion: Option<usize>,
    /// The highlighted row of the content pane.
    sel: Option<usize>,
    /// The folder just made: the next listing of the open folder highlights it (the terminal UI's rule).
    pending_select: Option<String>,
    left_sel: Option<usize>,
    message: Option<String>,
    on_choose: Option<Chosen>,
    left_focus: FocusHandle,
    content_focus: FocusHandle,
    content_scroll: UniformListScrollHandle,
    left_scroll: UniformListScrollHandle,
    reading: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl FolderPicker {
    fn new(
        spec: Spec,
        start: &str,
        on_choose: Chosen,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let dir = start_dir(start);
        // What the last picker left: the two toggles are remembered in the settings.
        let (cx_hidden, cx_siblings) = {
            let repos = &crate::prefs::PrefsStore::get(cx).common().repos;
            (repos.show_hidden, repos.show_siblings)
        };
        // The hint follows the language: a picker left open during a switch reads in the new one.
        let field =
            |hint: gitpoulpi_i18n::M, value: &str, window: &mut Window, cx: &mut Context<Self>| {
                let value = value.to_string();
                let input = cx.new(|cx| {
                    let mut s = InputState::new(window, cx).placeholder(hint.get());
                    if !value.is_empty() {
                        s.set_value(value, window, cx);
                    }
                    s
                });
                crate::hints::follow(&input, move || hint.get().to_string(), cx);
                input
            };
        let path_in = field(
            msg::folder_picker::PATH_HINT,
            &dir.display().to_string(),
            window,
            cx,
        );
        let filter_in = field(msg::folder_picker::FILTER_HINT, "", window, cx);
        let new_in = field(msg::folder_picker::NEW_FOLDER_HINT, "", window, cx);
        let subs = vec![
            cx.subscribe_in(
                &path_in,
                window,
                |this: &mut FolderPicker, _, ev: &InputEvent, window, cx| match ev {
                    // Enter takes the highlighted completion into the field, else goes to the typed folder.
                    InputEvent::PressEnter { .. } => match this.completion {
                        Some(ix) => this.accept_completion(ix, window, cx),
                        None => this.go_typed(window, cx),
                    },
                    InputEvent::Change => this.after_path_edit(cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &filter_in,
                window,
                // Enter is `IntoList`, bound on the field.
                |this: &mut FolderPicker, _, ev: &InputEvent, _, cx| {
                    if let InputEvent::Change = ev {
                        this.sel = None;
                        cx.notify();
                    }
                },
            ),
            cx.subscribe_in(
                &new_in,
                window,
                |this: &mut FolderPicker, _, ev: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { .. } = ev {
                        this.create_folder(window, cx);
                    }
                },
            ),
        ];
        let mut this = Self {
            spec,
            dir,
            listing: None,
            places: Vec::new(),
            path_in,
            filter_in,
            new_in,
            new_folder: false,
            new_from: None,
            show_hidden: cx_hidden,
            show_siblings: cx_siblings,
            cache: HashMap::new(),
            asked: HashSet::new(),
            splitter: SPLIT.with(Cell::get),
            restored: saved_permille(),
            dragging: false,
            panes: Rc::new(Cell::new(gpui_kit::Bounds::default())),
            typing: false,
            completion: None,
            sel: None,
            pending_select: None,
            left_sel: None,
            message: None,
            on_choose: Some(on_choose),
            left_focus: cx.focus_handle(),
            content_focus: cx.focus_handle(),
            content_scroll: UniformListScrollHandle::new(),
            left_scroll: UniformListScrollHandle::new(),
            reading: None,
            _subs: subs,
        };
        this.read_dir(cx);
        this.read_places(cx);
        this.want_ancestors(cx);
        this
    }

    // -- the siblings, the completion, the splitter -------------------------------------------------------

    /// What is known of `path`'s sub-folders.
    fn cached(&self, path: &Path) -> Option<&FolderListing> {
        if path == self.dir {
            return self.listing.as_ref();
        }
        self.cache.get(path)
    }

    /// Asks for the listing of `path` off the UI thread, once.
    fn want(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if self.cached(&path).is_some() || !self.asked.insert(path.clone()) {
            return;
        }
        cx.spawn(async move |this, cx| {
            let asked = path.clone();
            let listing = cx
                .background_executor()
                .spawn(async move { read_folder(&asked, FOLDER_LIMIT) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.cache.insert(path, listing);
                cx.notify();
            });
        })
        .detach();
    }

    /// With siblings shown, the levels above the open folder are listed too.
    fn want_ancestors(&mut self, cx: &mut Context<Self>) {
        if !self.show_siblings {
            return;
        }
        let missing: Vec<PathBuf> = self
            .dir
            .ancestors()
            .skip(1)
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        for path in missing {
            self.want(path, cx);
        }
    }

    fn toggle_siblings(&mut self, cx: &mut Context<Self>) {
        self.show_siblings = !self.show_siblings;
        let _ = crate::prefs::PrefsStore::set_setting(
            cx,
            "repos.show_siblings",
            &self.show_siblings.to_string(),
        );
        self.want_ancestors(cx);
        self.left_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.left_sel = None;
        cx.notify();
    }

    /// The path field was typed in: its dropdown follows, the folder it completes in is listed.
    fn after_path_edit(&mut self, cx: &mut Context<Self>) {
        self.typing = true;
        self.completion = None;
        let fragment =
            gitpoulpi_app::dir_picker::split_fragment(&self.dir, &self.path_in.read(cx).value());
        self.want(fragment.dir, cx);
        cx.notify();
    }

    /// The folders that could continue what was typed, best first.
    /// The hints of the path and filter fields, as drawn now (tests).
    pub fn field_hints(&self, cx: &App) -> [String; 2] {
        [&self.path_in, &self.filter_in]
            .map(|i| i.read(cx).presentation().placeholder().to_string())
    }

    pub fn completions(&self, cx: &App) -> Vec<DirEntryInfo> {
        if !self.typing {
            return Vec::new();
        }
        let fragment =
            gitpoulpi_app::dir_picker::split_fragment(&self.dir, &self.path_in.read(cx).value());
        match self.cached(&fragment.dir) {
            Some(listing) => {
                gitpoulpi_app::dir_picker::filter_entries(listing.dirs.clone(), &fragment.prefix)
                    .collect()
            }
            None => Vec::new(),
        }
    }

    /// The completion `index` goes into the field, with a separator: the next level completes from there.
    pub fn accept_completion(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(entry) = self.completions(cx).get(index).cloned() else {
            return;
        };
        let text = format!("{}{}", entry.path.display(), std::path::MAIN_SEPARATOR);
        self.path_in
            .update(cx, |i, cx| i.set_value(text, window, cx));
        let handle = self.path_in.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        self.after_path_edit(cx);
    }

    /// The left column's width now.
    fn left_width(&self) -> f32 {
        let total = self.panes.get().size.width.as_f32();
        self.splitter
            .or_else(|| {
                let share = self.restored?;
                (total > 0.0).then(|| self.clamp_left(total * f32::from(share) / 1000.0, total))
            })
            .unwrap_or(LEFT_W)
    }

    fn clamp_left(&self, want: f32, total: f32) -> f32 {
        let max = if total > 0.0 {
            (total - CONTENT_MIN).max(LEFT_MIN)
        } else {
            f32::MAX
        };
        want.clamp(LEFT_MIN, max)
    }

    /// Moves the splitter so the left column is `want` wide, kept inside the limits.
    fn set_left_width(&mut self, want: f32, cx: &mut Context<Self>) {
        let total = self.panes.get().size.width.as_f32();
        let width = self.clamp_left(want, total);
        self.splitter = Some(width);
        SPLIT.with(|s| s.set(Some(width)));
        if total > 0.0 {
            let share = (width * 1000.0 / total).round().max(1.0) as u16;
            self.restored = Some(share);
            save_permille(share);
        }
        cx.notify();
    }

    /// The pointer moved (the button held or not): a drag of the splitter follows it.
    fn drag_to(
        &mut self,
        at: gpui_kit::Point<gpui_kit::Pixels>,
        held: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.dragging {
            return;
        }
        if !held {
            self.dragging = false;
            return;
        }
        let area = self.panes.get();
        self.set_left_width((at.x - area.left()).as_f32(), cx);
    }

    /// The left column's current width (tests).
    pub fn left_column_width(&self) -> f32 {
        self.left_width()
    }

    /// Whether siblings are listed (tests).
    pub fn siblings_shown(&self) -> bool {
        self.show_siblings
    }

    /// The left tree's folder names, in order (tests).
    pub fn tree_names(&self) -> Vec<String> {
        self.left_rows()
            .into_iter()
            .filter_map(|r| match r {
                LeftRow::Tree { name, .. } => Some(name),
                _ => None,
            })
            .collect()
    }

    // -- reading ---------------------------------------------------------------------------------------

    /// Reads the shown folder off the UI thread; an answer for a folder since left is dropped.
    fn read_dir(&mut self, cx: &mut Context<Self>) {
        let dir = self.dir.clone();
        self.listing = None;
        self.reading = Some(cx.spawn(async move |this, cx| {
            let asked = dir.clone();
            let listing = cx
                .background_executor()
                .spawn(async move { read_folder(&asked, FOLDER_LIMIT) })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.dir == dir {
                    this.listing = Some(listing);
                    this.sel = None;
                    if let Some(name) = this.pending_select.take() {
                        let found = this.content_rows(cx).iter().position(|r| {
                            matches!(r, ContentRow::Dir(i)
                                if this.listing.as_ref().is_some_and(|l| l.dirs[*i].name == name))
                        });
                        if let Some(row) = found {
                            this.sel = Some(row);
                            this.content_scroll
                                .scroll_to_item(row, ScrollStrategy::Nearest);
                        }
                    }
                    this.cache.remove(&dir);
                    cx.notify();
                }
            });
        }));
        cx.notify();
    }

    fn read_places(&mut self, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        let clone_root = crate::prefs::PrefsStore::get(cx)
            .common()
            .repos
            .clone_root_or_default();
        let mut extra = Vec::new();
        if let Some(root) = clone_root {
            extra.push((msg::folder_picker::CLONE_FOLDER.get().to_string(), root));
        }
        cx.spawn(async move |this, cx| {
            let places = cx
                .background_executor()
                .spawn(async move { quick_places(home.as_deref(), &extra) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.places = places;
                cx.notify();
            });
        })
        .detach();
    }

    // -- the rows ------------------------------------------------------------------------------------------

    fn filter(&self, cx: &App) -> String {
        self.filter_in.read(cx).value().trim().to_lowercase()
    }

    fn content_rows(&self, cx: &App) -> Vec<ContentRow> {
        let mut rows = Vec::new();
        if let Some(parent) = gitpoulpi_app::dir_picker::parent_of(&self.dir) {
            rows.push(ContentRow::Parent(parent));
        }
        let Some(listing) = &self.listing else {
            return rows;
        };
        let filter = self.filter(cx);
        let matches = |name: &str| filter.is_empty() || name.to_lowercase().contains(&filter);
        for (i, d) in listing.dirs.iter().enumerate() {
            if (self.show_hidden || !d.is_hidden) && matches(&d.name) {
                rows.push(ContentRow::Dir(i));
            }
        }
        for (i, f) in listing.files.iter().enumerate() {
            if (self.show_hidden || !f.is_hidden) && matches(&f.name) {
                rows.push(ContentRow::File(i));
            }
        }
        rows
    }

    fn left_rows(&self) -> Vec<LeftRow> {
        let mut rows = vec![LeftRow::Heading(
            msg::folder_picker::HEADING_QUICK.get().to_string(),
        )];
        rows.extend((0..self.places.len()).map(LeftRow::Place));
        rows.push(LeftRow::Heading(
            msg::folder_picker::HEADING_FOLDERS.get().to_string(),
        ));
        let mut chain: Vec<PathBuf> = self
            .dir
            .ancestors()
            .filter(|p| !p.as_os_str().is_empty())
            .map(Path::to_path_buf)
            .collect();
        chain.reverse();
        if !chain.is_empty() {
            self.push_node(&mut rows, &chain, 0);
        }
        rows
    }

    /// The tree row of the path's entry `d`, then what hangs below it: the open folder's sub-folders, or, with
    /// siblings shown, every sub-folder of this level with the next path entry (and its own subtree) in its place.
    fn push_node(&self, rows: &mut Vec<LeftRow>, chain: &[PathBuf], d: usize) {
        let path = &chain[d];
        let depth = chain.len();
        let current = d + 1 == depth;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| path.display().to_string());
        rows.push(LeftRow::Tree {
            path: path.clone(),
            name,
            depth: d,
            current,
            is_repo: current && self.listing.as_ref().is_some_and(|l| l.is_repo),
        });
        if current {
            if let Some(listing) = &self.listing {
                for entry in listing
                    .dirs
                    .iter()
                    .filter(|e| self.show_hidden || !e.is_hidden)
                {
                    rows.push(Self::folder_row(entry, depth));
                }
            }
            return;
        }
        let next = &chain[d + 1];
        let level = if self.show_siblings {
            self.cached(path)
        } else {
            None
        };
        let Some(listing) = level else {
            return self.push_node(rows, chain, d + 1);
        };
        let mut placed = false;
        let mut shown = 0;
        for entry in &listing.dirs {
            if entry.path == *next
                || next
                    .file_name()
                    .is_some_and(|n| n.to_string_lossy() == entry.name)
            {
                self.push_node(rows, chain, d + 1);
                placed = true;
            } else if (self.show_hidden || !entry.is_hidden) && shown < SIBLING_CAP {
                shown += 1;
                rows.push(Self::folder_row(entry, d + 1));
            }
        }
        if !placed {
            self.push_node(rows, chain, d + 1);
        }
    }

    fn folder_row(entry: &DirEntryInfo, depth: usize) -> LeftRow {
        LeftRow::Tree {
            path: entry.path.clone(),
            name: entry.name.clone(),
            depth,
            current: false,
            is_repo: entry.is_repo,
        }
    }

    /// The folder (or file) a press of Select chooses: the highlighted row, else the folder shown.
    fn selection(&self, cx: &App) -> PathBuf {
        let rows = self.content_rows(cx);
        match self.sel.and_then(|i| rows.get(i)) {
            Some(ContentRow::Dir(i)) => self
                .listing
                .as_ref()
                .and_then(|l| l.dirs.get(*i))
                .map(|d| d.path.clone())
                .unwrap_or_else(|| self.dir.clone()),
            Some(ContentRow::File(i)) if self.spec.mode == Mode::File => self
                .listing
                .as_ref()
                .and_then(|l| l.files.get(*i))
                .map(|f| self.dir.join(&f.name))
                .unwrap_or_else(|| self.dir.clone()),
            Some(ContentRow::Parent(p)) => p.clone(),
            _ => self.dir.clone(),
        }
    }

    // -- navigation ----------------------------------------------------------------------------------------

    /// Shows `dir`: the path field follows, the filter clears.
    pub fn go(&mut self, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let dir = gitpoulpi_core::paths::strip_verbatim_prefix(&dir);
        self.dir = dir.clone();
        self.message = None;
        self.sel = None;
        self.left_sel = None;
        self.pending_select = None;
        let text = dir.display().to_string();
        // The terminal UI's pristine draft: all selected while the field has the keyboard, so the first key
        // typed replaces it.
        let focused = self.path_in.read(cx).focus_handle(cx).is_focused(window);
        self.path_in.update(cx, |i, cx| {
            i.set_value(text, window, cx);
            if focused {
                i.select_all(window, cx);
            }
        });
        self.filter_in
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.content_scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.typing = false;
        self.completion = None;
        self.read_dir(cx);
        self.want_ancestors(cx);
    }

    /// Enter on the path field (the terminal UI's `submit_path`): the folder shown is chosen (a file picker
    /// chooses a typed file of the listing instead), another typed folder is shown and the field keeps the
    /// keyboard, its whole text selected; a folder that cannot be read is gone to all the same, and the
    /// listing says why ("cannot open").
    fn go_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let typed = self.path_in.read(cx).value().trim().to_string();
        if typed.is_empty() {
            self.message = Some(msg::folder_picker::TYPE_PATH.get().to_string());
            return cx.notify();
        }
        let target = gitpoulpi_app::dir_picker::absolutize(&self.dir, &typed);
        if self.spec.mode == Mode::File {
            // No disk read: the listing is already here.
            let listed = target
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .filter(|_| target.parent() == Some(self.dir.as_path()))
                .is_some_and(|name| {
                    self.listing
                        .as_ref()
                        .is_some_and(|l| l.files.iter().any(|f| f.name == name))
                });
            if listed {
                return self.finish(target, window, cx);
            }
            if target == self.dir {
                return;
            }
        } else if target == self.dir {
            let dir = self.dir.clone();
            return self.finish(dir, window, cx);
        }
        self.go(target, window, cx);
    }

    pub fn go_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match gitpoulpi_app::dir_picker::parent_of(&self.dir) {
            Some(parent) => self.go(parent, window, cx),
            None => {
                self.message = Some(msg::folder_picker::TOP_OF_DRIVE.get().to_string());
                cx.notify();
            }
        }
    }

    /// Enter on a content row: a folder opens, a file (in file mode) is chosen.
    fn open_row(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.content_rows(cx);
        match rows.get(index) {
            Some(ContentRow::Parent(p)) => self.go(p.clone(), window, cx),
            Some(ContentRow::Dir(i)) => {
                if let Some(path) = self
                    .listing
                    .as_ref()
                    .and_then(|l| l.dirs.get(*i))
                    .map(|d| d.path.clone())
                {
                    self.go(path, window, cx);
                }
            }
            Some(ContentRow::File(_)) if self.spec.mode == Mode::File => {
                self.sel = Some(index);
                self.choose(window, cx);
            }
            _ => {}
        }
    }

    /// Select: hands the folder (or file) over and closes.
    pub fn choose(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.spec.mode == Mode::File {
            let rows = self.content_rows(cx);
            if !matches!(
                self.sel.and_then(|i| rows.get(i)),
                Some(ContentRow::File(_))
            ) {
                self.message = Some(msg::folder_picker::TYPE_PATH.get().to_string());
                return cx.notify();
            }
        }
        let path = self.selection(cx);
        self.finish(path, window, cx);
    }

    /// Hands `path` over and closes.
    fn finish(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let Some(done) = self.on_choose.take() else {
            return;
        };
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| done(path, window, cx));
    }

    // -- the zones (the terminal UI's `Zone`) ---------------------------------------------------------------

    /// The zone that has the keyboard; `None` on a button, a check box or the new-folder field.
    fn zone(&self, window: &Window, cx: &App) -> Option<Zone> {
        if self.path_in.read(cx).focus_handle(cx).is_focused(window) {
            Some(Zone::Path)
        } else if self.filter_in.read(cx).focus_handle(cx).is_focused(window) {
            Some(Zone::Filter)
        } else if self.left_focus.is_focused(window) {
            Some(Zone::Left)
        } else if self.content_focus.is_focused(window) {
            Some(Zone::Content)
        } else {
            None
        }
    }

    /// Gives `zone` the keyboard; the left column starts on the open folder's node.
    fn focus_zone(&mut self, zone: Zone, window: &mut Window, cx: &mut Context<Self>) {
        match zone {
            Zone::Path => {
                // The terminal UI's `focus(Zone::Path)`: the path not being typed is all selected.
                let typing = self.typing;
                self.path_in.update(cx, |i, cx| {
                    i.focus_handle(cx).focus(window, cx);
                    if !typing {
                        i.select_all(window, cx);
                    }
                });
            }
            Zone::Filter => self.focus_filter(window, cx),
            Zone::Left => {
                if self.left_sel.is_none() {
                    self.left_sel = self
                        .left_rows()
                        .iter()
                        .position(|r| matches!(r, LeftRow::Tree { current: true, .. }));
                    if let Some(at) = self.left_sel {
                        self.left_scroll.scroll_to_item(at, ScrollStrategy::Nearest);
                    }
                }
                self.left_focus.focus(window, cx);
            }
            Zone::Content => self.content_focus.focus(window, cx),
        }
        cx.notify();
    }

    /// `Tab` / `Shift+Tab`: path, filter, left column, folder list, round. The open new-folder field keeps
    /// the keyboard.
    fn cycle_zone(&mut self, forward: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_folder && self.new_in.read(cx).focus_handle(cx).is_focused(window) {
            return;
        }
        const ORDER: [Zone; 4] = [Zone::Path, Zone::Filter, Zone::Left, Zone::Content];
        let from = self.zone(window, cx).unwrap_or(Zone::Content);
        let at = ORDER.iter().position(|z| *z == from).unwrap_or(0);
        let next = if forward {
            (at + 1) % ORDER.len()
        } else {
            (at + ORDER.len() - 1) % ORDER.len()
        };
        self.focus_zone(ORDER[next], window, cx);
    }

    /// The number of rows of the folder list the cursor can be on: `..` and the folders, and the files in a
    /// file picker (they come last).
    fn selectable(&self, rows: &[ContentRow]) -> usize {
        rows.iter()
            .filter(|r| self.spec.mode == Mode::File || !matches!(r, ContentRow::File(_)))
            .count()
    }

    /// `Enter` / `Down` in the filter: the folder list gets the keyboard, on its first match (never `..`).
    /// When the filter matches nothing the cursor stays where it was; a match the cursor cannot be on (a file
    /// in a folder picker) leaves no row.
    /// The list's first real match (not the `..` row): where Down from the filter lands.
    fn first_match(&self, cx: &App) -> Option<usize> {
        let rows = self.content_rows(cx);
        let selectable = self.selectable(&rows);
        rows.iter()
            .position(|r| !matches!(r, ContentRow::Parent(_)))
            .filter(|i| *i < selectable)
    }

    fn enter_list(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_zone(Zone::Content, window, cx);
        let rows = self.content_rows(cx);
        let selectable = self.selectable(&rows);
        let first = rows
            .iter()
            .position(|r| !matches!(r, ContentRow::Parent(_)));
        if first.is_some() && selectable > 0 {
            self.sel = first.filter(|i| *i < selectable);
            if let Some(at) = self.sel {
                self.content_scroll
                    .scroll_to_item(at, ScrollStrategy::Nearest);
            }
        }
    }

    /// Empties the filter: every row again, none highlighted.
    fn clear_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_in
            .update(cx, |i, cx| i.set_value(String::new(), window, cx));
        self.sel = None;
        self.content_scroll.scroll_to_item(0, ScrollStrategy::Top);
        cx.notify();
    }

    /// `Esc`, in the terminal UI's order: the new-folder field closes; in the filter, a filter clears, an
    /// empty one leaves for the list; anywhere else a filter clears, then the path's dropdown closes; then the
    /// picker cancels.
    fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filtered = !self.filter_in.read(cx).value().is_empty();
        if self.new_folder {
            self.new_folder = false;
            self.message = None;
            // Back to the zone it was opened from, as it was (a path keeps its selection).
            match self.new_from.take().unwrap_or(Zone::Content) {
                Zone::Path => self.path_in.read(cx).focus_handle(cx).focus(window, cx),
                zone => self.focus_zone(zone, window, cx),
            }
            cx.notify();
        } else if self.zone(window, cx) == Some(Zone::Filter) {
            if filtered {
                self.clear_filter(window, cx);
            } else {
                self.focus_zone(Zone::Content, window, cx);
            }
        } else if filtered {
            self.clear_filter(window, cx);
        } else if self.typing && !self.completions(cx).is_empty() {
            self.typing = false;
            self.completion = None;
            cx.notify();
        } else {
            window.close_dialog(cx);
        }
    }

    fn toggle_hidden(&mut self, cx: &mut Context<Self>) {
        self.show_hidden = !self.show_hidden;
        let _ = crate::prefs::PrefsStore::set_setting(
            cx,
            "repos.show_hidden",
            &self.show_hidden.to_string(),
        );
        self.sel = None;
        cx.notify();
    }

    fn open_new_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.new_folder {
            self.new_from = self.zone(window, cx);
        }
        self.new_folder = true;
        let handle = self.new_in.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    fn create_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = self.new_in.read(cx).value().trim().to_string();
        if name.is_empty() {
            self.message = Some(msg::folder_picker::TYPE_NAME.get().to_string());
            return cx.notify();
        }
        // The Init dialog's name rules, as the terminal UI checks them.
        if let Some(reason) = gitpoulpi_app::init_form::folder_name_error(&name) {
            self.message = Some(reason);
            return cx.notify();
        }
        match std::fs::create_dir(self.dir.join(&name)) {
            Ok(()) => {
                self.new_folder = false;
                self.new_in
                    .update(cx, |i, cx| i.set_value(String::new(), window, cx));
                self.message = None;
                self.read_dir(cx);
                self.pending_select = Some(name);
                self.content_focus.focus(window, cx);
            }
            Err(e) => self.message = Some(msg::folder_picker::create_failed(e.to_string())),
        }
        cx.notify();
    }

    fn focus_filter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = self.filter_in.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    // -- keys ----------------------------------------------------------------------------------------------

    /// What a registry key of the picker does.
    pub fn run_key(&mut self, key: PickerKey, window: &mut Window, cx: &mut Context<Self>) {
        match key {
            PickerKey::Choose => self.choose(window, cx),
            PickerKey::NewFolder => self.open_new_folder(window, cx),
            PickerKey::Filter => self.focus_filter(window, cx),
            PickerKey::Siblings => self.toggle_siblings(cx),
            PickerKey::Hidden => self.toggle_hidden(cx),
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        use gitpoulpi_app::keymap::Ctx;
        let ks = &ev.keystroke;
        let action = crate::commands::keys::chord_of(ks).and_then(|chord| {
            gitpoulpi_app::keymap::current().action_exact(Ctx::FolderPicker, chord)
        });
        // The open "New folder" field takes every key (the terminal UI's rule): its own Enter and Esc.
        let naming = self.new_folder && self.new_in.read(cx).focus_handle(cx).is_focused(window);
        let action = action.filter(|_| !naming);
        let typing = self.path_in.read(cx).focus_handle(cx).is_focused(window)
            || self.filter_in.read(cx).focus_handle(cx).is_focused(window);
        match action.and_then(PickerKey::of) {
            // `/` is a character in a field.
            Some(PickerKey::Filter) if typing && ks.key == "/" => return,
            Some(key) => self.run_key(key, window, cx),
            None => {
                // `Esc` is `PickerEscape`, bound on the picker and its fields.
                if naming {
                    return;
                }
                if ks.modifiers.alt && ks.key == "up" {
                    self.go_up(window, cx);
                } else {
                    return;
                }
            }
        }
        cx.stop_propagation();
    }

    /// The keys of the content list and the left column; returns whether the key was taken.
    fn list_key(
        &mut self,
        left: bool,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt {
            return false;
        }
        let key = ks.key.as_str();
        if key == "backspace" || key == "left" {
            self.go_up(window, cx);
            return true;
        }
        if left {
            return self.left_key(key, window, cx);
        }
        // A folder picker's files are dimmed and never under the cursor, as in the terminal UI.
        let len = self.selectable(&self.content_rows(cx));
        let step = |cur: Option<usize>, delta: i64| -> Option<usize> {
            if len == 0 {
                return None;
            }
            let from = cur
                .map(|c| c as i64)
                .unwrap_or(if delta > 0 { -1 } else { len as i64 });
            Some((from + delta).clamp(0, len as i64 - 1) as usize)
        };
        let cur = self.sel;
        // Up on the list's first row (the `..` row, when it has one) goes back to the filter above it, its
        // text selected so typing replaces it.
        if !left && key == "up" && cur == Some(0) {
            self.filter_in.update(cx, |i, cx| {
                i.focus_handle(cx).focus(window, cx);
                i.select_all(window, cx);
            });
            cx.notify();
            return true;
        }
        let next = match key {
            "down" => step(cur, 1),
            "up" => step(cur, -1),
            "pagedown" => step(cur, 10),
            "pageup" => step(cur, -10),
            "home" => step(Some(0), -1),
            "end" => step(Some(len.saturating_sub(1)), 1),
            "enter" => {
                if let Some(i) = self.sel {
                    self.open_row(i, window, cx);
                } else {
                    self.choose(window, cx);
                }
                return true;
            }
            // Right goes into the highlighted folder (or up from `..`), never chooses.
            "right" => {
                let rows = self.content_rows(cx);
                if let Some(i) = self
                    .sel
                    .filter(|i| !matches!(rows.get(*i), Some(ContentRow::File(_))))
                {
                    self.open_row(i, window, cx);
                }
                return true;
            }
            _ => return false,
        };
        self.sel = next;
        if let Some(n) = next {
            self.content_scroll
                .scroll_to_item(n, ScrollStrategy::Nearest);
        }
        cx.notify();
        true
    }

    /// The left column's keys (the terminal UI's `left_key`): the cursor walks the places and the tree, never
    /// a heading; Enter and Right open the row and keep the keyboard here.
    fn left_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let rows = self.left_rows();
        let selectable: Vec<usize> = (0..rows.len())
            .filter(|&i| !matches!(rows[i], LeftRow::Heading(_)))
            .collect();
        let at = self
            .left_sel
            .and_then(|s| selectable.iter().position(|&i| i == s));
        let step = |delta: isize| -> Option<usize> {
            let last = selectable.len().checked_sub(1)? as isize;
            let from = at.map_or(-1, |a| a as isize);
            Some(selectable[(from + delta).clamp(0, last) as usize])
        };
        let next = match key {
            "down" => step(1),
            "up" => step(-1),
            "pagedown" => step(10),
            "pageup" => step(-10),
            "home" => selectable.first().copied(),
            "end" => selectable.last().copied(),
            "enter" | "right" => {
                self.open_left(window, cx);
                return true;
            }
            _ => return false,
        };
        self.left_sel = next;
        if let Some(n) = next {
            self.left_scroll.scroll_to_item(n, ScrollStrategy::Nearest);
        }
        cx.notify();
        true
    }

    fn open_left(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.left_rows();
        let target = match self.left_sel.and_then(|i| rows.get(i)) {
            Some(LeftRow::Place(i)) => self.places.get(*i).map(|p| p.path.clone()),
            Some(LeftRow::Tree { path, .. }) => Some(path.clone()),
            _ => None,
        };
        if let Some(path) = target {
            self.go(path, window, cx);
            // The terminal UI: the keyboard stays in the column, on the open folder's node.
            self.focus_zone(Zone::Left, window, cx);
        }
    }

    // -- tests -----------------------------------------------------------------------------------------------

    /// The folder shown.
    /// What the picker asks: its title and the confirming button.
    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Whether the listing of the shown folder has arrived.
    pub fn loaded(&self) -> bool {
        self.listing.is_some()
    }

    /// The names in the content pane, in order (`..` first).
    pub fn names(&self, cx: &App) -> Vec<String> {
        let Some(listing) = &self.listing else {
            return Vec::new();
        };
        self.content_rows(cx)
            .iter()
            .map(|r| match r {
                ContentRow::Parent(_) => "..".to_string(),
                ContentRow::Dir(i) => listing.dirs[*i].name.clone(),
                ContentRow::File(i) => listing.files[*i].name.clone(),
            })
            .collect()
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    pub fn set_path(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = text.to_string();
        self.path_in
            .update(cx, |i, cx| i.set_value(text, window, cx));
    }

    /// What the path field holds (tests).
    pub fn path_text(&self, cx: &App) -> String {
        self.path_in.read(cx).value().to_string()
    }

    /// The part of the path field's text that is selected (tests).
    pub fn path_selection(&self, cx: &App) -> String {
        let input = self.path_in.read(cx);
        let range = input.selected_range();
        input
            .value()
            .get(range)
            .map(str::to_string)
            .unwrap_or_default()
    }

    /// What the folder list says instead of rows when the folder shown cannot be read (tests).
    pub fn listing_note(&self) -> Option<String> {
        let error = self.listing.as_ref()?.error.clone()?;
        Some(msg::folder_picker::cannot_open(error))
    }

    /// The left column's row the cursor is on: a place's or a folder's name, or a heading's text (tests).
    pub fn left_selected(&self) -> Option<String> {
        let rows = self.left_rows();
        Some(match rows.get(self.left_sel?)? {
            LeftRow::Heading(text) => text.clone(),
            LeftRow::Place(i) => self.places.get(*i)?.label.clone(),
            LeftRow::Tree { name, .. } => name.clone(),
        })
    }

    /// The row of the folder list the cursor is on.
    pub fn selected_row(&self) -> Option<usize> {
        self.sel
    }

    /// Whether the folder list has the keyboard.
    pub fn list_has_keyboard(&self, window: &Window) -> bool {
        self.content_focus.is_focused(window)
    }

    /// Which zone has the keyboard (tests): `path`, `filter`, `new`, `left`, `content`, or `None`.
    pub fn focused_zone(&self, window: &Window, cx: &App) -> Option<&'static str> {
        let focused = |i: &Entity<InputState>| i.read(cx).focus_handle(cx).is_focused(window);
        if focused(&self.path_in) {
            Some("path")
        } else if focused(&self.filter_in) {
            Some("filter")
        } else if focused(&self.new_in) {
            Some("new")
        } else if self.left_focus.is_focused(window) {
            Some("left")
        } else if self.content_focus.is_focused(window) {
            Some("content")
        } else {
            None
        }
    }

    /// What the filter field holds (tests).
    pub fn filter_text(&self, cx: &App) -> String {
        self.filter_in.read(cx).value().to_string()
    }

    pub fn hidden_shown(&self) -> bool {
        self.show_hidden
    }

    pub fn places(&self) -> &[Place] {
        &self.places
    }
}

/// The folder the picker opens on: the one typed (or its nearest existing parent), else home, else `/`.
fn start_dir(start: &str) -> PathBuf {
    let typed = crate::daemon::repo_make::expand_home(start.trim());
    let mut at = typed.as_path();
    loop {
        if !at.as_os_str().is_empty() && at.is_absolute() && at.is_dir() {
            return gitpoulpi_core::paths::strip_verbatim_prefix(at);
        }
        match at.parent() {
            Some(p) if p != at => at = p,
            _ => break,
        }
    }
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(std::path::MAIN_SEPARATOR_STR))
}

impl Focusable for FolderPicker {
    fn focus_handle(&self, _cx: &App) -> FocusHandle {
        self.content_focus.clone()
    }
}

impl Render for FolderPicker {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let rows = self.content_rows(cx);
        let left = self.left_rows();
        let content_focused = self.content_focus.is_focused(window);
        let left_focused = self.left_focus.is_focused(window);
        let listing = self.listing.clone();
        let selection = self.selection(cx);
        let is_repo = self.sel.is_none() && listing.as_ref().is_some_and(|l| l.is_repo)
            || matches!(
                self.sel.and_then(|i| rows.get(i)),
                Some(ContentRow::Dir(i)) if listing.as_ref().is_some_and(|l| l.dirs[*i].is_repo)
            );

        // -- the left column ---------------------------------------------------------------------------
        let places = self.places.clone();
        let left_list = {
            let (left, skin, me, dir, sel) = (
                left.clone(),
                skin.clone(),
                me.clone(),
                self.dir.clone(),
                self.left_sel,
            );
            uniform_list("picker-left", left.len(), move |range, _w, _c| {
                range
                    .map(|ix| match &left[ix] {
                        LeftRow::Heading(text) => div()
                            .id(("pl-head", ix))
                            .h(zpx(ROW_H))
                            .px_2()
                            .flex()
                            .items_center()
                            .text_xs()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(skin.muted)
                            .child(text.clone())
                            .into_any_element(),
                        LeftRow::Place(i) => {
                            let place = places[*i].clone();
                            let me = me.clone();
                            let path = place.path.clone();
                            div()
                                .id(("pl-place", ix))
                                .h(zpx(ROW_H))
                                .px_3()
                                .flex()
                                .items_center()
                                .text_sm()
                                .truncate()
                                .text_color(skin.text)
                                .cursor_pointer()
                                .when(sel == Some(ix) && left_focused, |d| d.bg(skin.selection))
                                .when(dir == path, |d| d.bg(skin.hover))
                                .hover(|d| d.bg(skin.hover))
                                .child(place.label)
                                .on_click(move |_, window, cx| {
                                    let path = path.clone();
                                    let _ = me.update(cx, |this, cx| this.go(path, window, cx));
                                })
                                .into_any_element()
                        }
                        LeftRow::Tree {
                            path,
                            name,
                            depth,
                            current,
                            is_repo,
                        } => {
                            let me = me.clone();
                            let path = path.clone();
                            div()
                                .id(("pl-tree", ix))
                                .h(zpx(ROW_H))
                                .pl(zpx(8.0 + 10.0 * (*depth as f32).min(10.0)))
                                .pr_2()
                                .flex()
                                .items_center()
                                .text_sm()
                                .truncate()
                                .text_color(if *is_repo { skin.local } else { skin.text })
                                .cursor_pointer()
                                .when(sel == Some(ix) && left_focused, |d| d.bg(skin.selection))
                                .when(*current, |d| {
                                    d.bg(skin.hover).font_weight(gpui_kit::FontWeight::BOLD)
                                })
                                .hover(|d| d.bg(skin.hover))
                                .child(name.clone())
                                .on_click(move |_, window, cx| {
                                    let path = path.clone();
                                    let _ = me.update(cx, |this, cx| this.go(path, window, cx));
                                })
                                .into_any_element()
                        }
                    })
                    .collect()
            })
            .track_scroll(&self.left_scroll)
            .h_full()
        };

        // -- the content pane --------------------------------------------------------------------------
        let content: gpui_kit::AnyElement = match &listing {
            None => div()
                .p_2()
                .text_sm()
                .text_color(skin.muted)
                .child(msg::folder_picker::LOADING.get().to_string())
                .into_any_element(),
            Some(l) if l.error.is_some() => div()
                .p_2()
                .text_sm()
                .text_color(skin.danger)
                .child(msg::folder_picker::cannot_open(
                    l.error.clone().unwrap_or_default(),
                ))
                .into_any_element(),
            Some(l) => {
                let (rows, l, skin, me, sel, mode) = (
                    rows.clone(),
                    l.clone(),
                    skin.clone(),
                    me.clone(),
                    self.sel,
                    self.spec.mode,
                );
                uniform_list("picker-content", rows.len(), move |range, _w, _c| {
                    range
                        .map(|ix| {
                            let (name, dim, repo, folder) = match &rows[ix] {
                                ContentRow::Parent(_) => ("..".to_string(), false, false, true),
                                ContentRow::Dir(i) => {
                                    let d = &l.dirs[*i];
                                    (format!("{}/", d.name), d.is_hidden, d.is_repo, true)
                                }
                                ContentRow::File(i) => {
                                    let f = &l.files[*i];
                                    (
                                        f.name.clone(),
                                        mode == Mode::Folder || f.is_hidden,
                                        false,
                                        false,
                                    )
                                }
                            };
                            let me = me.clone();
                            h_flex()
                                .id(("pc-row", ix))
                                .debug_selector(move || format!("picker-row-{ix}"))
                                .h(zpx(ROW_H))
                                .px_2()
                                .gap_2()
                                .items_center()
                                .text_sm()
                                .cursor_pointer()
                                .text_color(if dim { skin.muted } else { skin.text })
                                .when(sel == Some(ix) && content_focused, |d| d.bg(skin.selection))
                                .when(sel == Some(ix) && !content_focused, |d| d.bg(skin.hover))
                                .hover(|d| d.bg(skin.hover))
                                .child(div().flex_1().min_w_0().truncate().child(name))
                                .when(repo, |d| {
                                    d.child(
                                        div()
                                            .flex_none()
                                            .text_xs()
                                            .text_color(skin.local)
                                            .child(msg::folder_picker::REPO_TAG.get().to_string()),
                                    )
                                })
                                .on_click(move |ev, window, cx| {
                                    let double = ev.click_count() >= 2;
                                    let _ = me.update(cx, |this, cx| {
                                        this.sel = Some(ix);
                                        this.content_focus.focus(window, cx);
                                        if double && (folder || mode == Mode::File) {
                                            this.open_row(ix, window, cx);
                                        }
                                        cx.notify();
                                    });
                                })
                                .into_any_element()
                        })
                        .collect()
                })
                .track_scroll(&self.content_scroll)
                .h_full()
                .into_any_element()
            }
        };

        // -- the footer --------------------------------------------------------------------------------
        let km = gitpoulpi_app::keymap::current();
        use gitpoulpi_app::keymap::Action as A;
        let pairs: Vec<(String, String)> = vec![
            (
                "Tab".into(),
                msg::folder_picker::HINT_ZONES.get().to_string(),
            ),
            ("Enter".into(), msg::dialog::HINT_OPEN.get().to_string()),
            (
                km.shown(A::FolderPickerFilter).to_string(),
                msg::folder_picker::HINT_FILTER.get().to_string(),
            ),
            (
                "Backspace/Alt+Up".into(),
                msg::folder_picker::HINT_UP.get().to_string(),
            ),
            (
                km.shown(A::FolderPickerChoose).to_string(),
                msg::folder_picker::HINT_SELECT.get().to_string(),
            ),
            (
                km.shown(A::FolderPickerNewFolder).to_string(),
                msg::folder_picker::HINT_NEW_FOLDER.get().to_string(),
            ),
            (
                km.shown(A::FolderPickerHidden).to_string(),
                msg::folder_picker::HINT_HIDDEN.get().to_string(),
            ),
            (
                km.shown(A::FolderPickerSiblings).to_string(),
                msg::folder_picker::HINT_SIBLINGS.get().to_string(),
            ),
        ];
        let hint = pairs
            .into_iter()
            .map(|(k, what)| format!("{k} {what}"))
            .collect::<Vec<_>>()
            .join(" \u{00b7} ");
        let (me_up, me_hidden, me_new, me_ok, me_siblings) =
            (me.clone(), me.clone(), me.clone(), me.clone(), me.clone());
        let at_top = gitpoulpi_app::dir_picker::parent_of(&self.dir).is_none();
        let status_line = match &self.message {
            Some(m) => (m.clone(), true),
            None => (String::new(), false),
        };
        let comps = self.completions(cx);
        let dropdown = (!comps.is_empty()).then(|| {
            let selected = self.completion;
            let from = selected.unwrap_or(0).saturating_sub(DROPDOWN_ROWS - 1);
            let mut list = v_flex()
                .id("picker-completions")
                .debug_selector(|| "picker-completions".into())
                .ml(zpx(40.0))
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border);
            for (ix, entry) in comps.iter().enumerate().skip(from).take(DROPDOWN_ROWS) {
                let me = me.clone();
                list = list.child(
                    div()
                        .id(("picker-completion", ix))
                        .debug_selector(move || format!("picker-completion-{ix}"))
                        .px_2()
                        .h(zpx(22.0))
                        .flex()
                        .items_center()
                        .text_sm()
                        .text_color(if entry.is_repo { skin.local } else { skin.text })
                        .cursor_pointer()
                        .when(selected == Some(ix), |d| d.bg(skin.selection))
                        .hover(|d| d.bg(skin.hover))
                        .child(format!("{}{}", entry.name, std::path::MAIN_SEPARATOR))
                        .on_click(move |_, window, cx| {
                            let _ =
                                me.update(cx, |this, cx| this.accept_completion(ix, window, cx));
                        }),
                );
            }
            list
        });
        v_flex()
            .key_context("GpFolderPicker")
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
            .w_full()
            .fills_frame()
            .p_3()
            .gap_2()
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .on_action(cx.listener(|this, _: &PathDown, window, cx| {
                let found = this.completions(cx).len();
                if found == 0 {
                    return this.content_focus.focus(window, cx);
                }
                this.completion = match this.completion {
                    None => Some(0),
                    Some(i) if i + 1 < found => Some(i + 1),
                    // Off the end, back to the field.
                    Some(_) => None,
                };
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PathUp, _, cx| {
                let found = this.completions(cx).len();
                if found == 0 {
                    return;
                }
                this.completion = match this.completion {
                    None => Some(found - 1),
                    Some(0) => None,
                    Some(i) => Some(i - 1),
                };
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &PathTab, window, cx| {
                let found = this.completions(cx).len();
                if this.typing && (this.completion.is_some() || found == 1) {
                    this.accept_completion(this.completion.unwrap_or(0), window, cx);
                } else {
                    this.cycle_zone(true, window, cx);
                }
            }))
            .on_action(
                cx.listener(|this, _: &ZoneNext, window, cx| this.cycle_zone(true, window, cx)),
            )
            .on_action(
                cx.listener(|this, _: &ZonePrev, window, cx| this.cycle_zone(false, window, cx)),
            )
            .on_action(cx.listener(|this, _: &IntoList, window, cx| this.enter_list(window, cx)))
            .on_action(cx.listener(|this, _: &FilterDown, window, cx| {
                if this.first_match(cx).is_some() {
                    this.enter_list(window, cx)
                }
            }))
            .on_action(
                cx.listener(|this, _: &FilterUp, window, cx| {
                    this.focus_zone(Zone::Path, window, cx)
                }),
            )
            .on_action(cx.listener(|this, _: &PickerEscape, window, cx| this.escape(window, cx)))
            .on_action(cx.listener(|this, _: &SplitLeft, _, cx| {
                this.set_left_width(this.left_width() - SPLIT_STEP, cx)
            }))
            .on_action(cx.listener(|this, _: &SplitRight, _, cx| {
                this.set_left_width(this.left_width() + SPLIT_STEP, cx)
            }))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                if this.path_in.read(cx).focus_handle(cx).is_focused(window)
                    || this.new_in.read(cx).focus_handle(cx).is_focused(window)
                {
                    // The field's own Enter does it (`InputEvent::PressEnter`): the new-folder field's
                    // makes the folder and chooses nothing, as in the terminal UI.
                } else if this.left_focus.is_focused(window) {
                    this.open_left(window, cx);
                } else if let Some(i) = this.sel {
                    this.open_row(i, window, cx);
                } else {
                    this.choose(window, cx);
                }
            }))
            // The terminal UI's dialog title (`dialog_kit::panel`): bold.
            .child(
                h_flex().pr(zpx(32.0)).child(
                    crate::weight::set(div(), "picker-title", true)
                        .min_w_0()
                        .truncate()
                        .text_base()
                        .child(self.spec.title.clone()),
                ),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div().debug_selector(|| "picker-up".into()).child(
                            div()
                                .child(
                                    Button::new("picker-up")
                                        .small()
                                        .label("\u{2191}")
                                        .tooltip(msg::folder_picker::UP_ONE_LEVEL.get())
                                        .disabled(at_top)
                                        .on_click(move |_, window, cx| {
                                            let _ =
                                                me_up.update(cx, |this, cx| this.go_up(window, cx));
                                        }),
                                )
                                .nav_spot(),
                        ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .debug_selector(|| "picker-path".into())
                            .key_context("GpPathBox")
                            .child(
                                div()
                                    .child(Input::new(&self.path_in).cleanable(true))
                                    .nav_spot(),
                            ),
                    ),
            )
            .children(dropdown)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div().debug_selector(|| "picker-hidden".into()).child(
                            div()
                                .child(
                                    Checkbox::new("picker-hidden")
                                        .label(msg::folder_picker::SHOW_HIDDEN.get().to_string())
                                        .checked(self.show_hidden)
                                        .on_click(move |_, _, cx| {
                                            let _ = me_hidden
                                                .update(cx, |this, cx| this.toggle_hidden(cx));
                                        }),
                                )
                                .nav_spot(),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "picker-siblings".into()).child(
                            div()
                                .child(
                                    Checkbox::new("picker-siblings")
                                        .label(msg::folder_picker::SHOW_SIBLINGS.get().to_string())
                                        .checked(self.show_siblings)
                                        .on_click(move |_, _, cx| {
                                            let _ = me_siblings
                                                .update(cx, |this, cx| this.toggle_siblings(cx));
                                        }),
                                )
                                .nav_spot(),
                        ),
                    )
                    .child(div().flex_1())
                    .when(self.new_folder, |d| {
                        d.child(
                            div()
                                .w(zpx(200.0))
                                .debug_selector(|| "picker-new-field".into())
                                .child(div().child(Input::new(&self.new_in)).nav_spot()),
                        )
                    })
                    .when(!self.new_folder, |d| {
                        d.child(
                            div()
                                .child(
                                    Button::new("picker-new")
                                        .small()
                                        .label(msg::folder_picker::NEW_FOLDER_BUTTON.get())
                                        .on_click(move |_, window, cx| {
                                            let _ = me_new.update(cx, |this, cx| {
                                                this.open_new_folder(window, cx)
                                            });
                                        }),
                                )
                                .nav_spot(),
                        )
                    })
                    .child(
                        div()
                            .w(zpx(160.0))
                            .debug_selector(|| "picker-filter".into())
                            .key_context("GpFilterBox")
                            .child(
                                div()
                                    .child(Input::new(&self.filter_in).cleanable(true))
                                    .nav_spot(),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .debug_selector(|| "picker-panes".into())
                    .relative()
                    .frame_body(zpx(panes_height(window.viewport_size().height.as_f32())))
                    .child(
                        gpui_kit::canvas(
                            {
                                let panes = self.panes.clone();
                                move |b, _, _| panes.set(b)
                            },
                            {
                                let me = me.clone();
                                move |_, _, window, _| {
                                    // Window-level, so a drag keeps following the pointer past the pane row.
                                    let me = me.clone();
                                    window.on_mouse_event(
                                        move |e: &gpui_kit::MouseMoveEvent, phase, _, cx| {
                                            if phase.bubble() {
                                                let _ = me.update(cx, |p, cx| {
                                                    p.drag_to(
                                                        e.position,
                                                        e.pressed_button.is_some(),
                                                        cx,
                                                    )
                                                });
                                            }
                                        },
                                    );
                                }
                            },
                        )
                        .absolute()
                        .size_full(),
                    )
                    .child(
                        div()
                            .id("picker-left-list")
                            .debug_selector(|| "picker-left-list".into())
                            .track_focus(&self.left_focus)
                            // One badge for the list, as the terminal's: a press focuses it, it picks no row.
                            .nav_spot_press({
                                let list = self.left_focus.clone();
                                std::rc::Rc::new(move |window, cx| list.focus(window, cx))
                            })
                            .tab_stop(true)
                            .on_key_down(cx.listener(|this, ev, window, cx| {
                                if this.list_key(true, ev, window, cx) {
                                    cx.stop_propagation();
                                }
                            }))
                            .w(zpx(self.left_width()))
                            .h_full()
                            .flex_none()
                            .border_1()
                            .border_color(skin.border)
                            .overflow_hidden()
                            .child(left_list),
                    )
                    .child(
                        crate::util::splitter::grip(
                            "picker-splitter",
                            crate::util::splitter::Line::Vertical,
                            self.dragging,
                            None,
                            &skin,
                        )
                        .on_mouse_down(
                            gpui_kit::MouseButton::Left,
                            cx.listener(|this, ev: &gpui_kit::MouseDownEvent, _, cx| {
                                cx.stop_propagation();
                                if ev.click_count >= 2 {
                                    // A second press: back to the default width.
                                    this.splitter = None;
                                    this.restored = None;
                                    SPLIT.with(|s| s.set(None));
                                    save_permille(0);
                                } else {
                                    this.dragging = true;
                                }
                                cx.notify();
                            }),
                        ),
                    )
                    .child(
                        div()
                            .id("picker-content-list")
                            .debug_selector(|| "picker-content-list".into())
                            .track_focus(&self.content_focus)
                            .nav_spot_press({
                                let list = self.content_focus.clone();
                                std::rc::Rc::new(move |window, cx| list.focus(window, cx))
                            })
                            .tab_stop(true)
                            .on_key_down(cx.listener(|this, ev, window, cx| {
                                if this.list_key(false, ev, window, cx) {
                                    cx.stop_propagation();
                                }
                            }))
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .border_1()
                            .border_color(skin.border)
                            .overflow_hidden()
                            .child(
                                v_flex()
                                    .size_full()
                                    // The terminal UI's header row: "Name" bold on the left, the
                                    // counts plain on the right.
                                    .child(
                                        h_flex()
                                            .h(zpx(ROW_H))
                                            .px_2()
                                            .gap_2()
                                            .justify_between()
                                            .items_center()
                                            .text_xs()
                                            .text_color(skin.muted)
                                            .child(
                                                crate::weight::set(
                                                    div(),
                                                    "folder-picker-name-head",
                                                    true,
                                                )
                                                .flex_none()
                                                .child(msg::folder_picker::NAME.get()),
                                            )
                                            .children(listing.as_ref().map(|l| {
                                                div().min_w_0().truncate().child(
                                                    msg::folder_picker::summary(
                                                        msg::folder_picker::folders(
                                                            l.dirs.len() as u64
                                                        ),
                                                        msg::folder_picker::files(
                                                            l.files.len() as u64
                                                        ),
                                                    ),
                                                )
                                            })),
                                    )
                                    .child(div().flex_1().min_h_0().child(content)),
                            ),
                    ),
            )
            .child(
                h_flex()
                    .id("picker-selected")
                    .debug_selector(|| "picker-selected".into())
                    .h(zpx(18.0))
                    .gap_2()
                    .text_xs()
                    .child(
                        div()
                            .text_color(skin.muted)
                            .child(msg::folder_picker::SELECTED.get().to_string()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_color(skin.text)
                            .child(selection.display().to_string()),
                    )
                    .when(is_repo, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .text_color(skin.local)
                                .child(msg::folder_picker::REPO_TAG.get().to_string()),
                        )
                    }),
            )
            .child(
                div()
                    .id("picker-message")
                    .h(zpx(18.0))
                    .text_xs()
                    .text_color(if status_line.1 {
                        skin.danger
                    } else {
                        skin.muted
                    })
                    .child(status_line.0),
            )
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .id("picker-hints")
                            .debug_selector(|| "picker-hints".into())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(hint),
                    )
                    .child(
                        div().debug_selector(|| "picker-cancel".into()).child(
                            div()
                                .child(
                                    Button::new("picker-cancel")
                                        .small()
                                        .label(msg::dialog::CANCEL.get())
                                        .on_click(|_, window, cx| window.close_dialog(cx)),
                                )
                                .nav_spot(),
                        ),
                    )
                    .child(
                        div().debug_selector(|| "picker-choose".into()).child(
                            div()
                                .child(
                                    Button::new("picker-choose")
                                        .small()
                                        .primary()
                                        .label(self.spec.confirm.clone())
                                        .on_click(move |_, window, cx| {
                                            let _ = me_ok
                                                .update(cx, |this, cx| this.choose(window, cx));
                                        }),
                                )
                                .nav_spot(),
                        ),
                    ),
            )
    }
}

/// The panes' height in pixels at zoom 1 for a window `view_h` tall: the terminal UI's picker is as tall
/// as the window leaves (two rows short of it) up to 32 rows (`picker_rect`); the rest of the dialog (its
/// title, the path, the options, the selected line and the keys) takes about `CHROME` of it.
fn panes_height(view_h: f32) -> f32 {
    const CELL_H: f32 = 18.0;
    const CHROME: f32 = 80.0;
    let zoom = crate::zoom::zpx(1.0).as_f32();
    let total = (view_h / zoom - 2.0 * CELL_H).min(32.0 * CELL_H);
    (total - CHROME).max(ROW_H * 6.0)
}

/// Opens the picker on `start`; `on_choose` runs with the chosen path once the dialog is gone.
pub fn open(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    start: &str,
    on_choose: impl FnOnce(PathBuf, &mut Window, &mut App) + 'static,
) -> Entity<FolderPicker> {
    let view = cx.new(|cx| FolderPicker::new(spec, start, Box::new(on_choose), window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            // Centred, as the terminal UI's picker (`picker_rect`).
            .centered()
            .w(zpx(860.0))
            .p_0()
            .framed(
                crate::movable::Frame::resizable("folder_picker", 44, 12).centered(),
                view.clone(),
                window,
                cx,
            )
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}
