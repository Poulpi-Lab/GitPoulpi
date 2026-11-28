//! The About window and the Update panel: two small dialogs of facts about this build.
//!
//! About: the version, what the build contains, the licence and the two addresses (a choice opens one in
//! the browser). Updates: the running version, what the last check (the cache the terminal UI and the
//! desktop share, `updates.json` in the data folder) knows about a newer release, and the way to get it.
//! Neither one installs anything: a build updates the way it was installed.

use gitpoulpi_app::features::Feature;
use gitpoulpi_hosting::updates::UpdateState;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use crate::dialogs::{self, Choice, Spec};
use crate::prefs::PrefsStore;
use crate::strings;

/// The running version.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
/// The project's address, from the workspace manifest.
pub const REPOSITORY_URL: &str = env!("CARGO_PKG_REPOSITORY");
/// The user documentation's address.
pub const DOCS_URL: &str = concat!(env!("CARGO_PKG_REPOSITORY"), "/tree/main/docs/user");
const LICENSE: &str = env!("CARGO_PKG_LICENSE");

/// The names of the features this build contains, space separated.
pub fn built_features() -> String {
    Feature::ALL
        .iter()
        .filter(|f| f.built())
        .map(|f| f.name())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The lines of the About window.
pub fn about_lines() -> Vec<String> {
    vec![
        strings::ABOUT_TAGLINE.to_string(),
        msg::about::version(VERSION),
        msg::about::features(&built_features()),
        msg::about::license(LICENSE),
    ]
}

/// The answers of the About window: the two addresses, then Close.
pub fn about_choices() -> Vec<Choice> {
    vec![
        Choice::new(msg::about::repository(REPOSITORY_URL)),
        Choice::new(msg::about::docs(DOCS_URL)),
        Choice::new(msg::undo_safety::BTN_CLOSE.get()),
    ]
}

/// Opens the About window.
pub fn open_about(window: &mut Window, cx: &mut App) {
    let spec = Spec {
        title: msg::about::TITLE.get().to_string(),
        lines: about_lines(),
        choices: about_choices(),
        hint: strings::INFO_HINT.to_string(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        |ix, cx| match ix {
            0 => cx.open_url(REPOSITORY_URL),
            1 => cx.open_url(DOCS_URL),
            _ => {}
        },
        || {},
    );
}

/// What the last check found: a newer release, if one is known and not skipped.
pub fn known_release(cx: &App) -> Option<gitpoulpi_hosting::updates::Release> {
    let paths = PrefsStore::get(cx).paths()?;
    let state = UpdateState::load(&paths.data_dir().join("updates.json"));
    let channel = PrefsStore::get(cx).common().updates.channel;
    state.available(VERSION, channel)
}

/// The lines of the Update panel for a known `release` (or none).
pub fn update_lines(release: Option<&gitpoulpi_hosting::updates::Release>) -> Vec<String> {
    let mut lines = vec![msg::updates::panel_version(VERSION)];
    lines.push(match release {
        Some(r) => msg::updates::head_available(&r.version),
        None => msg::updates::head_current(VERSION),
    });
    lines.push(strings::UPDATE_CHECK_NOTE.to_string());
    lines
}

/// Opens the Update panel.
pub fn open_updates(window: &mut Window, cx: &mut App) {
    let release = known_release(cx);
    let page = release.as_ref().map(|r| r.page_url.clone());
    let mut choices = Vec::new();
    if page.is_some() {
        choices.push(Choice::new(msg::updates::BTN_DOWNLOAD.get()));
    }
    choices.push(Choice::new(msg::undo_safety::BTN_CLOSE.get()));
    let spec = Spec {
        title: msg::updates::PANEL_TITLE.get().to_string(),
        lines: update_lines(release.as_ref()),
        choices,
        hint: strings::INFO_HINT.to_string(),
        highlight_first: false,
        yes_no_keys: false,
    };
    dialogs::open(
        window,
        cx,
        spec,
        move |ix, cx| {
            if let (0, Some(url)) = (ix, page.as_deref()) {
                cx.open_url(url);
            }
        },
        || {},
    );
}
