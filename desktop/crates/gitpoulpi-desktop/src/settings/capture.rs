//! The shortcut capture: a dialog that waits for the key the person presses, shows what it would clash
//! with and offers Save / Replace, "Type it instead..." and Cancel, over the shared
//! `gitpoulpi_app::settings::keybindings::capture` state machine. The Sequences page opens it for the
//! shortcut of a sequence; the keys go through the keystroke interceptor (context [`CONTEXT`]).

use crate::movable::Movable as _;
use crate::zoom::zpx;
use gitpoulpi_app::keymap::{self, Action, KeyChord};
use gitpoulpi_app::settings::keybindings::{Btn, Capture, CaptureKey, CaptureStep, KeyKind};
use gitpoulpi_i18n::msg::keys_page as msg;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeystrokeEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use super::render::button;
use crate::commands::keys::chord_of;
use crate::theme::Skin;

/// The key context of the dialog, for the keystroke interceptor.
pub const CONTEXT: &str = "GpCapture";

struct Open(WeakEntity<CaptureView>);
impl Global for Open {}

/// What the dialog tells its opener once the shortcut is saved or the dialog gone.
pub type Done = Box<dyn FnOnce(Result<Vec<KeyChord>, String>, &mut App)>;

pub struct CaptureView {
    cap: Capture,
    focus: FocusHandle,
    done: Option<Done>,
}

/// The open capture dialog, if any.
pub fn current(cx: &App) -> Option<Entity<CaptureView>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Opens the capture for `action`; `done` runs after a save with the chords now bound. `false` when
/// the registry has no such action.
pub fn open(action: Action, window: &mut Window, cx: &mut App, done: Done) -> bool {
    let Some(cap) = Capture::for_action(action) else {
        return false;
    };
    let view = cx.new(|cx| CaptureView {
        cap,
        focus: cx.focus_handle(),
        done: Some(done),
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(520.0))
            .p_0()
            .movable("keys_capture", view.clone(), window, cx)
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus.clone();
        handle.focus(window, cx);
    });
    true
}

/// How a keystroke reads to the capture.
fn capture_key(event: &KeystrokeEvent) -> CaptureKey {
    let ks = &event.keystroke;
    let plain = !ks.modifiers.control && !ks.modifiers.alt && !ks.modifiers.platform;
    let kind = match ks.key.as_str() {
        "escape" => KeyKind::Esc,
        "enter" => KeyKind::Enter,
        "tab" if ks.modifiers.shift => KeyKind::BackTab,
        "tab" => KeyKind::Tab,
        "left" => KeyKind::Left,
        "right" => KeyKind::Right,
        "backspace" => KeyKind::Backspace,
        "space" if plain => KeyKind::Char(' '),
        _ => match (plain, ks.key_char.as_deref()) {
            (true, Some(text)) if text.chars().count() == 1 => {
                KeyKind::Char(text.chars().next().unwrap_or(' '))
            }
            _ => KeyKind::Other,
        },
    };
    CaptureKey {
        kind,
        chord: chord_of(ks),
    }
}

/// A keystroke while the capture has the keyboard. Always taken: nothing else may run meanwhile.
pub fn on_keystroke(event: &KeystrokeEvent, window: &mut Window, cx: &mut App) -> bool {
    let Some(view) = current(cx) else {
        return false;
    };
    let key = capture_key(event);
    view.update(cx, |v, cx| v.key(key, window, cx));
    true
}

impl CaptureView {
    /// The capture's state (tests read what it holds).
    pub fn capture(&self) -> &Capture {
        &self.cap
    }

    /// Feeds one key press: what the person does at the keyboard, and what the tests do.
    pub fn key(&mut self, key: CaptureKey, window: &mut Window, cx: &mut Context<Self>) {
        let km = keymap::current();
        match self.cap.key(key, &km) {
            CaptureStep::Stay => cx.notify(),
            CaptureStep::Close => self.close(window, cx),
            CaptureStep::Activate(btn) => self.press(btn, window, cx),
        }
    }

    /// A button of the dialog (click or Enter).
    pub fn press(&mut self, btn: Btn, window: &mut Window, cx: &mut Context<Self>) {
        match btn {
            Btn::Save | Btn::Replace => self.save(window, cx),
            Btn::TypeIt => {
                self.cap.typing = Some(String::new());
                cx.notify();
            }
            Btn::Cancel | Btn::ConfirmReset => self.close(window, cx),
        }
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.done = None;
        window.close_dialog(cx);
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let km = keymap::current();
        let chords = self.cap.new_chords(&km);
        let action = self.cap.def().action;
        let replace = self.cap.analysis.replace;
        let outcome = {
            let app: &mut App = cx;
            let first = match replace {
                Some(other) => {
                    let rest: Vec<KeyChord> = km
                        .chords_of(other)
                        .iter()
                        .copied()
                        .filter(|c| !chords.iter().any(|n| n.class() == c.class()))
                        .collect();
                    super::keys_page::save(app, other, &rest)
                }
                None => Ok(()),
            };
            first.and_then(|()| super::keys_page::save(app, action, &chords))
        };
        match outcome {
            Ok(()) => {
                let done = self.done.take();
                window.close_dialog(cx);
                if let Some(done) = done {
                    done(Ok(chords), cx);
                }
            }
            Err(why) => {
                self.cap.error = Some(why);
                cx.notify();
            }
        }
    }
}

impl Focusable for CaptureView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for CaptureView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let me = cx.entity().downgrade();
        let def = self.cap.def();
        let esc = "Esc";
        let press = if self.cap.add {
            msg::press_extra(def.display_label(), esc)
        } else {
            msg::press_new(def.display_label(), esc)
        };
        // Typing a key's name: the text and the caret after it (`util::caret`).
        let typing = self.cap.typing.clone();
        let shown = match (&typing, self.cap.chord) {
            (Some(text), _) => text.clone(),
            (None, Some(chord)) => msg::key_value(chord),
            (None, None) => msg::KEY_WAITING.get().to_string(),
        };
        let mut body = v_flex()
            .id("capture")
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .w_full()
            .p_4()
            .gap_2()
            .child(
                div()
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(msg::CAPTURE_TITLE.get()),
            )
            .child(div().text_sm().child(SharedString::from(press)))
            .child(
                div()
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.accent)
                    .flex()
                    .items_center()
                    .child(SharedString::from(shown))
                    .when_some(typing, |d, text| {
                        d.child(crate::util::caret::caret(
                            "capture-typing",
                            &self.focus,
                            &text,
                            skin.accent,
                        ))
                    }),
            );
        if let Some(why) = self.cap.error.clone().or(self.cap.analysis.refusal.clone()) {
            body = body.child(
                div()
                    .text_sm()
                    .text_color(skin.danger)
                    .child(SharedString::from(why)),
            );
        }
        for (_, note) in &self.cap.analysis.notes {
            body = body.child(
                div()
                    .text_xs()
                    .text_color(skin.warning)
                    .child(SharedString::from(note.clone())),
            );
        }
        let mut buttons = h_flex().gap_2().pt_2();
        for (i, btn) in self.cap.buttons().into_iter().enumerate() {
            let me = me.clone();
            let focused = i == self.cap.focus && self.cap.chord.is_some();
            buttons = buttons.child(
                button(("capture-btn", i), btn.label().to_string(), focused, &skin)
                    .when(focused, |d| d.border_2())
                    .on_click(move |_, window, cx| {
                        let _ = me.update(cx, |v, cx| v.press(btn, window, cx));
                    }),
            );
        }
        body.child(buttons)
    }
}
