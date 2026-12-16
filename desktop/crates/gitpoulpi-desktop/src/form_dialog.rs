//! Small forms in a dialog: a title, single-line text fields and check boxes, a reason line when the
//! entry is refused, Cancel and a confirming button. The branch, tag, rename, stash and upstream forms
//! are all this view over a different spec.
//!
//! Keyboard: Tab moves between the fields and buttons, Enter in a field submits, Escape and the close
//! control cancel. A refused entry keeps the dialog open with the reason under the fields; nothing is
//! submitted until the validation passes.

use crate::check::Checkbox;
use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::Movable as _;
use crate::zoom::zpx;
use std::rc::Rc;

use gpui_kit::component::{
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
pub mod md;

use crate::theme::Skin;

gpui_kit::actions!(
    gp_form,
    [Submit, ComboUp, ComboDown, ComboEnter, ComboEscape]
);

/// `Ctrl+S` submits the open form (the registry's `dialog.submit`).
pub fn init(cx: &mut App) {
    cx.bind_keys([gpui_kit::KeyBinding::new("ctrl-s", Submit, Some("GpForm"))]);
    // A combo's box: Up, Down, Enter and Escape drive its list (they win over the single-line input's own).
    let combo = Some("GpCombo > Input");
    cx.bind_keys([
        gpui_kit::KeyBinding::new("up", ComboUp, combo),
        gpui_kit::KeyBinding::new("down", ComboDown, combo),
        gpui_kit::KeyBinding::new("enter", ComboEnter, combo),
        gpui_kit::KeyBinding::new("escape", ComboEscape, combo),
    ]);
}

/// A field's hint: fixed text, or a catalog message read again in the language in force, so the hint of a
/// form left open during a language switch switches too (`crate::hints`).
#[derive(Clone, PartialEq, Eq)]
pub enum Hint {
    Text(String),
    Msg(gitpoulpi_i18n::M),
}

impl Hint {
    /// The hint in the language in force.
    pub fn text(&self) -> String {
        match self {
            Hint::Text(t) => t.clone(),
            Hint::Msg(m) => m.get().to_string(),
        }
    }

    /// The message, when the hint follows the language.
    fn live(&self) -> Option<gitpoulpi_i18n::M> {
        match self {
            Hint::Msg(m) => Some(*m),
            Hint::Text(_) => None,
        }
    }
}

impl std::fmt::Debug for Hint {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.text())
    }
}

impl From<&str> for Hint {
    fn from(t: &str) -> Self {
        Hint::Text(t.to_string())
    }
}

impl From<String> for Hint {
    fn from(t: String) -> Self {
        Hint::Text(t)
    }
}

impl From<gitpoulpi_i18n::M> for Hint {
    fn from(m: gitpoulpi_i18n::M) -> Self {
        Hint::Msg(m)
    }
}

/// One field of a form.
#[derive(Clone, Debug)]
pub enum Field {
    Text {
        label: String,
        placeholder: Hint,
        value: String,
    },
    /// A multi-line text field (a description): Enter adds a line, Ctrl+Enter submits.
    Area {
        label: String,
        placeholder: Hint,
        value: String,
    },
    Check {
        label: String,
        checked: bool,
    },
    /// A secret (a token): masked as it is typed, with a button that shows it while pressed.
    Secret {
        label: String,
        placeholder: Hint,
    },
    /// One of a few answers, drawn as exclusive check boxes (Tab and Space reach them).
    Choice {
        label: String,
        options: Vec<String>,
        selected: usize,
    },
    /// A searchable list under a text box (the terminal UI's combo): typing filters the rows, Up and
    /// Down move, Enter or a click picks. With `custom` a typed value that is no row is the answer
    /// itself; without it only a row is.
    Combo {
        label: String,
        placeholder: Hint,
        options: Vec<ComboOption>,
        /// The value the field starts on (an option's value, or the custom text).
        value: String,
        custom: bool,
    },
}

/// A one-line field whose hint follows the language when it is a catalog message.
fn follow_line(input: &Entity<InputState>, hint: &Hint, cx: &mut App) {
    if let Some(m) = hint.live() {
        crate::hints::follow(input, move || m.get().to_string(), cx);
    }
}

/// One row of a [`Field::Combo`]: what it shows and the value it stands for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComboOption {
    pub label: String,
    pub value: String,
    /// The row is the current answer (the upstream the branch has): drawn with a dot.
    pub marked: bool,
}

impl ComboOption {
    pub fn new(label: impl Into<String>, value: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            value: value.into(),
            marked: false,
        }
    }

    pub fn marked(mut self, marked: bool) -> Self {
        self.marked = marked;
        self
    }
}

/// What a [`Field::Combo`] holds while the form is up.
struct ComboState {
    options: Vec<ComboOption>,
    custom: bool,
    /// The list is showing.
    open: bool,
    /// The highlighted row of the rows now listed.
    hi: usize,
    /// The label of the row last picked: the change that put it in the box does not reopen the list.
    picked: Option<String>,
    /// The list's own scroll (wheel, and the highlight kept in view).
    scroll: gpui_kit::ScrollHandle,
    /// Where the field was drawn last frame: the list hangs from it.
    field: Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    /// The highlight the list was last scrolled to.
    scrolled_to: std::cell::Cell<Option<usize>>,
}

impl ComboState {
    /// The rows `text` lists: all of them while it is empty or is a row's own label (the list just
    /// opened on a chosen row), else those that contain it.
    fn listed(&self, text: &str) -> Vec<usize> {
        let t = text.trim().to_lowercase();
        let all = t.is_empty() || self.options.iter().any(|o| o.label.to_lowercase() == t);
        self.options
            .iter()
            .enumerate()
            .filter(|(_, o)| all || o.label.to_lowercase().contains(&t))
            .map(|(i, _)| i)
            .collect()
    }

    /// The answer `text` stands for: the value of the row with that label, else the text when a custom
    /// value is allowed, else nothing.
    fn resolve(&self, text: &str) -> String {
        let t = text.trim();
        match self.options.iter().find(|o| o.label == t) {
            Some(o) => o.value.clone(),
            None if self.custom => t.to_string(),
            None => String::new(),
        }
    }
}

impl Field {
    pub fn secret(label: impl Into<String>, placeholder: impl Into<Hint>) -> Self {
        Field::Secret {
            label: label.into(),
            placeholder: placeholder.into(),
        }
    }

    pub fn area(label: impl Into<String>, placeholder: impl Into<Hint>, value: &str) -> Self {
        Field::Area {
            label: label.into(),
            placeholder: placeholder.into(),
            value: value.to_string(),
        }
    }

    pub fn text(label: impl Into<String>, placeholder: impl Into<Hint>, value: &str) -> Self {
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

    /// A searchable list; `value` is the option (or custom text) it starts on.
    pub fn combo(
        label: impl Into<String>,
        placeholder: impl Into<Hint>,
        options: Vec<ComboOption>,
        value: &str,
        custom: bool,
    ) -> Self {
        Field::Combo {
            label: label.into(),
            placeholder: placeholder.into(),
            options,
            value: value.to_string(),
            custom,
        }
    }

    pub fn check(label: impl Into<String>, checked: bool) -> Self {
        Field::Check {
            label: label.into(),
            checked,
        }
    }
}

/// Rows a combo's list shows at once.
const COMBO_ROWS: usize = 8;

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
    /// The list of each [`Field::Combo`] (`None` for the other fields).
    combos: Vec<Option<ComboState>>,
    /// The tools of this form, as buttons beside Cancel and as keys.
    tools: Vec<(Tool, String, ToolRun)>,
    /// Tools drawn right of a field instead of beside Cancel (the terminal UI's Browse... right of the
    /// folder): the tool and the field's index.
    tools_beside: Vec<(Tool, usize)>,
    /// Buttons right of a field (the terminal UI's "Name after branch Alt+N"): the field's index, the
    /// label, the letter `Alt` presses it with, what it does.
    beside: Vec<(usize, String, Option<char>, ExtraRun)>,
    /// What hovering a tool's button says (the terminal's tip line).
    tool_tips: Vec<(Tool, String)>,
    /// The pointer is on the Web button: its tip takes the message line (the terminal's hover tip).
    web_hover: bool,
    /// The Web tool has its "Create on <provider>" button (a local folder's form has only the key).
    web_button: bool,
    error: Option<String>,
    touched: bool,
    /// The reason is shown from the start in the warning colour and the confirming button is greyed while
    /// there is one (the terminal UI's pull request form).
    live: bool,
    validate: Validate,
    on_submit: Option<Submitted>,
    focus: FocusHandle,
    /// A button beside Cancel that runs something on the open form (the stash form's AI message).
    extra: Option<(String, ExtraRun)>,
    /// The extra button stands at the right end of this field's label row instead of beside Cancel (the
    /// pull request form's "Generate title and description", on the Title row as in the terminal UI).
    extra_on_label: Option<usize>,
    /// Buttons beside Cancel with no key of their own (the sparse dialog's "Disable").
    buttons: Vec<(String, ExtraRun)>,
    /// Choosers under the fields (the pickers of assignees, labels, milestone): a row of small buttons.
    chips: Vec<(String, ExtraRun)>,
    /// The chips stand right before this field instead of under the fields (the pull request form's
    /// draft box).
    chips_before: Option<usize>,
    /// Fields drawn side by side, (left, right, arrow between): the pull request form's From and To.
    pairs: Vec<(usize, usize, bool)>,
    /// A row of tabs on top, the current one in the accent and underlined; the choice field it stands
    /// for, if any, is hidden and follows a click (the terminal UI's provider tabs).
    tab_row: Option<(Vec<String>, Option<usize>)>,
    /// The combo boxes and the one-line fields never show a cross to clear them.
    no_clear: bool,
    /// The footer keys (`key`, what it does), left of the buttons: read again at each paint, so they follow
    /// a language switch while the form is open.
    hints: Rc<dyn Fn() -> Vec<(String, String)>>,
    /// What the text fields held when the form opened.
    initial: Vec<String>,
    /// A view under the fields (the table of the Remotes dialog).
    body: Option<gpui_kit::AnyView>,
    /// Told which field changed, once the change is settled (the worktree form's names follow each other).
    on_edit: Option<EditRun>,
    /// Escape in a combo's box closes the dialog at once (a popup whose list is its whole content).
    esc_closes: bool,
    /// A line computed from the fields, under them.
    preview: Option<Preview>,
    /// The words a preview line starts with that stay whole on one line, the rest cut at its start to fit
    /// (the terminal UI's `tail_fit` of the worktree form's "Will create" line).
    preview_lead: Option<String>,
    /// A muted note under the `n`th field (an example, what an empty entry means).
    notes: Vec<(usize, String)>,
    /// A warning under the `n`th field, in the danger colour (the plain http box's).
    warnings: Vec<(usize, String)>,
    /// Fields not drawn now (the plain http box while the address is not an http:// one).
    hidden: Vec<usize>,
    /// Check boxes drawn off and dimmed, which nothing ticks (the worktree removal's "Also delete branch"
    /// when the branch is not merged: the label says why).
    disabled_checks: Vec<usize>,
    /// The "Write with AI" help of a description (made when the form is opened over one).
    #[cfg(feature = "ai")]
    write: Option<ai::FormAi>,
    /// The description that is a Markdown editor (Write / Preview / Split), see [`md`].
    md: Option<md::MdField>,
    /// A field hidden behind the extra button, with its Run and Hide buttons (the worktree form's AI
    /// "describe" box, the terminal's `ai_open`).
    hidden_box: Option<HiddenBox>,
    /// The form is drawn inside a page (the Integrations page's connect form), not in a dialog: closing it
    /// (Esc, Cancel, a submit) runs this instead of closing a dialog.
    inline_close: Option<InlineClose>,
    /// The dialog is centred in the window ([`open_framed`] with a `.centered()` frame).
    centered: bool,
    /// The submit button comes before Cancel (the terminal UI's "Next  Cancel" of the grouped push).
    submit_first: bool,
    /// The footer keys get their own line under the buttons (the terminal UI's dialogs that carry a long
    /// key line), instead of sharing the buttons' row.
    hints_below: bool,
    /// The labels stand in a column left of their fields, and these tabs (none for most forms) head the
    /// form (the terminal UI's Add / Edit remote popup: a "URL" tab, then one row per field). `None`:
    /// labels above the fields.
    beside_labels: Option<Vec<String>>,
    /// The narrowest label column, in characters (the remote form's eleven, the init dialog's sixteen...).
    label_min: usize,
    /// The beside labels are in the muted colour (most terminal UI dialogs) rather than the text colour
    /// (the remote form).
    label_muted: bool,
    /// Only these fields put their label beside them, the others keep it above (the terminal UI's review
    /// options: "Run the agent in the repository" beside its dropdown, "Extra file" above its box). `None`:
    /// every field.
    beside_only: Option<Vec<usize>>,
    /// The submit button is lit (filled with the accent), the terminal UI's `ButtonState::Primary` of the
    /// dialogs that draw their confirming button that way ("✦ Review options"' Run).
    submit_lit: bool,
    /// The labels above the fields are bold in the text colour (the terminal UI's connect form), not small
    /// and muted.
    labels_bold: bool,
    /// The buttons stand at the left of their row (the terminal UI's connect form: "Connect  Cancel").
    buttons_left: bool,
    /// With the live check: the reason line waits for a first try to send (the button is greyed meanwhile).
    live_quiet: bool,
    /// A try to send was refused (the quiet live check shows its reason from then on).
    tried: bool,
    /// A button right under the preview line, its label and whether it can be pressed computed from the
    /// fields (the connect form's "Generate a token on ...").
    link_button: Option<(LinkLabel, ToolRun)>,
    _subs: Vec<Subscription>,
}

