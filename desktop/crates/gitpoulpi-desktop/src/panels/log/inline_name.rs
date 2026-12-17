//! Naming a new branch or tag (or renaming a branch from its pill) inline in the Log, as the terminal UI does (`log_inline_ref.rs`,
//! `InputMode::InlineName`): a text box in the Ref column of the row of the commit the new ref will point
//! at, over the pills that commit carries. Enter confirms, Esc cancels; a name git would refuse (or a ref
//! that exists) is said on the same row and the box stays open. When the row cannot carry it (another
//! view is in the centre, the Ref column is hidden or too narrow, the commit is not loaded) the caller
//! falls back to the small name box (`ref_forms.rs`), as the terminal UI's `ref_name_box.rs` does.

use std::cell::Cell;
use std::rc::Rc;

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg::menu_inline as m;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    AppContext as _, Context, Entity, Focusable as _, KeyBinding, Subscription, Window,
};

use super::order::LogColumn;
use super::{LogEvent, LogPanel};

/// The key context around the inline field: Enter and Esc are its own.
pub const CONTEXT: &str = "GpLogInlineName";

gpui_kit::actions!(gp_log_inline_name, [InlineConfirm, InlineCancel]);

/// Binds the field's keys (inside the Input, so they come before the Log's own).
pub fn init(cx: &mut gpui_kit::App) {
    let inside = "GpLogInlineName > Input";
    cx.bind_keys([
        KeyBinding::new("enter", InlineConfirm, Some(inside)),
        KeyBinding::new("escape", InlineCancel, Some(inside)),
    ]);
}

/// What the inline box names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameKind {
    Branch,
    Tag,
    /// The name of an annotated tag: its message is asked next (the terminal UI's `NewAnnotatedTagAt`).
    AnnotatedTag,
    /// A new name for the local branch the box was opened with (the terminal UI's `RenameSpot::Pill`).
    Rename,
}

/// The narrowest Ref column the box is drawn in (below it, the name box takes over).
const MIN_REF_W: f32 = 48.0;

pub(super) struct InlineName {
    pub kind: NameKind,
    pub at: Oid,
    /// Named from a commit's menu ("Create branch here..."), not at HEAD.
    pub at_commit: bool,
    /// The branch being renamed ([`NameKind::Rename`]): the box opens with its name typed.
    pub old: Option<String>,
    pub input: Entity<InputState>,
    /// Why the typed name was refused, said on the row.
    pub error: Option<String>,
    /// The caret still has to go after the typed name (see [`InlineCell::caret_end`]).
    caret_end: Rc<Cell<bool>>,
    _subs: Vec<Subscription>,
}

/// The inline box as the rows draw it.
#[derive(Clone)]
pub(super) struct InlineCell {
    pub row: usize,
    pub input: Entity<InputState>,
    pub error: Option<String>,
    /// Set while the caret has to go after the typed name, once the box was laid out: as the terminal
    /// UI's prompt shows the end of a name too long for the column (`set_value` scrolls to the start,
    /// and a box never drawn cannot scroll). The row clears it after painting the box.
    pub caret_end: Rc<Cell<bool>>,
}

