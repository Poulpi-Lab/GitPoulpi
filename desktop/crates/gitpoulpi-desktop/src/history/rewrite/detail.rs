//! The detail pane of the workbench: the fields of the rule under the cursor as widgets. The fields, their
//! kinds and how an edit lands in the rule are `gitpoulpi_app::rewrite_rules::form`'s; a text field is a
//! text input (several lines for a script or a list), a choice a row of buttons, a toggle a check box.
//!
//! The widgets are rebuilt only when the rule or the list of fields changes (a choice may add or remove
//! fields); typing never rebuilds them, so the caret stays where it is. A text the rule did not accept stays
//! on screen with the reason under it.

use crate::zoom::zpx;
use gitpoulpi_app::rewrite_rules::form::{FieldId, FieldInput, FieldValue};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::{
    div, AnyElement, AppContext as _, Context, Entity, InteractiveElement as _, IntoElement as _,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Subscription,
    Window,
};

use super::RewriteView;
use crate::theme::Skin;

pub(super) enum Widget {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
    Other,
}

pub(super) struct DetailWidgets {
    rule: usize,
    ids: Vec<FieldId>,
    items: Vec<Widget>,
    _subs: Vec<Subscription>,
}

impl RewriteView {
    /// Builds the widgets of the detail fields when the rule or its list of fields changed.
    pub(super) fn rebuild_widgets(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ids: Vec<FieldId> = self.detail.fields.iter().map(|f| f.id).collect();
        if ids.is_empty() {
            self.widgets = None;
            return;
        }
        if let Some(w) = &self.widgets {
            if w.rule == self.detail.rule && w.ids == ids {
                return;
            }
        }
        let mut items = Vec::new();
        let mut subs = Vec::new();
        for (at, field) in self.detail.fields.clone().into_iter().enumerate() {
            let FieldValue::Text(text) = &field.value else {
                items.push(Widget::Other);
                continue;
            };
            if field.multiline {
                let area = cx.new(|cx| {
                    let mut s = TextareaState::new(window, cx).auto_grow(3, 8);
                    s.set_value(text.clone(), window, cx);
                    s
                });
                subs.push(cx.subscribe_in(
                    &area,
                    window,
                    move |this: &mut RewriteView, area, ev: &InputEvent, window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = area.read(cx).value().to_string();
                            this.edit_field(at, FieldInput::Text(v), window, cx);
                        }
                    },
                ));
                items.push(Widget::Area(area));
            } else {
                let line = cx.new(|cx| {
                    let mut s = InputState::new(window, cx);
                    s.set_value(text.clone(), window, cx);
                    s
                });
                subs.push(cx.subscribe_in(
                    &line,
                    window,
                    move |this: &mut RewriteView, input, ev: &InputEvent, window, cx| {
                        if matches!(ev, InputEvent::Change) {
                            let v = input.read(cx).value().to_string();
                            this.edit_field(at, FieldInput::Text(v), window, cx);
                        }
                    },
                ));
                items.push(Widget::Line(line));
            }
        }
        self.widgets = Some(DetailWidgets {
            rule: self.detail.rule,
            ids,
            items,
            _subs: subs,
        });
    }

    /// The detail pane: one block per field.
    pub(super) fn detail_pane(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let mut pane = v_flex().id("rewrite-detail").gap_3().p_2();
        if self.detail.fields.is_empty() {
            return pane
                .child(
                    div()
                        .text_sm()
                        .text_color(skin.muted)
                        .child(gitpoulpi_i18n::msg::rewrite_view::DETAIL_NONE.get()),
                )
                .into_any_element();
        }
        for (at, field) in self.detail.fields.iter().enumerate() {
            let mut block = v_flex().gap_1().child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(field.title().to_string())),
            );
            match &field.value {
                FieldValue::Text(_) => match self.widgets.as_ref().and_then(|w| w.items.get(at)) {
                    Some(Widget::Line(input)) => block = block.child(Input::new(input)),
                    Some(Widget::Area(area)) => block = block.child(Textarea::new(area)),
                    _ => {}
                },
                FieldValue::Choice { options, index } => {
                    let (accent, border, hover, sel) =
                        (skin.accent, skin.border, skin.hover, skin.selection);
                    block = block.child(h_flex().gap_1().flex_wrap().children(
                        options.iter().enumerate().map(|(k, m)| {
                            let on = k == *index;
                            div()
                                .id(("rewrite-choice", at * 16 + k))
                                .px_2()
                                .h(zpx(24.0))
                                .flex()
                                .items_center()
                                .rounded(zpx(3.0))
                                .border_1()
                                .border_color(if on { accent } else { border })
                                .text_xs()
                                .cursor_pointer()
                                .hover(move |d| d.bg(hover))
                                .when_some(on.then_some(sel), |d, c| d.bg(c))
                                .child(m.get().to_string())
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.edit_field(at, FieldInput::Choice(k), window, cx)
                                }))
                        }),
                    ));
                }
                FieldValue::Toggle(on) => {
                    block = block.child(
                        Checkbox::new(("rewrite-toggle", at))
                            .label(field.title().to_string())
                            .checked(*on)
                            .on_click(cx.listener(move |this, on: &bool, window, cx| {
                                this.edit_field(at, FieldInput::Toggle(*on), window, cx)
                            })),
                    );
                }
            }
            if let Some(hint) = field.hint {
                block = block.child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(hint.get().to_string()),
                );
            }
            if let Some(why) = &field.error {
                block = block.child(
                    div()
                        .id(("rewrite-field-error", at))
                        .text_xs()
                        .text_color(skin.danger)
                        .child(SharedString::from(why.clone())),
                );
            }
            pane = pane.child(block);
        }
        if let Some(script) = self.script_block(skin, cx) {
            pane = pane.child(script);
        }
        pane.into_any_element()
    }
}

use gpui_kit::prelude::FluentBuilder as _;