/// What closes an inline form (see [`inline`]).
type InlineClose = Rc<dyn Fn(&mut Window, &mut App)>;

/// A multi-line field the extra button shows and hides, with a Run (or Stop) and a Hide button and a status
/// line under it (`worktree_dialog` of the terminal UI).
pub struct HiddenBox {
    field: usize,
    open: bool,
    running: bool,
    run_label: String,
    stop_label: String,
    hide_label: String,
    /// What Run does (Stop stops the running AI request, then Run is shown again).
    run: ExtraRun,
    /// The working line (while it runs) or the reason of a failure, and whether it is one.
    status: Option<(String, bool)>,
}

/// What runs after a field changed: its index.
pub type EditRun = Rc<dyn Fn(usize, &mut Window, &mut App)>;

/// What the extra button does.
pub type ExtraRun = Rc<dyn Fn(&mut Window, &mut App)>;

/// A line under the fields computed from what they hold: what the dialog will do (`Will create: ...`,
/// `Full path: ...`), and whether it is a warning.
pub type Preview = Rc<dyn Fn(&Values) -> Option<(String, bool)>>;

/// The label of the button under the preview line and whether it can be pressed, from the fields.
pub type LinkLabel = Rc<dyn Fn(&Values) -> (String, bool)>;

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
        let mut combos: Vec<Option<ComboState>> = Vec::new();
        let mut subs = Vec::new();
        for field in &spec.fields {
            combos.push(None);
            match field {
                Field::Text {
                    placeholder, value, ..
                } => {
                    let (hint, value) = (placeholder.clone(), value.clone());
                    let input = cx.new(|cx| {
                        let mut s = InputState::new(window, cx).placeholder(hint.text());
                        s.set_value(value, window, cx);
                        s
                    });
                    follow_line(&input, &hint, cx);
                    let at = combos.len() - 1;
                    subs.push(cx.subscribe_in(
                        &input,
                        window,
                        move |this: &mut FormView, _, ev: &InputEvent, window, cx| match ev {
                            InputEvent::Change => {
                                this.touched = true;
                                this.revalidate(cx);
                                this.edited(at, window, cx);
                            }
                            InputEvent::PressEnter { .. } => this.submit(window, cx),
                            _ => {}
                        },
                    ));
                    inputs.push(Slot::Line(input));
                    checks.push(false);
                }
                Field::Secret { placeholder, .. } => {
                    let hint = placeholder.clone();
                    let input = cx.new(|cx| {
                        InputState::new(window, cx)
                            .placeholder(hint.text())
                            .masked(true)
                    });
                    follow_line(&input, &hint, cx);
                    // A pasted token is one trimmed line, as the terminal UI's field takes it.
                    crate::paste::set_rule(&input, crate::paste::Rule::Token, cx);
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
                    let (hint, value) = (placeholder.clone(), value.clone());
                    let area = cx.new(|cx| {
                        let mut s = TextareaState::new(window, cx)
                            .auto_grow(3, 8)
                            .placeholder(hint.text());
                        s.set_value(value, window, cx);
                        s
                    });
                    if let Some(m) = hint.live() {
                        crate::hints::follow_area(&area, move || m.get().to_string(), cx);
                    }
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
                Field::Combo {
                    placeholder,
                    options,
                    value,
                    custom,
                    ..
                } => {
                    let state = ComboState {
                        options: options.clone(),
                        custom: *custom,
                        open: false,
                        hi: 0,
                        picked: None,
                        scroll: gpui_kit::ScrollHandle::new(),
                        field: Rc::default(),
                        scrolled_to: std::cell::Cell::new(None),
                    };
                    let shown = options
                        .iter()
                        .find(|o| o.value == *value)
                        .map(|o| o.label.clone())
                        .unwrap_or_else(|| {
                            if *custom {
                                value.clone()
                            } else {
                                String::new()
                            }
                        });
                    let hint = placeholder.clone();
                    let shown_is_empty = shown.is_empty();
                    let input = cx.new(|cx| {
                        let mut s = InputState::new(window, cx).placeholder(hint.text());
                        s.set_value(shown, window, cx);
                        s
                    });
                    follow_line(&input, &hint, cx);
                    let at = combos.len() - 1;
                    // Nothing chosen yet: the list opens with the form (the pick is the point).
                    let mut state = state;
                    state.open = shown_is_empty;
                    subs.push(cx.subscribe_in(
                        &input,
                        window,
                        move |this: &mut FormView, _, ev: &InputEvent, window, cx| match ev {
                            InputEvent::Change => {
                                this.touched = true;
                                let text = this.inputs[at].value(cx);
                                if let Some(Some(c)) = this.combos.get_mut(at) {
                                    if c.picked.as_deref() != Some(text.trim()) {
                                        c.picked = None;
                                        c.open = true;
                                        c.hi = 0;
                                    }
                                }
                                this.revalidate(cx);
                                this.edited(at, window, cx);
                            }
                            InputEvent::PressEnter { .. } => this.submit(window, cx),
                            _ => {}
                        },
                    ));
                    combos[at] = Some(state);
                    inputs.push(Slot::Line(input));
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
        let initial = inputs.iter().map(|i| i.value(cx)).collect();
        Self {
            spec,
            initial,
            inputs,
            checks,
            choices,
            combos,
            tools: Vec::new(),
            tools_beside: Vec::new(),
            beside: Vec::new(),
            web_hover: false,
            error: None,
            touched: false,
            live: false,
            validate,
            on_submit: Some(on_submit),
            focus: cx.focus_handle(),
            extra: None,
            extra_on_label: None,
            buttons: Vec::new(),
            chips: Vec::new(),
            chips_before: None,
            pairs: Vec::new(),
            tab_row: None,
            no_clear: false,
            tool_tips: Vec::new(),
            hints: Rc::new(Vec::new),
            body: None,
            on_edit: None,
            esc_closes: false,
            preview: None,
            preview_lead: None,
            notes: Vec::new(),
            warnings: Vec::new(),
            hidden: Vec::new(),
            disabled_checks: Vec::new(),
            #[cfg(feature = "ai")]
            write: None,
            md: None,
            web_button: true,
            hidden_box: None,
            inline_close: None,
            centered: false,
            submit_first: false,
            hints_below: false,
            beside_labels: None,
            label_min: 0,
            label_muted: false,
            beside_only: None,
            submit_lit: false,
            labels_bold: false,
            buttons_left: false,
            live_quiet: false,
            tried: false,
            link_button: None,
            _subs: subs,
        }
    }

    /// Runs the edit hook for field `ix` once the change is settled.
    fn edited(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(run) = self.on_edit.clone() {
            window.defer(cx, move |window, cx| run(ix, window, cx));
        }
    }

    /// Replaces the title (a step that learns its count once an answer comes).
    pub fn set_title(&mut self, title: String, cx: &mut Context<Self>) {
        self.spec.title = title;
        cx.notify();
    }

    /// The view under the fields, when there is one (tests).
    pub fn body_view(&self) -> Option<gpui_kit::AnyView> {
        self.body.clone()
    }

    /// Draws no "Create on <provider>" button: the Web tool keeps its key (a local folder's form).
    pub fn hide_web_button(&mut self, cx: &mut Context<Self>) {
        self.web_button = false;
        cx.notify();
    }

    /// Draws the footer keys on their own line under the buttons.
    pub fn set_hints_below(&mut self, cx: &mut Context<Self>) {
        self.hints_below = true;
        cx.notify();
    }

    /// Draws each label left of its field, under a row of `tabs` (the current one first, in the accent),
    /// with a label column of at least eleven characters (the terminal UI's remote form).
    pub fn set_labels_beside(&mut self, tabs: Vec<String>, cx: &mut Context<Self>) {
        self.beside_labels = Some(tabs);
        self.label_min = 11;
        cx.notify();
    }

    /// Draws each label left of its field, muted, in a column as wide as the longest label plus two
    /// characters and at least `min` characters: the terminal UI's dialogs that put a `label_w` column
    /// before their fields (Copy as Mermaid gitGraph, the worktree and init dialogs...).
    pub fn set_beside(&mut self, min: usize, cx: &mut Context<Self>) {
        self.beside_labels = Some(Vec::new());
        self.label_min = min;
        self.label_muted = true;
        cx.notify();
    }

    /// As [`Self::set_beside`], for `fields` only: the others keep their label above them.
    pub fn set_beside_only(&mut self, fields: Vec<usize>, min: usize, cx: &mut Context<Self>) {
        self.beside_only = Some(fields);
        self.set_beside(min, cx);
    }

    /// Field `ix` has its label left of it (tests read it too).
    pub fn label_beside(&self, ix: usize) -> bool {
        self.beside_labels.is_some()
            && self
                .beside_only
                .as_ref()
                .is_none_or(|only| only.contains(&ix))
    }

    /// The width of the label column: the longest label plus two characters (the terminal UI's
    /// `label_w`), at least [`Self::label_min`].
    fn label_column(&self) -> gpui_kit::Pixels {
        let longest = self
            .spec
            .fields
            .iter()
            .enumerate()
            .filter(|(ix, _)| self.label_beside(*ix))
            .map(|(_, f)| match f {
                Field::Text { label, .. }
                | Field::Area { label, .. }
                | Field::Secret { label, .. }
                | Field::Combo { label, .. }
                | Field::Choice { label, .. } => label.chars().count(),
                Field::Check { .. } => 0,
            })
            .max()
            .unwrap_or(0);
        zpx(((longest + 2).max(self.label_min)) as f32 * 8.0)
    }

    /// Draws the submit button lit, on the accent.
    pub fn set_submit_lit(&mut self, cx: &mut Context<Self>) {
        self.submit_lit = true;
        cx.notify();
    }

    /// Whether the submit button is drawn lit (tests).
    /// The dialog is centred in the window, as the terminal UI's `dialog_kit::centered` ones.
    pub fn centered(&self) -> bool {
        self.centered
    }

    pub fn submit_lit(&self) -> bool {
        self.submit_lit
    }

    /// Draws the submit button before Cancel.
    pub fn set_submit_first(&mut self, cx: &mut Context<Self>) {
        self.submit_first = true;
        cx.notify();
    }

    /// The labels above the fields in bold and the text colour (the terminal UI's connect form).
    pub fn set_labels_bold(&mut self, cx: &mut Context<Self>) {
        self.labels_bold = true;
        cx.notify();
    }

    /// The buttons at the left of their row.
    pub fn set_buttons_left(&mut self, cx: &mut Context<Self>) {
        self.buttons_left = true;
        cx.notify();
    }

    /// The live check without its reason line until a first try to send: the confirming button is greyed
    /// while the form cannot be sent (the terminal UI's connect form).
    pub fn set_live_check_quiet(&mut self, cx: &mut Context<Self>) {
        self.live_quiet = true;
        self.set_live_check(cx);
    }

    /// A button right under the preview line: `label` gives its words and whether it can be pressed now.
    pub fn set_link_button(&mut self, label: LinkLabel, run: ToolRun, cx: &mut Context<Self>) {
        self.link_button = Some((label, run));
        cx.notify();
    }

    /// The button under the preview line as drawn now: its words and whether it can be pressed (tests).
    pub fn link_button(&self, cx: &App) -> Option<(String, bool)> {
        self.link_button
            .as_ref()
            .map(|(label, _)| label(&self.values(cx)))
    }

    /// The footer buttons as drawn, left to right (tests).
    pub fn footer_buttons(&self) -> Vec<String> {
        let mut out: Vec<String> = self.buttons.iter().map(|(l, _)| l.clone()).collect();
        out.extend(self.extra.as_ref().map(|(l, _)| l.clone()));
        let (submit, cancel) = (self.spec.submit.clone(), self.spec.cancel.clone());
        if self.submit_first {
            out.extend([submit, cancel]);
        } else {
            out.extend([cancel, submit]);
        }
        out
    }

    /// Escape in a combo's box closes the dialog at once instead of closing the list first.
    pub fn set_escape_closes(&mut self) {
        self.esc_closes = true;
    }

    /// Sets what runs after a field of the form changed.
    pub fn set_on_edit(&mut self, run: EditRun) {
        self.on_edit = Some(run);
    }

    /// Replaces the rows of combo `ix` (the text in its box stays).
    pub fn set_combo_options(
        &mut self,
        ix: usize,
        options: Vec<ComboOption>,
        cx: &mut Context<Self>,
    ) {
        if let Some(Some(c)) = self.combos.get_mut(ix) {
            c.options = options;
            c.hi = 0;
            cx.notify();
        }
    }

    /// Puts `text` in combo `ix` as a choice made: the list stays closed.
    pub fn set_combo_text(
        &mut self,
        ix: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(Some(c)) = self.combos.get_mut(ix) {
            c.picked = Some(text.trim().to_string());
            c.open = false;
        }
        self.set_text(ix, text, window, cx);
    }

    /// Replaces the muted note under field `ix` (`None` removes it).
    pub fn set_note(&mut self, ix: usize, note: Option<String>, cx: &mut Context<Self>) {
        self.notes.retain(|(at, _)| *at != ix);
        if let Some(note) = note {
            self.notes.push((ix, note));
        }
        cx.notify();
    }

    /// Replaces the warning under field `ix`, drawn in the danger colour (`None` removes it).
    pub fn set_warning(&mut self, ix: usize, warning: Option<String>, cx: &mut Context<Self>) {
        self.warnings.retain(|(at, _)| *at != ix);
        if let Some(warning) = warning {
            self.warnings.push((ix, warning));
        }
        cx.notify();
    }

    /// Hides field `ix` (or shows it again). A hidden check box is cleared: what is not shown is not
    /// chosen.
    pub fn set_hidden(&mut self, ix: usize, hidden: bool, cx: &mut Context<Self>) {
        let was = self.hidden.contains(&ix);
        if hidden == was {
            return;
        }
        if hidden {
            self.hidden.push(ix);
            if let Some(Field::Check { .. }) = self.spec.fields.get(ix) {
                self.checks[ix] = false;
            }
        } else {
            self.hidden.retain(|at| *at != ix);
        }
        cx.notify();
    }

    /// Draws check box `ix` off and dimmed: nothing ticks it.
    pub fn set_check_disabled(&mut self, ix: usize, cx: &mut Context<Self>) {
        if !self.disabled_checks.contains(&ix) {
            self.disabled_checks.push(ix);
        }
        if let Some(c) = self.checks.get_mut(ix) {
            *c = false;
        }
        cx.notify();
    }

    /// Whether check box `ix` is disabled (tests).
    pub fn check_disabled(&self, ix: usize) -> bool {
        self.disabled_checks.contains(&ix)
    }

    /// Whether field `ix` is drawn (tests).
    pub fn field_shown(&self, ix: usize) -> bool {
        !self.hidden.contains(&ix)
    }

    /// Gives the keyboard to the text box of field `ix`.
    pub fn focus_field(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = self.inputs.get(ix).and_then(|i| i.focus(cx)) {
            handle.focus(window, cx);
        }
    }

    /// Shows the list of combo `ix` (the Worktree branch list opens when the dialog is to pick one).
    pub fn open_combo(&mut self, ix: usize, cx: &mut Context<Self>) {
        if let Some(Some(c)) = self.combos.get_mut(ix) {
            c.open = true;
            c.hi = 0;
            cx.notify();
        }
    }

    /// The labels the list of combo `ix` shows now (tests).
    pub fn combo_rows(&self, ix: usize, cx: &App) -> Vec<String> {
        let Some(Some(c)) = self.combos.get(ix) else {
            return Vec::new();
        };
        if !c.open {
            return Vec::new();
        }
        c.listed(&self.inputs[ix].value(cx))
            .into_iter()
            .map(|i| c.options[i].label.clone())
            .collect()
    }

    /// The label of the highlighted row of combo `ix`, while its list is open (tests).
    pub fn combo_highlight(&self, ix: usize, cx: &App) -> Option<String> {
        let c = self.combos.get(ix)?.as_ref().filter(|c| c.open)?;
        let listed = c.listed(&self.inputs[ix].value(cx));
        let at = *listed.get(c.hi.min(listed.len().checked_sub(1)?))?;
        Some(c.options[at].label.clone())
    }

    /// Picks row `option` (an index of the field's options) of combo `ix`: its label goes in the box, the
    /// list closes and the field keeps the keyboard.
    pub fn pick_combo(
        &mut self,
        ix: usize,
        option: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Some(c)) = self.combos.get_mut(ix) else {
            return;
        };
        let Some(label) = c.options.get(option).map(|o| o.label.clone()) else {
            return;
        };
        c.picked = Some(label.trim().to_string());
        c.open = false;
        if let Slot::Line(input) = &self.inputs[ix] {
            input.update(cx, |i, cx| i.set_value(label, window, cx));
        }
        if let Some(handle) = self.inputs[ix].focus(cx) {
            handle.focus(window, cx);
        }
        self.touched = true;
        self.revalidate(cx);
        self.edited(ix, window, cx);
    }

    /// The field that is a combo and has the keyboard.
    /// The field that has the keyboard, if one does (tests).
    pub fn focused_field(&self, window: &Window, cx: &App) -> Option<usize> {
        self.inputs
            .iter()
            .position(|i| i.focus(cx).is_some_and(|h| h.is_focused(window)))
    }

    fn focused_combo(&self, window: &Window, cx: &App) -> Option<usize> {
        self.combos.iter().enumerate().find_map(|(ix, c)| {
            let focused = self.inputs[ix]
                .focus(cx)
                .is_some_and(|h| h.is_focused(window));
            (c.is_some() && focused).then_some(ix)
        })
    }

    /// Up, Down, Enter and Escape in a combo's box. True when the key was used.
    fn combo_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(ix) = self.focused_combo(window, cx) else {
            return false;
        };
        let text = self.inputs[ix].value(cx);
        let Some(Some(c)) = self.combos.get_mut(ix) else {
            return false;
        };
        let listed = c.listed(&text);
        match key {
            "down" => {
                if c.open {
                    c.hi = (c.hi + 1).min(listed.len().saturating_sub(1));
                } else {
                    // The terminal UI's `Combo::open`: the highlight starts on the choice in the box.
                    c.open = true;
                    let t = text.trim();
                    c.hi = listed
                        .iter()
                        .position(|&i| c.options[i].label == t)
                        .unwrap_or(0);
                }
            }
            "up" if c.open => c.hi = c.hi.saturating_sub(1),
            "escape" if c.open => c.open = false,
            "enter" if c.open && !listed.is_empty() => {
                let option = listed[c.hi.min(listed.len() - 1)];
                self.pick_combo(ix, option, window, cx);
                return true;
            }
            // Nothing matches (the terminal UI's `pick_row` past the rows): a combo that takes typed text
            // keeps it as the choice and closes, another stays open; neither submits the form.
            "enter" if c.open => {
                if c.custom && !text.trim().is_empty() {
                    c.picked = Some(text.trim().to_string());
                    c.open = false;
                }
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    /// Adds the extra button (and `Ctrl+G` for it).
    pub fn set_extra(&mut self, label: String, run: ExtraRun, cx: &mut Context<Self>) {
        self.extra = Some((label, run));
        cx.notify();
    }

    /// Draws the extra button at the right end of field `ix`'s label row.
    pub fn set_extra_on_label(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.extra_on_label = Some(ix);
        cx.notify();
    }

    /// Hides field `field` behind the extra button: the button (`toggle_box`) shows it with its `run_label`
    /// and `hide_label` buttons; `run` is what the first one does.
    pub fn set_hidden_box(
        &mut self,
        field: usize,
        labels: (String, String, String),
        run: ExtraRun,
        cx: &mut Context<Self>,
    ) {
        self.hidden_box = Some(HiddenBox {
            field,
            open: false,
            running: false,
            run_label: labels.0,
            stop_label: labels.1,
            hide_label: labels.2,
            run,
            status: None,
        });
        cx.notify();
    }

    /// Shows or hides the hidden box. Showing puts the keyboard in it; hiding stops what runs.
    pub fn toggle_box(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(b) = self.hidden_box.as_mut() else {
            return;
        };
        b.open = !b.open;
        let (open, field, running) = (b.open, b.field, b.running);
        if open {
            if let Some(handle) = self.inputs.get(field).and_then(|s| s.focus(cx)) {
                handle.focus(window, cx);
            }
        } else {
            if running {
                self.box_stop(cx);
            }
            self.focus.focus(window, cx);
        }
        cx.notify();
    }

    /// Run was clicked: while it runs this stops it, else the action to run (outside the form's update).
    fn box_run(&mut self, cx: &mut Context<Self>) -> Option<ExtraRun> {
        let b = self.hidden_box.as_mut()?;
        if b.running {
            self.box_stop(cx);
            return None;
        }
        b.status = None;
        Some(b.run.clone())
    }

    fn box_stop(&mut self, cx: &mut Context<Self>) {
        #[cfg(feature = "ai")]
        crate::ai::cancel();
        if let Some(b) = self.hidden_box.as_mut() {
            b.running = false;
            b.status = None;
        }
        cx.notify();
    }

    /// The box's state: `running` (the request is out), `status` (the failure's reason, or what is said
    /// instead of the working line) and `close` (the answer came: the box goes).
    pub fn box_state(
        &mut self,
        running: bool,
        status: Option<(String, bool)>,
        close: bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(b) = self.hidden_box.as_mut() {
            b.running = running;
            b.status = status;
            if close {
                b.open = false;
            }
        }
        cx.notify();
    }

    /// The line under the hidden box (a failure's reason), tests.
    pub fn box_status(&self) -> Option<String> {
        self.hidden_box
            .as_ref()
            .and_then(|b| b.status.as_ref().map(|(t, _)| t.clone()))
    }

    /// Whether the hidden box is shown, and whether its request runs (tests).
    pub fn box_open(&self) -> Option<(bool, bool)> {
        self.hidden_box.as_ref().map(|b| (b.open, b.running))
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

    /// Adds a chooser chip to the row under the fields.
    pub fn add_chip(&mut self, label: String, run: ExtraRun, cx: &mut Context<Self>) {
        self.chips.push((label, run));
        cx.notify();
    }

    /// Replaces the label of chip `ix` (a picker's choice shown in its chip).
    pub fn set_chip_label(&mut self, ix: usize, label: String, cx: &mut Context<Self>) {
        if let Some(chip) = self.chips.get_mut(ix) {
            chip.0 = label;
            cx.notify();
        }
    }

    /// Puts the chips right before field `ix`.
    pub fn set_chips_before(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.chips_before = Some(ix);
        cx.notify();
    }

    /// Draws field `left` and field `right` side by side (their labels above them), with an arrow between
    /// when `arrow`; the pair takes the place of `right`.
    pub fn add_pair(&mut self, left: usize, right: usize, arrow: bool, cx: &mut Context<Self>) {
        self.pairs.push((left, right, arrow));
        cx.notify();
    }

    /// A row of `tabs` on top; `choice`, a choice field, is hidden and set by a click on a tab.
    pub fn set_tab_row(
        &mut self,
        tabs: Vec<String>,
        choice: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        if let Some(ix) = choice {
            if !self.hidden.contains(&ix) {
                self.hidden.push(ix);
            }
        }
        self.tab_row = Some((tabs, choice));
        cx.notify();
    }

    /// The combo boxes and the one-line fields keep no cross to clear them (the terminal UI has none; Ctrl+U
    /// empties a field).
    pub fn set_no_clear(&mut self, cx: &mut Context<Self>) {
        self.no_clear = true;
        cx.notify();
    }

    /// Multi-line field `ix` shows `rows` rows at least.
    pub fn set_area_rows(&mut self, ix: usize, rows: usize, cx: &mut Context<Self>) {
        if let Some(Slot::Area(area)) = self.inputs.get(ix) {
            area.update(cx, |s, cx| s.set_auto_grow(rows, rows.max(8), cx));
        }
        cx.notify();
    }

    /// The labels of the chips under the fields (tests).
    pub fn chip_labels(&self) -> Vec<String> {
        self.chips.iter().map(|(l, _)| l.clone()).collect()
    }

    /// Puts a view under the fields.
    pub fn set_body(&mut self, body: gpui_kit::AnyView, cx: &mut Context<Self>) {
        self.body = Some(body);
        cx.notify();
    }

    /// Checks the values from now on as they change: the reason line in the warning colour, the confirming
    /// button greyed while the form cannot be sent.
    pub fn set_live_check(&mut self, cx: &mut Context<Self>) {
        self.live = true;
        self.revalidate(cx);
    }

    /// Whether the confirming button can be pressed now.
    pub fn can_submit(&self) -> bool {
        !(self.live && self.error.is_some())
    }

    /// Shows (or clears) the reason line, as a refused entry does.
    pub fn set_error(&mut self, why: Option<String>, cx: &mut Context<Self>) {
        self.error = why;
        cx.notify();
    }

    /// Sets the footer keys: `hints` is asked at each paint, in the language in force.
    pub fn set_hints(
        &mut self,
        hints: impl Fn() -> Vec<(String, String)> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.hints = Rc::new(hints);
        cx.notify();
    }

    /// Sets the line computed from the fields.
    pub fn set_preview(&mut self, preview: Preview, cx: &mut Context<Self>) {
        self.preview = Some(preview);
        cx.notify();
    }

    /// The preview line keeps `lead` whole and fits the rest on the same line, cut at its start.
    pub fn set_preview_lead(&mut self, lead: String, cx: &mut Context<Self>) {
        self.preview_lead = Some(lead);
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

    /// The label of the extra button beside Cancel, when there is one (tests).
    pub fn extra_label(&self) -> Option<String> {
        self.extra.as_ref().map(|(l, _)| l.clone())
    }

    /// The text fields' hints, as drawn now (tests); `""` for a field without a text box.
    pub fn field_hints(&self, cx: &App) -> Vec<String> {
        self.inputs
            .iter()
            .map(|slot| match slot {
                Slot::Line(e) => e.read(cx).presentation().placeholder().to_string(),
                Slot::Area(e) => e.read(cx).presentation().placeholder().to_string(),
                Slot::None => String::new(),
            })
            .collect()
    }

    /// The footer keys as one line (tests).
    pub fn hint_line(&self) -> String {
        hint_text(&(self.hints)())
    }

    fn revalidate(&mut self, cx: &mut Context<Self>) {
        self.error = (self.validate)(&self.values(cx)).err();
        cx.notify();
    }

    /// What the fields hold now.
    pub fn values(&self, cx: &App) -> Values {
        Values {
            texts: self
                .inputs
                .iter()
                .zip(&self.combos)
                .map(|(i, c)| match c {
                    Some(c) => c.resolve(&i.value(cx)),
                    None => i.value(cx),
                })
                .collect(),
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

    /// Draws `tool`'s button right of field `ix` instead of beside Cancel.
    pub fn tool_beside(&mut self, tool: Tool, ix: usize, cx: &mut Context<Self>) {
        self.tools_beside.retain(|(t, _)| *t != tool);
        self.tools_beside.push((tool, ix));
        cx.notify();
    }

    /// A button right of field `ix`; `alt` is the letter that presses it with `Alt` (shown after the
    /// label, as the terminal UI's `Alt+N`).
    pub fn add_beside(
        &mut self,
        ix: usize,
        label: String,
        alt: Option<char>,
        run: ExtraRun,
        cx: &mut Context<Self>,
    ) {
        self.beside.push((ix, label, alt, run));
        cx.notify();
    }

    /// The labels of the buttons right of field `ix`, the placed tools first (tests).
    pub fn beside_labels(&self, ix: usize) -> Vec<String> {
        let tools = self
            .tools_beside
            .iter()
            .filter(|(_, at)| *at == ix)
            .filter_map(|(tool, _)| self.tool_label(*tool));
        let own = self
            .beside
            .iter()
            .filter(|(at, ..)| *at == ix)
            .map(|(_, label, alt, _)| beside_label(label, *alt));
        tools.chain(own).collect()
    }

    /// The buttons right of field `ix`: its placed tools, then its own buttons.
    fn beside_row(
        &self,
        ix: usize,
        skin: &Skin,
        me: &gpui_kit::WeakEntity<Self>,
    ) -> Vec<gpui_kit::AnyElement> {
        let look = |id: SharedString, label: String| {
            div()
                .id(id.clone())
                .debug_selector(move || id.to_string())
                .flex_none()
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .child(label)
                .nav_spot()
        };
        let mut out = Vec::new();
        for (tool, at) in &self.tools_beside {
            if *at != ix {
                continue;
            }
            let Some((_, label, run)) = self.tools.iter().find(|(t, _, _)| t == tool) else {
                continue;
            };
            let (run, me) = (run.clone(), me.clone());
            out.push(
                look(tool.id().into(), label.clone())
                    .on_click(move |_, window, cx| {
                        if let Ok(values) = me.update(cx, |this, cx| this.values(cx)) {
                            run(&values, window, cx);
                        }
                    })
                    .into_any_element(),
            );
        }
        for (n, (at, label, alt, run)) in self.beside.iter().enumerate() {
            if *at != ix {
                continue;
            }
            let run = run.clone();
            out.push(
                look(format!("form-beside-{n}").into(), beside_label(label, *alt))
                    .on_click(move |_, window, cx| run(window, cx))
                    .into_any_element(),
            );
        }
        out
    }

    /// The label of `tool`'s button (tests).
    pub fn tool_label(&self, tool: Tool) -> Option<String> {
        self.tools
            .iter()
            .find(|(t, _, _)| *t == tool)
            .map(|(_, l, _)| l.clone())
    }

    /// The line under the fields: the hover tip of the Web button while the pointer is on it (the
    /// terminal's order: tip, then the reason), else the form's own preview. `true` marks a warning.
    pub fn message_line(&self, cx: &App) -> Option<(String, bool)> {
        match (self.web_hover, self.tool_tip(Tool::Web)) {
            (true, Some(tip)) => Some((tip, false)),
            _ => self.preview.as_ref().and_then(|p| p(&self.values(cx))),
        }
    }

    /// What hovering `tool`'s button says (tests).
    pub fn tool_tip(&self, tool: Tool) -> Option<String> {
        self.tool_tips
            .iter()
            .find(|(t, _)| *t == tool)
            .map(|(_, tip)| tip.clone())
    }

    /// The words shown while the pointer is on the button of `tool`.
    pub fn set_tool_tip(&mut self, tool: Tool, tip: String) {
        self.tool_tips.retain(|(t, _)| *t != tool);
        self.tool_tips.push((tool, tip));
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
            _ => return,
        }
        // A value set from code is a change like a typed one (the input only says so for typing).
        self.revalidate(cx);
        self.edited(ix, window, cx);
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
        if self.disabled_checks.contains(&ix) {
            return;
        }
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
            self.tried = true;
            cx.notify();
            return;
        }
        let Some(done) = self.on_submit.take() else {
            return;
        };
        self.dismiss_write(cx);
        self.close(window, cx);
        // After the dialog is gone: the answer may open another one.
        window.defer(cx, move |window, cx| done(values, window, cx));
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.on_submit = None;
        self.dismiss_write(cx);
        self.close(window, cx);
    }

    /// Closes the dialog, or, for a form drawn inside a page, tells the page.
    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.inline_close.clone() {
            Some(close) => window.defer(cx, move |window, cx| close(window, cx)),
            None => window.close_dialog(cx),
        }
    }

    /// The form is drawn inside a page, not in a dialog.
    pub fn is_inline(&self) -> bool {
        self.inline_close.is_some()
    }

    /// Whether a text field holds something the user typed (it differs from what the form opened with).
    pub fn dirty(&self, cx: &App) -> bool {
        self.inputs.iter().zip(&self.initial).any(|(slot, first)| {
            !matches!(slot, Slot::None) && slot.value(cx).trim() != first.trim()
        })
    }

    /// The form has a multi-line field: closing it with typed work asks "Discard changes?".
    fn multiline(&self) -> bool {
        let hidden = self.hidden_box.as_ref().map(|b| b.field);
        self.spec
            .fields
            .iter()
            .enumerate()
            .any(|(ix, f)| matches!(f, Field::Area { .. }) && Some(ix) != hidden)
    }

    /// Esc, Cancel, the close cross and a click outside: one rule. A multi-line form with typed work asks
    /// before it goes (and answers false: it stays); a one-line form closes (a click outside it is ignored
    /// while it holds typed work, see `open`).
    pub fn try_dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !(self.multiline() && self.dirty(cx)) {
            self.on_submit = None;
            self.dismiss_write(cx);
            return true;
        }
        use gitpoulpi_i18n::msg::discard_changes as d;
        let (me, handle) = (cx.entity().downgrade(), window.window_handle());
        crate::dialogs::open(
            window,
            cx,
            crate::dialogs::Spec {
                title: d::TITLE.get().to_string(),
                lines: vec![d::BODY.get().to_string()],
                // Keep editing is the safe default; Discard is lit, as the terminal's `DiscardGuard`.
                choices: vec![
                    crate::dialogs::Choice::new(d::KEEP.get()),
                    crate::dialogs::Choice::new(d::DISCARD.get()).lit(),
                ],
                hint: String::new(),
                highlight_first: true,
                yes_no_keys: false,
            },
            move |ix, cx| {
                if ix != 1 {
                    return;
                }
                // The answer comes from inside the window's update: close the form on the next turn.
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| {
                        let _ = me.update(cx, |f, cx| f.cancel(window, cx));
                    });
                });
            },
            || {},
        );
        false
    }

    /// Cancel, and Escape in a combo's box: the dismiss rule, then close.
    fn request_cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.try_dismiss(window, cx) {
            self.close(window, cx);
        }
    }
}

