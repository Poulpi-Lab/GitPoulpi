//! "Write with AI" inside a Markdown text box (the conversation's comment box): the panel under the
//! mode buttons that turns what the user typed at the moment of use ("what I want in this answer") into
//! a draft. The terminal UI's `md_editor::ai` is the reference; what to draft, the run, the Recent list
//! and the exchange of one sitting are the shared `gitpoulpi_link::md_ai`.
//!
//! **The AI only drafts.** The panel hands the text to its owner as [`WriteEvent::Drafted`]; the owner
//! fills its box in one undo step and shows the preview, so the draft is read before it is sent. Nothing
//! here posts, edits or deletes on a host: the text goes out only through the box's own Send.
//!
//! The request runs on a thread of its own (the render thread never waits for a model), asks "What is
//! sent" (and the limit question) through the same dialogs as every other AI request, is listed in the
//! jobs list with its Cancel, and Escape or Stop ends it: its answer never lands. Keys: `Alt+E` opens and
//! closes the panel (the owner routes it), Enter in the field drafts, Escape stops a run then closes,
//! Tab walks the parts, Enter or Space presses the focused one, Up and Down in the field walk Recent.

use crate::zoom::zpx;
use std::collections::VecDeque;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gitpoulpi_i18n::msg::md_editor as msg;
use gitpoulpi_link::md_ai::context::{self, Choice};
use gitpoulpi_link::md_ai::{
    self, attach_exchange, load_recent, record_answer, remember_hint, save_recent, AiContextSource,
    AiScope, Answer, Exchange,
};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, EventEmitter, FocusHandle, Focusable, FontWeight,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Subscription, Task, Window,
};

use super::exec::Gates;
use super::gates::Questions;
use crate::daemon::{local_jobs, Notifier};
use crate::panels::item::render::button;
use crate::theme::Skin;

/// What the panel tells its owner.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteEvent {
    /// A draft is ready: the owner fills its box with it and shows the preview.
    Drafted(String),
    /// The panel closed: the keyboard goes back to the text.
    Closed,
    /// A sentence for the status line.
    Say(String),
}

/// The source of a draft's task, asked when a draft is asked for (what is the text about now?). It may read its
/// owner, which is never being updated then: a draft starts from a click or a key, not from the owner's own update.
pub type SourceOf = Rc<dyn Fn(&App) -> Result<Box<dyn AiContextSource>, String>>;

/// What the keyboard is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Hint,
    Improve,
    Repo,
    Run,
    Refresh,
    Close,
}

enum Note {
    None,
    Info(String),
    Error(String),
}

/// A running request.
struct Run {
    cancel: Arc<AtomicBool>,
    started: Instant,
    /// What the worker says it read of the repository.
    context: Arc<Mutex<Option<String>>>,
    /// The instruction and the text to improve this run was asked with; its answer joins the exchange.
    asked: Option<(String, Option<String>)>,
    job: u64,
    _pump: Task<()>,
    _tick: Task<()>,
}

impl Drop for Run {
    /// A run that is dropped (stopped, or its panel went away) ends its request and its jobs-list entry.
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Relaxed);
        local_jobs::finish(self.job, gitpoulpi_ipc::JobState::Canceled, None);
    }
}

pub struct WriteAi {
    scope: AiScope,
    source_of: SourceOf,
    /// The text can be written from the repository (a pull request description is written from its diff).
    reads_repository: bool,
    /// The text of the box the panel writes into.
    text_of: Rc<dyn Fn(&App) -> String>,
    /// The box's focus, where Tab leaves the panel.
    text_focus: FocusHandle,
    open: bool,
    hint: Entity<InputState>,
    improve: bool,
    /// "Let the AI read the repository" is ticked (never without a clone).
    repo: bool,
    repo_choice: Choice,
    /// What the last draft read of the repository.
    context_line: Option<String>,
    /// The finished requests of this sitting, oldest first, given back to a model that would not remember
    /// them; dropped by "Refresh context".
    exchange: Vec<Exchange>,
    /// Newest first.
    recent: VecDeque<String>,
    /// Where Up and Down in the field stand in the Recent list.
    recall: Option<usize>,
    run: Option<Run>,
    note: Note,
    dir: Option<PathBuf>,
    focus: FocusHandle,
    handles: [FocusHandle; 5],
    _subs: Vec<Subscription>,
}

