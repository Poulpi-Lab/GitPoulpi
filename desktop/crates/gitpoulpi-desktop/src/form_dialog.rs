//! Small forms in a dialog: a title, single-line text fields and check boxes, a reason line when the
//! entry is refused, Cancel and a confirming button. The branch, tag, rename, stash and upstream forms
//! are all this view over a different spec.
//!
//! Keyboard: Tab moves between the fields and buttons, Enter in a field submits, Escape and the close
//! control cancel. A refused entry keeps the dialog open with the reason under the fields; nothing is
//! submitted until the validation passes.

use crate::zoom::zpx;
use std::rc::Rc;

use gpui_kit::component::{
    checkbox::Checkbox,
    h_flex,
    input::{Input, InputEvent, InputState, Textarea, TextareaState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};

pub mod ai;

use crate::theme::Skin;

gpui_kit::actions!(gp_form, [Submit]);

/// `Ctrl+S` submits the open form (the registry's `dialog.submit`).
pub fn init(cx: &mut App) {
    cx.bind_keys([gpui_kit::KeyBinding::new("ctrl-s", Submit, Some("GpForm"))]);
}

/// One field of a form.
#[derive(Clone, Debug)]
pub enum Field {
    Text {
        label: String,
        placeholder: String,
        value: String,
    },
    /// A multi-line text field (a description): Enter adds a line, Ctrl+Enter submits.
    Area {
        label: String,
        placeholder: String,
        value: String,
    },
    Check {
        label: String,
        checked: bool,
    },
    /// A secret (a token): masked as it is typed, with a button that shows it while pressed.
    Secret {
        label: String,
        placeholder: String,
    },
    /// One of a few answers, drawn as exclusive check boxes (Tab and Space reach them).
    Choice {
        label: String,
        options: Vec<String>,
        selected: usize,
    },
}

impl Field {
    pub fn secret(label: impl Into<String>, placeholder: impl Into<String>) -> Self {
        Field::Secret {
            label: label.into(),
            placeholder: placeholder.into(),
        }
    }

    pub fn area(label: impl Into<String>, placeholder: impl Into<String>, value: &str) -> Self {
        Field::Area {
            label: label.into(),
            placeholder: placeholder.into(),
            value: value.to_string(),
        }
    }

    pub fn text(label: impl Into<String>, placeholder: impl Into<String>, value: &str) -> Self {
        Field::Text {
            label: label.into(),
            placeholder: placeholder.into(),
            value: value.to_string(),
        }
    }

    pub fn choice(label: impl Into<String>, options: Vec<String>, selected: usize) -> Self {
        Field::Choice {
            label: label.into(),
            options,
            selected,
        }
    }

    pub fn check(label: impl Into<String>, checked: bool) -> Self {
        Field::Check {
            label: label.into(),
            checked,
        }
    }
}

/// What a form shows.
#[derive(Clone, Debug)]
pub struct FormSpec {
    pub title: String,
    /// Lines under the title (what the form acts on).
    pub intro: Vec<String>,
    pub fields: Vec<Field>,
    /// The confirming button.
    pub submit: String,
    pub cancel: String,
}

/// What the fields hold when the form is submitted, in the spec's order.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Values {
    pub texts: Vec<String>,
    pub checks: Vec<bool>,
    /// The chosen option of each [`Field::Choice`] (0 for the other fields).
    pub choices: Vec<usize>,
}

impl Values {
    /// The `i`th text field's value, trimmed.
    pub fn text(&self, i: usize) -> &str {
        self.texts.get(i).map(|t| t.trim()).unwrap_or("")
    }

    pub fn check(&self, i: usize) -> bool {
        self.checks.get(i).copied().unwrap_or(false)
    }

    /// The option chosen in the `i`th field.
    pub fn choice(&self, i: usize) -> usize {
        self.choices.get(i).copied().unwrap_or(0)
    }
}

/// A command of a form beyond its fields: the keys of the registry's `dialog` context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    /// Browse for a folder or a file (`Ctrl+B`).
    Browse,
    /// Go to the clone sources (`Alt+S`).
    Sources,
    /// Open the provider's web form (`Alt+W`).
    Web,
}

