//! The frontend side of desktop shortcuts (`gitpoulpi_config::desktop`), shared
//! by every frontend: the machine (directories, installed terminals, our exe),
//! and the blocking jobs Settings runs on a thread. The icon in the user's logo
//! color is the frontend's to draw: it hands `Env` a function making the
//! [`IconSet`] of a colorway.
//!
//! Nothing here may run on the input thread: [`Env::real`] lists `PATH` and
//! looks at the disk, [`run`] writes files (and spawns PowerShell on Windows).
//! Every directory comes through [`Env`], so tests use temp dirs.

use std::path::PathBuf;
use std::sync::Arc;

use gitpoulpi_config::desktop::{
    self, terminals, Dirs, IconSet, InstallCtx, Place, Request, Status,
};
use gitpoulpi_config::open_in::Os;

type Which = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// What shortcuts are made from.
#[derive(Clone)]
pub struct Env {
    pub os: Os,
    pub dirs: Dirs,
    pub exe: PathBuf,
    /// The program shortcuts run `launch` through (`terminals::launch_helper`);
    /// `None`: they run the terminal command themselves.
    pub launch_exe: Option<PathBuf>,
    /// Dev mode with `ui.launcher_build = "newest"`
    /// (`gitpoulpi_config::dev_mode::launcher_newest`): shortcuts follow the
    /// most recently built `dist` / `release` exe and never read `Outdated`
    /// because the other profile started.
    pub newest: bool,
    /// Is this program (or `app:Name` bundle) installed?
    pub has: Arc<dyn Fn(&str) -> bool + Send + Sync>,
    /// The absolute path of a program on `PATH` (Windows shortcuts need it).
    pub which: Which,
    /// Run `gtk-update-icon-cache` after writing the icon (never in tests).
    pub refresh_icon_cache: bool,
    /// Who writes: the running installation, so launchers, pins, folder-menu
    /// entries and aliases of the others are never touched.
    pub ctx: InstallCtx,
    /// `folder_menu_submenu` of the running installation: the submenu its
    /// folder-menu entry goes into (`""`: the root).
    pub submenu: String,
    /// The pixel octopus in colorway `slug` as the icon set shortcuts use.
    pub icons: fn(&str) -> IconSet,
}

impl Env {
    /// This machine. Blocking: lists every `PATH` directory once.
    pub fn real(icons: fn(&str) -> IconSet) -> Env {
        let os = Os::current();
        let home = gitpoulpi_config::home_dir().unwrap_or_default();
        let dirs = Dirs::discover(os, &|k| std::env::var(k).ok(), &home);
        let on_path = crate::path_lookup::path_lookup();
        let has = move |probe: &str| match probe.strip_prefix("app:") {
            Some(app) => mac_app_exists(app, &home),
            None => on_path(probe) || windows_alias_exists(probe),
        };
        let which = |program: &str| {
            if let Some(alias) = windows_alias(program).filter(|p| p.is_file()) {
                return Some(alias);
            }
            crate::open_in::resolve_program(
                program,
                std::env::var_os("PATH").as_deref(),
                std::env::var("PATHEXT").ok().as_deref(),
                cfg!(windows),
                std::path::Path::new("."),
            )
        };
        // The one `gitpoulpi` executable, also when a `gitpoulpi-tui` stub (or
        // the cargo test bin) is what runs: shortcuts never name the stub.
        let exe =
            gitpoulpi_config::desktop::alias::tui_exe(&std::env::current_exe().unwrap_or_default());
        let newest = gitpoulpi_config::dev_mode::launcher_newest_on_disk(&exe);
        let (ctx, effective) = this_view();
        Env {
            ctx,
            submenu: effective.folder_menu_submenu,
            os,
            dirs,
            launch_exe: terminals::launch_helper(os, &exe, &|p| p.is_file()),
            exe,
            newest,
            has: Arc::new(has),
            which: Arc::new(which),
            // Tests and scripted runs set this to keep helper programs out of it.
            refresh_icon_cache: std::env::var_os("GITPOULPI_DESKTOP_NO_HOOKS").is_none(), // i18n-english
            icons,
        }
    }

    /// The terminals installed here, as `(id, label)`.
    pub fn terminals(&self) -> Vec<(&'static str, &'static str)> {
        terminals::installed(self.os, &*self.has)
            .iter()
            .map(|t| (t.id, t.label))
            .collect()
    }