impl EventEmitter<WriteEvent> for WriteAi {}

impl Focusable for WriteAi {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl WriteAi {
    pub fn new(
        scope: AiScope,
        source_of: SourceOf,
        reads_repository: bool,
        text_of: Rc<dyn Fn(&App) -> String>,
        text_focus: FocusHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let dir = gitpoulpi_config::ConfigPaths::discover().map(|p| p.config_dir().to_path_buf());
        let recent = dir.as_deref().map(load_recent).unwrap_or_default();
        let hint = cx.new(|cx| InputState::new(window, cx).placeholder(msg::AI_PLACEHOLDER.get()));
        crate::hints::follow(&hint, || msg::AI_PLACEHOLDER.get().to_string(), cx);
        let subs = vec![cx.subscribe_in(
            &hint,
            window,
            |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::PressEnter { .. } => this.start(window, cx),
                InputEvent::Change => {
                    this.recall = None;
                    this.note = Note::None;
                    cx.notify();
                }
                _ => {}
            },
        )];
        Self {
            scope,
            source_of,
            reads_repository,
            text_of,
            text_focus,
            open: false,
            hint,
            improve: false,
            repo: false,
            repo_choice: Choice::Disabled(context::Why::NoClone),
            context_line: None,
            exchange: Vec::new(),
            recent,
            recall: None,
            run: None,
            note: Note::None,
            dir,
            focus: cx.focus_handle(),
            handles: std::array::from_fn(|_| cx.focus_handle()),
            _subs: subs,
        }
    }

    // -- the state ----------------------------------------------------------------------------------------

    pub fn is_open(&self) -> bool {
        self.open
    }

    pub fn running(&self) -> bool {
        self.run.is_some()
    }

    pub fn improve(&self) -> bool {
        self.improve
    }

    /// The box is ticked and can be.
    pub fn repo_on(&self) -> bool {
        self.repo && self.repo_choice == Choice::Offered
    }

    pub fn repo_choice(&self) -> Choice {
        self.repo_choice
    }

    pub fn hint_text(&self, cx: &App) -> String {
        self.hint.read(cx).value().to_string()
    }

    pub fn recent(&self) -> Vec<String> {
        self.recent.iter().cloned().collect()
    }

    pub fn context_line(&self) -> Option<&str> {
        self.context_line.as_deref()
    }

    pub fn exchange_len(&self) -> usize {
        self.exchange.len()
    }

    /// The sentence the panel's line shows (an error or an information), if any.
    pub fn note(&self) -> Option<&str> {
        match &self.note {
            Note::None => None,
            Note::Info(s) | Note::Error(s) => Some(s),
        }
    }

    /// Whether the keyboard is in the panel.
    pub fn has_focus(&self, window: &Window, cx: &App) -> bool {
        self.open && self.focus.contains_focused(window, cx)
    }

    /// Types an instruction (tests, a Recent pick).
    pub fn set_hint(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.hint
            .update(cx, |h, cx| h.set_value(text.to_string(), window, cx));
        self.recall = None;
    }

    /// Makes the repository box offerable, as a repository with a clone and a trusted agent does (tests).
    #[doc(hidden)]
    pub fn offer_repo_for_test(&mut self, ticked: bool, cx: &mut Context<Self>) {
        self.repo_choice = Choice::Offered;
        self.repo = ticked;
        cx.notify();
    }

