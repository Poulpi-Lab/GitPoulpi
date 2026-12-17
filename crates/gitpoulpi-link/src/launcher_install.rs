//! The installation rows' jobs, shared by every frontend: what a job does
//! (become or resign the primary, remove legacy launchers, forget a gone
//! installation, follow a renamed launcher), the machine it works on, and what
//! it came to. Every job blocks (files, the registry, PowerShell on Windows):
//! a frontend runs [`JobMachine::run`] on a thread, as the terminal's Settings
//! does, and reads the config back with [`load_settled`].

use crate::launcher::{self, Env};
use crate::launcher_alias::{rewrite_own, Machine};
use gitpoulpi_app::settings::installation_edit as shared;
use gitpoulpi_config::desktop::{self, folder_menu, InstallCtx, Place};
use gitpoulpi_config::installation::{self, PRIMARY_NAME};
use gitpoulpi_config::Config;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Where the folder-menu machine comes from; the argument is the logo
/// colorway (the icon). Tests give it temp directories and a memory registry.
pub type MakeFolderEnv = Arc<dyn Fn(&str) -> folder_menu::Env + Send + Sync>;

/// What a job runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Job {
    /// Only read what the machine holds.
    Read,
    BecomePrimary,
    Resign,
    RemoveLegacy,
    Forget(Gone),
    /// The launcher name changed (this is the one it had, with the version
    /// when asked): the launchers move to the new names.
    Rename(String),
}

/// An installation whose folder is gone, as Forget needs it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gone {
    pub id: String,
    pub name: String,
    pub aliases: Vec<String>,
    pub submenu: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Primary(String),
    Resigned(String),
    Forgot(String),
    LegacyRemoved(usize),
    /// The launchers followed a new name; the row's own message stays.
    Renamed,
    Failed(String),
}

/// Reads `file`, trying again a few times when it cannot be read for a moment.
pub fn load_settled(file: &Path) -> Option<Config> {
    for attempt in 0..5 {
        if let Ok(config) = Config::load(file) {
            return Some(config);
        }
        if attempt < 4 {
            std::thread::sleep(std::time::Duration::from_millis(40));
        }
    }
    None
}

/// Everything a job needs, owned, so it can leave the input thread.
pub struct JobMachine {
    pub file: Option<PathBuf>,
    pub identity: installation::Identity,
    pub seeded: Config,
    pub setting: String,
    pub launcher: Arc<dyn Fn() -> Env + Send + Sync>,
    pub folder: MakeFolderEnv,
    pub aliases: Arc<dyn Fn() -> Machine + Send + Sync>,
}

impl JobMachine {
    pub fn run(&self, job: Job) -> Done {
        let Some(file) = self.file.clone() else {
            return Done::Failed(shared::no_config_dir());
        };
        match job {
            // Only a read: the thread never runs it.
            Job::Read => Done::LegacyRemoved(0),
            Job::BecomePrimary => self.change_primary(&file, true),
            Job::Resign => self.change_primary(&file, false),
            Job::RemoveLegacy => {
                let env = (self.launcher)();
                let logo = self.logo(&file);
                let removed = launcher::remove_legacy(&env, &(self.folder)(&logo));
                Done::LegacyRemoved(removed)
            }
            Job::Forget(gone) => self.forget(&file, &gone),
            Job::Rename(old) => self.rename(&file, old),
        }
    }

    fn config(&self, file: &Path) -> Config {
        Config::load(file).unwrap_or_default()
    }

    fn logo(&self, file: &Path) -> String {
        launcher::effective_in(&self.config(file), &self.identity, &self.seeded).logo_color
    }

    fn ctx(&self, file: &Path) -> InstallCtx {
        launcher::ctx_in(&self.config(file), &self.identity, &self.seeded)
    }

