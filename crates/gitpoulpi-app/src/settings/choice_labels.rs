//! The words the Settings comboboxes show for a choice. The stored value is
//! always the raw schema word (`ask`, `row_tint`); only the display is
//! translated, so a language switch never touches `config.toml`.

use gitpoulpi_i18n::msg::settings_value as v;
use gitpoulpi_i18n::M;

/// The display text of `raw` for the row writing config key `key`: a
/// per-key word where the same raw value reads differently (`off` as
/// `Off`), then the shared word, else `raw` itself (encodings, terminal
/// presets, profile names).
pub fn label(key: &str, raw: &str) -> String {
    keyed(key, raw)
        .or_else(|| shared(key, raw))
        .map_or_else(|| raw.to_string(), |m| m.get().to_string())
}

/// The group headings of the Add preset combobox (`detected`, `explorer`,
/// `multiplexer`, `terminal`, `editor`).
pub fn open_in_group(group: &str) -> String {
    use gitpoulpi_i18n::msg::settings_open_in as t;
    match group {
        "detected" => t::GROUP_DETECTED,
        "explorer" | "filemanager" => t::GROUP_EXPLORER,
        "multiplexer" => t::GROUP_MULTIPLEXER,
        "terminal" => t::GROUP_TERMINAL,
        "git" => t::GROUP_GIT,
        "agent" => t::GROUP_AGENT,
        "web" => t::GROUP_WEB,
        _ => t::GROUP_EDITOR,
    }
    .get()
    .to_string()
}

