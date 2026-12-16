//! The button pinned to the taskbar for this program wears the desktop colour too (Windows).
//!
//! A pinned button draws the icon of its pinned shortcut (`User Pinned\TaskBar`, or the copy Explorer keeps
//! in `User Pinned\ImplicitAppShortcuts`), not the icon the window gives itself: [`crate::window_icon`]
//! repaints the window and its thumbnail, so a pin made from the running window (no Start menu shortcut to
//! copy: the shared launcher sync only re-points pins while a Start menu or Desktop shortcut of ours is
//! there) or one the sync did not recognise stayed in the colour it was pinned with.
//!
//! At start and whenever the colour the title bar draws has held still for
//! [`launcher_follow::DEBOUNCE`](crate::settings::launcher_follow::DEBOUNCE), a thread:
//! - writes the `.ico` of that colour under its per-colour name (`gitpoulpi_config::desktop::ensure_ico_for`,
//!   the name the launchers use: a new colour is a new path, so the shell's icon cache never serves the old
//!   picture for it);
//! - re-points the icon of every pinned shortcut that is ours ([`is_ours`]: our AppUserModelID, or none and
//!   our exe as its target) through `IShellLink` + `IPersistFile` (which keeps the AppUserModelID), then
//!   tells the shell (`SHCNE_UPDATEITEM` per shortcut, `SHCNE_ASSOCCHANGED`). Another program's shortcut is
//!   never written;
//! - deletes the `.ico` files of older colours of this program that no shortcut names any more.
//!
//! Between colour changes the same thread looks at the pin folders every [`POLL`]: a pin made from the
//! running window (Explorer writes a shortcut to the exe with the exe's own icon) gets the colour within
//! seconds. The window carries no relaunch properties (`System.AppUserModel.RelaunchCommand` and its
//! icon): on Windows 11 a window that has them can no longer be pinned at all (checked on a VM, 2026-12-16).
//!
//! Nothing happens until `main` calls [`install`] (through [`crate::window_icon::install`]): no test touches
//! a real shortcut.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use gitpoulpi_config::desktop::{self, Dirs, InstallCtx};
use gitpoulpi_link::launcher::Env;
use gpui_kit::{App, Global};

use crate::settings::launcher_follow::Follow as Debounce;

/// What a pinned shortcut says about itself.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkFacts {
    /// Its `System.AppUserModel.ID`, when it has one.
    pub aumid: Option<String>,
    /// The program it starts.
    pub target: Option<PathBuf>,
}

/// Whether a pinned shortcut is this program's: it carries our AppUserModelID, or it carries none and
/// starts one of our exe spellings. A shortcut with another AppUserModelID is never ours, whatever it starts.
pub fn is_ours(link: &LinkFacts, aumid: &str, exes: &[PathBuf]) -> bool {
    match link
        .aumid
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(id) => !aumid.is_empty() && id.eq_ignore_ascii_case(aumid),
        None => link
            .target
            .as_deref()
            .is_some_and(|t| exes.iter().any(|e| same_path(t, e))),
    }
}

/// Windows paths compare without case and with either slash.
fn same_path(a: &Path, b: &Path) -> bool {
    let norm = |p: &Path| {
        p.to_string_lossy()
            .replace('/', "\\")
            .trim_end_matches('\\')
            .to_lowercase()
    };
    let a = norm(a);
    !a.is_empty() && a == norm(b)
}

/// Whether a shortcut whose icon is `index` of `current` must be re-pointed at `ico`.
pub fn needs_icon(current: &Path, index: i32, ico: &Path) -> bool {
    index != 0 || !same_path(current, ico)
}

/// The `.ico` of colour `slug` for `ctx`, written when missing: its name carries a hash of the picture, so
/// each colour has its own path.
pub fn ico_for(
    dirs: &Dirs,
    ctx: &InstallCtx,
    icons: fn(&str) -> desktop::IconSet,
    slug: &str,
) -> Option<PathBuf> {
    desktop::ensure_ico_for(dirs, &icons(slug), ctx)
}

