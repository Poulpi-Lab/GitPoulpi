//! "Copy Diagnostics": the block to paste into a chat with someone who has to explain a failure. The
//! layout and the redaction are the shared `gitpoulpi_app::diagnostics`; this file supplies what only the
//! desktop knows (version, system, window size and scale, the backend, git's own version) and the
//! failure and log lines of this window. Always English and redacted, never localised.

// i18n-scan: off

use gitpoulpi_app::diagnostics::{self, Problem};
use gitpoulpi_log::{Level, Record};

use crate::daemon::activity::FeedEntry;

/// The log lines a report quotes at most.
const LOG_LINES: usize = 200;

/// The facts about the run: version, system, window, backend and git's version. Runs `git --version`
/// (a process): call it off the main thread. `window` is `(width, height, scale)` in logical pixels.
pub fn environment(window: Option<(f32, f32, f32)>) -> Vec<String> {
    let mut out = vec![format!("GitPoulpi desktop {}", env!("CARGO_PKG_VERSION"))];
    out.push(format!(
        "os: {} {}",
        std::env::consts::OS,
        std::env::consts::ARCH
    ));
    out.push(match window {
        Some((w, h, scale)) => format!("window: {}x{} px, scale {scale:.2}", w.round(), h.round()),
        None => "window: unknown size".to_string(),
    });
    let backend = gitpoulpi_config::Settings::resolve_ambient()
        .map(|s| format!("{:?}", s.config().general.default_backend).to_lowercase())
        .unwrap_or_else(|_| "unknown".to_string());
    out.push(format!("backend: {backend}"));
    out.push(format!("git: {}", git_version()));
    out
}

/// `git --version`, or "not found".
fn git_version() -> String {
    let mut cmd = std::process::Command::new("git");
    cmd.arg("--version")
        .stdin(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt as _;
        cmd.creation_flags(0x0800_0000);
    }
    cmd.output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|t| !t.is_empty())
        .unwrap_or_else(|| "not found".to_string())
}

/// What produced the entry: "operation:", "arguments:", "repository:", "requested by:", "operation id:". An
/// entry with no context (a plain status message) still names its repository (the terminal UI's
/// `context_lines`).
fn context_lines(entry: &FeedEntry) -> Vec<String> {
    let Some(context) = &entry.context else {
        return entry
            .repo
            .iter()
            .map(|r| format!("repository: {}", r.display()))
            .collect();
    };
    let mut lines = context.report_lines();
    if context.repo.is_none() {
        if let Some(repo) = &entry.repo {
            lines.push(format!("repository: {}", repo.display()));
        }
    }
    lines
}

/// One failed entry as the report names it.
pub fn problem_of(entry: &FeedEntry) -> Problem {
    let mut details = entry.details.iter();
    let message = details.next().cloned().unwrap_or_default();
    Problem {
        ts_ms: entry.ts_ms,
        title: entry.title.clone(),
        context: context_lines(entry),
        // Only quoted for an entry with no context, as the terminal UI does.
        action: entry
            .context
            .is_none()
            .then(|| {
                entry
                    .failure
                    .as_ref()
                    .and_then(|f| f.retry.as_ref().map(gitpoulpi_link::friendly::action_text))
            })
            .flatten(),
        duration_ms: None,
        reading: None,
        message,
        detail: details.cloned().collect(),
    }
}

/// The whole block: `latest` is the newest error of the feed, `records` the application log, `level`
/// the least important level the report quotes.
pub fn text(
    window: Option<(f32, f32, f32)>,
    latest: Option<&FeedEntry>,
    mut records: Vec<Record>,
    level: Level,
) -> String {
    records.retain(|r| r.level <= level);
    let skip = records.len().saturating_sub(LOG_LINES);
    let records = records.split_off(skip);
    diagnostics::diagnostics(
        &environment(window),
        latest.map(problem_of).as_ref(),
        &records,
        level,
    )
}

// i18n-scan: on
