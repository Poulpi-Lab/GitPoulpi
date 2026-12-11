//! The desktop's launchers wear the octopus the title bar draws.
//!
//! The title bar paints the installation's effective colourway
//! ([`super::installation_page::logo_color`]) live: a pick in About or Settings, an outside edit of
//! `config.toml` (the terminal UI or the CLI of the same installation writes the same entry), or the first
//! start after the entry was migrated all show at once. The shortcuts this program made (Start menu,
//! Desktop, the Linux launcher) carry an icon file in a colourway and only a sync rewrites it, so this
//! module runs the sync whenever that colourway is not the one they were last synced for: once at start
//! (a launcher left stale while no desktop ran is healed), then on every change, after it has held still
//! for [`DEBOUNCE`] (the About picker changes the colour on each click).
//!
//! [`PrefsStore::check`](crate::prefs::PrefsStore::check) calls [`tick`] on its timer. Nothing happens
//! until [`install`] put the global in place: `main` does it ([`super::host_page::sync_at_start`]), never
//! a test that does not ask for it, so no test writes the machine's real shortcuts. The sync itself
//! (`gitpoulpi_link::launcher::sync_shortcuts`) never creates a launcher and runs on a thread.

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitpoulpi_link::launcher::{self, Env};
use gitpoulpi_link::logo_colors as colors;
use gpui_kit::{App, Global};

use crate::prefs::PrefsStore;

/// How long a new colourway must hold still before the icons are rewritten.
pub const DEBOUNCE: Duration = Duration::from_secs(1);

/// The colourway slug `slug` draws as: the title bar and the icon set map an unknown one to the build's
/// default, so the launcher is synced for the slug actually drawn.
pub fn drawn_slug(slug: &str) -> String {
    colors::ways()[colors::index_of(slug)].slug.clone()
}

/// What the launchers were last synced for, and a colourway seen but not applied yet. Pure.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Follow {
    synced: Option<String>,
    wanted: Option<(String, Instant)>,
}

impl Follow {
    /// The colourway to sync the launchers for now, if any: the first one at once, a change once it has
    /// held still for [`DEBOUNCE`].
    pub fn step(&mut self, slug: &str, now: Instant) -> Option<String> {
        if self.synced.as_deref() == Some(slug) {
            self.wanted = None;
            return None;
        }
        if self.wanted.as_ref().map(|(s, _)| s.as_str()) != Some(slug) {
            self.wanted = Some((slug.to_string(), now));
        }
        let since = self.wanted.as_ref().map_or(now, |(_, t)| *t);
        if self.synced.is_none() || now.duration_since(since) >= DEBOUNCE {
            self.wanted = None;
            self.synced = Some(slug.to_string());
            return Some(slug.to_string());
        }
        None
    }

    /// The colourway the launchers were last synced for.
    pub fn synced(&self) -> Option<&str> {
        self.synced.as_deref()
    }
}

/// The machine the launchers are on: this desktop program's own shortcuts (`Env::windowed`). Tests give
/// temp directories.
pub type MakeEnv = Arc<dyn Fn() -> Env + Send + Sync>;

struct Follower {
    follow: Follow,
    env: MakeEnv,
    /// The terminal program's launchers of the same installation, when they wear the same colour.
    terminal: Option<MakeEnv>,
    /// One sync at a time: a colour picked while the previous one still writes waits for it.
    running: Arc<Mutex<()>>,
}

impl Global for Follower {}

/// Starts following: the next [`tick`] syncs the launchers for the colourway the title bar wears.
pub fn install(cx: &mut App, env: MakeEnv) {
    cx.set_global(Follower {
        follow: Follow::default(),
        env,
        terminal: None,
        running: Arc::new(Mutex::new(())),
    });
}

/// [`install`], plus the terminal program's launchers of the same installation (`Env::terminal_beside`):
/// one installation wears one colour, so a pick here repaints them too. Only their icons are rewritten
/// (`launcher::refresh_icons`); their command line stays the terminal program's own business. The
/// checkout's dev builds are one installation (`desktop/target/<profile>/` and `target/<profile>/`), so
/// the "(dev)" terminal launchers follow the desktop's About as well.
pub fn install_with_terminal(cx: &mut App, env: MakeEnv, terminal: MakeEnv) {
    install(cx, env);
    cx.global_mut::<Follower>().terminal = Some(terminal);
}

/// The colourway the launchers were last synced for (`None`: not following, or not synced yet).
pub fn synced(cx: &App) -> Option<String> {
    cx.try_global::<Follower>()
        .and_then(|f| f.follow.synced().map(str::to_string))
}

/// Compares the colourway the title bar wears with the one the launchers were synced for and, when due,
/// syncs them on a thread. Cheap: no disk access on this thread.
pub fn tick(cx: &mut App) {
    if !cx.has_global::<Follower>() || !cx.has_global::<PrefsStore>() {
        return;
    }
    let slug = drawn_slug(&super::installation_page::logo_color(cx));
    let setting = PrefsStore::get(cx).common().ui.launch_terminal.clone();
    let follower = cx.global_mut::<Follower>();
    let Some(slug) = follower.follow.step(&slug, Instant::now()) else {
        return;
    };
    let (env, running) = (follower.env.clone(), follower.running.clone());
    let terminal = follower.terminal.clone();
    std::thread::spawn(move || {
        let _one = running.lock().unwrap_or_else(|e| e.into_inner());
        launcher::sync_shortcuts(&env(), &setting, &slug);
        if let Some(terminal) = terminal {
            launcher::refresh_icons(&terminal(), &setting, &slug);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_colourway_syncs_at_once() {
        let mut f = Follow::default();
        let t0 = Instant::now();
        assert_eq!(f.step("ocean", t0).as_deref(), Some("ocean"));
        assert_eq!(f.synced(), Some("ocean"));
        // The same colourway again: nothing to do.
        assert_eq!(f.step("ocean", t0 + DEBOUNCE * 3), None);
    }

    #[test]
    fn a_new_colourway_syncs_once_it_has_held_still() {
        let mut f = Follow::default();
        let t0 = Instant::now();
        f.step("ocean", t0);
        let t1 = t0 + Duration::from_secs(10);
        assert_eq!(f.step("violet", t1), None, "debounced");
        // Another click before the delay: the clock starts again.
        let t2 = t1 + DEBOUNCE / 2;
        assert_eq!(f.step("magenta", t2), None);
        assert_eq!(f.step("magenta", t2 + DEBOUNCE / 2), None);
        assert_eq!(f.step("magenta", t2 + DEBOUNCE).as_deref(), Some("magenta"));
        assert_eq!(f.synced(), Some("magenta"));
    }

    #[test]
    fn going_back_to_the_synced_colourway_cancels_the_pending_one() {
        let mut f = Follow::default();
        let t0 = Instant::now();
        f.step("ocean", t0);
        assert_eq!(f.step("violet", t0 + DEBOUNCE / 2), None);
        assert_eq!(f.step("ocean", t0 + DEBOUNCE), None);
        assert_eq!(f.step("ocean", t0 + DEBOUNCE * 4), None);
        assert_eq!(f.synced(), Some("ocean"));
    }

    #[test]
    fn an_unknown_slug_is_synced_as_the_colourway_drawn() {
        assert_eq!(drawn_slug("no-such-colour"), colors::default_slug());
        let first = &colors::ways()[0].slug;
        assert_eq!(&drawn_slug(first), first);
    }
}