fn keyed(key: &str, raw: &str) -> Option<M> {
    use gitpoulpi_i18n::msg::activity_log as log;
    Some(match (key, raw) {
        ("log.level", "error") => log::LEVEL_ERROR,
        ("log.level", "warn") => log::LEVEL_WARN,
        ("log.level", "info") => log::LEVEL_INFO,
        ("log.level", "debug") => log::LEVEL_DEBUG,
        ("log.level", "trace") => log::LEVEL_TRACE,
        ("log.commit_count", "system-git") => v::COUNT_SYSTEM_GIT,
        ("log.commit_count", "libgit2") => v::COUNT_LIBGIT2,
        (key, raw) if key.starts_with("git_backend.") => match raw {
            "system-git" => v::COUNT_SYSTEM_GIT,
            "libgit2" => v::COUNT_LIBGIT2,
            "wsl" => v::BACKEND_WSL,
            "inherit" => gitpoulpi_i18n::msg::settings_backend::INHERIT,
            _ => return None,
        },
        (
            "general.startup_tab_in_repo"
            | "general.startup_tab_outside_repo"
            | "general.startup_tab_launcher",
            raw,
        ) => match raw {
            "current-repo" => v::STARTUP_CURRENT_REPO,
            "last" => v::STARTUP_LAST,
            "home" => v::STARTUP_HOME,
            "radar" => v::STARTUP_RADAR,
            _ => return None,
        },
        ("updates.mode", "auto") => gitpoulpi_i18n::msg::updates::MODE_AUTO,
        ("updates.mode", "notify") => gitpoulpi_i18n::msg::updates::MODE_NOTIFY,
        ("updates.mode", "off") => gitpoulpi_i18n::msg::updates::MODE_OFF,
        ("updates.channel", "stable") => gitpoulpi_i18n::msg::updates::CHANNEL_STABLE,
        ("updates.channel", "prerelease") => gitpoulpi_i18n::msg::updates::CHANNEL_PRERELEASE,
        ("mcp.tls", "off") => gitpoulpi_i18n::msg::mcp_security::TLS_OFF,
        ("mcp.tls", "self_signed") => gitpoulpi_i18n::msg::mcp_security::TLS_SELF_SIGNED,
        ("mcp.tls", "files") => gitpoulpi_i18n::msg::mcp_security::TLS_FILES,
        ("ui.menu_bar", "auto") => v::MENU_BAR_AUTO,
        ("ui.menu_bar", "always") => v::MENU_BAR_ALWAYS,
        ("ui.menu_bar", "never") => v::MENU_BAR_NEVER,
        ("ui.log_row_spacing", "compact") => v::SPACING_COMPACT,
        ("ui.log_row_spacing", "comfortable") => v::SPACING_COMFORTABLE,
        ("ui.log_row_spacing", "spacious") => v::SPACING_SPACIOUS,
        ("ui.log_node_size", "small") => v::NODE_SMALL,
        ("ui.log_node_size", "normal") => v::NODE_NORMAL,
        ("ui.log_node_size", "large") => v::NODE_LARGE,
        ("ui.log_node_style", "ringed") => v::MERGE_NODE_RINGED,
        ("ui.log_node_style", "dot") => v::MERGE_NODE_DOT,
        ("ui.log_node_style", "avatar") => v::MERGE_NODE_AVATAR,
        ("ui.log_commit_style", "ring") => v::COMMIT_NODE_RING,
        ("ui.log_commit_style", "dot") => v::MERGE_NODE_DOT,
        ("ui.log_commit_style", "ringed") => v::MERGE_NODE_RINGED,
        ("ui.avatars", "both") => v::AVATARS_BOTH,
        (k, w) if k.starts_with("ui.font_") && k.ends_with("_weight") => match w {
            "light" => v::WEIGHT_LIGHT,
            "regular" => v::WEIGHT_REGULAR,
            "medium" => v::WEIGHT_MEDIUM,
            "semibold" => v::WEIGHT_SEMIBOLD,
            "bold" => v::WEIGHT_BOLD,
            _ => return None,
        },
        ("ui.graph_lane_background", "off") => v::LANE_OFF,
        ("ui.graph_lane_background", "row_tint") => v::ROW_TINT,
        ("ui.graph_row_tint_strength", "strong") => v::STRONG,
        ("ui.graph_row_tint_strength", "medium") => v::MEDIUM,
        ("ui.graph_row_tint_strength", "subtle") => v::SUBTLE,
        ("ui.toolbar_position", "top") | ("ui.statusbar_position", "top") => v::POS_TOP,
        ("ui.toolbar_position", "bottom") | ("ui.statusbar_position", "bottom") => v::POS_BOTTOM,
        ("ui.tabs_position", "top") => v::POS_TOP,
        ("ui.tabs_position", "bottom") => v::POS_BOTTOM,
        ("ui.tabs_position", "left") | ("ui.toolbar_position", "left") => v::POS_LEFT,
        ("ui.toolbar_position", "right") => v::POS_RIGHT,
        ("ui.toolbar_align", "start") => v::ALIGN_START,
        ("ui.toolbar_align", "center") => v::ALIGN_CENTER,
        ("ui.toolbar_align", "end") => v::ALIGN_END,
        ("ui.dialog_geometry", "session") => v::GEOMETRY_SESSION,
        ("ui.dialog_geometry", "saved") => v::GEOMETRY_SAVED,
        ("ui.dialog_geometry", "never") => v::GEOMETRY_NEVER,
        ("editor.eol", "auto") => v::EOL_AUTO,
        ("editor.eol", "lf") => v::EOL_LF,
        ("editor.eol", "crlf") => v::EOL_CRLF,
        ("ui.pr_terminology", "auto") => v::PR_AUTO,
        ("ui.pr_terminology", "pull_request") => v::PULL_REQUEST,
        ("ui.pr_terminology", "merge_request") => v::MERGE_REQUEST,
        ("ui.input_color", "theme") => v::INPUT_THEME,
        ("ui.input_color", "gray" | "grey") => v::INPUT_GRAY,
        ("ui.input_color", "blue") => v::INPUT_BLUE,
        ("ui.input_color", "slate") => v::INPUT_SLATE,
        ("ui.input_color", "dark") => v::INPUT_DARK,
        ("ui.input_color", "custom") => v::INPUT_CUSTOM,
        ("ui.sidebar_sections_scope", "repository") => v::SECTIONS_REPOSITORY,
        ("ui.sidebar_sections_scope", "global") => v::SECTIONS_GLOBAL,
        ("ui.column_resize", "line") => v::RESIZE_LINE,
        ("ui.column_resize", "header") => v::RESIZE_HEADER,
        ("ui.log_columns_layout", "fit") => v::LAYOUT_FIT,
        ("ui.log_columns_layout", "scroll") => v::LAYOUT_SCROLL,
        ("ui.blame_side", "right") => v::BLAME_RIGHT,
        ("ui.blame_side", "left") => v::BLAME_LEFT,
        ("ui.image_view_text_fallback", "halfblock") => {
            gitpoulpi_i18n::msg::settings_images::FALLBACK_HALFBLOCK
        }
        ("ui.image_view_text_fallback", "card") => {
            gitpoulpi_i18n::msg::settings_images::FALLBACK_CARD
        }
        _ => return None,
    })
}

fn shared(key: &str, raw: &str) -> Option<M> {
    // Rows whose options are data, not schema words.
    if matches!(
        key,
        "general.active_profile"
            | "ui.language"
            | "git.default_encoding"
            | "ssh.key_type"
            | "general.default_backend"
            | "editor.tab_size"
            | "ui.graph_color_theme"
            | "ui.launch"
            | "ui.terminal_launch"
            | "ui.open_in_default"
            | "ui.image_editor_default"
    ) {
        return None;
    }
    Some(match raw {
        "off" => v::OFF,
        "none" => v::NONE,
        "ask" => v::ASK,
        "always" => v::ALWAYS,
        "never" => v::NEVER,
        "direct" => v::DIRECT,
        "merge" => v::MERGE,
        "rebase" => v::REBASE,
        "dark" => v::DARK,
        "light" => v::LIGHT,
        "system" => v::SYSTEM,
        "lane" => v::LANE,
        "author" => v::AUTHOR,
        "branch" => v::BRANCH,
        "inline" => v::INLINE,
        "split" => v::SPLIT,
        "graph" => v::GRAPH,
        "initials" => v::INITIALS,
        "expanded" => v::EXPANDED,
        "collapsed" => v::COLLAPSED,
        "buttons" => v::BUTTONS,
        "image" => v::IMAGE,
        "text" => v::TEXT,
        _ => return None,
    })
}
