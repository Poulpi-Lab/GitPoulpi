//! How a background job is worded: the daemon sends facts (`kind`, `repo`,
//! `dest`, a state), a frontend words them in its language with these.

use std::path::Path;

use gitpoulpi_core::domain::OperationKind;
use gitpoulpi_core::NotCancellableReason;
use gitpoulpi_i18n::msg::jobs as m;
use gitpoulpi_ipc::{JobInfo, JobState};

/// The short name of what a job does.
pub fn kind(kind: OperationKind) -> &'static str {
    use OperationKind as K;
    match kind {
        K::Fetch | K::FetchAll | K::FetchRefspec | K::FetchRefAsBranch => m::KIND_FETCH.get(),
        K::Push | K::PushForReview => m::KIND_PUSH.get(),
        K::TagPush => m::KIND_PUSH_TAGS.get(),
        K::Pull => m::KIND_PULL.get(),
        K::Clone => m::KIND_CLONE.get(),
        K::LfsFetch
        | K::LfsPull
        | K::LfsPush
        | K::LfsCheckout
        | K::LfsLocks
        | K::LfsLock
        | K::LfsUnlock => m::KIND_LFS.get(),
        _ => m::KIND_REMOTE.get(),
    }
}

fn folder_name(path: &str) -> Option<String> {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| !n.is_empty())
}

/// The repository (or clone destination) folder a job works in.
pub fn name(job: &JobInfo) -> Option<String> {
    job.repo
        .as_ref()
        .and_then(|r| folder_name(&r.0))
        .or_else(|| {
            job.dest
                .as_ref()
                .and_then(|d| folder_name(&d.to_string_lossy()))
        })
}

/// `Push: tool`: what a job does and where. A frontend's own local jobs
/// (ones the daemon never heard of) carry their wording in `label` and skip
/// this.
pub fn label(job: &JobInfo) -> String {
    match name(job) {
        Some(name) => m::label(kind(job.kind), name),
        None => kind(job.kind).to_string(),
    }
}

/// The word for a job's state.
pub fn state(state: JobState) -> &'static str {
    match state {
        JobState::Queued => m::STATE_QUEUED.get(),
        JobState::Running => m::STATE_RUNNING.get(),
        JobState::Cancelling => m::STATE_CANCELLING.get(),
        JobState::Done => m::STATE_DONE.get(),
        JobState::Failed => m::STATE_FAILED.get(),
        JobState::Canceled => m::STATE_CANCELED.get(),
    }
}

/// Why a job cannot be canceled.
pub fn reason(reason: NotCancellableReason) -> &'static str {
    match reason {
        NotCancellableReason::Integrating => m::WHY_INTEGRATING.get(),
        NotCancellableReason::RewritingFiles => m::WHY_REWRITING.get(),
        NotCancellableReason::InSteps => m::WHY_STEPS.get(),
        NotCancellableReason::Sent => m::WHY_SENT.get(),
        NotCancellableReason::Purging => m::WHY_PURGING.get(),
        NotCancellableReason::Finished => m::WHY_FINISHED.get(),
        NotCancellableReason::UnknownJob => m::WHY_UNKNOWN.get(),
    }
}

/// Why a Cancel on this job would do nothing right now, for the disabled
/// button's reason line (`None`: it can be canceled, or it has ended).
pub fn why(job: &JobInfo) -> Option<&'static str> {
    if job.state.is_finished() {
        return None;
    }
    if job.state == JobState::Cancelling {
        return Some(m::WHY_CANCELLING.get());
    }
    job.not_cancellable.map(reason)
}

/// The status line for a Cancel a frontend will not even send.
pub fn refusal(job: &JobInfo) -> Option<String> {
    if job.state.is_finished() {
        return Some(m::not_cancellable(m::WHY_FINISHED.get()));
    }
    why(job).map(m::not_cancellable)
}

/// How far a running job is, as the status bar's jobs indicator says it
/// after the job's name: ` Queued`, ` Cancelling`, ` 42%`, ` fetch` (its
/// phase), or nothing.
pub fn progress_text(job: &JobInfo) -> String {
    match (job.state, job.progress) {
        (JobState::Queued, _) => format!(" {}", state(JobState::Queued)),
        (JobState::Cancelling, _) => format!(" {}", state(JobState::Cancelling)),
        (_, Some(p)) => format!(" {p}%"),
        (_, None) => job
            .phase
            .as_deref()
            .map(|p| format!(" {p}"))
            .unwrap_or_default(),
    }
}

/// How long a job has run: `12s`, `1m 05s`, `1h 02m`. Empty under a second.
pub fn elapsed_text(run: std::time::Duration) -> String {
    let s = run.as_secs();
    match s {
        0 => String::new(),
        1..=59 => format!("{s}s"),
        60..=3599 => format!("{}m {:02}s", s / 60, s % 60),
        _ => format!("{}h {:02}m", s / 3600, s % 3600 / 60),
    }
}

/// What the status bar's jobs indicator says while jobs go, without its
/// spinner and its time: `Push: tool 42%` for one job, `Jobs: 3 42%` for
/// several (the oldest one's progress). `jobs` are the unfinished ones,
/// oldest first; `label` words one (a frontend's own local jobs carry their
/// wording). `None` with no job.
pub fn running_text(jobs: &[JobInfo], label: impl Fn(&JobInfo) -> String) -> Option<String> {
    let first = jobs.first()?;
    let name = if jobs.len() == 1 {
        label(first)
    } else {
        m::jobs_count(jobs.len())
    };
    Some(format!("{name}{}", progress_text(first)))
}

#[cfg(test)]
mod indicator_tests {
    use super::*;
    use gitpoulpi_core::domain::{OperationKind, RepoId};

    fn job(id: u64, state: JobState) -> JobInfo {
        JobInfo {
            id,
            kind: OperationKind::Push,
            repo: Some(RepoId("/work/tool".into())),
            dest: None,
            label: String::new(),
            state,
            phase: None,
            progress: None,
            started_at: None,
            joiners: 0,
            queued_after: None,
            not_cancellable: None,
            error: None,
        }
    }

    #[test]
    fn elapsed_text_counts_seconds_then_minutes_then_hours() {
        use std::time::Duration;
        assert_eq!(elapsed_text(Duration::from_millis(900)), "");
        assert_eq!(elapsed_text(Duration::from_secs(12)), "12s");
        assert_eq!(elapsed_text(Duration::from_secs(65)), "1m 05s");
        assert_eq!(elapsed_text(Duration::from_secs(3720)), "1h 02m");
    }

    #[test]
    fn one_job_is_named_several_are_counted_with_the_oldest_ones_progress() {
        let mut a = job(1, JobState::Running);
        a.progress = Some(30);
        assert_eq!(
            running_text(std::slice::from_ref(&a), label),
            Some(format!("{} 30%", label(&a)))
        );
        let b = job(2, JobState::Queued);
        assert_eq!(
            running_text(&[a, b], label),
            Some(format!("{} 30%", m::jobs_count(2)))
        );
        assert_eq!(running_text(&[], label), None);
    }
}
