//! The "Create rewrite rules with AI" dialog, laid out as the terminal UI's (`paint_rules_ai`,
//! `crates/gitpoulpi-tui/src/rewrite_view/rules_ai.rs`): the question, the text area with its example, the
//! keys, the context box (with what "off" means under it), the replace box when the workbench has rules, the
//! profile it goes to, the footer, the folded "What is sent" pane, a note line (the wait, what went wrong, or
//! why Send is not possible yet) and Send / Cancel on the left. It is its own privacy step: nothing leaves
//! before Send. The answer is shown in the same dialog (what went in, what was left out, what the AI says)
//! with Close; when everything went in and the AI said nothing more, the dialog closes.
//!
//! Keys: Enter adds a line, Ctrl+Enter or Ctrl+S sends, Alt+W shows or hides the pane, Esc cancels (and stops
//! a request on its way).

use gitpoulpi_i18n::msg::{rewrite_ai as t, rewrite_rules_ai as r};
use gitpoulpi_link::ai_data::RulesCtx;
use gitpoulpi_link::ai_request::rewrite_rules_user_message;
use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};

use super::super::render::button;
use super::super::RewriteView;
use crate::movable::{FrameFill as _, Movable as _};
use crate::theme::Skin;
use crate::zoom::zpx;

/// What the dialog opens with.
pub(in crate::history::rewrite) struct Seed {
    pub owner: WeakEntity<RewriteView>,
    /// The system prompt and the profile's name, or why no request can go.
    pub system: Result<(String, String), String>,
    /// What the context box sends along.
    pub context: RulesCtx,
    /// Whether the workbench has rules (the replace box is offered).
    pub have_rules: bool,
}

/// How a request ended, for the dialog.
pub(in crate::history::rewrite) enum Shown {
    /// The proposal went in: the lines to show, or none (the dialog closes).
    Result(Option<Vec<(String, bool)>>),
    /// It failed (`true`) or was stopped: the note, the dialog stays for another try.
    Failed(String, bool),
}

struct Open(WeakEntity<RulesAiDialog>);
impl Global for Open {}

pub struct RulesAiDialog {
    owner: WeakEntity<RewriteView>,
    system: Result<(String, String), String>,
    context: RulesCtx,
    have_rules: bool,
    text: Entity<TextareaState>,
    with_context: bool,
    replace: bool,
    sent_open: bool,
    working: bool,
    /// Until it closes (the entity can outlive the dialog for a frame).
    open: bool,
    note: Option<(String, bool)>,
    result: Option<Vec<(String, bool)>>,
    focus_handle: FocusHandle,
    _subs: Vec<Subscription>,
}

impl RulesAiDialog {
    /// The description as typed.
    pub fn text(&self, cx: &App) -> String {
        self.text.read(cx).value().to_string()
    }

    /// Types `text` into the description (tests).
    pub fn set_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.text
            .update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        self.note = None;
        cx.notify();
    }

    pub fn working(&self) -> bool {
        self.working
    }

    pub fn note(&self) -> Option<(String, bool)> {
        self.note.clone()
    }

    pub fn result(&self) -> Option<&[(String, bool)]> {
        self.result.as_deref()
    }

    pub fn sent_open(&self) -> bool {
        self.sent_open
    }

    pub fn with_context(&self) -> bool {
        self.with_context
    }

    /// Why Send is not possible now: empty while a request runs, else a sentence.
    pub fn blocker(&self, cx: &App) -> Option<String> {
        if self.working {
            return Some(String::new());
        }
        if self.text(cx).trim().is_empty() {
            return Some(r::DLG_NEED_TEXT.get().to_string());
        }
        self.system.as_ref().err().cloned()
    }

    /// The "What is sent" pane as lines (`true`: a heading).
    pub fn sent_lines(&self, cx: &App) -> Vec<(String, bool)> {
        let mut out = vec![(t::DLG_SENT_SYSTEM.get().to_string(), true)];
        let push = |text: &str, out: &mut Vec<(String, bool)>| {
            out.extend(text.lines().map(|l| (l.to_string(), false)));
        };
        if let Ok((system, _)) = &self.system {
            push(system, &mut out);
        }
        out.push((String::new(), false));
        out.push((t::DLG_SENT_USER.get().to_string(), true));
        let empty = RulesCtx::default();
        let context = if self.with_context {
            &self.context
        } else {
            &empty
        };
        push(
            &rewrite_rules_user_message(self.text(cx).trim(), context),
            &mut out,
        );
        out
    }

    pub fn toggle_context(&mut self, cx: &mut Context<Self>) {
        if !self.working {
            self.with_context = !self.with_context;
            cx.notify();
        }
    }

    pub fn toggle_replace(&mut self, cx: &mut Context<Self>) {
        if !self.working && self.have_rules {
            self.replace = !self.replace;
            cx.notify();
        }
    }

    pub fn toggle_sent(&mut self, cx: &mut Context<Self>) {
        self.sent_open = !self.sent_open;
        cx.notify();
    }

    /// Send: refused with its reason in the note, else the request leaves and the dialog waits.
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.result.is_some() {
            return;
        }
        if let Some(why) = self.blocker(cx) {
            if !why.is_empty() {
                self.note = Some((why, true));
                cx.notify();
            }
            return;
        }
        let description = self.text(cx).trim().to_string();
        let context = if self.with_context {
            self.context.clone()
        } else {
            RulesCtx::default()
        };
        let replace = self.have_rules && self.replace;
        let me = cx.entity().downgrade();
        let started = self.owner.update(cx, |this, cx| {
            this.send_ai_rules(description, context, replace, me, window, cx)
        });
        match started {
            Ok(Ok(())) => {
                self.working = true;
                self.note = None;
            }
            Ok(Err(why)) => self.note = Some((why, true)),
            Err(_) => return self.close(window, cx),
        }
        cx.notify();
    }

    /// How the request ended.
    pub(in crate::history::rewrite) fn answered(
        &mut self,
        shown: Shown,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.working = false;
        match shown {
            Shown::Result(None) => return self.close(window, cx),
            Shown::Result(Some(lines)) => self.result = Some(lines),
            Shown::Failed(why, error) => self.note = Some((why, error)),
        }
        cx.notify();
    }

    /// Esc, Cancel, Close or the cross: a request on its way is stopped.
    pub fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.working {
            crate::ai::cancel();
        }
        self.close(window, cx);
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.working = false;
        self.open = false;
        window.close_dialog(cx);
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let m = ks.modifiers;
        match ks.key.as_str() {
            "w" if m.alt && !m.control => {
                self.toggle_sent(cx);
                cx.stop_propagation();
            }
            "s" if m.control && !m.alt => {
                self.send(window, cx);
                cx.stop_propagation();
            }
            "enter" if m.control && self.result.is_none() => {
                self.send(window, cx);
                cx.stop_propagation();
            }
            "enter" if self.result.is_some() => self.cancel(window, cx),
            _ => {}
        }
    }
}

