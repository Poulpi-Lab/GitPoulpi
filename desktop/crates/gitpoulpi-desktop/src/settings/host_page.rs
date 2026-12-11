//! What belongs to the machine on Settings > Launcher and Agents & MCP: the shortcuts the OS offers (one
//! state and Create / Remove per place), the command aliases and PATH, the installation's colour and
//! role (the primary handover), and the MCP access token (masked, copied, rotated).
//!
//! The model and the jobs are the shared ones (`gitpoulpi_link::{launcher, launcher_alias,
//! launcher_install, mcp_security, logo_colors}`); this file reads the machine on a thread when Settings
//! opens (and again when what the read depends on changes), runs every Create / Remove / handover on a
//! thread (Windows spawns PowerShell for a `.lnk` and the user PATH), and turns what came back into rows.
//! A button pressed while a job runs queues behind it. The machine (shortcut folders, the alias folder,
//! the registry) comes through factories so tests point it at temp directories.

use std::sync::Arc;

use gitpoulpi_app::settings::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::desktop::alias::{self, NameError};
use gitpoulpi_config::desktop::folder_menu::{self, Manager};
use gitpoulpi_config::desktop::path as user_path;
use gitpoulpi_config::desktop::{IconSet, Place, State};
use gitpoulpi_config::installation;
use gitpoulpi_config::open_in::Os;
use gitpoulpi_i18n::msg::{launcher as t, mcp_security as mt};
use gitpoulpi_link::launcher::{self, Env};
use gitpoulpi_link::launcher_alias::{self as tools, Machine};
use gitpoulpi_link::launcher_install::{Done as InstallDone, Gone, Job, JobMachine, MakeFolderEnv};
use gitpoulpi_link::mcp_security::McpSecurity;
use gpui_kit::{ClipboardItem, Context, Window};

use super::model::{own_item, Item};
use super::view::SettingsView;
use crate::commands::status::Notice;
use crate::prefs::PrefsStore;

// ---- the names of the buttons ----------------------------------------------------------------------

/// The `Action::Host` names of this module, one per button.
pub const CREATE: [&str; 3] = [
    "launcher.create.launcher",
    "launcher.create.desktop",
    "launcher.create.startmenu",
];
pub const REMOVE: [&str; 3] = [
    "launcher.remove.launcher",
    "launcher.remove.desktop",
    "launcher.remove.startmenu",
];
pub const ALIAS_CREATE: &str = "alias.create";
pub const ALIAS_REMOVE: &str = "alias.remove";
pub const PATH_ADD: &str = "path.add";
pub const PATH_REMOVE: &str = "path.remove";
pub const MCP_COPY: &str = "mcp.copy";
pub const MCP_ROTATE: &str = "mcp.rotate";
pub const MCP_CREATE: &str = "mcp.create";
pub const MCP_SUGGEST: &str = "mcp.suggest_port";
pub const FOLDER_INSTALL: &str = "folder_menu.install";
pub const FOLDER_REMOVE: &str = "folder_menu.remove";
pub const LEGACY_REMOVE: &str = "legacy.remove";
pub const FORGET_GONE: &str = "installation.forget_gone";

fn place_ix(place: Place) -> usize {
    match place {
        Place::Launcher => 0,
        Place::Desktop => 1,
        Place::StartMenu => 2,
    }
}

/// The keys of the rows this module builds without a table entry (the buttons of the rows below the
/// keys), for the tests and the palette.
pub fn is_host_button(name: &str) -> bool {
    CREATE.contains(&name)
        || REMOVE.contains(&name)
        || [
            ALIAS_CREATE,
            ALIAS_REMOVE,
            PATH_ADD,
            PATH_REMOVE,
            MCP_COPY,
            MCP_ROTATE,
            MCP_CREATE,
            MCP_SUGGEST,
            FOLDER_INSTALL,
            FOLDER_REMOVE,
            LEGACY_REMOVE,
            FORGET_GONE,
        ]
        .contains(&name)
}

// ---- what the page shows ---------------------------------------------------------------------------

/// What the machine said, as plain values the rows are built from (the pages are rebuilt from it, so
/// it holds no handle).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct HostFacts {
    /// A job runs (the buttons wait).
    pub busy: bool,
    /// The shortcuts were read.
    pub read: bool,
    /// The state of every place the OS offers.
    pub places: Vec<(Place, Option<State>)>,
    /// The aliases and PATH were read.
    pub tools_read: bool,
    pub alias_text: String,
    pub alias_add_text: Option<String>,
    pub alias_also: Vec<String>,
    /// Why Create is not offered (a name problem, another installation's alias...).
    pub alias_create_blocked: Option<String>,
    pub alias_create_wanted: bool,
    pub alias_any: bool,
    pub alias_warning: Option<String>,
    pub alias_add_warning: Option<String>,
    pub alias_suggest: Option<(String, String)>,
    pub path_text: String,
    pub path_state: Option<user_path::State>,
    pub mcp_has_token: bool,
    pub mcp_masked: String,
    pub mcp_fingerprint: String,
    pub mcp_suggest_busy: bool,
    /// The "Open in GitPoulpi" file-manager menu was read.
    pub folder_read: bool,
    /// One state line per file manager found here (or the OS's one).
    pub folder_text: String,
    /// Why Install / Remove cannot run now (`None`: they can).
    pub folder_install_blocked: Option<String>,
    pub folder_remove_blocked: Option<String>,
    /// Where launchers of an older build sit under the plain name (shown while nobody is the primary).
    pub legacy: Vec<Place>,
    /// The installations whose folder is gone, by name.
    pub gone: Vec<String>,
}

/// The state the jobs keep: the last reads, the running job, the factories of the machine.
pub struct HostJobs {
    launcher: Option<launcher::Snapshot>,
    tools: Option<tools::Snapshot>,
    folder_menu: Option<folder_menu::Status>,
    legacy: Option<Vec<Place>>,
    pub mcp: McpSecurity,
    busy: bool,
    pending: Option<Request>,
    suggesting: bool,
    /// What the reads were made for (a different terminal, colour, name or alias reads again).
    for_key: Option<String>,
    env: Arc<dyn Fn() -> Env + Send + Sync>,
    machine: Arc<dyn Fn() -> Machine + Send + Sync>,
    folder: MakeFolderEnv,
}