/// A button's label with its `Alt` letter: `Name after branch  Alt+N`.
fn beside_label(label: &str, alt: Option<char>) -> String {
    match alt {
        Some(c) => format!("{label}  Alt+{}", c.to_ascii_uppercase()),
        None => label.to_string(),
    }
}

/// The footer keys as the terminal UI draws them (`dialog_kit::hints`): each key in the accent colour, what
/// it does in the muted one, the pairs parted by " \u{00b7} "; a pair that does not fit is left out whole.
pub(crate) fn key_line(pairs: &[(String, String)], skin: &Skin) -> gpui_kit::AnyElement {
    // The pairs wrap inside a box one line high: a pair that does not fit goes to the hidden second line,
    // whole, as the terminal UI leaves it out.
    let mut row = h_flex()
        .id("form-keys")
        .debug_selector(|| "form-keys".into())
        .min_w_0()
        .flex_wrap()
        .h(zpx(18.0))
        .overflow_hidden()
        .whitespace_nowrap();
    for (n, (key, what)) in pairs.iter().enumerate() {
        let sep = if n == 0 { "" } else { " \u{00b7} " };
        row = row.child(
            h_flex()
                .flex_none()
                .debug_selector(move || format!("form-key-{n}"))
                .child(
                    div()
                        .text_color(skin.accent)
                        .child(SharedString::from(format!("{sep}{key}"))),
                )
                .when(!what.is_empty(), |d| {
                    d.child(
                        div()
                            .text_color(skin.muted)
                            .child(SharedString::from(format!(" {what}"))),
                    )
                }),
        );
    }
    row.into_any_element()
}

