//! The commands of the file views: opening the File History, the File View and Blame on a file, and every
//! command of the open view (`history.*`, `file_insight.*`, `image.*` of the registry, the Blame view's
//! palette rows). The ids map to a [`ViewOp`] here; the work is `Workspace::run_view_op`
//! (`app/workspace/file_views.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::blame::BlameOp;
use gitpoulpi_app::palette::vocab::history::HistoryAction;
use gitpoulpi_app::palette::PaletteCommand;
use gpui_kit::{App, Window};

use super::exec::with_workspace;

/// Which view a command opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenKind {
    History,
    Blame,
    FileView,
}

/// A command of the File View and Blame that is not one of the Blame view's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsightOp {
    Close,
    /// Edit the working copy in the built-in editor.
    Edit,
    /// Copy the cursor line.
    Copy,
    LastRow,
    /// Enter: the cursor line's commit in the Log; nothing (and nothing said) on lines not committed yet,
    /// where the card's and the palette's Show in Log say why.
    OpenCommit,
}

/// A command of the image view.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImageOp {
    ZoomIn,
    ZoomOut,
    Fit,
    ActualSize,
    FlipSide,
    WidenBefore,
    WidenAfter,
    ResetSplit,
    EditIn,
    EditDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ViewOp {
    /// Open the view on the open diff's file, else the selected one.
    Open(OpenKind),
    History(HistoryAction),
    Insight(InsightOp),
    Blame(BlameOp),
    Image(ImageOp),
}

/// The op of a key action of the `history`, `file_insight` and `image` contexts.
pub fn for_action(action: Action) -> Option<ViewOp> {
    use Action as A;
    if let Some(a) = HistoryAction::ALL.into_iter().find(|a| a.bind() == action) {
        return Some(ViewOp::History(a));
    }
    if action == A::FileInsightOpenCommit {
        return Some(ViewOp::Insight(InsightOp::OpenCommit));
    }
    if let Some(b) = BlameOp::ALL.into_iter().find(|b| b.action() == action) {
        return Some(ViewOp::Blame(b));
    }
    Some(ViewOp::Image(match action {
        A::FileInsightClose => return Some(ViewOp::Insight(InsightOp::Close)),
        A::FileInsightEdit => return Some(ViewOp::Insight(InsightOp::Edit)),
        A::FileInsightCopy => return Some(ViewOp::Insight(InsightOp::Copy)),
        A::FileInsightLastRow => return Some(ViewOp::Insight(InsightOp::LastRow)),
        A::ImageZoomIn => ImageOp::ZoomIn,
        A::ImageZoomOut => ImageOp::ZoomOut,
        A::ImageFit => ImageOp::Fit,
        A::ImageActualSize => ImageOp::ActualSize,
        A::ImageFlipSide => ImageOp::FlipSide,
        A::ImageWidenBefore => ImageOp::WidenBefore,
        A::ImageWidenAfter => ImageOp::WidenAfter,
        A::ImageResetSplit => ImageOp::ResetSplit,
        A::ImageEditIn => ImageOp::EditIn,
        A::ImageEditDefault => ImageOp::EditDefault,
        _ => return None,
    }))
}

/// The op of a palette command about the file views.
pub fn for_palette(command: PaletteCommand) -> Option<ViewOp> {
    use PaletteCommand as C;
    Some(match command {
        C::History => ViewOp::Open(OpenKind::History),
        C::Blame => ViewOp::Open(OpenKind::Blame),
        C::FileView => ViewOp::Open(OpenKind::FileView),
        C::HistoryView(a) => ViewOp::History(a),
        C::BlameOp(b) => ViewOp::Blame(b),
        C::ImageZoomIn => ViewOp::Image(ImageOp::ZoomIn),
        C::ImageZoomOut => ViewOp::Image(ImageOp::ZoomOut),
        C::ImageFit => ViewOp::Image(ImageOp::Fit),
        C::ImageActualSize => ViewOp::Image(ImageOp::ActualSize),
        C::ImageFlipSide => ViewOp::Image(ImageOp::FlipSide),
        C::ImageWidenBefore => ViewOp::Image(ImageOp::WidenBefore),
        C::ImageWidenAfter => ViewOp::Image(ImageOp::WidenAfter),
        C::ImageResetSplit => ViewOp::Image(ImageOp::ResetSplit),
        C::ImageEditIn | C::OpenWith => ViewOp::Image(ImageOp::EditIn),
        C::ImageEditDefault | C::OpenWithDefault => ViewOp::Image(ImageOp::EditDefault),
        _ => return None,
    })
}

/// The History's keys that work while its right half (the diff, the file or the blame) has the keyboard:
/// the focus and the splitter keys, and the mode keys as Alt chords (the right half's own keys are plain
/// letters).
pub fn from_right_half(
    km: &gitpoulpi_app::keymap::Keymap,
    chord: gitpoulpi_app::keymap::chord::KeyChord,
) -> Option<Action> {
    use HistoryAction as H;
    let action = super::keys::resolve(km, gitpoulpi_app::keymap::Ctx::History, chord);
    let super::keys::Resolved::Command(action) = action else {
        return None;
    };
    let history = HistoryAction::ALL
        .into_iter()
        .find(|a| a.bind() == action)?;
    match history {
        H::SwitchFocus | H::WidenList | H::NarrowList | H::ResetSplit => Some(action),
        H::ShowDiff | H::OpenFile | H::Blame if chord.mods.alt => Some(action),
        _ => None,
    }
}

/// Runs a file view op on the main window.
pub fn run(op: ViewOp, window: &mut Window, cx: &mut App) {
    with_workspace(window, cx, move |ws, window, cx| {
        ws.run_view_op(op, window, cx)
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::keymap::STATIC_ACTIONS;

    #[test]
    fn every_history_file_insight_and_image_key_has_an_op() {
        for d in STATIC_ACTIONS.iter() {
            let id = d.static_id;
            if id.starts_with("history.")
                || id.starts_with("file_insight.")
                || id.starts_with("image.")
            {
                assert!(for_action(d.action).is_some(), "{id}");
            }
        }
    }
}