/// What a job does before it reads the machine again.
#[derive(Debug, Clone, Default, PartialEq)]
struct Request {
    launcher: Option<launcher::Op>,
    tools: Option<tools::Op>,
    install: Option<Job>,
    /// Install or remove the file-manager menu (`true`: install).
    folder: Option<bool>,
    /// Installations to forget, one after the other.
    forget: Vec<Gone>,
}

/// What a file-manager menu job came to.
enum FolderDone {
    Installed(Vec<Manager>),
    Removed(Vec<Manager>),
    Failed(String),
}

struct Outcome {
    launcher: launcher::Snapshot,
    launcher_done: Option<launcher::Done>,
    tools: tools::Snapshot,
    tools_done: Option<tools::Done>,
    install_done: Vec<InstallDone>,
    folder_menu: folder_menu::Status,
    folder_done: Option<FolderDone>,
    legacy: Vec<Place>,
}

impl Default for HostJobs {
    fn default() -> Self {
        let env: Arc<dyn Fn() -> Env + Send + Sync> = Arc::new(|| Env::real(icon_set));
        let folder = folder_factory(env.clone());
        Self {
            launcher: None,
            tools: None,
            folder_menu: None,
            legacy: None,
            mcp: McpSecurity::read(),
            busy: false,
            pending: None,
            suggesting: false,
            for_key: None,
            env,
            machine: Arc::new(Machine::real),
            folder,
        }
    }
}

/// The program the launcher shortcuts start: this desktop build itself.
pub fn window_exe() -> std::path::PathBuf {
    std::env::current_exe().unwrap_or_default()
}

/// At start: the shortcuts this program made are brought up to date on a thread (an older version's get
/// `--launcher`, a moved exe or a new colour is followed), as the terminal UI does at its start, and then
/// again whenever the desktop colour the title bar wears changes (`launcher_follow`). Never creates one.
/// Settings > Launcher runs the same sync whenever it reads the machine.
///
/// Only this program's own launchers: the terminal UI's launchers of the same installation wear the
/// terminal colour, which the desktop never writes, so they are never touched from here.
pub fn sync_at_start(cx: &mut gpui_kit::App) {
    super::launcher_follow::install(cx, Arc::new(|| Env::real(icon_set).windowed(window_exe())));
    super::launcher_follow::tick(cx);
}

fn folder_factory(env: Arc<dyn Fn() -> Env + Send + Sync>) -> MakeFolderEnv {
    Arc::new(move |logo| folder_env(&env(), logo))
}

/// The file-manager machine of Settings > Launcher. The "Open in" entry is the terminal UI's (it opens the
/// terminal UI, under the terminal UI's label and owner tag), so it is drawn as the terminal UI draws it: its
/// pixel octopus in `terminal_logo`, the terminal colour. Its `gitpoulpi-i<id>-<hash>.ico` is then byte for
/// byte the one the terminal UI writes, and a desktop colour pick never reaches it.
pub fn folder_env(env: &Env, terminal_logo: &str) -> folder_menu::Env {
    let terminal = Env {
        icons: launcher::terminal_icon_set,
        ..env.clone()
    };
    launcher::folder_menu_env(&terminal, Some(terminal_logo))
}

/// `env` for the terminal UI's launchers of this installation: drawn with the terminal UI's pixel octopus
/// (`launcher::terminal_icon_set`), byte for byte what the terminal UI writes, so neither program reads the
/// other's icon as stale.
fn terminal_env(env: Arc<dyn Fn() -> Env + Send + Sync>) -> Arc<dyn Fn() -> Env + Send + Sync> {
    Arc::new(move || Env {
        icons: launcher::terminal_icon_set,
        ..env()
    })
}

/// The smooth octopus of colorway `slug` as the icon set shortcuts use: the vector Poulpi of the About window
/// (`poulpi.rs`) rasterised at the icon sizes, transparent around it.
pub fn icon_set(slug: &str) -> IconSet {
    use gitpoulpi_link::logo_colors as logo;
    let palette = crate::poulpi::Palette::from_way(&logo::ways()[logo::index_of(slug)]);
    let pngs = [16u32, 32, 48, 256]
        .into_iter()
        .map(|side| (side, crate::poulpi_paint::icon_png(palette, side)))
        .filter(|(_, png)| !png.is_empty())
        .collect();
    IconSet { pngs }
}

// ---- the page's own rows -----------------------------------------------------------------------------

fn state_text(state: Option<State>) -> &'static str {
    match state {
        None => t::CHECKING.get(),
        Some(State::NotInstalled) => t::STATE_NONE.get(),
        Some(State::Installed) => t::STATE_INSTALLED.get(),
        Some(State::Outdated) => t::STATE_OUTDATED.get(),
        Some(State::Foreign) => t::STATE_FOREIGN.get(),
    }
}

