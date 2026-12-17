//! Question dialogs: a title, some lines, and the answers as a row of buttons (the terminal UI's
//! `dialog_kit::Confirm`), or as a list of numbered rows where the terminal UI has one (the tag delete
//! dialog). The discard confirmation and the sensitive-files question are both this view.
//!
//! Keyboard: Left / Right / Tab move between the buttons, Up / Down too, Enter answers the highlighted one
//! (the dialog's own "confirm" binding is taken over), a choice's letter answers it, `y` / `n` answer the
//! first / last when the dialog asks for it (a yes-or-no question), Escape, the close control and a click
//! outside dismiss it; digits answer only a numbered list. With `highlight_first` off no answer is
//! highlighted until an arrow key is pressed, so a stray Enter answers nothing (the sensitive-files rule of
//! the terminal UI).

use crate::commands::dialog_badges::NavSpot as _;
use crate::zoom::zpx;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::{h_flex, scroll::Scrollbar, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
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
    /// Drawn lit, filled with the accent: the terminal UI's `Confirm::primary` button (Discard of "Discard
    /// changes?"), whatever answer is highlighted.
    pub primary: bool,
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
            primary: false,
            key: None,
            detail: None,
        }
    }

    /// Drawn lit, on the accent (see [`Choice::primary`]).
    pub fn lit(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn destructive(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
            destructive: true,
            primary: false,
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

/// What a dialog's own letter key runs (the AI popup's copy key).
type SideKeyRun = std::rc::Rc<dyn Fn(&mut App)>;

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
    /// The body past its first line is a list that shows `rows` rows at once and scrolls (the terminal UI's
    /// conflict popup): Up / Down / PageUp / PageDown / Home / End and the wheel move it, a scrollbar rides
    /// its right edge.
    scrolling: Option<Scrolling>,
    /// A letter that acts without answering (the AI result's `c` copies and the popup stays open).
    side_key: Option<(char, SideKeyRun)>,
    /// A read-only text with no answers (the terminal UI's AI result popup): the whole body scrolls with
    /// Up / Down / `j` / `k` / PageUp / PageDown / Space / Home / End and the wheel, Enter / `q` / Escape
    /// close it, the hint sits at the bottom right.
    reader: Option<gpui_kit::ScrollHandle>,
    /// The reader's text is a failure, drawn in the danger colour (the terminal UI's `PopupBody::Error`).
    reader_error: bool,
    /// Findings listed in a frame of their own under the lines: a name, then why on its own line in the
    /// warning colour (the terminal UI's sensitive-files pane).
    findings: Vec<(String, Vec<String>)>,
    /// An answer drawn as a button above the numbered rows and left out of their numbers, Up / Down and
    /// the digits (the terminal UI's "Show in file [S]"); its letter and a click answer it.
    lead: Option<usize>,
}

/// The scrolling body of a dialog (see [`ChoiceView::scrolling`]).
struct Scrolling {
    rows: usize,
    handle: gpui_kit::ScrollHandle,
}

/// The height of one row of a scrolling body.
const ROW_H: f32 = 20.0;

impl Scrolling {
    /// The first row shown, from the scroll offset.
    fn top(&self) -> usize {
        ((-self.handle.offset().y.as_f32()) / zpx(ROW_H).as_f32())
            .round()
            .max(0.0) as usize
    }

    /// Moves the list by `delta` rows (the whole list for a huge one), clamped to its ends.
    fn scroll_by(&self, delta: isize) {
        let row = zpx(ROW_H).as_f32();
        let max = self.handle.max_offset().y.as_f32();
        let at = (self.top() as isize).saturating_add(delta).max(0) as f32 * row;
        self.handle.set_offset(gpui_kit::point(
            gpui_kit::px(0.0),
            -gpui_kit::px(at.min(max)),
        ));
    }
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
        let rows = self.numbered();
        let n = rows.len();
        if n == 0 {
            return;
        }
        let at = self
            .highlighted
            .and_then(|h| rows.iter().position(|r| *r == h));
        let next = match at {
            Some(h) => h.saturating_add_signed(delta).min(n - 1),
            None if delta < 0 => n - 1,
            None => 0,
        };
        self.highlighted = Some(rows[next]);
        cx.notify();
    }

    /// The findings listed in the frame (tests).
    pub fn findings(&self) -> &[(String, Vec<String>)] {
        &self.findings
    }

    /// Whether the reader shows a failure in the danger colour (tests).
    pub fn reader_error(&self) -> bool {
        self.reader_error
    }

    /// The answers that are numbered rows, in order (all but the [`ChoiceView::lead`] button).
    fn numbered(&self) -> Vec<usize> {
        (0..self.spec.choices.len())
            .filter(|ix| Some(*ix) != self.lead)
            .collect()
    }

    /// Lists `findings` in a frame under the lines and draws answer `lead` as a button above the numbered
    /// rows (the terminal UI's sensitive-files question).
    pub fn set_findings(
        &mut self,
        findings: Vec<(String, Vec<String>)>,
        lead: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.findings = findings;
        self.lead = lead;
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

    /// `key` runs `act` and leaves the dialog open (the terminal UI's AI result popup: `c` copies).
    pub fn set_side_key(&mut self, key: char, act: impl Fn(&mut App) + 'static) {
        self.side_key = Some((key, std::rc::Rc::new(act)));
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
        if let Some((key, act)) = self.side_key.clone() {
            let mut letters = ks.key.chars();
            if letters.next() == Some(key) && letters.next().is_none() {
                return act(cx);
            }
        }
        if let Some(handle) = &self.reader {
            // The terminal UI's `AiPopup::on_key`: one row, a page, the ends; Enter and `q` close.
            let row = zpx(ROW_H).as_f32();
            let page = (handle.bounds().size.height.as_f32() - row).max(row);
            let by = match ks.key.as_str() {
                "up" | "k" => Some(-row),
                "down" | "j" => Some(row),
                "pageup" => Some(-page),
                "pagedown" | "space" => Some(page),
                "home" => Some(f32::MIN / 4.0),
                "end" => Some(f32::MAX / 4.0),
                "enter" | "q" => {
                    window.close_dialog(cx);
                    return;
                }
                _ => None,
            };
            if let Some(by) = by {
                let max = handle.max_offset().y.as_f32();
                let at = (-handle.offset().y.as_f32() + by).clamp(0.0, max);
                handle.set_offset(gpui_kit::point(gpui_kit::px(0.0), -gpui_kit::px(at)));
                cx.notify();
            }
            return;
        }
        let last = self.spec.choices.len().saturating_sub(1);
        if let Some(sc) = &self.scrolling {
            let page = sc.rows as isize;
            let moved = match ks.key.as_str() {
                "up" => Some(-1),
                "down" => Some(1),
                "pageup" => Some(-page),
                "pagedown" => Some(page),
                "home" => Some(isize::MIN / 2),
                "end" => Some(isize::MAX / 2),
                _ => None,
            };
            if let Some(delta) = moved {
                sc.scroll_by(delta);
                return cx.notify();
            }
        }
        match ks.key.as_str() {
            "up" => self.step(-1, cx),
            "down" => self.step(1, cx),
            "k" if self.list && !self.buttons => self.step(-1, cx),
            "j" if self.list && !self.buttons => self.step(1, cx),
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
                    if let Some(ix) = self.numbered().get(d - 1).copied() {
                        self.highlighted = Some(ix);
                        self.answer(ix, window, cx);
                    }
                }
            }
        }
    }

    pub fn spec(&self) -> &Spec {
        &self.spec
    }

    /// The answers are a row of buttons with no numbers (the terminal UI's `Confirm`).
    pub fn is_buttons(&self) -> bool {
        self.buttons
    }

    /// The answers are replaced while the dialog is open (an "Open with" list whose lookup landed after it
    /// opened fills itself in), `highlighted` the one focused now.
    pub fn set_choices(
        &mut self,
        choices: Vec<Choice>,
        highlighted: Option<usize>,
        cx: &mut Context<Self>,
    ) {
        self.spec.choices = choices;
        self.highlighted = highlighted;
        cx.notify();
    }

    /// The first row of a scrolling body that is shown (tests).
    pub fn scroll_top(&self) -> Option<usize> {
        self.scrolling.as_ref().map(Scrolling::top)
    }
}