/// `key what · key what`, the terminal UI's footer.
pub fn hint_text(pairs: &[(String, String)]) -> String {
    pairs
        .iter()
        .map(|(k, what)| {
            if what.is_empty() {
                k.clone()
            } else {
                format!("{k} {what}")
            }
        })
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

impl FormView {
    /// The Run (or Stop) and Hide buttons and the status line under the hidden box's field.
    /// A field's label and its content: left of it in the label column when the labels stand beside
    /// their fields (on the content's first line), else above it, small and muted.
    fn labelled(
        &self,
        ix: usize,
        label: &str,
        content: impl IntoElement,
        skin: &Skin,
    ) -> gpui_kit::AnyElement {
        // No label (the terminal UI's tag message box, a bare text area): the field alone.
        if label.is_empty() {
            return content.into_any_element();
        }
        let text = SharedString::from(label.to_string());
        if self.label_beside(ix) {
            h_flex()
                .items_start()
                .child(
                    div()
                        .flex_none()
                        .w(self.label_column())
                        // The height of one input line: the label sits on the field's first line.
                        .h(zpx(32.0))
                        .flex()
                        .items_center()
                        .text_sm()
                        .text_color(if self.label_muted {
                            skin.muted
                        } else {
                            skin.text
                        })
                        .debug_selector(move || format!("form-label-{ix}"))
                        .child(text),
                )
                .child(content)
                .into_any_element()
        } else {
            let bold = self.labels_bold;
            let extra = self
                .extra
                .clone()
                .filter(|_| self.extra_on_label == Some(ix));
            v_flex()
                .gap_1()
                .child(
                    h_flex()
                        .items_end()
                        .justify_between()
                        .child(
                            div()
                                .when(bold, |d| {
                                    d.text_sm()
                                        .font_weight(gpui_kit::FontWeight::BOLD)
                                        .text_color(skin.text)
                                })
                                .when(!bold, |d| d.text_xs().text_color(skin.muted))
                                .debug_selector(move || format!("form-label-{ix}"))
                                .child(text),
                        )
                        .children(extra.map(|(label, run)| {
                            styled_button("form-extra", label, false, false, false, skin)
                                .h(zpx(24.0))
                                .px(zpx(8.0))
                                .text_xs()
                                .on_click(move |_, window, cx| run(window, cx))
                        })),
                )
                .child(content)
                .into_any_element()
        }
    }

    fn box_row(
        &self,
        ix: usize,
        skin: &Skin,
        me: &gpui_kit::WeakEntity<Self>,
    ) -> Option<gpui_kit::AnyElement> {
        let b = self.hidden_box.as_ref().filter(|b| b.field == ix)?;
        let (run_me, hide_me) = (me.clone(), me.clone());
        let button = |id: &'static str, label: String, primary: bool| {
            let el = div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover({
                    let h = skin.button_hover(primary);
                    move |d| d.bg(h)
                })
                .child(label)
                .nav_spot();
            if primary {
                crate::theme::primary_button(el, skin)
            } else {
                el
            }
        };
        let status = if b.running {
            Some((
                format!(
                    "{} {}",
                    crate::agent_view::SPARK,
                    gitpoulpi_i18n::msg::worktree::AI_WORKING.get()
                ),
                skin.accent,
            ))
        } else {
            b.status.as_ref().map(|(text, danger)| {
                (text.clone(), if *danger { skin.danger } else { skin.muted })
            })
        };
        Some(
            h_flex()
                .gap_2()
                .items_center()
                .child(
                    button(
                        "form-box-run",
                        if b.running {
                            b.stop_label.clone()
                        } else {
                            b.run_label.clone()
                        },
                        true,
                    )
                    .on_click(move |_, window, cx| {
                        // The action reads the form: it runs once the form's own update is over.
                        if let Ok(Some(run)) = run_me.update(cx, |this, cx| this.box_run(cx)) {
                            run(window, cx);
                        }
                    }),
                )
                .child(
                    button("form-box-hide", b.hide_label.clone(), false).on_click(
                        move |_, window, cx| {
                            let _ = hide_me.update(cx, |this, cx| {
                                if this.box_open().is_some_and(|(open, _)| open) {
                                    this.toggle_box(window, cx)
                                }
                            });
                        },
                    ),
                )
                .children(status.map(|(text, color)| {
                    div()
                        .id("form-box-status")
                        .text_xs()
                        .text_color(color)
                        .child(SharedString::from(text))
                }))
                .into_any_element(),
        )
    }

    /// Whether the keyboard is in the open hidden box's field.
    fn box_has_keyboard(&self, window: &Window, cx: &App) -> bool {
        self.hidden_box.as_ref().is_some_and(|b| {
            b.open
                && self
                    .inputs
                    .get(b.field)
                    .and_then(|s| s.focus(cx))
                    .is_some_and(|h| h.is_focused(window))
        })
    }
}