/// The hex digits of the hash in an icon's name (`<prefix><hash>.ico`).
const HASH_DIGITS: usize = 12;

/// The files of `names` that are icons of `current`'s program in another colour: the same name up to the
/// hash, another hash. Any other file (another program's or installation's icons included) is left out.
pub fn older_icos(current: &Path, names: &[String]) -> Vec<String> {
    let Some(name) = current
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
    else {
        return Vec::new();
    };
    let Some(prefix) = name
        .strip_suffix(".ico")
        .and_then(|stem| stem.get(..stem.len().checked_sub(HASH_DIGITS)?))
        .map(str::to_string)
    else {
        return Vec::new();
    };
    if prefix.is_empty() {
        return Vec::new();
    }
    names
        .iter()
        .filter(|n| **n != name)
        .filter(|n| {
            n.strip_prefix(prefix.as_str())
                .and_then(|r| r.strip_suffix(".ico"))
                .is_some_and(|h| {
                    h.len() == HASH_DIGITS
                        && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
                })
        })
        .cloned()
        .collect()
}

/// Every `.lnk` Explorer keeps for taskbar pins: `User Pinned\TaskBar` and the folders (one deep) of
/// `ImplicitAppShortcuts`. Sorted.
pub fn pinned_lnks(dirs: &Dirs) -> Vec<PathBuf> {
    let mut out = Vec::new();
    if let Some(dir) = dirs.taskbar_pinned.as_ref() {
        lnks_in(dir, &mut out);
    }
    if let Some(dir) = dirs.implicit_pinned.as_ref() {
        lnks_in(dir, &mut out);
        for sub in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if sub.path().is_dir() {
                lnks_in(&sub.path(), &mut out);
            }
        }
    }
    out.sort();
    out
}

fn lnks_in(dir: &Path, out: &mut Vec<PathBuf>) {
    out.extend(
        std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x.eq_ignore_ascii_case("lnk"))),
    );
}

/// Does a shortcut's bytes name `path` (a `.lnk` keeps its strings as ANSI and as UTF-16)?
fn names_file(bytes: &[u8], path: &str) -> bool {
    let utf16: Vec<u8> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let find =
        |needle: &[u8]| !needle.is_empty() && bytes.windows(needle.len()).any(|w| w == needle);
    find(path.as_bytes()) || find(&utf16)
}