/// The rows below the keys of the Launcher page: a state line and its button per place, then the alias
/// and PATH state lines and buttons.
pub fn launcher_items(facts: &HostFacts) -> Vec<Item> {
    let mut rows: Vec<Row> = Vec::new();
    // ---- the command aliases ----
    rows.push(Row::plain(
        t::ALIAS_STATUS.get(),
        Control::Info(facts.alias_text.clone()),
        Target::None,
    ));
    if let Some(text) = &facts.alias_add_text {
        rows.push(Row::plain(
            t::ALIAS_ADD_STATUS.get(),
            Control::Info(text.clone()),
            Target::None,
        ));
    }
    if !facts.alias_also.is_empty() {
        rows.push(Row::plain(
            t::ALIAS_ALSO.get(),
            Control::Info(facts.alias_also.join(", ")),
            Target::None,
        ));
    }
    if facts.alias_create_wanted {
        let mut create = Row::button(t::ALIAS_CREATE.get(), Action::Host(ALIAS_CREATE))
            .with_help(t::ALIAS_CREATE_HELP.get());
        if !facts.tools_read {
            create = create.coming(t::CHECKING.get());
        } else if let Some(why) = &facts.alias_create_blocked {
            create = create.coming(why);
        } else if facts.busy {
            create = create.coming(t::WORKING.get());
        }
        rows.push(create);
    }
    if facts.tools_read && facts.alias_any {
        rows.push(Row::button(
            t::ALIAS_REMOVE.get(),
            Action::Host(ALIAS_REMOVE),
        ));
    }
    // ---- PATH ----
    rows.push(Row::plain(
        t::PATH_STATUS.get(),
        Control::Info(facts.path_text.clone()),
        Target::None,
    ));
    if facts.path_state != Some(user_path::State::Added) {
        let mut add = Row::button(t::PATH_ADD.get(), Action::Host(PATH_ADD))
            .with_help(t::PATH_ADD_HELP.get());
        match facts.path_state {
            None => add = add.coming(t::CHECKING.get()),
            Some(user_path::State::OnPath) => add = add.coming(t::PATH_STATE_ON.get()),
            _ => {}
        }
        rows.push(add);
    }
    if matches!(
        facts.path_state,
        Some(user_path::State::Added | user_path::State::Outdated)
    ) {
        rows.push(Row::button(t::PATH_REMOVE.get(), Action::Host(PATH_REMOVE)));
    }
    // ---- the shortcuts of each place, after the alias and PATH rows as in the terminal UI ----
    for (place, state) in &facts.places {
        let label = gitpoulpi_link::launcher::place_label(*place);
        rows.push(Row::plain(
            label,
            Control::Info(state_text(*state).to_string()),
            Target::None,
        ));
        let i = place_ix(*place);
        let installed = matches!(state, Some(State::Installed | State::Outdated));
        let mut button = if installed {
            Row::button(&t::remove(label), Action::Host(REMOVE[i]))
        } else {
            let mut b = Row::button(&t::create(label), Action::Host(CREATE[i]))
                .with_help(t::CREATE_HELP.get());
            match state {
                None => b = b.coming(t::CHECKING.get()),
                Some(State::Foreign) => b = b.coming(t::STATE_FOREIGN.get()),
                _ => {}
            }
            b
        };
        if facts.busy {
            button = button.coming(t::WORKING.get());
        }
        rows.push(button);
    }
    // ---- the file-manager menu: its heading, its state, then Install and Remove on one row with the
    // help of this system, as the terminal UI's `folder_menu_rows` ----
    rows.push(Row::heading(t::FOLDER_MENU_HEADING.get()));
    rows.push(Row::plain(
        t::FOLDER_MENU_STATUS.get(),
        Control::Info(facts.folder_text.clone()),
        Target::None,
    ));
    let mut install = Btn::new(t::FOLDER_MENU_INSTALL.get(), Action::Host(FOLDER_INSTALL));
    let mut remove = Btn::new(t::FOLDER_MENU_REMOVE.get(), Action::Host(FOLDER_REMOVE));
    install.enabled = facts.folder_read && facts.folder_install_blocked.is_none() && !facts.busy;
    remove.enabled = facts.folder_read && facts.folder_remove_blocked.is_none() && !facts.busy;
    let help = if cfg!(windows) {
        t::FOLDER_MENU_HELP_WINDOWS.get()
    } else if cfg!(target_os = "macos") {
        t::FOLDER_MENU_HELP_MACOS.get()
    } else {
        t::FOLDER_MENU_HELP_LINUX.get()
    };
    rows.push(Row::buttons("", vec![install, remove]).with_help(help));
    // ---- legacy launchers and installations that are gone ----
    if !facts.legacy.is_empty() {
        let places: Vec<&str> = facts
            .legacy
            .iter()
            .map(|p| launcher::place_label(*p))
            .collect();
        rows.push(
            Row::plain(
                t::LEGACY.get(),
                Control::Info(t::legacy_found(places.join(", "))),
                Target::None,
            )
            .with_help(t::LEGACY_HELP.get()),
        );
        let mut button = Row::button(t::REMOVE_LEGACY.get(), Action::Host(LEGACY_REMOVE));
        if facts.busy {
            button = button.coming(t::WORKING.get());
        }
        rows.push(button);
    }
    if !facts.gone.is_empty() {
        rows.push(Row::plain(
            &t::other_installation(facts.gone.join(", ")),
            Control::Info(t::other_installation_gone("")),
            Target::None,
        ));
        let mut button = Row::button(t::FORGET.get(), Action::Host(FORGET_GONE));
        if facts.busy {
            button = button.coming(t::WORKING.get());
        }
        rows.push(button);
    }
    rows.into_iter().map(own_item).collect()
}

/// The alias combobox's options: none, the suggestion for this installation.
pub fn alias_options(facts: &HostFacts, add: bool, main: &str) -> Vec<(String, String)> {
    let mut options = vec![(t::ALIAS_NONE.get().to_string(), String::new())];
    let suggested = facts
        .alias_suggest
        .as_ref()
        .map(|(a, b)| if add { b.clone() } else { a.clone() });
    if let Some(name) = suggested.clone() {
        options.push((name.clone(), name));
    }
    if add {
        let derived = format!("{main}a");
        if !main.is_empty()
            && suggested.as_deref() != Some(derived.as_str())
            && alias::validate_name(&derived).is_ok()
        {
            options.push((derived.clone(), derived));
        }
    }
    options
}

/// The access token row: the masked value, Copy and Rotate (Create without a token). The token itself is
/// never drawn.
pub fn token_row(row: &Row, facts: &HostFacts) -> Row {
    let mut value = Btn::new(&facts.mcp_masked, Action::Host(MCP_COPY));
    value.fill = true;
    value.enabled = false;
    let mut copy = Btn::new(mt::COPY.get(), Action::Host(MCP_COPY));
    copy.enabled = facts.mcp_has_token;
    let rotate = if facts.mcp_has_token {
        Btn::new(mt::ROTATE.get(), Action::Host(MCP_ROTATE))
    } else {
        Btn::new(mt::CREATE.get(), Action::Host(MCP_CREATE))
    };
    let mut out = row.clone();
    out.control = Control::Buttons(vec![value, copy, rotate]);
    out.help = Some(mt::TOKEN_HELP.get().to_string());
    out
}

