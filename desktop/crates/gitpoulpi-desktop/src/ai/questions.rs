//! The two dialogs a request can open in the window that asked: "What is sent" (the real cleaned prompt,
//! what was replaced or left out, Send / Send and do not ask again / Cancel) and "Over the AI limit"
//! (Send all / Send truncated / Open setting / Cancel).
//!
//! **No default for the dangerous direction.** Nothing is highlighted, so a stray Enter answers nothing;
//! Escape, the close control and a click outside all cancel (the worker reads a dropped reply as Cancel).
//! Every answer has a number key.

use std::cell::RefCell;
use std::rc::Rc;

use gitpoulpi_ai::{Cut, LimitAnswer, Part, Prepared};
use gitpoulpi_config::AiAction;
use gitpoulpi_i18n::msg;
use gpui_kit::{App, Window};
use tokio::sync::oneshot;

use super::gates::{Question, SentAnswer};
use crate::dialogs::{self, Choice, Spec};

/// The most lines of the prompt the dialog lists; the rest is counted.
const MAX_LINES: usize = 1500;

/// Opens the dialog for `question`.
pub fn ask(question: Question, window: &mut Window, cx: &mut App) {
    match question {
        Question::Sent {
            action,
            via,
            label,
            sent,
            reply,
        } => ask_sent(action, &via, &label, &sent, reply, window, cx),
        Question::Limit { cuts, reply } => ask_limit(&cuts, reply, window, cx),
    }
}

/// The lines "What is sent" shows: what was cleaned, then the system text and the message.
pub fn sent_lines(sent: &Prepared) -> Vec<String> {
    use msg::ai_privacy as m;
    let mut lines = vec![m::INTRO.get().to_string()];
    if sent.redactions.is_empty() && sent.excluded_files.is_empty() {
        lines.push(m::NOTHING_REMOVED.get().to_string());
    }
    if !sent.redactions.is_empty() {
        lines.push(m::redactions_heading(sent.redactions.len() as u64));
        for r in &sent.redactions {
            lines.push(format!("  {}", m::redaction_row(&r.rule, &r.preview)));
        }
    }
    if !sent.excluded_files.is_empty() {
        lines.push(m::excluded_heading(sent.excluded_files.len() as u64));
        for f in &sent.excluded_files {
            lines.push(format!("  {f}"));
        }
    }
    let mut body = Vec::new();
    body.push("---".to_string());
    body.extend(sent.system.lines().map(str::to_string));
    if let Some(context) = &sent.context {
        body.push("---".to_string());
        body.push(m::CTX_PANE.get().to_string());
        body.extend(context.text.lines().map(str::to_string));
    }
    body.push("---".to_string());
    body.extend(sent.user_text().lines().map(visible));
    if body.len() > MAX_LINES {
        let more = body.len() - MAX_LINES;
        body.truncate(MAX_LINES);
        body.push(format!("... ({more} more lines)"));
    }
    lines.extend(body);
    lines
}

/// A control character is shown as `\x1b`: the text under review must not be able to hide itself.
fn visible(line: &str) -> String {
    line.chars()
        .map(|c| match c {
            '\t' => "    ".to_string(),
            c if c.is_control() => format!("\\x{:02x}", c as u32),
            c => c.to_string(),
        })
        .collect()
}

/// Remembers `[ai.sent_preview] <action> = false` in `config.toml`.
fn remember_off(action: AiAction) {
    if let Some(path) = gitpoulpi_config::ConfigPaths::discover().map(|p| p.config_file()) {
        let _ = gitpoulpi_config::set_in_file(
            &path,
            &format!("ai.sent_preview.{}", action.key()),
            "false",
        );
    }
}

type Reply<T> = Rc<RefCell<Option<oneshot::Sender<T>>>>;

fn answer<T>(reply: &Reply<T>, value: T) {
    if let Some(tx) = reply.borrow_mut().take() {
        let _ = tx.send(value);
    }
}

