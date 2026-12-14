//! What Settings says about git in WSL, and when it looks.
//!
//! **Reading never runs anything.** [`WslChecker::status`] answers from what
//! is known; the Settings rows, the palette and the search build their rows
//! from it as often as they like (on every frame, every focus change, every
//! re-read of the settings files) without starting a process.
//!
//! **Looking is explicit.** [`WslChecker::check`] runs `wsl.exe --list`
//! once on a background thread (`detect::list_check`): the frontend calls
//! it when the Git backend page is shown (once per distribution per opening
//! of Settings) or when git in WSL is picked. It never runs a command inside
//! the distribution: that starts the WSL virtual machine, and with WSLg its
//! window takes the keyboard focus. Nothing re-checks on a timer.
//!
//! **git's version** comes from the runner's own connection (`connect_wsl`
//! records it, [`super::last_found`]): until a git command has run in the
//! distribution, Settings says "not checked yet" ([`WslStatus::Found`]).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use gitpoulpi_core::domain::{WslStatus, WslUnavailableReason};

use super::detect::{self, WslRun};

/// Where this checker looks.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Not Windows: git in WSL cannot run here, nothing is ever run.
    NotHere,
    /// Never looks, knows nothing (the unit tests' rows).
    Inert,
    /// Runs its [`WslRun`] when asked.
    Live,
}

/// What the last real connection found about a distribution's git.
type Known = dyn Fn(&str) -> Option<WslStatus> + Send + Sync;

#[derive(Default, Clone)]
struct Entry {
    /// The last answer.
    last: Option<WslStatus>,
    /// A check is running.
    checking: bool,
}

/// Settings' view of git in WSL (see the module docs).
pub struct WslChecker {
    mode: Mode,
    run: Arc<WslRun>,
    known: Arc<Known>,
    entries: Arc<Mutex<HashMap<String, Entry>>>,
}

impl WslChecker {
    /// The process's checker: the real `wsl.exe` on Windows, nothing
    /// elsewhere.
    pub fn global() -> Arc<WslChecker> {
        static GLOBAL: OnceLock<Arc<WslChecker>> = OnceLock::new();
        Arc::clone(GLOBAL.get_or_init(|| Arc::new(Self::real())))
    }

    fn real() -> Self {
        let mode = if cfg!(windows) {
            Mode::Live
        } else {
            Mode::NotHere
        };
        Self::with(mode, Self::real_run(), Arc::new(super::last_found))
    }

    #[cfg(windows)]
    fn real_run() -> Arc<WslRun> {
        Arc::new(detect::run_wsl)
    }

    #[cfg(not(windows))]
    fn real_run() -> Arc<WslRun> {
        Arc::new(|_: &[&str]| Err(WslUnavailableReason::NotWindows))
    }

    fn with(mode: Mode, run: Arc<WslRun>, known: Arc<Known>) -> Self {
        Self {
            mode,
            run,
            known,
            entries: Arc::default(),
        }
    }

    /// A checker that runs `run` for `wsl.exe` whatever the platform, with
    /// no git version known: what the tests count calls with.
    pub fn with_runner(run: Arc<WslRun>) -> Self {
        Self::with(Mode::Live, run, Arc::new(|_: &str| None))
    }

    /// A checker that never looks and knows nothing (every answer `None`).
    pub fn inert() -> Self {
        Self::with(
            Mode::Inert,
            Arc::new(|_: &[&str]| Err(WslUnavailableReason::NotInstalled)),
            Arc::new(|_: &str| None),
        )
    }

    fn key(setting: &str) -> String {
        setting.trim().to_string()
    }

    /// What is known about the distribution `setting` names (empty: WSL's
    /// default). Never runs anything. `None`: not looked at yet, or the
    /// first look is running. Off Windows: unavailable, not Windows.
    pub fn status(&self, setting: &str) -> Option<WslStatus> {
        match self.mode {
            Mode::NotHere => Some(WslStatus::Unavailable(WslUnavailableReason::NotWindows)),
            Mode::Inert => None,
            Mode::Live => self
                .entries
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .get(&Self::key(setting))
                .and_then(|e| e.last.clone()),
        }
    }

