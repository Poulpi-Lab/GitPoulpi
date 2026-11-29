//! AI in the TUI: the worker that runs one AI request off the input loop,
//! and the state the render loop keeps about it.
//!
//! **Off by default and invisible while off.** [`AiUi::enabled`] is
//! `ai.enabled` from `config.toml`; every entry point (the composer's
//! Generate button, the palette entries, the `Ctrl+G` chords, the menu
//! rows) checks it, so with AI off there is nothing on screen that
//! mentions AI.
//!
//! **Same shape as `clone_task`.** One `std::thread` per request owns a
//! small `current_thread` tokio runtime and reports on an
//! `std::sync::mpsc` channel the render loop drains with `try_recv`. The
//! worker reads what it needs (the diff) over its *own* connection to
//! the session's daemon, resolves the action and loads the API key (a
//! credential-helper subprocess -- never on the input thread), then calls
//! the model. Esc sends on a `oneshot`; the worker's `select!` then drops
//! the request future, which kills a local agent's process.

use crate::keymap::term::TermKeymap;
use crate::redraw::NotifySend as _;
use crate::th;
use std::cell::Cell;
use std::sync::mpsc as std_mpsc;
use std::time::Instant;

use crate::wide_edge::Clear;
/// What the merge editor hands the AI about one conflict (the stub's twin
/// is a unit-like type that is never built).
pub(crate) use gitpoulpi_ai::prompts::ConflictContext;
use gitpoulpi_config::AiConfig;
use gitpoulpi_core::domain::RepoRef;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Paragraph, Wrap};
use ratatui::Frame;

use gitpoulpi_i18n::msg::ai_ui as msg;

/// The request logic is shared with the desktop frontend: it lives in
/// `gitpoulpi_link::ai_request`. Only the two dialogs a request can stop at
/// are the terminal's own ([`TermGates`]).
pub(crate) use gitpoulpi_link::ai_request::{
    action_label, execute, finished_of, rewrite_rules_user_message, rewrite_user_message, AiAnswer,
    AiOutcome, AiRequest, ExplainTarget, PromptPreview,
};

use gitpoulpi_ai::assist::Job;
use gitpoulpi_config::AiAction;

/// [`gitpoulpi_link::ai_request::pull_request_hinted`] with the terminal's gates.
pub(crate) async fn pull_request_hinted(
    config: &AiConfig,
    session: &str,
    repo: &RepoRef,
    source: &str,
    target: &str,
    hint: &str,
    draft: Option<&str>,
) -> Result<gitpoulpi_ai::parse::PullRequestText, String> {
    gitpoulpi_link::ai_request::pull_request_hinted(
        &TermGates, config, session, repo, source, target, hint, draft,
    )
    .await
}

/// [`gitpoulpi_link::ai_request::prepare_for_root`] with the terminal's gates.
pub(crate) fn prepare_for_root(
    config: &AiConfig,
    session: &str,
    root: &std::path::Path,
    action: AiAction,
) -> Result<Job, String> {
    gitpoulpi_link::ai_request::prepare_for_root(&TermGates, config, session, root, action)
}

/// [`gitpoulpi_link::ai_request::prepare_remote`] with the terminal's gates.
pub(crate) fn prepare_remote(config: &AiConfig, action: AiAction) -> Result<Job, String> {
    gitpoulpi_link::ai_request::prepare_remote(&TermGates, config, action)
}

/// The system prompt a script request would send (no key is read).
pub(crate) fn rewrite_prompt_preview(
    session: &str,
    repo: &RepoRef,
) -> Result<PromptPreview, String> {
    gitpoulpi_link::ai_request::rewrite_prompt_preview(&TermGates, session, repo)
}

/// The system prompt a rules request would send (no key is read).
pub(crate) fn rewrite_rules_prompt_preview(
    session: &str,
    repo: &RepoRef,
) -> Result<PromptPreview, String> {
    gitpoulpi_link::ai_request::rewrite_rules_prompt_preview(&TermGates, session, repo)
}

pub(crate) use gitpoulpi_app::ai_state::{record_finished, take_finished};

/// The terminal's dialogs for the limit and the "What is sent" gates.
pub(crate) struct TermGates;

