//! The text of the "Copy diagnostics" and "Copy error" blocks: made to be
//! pasted into a chat with someone (or an AI) who has to explain a failure.
//! Always English, always redacted, never localised.
//!
//! The facts about the run (`environment`: version, system, terminal, ...)
//! come from the frontend; the layout of the block is here.

// i18n-scan: off

/// One failure as a report names it. The frontend fills it from its own
/// Activity Log entry.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Problem {
    pub ts_ms: i64,
    pub title: String,
    /// "operation:", "arguments:", "repository:", ... lines of what
    /// produced it.
    pub context: Vec<String>,
    /// The action and its arguments as text, for an entry with no
    /// `context`.
    pub action: Option<String>,
    pub duration_ms: Option<u64>,
    /// The friendly one-line reading, when the failure was recognized.
    pub reading: Option<String>,
    /// The error as the daemon worded it.
    pub message: String,
    /// The extra detail lines (command, stderr, ...).
    pub detail: Vec<String>,
}

/// One entry as a report: header, the operation's facts, the raw message.
pub fn entry_block(environment: &[String], problem: &Problem) -> String {
    let mut lines = vec!["GitPoulpi error report".to_string()];
    lines.extend(environment.iter().cloned());
    lines.push(format!("time: {}", gitpoulpi_log::timestamp(problem.ts_ms)));
    lines.push(format!("title: {}", problem.title));
    lines.extend(problem.context.iter().cloned());
    if let Some(action) = &problem.action {
        lines.push(format!("action: {action}"));
    }
    if let Some(ms) = problem.duration_ms {
        lines.push(format!("duration: {ms} ms"));
    }
    if let Some(reading) = &problem.reading {
        lines.push(format!("reading: {reading}"));
    }
    lines.push(format!("message: {}", problem.message));
    lines.extend(problem.detail.iter().cloned());
    redacted(lines.join("\n"))
}

/// The "Copy diagnostics" block: the environment, the latest failure and the
/// tail of the log at the level shown.
pub fn diagnostics(
    environment: &[String],
    latest: Option<&Problem>,
    log: &[gitpoulpi_log::Record],
    level: gitpoulpi_log::Level,
) -> String {
    let mut lines = vec!["GitPoulpi diagnostics".to_string()];
    lines.extend(environment.iter().cloned());
    lines.push(format!("log level shown: {}", level.as_str()));
    if let Some(problem) = latest {
        lines.push(String::new());
        lines.push("latest problem:".to_string());
        lines.push(format!(
            "  time: {}",
            gitpoulpi_log::timestamp(problem.ts_ms)
        ));
        lines.push(format!("  title: {}", problem.title));
        lines.extend(problem.context.iter().map(|l| format!("  {l}")));
        if let Some(action) = &problem.action {
            lines.push(format!("  action: {action}"));
        }
        lines.push(format!("  message: {}", problem.message));
        lines.extend(problem.detail.iter().map(|l| format!("  {l}")));
    }
    lines.push(String::new());
    lines.push(format!("last {} log lines:", log.len()));
    let mut text = lines.join("\n");
    text.push('\n');
    text.push_str(&gitpoulpi_log::to_text(log));
    redacted(text)
}

fn redacted(text: String) -> String {
    gitpoulpi_core::redact(&text)
}

// i18n-scan: on

#[cfg(test)]
mod tests {
    use super::*;

    fn problem() -> Problem {
        Problem {
            ts_ms: gitpoulpi_log::now_ms(),
            title: "Pull failed".into(),
            message: "boom".into(),
            ..Problem::default()
        }
    }

    #[test]
    fn diagnostics_carry_the_environment_the_latest_problem_and_the_log() {
        let record = gitpoulpi_log::Record {
            ts_ms: gitpoulpi_log::now_ms(),
            level: gitpoulpi_log::Level::Warn,
            process: "tui".into(),
            pid: 1,
            target: "daemon".into(),
            message: "token=abcdef123456 leaked?".into(),
            repo: None,
        };
        let env = vec!["GitPoulpi 1.2.3".to_string(), "os: test".to_string()];
        let text = diagnostics(
            &env,
            Some(&problem()),
            &[record],
            gitpoulpi_log::Level::Debug,
        );
        assert!(text.starts_with("GitPoulpi diagnostics\nGitPoulpi 1.2.3\nos: test"));
        assert!(text.contains("latest problem:"));
        assert!(text.contains("  title: Pull failed"));
        assert!(text.contains("last 1 log lines:"));
        assert!(text.contains("log level shown: DEBUG"));
        assert!(text.contains("WARN"));
        assert!(!text.contains("abcdef123456"), "{text}");
    }

    #[test]
    fn an_entry_names_its_action_and_hides_secrets() {
        let mut p = problem();
        p.action = Some("Push(token=abcdef123456)".into());
        p.duration_ms = Some(12);
        p.reading = Some("The remote moved".into());
        let text = entry_block(&[], &p);
        assert!(text.starts_with("GitPoulpi error report\ntime: "));
        assert!(text.contains("action: Push("));
        assert!(text.contains("duration: 12 ms"));
        assert!(text.contains("reading: The remote moved"));
        assert!(!text.contains("abcdef123456"), "{text}");
    }
}
