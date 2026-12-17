//! Background jobs: how a job is worded, how one is cancelled, and the jobs panel (running, queued and
//! finished jobs, a Cancel where one can be had and the reason where not).
//!
//! The daemon sends facts (`kind`, `repo`, `dest`); the window words them in its language. The list is the
//! link host's job map, fed by the link's job events, so a push started from the terminal UI or the CLI
//! shows here too. Cancelling is not an undoable mutation: a cancelled push, fetch or clone leaves the
//! repository as it was.

use crate::movable::{FrameFill as _, Movable as _};
use crate::zoom::zpx;
use gitpoulpi_i18n::msg::jobs as m;
use gitpoulpi_ipc::{JobInfo, JobState};
use gitpoulpi_link::error_text::error_text;
use gpui_kit::component::{h_flex, v_flex, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, App, AppContext as _, Context, Entity, FocusHandle, Focusable, Global,
    InteractiveElement as _, IntoElement, KeyDownEvent, ParentElement as _, Render, SharedString,
    StatefulInteractiveElement as _, Styled as _, Task, WeakEntity, Window,
};

use super::widgets::chip;
use crate::commands::status;
use crate::daemon::Shared;
use crate::theme::Skin;

pub use gitpoulpi_link::jobs_wording::{kind, reason, refusal, state as state_word, why};

/// How a job is worded: a local job carries its wording in its label, the daemon's are worded from
/// their facts.
pub fn label(job: &JobInfo) -> String {
    if crate::daemon::local_jobs::is_local(job.id) {
        job.label.clone()
    } else {
        gitpoulpi_link::jobs_wording::label(job)
    }
}

/// Asks the daemon to cancel job `id`. A job that cannot be stopped says why in the status line instead
/// and nothing is sent for it.
pub fn cancel(backend: &Shared, id: u64, cx: &mut App) {
    let Some(job) = backend.host().job(id) else {
        status::set(cx, m::not_cancellable(m::WHY_UNKNOWN.get()));
        return;
    };
    if let Some(why) = refusal(&job) {
        status::set(cx, why);
        return;
    }
    let name = label(&job);
    if crate::daemon::local_jobs::is_local(id) {
        crate::daemon::local_jobs::cancel(id);
        status::set(cx, m::canceled(name));
        return;
    }
    let fut = backend.cancel_job(id);
    cx.spawn(async move |cx| {
        let result = fut.await;
        cx.update(|cx| match result {
            Ok(_) => status::set(cx, m::canceled(name)),
            Err(e) => status::set_error(cx, format!("{name}: {}", error_text(&e))),
        });
    })
    .detach();
}

/// Cancels every job that can be; how many were asked.
pub fn cancel_all(backend: &Shared, cx: &mut App) -> usize {
    let jobs: Vec<JobInfo> = backend
        .host()
        .all_jobs()
        .into_iter()
        .filter(JobInfo::is_cancellable)
        .collect();
    for job in &jobs {
        cancel(backend, job.id, cx);
    }
    jobs.len()
}

/// The indicator's `x` and its keyboard twin: the oldest job that can be cancelled, else the reason the
/// first job gives.
pub fn cancel_oldest(backend: &Shared, cx: &mut App) {
    let jobs = backend.host().live_jobs();
    if let Some(job) = jobs.iter().find(|j| j.is_cancellable()).or(jobs.first()) {
        cancel(backend, job.id, cx);
    }
}

/// The open panel, for the commands.
struct OpenJobs(WeakEntity<JobsView>);
impl Global for OpenJobs {}

pub struct JobsView {
    backend: Shared,
    selected: Option<u64>,
    pub note: Option<String>,
    focus: FocusHandle,
    /// The last row click, for the double click (go to the job's repository).
    last_click: Option<(u64, std::time::Instant)>,
    _watch: Option<Task<()>>,
}

/// Two clicks on a row this close make a double click (the terminal UI's `DOUBLE_CLICK`).
const DOUBLE_CLICK: std::time::Duration = std::time::Duration::from_millis(500);

