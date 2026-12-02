//! Question dialogs: a title, some lines, and numbered answers. The discard confirmation and the
//! sensitive-files question are both this view.
//!
//! Keyboard: `1`..`9` answer, Up / Down move the highlight, Enter answers the highlighted one (the
//! dialog's own "confirm" binding is taken over), `y` / `n`
//! answer the first / last when the dialog asks for it (a yes-or-no question), Escape, the close
//! control and a click outside dismiss it. With `highlight_first` off no answer is highlighted until an
//! arrow key or a digit is pressed, so a stray Enter answers nothing (the sensitive-files rule of the
//! terminal UI).

use crate::zoom::zpx;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use crate::theme::Skin;

gpui_kit::actions!(gp_choice, [ChoiceNext, ChoicePrev]);

/// Tab and Shift+Tab in a question dialog (they win over the framework's focus walk).
pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", ChoiceNext, Some("GpChoice")),
        gpui_kit::KeyBinding::new("shift-tab", ChoicePrev, Some("GpChoice")),
    ]);
}

/// One answer button.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
    /// Drawn in the danger colour (a discard).
    pub destructive: bool,
    /// A letter that answers it (`s` for Save), besides its number.
    pub key: Option<char>,
    /// What the choice does, in muted text under the choices while it is the highlighted one (the terminal
    /// UI's tag delete dialog explains each row that way).
    pub detail: Option<String>,
}

impl Choice {
    /// What this choice does, shown under the choices while it is highlighted.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Also answered by this letter (either case).
    pub fn key(mut self, key: char) -> Self {
        self.key = Some(key);
        self
    }

    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            destructive: false,
            key: None,
            detail: None,
        }
    }

    pub fn destructive(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            destructive: true,
            key: None,
            detail: None,
        }
    }
}

/// What the dialog says and offers.
#[derive(Clone, Debug)]
pub struct Spec {
    pub title: String,
    /// The body: one line each (a file with its reason, a sentence).
    pub lines: Vec<String>,
    pub choices: Vec<Choice>,
    /// A footer line with the keys.
    pub hint: String,
    /// Highlight the first answer at once (a plain confirmation).
    pub highlight_first: bool,
    /// `y` answers the first choice and `n` the last.
    pub yes_no_keys: bool,
}

type Answered = Box<dyn FnOnce(usize, &mut App)>;
type Dismissed = Box<dyn FnOnce()>;

/// The dialog that is open, for the tests and for [`answer_open`].
struct Open(WeakEntity<ChoiceView>);
impl Global for Open {}

pub struct ChoiceView {
    spec: Spec,
    highlighted: Option<usize>,
    on_answer: Option<Answered>,
    on_dismiss: Option<Dismissed>,
    focus: FocusHandle,
    /// A row of lettered buttons (the terminal UI's `Confirm` box): no numbers, Left / Right / Tab move
    /// the focus, a letter answers.
    buttons: bool,
    /// The answers as a vertical list of numbered rows (the terminal UI's tag delete dialog): the
    /// pointer over a row selects it, a click answers it.
    list: bool,
}

impl Drop for ChoiceView {
    /// Closed by Escape, the close control or a click outside: the question was not answered.
    fn drop(&mut self) {
        if self.on_answer.take().is_some() {
            if let Some(dismissed) = self.on_dismiss.take() {
                dismissed();
            }
        }
    }
}

impl ChoiceView {
    fn answer(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix >= self.spec.choices.len() {
            return;
        }
        let Some(answered) = self.on_answer.take() else {
            return;
        };
        self.on_dismiss = None;
        window.close_dialog(cx);
        // After the dialog is gone, like the pickers: the answer may open another one.
        window.defer(cx, move |_, cx| answered(ix, cx));
    }

    fn step(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.spec.choices.len();
        if n == 0 {
            return;
        }
        self.highlighted = Some(match self.highlighted {
            Some(h) => h.saturating_add_signed(delta).min(n - 1),
            None if delta < 0 => n - 1,
            None => 0,
        });
        cx.notify();
    }