    /// The id a `ui.launch_terminal` value means here.
    pub fn resolve(&self, setting: &str) -> Option<&'static str> {
        terminals::resolve(setting, self.os, &*self.has)
    }

    /// The terminal the shortcuts are written for: the resolved one, or none
    /// needed (`""`) when they start a windowed program ([`Env::windowed`]).
    fn shortcut_terminal(&self, setting: &str) -> Option<&'static str> {
        match self.ctx.app {
            desktop::App::Window => Some(""),
            desktop::App::Terminal => self.resolve(setting),
        }
    }

    /// This environment for the shortcuts of the windowed program `exe` (the
    /// desktop build): they start `exe` itself, with no terminal and no launch
    /// helper, under that program's own names and owner tag
    /// ([`InstallCtx::for_window`]), so the terminal shortcuts stay untouched.
    /// `newest` is kept: in dev mode the desktop's `dist` and `release` builds
    /// (`desktop/target/<profile>/`) are one launcher, the shortcut names the
    /// newest and the program hands a start over to the newest build itself.
    pub fn windowed(mut self, exe: PathBuf) -> Env {
        self.ctx = self.ctx.for_window();
        self.exe = exe;
        self.launch_exe = None;
        self
    }

    /// This environment for the terminal program's shortcuts of the
    /// installation the windowed program `window_exe` belongs to
    /// ([`terminal_exe_beside`]), drawn with `icons`: what the desktop
    /// program uses to bring the terminal launchers' icons to the colour
    /// picked in its About window ([`refresh_icons`] only, never a rewrite of
    /// their command line).
    pub fn terminal_beside(
        mut self,
        window_exe: &std::path::Path,
        icons: fn(&str) -> IconSet,
    ) -> Env {
        self.exe = terminal_exe_beside(window_exe);
        self.launch_exe = terminals::launch_helper(self.os, &self.exe, &|p| p.is_file());
        self.icons = icons;
        self
    }
}

/// The terminal program's icon: the pixel octopus in colorway `slug` (the
/// sprite of `logo_colors`, each sprite pixel scaled up, transparent around
/// it), as the icon set its shortcuts use. Shared so the desktop program can
/// rewrite the terminal launchers' icons when its About pick changes the
/// installation's colour: both must draw the same bytes, or each start of
/// the other would read the icon as stale.
pub fn terminal_icon_set(slug: &str) -> IconSet {
    use crate::logo_colors as colors;
    /// Side of the frame the sprite is drawn at before scaling down.
    const FRAME: u32 = 128;
    let way = &colors::ways()[colors::index_of(slug)];
    let sprite = colors::sprite_rgba(way, FRAME, 1.0, false, 0.0, (0, 0));
    let mut pngs = Vec::new();
    for side in [16u32, 32, 48, 256] {
        let mut data = vec![0u8; (side * side * 4) as usize];
        for y in 0..side {
            for x in 0..side {
                let (sx, sy) = (x * FRAME / side, y * FRAME / side);
                let at = ((sy * FRAME + sx) * 4) as usize;
                if sprite[at + 3] > 0 {
                    let to = ((y * side + x) * 4) as usize;
                    data[to..to + 3].copy_from_slice(&sprite[at..at + 3]);
                    data[to + 3] = 255;
                }
            }
        }
        if let Some(png) = rgba_png(side, &data) {
            pngs.push((side, png));
        }
    }
    IconSet { pngs }
}

/// `side` x `side` RGBA pixels as PNG bytes (the cheap compression level: a
/// few flat colours).
fn rgba_png(side: u32, data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, side, side);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(data).ok()?;
    }
    Some(out)
}

/// The terminal program of the installation the windowed program
/// `window_exe` belongs to: `gitpoulpi` beside it (an installation), else, for
/// a build of a checkout's desktop workspace (`<checkout>/desktop/target/<profile>/`),
/// the same profile's build of the checkout (`<checkout>/target/<profile>/`).
/// Both are the checkout's one dev installation, so they wear one colour.
pub fn terminal_exe_beside(window_exe: &std::path::Path) -> PathBuf {
    let beside = gitpoulpi_config::desktop::alias::tui_exe(window_exe);
    if beside != window_exe {
        return beside;
    }
    let name = format!("gitpoulpi{}", std::env::consts::EXE_SUFFIX);
    let profile = window_exe.parent().and_then(|d| d.file_name());
    match (
        gitpoulpi_config::dev_mode::build_root(window_exe),
        gitpoulpi_config::dev_mode::checkout_root(window_exe),
        profile,
    ) {
        (Some(build), Some(checkout), Some(profile)) if build != checkout => {
            checkout.join("target").join(profile).join(name)
        }
        _ => window_exe.with_file_name(name),
    }
}

fn mac_app_exists(app: &str, home: &std::path::Path) -> bool {
    [
        PathBuf::from("/Applications"),
        PathBuf::from("/System/Applications/Utilities"),
        home.join("Applications"), // i18n-english
    ]
    .iter()
    .any(|d| d.join(format!("{app}.app")).is_dir())
}

/// Windows Terminal is an "app execution alias" in `WindowsApps`, which the
/// `PATH` listing may not see as a file.
fn windows_alias(program: &str) -> Option<PathBuf> {
    if !cfg!(windows) || program != "wt" {
        return None;
    }
    let local = std::env::var_os("LOCALAPPDATA")?;
    Some(PathBuf::from(local).join("Microsoft/WindowsApps/wt.exe"))
}