impl LogPanel {
    /// Opens the inline box on the row of `at`. `false` when the row cannot carry it: the caller opens the
    /// name box instead.
    pub fn begin_inline_name(
        &mut self,
        kind: NameKind,
        at: Oid,
        at_commit: bool,
        old: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(row) = self.row_of(at) else {
            return false;
        };
        if !self.columns.order.shown().contains(&LogColumn::Ref)
            || self.columns.layout().ref_w < crate::zoom::scale(MIN_REF_W)
        {
            return false;
        }
        let placeholder = match kind {
            NameKind::Branch | NameKind::Rename => m::PLACEHOLDER_BRANCH.get(),
            NameKind::Tag | NameKind::AnnotatedTag => m::PLACEHOLDER_TAG.get(),
        };
        let typed = old.clone().unwrap_or_default();
        let typed_empty = typed.is_empty();
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder(placeholder);
            if !typed.is_empty() {
                state.set_value(typed, window, cx);
            }
            state
        });
        // A new keystroke takes the refusal away: it was about the name before it.
        let subs = vec![
            cx.subscribe(&input, |this: &mut LogPanel, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    if let Some(n) = this.inline_name.as_mut() {
                        if n.error.take().is_some() {
                            cx.notify();
                        }
                    }
                }
            }),
        ];
        self.inline_name = Some(InlineName {
            kind,
            at,
            at_commit,
            old,
            input: input.clone(),
            error: None,
            caret_end: Rc::new(Cell::new(!typed_empty)),
            _subs: subs,
        });
        // The box's commit becomes the Log's selection, as the terminal UI's first frame of the prompt
        // selects it (`frame.rs`, "brings that commit into view (and selects it)"); the right pane stays
        // what it showed (the terminal UI moves only the Log's cursor).
        if self.selected != row {
            self.select_row(row, false, cx);
        }
        self.scroll
            .scroll_to_item(row, gpui_kit::ScrollStrategy::Nearest);
        window.defer(cx, move |window, cx| {
            input.read(cx).focus_handle(cx).focus(window, cx);
        });
        cx.notify();
        true
    }

    /// Whether the row of `at` is in the Log's view now (loaded and not scrolled away): the palette's
    /// rename takes the pill only when it is on screen, it never scrolls to it (`frame.rs`).
    pub fn commit_on_screen(&self, at: Oid) -> bool {
        let Some(row) = self.row_of(at) else {
            return false;
        };
        let state = self.scroll.0.borrow();
        let (bounds, offset) = (state.base_handle.bounds(), state.base_handle.offset());
        let ch = crate::graph::ch();
        let first = (-offset.y.as_f32() / ch).max(0.0);
        let shown = bounds.size.height.as_f32() / ch;
        let row = row as f32;
        row >= first.floor() && row + 1.0 <= first + shown + 0.5
    }

    /// The inline box is open.
    pub fn inline_name_open(&self) -> bool {
        self.inline_name.is_some()
    }

    /// The inline box's field has the keyboard.
    pub fn inline_name_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.inline_name
            .as_ref()
            .is_some_and(|n| n.input.read(cx).focus_handle(cx).is_focused(window))
    }

    /// What the inline box holds, while it is open.
    pub fn inline_name_text(&self, cx: &gpui_kit::App) -> Option<String> {
        let n = self.inline_name.as_ref()?;
        Some(n.input.read(cx).value().to_string())
    }

    /// How far the inline box's text is scrolled to the left (zero: its start shows), while it is open.
    pub fn inline_name_scrolled(&self, cx: &gpui_kit::App) -> Option<f32> {
        let n = self.inline_name.as_ref()?;
        Some(-f32::from(n.input.read(cx).scroll_offset().x))
    }

    /// What the inline box says it refused, if it did.
    pub fn inline_name_error(&self) -> Option<&str> {
        self.inline_name.as_ref().and_then(|n| n.error.as_deref())
    }

    /// The refusal of the typed name: the box stays open with it on the row.
    pub fn refuse_inline_name(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(n) = self.inline_name.as_mut() {
            n.error = Some(why);
            cx.notify();
        }
    }

    /// Closes the box; the keyboard goes back to the rows.
    pub fn end_inline_name(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.inline_name.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Enter: the workspace checks the name and creates the ref (`LogEvent::NameRef`).
    pub(super) fn confirm_inline_name(&mut self, cx: &mut Context<Self>) {
        let Some(n) = self.inline_name.as_ref() else {
            return;
        };
        let name = n.input.read(cx).value().to_string();
        cx.emit(LogEvent::NameRef {
            kind: n.kind,
            at: n.at,
            at_commit: n.at_commit,
            old: n.old.clone(),
            name,
        });
    }

    /// The display row the open name box is on.
    pub fn inline_name_row(&self) -> Option<usize> {
        self.row_of(self.inline_name.as_ref()?.at)
    }

    /// What the rows draw: the box on its commit's row.
    pub(super) fn inline_cell(&self) -> Option<InlineCell> {
        let n = self.inline_name.as_ref()?;
        Some(InlineCell {
            row: self.row_of(n.at)?,
            input: n.input.clone(),
            error: n.error.clone(),
            caret_end: n.caret_end.clone(),
        })
    }
}