impl Focusable for RulesAiDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn dim(text: impl Into<SharedString>, skin: &Skin) -> gpui_kit::Div {
    div().text_sm().text_color(skin.muted).child(text.into())
}

impl Render for RulesAiDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let title = format!("{} {}", crate::ai::SPARK, r::DLG_TITLE.get());
        let root = v_flex()
            .key_context("GpRulesAi")
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .w_full()
            .fills_frame()
            .p_3()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "rules-ai-title".into())
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(title),
            );
        if let Some(lines) = &self.result {
            return root
                .child(
                    v_flex()
                        .id("rules-ai-result")
                        .debug_selector(|| "rules-ai-result".into())
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scroll()
                        .text_sm()
                        .children(lines.iter().map(|(text, _)| {
                            div()
                                .min_h(zpx(18.0))
                                .child(SharedString::from(text.clone()))
                        })),
                )
                .child(
                    h_flex().pt_2().child(
                        button(&skin, "rules-ai-close", r::RES_CLOSE.get(), true)
                            .debug_selector(|| "rules-ai-close".into())
                            .on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx))),
                    ),
                )
                .into_any_element();
        }
        let working = self.working;
        let blocker = self.blocker(cx);
        let mark = if self.sent_open {
            "\u{25BE}"
        } else {
            "\u{25B8}"
        };
        let head = h_flex()
            .id("rules-ai-sent-head")
            .debug_selector(|| "rules-ai-sent-head".into())
            .mt_2()
            .w_full()
            .px_2()
            .h(zpx(24.0))
            .items_center()
            .justify_between()
            .bg(skin.hover)
            .cursor_pointer()
            .text_sm()
            .font_weight(gpui_kit::FontWeight::BOLD)
            .child(format!("{mark} {}", t::DLG_SENT_LABEL.get()))
            .child(
                div()
                    .text_xs()
                    .font_weight(gpui_kit::FontWeight::NORMAL)
                    .text_color(skin.muted)
                    .child(t::DLG_SENT_KEY.get()),
            )
            .on_click(cx.listener(|this, _, _, cx| this.toggle_sent(cx)));
        let note = if working {
            Some(div().text_sm().text_color(skin.text).child(format!(
                "{} {}",
                crate::ai::SPARK,
                gitpoulpi_i18n::msg::ai_ui::working_start(r::DLG_TITLE.get())
            )))
        } else if let Some((text, error)) = &self.note {
            Some(
                div()
                    .text_sm()
                    .text_color(if *error { skin.danger } else { skin.text })
                    .child(SharedString::from(text.clone())),
            )
        } else {
            blocker
                .clone()
                .filter(|w| !w.is_empty())
                .map(|why| dim(why, &skin))
        };
        let send_label = format!("{} {}", crate::ai::SPARK, t::DLG_SEND.get());
        let send = if blocker.is_some() {
            // The terminal UI's disabled button: flat and dim.
            div()
                .id("rules-ai-send")
                .px_3()
                .h(zpx(26.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .bg(skin.tb_disabled_bg)
                .text_sm()
                .text_color(skin.disabled)
                .child(send_label)
        } else {
            button(&skin, "rules-ai-send", send_label, true)
        };
        let check_row = |id: &'static str, on: bool, label: &'static str| {
            crate::check::Checkbox::new(id)
                .label(label)
                .checked(on)
                .disabled(working)
        };
        let me = cx.entity().downgrade();
        let me2 = me.clone();
        root.child(
            div()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(skin.accent)
                .child(r::DLG_PROMPT_LABEL.get()),
        )
        .child(
            div()
                .debug_selector(|| "rules-ai-text".into())
                .child(Textarea::new(&self.text)),
        )
        .child(dim(r::DLG_HINT.get(), &skin))
        .child(div().pt_2().child(
            check_row("rules-ai-context", self.with_context, r::DLG_CONTEXT.get()).on_click(
                move |_, _, cx| {
                    let _ = me.update(cx, |this, cx| this.toggle_context(cx));
                },
            ),
        ))
        .when(!self.with_context, |d| {
            d.child(
                dim(r::DLG_CONTEXT_OFF.get(), &skin)
                    .debug_selector(|| "rules-ai-context-off".into())
                    .pl(zpx(26.0)),
            )
        })
        .when(self.have_rules, |d| {
            d.child(
                check_row("rules-ai-replace", self.replace, r::DLG_REPLACE.get()).on_click(
                    move |_, _, cx| {
                        let _ = me2.update(cx, |this, cx| this.toggle_replace(cx));
                    },
                ),
            )
        })
        .when_some(self.system.as_ref().ok(), |d, (_, via)| {
            d.child(dim(t::dlg_profile(via), &skin).debug_selector(|| "rules-ai-via".into()))
        })
        .child(dim(r::DLG_FOOTER.get(), &skin))
        .child(head)
        .when(self.sent_open, |d| {
            d.child(
                v_flex()
                    .id("rules-ai-sent")
                    .debug_selector(|| "rules-ai-sent".into())
                    // 240 px at the dialog's own size, then what the user gives or takes by the frame's grips,
                    // never squeezed under a few lines.
                    .frame_body(zpx(240.0))
                    .min_h(zpx(72.0))
                    .overflow_y_scroll()
                    .px_2()
                    .bg(skin.hover)
                    .text_sm()
                    .children(self.sent_lines(cx).into_iter().map(|(text, heading)| {
                        div()
                            .flex_none()
                            .min_h(zpx(18.0))
                            .when(heading, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                            .child(SharedString::from(text))
                    })),
            )
        })
        .child(
            div()
                .debug_selector(|| "rules-ai-note".into())
                .min_h(zpx(20.0))
                .children(note),
        )
        .child(
            h_flex()
                .gap_2()
                .child(
                    send.debug_selector(|| "rules-ai-send".into())
                        .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                )
                .child(
                    button(&skin, "rules-ai-cancel", t::DLG_CANCEL.get(), false)
                        .debug_selector(|| "rules-ai-cancel".into())
                        .on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx))),
                ),
        )
        .into_any_element()
    }
}

