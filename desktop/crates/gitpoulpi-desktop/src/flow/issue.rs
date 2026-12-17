//! Host-driven flows on the desktop: "Flow: New Issue <type>..." (the issue made from the workflow's
//! template, then the branch the host or a bot makes), the waiting card (elapsed, stop) and "Flow: Pick Up
//! Host Branch..." (take over an issue's, a request's or a branch's work). The terminal UI's
//! `flow/issue_flow.rs` is the reference.
//!
//! Every host call runs on its own thread over the shared engine (`gitpoulpi_hosting::flow_engine`) and
//! answers on a channel that the dialog takes when the window's wake says one landed, so the render thread
//! never waits. The git half (fetch, create the tracking branch, record the parent, check out) is one
//! `FlowRun` request of action `pick_up` (`gitpoulpi_link::flow::issue::PickUp`), journaled like every
//! flow action.

use crate::check::Checkbox;
use crate::commands::dialog_badges::NavSpot as _;
use crate::movable::Movable as _;
use crate::zoom::zpx;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_app::flow::view::FlowView;
use gitpoulpi_app::palette::vocab::flow::FlowCmd;
use gitpoulpi_core::workflow::{IssueFlow, IssueFlowMode, WaitFor};
use gitpoulpi_hosting::flow_engine::{self, Found, HostMade};
use gitpoulpi_hosting::{CreatedIssue, HostingClient, Integration};
use gitpoulpi_i18n::msg::flow as msg;
use gitpoulpi_link::flow::issue::{
    parse_reference, watch, DaemonPickUp, PickUp, Reference, Target,
};
use gitpoulpi_link::hosting_task::ClientFactory;
use gpui_kit::component::{
    h_flex,
    input::{Input, InputEvent, InputState},
    v_flex, WindowExt as _,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, App, AppContext as _, Context, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, SharedString, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window,
};

use crate::app::Workspace;
use crate::commands::status;
use crate::theme::Skin;

/// A request in flight for longer than this shows its wait text.
const SPIN_AFTER: Duration = Duration::from_millis(150);

/// What the window knows when it opens the dialog.
#[derive(Clone)]
pub struct IssueSeed {
    pub view: Arc<FlowView>,
    pub kind: IssueKind,
    pub issue_target: Option<Target>,
    pub code_target: Option<Target>,
    pub integrations: Vec<Integration>,
    pub factory: Arc<dyn ClientFactory>,
    pub picker: Arc<dyn PickUp>,
    /// The default remote's name, and the branches it has (without it).
    pub remote: String,
    pub remote_branches: Vec<String>,
    pub repo_root: PathBuf,
    /// The repository's `repo-state.toml`, where watched issues live.
    pub state_path: PathBuf,
    pub user: Option<String>,
    /// For [`IssueKind::Appeared`]: the watched issue and the branches a fetch brought for it.
    pub appeared: Option<(u64, Vec<String>)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IssueKind {
    /// New issue; `Some(i)` fixes the type (the i-th of the workflow).
    New(Option<usize>),
    /// Take over an issue's, a request's or a branch's work.
    PickUp,
    /// A fetch brought the branch of a watched issue (the seed's `appeared`): the card offers to pick it up.
    Appeared,
}

#[derive(Clone, Copy)]
enum Work {
    Creating,
    Making,
    Looking,
}

enum Phase {
    Form,
    Working(Work),
    Waiting {
        since: Instant,
        number: u64,
        wait: WaitFor,
        max: Duration,
    },
    Found {
        number: Option<u64>,
        found: Found,
    },
    Picking,
    Done(String),
    Failed(String),
}

enum Msg {
    Created(Result<CreatedIssue, String>),
    Made(Result<HostMade, String>),
    Waited(Result<(Found, bool), String>),
    Looked(Result<(Option<u64>, Found), String>),
}

pub struct IssueFlowDialog {
    seed: IssueSeed,
    kind: IssueKind,
    phase: Phase,
    message: Option<String>,
    topic: usize,
    title: Entity<InputState>,
    reference: Entity<InputState>,
    pick_after: bool,
    rx: Option<Receiver<Msg>>,
    pick_rx: Option<Receiver<Result<String, String>>>,
    /// The watched issue a running pick-up settles.
    pick_number: Option<u64>,
    cancel: Arc<AtomicBool>,
    /// The issue made, when it was.
    issue: Option<CreatedIssue>,
    entered: Instant,
    pumping: bool,
    focus: FocusHandle,
    _subs: Vec<Subscription>,
}

impl Focusable for IssueFlowDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

fn flow_of(seed: &IssueSeed) -> IssueFlow {
    seed.view
        .report
        .workflow
        .issue_flow
        .clone()
        .unwrap_or_default()
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())
}

