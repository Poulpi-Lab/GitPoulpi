//! "Interactively rebase from here...": the popup that builds an interactive-rebase plan and submits it in
//! one shot (`Action::RebaseInteractive`, one undo entry).
//!
//! The rows, what a Pick / Reword / Squash / Fixup / Drop / Edit does to them, the move, the autosquash
//! preview and Reset are `gitpoulpi_link::rebase_plan::RebasePlan`'s, shared with the terminal UI; this file
//! is the popup around it (rows with a drag handle, the action list, the message editor of a Reword row, the
//! footer) and its keys. Rows are shown newest first. Every key is a `rebase.*` registry action run through
//! the dispatcher (`commands::history_ops`); the arrows, Space, Enter and Esc are the popup's own.

use crate::zoom::zpx;
use gitpoulpi_app::keymap::chord::{Key, KeyChord};
use gitpoulpi_app::keymap::{self, Action as Bind, Ctx};
use gitpoulpi_core::domain::{Oid, RebaseAction};
use gitpoulpi_i18n::msg::{self, rebase_ui as t};
use gitpoulpi_link::rebase_plan::{RebasePlan, RebaseRow};
use gpui_kit::component::{checkbox::Checkbox, h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};

use super::facts::short;
use super::message::{FieldNews, MessageFields};
use crate::commands::status;
use crate::daemon::Shared;
use crate::theme::Skin;
use gitpoulpi_link::rebase_seed::{self, RebaseSeed};

/// The key context of the popup.
pub const CONTEXT: &str = "GpRebase";

struct Open(WeakEntity<RebaseView>);
impl Global for Open {}

/// What a `rebase.*` key does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RebaseCmd {
    /// Set the selected row's action.
    Set(RebaseAction),
    Autosquash,
    Start,
    Reset,
    Split,
    MoveUp,
    MoveDown,
}

/// What a row being dragged carries.
#[derive(Clone)]
struct DragRow {
    from: usize,
    label: SharedString,
}

struct Ghost(SharedString);

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        div()
            .px_2()
            .py_1()
            .rounded(zpx(3.0))
            .bg(skin.selection)
            .border_1()
            .border_color(skin.accent)
            .text_sm()
            .text_color(skin.text)
            .child(self.0.clone())
    }
}

/// The Reword row's message editor, open over the list.
struct Editing {
    fields: MessageFields,
    _subs: Vec<Subscription>,
}

pub struct RebaseView {
    plan: RebasePlan,
    upstream: Option<Oid>,
    onto: Option<Oid>,
    /// The branch the plan rewrites (what the header names).
    title: String,
    onto_label: Option<String>,
    /// A branch to check out first (a branch dropped on another): the plan is replayed there.
    checkout: Option<String>,
    editing: Option<Editing>,
    /// The row whose action list is open, and the highlighted choice.
    dropdown: Option<(usize, usize)>,
    /// "split..." was pressed once on an edited plan: the second press leaves for the editor.
    split_armed: Option<Oid>,
    backend: Shared,
    focus: FocusHandle,
}

impl RebaseView {
    fn new(backend: Shared, seed: RebaseSeed, cx: &mut Context<Self>) -> Self {
        Self {
            plan: RebasePlan::new(seed.rows),
            upstream: seed.upstream,
            onto: seed.onto,
            checkout: seed.checkout,
            title: seed.title,
            onto_label: seed.onto_label,
            editing: None,
            dropdown: None,
            split_armed: None,
            backend,
            focus: cx.focus_handle(),
        }
    }

    // ---- reading (render and tests) ------------------------------------------------------------------

    /// The rows as drawn, newest first (the autosquash preview included).
    pub fn rows(&self) -> Vec<RebaseRow> {
        self.plan.display_rows()
    }

    pub fn cursor(&self) -> usize {
        self.plan.cursor
    }

    pub fn autosquash(&self) -> bool {
        self.plan.autosquash
    }

