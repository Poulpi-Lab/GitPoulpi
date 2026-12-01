//! Naming a new branch or tag, or renaming a branch from its pill, inline in the Log (the terminal UI's
//! `log_inline_ref`): a text box appears in the Ref column on the row of the commit the ref will point at,
//! drawn over whatever pills that commit carries. Enter confirms, Esc cancels, and a name git would refuse (or
//! a ref that already exists) is written on the same row, in its Message cell, with the box still open. When
//! the Ref column is hidden or squeezed away the caller falls back to the dialog.

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg::menu_inline as m;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, Sizable as _};
use gpui_kit::{
    div, px, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _,
    IntoElement, ParentElement as _, Styled as _, Subscription, Window,
};

use super::order::LogColumn;
use super::LogPanel;
use crate::app::workspace_of;
use crate::daemon::refs_ops::{self as rules, NewRef};
use crate::theme::Skin;

/// The narrowest Ref column that holds a usable box (the terminal UI's 8 cells).
const MIN_BOX_PX: f32 = 80.0;

/// What the box is naming.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InlineKind {
    Branch,
    Tag,
    /// A branch renamed from its pill: its old name.
    Rename(String),
}

pub struct InlineName {
    pub commit: Oid,
    pub kind: InlineKind,
    pub input: Entity<InputState>,
    /// Why the name was refused, written on the row.
    pub error: Option<String>,
    /// The text as last seen (Enter reports a change too: the same text must not clear the complaint).
    text: String,
    _sub: Subscription,
}

/// What the row of the commit draws.
#[derive(Clone)]
pub(super) struct InlineView {
    pub commit: Oid,
    pub input: Entity<InputState>,
    pub error: Option<String>,
}

/// The box over the Ref cell.
pub(super) fn box_element(view: &InlineView, skin: &Skin) -> gpui_kit::AnyElement {
    // One row tall, whatever the input's own padding: the box must not push the row's height.
    h_flex()
        .debug_selector(|| "log-inline-box".to_string())
        .w_full()
        .min_w_0()
        .h(px(crate::graph::ch() - 2.0))
        .overflow_hidden()
        .rounded(crate::zoom::zpx(3.0))
        .border_1()
        .border_color(if view.error.is_some() {
            skin.danger
        } else {
            skin.accent
        })
        .child(
            div().w_full().child(
                Input::new(&view.input)
                    .small()
                    .appearance(false)
                    .bordered(false),
            ),
        )
        .into_any_element()
}

/// The error, over the Message cell.
pub(super) fn error_element(text: String, skin: &Skin) -> gpui_kit::Div {
    div()
        .debug_selector(|| "log-inline-error".to_string())
        .flex_1()
        .min_w_0()
        .px_2()
        .truncate()
        .bg(skin.danger.opacity(0.25))
        .text_color(skin.danger)
        .child(text)
}

impl LogPanel {
    /// Opens the box for a new branch on `commit`. `false`: no room for it, the dialog is the way.
    pub fn start_inline_branch(
        &mut self,
        commit: Oid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open_inline(commit, InlineKind::Branch, "", window, cx)
    }

    /// Opens the box for a new (lightweight) tag on `commit`.
    pub fn start_inline_tag(
        &mut self,
        commit: Oid,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.open_inline(commit, InlineKind::Tag, "", window, cx)
    }

    /// Opens the box to rename local branch `old` on the commit it points at.
    pub fn start_inline_rename(
        &mut self,
        old: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(tip) = self.data.refs.iter().find_map(|r| match &r.kind {
            gitpoulpi_core::domain::RefKind::LocalBranch { name } if name == old => Some(r.target),
            _ => None,
        }) else {
            return false;
        };
        self.open_inline(tip, InlineKind::Rename(old.to_string()), old, window, cx)
    }