fn client_of(seed: &IssueSeed, target: &Target) -> Result<Box<dyn HostingClient>, String> {
    seed.factory
        .client(&target.integration, &seed.integrations)
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))
}

fn type_ids(seed: &IssueSeed) -> Vec<String> {
    seed.view.topics().iter().map(|t| t.id.clone()).collect()
}

impl IssueFlowDialog {
    pub fn new(seed: IssueSeed, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let kind = seed.kind;
        let topic = match kind {
            IssueKind::New(Some(i)) => i.min(seed.view.topics().len().saturating_sub(1)),
            _ => 0,
        };
        let title = cx.new(|cx| InputState::new(window, cx));
        let reference =
            cx.new(|cx| InputState::new(window, cx).placeholder(msg::ISSUE_HINT_REFERENCE.get()));
        crate::hints::follow(
            &reference,
            || msg::ISSUE_HINT_REFERENCE.get().to_string(),
            cx,
        );
        let subs = vec![
            cx.subscribe_in(
                &title,
                window,
                |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => this.message = None,
                    InputEvent::PressEnter { .. } => this.primary(window, cx),
                    _ => {}
                },
            ),
            cx.subscribe_in(
                &reference,
                window,
                |this: &mut Self, _, ev: &InputEvent, window, cx| match ev {
                    InputEvent::Change => this.message = None,
                    InputEvent::PressEnter { .. } => this.primary(window, cx),
                    _ => {}
                },
            ),
        ];
        let appeared = seed
            .appeared
            .clone()
            .filter(|_| kind == IssueKind::Appeared);
        let phase = match &appeared {
            Some((number, branches)) => Phase::Found {
                number: Some(*number),
                found: Found {
                    branches: branches.clone(),
                    ..Found::default()
                },
            },
            None => Phase::Form,
        };
        let this = Self {
            kind,
            phase,
            message: None,
            topic,
            title,
            reference,
            pick_after: true,
            rx: None,
            pick_rx: None,
            pick_number: appeared.map(|(n, _)| n),
            cancel: Arc::new(AtomicBool::new(false)),
            issue: None,
            entered: Instant::now(),
            pumping: false,
            focus: cx.focus_handle(),
            _subs: subs,
            seed,
        };
        this.focus_field(window, cx);
        this
    }

    fn focus_field(&self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = match self.kind {
            IssueKind::New(_) => self.title.read(cx).focus_handle(cx),
            IssueKind::PickUp => self.reference.read(cx).focus_handle(cx),
            // The card has no field: the dialog itself takes the keys (Enter picks up, Esc says later).
            IssueKind::Appeared => self.focus.clone(),
        };
        window.defer(cx, move |window, cx| handle.focus(window, cx));
    }

    fn flow(&self) -> IssueFlow {
        flow_of(&self.seed)
    }

    // -- what the tests read --------------------------------------------------------------------------------

    /// The name of the phase: `form`, `working`, `waiting`, `found`, `picking`, `done`, `failed`.
    pub fn phase_name(&self) -> &'static str {
        match &self.phase {
            Phase::Form => "form",
            Phase::Working(..) => "working",
            Phase::Waiting { .. } => "waiting",
            Phase::Found { .. } => "found",
            Phase::Picking => "picking",
            Phase::Done(_) => "done",
            Phase::Failed(_) => "failed",
        }
    }

    pub fn message(&self) -> Option<&str> {
        self.message.as_deref()
    }

    /// The text of the end of the flow (`done` or `failed`).
    pub fn outcome(&self) -> Option<&str> {
        match &self.phase {
            Phase::Done(t) | Phase::Failed(t) => Some(t),
            _ => None,
        }
    }

    /// The branches the host or the lookup found.
    pub fn found_branches(&self) -> Vec<String> {
        match &self.phase {
            Phase::Found { found, .. } => found.branches.clone(),
            _ => Vec::new(),
        }
    }

    pub fn title_text(&self) -> String {
        match self.kind {
            IssueKind::New(_) => {
                let label = self
                    .seed
                    .view
                    .topics()
                    .get(self.topic)
                    .map(|t| t.display_label().to_string())
                    .unwrap_or_default();
                msg::issue_title_new(&label)
            }
            IssueKind::PickUp => msg::ISSUE_TITLE_PICK_UP.get().to_string(),
            IssueKind::Appeared => {
                let number = self.seed.appeared.as_ref().map_or(0, |(n, _)| *n);
                msg::issue_title_appeared(number)
            }
        }
    }

    pub fn set_title(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.title
            .update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
    }

    pub fn set_reference(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.reference
            .update(cx, |s, cx| s.set_value(text.to_string(), window, cx));
    }

    pub fn set_pick_after(&mut self, on: bool, cx: &mut Context<Self>) {
        self.pick_after = on;
        cx.notify();
    }

    // -- the work -----------------------------------------------------------------------------------------

    fn spawn(&mut self, work: impl FnOnce(Sender<Msg>) + Send + 'static) {
        let (tx, rx) = channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            work(tx);
            gitpoulpi_link::redraw::poke();
        });
    }

    fn go(&mut self, phase: Phase, window: &mut Window, cx: &mut Context<Self>) {
        self.phase = phase;
        self.entered = Instant::now();
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SPIN_AFTER).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        })
        .detach();
        self.ensure_pump(window, cx);
        cx.notify();
    }

    fn create_issue(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value().trim().to_string();
        if title.is_empty() {
            self.message = Some(msg::ISSUE_NEED_TITLE.get().into());
            return cx.notify();
        }
        let Some(target) = self.seed.issue_target.clone() else {
            self.message = Some(msg::ISSUE_WHY_NO_TRACKER.get().into());
            return cx.notify();
        };
        let Some(topic) = self.seed.view.topics().get(self.topic).cloned() else {
            return;
        };
        let seed = self.seed.clone();
        let flow = self.flow();
        let user = seed.user.clone().unwrap_or_default();
        self.message = None;
        self.spawn(move |tx| {
            let result = (|| {
                let template = flow.description_template.as_deref().map(|rel| {
                    std::fs::read_to_string(seed.repo_root.join(rel)).unwrap_or_default()
                });
                let draft = gitpoulpi_core::workflow::issue_draft(
                    &flow,
                    &topic.id,
                    &title,
                    template.as_deref(),
                    &user,
                    &gitpoulpi_core::time::today(),
                );
                let client = client_of(&seed, &target)?;
                let issue = runtime()?
                    .block_on(flow_engine::create_issue(
                        &*client,
                        &target.project,
                        &draft,
                        None,
                    ))
                    .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
                watch(
                    &seed.state_path,
                    Some(gitpoulpi_session::WatchedIssue {
                        number: issue.number,
                        type_id: topic.id.clone(),
                        title: draft.title.clone(),
                        created: gitpoulpi_core::time::unix_now(),
                    }),
                    None,
                );
                Ok(issue)
            })();
            let _ = tx.send(Msg::Created(result));
        });
        self.go(Phase::Working(Work::Creating), window, cx);
    }

    /// The issue exists: what the mode does next.
    fn after_created(
        &mut self,
        created: CreatedIssue,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.message = Some(msg::issue_created(&created.reference));
        let number = created.number;
        let flow = self.flow();
        let topic = self
            .seed
            .view
            .topics()
            .get(self.topic)
            .cloned()
            .unwrap_or_default();
        let title = self.title.read(cx).value().trim().to_string();
        self.issue = Some(created);
        match flow.mode {
            IssueFlowMode::Local => {
                let said = self.message.take().unwrap_or_default();
                self.go(Phase::Done(said), window, cx);
            }
            IssueFlowMode::HostCreatesBranch => {
                let Some(code) = self
                    .seed
                    .code_target
                    .clone()
                    .or(self.seed.issue_target.clone())
                else {
                    return;
                };
                let compiled = self.seed.view.compiled();
                let remote_branches = self.seed.remote_branches.clone();
                let from = topic.parent.as_deref().and_then(|p| {
                    compiled.concrete_base(p, &|n| remote_branches.iter().any(|b| b == n))
                });
                let Some(from) = from else {
                    return self.go(
                        Phase::Failed(msg::ISSUE_PARENT_MISSING.get().into()),
                        window,
                        cx,
                    );
                };
                let seed = self.seed.clone();
                let topic_id = topic.id.clone();
                let open_request = flow.wants_merge_request();
                self.spawn(move |tx| {
                    let result = (|| {
                        let name =
                            flow_engine::issue_branch_name(&flow, &topic_id, number, &title)?;
                        let client = client_of(&seed, &code)?;
                        runtime()?
                            .block_on(flow_engine::host_creates_branch(
                                &*client,
                                &code.project,
                                number,
                                &name,
                                &from,
                                &from,
                                &title,
                                open_request,
                            ))
                            .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))
                    })();
                    let _ = tx.send(Msg::Made(result));
                });
                self.go(Phase::Working(Work::Making), window, cx);
            }
            IssueFlowMode::Bot => self.begin_wait(number, flow, window, cx),
        }
    }

    fn begin_wait(
        &mut self,
        number: u64,
        flow: IssueFlow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(code) = self
            .seed
            .code_target
            .clone()
            .or(self.seed.issue_target.clone())
        else {
            return;
        };
        let wait = flow.wait_kind();
        let max = flow.timeout();
        let seed = self.seed.clone();
        let types = type_ids(&seed);
        self.cancel = Arc::new(AtomicBool::new(false));
        let cancel = Arc::clone(&self.cancel);
        self.spawn(move |tx| {
            let result = (|| {
                let client = client_of(&seed, &code)?;
                let rt = runtime()?;
                let started = Instant::now();
                let mut attempt = 0u32;
                let mut last = Found::default();
                loop {
                    if cancel.load(Ordering::SeqCst) {
                        return Err(String::new());
                    }
                    match rt.block_on(flow_engine::find_for_issue(
                        &*client,
                        &code.project,
                        &flow,
                        &types,
                        number,
                    )) {
                        Ok(found) => {
                            if found.satisfies(wait) {
                                return Ok((found, false));
                            }
                            last = found;
                        }
                        Err(e) if attempt == 0 => {
                            return Err(gitpoulpi_link::hosting_task::error_text(&e));
                        }
                        Err(_) => {}
                    }
                    let pause = flow_engine::backoff(attempt);
                    if started.elapsed() + pause > max {
                        return Ok((last, true));
                    }
                    // Sleep in slices so a stop is heard at once.
                    let until = Instant::now() + pause;
                    while Instant::now() < until {
                        if cancel.load(Ordering::SeqCst) {
                            return Err(String::new());
                        }
                        std::thread::sleep(Duration::from_millis(25));
                    }
                    attempt += 1;
                }
            })();
            // A stop sends nothing: the dialog is gone.
            if matches!(&result, Err(e) if e.is_empty()) {
                return;
            }
            let _ = tx.send(Msg::Waited(result));
        });
        self.go(
            Phase::Waiting {
                since: Instant::now(),
                number,
                wait,
                max,
            },
            window,
            cx,
        );
    }

    fn look_up(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.reference.read(cx).value().to_string();
        let Some(reference) = parse_reference(&text) else {
            self.message = Some(msg::ISSUE_NEED_REFERENCE.get().into());
            return cx.notify();
        };
        self.message = None;
        match reference {
            Reference::Branch(name) => self.go(
                Phase::Found {
                    number: None,
                    found: Found {
                        branches: vec![name],
                        ..Found::default()
                    },
                },
                window,
                cx,
            ),
            Reference::Issue(_) | Reference::Request(_) => {
                let Some(code) = self
                    .seed
                    .code_target
                    .clone()
                    .or(self.seed.issue_target.clone())
                else {
                    self.message = Some(msg::ISSUE_WHY_NO_TRACKER.get().into());
                    return cx.notify();
                };
                let seed = self.seed.clone();
                let flow = self.flow();
                let types = type_ids(&seed);
                self.spawn(move |tx| {
                    let result = (|| {
                        let client = client_of(&seed, &code)?;
                        let rt = runtime()?;
                        match reference {
                            Reference::Issue(n) => rt
                                .block_on(flow_engine::find_for_issue(
                                    &*client,
                                    &code.project,
                                    &flow,
                                    &types,
                                    n,
                                ))
                                .map(|f| (Some(n), f))
                                .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e)),
                            Reference::Request(n) => {
                                let detail = rt
                                    .block_on(client.pull_request_detail(&code.project, n))
                                    .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
                                let mut found = Found::default();
                                found.branches.push(detail.summary.source_branch.clone());
                                found.requests.push(detail.summary);
                                Ok((None, found))
                            }
                            Reference::Branch(_) => unreachable!("handled above"),
                        }
                    })();
                    let _ = tx.send(Msg::Looked(result));
                });
                self.go(Phase::Working(Work::Looking), window, cx);
            }
        }
    }

    fn begin_pick(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Phase::Found { found, number } = &self.phase else {
            return;
        };
        self.pick_number = number.or_else(|| self.issue.as_ref().map(|c| c.number));
        let Some(branch) = found.best_branch().map(str::to_string) else {
            self.message = Some(msg::ISSUE_FOUND_NONE.get().into());
            return cx.notify();
        };
        let parent = found.request_of(&branch).map(|r| r.target_branch.clone());
        self.pick_rx = Some(self.seed.picker.pick_up(
            &self.seed.remote,
            &branch,
            parent.as_deref(),
        ));
        self.message = None;
        self.go(Phase::Picking, window, cx);
    }

    // -- polling ------------------------------------------------------------------------------------------

    /// A request or a wait is on its way.
    pub fn animating(&self) -> bool {
        matches!(
            self.phase,
            Phase::Working(..) | Phase::Waiting { .. } | Phase::Picking
        )
    }

    /// The task that takes the answers while one is awaited. It holds the dialog, so a call goes on and
    /// reports when the dialog was closed meanwhile.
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

    /// Takes what the channels hold.
    pub fn drain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut said: Option<String> = None;
        let message = self.rx.as_ref().map(|rx| rx.try_recv());
        match message {
            Some(Ok(Msg::Created(Ok(created)))) => {
                self.rx = None;
                said = Some(msg::issue_created(&created.reference));
                self.after_created(created, window, cx);
            }
            Some(Ok(Msg::Created(Err(why)))) => {
                self.rx = None;
                self.phase = Phase::Form;
                self.message = Some(why);
            }
            Some(Ok(Msg::Made(Ok(made)))) => {
                self.rx = None;
                let mut found = Found {
                    branches: vec![made.branch.name.clone()],
                    ..Found::default()
                };
                let mut line = msg::issue_made(&made.branch.name);
                if let Some(request) = &made.request {
                    line = format!("{line}. {}", msg::issue_request_opened(request.number));
                    found.requests.push(gitpoulpi_hosting::PullRequestSummary {
                        number: request.number,
                        iid_label: format!("#{}", request.number),
                        source_branch: made.branch.name.clone(),
                        target_branch: String::new(),
                        web_url: request.web_url.clone(),
                        ..Default::default()
                    });
                }
                if let Some(w) = &made.warning {
                    line = format!("{line} ({w})");
                }
                said = Some(line);
                self.finish_found(found, window, cx);
            }
            Some(Ok(Msg::Made(Err(why)))) | Some(Ok(Msg::Waited(Err(why)))) => {
                self.rx = None;
                self.phase = Phase::Failed(why);
            }
            Some(Ok(Msg::Waited(Ok((found, timed_out))))) => {
                self.rx = None;
                if timed_out {
                    let secs = match &self.phase {
                        Phase::Waiting { since, .. } => since.elapsed().as_secs(),
                        _ => 0,
                    };
                    let line = msg::issue_timed_out(secs);
                    said = Some(line.clone());
                    self.phase = Phase::Failed(line);
                } else {
                    self.finish_found(found, window, cx);
                }
            }
            Some(Ok(Msg::Looked(Ok((number, found))))) => {
                self.rx = None;
                self.phase = Phase::Found { number, found };
            }
            Some(Ok(Msg::Looked(Err(why)))) => {
                self.rx = None;
                self.phase = Phase::Form;
                self.message = Some(why);
            }
            Some(Err(TryRecvError::Disconnected)) => self.rx = None,
            _ => {}
        }
        if let Some(rx) = &self.pick_rx {
            match rx.try_recv() {
                Ok(Ok(line)) => {
                    self.pick_rx = None;
                    if let Some(n) = self.pick_number.take() {
                        let path = self.seed.state_path.clone();
                        std::thread::spawn(move || watch(&path, None, Some(n)));
                    }
                    said = Some(line.clone());
                    self.phase = Phase::Done(line);
                }
                Ok(Err(why)) => {
                    self.pick_rx = None;
                    said = Some(why.clone());
                    self.phase = Phase::Failed(why);
                }
                Err(TryRecvError::Disconnected) => {
                    self.pick_rx = None;
                    self.phase = Phase::Failed(msg::LOST.get().into());
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if let Some(text) = said {
            status::set(cx, text);
        }
        self.ensure_pump(window, cx);
        cx.notify();
    }

    /// What the host made: shown, and picked up at once when the form asked.
    fn finish_found(&mut self, found: Found, window: &mut Window, cx: &mut Context<Self>) {
        let number = self.issue.as_ref().map(|c| c.number);
        self.phase = Phase::Found { number, found };
        if self.pick_after && self.flow().mode != IssueFlowMode::Local {
            self.begin_pick(window, cx);
        }
    }

    // -- activation ---------------------------------------------------------------------------------------

    pub fn pick_topic(&mut self, i: usize, cx: &mut Context<Self>) {
        if i < self.seed.view.topics().len() {
            self.topic = i;
            cx.notify();
        }
    }

    /// The main button (Enter): Create issue / Look up, then Pick up.
    pub fn primary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Form => match self.kind {
                IssueKind::New(_) => self.create_issue(window, cx),
                IssueKind::PickUp | IssueKind::Appeared => self.look_up(window, cx),
            },
            Phase::Found { .. } => self.begin_pick(window, cx),
            Phase::Done(_) | Phase::Failed(_) => window.close_dialog(cx),
            _ => {}
        }
    }

    /// The second button (Escape): cancel, stop waiting, close.
    pub fn secondary(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match &self.phase {
            Phase::Working(..) | Phase::Picking => {}
            Phase::Waiting { .. } => {
                // The issue stays watched: the next fetch tells.
                self.cancel.store(true, Ordering::SeqCst);
                window.close_dialog(cx);
            }
            _ => window.close_dialog(cx),
        }
    }

    fn primary_label(&self) -> Option<&'static str> {
        match &self.phase {
            Phase::Form => Some(match self.kind {
                IssueKind::New(_) => msg::ISSUE_BTN_CREATE.get(),
                IssueKind::PickUp | IssueKind::Appeared => msg::ISSUE_BTN_LOOK_UP.get(),
            }),
            Phase::Found { found, .. } => found.best_branch().map(|_| msg::ISSUE_BTN_PICK_UP.get()),
            _ => None,
        }
    }

    fn secondary_label(&self) -> Option<&'static str> {
        match &self.phase {
            Phase::Found { .. } if self.kind == IssueKind::Appeared => {
                Some(msg::ISSUE_BTN_LATER.get())
            }
            Phase::Form | Phase::Found { .. } => Some(gitpoulpi_i18n::msg::dialog::CANCEL.get()),
            Phase::Working(..) | Phase::Picking => None,
            Phase::Waiting { .. } => Some(msg::ISSUE_BTN_STOP.get()),
            Phase::Done(_) | Phase::Failed(_) => Some(msg::BTN_CLOSE.get()),
        }
    }
}