fn windows_alias_exists(program: &str) -> bool {
    windows_alias(program).is_some_and(|p| p.exists())
}

/// The version a launcher name carries when the setting asks for it.
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// This installation's effective values in `config`. A config file lacking
/// this installation's entry (a pinned id keeps its seeded entry in memory
/// only) falls back to the entry `seeded` holds. Pure.
pub fn effective_in(
    config: &gitpoulpi_config::Config,
    identity: &gitpoulpi_config::installation::Identity,
    seeded: &gitpoulpi_config::Config,
) -> gitpoulpi_config::installation::Effective {
    if config.installation.settings.contains_key(&identity.id) {
        return gitpoulpi_config::installation::effective(config, identity);
    }
    let mut merged = config.clone();
    if let Some(entry) = seeded.installation.settings.get(&identity.id) {
        merged
            .installation
            .settings
            .insert(identity.id.clone(), entry.clone());
    }
    gitpoulpi_config::installation::effective(&merged, identity)
}

/// The writer context of installation `identity` in `config`: the effective
/// launcher name (with `<major>.<minor>` when the installation asks), the
/// primary and every known installation. A config lacking the installation's
/// entry (a pinned id keeps it in memory only) falls back to `seeded`'s.
pub fn ctx_in(
    config: &gitpoulpi_config::Config,
    identity: &gitpoulpi_config::installation::Identity,
    seeded: &gitpoulpi_config::Config,
) -> InstallCtx {
    let eff = effective_in(config, identity, seeded);
    let mut merged;
    let config = if config.installation.settings.contains_key(&identity.id) {
        config
    } else {
        merged = config.clone();
        if let Some(entry) = seeded.installation.settings.get(&identity.id) {
            merged
                .installation
                .settings
                .insert(identity.id.clone(), entry.clone());
        }
        &merged
    };
    let mut ctx = InstallCtx::from_config(config, identity, &|path| {
        !path.is_empty() && std::path::Path::new(path).exists()
    });
    ctx.name =
        gitpoulpi_config::installation::launcher_name(&eff.name, eff.name_with_version, VERSION);
    if let Some(w) = ctx.window.as_mut() {
        w.name = gitpoulpi_config::installation::desktop_launcher_name(
            &eff.desktop_name,
            eff.name_with_version,
            VERSION,
        );
        w.legacy = format!("{} Desktop", ctx.name);
    }
    ctx
}

/// The running installation as a writer, from the config as it is now.
/// Blocking: reads `config.toml` and looks at the disk. The identity is the
/// one `installation::current()` worked out once at startup.
pub fn this_ctx() -> InstallCtx {
    this_view().0
}

/// The writer context and the effective values of the running installation,
/// from one read of the config as it is now. Blocking.
pub fn this_view() -> (InstallCtx, gitpoulpi_config::installation::Effective) {
    let cur = gitpoulpi_config::installation::current();
    let loaded = cur
        .config_file
        .as_deref()
        .and_then(|f| gitpoulpi_config::Config::load(f).ok());
    match loaded {
        Some(config) => (
            ctx_in(&config, &cur.identity, &cur.config),
            effective_in(&config, &cur.identity, &cur.config),
        ),
        None => (cur.ctx.clone(), cur.effective.clone()),
    }
}

/// The label of the folder-menu entry of an installation called `name`:
/// "Open in GitPoulpi" for the primary, "Open in <name>" for the others, so
/// every installation's entry is told apart.
pub fn folder_menu_label(name: &str) -> String {
    if name == gitpoulpi_config::installation::PRIMARY_NAME {
        gitpoulpi_i18n::msg::launcher::FOLDER_MENU_LABEL
            .get()
            .to_string()
    } else {
        gitpoulpi_i18n::msg::launcher::folder_menu_label_named(name)
    }
}

/// A shortcut row as Settings shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row {
    pub place: Place,
    pub status: Status,
}

/// What a background job learned about the machine.
#[derive(Clone)]
pub struct Snapshot {
    pub terminals: Vec<(&'static str, &'static str)>,
    /// The terminal `auto` / the setting resolves to now.
    pub resolved: Option<&'static str>,
    pub rows: Vec<Row>,
}

/// One action on one shortcut.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Op {
    Install(Place),
    Remove(Place),
}

/// What an [`Op`] came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    Installed(Place),
    Removed(Place),
    NothingToRemove(Place),
    NoTerminal,
    Failed(String),
}

/// Reads the state of every shortcut here; icons that are stale (the logo
/// color changed) are rewritten on the way, which is cheap and spawns nothing.
pub fn snapshot(env: &Env, setting: &str, logo: &str) -> Snapshot {
    snapshot_with(env, setting, logo, true)
}