    /// Tab: the next button, wrapping round.
    fn wrap(&mut self, delta: isize, cx: &mut Context<Self>) {
        let n = self.spec.choices.len();
        if n == 0 {
            return;
        }
        let at = self.highlighted.unwrap_or(0) as isize;
        self.highlighted = Some((at + delta).rem_euclid(n as isize) as usize);
        cx.notify();
    }

    /// The focused answer (the buttons dialog starts on one).
    pub fn highlighted(&self) -> Option<usize> {
        self.highlighted
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let last = self.spec.choices.len().saturating_sub(1);
        match ks.key.as_str() {
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "k" if self.list => self.step(-1, cx),
            "j" if self.list => self.step(1, cx),
            "left" if self.buttons => self.step(-1, cx),
            "right" if self.buttons => self.step(1, cx),
            "tab" if self.buttons => self.wrap(if ks.modifiers.shift { -1 } else { 1 }, cx),
            "y" if self.spec.yes_no_keys => self.answer(0, window, cx),
            "n" if self.spec.yes_no_keys => self.answer(last, window, cx),
            k => {
                let mut letters = k.chars();
                if let (Some(c), None) = (letters.next(), letters.next()) {
                    let at = self
                        .spec
                        .choices
                        .iter()
                        .position(|ch| ch.key.is_some_and(|key| key.eq_ignore_ascii_case(&c)));
                    if let Some(ix) = at {
                        self.highlighted = Some(ix);
                        return self.answer(ix, window, cx);
                    }
                }
                if self.buttons {
                    return;
                }
                if let Some(d) = k.parse::<usize>().ok().filter(|d| *d >= 1) {
                    if d <= self.spec.choices.len() {
                        self.highlighted = Some(d - 1);
                        self.answer(d - 1, window, cx);
                    }
                }
            }
        }
    }

    pub fn spec(&self) -> &Spec {
        &self.spec
    }
}

impl Focusable for ChoiceView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for ChoiceView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let highlighted = self.highlighted;
        // The row the terminal UI selects first explains itself while nothing else is highlighted.
        let detail = self
            .spec
            .choices
            .get(highlighted.unwrap_or(0))
            .and_then(|c| c.detail.clone());
        let list = self.list;
        let buttons = self.spec.choices.iter().enumerate().map(|(ix, c)| {
            let me = me.clone();
            let hover_me = me.clone();
            let color = if c.destructive {
                skin.danger
            } else {
                skin.text
            };
            div()
                .id(("choice", ix))
                .debug_selector(|| format!("choice-{ix}"))
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .when(list, |d| d.w_full())
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if highlighted == Some(ix) {
                    skin.accent
                } else {
                    skin.border
                })
                .text_sm()
                .text_color(color)
                .cursor_pointer()
                .hover(|d| d.bg(skin.hover))
                .when(highlighted == Some(ix), |d| d.bg(skin.selection))
                .when(list, |d| {
                    d.on_hover(move |over, _, cx| {
                        if *over {
                            let _ = hover_me.update(cx, |this, cx| {
                                if this.highlighted != Some(ix) {
                                    this.highlighted = Some(ix);
                                    cx.notify();
                                }
                            });
                        }
                    })
                })
                .child(if self.buttons {
                    c.label.clone()
                } else if list {
                    format!("{}  {}", ix + 1, c.label)
                } else {
                    format!("{}. {}", ix + 1, c.label)
                })
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |this, cx| this.answer(ix, window, cx));
                })
        });
        v_flex()
            .key_context("GpChoice")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            // Tab is the framework's focus walk unless the view binds it: a row of lettered buttons moves
            // its focus with it, like the terminal UI's `Confirm`; the other dialogs keep the walk.
            .on_action(cx.listener(|this, _: &ChoiceNext, _, cx| {
                if this.buttons {
                    this.wrap(1, cx);
                } else {
                    cx.propagate();
                }
            }))
            .on_action(cx.listener(|this, _: &ChoicePrev, _, cx| {
                if this.buttons {
                    this.wrap(-1, cx);
                } else {
                    cx.propagate();
                }
            }))
            // The dialog binds Enter to its own "confirm"; here it answers the highlighted choice (and
            // nothing while none is highlighted).
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                if let Some(h) = this.highlighted {
                    this.answer(h, window, cx);
                }
            }))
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
            .child(
                v_flex()
                    .id("choice-lines")
                    .max_h(zpx(240.0))
                    .overflow_y_scroll()
                    .gap_1()
                    .text_sm()
                    .children(self.spec.lines.iter().map(|l| {
                        // A blank line keeps its height (the gap between paragraphs).
                        div()
                            .when(l.is_empty(), |d| d.min_h(zpx(16.0)))
                            .child(SharedString::from(l.clone()))
                    })),
            )
            .child(if list {
                v_flex().gap_1().children(buttons).into_any_element()
            } else {
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    .children(buttons)
                    .into_any_element()
            })
            .when_some(detail, |d, text| {
                d.child(div().text_xs().text_color(skin.muted).child(text))
            })
            .when(!self.spec.hint.is_empty(), |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(skin.muted)
                        .child(self.spec.hint.clone()),
                )
            })
    }
}

