//! Git timings (`log.git_timings`, off by default): every request the link
//! sends asks the daemon how it was answered (`gitpoulpi_ipc::trace`), and
//! the frontend is told about each one ([`super::host::git_call`]): the
//! operation, the backend that ran it, each `git` process with its
//! arguments and duration, the time in process (libgit2 for that backend)
//! and the round trip. An action's calls are also reported together
//! ([`super::host::action_git_calls`]), and the refresh that shows an
//! action's result carries a [`RefreshTrace`] the frontend finishes once it
//! has drawn it (the time from the action's answer to the repaint).
//!
//! Cheap when off: one atomic load per request and per refresh, no key on
//! the wire, nothing recorded in the daemon.

use super::*;
use std::sync::atomic::AtomicBool;
use std::time::Instant;

static ENABLED: AtomicBool = AtomicBool::new(false);

/// Turns git timings on or off for every link of the process (the frontend
/// publishes `log.git_timings`).
pub fn set_git_timings(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub fn git_timings_on() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// One traced request.
#[derive(Debug, Clone)]
pub struct TraceStep {
    pub command: OperationKind,
    /// The round trip as the link saw it, milliseconds.
    pub ms: u64,
    /// How the daemon answered (`None`: it did not say, an older daemon).
    pub daemon: Option<gitpoulpi_ipc::trace::ReadTrace>,
}

/// One part of how a request was answered, for the line that describes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallPart {
    /// Work done in the daemon's process by `backend` (`git2`: libgit2).
    InProcess { backend: String, ms: u64 },
    /// A process: its kind (`system git` or `wsl`), arguments and duration.
    Process { kind: String, args: String, ms: u64 },
    /// Served from the daemon's read cache.
    Cache,
    /// A Log the daemon derived from the one it held: `added` new commits
    /// put in front (0: unchanged).
    HeldLog { added: u32 },
    /// The daemon did not say.
    Unknown,
}

impl TraceStep {
    /// The backend that answered, when the daemon said.
    pub fn backend(&self) -> Option<&str> {
        self.daemon
            .as_ref()
            .map(|t| t.backend.as_str())
            .filter(|b| !b.is_empty())
    }

    pub fn parts(&self) -> Vec<CallPart> {
        let Some(t) = &self.daemon else {
            return vec![CallPart::Unknown];
        };
        if t.cached {
            return vec![CallPart::Cache];
        }
        let mut parts = Vec::new();
        if let Some(added) = t.targeted {
            parts.push(CallPart::HeldLog { added });
        }
        let in_process = t.in_process_us() / 1000;
        if t.calls.is_empty() || in_process > 0 {
            parts.push(CallPart::InProcess {
                backend: t.backend.clone(),
                ms: in_process,
            });
        }
        parts.extend(t.calls.iter().map(|c| CallPart::Process {
            kind: c.kind.clone(),
            args: c.args.clone(),
            ms: c.us / 1000,
        }));
        parts
    }
}

/// A traced refresh: what it read and when, from the action's answer on.
#[derive(Debug, Clone)]
pub struct RefreshTrace {
    /// The action whose answer came before this refresh (its in-flight label).
    pub action: String,
    /// When the link read the action's answer.
    pub answered_at: Instant,
    /// When this refresh started its reads.
    pub started_at: Instant,
    /// When the last read came back.
    pub read_at: Instant,
    /// The reads, slowest first.
    pub steps: Vec<TraceStep>,
}

impl RefreshTrace {
    /// From the answer to the start of the reads (the event, the queue).
    pub fn wait_ms(&self) -> u64 {
        ms_between(self.answered_at, self.started_at)
    }

    /// The reads, all at once.
    pub fn reads_ms(&self) -> u64 {
        ms_between(self.started_at, self.read_at)
    }
}

pub fn ms_between(from: Instant, to: Instant) -> u64 {
    u64::try_from(to.saturating_duration_since(from).as_millis()).unwrap_or(u64::MAX)
}

/// One git call as a line of the Activity Log: the operation, the backend,
/// the round trip, and how it was answered (in process, each process with
/// its arguments and duration, or the daemon's cache). Both frontends word
/// it this way.
pub fn call_line(step: &TraceStep) -> String {
    use gitpoulpi_i18n::msg::activity_log as msg;
    let how: Vec<String> = step
        .parts()
        .into_iter()
        .map(|part| match part {
            CallPart::InProcess { backend, ms } if backend == "git2" => msg::git_call_libgit2(ms),
            CallPart::InProcess { backend, ms } => msg::git_call_in_process(backend, ms),
            CallPart::Process { kind, args, ms } => msg::git_call_process(kind, args, ms),
            CallPart::Cache => msg::GIT_CALL_CACHE.get().to_string(),
            CallPart::HeldLog { added: 0 } => msg::GIT_CALL_LOG_KEPT.get().to_string(),
            CallPart::HeldLog { added } => msg::git_call_log_prepended(u64::from(added)),
            CallPart::Unknown => msg::GIT_CALL_UNKNOWN.get().to_string(),
        })
        .collect();
    msg::git_call_line(
        format!("{:?}", step.command),
        step.backend().unwrap_or("?").to_string(),
        step.ms,
        how.join("; "),
    )
}