/// Cells of the progress bar (the terminal UI's `BAR`).
const BAR: usize = 8;

/// `████░░░░  42%`, or blanks when the job reports no progress (the terminal UI's `bar`).
pub fn bar(progress: Option<u8>) -> String {
    match progress {
        Some(p) => {
            let filled = (usize::from(p.min(100)) * BAR).div_ceil(100);
            format!(
                "{}{} {p:>3}%",
                "\u{2588}".repeat(filled),
                "\u{2591}".repeat(BAR - filled)
            )
        }
        None => " ".repeat(BAR + 5),
    }
}

/// The mark of a job's state in front of its name (the terminal UI's glyphs).
pub fn glyph(state: JobState) -> &'static str {
    match state {
        JobState::Done => "\u{2713}",
        JobState::Failed | JobState::Canceled => "\u{2717}",
        JobState::Queued => "\u{00B7}",
        JobState::Running | JobState::Cancelling => "\u{25CF}",
    }
}

impl JobsView {
    pub fn new(backend: Shared, cx: &mut Context<Self>) -> Self {
        let notifier = backend.notifier().clone();
        let mut epoch = notifier.epoch();
        let watch = cx.spawn(async move |this, cx| loop {
            notifier.changed(&mut epoch).await;
            if this.update(cx, |_, cx| cx.notify()).is_err() {
                break;
            }
        });
        let mut this = Self {
            backend,
            selected: None,
            note: None,
            focus: cx.focus_handle(),
            last_click: None,
            _watch: Some(watch),
        };
        this.selected = this.jobs().first().map(|j| j.id);
        this
    }

    /// Every job listed, the active ones first.
    pub fn jobs(&self) -> Vec<JobInfo> {
        self.backend.host().all_jobs()
    }

    /// The selected job's id, the first job when none is (or the old one is gone).
    pub fn selected(&self) -> Option<u64> {
        let jobs = self.jobs();
        self.selected
            .filter(|id| jobs.iter().any(|j| j.id == *id))
            .or_else(|| jobs.first().map(|j| j.id))
    }

    pub fn select(&mut self, id: u64, cx: &mut Context<Self>) {
        self.selected = Some(id);
        cx.notify();
    }

    pub fn move_selection(&mut self, delta: isize, cx: &mut Context<Self>) {
        let jobs = self.jobs();
        if jobs.is_empty() {
            return;
        }
        let at = jobs
            .iter()
            .position(|j| Some(j.id) == self.selected())
            .unwrap_or(0);
        let to = at.saturating_add_signed(delta).min(jobs.len() - 1);
        self.selected = Some(jobs[to].id);
        cx.notify();
    }

    /// Cancels the selected job (its reason in the panel's note when it cannot be).
    pub fn cancel_selected(&mut self, cx: &mut Context<Self>) {
        let Some(job) = self.selected().and_then(|id| self.backend.host().job(id)) else {
            return;
        };
        self.note = refusal(&job);
        let backend = self.backend.clone();
        cancel(&backend, job.id, cx);
        cx.notify();
    }

    /// "Cancel all": every job that can be stopped (the terminal UI says nothing when there is none).
    pub fn cancel_all(&mut self, cx: &mut Context<Self>) {
        let backend = self.backend.clone();
        cancel_all(&backend, cx);
        cx.notify();
    }

    /// Enter and the double click: shows the repository of job `id` (a job of the repository on screen,
    /// or of none, only closes the panel).
    pub fn go_to(&mut self, id: u64, window: &mut Window, cx: &mut Context<Self>) {
        let repo = self.backend.host().job(id).and_then(|j| j.repo);
        window.close_dialog(cx);
        let Some(repo) = repo else { return };
        let path = std::path::PathBuf::from(&repo.0);
        window.defer(cx, move |window, cx| {
            let Some(shell) = crate::app::tabs::shell_of(cx) else {
                return;
            };
            shell.update(cx, |shell, cx| {
                if let Some(i) = shell.index_of(&path) {
                    shell.activate(crate::app::tabs::Which::Repo(i), window, cx);
                }
            });
        });
    }

