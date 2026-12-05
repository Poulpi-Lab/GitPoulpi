//! The detail pane of the workbench: the fields of the rule under the cursor as widgets. The fields, their
//! kinds and how an edit lands in the rule are `gitpoulpi_app::rewrite_rules::form`'s; a text field is a
//! text input (several lines for a script or a list), a choice a row of buttons, a toggle a check box.
//!
//! The widgets are rebuilt only when the rule or the list of fields changes (a choice may add or remove
//! fields); typing never rebuilds them, so the caret stays where it is. A text the rule did not accept stays
//! on screen with the reason under it.

use crate::check::Checkbox;
use crate::zoom::zpx;
use gitpoulpi_app::rewrite_rules::form::{FieldId, FieldInput, FieldValue};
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
        let mut pane = v_flex().id("rewrite-detail").gap_1().p_2();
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
        // The terminal UI's rule editor: one row per field, its label at the left and its value at the right;
        // a choice of more than two values is a dropdown, the field's hint is the label's tooltip.
        for (at, field) in self.detail.fields.iter().enumerate() {
            let hint = field.hint.map(|h| h.get().to_string());
            let label = div()
                .id(("rewrite-field-label", at))
                .w(gpui_kit::relative(0.45))
                .flex_none()
                .truncate()
                .text_sm()
                .child(SharedString::from(field.title().to_string()))
                .when_some(hint, |d, hint| {
                    d.tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(window, cx)
                    })
                });
            let value: AnyElement = match &field.value {
                FieldValue::Text(_) => match self.widgets.as_ref().and_then(|w| w.items.get(at)) {
                    Some(Widget::Line(input)) => {
                        use gpui_kit::component::Sizable as _;
                        Input::new(input).small().into_any_element()
                    }
                    Some(Widget::Area(area)) => Textarea::new(area).into_any_element(),
                    _ => div().into_any_element(),
                },
                FieldValue::Choice { options, index } if options.len() > 2 => {
                    self.choice_dropdown(at, options, *index, skin, cx)
                }
                FieldValue::Choice { options, index } => {
                    let (accent, border, hover, sel) =
                        (skin.accent, skin.border, skin.hover, skin.selection);
                    h_flex()
                        .gap_1()
                        .flex_wrap()
                        .children(options.iter().enumerate().map(|(k, m)| {
                            let on = k == *index;
                            div()
                                .id(("rewrite-choice", at * 16 + k))
                                .px_2()
                                .h(zpx(22.0))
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
                        }))
                        .into_any_element()
                }
                FieldValue::Toggle(on) => Checkbox::new(("rewrite-toggle", at))
                    .checked(*on)
                    .on_click(cx.listener(move |this, on: &bool, window, cx| {
                        this.edit_field(at, FieldInput::Toggle(*on), window, cx)
                    }))
                    .into_any_element(),
            };
            let mut block = v_flex().child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .min_h(zpx(26.0))
                    .child(label)
                    .child(div().flex_1().min_w_0().child(value)),
            );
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

impl RewriteView {
    /// The options of choice field `field` (0 when it is not a choice).
    pub(super) fn choice_count(&self, field: usize) -> usize {
        match self.detail.fields.get(field).map(|f| &f.value) {
            Some(FieldValue::Choice { options, .. }) => options.len(),
            _ => 0,
        }
    }

    /// Opens (or closes) the dropdown of choice field `field`, the option in force highlighted.
    pub(super) fn toggle_choice_menu(&mut self, field: usize, cx: &mut Context<Self>) {
        self.choice_menu = match (
            self.choice_menu,
            self.detail.fields.get(field).map(|f| &f.value),
        ) {
            (Some((open, _)), _) if open == field => None,
            (_, Some(FieldValue::Choice { index, .. })) => Some((field, *index)),
            _ => None,
        };
        cx.notify();
    }

    /// Option `k` of choice field `field` picked: in force, the dropdown closed.
    pub(super) fn pick_choice(
        &mut self,
        field: usize,
        k: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.choice_menu = None;
        self.edit_field(field, FieldInput::Choice(k), window, cx);
        cx.notify();
    }

    /// A choice of more than two values: the band "value ▾" (the terminal UI's combobox), its list right
    /// under it while open.
    fn choice_dropdown(
        &self,
        at: usize,
        options: &[gitpoulpi_i18n::M],
        index: usize,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let open = self.choice_menu.filter(|(f, _)| *f == at).map(|(_, h)| h);
        let (hover, sel) = (skin.hover, skin.selection);
        let current = options
            .get(index)
            .map(|m| m.get().to_string())
            .unwrap_or_default();
        let band = h_flex()
            .id(("rewrite-dropdown", at))
            .debug_selector(move || format!("rewrite-dropdown-{at}"))
            .h(zpx(22.0))
            .px_2()
            .gap_1()
            .items_center()
            .rounded(zpx(3.0))
            .bg(skin.input_bg)
            .cursor_pointer()
            .hover(move |d| d.bg(hover))
            .child(div().flex_1().min_w_0().truncate().text_sm().child(current))
            .child(
                div()
                    .flex_none()
                    .text_xs()
                    .text_color(skin.muted)
                    .child("\u{25BE}"),
            )
            .on_click(cx.listener(move |this, _, _, cx| this.toggle_choice_menu(at, cx)));
        let list = open.map(|highlight| {
            let rows = options.iter().enumerate().map(|(k, m)| {
                div()
                    .id(("rewrite-dropdown-row", at * 16 + k))
                    .debug_selector(move || format!("rewrite-dropdown-{at}-{k}"))
                    .px_2()
                    .h(zpx(22.0))
                    .flex()
                    .items_center()
                    .text_sm()
                    .cursor_pointer()
                    .hover(move |d| d.bg(hover))
                    .when(k == highlight, move |d| d.bg(sel))
                    .child(m.get().to_string())
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.pick_choice(at, k, window, cx)),
                    )
            });
            gpui_kit::deferred(
                gpui_kit::anchored()
                    .snap_to_window_with_margin(zpx(8.0))
                    .child(
                        v_flex()
                            .occlude()
                            .min_w(zpx(180.0))
                            .py_1()
                            .bg(skin.bg)
                            .border_1()
                            .border_color(skin.border_focused)
                            .rounded(zpx(3.0))
                            .shadow_md()
                            .children(rows),
                    ),
            )
            .with_priority(2)
        });
        v_flex().child(band).children(list).into_any_element()
    }
}