    fn open_inline(
        &mut self,
        commit: Oid,
        kind: InlineKind,
        initial: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(row) = self.data.position_of(commit) else {
            return false;
        };
        let shown = self.columns.order.shown();
        let ref_w = self.columns.layout().ref_w;
        if !shown.contains(&LogColumn::Ref) || ref_w < crate::zoom::scale(MIN_BOX_PX) {
            return false;
        }
        let placeholder = match kind {
            InlineKind::Tag => m::PLACEHOLDER_TAG.get(),
            InlineKind::Branch | InlineKind::Rename(_) => m::PLACEHOLDER_BRANCH.get(),
        };
        let initial = initial.to_string();
        let initial_text = initial.clone();
        let input = cx.new(|cx| {
            let mut state = InputState::new(window, cx).placeholder(placeholder);
            if !initial.is_empty() {
                state.set_value(initial.clone(), window, cx);
            }
            state
        });
        let sub = cx.subscribe_in(
            &input,
            window,
            |this: &mut LogPanel, input, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.submit_inline(window, cx),
                InputEvent::Change => {
                    // Typing again clears the complaint.
                    let now = input.read(cx).value().to_string();
                    if let Some(i) = this.inline.as_mut() {
                        if i.text != now {
                            i.text = now;
                            if i.error.take().is_some() {
                                cx.notify();
                            }
                        }
                    }
                }
                _ => {}
            },
        );
        input.read(cx).focus_handle(cx).focus(window, cx);
        self.select(row, cx);
        self.inline = Some(InlineName {
            commit,
            kind,
            input,
            error: None,
            text: initial_text,
            _sub: sub,
        });
        cx.notify();
        true
    }

    /// The commit the open box is naming a ref on, and what it is naming.
    pub fn inline_open(&self) -> Option<(Oid, InlineKind)> {
        self.inline.as_ref().map(|i| (i.commit, i.kind.clone()))
    }

    /// The error written on the box's row.
    pub fn inline_error(&self) -> Option<String> {
        self.inline.as_ref().and_then(|i| i.error.clone())
    }

    /// What the row of a commit draws for the box (nothing while none is open).
    pub(super) fn inline_view(&self) -> Option<InlineView> {
        self.inline.as_ref().map(|i| InlineView {
            commit: i.commit,
            input: i.input.clone(),
            error: i.error.clone(),
        })
    }

    /// Esc: closes the box and names nothing. `false` when none is open.
    pub(super) fn cancel_inline(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.inline.take().is_none() {
            return false;
        }
        self.focus.focus(window, cx);
        cx.notify();
        true
    }

    /// Enter: the name is checked by the rule the dialog uses; a refusal stays on the row with the box open,
    /// a good name runs the same action the dialog would.
    fn submit_inline(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.inline.as_ref() else {
            return;
        };
        let (commit, kind) = (open.commit, open.kind.clone());
        let raw = open.input.read(cx).value().to_string();
        let refs = self.data.refs.as_ref().clone();
        let checked = match &kind {
            InlineKind::Branch => rules::validate_new_ref(NewRef::Branch, &raw, &refs),
            InlineKind::Tag => rules::validate_new_ref(NewRef::Tag, &raw, &refs),
            InlineKind::Rename(old) if raw.trim() == old => Ok(old.clone()),
            InlineKind::Rename(old) => rules::validate_rename(old, &raw, &refs),
        };
        let name = match checked {
            Ok(name) => name,
            Err(why) => {
                if let Some(i) = self.inline.as_mut() {
                    i.error = Some(why);
                }
                cx.notify();
                return;
            }
        };
        self.inline = None;
        self.focus.focus(window, cx);
        cx.notify();
        let Some(ws) = workspace_of(cx) else {
            return;
        };
        ws.update(cx, |ws, cx| match kind {
            InlineKind::Branch => ws.inline_create_branch(name, commit, cx),
            InlineKind::Tag => ws.inline_create_tag(name, commit, cx),
            InlineKind::Rename(old) => {
                if old != name {
                    ws.inline_rename(old, name, cx)
                }
            }
        });
    }
}
