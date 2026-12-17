//! The sensitive-files question: a stage the daemon's staging guard refused because some files look
//! like secrets. It lists each file with its reason (a path pattern, or the kind of secret found with a
//! masked preview, never a value) and offers "Stage anyway" or "Cancel, stage nothing".
//!
//! Nothing is highlighted until an arrow key or a digit is pressed, so a stray Enter answers nothing;
//! Escape, the close control and a click outside cancel. Cancelling stages nothing, not even the
//! ordinary files of the same stage. "Show in file" (`S`, the third answer drawn as a button above the
//! two numbered ones, the palette's `Sensitive Files: Show in File`) opens the first finding in the File View, on its line, and asks again once the view
//! closes (the terminal UI's focus on a finding with `Tab` is not offered: the first one is shown).

use gitpoulpi_core::privacy::{Reason, Sensitive};
use gitpoulpi_i18n::msg::stage_guard as msg;
use gitpoulpi_link::{report_ticket, Action, StepOutcome};
use gpui_kit::{App, AppContext as _, Window};

use crate::daemon::host::SensitivePrompt;
use crate::daemon::Shared;
use crate::dialogs::{self, Choice, Spec};

/// Where a finding is: the path, with the line of a secret.
fn place_of(file: &Sensitive) -> String {
    match file.line {
        Some(n) => format!("{}:{n}", file.path),
        None => file.path.clone(),
    }
}

/// Why a file was flagged.
fn why_of(file: &Sensitive) -> String {
    match &file.reason {
        Reason::Pattern(p) => msg::reason_pattern(p),
        Reason::Secret { rule, preview } => msg::reason_secret(rule, preview),
    }
}

/// One line of the list: the path (with the line of a secret) and why it was flagged.
pub fn line_of(file: &Sensitive) -> String {
    format!("{}  -  {}", place_of(file), why_of(file))
}

/// The framed list, as the terminal UI's pane: each place once, then every reason found there on its own
/// line (`stage_guard_dialog::lines_of`).
pub fn findings_of(files: &[Sensitive]) -> Vec<(String, Vec<String>)> {
    let mut out: Vec<(String, Vec<String>)> = Vec::new();
    for file in files {
        let place = place_of(file);
        match out.iter_mut().find(|(p, _)| *p == place) {
            Some((_, why)) => why.push(why_of(file)),
            None => out.push((place, vec![why_of(file)])),
        }
    }
    out
}

/// The dialog's texts: the question, the answers (the files go in the frame, [`findings_of`]).
pub fn spec_of(_files: &[Sensitive]) -> Spec {
    Spec {
        title: msg::TITLE.get().to_string(),
        lines: vec![msg::QUESTION.get().to_string()],
        choices: vec![
            Choice::new(msg::ANSWER_STAGE.get()),
            Choice::new(msg::ANSWER_CANCEL.get()),
            // Looks at the first finding in the File View first; the question comes back afterwards. A
            // button above the numbered answers, as the terminal UI's.
            Choice::new(format!("{} [S]", msg::SHOW_IN_FILE.get())).key('s'),
        ],
        hint: msg::HINT.get().to_string(),
        highlight_first: false,
        yes_no_keys: false,
    }
}

/// The answer that looks at the first finding's file (`S`, the third answer).
pub const SHOW_IX: usize = 2;

/// The question is on screen (what `Sensitive Files: Show in File` needs).
static OPEN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The question that stepped aside for the File View, to come back when it closes.
static PEEKING: std::sync::Mutex<Option<SensitivePrompt>> = std::sync::Mutex::new(None);

fn peeking() -> std::sync::MutexGuard<'static, Option<SensitivePrompt>> {
    PEEKING.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether the sensitive-files question is waiting for an answer.
pub fn question_open() -> bool {
    OPEN.load(std::sync::atomic::Ordering::SeqCst)
}