// ---- reading and running -------------------------------------------------------------------------------

impl HostJobs {
    /// Tests point the machine at temp directories (never the real home, registry or shortcuts).
    pub fn set_machine(
        &mut self,
        env: impl Fn() -> Env + Send + Sync + 'static,
        machine: impl Fn() -> Machine + Send + Sync + 'static,
    ) {
        let env: Arc<dyn Fn() -> Env + Send + Sync> = Arc::new(env);
        self.folder = folder_factory(env.clone());
        self.env = env;
        self.machine = Arc::new(machine);
        self.for_key = None;
    }

    /// Tests point the file-manager menu at temp directories and a memory registry.
    pub fn set_folder_machine(
        &mut self,
        folder: impl Fn(&str) -> folder_menu::Env + Send + Sync + 'static,
    ) {
        self.folder = Arc::new(folder);
        self.for_key = None;
    }

    /// Tests keep the token file of the process (an isolated dir) and read it again.
    pub fn read_token(&mut self) {
        self.mcp = McpSecurity::read();
    }
}

fn this_view(store: &PrefsStore) -> installation::Effective {
    installation::effective(store.common(), store.identity())
}

/// What the reads depend on besides the machine.
fn read_key(store: &PrefsStore) -> String {
    let eff = this_view(store);
    format!(
        "{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        store.common().ui.launch_terminal,
        eff.desktop_logo_color,
        eff.logo_color,
        installation::launcher_name(&eff.name, eff.name_with_version, env!("CARGO_PKG_VERSION")),
        eff.primary,
        eff.folder_menu_submenu,
        eff.command_alias,
        eff.command_alias_add
    )
}

/// What the file-manager rows say: one line, the state of every manager found here (or the OS's one).
fn folder_text(status: &folder_menu::Status) -> String {
    let state = |s: State| match s {
        State::NotInstalled => t::STATE_NONE.get(),
        State::Installed => t::STATE_INSTALLED.get(),
        State::Outdated => t::STATE_OUTDATED.get(),
        State::Foreign => t::STATE_FOREIGN.get(),
    };
    if status.unavailable.is_some() {
        return t::FOLDER_MENU_NEEDS_HELPER.get().to_string();
    }
    let shown: Vec<String> = status
        .entries
        .iter()
        .filter(|e| e.detected || e.state != State::NotInstalled)
        .map(|e| format!("{}: {}", e.manager.name(), state(e.state)))
        .collect();
    if shown.is_empty() {
        t::FOLDER_MENU_NONE_DETECTED.get().to_string()
    } else {
        shown.join(", ")
    }
}

/// The other installations whose folder is not there any more, as Forget needs them.
fn gone_installations(store: &PrefsStore) -> Vec<Gone> {
    let me = &store.identity().id;
    store
        .common()
        .installation
        .settings
        .iter()
        .filter(|(id, _)| *id != me)
        .filter(|(_, e)| e.path.is_empty() || !std::path::Path::new(&e.path).exists())
        .filter_map(|(id, _)| {
            let eff = installation::effective_of(store.common(), id)?;
            Some(Gone {
                id: id.clone(),
                name: eff.name.clone(),
                aliases: vec![eff.command_alias.clone(), eff.command_alias_add.clone()],
                submenu: eff.folder_menu_submenu.clone(),
            })
        })
        .collect()
}

fn alias_state_text(state: Option<&alias::Status>, other_owner: Option<String>) -> String {
    match state.map(|s| s.state) {
        None => t::CHECKING.get().to_string(),
        Some(alias::State::NotInstalled) => t::STATE_NONE.get().to_string(),
        Some(alias::State::Installed) => t::ALIAS_CREATED.get().to_string(),
        Some(alias::State::Outdated) => t::ALIAS_OUTDATED.get().to_string(),
        Some(alias::State::Foreign) => t::STATE_FOREIGN.get().to_string(),
        Some(alias::State::Other) => t::alias_used_by(other_owner.unwrap_or_default()),
    }
}

