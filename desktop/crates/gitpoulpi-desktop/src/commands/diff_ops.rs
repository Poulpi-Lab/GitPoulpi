//! The open diff's own toggles that the shared registry names: a Git LFS pointer as its card or raw text
//! (`r`), only the hunks or the whole file (`Shift+H`), the minimap (`Shift+M`) and the encoding the file
//! is read in (`Shift+C`). The ids map to a [`DiffOp`] here; the work is the diff pane's
//! (`panels/diff/source.rs`, `minimap.rs`).

use gitpoulpi_app::keymap::{self, Action};
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use super::exec::with_workspace;
use super::status;
use crate::prefs::PrefsStore;

/// What a diff toggle does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffOp {
    /// `key`: the `r` key, whose line names the key that goes back (the palette row's does not).
    LfsRaw {
        key: bool,
    },
    HunksOnly,
    Minimap,
    /// Mark the changed words of a changed line, or not (`ui.diff_intraline`).
    Intraline,
    ChooseEncoding,
}

/// The op of a key action, if the desktop implements it as a diff toggle.
pub fn for_action(action: Action) -> Option<DiffOp> {
    Some(match action {
        Action::DiffLfsRaw => DiffOp::LfsRaw { key: true },
        Action::DiffToggleHunksOnly => DiffOp::HunksOnly,
        Action::DiffToggleMinimap => DiffOp::Minimap,
        Action::DiffChooseEncoding => DiffOp::ChooseEncoding,
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a diff toggle.
pub fn for_palette(command: PaletteCommand) -> Option<DiffOp> {
    Some(match command {
        PaletteCommand::LfsToggleRawPointer => DiffOp::LfsRaw { key: false },
        PaletteCommand::ToggleDiffHunksOnly => DiffOp::HunksOnly,
        PaletteCommand::ToggleMinimap => DiffOp::Minimap,
        PaletteCommand::ToggleDiffIntraline => DiffOp::Intraline,
        PaletteCommand::DiffChooseEncoding => DiffOp::ChooseEncoding,
        _ => return None,
    })
}

/// Runs a diff toggle.
pub fn run(op: DiffOp, window: &mut Window, cx: &mut App) {
    if op == DiffOp::Minimap {
        let next = !PrefsStore::get(cx).ui().minimap;
        let text = match PrefsStore::set_setting(cx, "desktop.ui.minimap", &next.to_string()) {
            Ok(()) if next => msg::diff_actions::MINIMAP_ON.get().to_string(),
            Ok(()) => msg::diff_actions::MINIMAP_OFF.get().to_string(),
            Err(why) => format!("ui.minimap: {why}"),
        };
        return status::set(cx, text);
    }
    if op == DiffOp::Intraline {
        let next = !PrefsStore::get(cx).ui().diff_intraline;
        let text = match PrefsStore::set_setting(cx, "desktop.ui.diff_intraline", &next.to_string())
        {
            Ok(()) if next => msg::diff_actions::INTRALINE_ON.get().to_string(),
            Ok(()) => msg::diff_actions::INTRALINE_OFF.get().to_string(),
            Err(why) => format!("ui.diff_intraline: {why}"),
        };
        return status::set(cx, text);
    }
    with_workspace(window, cx, move |ws, window, cx| {
        if !ws.diff_is_open() {
            return ws.say(msg::palette::WHY_THE_DIFF_VIEW_ISN_T_OPEN.get(), cx);
        }
        match op {
            DiffOp::HunksOnly => {
                let whole = ws.diff.update(cx, |d, cx| {
                    d.toggle_hunks_only(cx);
                    !d.hunks_only()
                });
                ws.say(
                    if whole {
                        msg::input::DIFF_WHOLE_FILE.get()
                    } else {
                        msg::input::DIFF_HUNKS_ONLY.get()
                    },
                    cx,
                );
            }
            DiffOp::LfsRaw { key } => {
                let raw = ws.diff.update(cx, |d, cx| d.toggle_lfs_raw(cx));
                // The terminal UI's words: the key's line also names the key that goes back, the palette's
                // does not.
                let text = match (key, raw) {
                    (false, true) => msg::input::SHOWING_RAW_POINTER.get().to_string(),
                    (false, false) => msg::input::SHOWING_LFS_CARD.get().to_string(),
                    (true, true) => msg::input::showing_raw_pointer_hint(keymap::hint(
                        &keymap::current(),
                        Action::DiffLfsRaw,
                        msg::input::HINT_BACK_TO_LFS_CARD.get(),
                    )),
                    (true, false) => msg::input::showing_lfs_card_hint(keymap::hint(
                        &keymap::current(),
                        Action::DiffLfsRaw,
                        msg::input::HINT_RAW_POINTER.get(),
                    )),
                };
                ws.say(text, cx);
            }
            DiffOp::ChooseEncoding => {
                ws.open_encoding_menu(window, cx);
            }
            DiffOp::Minimap | DiffOp::Intraline => {}
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_and_its_palette_twin_agree() {
        assert_eq!(
            for_action(Action::DiffToggleHunksOnly),
            for_palette(PaletteCommand::ToggleDiffHunksOnly)
        );
        assert_eq!(
            for_action(Action::DiffChooseEncoding),
            for_palette(PaletteCommand::DiffChooseEncoding)
        );
        assert_eq!(
            for_action(Action::DiffToggleMinimap),
            for_palette(PaletteCommand::ToggleMinimap)
        );
    }
}
