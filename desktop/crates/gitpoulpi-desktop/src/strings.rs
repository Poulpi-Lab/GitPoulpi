//! Text that is not a catalog string.
//!
//! The desktop's own wording lives in the compiled-in catalog (`msg::desktop`, `locales/*.toml`).
//! What stays here is what no translation applies to: git syntax (`stash@{n}`), the WIP row's
//! placeholder, the sort and zoom glyphs, the answer a launcher reads (English by contract), and
//! the one helper that picks between two catalog keys.

use gitpoulpi_i18n::msg;

/// The WIP row's message cell (the terminal UI draws the same literal).
pub const WIP_PLACEHOLDER: &str = "// WIP";

/// How git names a stash: the label of a stash row and of a stash in the Refs sidebar.
pub fn stash_name(id: u32) -> String {
    format!("stash@{{{id}}}")
}

/// Sort toggle of the file list (the terminal UI's `SORT_LABEL`, without its padding).
pub fn sort_label(ascending: bool) -> &'static str {
    if ascending {
        "A\u{2193}Z"
    } else {
        "Z\u{2193}A"
    }
}

/// What the window answers a launcher that asked it to come to the front (read by the CLI, so English).
pub const RAISED: &str = "the window was asked to come to the front";

/// The status line's answer when `what` is run but not implemented yet: one of two catalog keys,
/// by whether a command is named.
pub fn not_available_yet(what: &str) -> String {
    if what.is_empty() {
        msg::desktop::NOT_AVAILABLE_YET.get().to_string()
    } else {
        msg::desktop::not_available_yet_what(what)
    }
}

/// Desktop-only constants of the File History, File View, Blame and image views.
pub mod file_views {
    /// Image view header buttons (the catalog holds `Fit`).
    pub const ACTUAL: &str = "1:1";
    pub const ZOOM_IN: &str = "+";
    pub const ZOOM_OUT: &str = "-";
    /// The size line of an image view's pane.
    pub fn zoom_percent(scale: f32) -> String {
        format!("{}%", (scale * 100.0).round() as i64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stash_name_uses_git_syntax() {
        assert_eq!(stash_name(2), "stash@{2}");
    }

    #[test]
    fn the_status_line_names_the_command() {
        assert_eq!(
            not_available_yet("Git: Fetch"),
            "Git: Fetch - not available yet in the desktop app"
        );
        assert_eq!(not_available_yet(""), msg::desktop::NOT_AVAILABLE_YET.get());
    }

    #[test]
    fn sort_label_flips() {
        assert_eq!(sort_label(true), "A\u{2193}Z");
        assert_eq!(sort_label(false), "Z\u{2193}A");
    }
}