    /// Why Refresh context has nothing to do (`None`: the repository is read, so there is a context).
    pub fn refresh_reason(&self) -> Option<&'static str> {
        (!self.repo_on()).then_some(msg::WHY_NO_REPO_READ.get())
    }

    // -- opening and closing -----------------------------------------------------------------------------

    /// Opens the panel with the keyboard in the instruction field. "Improve my draft" starts ticked when
    /// there is a text to improve; the repository box is unticked unless the user turned its default on.
    pub fn open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.open {
            let has_text = !(self.text_of)(cx).trim().is_empty();
            self.improve = has_text;
            self.note = Note::None;
            self.context_line = None;
            let config = super::state::config();
            self.repo_choice =
                context::offered_with(&self.scope, self.reads_repository, Some(&config));
            self.repo = self.repo_choice == Choice::Offered
                && context::default_on_with(&self.scope, Some(&config));
        }
        self.open = true;
        let handle = self.hint.read(cx).focus_handle(cx);
        handle.focus(window, cx);
        cx.notify();
    }

    /// Closes the panel; a run in progress is stopped.
    pub fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.stop(cx);
        self.open = false;
        self.text_focus.focus(window, cx);
        cx.emit(WriteEvent::Closed);
        cx.notify();
    }

    /// Escape in the panel: stops a run, else closes the panel. For an owner whose own Escape binding
    /// would otherwise win over the panel's key handler.
    pub fn escape(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.run.is_some() {
            self.stop(cx);
        } else {
            self.close(window, cx);
        }
    }

    pub fn toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.open {
            self.close(window, cx);
        } else {
            self.open(window, cx);
        }
    }

    /// Stops the run, if any: its answer never lands.
    pub fn stop(&mut self, cx: &mut Context<Self>) {
        if self.run.take().is_some() {
            self.note = Note::Info(msg::AI_STOPPED.get().to_string());
            cx.notify();
        }
    }

    /// Closes the panel without moving the keyboard (its text box went away): a run is stopped.
    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.run = None;
        self.open = false;
        cx.notify();
    }

    // -- the boxes ----------------------------------------------------------------------------------------

    pub fn toggle_improve(&mut self, cx: &mut Context<Self>) {
        self.improve = !self.improve;
        cx.notify();
    }

    /// The repository box: ticks it, or says why it cannot be.
    pub fn toggle_repo(&mut self, cx: &mut Context<Self>) {
        match self.repo_choice {
            Choice::Offered => {
                self.repo = !self.repo;
                self.note = Note::None;
                if !self.repo {
                    self.context_line = None;
                }
            }
            Choice::Disabled(why) => self.note = Note::Info(why.full().to_string()),
        }
        cx.notify();
    }

    /// "Refresh context": forget what was kept of the repository and of the sitting, read it again.
    pub fn refresh_context(&mut self, cx: &mut Context<Self>) {
        if let Some(root) = self.scope.root.as_deref() {
            context::forget(root);
        }
        self.context_line = None;
        self.exchange.clear();
        self.note = Note::Info(msg::AI_REFRESHED.get().to_string());
        cx.notify();
    }

    /// A Recent entry becomes the instruction.
    pub fn pick_recent(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(h) = self.recent.get(i).cloned() {
            self.set_hint(&h, window, cx);
            self.recall = Some(i);
            let handle = self.hint.read(cx).focus_handle(cx);
            handle.focus(window, cx);
            cx.notify();
        }
    }

    /// `Up` / `Down` in the field: the instruction before / after this one.
    fn walk_recent(&mut self, older: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.recent.is_empty() {
            return;
        }
        let next = match (self.recall, older) {
            (None, true) => Some(0),
            (None, false) => None,
            (Some(i), true) => Some((i + 1).min(self.recent.len() - 1)),
            (Some(0), false) => None,
            (Some(i), false) => Some(i - 1),
        };
        let text = next
            .and_then(|i| self.recent.get(i).cloned())
            .unwrap_or_default();
        self.set_hint(&text, window, cx);
        self.recall = next;
    }

    // -- running ------------------------------------------------------------------------------------------

    /// Asks for a draft. The text of the box is improved when "Improve my draft" is ticked and there is some.
    pub fn start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.run.is_some() {
            return;
        }
        if !super::state::enabled() {
            self.note = Note::Error(gitpoulpi_i18n::msg::ai_ui::OFF.get().to_string());
            return cx.notify();
        }
        let text = (self.text_of)(cx);
        let hint = self.hint.read(cx).value().trim().to_string();
        let draft = (self.improve && !text.trim().is_empty()).then_some(text.as_str());
        let source = match (self.source_of)(cx) {
            Ok(source) => source,
            Err(why) => {
                self.note = Note::Error(msg::ai_error(&why));
                return cx.notify();
            }
        };
        let mut task = match source.task(&hint, draft) {
            Ok(task) => task,
            Err(why) => {
                self.note = Note::Error(msg::ai_error(&why));
                return cx.notify();
            }
        };
        let asked = attach_exchange(&self.exchange, &mut task, &hint, draft);
        if !hint.is_empty() {
            remember_hint(&mut self.recent, &hint);
            self.recall = None;
            if let Some(dir) = &self.dir {
                save_recent(dir, &self.recent);
            }
        }
        self.note = Note::None;

        let cancel = Arc::new(AtomicBool::new(false));
        let context = Arc::new(Mutex::new(None));
        let notifier = Arc::new(Notifier::default());
        let questions = Questions::new(notifier.clone());
        let slot: Arc<Mutex<Option<Answer>>> = Arc::new(Mutex::new(None));
        let input = md_ai::worker::Input {
            scope: self.scope.clone(),
            task,
            cancel: cancel.clone(),
            read_repo: self.repo_on(),
            context: context.clone(),
            gates: Arc::new(Gates {
                questions: questions.clone(),
            }),
            fake: None,
        };
        {
            let (slot, notifier) = (slot.clone(), notifier.clone());
            std::thread::spawn(move || {
                let answer = md_ai::worker::run(input);
                *slot.lock().unwrap_or_else(|e| e.into_inner()) = Some(answer);
                notifier.bump();
            });
        }
        let flag = cancel.clone();
        let job = local_jobs::start(
            format!("{} {}", super::SPARK, msg::AI_JOB.get()),
            Arc::new(move || flag.store(true, Ordering::Relaxed)),
        );
        let pump = {
            let (cancel, slot) = (cancel.clone(), slot);
            cx.spawn_in(window, async move |this, cx| {
                loop {
                    let mut seen = notifier.epoch();
                    let asked_now = questions.take();
                    if !asked_now.is_empty() {
                        let shown = this.update_in(cx, |_, window, cx| {
                            for question in asked_now {
                                super::questions::ask(question, window, cx);
                            }
                        });
                        if shown.is_err() {
                            return;
                        }
                    }
                    let ended = slot.lock().unwrap_or_else(|e| e.into_inner()).take();
                    if let Some(answer) = ended {
                        // Stopped meanwhile: the answer never lands.
                        if !cancel.load(Ordering::Relaxed) {
                            let _ = this
                                .update_in(cx, |this, window, cx| this.finish(answer, window, cx));
                        }
                        return;
                    }
                    notifier.changed(&mut seen).await;
                }
            })
        };
        // The seconds of "Writing..." count up.
        let tick = cx.spawn(async move |this, cx| loop {
            cx.background_executor().timer(Duration::from_secs(1)).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                return;
            }
        });
        self.run = Some(Run {
            cancel,
            started: Instant::now(),
            context,
            asked,
            job,
            _pump: pump,
            _tick: tick,
        });
        cx.notify();
    }

    /// The finished run's answer: a draft goes to the owner, a failure stays in the panel.
    fn finish(&mut self, answer: Answer, window: &mut Window, cx: &mut Context<Self>) {
        let Some(run) = self.run.take() else {
            return;
        };
        self.context_line = run.context.lock().ok().and_then(|mut c| c.take());
        record_answer(&mut self.exchange, run.asked.clone(), &answer);
        let state = match &answer {
            Ok(_) => gitpoulpi_ipc::JobState::Done,
            Err(_) => gitpoulpi_ipc::JobState::Failed,
        };
        local_jobs::finish(run.job, state, answer.as_ref().err().cloned());
        match answer {
            Ok(draft) => {
                self.note = Note::Info(msg::AI_DONE.get().to_string());
                // The text is the owner's: it fills it and moves the keyboard there.
                cx.emit(WriteEvent::Drafted(draft));
                self.text_focus.focus(window, cx);
            }
            Err(why) if why.is_empty() => self.note = Note::None,
            Err(why) => self.note = Note::Error(msg::ai_error(&why)),
        }
        cx.notify();
    }

    // -- keys ---------------------------------------------------------------------------------------------

    /// The parts Tab visits now: Refresh only exists while the box is ticked, and a box that cannot be
    /// ticked is not a stop (its reason is on screen).
    fn walk(&self) -> Vec<Part> {
        let mut walk = vec![Part::Hint, Part::Improve];
        if self.repo_choice == Choice::Offered {
            walk.push(Part::Repo);
        }
        walk.push(Part::Run);
        if self.repo_on() {
            walk.push(Part::Refresh);
        }
        walk.push(Part::Close);
        walk
    }

    fn handle_of(&self, part: Part, cx: &App) -> FocusHandle {
        match part {
            Part::Hint => self.hint.read(cx).focus_handle(cx),
            Part::Improve => self.handles[0].clone(),
            Part::Repo => self.handles[1].clone(),
            Part::Run => self.handles[2].clone(),
            Part::Refresh => self.handles[3].clone(),
            Part::Close => self.handles[4].clone(),
        }
    }

    fn focused_part(&self, window: &Window, cx: &App) -> Option<Part> {
        [
            Part::Hint,
            Part::Improve,
            Part::Repo,
            Part::Run,
            Part::Refresh,
            Part::Close,
        ]
        .into_iter()
        .find(|p| self.handle_of(*p, cx).is_focused(window))
    }

    /// Tab (or Shift+Tab): the next part of the panel; past the last, the keyboard goes back to the text.
    fn step(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let walk = self.walk();
        let at = self
            .focused_part(window, cx)
            .and_then(|p| walk.iter().position(|w| *w == p));
        let next = match (at, back) {
            (Some(i), false) if i + 1 < walk.len() => Some(walk[i + 1]),
            (Some(_), false) => None,
            (Some(0) | None, true) => None,
            (Some(i), true) => Some(walk[i - 1]),
            (None, false) => Some(walk[0]),
        };
        match next {
            Some(part) => self.handle_of(part, cx).focus(window, cx),
            None => self.text_focus.focus(window, cx),
        }
        cx.notify();
    }

    /// Enter or Space on the focused part.
    fn press(&mut self, part: Part, window: &mut Window, cx: &mut Context<Self>) {
        match part {
            Part::Hint => self.start(window, cx),
            Part::Improve => self.toggle_improve(cx),
            Part::Repo => self.toggle_repo(cx),
            Part::Run if self.run.is_some() => self.stop(cx),
            Part::Run => self.start(window, cx),
            Part::Refresh => self.refresh_context(cx),
            Part::Close => self.close(window, cx),
        }
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        let part = self.focused_part(window, cx);
        match ks.key.as_str() {
            "escape" => {
                if self.run.is_some() {
                    self.stop(cx);
                } else {
                    self.close(window, cx);
                }
            }
            "tab" => self.step(ks.modifiers.shift, window, cx),
            "up" if part == Some(Part::Hint) => self.walk_recent(true, window, cx),
            "down" if part == Some(Part::Hint) => self.walk_recent(false, window, cx),
            "enter" | "space" if part.is_some_and(|p| p != Part::Hint) => {
                if let Some(p) = part {
                    self.press(p, window, cx);
                }
            }
            _ => return,
        }
        cx.stop_propagation();
    }
}

