//! The review's boxes, the terminal's small modals (`review_view/popups.rs`), centred over the review:
//!
//! - the comment box (`ComposeBox`): a line comment, a reply, an edit of a pending comment or of a
//!   suggestion, the ✦ draft's text: its title, what it is about, whether it goes to the pending review
//!   or is posted at once, a Markdown editor (Write / Preview / Split, ✦ Write with AI), Cancel and Add to
//!   review / Post;
//! - Finish review (`FinishDialog`): how many pending comments go with it, the summary in the same
//!   editor (✦ Use AI summary after a run), the verdict as a dropdown of what the host offers, the reason
//!   Submit does nothing yet or the host's refusal in the box, and Discard review (with pending comments),
//!   Cancel and Submit review. Submit keeps the box open until the host answers; a refusal stays in it,
//!   in the danger colour.

use crate::zoom::zpx;
use gitpoulpi_hosting::ReviewEvent;
use gitpoulpi_i18n::msg::review_view as msg;
use gpui_kit::component::{h_flex, input::Textarea, text::TextView, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, FontWeight, InteractiveElement as _, IntoElement, KeyDownEvent,
    ParentElement as _, SharedString, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::model::VERDICTS;
use super::render::verdict_label;
use super::{CancelCompose, Compose, ReviewView, COMPOSE_CONTEXT};
use crate::panels::item::cards::clean;
use crate::panels::item::render::button;
use crate::theme::Skin;

/// What the summary editor shows (the terminal's `MdEditor` modes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SummaryMode {
    #[default]
    Write,
    Preview,
    Split,
}

impl ReviewView {
    /// The Finish review box is up.
    pub fn finishing(&self) -> bool {
        self.compose == Some(Compose::Finish)
    }

    /// The summary editor's mode (tests).
    /// The note on the box's bar (why Split did nothing), if any.
    pub fn summary_note(&self) -> Option<&str> {
        self.finish_note.as_deref()
    }

    pub fn summary_mode(&self) -> SummaryMode {
        self.finish_mode
    }

    /// What the box says under the verdict: the host's refusal (danger), else why Submit waits (warning).
    pub fn finish_status(&self, cx: &gpui_kit::App) -> Option<(String, bool)> {
        if self.calling {
            return Some((msg::SUBMITTING.get().to_string(), false));
        }
        if let Some(why) = &self.finish_error {
            return Some((why.clone(), true));
        }
        self.send_blocked(cx).map(|w| (w.to_string(), false))
    }

    /// The verdict list is open (tests).
    pub fn verdict_list_open(&self) -> bool {
        self.verdict_open
    }

    pub(super) fn set_summary_mode(&mut self, mode: SummaryMode, cx: &mut Context<Self>) {
        self.finish_note = None;
        if mode == SummaryMode::Split && !self.finish_split_fits.get() {
            self.finish_note = Some(
                gitpoulpi_i18n::msg::md_editor::SPLIT_NEEDS_WIDTH
                    .get()
                    .to_string(),
            );
            return cx.notify();
        }
        self.finish_mode = if self.finish_mode == mode && mode != SummaryMode::Write {
            SummaryMode::Write
        } else {
            mode
        };
        cx.notify();
    }

    fn offered_verdicts(&self) -> Vec<ReviewEvent> {
        let caps = self.loaded.as_ref().map(|l| l.host.detail.capabilities);
        VERDICTS
            .into_iter()
            .filter(|e| caps.is_some_and(|c| c.allows(*e)))
            .collect()
    }

    fn pick_verdict(&mut self, event: ReviewEvent, cx: &mut Context<Self>) {
        self.verdict_open = false;
        self.finish_error = None;
        self.set_verdict(event, cx);
    }