impl Tool {
    /// The tool a `dialog` key action stands for.
    pub fn of(action: gitpoulpi_app::keymap::Action) -> Option<Self> {
        use gitpoulpi_app::keymap::Action as A;
        match action {
            A::DialogBrowse => Some(Tool::Browse),
            A::DialogSources => Some(Tool::Sources),
            A::DialogWeb => Some(Tool::Web),
            _ => None,
        }
    }

    fn id(self) -> &'static str {
        match self {
            Tool::Browse => "form-tool-browse",
            Tool::Sources => "form-tool-sources",
            Tool::Web => "form-tool-web",
        }
    }
}

/// What a tool does: it gets what the fields hold, and may write into the open form.
pub type ToolRun = Rc<dyn Fn(&Values, &mut Window, &mut App)>;

pub type Validate = Rc<dyn Fn(&Values) -> Result<(), String>>;
type Submitted = Box<dyn FnOnce(Values, &mut Window, &mut App)>;

struct Open(WeakEntity<FormView>);
impl Global for Open {}

/// What holds the text of one field.
enum Slot {
    Line(Entity<InputState>),
    Area(Entity<TextareaState>),
    None,
}

impl Slot {
    fn value(&self, cx: &App) -> String {
        match self {
            Slot::Line(i) => i.read(cx).value().to_string(),
            Slot::Area(a) => a.read(cx).value().to_string(),
            Slot::None => String::new(),
        }
    }

    fn focus(&self, cx: &App) -> Option<FocusHandle> {
        match self {
            Slot::Line(i) => Some(i.read(cx).focus_handle(cx)),
            Slot::Area(a) => Some(a.read(cx).focus_handle(cx)),
            Slot::None => None,
        }
    }
}

pub struct FormView {
    spec: FormSpec,
    inputs: Vec<Slot>,
    checks: Vec<bool>,
    choices: Vec<usize>,
    /// The tools of this form, as buttons beside Cancel and as keys.
    tools: Vec<(Tool, String, ToolRun)>,
    error: Option<String>,
    touched: bool,
    validate: Validate,
    on_submit: Option<Submitted>,
    focus: FocusHandle,
    /// A button beside Cancel that runs something on the open form (the stash form's AI message).
    extra: Option<(String, ExtraRun)>,
    /// Buttons beside Cancel with no key of their own (the sparse dialog's "Disable").
    buttons: Vec<(String, ExtraRun)>,
    /// The footer keys (`key`, what it does), left of the buttons.
    hints: Vec<(String, String)>,
    /// A line computed from the fields, under them.
    preview: Option<Preview>,
    /// A muted note under the `n`th field (an example, what an empty entry means).
    notes: Vec<(usize, String)>,
    /// The "Write with AI" help of a description (made when the form is opened over one).
    #[cfg(feature = "ai")]
    write: Option<ai::FormAi>,
    _subs: Vec<Subscription>,
}

/// What the extra button does.
pub type ExtraRun = Rc<dyn Fn(&mut Window, &mut App)>;

/// A line under the fields computed from what they hold: what the dialog will do (`Will create: ...`,
/// `Full path: ...`), and whether it is a warning.
pub type Preview = Rc<dyn Fn(&Values) -> Option<(String, bool)>>;

/// The footer keys of a form, the terminal UI's line: `Tab next · Enter <verb> · <Browse> browse ·
/// Ctrl+U clear field` (`browse`: the form has a Browse tool; `verb`: what Enter does, its i18n word).
pub fn keys_hint(verb: &str, browse: bool) -> Vec<(String, String)> {
    use gitpoulpi_app::keymap::Action;
    use gitpoulpi_i18n::msg::dialog as d;
    let km = gitpoulpi_app::keymap::current();
    let mut pairs = vec![
        ("Tab".to_string(), d::HINT_NEXT.get().to_string()),
        ("Enter".to_string(), verb.to_string()),
    ];
    if browse {
        pairs.push((
            km.shown(Action::DialogBrowse).to_string(),
            d::HINT_BROWSE.get().to_string(),
        ));
    }
    pairs.push(("Ctrl+U".to_string(), d::HINT_CLEAR_FIELD.get().to_string()));
    pairs
}