/// [`snapshot`]; with `heal` false a stale icon is only reported
/// (`icon_stale`), nothing is written.
pub fn snapshot_with(env: &Env, setting: &str, logo: &str, heal: bool) -> Snapshot {
    let terminals = env.terminals();
    let resolved = env.resolve(setting);
    let icons = (env.icons)(logo);
    let mut rows = Vec::new();
    for place in env.dirs.places(env.os) {
        let status = match env.shortcut_terminal(setting) {
            Some(terminal) => {
                let terminal_exe = terminal_exe(env, terminal);
                let req = request(env, terminal, terminal_exe.as_deref(), &icons);
                let mut status = desktop::status(place, &env.dirs, &req);
                if heal
                    && status.icon_stale
                    && status.state != desktop::State::Foreign
                    && desktop::refresh_icon(&env.dirs, &req).is_ok()
                {
                    status.icon_stale = false;
                }
                status
            }
            None => Status {
                state: desktop::State::NotInstalled,
                icon_stale: false,
            },
        };
        rows.push(Row { place, status });
    }
    Snapshot {
        terminals,
        resolved,
        rows,
    }
}

/// Rewrites the icon of every shortcut we made whose icon is not the one
/// colorway `logo` makes; true when at least one was rewritten. Nothing is
/// written when no shortcut is installed or the file there is not ours
/// (`Status` reads `NotInstalled` / `Foreign` with `icon_stale` false).
/// The shortcut itself is untouched: only the icon file changes, so the
/// `.desktop` `Icon=` name and the `.lnk` target stay valid. Blocking.
pub fn refresh_icons(env: &Env, setting: &str, logo: &str) -> bool {
    // The terminal only matters to `state`; the icon check does not read it.
    let terminal = env.resolve(setting).unwrap_or("");
    let terminal_exe = (!terminal.is_empty())
        .then(|| terminal_exe(env, terminal))
        .flatten();
    let icons = (env.icons)(logo);
    let req = request(env, terminal, terminal_exe.as_deref(), &icons);
    let stale = env.dirs.places(env.os).into_iter().any(|place| {
        let status = desktop::status(place, &env.dirs, &req);
        status.icon_stale && status.state != desktop::State::Foreign
    });
    stale && desktop::refresh_icon(&env.dirs, &req).is_ok()
}

/// Brings every shortcut we made up to date with the settings: one whose
/// state is `Outdated` (another terminal chosen, the exe moved) is rewritten
/// in place, our copies pinned to the taskbar get the current command line
/// (`--launcher` included), then stale icons are refreshed. True when anything was written.
/// A `NotInstalled` or `Foreign` shortcut is never touched: this never
/// creates. Blocking.
pub fn sync_shortcuts(env: &Env, setting: &str, logo: &str) -> bool {
    let mut changed = false;
    // Launchers an older build named `<terminal name> Desktop` move to the desktop's own name, once.
    if env.ctx.app == desktop::App::Window {
        if let Some(w) = env.ctx.window.as_ref() {
            // Only where the new name's file is missing (Windows and macOS name the file after the launcher);
            // Linux's one file is rewritten in place by the loop below.
            let missing = snapshot(env, setting, logo)
                .rows
                .iter()
                .any(|r| r.status.state == desktop::State::NotInstalled);
            if missing && w.legacy != env.ctx.name {
                let mut old = env.ctx.clone();
                old.name = w.legacy.clone();
                let fe = folder_menu_env(env, Some(logo));
                changed |= rename_launchers(env, &fe, setting, logo, &old, &env.ctx);
            }
        }
    }
    if let Some(terminal) = env.shortcut_terminal(setting) {
        let terminal_exe = terminal_exe(env, terminal);
        let icons = (env.icons)(logo);
        let req = request(env, terminal, terminal_exe.as_deref(), &icons);
        for place in env.dirs.places(env.os) {
            if desktop::status(place, &env.dirs, &req).state == desktop::State::Outdated
                && desktop::install(place, &env.dirs, &req).is_ok()
            {
                changed = true;
            }
        }
        // Windows: a copy pinned to the taskbar keeps the command line it
        // was pinned with, whatever state the Start menu entry is in.
        changed |= desktop::sync_pinned(&env.dirs, &req);
    }
    // The file-manager entries that are ours follow the exe too (and the
    // icon); a missing one is never created.
    let label = folder_menu_label(&env.ctx.name);
    changed |= desktop::folder_menu::sync(&folder_menu_env(env, Some(logo)), &label)
        .is_ok_and(|done| !done.is_empty());
    refresh_icons(env, setting, logo) || changed
}