/// The refresh after an action, finished when the frame that shows it was
/// drawn at `drawn_at` (the outcome applied at `applied_at`): the time from
/// the action's answer to the repaint, and the line that splits it into the
/// wait, the reads and apply plus draw.
pub fn after_detail(trace: &RefreshTrace, applied_at: Instant, drawn_at: Instant) -> (u64, String) {
    let total = ms_between(trace.answered_at, drawn_at);
    let detail = gitpoulpi_i18n::msg::activity_log::refresh_after_detail(
        &trace.action,
        trace.wait_ms(),
        trace.reads_ms(),
        ms_between(trace.read_at, drawn_at).max(ms_between(applied_at, drawn_at)),
    );
    (total, detail)
}

type Sink = Arc<std::sync::Mutex<Vec<TraceStep>>>;

tokio::task_local! {
    /// Where the traced requests of the running task are collected
    /// (`call_raw`): a refresh's reads, an action's calls.
    static SINK: Sink;
}

/// Runs `work` and returns the traced requests it made, in order.
pub(super) async fn collect_calls<F: std::future::Future>(work: F) -> (F::Output, Vec<TraceStep>) {
    let sink: Sink = Arc::default();
    let output = SINK.scope(Arc::clone(&sink), work).await;
    let steps = std::mem::take(&mut *sink.lock().unwrap_or_else(|e| e.into_inner()));
    (output, steps)
}

/// Runs `reads` (a refresh) and, when `after` names the action answer it
/// follows, returns its breakdown; `None` otherwise.
pub(super) async fn traced<F: std::future::Future>(
    after: Option<crate::activity::Answered>,
    reads: F,
) -> (F::Output, Option<Box<RefreshTrace>>) {
    let Some(after) = after else {
        return (reads.await, None);
    };
    let started_at = Instant::now();
    let (output, mut steps) = collect_calls(reads).await;
    let read_at = Instant::now();
    steps.sort_by_key(|step| std::cmp::Reverse(step.ms));
    let trace = RefreshTrace {
        action: after.label,
        answered_at: after.at,
        started_at,
        read_at,
        steps,
    };
    (output, Some(Box::new(trace)))
}

/// `args` as the request sends them: with the trace key while git timings
/// are on.
pub(super) fn trace_args(args: serde_json::Value) -> (serde_json::Value, bool) {
    if git_timings_on() {
        (gitpoulpi_ipc::trace::with_trace(args), true)
    } else {
        (args, false)
    }
}

/// A traced request was answered: collected for the running refresh or
/// action, and reported to the frontend.
pub(super) fn record(repo: &Path, step: TraceStep) {
    super::host::git_call(repo, &step);
    let _ = SINK.try_with(|sink| {
        sink.lock().unwrap_or_else(|e| e.into_inner()).push(step);
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_ipc::trace::{GitCall, ReadTrace};

    fn step(daemon: Option<ReadTrace>) -> TraceStep {
        TraceStep {
            command: OperationKind::Status,
            ms: 5,
            daemon,
        }
    }

    #[test]
    fn a_step_says_how_it_was_answered() {
        assert_eq!(step(None).parts(), vec![CallPart::Unknown]);
        let cached = ReadTrace {
            cached: true,
            ..Default::default()
        };
        assert_eq!(step(Some(cached)).parts(), vec![CallPart::Cache]);
        let native = ReadTrace {
            ran_us: 2500,
            backend: "git2".into(),
            ..Default::default()
        };
        assert_eq!(
            step(Some(native)).parts(),
            vec![CallPart::InProcess {
                backend: "git2".into(),
                ms: 2
            }]
        );
        let spawned = ReadTrace {
            ran_us: 43_000,
            backend: "system".into(),
            calls: vec![GitCall {
                kind: "system git".into(),
                args: "status --porcelain=v2 -z".into(),
                us: 40_000,
            }],
            cached: false,
            targeted: None,
        };
        assert_eq!(
            step(Some(spawned)).parts(),
            vec![
                CallPart::InProcess {
                    backend: "system".into(),
                    ms: 3
                },
                CallPart::Process {
                    kind: "system git".into(),
                    args: "status --porcelain=v2 -z".into(),
                    ms: 40
                }
            ]
        );
    }

    /// Off, nothing is asked; on, every request asks, and only a refresh
    /// after an answer gets a breakdown.
    #[tokio::test]
    async fn git_timings_ask_for_a_trace_and_a_refresh_after_an_answer_is_broken_down() {
        set_git_timings(false);
        assert!(!trace_args(serde_json::json!({})).1);
        set_git_timings(true);
        let (args, asked) = trace_args(serde_json::json!({}));
        assert!(asked);
        assert_eq!(args[gitpoulpi_ipc::trace::ARG], true);
        set_git_timings(false);
        let (_, none) = traced(None, async {}).await;
        assert!(none.is_none());
        let answered = crate::activity::Answered {
            label: "Pushing".into(),
            at: Instant::now(),
        };
        let (_, trace) = traced(Some(answered), async {
            record(Path::new("/tmp/x"), step(None));
        })
        .await;
        let trace = trace.unwrap();
        assert_eq!(trace.action, "Pushing");
        assert_eq!(trace.steps.len(), 1);
    }
}