impl Render for WriteAi {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.open {
            return div().into_any_element();
        }
        let skin = cx.global::<Skin>().clone();
        let focused = self.focused_part(window, cx);
        // A control shows the keyboard on it with the focus colour.
        let ring = |part: Part, skin: &Skin| {
            if focused == Some(part) {
                skin.border_focused
            } else {
                skin.border
            }
        };
        let box_mark = |on: bool| if on { "\u{2611}" } else { "\u{2610}" };
        let repo_label = match self.repo_choice {
            Choice::Offered => format!("{} {}", box_mark(self.repo), msg::AI_REPO.get()),
            Choice::Disabled(why) => format!(
                "{} {} ({})",
                box_mark(false),
                msg::AI_REPO.get(),
                why.short()
            ),
        };
        let repo_muted = matches!(self.repo_choice, Choice::Disabled(_));
        let running = self.run.is_some();
        let secs = self
            .run
            .as_ref()
            .map_or(0, |r| r.started.elapsed().as_secs());
        let status: Option<(String, gpui_kit::Hsla)> = match (&self.run, &self.note) {
            (Some(_), _) => Some((
                format!("{} {}", super::SPARK, msg::ai_working(secs)),
                skin.warning,
            )),
            (None, Note::Error(why)) => Some((why.clone(), skin.danger)),
            (None, Note::Info(line)) => Some((line.clone(), skin.muted)),
            (None, Note::None) => Some((msg::AI_KEYS.get().to_string(), skin.muted)),
        };
        let recent: Vec<(usize, String)> = self.recent.iter().cloned().enumerate().collect();
        let ctx_line = self.context_line.clone().filter(|_| self.repo_on());