/// Deletes the icons of older colours of `current`'s program that no shortcut (pinned, Start menu,
/// Desktop) names any more.
pub fn cleanup(dirs: &Dirs, current: &Path) {
    let Some(folder) = current.parent() else {
        return;
    };
    let names: Vec<String> = std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let older = older_icos(current, &names);
    if older.is_empty() {
        return;
    }
    let mut holders = pinned_lnks(dirs);
    for dir in [dirs.start_menu.as_ref(), dirs.desktop.as_ref()]
        .into_iter()
        .flatten()
    {
        lnks_in(dir, &mut holders);
    }
    let held: Vec<Vec<u8>> = holders
        .iter()
        .filter_map(|p| std::fs::read(p).ok())
        .collect();
    for name in older {
        let path = folder.join(&name);
        let text = path.to_string_lossy();
        if !held.iter().any(|b| names_file(b, &text)) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// How often the thread looks for a new pin of ours between colour changes.
pub const POLL: Duration = Duration::from_secs(3);

/// The exe spellings a pin of ours may start.
fn exes(env: &Env) -> Vec<PathBuf> {
    if env.newest {
        gitpoulpi_config::dev_mode::build_variants(&env.exe)
    } else {
        vec![env.exe.clone()]
    }
}

/// Points every pinned shortcut of ours that is not on `ico` yet at it and tells the shell. Returns the
/// shortcuts written. COM must be initialised on this thread.
pub fn repoint(env: &Env, ico: &Path) -> Vec<PathBuf> {
    let aumid = desktop::terminals::aumid_for(&env.ctx);
    let exes = exes(env);
    let mut changed = Vec::new();
    for lnk in pinned_lnks(&env.dirs) {
        let Some((facts, icon, index)) = imp::read(&lnk) else {
            continue;
        };
        if is_ours(&facts, &aumid, &exes)
            && needs_icon(&icon, index, ico)
            && imp::set_icon(&lnk, ico)
        {
            changed.push(lnk);
        }
    }
    imp::notify(&changed);
    changed
}

/// The whole job for colour `slug`: the `.ico`, our pins, the shell notified, older icons removed. Returns
/// the `.ico`. COM must be initialised on this thread.
pub fn sync(env: &Env, slug: &str) -> Option<PathBuf> {
    let ico = ico_for(&env.dirs, &env.ctx, env.icons, slug)?;
    repoint(env, &ico);
    cleanup(&env.dirs, &ico);
    Some(ico)
}

/// What the pin folders hold: each shortcut with its modification time and size. A new pin, a removed one
/// or one Explorer rewrote changes it.
pub fn pins_state(dirs: &Dirs) -> Vec<(PathBuf, Option<SystemTime>, u64)> {
    pinned_lnks(dirs)
        .into_iter()
        .map(|p| {
            let meta = std::fs::metadata(&p).ok();
            let modified = meta.as_ref().and_then(|m| m.modified().ok());
            let len = meta.map_or(0, |m| m.len());
            (p, modified, len)
        })
        .collect()
}

/// The machine the shortcuts are on (`main`: this program's real one).
pub type MakeEnv = Arc<dyn Fn() -> Env + Send + Sync>;

/// The thread: a full [`sync`] for each colour it is sent (the latest of a burst), a [`repoint`] whenever
/// the pin folders changed in between. Ends when the sender goes (the application quits).
fn run(make_env: MakeEnv, slugs: Receiver<String>) {
    let _com = imp::Com::init();
    let mut current: Option<(Env, PathBuf)> = None;
    let mut seen = Vec::new();
    loop {
        match slugs.recv_timeout(POLL) {
            Ok(mut slug) => {
                while let Ok(later) = slugs.try_recv() {
                    slug = later;
                }
                let env = make_env();
                if let Some(ico) = sync(&env, &slug) {
                    seen = pins_state(&env.dirs);
                    current = Some((env, ico));
                }
            }
            Err(RecvTimeoutError::Timeout) => {
                let Some((env, ico)) = current.as_ref() else {
                    continue;
                };
                let now = pins_state(&env.dirs);
                if now != seen {
                    seen = if repoint(env, ico).is_empty() {
                        now
                    } else {
                        pins_state(&env.dirs)
                    };
                }
            }
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

struct Follower {
    debounce: Debounce,
    slugs: Sender<String>,
}

impl Global for Follower {}

/// Starts following (`main` only): the thread starts, the first [`tick`] sends it the colour.
pub fn install(cx: &mut App, env: MakeEnv) {
    let (slugs, rx) = mpsc::channel();
    let _ = std::thread::Builder::new()
        .name("pinned-icon".into())
        .spawn(move || run(env, rx));
    cx.set_global(Follower {
        debounce: Debounce::default(),
        slugs,
    });
}

/// On the settings timer, with the colour the title bar draws: sends it to the thread once it settled on a
/// new value. Cheap: no disk access on this thread.
pub fn tick(cx: &mut App, slug: &str) {
    if !cx.has_global::<Follower>() {
        return;
    }
    let follower = cx.global_mut::<Follower>();
    if let Some(slug) = follower.debounce.step(slug, Instant::now()) {
        let _ = follower.slugs.send(slug);
    }
}

#[cfg(windows)]
mod imp {
    use std::path::{Path, PathBuf};

    use windows::core::{Interface, BSTR, HSTRING, PCWSTR};
    use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
        COINIT_APARTMENTTHREADED, STGM_READ, STGM_READWRITE,
    };
    use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
    use windows::Win32::UI::Shell::{
        IShellLinkW, SHChangeNotify, ShellLink, SHCNE_ASSOCCHANGED, SHCNE_UPDATEITEM,
        SHCNF_FLUSHNOWAIT, SHCNF_IDLIST, SHCNF_PATHW,
    };

    use super::LinkFacts;

    /// COM on this thread for the guard's life.
    pub(super) struct Com(bool);

    impl Com {
        pub(super) fn init() -> Com {
            // SAFETY: plain initialisation; S_FALSE (already initialised) is balanced too.
            Com(unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }.is_ok())
        }
    }

    impl Drop for Com {
        fn drop(&mut self) {
            if self.0 {
                // SAFETY: balances the successful `CoInitializeEx` of `init`.
                unsafe { CoUninitialize() };
            }
        }
    }

    fn wide_str(buf: &[u16]) -> String {
        let end = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
        String::from_utf16_lossy(&buf[..end])
    }

    /// The shortcut's AppUserModelID and target, and its icon (path, index).
    pub(super) fn read(lnk: &Path) -> Option<(LinkFacts, PathBuf, i32)> {
        // SAFETY: COM is initialised on this thread (`Com`); the buffers outlive the calls.
        unsafe {
            let link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).ok()?;
            let file: IPersistFile = link.cast().ok()?;
            file.Load(&HSTRING::from(lnk), STGM_READ).ok()?;
            let mut target = [0u16; 1024];
            let target = link
                .GetPath(&mut target, std::ptr::null_mut(), 0)
                .ok()
                .map(|_| wide_str(&target))
                .filter(|t| !t.is_empty())
                .map(PathBuf::from);
            let mut icon = [0u16; 1024];
            let mut index = 0;
            if link.GetIconLocation(&mut icon, &mut index).is_err() {
                icon[0] = 0;
            }
            let aumid = link
                .cast::<IPropertyStore>()
                .ok()
                .and_then(|store| store.GetValue(&PKEY_AppUserModel_ID).ok())
                .and_then(|value| BSTR::try_from(&value).ok())
                .map(|b| b.to_string())
                .filter(|s| !s.is_empty());
            Some((
                LinkFacts { aumid, target },
                PathBuf::from(wide_str(&icon)),
                index,
            ))
        }
    }

    /// Points the shortcut's icon at `ico` and saves it (its AppUserModelID and the rest stay).
    pub(super) fn set_icon(lnk: &Path, ico: &Path) -> bool {
        // SAFETY: COM is initialised on this thread (`Com`).
        unsafe {
            let Ok(link) =
                CoCreateInstance::<_, IShellLinkW>(&ShellLink, None, CLSCTX_INPROC_SERVER)
            else {
                return false;
            };
            let Ok(file) = link.cast::<IPersistFile>() else {
                return false;
            };
            file.Load(&HSTRING::from(lnk), STGM_READWRITE).is_ok()
                && link.SetIconLocation(&HSTRING::from(ico), 0).is_ok()
                && file.Save(PCWSTR::null(), true).is_ok()
        }
    }

    /// Tells the shell each of `lnks` changed, then that icons changed.
    pub(super) fn notify(lnks: &[PathBuf]) {
        if lnks.is_empty() {
            return;
        }
        for lnk in lnks {
            let path = HSTRING::from(lnk.as_path());
            // SAFETY: `path` is a NUL-terminated wide string alive for the call.
            unsafe {
                SHChangeNotify(
                    SHCNE_UPDATEITEM,
                    SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
                    Some(path.as_ptr() as *const _),
                    None,
                );
            }
        }
        // SAFETY: no items.
        unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None) };
    }
}