impl FormView {
    /// The row of chips (the pickers of assignees, labels, milestone).
    fn chips_row(&self, skin: &Skin) -> gpui_kit::AnyElement {
        h_flex()
            .gap_2()
            .flex_wrap()
            .children(self.chips.iter().enumerate().map(|(n, (label, run))| {
                let run = run.clone();
                div()
                    .id(("form-chip", n))
                    .debug_selector(move || format!("form-chip-{n}"))
                    .px_2()
                    .h(zpx(24.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    // The terminal UI's chips are plain buttons: filled cells.
                    .bg(skin.button)
                    .text_xs()
                    .text_color(skin.on_button)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.button_hover))
                    .child(label.clone())
                    .on_click(move |_, window, cx| run(window, cx))
                    .nav_spot()
            }))
            .into_any_element()
    }
}

impl Render for FormView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let mut body = v_flex().gap_2();
        if let Some(tabs) = self.beside_labels.as_ref().filter(|t| !t.is_empty()) {
            body = body.child(h_flex().gap_1().children(tabs.iter().enumerate().map(
                |(i, tab)| {
                    div()
                        .id(("form-tab", i))
                        .debug_selector(move || format!("form-tab-{i}"))
                        .px_1()
                        .text_sm()
                        .when(i == 0, |d| d.bg(skin.accent).text_color(skin.on_accent))
                        .when(i != 0, |d| d.text_color(skin.muted))
                        .child(SharedString::from(tab.clone()))
                },
            )));
        }
        // The provider's own form: "Create on <provider>" at the right end of the tab row, which is the
        // provider choice when the form has one and the first line otherwise (the terminal's top row).
        let web_label = self
            .tools
            .iter()
            .find(|(t, _, _)| *t == Tool::Web && self.web_button)
            .map(|(_, l, _)| l.clone());
        let web_in_tabs = web_label.is_some()
            && matches!(self.spec.fields.first(), Some(Field::Choice { .. }))
            && self.spec.fields.len() > 1;
        let web_button = {
            let (me, skin) = (me.clone(), skin.clone());
            let label = web_label.clone().unwrap_or_default();
            move || {
                let (me_click, me_hover) = (me.clone(), me.clone());
                div()
                    .id("form-tool-web")
                    .debug_selector(|| "form-tool-web".to_string())
                    .flex_none()
                    .px_3()
                    .h(zpx(28.0))
                    .flex()
                    .items_center()
                    .rounded(zpx(3.0))
                    // A filled cell, as the terminal UI's buttons.
                    .bg(skin.button)
                    .text_sm()
                    .text_color(skin.on_button)
                    .cursor_pointer()
                    .hover(|d| d.bg(skin.button_hover))
                    .child(label.clone())
                    .on_hover(move |over, _, cx| {
                        let over = *over;
                        let _ = me_hover.update(cx, |this, cx| {
                            if this.web_hover != over {
                                this.web_hover = over;
                                cx.notify();
                            }
                        });
                    })
                    .on_click(move |_, window, cx| {
                        if let Some(form) = me_click.upgrade() {
                            run_tool(&form, Tool::Web, window, cx);
                        }
                    })
                    .nav_spot()
            }
        };
        // The terminal UI's provider tabs: the current one in the accent, bold and underlined, the
        // provider's own form at the right end, a rule under the row.
        if let Some((tabs, choice)) = &self.tab_row {
            let current = choice.map_or(0, |ix| self.choices.get(ix).copied().unwrap_or(0));
            let choice = *choice;
            body = body.child(
                v_flex()
                    .child(
                        h_flex()
                            .items_end()
                            .gap_1()
                            .children(tabs.iter().enumerate().map(|(i, tab)| {
                                let on = i == current;
                                let me = me.clone();
                                div()
                                    .id(("form-tab-row", i))
                                    .debug_selector(move || format!("form-tab-row-{i}"))
                                    .px_1()
                                    .pb(zpx(2.0))
                                    .text_sm()
                                    .cursor_pointer()
                                    .border_b_2()
                                    .border_color(if on {
                                        skin.accent
                                    } else {
                                        gpui_kit::transparent_black()
                                    })
                                    .when(on, |d| {
                                        d.text_color(skin.accent)
                                            .font_weight(gpui_kit::FontWeight::BOLD)
                                    })
                                    .when(!on, |d| {
                                        d.text_color(skin.text).hover(|d| d.bg(skin.hover))
                                    })
                                    .child(SharedString::from(tab.clone()))
                                    .on_click(move |_, window, cx| {
                                        if let Some(ix) = choice {
                                            let _ = me.update(cx, |this, cx| {
                                                this.set_choice(ix, i, cx);
                                                this.edited(ix, window, cx);
                                            });
                                        }
                                    })
                            }))
                            .child(div().flex_1())
                            .when(web_label.is_some(), |d| d.child(web_button())),
                    )
                    .child(div().h(zpx(1.0)).bg(skin.hover)),
            );
        }
        let mut pending: Vec<(usize, gpui_kit::AnyElement)> = Vec::new();
        for (ix, field) in self.spec.fields.iter().enumerate() {
            if self.hidden.contains(&ix) {
                continue;
            }
            if self
                .hidden_box
                .as_ref()
                .is_some_and(|b| b.field == ix && !b.open)
            {
                continue;
            }
            if matches!(field, Field::Combo { .. }) && !matches!(self.inputs[ix], Slot::Line(_)) {
                continue;
            }
            if self.chips_before == Some(ix) && !self.chips.is_empty() {
                body = body.child(self.chips_row(&skin));
            }
            // Each field is drawn on its own first, so that a pair can put two of them side by side.
            let outer = std::mem::replace(&mut body, v_flex().gap_2());
            match field {
                // The description of the New issue / Create pull request forms: the Markdown editor.
                Field::Area { label, .. } if self.is_markdown(ix) => {
                    body = body.child(
                        v_flex()
                            .gap_1()
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(skin.muted)
                                    .debug_selector(move || format!("form-label-{ix}"))
                                    .child(SharedString::from(label.clone())),
                            )
                            .child(self.md_bar(&skin, cx))
                            .child(
                                div()
                                    .debug_selector(move || format!("form-field-{ix}"))
                                    .child(self.md_body(ix, &skin, cx))
                                    .nav_spot(),
                            ),
                    );
                }
                Field::Text { label, .. }
                | Field::Area { label, .. }
                | Field::Secret { label, .. } => {
                    let secret = matches!(field, Field::Secret { .. });
                    let editor = match &self.inputs[ix] {
                        Slot::Line(input) if secret => {
                            Some(Input::new(input).mask_toggle().into_any_element())
                        }
                        Slot::Line(input) => Some(
                            Input::new(input)
                                .cleanable(!self.no_clear)
                                .into_any_element(),
                        ),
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
                        let editor_row = h_flex()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .debug_selector(move || format!("form-field-{ix}"))
                                    .child(editor)
                                    .nav_spot(),
                            )
                            .children(self.beside_row(ix, &skin, &me));
                        let column = v_flex()
                            .gap_1()
                            .flex_1()
                            .min_w_0()
                            .child(editor_row)
                            .children(self.box_row(ix, &skin, &me))
                            .children(notes.into_iter().enumerate().map(|(n, note)| {
                                div()
                                    .id(("form-note", ix * 8 + n))
                                    .debug_selector(move || format!("form-note-{ix}-{n}"))
                                    .text_xs()
                                    .text_color(skin.muted)
                                    .child(note)
                            }));
                        body = body.child(self.labelled(ix, label, column, &skin));
                    }
                }
                Field::Combo { label, .. } => {
                    let Slot::Line(input) = &self.inputs[ix] else {
                        continue;
                    };
                    let rows = self.combo_rows(ix, cx);
                    let state = self.combos[ix].as_ref();
                    let hi = state.map_or(0, |c| c.hi.min(rows.len().saturating_sub(1)));
                    let listed = state
                        .map(|c| c.listed(&self.inputs[ix].value(cx)))
                        .unwrap_or_default();
                    // Only a combo that takes a typed value has the clear mark: emptying a closed list
                    // leaves no answer, and the terminal UI's dropdowns have none.
                    let typed = state.is_some_and(|c| c.custom);
                    // The list is an overlay under the field, as tall as its rows up to COMBO_ROWS, scrolled by
                    // the wheel and kept on the highlighted row; it never pushes the form down.
                    let (scroll, field_at) = state
                        .map(|c| (c.scroll.clone(), c.field.clone()))
                        .unwrap_or_default();
                    if let Some(c) = state {
                        if c.scrolled_to.get() != Some(hi) {
                            c.scrolled_to.set(Some(hi));
                            c.scroll.scroll_to_item(hi);
                        }
                    }
                    let mut list = v_flex()
                        .id(("form-combo-list", ix))
                        .debug_selector(move || format!("form-combo-list-{ix}"))
                        .occlude()
                        .w(field_at.get().size.width)
                        .max_h(zpx(22.0 * COMBO_ROWS as f32 + 2.0))
                        .overflow_y_scroll()
                        .track_scroll(&scroll)
                        .bg(skin.side_bg)
                        .rounded(zpx(3.0))
                        .border_1()
                        .border_color(skin.accent)
                        // A press away from the list closes it, as a popup does.
                        .on_mouse_down_out({
                            let me = me.clone();
                            move |_, _, cx| {
                                let _ = me.update(cx, |this, cx| {
                                    if let Some(Some(c)) = this.combos.get_mut(ix) {
                                        if c.open {
                                            c.open = false;
                                            cx.notify();
                                        }
                                    }
                                });
                            }
                        });
                    for (pos, label) in rows.iter().enumerate() {
                        let option = listed[pos];
                        let marked = state.is_some_and(|c| c.options[option].marked);
                        let me = me.clone();
                        list = list.child(
                            div()
                                .id(("form-combo-row", ix * 1024 + pos))
                                .debug_selector(move || format!("form-combo-{ix}-{pos}"))
                                .flex_none()
                                .px_2()
                                .h(zpx(22.0))
                                .flex()
                                .items_center()
                                .text_sm()
                                .text_color(skin.text)
                                .cursor_pointer()
                                .when(pos == hi, |d| d.bg(skin.hover))
                                .hover(|d| d.bg(skin.hover))
                                .child(if marked {
                                    format!("\u{2022} {label}")
                                } else {
                                    label.clone()
                                })
                                .on_click(move |_, window, cx| {
                                    let _ = me.update(cx, |this, cx| {
                                        this.pick_combo(ix, option, window, cx)
                                    });
                                })
                                .nav_spot(),
                        );
                    }
                    let overlay = (!rows.is_empty()).then(|| {
                        let at = field_at.get();
                        gpui_kit::deferred(
                            gpui_kit::anchored()
                                .position(at.bottom_left())
                                .anchor(gpui_kit::Anchor::TopLeft)
                                .snap_to_window_with_margin(zpx(2.0))
                                .child(list),
                        )
                        .with_priority(gpui_kit::base::POPUP_PRIORITY)
                    });
                    let measure = {
                        let field_at = field_at.clone();
                        gpui_kit::canvas(move |b, _, _| field_at.set(b), |_, _, _, _| {})
                            .absolute()
                            .size_full()
                    };
                    let column = v_flex()
                        .gap_1()
                        .flex_1()
                        .min_w_0()
                        .child(
                            h_flex()
                                .gap_2()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .relative()
                                        .debug_selector(move || format!("form-field-{ix}"))
                                        .child(measure)
                                        .key_context("GpCombo")
                                        // Only a typed value has a cross to clear, as the terminal
                                        // UI's: a picked choice has nothing to clear.
                                        .child(
                                            Input::new(input)
                                                .cleanable(typed && !self.no_clear)
                                                .suffix({
                                                    // The terminal UI's `▾`: a click opens the list.
                                                    let me = me.clone();
                                                    div()
                                                        .id(("form-combo-arrow", ix))
                                                        .debug_selector(move || {
                                                            format!("form-combo-arrow-{ix}")
                                                        })
                                                        .px_1()
                                                        .text_color(skin.muted)
                                                        .cursor_pointer()
                                                        .hover(|d| d.bg(skin.hover))
                                                        .child("\u{25BE}")
                                                        .on_click(move |_, window, cx| {
                                                            cx.stop_propagation();
                                                            let _ = me.update(cx, |this, cx| {
                                                                this.focus_field(ix, window, cx);
                                                                this.open_combo(ix, cx);
                                                            });
                                                        })
                                                }),
                                        )
                                        .nav_spot(),
                                )
                                .children(self.beside_row(ix, &skin, &me)),
                        )
                        .children(overlay)
                        .children(
                            self.notes
                                .iter()
                                .filter(|(at, _)| *at == ix)
                                .enumerate()
                                .map(|(n, (_, note))| {
                                    div()
                                        .id(("form-note", ix * 8 + n))
                                        .debug_selector(move || format!("form-note-{ix}-{n}"))
                                        .text_xs()
                                        .text_color(skin.muted)
                                        .child(SharedString::from(note.clone()))
                                }),
                        );
                    body = body.child(self.labelled(ix, label, column, &skin));
                }
                Field::Choice { label, options, .. } => {
                    let mut row = h_flex().gap_3().flex_wrap().flex_1();
                    for (o, text) in options.iter().enumerate() {
                        let me = me.clone();
                        row = row.child(
                            div()
                                .debug_selector(move || format!("form-choice-{ix}-{o}"))
                                .nav_spot()
                                .child(
                                    Checkbox::new(("form-choice", ix * 16 + o))
                                        .label(text.clone())
                                        .checked(self.choices[ix] == o)
                                        .on_click(move |_, window, cx| {
                                            let _ = me.update(cx, |this, cx| {
                                                this.set_choice(ix, o, cx);
                                                this.touched = true;
                                                this.revalidate(cx);
                                                this.edited(ix, window, cx);
                                            });
                                        }),
                                ),
                        );
                    }
                    let line = h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_3()
                        .child(row)
                        // The provider tabs' row ends with "Create on <provider>".
                        .when(web_in_tabs && ix == 0, |d| d.child(web_button()));
                    body = body.child(self.labelled(ix, label, line, &skin));
                }
                Field::Check { label, .. } => {
                    let me = me.clone();
                    // A box named among the beside fields stands in the fields' column (the terminal
                    // UI draws the worktree form's "Open the new worktree as a tab" at `field_x`); the
                    // others stay at the label column (the Mermaid dialog's fence box).
                    let indent = self
                        .beside_only
                        .as_ref()
                        .is_some_and(|only| only.contains(&ix))
                        .then(|| self.label_column());
                    body = body.child(
                        div()
                            .debug_selector(move || format!("form-check-{ix}"))
                            .when_some(indent, |d, w| d.ml(w))
                            .child(
                                Checkbox::new(("form-check", ix))
                                    .label(label.clone())
                                    .checked(self.checks[ix])
                                    .disabled(self.disabled_checks.contains(&ix))
                                    .on_click(move |on, window, cx| {
                                        let on = *on;
                                        let _ = me.update(cx, |this, cx| {
                                            this.set_check(ix, on, cx);
                                            // A form that follows its fields (a live preview) hears it.
                                            this.edited(ix, window, cx);
                                        });
                                    }),
                            )
                            .nav_spot(),
                    );
                    // Its help, indented under the box, and its warning in the danger colour (the
                    // terminal UI's lines under the trust switches).
                    let lines = self
                        .notes
                        .iter()
                        .filter(|(at, _)| *at == ix)
                        .map(|(_, n)| (n.clone(), skin.muted))
                        .chain(
                            self.warnings
                                .iter()
                                .filter(|(at, _)| *at == ix)
                                .map(|(_, n)| (n.clone(), skin.danger)),
                        );
                    for (n, (text, color)) in lines.enumerate() {
                        body = body.child(
                            div()
                                .id(("form-check-note", ix * 8 + n))
                                .debug_selector(move || format!("form-check-note-{ix}-{n}"))
                                .pl(zpx(24.0) + indent.unwrap_or_default())
                                .text_xs()
                                .text_color(color)
                                .child(SharedString::from(text)),
                        );
                    }
                }
            }
            let drawn = std::mem::replace(&mut body, outer).into_any_element();
            if self.pairs.iter().any(|(left, _, _)| *left == ix) {
                pending.push((ix, drawn));
            } else if let Some(&(left, _, arrow)) = self.pairs.iter().find(|(_, r, _)| *r == ix) {
                let left_el = pending
                    .iter()
                    .position(|(at, _)| *at == left)
                    .map(|at| pending.remove(at).1);
                body = body.child(
                    h_flex()
                        .id(("form-pair", ix))
                        .debug_selector(move || format!("form-pair-{ix}"))
                        .items_end()
                        .children(left_el.map(|el| div().flex_1().min_w_0().child(el)))
                        .child(
                            div()
                                .w(zpx(28.0))
                                .flex_none()
                                .h(zpx(28.0))
                                .flex()
                                .items_center()
                                .justify_center()
                                .text_color(skin.text)
                                .when(arrow, |d| {
                                    d.debug_selector(move || format!("form-pair-arrow-{ix}"))
                                        .child("\u{2192}")
                                }),
                        )
                        .child(div().flex_1().min_w_0().child(drawn)),
                );
            } else {
                body = body.child(drawn);
            }
        }
        for (_, el) in pending {
            body = body.child(el);
        }
        let button = |id: &'static str, label: String, primary: bool| {
            styled_button(id, label, primary, false, false, &skin)
        };
        let (me_ok, me_cancel) = (me.clone(), me.clone());
        let live = self.live;
        let submit_off = !self.can_submit();
        let extra = self.extra.clone().filter(|_| self.extra_on_label.is_none());
        let extra_key = self.extra.as_ref().map(|(_, run)| run.clone());
        let me_keys = me.clone();
        // A Markdown editor carries "Write with AI" on its own bar, as the terminal's.
        let write_button = if self.md.is_some() {
            None
        } else {
            self.write_button(&skin, cx)
        };
        let preview = self.message_line(cx);
        let hint_line = hint_text(&(self.hints)());
        let below = self
            .hints_below
            .then(|| hint_line.clone())
            .filter(|l| !l.is_empty());
        let hint_line = if self.hints_below {
            String::new()
        } else {
            hint_line
        };
        // A preview that already says why the entry is refused is not repeated as the error line.
        let shown_error = self
            .error
            .clone()
            .filter(|e| preview.as_ref().map(|(t, _)| t) != Some(e))
            .filter(|_| !(self.live_quiet && !self.tried));
        let link = self.link_button.as_ref().map(|(label, run)| {
            let values = self.values(cx);
            let (text, on) = label(&values);
            (text, on, run.clone(), values)
        });
        v_flex()
            .key_context("GpForm")
            // A form of check boxes only (no text field) still takes the keyboard: Esc, Enter and Tab reach it.
            .track_focus(&self.focus)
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
                // Esc in a form drawn inside a page: Cancel (a dialog's Esc is the dialog's own).
                if ks.key == "escape" && !ks.modifiers.modified() {
                    if let Some(form) = me_keys.upgrade() {
                        if form.read(cx).is_inline() {
                            form.update(cx, |f, cx| f.request_cancel(window, cx));
                            cx.stop_propagation();
                        }
                    }
                }
                // `Alt+<letter>` presses the button right of a field that carries that letter.
                if ks.modifiers.alt && !ks.modifiers.control && !ks.modifiers.platform {
                    if let Some(form) = me_keys.upgrade() {
                        let run = form.read(cx).beside.iter().find_map(|(_, _, alt, run)| {
                            alt.filter(|c| ks.key.eq_ignore_ascii_case(&c.to_string()))
                                .map(|_| run.clone())
                        });
                        if let Some(run) = run {
                            run(window, cx);
                            cx.stop_propagation();
                        }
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
                // `Alt+P` and `Alt+L` of the Markdown editor: Preview and Split.
                if let (Some(action), Some(form)) = (ai, me_keys.upgrade()) {
                    use gitpoulpi_app::keymap::Action;
                    if form.read(cx).md_mode().is_some()
                        && matches!(action, Action::MdEditorPreview | Action::MdEditorSplit)
                    {
                        form.update(cx, |f, cx| match action {
                            Action::MdEditorPreview => f.toggle_md_preview(cx),
                            _ => f.toggle_md_split(cx),
                        });
                        cx.stop_propagation();
                    }
                }
            })
            .on_action(cx.listener(|this, _: &Submit, window, cx| this.submit(window, cx)))
            .on_action(cx.listener(|this, _: &ComboUp, window, cx| {
                this.combo_key("up", window, cx);
            }))
            .on_action(cx.listener(|this, _: &ComboDown, window, cx| {
                this.combo_key("down", window, cx);
            }))
            .on_action(cx.listener(|this, _: &ComboEnter, window, cx| {
                if !this.combo_key("enter", window, cx) {
                    this.submit(window, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &ComboEscape, window, cx| {
                if this.esc_closes || !this.combo_key("escape", window, cx) {
                    this.request_cancel(window, cx);
                }
            }))
            .w_full()
            .p_3()
            .gap_3()
            // A form drawn in a page under its product's header has no title: no blank row for it.
            .when(!self.spec.title.is_empty(), |d| {
                d.child(
                    div()
                        .pr(zpx(32.0))
                        .text_base()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .child(self.spec.title.clone()),
                )
            })
            .children(self.spec.intro.iter().enumerate().map(|(n, l)| {
                h_flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_sm()
                            .child(SharedString::from(l.clone())),
                    )
                    .when(
                        n == 0 && web_label.is_some() && !web_in_tabs && self.tab_row.is_none(),
                        |d| d.child(web_button()),
                    )
            }))
            .child(body)
            .when(!self.chips.is_empty() && self.chips_before.is_none(), |d| {
                d.child(self.chips_row(&skin))
            })
            .children(self.body.clone())
            .children(self.write_panel_element())
            // A multi-line field says which keys add a line, apply and cancel (the terminal UI's line).
            .when(self.multiline() && self.md.is_none(), |d| {
                d.child(
                    div()
                        .id("form-keys-hint")
                        .text_xs()
                        .text_color(skin.muted)
                        .child(gitpoulpi_i18n::msg::prompt_dialog::keys_hint("Ctrl+Enter")),
                )
            })
            .when_some(preview.clone(), |d, (text, warn)| {
                let lead = self
                    .preview_lead
                    .as_ref()
                    .filter(|lead| !warn && text.starts_with(lead.as_str()));
                match lead {
                    Some(lead) => {
                        let rest = text[lead.len()..].to_string();
                        d.child(
                            h_flex()
                                .id("form-preview")
                                .debug_selector(|| "form-preview".to_string())
                                .min_w_0()
                                .text_xs()
                                .child(
                                    div()
                                        .flex_none()
                                        .whitespace_nowrap()
                                        .text_color(skin.muted)
                                        .child(lead.clone()),
                                )
                                .child(
                                    div()
                                        .debug_selector(|| "form-preview-rest".to_string())
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_ellipsis_start()
                                        .text_color(skin.text)
                                        .child(rest),
                                ),
                        )
                    }
                    None => d.child(
                        div()
                            .id("form-preview")
                            .debug_selector(|| "form-preview".to_string())
                            .text_xs()
                            .text_color(if warn { skin.warning } else { skin.muted })
                            .child(text),
                    ),
                }
            })
            .when_some(link, |d, (text, on, run, values)| {
                d.child(h_flex().child(
                    styled_button("form-link", text, false, !on, false, &skin).when(on, |b| {
                        b.on_click(move |_, window, cx| run(&values, window, cx))
                    }),
                ))
            })
            .when_some(shown_error, |d, why| {
                d.child(
                    div()
                        .id("form-error")
                        .debug_selector(|| "form-error".to_string())
                        .text_sm()
                        .text_color(if live { skin.warning } else { skin.danger })
                        .child(why),
                )
            })
            .child(
                h_flex()
                    .gap_2()
                    // Many buttons (the worktree removal's) go on a second line instead of out of the dialog.
                    .flex_wrap()
                    .when(!self.buttons_left, |d| d.justify_end())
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
                                .child(key_line(&(self.hints)(), &skin)),
                        )
                    })
                    .children(
                        self.tools
                            .iter()
                            .filter(|(t, _, _)| {
                                *t != Tool::Web && !self.tools_beside.iter().any(|(b, _)| b == t)
                            })
                            .map(|(tool, label, run)| {
                                let (tool, run, me) = (*tool, run.clone(), me.clone());
                                let tip = self
                                    .tool_tips
                                    .iter()
                                    .find(|(t, _)| *t == tool)
                                    .map(|(_, tip)| SharedString::from(tip.clone()));
                                button(tool.id(), label.clone(), false)
                                    .when_some(tip, |b, tip| {
                                        b.tooltip(move |window, cx| {
                                            gpui_kit::component::tooltip::Tooltip::new(tip.clone())
                                                .build(window, cx)
                                        })
                                    })
                                    .on_click(move |_, window, cx| {
                                        let values = me.update(cx, |this, cx| this.values(cx));
                                        if let Ok(values) = values {
                                            run(&values, window, cx);
                                        }
                                    })
                            }),
                    )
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
                    .children({
                        let cancel = button("form-cancel", self.spec.cancel.clone(), false)
                            .on_click(move |_, window, cx| {
                                let _ = me_cancel
                                    .update(cx, |this, cx| this.request_cancel(window, cx));
                            });
                        let lit = self.submit_lit && !submit_off;
                        let submit = styled_button(
                            "form-submit",
                            self.spec.submit.clone(),
                            !submit_off,
                            submit_off,
                            lit,
                            &skin,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = me_ok.update(cx, |this, cx| this.submit(window, cx));
                        });
                        if self.submit_first {
                            [submit, cancel]
                        } else {
                            [cancel, submit]
                        }
                    }),
            )
            .when(below.is_some(), |d| {
                d.child(
                    div()
                        .id("form-hints")
                        .debug_selector(|| "form-hints".into())
                        .truncate()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(key_line(&(self.hints)(), &skin)),
                )
            })
    }
}

