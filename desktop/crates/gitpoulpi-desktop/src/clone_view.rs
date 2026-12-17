//! The Clone dialog, the terminal UI's one dialog: the sources on the left (`CLONE FROM`: "Clone with URL"
//! and one entry per connected hosting account), the right pane with the destination folder, the URL field
//! (or, for an account, the repository search and its list grouped by owner), the folder name and its
//! full-path preview, the options (shallow, sparse checkout and its directories), the footer with the keys
//! and the two buttons. Every rule (validation, the plan, the destination probe, the destination-exists
//! question) is the terminal UI's: `gitpoulpi_app::clone_form`, `gitpoulpi_link::clone_dest`.
//!
//! Keyboard: `Tab` walks the parts (sources, folder, Browse, URL or search and list, name, the two boxes,
//! Clone, Cancel); `Up` / `Down` / `Home` / `End` (and `j` / `k`) in the sources and in the list; `Enter`
//! chooses a repository, then clones; `Ctrl+B` browses, `Alt+S` goes to the sources, `Ctrl+U` clears the
//! field, `Esc` cancels (or goes back from the destination question).

use crate::check::Checkbox;
use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::{FrameFill as _, Movable as _};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use gitpoulpi_config::Integration;
use gitpoulpi_core::domain::CloneOptions;
use gitpoulpi_hosting::HostedProject;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::clone_dest::{DestKind, Probe};
use gitpoulpi_link::clone_sources::{hosted_sources, start_source_index, HostedSource};
use gitpoulpi_link::hosting_task::{
    start_projects, ClientFactory, ListPhase, ProjectsReceiver, ProjectsState,
};
use gpui_kit::base::actions::{Cancel, Confirm};

gpui_kit::actions!(gp_clone, [CloneEscape]);

/// `Esc` in one of the dialog's fields cancels it (or goes back from the destination question).
pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("escape", CloneEscape, Some("GpClone")),
        gpui_kit::KeyBinding::new("escape", CloneEscape, Some("GpClone > Input")),
    ]);
}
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
    SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    UniformListScrollHandle, WeakEntity, Window,
};

use crate::app::tabs::Shell;
use crate::theme::Skin;
use crate::zoom::zpx;

/// How long the highlight rests on a source before its repository list is asked for (walking past three
/// sources asks for none of them).
const SOURCE_REST: Duration = Duration::from_millis(300);

const ROW_H: f32 = 24.0;

/// The dialog that is open, for the tests and the keys.
struct Open(WeakEntity<CloneView>);
impl Global for Open {}

/// The open Clone dialog, if any.
pub fn current(cx: &App) -> Option<Entity<CloneView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// What the destination-exists question was opened for.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Ask {
    kind: DestKind,
    /// 0 = the main button, 1 = Back.
    focus: usize,
}

/// A row of the repository list: an owner's header, or the `n`-th repository of the flattened list.
#[derive(Debug, Clone, PartialEq, Eq)]
enum ListRow {
    Header { owner: String, count: usize },
    Repo(usize),
}

struct Group<'a> {
    owner: String,
    repos: Vec<&'a HostedProject>,
}

/// The projects matching `search`, one group per owner: the connected user's own first, the others
/// alphabetically; repositories alphabetical inside (the terminal UI's `clone_dialog::groups`).
fn group<'a>(list: &'a [HostedProject], search: &str, login: Option<&str>) -> Vec<Group<'a>> {
    let mut groups: Vec<Group<'a>> = Vec::new();
    for project in list.iter().filter(|p| p.matches(search)) {
        let owner = project.owner();
        match groups
            .iter_mut()
            .find(|g| g.owner.eq_ignore_ascii_case(owner))
        {
            Some(g) => g.repos.push(project),
            None => groups.push(Group {
                owner: owner.to_string(),
                repos: vec![project],
            }),
        }
    }
    let own = |g: &Group| login.is_some_and(|l| g.owner.eq_ignore_ascii_case(l));
    groups.sort_by_cached_key(|g| (!own(g), g.owner.to_lowercase()));
    for g in &mut groups {
        g.repos
            .sort_by_cached_key(|p| (p.name.to_lowercase(), p.full_name.to_lowercase()));
    }
    groups
}