impl ChoiceView {
    /// The body: the lines (a scroll region of their own when tall), or, for a scrolling dialog, its first
    /// line, then the list of rows with the scrollbar on its right edge.
    fn body(&self, skin: &Skin) -> AnyElement {
        let line = |l: &String| {
            // A blank line keeps its height (the gap between paragraphs).
            div()
                .when(l.is_empty(), |d| d.min_h(zpx(16.0)))
                .child(SharedString::from(l.clone()))
        };
        if let Some(handle) = &self.reader {
            return div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    v_flex()
                        .id("choice-lines")
                        .debug_selector(|| "choice-reader".to_string())
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(handle)
                        .text_sm()
                        .when(self.reader_error, |d| d.text_color(skin.danger))
                        .children(self.spec.lines.iter().map(line)),
                )
                .child(Scrollbar::vertical(handle))
                .into_any_element();
        }
        let Some(sc) = &self.scrolling else {
            return v_flex()
                .id("choice-lines")
                .max_h(zpx(240.0))
                .overflow_y_scroll()
                .gap_1()
                .text_sm()
                .children(self.spec.lines.iter().map(line))
                .into_any_element();
        };
        let (head, rows) = match self.spec.lines.split_first() {
            Some((head, rows)) => (Some(head), rows),
            None => (None, &[][..]),
        };
        let shown = rows.len().min(sc.rows);
        let top = sc.top();
        let more_below = rows.len() > top + shown;
        v_flex()
            .gap_1()
            .text_sm()
            .children(head.map(line))
            .child(
                div()
                    .relative()
                    .debug_selector(|| "choice-rows".to_string())
                    .h(zpx(ROW_H) * shown as f32)
                    .child(
                        v_flex()
                            .id("choice-lines")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&sc.handle)
                            .text_color(skin.warning)
                            .children(rows.iter().enumerate().map(|(i, l)| {
                                // The last visible row says more follow, so a long list is not mistaken for a
                                // short one.
                                let text = if more_below && i + 1 == top + shown {
                                    format!("{l}  ...")
                                } else {
                                    l.clone()
                                };
                                let marked = more_below && i + 1 == top + shown;
                                div()
                                    .debug_selector(move || {
                                        if marked {
                                            "choice-more".to_string()
                                        } else {
                                            format!("choice-row-{i}")
                                        }
                                    })
                                    .h(zpx(ROW_H))
                                    .flex_none()
                                    .whitespace_nowrap()
                                    .overflow_hidden()
                                    .text_ellipsis()
                                    .child(SharedString::from(text))
                            })),
                    )
                    .child(Scrollbar::vertical(&sc.handle)),
            )
            .into_any_element()
    }
}

