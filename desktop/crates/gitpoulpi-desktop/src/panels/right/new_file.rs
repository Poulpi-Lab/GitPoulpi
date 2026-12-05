//! Naming a new file inline in the Unstaged list, as the terminal UI does (`paint_new_file_box`,
//! `NameSpot::Status`): a text box over the row just below the target folder's own row, one level deeper;
//! when the folder has no row (the repository root, a folder with no changes, a flat list) over the first
//! row, behind a muted `folder/` prefix. Enter confirms, Esc cancels; a name refused (empty, taken, outside
//! the repository) is said on the row below and the box stays open. When the list is not on screen (a
//! commit is shown, View all files, the Unstaged box folded) the caller opens the small name box instead.

use gitpoulpi_i18n::msg::menu_inline as m;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, KeyBinding, Subscription, Window,
};

use super::{FileRow, RightEvent, RightPanel, StatusSection};

/// The key context around the inline field: Enter and Esc are its own.
pub const CONTEXT: &str = "GpStatusNewFile";

gpui_kit::actions!(gp_status_new_file, [NewFileConfirm, NewFileCancel]);

/// Binds the field's keys (inside the Input, so they come before the pane's own).
pub fn init(cx: &mut gpui_kit::App) {
    let inside = "GpStatusNewFile > Input";
    cx.bind_keys([
        KeyBinding::new("enter", NewFileConfirm, Some(inside)),
        KeyBinding::new("escape", NewFileCancel, Some(inside)),
    ]);
}

pub(super) struct NewFile {
    /// The folder the file goes in, relative to the root ("" for the root).
    pub folder: String,
    pub input: Entity<InputState>,
    /// Why the typed name was refused, said on the row below.
    pub error: Option<String>,
    _subs: Vec<Subscription>,
}

/// Where the box draws in the Unstaged rows: the row it covers, its depth, the muted folder prefix.
#[derive(Clone)]
pub(super) struct NewFileCell {
    pub row: usize,
    pub depth: usize,
    pub prefix: Option<String>,
    pub input: Entity<InputState>,
    pub error: Option<String>,
}

/// The row the box covers for `folder` among `rows` (the terminal UI's placement).
pub(super) fn place(rows: &[FileRow], folder: &str) -> (usize, usize, Option<String>) {
    let folder_row = (!folder.is_empty())
        .then(|| {
            rows.iter()
                .position(|r| r.folder && !r.collapsed && r.path.trim_end_matches('/') == folder)
        })
        .flatten();
    match folder_row {
        Some(i) => (i + 1, rows[i].depth + 1, None),
        None if folder.is_empty() => (0, 0, None),
        None => (0, 0, Some(format!("{folder}/"))),
    }
}

impl RightPanel {
    /// Opens the inline box for a new file in `folder`. `false` when the Unstaged list is not on screen:
    /// the caller opens the name box instead.
    pub fn begin_new_file(
        &mut self,
        folder: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.is_wip()
            || self.view_all
            || self.collapsed_sections.contains(&StatusSection::Unstaged)
        {
            return false;
        }
        let placeholder = m::PLACEHOLDER_FILE.get();
        let input = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        // A new keystroke takes the refusal away: it was about the name before it.
        let subs = vec![
            cx.subscribe(&input, |this: &mut RightPanel, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    if let Some(n) = this.new_file.as_mut() {
                        if n.error.take().is_some() {
                            cx.notify();
                        }
                    }
                }
            }),
        ];
        let folder = folder.trim_end_matches('/').to_string();
        let (rows, _) = self.section_view(StatusSection::Unstaged);
        let (row, _, _) = place(&rows, &folder);
        self.new_file = Some(NewFile {
            folder,
            input: input.clone(),
            error: None,
            _subs: subs,
        });
        self.scroll
            .scroll_to_item(row, gpui_kit::ScrollStrategy::Nearest);
        window.defer(cx, move |window, cx| {
            input.read(cx).focus_handle(cx).focus(window, cx);
        });
        cx.notify();
        true
    }

    /// The inline box is open.
    pub fn new_file_open(&self) -> bool {
        self.new_file.is_some()
    }

    /// The inline box's field has the keyboard.
    pub fn new_file_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.new_file
            .as_ref()
            .is_some_and(|n| n.input.read(cx).focus_handle(cx).is_focused(window))
    }

    /// What the inline box says it refused, if it did.
    pub fn new_file_error(&self) -> Option<&str> {
        self.new_file.as_ref().and_then(|n| n.error.as_deref())
    }

    /// The refusal of the typed name: the box stays open with it on the row below.
    pub fn refuse_new_file(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(n) = self.new_file.as_mut() {
            n.error = Some(why);
            cx.notify();
        }
    }

    /// Closes the box; the keyboard goes back to the list.
    pub fn end_new_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.new_file.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Enter: the workspace checks the name and creates the file (`RightEvent::CreateFile`).
    pub(super) fn confirm_new_file(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.new_file.as_ref() else {
            return;
        };
        let name = n.input.read(cx).value().to_string();
        cx.emit(RightEvent::CreateFile {
            folder: n.folder.clone(),
            name,
        });
    }

    /// What the Unstaged rows draw: the box over its row.
    pub(super) fn new_file_cell(&self, rows: &[FileRow]) -> Option<NewFileCell> {
        let n = self.new_file.as_ref()?;
        let (row, depth, prefix) = place(rows, &n.folder);
        Some(NewFileCell {
            row,
            depth,
            prefix,
            input: n.input.clone(),
            error: n.error.clone(),
        })
    }
}