fn rows_of(groups: &[Group<'_>]) -> Vec<ListRow> {
    let mut rows = Vec::new();
    let mut index = 0;
    for g in groups {
        rows.push(ListRow::Header {
            owner: g.owner.clone(),
            count: g.repos.len(),
        });
        for _ in &g.repos {
            rows.push(ListRow::Repo(index));
            index += 1;
        }
    }
    rows
}

/// What the dialog starts from.
#[derive(Clone, Default)]
pub struct Start {
    /// The URL typed in (the Radar's "Clone it, then review").
    pub url: String,
    /// The folder shown in "Where to clone to".
    pub where_to: String,
    /// `repos.clone_start_source` and the profile last shown (`None` = URL).
    pub setting: String,
    pub last: Option<String>,
    /// A repository to find in a connected account's list: the profile, the project and the note shown
    /// once it is chosen (the Radar's Clone).
    pub target: Option<(String, String, String)>,
}

pub struct CloneView {
    shell: WeakEntity<Shell>,
    hosted: Vec<HostedSource>,
    profiles: Vec<Integration>,
    factory: Arc<dyn ClientFactory>,
    config_dir: Option<PathBuf>,
    /// 0 = Clone with URL; `n` = the `n`-th hosted source.
    source: usize,
    where_in: Entity<InputState>,
    url_in: Entity<InputState>,
    search_in: Entity<InputState>,
    name_in: Entity<InputState>,
    dirs_in: Entity<InputState>,
    /// What the folder name field held when this dialog last wrote it (an edit differs from it).
    auto_name: String,
    name_edited: bool,
    shallow: bool,
    sparse: bool,
    projects: HashMap<String, ProjectsState>,
    receivers: HashMap<String, ProjectsReceiver>,
    /// Profiles whose shown list is a saved copy, a fresh one on its way.
    refreshing: HashSet<String>,
    /// Profiles whose refresh failed: the saved list stays, with the reason (the label row says so).
    refresh_failed: HashMap<String, String>,
    hosted_url: Option<String>,
    /// The repository the Radar asked for, waiting for its profile's list: the project and its note.
    target: Option<(String, String, String)>,
    chosen: Option<String>,
    cursor: usize,
    probe: Option<Probe>,
    submit_after_probe: bool,
    message: Option<String>,
    confirm: Option<Ask>,
    sources_focus: FocusHandle,
    repos_focus: FocusHandle,
    clone_focus: FocusHandle,
    scroll: UniformListScrollHandle,
    /// Bumped on every highlight move: the rest timer of an older move does nothing.
    load_gen: u64,
    _subs: Vec<Subscription>,
}

impl CloneView {
    fn new(
        shell: WeakEntity<Shell>,
        start: Start,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let hooks = crate::hosting::testing::hooks(cx);
        let profiles = (hooks.profiles)();
        let hosted = hosted_sources(&profiles);
        let config_dir = crate::prefs::PrefsStore::get(cx)
            .paths()
            .map(|p| p.config_dir().to_path_buf());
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
        let where_in = field(msg::clone::WHERE_HINT, &start.where_to, window, cx);
        let url_in = field(msg::clone::URL_HINT, &start.url, window, cx);
        let search_in = field(msg::clone::SEARCH_HINT, "", window, cx);
        let name_in = field(msg::clone::FOLDER_NAME_HINT, "", window, cx);
        let dirs_in = field(msg::sparse::CLONE_HINT, "", window, cx);
        let mut subs = Vec::new();
        for input in [&where_in, &url_in, &search_in, &name_in, &dirs_in] {
            let which = input.entity_id();
            subs.push(cx.subscribe_in(
                input,
                window,
                move |this: &mut CloneView, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => this.edited(which, window, cx),
                    InputEvent::PressEnter { .. } => this.enter_in(which, window, cx),
                    _ => {}
                },
            ));
        }
        let mut this = Self {
            shell,
            hosted,
            profiles,
            factory: hooks.factory,
            config_dir,
            source: 0,
            where_in,
            url_in,
            search_in,
            name_in,
            dirs_in,
            auto_name: String::new(),
            name_edited: false,
            shallow: false,
            sparse: false,
            projects: HashMap::new(),
            receivers: HashMap::new(),
            refreshing: HashSet::new(),
            refresh_failed: HashMap::new(),
            hosted_url: None,
            target: None,
            chosen: None,
            cursor: 0,
            probe: None,
            submit_after_probe: false,
            message: None,
            confirm: None,
            sources_focus: cx.focus_handle(),
            repos_focus: cx.focus_handle(),
            clone_focus: cx.focus_handle(),
            scroll: UniformListScrollHandle::new(),
            load_gen: 0,
            _subs: subs,
        };
        // The epoch is read here, before any worker is started: a task that read it on its first poll would
        // miss an answer that landed in between (a saved list opens its source at once).
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        this.sync_name(window, cx);
        let at = start_source_index(&start.setting, start.last.as_deref(), &this.hosted);
        if at > 0 {
            this.select_source(at, window, cx);
            this.load_now(cx);
        }
        // The terminal's `with_target`: the account of the row's project, shown with its note.
        if let Some((profile, project, note)) = start.target.clone() {
            if let Some(i) = this.hosted.iter().position(|h| h.profile_id == profile) {
                this.select_source(i + 1, window, cx);
                this.load_now(cx);
                if this.hosted_mode() {
                    this.message = Some(note.clone());
                    this.target = Some((profile, project, note));
                    this.clone_focus.focus(window, cx);
                }
            }
        }
        cx.spawn_in(window, async move |this, cx| loop {
            notifier.changed(&mut seen).await;
            if this
                .update_in(cx, |this, window, cx| this.pump(window, cx))
                .is_err()
            {
                break;
            }
        })
        .detach();
        this.refresh_probe(cx);
        this
    }

    // -- state -----------------------------------------------------------------------------------------

    fn hosted_source(&self) -> Option<&HostedSource> {
        self.source.checked_sub(1).and_then(|i| self.hosted.get(i))
    }

    fn hosted_mode(&self) -> bool {
        self.hosted_source().is_some()
    }

    fn sources_len(&self) -> usize {
        1 + self.hosted.len()
    }

    fn source_label(&self, index: usize) -> String {
        match index.checked_sub(1) {
            None => msg::clone::SOURCE_URL.get().to_string(),
            Some(i) => self
                .hosted
                .get(i)
                .map(|h| h.label.clone())
                .unwrap_or_default(),
        }
    }

    fn text(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().to_string()
    }

    /// The URL a clone would use: the typed one, or the chosen repository's.
    fn effective_url(&self, cx: &App) -> String {
        if self.hosted_mode() {
            self.hosted_url.clone().unwrap_or_default()
        } else {
            Self::text(&self.url_in, cx).trim().to_string()
        }
    }

    fn dest(&self, cx: &App) -> Option<PathBuf> {
        gitpoulpi_app::clone_form::dest(
            &self.effective_url(cx),
            &Self::text(&self.where_in, cx),
            &Self::text(&self.name_in, cx),
        )
    }

    /// What Clone would send, or why the button is off.
    pub fn plan(&self, cx: &App) -> Result<(String, PathBuf, CloneOptions), String> {
        let (url, where_to, name, dirs) = (
            self.effective_url(cx),
            Self::text(&self.where_in, cx),
            Self::text(&self.name_in, cx),
            Self::text(&self.dirs_in, cx),
        );
        gitpoulpi_app::clone_form::plan(&gitpoulpi_app::clone_form::CloneForm {
            url: &url,
            hosted_mode: self.hosted_mode(),
            where_to: &where_to,
            name: &name,
            shallow: self.shallow,
            sparse_dirs: self.sparse.then_some(dirs.as_str()),
        })
    }

    fn set_input(
        input: &Entity<InputState>,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = text.to_string();
        input.update(cx, |i, cx| i.set_value(text, window, cx));
    }

    /// Writes the folder name the URL (or the chosen repository) implies, until the user edits it.
    fn sync_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.name_edited {
            return;
        }
        let url = self.effective_url(cx);
        let name = if url.is_empty() {
            String::new()
        } else {
            gitpoulpi_app::clone_form::repo_name_from_url(&url)
        };
        self.auto_name = name.clone();
        let name_in = self.name_in.clone();
        Self::set_input(&name_in, &name, window, cx);
    }

    /// A field changed: the folder name follows the URL, the list restarts at the top.
    fn edited(&mut self, which: gpui_kit::EntityId, window: &mut Window, cx: &mut Context<Self>) {
        self.message = None;
        if which == self.name_in.entity_id() {
            let now = Self::text(&self.name_in, cx);
            self.name_edited = now != self.auto_name;
        } else if which == self.search_in.entity_id() {
            self.cursor = 0;
            self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        } else if which == self.url_in.entity_id() {
            self.sync_name(window, cx);
        }
        self.refresh_probe(cx);
        cx.notify();
    }

    /// Enter in a text field: the search chooses the highlighted repository, the others clone.
    fn enter_in(&mut self, which: gpui_kit::EntityId, window: &mut Window, cx: &mut Context<Self>) {
        if which == self.search_in.entity_id() {
            self.choose_repo(self.cursor, window, cx);
        } else {
            self.submit(window, cx);
        }
    }

    // -- sources -----------------------------------------------------------------------------------------

    /// Makes `index` the source shown (the form changes with it) without asking for its list.
    fn select_source(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if index >= self.sources_len() || index == self.source {
            return;
        }
        self.source = index;
        self.cursor = 0;
        self.message = None;
        self.hosted_url = None;
        self.chosen = None;
        self.name_edited = false;
        let search_in = self.search_in.clone();
        Self::set_input(&search_in, "", window, cx);
        self.scroll.scroll_to_item(0, ScrollStrategy::Top);
        self.sync_name(window, cx);
        self.remember_source();
        self.refresh_probe(cx);
        cx.notify();
    }

    /// Writes the source the user moved to, so the next opening can start on it.
    fn remember_source(&self) {
        let Some(dir) = &self.config_dir else { return };
        let state = gitpoulpi_session::CloneSource {
            last_profile: self.hosted_source().map(|h| h.profile_id.clone()),
        };
        let _ = state.save(&gitpoulpi_session::CloneSource::file_in(dir));
    }

    /// A deliberate pick (click, Enter): shown and loaded now.
    pub fn pick_source(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select_source(index, window, cx);
        self.load_now(cx);
        self.sources_focus.focus(window, cx);
    }

    /// The highlight moved with the keyboard: shown now, its list asked for once the highlight rests.
    fn highlight_source(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        self.select_source(index, window, cx);
        self.load_gen += 1;
        let (generation, source) = (self.load_gen, self.source);
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SOURCE_REST).await;
            let _ = this.update(cx, |this, cx| {
                if this.load_gen == generation && this.source == source {
                    this.load_now(cx);
                }
            });
        })
        .detach();
    }

    /// Asks for the current source's repositories if they were not asked yet.
    fn load_now(&mut self, cx: &mut Context<Self>) {
        let Some(source) = self.hosted_source().cloned() else {
            return;
        };
        if self.projects.contains_key(&source.profile_id) {
            return;
        }
        let Some(integration) = self
            .profiles
            .iter()
            .find(|i| i.id == source.profile_id)
            .cloned()
        else {
            return;
        };
        self.projects
            .insert(source.profile_id.clone(), ProjectsState::Loading);
        // The saved copy of the list: shown at once while the host's answer is on its way.
        let cache = crate::prefs::PrefsStore::get(cx).paths().and_then(|paths| {
            let login = integration.user.as_ref().map(|u| u.login.as_str());
            gitpoulpi_hosting::list_cache::ListKey::of(&integration, login).map(|key| {
                gitpoulpi_link::hosting_task::ListCacheJob {
                    dir: paths.cache_dir().join("clone-lists"),
                    key,
                }
            })
        });
        let rx = start_projects(
            self.factory.clone(),
            integration,
            self.profiles.clone(),
            cache,
        );
        self.receivers.insert(source.profile_id, rx);
        cx.notify();
    }

    /// The workers' answers and the destination probe, on every wake of the notifier.
    fn pump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<String> = self.receivers.keys().cloned().collect();
        let mut landed: Vec<(String, bool)> = Vec::new();
        for id in ids {
            while let Some(answer) = self.receivers.get(&id).and_then(|rx| rx.try_recv()) {
                let last = answer.phase == ListPhase::Final;
                self.on_answer(&id, answer.result, answer.phase, answer.unauthorized, cx);
                landed.push((id.clone(), last));
                if last {
                    self.receivers.remove(&id);
                }
            }
        }
        for (id, last) in landed {
            self.settle_target(&id, last, window, cx);
        }
        let arrived = self.probe.as_mut().is_some_and(|p| p.resolve());
        if arrived && std::mem::take(&mut self.submit_after_probe) {
            self.submit(window, cx);
        }
        cx.notify();
    }

    fn on_answer(
        &mut self,
        id: &str,
        result: Result<Vec<HostedProject>, String>,
        phase: ListPhase,
        unauthorized: bool,
        cx: &mut Context<Self>,
    ) {
        let showing = matches!(self.projects.get(id), Some(ProjectsState::Ready(_)));
        match (phase, result) {
            (ListPhase::Cached, Ok(list)) => {
                if !showing {
                    self.projects
                        .insert(id.to_string(), ProjectsState::Ready(list));
                    self.refreshing.insert(id.to_string());
                    self.refresh_failed.remove(id);
                }
            }
            (ListPhase::Cached, Err(_)) => {}
            (ListPhase::Final, Ok(list)) => {
                self.refreshing.remove(id);
                self.refresh_failed.remove(id);
                self.projects
                    .insert(id.to_string(), ProjectsState::Ready(list));
                self.check_chosen(id, cx);
            }
            (ListPhase::Final, Err(why)) => {
                crate::problem::report(cx, crate::problem::Source::Hosting, &why, None);
                self.refreshing.remove(id);
                if showing && !unauthorized {
                    // The saved list stays; the label row says the refresh failed.
                    self.refresh_failed.insert(id.to_string(), why);
                } else {
                    self.refresh_failed.remove(id);
                    if self.hosted_source().is_some_and(|s| s.profile_id == id) {
                        self.message = Some(msg::clone::list_failed(&why));
                    }
                    self.projects
                        .insert(id.to_string(), ProjectsState::Failed(why));
                }
            }
        }
    }

    /// The list of the target's profile has landed: select the project in it, else keep the mode with the
    /// search on the project. A saved copy that lacks the project waits for the host's list (`last`).
    fn settle_target(&mut self, id: &str, last: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some((profile, project, note)) = self.target.clone() else {
            return;
        };
        if profile != id || !self.hosted_source().is_some_and(|s| s.profile_id == id) {
            return;
        }
        let Some(ProjectsState::Ready(list)) = self.projects.get(id) else {
            return;
        };
        let has = list
            .iter()
            .any(|p| p.full_name.eq_ignore_ascii_case(&project));
        if !has && !last {
            return;
        }
        self.target = None;
        let search_in = self.search_in.clone();
        Self::set_input(&search_in, "", window, cx);
        match self
            .repos(cx)
            .iter()
            .position(|p| p.full_name.eq_ignore_ascii_case(&project))
        {
            Some(index) => {
                self.choose_repo(index, window, cx);
                if self.chosen.is_some() {
                    self.message = Some(note);
                }
            }
            None => {
                Self::set_input(&search_in, &project, window, cx);
                self.cursor = 0;
                self.message = Some(msg::clone::review_project_missing(&project));
            }
        }
        cx.notify();
    }

    /// The host's fresh list landed: the chosen repository stays chosen unless it left the host.
    fn check_chosen(&mut self, id: &str, cx: &mut Context<Self>) {
        let on_it = self.hosted_source().is_some_and(|s| s.profile_id == id);
        let Some(name) = self.chosen.clone().filter(|_| on_it) else {
            return;
        };
        let url = match self.projects.get(id) {
            Some(ProjectsState::Ready(list)) => list
                .iter()
                .find(|p| p.full_name.eq_ignore_ascii_case(&name))
                .map(|p| p.clone_url(false).map(str::to_string)),
            _ => None,
        };
        match url {
            Some(url) => self.hosted_url = url.or(self.hosted_url.take()),
            None => {
                self.chosen = None;
                self.hosted_url = None;
                self.message = Some(msg::clone::chosen_gone(&name));
            }
        }
        cx.notify();
    }

    // -- the repository list ----------------------------------------------------------------------------

    fn grouped(&self, cx: &App) -> Vec<Group<'_>> {
        let Some(source) = self.hosted_source() else {
            return Vec::new();
        };
        match self.projects.get(&source.profile_id) {
            Some(ProjectsState::Ready(list)) => group(
                list,
                &Self::text(&self.search_in, cx),
                source.login.as_deref(),
            ),
            _ => Vec::new(),
        }
    }

    /// The repositories shown, in display order: what the cursor indexes.
    pub fn repos(&self, cx: &App) -> Vec<HostedProject> {
        self.grouped(cx)
            .into_iter()
            .flat_map(|g| g.repos.into_iter().cloned())
            .collect()
    }

    fn move_cursor(&mut self, delta: i64, cx: &mut Context<Self>) {
        let (rows, len) = {
            let groups = self.grouped(cx);
            let rows = rows_of(&groups);
            let len = rows
                .iter()
                .filter(|r| matches!(r, ListRow::Repo(_)))
                .count();
            (rows, len)
        };
        if len == 0 {
            self.cursor = 0;
            return;
        }
        self.cursor = (self.cursor as i64 + delta).clamp(0, len as i64 - 1) as usize;
        if let Some(at) = rows.iter().position(|r| *r == ListRow::Repo(self.cursor)) {
            // Reaching a section's first repository shows its header too.
            let head = if at > 0 && matches!(rows[at - 1], ListRow::Header { .. }) {
                at - 1
            } else {
                at
            };
            self.scroll
                .scroll_to_item(if delta < 0 { head } else { at }, ScrollStrategy::Nearest);
        }
        cx.notify();
    }

    /// Chooses the row `index` of the list: its clone URL fills the form, and the keyboard goes to Clone.
    pub fn choose_repo(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let repos = self.repos(cx);
        let Some(project) = repos.get(index) else {
            return;
        };
        match project.clone_url(false) {
            Some(url) => {
                self.cursor = index;
                self.hosted_url = Some(url.to_string());
                self.chosen = Some(project.full_name.clone());
                self.message = None;
                self.sync_name(window, cx);
                self.refresh_probe(cx);
                self.clone_focus.focus(window, cx);
            }
            None => self.message = Some(msg::clone::no_clone_url(&project.full_name)),
        }
        cx.notify();
    }

    // -- the destination -------------------------------------------------------------------------------

    fn probe_target(&self, cx: &App) -> Option<(PathBuf, String)> {
        let dest = self.dest(cx)?;
        let name = Self::text(&self.name_in, cx);
        if gitpoulpi_app::clone_form::validate_folder_name(name.trim()).is_err()
            || !Path::new(Self::text(&self.where_in, cx).trim()).is_absolute()
        {
            return None;
        }
        Some((dest, self.effective_url(cx)))
    }

    /// Starts the probe for the current destination if none is running or answered for it.
    fn refresh_probe(&mut self, cx: &mut Context<Self>) {
        let Some((dest, url)) = self.probe_target(cx) else {
            return;
        };
        if self.probe.as_ref().is_some_and(|p| p.is_for(&dest, &url)) {
            return;
        }
        self.submit_after_probe = false;
        self.probe = Some(Probe::start(dest, url));
    }

    fn dest_kind(&self, cx: &App) -> Option<DestKind> {
        let (dest, url) = self.probe_target(cx)?;
        self.probe
            .as_ref()
            .filter(|p| p.is_for(&dest, &url))
            .and_then(|p| p.kind().cloned())
    }

    /// The line under the full path: the folder is being looked at, or it has files in it.
    fn dest_warning(&self, cx: &App) -> Option<(String, bool)> {
        self.probe_target(cx)?;
        match self.dest_kind(cx) {
            None => Some((msg::clone::DEST_CHECKING.get().to_string(), false)),
            Some(DestKind::NotEmpty { .. } | DestKind::SameRepo) => {
                Some((msg::clone::FOLDER_NOT_EMPTY.get().to_string(), true))
            }
            Some(_) => None,
        }
    }

    // -- the press of Clone --------------------------------------------------------------------------------

    /// Clone: validates, waits for the destination probe, asks about an existing folder, then starts.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.confirm.is_some() {
            return;
        }
        match self.plan(cx) {
            Ok((url, dest, opts)) => {
                self.refresh_probe(cx);
                match self.dest_kind(cx) {
                    None => {
                        self.submit_after_probe = true;
                        cx.notify();
                    }
                    Some(DestKind::Missing) => self.start(url, dest, opts, window, cx),
                    Some(kind) => {
                        self.confirm = Some(Ask { kind, focus: 0 });
                        cx.notify();
                    }
                }
            }
            Err(reason) => {
                self.message = Some(reason);
                cx.notify();
            }
        }
    }

    fn start(
        &mut self,
        url: String,
        dest: PathBuf,
        opts: CloneOptions,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let shell = self.shell.clone();
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            let _ = shell.update(cx, |s, cx| s.start_clone(url, dest, opts, window, cx));
        });
    }

    /// The question's main button: clone into the empty folder, open the existing clone, or take the free
    /// name.
    fn confirm_go(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ask) = self.confirm.take() else {
            return;
        };
        match ask.kind {
            DestKind::Empty => {
                if let Ok((url, dest, opts)) = self.plan(cx) {
                    self.start(url, dest, opts, window, cx);
                }
            }
            DestKind::SameRepo => {
                if let Some(dest) = self.dest(cx) {
                    let shell = self.shell.clone();
                    window.close_dialog(cx);
                    window.defer(cx, move |window, cx| {
                        let _ = shell.update(cx, |s, cx| s.open_path(&dest, window, cx));
                    });
                }
            }
            DestKind::NotEmpty { suggestion } => {
                self.name_edited = true;
                self.auto_name = suggestion.clone();
                let name_in = self.name_in.clone();
                Self::set_input(&name_in, &suggestion, window, cx);
                // The suggestion was free when probed: no second wait.
                if let Some((dest, url)) = self.probe_target(cx) {
                    self.probe = Some(Probe::known(dest, url, DestKind::Missing));
                }
                self.submit(window, cx);
            }
            DestKind::Missing => {}
        }
        cx.notify();
    }

    fn confirm_back(&mut self, cx: &mut Context<Self>) {
        self.confirm = None;
        cx.notify();
    }

    fn browse(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let start = Self::text(&self.where_in, cx);
        let me = cx.entity().downgrade();
        crate::folder_picker::open(
            window,
            cx,
            crate::folder_picker::Spec::select_folder(msg::clone::WHERE_TO.get()),
            start.trim(),
            move |path, window, cx| {
                let text = path.to_string_lossy().into_owned();
                let _ = me.update(cx, |this, cx| {
                    let where_in = this.where_in.clone();
                    Self::set_input(&where_in, &text, window, cx);
                    this.refresh_probe(cx);
                    cx.notify();
                });
            },
        );
    }

    fn go_to_sources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.sources_focus.focus(window, cx);
        cx.notify();
    }

    fn open_integrations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            crate::settings::open_integrations(None, false, window, cx);
        });
    }

    /// `Ctrl+U`: empties the text field that has the keyboard.
    fn clear_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let all = [
            self.where_in.clone(),
            self.url_in.clone(),
            self.search_in.clone(),
            self.name_in.clone(),
            self.dirs_in.clone(),
        ];
        for input in all {
            if input.read(cx).focus_handle(cx).is_focused(window) {
                Self::set_input(&input, "", window, cx);
            }
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if let Some(ask) = self.confirm.as_mut() {
            match ks.key.as_str() {
                "left" | "right" | "up" | "down" | "tab" => ask.focus = 1 - ask.focus,
                "enter" | "space" => {
                    if ask.focus == 0 {
                        self.confirm_go(window, cx);
                    } else {
                        self.confirm_back(cx);
                    }
                }
                _ => {}
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let action = crate::commands::keys::chord_of(ks).and_then(|chord| {
            gitpoulpi_app::keymap::current().action_exact(gitpoulpi_app::keymap::Ctx::Dialog, chord)
        });
        match action {
            Some(gitpoulpi_app::keymap::Action::DialogBrowse) => {
                self.browse(window, cx);
                cx.stop_propagation();
                return;
            }
            Some(gitpoulpi_app::keymap::Action::DialogSources) => {
                self.go_to_sources(window, cx);
                cx.stop_propagation();
                return;
            }
            _ => {}
        }
        if ks.modifiers.control && ks.key == "u" {
            self.clear_focused(window, cx);
            cx.stop_propagation();
        }
    }

    /// The keys of a list that has the keyboard (the sources, the repositories); `j` / `k` / `g` / `G` as in
    /// the terminal UI. Returns whether the key was taken.
    fn list_key(
        &mut self,
        repos: bool,
        ev: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt {
            return false;
        }
        let key = match (ks.key.as_str(), ks.modifiers.shift) {
            ("j", false) => "down",
            ("k", false) => "up",
            ("g", false) => "home",
            ("g", true) | ("G", _) => "end",
            (k, _) => k,
        };
        if repos {
            match key {
                "down" => self.move_cursor(1, cx),
                "up" => self.move_cursor(-1, cx),
                "pagedown" => self.move_cursor(10, cx),
                "pageup" => self.move_cursor(-10, cx),
                "home" => self.move_cursor(i64::MIN / 2, cx),
                "end" => self.move_cursor(i64::MAX / 2, cx),
                "enter" | "space" => self.choose_repo(self.cursor, window, cx),
                _ => return false,
            }
        } else {
            let last = self.sources_len() - 1;
            let next = match key {
                "down" => (self.source + 1).min(last),
                "up" => self.source.saturating_sub(1),
                "home" => 0,
                "end" => last,
                "right" | "enter" => {
                    self.pick_source(self.source, window, cx);
                    self.leave_sources(window, cx);
                    return true;
                }
                _ => return false,
            };
            self.highlight_source(next, window, cx);
        }
        true
    }

    /// Moves the keyboard to the part that takes the next input: the search (account) or the URL field.
    fn leave_sources(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let input = if self.hosted_mode() {
            &self.search_in
        } else {
            &self.url_in
        };
        let handle = input.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    }

    // -- tests -----------------------------------------------------------------------------------------------

    /// The source shown (0 = URL).
    /// Typed or picked something worth keeping (the terminal UI's `has_work`): a click outside the dialog is
    /// then ignored, so a stray click never loses the form.
    pub fn has_work(&self, cx: &App) -> bool {
        !Self::text(&self.url_in, cx).is_empty()
            || self.name_edited
            || self.hosted_url.is_some()
            || !Self::text(&self.search_in, cx).is_empty()
            || !Self::text(&self.dirs_in, cx).is_empty()
    }

    /// The note on the repository label row: the refresh state of the shown list (tests).
    pub fn list_note(&self) -> Option<String> {
        let source = self.hosted_source()?;
        if self.refreshing.contains(&source.profile_id) {
            Some(msg::clone::REFRESHING.get().to_string())
        } else if self.refresh_failed.contains_key(&source.profile_id) {
            Some(msg::clone::REFRESH_FAILED.get().to_string())
        } else {
            None
        }
    }

    pub fn source(&self) -> usize {
        self.source
    }

    pub fn source_labels(&self) -> Vec<String> {
        (0..self.sources_len())
            .map(|i| self.source_label(i))
            .collect()
    }

    pub fn full_path(&self, cx: &App) -> Option<PathBuf> {
        self.dest(cx)
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The line under the full path (the folder is being looked at, or it is not empty), if any.
    pub fn warning(&self, cx: &App) -> Option<String> {
        self.dest_warning(cx).map(|(text, _)| text)
    }

    pub fn asking(&self) -> bool {
        self.confirm.is_some()
    }

    pub fn set_url(&mut self, url: &str, window: &mut Window, cx: &mut Context<Self>) {
        let url_in = self.url_in.clone();
        Self::set_input(&url_in, url, window, cx);
    }

    pub fn set_where(&mut self, at: &str, window: &mut Window, cx: &mut Context<Self>) {
        let where_in = self.where_in.clone();
        Self::set_input(&where_in, at, window, cx);
    }

    pub fn set_name(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let name_in = self.name_in.clone();
        Self::set_input(&name_in, name, window, cx);
    }

    pub fn set_dirs(&mut self, dirs: &str, window: &mut Window, cx: &mut Context<Self>) {
        let dirs_in = self.dirs_in.clone();
        Self::set_input(&dirs_in, dirs, window, cx);
    }

    /// (URL, where to, folder name) as typed.
    pub fn values(&self, cx: &App) -> (String, String, String) {
        (
            Self::text(&self.url_in, cx),
            Self::text(&self.where_in, cx),
            Self::text(&self.name_in, cx),
        )
    }

    pub fn is_sparse(&self) -> bool {
        self.sparse
    }

    pub fn is_shallow(&self) -> bool {
        self.shallow
    }

    /// The hints of the Where and URL fields, as drawn now (tests).
    pub fn field_hints(&self, cx: &App) -> [String; 2] {
        [&self.where_in, &self.url_in].map(|i| i.read(cx).presentation().placeholder().to_string())
    }

    /// The footer's keys, as the dialog draws them.
    pub fn hint_line(&self) -> String {
        hint_line()
    }

    pub fn chosen(&self) -> Option<&str> {
        self.chosen.as_deref()
    }
}

impl Focusable for CloneView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        if self.hosted_mode() {
            self.search_in.read(cx).focus_handle(cx)
        } else {
            self.url_in.read(cx).focus_handle(cx)
        }
    }
}