/// This installation's launchers follow a change of its launcher name (the
/// name itself, or the version in it): the shortcuts it has move to the new
/// names by a rename (Windows names the file after the launcher), their text
/// and the folder-menu label are rewritten, and nothing is created that was
/// not there. A launcher is always there: the rename comes first, the rewrite
/// after. The primary's launchers keep the plain names, so a role whose name
/// did not change is a no-op. True when anything moved or was rewritten.
/// Blocking.
pub fn rename_launchers(
    env: &Env,
    fe: &desktop::folder_menu::Env,
    setting: &str,
    logo: &str,
    old: &InstallCtx,
    new: &InstallCtx,
) -> bool {
    if old.name == new.name {
        return false;
    }
    let mut env = env.clone();
    env.ctx = old.clone();
    let had: Vec<Place> = snapshot(&env, setting, logo)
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
    let mut changed =
        desktop::rename_shortcuts(&env.dirs, env.os, old, new).is_ok_and(|moved| !moved.is_empty());
    env.ctx = new.clone();
    for place in &had {
        changed |= matches!(
            run(&env, setting, logo, Op::Install(*place)),
            Done::Installed(_)
        );
    }
    // macOS bundles are named after the launcher and are not renamed: the one
    // under the old name goes once the new one is written.
    if env.os == Os::Macos {
        for place in &had {
            let _ = desktop::remove(*place, &env.dirs, env.os, old);
        }
    }
    let mut fe = fe.clone();
    fe.ctx = new.clone();
    changed |= desktop::folder_menu::sync(&fe, &folder_menu_label(&new.name))
        .is_ok_and(|done| !done.is_empty());
    changed
}

pub fn terminal_exe(env: &Env, terminal: &str) -> Option<PathBuf> {
    let program = terminals::find(env.os, terminal)?.probe;
    (!program.is_empty() && !program.starts_with("app:"))
        .then(|| (env.which)(program))
        .flatten()
}

pub fn request<'a>(
    env: &'a Env,
    terminal: &'a str,
    terminal_exe: Option<&'a std::path::Path>,
    icons: &'a IconSet,
) -> Request<'a> {
    Request {
        os: env.os,
        exe: &env.exe,
        terminal,
        terminal_exe,
        launch_exe: env.launch_exe.as_deref(),
        newest: env.newest,
        icons,
        ctx: &env.ctx,
        refresh_icon_cache: env.refresh_icon_cache,
    }
}

/// The folder-menu machine (`gitpoulpi_config::desktop::folder_menu`) for
/// `env`: the same exe, `PATH` probe and hook switch, the real registry (or the
/// test file), and the icon in colorway `logo` when one is given (Install
/// needs it, a status read does not). Blocking: it reads the disk.
pub fn folder_menu_env(env: &Env, logo: Option<&str>) -> desktop::folder_menu::Env {
    let home = gitpoulpi_config::home_dir().unwrap_or_default();
    let mut fe = desktop::folder_menu::Env::discover(
        env.os,
        &|k| std::env::var(k).ok(),
        &home,
        &env.exe,
        env.has.clone(),
        desktop::registry::from_env(),
    );
    fe.icon_png = logo.and_then(|l| (env.icons)(l).largest().map(<[u8]>::to_vec));
    // Windows: the verbs show the installation's colour `.ico`.
    fe.ico = logo
        .filter(|_| env.os == gitpoulpi_config::open_in::Os::Windows)
        .and_then(|l| desktop::ensure_ico_for(&env.dirs, &(env.icons)(l), &env.ctx));
    fe.refresh_hooks = env.refresh_icon_cache;
    fe.ctx = env.ctx.clone();
    fe.submenu = env.submenu.clone();
    fe
}

/// The places holding a launcher an older GitPoulpi made under the plain name
/// (the legacy marker, no owner tag). Blocking.
pub fn legacy_places(env: &Env, setting: &str) -> Vec<Place> {
    let legacy = InstallCtx::legacy();
    let terminal = env.resolve(setting).unwrap_or("");
    let terminal_exe = (!terminal.is_empty())
        .then(|| terminal_exe(env, terminal))
        .flatten();
    let icons = IconSet::default();
    let mut req = request(env, terminal, terminal_exe.as_deref(), &icons);
    req.ctx = &legacy;
    env.dirs
        .places(env.os)
        .into_iter()
        .filter(|place| {
            matches!(
                desktop::status(*place, &env.dirs, &req).state,
                desktop::State::Installed | desktop::State::Outdated
            )
        })
        .collect()
}

/// The key of the entry that says the legacy-launchers note was shown.
const LEGACY_NOTE_KEY: &str = "legacy_note_shown";