impl Render for IssueFlowDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let line = |s: String| div().text_sm().child(SharedString::from(s));
        let label = |s: &str| {
            div()
                .text_xs()
                .text_color(skin.muted)
                .child(SharedString::from(s.to_string()))
        };
        let waited = self.entered.elapsed() >= SPIN_AFTER;
        let mut body = v_flex().gap_2();
        match &self.phase {
            Phase::Form => match self.kind {
                IssueKind::New(_) => {
                    let flow = self.flow();
                    let mut types = h_flex().gap_3().flex_wrap();
                    for (i, t) in self.seed.view.topics().iter().enumerate() {
                        types = types.child(
                            div()
                                .child(
                                    Checkbox::new(("issue-type", i))
                                        .label(t.display_label().to_string())
                                        .checked(self.topic == i)
                                        .on_click(cx.listener(move |this, _, _, cx| {
                                            this.pick_topic(i, cx)
                                        })),
                                )
                                .nav_spot(),
                        );
                    }
                    let description = match flow.description_template.as_deref() {
                        Some(file) => msg::issue_description_file(file),
                        None => msg::ISSUE_DESCRIPTION_NONE.get().to_string(),
                    };
                    let mode = match flow.mode {
                        IssueFlowMode::Local => msg::ISSUE_MODE_LOCAL.get(),
                        IssueFlowMode::HostCreatesBranch => msg::ISSUE_MODE_HOST.get(),
                        IssueFlowMode::Bot => msg::ISSUE_MODE_BOT.get(),
                    };
                    body = body
                        .child(
                            v_flex()
                                .gap_1()
                                .child(label(msg::FIELD_TYPE.get()))
                                .child(types),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(label(msg::ISSUE_FIELD_TITLE.get()))
                                .child(
                                    div()
                                        .child(Input::new(&self.title).cleanable(true))
                                        .nav_spot(),
                                ),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(label(msg::ISSUE_FIELD_DESCRIPTION.get()))
                                .child(line(description)),
                        )
                        .child(
                            v_flex()
                                .gap_1()
                                .child(label(msg::ISSUE_FIELD_MODE.get()))
                                .child(line(mode.to_string())),
                        )
                        .when(flow.mode != IssueFlowMode::Local, |d| {
                            d.child(
                                div()
                                    .child(
                                        Checkbox::new("issue-pick-after")
                                            .label(msg::ISSUE_PICK_AFTER.get())
                                            .checked(self.pick_after)
                                            .on_click(cx.listener(|this, on: &bool, _, cx| {
                                                this.set_pick_after(*on, cx)
                                            })),
                                    )
                                    .nav_spot(),
                            )
                        });
                }
                IssueKind::PickUp | IssueKind::Appeared => {
                    body = body.child(
                        v_flex()
                            .gap_1()
                            .child(label(msg::ISSUE_FIELD_REFERENCE.get()))
                            .child(
                                div()
                                    .child(Input::new(&self.reference).cleanable(true))
                                    .nav_spot(),
                            ),
                    );
                }
            },
            Phase::Working(work) => {
                if waited {
                    body = body.child(
                        line(
                            match work {
                                Work::Creating => msg::ISSUE_CREATING.get(),
                                Work::Making => msg::ISSUE_MAKING.get(),
                                Work::Looking => msg::ISSUE_LOOKING.get(),
                            }
                            .to_string(),
                        )
                        .text_color(skin.muted),
                    );
                }
            }
            Phase::Picking => {
                if waited {
                    body = body
                        .child(line(msg::ISSUE_PICKING.get().to_string()).text_color(skin.muted));
                }
            }
            Phase::Waiting {
                since,
                number,
                wait,
                max,
            } => {
                let text = match wait {
                    WaitFor::Branch => msg::issue_waiting_branch(number),
                    WaitFor::MergeRequest => msg::issue_waiting_request(number),
                    WaitFor::BranchOrMergeRequest => msg::issue_waiting_either(number),
                };
                body = body
                    .child(line(text))
                    .child(
                        line(msg::issue_elapsed(since.elapsed().as_secs(), max.as_secs()))
                            .text_color(skin.muted),
                    )
                    .child(line(msg::ISSUE_WAIT_HINT.get().to_string()).text_color(skin.muted));
            }
            Phase::Found { found, .. } => {
                if found.branches.is_empty() && found.requests.is_empty() {
                    body = body.child(
                        line(msg::ISSUE_FOUND_NONE.get().to_string()).text_color(skin.muted),
                    );
                }
                for b in &found.branches {
                    body = body.child(line(msg::issue_found_branch(b)));
                }
                for r in &found.requests {
                    body = body.child(line(msg::issue_found_request(
                        r.number,
                        &r.source_branch,
                        &r.target_branch,
                    )));
                }
            }
            Phase::Done(text) => {
                body = body.child(line(text.clone()).text_color(skin.success));
            }
            Phase::Failed(text) => {
                body = body.child(line(text.clone()).text_color(skin.danger));
            }
        }
        let button = |id: &'static str, label: &str, primary: bool| {
            div()
                .id(id)
                .px_3()
                .h(zpx(28.0))
                .flex()
                .items_center()
                .rounded(zpx(3.0))
                .border_1()
                .border_color(skin.border)
                .text_sm()
                .text_color(skin.text)
                .cursor_pointer()
                .hover({
                    let h = skin.button_hover(primary);
                    move |d| d.bg(h)
                })
                .when(primary, |d| crate::theme::primary_button(d, &skin))
                .child(SharedString::from(label.to_string()))
        };
        let mut buttons = h_flex().gap_2().justify_end();
        if let Some(l) = self.secondary_label() {
            buttons = buttons.child(
                button("issue-secondary", l, false)
                    .nav_spot()
                    .on_click(cx.listener(|this, _, window, cx| this.secondary(window, cx))),
            );
        }
        if let Some(l) = self.primary_label() {
            buttons = buttons.child(
                button("issue-primary", l, true)
                    .nav_spot()
                    .on_click(cx.listener(|this, _, window, cx| this.primary(window, cx))),
            );
        }
        let in_form = matches!(self.phase, Phase::Form);
        v_flex()
            .key_context("GpFlow")
            // The terminal's own `Ctrl+N` list of this dialog leaves the close cross out.
            .child(crate::commands::dialog_badges::no_cross_badge())
            .track_focus(&self.focus)
            .on_key_down(
                cx.listener(move |this, ev: &gpui_kit::KeyDownEvent, window, cx| {
                    let ks = &ev.keystroke;
                    if ks.modifiers.control || ks.modifiers.alt || ks.modifiers.platform {
                        return;
                    }
                    match ks.key.as_str() {
                        "escape" => {
                            this.secondary(window, cx);
                            cx.stop_propagation();
                        }
                        "enter" if !matches!(this.phase, Phase::Form) => {
                            this.primary(window, cx);
                            cx.stop_propagation();
                        }
                        _ => {}
                    }
                }),
            )
            .w_full()
            .p_3()
            .gap_3()
            .child(
                div()
                    .pr(zpx(32.0))
                    .text_base()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(SharedString::from(self.title_text())),
            )
            .child(body)
            .when_some(self.message.clone(), move |d, m| {
                d.child(
                    div()
                        .id("issue-message")
                        .text_sm()
                        .text_color(if in_form { skin.warning } else { skin.muted })
                        .child(SharedString::from(m)),
                )
            })
            .child(buttons)
    }
}