    pub fn error(&self) -> Option<&str> {
        self.plan.error.as_deref()
    }

    pub fn is_edited(&self) -> bool {
        self.plan.is_edited()
    }

    pub fn is_editing_message(&self) -> bool {
        self.editing.is_some()
    }

    pub fn dropdown_open(&self) -> bool {
        self.dropdown.is_some()
    }

    /// Whether rows offer "split...": a rebase of the checked-out branch.
    pub fn can_split(&self) -> bool {
        !self.plan.cherry_pick && self.checkout.is_none() && self.upstream.is_some()
    }

    // ---- the plan ------------------------------------------------------------------------------------

    fn select(&mut self, ix: usize, cx: &mut Context<Self>) {
        self.plan.materialize();
        if ix < self.plan.rows.len() {
            self.plan.cursor = ix;
        }
        self.disarm_split();
        cx.notify();
    }

    fn disarm_split(&mut self) {
        if self.split_armed.take().is_some() {
            self.plan.error = None;
        }
    }

    /// Sets the selected row's action; Reword asks for the new message at once.
    pub fn set_action(
        &mut self,
        action: RebaseAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.disarm_split();
        self.dropdown = None;
        self.plan.materialize();
        if self.plan.rows.is_empty() {
            return;
        }
        // Choosing Reword on a row that already is one reopens its editor.
        let again = action == RebaseAction::Reword
            && self.plan.rows[self.plan.cursor].action == RebaseAction::Reword;
        if again || (self.plan.apply_action(action) && action == RebaseAction::Reword) {
            self.open_reword(window, cx);
        }
        cx.notify();
    }

    /// Picks `action` for row `ix` (a click on a choice of its list).
    pub fn choose(
        &mut self,
        ix: usize,
        action: RebaseAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.plan.materialize();
        if ix < self.plan.rows.len() {
            self.plan.cursor = ix;
        }
        self.set_action(action, window, cx);
    }

    pub fn move_row(&mut self, delta: isize, cx: &mut Context<Self>) {
        self.disarm_split();
        self.dropdown = None;
        self.plan.move_row(delta);
        cx.notify();
    }

    /// A row dropped on another (the mouse's drag): the keyboard twin is `rebase.move_up` / `move_down`.
    pub fn move_row_to(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        self.disarm_split();
        self.dropdown = None;
        self.plan.materialize();
        self.plan.move_row_to(from, to);
        cx.notify();
    }

    pub fn toggle_autosquash(&mut self, cx: &mut Context<Self>) {
        self.disarm_split();
        self.plan.autosquash = !self.plan.autosquash;
        cx.notify();
    }

    pub fn reset(&mut self, cx: &mut Context<Self>) {
        self.plan.reset();
        self.editing = None;
        self.dropdown = None;
        self.split_armed = None;
        cx.notify();
    }

    // ---- the Reword row's message --------------------------------------------------------------------

    fn open_reword(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.plan.materialize();
        let Some(row) = self.plan.rows.get(self.plan.cursor) else {
            return;
        };
        if row.action != RebaseAction::Reword {
            return;
        }
        let message = row
            .new_message
            .clone()
            .unwrap_or_else(|| row.base_message().to_string());
        let (fields, subs) = MessageFields::new(
            &message,
            window,
            cx,
            |this: &mut RebaseView, news, window, cx| {
                if news == FieldNews::SummaryEnter {
                    if let Some(e) = &this.editing {
                        e.fields.focus_description(window, cx);
                    }
                } else if news == FieldNews::Apply {
                    this.finish_reword(window, cx);
                }
            },
        );
        fields.focus_summary(window, cx);
        self.editing = Some(Editing {
            fields,
            _subs: subs,
        });
        cx.notify();
    }