impl FormView {
    fn new(
        spec: FormSpec,
        validate: Validate,
        on_submit: Submitted,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut inputs = Vec::new();
        let mut checks = Vec::new();
        let mut choices = Vec::new();
        let mut subs = Vec::new();
        for field in &spec.fields {
            match field {
                Field::Text {
                    placeholder, value, ..
                } => {
                    let (placeholder, value) = (placeholder.clone(), value.clone());
                    let input = cx.new(|cx| {
                        let mut s = InputState::new(window, cx).placeholder(placeholder);
                        s.set_value(value, window, cx);
                        s
                    });
                    subs.push(cx.subscribe_in(
                        &input,
                        window,
                        |this: &mut FormView, _, ev: &InputEvent, window, cx| match ev {
                            InputEvent::Change => {
                                this.touched = true;
                                this.revalidate(cx);
                            }
                            InputEvent::PressEnter { .. } => this.submit(window, cx),
                            _ => {}
                        },
                    ));
                    inputs.push(Slot::Line(input));
                    checks.push(false);
                }
                Field::Secret { placeholder, .. } => {
                    let placeholder = placeholder.clone();
                    let input = cx.new(|cx| {
                        InputState::new(window, cx)
                            .placeholder(placeholder)
                            .masked(true)
                    });
                    subs.push(cx.subscribe_in(
                        &input,
                        window,
                        |this: &mut FormView, _, ev: &InputEvent, window, cx| match ev {
                            InputEvent::Change => {
                                this.touched = true;
                                this.revalidate(cx);
                            }
                            InputEvent::PressEnter { .. } => this.submit(window, cx),
                            _ => {}
                        },
                    ));
                    inputs.push(Slot::Line(input));
                    checks.push(false);
                }
                Field::Area {
                    placeholder, value, ..
                } => {
                    let (placeholder, value) = (placeholder.clone(), value.clone());
                    let area = cx.new(|cx| {
                        let mut s = TextareaState::new(window, cx)
                            .auto_grow(3, 8)
                            .placeholder(placeholder);
                        s.set_value(value, window, cx);
                        s
                    });
                    subs.push(cx.subscribe_in(
                        &area,
                        window,
                        |this: &mut FormView, _, ev: &InputEvent, window, cx| match ev {
                            InputEvent::Change => {
                                this.touched = true;
                                this.revalidate(cx);
                            }
                            // Enter adds a line; Ctrl+Enter submits.
                            InputEvent::PressEnter {
                                secondary: true, ..
                            } => this.submit(window, cx),
                            _ => {}
                        },
                    ));
                    inputs.push(Slot::Area(area));
                    checks.push(false);
                }
                Field::Check { checked, .. } => {
                    inputs.push(Slot::None);
                    checks.push(*checked);
                }
                Field::Choice { .. } => {
                    inputs.push(Slot::None);
                    checks.push(false);
                }
            }
            choices.push(match field {
                Field::Choice { selected, .. } => *selected,
                _ => 0,
            });
        }
        Self {
            spec,
            inputs,
            checks,
            choices,
            tools: Vec::new(),
            error: None,
            touched: false,
            validate,
            on_submit: Some(on_submit),
            focus: cx.focus_handle(),
            extra: None,
            buttons: Vec::new(),
            hints: Vec::new(),
            preview: None,
            notes: Vec::new(),
            #[cfg(feature = "ai")]
            write: None,
            _subs: subs,
        }
    }

    /// Adds the extra button (and `Ctrl+G` for it).
    pub fn set_extra(&mut self, label: String, run: ExtraRun, cx: &mut Context<Self>) {
        self.extra = Some((label, run));
        cx.notify();
    }

    /// `Ctrl+U`: empties the text field that has the keyboard.
    pub fn clear_focused(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for slot in &self.inputs {
            match slot {
                Slot::Line(i) if i.read(cx).focus_handle(cx).is_focused(window) => {
                    i.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                }
                Slot::Area(a) if a.read(cx).focus_handle(cx).is_focused(window) => {
                    a.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                }
                _ => {}
            }
        }
    }