struct Open(gpui_kit::WeakEntity<IssueFlowDialog>);
impl gpui_kit::Global for Open {}

/// The dialog that was opened last, while it lives (the tests drive it).
pub fn current(cx: &App) -> Option<Entity<IssueFlowDialog>> {
    cx.try_global::<Open>().and_then(|o| o.0.upgrade())
}

/// Opens the dialog over the window.
pub fn open_dialog(seed: IssueSeed, window: &mut Window, cx: &mut App) -> Entity<IssueFlowDialog> {
    let dialog = cx.new(|cx| IssueFlowDialog::new(seed, window, cx));
    cx.set_global(Open(dialog.downgrade()));
    let held = dialog.clone();
    window.open_dialog(cx, move |d, window, cx| {
        let view = held.clone();
        d.close_button(true)
            .overlay_closable(false)
            .keyboard(false)
            .w(zpx(560.0))
            .p_0()
            .movable("issue_flow", view.clone(), window, cx)
    });
    dialog
}

/// The tracker and code host the flows talk to, from the repository's ISSUES and PULL REQUESTS links.
fn targets(ws: &Workspace, cx: &App) -> (Option<Target>, Option<Target>, Vec<Integration>) {
    let hosting = ws.refs.read(cx).hosting().read(cx);
    let integrations = hosting.ui().profiles();
    let state = gitpoulpi_session::RepoState::load(
        &gitpoulpi_link::repo_state_path::repo_state_path(&ws.backend().repo_root()),
    )
    .ok();
    let target = |source: Option<&gitpoulpi_session::IssuesSource>| {
        let s = source.filter(|s| !s.project.is_empty())?;
        let integration = integrations.iter().find(|i| i.id == s.integration)?.clone();
        Some(Target {
            integration,
            project: s.project.clone(),
        })
    };
    let issue = target(state.as_ref().and_then(|s| s.issues_source.as_ref()));
    let code =
        target(state.as_ref().and_then(|s| s.pulls_source.as_ref())).or_else(|| issue.clone());
    (issue, code, integrations)
}

