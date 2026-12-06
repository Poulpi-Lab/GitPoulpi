//! "What is sent": the dialog shown before an AI request leaves the machine, laid out like the terminal UI's
//! `ai_sent_dialog`: the intro, what was replaced or left out (and the repository context), the "What is
//! sent" pane (open; Alt+W or its head folds it), the "Don't show again for <action>" box, the Send and Cancel buttons and the hint.
//!
//! **No default for the dangerous direction.** Send is the focused button (the action the user asked for) but
//! nothing is sent until it is pressed; Escape, Cancel, the close control and a click outside all cancel (the
//! dropped reply reads as Cancel on the worker's side). Tab / Shift+Tab move between the pane, the box and
//! the buttons, Space toggles the box, Enter presses a button, PageUp / PageDown / Home / End scroll the pane
//! from anywhere (and the arrows while it has the focus), Alt+W shows or hides it.

use crate::movable::{FrameFill as _, Movable as _};
use gitpoulpi_ai::Prepared;
use gitpoulpi_config::AiAction;
use gitpoulpi_i18n::msg::ai_privacy as m;
use gitpoulpi_i18n::msg::rewrite_ai as pane_msg;
use gpui_kit::base::actions::Confirm;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, point, px, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, ScrollHandle,
    SharedString, StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};
use tokio::sync::oneshot;

use super::gates::SentAnswer;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The most rows the list of replaced secrets and of left-out files takes each; the rest is counted in the
/// heading (the terminal UI's `LIST_ROWS`).
const LIST_ROWS: usize = 4;

/// The most lines of the prompt the pane lists; the rest is counted.
const MAX_LINES: usize = 1500;

gpui_kit::actions!(gp_sent, [SentNext, SentPrev]);

/// Tab and Shift+Tab in the dialog (they win over the framework's focus walk).
pub fn init(cx: &mut App) {
    cx.bind_keys([
        gpui_kit::KeyBinding::new("tab", SentNext, Some("GpSent")),
        gpui_kit::KeyBinding::new("shift-tab", SentPrev, Some("GpSent")),
    ]);
}

/// The controls Tab walks, in the terminal UI's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus {
    Pane,
    Dont,
    Send,
    Cancel,
}

const ORDER: [Focus; 4] = [Focus::Pane, Focus::Dont, Focus::Send, Focus::Cancel];

