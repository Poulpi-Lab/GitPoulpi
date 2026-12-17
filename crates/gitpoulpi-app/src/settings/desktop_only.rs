//! The Settings rows only the desktop window has: a key of `desktop.toml`'s
//! `[ui]` that the terminal UI has no counterpart for
//! (`gitpoulpi_config::DESKTOP_ONLY_KEYS`). They are not in [`super::pool`]
//! (so the terminal UI's Settings, its palette and its docs never see them),
//! and the desktop places each on the page named here.

use super::{Control, Page, Row};
use gitpoulpi_config::{DesktopUiConfig, FontArea, FontWeightPref, MenuBarPref};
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
/// The menu bar row's choices, in the order Settings lists them: the word `desktop.toml` stores and the
/// preference (Always / When Alt is pressed / Never).
pub const MENU_BAR_CHOICES: [(&str, MenuBarPref); 3] = [
    ("always", MenuBarPref::Always),
    ("auto", MenuBarPref::Auto),
    ("never", MenuBarPref::Never),
];

/// The menu bar row alone, holding `menu_bar` (Settings > Appearance, and its palette rows).
pub fn menu_bar_row(menu_bar: MenuBarPref) -> DesktopOnlyRow {
    desktop_only_rows(menu_bar, 100)
        .into_iter()
        .find(|r| r.id == MENU_BAR_ID)
        .expect("the menu bar row")
}

/// The id of the zoom row.
pub const ZOOM_ID: &str = "zoom_percent";

/// The key of the desktop's launcher name row (an installation entry's `desktop_name`).
pub const DESKTOP_NAME_KEY: &str = "installation.desktop_name";

/// The desktop program's launcher name row of Settings > Launcher: it takes the place of the terminal
/// UI's name row (`installation.name`) in the desktop window, under the same label, since each program
/// names its own launchers and the desktop never writes the terminal name. Its value is the
/// installation's effective desktop name.
pub fn desktop_launcher_name_row(name: &str) -> Row {
    use gitpoulpi_i18n::msg::{desktop as d, launcher as t};
    let mut row = Row::global(
        t::NAME.get(),
        DESKTOP_NAME_KEY,
        Control::Text(name.to_string()),
    )
    .with_help(d::LAUNCHER_NAME_HELP.get());
    row.live = true;
    row
}

/// The key of the desktop's octopus colour row (an installation entry's `desktop_logo_color`).
pub const DESKTOP_COLOR_KEY: &str = "installation.desktop_logo_color";

