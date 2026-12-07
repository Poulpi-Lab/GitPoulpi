//! Renaming a local branch in place, over its LOCAL row (the terminal UI's `RenameSpot::Refs`,
//! `sidebar.rs`): a text box from the row's label to its end with the name typed, the refusal on the row
//! below (above on the last row). Enter asks the window to rename (`RefsEvent::Rename`), Esc closes it.
//! When the row is not drawn (LOCAL folded, the name under a folded folder or filtered away) the caller
//! falls back to the Log's pill or the name box, as the terminal UI does.

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::{
    App, AppContext as _, Context, Entity, Focusable as _, KeyBinding, Subscription, Window,
};

use super::model::Kind;
use super::{RefsEvent, RefsPanel};
use crate::ref_target::RefTarget;

/// The key context around the rename field: Enter and Esc are its own.
pub const CONTEXT: &str = "GpRefsRename";

gpui_kit::actions!(gp_refs_rename, [RenameConfirm, RenameCancel]);

pub fn init(cx: &mut gpui_kit::App) {
    let inside = "GpRefsRename > Input";
    cx.bind_keys([
        KeyBinding::new("enter", RenameConfirm, Some(inside)),
        KeyBinding::new("escape", RenameCancel, Some(inside)),
    ]);
}

pub(super) struct Rename {
    /// The branch being renamed.
    pub name: String,
    pub input: Entity<InputState>,
    /// Why the typed name was refused, said under the row.
    pub error: Option<String>,
    _subs: Vec<Subscription>,
}

impl RefsPanel {
    /// Opens the box over `name`'s LOCAL row with the name typed. `false` when the pane does not draw that
    /// row: the caller takes the next spot.
    pub fn begin_rename(
        &mut self,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.closed.contains(&Kind::Local) {
            return false;
        }
        let Some(ix) = self.section(Kind::Local).and_then(|s| {
            s.rows.iter().position(|row| {
                matches!(super::ops::target_of(s, row), Some(RefTarget::Local(n)) if n == name)
            })
        }) else {
            return false;
        };
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx)
                .placeholder(gitpoulpi_i18n::msg::menu_inline::PLACEHOLDER_BRANCH.get());
            state.set_value(name.to_string(), window, cx);
            state
        });
        // A new keystroke takes the refusal away: it was about the name before it.
        let subs = vec![
            cx.subscribe(&input, |this: &mut RefsPanel, _, ev: &InputEvent, cx| {
                if matches!(ev, InputEvent::Change) {
                    if let Some(r) = this.rename.as_mut() {
                        if r.error.take().is_some() {
                            cx.notify();
                        }
                    }
                }
            }),
        ];
        self.rename = Some(Rename {
            name: name.to_string(),
            input: input.clone(),
            error: None,
            _subs: subs,
        });
        self.select(Kind::Local, ix, cx);
        window.defer(cx, move |window, cx| {
            input.read(cx).focus_handle(cx).focus(window, cx);
        });
        cx.notify();
        true
    }

    /// The rename box is open.
    pub fn rename_open(&self) -> bool {
        self.rename.is_some()
    }

    /// Whether the rename box has the keyboard.
    pub fn rename_focused(&self, window: &Window, cx: &App) -> bool {
        self.rename
            .as_ref()
            .is_some_and(|r| r.input.read(cx).focus_handle(cx).is_focused(window))
    }

    /// What the rename box holds, while it is open.
    pub fn rename_text(&self, cx: &gpui_kit::App) -> Option<String> {
        Some(self.rename.as_ref()?.input.read(cx).value().to_string())
    }

    /// What the rename box says it refused, if it did.
    pub fn rename_error(&self) -> Option<&str> {
        self.rename.as_ref().and_then(|r| r.error.as_deref())
    }

    /// The refusal of the typed name: the box stays open with it under the row.
    pub fn refuse_rename(&mut self, why: String, cx: &mut Context<Self>) {
        if let Some(r) = self.rename.as_mut() {
            r.error = Some(why);
            cx.notify();
        }
    }

    /// Closes the box; the keyboard goes back to the rows.
    pub fn end_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.rename.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Enter: the window checks the name and renames (`RefsEvent::Rename`).
    pub(super) fn confirm_rename(&mut self, cx: &mut Context<Self>) {
        let Some(r) = self.rename.as_ref() else {
            return;
        };
        cx.emit(RefsEvent::Rename {
            old: r.name.clone(),
            new: r.input.read(cx).value().to_string(),
        });
    }

    /// The box as the rows draw it: the branch's name, its field and the refusal.
    pub(super) fn rename_cell(&self) -> Option<(String, Entity<InputState>, Option<String>)> {
        let r = self.rename.as_ref()?;
        Some((r.name.clone(), r.input.clone(), r.error.clone()))
    }
}
