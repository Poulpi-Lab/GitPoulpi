//! The command alias and "Add GitPoulpi to PATH" model, shared by every
//! frontend (`gitpoulpi_config::desktop::{alias, path}`): the machine an alias
//! or PATH job works on, what a read of it found, the operations and what they
//! came to. The jobs block (Windows spawns PowerShell for the user PATH): a
//! frontend runs them on a thread, as the terminal's Settings does.

use gitpoulpi_config::desktop::alias::{self, Kind, NameError};
use gitpoulpi_config::desktop::path::{self as user_path, UserPath};
use gitpoulpi_config::open_in::Os;
use gitpoulpi_i18n::msg::launcher as t;
use std::sync::Arc;

/// What an alias or PATH job works on; tests give it temp directories.
#[derive(Clone)]
pub struct Machine {
    pub alias: alias::Env,
    pub path: user_path::Env,
    pub user: Arc<dyn UserPath + Send + Sync>,
    /// Windows: App Paths `<alias>.exe` (memory in tests).
    pub registry: gitpoulpi_config::desktop::registry::SharedRegistry,
}

impl Machine {
    /// This machine: no disk access, so cheap enough for the UI thread, but
    /// built on the job's thread like the rest.
    pub fn real() -> Machine {
        let os = Os::current();
        let home = gitpoulpi_config::home_dir().unwrap_or_default();
        let env = |k: &str| std::env::var(k).ok();
        let exe = std::env::current_exe().unwrap_or_default();
        // As the running installation: it touches only its own aliases.
        let cur = gitpoulpi_config::installation::current();
        // The config as it is now (a name or primary change just made).
        let mut alias =
            alias::Env::discover(os, &env, &home, &exe).with_ctx(crate::launcher::this_ctx());
        alias.newest = gitpoulpi_config::dev_mode::launcher_newest_on_disk(&exe);
        let keep = gitpoulpi_config::installation::path_keep(cur, &alias);
        let path = user_path::Env::discover(os, &env, &home, &alias).keeping(keep);
        Machine {
            alias,
            path,
            user: Arc::new(user_path::Registry),
            registry: gitpoulpi_config::desktop::registry::from_env(),
        }
    }
}

/// What a read found.
#[derive(Clone)]
pub struct Snapshot {
    /// The alias name the read was for.
    pub name: String,
    /// `None`: no (valid) name.
    pub alias: Option<alias::Status>,
    /// The same for the add variant (`ui.command_alias_add`).
    pub name_add: String,
    pub alias_add: Option<alias::Status>,
    /// Every alias of ours in the bin directory.
    pub existing: Vec<(String, alias::State)>,
    pub path: Result<user_path::Status, String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Op {
    /// The names to create: the alias, the add variant, whichever are set.
    AliasCreate(Vec<(String, Kind)>),
    AliasRemove,
    PathAdd,
    PathRemove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    AliasCreated(Vec<String>),
    AliasRemoved(Vec<String>),
    PathAdded,
    PathRemoved,
    PathNothing,
    Failed(String),
}

/// Windows: our shims written by an older version are rewritten by
/// themselves ("Shims follow by themselves"), the way the shortcuts are.
/// Best effort: a shim that cannot be rewritten stays `Outdated`.
pub fn sync_shims(machine: &Machine) {
    if machine.alias.os != Os::Windows {
        return;
    }
    for (name, kind, state) in alias::list_kinds(&machine.alias) {
        if state == alias::State::Outdated {
            let _ = alias::create_with_app_path(&machine.alias, &*machine.registry, &name, kind);
        }
    }
}

/// A role change (this installation became the primary, or stopped being it):
/// its own alias files are rewritten to the text of the new role, which
/// differs by the legacy marker only the primary writes. Any system. An alias
/// of another installation reads `Other`, never `Outdated`, so it stays as it is.
pub fn rewrite_own(machine: &Machine, ctx: &gitpoulpi_config::desktop::InstallCtx) {
    let env = machine.alias.clone().with_ctx(ctx.clone());
    for (name, kind, state) in alias::list_kinds(&env) {
        if state == alias::State::Outdated {
            let _ = alias::create_with_app_path(&env, &*machine.registry, &name, kind);
        }
    }
}

pub fn read(machine: &Machine, name: &str, name_add: &str) -> Snapshot {
    sync_shims(machine);
    let valid = alias::validate_name(name).is_ok();
    let valid_add = alias::validate_name(name_add).is_ok();
    Snapshot {
        name: name.to_string(),
        alias: valid.then(|| alias::status(&machine.alias, name)),
        name_add: name_add.to_string(),
        alias_add: valid_add.then(|| alias::status_kind(&machine.alias, name_add, Kind::Add)),
        existing: alias::list(&machine.alias),
        path: user_path::status(&machine.path, &*machine.user),
    }
}

pub fn run(machine: &Machine, op: Op) -> Done {
    match op {
        Op::AliasCreate(names) => {
            let mut made = Vec::new();
            for (name, kind) in names {
                match alias::create_with_app_path(&machine.alias, &*machine.registry, &name, kind) {
                    Ok(_) => made.push(name),
                    Err(e) => return Done::Failed(e),
                }
            }
            Done::AliasCreated(made)
        }
        Op::AliasRemove => {
            let mut removed = Vec::new();
            for (name, _) in alias::list(&machine.alias) {
                match alias::remove_with_app_path(&machine.alias, &*machine.registry, &name) {
                    Ok(true) => removed.push(name),
                    Ok(false) => {}
                    Err(e) => return Done::Failed(e),
                }
            }
            Done::AliasRemoved(removed)
        }
        Op::PathAdd => match user_path::add(&machine.path, &*machine.user) {
            Ok(files) if files.is_empty() => Done::PathNothing,
            Ok(_) => Done::PathAdded,
            Err(e) => Done::Failed(e),
        },
        Op::PathRemove => match user_path::remove(&machine.path, &*machine.user) {
            Ok(files) if files.is_empty() => Done::PathNothing,
            Ok(_) => Done::PathRemoved,
            Err(e) => Done::Failed(e),
        },
    }
}

/// Why the create button has nothing to create.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreateError {
    /// A name that cannot be an alias.
    Name(NameError),
    /// Both names are empty.
    NeedName,
}

/// The create operation for the alias and its add variant: an empty name is
/// "none" for either, only both being empty is a mistake.
pub fn create_op(name: &str, name_add: &str) -> Result<Op, CreateError> {
    let mut names = Vec::new();
    for (name, kind) in [(name, Kind::Open), (name_add, Kind::Add)] {
        match alias::validate_name(name) {
            Ok(()) => names.push((name.to_string(), kind)),
            Err(NameError::Empty) => {}
            Err(e) => return Err(CreateError::Name(e)),
        }
    }
    if names.is_empty() {
        return Err(CreateError::NeedName);
    }
    Ok(Op::AliasCreate(names))
}

/// What a finished job says on the status line.
pub fn done_message(done: &Done) -> String {
    match done {
        Done::AliasCreated(names) => t::done_alias_created(names.join(", ")),
        Done::AliasRemoved(names) if names.is_empty() => t::DONE_ALIAS_NOTHING.get().into(),
        Done::AliasRemoved(names) => t::done_alias_removed(names.join(", ")),
        Done::PathAdded => t::DONE_PATH_ADDED.get().into(),
        Done::PathRemoved => t::DONE_PATH_REMOVED.get().into(),
        Done::PathNothing => t::DONE_PATH_NOTHING.get().into(),
        Done::Failed(e) => t::tools_failed(e),
    }
}