#[cfg(not(windows))]
mod imp {
    use std::path::{Path, PathBuf};

    use super::LinkFacts;

    pub(super) struct Com;

    impl Com {
        pub(super) fn init() -> Com {
            Com
        }
    }

    pub(super) fn read(_lnk: &Path) -> Option<(LinkFacts, PathBuf, i32)> {
        None
    }

    pub(super) fn set_icon(_lnk: &Path, _ico: &Path) -> bool {
        false
    }

    pub(super) fn notify(_lnks: &[PathBuf]) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUMID: &str = "GitPoulpi.I0123456789abcdef";

    fn exes() -> Vec<PathBuf> {
        vec![PathBuf::from(r"C:\Apps\GitPoulpi\gitpoulpi-desktop.exe")]
    }

    fn link(aumid: Option<&str>, target: Option<&str>) -> LinkFacts {
        LinkFacts {
            aumid: aumid.map(str::to_string),
            target: target.map(PathBuf::from),
        }
    }

    #[test]
    fn a_pin_with_our_app_id_is_ours_whatever_it_starts() {
        assert!(is_ours(&link(Some(AUMID), None), AUMID, &exes()));
        assert!(is_ours(
            &link(Some(&AUMID.to_uppercase()), Some(r"C:\elsewhere\x.exe")),
            AUMID,
            &exes()
        ));
    }