    /// Takes the typed message into the plan row.
    pub fn finish_reword(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = self.editing.take() else {
            return;
        };
        let text = editing.fields.text(cx);
        if gitpoulpi_core::domain::normalize_reword_message(&text).is_none() {
            self.plan.error = Some(msg::reword_ui::ERR_EMPTY.get().into());
            self.editing = Some(editing);
            return cx.notify();
        }
        self.plan.error = None;
        self.plan.set_new_message(text);
        self.focus.focus(window, cx);
        cx.notify();
    }

    /// Leaves the message editor without taking the text.
    pub fn cancel_reword(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            self.focus.focus(window, cx);
            cx.notify();
        }
    }

    /// Types `message` into the open message editor (tests).
    pub fn type_message(&mut self, message: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(e) = &self.editing {
            e.fields.set(message, window, cx);
        }
    }

    // ---- start, split --------------------------------------------------------------------------------

    /// Start: sends the plan as one action and closes.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.plan.rows.is_empty() {
            self.plan.error = Some(t::ERR_NOTHING.get().into());
            return cx.notify();
        }
        let action = self
            .plan
            .action(self.upstream, self.onto, self.checkout.as_deref());
        self.backend.submit(action);
        window.close_dialog(cx);
        status::set(cx, msg::input::RUNNING_PLAN.get());
    }

    /// "split..." on the selected row: leaves for the split editor. On a plan with edits the first press
    /// only says they would be lost.
    pub fn request_split(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(upstream) = self.upstream.filter(|_| self.can_split()) else {
            return;
        };
        let display = self.plan.display_rows();
        let Some(row) = display.get(self.plan.cursor) else {
            return;
        };
        if row.action == RebaseAction::Drop {
            return;
        }
        let commit = row.commit;
        if self.plan.is_edited() && self.split_armed != Some(commit) {
            self.split_armed = Some(commit);
            self.plan.error = Some(t::SPLIT_CONFIRM.get().into());
            return cx.notify();
        }
        window.close_dialog(cx);
        window.defer(cx, move |window, cx| {
            super::split::open_from_rebase(commit, upstream, window, cx);
        });
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        window.close_dialog(cx);
        status::set(cx, msg::input::CANCELED.get());
    }

    // ---- keys ------------------------------------------------------------------------------------------

    fn open_dropdown(&mut self, cx: &mut Context<Self>) {
        self.plan.materialize();
        let ix = self.plan.cursor;
        let Some(row) = self.plan.rows.get(ix) else {
            return;
        };
        let at = self
            .plan
            .choices()
            .iter()
            .position(|a| *a == row.action)
            .unwrap_or(0);
        self.dropdown = Some((ix, at));
        cx.notify();
    }

    /// The popup's own keys: the arrows, Space, Enter and Esc. `true` when the key was used.
    fn own_key(&mut self, chord: KeyChord, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let plain = !chord.mods.ctrl && !chord.mods.alt && !chord.mods.shift;
        if self.editing.is_some() {
            if chord.key == Key::Esc && plain {
                self.cancel_reword(window, cx);
                return true;
            }
            // Ctrl+S / Ctrl+Enter take the typed message into the row, as in the Reword popup.
            if keymap::current().action_exact(Ctx::Reword, chord) == Some(Bind::RewordApply) {
                self.finish_reword(window, cx);
                return true;
            }
            return false;
        }
        if let Some((row, at)) = self.dropdown {
            let n = self.plan.choices().len();
            match chord.key {
                Key::Esc if plain => {
                    self.dropdown = None;
                    cx.notify();
                    return true;
                }
                Key::Up if plain => {
                    self.dropdown = Some((row, at.saturating_sub(1)));
                    cx.notify();
                    return true;
                }
                Key::Down if plain => {
                    self.dropdown = Some((row, (at + 1).min(n - 1)));
                    cx.notify();
                    return true;
                }
                Key::Enter | Key::Space if !chord.mods.ctrl => {
                    let action = self.plan.choices()[at.min(n - 1)];
                    self.choose(row, action, window, cx);
                    return true;
                }
                _ => {
                    self.dropdown = None;
                    cx.notify();
                }
            }
        }
        match chord.key {
            Key::Esc if plain => {
                self.cancel(window, cx);
                true
            }
            Key::Up if plain => {
                let to = self.plan.cursor.saturating_sub(1);
                self.select(to, cx);
                true
            }
            Key::Down if plain => {
                let to = self.plan.cursor + 1;
                self.select(to, cx);
                true
            }
            Key::Space if plain => {
                self.open_dropdown(cx);
                true
            }
            // The keyboard twin of double-clicking a row: reword it.
            Key::Enter if plain => {
                let ix = self.plan.cursor;
                self.choose(ix, RebaseAction::Reword, window, cx);
                true
            }
            _ => false,
        }
    }

    /// Runs a `rebase.*` command.
    pub fn run(&mut self, cmd: RebaseCmd, window: &mut Window, cx: &mut Context<Self>) {
        if self.editing.is_some() {
            return;
        }
        match cmd {
            RebaseCmd::Set(action) => self.set_action(action, window, cx),
            RebaseCmd::Autosquash => self.toggle_autosquash(cx),
            RebaseCmd::Start => self.start(window, cx),
            RebaseCmd::Reset => self.reset(cx),
            RebaseCmd::Split => self.request_split(window, cx),
            RebaseCmd::MoveUp => self.move_row(-1, cx),
            RebaseCmd::MoveDown => self.move_row(1, cx),
        }
    }

    // ---- painting --------------------------------------------------------------------------------------

    fn action_label(action: RebaseAction) -> &'static str {
        match action {
            RebaseAction::Pick => t::ACTION_PICK,
            RebaseAction::Reword => t::ACTION_REWORD,
            RebaseAction::Squash => t::ACTION_SQUASH,
            RebaseAction::Fixup => t::ACTION_FIXUP,
            RebaseAction::Drop => t::ACTION_DROP,
            RebaseAction::Edit => t::ACTION_EDIT,
        }
        .get()
    }

    fn action_color(skin: &Skin, action: RebaseAction) -> gpui_kit::Hsla {
        match action {
            RebaseAction::Pick | RebaseAction::Reword => skin.accent,
            RebaseAction::Squash | RebaseAction::Fixup => skin.warning,
            RebaseAction::Drop => skin.danger,
            RebaseAction::Edit => skin.text,
        }
    }

    fn header(&self) -> String {
        let n = self.plan.rows.len() as u64;
        if self.plan.cherry_pick {
            return t::header_cherry_picking(n);
        }
        let mut text = format!("{} {}", t::HEADER_REBASING.get(), self.title);
        if let Some(onto) = &self.onto_label {
            text.push_str(&format!(" {} {onto}", t::HEADER_ONTO.get()));
        }
        text.push_str(&format!(" \u{b7} {}", t::header_count(n)));
        text
    }

    fn row(
        &self,
        ix: usize,
        row: &RebaseRow,
        skin: &Skin,
        cx: &mut Context<Self>,
    ) -> gpui_kit::AnyElement {
        let selected = ix == self.plan.cursor;
        let color = Self::action_color(skin, row.action);
        let dropped = row.action == RebaseAction::Drop;
        let summary = match (&row.new_message, row.action) {
            (Some(text), RebaseAction::Reword) => text.lines().next().unwrap_or("").to_string(),
            _ => row.summary.clone(),
        };
        let label: SharedString = format!("{} {}", short(row.commit), summary).into();
        let ghost = label.clone();
        let open = self.dropdown.filter(|(r, _)| *r == ix);
        let (accent, hover, sel, border, muted) = (
            skin.accent,
            skin.hover,
            skin.selection,
            skin.border,
            skin.muted,
        );
        let chip = |id: (&'static str, usize), text: String, on: bool, c: gpui_kit::Hsla| {
            div()
                .id(id)
                .px_2()
                .h(zpx(22.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if on { accent } else { border })
                .text_xs()
                .text_color(c)
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .when(on, move |d| d.bg(sel))
                .child(text)
        };
        let choices: Vec<RebaseAction> = self.plan.choices().to_vec();
        v_flex()
            .id(("rebase-row", ix))
            .gap_1()
            .child(
                h_flex()
                    .id(("rebase-line", ix))
                    .gap_2()
                    .items_center()
                    .px_2()
                    .h(zpx(28.0))
                    .rounded(zpx(3.0))
                    .when(selected, |d| d.bg(sel))
                    .on_click(
                        cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                            this.select(ix, cx);
                            this.focus.focus(window, cx);
                            if ev.click_count() >= 2 {
                                this.choose(ix, RebaseAction::Reword, window, cx);
                            }
                        }),
                    )
                    .on_drag(
                        DragRow {
                            from: ix,
                            label: ghost.clone(),
                        },
                        move |d, _, _, cx| {
                            let g = d.label.clone();
                            cx.new(|_| Ghost(g))
                        },
                    )
                    .drag_over::<DragRow>(move |s, _, _, _| s.border_t_2().border_color(accent))
                    .on_drop(
                        cx.listener(move |this, d: &DragRow, _, cx| {
                            this.move_row_to(d.from, ix, cx)
                        }),
                    )
                    .child(div().text_color(muted).cursor_pointer().child("\u{2630}"))
                    .child(
                        chip(
                            ("rebase-action", ix),
                            format!("{} \u{25be}", Self::action_label(row.action)),
                            open.is_some(),
                            color,
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            if this.dropdown.is_some_and(|(r, _)| r == ix) {
                                this.dropdown = None;
                                cx.notify();
                            } else {
                                this.plan.materialize();
                                this.plan.cursor = ix;
                                this.open_dropdown(cx);
                            }
                        })),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_sm()
                            .when(dropped, |d| d.line_through().text_color(muted))
                            .child(label),
                    )
                    .when(self.can_split() && !dropped, |d| {
                        d.child(
                            chip(
                                ("rebase-split", ix),
                                t::SPLIT_BUTTON.get().to_string(),
                                false,
                                skin.text,
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.select(ix, cx);
                                    this.request_split(window, cx);
                                },
                            )),
                        )
                    })
                    .child(
                        chip(("rebase-up", ix), "\u{2191}".into(), false, skin.text).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.select(ix, cx);
                                this.move_row(-1, cx);
                            }),
                        ),
                    )
                    .child(
                        chip(("rebase-down", ix), "\u{2193}".into(), false, skin.text).on_click(
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.select(ix, cx);
                                this.move_row(1, cx);
                            }),
                        ),
                    ),
            )
            .when_some(open, |d, (_, at)| {
                d.child(h_flex().gap_1().pl(zpx(30.0)).children(
                    choices.into_iter().enumerate().map(|(k, a)| {
                        chip(
                            ("rebase-choice", ix * 8 + k),
                            Self::action_label(a).to_string(),
                            k == at,
                            Self::action_color(skin, a),
                        )
                        .on_click(
                            cx.listener(move |this, _, window, cx| this.choose(ix, a, window, cx)),
                        )
                    }),
                ))
            })
            .into_any_element()
    }
}