/// A button of the form's bottom row; `off`: greyed, the pointer stays an arrow (the click is refused by
/// the form itself); `primary`: filled with the accent, as the terminal UI paints a primary button (`lit`
/// says the same for the submit button and stays for the callers that ask for it).
pub(crate) fn styled_button(
    id: &'static str,
    label: String,
    primary: bool,
    off: bool,
    lit: bool,
    skin: &Skin,
) -> gpui_kit::Stateful<gpui_kit::Div> {
    // The terminal UI's `dialog_kit::button`: a filled cell, no frame; a disabled one flat and dim.
    let hover = skin.button_hover((primary || lit) && !off);
    let el = div()
        .id(id)
        .debug_selector(move || id.to_string())
        .px_3()
        .h(zpx(28.0))
        .flex()
        .items_center()
        .rounded(zpx(3.0))
        .bg(if off {
            skin.tb_disabled_bg
        } else {
            skin.button
        })
        .text_sm()
        .text_color(if off { skin.disabled } else { skin.on_button })
        .when(!off, |d| d.cursor_pointer().hover(move |d| d.bg(hover)))
        .child(spark_label(id, label, !off, skin))
        .nav_spot();
    if (primary || lit) && !off {
        crate::theme::primary_button(el, skin)
    } else {
        el
    }
}

