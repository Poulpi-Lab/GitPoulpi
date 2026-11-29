//! The open diff's own toggles that the shared registry names: a Git LFS pointer as its card or raw text
//! (`r`), only the hunks or the whole file (`Shift+H`), the minimap (`Shift+M`) and the encoding the file
//! is read in (`Shift+C`). The ids map to a [`DiffOp`] here; the work is the diff pane's
//! (`panels/diff/source.rs`, `minimap.rs`).

use std::rc::Rc;

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::PaletteCommand;
use gitpoulpi_core::textconv::{Charset, ALL as CHARSETS};
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};

use super::exec::with_workspace;
use super::palette::{filtered, pick, simple_texts};
use super::picker::{self, PickRow, Provider};
use super::status;
use crate::prefs::PrefsStore;

/// What a diff toggle does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiffOp {
    LfsRaw,
    HunksOnly,
    Minimap,
    /// Mark the changed words of a changed line, or not (`ui.diff_intraline`).
    Intraline,
    ChooseEncoding,
}

/// The op of a key action, if the desktop implements it as a diff toggle.
pub fn for_action(action: Action) -> Option<DiffOp> {
    Some(match action {
        Action::DiffLfsRaw => DiffOp::LfsRaw,
        Action::DiffToggleHunksOnly => DiffOp::HunksOnly,
        Action::DiffToggleMinimap => DiffOp::Minimap,
        Action::DiffChooseEncoding => DiffOp::ChooseEncoding,
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a diff toggle.
pub fn for_palette(command: PaletteCommand) -> Option<DiffOp> {
    Some(match command {
        PaletteCommand::LfsToggleRawPointer => DiffOp::LfsRaw,
        PaletteCommand::ToggleDiffHunksOnly => DiffOp::HunksOnly,
        PaletteCommand::ToggleMinimap => DiffOp::Minimap,
        PaletteCommand::ToggleDiffIntraline => DiffOp::Intraline,
        PaletteCommand::DiffChooseEncoding => DiffOp::ChooseEncoding,
        _ => return None,
    })
}

/// The rows of the encoding list: Auto-detect, then every encoding the editor offers, the current marked.
pub fn encoding_rows(current: Option<Charset>) -> Vec<PickRow> {
    let mark = |on: bool| if on { "*" } else { "" }.to_string();
    let mut rows = vec![pick(
        msg::diff_view::ENC_AUTO_DETECT.get().to_string(),
        mark(current.is_none()),
        |cx| choose(None, cx),
    )];
    for &charset in CHARSETS {
        rows.push(pick(
            charset.name().to_string(),
            mark(current == Some(charset)),
            move |cx| choose(Some(charset), cx),
        ));
    }
    rows
}

/// A pick of the encoding list: the open diff reads the file that way from now on.
fn choose(charset: Option<Charset>, cx: &mut App) {
    let Some(ws) = crate::app::workspace_of(cx) else {
        return;
    };
    let text = ws.update(cx, |ws, cx| {
        ws.diff.update(cx, |d, cx| d.set_encoding(charset, cx))
    });
    status::set(cx, text);
}

/// Opens the list of encodings on the diff's current one.
pub fn open_encoding_picker(current: Option<Charset>, window: &mut Window, cx: &mut App) {
    let title = msg::diff_view::B_ENCODING.get();
    let provider: Provider = Rc::new(move |query, _| filtered(encoding_rows(current), query));
    picker::open(window, cx, simple_texts(title, title), provider);
}

/// Runs a diff toggle.
pub fn run(op: DiffOp, window: &mut Window, cx: &mut App) {
    if op == DiffOp::Minimap {
        let next = !PrefsStore::get(cx).ui().minimap;
        let text = match PrefsStore::set_setting(cx, "desktop.ui.minimap", &next.to_string()) {
            Ok(()) => format!("ui.minimap = {next}"),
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
                        msg::desktop::DIFF_WHOLE_FILE.get()
                    } else {
                        msg::desktop::DIFF_HUNKS_ONLY.get()
                    },
                    cx,
                );
            }
            DiffOp::LfsRaw => {
                let shown = ws
                    .diff
                    .update(cx, |d, cx| d.toggle_lfs_raw(cx).then(|| d.lfs_raw()));
                ws.say(
                    match shown {
                        Some(true) => msg::input::SHOWING_RAW_POINTER.get(),
                        Some(false) => msg::input::SHOWING_LFS_CARD.get(),
                        None => msg::desktop::DIFF_NOT_LFS.get(),
                    },
                    cx,
                );
            }
            DiffOp::ChooseEncoding => {
                let current = ws.diff.read(cx).encoding();
                open_encoding_picker(current, window, cx);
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

    #[test]
    fn the_encoding_list_starts_with_auto_detect_and_marks_the_current_one() {
        let rows = encoding_rows(Some(Charset::Windows1252));
        assert_eq!(
            rows[0].label.as_ref(),
            msg::diff_view::ENC_AUTO_DETECT.get()
        );
        assert_eq!(rows.len(), CHARSETS.len() + 1);
        let marked: Vec<_> = rows.iter().filter(|r| r.shortcut.as_ref() == "*").collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(marked[0].label.as_ref(), Charset::Windows1252.name());
    }
}
