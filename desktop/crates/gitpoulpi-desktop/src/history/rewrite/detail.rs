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
    /// Whether the rule's settings are the pane in focus (one of its fields has the keyboard, or a rule was
    /// just picked): the Rule pane then has the accent frame, as the terminal UI's `Focus::Detail`.
    pub fn detail_has_focus(&self, window: &Window, cx: &gpui_kit::App) -> bool {
        use gpui_kit::Focusable as _;
        if self.detail_focus && !self.keys_in_preview() {
            return true;
        }
        self.widgets.as_ref().is_some_and(|w| {
            w.items.iter().any(|item| match item {
                Widget::Line(input) => input.read(cx).focus_handle(cx).is_focused(window),
                Widget::Area(area) => area.read(cx).focus_handle(cx).is_focused(window),
                Widget::Other => false,
            })
        })
    }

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
            // The script is edited in its own overlay (`script_editor.rs`): the pane shows one line of it.
            if field.id == FieldId::ScriptText {
                items.push(Widget::Other);
                continue;
            }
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
                        if matches!(ev, InputEvent::Focus) {
                            this.detail_cursor_to(at, cx);
                        }
                    },
                ));
                items.push(Widget::Area(area));
            } else {
                // The field's hint stands in the empty field, as the terminal UI draws it
                // (`rewrite_view/render.rs`, `paint_field`).
                let hint = field.hint.map(|h| h.get().to_string());
                let line = cx.new(|cx| {
                    let mut s = InputState::new(window, cx);
                    if let Some(hint) = hint {
                        s = s.placeholder(hint);
                    }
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
                        if matches!(ev, InputEvent::Focus) {
                            this.detail_cursor_to(at, cx);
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
    pub(super) fn detail_pane(
        &self,
        skin: &Skin,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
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
        // A tool the rule needs is missing: the line with its install hint, "Check again" at the right
        // (the terminal UI's `paint_detail` first row).
        if let Some(missing) = self.missing_tools(self.cursor()).first() {
            pane = pane.child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .id("rewrite-tool-missing")
                            .debug_selector(|| "rewrite-tool-missing".into())
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .text_color(skin.warning)
                            .child(missing.line()),
                    )
                    .child(
                        super::render::button(
                            skin,
                            "rewrite-check-tools",
                            gitpoulpi_i18n::msg::rewrite_view::CHECK_AGAIN.get(),
                            false,
                        )
                        .debug_selector(|| "rewrite-check-tools".into())
                        .flex_none()
                        .on_click(cx.listener(|this, _, _, cx| this.check_tools(cx))),
                    ),
            );
        }
        // The terminal UI's rule editor: one row per field, its label at the left (in the danger colour while
        // the field holds an error) and its value at the right; a choice of more than two values is a
        // dropdown. The hint stands in an empty text field, right of a choice; a check box has no room for
        // it, so there it is the label's tooltip.
        for (at, field) in self.detail.fields.iter().enumerate() {
            let hint = field
                .hint
                .filter(|_| matches!(field.value, FieldValue::Toggle(_)))
                .map(|h| h.get().to_string());
            let label = div()
                .id(("rewrite-field-label", at))
                .w(gpui_kit::relative(0.45))
                .flex_none()
                .truncate()
                .text_sm()
                .when(field.error.is_some(), |d| d.text_color(skin.danger))
                .child(SharedString::from(field.title().to_string()))
                .when_some(hint, |d, hint| {
                    d.tooltip(move |window, cx| {
                        gpui_kit::component::tooltip::Tooltip::new(hint.clone()).build(window, cx)
                    })
                });
            let value: AnyElement = match &field.value {
                // The script's first line and how many more (the terminal UI's `first_line`); a press opens
                // the editor.
                FieldValue::Text(text) if field.id == FieldId::ScriptText => {
                    let hover = skin.hover;
                    div()
                        .id("rewrite-script-field")
                        .debug_selector(|| "rewrite-script-field".into())
                        .h(zpx(22.0))
                        .px_2()
                        .flex()
                        .items_center()
                        .rounded(zpx(3.0))
                        .bg(skin.input_bg)
                        .hover(move |d| d.bg(hover))
                        .cursor_pointer()
                        .text_sm()
                        .child(div().min_w_0().truncate().child(first_line(text)))
                        .on_click(
                            cx.listener(|this, _, window, cx| this.open_script_editor(window, cx)),
                        )
                        .into_any_element()
                }
                FieldValue::Text(_) => match self.widgets.as_ref().and_then(|w| w.items.get(at)) {
                    Some(Widget::Line(input)) => {
                        use gpui_kit::component::Sizable as _;
                        Input::new(input).small().into_any_element()
                    }
                    Some(Widget::Area(area)) => Textarea::new(area).into_any_element(),
                    _ => div().into_any_element(),
                },
                FieldValue::Choice { options, index } if options.len() > 2 => h_flex()
                    .gap_2()
                    .items_center()
                    .child(self.choice_dropdown(at, options, *index, skin, cx))
                    .when_some(field.hint, |d, hint| {
                        d.child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(skin.muted)
                                .child(hint.get()),
                        )
                    })
                    .into_any_element(),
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
            // The field under the cursor is drawn selected while the pane has the keys (the terminal UI's
            // `paint_field`); a press on a row puts the cursor there.
            let selected = focused && at == self.detail.cursor;
            let sel = skin.selection;
            let mut block = v_flex().child(
                h_flex()
                    .id(("rewrite-field-row", at))
                    .debug_selector(move || format!("rewrite-field-row-{at}"))
                    .gap_2()
                    .items_center()
                    .min_h(zpx(26.0))
                    .rounded(zpx(3.0))
                    .when(selected, move |d| d.bg(sel))
                    .on_mouse_down(
                        gpui_kit::MouseButton::Left,
                        cx.listener(move |this, _, _, cx| this.detail_cursor_to(at, cx)),
                    )
                    .child(label)
                    .child(
                        div()
                            .debug_selector(move || format!("rewrite-field-value-{at}"))
                            .flex_1()
                            .min_w_0()
                            .child(value),
                    ),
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
        // A script's check: OK, or the first problem with its line (the terminal UI's `detail_check_line`).
        if let Some(check) = self.detail_check(skin) {
            pane = pane.child(check);
        }
        // What the kind does that its fields do not say (the terminal UI's `rules_form::notes`).
        if let Some(rule) = self.current_rule() {
            for (ix, note) in gitpoulpi_app::rewrite_rules::form::notes(rule)
                .into_iter()
                .enumerate()
            {
                pane = pane.child(
                    div()
                        .id(("rewrite-note", ix))
                        .debug_selector(move || format!("rewrite-note-{ix}"))
                        .px_1()
                        .text_sm()
                        .text_color(skin.muted)
                        .child(note.get()),
                );
            }
        }
        pane.into_any_element()
    }
}

/// The first line of a text of several, and how many more (the terminal UI's `first_line`).
fn first_line(text: &str) -> String {
    let mut lines = text.lines();
    let first = lines.next().unwrap_or("").to_string();
    match lines.count() {
        0 => first,
        more => format!("{first} (+{more})"),
    }
}

use gpui_kit::prelude::FluentBuilder as _;

impl RewriteView {
    /// The field under the detail cursor (tests).
    pub fn detail_cursor(&self) -> usize {
        self.detail.cursor
    }

    /// A field took the keys (a click in it): the cursor and the pane's focus follow it.
    pub(super) fn detail_cursor_to(&mut self, at: usize, cx: &mut Context<Self>) {
        if self.detail.cursor != at || !self.detail_focus {
            self.detail.cursor = at.min(self.detail.fields.len().saturating_sub(1));
            self.detail_focus = true;
            self.preview_focus = false;
            cx.notify();
        }
    }

    /// The terminal UI's `on_detail_key`: Up/Down (k/j) move the field cursor, Left/Right step a choice or
    /// flip a check box, Enter and Space open the field (its text takes the keys, a choice opens its list, a
    /// check box flips, the script opens its editor). `true` when the key was used.
    pub(super) fn detail_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let at = self.detail.cursor;
        match key {
            "up" | "k" => self.detail.move_cursor(-1),
            "down" | "j" => self.detail.move_cursor(1),
            "left" => self.step_field(at, -1, window, cx),
            "right" => self.step_field(at, 1, window, cx),
            "enter" | "space" => self.open_field(at, window, cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Enter on a field (the terminal UI's `open_field`).
    pub(super) fn open_field(&mut self, at: usize, window: &mut Window, cx: &mut Context<Self>) {
        use gpui_kit::Focusable as _;
        let Some(field) = self.detail.fields.get(at) else {
            return;
        };
        match &field.value {
            FieldValue::Text(_) if field.id == FieldId::ScriptText => {
                self.open_script_editor(window, cx)
            }
            FieldValue::Toggle(_) => self.step_field(at, 1, window, cx),
            FieldValue::Choice { options, .. } if options.len() > 2 => {
                self.toggle_choice_menu(at, cx)
            }
            FieldValue::Choice { .. } => self.step_field(at, 1, window, cx),
            FieldValue::Text(_) => {
                let handle = self.widgets.as_ref().and_then(|w| match w.items.get(at) {
                    Some(Widget::Line(input)) => Some(input.read(cx).focus_handle(cx)),
                    Some(Widget::Area(area)) => Some(area.read(cx).focus_handle(cx)),
                    _ => None,
                });
                if let Some(handle) = handle {
                    handle.focus(window, cx);
                }
            }
        }
    }
}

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
        if self.menu_just_closed("choice") {
            return;
        }
        let others_open = self.choice_menu.is_none() && self.any_menu_open();
        if others_open {
            self.close_all_menus();
        }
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
        let hover = skin.hover;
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
            let rows = options
                .iter()
                .enumerate()
                .map(|(k, m)| {
                    super::render::menu_row(
                        ("rewrite-dropdown-row", at * 16 + k),
                        m.get().to_string(),
                        None,
                        None,
                        k == highlight,
                        k == index,
                        skin,
                    )
                    .debug_selector(move || format!("rewrite-dropdown-{at}-{k}"))
                    .on_click(
                        cx.listener(move |this, _, window, cx| this.pick_choice(at, k, window, cx)),
                    )
                    .into_any_element()
                })
                .collect();
            super::render::float_below(super::render::menu_list(
                "rewrite-dropdown-menu",
                rows,
                skin,
                cx,
            ))
        });
        v_flex()
            .relative()
            .child(band)
            .children(list)
            .into_any_element()
    }
}
