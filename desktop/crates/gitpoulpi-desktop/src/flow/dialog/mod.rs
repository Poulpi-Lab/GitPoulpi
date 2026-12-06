//! The Flow dialog: Start (a form built from the topic type's pattern), Finish, Sync, Promote, Set parent
//! and Resume. Every kind goes through the same phases as the terminal UI's:
//!
//! ```text
//! form  ->  preview (the step list, the hooks, "run hooks")  ->  running
//!       ->  done | stopped (a failure, or a conflict with Continue / Abort)
//! ```
//!
//! The dialog never touches the repository: previews and runs go through [`FlowActions`] and come back on
//! channels that [`FlowDialog::drain`] takes when the window's wake says the bridge threads answered, so
//! the render thread never waits. The request a form makes, the progress of a run and the words of the
//! steps are `gitpoulpi_link::flow::dialog_model`; the hook-trust question (the committed hooks shown
//! verbatim, asked before any of them runs) is [`trust`]. [`view`] paints all of it.
//!
//! A request in flight keeps the dialog alive: closing the window of a running action does not stop it
//! (the daemon owns the run), the status line still says how it ended and a conflict stays reachable
//! through `Flow: Continue or Abort Stopped Action`.

mod trust;
mod view;
pub use view::LABEL_COLUMN;

use crate::movable::Movable as _;
use crate::zoom::zpx;
use std::sync::Arc;
use std::time::Instant;

use gitpoulpi_app::flow::form::{next_version, today_iso, Bump, StartForm, Suggestions};
pub use gitpoulpi_app::flow::hook_trust::Pick;
use gitpoulpi_app::flow::view::FlowView;
use gitpoulpi_core::workflow::{MergeRequestSpec, Token};
use gitpoulpi_i18n::msg::flow as msg;
pub use gitpoulpi_link::flow::actions::{
    EventRx, FlowActions, FlowPreview, FlowRequest, PreviewRx, Resume, StoppedFlow, TrustRx,
};
pub use gitpoulpi_link::flow::dialog_model::FlowKind;
use gitpoulpi_link::flow::dialog_model::{
    build_request, finish_asks, plain_title, untrusted, Applied, RequestInputs, RunProgress,
    StepState,
};
use gpui_kit::component::{
    input::{InputEvent, InputState},
    WindowExt as _,
};
use gpui_kit::{
    App, AppContext as _, Context, Entity, FocusHandle, Focusable, Styled as _, Subscription,
    Window,
};

use crate::commands::status;

/// What the window knows when it opens the dialog.
#[derive(Clone)]
pub struct FlowSeed {
    pub view: Arc<FlowView>,
    pub kind: FlowKind,
    /// The checked-out local branch.
    pub current: Option<String>,
    /// The branch selected in the sidebar, when it is a local branch.
    pub selected: Option<String>,
    pub branches: Vec<String>,
    pub tags: Vec<String>,
    /// `(reference, title)` of the linked tracker's issues.
    pub issues: Vec<(String, String)>,
    /// The active profile's name (`{user}`).
    pub user: Option<String>,
}

/// A request in flight for longer than this shows its wait text.
pub const SPIN_AFTER: std::time::Duration = std::time::Duration::from_millis(150);

pub(crate) struct Run {
    pub(crate) progress: RunProgress,
    rx: EventRx,
}

pub(crate) enum Phase {
    Form,
    Previewing {
        rx: PreviewRx,
        since: Instant,
    },
    Preview(FlowPreview),
    Running(Run),
    /// A step failed. With `conflict` Continue and Abort are offered.
    Stopped {
        run: Run,
        message: String,
        conflict: bool,
    },
    Done(Run),
}

/// How a polled run ended.
enum End {
    Finished,
    Failed(String, bool),
}

/// The question about the committed hooks, over a preview, and the request that remembers the answer.
pub(crate) struct TrustUi {
    pub(crate) pane: trust::HookTrust,
    pending: Option<(TrustRx, Instant)>,
}