impl Focusable for RebaseView {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.editing {
            Some(e) => e.fields.focus_handle(cx),
            None => self.focus.clone(),
        }
    }
}

impl Render for RebaseView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let km = keymap::current();
        let rows = self.rows();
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
        let me = cx.entity().downgrade();
        let (m_cancel, m_reset, m_start, m_auto) = (me.clone(), me.clone(), me.clone(), me);
        let list = v_flex()
            .id("rebase-rows")
            .gap_1()
            .max_h(zpx(320.0))
            .overflow_y_scroll()
            .children(
                rows.iter()
                    .enumerate()
                    .map(|(i, r)| self.row(i, r, &skin, cx)),
            );
        let editing = self.editing.as_ref().map(|e| {
            v_flex()
                .id("rebase-editing")
                .gap_2()
                .child(e.fields.render(
                    msg::composer::SUMMARY.get().to_string(),
                    msg::composer::DESCRIPTION.get().to_string(),
                    cx,
                ))
                .child(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            button(
                                "rebase-edit-cancel",
                                msg::dialog::CANCEL.get().to_string(),
                                false,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_reword(window, cx)),
                            ),
                        )
                        .child(
                            button(
                                "rebase-edit-ok",
                                msg::reword_ui::APPLY.get().to_string(),
                                true,
                            )
                            .on_click(
                                cx.listener(|this, _, window, cx| this.finish_reword(window, cx)),
                            ),
                        ),
                )
        });
        v_flex()
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(if self.plan.cherry_pick {
                        t::TITLE_CHERRY_PICK.get()
                    } else {
                        t::TITLE_REBASE.get()
                    }),
            )
            .child(div().text_sm().child(self.header()))
            .child(div().text_xs().text_color(skin.muted).child(t::hint(
                km.shown(Bind::RebaseMoveUp),
                km.shown(Bind::RebaseMoveDown),
            )))
            .child(list)
            .children(editing)
            .when_some(self.plan.error.clone(), |d, why| {
                d.child(
                    div()
                        .id("rebase-error")
                        .text_sm()
                        .text_color(skin.danger)
                        .child(why),
                )
            })
            .child(div().text_xs().text_color(skin.muted).child(t::keys_line(
                km.shown(Bind::RebaseAutosquash),
                km.shown(Bind::RebaseStart),
                km.shown(Bind::RebaseReset),
            )))
            .child(
                h_flex()
                    .gap_3()
                    .items_center()
                    .child(
                        Checkbox::new("rebase-autosquash")
                            .label(t::AUTOSQUASH.get())
                            .checked(self.plan.autosquash)
                            .on_click(move |_, _, cx| {
                                let _ = m_auto.update(cx, |this, cx| this.toggle_autosquash(cx));
                            }),
                    )
                    .child(div().flex_1())
                    .child(
                        button("rebase-reset", t::RESET.get().to_string(), false).on_click(
                            move |_, _, cx| {
                                let _ = m_reset.update(cx, |this, cx| this.reset(cx));
                            },
                        ),
                    )
                    .child(
                        button(
                            "rebase-cancel",
                            if self.plan.cherry_pick {
                                t::CANCEL_CHERRY_PICK
                            } else {
                                t::CANCEL_REBASE
                            }
                            .get()
                            .to_string(),
                            false,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = m_cancel.update(cx, |this, cx| this.cancel(window, cx));
                        }),
                    )
                    .child(
                        button(
                            "rebase-start",
                            if self.plan.cherry_pick {
                                t::START_CHERRY_PICK
                            } else {
                                t::START_REBASE
                            }
                            .get()
                            .to_string(),
                            true,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = m_start.update(cx, |this, cx| this.start(window, cx));
                        }),
                    ),
            )
    }
}

