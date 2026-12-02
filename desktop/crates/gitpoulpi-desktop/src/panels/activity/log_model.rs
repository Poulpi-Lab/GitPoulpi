//! The data behind the Activity Log, the terminal UI's `activity_log::panel` as plain functions: which entries
//! and lines a tab lists under the scope, the level boxes and the filter, the Scope box's rows and the text of
//! a header. Pure over the feed and the application log's records.

use std::path::{Path, PathBuf};

use gitpoulpi_i18n::msg::activity_log as m;
use gitpoulpi_log::{Level, Record};

use crate::daemon::activity::FeedEntry;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogTab {
    /// What was done to the repository: operations with their duration, failures, messages.
    Git,
    /// The application log: the window's and the daemon's lines.
    App,
}

/// What the window shows both tabs for (the terminal UI's `Scope`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Scope {
    /// The repository of the tab the window was opened from.
    ThisRepo,
    All,
    /// A workspace, by name: its repositories and its own tasks.
    Workspace(String),
    /// One repository, by root path.
    Repo(PathBuf),
}

/// What a scope says of an entry or a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Belongs {
    Yes,
    No,
    /// It belongs to no repository (startup, config, a failed save): shown under every scope, marked.
    AppWide,
}

/// A scope with what it needs to judge: the repository in front and the workspaces.
#[derive(Debug, Clone)]
pub struct Scoping {
    pub scope: Scope,
    pub active: Option<PathBuf>,
    pub cache: Vec<(String, Vec<PathBuf>)>,
}

impl Scoping {
    /// Whether the scope shows something of `repo` / `workspace` (an entry's or a line's owner; both `None`
    /// is app-wide).
    pub fn judge(&self, repo: Option<&Path>, workspace: Option<&str>) -> Belongs {
        if self.scope == Scope::All {
            return Belongs::Yes;
        }
        if repo.is_none() && workspace.is_none() {
            return Belongs::AppWide;
        }
        let same = |a: &Path, b: &Path| gitpoulpi_session::same_repo_path(a, b);
        let yes = match &self.scope {
            Scope::All => true,
            Scope::ThisRepo => match (repo, &self.active) {
                (Some(r), Some(active)) => same(r, active),
                _ => false,
            },
            Scope::Repo(path) => repo.is_some_and(|r| same(r, path)),
            Scope::Workspace(name) => {
                workspace == Some(name.as_str())
                    || repo.is_some_and(|r| {
                        self.cache
                            .iter()
                            .any(|(n, repos)| n == name && repos.iter().any(|p| same(p, r)))
                    })
            }
        };
        if yes {
            Belongs::Yes
        } else {
            Belongs::No
        }
    }

    /// Whether rows of several repositories can show together (so each says whose it is).
    pub fn many(&self) -> bool {
        matches!(self.scope, Scope::All | Scope::Workspace(_))
    }
}

/// Which levels the Application list shows (index = `Level as usize`). Independent of the recording level:
/// it only hides lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Levels(pub [bool; 5]);

impl Default for Levels {
    fn default() -> Self {
        Levels([true; 5])
    }
}

impl Levels {
    pub fn shows(&self, level: Level) -> bool {
        self.0[level as usize]
    }

    pub fn toggle(&mut self, level: Level) {
        self.0[level as usize] = !self.0[level as usize];
    }

    pub fn all() -> Self {
        Levels([true; 5])
    }

    pub fn none() -> Self {
        Levels([false; 5])
    }
}

/// The word of a level in the UI language.
pub fn level_name(level: Level) -> &'static str {
    match level {
        Level::Error => m::LEVEL_ERROR.get(),
        Level::Warn => m::LEVEL_WARN.get(),
        Level::Info => m::LEVEL_INFO.get(),
        Level::Debug => m::LEVEL_DEBUG.get(),
        Level::Trace => m::LEVEL_TRACE.get(),
    }
}

/// The level box's value of a level (what `Level::parse` reads).
pub fn level_value(level: Level) -> &'static str {
    match level {
        Level::Error => "error",
        Level::Warn => "warn",
        Level::Info => "info",
        Level::Debug => "debug",
        Level::Trace => "trace",
    }
}

/// The last component of a path, for a repository's short name.
pub fn short_name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

/// The Scope box's text for `scope`.
pub fn scope_label(scope: &Scope, active: Option<&Path>) -> String {
    match scope {
        Scope::ThisRepo => m::scope_this(active.map_or_else(|| "-".to_string(), short_name)),
        Scope::All => m::SCOPE_ALL.get().to_string(),
        Scope::Workspace(name) => m::scope_workspace(name.clone()),
        Scope::Repo(path) => short_name(path),
    }
}

pub fn scope_value(scope: &Scope) -> String {
    match scope {
        Scope::ThisRepo => "this".into(),
        Scope::All => "all".into(),
        Scope::Workspace(name) => format!("ws:{name}"),
        Scope::Repo(path) => format!("repo:{}", path.display()),
    }
}