/// Opens the question. `on_answer` runs with the chosen index once the dialog is gone; `on_dismiss`
/// runs when it was closed without an answer (Escape, the close control, a click outside).
pub fn open(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    let highlighted = (spec.highlight_first && !spec.choices.is_empty()).then_some(0);
    open_with(
        window,
        cx,
        spec,
        highlighted,
        false,
        false,
        on_answer,
        on_dismiss,
    )
}

/// Opens a box of lettered buttons like the terminal UI's `Confirm`: the labels are shown as they are (they
/// carry their letter), Left / Right / Tab move the focus, Enter presses the focused button, a letter
/// answers, and the focus starts on `focused`.
pub fn open_buttons(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    focused: usize,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    open_with(
        window,
        cx,
        spec,
        Some(focused),
        true,
        false,
        on_answer,
        on_dismiss,
    )
}

/// Opens the answers as a vertical list of numbered rows like the terminal UI's tag delete dialog: the
/// row `selected` starts selected, the pointer over a row selects it, a click or Enter answers it, and
/// the selected row's detail shows under the list.
pub fn open_list(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    selected: usize,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    open_with(
        window,
        cx,
        spec,
        Some(selected),
        false,
        true,
        on_answer,
        on_dismiss,
    )
}

#[allow(clippy::too_many_arguments)]
fn open_with(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    highlighted: Option<usize>,
    buttons: bool,
    list: bool,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    let view = cx.new(|cx| ChoiceView {
        spec,
        highlighted,
        on_answer: Some(Box::new(on_answer)),
        on_dismiss: Some(Box::new(on_dismiss)),
        focus: cx.focus_handle(),
        buttons,
        list,
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(560.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    // The field focus follows once the dialog is drawn.
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
}

/// The open question, if any.
pub fn current(cx: &App) -> Option<Entity<ChoiceView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Whether a question is open: a choice dialog, or the AI's "What is sent" (its own view).
pub fn any_open(cx: &App) -> bool {
    #[cfg(feature = "ai")]
    if crate::ai::sent_view::current(cx).is_some() {
        return true;
    }
    current(cx).is_some()
}

/// Answers the open question with choice `ix` (what a click on it does); `false` when none is open. For
/// "What is sent" the answers are 0 Send, 1 Send with "Don't show again" ticked, 2 Cancel.
pub fn answer_open(ix: usize, window: &mut Window, cx: &mut App) -> bool {
    #[cfg(feature = "ai")]
    if let Some(view) = crate::ai::sent_view::current(cx) {
        view.update(cx, |v, cx| v.answer_index(ix, window, cx));
        return true;
    }
    match current(cx) {
        Some(view) => {
            view.update(cx, |v, cx| v.answer(ix, window, cx));
            true
        }
        None => false,
    }
}
