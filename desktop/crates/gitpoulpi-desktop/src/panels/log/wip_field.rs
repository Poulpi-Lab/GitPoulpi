//! The WIP row's Message cell is the commit form's Summary field, as in the terminal UI (`log_table/wip.rs`,
//! `ComposerField::WipSummary`): a framed field showing the summary (or `// WIP` while it is empty), and a
//! click in it (or `c` in the Log, or the palette's "Edit WIP commit message in the Log") types the summary
//! right there. It is the same text as the right pane's Summary, kept in step both ways; its keys are that
//! field's (Enter moves on to the description, `Ctrl+Enter` commits), and Esc gives the keyboard back to
//! the graph.
//!
//! The Log keeps a field of its own ([`WipField::input`]) rather than drawing the composer's: one text
//! state drawn in two places at once would share one layout and one caret. Each side copies the other's
//! text when it changes (`InputState::set_value` sends no change event, so the copy never echoes).

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, AppContext as _, Context, Entity, Focusable as _, InteractiveElement as _, KeyBinding,
    MouseButton, ParentElement as _, Styled as _, Subscription, Window,
};

use super::{LogEvent, LogPanel};
use crate::theme::Skin;

/// The key context around the field: Esc is its own.
pub const CONTEXT: &str = "GpLogWipField";

gpui_kit::actions!(gp_log_wip_field, [WipFieldLeave]);

/// Binds the field's Esc (inside the Input, so it comes before the Log's own keys).
pub fn init(cx: &mut gpui_kit::App) {
    cx.bind_keys([KeyBinding::new(
        "escape",
        WipFieldLeave,
        Some("GpLogWipField > Input"),
    )]);
}

pub(super) struct WipField {
    pub input: Entity<InputState>,
    _subs: Vec<Subscription>,
}

impl WipField {
    pub(super) fn new(window: &mut Window, cx: &mut Context<LogPanel>) -> Self {
        let input =
            cx.new(|cx| InputState::new(window, cx).placeholder(crate::strings::WIP_PLACEHOLDER));
        let subs = vec![cx.subscribe_in(
            &input,
            window,
            |this: &mut LogPanel, input, ev: &InputEvent, _window, cx| match ev {
                InputEvent::Change => {
                    let typed = input.read(cx).value().to_string();
                    if typed != this.wip_summary {
                        this.wip_summary = typed.clone();
                        cx.emit(LogEvent::WipSummaryTyped(typed));
                        cx.notify();
                    }
                }
                InputEvent::PressEnter { secondary, .. } => {
                    cx.emit(LogEvent::WipEnter {
                        secondary: *secondary,
                    });
                }
                _ => {}
            },
        )];
        Self { input, _subs: subs }
    }
}

impl LogPanel {
    /// The WIP row's field has the keyboard.
    pub fn wip_field_focused(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        self.wip_field
            .input
            .read(cx)
            .focus_handle(cx)
            .is_focused(window)
    }

    /// The WIP row's field (tests read where it laid its text out).
    pub fn wip_field_input(&self) -> Entity<InputState> {
        self.wip_field.input.clone()
    }

    /// What the WIP row's field holds.
    pub fn wip_field_text(&self, cx: &gpui_kit::App) -> String {
        self.wip_field.input.read(cx).value().to_string()
    }

    /// The keyboard goes to the WIP row's field, the WIP row selected (`c` in the Log, the palette, a click
    /// in the cell). `false` when the Log has no WIP row (a clean tree).
    pub fn focus_wip_field(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.has_wip_row() {
            return false;
        }
        if self.selected != 0 {
            self.select(0, cx);
        }
        self.scroll
            .scroll_to_item(0, gpui_kit::ScrollStrategy::Nearest);
        // The caret after the typed summary, as the terminal UI's field opens (this also focuses it).
        self.wip_field.input.update(cx, |s, cx| {
            s.set_cursor_position(
                gpui_kit::component::input::Position::new(0, u32::MAX),
                window,
                cx,
            )
        });
        cx.notify();
        true
    }