    #[test]
    fn a_pin_with_another_app_id_is_never_ours_even_on_our_exe() {
        // The terminal UI of the same installation, another installation, another program.
        for other in ["GitPoulpi", "GitPoulpi.Iffffffffffffffff", "Microsoft.Edge"] {
            assert!(
                !is_ours(
                    &link(
                        Some(other),
                        Some(r"C:\Apps\GitPoulpi\gitpoulpi-desktop.exe")
                    ),
                    AUMID,
                    &exes()
                ),
                "{other}"
            );
        }
    }

    #[test]
    fn a_pin_without_app_id_is_ours_only_when_it_starts_our_exe() {
        assert!(is_ours(
            &link(None, Some("c:/apps/gitpoulpi/GITPOULPI-DESKTOP.EXE")),
            AUMID,
            &exes()
        ));
        assert!(is_ours(
            &link(Some("  "), Some(r"C:\Apps\GitPoulpi\gitpoulpi-desktop.exe")),
            AUMID,
            &exes()
        ));
        assert!(!is_ours(
            &link(None, Some(r"C:\Apps\GitPoulpi\gitpoulpi.exe")),
            AUMID,
            &exes()
        ));
        assert!(!is_ours(&link(None, None), AUMID, &exes()));
        assert!(!is_ours(&link(None, Some("")), AUMID, &[PathBuf::new()]));
    }

    #[test]
    fn a_shortcut_on_another_icon_or_index_is_repointed() {
        let ico = Path::new(r"C:\x\gitpoulpi-desktop-0123456789ab.ico");
        assert!(!needs_icon(ico, 0, ico));
        assert!(!needs_icon(
            Path::new("c:/X/GITPOULPI-DESKTOP-0123456789AB.ICO"),
            0,
            ico
        ));
        assert!(needs_icon(
            Path::new(r"C:\x\gitpoulpi-desktop-ba9876543210.ico"),
            0,
            ico
        ));
        assert!(needs_icon(ico, 1, ico));
        assert!(needs_icon(Path::new(""), 0, ico));
    }

    fn dirs(root: &Path) -> Dirs {
        Dirs {
            applications: root.join("apps"),
            icon_root: root.join("icons"),
            desktop: Some(root.join("Desktop")),
            start_menu: Some(root.join("Programs")),
            mac_apps: root.join("Applications"),
            assets: root.join("assets"),
            taskbar_pinned: Some(root.join("TaskBar")),
            implicit_pinned: Some(root.join("Implicit")),
        }
    }

    fn window_ctx() -> InstallCtx {
        InstallCtx::legacy().for_window()
    }