/// Whether the one-time note about legacy launchers is due: nobody is the
/// primary, such launchers exist and the note was never shown. Marks it shown
/// in this installation's entry when it is due. Blocking.
pub fn legacy_note_due(env: &Env, setting: &str) -> bool {
    if env.ctx.primary.is_some() {
        return false;
    }
    let cur = gitpoulpi_config::installation::current();
    let Some(file) = cur.config_file.as_deref() else {
        return false;
    };
    let shown = gitpoulpi_config::Config::load(file)
        .ok()
        .and_then(|c| c.installation.settings.get(&cur.identity.id).cloned())
        .is_some_and(|e| e.extra.contains_key(LEGACY_NOTE_KEY));
    if shown || legacy_places(env, setting).is_empty() {
        return false;
    }
    let (id, base) = (
        cur.identity.id.clone(),
        cur.config
            .installation
            .settings
            .get(&cur.identity.id)
            .cloned(),
    );
    gitpoulpi_config::set_installation_in_file(file, |i| {
        let entry = i
            .settings
            .entry(id)
            .or_insert_with(|| base.unwrap_or_default());
        entry
            .extra
            .insert(LEGACY_NOTE_KEY.to_string(), toml::Value::Boolean(true));
    })
    .is_ok()
}

/// Deletes the legacy launchers (shortcuts and the folder-menu entries made
/// under the plain name, untagged); how many were removed. Blocking.
pub fn remove_legacy(env: &Env, folder: &desktop::folder_menu::Env) -> usize {
    let legacy = InstallCtx::legacy();
    let mut removed = 0;
    for place in env.dirs.places(env.os) {
        if desktop::remove(place, &env.dirs, env.os, &legacy) == Ok(true) {
            removed += 1;
        }
    }
    let mut fe = folder.clone();
    fe.ctx = legacy;
    removed += desktop::folder_menu::remove(&fe).map_or(0, |done| done.len());
    removed
}

/// Runs `op`. Blocking.
pub fn run(env: &Env, setting: &str, logo: &str, op: Op) -> Done {
    match op {
        Op::Remove(place) => match desktop::remove(place, &env.dirs, env.os, &env.ctx) {
            Ok(true) => Done::Removed(place),
            Ok(false) => Done::NothingToRemove(place),
            Err(e) => Done::Failed(e),
        },
        Op::Install(place) => {
            let Some(terminal) = env.shortcut_terminal(setting) else {
                return Done::NoTerminal;
            };
            let icons = (env.icons)(logo);
            let terminal_exe = terminal_exe(env, terminal);
            let req = request(env, terminal, terminal_exe.as_deref(), &icons);
            match desktop::install(place, &env.dirs, &req) {
                Ok(_) => Done::Installed(place),
                Err(e) => Done::Failed(e),
            }
        }
    }
}

/// A place's name in the UI language ("Applications" for the macOS launcher).
pub fn place_label(place: Place) -> &'static str {
    use gitpoulpi_i18n::msg::launcher as t;
    match (place, Os::current()) {
        (Place::Launcher, Os::Macos) => t::PLACE_APPLICATIONS.get(),
        (Place::Launcher, _) => t::PLACE_LAUNCHER.get(),
        (Place::Desktop, _) => t::PLACE_DESKTOP.get(),
        (Place::StartMenu, _) => t::PLACE_START_MENU.get(),
    }
}

/// What a finished shortcut job says on the status line.
pub fn done_message(done: &Done) -> String {
    use gitpoulpi_i18n::msg::launcher as t;
    match done {
        Done::Installed(p) => t::done_created(place_label(*p)),
        Done::Removed(p) => t::done_removed(place_label(*p)),
        Done::NothingToRemove(p) => t::done_nothing(place_label(*p)),
        Done::NoTerminal => t::NO_TERMINAL.get().to_string(),
        Done::Failed(e) => t::failed(e),
    }
}