/// A control character is shown as `\x1b`, never raw: the text under review must not be able to hide itself.
fn visible(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\t' => out.push_str("    "),
            c if c.is_control() => out.push_str(&format!("\\x{:02x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

/// "KB" with one decimal, like the settings rows say sizes (the terminal UI's `size_text` here).
fn size_text(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    }
}

/// The rows above the pane: what was replaced and what was left out, or that nothing was. `true` marks a
/// heading.
pub fn summary_rows(action: AiAction, sent: &Prepared) -> Vec<(String, bool)> {
    let mut rows: Vec<(String, bool)> = Vec::new();
    if sent.redactions.is_empty() && sent.excluded_files.is_empty() {
        rows.push((m::NOTHING_REMOVED.get().to_string(), false));
        context_rows(action, sent, &mut rows);
        return rows;
    }
    if !sent.redactions.is_empty() {
        rows.push((m::redactions_heading(sent.redactions.len() as u64), true));
        for r in sent.redactions.iter().take(LIST_ROWS) {
            rows.push((
                format!("  {}", m::redaction_row(&r.rule, &r.preview)),
                false,
            ));
        }
    }
    if !sent.excluded_files.is_empty() {
        rows.push((m::excluded_heading(sent.excluded_files.len() as u64), true));
        for f in sent.excluded_files.iter().take(LIST_ROWS) {
            rows.push((format!("  {}", visible(f)), false));
        }
    }
    context_rows(action, sent, &mut rows);
    rows
}

/// The repository context of the request: each part with its size and whether it was kept from an earlier
/// draft, the total against the limit, what was cut or left out, or, for a local agent, what it reads with;
/// and the reminder that the AI only drafts.
fn context_rows(action: AiAction, sent: &Prepared, rows: &mut Vec<(String, bool)>) {
    let draft_only = matches!(action, AiAction::HostingReply | AiAction::IssueBody);
    if let Some(context) = &sent.context {
        let summary = &context.summary;
        rows.push((m::CTX_HEADING.get().to_string(), true));
        if let Some(agent) = &summary.agent {
            rows.push((format!("  {}", m::ctx_agent(&agent.tools)), false));
            rows.push((
                format!("  {}", m::ctx_folder(visible(&agent.folder))),
                false,
            ));
            match agent.session.as_str() {
                "started" => rows.push((format!("  {}", m::CTX_SESSION_STARTED.get()), false)),
                "continued" => rows.push((format!("  {}", m::CTX_SESSION_CONTINUED.get()), false)),
                _ => {}
            }
        } else {
            rows.push((
                format!(
                    "  {}",
                    m::ctx_size(size_text(summary.total), size_text(summary.budget))
                ),
                false,
            ));
            for part in summary.parts.iter().take(LIST_ROWS) {
                let label = visible(&part.label);
                let size = size_text(part.bytes);
                let row = if part.reused {
                    m::ctx_part_reused(label, size)
                } else {
                    m::ctx_part(label, size)
                };
                rows.push((format!("  {row}"), false));
            }
            let more = summary.parts.len().saturating_sub(LIST_ROWS);
            if more > 0 {
                rows.push((format!("  {}", m::ctx_more(more as u64)), false));
            }
            for cut in summary.cuts.iter().take(2) {
                rows.push((format!("  {}", m::ctx_cut(visible(&cut.what))), false));
            }
            if !summary.left_out.is_empty() {
                let files: Vec<String> = summary.left_out.iter().map(|f| visible(f)).collect();
                rows.push((format!("  {}", m::ctx_left_out(files.join(", "))), false));
            }
        }
    }
    if draft_only {
        rows.push((m::CTX_DRAFT_ONLY.get().to_string(), false));
    }
}

/// The pane's lines: the system text, then the repository text, then the user text, each under its heading
/// (`true` marks a heading), the terminal UI's `pane_lines`.
pub fn pane_lines(sent: &Prepared) -> Vec<(String, bool)> {
    let mut lines: Vec<(String, bool)> = Vec::new();
    let section = |lines: &mut Vec<(String, bool)>, heading: &str, text: &str| {
        lines.push((heading.to_string(), true));
        for line in text.split('\n') {
            lines.push((visible(line), false));
        }
    };
    section(&mut lines, pane_msg::DLG_SENT_SYSTEM.get(), &sent.system);
    if let Some(context) = sent.context.as_ref().filter(|c| !c.text.is_empty()) {
        lines.push((String::new(), false));
        section(&mut lines, m::CTX_PANE.get(), &context.text);
    }
    lines.push((String::new(), false));
    section(&mut lines, pane_msg::DLG_SENT_USER.get(), &sent.user_text());
    if lines.len() > MAX_LINES {
        let more = lines.len() - MAX_LINES;
        lines.truncate(MAX_LINES);
        lines.push((format!("... ({more} more lines)"), false));
    }
    lines
}

/// The open dialog, for the tests.
struct Open(WeakEntity<SentView>);
impl Global for Open {}

pub struct SentView {
    action: AiAction,
    via: String,
    label: String,
    sent: Prepared,
    dont_show: bool,
    focus: Focus,
    pane_open: bool,
    hover: Option<Focus>,
    scroll: ScrollHandle,
    reply: Option<oneshot::Sender<SentAnswer>>,
    focus_handle: FocusHandle,
}

impl SentView {
    pub fn title(&self) -> String {
        format!("{} {}", super::SPARK, m::title(&self.via))
    }

    pub fn summary(&self) -> Vec<(String, bool)> {
        summary_rows(self.action, &self.sent)
    }

    pub fn lines(&self) -> Vec<(String, bool)> {
        pane_lines(&self.sent)
    }

    pub fn focus(&self) -> Focus {
        self.focus
    }

    pub fn pane_open(&self) -> bool {
        self.pane_open
    }

    pub fn dont_show(&self) -> bool {
        self.dont_show
    }

    fn toggle_pane(&mut self, cx: &mut Context<Self>) {
        self.pane_open = !self.pane_open;
        self.scroll.set_offset(point(px(0.), px(0.)));
        cx.notify();
    }

    fn step_focus(&mut self, delta: isize, cx: &mut Context<Self>) {
        let at = ORDER.iter().position(|f| *f == self.focus).unwrap_or(0) as isize;
        self.focus = ORDER[(at + delta).rem_euclid(ORDER.len() as isize) as usize];
        cx.notify();
    }

    /// Scrolls the pane by `delta` lines (clamped to the last layout).
    pub fn scroll_by(&mut self, delta: f32, cx: &mut Context<Self>) {
        let max: f32 = self.scroll.max_offset().y.into();
        let now: f32 = self.scroll.offset().y.into();
        let y = (now - delta * ROW_PX).clamp(-max, 0.0);
        self.scroll.set_offset(point(px(0.), px(y)));
        cx.notify();
    }

    /// Answers the question and closes the dialog. Ticking the box only counts on a Send.
    pub fn resolve(&mut self, send: bool, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(tx) = self.reply.take() {
            let answer = match (send, self.dont_show) {
                (false, _) => SentAnswer::Cancel,
                (true, false) => SentAnswer::Send,
                (true, true) => SentAnswer::SendAndHide,
            };
            if answer == SentAnswer::SendAndHide {
                super::questions::remember_off(self.action);
            }
            let _ = tx.send(answer);
        }
        window.close_dialog(cx);
    }

    /// The answer a test (or a palette-less caller) gives: 0 Send, 1 Send with the box ticked, 2 Cancel.
    pub fn answer_index(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        match ix {
            0 => self.resolve(true, window, cx),
            1 => {
                self.dont_show = true;
                self.resolve(true, window, cx)
            }
            _ => self.resolve(false, window, cx),
        }
    }

    /// What Enter, Space or a click does on `focus`.
    pub fn press(&mut self, focus: Focus, window: &mut Window, cx: &mut Context<Self>) {
        self.focus = focus;
        match focus {
            Focus::Pane => self.toggle_pane(cx),
            Focus::Dont => {
                self.dont_show = !self.dont_show;
                cx.notify();
            }
            Focus::Send => self.resolve(true, window, cx),
            Focus::Cancel => self.resolve(false, window, cx),
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        let key = ks.key.as_str();
        if ks.modifiers.alt && !ks.modifiers.control && key == "w" {
            return self.toggle_pane(cx);
        }
        if ks.modifiers.control || ks.modifiers.platform {
            return;
        }
        match key {
            "tab" => return self.step_focus(if ks.modifiers.shift { -1 } else { 1 }, cx),
            "escape" => return self.resolve(false, window, cx),
            "pageup" | "pagedown" | "home" | "end" if self.pane_open => {
                return self.scroll_key(key, cx);
            }
            _ => {}
        }
        if ks.modifiers.alt {
            return;
        }
        match self.focus {
            Focus::Pane => {
                if !self.pane_open {
                    if matches!(key, "enter" | "space" | "right") {
                        self.toggle_pane(cx);
                    }
                } else if matches!(key, "enter" | "left") {
                    self.toggle_pane(cx);
                } else {
                    self.scroll_key(key, cx);
                }
            }
            Focus::Dont => match key {
                "enter" | "space" => {
                    self.dont_show = !self.dont_show;
                    cx.notify();
                }
                "down" | "right" => self.step_focus(1, cx),
                "up" | "left" => self.step_focus(-1, cx),
                _ => {}
            },
            Focus::Send | Focus::Cancel => match key {
                "enter" | "space" => self.press(self.focus, window, cx),
                "right" | "down" => self.step_focus(1, cx),
                "left" | "up" => self.step_focus(-1, cx),
                _ => {}
            },
        }
    }

    fn scroll_key(&mut self, key: &str, cx: &mut Context<Self>) {
        let page = (self.scroll.bounds().size.height / px(ROW_PX)).max(2.0) - 1.0;
        match key {
            "up" | "k" => self.scroll_by(-1.0, cx),
            "down" | "j" => self.scroll_by(1.0, cx),
            "pageup" => self.scroll_by(-page, cx),
            "pagedown" | "space" => self.scroll_by(page, cx),
            "home" => self.scroll_by(-1e6, cx),
            "end" => self.scroll_by(1e6, cx),
            _ => {}
        }
    }
}

/// One line of the pane, in pixels (before zoom).
const ROW_PX: f32 = 18.0;

impl Focusable for SentView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for SentView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        // The open pane takes the room the window gives, as the terminal UI's dialog grows to the screen.
        let pane_max = (window.viewport_size().height * 0.55).max(zpx(320.0));
        let me = cx.entity().downgrade();
        let sized = crate::movable::is_sized(cx, "ai_sent");
        let focus = self.focus;
        let ring = |on: bool| if on { skin.accent } else { skin.border };
        let summary = self.summary();
        let lines = self.lines();
        let mark = if self.pane_open {
            "\u{25BE}"
        } else {
            "\u{25B8}"
        };
        let head = {
            let (me_click, me_hover) = (me.clone(), me.clone());
            h_flex()
                .id("sent-pane-head")
                .debug_selector(|| "sent-pane-head".into())
                .w_full()
                .px_2()
                .h(zpx(26.0))
                .items_center()
                .justify_between()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(ring(focus == Focus::Pane))
                .bg(skin.hover)
                .cursor_pointer()
                .text_sm()
                .font_weight(gpui_kit::FontWeight::BOLD)
                .text_color(if focus == Focus::Pane {
                    skin.accent
                } else {
                    skin.text
                })
                .child(format!("{mark} {}", pane_msg::DLG_SENT_LABEL.get()))
                .child(
                    div()
                        .text_xs()
                        .font_weight(gpui_kit::FontWeight::NORMAL)
                        .text_color(skin.muted)
                        .child(pane_msg::DLG_SENT_KEY.get()),
                )
                .on_click(move |_, window, cx| {
                    let _ = me_click.update(cx, |this, cx| this.press(Focus::Pane, window, cx));
                })
                .on_hover(move |on, _, cx| {
                    let _ = me_hover.update(cx, |this, cx| {
                        this.hover = on.then_some(Focus::Pane);
                        cx.notify();
                    });
                })
        };
        let button = |id: &'static str, which: Focus, label: String, primary: bool| {
            let me = me.clone();
            div()
                .id(id)
                .debug_selector(move || id.to_string())
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(if focus == which {
                    skin.text
                } else if primary {
                    skin.accent
                } else {
                    skin.border
                })
                .text_sm()
                .text_color(if primary { skin.on_accent } else { skin.text })
                .cursor_pointer()
                // Send is the terminal UI's lit button: filled with the accent.
                .when(primary, |d| d.bg(skin.accent))
                .when(!primary, |d| d.hover(|d| d.bg(skin.hover)))
                .child(label)
                .on_click(move |_, window, cx| {
                    let _ = me.update(cx, |this, cx| this.press(which, window, cx));
                })
        };
        let me_dont = me.clone();
        let dont = h_flex()
            .id("sent-dont")
            .debug_selector(|| "sent-dont".into())
            .gap_2()
            .items_center()
            .px_1()
            .h(zpx(24.0))
            .rounded(zpx(3.0))
            // A plain check box row, as the terminal's; the ring shows only while it has the keyboard.
            .border_1()
            .border_color(if focus == Focus::Dont {
                skin.accent
            } else {
                gpui_kit::transparent_black()
            })
            .cursor_pointer()
            .text_sm()
            .child(crate::check::Checkbox::new("sent-dont-box").checked(self.dont_show))
            .child(m::dont_show(&self.label))
            .on_click(move |_, window, cx| {
                let _ = me_dont.update(cx, |this, cx| this.press(Focus::Dont, window, cx));
            });
        v_flex()
            .key_context("GpSent")
            .track_focus(&self.focus_handle)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            // Tab is the framework's focus walk unless the view binds it: here it walks the pane, the box
            // and the buttons, like the terminal UI's.
            .on_action(cx.listener(|this, _: &SentNext, _, cx| this.step_focus(1, cx)))
            .on_action(cx.listener(|this, _: &SentPrev, _, cx| this.step_focus(-1, cx)))
            // The dialog binds Enter to its own "confirm"; the key handler above reads Enter itself.
            .on_action(cx.listener(|this, _: &Confirm, window, cx| {
                // Enter presses the focused control.
                this.press(this.focus, window, cx);
            }))
            .w_full()
            .fills_frame()
            .p_3()
            .gap_2()
            .child(
                div()
                    .debug_selector(|| "sent-title".into())
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::SEMIBOLD)
                    .child(self.title()),
            )
            .child(
                div()
                    .debug_selector(|| "sent-intro".into())
                    .text_sm()
                    .child(m::INTRO.get()),
            )
            .child(
                v_flex()
                    .debug_selector(|| "sent-summary".into())
                    .text_sm()
                    .children(summary.into_iter().map(|(text, heading)| {
                        div()
                            .when(heading, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                            .when(!heading, |d| d.text_color(skin.muted))
                            .child(SharedString::from(text))
                    })),
            )
            .child(head)
            .when(self.pane_open, |d| {
                d.child(
                    v_flex()
                        .id("sent-body")
                        .debug_selector(|| "sent-body".into())
                        .track_scroll(&self.scroll)
                        // As tall as its text up to about half the window; sized by the user, it takes the
                        // frame's room.
                        .map(|d| if sized { d.flex_1() } else { d.max_h(pane_max) })
                        .min_h(zpx(4.0 * ROW_PX))
                        .overflow_y_scroll()
                        .p_1()
                        .rounded(zpx(3.0))
                        .bg(skin.hover)
                        .text_sm()
                        .children(lines.into_iter().enumerate().map(|(ix, (text, heading))| {
                            // `flex_none`: a wrapped line keeps its height in the capped, scrolling pane
                            // instead of being squeezed under the next one.
                            div()
                                .debug_selector(move || format!("sent-line-{ix}"))
                                .flex_none()
                                .min_h(zpx(ROW_PX))
                                .when(heading, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
                                .child(SharedString::from(text))
                        })),
                )
            })
            .child(dont)
            .child(
                h_flex()
                    .gap_2()
                    .child(button(
                        "sent-send",
                        Focus::Send,
                        format!("{} {}", super::SPARK, m::SEND.get()),
                        true,
                    ))
                    .child(button(
                        "sent-cancel",
                        Focus::Cancel,
                        m::CANCEL.get().to_string(),
                        false,
                    )),
            )
            .child(
                div()
                    .debug_selector(|| "sent-hint".into())
                    .text_xs()
                    .text_color(skin.muted)
                    .child(m::HINT.get()),
            )
    }
}

/// Opens "What is sent" for one request; the worker waits on `reply`.
pub fn open(
    action: AiAction,
    via: String,
    label: String,
    sent: &Prepared,
    reply: oneshot::Sender<SentAnswer>,
    window: &mut Window,
    cx: &mut App,
) {
    let view: Entity<SentView> = cx.new(|cx| SentView {
        action,
        via,
        label,
        sent: sent.clone(),
        dont_show: false,
        focus: Focus::Send,
        // Open from the start, as the terminal UI's (`pane.open = true` in its `confirm`).
        pane_open: true,
        hover: None,
        scroll: ScrollHandle::new(),
        reply: Some(reply),
        focus_handle: cx.focus_handle(),
    });
    cx.set_global(Open(view.downgrade()));
    let held = view.clone();
    window.open_dialog(cx, move |dialog, window, cx| {
        let view = held.clone();
        dialog
            .close_button(true)
            .overlay_closable(true)
            .w(zpx(800.0))
            .p_0()
            .framed(
                crate::movable::Frame::resizable("ai_sent", 50, 12),
                view.clone(),
                window,
                cx,
            )
    });
    let focus = view.read(cx).focus_handle.clone();
    window.defer(cx, move |window, cx| focus.focus(window, cx));
}

/// The open "What is sent" dialog, if any.
pub fn current(cx: &App) -> Option<Entity<SentView>> {
    cx.try_global::<Open>()
        .and_then(|o| o.0.upgrade())
        .filter(|v| v.read(cx).reply.is_some())
}