/// Opens the dialog; the text area has the keyboard.
pub(in crate::history::rewrite) fn open(seed: Seed, window: &mut Window, cx: &mut App) {
    let view: Entity<RulesAiDialog> = cx.new(|cx| {
        let text = cx.new(|cx| {
            TextareaState::new(window, cx)
                .auto_grow(5, 8)
                .placeholder(r::DLG_EXAMPLE.get())
        });
        let subs = vec![cx.subscribe_in(
            &text,
            window,
            |this: &mut RulesAiDialog, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    this.note = None;
                    cx.notify();
                }
                InputEvent::PressEnter {
                    secondary: true, ..
                } => this.send(window, cx),
                _ => {}
            },
        )];
        RulesAiDialog {
            owner: seed.owner,
            system: seed.system,
            context: seed.context,
            have_rules: seed.have_rules,
            text,
            with_context: false,
            replace: false,
            sent_open: false,
            working: false,
            open: true,
            note: None,
            result: None,
            focus_handle: cx.focus_handle(),
            _subs: subs,
        }
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        let guard = view.clone();
        dialog
            .close_button(true)
            .overlay_closable(false)
            .on_cancel(move |_, window, cx| {
                guard.update(cx, |d, cx| {
                    if d.working {
                        crate::ai::cancel();
                    }
                    d.working = false;
                    d.open = false;
                    cx.notify();
                });
                let _ = window;
                true
            })
            .w(zpx(640.0))
            .p_0()
            .framed(
                crate::movable::Frame::resizable("rewrite_rules_ai", 50, 16),
                view,
                window,
                cx,
            )
    });
    let area = view.read(cx).text.clone();
    window.defer(cx, move |window, cx| {
        area.update(cx, |s, cx| s.focus(window, cx));
    });
}

/// The open dialog, if any.
pub fn current(cx: &App) -> Option<Entity<RulesAiDialog>> {
    cx.try_global::<Open>()
        .and_then(|o| o.0.upgrade())
        .filter(|v| v.read(cx).open)
}