impl ChoiceView {
    /// The findings' frame: each name, then its reason indented on its own line in the warning colour.
    fn findings_frame(&self, skin: &Skin) -> AnyElement {
        v_flex()
            .id("choice-findings")
            .debug_selector(|| "choice-findings".to_string())
            .min_h(zpx(72.0))
            .max_h(zpx(200.0))
            .overflow_y_scroll()
            .px_3()
            .py_2()
            .rounded(zpx(4.0))
            .border_1()
            .border_color(skin.muted)
            .text_sm()
            .children(self.findings.iter().enumerate().map(|(i, (name, why))| {
                v_flex()
                    .child(
                        div()
                            .debug_selector(move || format!("choice-finding-{i}"))
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .text_color(skin.text)
                            .child(SharedString::from(name.clone())),
                    )
                    .children(why.iter().enumerate().map(move |(j, w)| {
                        div()
                            .debug_selector(move || format!("choice-finding-why-{i}-{j}"))
                            .ml(zpx(16.0))
                            .text_color(skin.warning)
                            .child(SharedString::from(w.clone()))
                    }))
            }))
            .into_any_element()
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
        let lead = self.lead;
        let numbered = self.numbered();
        let mut lead_button = None;
        let buttons = self.spec.choices.iter().enumerate().map(|(ix, c)| {
            let is_lead = lead == Some(ix);
            let number = numbered.iter().position(|r| *r == ix).unwrap_or(ix) + 1;
            let me = me.clone();
            let hover_me = me.clone();
            let lit = c.primary;
            let focused = highlighted == Some(ix);
            // A box of buttons draws them as the terminal UI's `dialog_kit::button`: a filled grey cell,
            // lighter (and bold) when focused or under the pointer, the lit answer on the accent and a
            // destructive one on the confirmation's danger fill (the terminal's `InputMode::Confirm`), no
            // frame. The numbered list keeps its rows.
            let filled = self.buttons;
            let (fill, fill_fg) = if lit {
                (skin.accent, skin.on_accent)
            } else if c.destructive {
                (skin.confirm_danger, skin.on_button)
            } else {
                (skin.button, skin.on_button)
            };
            let lifted = if lit || c.destructive {
                fill.blend(fill_fg.opacity(0.12))
            } else {
                skin.button_hover
            };
            let color = if filled {
                fill_fg
            } else if lit {
                skin.on_accent
            } else if c.destructive {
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
                .when(list && !is_lead, |d| d.w_full())
                .rounded(zpx(3.0))
                .when(!filled, |d| {
                    d.border_1()
                        .border_color(if focused { skin.accent } else { skin.border })
                        .hover(move |d| d.bg(if lit { skin.accent } else { skin.hover }))
                        .when(focused, |d| d.bg(skin.selection))
                })
                .when(filled, |d| {
                    d.bg(if focused { lifted } else { fill })
                        .hover(move |d| d.bg(lifted))
                        .when(focused || lit || c.destructive, |d| {
                            d.font_weight(gpui_kit::FontWeight::BOLD)
                        })
                })
                .text_sm()
                .text_color(color)
                .cursor_pointer()
                .when(lit && !filled, |d| d.bg(skin.accent))
                .when(list && !is_lead, |d| {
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
                .child(if self.buttons || is_lead {
                    c.label.clone()
                } else if list {
                    format!("{number}  {}", c.label)
                } else {
                    format!("{number}. {}", c.label)
                })
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |this, cx| this.answer(ix, window, cx));
                })
                .nav_spot()
        });
        let buttons: Vec<_> = buttons
            .enumerate()
            .filter_map(|(ix, b)| {
                if lead == Some(ix) {
                    lead_button = Some(b);
                    None
                } else {
                    Some(b)
                }
            })
            .collect();
        v_flex()
            .debug_selector(|| "choice-view".to_string())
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
                // A reader has no answers: Enter closes it (the terminal's `AiPopup::on_key`). The
                // action takes Enter before the key handler sees it.
                if this.reader.is_some() {
                    window.close_dialog(cx);
                } else if let Some(h) = this.highlighted {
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
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(self.spec.title.clone()),
            )
            .child(self.body(&skin))
            .when(!self.findings.is_empty(), |d| {
                d.child(self.findings_frame(&skin))
            })
            .when_some(lead_button, |d, b| d.child(h_flex().child(b)))
            .child(if list {
                v_flex().gap_1().children(buttons).into_any_element()
            } else {
                h_flex()
                    .gap_2()
                    .flex_wrap()
                    // A row of buttons sits in the middle of the box, as the terminal UI's `Confirm`.
                    .when(self.buttons, |d| d.justify_center())
                    .children(buttons)
                    .into_any_element()
            })
            .when_some(detail, |d, text| {
                d.child(div().text_xs().text_color(skin.muted).child(text))
            })
            .when(!self.spec.hint.is_empty(), |d| {
                d.child(
                    div()
                        .when(self.reader.is_some(), |d| {
                            d.flex().justify_end().text_color(skin.accent)
                        })
                        .when(self.reader.is_none(), |d| d.text_color(skin.muted))
                        .text_xs()
                        .child(self.spec.hint.clone()),
                )
            })
            .when(self.reader.is_some(), |d| d.size_full())
    }
}