/// The remote host-driven flows fetch from and track (`origin`, else the first), and the branches the tab
/// has: the ones of that remote (without it) and the local ones.
pub fn flow_branches(ws: &Workspace, cx: &App) -> (String, Vec<String>, Vec<String>) {
    let hosting = ws.refs.read(cx).hosting().read(cx);
    let remotes: Vec<String> = hosting
        .ui()
        .remotes()
        .iter()
        .map(|r| r.name.clone())
        .collect();
    let remote = if remotes.iter().any(|r| r == "origin") {
        "origin".to_string()
    } else {
        remotes.first().cloned().unwrap_or_default()
    };
    let refs = ws.snapshot_refs(cx);
    let remote_branches = refs
        .iter()
        .filter_map(|r| match &r.kind {
            gitpoulpi_core::domain::RefKind::RemoteBranch { remote: rm, name }
                if *rm == remote && name != "HEAD" =>
            {
                Some(name.clone())
            }
            _ => None,
        })
        .collect();
    let local = refs
        .iter()
        .filter_map(|r| match &r.kind {
            gitpoulpi_core::domain::RefKind::LocalBranch { name } => Some(name.clone()),
            _ => None,
        })
        .collect();
    (remote, remote_branches, local)
}

/// Opens the card of a branch a fetch brought for a watched issue: Pick up takes it over, Later closes it
/// (the issue is not offered again until the window restarts).
pub fn open_appeared(
    ws: &mut Workspace,
    number: u64,
    branches: Vec<String>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(view) = ws.flow_view().filter(|v| v.configured()) else {
        return ws.say(msg::WHY_NOT_CONFIGURED.get(), cx);
    };
    let seed = seed_for(ws, view, IssueKind::Appeared, Some((number, branches)), cx);
    open_dialog(seed, window, cx);
}

