//! The "Write a script with AI" dialog, laid out as the terminal UI's (`paint_ai_dialog`,
//! `crates/gitpoulpi-tui/src/rewrite_view/script_ai.rs`): the question, the one-line request field with its
//! example, the sample box (with what "off" means under it), the facts line (the profile it goes to, and that
//! the script in the editor is replaced), the folded "What is sent" pane, a note line (the wait, what went
//! wrong, or why Send is not possible yet) and Send / Cancel on the left. It is its own privacy step: nothing
//! leaves before Send. The dialog stays open while the request runs; the answer closes it and fills the
//! script, a failure stays in its note for another try.
//!
//! Keys: Enter in the field makes Send the focused button and Enter again sends, Alt+W shows or hides the pane,
//! Esc cancels (and stops a request on its way).

use gitpoulpi_app::rewrite_scope::SampleRow;
use gitpoulpi_i18n::msg::rewrite_ai as t;
use gitpoulpi_link::ai_request::rewrite_user_message;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window,
};

use super::render::button;
use super::RewriteView;
use crate::movable::{FrameFill as _, Movable as _};
use crate::theme::Skin;
use crate::zoom::zpx;

/// What the dialog opens with.
pub(super) struct Seed {
    pub owner: WeakEntity<RewriteView>,
    /// The system prompt and the profile's name, or why no request can go.
    pub system: Result<(String, String), String>,
    /// The commits the sample box sends along (at most `SAMPLE_MAX`), empty when the Log shows none.
    pub sample: Vec<SampleRow>,
    /// The script in the editor holds work the answer replaces.
    pub replaces: bool,
}

struct Open(WeakEntity<ScriptAiDialog>);
impl Global for Open {}

pub struct ScriptAiDialog {
    owner: WeakEntity<RewriteView>,
    system: Result<(String, String), String>,
    sample: Vec<SampleRow>,
    replaces: bool,
    text: Entity<InputState>,
    with_sample: bool,
    sent_open: bool,
    /// Enter in the field made Send the focused button (the terminal UI's `AiFocus::Send`).
    send_focused: bool,
    working: bool,
    /// Until it closes (the entity can outlive the dialog for a frame).
    open: bool,
    note: Option<(String, bool)>,
    focus_handle: FocusHandle,
    _subs: Vec<Subscription>,
}

impl ScriptAiDialog {
    /// The request as typed.
    pub fn text(&self, cx: &App) -> String {
        self.text.read(cx).value().to_string()
    }

    pub fn working(&self) -> bool {
        self.working
    }

    pub fn note(&self) -> Option<(String, bool)> {
        self.note.clone()
    }

    pub fn sent_open(&self) -> bool {
        self.sent_open
    }

    pub fn with_sample(&self) -> bool {
        self.with_sample
    }

    pub fn send_focused(&self) -> bool {
        self.send_focused
    }

    /// Whether the request field has the keyboard.
    pub fn field_focused(&self, window: &Window, cx: &App) -> bool {
        self.text
            .read(cx)
            .focus_handle(cx)
            .contains_focused(window, cx)
    }

    /// Why Send is not possible now: empty while a request runs, else a sentence.
    pub fn blocker(&self, cx: &App) -> Option<String> {
        if self.working {
            return Some(String::new());
        }
        if self.text(cx).trim().is_empty() {
            return Some(t::DLG_NEED_TEXT.get().to_string());
        }
        self.system.as_ref().err().cloned()
    }

    fn sample_sent(&self) -> Vec<SampleRow> {
        if self.with_sample {
            self.sample.clone()
        } else {
            Vec::new()
        }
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
        push(
            &rewrite_user_message(self.text(cx).trim(), &self.sample_sent()),
            &mut out,
        );
        out
    }

    pub fn toggle_sample(&mut self, cx: &mut Context<Self>) {
        if !self.working && !self.sample.is_empty() {
            self.with_sample = !self.with_sample;
            cx.notify();
        }
    }