    /// Looks again at the distribution `setting` names: `wsl.exe --list`
    /// on a background thread (a no-op while a look at it runs, and off
    /// Windows). The answer replaces the last one when it is there.
    pub fn check(&self, setting: &str) {
        if self.mode != Mode::Live {
            return;
        }
        let key = Self::key(setting);
        {
            let mut entries = self.entries.lock().unwrap_or_else(|e| e.into_inner());
            let entry = entries.entry(key.clone()).or_default();
            if entry.checking {
                return;
            }
            entry.checking = true;
        }
        let (run, known, entries) = (
            Arc::clone(&self.run),
            Arc::clone(&self.known),
            Arc::clone(&self.entries),
        );
        std::thread::spawn(move || {
            let found = detect::list_check(&*run, &key, &*known);
            let mut entries = entries.lock().unwrap_or_else(|e| e.into_inner());
            let entry = entries.entry(key).or_default();
            entry.last = Some(found);
            entry.checking = false;
        });
    }

    /// Whether a look is running (the tests wait for it).
    pub fn busy(&self) -> bool {
        self.entries
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .any(|e| e.checking)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    /// A `wsl.exe` that counts its lists and its commands in a distribution.
    fn counting() -> (Arc<WslRun>, Arc<AtomicUsize>, Arc<AtomicUsize>) {
        let lists = Arc::new(AtomicUsize::new(0));
        let inside = Arc::new(AtomicUsize::new(0));
        let (l, i) = (Arc::clone(&lists), Arc::clone(&inside));
        let run: Arc<WslRun> = Arc::new(move |args: &[&str]| {
            if detect::runs_in_distro(args) {
                i.fetch_add(1, Ordering::SeqCst);
                return Ok((true, "git version 2.43.0\n".into()));
            }
            l.fetch_add(1, Ordering::SeqCst);
            Ok((true, "* Ubuntu  Stopped  2\n".into()))
        });
        (run, lists, inside)
    }

    fn settle(checker: &WslChecker) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while checker.busy() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!checker.busy());
    }

    #[test]
    fn reading_never_runs_wsl() {
        let (run, lists, inside) = counting();
        let checker = WslChecker::with_runner(run);
        for _ in 0..1000 {
            assert_eq!(checker.status(""), None);
            assert_eq!(checker.status("Ubuntu"), None);
        }
        assert_eq!(lists.load(Ordering::SeqCst), 0);
        assert_eq!(inside.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn a_check_lists_the_distributions_and_never_runs_in_one() {
        let (run, lists, inside) = counting();
        let checker = WslChecker::with_runner(run);
        checker.check("");
        settle(&checker);
        assert_eq!(lists.load(Ordering::SeqCst), 1);
        assert_eq!(inside.load(Ordering::SeqCst), 0);
        let status = checker.status("").expect("checked");
        assert!(
            matches!(
                &status,
                WslStatus::Found { distro } if distro == "Ubuntu"
            ) || status.reason() == Some(&WslUnavailableReason::HelperNotBuilt),
            "{status:?}"
        );
        // Read again and again: still one list, still nothing in a distribution.
        for _ in 0..100 {
            let _ = checker.status("");
        }
        assert_eq!(lists.load(Ordering::SeqCst), 1);
        assert_eq!(inside.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn an_inert_checker_and_one_off_windows_never_look() {
        let inert = WslChecker::inert();
        inert.check("");
        assert!(!inert.busy());
        assert_eq!(inert.status(""), None);
        if !cfg!(windows) {
            let global = WslChecker::global();
            global.check("");
            assert!(!global.busy());
            assert_eq!(
                global.status(""),
                Some(WslStatus::Unavailable(WslUnavailableReason::NotWindows))
            );
        }
    }
}
