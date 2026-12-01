//! The diff's hunk menu as a part of the window: opening it (a right click on a row, the menu key on the
//! cursor row) and carrying out its rows. The rows are `panels::diff::menu::items`; every row runs what the
//! key of the same name runs, on the row the menu was opened on.

use gitpoulpi_i18n::msg;
use gpui_kit::{ClipboardItem, Context, Pixels, Point, Window};

use super::Workspace;
use crate::commands::view_ops::{OpenKind, ViewOp};
use crate::daemon::staging::PartOp;
use crate::panels::diff::menu::MenuOp;
use crate::panels::diff::{CopyWhat, DiffSource};
use crate::ref_target::RefTarget;

impl Workspace {
    /// Opens the hunk menu of diff row `row` at `at`.
    pub(in crate::app) fn open_diff_menu(
        &mut self,
        row: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some((title, items)) = self.diff.update(cx, |d, cx| d.menu_for(row, cx)) else {
            return self.say(msg::input::NO_HUNK_UNDER_CURSOR.get(), cx);
        };
        self.show_menu(
            move |cx| crate::ref_menu::RefMenu::new(items, at, cx).with_title(title),
            RefTarget::Local(String::new()),
            None,
            window,
            cx,
        );
    }

    /// The menu key with the diff in front: the menu of the cursor row.
    pub(in crate::app) fn open_diff_menu_at_cursor(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let row = self.diff.read(cx).cursor_row();
        let at = self.diff.read(cx).row_origin(row);
        self.open_diff_menu(row, at, window, cx);
    }

    /// Runs one row of the hunk menu.
    pub(in crate::app) fn run_diff_menu(
        &mut self,
        op: MenuOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let source = self.diff.read(cx).source();
        let part = |this: &mut Self, op: PartOp, lines: bool, cx: &mut Context<Self>| {
            this.diff.update(cx, |d, cx| {
                if lines {
                    d.request_lines(op, cx)
                } else {
                    d.request_hunk(op, cx)
                }
            })
        };
        let toggle = if source == DiffSource::Staged {
            PartOp::Unstage
        } else {
            PartOp::Stage
        };
        match op {
            MenuOp::ToggleStage => part(self, toggle, false, cx),
            MenuOp::DiscardHunk => part(self, PartOp::Discard, false, cx),
            MenuOp::Lines => part(self, toggle, true, cx),
            MenuOp::DiscardLines => part(self, PartOp::Discard, true, cx),
            MenuOp::FileHistory => self.run_view_op(ViewOp::Open(OpenKind::History), window, cx),
            MenuOp::FileBlame => self.run_view_op(ViewOp::Open(OpenKind::Blame), window, cx),
            MenuOp::CopyPath => {
                if let Some(path) = self.diff.read(cx).current_path() {
                    cx.write_to_clipboard(ClipboardItem::new_string(
                        path.to_string_lossy().into_owned(),
                    ));
                    self.say(msg::status_list::copied_clipboard(path.display()), cx);
                }
            }
            MenuOp::CopySelection => self
                .diff
                .update(cx, |d, cx| d.copy(CopyWhat::Selection, cx)),
            MenuOp::CopyLine => self.diff.update(cx, |d, cx| d.copy(CopyWhat::Line, cx)),
            MenuOp::CopyHunk => self.diff.update(cx, |d, cx| d.copy(CopyWhat::Hunk, cx)),
        }
    }
}