    pub fn toggle_sent(&mut self, cx: &mut Context<Self>) {
        self.sent_open = !self.sent_open;
        cx.notify();
    }

    /// Send: refused with its reason in the note, else the request leaves and the dialog waits.
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(why) = self.blocker(cx) {
            if !why.is_empty() {
                self.note = Some((why, true));
                cx.notify();
            }
            return;
        }
        let instruction = self.text(cx).trim().to_string();
        let sample = self.sample_sent();
        let me = cx.entity().downgrade();
        let started = self.owner.update(cx, |this, cx| {
            this.send_ai_script(instruction, sample, me, window, cx)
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

    /// The script went in: the dialog closes.
    pub(super) fn done(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.close(window, cx);
    }

    /// The request failed (`true`) or was stopped: back to the dialog, with why.
    pub(super) fn stopped(&mut self, why: String, error: bool, cx: &mut Context<Self>) {
        self.working = false;
        self.note = Some((why, error));
        cx.notify();
    }

    /// Esc, Cancel or the cross: a request on its way is stopped.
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

    /// Enter in the field: Send becomes the focused button, as the terminal UI's (`AiFocus::Send`); Enter
    /// again presses it. Typing goes on in the field and takes the focus off Send.
    fn enter(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.send_focused {
            return self.send(window, cx);
        }
        self.send_focused = true;
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let m = ks.modifiers;
        match ks.key.as_str() {
            "w" if m.alt && !m.control => {
                self.toggle_sent(cx);
                cx.stop_propagation();
            }
            _ => {}
        }
    }
}

impl Focusable for ScriptAiDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

fn dim(text: impl Into<SharedString>, skin: &Skin) -> gpui_kit::Div {
    div().text_sm().text_color(skin.muted).child(text.into())
}

impl Render for ScriptAiDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let title = format!("{} {}", crate::ai::SPARK, t::DLG_TITLE.get());
        let working = self.working;
        let blocker = self.blocker(cx);
        let mark = if self.sent_open {
            "\u{25BE}"
        } else {
            "\u{25B8}"
        };
        let head = h_flex()
            .id("script-ai-sent-head")
            .debug_selector(|| "script-ai-sent-head".into())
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
            Some(
                h_flex()
                    .text_sm()
                    .text_color(skin.text)
                    .child(div().text_color(skin.ai).child(crate::ai::SPARK))
                    .child(format!(
                        " {}",
                        gitpoulpi_i18n::msg::ai_ui::working_start(t::DLG_TITLE.get())
                    )),
            )
        } else if let Some((text, error)) = &self.note {
            Some(
                h_flex()
                    .text_sm()
                    .text_color(if *error { skin.danger } else { skin.text })
                    .child(SharedString::from(text.clone())),
            )
        } else {
            blocker
                .clone()
                .filter(|w| !w.is_empty())
                .map(|why| h_flex().child(dim(why, &skin)))
        };
        let send_label = format!("{} {}", crate::ai::SPARK, t::DLG_SEND.get());
        let send = if blocker.is_some() {
            // The terminal UI's disabled button: flat and dim.
            div()
                .id("script-ai-send")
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
            button(&skin, "script-ai-send", send_label, true)
                .when(self.send_focused, |b| b.border_1().border_color(skin.text))
        };
        let me = cx.entity().downgrade();
        let sample_label = if self.sample.is_empty() {
            t::DLG_SAMPLE_NONE.get().to_string()
        } else {
            t::dlg_sample(self.sample.len() as u64)
        };
        let mut facts = Vec::new();
        if let Ok((_, via)) = &self.system {
            facts.push(t::dlg_profile(via));
        }
        if self.replaces {
            facts.push(t::DLG_REPLACES.get().to_string());
        }
        v_flex()
            .key_context("GpScriptAi")
            .track_focus(&self.focus_handle)
            .capture_key_down(cx.listener(|this, ev, _, cx| this.key(ev, cx)))
            .w_full()
            .fills_frame()
            .p_3()
            .gap_1()
            .child(
                div()
                    .debug_selector(|| "script-ai-title".into())
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(title),
            )
            .child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.accent)
                    .child(t::DLG_PROMPT_LABEL.get()),
            )
            .child(
                div()
                    .debug_selector(|| "script-ai-text".into())
                    .child(Input::new(&self.text).disabled(working)),
            )
            .child(
                div().pt_2().child(
                    crate::check::Checkbox::new("script-ai-sample")
                        .label(sample_label)
                        .checked(self.with_sample)
                        .disabled(working || self.sample.is_empty())
                        .on_click(move |_, _, cx| {
                            let _ = me.update(cx, |this, cx| this.toggle_sample(cx));
                        }),
                ),
            )
            .when(!self.with_sample, |d| {
                d.child(
                    dim(t::DLG_SAMPLE_OFF.get(), &skin)
                        .debug_selector(|| "script-ai-sample-off".into())
                        .pl(zpx(26.0)),
                )
            })
            .child(dim(facts.join("  "), &skin).debug_selector(|| "script-ai-facts".into()))
            .child(head)
            .when(self.sent_open, |d| {
                d.child(
                    v_flex()
                        .id("script-ai-sent")
                        .debug_selector(|| "script-ai-sent".into())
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
                    .debug_selector(|| "script-ai-note".into())
                    .min_h(zpx(20.0))
                    .children(note),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        send.debug_selector(|| "script-ai-send".into())
                            .on_click(cx.listener(|this, _, window, cx| this.send(window, cx))),
                    )
                    .child(
                        button(&skin, "script-ai-cancel", t::DLG_CANCEL.get(), false)
                            .debug_selector(|| "script-ai-cancel".into())
                            .on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx))),
                    ),
            )
    }
}