impl gitpoulpi_link::ai_request::AiGates for TermGates {
    fn limit_gate(&self) -> std::sync::Arc<dyn gitpoulpi_ai::LimitGate> {
        crate::ai_limit_dialog::Gate::shared()
    }

    fn send_gate(
        &self,
        action: gitpoulpi_config::AiAction,
        via: String,
        action_label: String,
    ) -> std::sync::Arc<dyn gitpoulpi_ai::SendGate> {
        crate::ai_sent_dialog::Gate::shared(action, via, action_label)
    }
}

/// Shared by the run and the jobs list's Cancel, so a request that outlives
/// its window (the tab was left) still stops from the indicator.
type CancelSlot = std::sync::Arc<std::sync::Mutex<Option<tokio::sync::oneshot::Sender<()>>>>;

/// Requests whose tab was left, by repository root: they keep running and
/// their answer waits here until that repository's tab is shown again
/// (see the background-ops design, B11, maintainer answer 4).
static PARKED: std::sync::Mutex<Vec<(std::path::PathBuf, Run)>> = std::sync::Mutex::new(Vec::new());

struct Run {
    request: AiRequest,
    rx: std_mpsc::Receiver<AiOutcome>,
    cancel: CancelSlot,
    /// The entry in the jobs list (indicator, panel, palette).
    job: u64,
    started: Instant,
    /// "Commit message via Claude Code", for the status line.
    label: String,
    /// The profile's name alone.
    via: String,
}

pub(crate) struct AiUi {
    config: AiConfig,
    run: Option<Run>,
    popup: Option<AiPopup>,
    /// The repository this window shows: where a request is parked when the
    /// window goes away.
    owner: Option<std::path::PathBuf>,
}

impl Drop for AiUi {
    fn drop(&mut self) {
        let Some(run) = self.run.take() else {
            return;
        };
        match self.owner.take() {
            Some(owner) => PARKED
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((owner, run)),
            None => stop(&run.cancel),
        }
    }
}

fn stop(slot: &CancelSlot) {
    if let Some(cancel) = slot.lock().unwrap_or_else(|e| e.into_inner()).take() {
        let _ = cancel.send(());
    }
}

impl AiUi {
    pub(crate) fn new() -> Self {
        let mut ui = Self {
            config: AiConfig::default(),
            run: None,
            popup: None,
            owner: None,
        };
        ui.reload();
        ui
    }

    /// Binds the window to its repository and takes back the request that
    /// was running when its tab was left (its answer, if it already came, is
    /// delivered by the next [`AiUi::poll`]).
    pub(crate) fn adopt(&mut self, root: &std::path::Path) {
        self.owner = Some(root.to_path_buf());
        let mut parked = PARKED.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(at) = parked.iter().position(|(owner, _)| owner == root) {
            if self.run.is_none() {
                self.run = Some(parked.remove(at).1);
            }
        }
    }

    /// Re-reads `[ai]` from `config.toml` - at start, and when the
    /// Settings screen closes.
    pub(crate) fn reload(&mut self) {
        self.config = gitpoulpi_config::Settings::resolve_ambient()
            .map(|s| s.config().ai.clone())
            .unwrap_or_default();
    }

    /// `ai.limits.conflict_bytes`: the size over which a conflict is not sent
    /// without asking.
    pub(crate) fn conflict_limit(&self) -> usize {
        self.config.limits.conflict_bytes_clamped()
    }

    /// Whether AI entry points are shown at all.
    pub(crate) fn enabled(&self) -> bool {
        crate::build_features::AI && self.config.enabled
    }

    /// A profile of kind local agent that can be opened exists ("Tab: Open
    /// AI Agent Here").
    pub(crate) fn has_local_agent(&self) -> bool {
        !crate::agent_launch::local_agents(&self.config).is_empty()
    }

    pub(crate) fn running(&self) -> bool {
        self.run.is_some()
    }