    /// Adds a button beside Cancel that runs `run` on the open form (no key).
    pub fn add_button(&mut self, label: String, run: ExtraRun, cx: &mut Context<Self>) {
        self.buttons.push((label, run));
        cx.notify();
    }

    /// Sets the footer keys.
    pub fn set_hints(&mut self, hints: Vec<(String, String)>, cx: &mut Context<Self>) {
        self.hints = hints;
        cx.notify();
    }

    /// Sets the line computed from the fields.
    pub fn set_preview(&mut self, preview: Preview, cx: &mut Context<Self>) {
        self.preview = Some(preview);
        cx.notify();
    }

    /// Adds a muted note under field `ix`.
    pub fn add_note(&mut self, ix: usize, note: String, cx: &mut Context<Self>) {
        self.notes.push((ix, note));
        cx.notify();
    }

    /// The line computed from the fields now (tests).
    pub fn preview_line(&self, cx: &App) -> Option<String> {
        self.preview
            .as_ref()
            .and_then(|p| p(&self.values(cx)))
            .map(|(text, _)| text)
    }

    /// The notes under the fields (tests).
    pub fn notes(&self) -> Vec<String> {
        self.notes.iter().map(|(_, n)| n.clone()).collect()
    }

    /// The labels of the extra buttons beside Cancel (tests).
    pub fn button_labels(&self) -> Vec<String> {
        self.buttons.iter().map(|(l, _)| l.clone()).collect()
    }

    /// The footer keys as one line (tests).
    pub fn hint_line(&self) -> String {
        hint_text(&self.hints)
    }

    fn revalidate(&mut self, cx: &mut Context<Self>) {
        self.error = (self.validate)(&self.values(cx)).err();
        cx.notify();
    }

    /// What the fields hold now.
    pub fn values(&self, cx: &App) -> Values {
        Values {
            texts: self.inputs.iter().map(|i| i.value(cx)).collect(),
            checks: self.checks.clone(),
            choices: self.choices.clone(),
        }
    }

    /// Adds a tool: a button beside Cancel, and the key of its `dialog` action.
    pub fn add_tool(
        &mut self,
        tool: Tool,
        label: String,
        run: impl Fn(&Values, &mut Window, &mut App) + 'static,
        cx: &mut Context<Self>,
    ) {
        self.tools.retain(|(t, _, _)| *t != tool);
        self.tools.push((tool, label, Rc::new(run)));
        cx.notify();
    }

    /// Whether this form has `tool`.
    pub fn has_tool(&self, tool: Tool) -> bool {
        self.tools.iter().any(|(t, _, _)| *t == tool)
    }

    pub fn set_choice(&mut self, ix: usize, option: usize, cx: &mut Context<Self>) {
        if let Some(c) = self.choices.get_mut(ix) {
            *c = option;
            cx.notify();
        }
    }

    /// Types `text` into the `ix`th field (tests, and prefilling).
    pub fn set_text(&mut self, ix: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match self.inputs.get(ix) {
            Some(Slot::Line(input)) => {
                input.update(cx, |i, cx| i.set_value(text.to_string(), window, cx))
            }
            Some(Slot::Area(area)) => {
                area.update(cx, |a, cx| a.set_value(text.to_string(), window, cx))
            }
            _ => {}
        }
    }

    /// Types `text` into the `ix`th field at its caret (a variable chosen from a list), and gives the field
    /// the keyboard back.
    pub fn insert_text(
        &mut self,
        ix: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.inputs.get(ix) {
            Some(Slot::Line(input)) => {
                input.update(cx, |i, cx| i.insert(text.to_string(), window, cx))
            }
            Some(Slot::Area(area)) => {
                area.update(cx, |a, cx| a.insert(text.to_string(), window, cx))
            }
            _ => return,
        }
        if let Some(handle) = self.inputs[ix].focus(cx) {
            handle.focus(window, cx);
        }
    }