/// Opens the popup on the rows of `seed` (newest first).
pub fn open_form(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    seed: RebaseSeed,
) -> Entity<RebaseView> {
    let view = cx.new(|cx| RebaseView::new(backend, seed, cx));
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(680.0))
            .p_0()
            .content(move |content, _, _| content.child(view.clone()))
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus.clone();
        handle.focus(window, cx);
    });
    view
}

/// Opens the popup as the interactive view of cherry-picking `selected` (newest first) onto HEAD: the
/// terminal UI's "Cherry pick N commits..." (`cherry_pick_form_for`). Refuses a commit that is not in the
/// loaded page or is a merge, with the reason.
pub fn start_cherry_pick(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    graph: &gitpoulpi_core::Result<gitpoulpi_core::domain::CommitGraph>,
    refs: &gitpoulpi_core::Result<Vec<gitpoulpi_core::domain::Ref>>,
    selected: &[Oid],
) {
    let mut rows = Vec::with_capacity(selected.len());
    for &id in selected {
        let node = graph
            .as_ref()
            .ok()
            .and_then(|g| g.nodes.iter().find(|n| n.id == id));
        let Some(node) = node else {
            return status::set_error(cx, msg::menu_log::SELECTED_GONE.get().to_string());
        };
        if node.parents.len() > 1 {
            return status::set_error(cx, msg::menu_log::cherry_merge(short(id)));
        }
        rows.push(RebaseRow::pick(id, &node.summary, &node.message));
    }
    let head = refs
        .as_ref()
        .ok()
        .and_then(|rs| {
            rs.iter().find_map(|r| match &r.kind {
                gitpoulpi_core::domain::RefKind::LocalBranch { name } if r.is_head => {
                    Some(name.clone())
                }
                _ => None,
            })
        })
        .unwrap_or_else(|| "HEAD".to_string());
    let view = open_form(
        window,
        cx,
        backend,
        RebaseSeed {
            title: head,
            upstream: None,
            onto: None,
            rows,
            checkout: None,
            onto_label: None,
        },
    );
    view.update(cx, |v, _| v.plan.cherry_pick = true);
}