    /// A pull-request generation is the running request.
    pub(crate) fn running_pull_request(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| matches!(r.request, AiRequest::PullRequest { .. }))
    }

    /// A worktree naming is the running request.
    pub(crate) fn running_worktree_name(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| matches!(r.request, AiRequest::WorktreeName { .. }))
    }

    /// A conflict-resolution suggestion is the running request.
    pub(crate) fn running_conflict(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| matches!(r.request, AiRequest::ResolveConflict { .. }))
    }

    /// The running suggestion's conflict (0-based), profile and seconds so
    /// far, for the merge editor's own progress line.
    pub(crate) fn running_conflict_info(&self) -> Option<(usize, String, u64)> {
        let run = self.run.as_ref()?;
        let AiRequest::ResolveConflict { conflict, .. } = &run.request else {
            return None;
        };
        Some((*conflict, run.via.clone(), run.started.elapsed().as_secs()))
    }

    /// "Generating: Commit message via X... 3s (Esc cancels)".
    pub(crate) fn progress_line(&self) -> Option<String> {
        self.run.as_ref().map(|r| {
            format!(
                "{} {}",
                crate::theme::AI_SPARK,
                msg::working(&r.label, r.started.elapsed().as_secs())
            )
        })
    }

    /// Starts `request` for the repository. `Err` is a sentence for the
    /// status line (AI off, no profile, a request already running).
    pub(crate) fn start(
        &mut self,
        session: &str,
        repo: &RepoRef,
        request: AiRequest,
    ) -> Result<String, String> {
        if !self.enabled() {
            return Err(msg::OFF.get().into());
        }
        if self.run.is_some() {
            return Err(msg::BUSY.get().into());
        }
        // Resolved here only to fail fast and name the profile in the
        // status line; the worker resolves again with the repository's
        // own override, which needs a file read.
        let profile = self
            .config
            .resolve(request.action(), None)
            .map_err(|e| e.to_string())?
            .profile;
        let profile_name = profile.display_name().to_string();
        let label = msg::label_via(action_label(request.action()), profile.display_name());

        let (tx, rx) = std_mpsc::channel();
        let (cancel_tx, cancel_rx) = tokio::sync::oneshot::channel::<()>();
        let config = self.config.clone();
        let session = session.to_string();
        let repo = repo.clone();
        let job_request = request.clone();
        let slot: CancelSlot = std::sync::Arc::new(std::sync::Mutex::new(Some(cancel_tx)));
        let stopper = std::sync::Arc::clone(&slot);
        let job = crate::jobs_ui::local_start(
            format!("{} {label}", crate::theme::AI_SPARK),
            std::sync::Arc::new(move || stop(&stopper)),
        );
        std::thread::spawn(move || {
            let outcome = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => {
                    let outcome = runtime.block_on(async {
                        tokio::select! {
                            result = execute(&TermGates, config, session, repo, job_request.clone()) => {
                                AiOutcome::Done(job_request.clone(), result)
                            }
                            _ = cancel_rx => AiOutcome::Canceled(job_request.clone()),
                        }
                    });
                    // Dropping a runtime waits for its blocking threads, and
                    // on Windows a child's pipe is read on one: a canceled
                    // agent whose pipe something else still holds would keep
                    // the job "being canceled" until that ends.
                    runtime.shutdown_background();
                    outcome
                }
                Err(e) => AiOutcome::Done(job_request, Err(msg::runtime_failed(e))),
            };
            // The user read the request and chose Cancel: a cancel, not a failure.
            let outcome = match outcome {
                AiOutcome::Done(request, Err(why))
                    if why == gitpoulpi_ai::Error::Declined.to_string() =>
                {
                    AiOutcome::Canceled(request)
                }
                other => other,
            };
            let state = match &outcome {
                AiOutcome::Done(_, Ok(_)) => gitpoulpi_ipc::JobState::Done,
                AiOutcome::Done(_, Err(_)) => gitpoulpi_ipc::JobState::Failed,
                AiOutcome::Canceled(_) => gitpoulpi_ipc::JobState::Canceled,
            };
            crate::jobs_ui::local_finish(job, state);
            let _ = tx.send_notify(outcome);
        });
        self.run = Some(Run {
            request,
            rx,
            cancel: slot,
            job,
            started: Instant::now(),
            label: label.clone(),
            via: profile_name,
        });
        Ok(format!(
            "{} {}",
            crate::theme::AI_SPARK,
            msg::working_start(&label)
        ))
    }

    /// [`AiUi::start`], reporting through the status line the way every
    /// entry point (button, palette, chord) does.
    pub(crate) fn start_into(
        &mut self,
        session: &str,
        repo: &RepoRef,
        request: AiRequest,
        last_message: &mut Option<String>,
    ) {
        // A running request is named by the jobs indicator (with its Cancel
        // and elapsed time), not a second time by the status line.
        *last_message = self.start(session, repo, request).err();
    }

    /// Starts an explanation and opens the read-only popup that will
    /// show it (with a "working" body until the answer lands).
    pub(crate) fn explain_into(
        &mut self,
        session: &str,
        repo: &RepoRef,
        target: ExplainTarget,
        last_message: &mut Option<String>,
    ) {
        let title = match &target {
            ExplainTarget::Commit { short, .. } => msg::explain_commit_title(short),
            ExplainTarget::Wip => msg::EXPLAIN_WIP_TITLE.get().to_string(),
        };
        match self.start(session, repo, AiRequest::Explain(target)) {
            Ok(line) => {
                *last_message = None;
                self.popup = Some(AiPopup::working(title, line));
            }
            Err(line) => *last_message = Some(line),
        }
    }

    /// Esc: stop the running request. The worker reports `Canceled`.
    pub(crate) fn cancel(&mut self) {
        if let Some(run) = self.run.as_ref() {
            stop(&run.cancel);
        }
    }

    /// The finished request's outcome, if it finished.
    pub(crate) fn poll(&mut self) -> Option<AiOutcome> {
        let run = self.run.as_ref()?;
        match run.rx.try_recv() {
            Ok(outcome) => {
                self.run = None;
                Some(outcome)
            }
            Err(std_mpsc::TryRecvError::Empty) => None,
            Err(std_mpsc::TryRecvError::Disconnected) => {
                crate::jobs_ui::local_finish(run.job, gitpoulpi_ipc::JobState::Failed);
                let request = run.request.clone();
                self.run = None;
                Some(AiOutcome::Done(
                    request,
                    Err(msg::WORKER_STOPPED.get().into()),
                ))
            }
        }
    }

    // -- the read-only popup ---------------------------------------------

    pub(crate) fn popup_open(&self) -> bool {
        self.popup.is_some()
    }

    pub(crate) fn popup_mut(&mut self) -> Option<&mut AiPopup> {
        self.popup.as_mut()
    }

    pub(crate) fn close_popup(&mut self) {
        self.popup = None;
    }

    /// Shows an explanation (or the failure) in the popup, when it is
    /// still open.
    pub(crate) fn fill_popup(&mut self, result: Result<String, String>) {
        if let Some(popup) = self.popup.as_mut() {
            popup.set_result(result);
        }
    }

    pub(crate) fn render_popup(&self, frame: &mut Frame, area: Rect) {
        if let Some(popup) = &self.popup {
            popup.render(frame, area);
        }
    }
}