        v_flex()
            .id("write-ai")
            .key_context("GpWriteAi")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .flex_none()
            .gap(zpx(6.0))
            .p(zpx(8.0))
            .rounded(zpx(3.0))
            .border_1()
            .border_color(skin.border)
            .child(
                h_flex()
                    .gap(zpx(8.0))
                    .items_center()
                    .flex_wrap()
                    // The terminal UI's label (`md_editor/ai.rs`): the spark in the AI colour, the
                    // label in the text colour, both bold.
                    .child(
                        h_flex()
                            .gap(zpx(4.0))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .child(div().text_color(skin.ai).child(super::SPARK))
                            .child(
                                crate::weight::set(div(), "write-ai-label", true)
                                    .text_color(skin.text)
                                    .child(msg::AI_LABEL.get()),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(msg::AI_ONLY_DRAFTS.get()),
                    )
                    .child(
                        button("write-ai-close", "\u{2715}".to_string(), &skin)
                            .track_focus(&self.handles[4])
                            .border_color(ring(Part::Close, &skin))
                            .on_click(cx.listener(|this, _, window, cx| this.close(window, cx))),
                    ),
            )
            .child(Input::new(&self.hint))
            .child(
                h_flex()
                    .gap(zpx(8.0))
                    .flex_wrap()
                    .child(
                        button(
                            "write-ai-improve",
                            format!("{} {}", box_mark(self.improve), msg::AI_IMPROVE.get()),
                            &skin,
                        )
                        .track_focus(&self.handles[0])
                        .border_color(ring(Part::Improve, &skin))
                        .on_click(cx.listener(|this, _, _, cx| this.toggle_improve(cx))),
                    )
                    .child(
                        button("write-ai-repo", repo_label, &skin)
                            .track_focus(&self.handles[1])
                            .border_color(ring(Part::Repo, &skin))
                            .when(repo_muted, |d| d.text_color(skin.muted))
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_repo(cx))),
                    ),
            )
            .child(
                h_flex()
                    .gap(zpx(6.0))
                    .items_center()
                    .flex_wrap()
                    .child(
                        div()
                            .text_xs()
                            .text_color(skin.muted)
                            .child(SharedString::from(format!("{}:", msg::AI_RECENT.get()))),
                    )
                    .when(recent.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(skin.muted)
                                .child(msg::AI_RECENT_NONE.get()),
                        )
                    })
                    .children(recent.into_iter().map(|(i, entry)| {
                        let shown: String = entry.chars().take(40).collect();
                        div()
                            .id(("write-ai-recent", i))
                            .text_xs()
                            .text_color(skin.accent)
                            .underline()
                            .cursor_pointer()
                            .child(SharedString::from(shown))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.pick_recent(i, window, cx)
                            }))
                    })),
            )
            .child(
                h_flex()
                    .gap(zpx(8.0))
                    .items_center()
                    .flex_wrap()
                    .child(
                        button(
                            "write-ai-run",
                            if running {
                                msg::AI_STOP.get().to_string()
                            } else {
                                msg::AI_DRAFT.get().to_string()
                            },
                            &skin,
                        )
                        .track_focus(&self.handles[2])
                        .border_color(ring(Part::Run, &skin))
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.run.is_some() {
                                this.stop(cx)
                            } else {
                                this.start(window, cx)
                            }
                        })),
                    )
                    .when(self.repo_on(), |d| {
                        d.child(
                            button("write-ai-refresh", msg::AI_REFRESH.get().to_string(), &skin)
                                .track_focus(&self.handles[3])
                                .border_color(ring(Part::Refresh, &skin))
                                .on_click(cx.listener(|this, _, _, cx| this.refresh_context(cx))),
                        )
                    })
                    .children(status.map(|(text, color)| {
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(color)
                            .child(SharedString::from(text))
                    })),
            )
            .children(ctx_line.map(|line| {
                div()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(SharedString::from(line))
            }))
            .into_any_element()
    }
}