/// The open popup, if any.
pub fn current(cx: &App) -> Option<Entity<RebaseView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Opens the popup for the commits after `commit` up to HEAD, or says why not.
pub fn start_from(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    graph: &gitpoulpi_core::Result<gitpoulpi_core::domain::CommitGraph>,
    refs: &gitpoulpi_core::Result<Vec<gitpoulpi_core::domain::Ref>>,
    commit: Oid,
) {
    match rebase_seed::rebase_seed(graph, refs, commit) {
        Ok(seed) => {
            open_form(window, cx, backend, seed);
        }
        Err(why) => status::set_error(cx, why),
    }
}

/// Opens the popup for a branch dropped on another (`gitpoulpi_link::ref_drop`'s interactive row).
pub fn start_dropped(
    window: &mut Window,
    cx: &mut App,
    backend: Shared,
    graph: &gitpoulpi_core::Result<gitpoulpi_core::domain::CommitGraph>,
    drop: &gitpoulpi_link::ref_drop::RebaseDrop,
) {
    let seed = graph.as_ref().map_err(|e| e.to_string()).and_then(|g| {
        rebase_seed::rebase_seed_onto(
            g,
            &drop.source,
            drop.source_tip,
            drop.target_tip,
            drop.checkout.clone(),
        )
    });
    match seed {
        Ok(mut seed) => {
            // The shared seed leaves the header's "onto" unnamed; a drop names its target branch.
            seed.onto_label = Some(drop.target.clone());
            open_form(window, cx, backend, seed);
        }
        Err(why) => status::set_error(cx, why),
    }
}