    fn key(&mut self, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let ks = &ev.keystroke;
        if ks.modifiers.alt || ks.modifiers.platform {
            return;
        }
        if ks.modifiers.control {
            match ks.key.as_str() {
                "p" => window.defer(cx, crate::commands::palette::open),
                "j" => self.move_selection(1, cx),
                "k" => self.move_selection(-1, cx),
                _ => {}
            }
            return;
        }
        let last = self.jobs().len().saturating_sub(1) as isize;
        match ks.key.as_str() {
            "up" => self.move_selection(-1, cx),
            "down" => self.move_selection(1, cx),
            "pageup" => self.move_selection(-8, cx),
            "pagedown" => self.move_selection(8, cx),
            "home" => self.move_selection(-last, cx),
            "end" => self.move_selection(last, cx),
            // `C` (shift) cancels every job that can be; plain `c` and Delete cancel the selected one.
            "c" if ks.modifiers.shift => self.cancel_all(cx),
            "c" | "delete" => self.cancel_selected(cx),
            "enter" => {
                if let Some(id) = self.selected() {
                    self.go_to(id, window, cx);
                }
            }
            "escape" | "q" => window.close_dialog(cx),
            _ => {}
        }
    }

    /// One job's line `\u{25CF} Push: tool  ████░░░░  42%  Running   [Cancel]`, and the reason under it.
    fn row(&self, job: &JobInfo, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let id = job.id;
        let selected = self.selected() == Some(id);
        let finished = job.state.is_finished();
        let can = job.is_cancellable();
        let blocked = why(job);
        let line = h_flex()
            .id(("job", id as usize))
            .debug_selector(move || format!("job-{id}"))
            .h(zpx(26.0))
            .px_3()
            .gap_3()
            .items_center()
            .text_sm()
            .text_color(skin.text)
            .when(!finished, |d| d.font_weight(gpui_kit::FontWeight::BOLD))
            .when(selected, |d| d.bg(skin.selection))
            .cursor_pointer()
            .hover(|d| d.bg(skin.hover))
            .child(div().flex_none().w(zpx(16.0)).child(glyph(job.state)))
            .child(div().flex_1().truncate().child(label(job)))
            .child(
                div()
                    .flex_none()
                    .debug_selector(move || format!("job-bar-{id}"))
                    .font_family(crate::fonts::MONO_FAMILY)
                    .whitespace_nowrap()
                    .child(SharedString::from(bar(job.progress))),
            )
            .child(div().flex_none().w(zpx(96.0)).child(state_word(job.state)))
            .when(!finished, |d| {
                d.child(
                    chip(
                        ("job-cancel", id as usize),
                        m::BUTTON_CANCEL.get(),
                        "",
                        can,
                        false,
                        skin,
                    )
                    .debug_selector(move || format!("job-cancel-{id}"))
                    // A press on a disabled button says why (the status line and the panel's note).
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.selected = Some(id);
                        this.cancel_selected(cx);
                    })),
                )
            })
            .on_click(
                cx.listener(move |this, ev: &gpui_kit::ClickEvent, window, cx| {
                    let now = std::time::Instant::now();
                    let double = this
                        .last_click
                        .is_some_and(|(at, t)| at == id && now.duration_since(t) <= DOUBLE_CLICK)
                        || ev.click_count() >= 2;
                    this.selected = Some(id);
                    this.last_click = (!double).then_some((id, now));
                    if double {
                        this.go_to(id, window, cx);
                    } else {
                        cx.notify();
                    }
                }),
            );
        v_flex()
            .child(line)
            .when_some(blocked, |d, reason| {
                d.child(
                    div()
                        .debug_selector(move || format!("job-reason-{id}"))
                        .pl(zpx(44.0))
                        .h(zpx(20.0))
                        .text_xs()
                        .text_color(skin.warning)
                        .when(selected, |d| d.bg(skin.selection))
                        .child(reason),
                )
            })
            .into_any_element()
    }
}

