//! Where a registry entry (an action, a palette command) can be used.
//!
//! Almost everything is `Any`: both frontends offer it. The few things that
//! exist only because of what a terminal is are `TerminalOnly`, with the
//! reason in English. Whoever adds an action or a palette command decides it
//! at that moment; the desktop's parity table reads the answer from here.

/// Which frontends offer an entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Surface {
    /// Every frontend.
    Any,
    /// Only the terminal UI; the text says why (English, shown in the parity
    /// table).
    TerminalOnly(&'static str),
}

impl Surface {
    /// The reason an entry is terminal-only, `None` for `Any`.
    pub const fn terminal_only_reason(self) -> Option<&'static str> {
        match self {
            Surface::Any => None,
            Surface::TerminalOnly(reason) => Some(reason),
        }
    }
}

/// The generated `Settings: ...` rows (their keys) that are terminal-only by
/// nature, with the reason. The frontend that builds the Settings rows marks
/// them through [`settings_surface`]; the parity table lists them from here.
pub const TERMINAL_ONLY_SETTINGS: &[(&str, &str)] = &[
    (
        "ui.color_depth",
        "The colour depth of the terminal; a desktop window always has full colour.",
    ),
    (
        "ui.kitty_keyboard",
        "The kitty keyboard protocol is a way for a terminal to report keys.",
    ),
    (
        "ui.image_protocol",
        "Which terminal graphics protocol draws inline images; a desktop window draws them itself.",
    ),
    (
        "ui.image_view_text_fallback",
        "The text stand-in for images, for terminals that cannot draw them.",
    ),
    ("ui.text_cursor", "The shape of the terminal's text cursor."),
    (
        "ui.mouse_enabled",
        "Whether the terminal reports the mouse; a desktop window always has it.",
    ),
    (
        "ui.launch_terminal",
        "Which terminal the launcher starts the terminal UI in.",
    ),
    (
        "ui.relaunch_in_terminal",
        "Restarting the terminal UI inside another terminal window.",
    ),
];

/// The surface of the generated Settings row for `key`.
pub fn settings_surface(key: &str) -> Surface {
    TERMINAL_ONLY_SETTINGS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(Surface::Any, |(_, reason)| Surface::TerminalOnly(reason))
}

const SCROLL_REASON: &str =
    "The terminal scrolls panes sideways; the desktop truncates text and resizes panes instead.";
const ARRANGE_REASON: &str =
    "Terminal dialogs are moved and resized by hand; desktop dialogs are modal and centred.";
const PANE_SCROLL_REASON: &str =
    "The terminal scrolls panes sideways; desktop panes ellipsize and resize instead.";
const FOLDER_PICKER_REASON: &str =
    "The terminal's own folder picker; the desktop uses the native folder dialog.";

/// The surface of a registered key action, by its config id. Most are `Any`;
/// the pane-scrolling keys and the folder picker's exist only for the terminal.
pub const fn action_surface(id: &str) -> Surface {
    match id.as_bytes() {
        b"log.details_scroll_left"
        | b"log.details_scroll_right"
        | b"log_files.scroll_left"
        | b"log_files.scroll_right" => Surface::TerminalOnly(SCROLL_REASON),
        // The desktop scrolls a Refs section sideways as the terminal does (its horizontal scrollbar, Alt+Left /
        // Alt+Right): `refs.scroll_left` / `refs.scroll_right` are for both.
        b"status.scroll_left" | b"status.scroll_right" => Surface::TerminalOnly(PANE_SCROLL_REASON),
        b"nav_prefix.arrange_dialog" | b"palette.arrange" => Surface::TerminalOnly(ARRANGE_REASON),
        b"folder_picker.choose"
        | b"folder_picker.new_folder"
        | b"folder_picker.filter"
        | b"folder_picker.toggle_siblings"
        | b"folder_picker.toggle_hidden" => Surface::TerminalOnly(FOLDER_PICKER_REASON),
        _ => Surface::Any,
    }
}

/// The reason the commit message's scroll palette commands are terminal-only.
pub const MESSAGE_SCROLL_REASON: &str =
    "The desktop shows the whole message in a resizable pane instead of scrolling it.";

/// The reason the dialog arrange / pane palette commands are terminal-only.
pub const DIALOG_REASON: &str =
    "Desktop dialogs are modal and centred and their panes do not move, so there is nothing to arrange.";

/// The reason `Quit and cd here` is terminal-only.
pub const QUIT_CD_REASON: &str =
    "Only meaningful in a terminal: the shell is left in the repository's folder.";