/// The desktop program's octopus colour row of Settings > Launcher: it takes the place of the terminal
/// UI's colour row (`installation.logo_color`) in the desktop window, under the same label, since the two
/// colours are independent and the desktop never writes the terminal one. Its options and value are
/// filled by the desktop.
pub fn desktop_logo_color_row() -> Row {
    use gitpoulpi_i18n::msg::{desktop as d, launcher as t};
    let mut row = Row::global(
        t::COLOR.get(),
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

/// The key the desktop's row of the shared row `key` writes, when the two differ: the terminal UI's
/// launcher name and octopus colour rows are the desktop's own name and colour in the desktop window (so a
/// palette `Settings: Launcher name` lands on the desktop's row there).
pub fn desktop_key_of(key: &str) -> Option<&'static str> {
    match key {
        "installation.name" => Some(DESKTOP_NAME_KEY),
        "installation.logo_color" => Some(DESKTOP_COLOR_KEY),
        _ => None,
    }
}

/// Every desktop-only row, in page order, holding the current values.
pub fn desktop_only_rows(menu_bar: MenuBarPref, zoom_percent: u32) -> Vec<DesktopOnlyRow> {
    let index = MENU_BAR_CHOICES
        .iter()
        .position(|(_, p)| *p == menu_bar)
        .unwrap_or(0);
    let options: Vec<String> = MENU_BAR_CHOICES
        .iter()
        .map(|(w, _)| w.to_string())
        .collect();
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
            switch: None,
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

/// The Log's look rows of Settings > Log & Graph, holding `ui`'s values: the row spacing, the size of
/// the graph's circles, how the graph draws a merge commit and, right after it, a commit without an
/// avatar, each with the `desktop.toml` key it writes.
pub fn log_look_rows(ui: &DesktopUiConfig) -> Vec<(Row, &'static str)> {
    use gitpoulpi_config::{CommitNodeStyle, LogNodeSize, LogRowSpacing, MergeNodeStyle};
    let mut spacing = Row::global(
        m::LOG_ROW_SPACING.get(),
        "ui.log_row_spacing",
        Control::Choice {
            options: LogRowSpacing::ALL
                .iter()
                .map(|v| v.word().to_string())
                .collect(),
            index: LogRowSpacing::ALL
                .iter()
                .position(|v| *v == ui.log_row_spacing)
                .unwrap_or(0),
        },
    )
    .with_help(m::LOG_ROW_SPACING_HELP.get());
    spacing.live = true;
    let mut node = Row::global(
        m::LOG_NODE_SIZE.get(),
        "ui.log_node_size",
        Control::Choice {
            options: LogNodeSize::ALL
                .iter()
                .map(|v| v.word().to_string())
                .collect(),
            index: LogNodeSize::ALL
                .iter()
                .position(|v| *v == ui.log_node_size)
                .unwrap_or(1),
        },
    )
    .with_help(m::LOG_NODE_SIZE_HELP.get());
    node.live = true;
    let mut style = Row::global(
        m::LOG_NODE_STYLE.get(),
        "ui.log_node_style",
        Control::Choice {
            options: MergeNodeStyle::ALL
                .iter()
                .map(|v| v.word().to_string())
                .collect(),
            index: MergeNodeStyle::ALL
                .iter()
                .position(|v| *v == ui.log_node_style)
                .unwrap_or(1),
        },
    )
    .with_help(m::LOG_NODE_STYLE_HELP.get());
    style.live = true;
    let mut commit = Row::global(
        m::LOG_COMMIT_STYLE.get(),
        "ui.log_commit_style",
        Control::Choice {
            options: CommitNodeStyle::ALL
                .iter()
                .map(|v| v.word().to_string())
                .collect(),
            index: CommitNodeStyle::ALL
                .iter()
                .position(|v| *v == ui.log_commit_style)
                .unwrap_or(0),
        },
    )
    .with_help(m::LOG_COMMIT_STYLE_HELP.get());
    commit.live = true;
    vec![
        (spacing, "desktop.ui.log_row_spacing"),
        (node, "desktop.ui.log_node_size"),
        (style, "desktop.ui.log_node_style"),
        (commit, "desktop.ui.log_commit_style"),
    ]
}

/// The row key (`ui.font_log_size`) and the `desktop.toml` key the desktop writes
/// (`desktop.ui.font_log_size`) of every font setting, by area: family, size, weight.
const FONT_KEYS: [(FontArea, [(&str, &str); 3]); 5] = [
    (
        FontArea::Ui,
        [
            ("ui.font_ui_family", "desktop.ui.font_ui_family"),
            ("ui.font_ui_size", "desktop.ui.font_ui_size"),
            ("ui.font_ui_weight", "desktop.ui.font_ui_weight"),
        ],
    ),
    (
        FontArea::Log,
        [
            ("ui.font_log_family", "desktop.ui.font_log_family"),
            ("ui.font_log_size", "desktop.ui.font_log_size"),
            ("ui.font_log_weight", "desktop.ui.font_log_weight"),
        ],
    ),
    (
        FontArea::Sidebar,
        [
            ("ui.font_sidebar_family", "desktop.ui.font_sidebar_family"),
            ("ui.font_sidebar_size", "desktop.ui.font_sidebar_size"),
            ("ui.font_sidebar_weight", "desktop.ui.font_sidebar_weight"),
        ],
    ),
    (
        FontArea::Details,
        [
            ("ui.font_details_family", "desktop.ui.font_details_family"),
            ("ui.font_details_size", "desktop.ui.font_details_size"),
            ("ui.font_details_weight", "desktop.ui.font_details_weight"),
        ],
    ),
    (
        FontArea::Code,
        [
            ("ui.font_code_family", "desktop.ui.font_code_family"),
            ("ui.font_code_size", "desktop.ui.font_code_size"),
            ("ui.font_code_weight", "desktop.ui.font_code_weight"),
        ],
    ),
];

/// The `desktop.toml` keys of `area`'s family, size and weight (`desktop.ui.font_log_size`).
pub fn font_keys(area: FontArea) -> [&'static str; 3] {
    let (_, keys) = FONT_KEYS
        .iter()
        .find(|(a, _)| *a == area)
        .expect("every area has keys");
    keys.map(|(_, desktop)| desktop)
}

/// The labels of `area`'s family, size and weight rows, and the sentence saying what the area covers.
fn font_texts(area: FontArea) -> [&'static str; 4] {
    match area {
        FontArea::Ui => [
            m::FONT_UI.get(),
            m::FONT_UI_SIZE.get(),
            m::FONT_UI_WEIGHT.get(),
            m::FONT_UI_AREA.get(),
        ],
        FontArea::Log => [
            m::FONT_LOG.get(),
            m::FONT_LOG_SIZE.get(),
            m::FONT_LOG_WEIGHT.get(),
            m::FONT_LOG_AREA.get(),
        ],
        FontArea::Sidebar => [
            m::FONT_SIDEBAR.get(),
            m::FONT_SIDEBAR_SIZE.get(),
            m::FONT_SIDEBAR_WEIGHT.get(),
            m::FONT_SIDEBAR_AREA.get(),
        ],
        FontArea::Details => [
            m::FONT_DETAILS.get(),
            m::FONT_DETAILS_SIZE.get(),
            m::FONT_DETAILS_WEIGHT.get(),
            m::FONT_DETAILS_AREA.get(),
        ],
        FontArea::Code => [
            m::FONT_CODE.get(),
            m::FONT_CODE_SIZE.get(),
            m::FONT_CODE_WEIGHT.get(),
            m::FONT_CODE_AREA.get(),
        ],
    }
}

/// The Fonts rows of Settings > Appearance, holding `ui`'s values: a heading, then per area
/// ([`FontArea::ALL`]) its family (`Default`, which names the area's built-in font from `builtin`,
/// then `families`, the fonts installed; a family not in the list can be typed), its size and its
/// weight. Each row comes with the `desktop.toml` key it writes (none for the heading).
pub fn font_rows(
    ui: &DesktopUiConfig,
    families: &[String],
    builtin: impl Fn(FontArea) -> String,
) -> Vec<(Row, Option<&'static str>)> {
    let mut out = vec![(Row::heading(m::FONTS.get()), None)];
    for (area, keys) in FONT_KEYS {
        let now = ui.area_font(area);
        let [family_label, size_label, weight_label, covers] = font_texts(area);
        let mut options = vec![(m::font_default(builtin(area)), String::new())];
        options.extend(families.iter().map(|f| (f.clone(), f.clone())));
        if !now.family.is_empty() && !families.contains(&now.family) {
            options.push((now.family.clone(), now.family.clone()));
        }
        let mut family = Row::global(
            family_label,
            keys[0].0,
            Control::Combo {
                options,
                value: now.family.clone(),
                custom: true,
            },
        )
        .with_help(&format!("{covers} {}", m::FONT_FAMILY_HELP.get()));
        family.live = true;
        let (lo, hi) = area.size_range();
        let mut size = Row::global(
            size_label,
            keys[1].0,
            Control::Number {
                value: i64::from(now.size),
                min: i64::from(lo),
                max: i64::from(hi),
                switch: None,
            },
        )
        .with_help(&format!(
            "{covers} {}",
            m::font_size_help(
                lo.to_string(),
                hi.to_string(),
                area.default_size().to_string()
            )
        ));
        size.live = true;
        let mut weight = Row::global(
            weight_label,
            keys[2].0,
            Control::Choice {
                options: FontWeightPref::ALL
                    .iter()
                    .map(|w| w.word().to_string())
                    .collect(),
                index: FontWeightPref::ALL
                    .iter()
                    .position(|w| *w == now.weight)
                    .unwrap_or(1),
            },
        )
        .with_help(&format!("{covers} {}", m::FONT_WEIGHT_HELP.get()));
        weight.live = true;
        out.push((family, Some(keys[0].1)));
        out.push((size, Some(keys[1].1)));
        out.push((weight, Some(keys[2].1)));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_i18n::msg::launcher as t;

    /// The desktop's name and colour rows wear the terminal UI's labels (one row each in either
    /// Settings) and stand for the shared keys; every other key is its own.
    #[test]
    fn the_desktop_name_and_colour_rows_stand_for_the_shared_ones() {
        assert_eq!(desktop_launcher_name_row("x").label, t::NAME.get());
        assert_eq!(desktop_logo_color_row().label, t::COLOR.get());
        assert_eq!(desktop_key_of("installation.name"), Some(DESKTOP_NAME_KEY));
        assert_eq!(
            desktop_key_of("installation.logo_color"),
            Some(DESKTOP_COLOR_KEY)
        );
        assert_eq!(desktop_key_of("installation.name_with_version"), None);
        assert_eq!(desktop_key_of("ui.logo_color"), None);
    }
}