    /// The box's own keys: the verdict list's Up / Down / Enter / Esc while it is open, Alt+P and Alt+L for
    /// the editor's modes.
    fn finish_key(&mut self, ev: &KeyDownEvent, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if self.verdict_open {
            let offered = self.offered_verdicts();
            let at = offered.iter().position(|e| *e == self.verdict).unwrap_or(0);
            let to = match ks.key.as_str() {
                "up" => Some(at.saturating_sub(1)),
                "down" => Some((at + 1).min(offered.len().saturating_sub(1))),
                "enter" | "escape" => {
                    self.verdict_open = false;
                    cx.stop_propagation();
                    return cx.notify();
                }
                _ => None,
            };
            if let Some(e) = to.and_then(|i| offered.get(i).copied()) {
                self.set_verdict(e, cx);
                cx.stop_propagation();
            }
            return;
        }
        if ks.modifiers.alt && !ks.modifiers.control {
            let mode = match ks.key.as_str() {
                "p" => Some(SummaryMode::Preview),
                "l" => Some(SummaryMode::Split),
                _ => None,
            };
            if let Some(mode) = mode {
                self.set_summary_mode(mode, cx);
                cx.stop_propagation();
            }
        }
    }

    /// The box of what is being written, over a dimmed review. `None` while nothing is.
    pub(super) fn compose_overlay(
        &self,
        skin: &Skin,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let compose = self.compose.clone()?;
        let finishing = compose == Compose::Finish;
        let pending = self.draft.comments.len() as u64;
        let mode = self.finish_mode;
        let width = (f32::from(window.viewport_size().width) - 40.0).clamp(360.0, 700.0);
        let split_fits = width >= SPLIT_MIN_WIDTH;
        self.finish_split_fits.set(split_fits);
        // The lit mode is on the accent, without a mark (the terminal's `MdEditor` tabs).
        let mode_button = |id: &'static str, label: &str, m: SummaryMode| {
            crate::panels::item::render::lit_button(id, label.to_string(), mode == m, skin)
        };
        let modes = h_flex()
            .gap(zpx(4.0))
            .items_center()
            .child(
                mode_button(
                    "rv-finish-write",
                    gitpoulpi_i18n::msg::md_editor::MODE_WRITE.get(),
                    SummaryMode::Write,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.set_summary_mode(SummaryMode::Write, cx)),
                ),
            )
            .child(
                mode_button(
                    "rv-finish-preview",
                    gitpoulpi_i18n::msg::md_editor::MODE_PREVIEW.get(),
                    SummaryMode::Preview,
                )
                .on_click(
                    cx.listener(|this, _, _, cx| this.set_summary_mode(SummaryMode::Preview, cx)),
                ),
            )
            .child(
                mode_button(
                    "rv-finish-split",
                    gitpoulpi_i18n::msg::md_editor::MODE_SPLIT.get(),
                    SummaryMode::Split,
                )
                // Too narrow for Split: greyed, as the terminal's disabled button.
                .when(!split_fits, |d| d.opacity(0.45))
                .on_click(
                    cx.listener(|this, _, _, cx| this.set_summary_mode(SummaryMode::Split, cx)),
                ),
            )
            .child(
                div()
                    .debug_selector(|| "rv-finish-note".to_string())
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .pl(zpx(4.0))
                    .text_xs()
                    .text_color(skin.warning)
                    .children(self.finish_note.clone()),
            )
            .children(self.write_button(skin, cx));
        let text = self.composer_text(cx);
        let preview = || {
            div()
                .debug_selector(|| "rv-finish-preview-body".to_string())
                .flex_1()
                .min_w_0()
                .min_h(zpx(120.0))
                .p(zpx(6.0))
                .bg(skin.input_bg)
                .child(if text.trim().is_empty() {
                    div()
                        .text_sm()
                        .text_color(skin.muted)
                        .child(gitpoulpi_i18n::msg::md_editor::PREVIEW_EMPTY.get())
                        .into_any_element()
                } else {
                    TextView::markdown(
                        "rv-finish-md",
                        crate::util::md_alerts::labelled(&clean(&text)).into_owned(),
                    )
                    .into_any_element()
                })
        };
        let editor = div()
            .flex_1()
            .min_w_0()
            .debug_selector(|| "rv-finish-summary".to_string())
            .child(Textarea::new(&self.composer));
        let body = match mode {
            SummaryMode::Write => h_flex().child(editor).into_any_element(),
            SummaryMode::Preview => h_flex().child(preview()).into_any_element(),
            SummaryMode::Split => h_flex()
                .gap(zpx(6.0))
                .items_start()
                .child(editor)
                .child(preview())
                .into_any_element(),
        };
        let summary_head = h_flex()
            .items_center()
            .gap(zpx(8.0))
            .child(
                div()
                    .flex_1()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::FIELD_SUMMARY.get()),
            )
            .when(!self.ai.summary.trim().is_empty(), |d| {
                d.child(
                    button(
                        "rv-finish-use-summary",
                        format!(
                            "{} {}",
                            crate::agent_view::SPARK,
                            gitpoulpi_i18n::msg::review_ai::USE_SUMMARY.get()
                        ),
                        skin,
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.use_ai_summary(window, cx))),
                )
            });
        // The verdict: a dropdown of what the host offers, its list under the field.
        let offered = self.offered_verdicts();
        let verdict_field = div()
            .relative()
            .child(
                button(
                    "rv-verdict-field",
                    format!("{}  \u{25BE}", verdict_label(self.verdict)),
                    skin,
                )
                .debug_selector(|| "rv-verdict-field".to_string())
                .min_w(zpx(220.0))
                .justify_between()
                .on_click(cx.listener(|this, _, _, cx| {
                    this.verdict_open = !this.verdict_open;
                    cx.notify();
                })),
            )
            .when(self.verdict_open, |d| {
                let mut list = v_flex()
                    .debug_selector(|| "rv-verdict-list".to_string())
                    .absolute()
                    .top(zpx(26.0))
                    .left_0()
                    .min_w(zpx(220.0))
                    .p(zpx(2.0))
                    .bg(skin.dropdown_bg)
                    .border_1()
                    .border_color(skin.border_focused)
                    .rounded(zpx(3.0));
                for (i, event) in offered.iter().copied().enumerate() {
                    let on = event == self.verdict;
                    list = list.child(
                        div()
                            .id(("rv-verdict-row", i))
                            .debug_selector(move || format!("rv-verdict-row-{i}"))
                            .px(zpx(8.0))
                            .h(zpx(22.0))
                            .flex()
                            .items_center()
                            .text_xs()
                            .cursor_pointer()
                            .text_color(skin.text)
                            .when(on, |d| d.bg(skin.selection))
                            .hover(|d| d.bg(skin.hover))
                            .child(SharedString::from(format!(
                                "{} {}",
                                if on { "\u{2713}" } else { " " },
                                verdict_label(event)
                            )))
                            .on_click(
                                cx.listener(move |this, _, _, cx| this.pick_verdict(event, cx)),
                            ),
                    );
                }
                d.child(gpui_kit::deferred(list).with_priority(1))
            });
        let verdict_row = h_flex()
            .gap(zpx(8.0))
            .items_center()
            .child(
                div()
                    .w(zpx(110.0))
                    .text_xs()
                    .text_color(skin.muted)
                    .child(msg::FIELD_VERDICT.get()),
            )
            .child(verdict_field);
        let status = if finishing {
            self.finish_status(cx)
        } else {
            self.calling
                .then(|| (msg::SENDING.get().to_string(), false))
        };
        let status = status.map(|(text, danger)| {
            div()
                .debug_selector(|| "rv-finish-status".to_string())
                .text_xs()
                .text_color(if danger { skin.danger } else { skin.warning })
                .child(SharedString::from(clean(&text)))
        });
        let submit_key =
            gitpoulpi_app::keymap::current().shown(gitpoulpi_app::keymap::Action::MdEditorSubmit);
        let km = gitpoulpi_app::keymap::current();
        let mut hints = vec![
            (submit_key, msg::HINT_SUBMIT.get()),
            (
                km.shown(gitpoulpi_app::keymap::Action::MdEditorPreview),
                gitpoulpi_i18n::msg::md_editor::HINT_PREVIEW.get(),
            ),
            (
                km.shown(gitpoulpi_app::keymap::Action::MdEditorSplit),
                gitpoulpi_i18n::msg::md_editor::HINT_SPLIT.get(),
            ),
        ];
        // The comment box names Esc too.
        if !finishing {
            hints.push((msg::KEY_ESC.get().to_string(), msg::HINT_CANCEL.get()));
        }
        let mut hint_row = h_flex().flex_1().min_w_0().overflow_hidden().text_xs();
        for (i, (key, what)) in hints.into_iter().enumerate() {
            let sep = if i == 0 { "" } else { " \u{00b7} " };
            hint_row = hint_row
                .child(div().text_color(skin.muted).child(sep))
                .child(
                    div()
                        .text_color(skin.accent)
                        .child(SharedString::from(format!("{key} "))),
                )
                .child(div().text_color(skin.muted).child(what));
        }
        let blocked = self.calling || self.send_blocked(cx).is_some();
        let submit_label = match &compose {
            Compose::Finish => msg::SUBMIT_REVIEW.get(),
            Compose::Reply { .. } | Compose::Conversation => msg::POST.get(),
            _ => msg::SAVE_COMMENT.get(),
        };
        let buttons = h_flex()
            .gap(zpx(8.0))
            .items_center()
            .when(finishing && pending > 0, |d| {
                d.child(
                    button("rv-discard", msg::DISCARD_REVIEW.get().to_string(), skin).on_click(
                        cx.listener(|this, _, window, cx| this.discard_review(window, cx)),
                    ),
                )
            })
            .child(hint_row)
            .child(
                button("rv-cancel", msg::CANCEL.get().to_string(), skin)
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_compose(window, cx))),
            )
            .child(
                button("rv-send", submit_label.to_string(), skin)
                    .map(|d| {
                        if blocked {
                            d.text_color(skin.muted).cursor_default()
                        } else {
                            d.bg(skin.accent).text_color(skin.on_accent)
                        }
                    })
                    .on_click(cx.listener(|this, _, window, cx| {
                        if !this.calling {
                            this.send(window, cx)
                        }
                    })),
            );
        // What the box is for (the comment box's title, what it is about, where the text goes).
        let (title, about, note) = self.box_words(&compose);
        let dialog = v_flex()
            .id("rv-finish-dialog")
            .debug_selector(move || {
                if finishing {
                    "rv-finish-dialog".to_string()
                } else {
                    "rv-compose-box".to_string()
                }
            })
            .key_context(COMPOSE_CONTEXT)
            .on_action(cx.listener(|this, _: &CancelCompose, window, cx| {
                if this.verdict_open {
                    this.verdict_open = false;
                    return cx.notify();
                }
                if !this.write_escape(window, cx) {
                    this.cancel_compose(window, cx)
                }
            }))
            .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, _, cx| this.finish_key(ev, cx)))
            // A click in the box stays in the box.
            .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                cx.stop_propagation()
            })
            .w(px_f(width))
            .p(zpx(12.0))
            .gap(zpx(8.0))
            .bg(skin.bg)
            .border_1()
            .border_color(skin.accent)
            .rounded(zpx(4.0))
            .shadow_lg()
            .child(
                h_flex()
                    .items_center()
                    .child(
                        div()
                            .flex_1()
                            .text_sm()
                            .font_weight(FontWeight::BOLD)
                            .text_color(skin.text)
                            .child(SharedString::from(title)),
                    )
                    .child(
                        div()
                            .id("rv-finish-close")
                            .debug_selector(|| "rv-finish-close".to_string())
                            .px(zpx(4.0))
                            .text_color(skin.muted)
                            .cursor_pointer()
                            .hover(|d| d.text_color(skin.text))
                            .child("\u{00d7}")
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_compose(window, cx)),
                            ),
                    ),
            )
            .when(finishing, |d| {
                d.child(
                    div()
                        .text_xs()
                        .text_color(skin.accent)
                        .child(SharedString::from(msg::pending_summary(pending))),
                )
                .child(summary_head)
            })
            .when(!finishing, |d| {
                d.when(!about.is_empty(), |d| {
                    d.child(
                        div()
                            .debug_selector(|| "rv-compose-about".to_string())
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(about.clone())),
                    )
                })
                .when(!note.is_empty(), |d| {
                    d.child(
                        div()
                            .debug_selector(|| "rv-compose-note".to_string())
                            .text_xs()
                            .text_color(skin.warning)
                            .child(SharedString::from(note.clone())),
                    )
                })
            })
            .child(modes)
            .child(body)
            .children(self.write_panel_element())
            .when(finishing, |d| d.child(verdict_row))
            .children(status)
            .child(buttons);
        Some(
            div()
                .id("rv-finish-backdrop")
                .debug_selector(|| "rv-finish-backdrop".to_string())
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .bg(gpui_kit::hsla(0.0, 0.0, 0.0, 0.35))
                // A click outside: the one rule of the box (asks when it holds typed text).
                .on_mouse_down(
                    gpui_kit::MouseButton::Left,
                    cx.listener(|this, _, window, cx| this.cancel_compose(window, cx)),
                )
                .child(dialog)
                .into_any_element(),
        )
    }
}

