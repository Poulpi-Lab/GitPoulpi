//! The Refs pane's own commands: the name filter, the hierarchy view, marking a ref to drop it on another,
//! folding below a folder, moving between sections and showing or hiding them. Following `refs_ops.rs`:
//! the ids map to a [`RefsPaneOp`] here, `ops.rs` carries one dispatch line per direction and `exec.rs`
//! one line to run it. The work itself is `Workspace::run_refs_pane_op` (`app/workspace/refs_pane.rs`).

use gitpoulpi_app::keymap::Action;
use gitpoulpi_app::palette::vocab::refs_sidebar::SidebarSection;
use gitpoulpi_app::palette::{palette_entry, PaletteCommand};
use gpui_kit::{App, Window};

use crate::app::workspace_of;

/// What a Refs pane command does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RefsPaneOp {
    ClearFilter,
    ToggleHierarchy,
    /// `*` / `_`: unfold or fold the selected folder and every folder inside it.
    FoldBelow {
        expand: bool,
    },
    MarkDrop,
    DropMarked,
    /// Put the selection on the first row of a section.
    FocusSection(SidebarSection),
    /// The next (1) or previous (-1) section that has rows.
    StepSection(isize),
    ToggleSection(SidebarSection),
    ShowWorktrees,
    /// The show/hide checklist.
    SectionsMenu,
    ResetSections,
    UseSectionsForAll,
}

/// The op of a key action, if the desktop implements it as a Refs pane op.
pub fn for_action(action: Action) -> Option<RefsPaneOp> {
    Some(match action {
        Action::RefsToggleHierarchy => RefsPaneOp::ToggleHierarchy,
        Action::RefsMarkDrop => RefsPaneOp::MarkDrop,
        Action::RefsDropMarked => RefsPaneOp::DropMarked,
        Action::RefsExpandBelow => RefsPaneOp::FoldBelow { expand: true },
        Action::RefsCollapseBelow => RefsPaneOp::FoldBelow { expand: false },
        // A palette command bound to a key of its own.
        Action::Palette(_) => return palette_entry(action).and_then(|e| for_palette(e.command)),
        _ => return None,
    })
}

/// The op of a palette command, if the desktop implements it as a Refs pane op.
pub fn for_palette(command: PaletteCommand) -> Option<RefsPaneOp> {
    use PaletteCommand as C;
    Some(match command {
        C::ClearRefsFilter => RefsPaneOp::ClearFilter,
        C::ToggleHierarchy => RefsPaneOp::ToggleHierarchy,
        C::MarkRefAsDropSource => RefsPaneOp::MarkDrop,
        C::DropMarkedRefHere => RefsPaneOp::DropMarked,
        C::NextRefSection => RefsPaneOp::StepSection(1),
        C::PrevRefSection => RefsPaneOp::StepSection(-1),
        C::FocusRefsSection(s) if crate::panels::refs::SectionKind::of_section(s).is_some() => {
            RefsPaneOp::FocusSection(s)
        }
        C::ToggleSidebarSection(s) => RefsPaneOp::ToggleSection(s),
        C::ShowWorktreesSection => RefsPaneOp::ShowWorktrees,
        C::SidebarSectionsMenu => RefsPaneOp::SectionsMenu,
        C::ResetSidebarSections => RefsPaneOp::ResetSections,
        C::UseSidebarSectionsForAll => RefsPaneOp::UseSectionsForAll,
        _ => return None,
    })
}

/// Runs `op` on the window's repository.
pub fn run(op: RefsPaneOp, window: &mut Window, cx: &mut App) {
    match workspace_of(cx) {
        Some(ws) => ws.update(cx, |ws, cx| ws.run_refs_pane_op(op, window, cx)),
        None => super::status::set(cx, crate::strings::OPEN_A_REPOSITORY_FIRST),
    }
}