fn seed_for(
    ws: &Workspace,
    view: Arc<FlowView>,
    kind: IssueKind,
    appeared: Option<(u64, Vec<String>)>,
    cx: &App,
) -> IssueSeed {
    let (issue_target, code_target, integrations) = targets(ws, cx);
    let factory = ws.refs.read(cx).hosting().read(cx).ui().factory();
    let (remote, remote_branches, _) = flow_branches(ws, cx);
    IssueSeed {
        view,
        kind,
        issue_target,
        code_target,
        integrations,
        factory,
        picker: Arc::new(DaemonPickUp {
            requester: ws.backend().requester(),
        }),
        remote,
        remote_branches,
        repo_root: ws.backend().repo_root(),
        state_path: gitpoulpi_link::repo_state_path::repo_state_path(&ws.backend().repo_root()),
        user: gitpoulpi_link::live_settings::active_profile_author().map(|a| a.name),
        appeared,
    }
}

/// Opens New issue or Pick up for `cmd` on the tab.
pub fn open(ws: &mut Workspace, cmd: FlowCmd, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(view) = ws.flow_view().filter(|v| v.configured()) else {
        return ws.say(msg::WHY_NOT_CONFIGURED.get(), cx);
    };
    let kind = match cmd {
        FlowCmd::NewIssue(i) => IssueKind::New(Some(usize::from(i))),
        FlowCmd::NewIssueAny => IssueKind::New(None),
        _ => IssueKind::PickUp,
    };
    let seed = seed_for(ws, view, kind, None, cx);
    if matches!(kind, IssueKind::New(_)) && seed.issue_target.is_none() {
        return ws.say(msg::ISSUE_WHY_NO_TRACKER.get(), cx);
    }
    open_dialog(seed, window, cx);
}