pub fn scope_of_value(value: &str) -> Option<Scope> {
    match value {
        "this" => Some(Scope::ThisRepo),
        "all" => Some(Scope::All),
        _ => value
            .strip_prefix("ws:")
            .map(|n| Scope::Workspace(n.to_string()))
            .or_else(|| {
                value
                    .strip_prefix("repo:")
                    .map(|p| Scope::Repo(PathBuf::from(p)))
            }),
    }
}

/// The Scope box's rows: this repository (not from Home), all repositories, each workspace, then each
/// repository the feed, the log and the workspaces know (newest first, the current one only as "This
/// repository"). `(label, value)`.
pub fn scope_options(
    home: bool,
    current: &Scope,
    scoping: &Scoping,
    feed: &[FeedEntry],
    records: &[Record],
) -> Vec<(String, String)> {
    let active = scoping.active.clone();
    let this = !home && active.is_some();
    let mut out = Vec::new();
    if this {
        out.push((
            scope_label(&Scope::ThisRepo, active.as_deref()),
            scope_value(&Scope::ThisRepo),
        ));
    }
    out.push((scope_label(&Scope::All, None), scope_value(&Scope::All)));
    for (name, _) in &scoping.cache {
        let scope = Scope::Workspace(name.clone());
        out.push((scope_label(&scope, None), scope_value(&scope)));
    }
    let mut repos: Vec<PathBuf> = Vec::new();
    let mut add = |p: &Path| {
        let own = this
            && active
                .as_deref()
                .is_some_and(|a| gitpoulpi_session::same_repo_path(a, p));
        if !own
            && !repos
                .iter()
                .any(|r| gitpoulpi_session::same_repo_path(r, p))
        {
            repos.push(p.to_path_buf());
        }
    };
    for e in feed.iter().rev() {
        if let Some(r) = &e.repo {
            add(r);
        }
    }
    for (_, list) in &scoping.cache {
        for p in list {
            add(p);
        }
    }
    for r in records.iter().rev() {
        if let Some(repo) = &r.repo {
            add(Path::new(repo));
        }
    }
    if let Scope::Repo(p) = current {
        add(p);
    }
    // Two repositories with one folder name show their full paths.
    let names: Vec<String> = repos.iter().map(|p| short_name(p)).collect();
    for (i, p) in repos.iter().enumerate() {
        let clash = names.iter().filter(|n| **n == names[i]).count() > 1;
        let label = if clash {
            p.display().to_string()
        } else {
            names[i].clone()
        };
        out.push((label, scope_value(&Scope::Repo(p.clone()))));
    }
    out
}

/// The Git operations entries to list, newest first: what the scope shows (every level; the tab has no
/// level boxes).
pub fn git_entries(feed: &[FeedEntry], scoping: &Scoping) -> Vec<FeedEntry> {
    feed.iter()
        .rev()
        .filter(|e| scoping.judge(e.repo.as_deref(), None) != Belongs::No)
        .cloned()
        .collect()
}

/// Whether the lowercase `needle` (empty matches all) is in the record.
fn text_matches(r: &Record, needle: &str) -> bool {
    needle.is_empty()
        || r.message.to_lowercase().contains(needle)
        || r.target.to_lowercase().contains(needle)
        || r.process.to_lowercase().contains(needle)
}

fn in_scope(sc: &Scoping, r: &Record) -> bool {
    sc.judge(r.repo.as_deref().map(Path::new), None) != Belongs::No
}

/// The records the Application tab shows, newest first: at or above the recording `level`, ticked in
/// `shown`, matching the filter and the scope.
pub fn app_records(
    records: &[Record],
    sc: &Scoping,
    level: Level,
    shown: &Levels,
    filter: &str,
) -> Vec<Record> {
    let needle = filter.trim().to_lowercase();
    records
        .iter()
        .rev()
        .filter(|r| {
            r.level <= level && shown.shows(r.level) && text_matches(r, &needle) && in_scope(sc, r)
        })
        .cloned()
        .collect()
}

/// Records per level at or above `level` that match the filter and the scope (the counts next to the
/// checkboxes, whether ticked or not).
pub fn level_counts(records: &[Record], sc: &Scoping, level: Level, filter: &str) -> [usize; 5] {
    let needle = filter.trim().to_lowercase();
    let mut counts = [0; 5];
    for r in records.iter().filter(|r| r.level <= level) {
        if text_matches(r, &needle) && in_scope(sc, r) {
            counts[r.level as usize] += 1;
        }
    }
    counts
}