    #[test]
    fn each_colour_has_its_own_icon_path_and_the_same_colour_keeps_it() {
        let tmp = tempfile::tempdir().unwrap();
        let d = dirs(tmp.path());
        let ctx = window_ctx();
        let ways = gitpoulpi_link::logo_colors::ways();
        let (a, b) = (&ways[0].slug, &ways[1].slug);
        let icons = crate::settings::host_page::icon_set;
        let pa = ico_for(&d, &ctx, icons, a).unwrap();
        let pb = ico_for(&d, &ctx, icons, b).unwrap();
        assert_ne!(pa, pb, "a new colour is a new path");
        assert_eq!(
            ico_for(&d, &ctx, icons, a).unwrap(),
            pa,
            "stable per colour"
        );
        assert_eq!(std::fs::read(&pa).unwrap(), icons(a).ico());
        assert_eq!(std::fs::read(&pb).unwrap(), icons(b).ico());
        assert!(pa.starts_with(&d.assets));
        // The desktop's icon is not the terminal UI's of the same installation.
        let terminal = desktop::ensure_ico_for(&d, &icons(a), InstallCtx::legacy_ref()).unwrap();
        assert_ne!(terminal, pa);
    }

    #[test]
    fn older_colours_are_the_same_name_with_another_hash_only() {
        let current = Path::new("/a/gitpoulpi-desktop-0123456789ab.ico");
        let names: Vec<String> = [
            "gitpoulpi-desktop-0123456789ab.ico",
            "gitpoulpi-desktop-ba9876543210.ico",
            // Another installation's desktop, the terminal UI's, odd names.
            "gitpoulpi-desktop-i1234-ba9876543210.ico",
            "gitpoulpi-ba9876543210.ico",
            "gitpoulpi-desktop-BA9876543210.ico",
            "gitpoulpi-desktop-ba98765432.ico",
            "gitpoulpi-desktop-ba9876543210.png",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(
            older_icos(current, &names),
            vec!["gitpoulpi-desktop-ba9876543210.ico".to_string()]
        );
        assert!(older_icos(Path::new("x.ico"), &names).is_empty());
    }

    #[test]
    fn cleanup_keeps_an_older_icon_a_shortcut_still_names() {
        let tmp = tempfile::tempdir().unwrap();
        let d = dirs(tmp.path());
        std::fs::create_dir_all(&d.assets).unwrap();
        std::fs::create_dir_all(d.taskbar_pinned.as_ref().unwrap()).unwrap();
        let current = d.assets.join("gitpoulpi-desktop-0123456789ab.ico");
        let held = d.assets.join("gitpoulpi-desktop-111111111111.ico");
        let free = d.assets.join("gitpoulpi-desktop-222222222222.ico");
        let other = d.assets.join("gitpoulpi-333333333333.ico");
        for p in [&current, &held, &free, &other] {
            std::fs::write(p, b"ico").unwrap();
        }
        // A pin naming `held` (UTF-16, as a shortcut stores it).
        let utf16: Vec<u8> = held
            .to_string_lossy()
            .encode_utf16()
            .flat_map(u16::to_le_bytes)
            .collect();
        std::fs::write(d.taskbar_pinned.as_ref().unwrap().join("pin.lnk"), utf16).unwrap();
        cleanup(&d, &current);
        assert!(current.exists());
        assert!(held.exists(), "a pin still names it");
        assert!(!free.exists(), "an older colour nothing names");
        assert!(other.exists(), "the terminal UI's icon is never touched");
    }

    #[test]
    fn pinned_shortcuts_are_read_from_both_pin_folders() {
        let tmp = tempfile::tempdir().unwrap();
        let d = dirs(tmp.path());
        let bar = d.taskbar_pinned.clone().unwrap();
        let implicit = d.implicit_pinned.clone().unwrap().join("abc");
        std::fs::create_dir_all(&bar).unwrap();
        std::fs::create_dir_all(&implicit).unwrap();
        for p in [bar.join("a.lnk"), bar.join("b.txt"), implicit.join("c.LNK")] {
            std::fs::write(p, b"").unwrap();
        }
        let mut want = vec![bar.join("a.lnk"), implicit.join("c.LNK")];
        want.sort();
        assert_eq!(pinned_lnks(&d), want);
    }
}