impl ReviewView {
    /// The box's title, what it is about and where its text goes (the terminal's `ComposeBox::new` words).
    /// The open box's title and what it is about (`src/a.rs:12`), for tests.
    pub fn compose_words(&self) -> Option<(String, String)> {
        let compose = self.compose.as_ref()?;
        let (title, about, _) = self.box_words(compose);
        Some((title, about))
    }

    fn box_words(&self, compose: &Compose) -> (String, String, String) {
        let pending = msg::GOES_TO_PENDING.get().to_string();
        let at_once = msg::POSTS_AT_ONCE.get().to_string();
        match compose {
            // `src/a.rs:12` (or `:10-12`): what the text is about, as the terminal's box says it.
            Compose::Line { path, anchor } => (
                msg::COMPOSE_TITLE_LINE.get().to_string(),
                match anchor.start_line {
                    Some(s) if s != anchor.line => format!("{path}:{s}-{}", anchor.line),
                    _ => format!("{path}:{}", anchor.line),
                },
                pending,
            ),
            Compose::EditPending(ix) => (
                msg::COMPOSE_TITLE_EDIT.get().to_string(),
                self.draft
                    .comments
                    .get(*ix)
                    .map(|c| format!("{}:{}", c.path, c.line))
                    .unwrap_or_default(),
                pending,
            ),
            Compose::EditSuggestion(ix) => (
                gitpoulpi_i18n::msg::review_ai::COMPOSE_TITLE_SUGGESTION
                    .get()
                    .to_string(),
                self.ai
                    .items
                    .get(*ix)
                    .map(|i| match i.place {
                        Some(p) => format!("{}:{}", i.path, p.line),
                        None => i.path.clone(),
                    })
                    .unwrap_or_default(),
                pending,
            ),
            Compose::DraftText => (
                gitpoulpi_i18n::msg::review_ai::COMPOSE_TITLE_DRAFT
                    .get()
                    .to_string(),
                String::new(),
                String::new(),
            ),
            Compose::Reply { who, .. } => (
                msg::COMPOSE_TITLE_REPLY.get().to_string(),
                msg::reply_about(clean(who)),
                at_once,
            ),
            Compose::Conversation => (
                gitpoulpi_i18n::msg::item_view::NEW_COMMENT
                    .get()
                    .to_string(),
                String::new(),
                at_once,
            ),
            Compose::Finish => (
                msg::FINISH_TITLE.get().to_string(),
                String::new(),
                String::new(),
            ),
        }
    }
}

/// Narrower than this (the box's width), Split does not fit: the terminal's `SPLIT_MIN_WIDTH` of 100
/// columns, at the width of a cell.
const SPLIT_MIN_WIDTH: f32 = 840.0;

fn px_f(v: f32) -> gpui_kit::Pixels {
    gpui_kit::px(v)
}