/// The popup's keys, from the keystroke interceptor: its own (arrows, Space, Enter, Esc) and the registry's
/// `rebase.*` actions, which run through the dispatcher. `true` when the key was used.
pub fn on_key(chord: KeyChord, in_field: bool, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    if view.update(cx, |v, cx| v.own_key(chord, window, cx)) {
        return true;
    }
    if in_field || view.read(cx).is_editing_message() {
        return false;
    }
    let km = keymap::current();
    let command = chord.mods.ctrl || chord.mods.alt || matches!(chord.key, Key::F(_));
    let action = if command {
        km.action_exact(Ctx::Rebase, chord)
    } else {
        km.action_exact(Ctx::Rebase, chord)
            .or_else(|| km.action_for(Ctx::Rebase, chord))
    };
    match action {
        Some(action) => {
            crate::commands::run(crate::commands::Command::Action(action), window, cx);
            true
        }
        None => false,
    }
}

/// Runs a `rebase.*` command on the open popup.
pub fn run_cmd(cmd: RebaseCmd, window: &mut Window, cx: &mut App) {
    match current(cx) {
        Some(view) => view.update(cx, |v, cx| v.run(cmd, window, cx)),
        None => status::set(cx, msg::desktop::HISTORY_NO_REBASE_OPEN.get()),
    }
}