/// Where the Start form's inputs are (in the pattern's order) and the other text fields.
struct Inputs {
    fields: Vec<Entity<InputState>>,
    /// The start point of Start, the new parent of Set parent.
    point: Option<Entity<InputState>>,
    /// The rows of its dropdown (the terminal UI's combo, which also takes a typed value): Start's
    /// parent then every local branch, Set parent's base branches then every other branch.
    point_options: Vec<String>,
}

pub struct FlowDialog {
    seed: FlowSeed,
    actions: Arc<dyn FlowActions>,
    kind: FlowKind,
    pub(crate) phase: Phase,
    pub(crate) message: Option<String>,
    /// The topic type of a Start (index into the workflow's topics).
    pub(crate) topic: usize,
    pub(crate) form: StartForm,
    inputs: Inputs,
    /// The options of the target choice (Finish by, Promote into): `(label, value)`, and the chosen one.
    pub(crate) targets: Vec<(String, String)>,
    pub(crate) target: usize,
    pub(crate) publish: bool,
    pub(crate) with_children: bool,
    /// The dropdown whose list is open (`flow-type`, `flow-issue`, `flow-target`).
    pub(crate) open_choice: Option<&'static str>,
    /// The start point's (or new parent's) open list, and where its band was drawn (the list hangs
    /// from it).
    pub(crate) point_combo: Option<crate::combo_popup::Open<()>>,
    pub(crate) point_bounds: std::rc::Rc<std::cell::Cell<gpui_kit::Bounds<gpui_kit::Pixels>>>,
    pub(crate) run_hooks: bool,
    pub(crate) trust: Option<TrustUi>,
    /// The run now going (or done) is an Abort.
    aborted: bool,
    /// Finish asks how (the type says `ask`): the form has the mode row.
    pub(crate) finish_asks: bool,
    merge_request: Option<MergeRequestSpec>,
    /// The branch Finish / Sync / Set parent act on.
    pub(crate) branch: String,
    /// When the phase was entered (the wait text shows after `SPIN_AFTER`).
    pub(crate) entered: Instant,
    pumping: bool,
    pub(crate) focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl Focusable for FlowDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl FlowDialog {
    pub fn new(
        seed: FlowSeed,
        actions: Arc<dyn FlowActions>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let kind = seed.kind;
        // Finish and Sync act on the checked-out branch (their labels say "current"); Set parent on the
        // one selected in the sidebar.
        let branch = match kind {
            FlowKind::SetParent => seed.selected.clone().or_else(|| seed.current.clone()),
            _ => seed.current.clone().or_else(|| seed.selected.clone()),
        }
        .unwrap_or_default();
        let topic = match kind {
            FlowKind::Start(Some(i)) => i.min(seed.view.topics().len().saturating_sub(1)),
            _ => 0,
        };
        let mut this = Self {
            actions,
            kind,
            phase: Phase::Form,
            message: None,
            topic,
            form: StartForm::new("", &Suggestions::default()),
            inputs: Inputs {
                fields: Vec::new(),
                point: None,
                point_options: Vec::new(),
            },
            targets: Vec::new(),
            target: 0,
            publish: false,
            with_children: false,
            open_choice: None,
            point_combo: None,
            point_bounds: Default::default(),
            run_hooks: false,
            trust: None,
            aborted: false,
            finish_asks: false,
            merge_request: None,
            branch,
            entered: Instant::now(),
            pumping: false,
            focus: cx.focus_handle(),
            _subs: Vec::new(),
            seed,
        };
        match kind {
            FlowKind::Start(_) => this.rebuild_start(window, cx),
            FlowKind::Finish => {
                this.finish_asks = finish_asks(&this.seed.view, &this.branch);
                if this.finish_asks {
                    this.build_finish_mode();
                } else {
                    this.begin_preview(window, cx);
                }
            }
            FlowKind::Resume => this.build_resume(),
            FlowKind::Sync => {}
            FlowKind::Promote => this.build_promote(),
            FlowKind::SetParent => this.build_set_parent(window, cx),
        }
        this
    }

    // -- facts the view and the tests read ------------------------------------------------------------

    pub fn kind(&self) -> FlowKind {
        self.kind
    }

    pub fn title(&self) -> String {
        plain_title(self.kind, &self.seed.view, self.topic, &self.branch)
    }

    /// The name of the phase (a test seam): `form`, `previewing`, `preview`, `running`, `stopped`, `done`.
    pub fn phase_name(&self) -> &'static str {
        match &self.phase {
            Phase::Form => "form",
            Phase::Previewing { .. } => "previewing",
            Phase::Preview(_) => "preview",
            Phase::Running(_) => "running",
            Phase::Stopped { .. } => "stopped",
            Phase::Done(_) => "done",
        }
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The preview on show, when the dialog is at one.
    pub fn preview(&self) -> Option<&FlowPreview> {
        match &self.phase {
            Phase::Preview(p) => Some(p),
            _ => None,
        }
    }

    /// The step lines of the preview or the run (`1. text`, `2. $ hook`).
    pub fn step_lines(&self) -> Vec<String> {
        use gitpoulpi_link::flow::dialog_model::step_text;
        let steps: &[_] = match &self.phase {
            Phase::Preview(p) => &p.steps,
            Phase::Running(r) | Phase::Done(r) | Phase::Stopped { run: r, .. } => &r.progress.steps,
            _ => &[],
        };
        steps
            .iter()
            .enumerate()
            .map(|(i, s)| step_text(i, s).0)
            .collect()
    }

    /// Whether the hook-trust question is open.
    pub fn trust_open(&self) -> bool {
        self.trust.is_some()
    }

    /// The commands the trust question shows, verbatim.
    pub fn trust_lines(&self) -> Vec<String> {
        self.trust
            .as_ref()
            .map(|t| t.pane.lines().iter().map(|(_, l)| l.clone()).collect())
            .unwrap_or_default()
    }

    /// The branch name the Start form renders to, or why it does not.
    pub fn name(&self) -> Result<String, String> {
        self.form.name(|n| self.exists(n))
    }

    pub fn merge_request(&self) -> Option<&MergeRequestSpec> {
        self.merge_request.as_ref()
    }

    pub fn is_form(&self) -> bool {
        matches!(self.phase, Phase::Form)
    }

    /// Whether the buttons the phase offers include Continue and Abort (a conflict stopped the run).
    pub fn is_conflict(&self) -> bool {
        matches!(self.phase, Phase::Stopped { conflict: true, .. })
    }

    pub fn step_states(&self) -> Vec<StepState> {
        match &self.phase {
            Phase::Running(r) | Phase::Done(r) | Phase::Stopped { run: r, .. } => {
                r.progress.state.clone()
            }
            _ => Vec::new(),
        }
    }

    // -- building the forms -----------------------------------------------------------------------------

    fn exists(&self, name: &str) -> bool {
        self.seed.branches.iter().any(|b| b == name)
    }

    /// The concrete branch standing for a base reference (`main` or `master`), when one exists.
    fn concrete(&self, reference: &str) -> Option<String> {
        self.seed
            .view
            .compiled()
            .concrete_base(reference, &|n| self.exists(n))
    }

    fn new_input(
        &mut self,
        value: &str,
        placeholder: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let (value, placeholder) = (value.to_string(), placeholder.to_string());
        cx.new(|cx| {
            let mut s = InputState::new(window, cx).placeholder(placeholder);
            s.set_value(value, window, cx);
            s
        })
    }

    /// Fills the Start form for the chosen type.
    pub fn rebuild_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let topics = self.seed.view.topics();
        let Some(topic) = topics.get(self.topic).cloned() else {
            return;
        };
        let bump = if topic.id.contains("hotfix") || topic.id.contains("patch") {
            Bump::Patch
        } else {
            Bump::Minor
        };
        let suggest = Suggestions {
            user: self.seed.user.clone(),
            today: today_iso(),
            version: next_version(&self.seed.tags, bump),
        };
        let pattern = self
            .seed
            .view
            .compiled()
            .render_pattern(&topic.id)
            .map(|p| p.as_str().to_string())
            .unwrap_or_else(|| topic.pattern.clone());
        self.form = StartForm::new(&pattern, &suggest);
        self._subs.clear();
        let mut fields = Vec::new();
        for i in 0..self.form.fields.len() {
            let token = self.form.fields[i].token;
            let value = self.form.fields[i].value.clone();
            let input = self.new_input(
                &value,
                gitpoulpi_app::flow::form::hint_of(token),
                window,
                cx,
            );
            self._subs.push(cx.subscribe_in(
                &input,
                window,
                move |this: &mut Self, state, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => {
                        let text = state.read(cx).value().to_string();
                        if this.form.fields.get(i).is_some_and(|f| f.value != text) {
                            this.form.fields[i].value = text;
                            this.form.edited(i);
                            this.message = None;
                        }
                        cx.notify();
                    }
                    InputEvent::PressEnter { .. } => this.primary(window, cx),
                    _ => {}
                },
            ));
            fields.push(input);
        }
        // The start point: the type's parent (its concrete spelling), else the checked-out branch.
        let parent = topic.parent.as_deref().and_then(|p| self.concrete(p));
        let mut point_options: Vec<String> = Vec::new();
        for name in parent.iter().chain(self.seed.branches.iter()) {
            if !point_options.contains(name) {
                point_options.push(name.clone());
            }
        }
        let start = parent
            .or_else(|| self.seed.current.clone())
            .unwrap_or_default();
        let point = self.new_input(&start, msg::FIELD_START_FROM.get(), window, cx);
        self._subs.push(cx.subscribe_in(
            &point,
            window,
            |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.primary(window, cx),
                _ => {}
            },
        ));
        self.inputs = Inputs {
            fields,
            point: Some(point),
            point_options,
        };
        self.publish = false;
        self.focus_first(window, cx);
    }

    fn focus_first(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = match self.inputs.fields.first().or(self.inputs.point.as_ref()) {
            Some(input) => input.read(cx).focus_handle(cx),
            None => self.focus.clone(),
        };
        window.defer(cx, move |window, cx| handle.focus(window, cx));
    }

    fn build_finish_mode(&mut self) {
        self.targets = vec![
            (msg::FINISH_LOCAL.get().to_string(), "local-merge".into()),
            (
                msg::FINISH_REQUEST.get().to_string(),
                "merge-request".into(),
            ),
        ];
        self.target = 0;
    }

    /// The Resume dialog: the stopped action's steps, Continue / Abort.
    fn build_resume(&mut self) {
        let Some(StoppedFlow {
            steps,
            failed,
            message,
            ..
        }) = self.actions.stopped()
        else {
            self.message = Some(msg::WHY_NOTHING_STOPPED.get().to_string());
            return;
        };
        let (_, rx) = std::sync::mpsc::channel();
        self.phase = Phase::Stopped {
            run: Run {
                progress: RunProgress::stopped_at(steps, failed),
                rx,
            },
            message,
            conflict: true,
        };
    }

    fn has_form(&self) -> bool {
        match self.kind {
            FlowKind::Finish => self.finish_asks,
            FlowKind::Resume => false,
            _ => true,
        }
    }

    fn build_promote(&mut self) {
        let wf = &self.seed.view.report.workflow;
        self.targets = wf
            .bases
            .iter()
            .filter(|b| b.environment && b.parent.is_some())
            .map(|b| {
                let parent = b.parent.clone().unwrap_or_default();
                (msg::promote_option(&b.name, &parent), b.name.clone())
            })
            .collect();
        self.target = 0;
    }

    fn build_set_parent(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self
            .seed
            .view
            .branch(&self.branch)
            .and_then(|b| b.parent.as_ref())
            .map(|p| p.name.clone())
            .unwrap_or_default();
        let point = self.new_input(&current, msg::PICK_TARGET.get(), window, cx);
        self._subs.push(cx.subscribe_in(
            &point,
            window,
            |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => this.primary(window, cx),
                _ => {}
            },
        ));
        self.inputs.point = Some(point);
        self.inputs.point_options = self.branch_names();
        self.focus_first(window, cx);
    }

    /// The branches a typed parent or start point may name (for the hint under the field).
    pub fn branch_names(&self) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for name in self
            .seed
            .view
            .base_names()
            .into_iter()
            .chain(self.seed.branches.iter().cloned())
        {
            if name != self.branch && !names.contains(&name) {
                names.push(name);
            }
        }
        names
    }

    /// The labels of the target choice (Finish by, Promote into).
    pub fn target_labels(&self) -> Vec<String> {
        self.targets.iter().map(|(l, _)| l.clone()).collect()
    }

    pub fn issues(&self) -> &[(String, String)] {
        &self.seed.issues
    }

    pub(crate) fn has_issue_picker(&self) -> bool {
        (self.form.has(Token::Issue) || self.form.has(Token::IssueKey))
            && !self.seed.issues.is_empty()
    }

    pub fn topic_labels(&self) -> Vec<String> {
        self.seed
            .view
            .topics()
            .iter()
            .map(|t| t.display_label().to_string())
            .collect()
    }

    // -- the request -------------------------------------------------------------------------------------

    /// What the start point's (or new parent's) box holds, trimmed; `None` when empty.
    pub fn point_text(&self, cx: &App) -> Option<String> {
        self.inputs
            .point
            .as_ref()
            .map(|p| p.read(cx).value().trim().to_string())
            .filter(|t| !t.is_empty())
    }

    /// The action the form describes, or why it cannot run yet.
    fn request(&self, cx: &App) -> Result<FlowRequest, String> {
        let point = self.point_text(cx);
        let chosen = self.targets.get(self.target).map(|(_, v)| v.as_str());
        build_request(
            self.kind,
            &RequestInputs {
                view: &self.seed.view,
                topic: self.topic,
                fields: self.form.values(),
                name: &|| self.form.name(|n| self.exists(n)),
                start_point: match self.kind {
                    FlowKind::Start(_) => point.clone().or_else(|| self.seed.current.clone()),
                    _ => self.seed.current.clone(),
                },
                publish: self.publish,
                branch: &self.branch,
                finish_asks: self.finish_asks,
                target: match self.kind {
                    FlowKind::SetParent => point.as_deref(),
                    _ => chosen,
                },
                with_children: self.with_children,
                run_hooks: self.run_hooks,
                concrete: &|r| self.concrete(r),
            },
        )
    }

    fn begin_preview(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.request(cx) {
            Ok(mut request) => {
                // The preview lists the hooks that *could* run; whether they do is the checkbox's say at
                // execute time.
                request.run_hooks = true;
                let rx = self.actions.preview(&request);
                self.phase = Phase::Previewing {
                    rx,
                    since: Instant::now(),
                };
                self.message = None;
                self.entered = Instant::now();
                self.notify_late(cx);
                self.ensure_pump(window, cx);
            }
            Err(why) => self.message = Some(why),
        }
        cx.notify();
    }

    fn begin_run(&mut self, preview: &FlowPreview, window: &mut Window, cx: &mut Context<Self>) {
        let Ok(request) = self.request(cx) else {
            return;
        };
        let rx = self.actions.execute(&request);
        let progress = RunProgress::from_preview(preview, self.run_hooks);
        self.phase = Phase::Running(Run { progress, rx });
        self.message = None;
        self.entered = Instant::now();
        self.notify_late(cx);
        self.ensure_pump(window, cx);
    }

    // -- hook trust --------------------------------------------------------------------------------------

    /// Opens the question about the committed hooks over the preview.
    fn ask_hook_trust(
        &mut self,
        preview: &FlowPreview,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let gitpoulpi_core::workflow::HooksTrust::Untrusted { hash, previous } = &preview.trust
        else {
            return;
        };
        self.trust = Some(TrustUi {
            pane: trust::HookTrust::new(hash.clone(), &preview.hook_lines, previous.as_deref()),
            pending: None,
        });
        self.message = None;
        self.focus.focus(window, cx);
    }

    /// An answer of the hook trust question: "Run without hooks" runs now, "Trust and run" asks the daemon
    /// to remember the hash first (it re-reads the file and refuses when it changed since).
    pub fn hook_trust_pick(&mut self, pick: Pick, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Preview(preview) = &self.phase else {
            self.trust = None;
            return;
        };
        let preview = preview.clone();
        match pick {
            Pick::Skip => {
                self.trust = None;
                self.run_hooks = false;
                self.begin_run(&preview, window, cx);
            }
            Pick::Trust => {
                if let Some(ui) = &mut self.trust {
                    if ui.pending.is_none() {
                        let rx = self.actions.trust_hooks(&ui.pane.hash);
                        ui.pending = Some((rx, Instant::now()));
                        self.ensure_pump(window, cx);
                    }
                }
            }
        }
        cx.notify();
    }

    fn poll_hook_trust(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ui) = &mut self.trust else {
            return;
        };
        let Some((rx, _)) = &ui.pending else {
            return;
        };
        let answer = match rx.try_recv() {
            Ok(answer) => answer,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Err(msg::LOST.get().into()),
        };
        self.trust = None;
        match answer {
            Ok(()) => {
                self.run_hooks = true;
                if let Phase::Preview(preview) = &self.phase {
                    let preview = preview.clone();
                    self.begin_run(&preview, window, cx);
                }
            }
            Err(why) => {
                self.begin_preview(window, cx);
                self.message = Some(why);
            }
        }
    }

    // -- polling -----------------------------------------------------------------------------------------

    /// A request or a run is on its way.
    pub fn animating(&self) -> bool {
        matches!(self.phase, Phase::Previewing { .. } | Phase::Running(_))
            || self.trust.as_ref().is_some_and(|t| t.pending.is_some())
    }

    /// Starts the task that takes the answers while one is awaited. It holds the dialog, so a request
    /// goes on and reports when the dialog was closed meanwhile.
    fn ensure_pump(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pumping || !self.animating() {
            return;
        }
        self.pumping = true;
        let keep = cx.entity();
        let notifier = crate::hosting::wake::notifier();
        let mut seen = notifier.epoch();
        cx.spawn_in(window, async move |_, cx| loop {
            let more = keep
                .update_in(cx, |this, window, cx| {
                    this.drain(window, cx);
                    if !this.animating() {
                        this.pumping = false;
                    }
                    this.pumping
                })
                .unwrap_or(false);
            if !more {
                break;
            }
            notifier.changed(&mut seen).await;
        })
        .detach();
    }

    /// Draws again once the wait outlasts `SPIN_AFTER` (the wait text appears then).
    fn notify_late(&self, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SPIN_AFTER).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
    }

    /// Takes what the channels hold (the tests call it after waiting for the wake).
    pub fn drain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.poll_hook_trust(window, cx);
        let phase = std::mem::replace(&mut self.phase, Phase::Form);
        let mut said = None;
        self.phase = match phase {
            Phase::Previewing { rx, since } => match rx.try_recv() {
                Ok(Ok(preview)) => {
                    self.entered = Instant::now();
                    Phase::Preview(preview)
                }
                Ok(Err(why)) => {
                    self.message = Some(why);
                    // Finish has no form to go back to: stay on a closed preview with the reason shown.
                    if !self.has_form() {
                        Phase::Preview(FlowPreview {
                            blockers: vec![self.message.take().unwrap_or_default()],
                            ..Default::default()
                        })
                    } else {
                        Phase::Form
                    }
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => Phase::Previewing { rx, since },
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.message = Some(msg::LOST.get().into());
                    Phase::Form
                }
            },
            Phase::Running(mut run) => {
                let mut next: Option<End> = None;
                while let Ok(event) = run.rx.try_recv() {
                    match run.progress.apply(event) {
                        Applied::Progress => {}
                        Applied::MergeRequest(spec) => self.merge_request = Some(spec),
                        Applied::Failed { message, conflict } => {
                            next = Some(End::Failed(message, conflict));
                            break;
                        }
                        Applied::Finished => {
                            said = Some(if self.aborted {
                                msg::ABORTED.get().to_string()
                            } else {
                                msg::finished(plain_title(
                                    self.kind,
                                    &self.seed.view,
                                    self.topic,
                                    &self.branch,
                                ))
                            });
                            next = Some(End::Finished);
                            break;
                        }
                    }
                }
                match next {
                    Some(End::Finished) => Phase::Done(run),
                    Some(End::Failed(message, conflict)) => {
                        status::set_error(cx, message.clone());
                        Phase::Stopped {
                            run,
                            message,
                            conflict,
                        }
                    }
                    None => Phase::Running(run),
                }
            }
            other => other,
        };
        if let Some(text) = said {
            status::set(cx, text);
            // A run can change what the report says without moving a ref (a parent is git config).
            crate::flow::reload(cx);
            if let Some(spec) = self.merge_request.take() {
                crate::flow::offer_merge_request(spec, cx);
            }
        }
        // A retry after a failed trust asks again: keep the pump going while something is awaited.
        self.ensure_pump(window, cx);
        cx.notify();
    }

    // -- activation ----------------------------------------------------------------------------------------

    /// Picks the topic type of a Start form.
    pub fn pick_topic(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if i != self.topic && i < self.seed.view.topics().len() {
            self.topic = i;
            self.message = None;
            self.rebuild_start(window, cx);
            cx.notify();
        }
    }

    /// Picks an issue of the tracker: fills `{issue}` and a slug from its title.
    pub fn pick_issue(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((reference, title)) = self.seed.issues.get(i).cloned() else {
            return;
        };
        self.form.pick_issue(&reference, &title);
        for (n, input) in self.inputs.fields.clone().iter().enumerate() {
            let value = self.form.fields[n].value.clone();
            if input.read(cx).value() != value {
                input.update(cx, |s, cx| s.set_value(value, window, cx));
            }
        }
        self.message = None;
        cx.notify();
    }

    pub fn pick_target(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.targets.len() {
            self.target = i;
            cx.notify();
        }
    }

    /// Types `text` into the `i`th field of the Start form (tests).
    pub fn set_field(&mut self, i: usize, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.inputs.fields.get(i).cloned() {
            input.update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
            if let Some(f) = self.form.fields.get_mut(i) {
                f.value = text.to_string();
            }
            self.form.edited(i);
        }
    }

    /// Whether the start point's (or new parent's) list is open.
    pub fn point_list_open(&self) -> bool {
        self.point_combo.is_some()
    }

    /// The rows of the start point's (or new parent's) dropdown.
    pub fn point_options(&self) -> &[String] {
        &self.inputs.point_options
    }

    /// Opens the start point's (or new parent's) list under its band: the terminal UI's combo with its
    /// search line, which also takes a name no row holds.
    pub fn open_point_combo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use crate::combo_popup::{ComboEvent, ComboPopup, ComboRow};
        use gpui_kit::Focusable as _;
        let held = self.point_text(cx).unwrap_or_default();
        let rows = self
            .inputs
            .point_options
            .iter()
            .map(|n| ComboRow::new(n.clone(), n.clone(), *n == held))
            .collect();
        let field = self.point_bounds.get();
        let back_to = window.focused(cx);
        let view = cx.new(|cx| ComboPopup::new(rows, field, "flow-point", cx).with_custom());
        let sub = cx.subscribe_in(&view, window, |this, _, ev: &ComboEvent, window, cx| {
            let ev = ev.clone();
            this.close_point_combo(window, cx);
            if let ComboEvent::Picked(name) = ev {
                this.set_point(&name, window, cx);
            }
            cx.notify();
        });
        let focus = view.read(cx).focus_handle(cx);
        self.point_combo = Some(crate::combo_popup::Open {
            view,
            target: (),
            back_to,
            _sub: sub,
        });
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    pub(crate) fn close_point_combo(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(open) = self.point_combo.take() {
            if let Some(back) = open.back_to {
                window.focus(&back, cx);
            }
            cx.notify();
        }
    }

    /// Types `text` into the start point (Start) or the new parent (Set parent).
    pub fn set_point(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(input) = self.inputs.point.clone() {
            input.update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
        }
    }

    pub fn toggle_publish(&mut self, cx: &mut Context<Self>) {
        self.publish = !self.publish;
        cx.notify();
    }

    pub fn toggle_children(&mut self, cx: &mut Context<Self>) {
        self.with_children = !self.with_children;
        cx.notify();
    }

    pub fn toggle_hooks(&mut self, cx: &mut Context<Self>) {
        self.run_hooks = !self.run_hooks;
        cx.notify();
    }

    /// The main button (Enter): Preview, then the action itself, Continue after a conflict, Close when done.
    pub fn primary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let phase = std::mem::replace(&mut self.phase, Phase::Form);
        match phase {
            Phase::Form => {
                self.begin_preview(window, cx);
                return;
            }
            Phase::Preview(preview) => {
                if preview.blockers.is_empty() && untrusted(&preview) && self.trust.is_none() {
                    // Committed hooks nobody trusted: ask before anything runs.
                    self.ask_hook_trust(&preview, window, cx);
                    self.phase = Phase::Preview(preview);
                } else if self.trust.is_some() {
                    // The question owns Enter: it answers nothing until an answer was chosen.
                    self.phase = Phase::Preview(preview);
                } else if preview.blockers.is_empty() {
                    self.begin_run(&preview, window, cx);
                    if !matches!(self.phase, Phase::Running(_)) {
                        self.phase = Phase::Preview(preview);
                    }
                } else {
                    self.phase = Phase::Preview(preview);
                }
            }
            Phase::Stopped {
                run,
                conflict: true,
                ..
            } => {
                let rx = self.actions.resume(Resume::Continue);
                let mut progress = run.progress;
                progress.retry_failed();
                self.phase = Phase::Running(Run { progress, rx });
                self.entered = Instant::now();
                self.ensure_pump(window, cx);
            }
            Phase::Stopped {
                run,
                message,
                conflict: false,
            } => {
                self.phase = Phase::Stopped {
                    run,
                    message,
                    conflict: false,
                };
                window.close_dialog(cx);
            }
            Phase::Done(run) => {
                self.phase = Phase::Done(run);
                window.close_dialog(cx);
            }
            other => self.phase = other,
        }
        cx.notify();
    }

    /// The second button (Escape): Cancel, Back from a preview to the form, Close.
    pub fn secondary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Cancel of the hook trust question goes back to the preview.
        if let Some(ui) = &self.trust {
            if ui.pending.is_none() {
                self.trust = None;
            }
            cx.notify();
            return;
        }
        match &self.phase {
            // Back from a preview to the form (Finish and Resume have none).
            Phase::Preview(_) if self.has_form() => {
                self.phase = Phase::Form;
                self.message = None;
                self.focus_first(window, cx);
            }
            // A run goes on in the daemon; the dialog stays so its end is seen.
            Phase::Running(_) => {}
            _ => window.close_dialog(cx),
        }
        cx.notify();
    }

    /// Abort after a conflict.
    pub fn abort(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.is_conflict() {
            return;
        }
        if let Phase::Stopped { mut run, .. } = std::mem::replace(&mut self.phase, Phase::Form) {
            run.rx = self.actions.resume(Resume::Abort);
            self.aborted = true;
            self.phase = Phase::Running(run);
            self.entered = Instant::now();
            self.ensure_pump(window, cx);
        }
        cx.notify();
    }
}

struct Open(gpui_kit::WeakEntity<FlowDialog>);
impl gpui_kit::Global for Open {}

/// The dialog that was opened last, while it lives (the tests drive it).
pub fn current(cx: &App) -> Option<Entity<FlowDialog>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Opens the dialog over the window.
pub fn open(
    seed: FlowSeed,
    actions: Arc<dyn FlowActions>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<FlowDialog> {
    let dialog = cx.new(|cx| FlowDialog::new(seed, actions, window, cx));
    cx.set_global(Open(dialog.downgrade()));
    let held = dialog.clone();
    window.open_dialog(cx, move |d, window, cx| {
        let view = held.clone();
        d.close_button(true)
            .overlay_closable(false)
            .keyboard(false)
            .w(zpx(crate::form_dialog::WIDE_FORM))
            .p_0()
            .movable("flow", view.clone(), window, cx)
    });
    let focus = dialog.clone();
    window.defer(cx, move |window, cx| {
        if focus.read(cx).is_form() {
            focus.update(cx, |d, cx| d.focus_first(window, cx));
        } else {
            let handle = focus.read(cx).focus.clone();
            handle.focus(window, cx);
        }
    });
    dialog
}
