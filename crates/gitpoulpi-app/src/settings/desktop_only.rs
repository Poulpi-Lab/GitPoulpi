//! The Settings rows only the desktop window has: a key of `desktop.toml`'s
//! `[ui]` that the terminal UI has no counterpart for
//! (`gitpoulpi_config::DESKTOP_ONLY_KEYS`). They are not in [`super::pool`]
//! (so the terminal UI's Settings, its palette and its docs never see them),
//! and the desktop places each on the page named here.

use super::{Control, Page, Row};
use gitpoulpi_config::MenuBarPref;
use gitpoulpi_i18n::msg::settings_ui as m;

/// A desktop-only row with where it goes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DesktopOnlyRow {
    /// Stable id of the setting (the `desktop.toml` `[ui]` key).
    pub id: &'static str,
    /// The page it is listed on.
    pub page: Page,
    /// The key the desktop reads and writes (`desktop.ui.menu_bar`).
    pub key: &'static str,
    /// The row; its option texts come from [`Row::option_label`].
    pub row: Row,
}

/// The id of the menu bar row.
pub const MENU_BAR_ID: &str = "menu_bar";
/// The id of the zoom row.
pub const ZOOM_ID: &str = "zoom_percent";

/// The key of the desktop launcher name row (an installation entry's `desktop_name`).
pub const DESKTOP_NAME_KEY: &str = "installation.desktop_name";

/// The desktop launcher's name row of Settings > Launcher (the terminal UI names its launchers on its own
/// row). Its value is filled by the desktop from the installation's effective names.
pub fn desktop_launcher_name_row(name: &str) -> Row {
    use gitpoulpi_i18n::msg::desktop as d;
    let mut row = Row::global(
        d::LAUNCHER_NAME.get(),
        DESKTOP_NAME_KEY,
        Control::Text(name.to_string()),
    )
    .with_help(d::LAUNCHER_NAME_HELP.get());
    row.live = true;
    row
}

/// The key of the desktop octopus colour row (an installation entry's `desktop_logo_color`).
pub const DESKTOP_COLOR_KEY: &str = "installation.desktop_logo_color";

/// The desktop program's octopus colour row of Settings > Launcher: it takes the place of the terminal
/// UI's colour row (`installation.logo_color`) in the desktop window, since the two colours are
/// independent and the desktop never writes the terminal one. Its options and value are filled by the
/// desktop.
pub fn desktop_logo_color_row() -> Row {
    use gitpoulpi_i18n::msg::desktop as d;
    let mut row = Row::global(
        d::LOGO_COLOR.get(),
        DESKTOP_COLOR_KEY,
        Control::Combo {
            options: Vec::new(),
            value: String::new(),
            custom: false,
        },
    )
    .with_help(d::LOGO_COLOR_HELP.get());
    row.live = true;
    row
}

/// Every desktop-only row, in page order, holding the current values.
pub fn desktop_only_rows(menu_bar: MenuBarPref, zoom_percent: u32) -> Vec<DesktopOnlyRow> {
    let options: Vec<String> = ["auto", "always"].map(String::from).to_vec();
    let index = match menu_bar {
        MenuBarPref::Auto => 0,
        MenuBarPref::Always => 1,
    };
    let mut row = Row::global(
        m::MENU_BAR.get(),
        "ui.menu_bar",
        Control::Choice { options, index },
    )
    .with_help(m::MENU_BAR_HELP.get());
    row.live = true;
    let (lo, hi) = gitpoulpi_config::pixel_range("zoom_percent").unwrap_or((50, 300));
    let mut zoom = Row::global(
        m::ZOOM.get(),
        "ui.zoom_percent",
        Control::Number {
            value: i64::from(zoom_percent),
            min: lo,
            max: hi,
        },
    )
    .with_help(m::ZOOM_HELP.get());
    zoom.live = true;
    vec![
        DesktopOnlyRow {
            id: MENU_BAR_ID,
            page: Page::Appearance,
            key: "desktop.ui.menu_bar",
            row,
        },
        DesktopOnlyRow {
            id: ZOOM_ID,
            page: Page::Appearance,
            key: "desktop.ui.zoom_percent",
            row: zoom,
        },
    ]
}