// ---------------------------------------------------------------------
// The popup
// ---------------------------------------------------------------------

enum PopupBody {
    Working(String),
    Text(String),
    Error(String),
}

/// A centered, scrollable, read-only text box: an explanation, or why
/// there is none.
pub(crate) struct AiPopup {
    title: String,
    body: PopupBody,
    scroll: u16,
    /// Recorded by the last render, so PageUp/PageDown page by what is
    /// on screen and the scroll can be clamped.
    inner: Cell<(u16, u16)>,
    /// The popup frame and its close cross as the last render painted them
    /// (hit rects come from the paint walk).
    frame: Cell<Rect>,
    cross: Cell<Option<Rect>>,
    cross_hover: Cell<bool>,
    /// The scrollbar in the right border as last painted, and the thumb held.
    bar: Cell<Option<crate::scrollbar::Track>>,
    bar_drag: Cell<crate::scrollbar::BarDrag>,
}

/// What a mouse event did to the popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PopupMouse {
    Nothing,
    /// Close it (and cancel the request when it still runs).
    Close,
}

/// What a key did to the popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum PopupKey {
    Nothing,
    /// Close it (and cancel the request when it still runs).
    Close,
    /// Copy this text to the clipboard.
    Copy(String),
}

impl AiPopup {
    fn working(title: String, line: String) -> Self {
        Self {
            title,
            body: PopupBody::Working(line),
            scroll: 0,
            inner: Cell::new((0, 0)),
            frame: Cell::new(Rect::default()),
            cross: Cell::new(None),
            cross_hover: Cell::new(false),
            bar: Cell::new(None),
            bar_drag: Cell::new(Default::default()),
        }
    }