/// A label over a field.
fn label(text: impl Into<SharedString>, skin: &Skin) -> gpui_kit::Div {
    div().text_xs().text_color(skin.muted).child(text.into())
}

impl Render for CloneView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let hosted_mode = self.hosted_mode();
        let plan = self.plan(cx);

        // -- the sources column ----------------------------------------------------------------------
        let sources_focused = self.sources_focus.is_focused(window);
        let mut sources = v_flex()
            .id("clone-sources")
            .track_focus(&self.sources_focus)
            .tab_stop(true)
            .key_context("GpCloneSources")
            .on_key_down(cx.listener(|this, ev, window, cx| {
                if this.list_key(false, ev, window, cx) {
                    cx.stop_propagation();
                }
            }))
            .w(zpx(220.0))
            .flex_none()
            .gap_px()
            .child(
                div()
                    .px_2()
                    .pb_1()
                    .text_xs()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.muted)
                    .child(msg::clone::CLONE_FROM.get().to_string()),
            );
        for i in 0..self.sources_len() {
            let selected = i == self.source;
            let me = me.clone();
            sources = sources.child(
                div()
                    .id(("clone-source", i))
                    .debug_selector(move || format!("clone-source-{i}"))
                    .h(zpx(ROW_H))
                    .px_2()
                    .flex()
                    .items_center()
                    .text_sm()
                    .truncate()
                    .text_color(skin.text)
                    .cursor_pointer()
                    .when(selected && sources_focused, |d| d.bg(skin.selection))
                    .when(selected && !sources_focused, |d| d.bg(skin.hover))
                    .hover(|d| d.bg(skin.hover))
                    .child(self.source_label(i))
                    .nav_spot()
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |this, cx| this.pick_source(i, window, cx));
                    }),
            );
        }
        if self.hosted.is_empty() {
            let me = me.clone();
            sources = sources.child(
                div()
                    .id("clone-connect")
                    .mt_2()
                    .px_2()
                    .text_xs()
                    .text_color(skin.muted)
                    .cursor_pointer()
                    .hover(|d| d.text_color(skin.accent).underline())
                    .child(msg::clone::CONNECT.get().to_string())
                    .nav_spot()
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |this, cx| this.open_integrations(window, cx));
                    }),
            );
        }

        // -- the right pane ----------------------------------------------------------------------------
        let browse = {
            let me = me.clone();
            div()
                .child(
                    Button::new("clone-browse")
                        .small()
                        .label(msg::dialog::BROWSE.get())
                        .on_click(move |_, window, cx| {
                            let _ = me.update(cx, |this, cx| this.browse(window, cx));
                        }),
                )
                .nav_spot()
        };
        let sized = crate::movable::is_sized(cx, "clone");
        let mut right = v_flex()
            .flex_1()
            .min_w_0()
            // Sized by the user, the column is as tall as the row so the repository list takes the room.
            .when(sized, |d| d.self_stretch().min_h_0())
            .gap_2()
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(self.source_label(self.source)),
            )
            .child(
                v_flex()
                    .gap_1()
                    .child(label(msg::clone::WHERE_TO.get(), &skin))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .debug_selector(|| "clone-where".into())
                                    .child(
                                        div()
                                            .child(Input::new(&self.where_in).cleanable(true))
                                            .nav_spot(),
                                    ),
                            )
                            .child(div().debug_selector(|| "clone-browse".into()).child(browse)),
                    ),
            );
        if hosted_mode {
            right = right.child(self.render_repos(&skin, window, cx));
        } else {
            right = right.child(
                v_flex()
                    .gap_1()
                    .child(label(msg::clone::URL.get(), &skin))
                    .child(
                        div().debug_selector(|| "clone-url".into()).child(
                            div()
                                .child(Input::new(&self.url_in).cleanable(true))
                                .nav_spot(),
                        ),
                    ),
            );
        }
        let full_path = self.dest(cx);
        let warning = self.dest_warning(cx);
        right = right
            .child(
                v_flex()
                    .gap_1()
                    .child(label(msg::clone::FOLDER_NAME.get(), &skin))
                    .child(
                        div().debug_selector(|| "clone-name".into()).child(
                            div()
                                .child(Input::new(&self.name_in).cleanable(true))
                                .nav_spot(),
                        ),
                    ),
            )
            .child(
                h_flex()
                    .id("clone-full-path")
                    .debug_selector(|| "clone-full-path".into())
                    .h(zpx(18.0))
                    .text_xs()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex_none()
                            .text_color(skin.muted)
                            .child(msg::clone::FULL_PATH.get().to_string()),
                    )
                    .child(
                        div().text_color(skin.text).truncate().child(
                            full_path
                                .map(|p| p.display().to_string())
                                .unwrap_or_default(),
                        ),
                    ),
            )
            .child(
                div()
                    .id("clone-dest-warning")
                    .h(zpx(18.0))
                    .text_xs()
                    .text_color(match &warning {
                        Some((_, true)) => skin.warning,
                        _ => skin.muted,
                    })
                    .child(warning.map(|(t, _)| t).unwrap_or_default()),
            );
        let me_shallow = me.clone();
        let me_sparse = me.clone();
        right = right
            .child(
                div().debug_selector(|| "clone-shallow".into()).child(
                    div()
                        .child(
                            Checkbox::new("clone-shallow")
                                .label(msg::clone::SHALLOW.get().to_string())
                                .checked(self.shallow)
                                .on_click(move |on, _, cx| {
                                    let on = *on;
                                    let _ = me_shallow.update(cx, |this, cx| {
                                        this.shallow = on;
                                        cx.notify();
                                    });
                                }),
                        )
                        .nav_spot(),
                ),
            )
            .child(
                div().debug_selector(|| "clone-sparse".into()).child(
                    div()
                        .child(
                            Checkbox::new("clone-sparse")
                                .label(msg::sparse::CLONE_CHECK.get().to_string())
                                .checked(self.sparse)
                                .on_click(move |on, window, cx| {
                                    let on = *on;
                                    let _ = me_sparse.update(cx, |this, cx| {
                                        this.sparse = on;
                                        this.message = None;
                                        // Checked: the directories are what to type next.
                                        if on {
                                            let handle = this.dirs_in.read(cx).focus_handle(cx);
                                            handle.focus(window, cx);
                                        }
                                        cx.notify();
                                    });
                                }),
                        )
                        .nav_spot(),
                ),
            )
            .when(self.sparse, |d| {
                d.child(
                    div()
                        .pl(zpx(24.0))
                        .debug_selector(|| "clone-dirs".into())
                        .child(
                            div()
                                .child(Input::new(&self.dirs_in).cleanable(true))
                                .nav_spot(),
                        ),
                )
            });

        // -- the lines before the footer: why Clone is off, then the last message -------------------------
        let reason = plan.as_ref().err().cloned();
        let status = v_flex()
            .h(zpx(36.0))
            .text_xs()
            .child(
                div()
                    .id("clone-reason")
                    .text_color(skin.warning)
                    .child(reason.unwrap_or_default()),
            )
            .child(
                div()
                    .id("clone-message")
                    .text_color(skin.danger)
                    .child(self.message.clone().unwrap_or_default()),
            );

        // -- the footer: the keys on the left, the two buttons on the right ----------------------------
        let hint = hint_line();
        let me_ok = me.clone();
        let footer = h_flex()
            .gap_2()
            .items_center()
            .child(
                div()
                    .id("clone-hints")
                    .debug_selector(|| "clone-hints".into())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(hint),
            )
            .child(
                div().debug_selector(|| "clone-cancel".into()).child(
                    div()
                        .child(
                            Button::new("clone-cancel")
                                .small()
                                .tab_index(2)
                                .label(msg::dialog::CANCEL.get())
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                }),
                        )
                        .nav_spot(),
                ),
            )
            .child(
                div().debug_selector(|| "clone-go".into()).child(
                    div()
                        .child(
                            Button::new("clone-go")
                                .small()
                                .primary()
                                .tab_index(1)
                                .track_focus(&self.clone_focus)
                                .disabled(plan.is_err())
                                .label(msg::clone::GO.get())
                                .on_click(move |_, window, cx| {
                                    let _ = me_ok.update(cx, |this, cx| this.submit(window, cx));
                                }),
                        )
                        .nav_spot(),
                ),
            );

        let ask = self.confirm.clone();
        v_flex()
            .key_context("GpClone")
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
            .relative()
            .w_full()
            .fills_frame()
            .p_3()
            .gap_3()
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .on_action(cx.listener(|this, _: &Cancel, _, cx| {
                // Esc goes back from the destination question first.
                if this.confirm.is_some() {
                    this.confirm_back(cx);
                    cx.stop_propagation();
                }
            }))
            // Esc in a field: the same (a one-line input would otherwise keep it).
            .on_action(cx.listener(|this, _: &CloneEscape, window, cx| {
                if this.confirm.is_some() {
                    this.confirm_back(cx);
                } else {
                    window.close_dialog(cx);
                }
            }))
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                if this.confirm.is_some() {
                    return;
                }
                if this.sources_focus.is_focused(window) {
                    this.pick_source(this.source, window, cx);
                    this.leave_sources(window, cx);
                } else if this.repos_focus.is_focused(window) {
                    this.choose_repo(this.cursor, window, cx);
                } else {
                    this.submit(window, cx);
                }
            }))
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(msg::clone::TITLE.get().to_string()),
            )
            .child(
                h_flex()
                    .fills_frame()
                    .items_start()
                    .gap_3()
                    .child(sources)
                    .child(div().w_px().self_stretch().bg(skin.border))
                    .child(right),
            )
            .child(status)
            .child(footer)
            .when_some(ask, |d, ask| d.child(self.render_ask(&ask, &skin, cx)))
    }
}

