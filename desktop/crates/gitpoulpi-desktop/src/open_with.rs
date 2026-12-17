//! "Open with..." and "Edit image in..." of a file's context menu: which row a file gets, and the
//! applications the operating system registers for its type (the terminal UI's `open_with`, same rules).
//!
//! The OS's answer comes from `gitpoulpi_config::os_apps`, found on a thread the first time a type is asked
//! about and kept per extension: the menu never waits for it. Whether the row is offered is decided by the
//! name alone before and after the OS answers (a text file never gets it), so no row appears late and shifts
//! the ones under a click aimed below it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use gitpoulpi_app::image_view::info::has_image_extension;
use gitpoulpi_config::os_apps::{self, Found};
use gitpoulpi_i18n::msg;
use tokio::sync::oneshot;

/// Which row the apps of a file's type are offered by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Row {
    /// A picture: the image editors.
    EditImage,
    /// Any other binary type the OS knows an app for.
    OpenWith,
}

impl Row {
    pub fn label(self) -> String {
        match self {
            Row::EditImage => msg::image_edit_in::MENU.get().to_string(),
            Row::OpenWith => msg::open_with::MENU.get().to_string(),
        }
    }
}

/// The row `path`'s menu offers: the image editors for a picture, else "Open with..." when the OS knows an
/// app for a type that is not plain text (or its answer is still on its way).
pub fn row_for(path: &Path) -> Option<Row> {
    if has_image_extension(path) {
        return Some(Row::EditImage);
    }
    menu_offered(&path.to_string_lossy()).then_some(Row::OpenWith)
}

/// Whether a file's context menu offers "Open with...".
pub fn menu_offered(name: &str) -> bool {
    if os_apps::looks_textual(name) {
        return false;
    }
    match lookup(name) {
        None => true,
        Some(found) => !found.textual && !found.apps.is_empty(),
    }
}

/// Whether `file` is a Git LFS pointer: a working-tree file whose content was never downloaded holds only that
/// small text, and a program handed it would show the pointer. Reads at most one pointer's worth of bytes.
pub fn is_lfs_pointer(file: &Path) -> bool {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(file) else {
        return false;
    };
    let mut head = Vec::new();
    let limit = gitpoulpi_core::domain::LFS_POINTER_MAX_BYTES as u64 + 1;
    if f.take(limit).read_to_end(&mut head).is_err() {
        return false;
    }
    head.len() <= gitpoulpi_core::domain::LFS_POINTER_MAX_BYTES
        && gitpoulpi_core::domain::LfsPointer::parse(&head).is_some()
}

type Discover = fn(&str) -> Found;

/// The answers by lookup key (`None` while the lookup runs), and who waits for one.
#[derive(Default)]
struct Slots {
    found: BTreeMap<String, Option<Arc<Found>>>,
    waiters: BTreeMap<String, Vec<oneshot::Sender<Arc<Found>>>>,
    /// Keys whose lookup a test holds pending until it hands the answer over ([`hold`], [`release`]).
    held: BTreeSet<String>,
}

impl Slots {
    /// Keeps `found` for `key` and hands it to everyone waiting for it.
    fn land(&mut self, key: String, found: Arc<Found>) {
        for tx in self.waiters.remove(&key).unwrap_or_default() {
            let _ = tx.send(Arc::clone(&found));
        }
        self.found.insert(key, Some(found));
    }
}

#[derive(Default)]
struct Cache {
    slots: Arc<Mutex<Slots>>,
}

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(Cache::default)
}

/// Tests replace the machine's answer: they never read the real desktop's registrations.
static TEST_DISCOVER: Mutex<Option<Discover>> = Mutex::new(None);

/// Makes every lookup answer `fake` (and forgets what was found before).
pub fn set_discover(fake: Discover) {
    if let Ok(mut slot) = TEST_DISCOVER.lock() {
        *slot = Some(fake);
    }
    if let Ok(mut slots) = cache().slots.lock() {
        let held = std::mem::take(&mut slots.held);
        slots.found.retain(|key, _| held.contains(key));
        slots.held = held;
    }
}

/// Tests: the lookup for `name`'s type stays pending (no thread asks the OS) until [`release`].
pub fn hold(name: &str) {
    let key = os_apps::lookup_key(name);
    if let Ok(mut slots) = cache().slots.lock() {
        slots.found.insert(key.clone(), None);
        slots.held.insert(key);
    }
}