impl SettingsView {
    /// The facts the Launcher and MCP rows are built from, as the jobs and the files say now.
    pub fn host_facts(&self, cx: &gpui_kit::App) -> HostFacts {
        let store = PrefsStore::get(cx);
        let eff = this_view(store);
        let jobs = &self.host;
        let (name, name_add) = (eff.command_alias.clone(), eff.command_alias_add.clone());
        let mut facts = HostFacts {
            busy: jobs.busy,
            mcp_has_token: jobs.mcp.has_token(),
            mcp_masked: jobs.mcp.masked(),
            mcp_fingerprint: jobs.mcp.fingerprint_text(&store.common().mcp),
            mcp_suggest_busy: jobs.suggesting,
            ..HostFacts::default()
        };
        // The shortcuts.
        match &jobs.launcher {
            Some(snap) => {
                facts.read = true;
                facts.places = snap
                    .rows
                    .iter()
                    .map(|r| (r.place, Some(r.status.state)))
                    .collect();
            }
            None => {
                facts.places = Place::for_os(Os::current())
                    .iter()
                    .map(|p| (*p, None))
                    .collect();
            }
        }
        // The file-manager menu, the legacy launchers and the installations that are gone.
        if let Some(status) = &jobs.folder_menu {
            facts.folder_read = true;
            facts.folder_text = folder_text(status);
            let ready = status.unavailable.is_none();
            facts.folder_install_blocked = if !ready {
                Some(t::FOLDER_MENU_NEEDS_HELPER.get().to_string())
            } else if folder_menu::all_installed(status) {
                Some(t::STATE_INSTALLED.get().to_string())
            } else if !status
                .entries
                .iter()
                .any(|e| e.detected && e.state != State::Foreign)
            {
                Some(t::FOLDER_MENU_NONE_DETECTED.get().to_string())
            } else {
                None
            };
            facts.folder_remove_blocked =
                (!folder_menu::has_any_ours(status)).then(|| t::STATE_NONE.get().to_string());
        } else {
            facts.folder_text = t::CHECKING.get().to_string();
        }
        if store.common().installation.primary.is_none() {
            facts.legacy = jobs.legacy.clone().unwrap_or_default();
        }
        facts.gone = gone_installations(store)
            .into_iter()
            .map(|g| g.name)
            .collect();
        // The aliases and PATH.
        let suggestion = if eff.primary {
            Some(("gp".to_string(), "gpa".to_string()))
        } else if store.identity().kind == gitpoulpi_config::Kind::Dev {
            Some(("gpd".to_string(), "gpda".to_string()))
        } else {
            None
        };
        facts.alias_suggest = suggestion;
        let owner_name = |s: &alias::Status| {
            s.owner
                .as_deref()
                .and_then(|id| installation::effective_of(store.common(), id))
                .map(|e| e.name)
                .or_else(|| s.owner.clone())
        };
        match &jobs.tools {
            None => {
                facts.alias_text = t::CHECKING.get().to_string();
                facts.path_text = t::CHECKING.get().to_string();
                facts.alias_create_wanted = true;
            }
            Some(snap) => {
                facts.tools_read = true;
                let main = (snap.name == name).then_some(snap.alias.as_ref()).flatten();
                let add = (snap.name_add == name_add)
                    .then_some(snap.alias_add.as_ref())
                    .flatten();
                let invalid = alias::validate_name(&name).err();
                let invalid_add = alias::validate_name(&name_add).err();
                facts.alias_text = match invalid {
                    Some(e) => shared_alias_error(e),
                    None => alias_state_text(main, main.and_then(owner_name)),
                };
                if !name_add.is_empty() {
                    facts.alias_add_text = Some(match invalid_add {
                        Some(e) => shared_alias_error(e),
                        None => alias_state_text(add, add.and_then(owner_name)),
                    });
                }
                facts.alias_also = snap
                    .existing
                    .iter()
                    .filter(|(n, _)| *n != name && *n != name_add)
                    .map(|(n, _)| n.clone())
                    .collect();
                facts.alias_any = !snap.existing.is_empty();
                let installed =
                    |s: Option<&alias::Status>| s.map(|s| s.state) == Some(alias::State::Installed);
                let main_done = invalid.is_some() || installed(main);
                let add_done = invalid_add.is_some() || installed(add);
                let nothing_named = invalid.is_some() && invalid_add.is_some();
                facts.alias_create_wanted = !(main_done && add_done) || nothing_named;
                facts.alias_create_blocked = if let Some(e) =
                    invalid.filter(|e| *e != NameError::Empty || invalid_add.is_some())
                {
                    Some(shared_alias_error(e))
                } else if let Some(e) = invalid_add.filter(|e| *e != NameError::Empty) {
                    Some(shared_alias_error(e))
                } else if let Some(owner) = [main, add]
                    .into_iter()
                    .flatten()
                    .find(|s| s.state == alias::State::Other)
                {
                    Some(t::alias_used_by(owner_name(owner).unwrap_or_default()))
                } else if [main, add]
                    .into_iter()
                    .flatten()
                    .any(|s| s.state == alias::State::Foreign)
                {
                    Some(t::STATE_FOREIGN.get().to_string())
                } else {
                    None
                };
                let warn = |status: Option<&alias::Status>, name: &str| {
                    status.and_then(|s| {
                        if let Some(path) = &s.shadowed_by {
                            Some(t::alias_shadowed(name, path.display().to_string()))
                        } else if s.powershell_builtin {
                            Some(t::alias_powershell(name))
                        } else {
                            None
                        }
                    })
                };
                facts.alias_warning = warn(main, &name);
                facts.alias_add_warning = warn(add, &name_add);
                match &snap.path {
                    Ok(p) => {
                        facts.path_state = Some(p.state);
                        facts.path_text = match p.state {
                            user_path::State::NotAdded => t::PATH_STATE_NONE.get().into(),
                            user_path::State::Added => t::PATH_STATE_ADDED.get().into(),
                            user_path::State::Outdated => t::PATH_STATE_OUTDATED.get().into(),
                            user_path::State::OnPath => t::PATH_STATE_ON.get().into(),
                        };
                    }
                    Err(e) => facts.path_text = e.clone(),
                }
            }
        }
        facts
    }

    /// Points the jobs at another machine (tests: temp directories, never the real ones) and reads it.
    pub fn set_host_machine(
        &mut self,
        env: impl Fn() -> Env + Send + Sync + 'static,
        machine: impl Fn() -> Machine + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        self.host.set_machine(env, machine);
        self.host_follow(cx);
    }

    /// Points the file-manager menu at another machine (tests) and reads it.
    pub fn set_host_folder(
        &mut self,
        folder: impl Fn(&str) -> folder_menu::Env + Send + Sync + 'static,
        cx: &mut Context<Self>,
    ) {
        self.host.set_folder_machine(folder);
        self.host_follow(cx);
    }

    /// The token file of this process's config folder, read again (tests).
    pub fn host_token(&self) -> Option<String> {
        self.host.mcp.token.clone()
    }

    /// Reads the machine when Settings opens, and again when what the reads depend on changed.
    pub(super) fn host_follow(&mut self, cx: &mut Context<Self>) {
        let key = read_key(PrefsStore::get(cx));
        if self.host.for_key.as_deref() != Some(key.as_str()) && !self.host.busy {
            self.host_start(Request::default(), cx);
        }
    }