    pub fn set_check(&mut self, ix: usize, on: bool, cx: &mut Context<Self>) {
        if let Some(c) = self.checks.get_mut(ix) {
            *c = on;
            cx.notify();
        }
    }

    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }

    pub fn spec(&self) -> &FormSpec {
        &self.spec
    }

    /// Enter or the confirming button: validates, then hands the values over and closes.
    pub fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let values = self.values(cx);
        if let Err(why) = (self.validate)(&values) {
            self.error = Some(why);
            self.touched = true;
            cx.notify();
            return;
        }
        let Some(done) = self.on_submit.take() else {
            return;
        };
        self.dismiss_write(cx);
        window.close_dialog(cx);
        // After the dialog is gone: the answer may open another one.
        window.defer(cx, move |window, cx| done(values, window, cx));
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_submit = None;
        self.dismiss_write(cx);
        window.close_dialog(cx);
    }
}

/// `key what · key what`, the terminal UI's footer.
pub fn hint_text(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, what)| format!("{k} {what}"))
        .collect::<Vec<_>>()
        .join(" \u{00b7} ")
}

impl Focusable for FormView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.inputs
            .iter()
            .find_map(|i| i.focus(cx))
            .unwrap_or_else(|| self.focus.clone())
    }
}

impl Render for FormView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let mut body = v_flex().gap_2();
        for (ix, field) in self.spec.fields.iter().enumerate() {
            match field {
                Field::Text { label, .. }
                | Field::Area { label, .. }
                | Field::Secret { label, .. } => {
                    let secret = matches!(field, Field::Secret { .. });
                    let editor = match &self.inputs[ix] {
                        Slot::Line(input) if secret => {
                            Some(Input::new(input).mask_toggle().into_any_element())
                        }
                        Slot::Line(input) => {
                            Some(Input::new(input).cleanable(true).into_any_element())
                        }
                        Slot::Area(area) => Some(Textarea::new(area).into_any_element()),
                        Slot::None => None,
                    };
                    if let Some(editor) = editor {
                        let notes: Vec<SharedString> = self
                            .notes
                            .iter()
                            .filter(|(at, _)| *at == ix)
                            .map(|(_, n)| SharedString::from(n.clone()))
                            .collect();
                        body = body.child(
                            v_flex()
                                .gap_1()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(skin.muted)
                                        .child(SharedString::from(label.clone())),
                                )
                                .child(editor)
                                .children(notes.into_iter().enumerate().map(|(n, note)| {
                                    div()
                                        .id(("form-note", ix * 8 + n))
                                        .text_xs()
                                        .text_color(skin.muted)
                                        .child(note)
                                })),
                        );
                    }
                }
                Field::Choice { label, options, .. } => {
                    let mut row = h_flex().gap_3().flex_wrap();
                    for (o, text) in options.iter().enumerate() {
                        let me = me.clone();
                        row = row.child(
                            Checkbox::new(("form-choice", ix * 16 + o))
                                .label(text.clone())
                                .checked(self.choices[ix] == o)
                                .on_click(move |_, _, cx| {
                                    let _ = me.update(cx, |this, cx| this.set_choice(ix, o, cx));
                                }),
                        );
                    }
                    body = body.child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(skin.muted)
                                    .child(SharedString::from(label.clone())),
                            )
                            .child(row),
                    );
                }
                Field::Check { label, .. } => {
                    let me = me.clone();
                    body = body.child(
                        Checkbox::new(("form-check", ix))
                            .label(label.clone())
                            .checked(self.checks[ix])
                            .on_click(move |on, _, cx| {
                                let on = *on;
                                let _ = me.update(cx, |this, cx| this.set_check(ix, on, cx));
                            }),
                    );
                }
            }
        }
        let button = |id: &'static str, label: String, primary: bool| {
            div()
                .id(id)
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if primary { skin.accent } else { skin.border })
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(label)
        };
        let (me_ok, me_cancel) = (me.clone(), me.clone());
        let extra = self.extra.clone();
        let extra_key = self.extra.as_ref().map(|(_, run)| run.clone());
        let me_keys = me.clone();
        let write_button = self.write_button(&skin, cx);
        let preview = self.preview.as_ref().and_then(|p| p(&self.values(cx)));
        let hint_line = hint_text(&self.hints);
        // A preview that already says why the entry is refused is not repeated as the error line.
        let shown_error = self
            .error
            .clone()
            .filter(|e| preview.as_ref().map(|(t, _)| t) != Some(e));
        v_flex()
            .key_context("GpForm")
            .on_key_down(move |ev, window, cx| {
                let ks = &ev.keystroke;
                if let (true, true, Some(run)) = (ks.modifiers.control, ks.key == "g", &extra_key) {
                    run(window, cx);
                }
                // The `dialog` keys of the registry: Browse, Sources, the provider's web form.
                let tool = crate::commands::keys::chord_of(ks)
                    .and_then(|chord| {
                        gitpoulpi_app::keymap::current()
                            .action_exact(gitpoulpi_app::keymap::Ctx::Dialog, chord)
                    })
                    .and_then(Tool::of);
                if let (Some(tool), Some(form)) = (tool, me_keys.upgrade()) {
                    if run_tool(&form, tool, window, cx) {
                        cx.stop_propagation();
                    }
                }
                // `Ctrl+U`: empties the field that has the keyboard (the terminal UI's "clear field").
                if ks.modifiers.control && ks.key == "u" {
                    if let Some(form) = me_keys.upgrade() {
                        form.update(cx, |f, cx| f.clear_focused(window, cx));
                        cx.stop_propagation();
                    }
                }
                // `Alt+E` of the Markdown editor: the description's "Write with AI".
                let ai = crate::commands::keys::chord_of(ks).and_then(|chord| {
                    gitpoulpi_app::keymap::current()
                        .action_exact(gitpoulpi_app::keymap::Ctx::MdEditor, chord)
                });
                if let (Some(gitpoulpi_app::keymap::Action::MdEditorAi), Some(form)) =
                    (ai, me_keys.upgrade())
                {
                    form.update(cx, |f, cx| f.toggle_write_ai(window, cx));
                    cx.stop_propagation();
                }
            })
            .on_action(cx.listener(|this, _: &Submit, window, cx| this.submit(window, cx)))
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(self.spec.title.clone()),
            )
            .children(
                self.spec
                    .intro
                    .iter()
                    .map(|l| div().text_sm().child(SharedString::from(l.clone()))),
            )
            .child(body)
            .children(self.write_panel_element())
            // A multi-line field says which keys add a line, apply and cancel (the terminal UI's line).
            .when(
                self.spec
                    .fields
                    .iter()
                    .any(|f| matches!(f, Field::Area { .. })),
                |d| {
                    d.child(
                        div()
                            .id("form-keys-hint")
                            .text_xs()
                            .text_color(skin.muted)
                            .child(gitpoulpi_i18n::msg::prompt_dialog::keys_hint("Ctrl+Enter")),
                    )
                },
            )
            .when_some(preview.clone(), |d, (text, warn)| {
                d.child(
                    div()
                        .id("form-preview")
                        .text_xs()
                        .text_color(if warn { skin.warning } else { skin.muted })
                        .child(text),
                )
            })
            .when_some(shown_error, |d, why| {
                d.child(
                    div()
                        .id("form-error")
                        .text_sm()
                        .text_color(skin.danger)
                        .child(why),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    .justify_end()
                    .when(!hint_line.is_empty(), |d| {
                        d.child(
                            div()
                                .id("form-hints")
                                .debug_selector(|| "form-hints".into())
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(hint_line.clone()),
                        )
                    })
                    .children(self.tools.iter().map(|(tool, label, run)| {
                        let (tool, run, me) = (*tool, run.clone(), me.clone());
                        button(tool.id(), label.clone(), false).on_click(move |_, window, cx| {
                            let values = me.update(cx, |this, cx| this.values(cx));
                            if let Ok(values) = values {
                                run(&values, window, cx);
                            }
                        })
                    }))
                    .children(write_button)
                    .children(self.buttons.iter().enumerate().map(|(n, (label, run))| {
                        let run = run.clone();
                        button(
                            match n {
                                0 => "form-button-0",
                                1 => "form-button-1",
                                _ => "form-button-2",
                            },
                            label.clone(),
                            false,
                        )
                        .on_click(move |_, window, cx| run(window, cx))
                    }))
                    .when_some(extra, |d, (label, run)| {
                        d.child(
                            button("form-extra", label, false)
                                .on_click(move |_, window, cx| run(window, cx)),
                        )
                    })
                    .child(
                        button("form-cancel", self.spec.cancel.clone(), false).on_click(
                            move |_, window, cx| {
                                let _ = me_cancel.update(cx, |this, cx| this.cancel(window, cx));
                            },
                        ),
                    )
                    .child(
                        button("form-submit", self.spec.submit.clone(), true).on_click(
                            move |_, window, cx| {
                                let _ = me_ok.update(cx, |this, cx| this.submit(window, cx));
                            },
                        ),
                    ),
            )
    }
}

