//! The Update panel: what `Ctrl+N u` and `Updates: Show Update` open. A dialog with the running version,
//! how GitPoulpi was installed, where the update stands, and the buttons of the install channel's
//! procedure (the terminal UI's panel, same rows and same keys):
//!
//! - `Swap` (archive, the installers): **Update and restart**.
//! - `Run` (package managers that update by command): **Run update** and the command it runs.
//! - `Show` (apt, AUR, cargo): the exact command with **Copy command** and **Open in terminal**.
//! - `Announce` (managed installs, containers, a folder this user cannot write, a policy): the reason.
//!
//! Every button has a key (the hint line lists them) and, but the main one, a palette command. The panel
//! stays open while an action runs and follows the shared state: the download's percentage, the answer
//! of a check. The close control, Escape and `q` close it; the buttons wrap when the dialog is narrow.

use crate::movable::Movable as _;
use crate::zoom::zpx;
use gitpoulpi_config::UpdateMode;
use gitpoulpi_i18n::msg::security_notice as security_msg;
use gitpoulpi_i18n::msg::updates as msg;
use gitpoulpi_link::updates::{self as shared, Snapshot};
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, px, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, WeakEntity, Window,
};

use super::model::{self, Act, Look};
use crate::commands::status;
use crate::panels::activity::widgets::chip;
use crate::theme::Skin;

/// The open panel, for the commands and the status line's echo.
/// How often an open window looks at the state again.
const REFRESH: std::time::Duration = std::time::Duration::from_millis(250);

struct Open(WeakEntity<UpdatePanel>);
impl Global for Open {}

pub struct UpdatePanel {
    notice: Option<String>,
    focus: FocusHandle,
    _watch: Task<()>,
}

impl UpdatePanel {
    fn new(cx: &mut Context<Self>) -> Self {
        // Repaints while open (the download's percentage, the answer of a check): a look every moment,
        // never a wait on a process-wide wake-up.
        let watch = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(REFRESH).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        Self {
            notice: None,
            focus: cx.focus_handle(),
            _watch: watch,
        }
    }

    /// The line the last action answered with.
    pub fn notice(&self) -> Option<&str> {
        self.notice.as_deref()
    }

    /// The snapshot the panel is drawn from.
    pub fn snapshot(&self) -> Snapshot {
        shared::snapshot()
    }

    /// The buttons now on screen.
    pub fn buttons(&self) -> Vec<(Act, String)> {
        model::actions(&shared::snapshot())
    }

    /// Presses a button (what a click or its key does). A key whose button is not on screen still
    /// answers: the action says why it does nothing, the same line the palette gives.
    pub fn press(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let line = match act {
            Act::Close => {
                window.close_dialog(cx);
                return;
            }
            Act::Notes => {
                window.close_dialog(cx);
                window.defer(cx, super::notes::open);
                return;
            }
            Act::Primary => shared::auto::update_and_restart(),
            other => other
                .command()
                .and_then(|command| super::perform(command, cx)),
        };
        if let Some(line) = line {
            self.notice = Some(line.clone());
            status::set(cx, line);
        }
        cx.notify();
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        if let Some(act) = model::act_of_key(ks.key.as_str()) {
            self.press(act, window, cx);
        }
    }

    fn look(look: Look, skin: &Skin) -> (gpui_kit::Hsla, bool) {
        match look {
            Look::Plain => (skin.text, false),
            Look::Muted => (skin.muted, false),
            Look::Heading => (skin.text, true),
            Look::Accent | Look::Command => (skin.accent, look == Look::Accent),
            Look::Danger => (skin.danger, true),
        }
    }
}

impl Focusable for UpdatePanel {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for UpdatePanel {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let snap = shared::snapshot();
        let rows = model::content(&snap, shared::auto::progress());
        let buttons = model::actions(&snap);
        let hint = if snap.advisories.is_empty() {
            msg::PANEL_HINT.get()
        } else {
            security_msg::PANEL_HINT.get()
        };
        let off = snap.mode == UpdateMode::Off;
        let body = rows.into_iter().map(|row| {
            let (color, bold) = Self::look(row.look, &skin);
            div()
                .when(row.text.is_empty(), |d| d.h(zpx(8.0)))
                .pl(px(crate::zoom::scale(16.0 * f32::from(row.indent))))
                .text_sm()
                .text_color(color)
                .when(bold, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                .child(SharedString::from(row.text))
        });
        let buttons = buttons.into_iter().map(|(act, label)| {
            chip(
                ("update-act", act as usize),
                label,
                // The terminal UI's update buttons name no key (`updates/panel.rs`); the hint line does.
                "",
                true,
                false,
                &skin,
            )
            .when(act == Act::Primary, |d| {
                d.border_color(skin.accent).text_color(skin.accent)
            })
            .on_click(cx.listener(move |this, _, window, cx| this.press(act, window, cx)))
        });
        v_flex()
            .key_context("GpUpdates")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            // The dialog binds Enter to its own "confirm": here it is the main button.
            .on_action(
                cx.listener(|this, _: &Confirm, window, cx| this.press(Act::Primary, window, cx)),
            )
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(msg::PANEL_TITLE.get()),
            )
            .child(
                v_flex()
                    .id("update-body")
                    .max_h(zpx(320.0))
                    .overflow_y_scroll()
                    .gap_1()
                    .children(body),
            )
            .child(
                div()
                    .min_h(zpx(18.0))
                    .text_xs()
                    .text_color(skin.accent)
                    .child(SharedString::from(self.notice.clone().unwrap_or_default())),
            )
            .child(h_flex().gap_2().flex_wrap().children(buttons))
            .child(
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .when(off, |d| d.opacity(0.8))
                    .child(hint),
            )
    }
}

/// Shows the panel in a dialog; the open one is reused.
pub fn open(window: &mut Window, cx: &mut App) {
    if current(cx).is_some() {
        return;
    }
    let view = cx.new(UpdatePanel::new);
    cx.set_global(Open(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, window, cx| {
            let view = view.clone();
            dialog
                .close_button(true)
                .overlay_closable(true)
                // Centred, as the terminal UI's panel (`dialog_kit::centered`).
                .centered()
                .w(zpx(640.0))
                .p_0()
                .framed(
                    crate::movable::Frame::movable("updates").centered(),
                    view.clone(),
                    window,
                    cx,
                )
        }
    });
    let focus = view.read(cx).focus.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
}

/// The open panel, if any.
pub fn current(cx: &App) -> Option<Entity<UpdatePanel>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Shows `line` on the open panel too (the status line sits under the dialog's dim).
pub fn note(line: &str, cx: &mut App) {
    if let Some(panel) = current(cx) {
        panel.update(cx, |p, cx| {
            p.notice = Some(line.to_string());
            cx.notify();
        });
    }
}