    fn host_start(&mut self, request: Request, cx: &mut Context<Self>) {
        if self.host.busy {
            if request != Request::default() {
                self.host.pending = Some(request);
            }
            return;
        }
        let store = PrefsStore::get(cx);
        let key = read_key(store);
        self.host.for_key = Some(key);
        self.host.busy = true;
        let config = store.common().clone();
        let eff = this_view(store);
        let setting = config.ui.launch_terminal.clone();
        // The desktop's own launchers wear the desktop colour; the file-manager entry is the terminal UI's and
        // wears the terminal colour.
        let logo = eff.desktop_logo_color.clone();
        let terminal_logo = eff.logo_color.clone();
        let (name, name_add) = (eff.command_alias.clone(), eff.command_alias_add.clone());
        let job = JobMachine {
            file: store.paths().map(|p| p.config_file()),
            identity: store.identity().clone(),
            seeded: config.clone(),
            setting: setting.clone(),
            // The jobs (primary handover, renames, legacy launchers) act on the terminal UI's launchers of
            // this installation: drawn as the terminal UI draws them, in the terminal colour the job reads
            // from the file, so they never wear the desktop's octopus or colour.
            launcher: terminal_env(self.host.env.clone()),
            folder: self.host.folder.clone(),
            aliases: self.host.machine.clone(),
        };
        let (env, machine) = (self.host.env.clone(), self.host.machine.clone());
        let folder = self.host.folder.clone();
        let label = launcher::folder_menu_label(&this_view(store).name);
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let mut install_done: Vec<InstallDone> =
                        request.install.map(|j| job.run(j)).into_iter().collect();
                    install_done
                        .extend(request.forget.into_iter().map(|g| job.run(Job::Forget(g))));
                    // The file-manager menu: the entry is the same whatever the terminal is.
                    let fenv = folder(&terminal_logo);
                    let folder_done = request.folder.map(|install| {
                        if install {
                            match folder_menu::install(&fenv, &label) {
                                Ok(done) => FolderDone::Installed(done),
                                Err(e) => FolderDone::Failed(e),
                            }
                        } else {
                            match folder_menu::remove(&fenv) {
                                Ok(done) => FolderDone::Removed(done),
                                Err(e) => FolderDone::Failed(e),
                            }
                        }
                    });
                    // The role or the colour may have changed in the file: the shortcuts read it fresh.
                    // The shortcuts made from here start this windowed program, under its own names
                    // (`gitpoulpi-desktop.desktop`, `GitPoulpi Desktop.lnk`): never the terminal's.
                    let (snapshot, launcher_done) = launcher::run_job(
                        env().windowed(window_exe()),
                        &config,
                        &setting,
                        &logo,
                        request.launcher,
                    );
                    let machine = machine();
                    let tools_done = request.tools.map(|op| tools::run(&machine, op));
                    let tools_snapshot = tools::read(&machine, &name, &name_add);
                    let folder_menu = folder_menu::status(&fenv, &label);
                    let legacy = launcher::legacy_places(&env(), &setting);
                    Outcome {
                        launcher: snapshot,
                        launcher_done,
                        tools: tools_snapshot,
                        tools_done,
                        install_done,
                        folder_menu,
                        folder_done,
                        legacy,
                    }
                })
                .await;
            let _ = this.update(cx, |this, cx| this.host_done(outcome, cx));
        })
        .detach();
    }

    fn host_done(&mut self, out: Outcome, cx: &mut Context<Self>) {
        self.host.busy = false;
        self.host.launcher = Some(out.launcher);
        self.host.tools = Some(out.tools);
        self.host.folder_menu = Some(out.folder_menu);
        self.host.legacy = Some(out.legacy);
        let mut text: Option<Notice> = None;
        if let Some(done) = out.folder_done {
            text = Some(match done {
                FolderDone::Installed(m) if m.is_empty() => {
                    Notice::info(t::FOLDER_MENU_NONE_DETECTED.get().to_string())
                }
                FolderDone::Installed(m) => {
                    Notice::info(t::done_folder_menu_installed(folder_menu::names(&m)))
                }
                FolderDone::Removed(m) if m.is_empty() => {
                    Notice::info(t::DONE_FOLDER_MENU_NOTHING.get().to_string())
                }
                FolderDone::Removed(m) => {
                    Notice::info(t::done_folder_menu_removed(folder_menu::names(&m)))
                }
                FolderDone::Failed(e) => Notice::error(t::failed(e)),
            });
        }
        if let Some(done) = out.launcher_done {
            text = Some(match &done {
                launcher::Done::NoTerminal | launcher::Done::Failed(_) => {
                    Notice::error(launcher::done_message(&done))
                }
                _ => Notice::info(launcher::done_message(&done)),
            });
        }
        if let Some(done) = out.tools_done {
            text = Some(match &done {
                tools::Done::Failed(_) => Notice::error(tools::done_message(&done)),
                _ => Notice::info(tools::done_message(&done)),
            });
        }
        let mut forgot: Vec<String> = Vec::new();
        let had_install_job = !out.install_done.is_empty();
        for done in out.install_done {
            if let InstallDone::Forgot(name) = &done {
                forgot.push(name.clone());
                continue;
            }
            let notice = match done {
                InstallDone::Renamed => None,
                InstallDone::Primary(name) => Some(Notice::info(t::done_primary(name))),
                InstallDone::Resigned(name) => Some(Notice::info(t::done_resigned(name))),
                InstallDone::Forgot(_) => None,
                InstallDone::LegacyRemoved(0) => {
                    Some(Notice::info(t::DONE_LEGACY_NOTHING.get().to_string()))
                }
                InstallDone::LegacyRemoved(_) => {
                    Some(Notice::info(t::DONE_LEGACY_REMOVED.get().to_string()))
                }
                InstallDone::Failed(e) => Some(Notice::error(t::failed(e))),
            };
            if notice.is_some() {
                text = notice;
            }
        }
        if !forgot.is_empty() {
            text = Some(Notice::info(t::done_forgot(forgot.join(", "))));
        }
        if had_install_job {
            // The role (and the names) live in the file: read it into the store.
            PrefsStore::check(cx);
        }
        if let Some(text) = text {
            self.message = Some(text);
        }
        if let Some(next) = self.host.pending.take() {
            self.host_start(next, cx);
        } else {
            self.refresh_host_pages(cx);
            // What the reads depend on may have changed while the job ran.
            self.host_follow(cx);
        }
        cx.notify();
    }

    /// Rebuilds the pages from the new facts (the rows hold them).
    fn refresh_host_pages(&mut self, cx: &mut Context<Self>) {
        self.extras.host = self.host_facts(cx);
        self.inputs_stale = true;
        self.build_pages(cx);
        cx.notify();
    }

    /// Called whenever the pages are rebuilt: the facts they are built from first.
    pub(super) fn host_prepare(&mut self, cx: &mut Context<Self>) {
        self.extras.host = self.host_facts(cx);
    }

    // ---- the buttons -------------------------------------------------------------------------

    /// A button of this module. `false`: not one of them.
    pub fn press_host(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !is_host_button(name) {
            return false;
        }
        match name {
            MCP_COPY => self.mcp_copy(cx),
            MCP_ROTATE | MCP_CREATE => {
                let said = self.host.mcp.rotate();
                self.message = Some(Notice::info(said));
                self.refresh_host_pages(cx);
            }
            MCP_SUGGEST => self.suggest_port(cx),
            ALIAS_CREATE => {
                let eff = this_view(PrefsStore::get(cx));
                match tools::create_op(&eff.command_alias, &eff.command_alias_add) {
                    Ok(op) => self.host_job(
                        Request {
                            tools: Some(op),
                            ..Request::default()
                        },
                        cx,
                    ),
                    Err(tools::CreateError::Name(e)) => {
                        self.message = Some(Notice::error(shared_alias_error(e)))
                    }
                    Err(tools::CreateError::NeedName) => {
                        self.message = Some(Notice::error(t::ALIAS_NEED_NAME.get().to_string()))
                    }
                }
            }
            ALIAS_REMOVE => self.host_job(
                Request {
                    tools: Some(tools::Op::AliasRemove),
                    ..Request::default()
                },
                cx,
            ),
            PATH_ADD => self.host_job(
                Request {
                    tools: Some(tools::Op::PathAdd),
                    ..Request::default()
                },
                cx,
            ),
            PATH_REMOVE => self.host_job(
                Request {
                    tools: Some(tools::Op::PathRemove),
                    ..Request::default()
                },
                cx,
            ),
            FOLDER_INSTALL | FOLDER_REMOVE => {
                let install = name == FOLDER_INSTALL;
                self.host_job(
                    Request {
                        folder: Some(install),
                        ..Request::default()
                    },
                    cx,
                );
            }
            LEGACY_REMOVE => self.ask_host(
                gitpoulpi_i18n::msg::settings_screen::confirm_action(t::REMOVE_LEGACY.get()),
                t::REMOVE_LEGACY.get().to_string(),
                Request {
                    install: Some(Job::RemoveLegacy),
                    ..Request::default()
                },
                window,
                cx,
            ),
            FORGET_GONE => {
                let gone = gone_installations(PrefsStore::get(cx));
                if gone.is_empty() {
                    self.message = Some(Notice::info(t::FORGET_NONE.get().to_string()));
                    cx.notify();
                } else {
                    let names: Vec<String> = gone.iter().map(|g| g.name.clone()).collect();
                    self.ask_host(
                        t::forget_confirm(names.join(", ")),
                        t::FORGET.get().to_string(),
                        Request {
                            forget: gone,
                            ..Request::default()
                        },
                        window,
                        cx,
                    );
                }
            }
            other => {
                let create = CREATE.iter().position(|n| *n == other);
                let remove = REMOVE.iter().position(|n| *n == other);
                let places = [Place::Launcher, Place::Desktop, Place::StartMenu];
                let op = match (create, remove) {
                    (Some(i), _) => launcher::Op::Install(places[i]),
                    (_, Some(i)) => launcher::Op::Remove(places[i]),
                    _ => return false,
                };
                self.host_job(
                    Request {
                        launcher: Some(op),
                        ..Request::default()
                    },
                    cx,
                );
            }
        }
        let _ = window;
        true
    }

    /// Asks first (the button is destructive), then runs `request` as one job.
    fn ask_host(
        &mut self,
        question: String,
        yes: String,
        request: Request,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use crate::dialogs::{self, Choice, Spec};
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            Spec {
                title: yes.clone(),
                lines: vec![question],
                choices: vec![
                    Choice::destructive(yes),
                    Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                if ix == 0 {
                    let _ = me.update(cx, |this, cx| this.host_job(request.clone(), cx));
                }
            },
            || {},
        );
    }

    fn host_job(&mut self, request: Request, cx: &mut Context<Self>) {
        self.message = Some(Notice::info(t::WORKING.get().to_string()));
        self.host_start(request, cx);
        self.refresh_host_pages(cx);
    }

    /// Copies the token without ever showing it.
    fn mcp_copy(&mut self, cx: &mut Context<Self>) {
        match self.host.mcp.token.clone() {
            Some(token) => {
                cx.write_to_clipboard(ClipboardItem::new_string(token));
                self.message = Some(Notice::info(mt::TOKEN_COPIED.get().to_string()));
            }
            None => self.message = Some(Notice::error(mt::TOKEN_MISSING.get().to_string())),
        }
        cx.notify();
    }

    /// Looks for a free port on the bind's host (a lookup can block) and saves it.
    fn suggest_port(&mut self, cx: &mut Context<Self>) {
        if self.host.suggesting {
            return;
        }
        let store = PrefsStore::get(cx);
        let own = store
            .common()
            .installation
            .settings
            .get(&store.identity().id)
            .map(|e| e.mcp_bind.clone())
            .unwrap_or_default();
        let bind = gitpoulpi_app::settings::installation_edit::mcp_bind_in_force(
            &own,
            &store.common().mcp.bind,
        );
        self.host.suggesting = true;
        self.message = Some(Notice::info(mt::SUGGEST_PORT_WORKING.get().to_string()));
        cx.notify();
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { gitpoulpi_config::mcp_port::suggest_free_bind(&bind) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.host.suggesting = false;
                match found {
                    Some(bind) => match this.write_mcp_bind(&bind, cx) {
                        Ok(()) => {
                            this.message = Some(Notice::info(mt::suggested(&bind)));
                        }
                        Err(why) => this.message = Some(Notice::error(why)),
                    },
                    None => {
                        this.message =
                            Some(Notice::error(mt::SUGGEST_PORT_FAILED.get().to_string()))
                    }
                }
                this.refresh_host_pages(cx);
            });
        })
        .detach();
    }

    /// Becomes (after asking when another installation is the primary) or resigns the primary role.
    pub fn set_primary(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let store = PrefsStore::get(cx);
        let eff = this_view(store);
        if !on {
            if eff.primary {
                self.host_job(
                    Request {
                        install: Some(Job::Resign),
                        ..Request::default()
                    },
                    cx,
                );
            }
            return;
        }
        if eff.primary {
            return;
        }
        let other = store
            .common()
            .installation
            .primary
            .clone()
            .filter(|id| *id != store.identity().id)
            .and_then(|id| installation::effective_of(store.common(), &id))
            .map(|e| e.name);
        let Some(other) = other else {
            return self.host_job(
                Request {
                    install: Some(Job::BecomePrimary),
                    ..Request::default()
                },
                cx,
            );
        };
        use crate::dialogs::{self, Choice, Spec};
        let me = cx.entity().downgrade();
        dialogs::open(
            window,
            cx,
            Spec {
                title: t::PRIMARY.get().to_string(),
                lines: vec![t::primary_confirm(other)],
                choices: vec![
                    Choice::destructive(t::PRIMARY.get()),
                    Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                if ix == 0 {
                    let _ = me.update(cx, |this, cx| {
                        this.host_job(
                            Request {
                                install: Some(Job::BecomePrimary),
                                ..Request::default()
                            },
                            cx,
                        )
                    });
                }
            },
            || {},
        );
    }

    /// The launcher followed a new name: the shortcuts move to it.
    pub(super) fn host_rename(&mut self, old_name: String, cx: &mut Context<Self>) {
        self.host_start(
            Request {
                install: Some(Job::Rename(old_name)),
                ..Request::default()
            },
            cx,
        );
    }

    /// The desktop's launchers move from `old_name` to the name the config gives them now, on a thread
    /// (a rename of the shortcut files and a rewrite of their text; nothing is created).
    pub(super) fn host_rename_window(&mut self, old_name: String, cx: &mut Context<Self>) {
        let store = PrefsStore::get(cx);
        let setting = store.common().ui.launch_terminal.clone();
        let logo = this_view(store).desktop_logo_color;
        std::thread::spawn(move || {
            let env = Env::real(icon_set).windowed(window_exe());
            let fe = launcher::folder_menu_env(&env, Some(&logo));
            let mut old = env.ctx.clone();
            old.name = old_name;
            let new = env.ctx.clone();
            launcher::rename_launchers(&env, &fe, &setting, &logo, &old, &new);
        });
    }

    /// Where this installation's MCP bind is written: its own entry (the primary only when it already has
    /// an override), else the shared `mcp.bind`.
    fn write_mcp_bind(&mut self, bind: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let store = PrefsStore::get(cx);
        let own = store
            .common()
            .installation
            .settings
            .get(&store.identity().id)
            .map(|e| e.mcp_bind.clone())
            .unwrap_or_default();
        if this_view(store).primary && own.trim().is_empty() {
            return PrefsStore::set_setting(cx, "mcp.bind", bind);
        }
        let bind = bind.to_string();
        self.write_entry(cx, move |entry| entry.mcp_bind = bind)
    }
}