    /// The cross and a click outside the frame close the popup; a click
    /// inside never does (so text can be selected and scrolled by the bar).
    pub(crate) fn on_mouse(&mut self, mouse: crossterm::event::MouseEvent) -> PopupMouse {
        use crossterm::event::{MouseButton, MouseEventKind};
        let at: ratatui::layout::Position = (mouse.column, mouse.row).into();
        let on_cross = self.cross.get().is_some_and(|c| c.contains(at));
        // The scrollbar takes its presses and the drag of its thumb.
        let mut drag = self.bar_drag.get();
        let moved = drag.on_mouse(
            self.bar.get(),
            mouse,
            usize::from(self.line_count()),
            usize::from(self.scroll),
        );
        self.bar_drag.set(drag);
        if let Some(top) = moved {
            let max = self.line_count().saturating_sub(self.inner.get().1);
            self.scroll = top.min(usize::from(max)) as u16;
            return PopupMouse::Nothing;
        }
        match mouse.kind {
            MouseEventKind::ScrollUp => self.scroll_by(-3),
            MouseEventKind::ScrollDown => self.scroll_by(3),
            MouseEventKind::Moved | MouseEventKind::Drag(_) => self.cross_hover.set(on_cross),
            MouseEventKind::Down(MouseButton::Left)
                if on_cross || !self.frame.get().contains(at) =>
            {
                return PopupMouse::Close;
            }
            _ => {}
        }
        PopupMouse::Nothing
    }

    fn set_result(&mut self, result: Result<String, String>) {
        self.scroll = 0;
        self.body = match result {
            Ok(text) => PopupBody::Text(text.trim().to_string()),
            Err(why) => PopupBody::Error(why),
        };
    }

    pub(crate) fn is_working(&self) -> bool {
        matches!(self.body, PopupBody::Working(_))
    }

    fn text(&self) -> &str {
        match &self.body {
            PopupBody::Working(t) | PopupBody::Text(t) | PopupBody::Error(t) => t,
        }
    }

    /// The wrapped line count at the last drawn width (a lower bound on
    /// what `Paragraph` will wrap to; used only to clamp the scroll).
    fn line_count(&self) -> u16 {
        let width = self.inner.get().0.max(1) as usize;
        self.text()
            .lines()
            .map(|l| l.chars().count().div_ceil(width).max(1))
            .sum::<usize>()
            .min(u16::MAX as usize) as u16
    }

    pub(crate) fn scroll_by(&mut self, delta: i32) {
        let max = self.line_count().saturating_sub(self.inner.get().1);
        self.scroll = (self.scroll as i32 + delta).clamp(0, max as i32) as u16;
    }