impl Focusable for JobsView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for JobsView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let skin = cx.global::<Skin>().clone();
        let jobs = self.jobs();
        let any_live = jobs.iter().any(|j| j.is_cancellable());
        let rows: Vec<AnyElement> = jobs.iter().map(|j| self.row(j, &skin, cx)).collect();
        // The terminal UI's order: the title, the "Cancel all" button, the list, the notice, the hint.
        v_flex()
            .key_context("GpJobs")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev, window, cx| this.key(ev, window, cx)))
            .w_full()
            .frame_body(zpx(420.0))
            .child(
                div()
                    .debug_selector(|| "jobs-title".into())
                    .px_3()
                    .pt_2()
                    .pr(zpx(40.0))
                    .text_sm()
                    // The terminal UI's dialog title (`dialog_kit::panel`): the text colour, bold.
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.text)
                    .child(m::TITLE.get()),
            )
            .child(
                h_flex().px_2().py_1().child(
                    chip(
                        "jobs-cancel-all",
                        m::BUTTON_CANCEL_ALL.get(),
                        "",
                        any_live,
                        false,
                        &skin,
                    )
                    .debug_selector(|| "jobs-cancel-all".into())
                    .when(any_live, |d| {
                        d.on_click(cx.listener(|this, _, _, cx| this.cancel_all(cx)))
                    }),
                ),
            )
            .child(
                v_flex()
                    .id("jobs-list")
                    .debug_selector(|| "jobs-list".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .border_t_1()
                    .border_b_1()
                    .border_color(skin.border)
                    .when(rows.is_empty(), |d| {
                        d.child(
                            div()
                                .debug_selector(|| "jobs-empty".into())
                                .p_3()
                                .text_sm()
                                .text_color(skin.muted)
                                .child(m::EMPTY.get()),
                        )
                    })
                    .children(rows),
            )
            .child(
                div()
                    .debug_selector(|| "jobs-notice".into())
                    .px_3()
                    .py_1()
                    .h(zpx(24.0))
                    .text_xs()
                    .text_color(skin.accent)
                    .child(SharedString::from(self.note.clone().unwrap_or_default())),
            )
            .child(
                div()
                    .debug_selector(|| "jobs-hint".into())
                    .px_3()
                    .pb_2()
                    .text_xs()
                    .text_color(skin.muted)
                    .child(m::HINT.get()),
            )
    }
}

/// Shows the jobs panel in a dialog; the open one is reused.
pub fn open(window: &mut Window, cx: &mut App) -> Option<Entity<JobsView>> {
    if let Some(existing) = cx
        .try_global::<OpenJobs>()
        .and_then(|o| o.0.upgrade())
        .filter(|_| window.has_active_dialog(cx))
    {
        return Some(existing);
    }
    let backend = crate::app::workspace_of(cx)?.read(cx).backend().clone();
    let view = cx.new(|cx| JobsView::new(backend, cx));
    cx.set_global(OpenJobs(view.downgrade()));
    window.open_dialog(cx, {
        let view = view.clone();
        move |dialog, window, cx| {
            let view = view.clone();
            dialog
                .close_button(true)
                .overlay_closable(true)
                .w(zpx(720.0))
                .p_0()
                .framed(
                    crate::movable::Frame::resizable("jobs", 50, 11),
                    view.clone(),
                    window,
                    cx,
                )
        }
    });
    let focus = view.clone();
    window.defer(cx, move |window, cx| {
        let handle = focus.read(cx).focus.clone();
        handle.focus(window, cx);
    });
    Some(view)
}

/// The open jobs panel, if any.
pub fn current(cx: &App) -> Option<Entity<JobsView>> {
    cx.try_global::<OpenJobs>().and_then(|o| o.0.upgrade())
}