/// The file and line the "Show in file" answer opens: the first finding.
pub fn first_finding(files: &[Sensitive]) -> Option<(String, Option<u32>)> {
    files.first().map(|f| (f.path.clone(), f.line))
}

/// `Sensitive Files: Show in File` and `S`: answers the open question with "Show in file". The status
/// line says so when no question is open.
pub fn show_in_file(window: &mut Window, cx: &mut App) -> bool {
    if !question_open() {
        return false;
    }
    dialogs::answer_open(SHOW_IX, window, cx)
}

/// The File View the question stepped aside for closed: the question is back, untouched.
pub fn peek_closed(backend: Shared, window: &mut Window, cx: &mut App) {
    let prompt = peeking().take();
    if let Some(prompt) = prompt {
        ask(prompt, backend, window, cx);
    }
}

/// Asks the person. "Stage anyway" sends the action again with sensitive files allowed, under the same
/// ticket; "Show in file" opens the first finding in the File View and asks again once it closes; every
/// other way out ends the ticket as canceled.
pub fn ask(prompt: SensitivePrompt, backend: Shared, window: &mut Window, cx: &mut App) {
    use std::sync::atomic::Ordering;
    let again_prompt = prompt.clone();
    let SensitivePrompt {
        action,
        files,
        ticket,
        ..
    } = prompt;
    let spec = spec_of(&files);
    let findings = findings_of(&files);
    let handle = window.window_handle();
    OPEN.store(true, Ordering::SeqCst);
    // The answers are numbered rows, none selected so a stray Enter answers nothing (the terminal UI's
    // `stage_guard_dialog.rs`: "1. Stage anyway", "2. Cancel, stage nothing", `cursor: None`).
    dialogs::open_list_unselected(
        window,
        cx,
        spec,
        move |ix, cx| {
            OPEN.store(false, Ordering::SeqCst);
            if ix == 0 {
                let again = Action::AllowSensitive(Box::new(action));
                backend.submitting(|link| link.submit_as(ticket, again));
                return;
            }
            if ix == SHOW_IX {
                if let Some((path, line)) = first_finding(&files) {
                    *peeking() = Some(again_prompt);
                    // After this callback: it runs inside the window's own update.
                    cx.spawn(async move |cx| {
                        let _ = cx.update_window(handle, |_, window, cx| {
                            if let Some(ws) = crate::app::workspace_of(cx) {
                                ws.update(cx, |ws, cx| {
                                    ws.show_sensitive_file(path, line, window, cx)
                                });
                            }
                        });
                    })
                    .detach();
                    return;
                }
            }
            report_ticket(ticket, StepOutcome::Canceled);
        },
        move || {
            OPEN.store(false, Ordering::SeqCst);
            report_ticket(ticket, StepOutcome::Canceled)
        },
    );
    if let Some(view) = dialogs::current(cx) {
        view.update(cx, |v, cx| v.set_findings(findings, Some(SHOW_IX), cx));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_names_the_file_its_line_and_the_reason() {
        let pattern = Sensitive {
            path: ".env".into(),
            reason: Reason::Pattern(".env".into()),
            line: None,
        };
        assert!(line_of(&pattern).starts_with(".env  -  "));
        let secret = Sensitive {
            path: "app.conf".into(),
            reason: Reason::Secret {
                rule: "github-token".into(),
                preview: "ghp_****".into(),
            },
            line: Some(12),
        };
        let line = line_of(&secret);
        assert!(line.starts_with("app.conf:12  -  "), "{line}");
        assert!(line.contains("github-token") && line.contains("ghp_****"));
        assert!(!line_of(&pattern).contains("\u{2014}"));
    }

    #[test]
    fn the_answers_are_numbered_stage_then_cancel() {
        let spec = spec_of(&[]);
        // Stage anyway, cancel, and looking at the first finding first.
        assert_eq!(spec.choices.len(), 3);
        assert_eq!(spec.choices[SHOW_IX].key, Some('s'));
        assert!(!spec.highlight_first, "a stray Enter answers nothing");
    }
}