    pub(crate) fn on_key(&mut self, key: &crossterm::event::KeyEvent) -> PopupKey {
        use crossterm::event::KeyCode;
        let page = self.inner.get().1.max(1) as i32;
        match key.code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Enter => PopupKey::Close,
            KeyCode::Up | KeyCode::Char('k') => {
                self.scroll_by(-1);
                PopupKey::Nothing
            }
            KeyCode::Down | KeyCode::Char('j') => {
                self.scroll_by(1);
                PopupKey::Nothing
            }
            KeyCode::PageUp => {
                self.scroll_by(-page);
                PopupKey::Nothing
            }
            KeyCode::PageDown | KeyCode::Char(' ') => {
                self.scroll_by(page);
                PopupKey::Nothing
            }
            KeyCode::Home => {
                self.scroll = 0;
                PopupKey::Nothing
            }
            KeyCode::End => {
                self.scroll_by(i32::MAX / 2);
                PopupKey::Nothing
            }
            _ if crate::keymap::current().is(crate::keymap::Action::AiPopupCopy, key) => {
                match &self.body {
                    PopupBody::Text(text) => PopupKey::Copy(text.clone()),
                    _ => PopupKey::Nothing,
                }
            }
            _ => PopupKey::Nothing,
        }
    }

    pub(crate) fn render(&self, frame: &mut Frame, area: Rect) {
        let rect = WIN.place(area, crate::centered_rect(70, 80, area));
        frame.render_widget(Clear, rect);
        // Only a finished answer has a hint (copy); Esc is not advertised.
        let hint = match &self.body {
            PopupBody::Text(_) => Some(format!(
                " {} ",
                msg::hint_text(crate::dialog_kit::key_label(
                    crate::keymap::Action::AiPopupCopy
                ))
            )),
            PopupBody::Working(_) | PopupBody::Error(_) => None,
        };
        let mut block = Block::default()
            .title(format!(" \u{2726} {} ", self.title))
            .borders(Borders::ALL)
            .border_type(BorderType::Rounded)
            .border_style(Style::default().fg(th().ui.accent));
        if let Some(hint) = hint {
            block = block.title_bottom(Line::from(hint).right_aligned());
        }
        let inner = block.inner(rect);
        self.frame.set(rect);
        self.inner.set((inner.width, inner.height));
        let (text, style) = match &self.body {
            PopupBody::Working(t) => (t.clone(), Style::default().fg(th().status.warning)),
            PopupBody::Text(t) => (t.clone(), Style::default().fg(th().ui.text)),
            PopupBody::Error(t) => (
                msg::error_prefix(t),
                Style::default().fg(th().status.danger),
            ),
        };
        let lines: Vec<Line> = text
            .lines()
            .map(|l| Line::from(Span::styled(l.to_string(), style)))
            .collect();
        frame.render_widget(
            Paragraph::new(lines)
                .wrap(Wrap { trim: false })
                .scroll((self.scroll, 0))
                .block(block),
            rect,
        );
        self.cross.set(crate::chrome::close_cross::paint(
            frame.buffer_mut(),
            rect,
            self.cross_hover.get(),
        ));
        WIN.decorate(frame.buffer_mut(), rect, self.cross.get(), true);
        // The bar, in the right border, when the text outgrows the box.
        self.bar.set(crate::scrollbar::Track::vertical(
            rect,
            usize::from(self.line_count()),
            usize::from(self.scroll),
        ));
        if let Some(track) = self.bar.get() {
            crate::scrollbar::render(frame, track, true, false);
        }
    }
}

/// The answer popup moves like any dialog.
const WIN: crate::dialog_kit::Win = crate::dialog_kit::Win::movable("ai_popup");

#[cfg(test)]
mod tests {
    use super::*;

    fn ui_off() -> AiUi {
        AiUi {
            config: AiConfig::default(),
            run: None,
            popup: None,
            owner: None,
        }
    }

    fn repo() -> RepoRef {
        RepoRef {
            id: gitpoulpi_core::domain::RepoId("r".into()),
            root: std::path::PathBuf::from("."),
        }
    }

    #[test]
    fn with_ai_off_a_request_is_refused_and_nothing_runs() {
        let mut ui = ui_off();
        assert!(!ui.enabled());
        let err = ui
            .start("s", &repo(), AiRequest::CommitMessage)
            .unwrap_err();
        assert!(err.contains("turned off"), "{err}");
        assert!(!ui.running());
        // ...and no popup opens for an explain either.
        let mut message = None;
        ui.explain_into("s", &repo(), ExplainTarget::Wip, &mut message);
        assert!(!ui.popup_open());
        assert!(message.unwrap().contains("turned off"));
    }

    fn rendered(popup: &AiPopup, width: u16, height: u16) -> String {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(|f| popup.render(f, f.area())).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol().to_string())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn the_french_popup_shows_its_title_hint_and_error_inside_the_box() {
        let _fr = gitpoulpi_i18n::override_lang(gitpoulpi_i18n::Lang::Fr);
        let mut popup =
            AiPopup::working(msg::explain_commit_title("abc1234"), "En cours".to_string());
        let text = rendered(&popup, 80, 20);
        assert!(text.contains("Expliquer le commit abc1234"), "{text}");
        assert!(!text.contains("Esc"), "no Esc hint\n{text}");
        assert!(text.contains('\u{2715}'), "a close cross\n{text}");
        popup.set_result(Ok("Un texte.".into()));
        let text = rendered(&popup, 80, 20);
        assert!(text.contains("défiler"), "{text}");
        assert!(text.contains("copier"), "{text}");
        assert!(!text.contains("Esc"), "{text}");
        popup.set_result(Err(msg::NOTHING_TO_EXPLAIN.get().to_string()));
        let text = rendered(&popup, 80, 20);
        assert!(
            text.contains("IA\u{a0}: il n'y a rien à expliquer"),
            "{text}"
        );
        assert!(!text.contains("Esc"), "{text}");
    }