impl CloneView {
    /// The hosted source's search box and repository list.
    fn render_repos(
        &mut self,
        skin: &Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let me = cx.entity().downgrade();
        let source = self.hosted_source().cloned();
        let state = source
            .as_ref()
            .and_then(|s| self.projects.get(&s.profile_id))
            .cloned();
        let note = source.as_ref().and_then(|s| {
            if self.refreshing.contains(&s.profile_id) {
                Some(msg::clone::REFRESHING.get().to_string())
            } else if self.refresh_failed.contains_key(&s.profile_id) {
                Some(msg::clone::REFRESH_FAILED.get().to_string())
            } else {
                None
            }
        });
        let (rows, flat) = {
            let groups = self.grouped(cx);
            let rows = rows_of(&groups);
            let flat: Vec<HostedProject> = groups
                .iter()
                .flat_map(|g| g.repos.iter().map(|p| (*p).clone()))
                .collect();
            (rows, flat)
        };
        let list_focus = self.repos_focus.is_focused(window)
            || self.search_in.read(cx).focus_handle(cx).is_focused(window);
        let (cursor, chosen) = (self.cursor, self.chosen.clone());
        let body = match &state {
            Some(ProjectsState::Ready(all)) if rows.is_empty() => div()
                .p_2()
                .text_sm()
                .text_color(skin.muted)
                .child(if all.is_empty() {
                    msg::clone::NO_REPOS.get().to_string()
                } else {
                    msg::clone::NO_MATCH.get().to_string()
                })
                .into_any_element(),
            Some(ProjectsState::Ready(_)) => {
                let skin = skin.clone();
                uniform_list("clone-repos", rows.len(), {
                    let rows = rows.clone();
                    let flat = flat.clone();
                    move |range, _window, _cx| {
                        // One repository row wears a badge (the terminal's): the first one shown.
                        let first = range
                            .clone()
                            .find(|ix| matches!(rows[*ix], ListRow::Repo(_)));
                        range
                            .map(|ix| match &rows[ix] {
                                ListRow::Header { owner, count } => {
                                    let owner = if owner.is_empty() {
                                        "-"
                                    } else {
                                        owner.as_str()
                                    };
                                    div()
                                        .id(("clone-header", ix))
                                        .h(zpx(ROW_H))
                                        .px_2()
                                        .flex()
                                        .items_center()
                                        .text_xs()
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(skin.muted)
                                        .child(format!("{owner} ({count})"))
                                        .into_any_element()
                                }
                                ListRow::Repo(index) => {
                                    let index = *index;
                                    let project = &flat[index];
                                    let me = me.clone();
                                    let is_cursor = index == cursor && list_focus;
                                    let is_chosen =
                                        chosen.as_deref() == Some(project.full_name.as_str());
                                    h_flex()
                                        .id(("clone-repo", index))
                                        .debug_selector(move || format!("clone-repo-{index}"))
                                        .h(zpx(ROW_H))
                                        .px_2()
                                        .gap_2()
                                        .items_center()
                                        .text_sm()
                                        .cursor_pointer()
                                        .text_color(if is_chosen { skin.accent } else { skin.text })
                                        .when(is_cursor, |d| d.bg(skin.selection))
                                        .hover(|d| d.bg(skin.hover))
                                        .child(div().w(zpx(14.0)).flex_none().child(if is_chosen {
                                            "\u{2713}"
                                        } else {
                                            ""
                                        }))
                                        .child(
                                            div()
                                                .flex_none()
                                                .font_weight(if is_cursor || is_chosen {
                                                    gpui_kit::FontWeight::BOLD
                                                } else {
                                                    gpui_kit::FontWeight::NORMAL
                                                })
                                                .child(project.full_name.clone()),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .truncate()
                                                .text_xs()
                                                .text_color(skin.muted)
                                                .child(
                                                    project.description.clone().unwrap_or_default(),
                                                ),
                                        )
                                        .when(project.private, |d| {
                                            d.child(
                                                div().flex_none().text_xs().child(
                                                    msg::clone::PRIVATE_REPO.get().to_string(),
                                                ),
                                            )
                                        })
                                        .when(first == Some(ix), |d| d.nav_spot())
                                        .on_click(move |_, window, cx| {
                                            let _ = me.update(cx, |this, cx| {
                                                this.repos_focus.focus(window, cx);
                                                this.choose_repo(index, window, cx)
                                            });
                                        })
                                        .into_any_element()
                                }
                            })
                            .collect()
                    }
                })
                .track_scroll(&self.scroll)
                .h_full()
                .into_any_element()
            }
            Some(ProjectsState::Failed(why)) => div()
                .p_2()
                .text_sm()
                .text_color(skin.danger)
                .child(msg::clone::list_failed(why))
                .into_any_element(),
            _ => div()
                .p_2()
                .text_sm()
                .text_color(skin.muted)
                .child(msg::clone::LOADING.get().to_string())
                .into_any_element(),
        };
        v_flex()
            .fills_frame()
            .gap_1()
            .child(
                h_flex()
                    .justify_between()
                    .child(label(msg::clone::REPOSITORY.get(), skin))
                    .child(label(note.unwrap_or_default(), skin)),
            )
            .child(
                div()
                    .debug_selector(|| "clone-search".into())
                    .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, window, cx| {
                        // Up / Down walk the list while the search field keeps the keyboard.
                        let ks = &ev.keystroke;
                        if ks.modifiers.control || ks.modifiers.alt {
                            return;
                        }
                        let taken = match ks.key.as_str() {
                            "up" | "down" | "pageup" | "pagedown" => {
                                this.list_key(true, ev, window, cx)
                            }
                            _ => false,
                        };
                        if taken {
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        div()
                            .child(Input::new(&self.search_in).cleanable(true))
                            .nav_spot(),
                    ),
            )
            .child(
                div()
                    .id("clone-repo-list")
                    .debug_selector(|| "clone-repo-list".into())
                    .track_focus(&self.repos_focus)
                    .tab_stop(true)
                    .key_context("GpCloneRepos")
                    .on_key_down(cx.listener(|this, ev, window, cx| {
                        if this.list_key(true, ev, window, cx) {
                            cx.stop_propagation();
                        }
                    }))
                    .frame_body(zpx(ROW_H * 7.0))
                    .border_1()
                    .border_color(skin.border)
                    .rounded(zpx(3.0))
                    .overflow_hidden()
                    .child(body),
            )
    }

    /// The destination-exists question, over the form.
    fn render_ask(&self, ask: &Ask, skin: &Skin, cx: &mut Context<Self>) -> impl IntoElement {
        let me = cx.entity().downgrade();
        let (text, go_label) = match &ask.kind {
            DestKind::SameRepo => (
                msg::clone::CONFIRM_SAME.get().to_string(),
                msg::clone::BTN_OPEN.get().to_string(),
            ),
            DestKind::NotEmpty { suggestion } => (
                msg::clone::CONFIRM_NOT_EMPTY.get().to_string(),
                msg::clone::btn_use_name(suggestion),
            ),
            _ => (
                msg::clone::CONFIRM_EMPTY.get().to_string(),
                msg::clone::BTN_CLONE_INTO.get().to_string(),
            ),
        };
        let dest = self
            .dest(cx)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let (me_go, me_back) = (me.clone(), me);
        div()
            .id("clone-ask")
            .absolute()
            .inset_0()
            .flex()
            .items_center()
            .justify_center()
            .bg(skin.bg.opacity(0.85))
            .child(
                v_flex()
                    .w(zpx(420.0))
                    .p_3()
                    .gap_2()
                    .rounded(zpx(6.0))
                    .border_1()
                    .border_color(skin.border)
                    .bg(skin.side_bg)
                    .child(
                        div()
                            .text_base()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(msg::clone::CONFIRM_TITLE.get().to_string()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .truncate()
                            .child(dest),
                    )
                    .child(div().id("clone-ask-text").text_sm().child(text))
                    .child(
                        h_flex()
                            .gap_2()
                            .justify_end()
                            .child(
                                div().debug_selector(|| "clone-ask-go".into()).child(
                                    div()
                                        .child(
                                            Button::new("clone-ask-go")
                                                .small()
                                                .primary()
                                                .label(go_label)
                                                .on_click(move |_, window, cx| {
                                                    let _ = me_go.update(cx, |this, cx| {
                                                        this.confirm_go(window, cx)
                                                    });
                                                }),
                                        )
                                        .nav_spot(),
                                ),
                            )
                            .child(
                                div()
                                    .child(
                                        Button::new("clone-ask-back")
                                            .small()
                                            .label(msg::clone::BTN_BACK.get())
                                            .on_click(move |_, _, cx| {
                                                let _ = me_back
                                                    .update(cx, |this, cx| this.confirm_back(cx));
                                            }),
                                    )
                                    .nav_spot(),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(format!("Tab {}", msg::dialog::HINT_NEXT.get())),
                    ),
            )
    }
}

/// Opens the dialog; the field of the source has the keyboard.
pub fn open(
    shell: WeakEntity<Shell>,
    start: Start,
    window: &mut Window,
    cx: &mut App,
) -> Entity<CloneView> {
    let view = cx.new(|cx| CloneView::new(shell, start, window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        // With typed work in it, a click outside is ignored (Esc and the cross still close).
        let outside = !view.read(cx).has_work(cx);
        dialog
            .close_button(true)
            .overlay_closable(outside)
            .w(zpx(920.0))
            .p_0()
            .framed(
                crate::movable::Frame::resizable("clone", 70, 24),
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

/// The configured start of a fresh dialog: the clone root and the source it opens on.
pub fn start_from(url: &str, where_to: Option<String>, cx: &App) -> Start {
    let prefs = crate::prefs::PrefsStore::get(cx);
    let common = prefs.common();
    let root = where_to.unwrap_or_else(|| {
        common
            .repos
            .clone_root_or_default()
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default()
    });
    let last = prefs.paths().and_then(|p| {
        gitpoulpi_session::CloneSource::load(&gitpoulpi_session::CloneSource::file_in(
            p.config_dir(),
        ))
        .last_profile
    });
    Start {
        url: url.to_string(),
        where_to: root,
        setting: common.repos.clone_start_source.clone(),
        last,
        target: None,
    }
}

/// The footer's keys: `Tab next · Enter clone · Ctrl+B browse · Alt+S sources · Ctrl+U clear field`.
fn hint_line() -> String {
    let km = gitpoulpi_app::keymap::current();
    let pairs: Vec<(String, String)> = vec![
        ("Tab".into(), msg::dialog::HINT_NEXT.get().to_string()),
        ("Enter".into(), msg::clone::HINT_CLONE.get().to_string()),
        (
            km.shown(gitpoulpi_app::keymap::Action::DialogBrowse)
                .to_string(),
            msg::dialog::HINT_BROWSE.get().to_string(),
        ),
        (
            km.shown(gitpoulpi_app::keymap::Action::DialogSources)
                .to_string(),
            msg::clone::HINT_SOURCES.get().to_string(),
        ),
        (
            "Ctrl+U".into(),
            msg::dialog::HINT_CLEAR_FIELD.get().to_string(),
        ),
    ];
    crate::form_dialog::hint_text(&pairs)
}
