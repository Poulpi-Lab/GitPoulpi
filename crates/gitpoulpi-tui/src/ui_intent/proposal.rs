//! An agent's proposals (see the mcp-show-ui design section
//! 11): what the process remembers about them, so `ui state` can tell the
//! agent what the user decided, across a tab switch too.
//!
//! - the **active** proposal: the one whose dialog is open, pre-filled;
//! - the **records**: the last few proposals and their status.
//!
//! The dialogs' own confirm paths call [`confirmed`]; nothing here can submit
//! anything. The window watches the dialog each tick
//! (`event_loop/window/agent_propose.rs`) and settles the record when it
//! closes: confirmed (unchanged or edited) or rejected.

use crate::th;
use std::sync::Mutex;

use gitpoulpi_core::domain::Oid;
use gitpoulpi_i18n::msg::ui_intent as msg;
use gitpoulpi_ipc::ui::{ProposalRecord, ProposalStatus};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

pub(crate) use gitpoulpi_link::ui_viewer::proposals::{
    split_text, verdict, Active, Dialog, Proposals,
};

/// The process' proposals: the terminal UI has one window at a time.
static PROPOSALS: Proposals = Proposals::new();

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sets (or adds) proposal `id`'s status.
pub(crate) fn record(id: &str, kind: &str, client: &str, status: ProposalStatus) {
    PROPOSALS.record(id, kind, client, status);
}

/// Changes the status of a recorded proposal (a settled one stays settled).
pub(crate) fn settle(id: &str, status: ProposalStatus) {
    PROPOSALS.settle(id, status);
}

/// The records, newest first (`ui state`).
pub(crate) fn records() -> Vec<ProposalRecord> {
    PROPOSALS.records()
}

/// A proposal's dialog just opened.
pub(crate) fn open(active: Active) {
    PROPOSALS.open(active);
}

/// Sets the text the open proposal's dialog first showed.
pub(crate) fn set_proposed(text: &str) {
    PROPOSALS.set_proposed(text);
}

/// The proposal whose dialog is open, if any.
pub(crate) fn active() -> Option<Active> {
    PROPOSALS.active()
}

/// Ends the active proposal (the window settled it).
pub(crate) fn close() -> Option<Active> {
    PROPOSALS.close()
}

/// A dialog's confirm path: the user confirmed `text`.
pub(crate) fn confirmed(dialog: Dialog, text: &str) {
    PROPOSALS.confirmed(dialog, text);
}

/// The Reword popup's confirm path: `action` is what it submits.
pub(crate) fn reword_confirmed(action: &crate::daemon_link::Action) {
    if let crate::daemon_link::Action::Reword { commit, message } = action {
        confirmed(Dialog::Reword(*commit), message);
    }
}

/// The split editor's submit path: `action` is what it submits.
pub(crate) fn split_confirmed(action: &crate::daemon_link::Action) {
    if let crate::daemon_link::Action::SplitCommit { req } = action {
        confirmed(Dialog::Split(req.commit), &split_text(&req.parts));
    }
}

/// The message an open tag proposal suggests for the annotated tag at `at`.
pub(crate) fn tag_message(at: Oid) -> Option<String> {
    PROPOSALS.tag_message(at)
}

/// Whether Enter in the ref-name box must be ignored.
pub(crate) fn guards_enter() -> bool {
    PROPOSALS.guards_enter()
}

/// Whether a proposed sequence run waits for the user's answer.
pub(crate) fn sequence_pending() -> bool {
    PROPOSALS.sequence_pending()
}

/// The user pressed Run on the sequence banner.
pub(crate) fn run_sequence() {
    PROPOSALS.run_sequence();
}

/// The user dismissed the sequence banner.
pub(crate) fn dismiss_sequence() {
    PROPOSALS.dismiss_sequence();
}

/// The two buttons of the sequence banner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BannerButton {
    Run,
    Dismiss,
}

static BANNER_HITS: Mutex<Vec<(ratatui::layout::Rect, BannerButton)>> = Mutex::new(Vec::new());

/// The banner button under a click, from the last paint.
pub(crate) fn banner_hit(column: u16, row: u16) -> Option<BannerButton> {
    lock(&BANNER_HITS)
        .iter()
        .find(|(r, _)| r.contains(ratatui::layout::Position::new(column, row)))
        .map(|(_, b)| *b)
}

/// The "✦ Proposed by" line drawn while a proposal's dialog is open.
pub(crate) fn banner() -> Option<String> {
    let active = active()?;
    let confirm = match active.dialog {
        Dialog::Sequence => {
            let km = crate::keymap::current();
            let accept = format!(
                "{} {}",
                km.shown(crate::keymap::Action::GlobalNavPrefix),
                km.shown_key(crate::keymap::Action::NavAgentShow)
            );
            return Some(format!(
                "{} {}",
                crate::theme::AI_SPARK,
                msg::banner_sequence(&active.client, &active.what, accept)
            ));
        }
        Dialog::Reword(_) => {
            msg::accepts_key(crate::keymap::current().shown(crate::keymap::Action::RewordApply))
        }
        Dialog::Split(_) => {
            msg::accepts_key(crate::keymap::current().shown(crate::keymap::Action::ComposeApply))
        }
        Dialog::CommitMessage => msg::ACCEPTS_COMMIT.get().into(),
        Dialog::Branch(_) | Dialog::Tag(_) => msg::ACCEPTS_ENTER.get().into(),
        Dialog::Conflict => msg::accepts_key(
            crate::keymap::current().shown(crate::keymap::Action::MergeSaveResolve),
        ),
        Dialog::Rewrite => {
            msg::accepts_key(crate::keymap::current().shown(crate::keymap::Action::RewriteApply))
        }
    };
    let text = if active.dialog == Dialog::CommitMessage {
        msg::banner(&active.client, &active.what, confirm)
    } else {
        msg::banner_esc(&active.client, &active.what, confirm)
    };
    Some(format!("{} {text}", crate::theme::AI_SPARK))
}