/// Tests: the held lookup for `name`'s type answers `found`, as the OS lookup landing would.
pub fn release(name: &str, found: Found) {
    let key = os_apps::lookup_key(name);
    if let Ok(mut slots) = cache().slots.lock() {
        slots.held.remove(&key);
        slots.land(key, Arc::new(found));
    }
}

fn discover(probe: &str) -> Found {
    if let Some(fake) = TEST_DISCOVER.lock().ok().and_then(|f| *f) {
        return fake(probe);
    }
    use gitpoulpi_config::open_in::Os;
    let env = |k: &str| std::env::var(k).ok();
    match Os::current() {
        Os::Linux => {
            let roots = os_apps::linux::XdgRoots::from_env(&env);
            os_apps::linux::apps_for(probe, &roots, &os_apps::linux::StdFiles)
        }
        Os::Windows => windows_apps(probe, &env),
        Os::Macos => os_apps::macos_apps(),
    }
}

#[cfg(windows)]
fn windows_apps(probe: &str, env: &dyn Fn(&str) -> Option<String>) -> Found {
    os_apps::windows::apps_for(
        &os_apps::extension_of(probe),
        &reg_exe::RegExe::default(),
        env,
    )
}

#[cfg(not(windows))]
fn windows_apps(_probe: &str, _env: &dyn Fn(&str) -> Option<String>) -> Found {
    Found::default()
}

#[cfg(windows)]
mod reg_exe {
    //! The real Windows registry reader: `reg.exe query <key>`, one process per key, answers cached for the
    //! lookup. Only ever called from a lookup thread.
    use std::collections::HashMap;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::sync::Mutex;

    use gitpoulpi_config::os_apps::windows::{parse_reg_query, Registry};

    type Answer = (Vec<String>, Vec<(String, String)>);

    #[derive(Default)]
    pub(super) struct RegExe {
        cache: Mutex<HashMap<String, Answer>>,
    }

    impl RegExe {
        fn query(&self, key: &str) -> Answer {
            let lower = key.to_lowercase();
            if let Some(hit) = self.cache.lock().ok().and_then(|c| c.get(&lower).cloned()) {
                return hit;
            }
            let answer = Command::new("reg")
                .args(["query", key])
                .stdin(Stdio::null())
                .stderr(Stdio::null())
                .creation_flags(0x0800_0000)
                .output()
                .ok()
                .filter(|out| out.status.success())
                .map(|out| parse_reg_query(&String::from_utf8_lossy(&out.stdout)))
                .unwrap_or_default();
            if let Ok(mut cache) = self.cache.lock() {
                cache.insert(lower, answer.clone());
            }
            answer
        }
    }

    impl Registry for RegExe {
        fn subkeys(&self, key: &str) -> Vec<String> {
            self.query(key).0
        }

        fn values(&self, key: &str) -> Vec<(String, String)> {
            self.query(key).1
        }
    }
}

/// The answer for `name`'s type, `None` while the lookup runs (the first ask starts it on a thread).
pub fn lookup(name: &str) -> Option<Arc<Found>> {
    let Ok(mut slots) = cache().slots.lock() else {
        return Some(Arc::new(Found::default()));
    };
    lookup_in(&mut slots, name)
}

/// The answer for `name`'s type as soon as there is one: at once when it is known, else when the lookup
/// lands (an "Open with" list opened before fills itself in, the terminal UI's popup).
pub fn when_found(name: &str) -> oneshot::Receiver<Arc<Found>> {
    let (tx, rx) = oneshot::channel();
    let Ok(mut slots) = cache().slots.lock() else {
        let _ = tx.send(Arc::new(Found::default()));
        return rx;
    };
    match lookup_in(&mut slots, name) {
        Some(found) => {
            let _ = tx.send(found);
        }
        None => slots
            .waiters
            .entry(os_apps::lookup_key(name))
            .or_default()
            .push(tx),
    }
    rx
}

fn lookup_in(slots: &mut Slots, name: &str) -> Option<Arc<Found>> {
    let key = os_apps::lookup_key(name);
    if let Some(found) = slots.found.get(&key) {
        return found.clone();
    }
    slots.found.insert(key.clone(), None);
    // The name the discovery sees keeps the extension (a `Makefile` has none).
    let probe = if os_apps::extension_of(name).is_empty() {
        key.clone()
    } else {
        format!("file.{key}")
    };
    let shared = Arc::clone(&cache().slots);
    std::thread::spawn(move || {
        let found = Arc::new(discover(&probe));
        if let Ok(mut slots) = shared.lock() {
            if !slots.held.contains(&key) {
                slots.land(key, found);
            }
        }
    });
    None
}