    /// Becomes (or stops being) the primary: the launchers this installation
    /// has move to the names the new role owns, in one go. The previous primary
    /// keeps its own launchers under its own name.
    fn change_primary(&self, file: &Path, becoming: bool) -> Done {
        let mut env = (self.launcher)();
        // The role as the file has it now, whatever the factory captured.
        env.ctx = self.ctx(file);
        let logo = self.logo(file);
        let mut fe = (self.folder)(&logo);
        fe.ctx = env.ctx.clone();
        let label = launcher::folder_menu_label(&env.ctx.name);
        // What this installation has now, under its current names.
        let had: Vec<Place> = launcher::snapshot(&env, &self.setting, &logo)
            .rows
            .iter()
            .filter(|r| {
                matches!(
                    r.status.state,
                    desktop::State::Installed | desktop::State::Outdated
                )
            })
            .map(|r| r.place)
            .collect();
        let had_folder = folder_menu::has_any_ours(&folder_menu::status(&fe, &label));
        // The launchers under the names of the old role are removed only after
        // the ones of the new role exist: a launcher is always there (Explorer
        // takes seconds to settle a delete followed by a create).
        let (old_ctx, old_fe) = (env.ctx.clone(), fe.clone());
        let handover = if becoming {
            installation::become_primary_in_file(file, &self.identity)
        } else {
            installation::resign_primary_in_file(file, &self.identity.id)
        };
        let handover = match handover {
            Ok(h) => h,
            Err(e) => return Done::Failed(e.to_string()),
        };
        // The previous primary's legacy-named launchers go to its own names.
        if let Some(old) = handover.as_ref().and_then(|h| h.demoted.clone()) {
            if old != self.identity.id {
                let known = env.ctx.known.clone();
                let old_ctx = InstallCtx {
                    short: installation::short_id(&old),
                    name: PRIMARY_NAME.to_string(),
                    primary: Some(old.clone()),
                    id: old,
                    known,
                    alias_claims: Vec::new(),
                    window: None,
                    app: Default::default(),
                };
                let _ = desktop::hand_over_shortcuts(&env.dirs, env.os, &old_ctx);
                let mut old_fe = fe.clone();
                old_fe.ctx = old_ctx;
                let _ = folder_menu::demote(&old_fe);
            }
        }
        let ctx = self.ctx(file);
        let logo = self.logo(file);
        env.ctx = ctx.clone();
        fe.ctx = ctx.clone();
        // The shortcuts move to the names of the new role by a rename, before
        // anything is written: there is no moment without one, whether or not
        // the rewrite below works (Explorer settles a delete followed by a
        // create slowly, and a failed create must not leave nothing).
        let _ = desktop::rename_shortcuts(&env.dirs, env.os, &old_ctx, &ctx);
        let mut installed = Vec::new();
        for place in &had {
            if matches!(
                launcher::run(&env, &self.setting, &logo, launcher::Op::Install(*place)),
                launcher::Done::Installed(_)
            ) {
                installed.push(*place);
            }
        }
        // What is left under the old names goes only where the new one is
        // written (macOS bundles are not renamed).
        for place in &installed {
            let _ = desktop::remove(*place, &env.dirs, env.os, &old_ctx);
        }
        if had_folder {
            let label = launcher::folder_menu_label(&ctx.name);
            let written = folder_menu::install(&fe, &label).is_ok()
                && folder_menu::has_any_ours(&folder_menu::status(&fe, &label));
            if written {
                let _ = folder_menu::remove_replaced(&old_fe, &fe);
            }
        }
        // Launchers left under the plain name (no owner tag) are this
        // installation's now: the sync rewrites them.
        let _ = launcher::sync_shortcuts(&env, &self.setting, &logo);
        // The icons of the names left behind (the window's, or a shortcut's
        // that moved) go unless a pin, a legacy shortcut or another place
        // still names them. After the sync, which re-points the pins first.
        if old_ctx.is_primary() != ctx.is_primary() {
            desktop::release_icons(&env.dirs, env.os, &old_ctx);
        }
        // The alias files this installation made carry the role's own text (the
        // legacy marker is the primary's alone): rewritten now, so they read
        // installed and not outdated. Another installation's are never touched.
        rewrite_own(&(self.aliases)(), &ctx);
        if becoming {
            Done::Primary(ctx.name)
        } else {
            Done::Resigned(ctx.name)
        }
    }

    /// The launcher name changed from `old_name`: this installation's
    /// shortcuts and folder-menu entry move to the new one, in place.
    fn rename(&self, file: &Path, old_name: String) -> Done {
        let env = (self.launcher)();
        let logo = self.logo(file);
        let ctx = self.ctx(file);
        let old = InstallCtx {
            name: old_name,
            ..ctx.clone()
        };
        let mut fe = (self.folder)(&logo);
        fe.ctx = ctx.clone();
        launcher::rename_launchers(&env, &fe, &self.setting, &logo, &old, &ctx);
        Done::Renamed
    }

    /// Forgets a gone installation: its launchers, aliases and folder-menu
    /// entries, then its entry.
    fn forget(&self, file: &Path, gone: &Gone) -> Done {
        let env = (self.launcher)();
        let config = self.config(file);
        let was_primary = config.installation.primary.as_deref() == Some(gone.id.as_str());
        let ctx = InstallCtx {
            id: gone.id.clone(),
            short: installation::short_id(&gone.id),
            name: gone.name.clone(),
            primary: config.installation.primary.clone(),
            known: Vec::new(),
            alias_claims: Vec::new(),
            window: None,
            app: Default::default(),
        };
        for place in env.dirs.places(env.os) {
            let _ = desktop::remove(place, &env.dirs, env.os, &ctx);
        }
        let logo = self.logo(file);
        let mut fe = (self.folder)(&logo);
        fe.ctx = ctx.clone();
        fe.submenu = gone.submenu.clone();
        let _ = folder_menu::remove(&fe);
        let machine = (self.aliases)();
        let alias_env = machine.alias.clone().with_ctx(ctx);
        for name in gone.aliases.iter().filter(|n| !n.is_empty()) {
            let _ = desktop::alias::remove_with_app_path(&alias_env, &*machine.registry, name);
        }
        let id = gone.id.clone();
        let result = installation::set_installation_in_file(file, |i| {
            i.settings.remove(&id);
            if was_primary {
                i.primary = None;
                i.ui_before = None;
            }
        });
        match result {
            Ok(()) => Done::Forgot(gone.name.clone()),
            Err(e) => Done::Failed(e.to_string()),
        }
    }
}