/// Draws [`banner`] at the right of the row above the chip's (the chip and
/// the toast keep their own row), in the AI purple.
pub(crate) fn render_banner(frame: &mut ratatui::Frame<'_>, area: ratatui::layout::Rect) {
    lock(&BANNER_HITS).clear();
    let Some(text) = banner() else {
        return;
    };
    let text = format!(" {text} ");
    let sequence = sequence_pending();
    // The sequence banner carries its two buttons after the words.
    let (run, dismiss) = (
        format!(" {} ", msg::BUTTON_RUN.get()),
        format!(" {} ", msg::BUTTON_DISMISS.get()),
    );
    let buttons_width = if sequence {
        (crate::ui_kit::display_width(&run) + crate::ui_kit::display_width(&dismiss) + 2) as u16
    } else {
        0
    };
    let text_width = crate::ui_kit::display_width(&text) as u16;
    let width = (text_width + buttons_width).min(area.width);
    let rect = ratatui::layout::Rect::new(area.right() - width, area.bottom() - 3, width, 1);
    frame.render_widget(crate::wide_edge::Clear, rect);
    if sequence {
        let style = Style::default()
            .fg(th().ui.on_button)
            .bg(th().chrome.proposal_bg)
            .add_modifier(Modifier::BOLD);
        let button = Style::default().fg(th().ui.on_button).bg(th().ui.button);
        let room = width.saturating_sub(buttons_width);
        frame.render_widget(
            ratatui::widgets::Paragraph::new(text).style(style),
            ratatui::layout::Rect::new(rect.x, rect.y, room, 1),
        );
        let run_rect = ratatui::layout::Rect::new(
            rect.x + room + 1,
            rect.y,
            crate::ui_kit::display_width(&run) as u16,
            1,
        );
        let dismiss_rect = ratatui::layout::Rect::new(
            run_rect.right() + 1,
            rect.y,
            crate::ui_kit::display_width(&dismiss) as u16,
            1,
        );
        frame.render_widget(
            ratatui::widgets::Paragraph::new(run).style(button),
            run_rect,
        );
        frame.render_widget(
            ratatui::widgets::Paragraph::new(dismiss).style(button),
            dismiss_rect,
        );
        let mut hits = lock(&BANNER_HITS);
        hits.push((run_rect, BannerButton::Run));
        hits.push((dismiss_rect, BannerButton::Dismiss));
        return;
    }
    frame.render_widget(
        ratatui::widgets::Paragraph::new(text).style(
            Style::default()
                .fg(th().ui.on_button)
                .bg(th().chrome.proposal_bg)
                .add_modifier(Modifier::BOLD),
        ),
        rect,
    );
}

/// A dialog's title, followed by "✦ Proposed by <client>" in the AI purple
/// when an agent's proposal filled it in.
pub(crate) fn dialog_title(title: &'static str, proposed_by: &Option<String>) -> Line<'static> {
    match proposed_by {
        Some(client) => Line::from(vec![
            Span::raw(title),
            Span::styled(
                format!("{} {} ", crate::theme::AI_SPARK, msg::proposed_by(client)),
                Style::default()
                    .fg(th().status.ai)
                    .add_modifier(Modifier::BOLD),
            ),
        ]),
        None => Line::from(title),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;
    use std::time::Instant;

    /// `PROPOSALS` is process-wide: tests that open a proposal take turns.
    static TEST_LOCK: Mutex<()> = Mutex::new(());

    fn sample(id: &str, dialog: Dialog) -> Active {
        Active {
            id: id.into(),
            client: "agent".into(),
            what: "x".into(),
            dialog,
            repo: PathBuf::from("/r"),
            proposed: "v1".into(),
            tag_message: Some("release".into()),
            opened_at: Instant::now(),
            confirmed: None,
        }
    }

    #[test]
    fn the_banner_reads_in_the_ui_language_and_stays_short() {
        let _guard = lock(&TEST_LOCK);
        let _fr = gitpoulpi_i18n::override_lang(gitpoulpi_i18n::Lang::Fr);
        open(sample("t-b", Dialog::Tag(Oid([1; 20]))));
        let text = banner().unwrap();
        close();
        assert_eq!(
            text,
            "\u{2726} Propos\u{e9} par agent\u{a0}: x \u{b7} Enter accepte \u{b7} Esc rejette"
        );
        assert!(text.chars().count() < 80, "{text}");
        let title = dialog_title(" Titre ", &Some("agent".into()));
        let shown: String = title.spans.iter().map(|s| s.content.as_ref()).collect();
        assert!(shown.contains("Propos\u{e9} par agent"), "{shown}");
    }

    #[test]
    fn the_sequence_banner_names_the_run() {
        let _guard = lock(&TEST_LOCK);
        let mut proposed = sample("t-seq", Dialog::Sequence);
        proposed.what = "run sequence Backup".into();
        open(proposed);
        let text = banner().unwrap();
        close();
        assert!(
            text.contains("Proposed by agent: run sequence Backup") && text.contains("runs"),
            "{text}"
        );
    }
}