fn ask_sent(
    action: AiAction,
    via: &str,
    label: &str,
    sent: &Prepared,
    reply: oneshot::Sender<SentAnswer>,
    window: &mut Window,
    cx: &mut App,
) {
    use msg::ai_privacy as m;
    let reply: Reply<SentAnswer> = Rc::new(RefCell::new(Some(reply)));
    let (on_answer, on_dismiss) = (reply.clone(), reply);
    dialogs::open(
        window,
        cx,
        Spec {
            title: m::title(via),
            lines: sent_lines(sent),
            choices: vec![
                Choice::new(m::SEND.get()),
                Choice::new(m::dont_show(label)),
                Choice::new(m::CANCEL.get()),
            ],
            hint: m::HINT.get().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        },
        move |ix, _| match ix {
            0 => answer(&on_answer, SentAnswer::Send),
            1 => {
                remember_off(action);
                answer(&on_answer, SentAnswer::SendAndHide)
            }
            _ => answer(&on_answer, SentAnswer::Cancel),
        },
        // Dropping the sender is a Cancel to the worker.
        move || drop(on_dismiss.borrow_mut().take()),
    );
}

/// "1.2 KB (1234 bytes)".
pub fn size_text(bytes: usize) -> String {
    if bytes >= 1_000_000 {
        format!("{:.1} MB ({bytes} bytes)", bytes as f64 / 1_000_000.0)
    } else if bytes >= 1_000 {
        format!("{:.1} KB ({bytes} bytes)", bytes as f64 / 1_000.0)
    } else {
        format!("{bytes} bytes")
    }
}

/// One line per cut: what it is, its size, the limit and the setting.
pub fn cut_line(cut: &Cut) -> String {
    use msg::ai_limits as m;
    let (size, limit) = (size_text(cut.bytes), size_text(cut.limit));
    let name = cut.detail.as_str();
    let key = cut.setting;
    match cut.part {
        Part::Diff => m::part_diff(size, limit, key),
        Part::SplitHunks => m::part_hunks(size, limit, key),
        Part::ReviewDiff => m::part_review_diff(name, size, limit, key),
        Part::ReviewFile => m::part_review_file(name, size, limit, key),
        Part::ReviewText => m::part_review_text(size, limit, key),
        Part::ReviewThreads => m::part_review_threads(size, limit, key),
        Part::ContextFile => m::part_context_file(name, size, limit, key),
        Part::ContextTotal => m::part_context_total(name, size, limit, key),
        Part::ReplyConversation => m::part_reply_conversation(size, limit, key),
    }
}

fn ask_limit(cuts: &[Cut], reply: oneshot::Sender<LimitAnswer>, window: &mut Window, cx: &mut App) {
    use msg::ai_limits as m;
    let setting = cuts
        .first()
        .map(|c| c.setting)
        .unwrap_or("ai.limits.diff_bytes");
    let mut lines = vec![m::TRUNCATE_INTRO.get().to_string()];
    lines.extend(cuts.iter().map(|c| format!("- {}", cut_line(c))));
    lines.push(m::TRUNCATE_OUTRO.get().to_string());
    let reply: Reply<LimitAnswer> = Rc::new(RefCell::new(Some(reply)));
    let (on_answer, on_dismiss) = (reply.clone(), reply);
    dialogs::open(
        window,
        cx,
        Spec {
            title: m::TRUNCATE_TITLE.get().to_string(),
            lines,
            choices: vec![
                Choice::new(m::SEND_ALL.get()),
                Choice::new(m::SEND_TRUNCATED.get()),
                Choice::new(m::OPEN_SETTING.get()),
                Choice::new(msg::dialog::CANCEL.get()),
            ],
            hint: msg::ai_privacy::HINT.get().to_string(),
            highlight_first: false,
            yes_no_keys: false,
        },
        move |ix, cx| match ix {
            0 => answer(&on_answer, LimitAnswer::SendAll),
            1 => answer(&on_answer, LimitAnswer::SendTruncated),
            2 => {
                // The request stops; Settings opens on the limit.
                answer(&on_answer, LimitAnswer::Cancel);
                open_setting(setting, cx);
            }
            _ => answer(&on_answer, LimitAnswer::Cancel),
        },
        move || drop(on_dismiss.borrow_mut().take()),
    );
}

fn open_setting(key: &'static str, cx: &mut App) {
    if let Some(window) = cx.active_window().or_else(|| cx.windows().first().copied()) {
        let _ = window.update(cx, |_, window, cx| {
            crate::settings::open_key(key, window, cx);
        });
    }
}