fn shared_alias_error(e: NameError) -> String {
    gitpoulpi_app::settings::installation_edit::alias_error_text(e).to_string()
}

#[cfg(test)]
mod folder_tests {
    use super::*;
    use gitpoulpi_config::desktop::{Dirs, InstallCtx};
    use gitpoulpi_config::open_in::Os;
    use std::path::PathBuf;

    fn temp_env(root: &std::path::Path) -> Env {
        let mut ctx = InstallCtx::legacy();
        ctx.id = "aaaaaaaa11111111".into();
        ctx.short = "i73700653".into();
        Env {
            // The desktop draws its own launchers with the smooth octopus.
            icons: icon_set,
            os: Os::Windows,
            dirs: Dirs {
                assets: root.join("assets"),
                ..Dirs::default()
            },
            exe: PathBuf::from("C:/gp/gitpoulpi-desktop.exe"),
            launch_exe: None,
            newest: false,
            has: Arc::new(|_| false),
            which: Arc::new(|_| None),
            refresh_icon_cache: false,
            ctx,
            submenu: String::new(),
        }
    }

    /// The file-manager entry is the terminal UI's: Settings > Launcher in the desktop draws it as the
    /// terminal UI does (its pixel octopus, the colour it is given), so the `gitpoulpi-i<id>-<hash>.ico` it
    /// leaves is byte for byte the terminal UI's own, never a desktop-drawn icon under the terminal's name.
    #[test]
    fn the_folder_menu_icon_is_the_terminal_uis_own() {
        let tmp = tempfile::tempdir().unwrap();
        let env = temp_env(tmp.path());
        let slug = gitpoulpi_link::logo_colors::ways()[1].slug.clone();
        let fe = folder_env(&env, &slug);
        let terminal = launcher::terminal_icon_set(&slug);
        let ico = fe.ico.expect("Windows verbs carry an .ico");
        assert!(
            std::fs::read(&ico).unwrap() == terminal.ico(),
            "the .ico is the terminal UI's pixel octopus"
        );
        let name = ico.file_name().unwrap().to_string_lossy().into_owned();
        assert!(name.starts_with("gitpoulpi-i73700653-"), "{name}");
        assert!(fe.icon_png.as_deref() == terminal.largest(), "the .png too");
        let files: Vec<_> = std::fs::read_dir(tmp.path().join("assets"))
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(files.len(), 1, "nothing else is written: {files:?}");
    }
}