/// The one line an Application record is listed as: `12:00:01 INFO  tui    target: [owner] first line`.
pub fn record_line(r: &Record, sc: &Scoping) -> String {
    let first = r.message.lines().next().unwrap_or("");
    let owner = match r.repo.as_deref() {
        Some(repo) if sc.many() => format!("[{}] ", short_name(Path::new(repo))),
        None if sc.scope != Scope::All => format!("[{}] ", m::APP_WIDE.get()),
        _ => String::new(),
    };
    format!(
        "{} {:<5} {:<6} {}: {owner}{first}",
        r.clock(),
        r.level.as_str(),
        r.process,
        r.target
    )
}

/// The pieces of a Git operations entry's header row (the terminal UI's `header_segments`).
pub struct HeaderParts {
    pub clock: String,
    pub title: String,
    /// A failure's main arguments after the title: ` (remote=cm6)`.
    pub args: String,
    /// ` - 123 ms - reason [repo] [who #id]`.
    pub rest: String,
}

/// The pieces of a Git operations entry's header row: the clock, the title, the arguments of a failure
/// and the rest (` - 123 ms - reason [repo] [Desktop #12]`).
pub fn entry_header_parts(e: &FeedEntry, sc: &Scoping) -> HeaderParts {
    let mut rest = String::new();
    if let Some(ms) = e.duration_ms {
        rest.push_str(&format!(" - {}", m::duration(ms)));
    }
    // The friendly reason, else the message's first line.
    let tail = e
        .failure
        .as_ref()
        .and_then(|f| f.summary.clone())
        .or_else(|| {
            e.details
                .first()
                .map(|d| d.lines().next().unwrap_or("").to_string())
        })
        .unwrap_or_default();
    if !tail.is_empty() && tail != e.title {
        rest.push_str(&format!(" - {tail}"));
    }
    if sc.judge(e.repo.as_deref(), None) == Belongs::AppWide {
        rest.push_str(&format!(" [{}]", m::APP_WIDE.get()));
    } else if sc.many() {
        if let Some(name) = e.repo.as_deref().and_then(Path::file_name) {
            rest.push_str(&format!(" [{}]", name.to_string_lossy()));
        }
    }
    // A failure says what produced it: the main arguments after the title, who asked and the operation
    // id at the end.
    let mut args = String::new();
    if e.is_problem() {
        if let Some(context) = &e.context {
            if !context.args.is_empty() {
                args = format!(" ({})", context.args);
            }
            if context.request > 0 {
                let who = context.frontend.as_deref().unwrap_or("?");
                rest.push_str(&format!(" [{who} #{}]", context.request));
            }
        }
    }
    HeaderParts {
        clock: gitpoulpi_log::clock(e.ts_ms),
        title: e.title.clone(),
        args,
        rest,
    }
}

/// The header row as one text.
pub fn entry_header(e: &FeedEntry, sc: &Scoping) -> String {
    let h = entry_header_parts(e, sc);
    format!("{}  {}{}{}", h.clock, h.title, h.args, h.rest)
}

/// The detail lines that say what produced a failure: the operation with its main arguments, the
/// repository, who asked and the operation id (the terminal UI's `context_detail`).
fn context_detail(context: &gitpoulpi_core::OpContext) -> Vec<String> {
    let mut lines = vec![m::ctx_operation(context.describe())];
    if let Some(repo) = &context.repo {
        lines.push(m::ctx_repository(gitpoulpi_core::redact(repo)));
    }
    if let Some(frontend) = &context.frontend {
        lines.push(m::ctx_requested_by(frontend));
    }
    if context.request > 0 {
        lines.push(m::ctx_id(context.request));
    }
    lines
}

/// The detail lines of an expanded entry: the friendly reason, the suggested step, then the raw lines (at
/// most [`ENTRY_LINES`], the rest counted: Copy has everything).
pub fn entry_details(e: &FeedEntry) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    if let Some(f) = &e.failure {
        if let Some(summary) = &f.summary {
            out.push((summary.clone(), false));
        }
        if let Some(hint) = &f.hint {
            out.push((hint.clone(), true));
        }
    }
    // What produced a failure comes before the raw lines.
    if let Some(context) = e.context.as_ref().filter(|_| e.is_problem()) {
        out.extend(context_detail(context).into_iter().map(|l| (l, true)));
    }
    let lines: Vec<String> = e
        .details
        .iter()
        .flat_map(|d| d.lines().map(str::to_string))
        .collect();
    for l in lines.iter().take(ENTRY_LINES) {
        out.push((l.clone(), true));
    }
    if lines.len() > ENTRY_LINES {
        out.push((m::more_lines(lines.len() - ENTRY_LINES), true));
    }
    out
}

/// Detail lines an expanded entry shows (Copy has all).
pub const ENTRY_LINES: usize = 40;