/// Opens the form. `on_submit` runs with the values once the dialog is gone and `validate` passed.
pub fn open(
    window: &mut Window,
    cx: &mut App,
    spec: FormSpec,
    validate: impl Fn(&Values) -> Result<(), String> + 'static,
    on_submit: impl FnOnce(Values, &mut Window, &mut App) + 'static,
) -> Entity<FormView> {
    let view = cx.new(|cx| FormView::new(spec, Rc::new(validate), Box::new(on_submit), window, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(460.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

/// Runs `tool` of `form` when it has it (the tool may write into the form, so the form is not borrowed
/// while it runs). False when the form has no such tool.
pub fn run_tool(form: &Entity<FormView>, tool: Tool, window: &mut Window, cx: &mut App) -> bool {
    let found = form.read_with(cx, |f, cx| {
        f.tools
            .iter()
            .find(|(t, _, _)| *t == tool)
            .map(|(_, _, run)| (run.clone(), f.values(cx)))
    });
    let Some((run, values)) = found else {
        return false;
    };
    run(&values, window, cx);
    true
}

/// What stands in for the system's file chooser in a test: gets whether a folder is wanted.
#[derive(Clone)]
pub struct Chooser(pub Rc<dyn Fn(bool) -> Option<std::path::PathBuf>>);
impl Global for Chooser {}

/// The folder picker (the terminal UI's own dialog) for a folder (`directories`) or a file, opened on
/// `start`; `done` gets the chosen path, once.
pub fn choose_path_from(
    start: &str,
    directories: bool,
    window: &mut Window,
    cx: &mut App,
    done: impl FnOnce(std::path::PathBuf, &mut Window, &mut App) + 'static,
) {
    if let Some(chooser) = cx.try_global::<Chooser>().cloned() {
        if let Some(path) = (chooser.0)(directories) {
            done(path, window, cx);
        }
        return;
    }
    let spec = if directories {
        crate::folder_picker::Spec::select_folder(
            gitpoulpi_i18n::msg::folder_picker::TITLE_OPEN.get(),
        )
    } else {
        crate::folder_picker::Spec::select_file(
            gitpoulpi_i18n::msg::folder_picker::TITLE_APPLY.get(),
            gitpoulpi_i18n::msg::folder_picker::CONFIRM_SELECT.get(),
        )
    };
    crate::folder_picker::open(window, cx, spec, start, done);
}

/// [`choose_path_from`] with no start (the picker opens on the home folder).
pub fn choose_path(
    directories: bool,
    window: &mut Window,
    cx: &mut App,
    done: impl FnOnce(std::path::PathBuf, &mut Window, &mut App) + 'static,
) {
    choose_path_from("", directories, window, cx, done)
}

/// Browse for a folder (or a file) into the `ix`th field of the open form: the tool every form that asks
/// for a place gives to `Ctrl+B`.
pub fn browse_into(ix: usize, directories: bool, window: &mut Window, cx: &mut App) {
    let start = current(cx)
        .map(|f| f.read(cx).values(cx).text(ix).to_string())
        .unwrap_or_default();
    choose_path_from(&start, directories, window, cx, move |path, window, cx| {
        if let Some(form) = current(cx) {
            let text = path.to_string_lossy().into_owned();
            form.update(cx, |f, cx| f.set_text(ix, &text, window, cx));
        }
    });
}

/// The open form, if any.
pub fn current(cx: &App) -> Option<Entity<FormView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}