/// One shortcut job, as Settings runs it on a thread: `op` first when there
/// is one, then every shortcut of ours is brought up to date (it never reads
/// "outdated"), then the machine is read. `config` decides dev mode's
/// "newest build". Blocking.
pub fn run_job(
    mut env: Env,
    config: &gitpoulpi_config::Config,
    setting: &str,
    logo: &str,
    op: Option<Op>,
) -> (Snapshot, Option<Done>) {
    env.newest = gitpoulpi_config::dev_mode::launcher_newest(config, &env.exe);
    let done = op.map(|op| run(&env, setting, logo, op));
    sync_shortcuts(&env, setting, logo);
    (snapshot(&env, setting, logo), done)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_env(root: &std::path::Path, has: fn(&str) -> bool) -> Env {
        Env {
            os: Os::Linux,
            dirs: Dirs {
                applications: root.join("applications"),
                icon_root: root.join("icons/hicolor"),
                desktop: None,
                ..Dirs::default()
            },
            exe: root.join("bin/gitpoulpi"),
            launch_exe: Some(root.join("bin/gitpoulpi")),
            newest: false,
            has: Arc::new(has),
            which: Arc::new(|_| None),
            refresh_icon_cache: false,
            ctx: InstallCtx::legacy(),
            submenu: String::new(),
            icons: |_| IconSet {
                pngs: vec![(256, vec![1, 2, 3])],
            },
        }
    }

    /// `exe` as the entry's `Exec=` line writes it: a Windows path is quoted.
    fn exec_line_path(exe: &std::path::Path) -> String {
        desktop::exec_quote(&exe.display().to_string())
    }

    /// `<root>` as a GitPoulpi checkout with its desktop workspace, and the
    /// desktop program's `dist` and `release` builds (`release` newer).
    fn desktop_builds(root: &std::path::Path) -> (PathBuf, PathBuf) {
        std::fs::write(root.join("Cargo.toml"), "[workspace]\n").unwrap();
        std::fs::create_dir_all(root.join("crates/gitpoulpi-tui")).unwrap();
        let ws = root.join("desktop");
        let mut out = Vec::new();
        for (profile, age) in [("dist", 100), ("release", 10)] {
            let dir = ws.join("target").join(profile);
            std::fs::create_dir_all(&dir).unwrap();
            let exe = dir.join("gitpoulpi-desktop");
            let file = std::fs::File::create(&exe).unwrap();
            file.set_modified(std::time::SystemTime::now() - std::time::Duration::from_secs(age))
                .unwrap();
            out.push(exe);
        }
        std::fs::write(ws.join("Cargo.toml"), "[workspace]\n").unwrap();
        (out[0].clone(), out[1].clone())
    }

    #[test]
    fn a_windowed_env_keeps_newest_mode() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = temp_env(tmp.path(), |_| false);
        env.newest = true;
        let env = env.windowed(tmp.path().join("bin/gitpoulpi-desktop"));
        assert!(env.newest);
    }

    #[test]
    fn the_terminal_program_of_a_desktop_build_is_its_installations() {
        let tmp = tempfile::tempdir().unwrap();
        let exe = |p: &str| {
            tmp.path()
                .join(p)
                .with_extension(std::env::consts::EXE_EXTENSION)
        };
        // An installation: `gitpoulpi` beside the desktop program.
        std::fs::create_dir_all(tmp.path().join("app")).unwrap();
        std::fs::write(exe("app/gitpoulpi"), b"").unwrap();
        assert_eq!(
            terminal_exe_beside(&exe("app/gitpoulpi-desktop")),
            exe("app/gitpoulpi")
        );
        // A build of a checkout's desktop workspace: the checkout's build of the same profile.
        let co = tmp.path().join("co");
        std::fs::create_dir_all(&co).unwrap();
        let (dist, release) = desktop_builds(&co);
        assert_eq!(terminal_exe_beside(&dist), exe("co/target/dist/gitpoulpi"));
        assert_eq!(
            terminal_exe_beside(&release),
            exe("co/target/release/gitpoulpi")
        );
        let env = temp_env(tmp.path(), |_| false).terminal_beside(&release, terminal_icon_set);
        assert_eq!(env.exe, exe("co/target/release/gitpoulpi"));
        assert_eq!(env.ctx.app, desktop::App::Terminal);
    }

    #[test]
    fn the_terminal_icon_is_one_picture_per_colourway() {
        let ways = crate::logo_colors::ways();
        let a = terminal_icon_set(&ways[0].slug);
        let sides: Vec<u32> = a.pngs.iter().map(|(s, _)| *s).collect();
        assert_eq!(sides, [16, 32, 48, 256]);
        assert_eq!(
            a.pngs,
            terminal_icon_set(&ways[0].slug).pngs,
            "stable bytes"
        );
        if let Some(b) = ways.get(1) {
            assert_ne!(a.pngs, terminal_icon_set(&b.slug).pngs);
        }
    }

    #[test]
    fn in_newest_mode_a_desktop_launcher_names_the_newest_build_and_either_build_keeps_it() {
        let tmp = tempfile::tempdir().unwrap();
        let (dist, release) = desktop_builds(tmp.path());
        let mut config = gitpoulpi_config::Config::default();
        config.ui.launcher_build = gitpoulpi_config::LauncherBuild::Newest;
        // The `dist` build is the one running Settings.
        let env = temp_env(tmp.path(), |_| false).windowed(dist.clone());
        let (snap, done) = run_job(
            env.clone(),
            &config,
            "auto",
            "violet",
            Some(Op::Install(Place::Launcher)),
        );
        assert_eq!(done, Some(Done::Installed(Place::Launcher)));
        assert_eq!(snap.rows[0].status.state, desktop::State::Installed);
        let entry = tmp.path().join("applications/gitpoulpi-desktop.desktop");
        let text = std::fs::read_to_string(&entry).unwrap();
        assert!(
            text.contains(&format!("\nExec={} --launcher\n", exec_line_path(&release))),
            "{text}"
        );
        // Either build starting reads it as up to date: no rewrite.
        for exe in [&dist, &release] {
            let env = temp_env(tmp.path(), |_| false).windowed(exe.clone());
            let (snap, _) = run_job(env, &config, "auto", "violet", None);
            assert_eq!(snap.rows[0].status.state, desktop::State::Installed);
            assert_eq!(std::fs::read_to_string(&entry).unwrap(), text);
        }
        // Without newest the other build reads it as outdated.
        let env = temp_env(tmp.path(), |_| false).windowed(dist.clone());
        let snap = snapshot(&env, "auto", "violet");
        assert_eq!(snap.rows[0].status.state, desktop::State::Outdated);
    }

    #[test]
    fn a_windowed_env_writes_the_programs_own_launcher_with_no_terminal_installed() {
        let tmp = tempfile::tempdir().unwrap();
        let gui = tmp.path().join("bin/gitpoulpi-desktop");
        // No terminal at all: the terminal launcher cannot be made.
        let tui = temp_env(tmp.path(), |_| false);
        assert!(matches!(
            run(&tui, "auto", "violet", Op::Install(Place::Launcher)),
            Done::NoTerminal
        ));
        let env = temp_env(tmp.path(), |_| false).windowed(gui.clone());
        assert!(matches!(
            run(&env, "auto", "violet", Op::Install(Place::Launcher)),
            Done::Installed(Place::Launcher)
        ));
        let text =
            std::fs::read_to_string(tmp.path().join("applications/gitpoulpi-desktop.desktop"))
                .unwrap();
        assert!(
            text.contains(&format!("\nExec={} --launcher\n", exec_line_path(&gui))),
            "{text}"
        );
        assert!(
            text.contains("\nStartupWMClass=gitpoulpi-desktop\n"),
            "{text}"
        );
        assert!(!tmp.path().join("applications/gitpoulpi.desktop").exists());
        let snap = snapshot(&env, "auto", "violet");
        assert_eq!(snap.rows[0].status.state, desktop::State::Installed);
    }

    #[test]
    fn the_sync_gives_a_windowed_launcher_of_an_older_version_the_launcher_flag() {
        let tmp = tempfile::tempdir().unwrap();
        let gui = tmp.path().join("bin/gitpoulpi-desktop");
        let env = temp_env(tmp.path(), |_| false).windowed(gui.clone());
        assert!(matches!(
            run(&env, "auto", "violet", Op::Install(Place::Launcher)),
            Done::Installed(Place::Launcher)
        ));
        let entry = tmp.path().join("applications/gitpoulpi-desktop.desktop");
        let current = std::fs::read_to_string(&entry).unwrap();
        // What an older version wrote: the same entry with no `--launcher`.
        let old = current.replace(" --launcher\n", "\n");
        assert_ne!(old, current);
        std::fs::write(&entry, &old).unwrap();
        assert!(sync_shortcuts(&env, "auto", "violet"), "rewritten");
        assert_eq!(std::fs::read_to_string(&entry).unwrap(), current);
        assert!(
            !sync_shortcuts(&env, "auto", "violet"),
            "nothing left to do"
        );
    }

    #[test]
    fn a_desktop_launcher_an_older_build_named_after_the_terminal_one_takes_the_desktops_own_name()
    {
        let tmp = tempfile::tempdir().unwrap();
        let gui = tmp.path().join("bin/gitpoulpi-desktop");
        // What an older build wrote: `<terminal name> Desktop`.
        let mut terminal = temp_env(tmp.path(), |_| false);
        terminal.ctx.name = "GitPoulpi (portable)".to_string();
        let old_env = terminal.windowed(gui.clone());
        assert!(matches!(
            run(&old_env, "auto", "violet", Op::Install(Place::Launcher)),
            Done::Installed(Place::Launcher)
        ));
        let entry = tmp.path().join("applications/gitpoulpi-desktop.desktop");
        let before = std::fs::read_to_string(&entry).unwrap();
        let legacy = old_env.ctx.name.clone();
        assert!(before.contains(&format!("\nName={legacy}\n")), "{before}");
        // The config now gives the desktop its own name.
        let mut env = old_env.clone();
        env.ctx.name = "GitPoulpi Desktop".to_string();
        env.ctx.window = Some(desktop::WindowNames {
            name: "GitPoulpi Desktop".to_string(),
            legacy: legacy.clone(),
        });
        assert!(sync_shortcuts(&env, "auto", "violet"), "renamed");
        let after = std::fs::read_to_string(&entry).unwrap();
        assert!(after.contains("\nName=GitPoulpi Desktop\n"), "{after}");
        assert!(!after.contains(&format!("Name={legacy}\n")), "{after}");
        let entries: Vec<_> = std::fs::read_dir(tmp.path().join("applications"))
            .unwrap()
            .flatten()
            .collect();
        assert_eq!(entries.len(), 1, "no orphan entry: {entries:?}");
        assert!(!sync_shortcuts(&env, "auto", "violet"), "settled");
    }
}
