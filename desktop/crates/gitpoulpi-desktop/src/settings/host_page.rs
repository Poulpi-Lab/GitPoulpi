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
use gitpoulpi_config::desktop::path as user_path;
use gitpoulpi_config::desktop::{IconSet, Place, State};
use gitpoulpi_config::installation;
use gitpoulpi_config::open_in::Os;
use gitpoulpi_i18n::msg::{launcher as t, mcp_security as mt};
use gitpoulpi_link::launcher::{self, Env};
use gitpoulpi_link::launcher_alias::{self as tools, Machine};
use gitpoulpi_link::launcher_install::{Done as InstallDone, Job, JobMachine, MakeFolderEnv};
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
    /// Installed terminals as `(id, label)`.
    pub terminals: Vec<(String, String)>,
    /// What `auto` stands for here (a terminal's label).
    pub auto_label: Option<String>,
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
}

/// The state the jobs keep: the last reads, the running job, the factories of the machine.
pub struct HostJobs {
    launcher: Option<launcher::Snapshot>,
    tools: Option<tools::Snapshot>,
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
}

struct Outcome {
    launcher: launcher::Snapshot,
    launcher_done: Option<launcher::Done>,
    tools: tools::Snapshot,
    tools_done: Option<tools::Done>,
    install_done: Option<InstallDone>,
}

impl Default for HostJobs {
    fn default() -> Self {
        let env: Arc<dyn Fn() -> Env + Send + Sync> = Arc::new(|| Env::real(icon_set));
        let for_folder = env.clone();
        Self {
            launcher: None,
            tools: None,
            mcp: McpSecurity::read(),
            busy: false,
            pending: None,
            suggesting: false,
            for_key: None,
            env,
            machine: Arc::new(Machine::real),
            folder: Arc::new(move |logo| launcher::folder_menu_env(&for_folder(), Some(logo))),
        }
    }
}

/// The pixel octopus of colorway `slug` as the icon set shortcuts use: the 16 x 16 sprite scaled to the
/// icon sizes, transparent where the sprite is empty.
pub fn icon_set(slug: &str) -> IconSet {
    use gitpoulpi_link::logo_colors as logo;
    let way = &logo::ways()[logo::index_of(slug)];
    let rows = logo::grid();
    let pal = |ch: char| -> Option<(u8, u8, u8)> {
        Some(match ch {
            'O' | 'K' => logo::hex(&way.ink),
            'P' => logo::hex(&way.body),
            'L' => logo::hex(&way.light),
            'W' => (255, 255, 255),
            'C' => logo::hex(&way.cheek),
            'T' => logo::hex(&way.tips[0]),
            'R' => logo::hex(&way.tips[1]),
            'S' => logo::hex(&way.tips[2]),
            'B' => logo::hex(&way.tips[3]),
            _ => return None,
        })
    };
    let mut pngs = Vec::new();
    for side in [16u32, 32, 48, 256] {
        let mut data = vec![0u8; (side * side * 4) as usize];
        for y in 0..side {
            let row: Vec<char> = rows
                .get((y * 16 / side) as usize)
                .map(|r| r.chars().collect())
                .unwrap_or_default();
            for x in 0..side {
                if let Some((r, g, b)) = row.get((x * 16 / side) as usize).copied().and_then(pal) {
                    let at = ((y * side + x) * 4) as usize;
                    data[at..at + 4].copy_from_slice(&[r, g, b, 255]);
                }
            }
        }
        let mut out = Vec::new();
        let written = {
            let mut encoder = png::Encoder::new(&mut out, side, side);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            encoder
                .write_header()
                .and_then(|mut w| w.write_image_data(&data))
                .is_ok()
        };
        if written {
            pngs.push((side, out));
        }
    }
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
    rows.into_iter().map(own_item).collect()
}

/// The `ui.launch_terminal` row's options: the automatic choice (with what it resolves to), the OS
/// default and every installed terminal.
pub fn terminal_options(facts: &HostFacts) -> Vec<(String, String)> {
    let auto = match &facts.auto_label {
        Some(name) => t::terminal_auto_is(name),
        None => t::TERMINAL_AUTO.get().to_string(),
    };
    let mut options = vec![
        (auto, "auto".to_string()),
        (
            t::TERMINAL_OS_DEFAULT.get().to_string(),
            "default".to_string(),
        ),
    ];
    options.extend(
        facts
            .terminals
            .iter()
            .map(|(id, label)| (label.clone(), id.clone())),
    );
    options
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
        let for_folder = env.clone();
        self.env = env;
        self.machine = Arc::new(machine);
        self.folder = Arc::new(move |logo| launcher::folder_menu_env(&for_folder(), Some(logo)));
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
        "{}\n{}\n{}\n{}\n{}\n{}\n{}",
        store.common().ui.launch_terminal,
        eff.logo_color,
        installation::launcher_name(&eff.name, eff.name_with_version, env!("CARGO_PKG_VERSION")),
        eff.primary,
        eff.folder_menu_submenu,
        eff.command_alias,
        eff.command_alias_add
    )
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
                facts.terminals = snap
                    .terminals
                    .iter()
                    .map(|(i, l)| (i.to_string(), l.to_string()))
                    .collect();
                facts.auto_label = snap.resolved.map(|id| {
                    snap.terminals
                        .iter()
                        .find(|(i, _)| *i == id)
                        .map_or(id, |(_, label)| *label)
                        .to_string()
                });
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
        let logo = eff.logo_color.clone();
        let (name, name_add) = (eff.command_alias.clone(), eff.command_alias_add.clone());
        let job = JobMachine {
            file: store.paths().map(|p| p.config_file()),
            identity: store.identity().clone(),
            seeded: config.clone(),
            setting: setting.clone(),
            launcher: self.host.env.clone(),
            folder: self.host.folder.clone(),
            aliases: self.host.machine.clone(),
        };
        let (env, machine) = (self.host.env.clone(), self.host.machine.clone());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let outcome = cx
                .background_executor()
                .spawn(async move {
                    let install_done = request.install.map(|j| job.run(j));
                    // The role or the colour may have changed in the file: the shortcuts read it fresh.
                    let (snapshot, launcher_done) =
                        launcher::run_job(env(), &config, &setting, &logo, request.launcher);
                    let machine = machine();
                    let tools_done = request.tools.map(|op| tools::run(&machine, op));
                    let tools_snapshot = tools::read(&machine, &name, &name_add);
                    Outcome {
                        launcher: snapshot,
                        launcher_done,
                        tools: tools_snapshot,
                        tools_done,
                        install_done,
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
        let mut text: Option<Notice> = None;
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
        if let Some(done) = out.install_done {
            let notice = match done {
                InstallDone::Renamed => None,
                InstallDone::Primary(name) => Some(Notice::info(t::done_primary(name))),
                InstallDone::Resigned(name) => Some(Notice::info(t::done_resigned(name))),
                InstallDone::Forgot(name) => Some(Notice::info(t::done_forgot(name))),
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
        self.pages = super::model::pages_with(PrefsStore::get(cx), &self.extras);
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
                highlight_first: false,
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