/// The terminal's `DiscardGuard` question of a composer holding typed text: "Discard changes?" with Keep
/// editing as the highlighted (safe) answer and Discard lit on the accent, as the terminal's. `on_discard` runs with the
/// window once the question is gone and only on Discard; any other way out leaves the text alone.
pub fn ask_discard(
    window: &mut Window,
    cx: &mut App,
    on_discard: impl FnOnce(&mut Window, &mut App) + 'static,
) {
    let spec = Spec {
        title: gitpoulpi_i18n::msg::md_editor::DISCARD_TITLE
            .get()
            .to_string(),
        lines: vec![gitpoulpi_i18n::msg::md_editor::DISCARD_BODY
            .get()
            .to_string()],
        choices: vec![
            Choice::new(gitpoulpi_i18n::msg::discard_changes::KEEP.get().to_string()),
            Choice::new(
                gitpoulpi_i18n::msg::discard_changes::DISCARD
                    .get()
                    .to_string(),
            )
            .lit(),
        ],
        hint: gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT
            .get()
            .to_string(),
        highlight_first: true,
        yes_no_keys: false,
    };
    let handle = window.window_handle();
    open(
        window,
        cx,
        spec,
        move |ix, cx| {
            if ix == 1 {
                // After the answer's own update is over: the window cannot be entered inside it.
                cx.defer(move |cx| {
                    let _ = handle.update(cx, |_, window, cx| on_discard(window, cx));
                });
            }
        },
        || {},
    );
}

