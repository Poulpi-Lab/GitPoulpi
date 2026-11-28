//! A hook for tests: a window opened after [`install`] talks to the given host factory and reads the given
//! profiles instead of the real ones, so a test never opens a socket and never reads the real config or a
//! token. Without the hook the window uses the real factory and the configured integrations.

use std::sync::Arc;

use gitpoulpi_config::Integration;
use gitpoulpi_link::hosting_task::{ClientFactory, DefaultFactory};
use gpui_kit::{App, Global};

/// Where profiles come from.
pub type Profiles = Arc<dyn Fn() -> Vec<Integration> + Send + Sync>;

/// What a window needs from outside to talk to a host.
#[derive(Clone)]
pub struct Hooks {
    pub factory: Arc<dyn ClientFactory>,
    pub profiles: Profiles,
}

impl Global for Hooks {}

/// The configured integrations (an empty list when the settings cannot be read).
pub fn configured_profiles() -> Vec<Integration> {
    gitpoulpi_config::Settings::resolve_ambient()
        .map(|settings| settings.config().integrations.clone())
        .unwrap_or_default()
}

/// Makes every window opened from now on use `factory` and `profiles`.
pub fn install(factory: Arc<dyn ClientFactory>, profiles: Profiles, cx: &mut App) {
    cx.set_global(Hooks { factory, profiles });
}

/// What the window uses: the installed hooks, else the real ones.
pub fn hooks(cx: &App) -> Hooks {
    cx.try_global::<Hooks>().cloned().unwrap_or_else(|| Hooks {
        factory: Arc::new(DefaultFactory),
        profiles: Arc::new(configured_profiles),
    })
}