/// A button's label; one that starts with the AI sparkle has it in the AI colour when `tint` (the terminal
/// UI's AI buttons: `tint_spark` over the button, a lit one too), the words in the button's own colour.
fn spark_label(id: &str, label: String, tint: bool, skin: &Skin) -> gpui_kit::AnyElement {
    match label.strip_prefix(crate::agent_view::SPARK) {
        Some(rest) if tint => gpui_kit::component::h_flex()
            .gap(zpx(5.0))
            .child(
                div()
                    .text_color(crate::weight::note_color(&format!("{id}-spark"), skin.ai))
                    .child(crate::agent_view::SPARK),
            )
            .child(rest.trim_start().to_string())
            .into_any_element(),
        _ => label.into_any_element(),
    }
}

/// Opens the form. `on_submit` runs with the values once the dialog is gone and `validate` passed.
/// The width of a form whose labels stand left of its fields (the terminal UI's 90-column worktree and init
/// dialogs): wide enough for the label column and a readable field, still inside an 800 px window.
pub const WIDE_FORM: f32 = 720.0;

pub fn open(
    window: &mut Window,
    cx: &mut App,
    spec: FormSpec,
    validate: impl Fn(&Values) -> Result<(), String> + 'static,
    on_submit: impl FnOnce(Values, &mut Window, &mut App) + 'static,
) -> Entity<FormView> {
    open_sized(window, cx, spec, 460.0, validate, on_submit)
}