    #[test]
    fn the_french_progress_line_and_refusals_are_translated() {
        let _fr = gitpoulpi_i18n::override_lang(gitpoulpi_i18n::Lang::Fr);
        let mut ui = ui_off();
        let err = ui
            .start("s", &repo(), AiRequest::CommitMessage)
            .unwrap_err();
        assert_eq!(err, "L'IA est désactivée (Paramètres > IA)");
        assert!(msg::working("Message de commit via X", 3).starts_with("en cours"));
    }

    #[test]
    fn the_popup_survives_an_inside_click_and_closes_on_the_cross_or_outside() {
        use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let click = |x: u16, y: u16| MouseEvent {
            kind: MouseEventKind::Down(MouseButton::Left),
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        };
        let mut popup = AiPopup::working("t".into(), "working".into());
        let text = rendered(&popup, 100, 30);
        assert!(text.contains('\u{2715}'), "{text}");
        assert!(!text.contains("Esc"), "{text}");
        let frame = popup.frame.get();
        assert_eq!(
            popup.on_mouse(click(frame.x + 3, frame.y + 3)),
            PopupMouse::Nothing,
            "an inside click does not close"
        );
        assert_eq!(popup.on_mouse(click(0, 0)), PopupMouse::Close);
        let cross = popup.cross.get().expect("a cross");
        assert_eq!(
            popup.on_mouse(click(cross.x + 1, cross.y)),
            PopupMouse::Close
        );
    }
    #[test]
    fn the_popup_scrolls_within_its_text_and_copies_only_an_answer() {
        let mut popup = AiPopup::working("t".into(), "working".into());
        assert!(popup.is_working());
        let esc = crossterm::event::KeyEvent::from(crossterm::event::KeyCode::Esc);
        assert_eq!(popup.on_key(&esc), PopupKey::Close);
        let copy = crossterm::event::KeyEvent::from(crossterm::event::KeyCode::Char('c'));
        assert_eq!(popup.on_key(&copy), PopupKey::Nothing);
        popup.set_result(Ok("line\n".repeat(50)));
        popup.inner.set((40, 10));
        popup.scroll_by(1000);
        assert_eq!(popup.scroll, 40, "clamped to the last page");
        popup.scroll_by(-1000);
        assert_eq!(popup.scroll, 0);
        assert!(matches!(popup.on_key(&copy), PopupKey::Copy(_)));
    }

    #[test]
    fn the_popup_draws_a_bar_when_the_text_outgrows_it_and_the_thumb_drags() {
        use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let mouse = |kind, x: u16, y: u16| MouseEvent {
            kind,
            column: x,
            row: y,
            modifiers: KeyModifiers::NONE,
        };
        let mut popup = AiPopup::working("t".into(), "short".into());
        rendered(&popup, 100, 30);
        assert!(popup.bar.get().is_none(), "short text: no bar");
        popup.set_result(Ok("line\n".repeat(80)));
        rendered(&popup, 100, 30);
        let track = popup.bar.get().expect("long text: a bar");
        let x = track.rect.x;
        assert_eq!(
            popup.on_mouse(mouse(
                MouseEventKind::Down(MouseButton::Left),
                x,
                track.rect.y + 1
            )),
            PopupMouse::Nothing
        );
        popup.on_mouse(mouse(
            MouseEventKind::Drag(MouseButton::Left),
            x,
            track.rect.bottom() + 4,
        ));
        popup.on_mouse(mouse(
            MouseEventKind::Up(MouseButton::Left),
            x,
            track.rect.bottom() + 4,
        ));
        let max = popup.line_count() - popup.inner.get().1;
        assert_eq!(popup.scroll, max, "dragged to the end, popup still open");
        assert!(!popup.is_working());
        // The wheel brings it back up; a key too.
        popup.on_mouse(mouse(MouseEventKind::ScrollUp, x - 5, track.rect.y + 2));
        assert_eq!(popup.scroll, max - 3);
    }
}
