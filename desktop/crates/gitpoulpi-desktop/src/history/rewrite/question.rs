//! The question a run waits on, drawn inside the workbench as the terminal UI draws it
//! (`crates/gitpoulpi-tui/src/rewrite_view/render.rs`, `paint_question`): a framed box centred over the
//! workbench with a close cross, the prompt, then the answers as numbered rows. Up / Down move the
//! highlight, Enter answers the highlighted row, a digit answers its row, Esc leaves it unanswered; a click
//! answers a row. The signature question's last row only checks that signing works
//! (`rewrite_view/signing.rs`): the result shows under the prompt.

use gitpoulpi_core::domain::rewrite::{RewriteRefusal, SignaturePolicy, SigningCheck, Tool};
use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_i18n::M;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, Context, InteractiveElement as _, IntoElement as _, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

pub use gitpoulpi_link::rewrite_model::{AfterTrust, Question};

use super::preview_text::time_text;
use super::RewriteView;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The answers of the signature question, in order (the terminal UI's `SIGNATURE_CHOICES`); a last row
/// checks that signing works.
pub const SIGNATURE_CHOICES: [(SignaturePolicy, M); 3] = [
    (SignaturePolicy::Strip, t::Q_SIGN_STRIP),
    (SignaturePolicy::ResignSigned, t::Q_SIGN_RESIGN_SIGNED),
    (SignaturePolicy::ResignAll, t::Q_SIGN_RESIGN_ALL),
];

/// The question as the box shows it.
struct QuestionView {
    title: M,
    prompt: String,
    options: Vec<M>,
    cursor: Option<usize>,
}

/// The smoke test of signing the signature question offers.
#[derive(Default)]
pub struct SignCheck {
    pub waiting: bool,
    pub result: Option<SigningCheck>,
}

/// The install hint of a signing tool on this machine (the terminal UI's `tools::tool_hint`, for the
/// tools a signature uses).
fn signing_hint(tool: Tool) -> Option<M> {
    use gitpoulpi_i18n::msg::rewrite_tools as hint;
    let (windows, macos) = (cfg!(windows), cfg!(target_os = "macos"));
    Some(match tool {
        Tool::Gpg if windows => hint::TOOL_HINT_GPG_WINDOWS,
        Tool::Gpg if macos => hint::TOOL_HINT_GPG_MACOS,
        Tool::Gpg => hint::TOOL_HINT_GPG_LINUX,
        Tool::SshKeygen if windows => hint::TOOL_HINT_SSH_KEYGEN_WINDOWS,
        Tool::SshKeygen if macos => hint::TOOL_HINT_SSH_KEYGEN_MACOS,
        Tool::SshKeygen => hint::TOOL_HINT_SSH_KEYGEN_LINUX,
        Tool::Gpgsm if windows => hint::TOOL_HINT_GPGSM_WINDOWS,
        Tool::Gpgsm if macos => hint::TOOL_HINT_GPGSM_MACOS,
        Tool::Gpgsm => hint::TOOL_HINT_GPGSM_LINUX,
        _ => return None,
    })
}

impl RewriteView {
    pub fn question_open(&self) -> bool {
        self.question.is_some()
    }

    pub fn question(&self) -> Option<&Question> {
        self.question.as_ref()
    }

    /// Opens `question` (the run waits on it).
    pub(super) fn open_question(&mut self, question: Question, cx: &mut Context<Self>) {
        self.close_all_menus();
        self.question = Some(question);
        cx.notify();
    }

    /// What the signature question adds under its prompt: waiting, the time one signature took and the
    /// estimate for `count` commits, or the failure and the install hint.
    fn sign_check_text(&self, count: Option<u64>) -> Option<String> {
        if self.sign_check.waiting {
            return Some(t::Q_SIGN_CHECKING.get().to_string());
        }
        let check = self.sign_check.result.as_ref()?;
        Some(match check.reason {
            None => {
                let mut text = t::q_sign_check_ok(check.tool.name(), check.millis);
                if let Some(n) = count {
                    text.push(' ');
                    text.push_str(&t::q_sign_estimate(time_text(check.estimate_millis(n)), n));
                }
                text
            }
            Some(reason) => {
                let why = if check.detail.is_empty() {
                    check.tool.name().to_string()
                } else {
                    check.detail.replace('\n', " ")
                };
                let failed = t::q_sign_check_failed(why);
                match signing_hint(check.tool).filter(|_| reason == RewriteRefusal::ToolMissing) {
                    Some(hint) => format!("{failed} {}", hint.get()),
                    None => failed,
                }
            }
        })
    }

    fn question_view(&self) -> Option<QuestionView> {
        Some(match self.question.as_ref()? {
            Question::Signatures { count, cursor } => QuestionView {
                title: t::Q_SIGN_TITLE,
                prompt: {
                    let base = match count {
                        Some(n) => format!("{}  {}", t::q_sign_count(*n), t::Q_SIGN_PROMPT.get()),
                        None => t::Q_SIGN_PROMPT.get().to_string(),
                    };
                    match self.sign_check_text(*count) {
                        Some(extra) => format!("{base}  {extra}"),
                        None => base,
                    }
                },
                options: SIGNATURE_CHOICES
                    .iter()
                    .map(|(_, m)| *m)
                    .chain([t::Q_SIGN_CHECK])
                    .collect(),
                cursor: Some(*cursor),
            },
            Question::ConfirmPushed { prompt } => QuestionView {
                title: t::Q_PUSHED_TITLE,
                prompt: prompt.clone(),
                options: vec![t::Q_PUSHED_YES, t::Q_PUSHED_NO],
                cursor: Some(0),
            },
            Question::ExtractMode { cursor } => QuestionView {
                title: t::Q_EXTRACT_TITLE,
                prompt: super::paths::extract_prompt(*cursor),
                options: super::paths::EXTRACT_CHOICES
                    .iter()
                    .map(|(_, m)| *m)
                    .collect(),
                cursor: Some(*cursor),
            },
            // No answer is preselected: Enter picks nothing until a row is moved to or a digit pressed.
            Question::TrustScript { hash, cursor, .. } => QuestionView {
                title: t::Q_TRUST_TITLE,
                prompt: format!(
                    "{}  (sha256 {})",
                    t::Q_TRUST_PROMPT.get(),
                    hash.get(..12).unwrap_or(hash)
                ),
                options: vec![t::Q_TRUST_YES, t::Q_TRUST_NO],
                cursor: *cursor,
            },
        })
    }

    fn question_len(&self) -> usize {
        self.question_view().map_or(0, |q| q.options.len())
    }

    /// Answers the open question with its `choice`-th option (the terminal UI's `answer`).
    pub fn answer_question(&mut self, choice: usize, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(self.question, Some(Question::Signatures { .. }))
            && choice == SIGNATURE_CHOICES.len()
        {
            return self.check_signing(cx);
        }
        match self.question.take() {
            Some(Question::Signatures { .. }) => {
                if let Some((policy, _)) = SIGNATURE_CHOICES.get(choice) {
                    self.signatures = Some(*policy);
                    self.preview(cx);
                }
            }
            Some(Question::ExtractMode { .. }) => {
                if let Some((mode, _)) = super::paths::EXTRACT_CHOICES.get(choice) {
                    self.choose_extract_mode(*mode, window, cx);
                }
            }
            Some(Question::ConfirmPushed { .. }) if choice == 0 => self.send_apply(true, cx),
            Some(Question::TrustScript { hash, then, .. }) if choice == 0 => {
                self.trust_script(hash, then, cx)
            }
            _ => {}
        }
        cx.notify();
    }

    /// Leaves the question unanswered: nothing was sent.
    pub fn dismiss_question(&mut self, cx: &mut Context<Self>) {
        self.question = None;
        cx.notify();
    }

    /// The signature question's last row: signs a test object and shows how it went.
    fn check_signing(&mut self, cx: &mut Context<Self>) {
        if self.sign_check.waiting {
            return;
        }
        self.sign_check = SignCheck {
            waiting: true,
            result: None,
        };
        let fut = self.backend.call_typed::<SigningCheck>(
            OperationKind::RewriteCheckSigning,
            serde_json::Value::Null,
        );
        cx.spawn(async move |this, cx| {
            let answer = fut.await;
            let _ = this.update(cx, |this, cx| {
                this.sign_check = SignCheck {
                    waiting: false,
                    result: answer.ok(),
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// A key while the question is open; it takes every key (the terminal UI's `on_question_key`).
    pub(super) fn question_key(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let n = self.question_len();
        let up = matches!(key, "up" | "k");
        let step = |cursor: usize| {
            if up {
                cursor.saturating_sub(1)
            } else {
                (cursor + 1).min(n.saturating_sub(1))
            }
        };
        match key {
            "escape" => return self.dismiss_question(cx),
            "up" | "k" | "down" | "j" => match &mut self.question {
                Some(Question::Signatures { cursor, .. } | Question::ExtractMode { cursor }) => {
                    *cursor = step(*cursor)
                }
                // Nothing highlighted yet: the first move lands on the first row (or the last, going up).
                Some(Question::TrustScript { cursor, .. }) => {
                    *cursor = Some(match cursor {
                        Some(c) => step(*c),
                        None if up => n.saturating_sub(1),
                        None => 0,
                    })
                }
                _ => {}
            },
            "enter" => {
                let at = match &self.question {
                    Some(
                        Question::Signatures { cursor, .. } | Question::ExtractMode { cursor },
                    ) => *cursor,
                    Some(Question::TrustScript { cursor, .. }) => match cursor {
                        Some(c) => *c,
                        None => return,
                    },
                    _ => 0,
                };
                return self.answer_question(at, window, cx);
            }
            d if d.len() == 1 && ("1"..="9").contains(&d) => {
                let at = d.as_bytes()[0] as usize - b'1' as usize;
                if at < n {
                    return self.answer_question(at, window, cx);
                }
            }
            _ => {}
        }
        cx.notify();
    }

    /// The question box over the workbench, `None` when nothing is asked.
    pub(super) fn question_box(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        let q = self.question_view()?;
        let (hover, sel, border) = (skin.hover, skin.selection, skin.border_focused);
        let rows = q.options.iter().enumerate().map(|(i, option)| {
            div()
                .id(("rewrite-answer", i))
                .debug_selector(move || format!("rewrite-answer-{i}"))
                .px_2()
                .h(zpx(22.0))
                .flex()
                .items_center()
                .text_sm()
                .cursor_pointer()
                .hover(move |d| d.bg(hover))
                .when(q.cursor == Some(i), move |d| d.bg(sel))
                .child(format!("{}  {}", i + 1, option.get()))
                .on_click(
                    cx.listener(move |this, _, window, cx| this.answer_question(i, window, cx)),
                )
        });
        let panel = v_flex()
            .id("rewrite-question")
            .debug_selector(|| "rewrite-question".into())
            .occlude()
            .w_full()
            .max_w(zpx(620.0))
            .min_w(zpx(260.0))
            .mx(zpx(24.0))
            .bg(skin.bg)
            .border_1()
            .border_color(border)
            .rounded(zpx(3.0))
            .shadow_md()
            .child(
                h_flex()
                    .px_2()
                    .pt_1()
                    .items_center()
                    .child(div().flex_1().text_sm().child(q.title.get()))
                    .child(
                        div()
                            .id("rewrite-question-cancel")
                            .debug_selector(|| "rewrite-question-cancel".into())
                            .px_1()
                            .text_sm()
                            .text_color(skin.muted)
                            .cursor_pointer()
                            .hover(move |d| d.bg(hover))
                            .child("\u{00D7}")
                            .on_click(cx.listener(|this, _, _, cx| this.dismiss_question(cx))),
                    ),
            )
            .child(
                div()
                    .id("rewrite-question-prompt")
                    .px_2()
                    .pt_2()
                    .max_h(zpx(260.0))
                    .overflow_y_scroll()
                    .text_sm()
                    .child(q.prompt),
            )
            .child(v_flex().pt_3().pb_2().children(rows));
        // Every press outside the box is taken by it (the terminal UI's `QuestionShield`).
        Some(
            div()
                .id("rewrite-question-shield")
                .absolute()
                .inset_0()
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
                    cx.stop_propagation()
                })
                .child(panel)
                .into_any_element(),
        )
    }
}