/// [`open`] with another width (a form whose body is a table).
pub fn open_sized(
    window: &mut Window,
    cx: &mut App,
    spec: FormSpec,
    width: f32,
    validate: impl Fn(&Values) -> Result<(), String> + 'static,
    on_submit: impl FnOnce(Values, &mut Window, &mut App) + 'static,
) -> Entity<FormView> {
    open_framed(
        window,
        cx,
        spec,
        width,
        // Centred in the window, as the terminal UI draws its forms (`dialog_kit::centered`).
        crate::movable::Frame::movable("form").centered(),
        validate,
        on_submit,
    )
}

/// [`open_sized`] in `frame`: a dialog the terminal UI centres in the window (`dialog_kit::centered`)
/// passes a `.centered()` frame of its own id.
pub fn open_framed(
    window: &mut Window,
    cx: &mut App,
    spec: FormSpec,
    width: f32,
    frame: crate::movable::Frame,
    validate: impl Fn(&Values) -> Result<(), String> + 'static,
    on_submit: impl FnOnce(Values, &mut Window, &mut App) + 'static,
) -> Entity<FormView> {
    let view = cx.new(|cx| {
        let mut form = FormView::new(spec, Rc::new(validate), Box::new(on_submit), window, cx);
        form.centered = frame.is_centered();
        form
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        let guard = view.clone();
        // A one-line form holding typed work ignores a click outside; Esc and the cross still close it.
        let outside = !view.read(cx).dirty(cx);
        dialog
            .close_button(true)
            .overlay_closable(outside)
            .on_cancel(move |_, window, cx| guard.update(cx, |f, cx| f.try_dismiss(window, cx)))
            .when(frame.is_centered(), |d| d.centered())
            .w(zpx(width))
            .p_0()
            .framed(frame, view.clone(), window, cx)
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus_handle(cx);
        handle.focus(window, cx);
    });
    view
}

/// A form drawn inside a page rather than in a dialog (the terminal UI's Integrations page shows its
/// connect form in the detail pane): `on_close` runs when it closes (Esc, Cancel, or after `on_submit`),
/// and the page stops drawing it. The first field has the keyboard.
pub fn inline(
    window: &mut Window,
    cx: &mut App,
    spec: FormSpec,
    validate: impl Fn(&Values) -> Result<(), String> + 'static,
    on_submit: impl FnOnce(Values, &mut Window, &mut App) + 'static,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> Entity<FormView> {
    let view = cx.new(|cx| {
        let mut form = FormView::new(spec, Rc::new(validate), Box::new(on_submit), window, cx);
        form.inline_close = Some(Rc::new(on_close));
        form
    });
    // It is the open form (the tests and the commands that act on it find it), for as long as the page
    // holds it.
    cx.set_global(Open(view.downgrade()));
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
/// Escape while the keyboard is in the open hidden box's field (the worktree form's AI description):
/// leaves the box, stopping its request, and the form stays open. `false` when the keyboard is elsewhere.
pub fn escape_box(window: &mut Window, cx: &mut App) -> bool {
    let Some(form) = current(cx) else {
        return false;
    };
    if !form.read(cx).box_has_keyboard(window, cx) {
        return false;
    }
    form.update(cx, |f, cx| f.toggle_box(window, cx));
    true
}

pub fn current(cx: &App) -> Option<Entity<FormView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}