    /// Esc in the field: the keyboard goes back to the graph.
    pub fn leave_wip_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// The commit form's summary changed: the field shows it too (never while it is the same text, so the
    /// caret of the one being typed in stays where it is).
    pub(super) fn copy_into_wip_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let summary = self.wip_summary.clone();
        self.wip_field.input.update(cx, |s, cx| {
            if s.value() != summary.as_str() {
                s.set_value(summary, window, cx);
            }
        });
    }

    /// What the rows draw in the WIP row's Message cell: the field, while it has the keyboard, else its
    /// text in a frame.
    pub(super) fn wip_field_cell(&self, window: &Window, cx: &gpui_kit::App) -> WipCell {
        WipCell {
            input: self.wip_field.input.clone(),
            editing: self.wip_field_focused(window, cx),
        }
    }
}

/// The WIP row's field as the rows draw it.
#[derive(Clone)]
pub(super) struct WipCell {
    pub input: Entity<InputState>,
    pub editing: bool,
}

/// The field's text, at rest as typed in: the Input's own `xsmall` size and line (`text_xs`, 1.25 rem),
/// upright. The frame and the Input both take it, so the two states can never drift apart (the Input sets
/// its size on its own frame, so inheriting it is not enough).
fn field_text<E: gpui_kit::Styled>(e: E) -> E {
    e.text_size(gpui_kit::rems(0.75))
        .line_height(gpui_kit::rems(1.25))
        .not_italic()
}

/// The framed field of the WIP row's Message cell: `shown` (the summary in bold, or `// WIP` dimmed) at
/// rest, the field itself while it is typed in, in one font ([`field_text`]), centred in the frame. A press in it is the field's: it takes the
/// keyboard there, never the row's click.
pub(super) fn cell(
    cell: Option<&WipCell>,
    summary: &str,
    me: gpui_kit::WeakEntity<LogPanel>,
    skin: &Skin,
) -> gpui_kit::Div {
    use gpui_kit::component::input::Input;
    use gpui_kit::component::Sizable as _;
    let editing = cell.is_some_and(|c| c.editing);
    let at_rest = if summary.is_empty() {
        // One line, cut short in a narrow column (never wrapped out of the box).
        crate::weight::set(div(), "log-wip-message", false)
            .min_w_0()
            .truncate()
            .text_color(crate::weight::note_color("log-wip-message", skin.muted))
            .child(crate::strings::WIP_PLACEHOLDER)
            .children(crate::weight::text_probe("log-wip-message"))
    } else {
        crate::weight::set(div(), "log-wip-message", true)
            .min_w_0()
            .truncate()
            .text_color(crate::weight::note_color("log-wip-message", skin.text))
            .child(summary.to_string())
            .children(crate::weight::text_probe("log-wip-message"))
    };
    let (me_esc, me_click) = (me.clone(), me);
    div()
        .debug_selector(|| "log-wip-field".into())
        .key_context(CONTEXT)
        // The whole Message cell but the counts after it; in a narrow column the field keeps most of the cell
        // and the counts give way (cut, then gone), so the text stays readable.
        .flex_1()
        .min_w(gpui_kit::relative(0.75))
        .overflow_hidden()
        .h(crate::zoom::zpx(20.0))
        .px(crate::zoom::zpx(4.0))
        .flex()
        .items_center()
        .rounded(crate::zoom::zpx(3.0))
        .bg(skin.input_bg)
        .border_1()
        .border_color(if editing {
            skin.border_focused
        } else {
            skin.border
        })
        .cursor_text()
        .on_action(move |_: &WipFieldLeave, window, cx| {
            let _ = me_esc.update(cx, |this, cx| this.leave_wip_field(window, cx));
        })
        .on_mouse_down(MouseButton::Left, move |_, window, cx| {
            cx.stop_propagation();
            if !editing {
                let _ = me_click.update(cx, |this, cx| this.focus_wip_field(window, cx));
            }
        })
        // The text's line is centred in the box (`items_center`), at rest as typed in.
        .map(field_text)
        .map(|d| match cell.filter(|c| c.editing) {
            Some(c) => d.child(
                div().flex_1().min_w_0().child(field_text(
                    Input::new(&c.input)
                        .xsmall()
                        .appearance(false)
                        .bordered(false)
                        // The frame's own inset is the only one, as at rest: the text does not move
                        // when the field takes the keyboard.
                        .px_0(),
                )),
            ),
            None => d.child(at_rest.min_w(px(0.0))),
        })
}
