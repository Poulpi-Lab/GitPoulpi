//! Git in WSL is looked at only by the Git backend page, and only with
//! `wsl.exe --list`: building rows, drawing pages, the palette's values and
//! time passing never run `wsl.exe`, and nothing ever runs a command inside
//! a distribution (that starts the WSL virtual machine, whose WSLg window
//! took the keyboard focus every minute from users who never chose git in
//! WSL).

use super::*;
use gitpoulpi_cli_backend::wsl::check::WslChecker;
use gitpoulpi_cli_backend::wsl::detect::{self, WslRun};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A `wsl.exe` that counts its lists and its commands in a distribution.
struct Counts {
    lists: Arc<AtomicUsize>,
    inside: Arc<AtomicUsize>,
}

impl Counts {
    fn lists(&self) -> usize {
        self.lists.load(Ordering::SeqCst)
    }
    fn inside(&self) -> usize {
        self.inside.load(Ordering::SeqCst)
    }
}

fn counting_checker() -> (Arc<WslChecker>, Counts) {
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
    (
        Arc::new(WslChecker::with_runner(run)),
        Counts { lists, inside },
    )
}

fn settle(checker: &WslChecker) {
    let deadline = Instant::now() + Duration::from_secs(10);
    while checker.busy() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!checker.busy(), "the look never ended");
}

/// Every page as the screen shows it: rows, the drawn screen, the pool the
/// search and the palette read, and the palette's current values.
fn visit_every_page_but_git_backend(st: &mut PreferencesState) {
    for section in PrefSection::ALL.iter().copied() {
        if section == PrefSection::GitBackend || !section.is_built() {
            continue;
        }
        go(st, section);
        let _ = st.fields();
        draw_screen(st);
        let _ = st.row_pool();
        for key in ["git_backend.main", "git_backend.wsl_distro", "ui.minimap"] {
            let _ = st.setting_current(key);
        }
    }
}

#[test]
fn with_libgit2_no_page_runs_wsl_and_the_backend_page_only_lists() {
    let dir = tempfile::tempdir().unwrap();
    let mut st = state(dir.path());
    st.config.git_backend.main = Some(gitpoulpi_config::BackendKind::Libgit2);
    let (checker, counts) = counting_checker();
    st.wsl = Arc::clone(&checker);

    // Rows rebuilt, pages drawn and the palette's values read again and
    // again, as focus changes and file re-reads do, with time passing.
    for _ in 0..3 {
        visit_every_page_but_git_backend(&mut st);
        std::thread::sleep(Duration::from_millis(20));
    }
    settle(&checker);
    assert_eq!(
        counts.lists(),
        0,
        "a page other than Git backend ran wsl.exe"
    );
    assert_eq!(counts.inside(), 0);

    // The Git backend page on screen: one list, nothing in a distribution.
    go(&mut st, PrefSection::GitBackend);
    for _ in 0..20 {
        let _ = st.fields();
        draw_screen(&mut st);
    }
    settle(&checker);
    assert_eq!(counts.lists(), 1);
    assert_eq!(counts.inside(), 0);

    // Staying there, leaving and coming back: no new look while the
    // screen stays open, and never a command in the distribution.
    for _ in 0..3 {
        visit_every_page_but_git_backend(&mut st);
        go(&mut st, PrefSection::GitBackend);
        let _ = st.fields();
        draw_screen(&mut st);
    }
    settle(&checker);
    assert_eq!(counts.lists(), 1);
    assert_eq!(counts.inside(), 0);
}

#[test]
fn another_opening_of_settings_looks_again_with_the_list_only() {
    let dir = tempfile::tempdir().unwrap();
    let (checker, counts) = counting_checker();
    for opening in 1..=2 {
        let mut st = state(dir.path());
        st.wsl = Arc::clone(&checker);
        go(&mut st, PrefSection::GitBackend);
        let _ = st.fields();
        draw_screen(&mut st);
        settle(&checker);
        assert_eq!(counts.lists(), opening);
    }
    assert_eq!(counts.inside(), 0);
}