/// An `on_dismiss` that needs the application: the dismissal is reported from the dialog's drop, where no
/// context is at hand, so `run` is handed to the foreground executor and runs with the app right after.
pub fn dismissed_with(cx: &App, run: impl FnOnce(&mut App) + 'static) -> impl FnOnce() + 'static {
    let acx = cx.to_async();
    move || {
        acx.spawn(async move |acx: &mut gpui_kit::AsyncApp| {
            acx.update(run);
        })
        .detach();
    }
}

/// Opens the question as the terminal UI's `dialog_kit::Confirm`: the title, the lines, then a row of
/// buttons centred in a box centred in the window, no numbers; Left / Right / Tab move the focus, Enter
/// presses the focused button, a choice's own letter answers it, Esc / the cross / a click outside dismiss.
/// The generic key line ("Enter: confirm, Esc: cancel") is not drawn: the terminal UI's box has none.
/// `on_answer` runs with the chosen index once the dialog is gone; `on_dismiss` runs when it was closed
/// without an answer.
pub fn open(
    window: &mut Window,
    cx: &mut App,
    mut spec: Spec,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    let highlighted = (spec.highlight_first && !spec.choices.is_empty()).then_some(0);
    if spec.hint == gitpoulpi_i18n::msg::diff_actions::CONFIRM_HINT.get() {
        spec.hint.clear();
    }
    open_with(
        window,
        cx,
        spec,
        highlighted,
        true,
        false,
        on_answer,
        on_dismiss,
    )
}

/// A read-only text under `title` with no answers, as the terminal UI's AI result popup (`ai_ui.rs`
/// `AiPopup::render`): a box of 70% by 80% of the window, centred, the text scrolling inside, `hint` at
/// the bottom right; Escape, Enter, `q`, the close control and a click outside close it.
pub fn open_reader(window: &mut Window, cx: &mut App, title: String, text: &str, hint: String) {
    open_reader_as(window, cx, title, text, hint, false)
}

/// [`open_reader`] for a failure: the text in the danger colour (the terminal UI's AI popup when the
/// request failed).
pub fn open_reader_error(window: &mut Window, cx: &mut App, title: String, text: &str) {
    open_reader_as(window, cx, title, text, String::new(), true)
}

fn open_reader_as(
    window: &mut Window,
    cx: &mut App,
    title: String,
    text: &str,
    hint: String,
    reader_error: bool,
) {
    let spec = Spec {
        title,
        lines: text.lines().map(str::to_string).collect(),
        choices: Vec::new(),
        hint,
        highlight_first: false,
        yes_no_keys: false,
    };
    let view = cx.new(|cx| ChoiceView {
        spec,
        highlighted: None,
        on_answer: Some(Box::new(|_, _| {})),
        on_dismiss: Some(Box::new(|| {})),
        focus: cx.focus_handle(),
        buttons: false,
        list: false,
        scrolling: None,
        side_key: None,
        reader: Some(gpui_kit::ScrollHandle::new()),
        reader_error,
        findings: Vec::new(),
        lead: None,
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    let size = window.viewport_size();
    let (w, h) = (size.width * 0.7, size.height * 0.8);
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        // Enter closes it wherever the keyboard is inside (the dialog's own Confirm).
        let dialog = dialog
            .close_button(true)
            .overlay_closable(true)
            .on_ok(|_, _, _| true)
            .centered()
            .w(w)
            .h(h)
            .p_0();
        crate::movable::attach(
            dialog,
            // A text to read: resizable (the frame's grips, never under 50 x 12 cells).
            crate::movable::Frame::resizable("ai_popup", 50, 12).centered(),
            view,
            window,
            cx,
        )
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
}

/// The terminal UI's confirmation box (`InputMode::Confirm`): titled "Confirm", the prompt, then the
/// button named by `word` (the shared `ConfirmWord`, the same verb as the terminal UI's for the same
/// action) and Cancel, centred in the window. `y` or Enter confirms, `n`, Esc or a click outside cancels,
/// Left / Right / Tab move between the two buttons; no numbers. Cancelled, the status line says so, as the
/// terminal UI's. `destructive`: the confirming button is the red one. `on_yes` runs once the box is gone, and only on the confirming answer.
pub fn confirm(
    window: &mut Window,
    cx: &mut App,
    prompt: impl Into<String>,
    word: gitpoulpi_app::confirm_word::ConfirmWord,
    destructive: bool,
    on_yes: impl FnOnce(&mut App) + 'static,
) {
    let yes = if destructive {
        Choice::destructive(word.get())
    } else {
        Choice::new(word.get())
    };
    let spec = Spec {
        title: gitpoulpi_i18n::msg::overlays::CONFIRM_TITLE
            .get()
            .to_string(),
        lines: vec![prompt.into()],
        choices: vec![yes, Choice::new(gitpoulpi_i18n::msg::dialog::CANCEL.get())],
        hint: String::new(),
        highlight_first: true,
        yes_no_keys: true,
    };
    open_buttons(
        window,
        cx,
        spec,
        0,
        move |ix, cx| {
            if ix == 0 {
                on_yes(cx);
            } else {
                crate::commands::status::set(cx, gitpoulpi_i18n::msg::input::CANCELED.get());
            }
        },
        dismissed_with(cx, |cx| {
            crate::commands::status::set(cx, gitpoulpi_i18n::msg::input::CANCELED.get())
        }),
    );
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

/// [`open_buttons`] for a long body: the first line of the spec stays, the rest is a list of `rows` rows
/// that scrolls (keys, wheel, scrollbar), as the terminal UI's conflict popup does.
#[allow(clippy::too_many_arguments)]
pub fn open_buttons_scrolling(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    focused: usize,
    rows: usize,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    let scrolling = Some(Scrolling {
        rows,
        handle: gpui_kit::ScrollHandle::new(),
    });
    open_inner(
        window,
        cx,
        spec,
        Some(focused),
        true,
        false,
        scrolling,
        on_answer,
        on_dismiss,
    )
}

/// Opens a column of lettered buttons like the terminal UI's stacked `Confirm` (the guide dialogs: "Edit a
/// commit of another branch"): the labels are shown as they are (they carry their key, `(1)`, `(R)`), Up /
/// Down / Tab move the focus, Enter presses the focused one, a choice's key answers it, no numbers are
/// added; the focus starts on `focused`.
pub fn open_stacked(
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
        true,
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

/// [`open_list`] with no row selected: Enter answers nothing until Up / Down chose one (the terminal UI's
/// sensitive-files question, `stage_guard_dialog.rs`).
pub fn open_list_unselected(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    open_with(window, cx, spec, None, false, true, on_answer, on_dismiss)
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
    open_inner(
        window,
        cx,
        spec,
        highlighted,
        buttons,
        list,
        None,
        on_answer,
        on_dismiss,
    )
}

#[allow(clippy::too_many_arguments)]
fn open_inner(
    window: &mut Window,
    cx: &mut App,
    spec: Spec,
    highlighted: Option<usize>,
    buttons: bool,
    list: bool,
    scrolling: Option<Scrolling>,
    on_answer: impl FnOnce(usize, &mut App) + 'static,
    on_dismiss: impl FnOnce() + 'static,
) {
    let scrolling_open = scrolling.is_some();
    let view = cx.new(|cx| ChoiceView {
        spec,
        highlighted,
        on_answer: Some(Box::new(on_answer)),
        on_dismiss: Some(Box::new(on_dismiss)),
        focus: cx.focus_handle(),
        buttons,
        list,
        scrolling,
        side_key: None,
        reader: None,
        reader_error: false,
        findings: Vec::new(),
        lead: None,
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    // The terminal UI's windows of these dialogs: the conflict popup, the tag delete list and the confirmations.
    let id = if scrolling_open {
        "conflict_popup"
    } else if list {
        "tag_delete"
    } else {
        "confirm"
    };
    // A box of buttons is centred in the window, as the terminal UI's `Confirm` (`dialog_kit::centered`).
    let frame = if buttons {
        crate::movable::Frame::movable(id).centered()
    } else {
        crate::movable::Frame::movable(id)
    };
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        let dialog = dialog
            .close_button(true)
            .overlay_closable(true)
            .when(buttons, |d| d.centered())
            .w(zpx(560.0))
            .p_0();
        crate::movable::attach(dialog, frame, view, window, cx)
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
        // A searchable list (the "which file?" picker of a rule) is answered by its row: Down to it, Enter.
        None => match crate::commands::picker::current(cx) {
            Some(picker) => {
                picker.update(cx, |p, cx| {
                    p.step(ix as isize, cx);
                    p.confirm(window, cx);
                });
                true
            }
            None => false,
        },
    }
}
