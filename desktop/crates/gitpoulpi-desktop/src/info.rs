//! The About window: the version, what the build contains, the licence and the two addresses (a choice
//! opens one in the browser). The facts are `gitpoulpi_app::about`'s, shared with the terminal UI; the
//! Update panel is `updates::panel`.

use gitpoulpi_app::about::{features_line, DOCS_URL, LICENSE, REPOSITORY_URL, VERSION};
use gitpoulpi_app::features::Feature;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use crate::dialogs::{self, Choice, Spec};

/// The names of the features this build contains, space separated (`-` for none).
pub fn built_features() -> String {
    let flags: Vec<(&str, bool)> = Feature::ALL.iter().map(|f| (f.name(), f.built())).collect();
    features_line(&flags)
}

/// The lines of the About window.
pub fn about_lines() -> Vec<String> {
    vec![
        msg::desktop::ABOUT_TAGLINE.get().to_string(),
        msg::about::version(VERSION),
        msg::about::features(built_features()),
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
        hint: msg::desktop::INFO_HINT.get().to_string(),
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