/// The index of the next problem (an error or a warning) after `from`, in the direction asked; wraps.
pub fn next_problem(levels: &[Level], from: Option<usize>, forward: bool) -> Option<usize> {
    let n = levels.len();
    if n == 0 {
        return None;
    }
    let start = from.unwrap_or(if forward { n - 1 } else { 0 });
    (1..=n)
        .map(|step| {
            if forward {
                (start + step) % n
            } else {
                (start + n - step % n) % n
            }
        })
        .find(|&i| levels[i] <= Level::Warn)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(level: Level, title: &str, repo: Option<&str>) -> FeedEntry {
        FeedEntry {
            id: 0,
            ts_ms: 0,
            level,
            title: title.to_string(),
            details: Vec::new(),
            repo: repo.map(Into::into),
            duration_ms: None,
            failure: None,
            read: true,
            context: None,
        }
    }

    /// A failure carries its operation, arguments, asker and id: the header shows the arguments after the
    /// title and `[who #id]` at the end, the expanded entry the four lines before the raw message (the
    /// terminal UI's `header_segments` and `context_detail`).
    #[test]
    fn a_failure_header_says_its_arguments_who_asked_and_the_operation_id() {
        let mut failed = entry(Level::Error, "Remove remote failed", Some("/r/a"));
        failed.details = vec!["no such remote: cm6".into()];
        failed.context = Some(gitpoulpi_core::OpContext {
            operation: "RemoteRemove".into(),
            label: "Remove remote".into(),
            args: "remote=cm6".into(),
            repo: Some("/r/a".into()),
            frontend: Some("CLI".into()),
            request: 12,
            job: None,
        });
        let sc = scoping(Scope::ThisRepo);
        let h = entry_header_parts(&failed, &sc);
        assert_eq!(h.args, " (remote=cm6)");
        assert_eq!(h.rest, " - no such remote: cm6 [CLI #12]");
        let lines: Vec<String> = entry_details(&failed).into_iter().map(|(l, _)| l).collect();
        assert_eq!(
            lines,
            [
                "Operation: Remove remote (remote=cm6)",
                "Repository: /r/a",
                "Requested by: CLI",
                "Operation id: 12",
                "no such remote: cm6"
            ]
        );
        // Not a failure: no arguments, no tag.
        let mut done = failed.clone();
        done.level = Level::Info;
        let h = entry_header_parts(&done, &sc);
        assert_eq!((h.args.as_str(), h.rest.contains('#')), ("", false));
    }

    fn scoping(scope: Scope) -> Scoping {
        Scoping {
            scope,
            active: Some(PathBuf::from("/r/a")),
            cache: Vec::new(),
        }
    }

    #[test]
    fn levels_default_to_all_shown_and_toggle() {
        let mut levels = Levels::default();
        assert!(levels.shows(Level::Error) && levels.shows(Level::Trace));
        levels.toggle(Level::Debug);
        assert!(!levels.shows(Level::Debug));
        assert!(!Levels::none().shows(Level::Error));
        assert!(Levels::all().shows(Level::Trace));
    }

    #[test]
    fn the_scope_keeps_this_repository_and_what_belongs_to_none() {
        let feed = [
            entry(Level::Info, "here", Some("/r/a")),
            entry(Level::Info, "there", Some("/r/b")),
            entry(Level::Info, "app", None),
        ];
        let titles = |scope| -> Vec<String> {
            git_entries(&feed, &scoping(scope))
                .into_iter()
                .map(|e| e.title)
                .collect()
        };
        assert_eq!(titles(Scope::ThisRepo), ["app", "here"], "newest first");
        assert_eq!(titles(Scope::All), ["app", "there", "here"]);
        assert_eq!(titles(Scope::Repo("/r/b".into())), ["app", "there"]);
    }

    #[test]
    fn a_workspace_scope_takes_its_repositories() {
        let mut sc = scoping(Scope::Workspace("Acme".into()));
        sc.cache = vec![("Acme".into(), vec![PathBuf::from("/r/b")])];
        assert_eq!(sc.judge(Some(Path::new("/r/b")), None), Belongs::Yes);
        assert_eq!(sc.judge(Some(Path::new("/r/a")), None), Belongs::No);
        assert_eq!(sc.judge(None, None), Belongs::AppWide);
        assert_eq!(sc.judge(None, Some("Acme")), Belongs::Yes);
    }

    #[test]
    fn the_next_problem_skips_quiet_lines_and_wraps() {
        use Level::*;
        let levels = [Info, Error, Info, Warn, Info];
        assert_eq!(next_problem(&levels, Some(1), true), Some(3));
        assert_eq!(next_problem(&levels, Some(3), true), Some(1), "wraps");
        assert_eq!(next_problem(&levels, Some(3), false), Some(1));
        assert_eq!(next_problem(&levels, Some(1), false), Some(3), "wraps back");
        assert_eq!(next_problem(&[Info, Info], None, true), None);
        assert_eq!(next_problem(&levels, None, true), Some(1));
    }
}