/// Opens the dialog; the request field has the keyboard.
pub(super) fn open(seed: Seed, window: &mut Window, cx: &mut App) {
    let view: Entity<ScriptAiDialog> = cx.new(|cx| {
        let text = cx.new(|cx| InputState::new(window, cx).placeholder(t::DLG_EXAMPLE.get()));
        let subs = vec![cx.subscribe_in(
            &text,
            window,
            |this: &mut ScriptAiDialog, _, ev: &InputEvent, _, cx| {
                if let InputEvent::Change = ev {
                    this.note = None;
                    this.send_focused = false;
                    cx.notify();
                }
            },
        )];
        ScriptAiDialog {
            owner: seed.owner,
            system: seed.system,
            sample: seed.sample,
            replaces: seed.replaces,
            text,
            with_sample: false,
            sent_open: false,
            send_focused: false,
            working: false,
            open: true,
            note: None,
            focus_handle: cx.focus_handle(),
            _subs: subs,
        }
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        let guard = view.clone();
        let on_enter = view.clone();
        dialog
            .close_button(true)
            .overlay_closable(false)
            // Enter anywhere in the dialog (the field passes it on) is the dialog's Confirm: never a close,
            // the terminal UI's Enter (the field's moves to Send, Send's sends).
            .on_ok(move |_, window, cx| {
                on_enter.update(cx, |d, cx| d.enter(window, cx));
                false
            })
            .on_cancel(move |_, _, cx| {
                guard.update(cx, |d, cx| {
                    if d.working {
                        crate::ai::cancel();
                    }
                    d.working = false;
                    d.open = false;
                    cx.notify();
                });
                true
            })
            .w(zpx(640.0))
            .p_0()
            .framed(
                crate::movable::Frame::resizable("rewrite_script_ai", 50, 12),
                view,
                window,
                cx,
            )
    });
    let field = view.read(cx).text.clone();
    window.defer(cx, move |window, cx| {
        field.update(cx, |s, cx| s.focus(window, cx));
    });
}

/// The open dialog, if any.
pub fn current(cx: &App) -> Option<Entity<ScriptAiDialog>> {
    cx.try_global::<Open>()
        .and_then(|o| o.0.upgrade())
        .filter(|v| v.read(cx).open)
}
