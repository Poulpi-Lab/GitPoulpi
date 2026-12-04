//! The repository-scoped Settings pages as data: Git & encoding, Commit,
//! Merge behavior, Commit template, Sparse checkout, LFS and Conflict
//! prevention (the repository's page and the global lists), with the writers
//! behind their rows.
//!
//! A frontend fills a [`RepoCtx`] from what it holds (the configuration, the
//! repository's `RepoPreferences`, the values git reported, the last refresh),
//! asks a builder for the page's rows and, when the user edits one, hands the
//! row's [`Target`] and the new value to a writer here. A writer changes the
//! in-memory value it is given and says what to write where
//! ([`ConflictWrite`], [`TemplateSave`]); it never touches a file the
//! frontend has not asked it to, and never reaches a frontend's own state
//! (status line, redraw).

use super::{Action, Btn, Control, Row, Target};
use gitpoulpi_config::{
    BaseList, BaseOrigin, Config, ConflictPreventionConfig, PullButtonMode, PushBehavior,
    BASE_SOURCE_DEFAULT, BASE_SOURCE_LIST, BASE_SOURCE_OWN,
};
use gitpoulpi_core::domain::conflict_prevention::parse_base_globs;
use gitpoulpi_core::domain::{normalize_sparse_dirs, LfsRepoStatus, MergeFastForward, SparseState};
use gitpoulpi_i18n::msg;
use gitpoulpi_i18n::msg::conflict_prevention as cp;
use gitpoulpi_i18n::msg::settings_repo as t;
use gitpoulpi_session::RepoPreferences;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The values git reported for the repository's own settings (`core.eol`,
/// `commit.template`...): key to value, `None` when unset.
pub type RepoConfigValues = BTreeMap<String, Option<String>>;

/// A field of this repository's `RepoPreferences` (or of its git config) that
/// a row of these pages edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepoField {
    Encoding,
    AutoCrlf,
    Eol,
    Lfs,
    /// Commit page: push after each commit.
    PushAfterCommit,
    /// Commit page: skip git hooks by default.
    SkipHooks,
    /// Merge options page: squash.
    SquashMerge,
    /// Merge options page: the fast-forward policy of this repository.
    MergeFastForward,
    /// Message template page: apply to empty commit messages.
    TemplateApply,
    /// Message template page: remove comments from commit messages.
    TemplateStripComments,
    /// Conflict prevention page: detection on for this repository.
    ConflictDetection,
    /// Git page: the remote at this index of the repository's remotes is an
    /// extra push target of new branches (`default_push_targets`).
    PushTarget(usize),
    /// Git page: this repository's own main Git backend
    /// (`git_backend.main` of `[preferences.git_backend]`; see
    /// [`super::git_backend::repo_row`]).
    GitBackend,
    /// Git page: git's built-in file system monitor (`core.fsmonitor`).
    FsMonitor,
    /// Git page: git's untracked cache (`core.untrackedCache`).
    UntrackedCache,
}

impl RepoField {
    /// The git config key this row writes (through the daemon), for the two
    /// rows that are git's own repository config rather than `repo-state.toml`.
    pub fn git_config_key(self) -> Option<&'static str> {
        match self {
            RepoField::AutoCrlf => Some(gitpoulpi_core::repo_config::CORE_AUTOCRLF),
            RepoField::Eol => Some(gitpoulpi_core::repo_config::CORE_EOL),
            _ => None,
        }
    }

    /// The git config key an on/off row writes: on sets it to `true`, off
    /// removes it ([`git_toggle_write`]).
    pub fn git_toggle_key(self) -> Option<&'static str> {
        match self {
            RepoField::FsMonitor => Some(gitpoulpi_core::repo_config::CORE_FSMONITOR),
            RepoField::UntrackedCache => Some(gitpoulpi_core::repo_config::CORE_UNTRACKED_CACHE),
            _ => None,
        }
    }
}

/// What an on/off git config row asks the daemon to write: `(key, Some("true"))`
/// when turned on, `(key, None)` (remove it) when turned off. GitPoulpi never
/// writes `false`: off gives the repository back to the user's global git
/// config. `None` for a row that is not one of these.
pub fn git_toggle_write(field: RepoField, on: bool) -> Option<(String, Option<String>)> {
    let key = field.git_toggle_key()?;
    Some((key.to_string(), on.then(|| "true".to_string())))
}

/// Whether git reads `value` as true (`true`, `yes`, `on`, `1`, any case).
fn git_true(value: Option<&str>) -> bool {
    value.is_some_and(|v| {
        matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "true" | "yes" | "on" | "1"
        )
    })
}

/// The rows of these pages that are not plain config keys or repository
/// fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpTarget {
    /// The multi-line "Directories to keep" field.
    SparsePaths,
    /// The Message template page's one-line Summary.
    TemplateSummary,
    /// The Message template page's multi-line Description.
    TemplateDescription,
    /// The Conflict prevention page's multi-line Base branches.
    BaseBranches,
    /// The Conflict prevention page's "Base branches from" choice.
    BaseSource,
    /// The Conflict prevention page's "Save as list..." name.
    SaveAsList,
    /// General's "Default base branches" choice.
    ConflictDefaultList,
    /// General's "New list" name.
    ConflictListNew,
    /// General: the name of the list at this index (sorted by name).
    ConflictListName(usize),
    /// General: the multi-line patterns of the list at this index.
    ConflictListPatterns(usize),
}

/// The buttons of these pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RpButton {
    /// Start sparse checkout, or apply the edited list when it is on.
    Apply,
    Disable,
    /// Apply the current list again.
    Reapply,
    /// Write the commit template file (Message template page).
    SaveTemplate,
    /// General: stop using a default list (the built-in `**` again).
    ConflictResetGlobal,
    /// General: make the list at this index the default.
    ConflictListDefault(usize),
    /// General: delete the list at this index.
    ConflictListDelete(usize),
    /// Conflict prevention page: drop this repository's choice and own list.
    ConflictResetRepo,
    /// Conflict prevention page: own list from the branching workflow.
    ConflictUseWorkflow,
}

/// What a sparse-checkout button asked of the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SparseRequest {
    Set(Vec<String>),
    Disable,
}

/// The template being edited: what the file held when the page read it (or
/// the daemon last said where it is) plus the user's edits.
#[derive(Debug, Clone, Default)]
pub struct TemplateDraft {
    pub path: PathBuf,
    pub summary: String,
    pub description: String,
    /// Edited and not saved yet: a changed `commit.template` does not reload.
    pub dirty: bool,
}

/// One entry of the "Base branches from" choice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceChoice {
    Default,
    List(String),
    Own,
}

/// What the builders of the repository pages read.
#[derive(Clone, Copy)]
pub struct RepoCtx<'a> {
    pub config: &'a Config,
    pub prefs: &'a RepoPreferences,
    /// The repository's folder name, for the headings.
    pub repo_label: &'a str,
    /// What git reports for its own repository settings.
    pub repo_config: &'a RepoConfigValues,
    /// The repository's remotes, in push order.
    pub remote_names: &'a [String],
    /// The `git lfs` program line (`None`: not checked yet).
    pub lfs_program: Option<&'a str>,
    /// The sparse checkout as the last refresh read it.
    pub sparse: &'a SparseState,
    /// The "Directories to keep" text now (the draft, else the state's).
    pub sparse_text: &'a str,
    /// The LFS state of the last refresh (`None`: not read, or LFS is off).
    pub lfs: Option<&'a LfsRepoStatus>,
    /// What the link is doing for a while.
    pub in_flight: Option<&'a str>,
    pub template: &'a TemplateDraft,
    /// `commit.template` names a file other than the application's own.
    pub template_external: bool,
    /// The summary as it is being typed, when it is (the counter follows it).
    pub summary_typing: Option<&'a str>,
    /// The branching workflow's base branches as patterns
    /// ([`workflow_patterns`]); only the Conflict prevention page reads it.
    pub workflow_patterns: &'a [String],
    /// The tuning facts the daemon read (`None`: not read yet).
    pub tuning: Option<&'a gitpoulpi_core::domain::RepoTuning>,
}

// -- Git & encoding ----------------------------------------------------------

/// The encodings the Default encoding dropdowns offer (`encoding_rs` labels).
const ENCODINGS: &[&str] = &[
    "utf-8",
    "windows-1252",
    "iso-8859-1",
    "iso-8859-2",
    "iso-8859-15",
    "windows-1250",
    "windows-1251",
    "koi8-r",
    "shift_jis",
    "euc-jp",
    "gbk",
    "big5",
    "euc-kr",
    "utf-16le",
    "utf-16be",
];

/// [`ENCODINGS`], plus `current` when a hand-edited file holds something
/// else, so the dropdown never hides what is in force.
pub fn encoding_options(current: &str) -> Vec<String> {
    let mut options: Vec<String> = ENCODINGS.iter().map(|e| (*e).to_string()).collect();
    if !current.is_empty() && !options.iter().any(|o| o.eq_ignore_ascii_case(current)) {
        options.push(current.to_string());
    }
    options
}

/// The values git's repository setting `key` accepts (after "(inherited)",
/// which clears it).
pub fn git_config_values(key: &str) -> &'static [&'static str] {
    gitpoulpi_core::repo_config::REPO_CONFIG_KEYS
        .iter()
        .find(|(k, _)| *k == key)
        .map_or(&[][..], |(_, v)| *v)
}

/// A Git & Encoding row for one of git's own repository-local settings: the
/// shown value is what git reports (`values`), not what a file remembers.
fn git_config_row(
    key: &'static str,
    field: RepoField,
    values: &RepoConfigValues,
    help: &str,
) -> Row {
    let accepted = git_config_values(key);
    let current = values.get(key).and_then(|v| v.as_deref());
    Row::repo(
        key,
        field,
        Control::Choice {
            options: std::iter::once(msg::settings_git::INHERITED.get().to_string())
                .chain(accepted.iter().map(|v| (*v).to_string()))
                .collect(),
            index: current
                .and_then(|v| accepted.iter().position(|a| *a == v))
                .map_or(0, |i| i + 1),
        },
    )
    .live()
    .with_help(help)
}

/// The Git & encoding page.
pub fn git_rows(cx: &RepoCtx) -> Vec<Row> {
    let prefs = cx.prefs;
    let git = &cx.config.git;
    let mut rows = vec![
        super::git_backend::repo_row(prefs),
        Row::global(
            msg::settings_git::PULL_MODE.get(),
            "git.pull_mode",
            Control::Choice {
                options: PullButtonMode::ALL
                    .iter()
                    .map(|m| m.as_str().into())
                    .collect(),
                index: PullButtonMode::ALL
                    .iter()
                    .position(|m| *m == git.pull_mode)
                    .unwrap_or(0),
            },
        )
        .with_help(&msg::settings_git::pull_mode_help(crate::keymap::paren(
            &crate::keymap::current(),
            crate::keymap::Action::GitPull,
        ))),
        Row::global(
            msg::settings_git::MERGE_FAST_FORWARD.get(),
            "git.merge_fast_forward",
            Control::Choice {
                options: MergeFastForward::ALL
                    .iter()
                    .map(|m| m.as_str().into())
                    .collect(),
                index: MergeFastForward::ALL
                    .iter()
                    .position(|m| *m == git.merge_fast_forward)
                    .unwrap_or(0),
            },
        )
        .with_help(msg::settings_git::MERGE_FAST_FORWARD_HELP.get()),
        Row::global(
            msg::settings_git::DEFAULT_ENCODING.get(),
            "git.default_encoding",
            Control::Choice {
                options: encoding_options(&git.default_encoding),
                index: encoding_options(&git.default_encoding)
                    .iter()
                    .position(|o| o.eq_ignore_ascii_case(&git.default_encoding))
                    .unwrap_or(0),
            },
        )
        .with_help(msg::settings_git::DEFAULT_ENCODING_HELP.get()),
        Row::global(
            msg::settings_git::PUSH_BEHAVIOR.get(),
            "git.push_behavior",
            Control::Choice {
                options: PushBehavior::ALL
                    .iter()
                    .map(|b| b.as_str().into())
                    .collect(),
                index: PushBehavior::ALL
                    .iter()
                    .position(|b| *b == git.push_behavior)
                    .unwrap_or(0),
            },
        )
        .with_help(msg::settings_git::PUSH_BEHAVIOR_HELP.get()),
        Row::global(
            msg::settings_git::PUSH_GROUP_PREFLIGHT.get(),
            "git.push_group_preflight",
            Control::Toggle(git.push_group_preflight),
        )
        .with_help(msg::settings_git::PUSH_GROUP_PREFLIGHT_HELP.get()),
        Row::global(
            msg::settings_git::COMMIT_GRAPH_MAINTENANCE.get(),
            "git.commit_graph_maintenance",
            Control::Toggle(git.commit_graph_maintenance),
        )
        .with_help(msg::settings_git::COMMIT_GRAPH_MAINTENANCE_HELP.get()),
        Row::heading(&msg::settings_git::repo_heading(cx.repo_label)),
        Row::repo(
            msg::settings_git::DEFAULT_ENCODING.get(),
            RepoField::Encoding,
            Control::Choice {
                options: std::iter::once(msg::settings_git::INHERITED.get().to_string())
                    .chain(encoding_options(prefs.encoding.as_deref().unwrap_or("")))
                    .collect(),
                index: prefs
                    .encoding
                    .as_deref()
                    .and_then(|v| {
                        encoding_options(v)
                            .iter()
                            .position(|o| o.eq_ignore_ascii_case(v))
                    })
                    .map(|i| i + 1)
                    .unwrap_or(0),
            },
        )
        .live()
        .with_help(msg::settings_git::REPO_ENCODING_HELP.get()),
        git_config_row(
            "core.autocrlf",
            RepoField::AutoCrlf,
            cx.repo_config,
            msg::settings_git::CORE_AUTOCRLF_HELP.get(),
        ),
        git_config_row(
            "core.eol",
            RepoField::Eol,
            cx.repo_config,
            msg::settings_git::CORE_EOL_HELP.get(),
        ),
    ];
    rows.extend(tuning_rows(cx));
    // Extra push targets for new branches: a checkbox per remote.
    rows.push(Row::heading(msg::settings_git::DEFAULT_PUSH_TARGETS.get()));
    if cx.remote_names.is_empty() {
        rows.push(Row::plain(
            msg::settings_git::DEFAULT_PUSH_TARGETS_NONE.get(),
            Control::Info(String::new()),
            Target::None,
        ));
    }
    for (i, remote) in cx.remote_names.iter().enumerate() {
        rows.push(
            Row::repo(
                remote,
                RepoField::PushTarget(i),
                Control::Toggle(prefs.default_push_targets.contains(remote)),
            )
            .live()
            .with_help(msg::settings_git::DEFAULT_PUSH_TARGETS_HELP.get()),
        );
    }
    // The LFS rows exist only in a build that has LFS.
    if crate::features::LFS {
        rows.extend([
            Row::repo(
                msg::settings_git::GIT_LFS.get(),
                RepoField::Lfs,
                Control::Toggle(prefs.lfs_enabled.unwrap_or(git.lfs_enabled)),
            )
            .live()
            .with_help(msg::settings_git::GIT_LFS_HELP.get()),
            Row::global(
                msg::settings_git::LFS_AUTOFIX_FILTERS.get(),
                "git.lfs_autofix_filters",
                Control::Toggle(git.lfs_autofix_filters),
            )
            .with_help(msg::settings_git::LFS_AUTOFIX_FILTERS_HELP.get()),
            Row::plain(
                msg::settings_git::GIT_LFS_PROGRAM.get(),
                Control::Info(
                    cx.lfs_program
                        .map(str::to_string)
                        .unwrap_or_else(|| msg::settings_git::LFS_NOT_CHECKED.get().to_string()),
                ),
                Target::None,
            )
            .with_help(msg::settings_git::GIT_LFS_PROGRAM_HELP.get()),
            Row::button(
                msg::settings_git::INITIALIZE_LFS_FOR_THIS_REPOSITORY.get(),
                Action::InitializeLfs,
            )
            .with_help(msg::settings_git::INITIALIZE_LFS_FOR_THIS_REPOSITORY_HELP.get()),
        ]);
    }
    rows
}

/// The file system monitor and untracked cache rows of the Git page, and the
/// one-line hint above them when the repository is large and one of them is
/// off. The monitor row says why it cannot be turned on with a git that has
/// no built-in monitor (it is kept, so a key set by hand still shows).
/// Whether the large-repository hint suggests the file system monitor and
/// untracked cache. Not on Windows: measured there, both made a plain status
/// slower, so the rows stay but nothing points to them.
pub const SUGGESTS_TUNING: bool = !cfg!(windows);

fn tuning_rows(cx: &RepoCtx) -> Vec<Row> {
    use gitpoulpi_core::repo_config::{CORE_FSMONITOR, CORE_UNTRACKED_CACHE};
    let value = |key: &str| cx.repo_config.get(key).and_then(|v| v.as_deref());
    let fsmonitor = git_true(value(CORE_FSMONITOR));
    let untracked = git_true(value(CORE_UNTRACKED_CACHE));
    let builtin = cx.tuning.is_none_or(|t| t.fsmonitor_builtin);
    // Where the help sends a libgit2 user: the Status row of the Git backend page.
    let (page, operation) = (
        msg::settings_backend::SECTION.get(),
        msg::settings_backend::OP_STATUS.get(),
    );
    let mut rows = Vec::new();
    if let Some(t) = cx.tuning.filter(|t| SUGGESTS_TUNING && t.is_large()) {
        if (builtin && !fsmonitor) || !untracked {
            rows.push(Row::plain(
                &msg::settings_git::tuning_hint(t.index_entries.unwrap_or(0)),
                Control::Info(String::new()),
                Target::None,
            ));
        }
    }
    rows.push(if builtin || fsmonitor {
        Row::repo(
            msg::settings_git::FSMONITOR.get(),
            RepoField::FsMonitor,
            Control::Toggle(fsmonitor),
        )
        .live()
        .with_help(&msg::settings_git::fsmonitor_help(page, operation))
    } else {
        Row::plain(
            msg::settings_git::FSMONITOR.get(),
            Control::Info(msg::settings_git::FSMONITOR_UNAVAILABLE.get().to_string()),
            Target::None,
        )
        .with_help(msg::settings_git::FSMONITOR_UNAVAILABLE_HELP.get())
    });
    rows.push(
        Row::repo(
            msg::settings_git::UNTRACKED_CACHE.get(),
            RepoField::UntrackedCache,
            Control::Toggle(untracked),
        )
        .live()
        .with_help(&msg::settings_git::untracked_cache_help(page, operation)),
    );
    rows
}

// -- Commit, Merge behavior, Commit template ---------------------------------

fn toggle_row(label: &str, field: RepoField, on: bool, help: &str) -> Row {
    Row::repo(label, field, Control::Toggle(on))
        .live()
        .with_help(help)
}

/// The Commit page.
pub fn commit_rows(cx: &RepoCtx) -> Vec<Row> {
    let prefs = cx.prefs;
    vec![
        toggle_row(
            t::COMMIT_PUSH_AFTER.get(),
            RepoField::PushAfterCommit,
            prefs.push_after_commit.unwrap_or(false),
            t::COMMIT_PUSH_AFTER_HELP.get(),
        ),
        toggle_row(
            t::COMMIT_SKIP_HOOKS.get(),
            RepoField::SkipHooks,
            prefs.skip_hooks_by_default.unwrap_or(false),
            t::COMMIT_SKIP_HOOKS_HELP.get(),
        ),
    ]
}

/// The Merge behavior page.
pub fn merge_rows(cx: &RepoCtx) -> Vec<Row> {
    let prefs = cx.prefs;
    let own = prefs
        .merge_fast_forward
        .as_deref()
        .and_then(MergeFastForward::parse);
    let mut rows = vec![
        toggle_row(
            t::MERGE_SQUASH.get(),
            RepoField::SquashMerge,
            prefs.squash_merge.unwrap_or(false),
            t::MERGE_SQUASH_HELP.get(),
        ),
        Row::repo(
            t::MERGE_FAST_FORWARD.get(),
            RepoField::MergeFastForward,
            Control::Choice {
                options: std::iter::once(msg::settings_git::INHERITED.get().to_string())
                    .chain(MergeFastForward::ALL.iter().map(|m| m.as_str().to_string()))
                    .collect(),
                index: own
                    .and_then(|o| MergeFastForward::ALL.iter().position(|m| *m == o))
                    .map_or(0, |i| i + 1),
            },
        )
        .live()
        .with_help(t::MERGE_FAST_FORWARD_HELP.get()),
    ];
    // What git itself would do under `allowed`: shown, never edited here.
    if let Some(git_ff) = cx
        .repo_config
        .get(gitpoulpi_core::repo_config::MERGE_FF)
        .and_then(|v| v.as_deref())
    {
        rows.push(Row::plain(
            &t::merge_fast_forward_git(gitpoulpi_core::repo_config::MERGE_FF, git_ff),
            Control::Info(String::new()),
            Target::None,
        ));
    }
    rows
}

/// The conventional summary limit the counter counts down from.
pub const SUMMARY_LIMIT: i64 = 72;

/// The Commit template page; `summary_typing` makes the counter follow what
/// is being typed.
pub fn template_rows(cx: &RepoCtx) -> Vec<Row> {
    let prefs = cx.prefs;
    let draft = cx.template;
    let mut rows = Vec::new();
    if cx.template_external {
        rows.push(Row::plain(
            &t::template_external(
                gitpoulpi_core::repo_config::COMMIT_TEMPLATE,
                draft.path.display(),
            ),
            Control::Info(String::new()),
            Target::None,
        ));
    }
    rows.push(toggle_row(
        t::TEMPLATE_APPLY.get(),
        RepoField::TemplateApply,
        prefs.template_apply.unwrap_or(false),
        t::TEMPLATE_APPLY_HELP.get(),
    ));
    rows.push(toggle_row(
        t::TEMPLATE_STRIP.get(),
        RepoField::TemplateStripComments,
        prefs.template_strip_comments.unwrap_or(false),
        t::TEMPLATE_STRIP_HELP.get(),
    ));
    let shown = cx.summary_typing.unwrap_or(draft.summary.as_str());
    let left = SUMMARY_LIMIT - shown.chars().count() as i64;
    let label = if left >= 0 {
        t::template_summary_left(left)
    } else {
        t::template_summary_over(-left)
    };
    rows.push(
        Row::plain(
            &label,
            Control::Text(draft.summary.clone()),
            Target::RepoPage(RpTarget::TemplateSummary),
        )
        .with_help(t::TEMPLATE_SUMMARY_HELP.get()),
    );
    rows.push(
        Row::plain(
            t::TEMPLATE_DESCRIPTION.get(),
            Control::Area(draft.description.clone()),
            Target::RepoPage(RpTarget::TemplateDescription),
        )
        .with_placeholder(t::TEMPLATE_DESCRIPTION_PLACEHOLDER.get())
        .with_help(t::TEMPLATE_DESCRIPTION_HELP.get()),
    );
    rows.push(
        Row::button(
            t::TEMPLATE_SAVE.get(),
            Action::RepoPage(RpButton::SaveTemplate),
        )
        .with_help(&t::template_save_help(
            draft.path.display(),
            gitpoulpi_core::repo_config::COMMIT_TEMPLATE,
        )),
    );
    rows
}

fn configured_template(repo_config: &RepoConfigValues) -> Option<&str> {
    repo_config
        .get(gitpoulpi_core::repo_config::COMMIT_TEMPLATE)
        .and_then(|v| v.as_deref())
}

/// The application's own template file, beside `repo-state.toml`.
pub fn own_template_path(repo_state_path: &Path) -> PathBuf {
    repo_state_path
        .parent()
        .map(|dir| dir.join(gitpoulpi_session::TEMPLATE_FILE))
        .unwrap_or_else(|| PathBuf::from(gitpoulpi_session::TEMPLATE_FILE))
}

/// Where the template lives: what `commit.template` names, else the
/// application's own file beside `repo-state.toml` (`repo_state_path`).
/// `home` expands a leading `~` of the configured path.
pub fn template_path(
    repo_config: &RepoConfigValues,
    repo_root: &Path,
    repo_state_path: &Path,
    home: Option<&Path>,
) -> PathBuf {
    let configured = configured_template(repo_config);
    match configured.map(str::trim).filter(|v| !v.is_empty()) {
        Some(_) => gitpoulpi_session::template_path(repo_root, "", configured, home),
        None => own_template_path(repo_state_path),
    }
}

/// Whether `commit.template` names a file other than the application's own
/// (`path` is [`template_path`]'s answer).
pub fn template_is_external(
    repo_config: &RepoConfigValues,
    path: &Path,
    repo_state_path: &Path,
) -> bool {
    configured_template(repo_config).is_some_and(|v| !v.trim().is_empty())
        && path != own_template_path(repo_state_path)
}

/// What saving the template changed outside its file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemplateSave {
    /// `commit.template` is to be set to this value (git's repository
    /// config, through the daemon); `None`: it already names a file.
    pub set_commit_template: Option<String>,
}

/// Writes the template file and says whether `commit.template` must now point
/// at it (it must unless it already names a file, which is then the one
/// edited). The draft's `dirty` flag is cleared on success.
pub fn save_template(
    draft: &mut TemplateDraft,
    repo_config: &RepoConfigValues,
) -> Result<TemplateSave, gitpoulpi_session::Error> {
    let text = gitpoulpi_session::join_template(&draft.summary, &draft.description);
    gitpoulpi_session::write_template(&draft.path, &text)?;
    draft.dirty = false;
    let configured = configured_template(repo_config).is_some_and(|v| !v.trim().is_empty());
    Ok(TemplateSave {
        set_commit_template: (!configured).then(|| draft.path.to_string_lossy().into_owned()),
    })
}

/// A toggle of the repository pages, saved into `repo-state.toml`: applies
/// `value` to `prefs` and returns `true` when the file is to be written.
/// `remote_names` is the remotes' order, which is the push order.
pub fn apply_repo_toggle(
    prefs: &mut RepoPreferences,
    remote_names: &[String],
    field: RepoField,
    value: bool,
) -> bool {
    match field {
        RepoField::PushAfterCommit => prefs.push_after_commit = Some(value),
        RepoField::SkipHooks => prefs.skip_hooks_by_default = Some(value),
        RepoField::SquashMerge => prefs.squash_merge = Some(value),
        RepoField::TemplateApply => prefs.template_apply = Some(value),
        RepoField::TemplateStripComments => prefs.template_strip_comments = Some(value),
        RepoField::ConflictDetection => prefs.conflict_detection = Some(value),
        RepoField::PushTarget(i) => {
            let Some(remote) = remote_names.get(i).cloned() else {
                return false;
            };
            let targets = &mut prefs.default_push_targets;
            targets.retain(|t| *t != remote);
            if value {
                targets.push(remote);
                targets.sort_by_key(|t| remote_names.iter().position(|n| n == t));
            }
        }
        _ => return false,
    }
    true
}

/// The summary row's typed text: one line, trailing blanks dropped. Returns
/// `true` when it differs from the draft (which is then updated and marked
/// dirty).
pub fn set_template_summary(draft: &mut TemplateDraft, typed: &str) -> bool {
    let text = typed.trim_end().replace('\n', " ");
    if text == draft.summary {
        return false;
    }
    draft.summary = text;
    draft.dirty = true;
    true
}

// -- Sparse checkout and LFS -------------------------------------------------

/// The directories typed in a field (separated by spaces or commas), or why
/// they cannot be a sparse checkout.
pub fn parse_sparse_dirs(text: &str) -> Result<Vec<String>, String> {
    let tokens: Vec<String> = text
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect();
    if tokens.is_empty() {
        return Err(msg::sparse::NEED_DIR.get().into());
    }
    for token in &tokens {
        if normalize_sparse_dirs(std::slice::from_ref(token)).is_err() {
            return Err(msg::sparse::bad_dir(format!("{token:?}")));
        }
    }
    normalize_sparse_dirs(&tokens).map_err(|e| e.to_string())
}

/// The directories typed one per line, validated.
pub fn lines_to_dirs(text: &str) -> Result<Vec<String>, String> {
    let joined = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    parse_sparse_dirs(&joined)
}

/// What a sparse button asks of the daemon (`Ok(None)`: nothing to do; `Err`:
/// the text is not valid, and says why). `text` is the "Directories to keep"
/// text.
pub fn sparse_request(
    button: RpButton,
    sparse: &SparseState,
    text: &str,
) -> Result<Option<SparseRequest>, String> {
    Ok(match button {
        RpButton::Apply => Some(SparseRequest::Set(lines_to_dirs(text)?)),
        RpButton::Disable => sparse.enabled.then_some(SparseRequest::Disable),
        // `git sparse-checkout set --cone` with the current list rewrites the
        // patterns and re-applies them to the work tree: the same result as
        // `git sparse-checkout reapply`, with the existing daemon action.
        RpButton::Reapply => (sparse.enabled && !sparse.dirs.is_empty())
            .then(|| SparseRequest::Set(sparse.dirs.clone())),
        _ => None,
    })
}

/// The status line while a sparse request is in flight.
pub fn sparse_request_message(request: &SparseRequest) -> &'static str {
    match request {
        SparseRequest::Set(_) => msg::sparse::APPLYING,
        SparseRequest::Disable => msg::sparse::DISABLING,
    }
    .get()
}

fn in_flight_row(cx: &RepoCtx) -> Option<Row> {
    cx.in_flight
        .map(|text| Row::plain(text, Control::Info(String::new()), Target::None))
}

/// The "Directories to keep" text: the draft, else the state's directories.
pub fn sparse_text(sparse: &SparseState, draft: Option<&str>) -> String {
    match draft {
        Some(draft) => draft.to_string(),
        None if sparse.enabled => sparse.dirs.join("\n"),
        None => String::new(),
    }
}

/// The Sparse checkout page.
pub fn sparse_rows(cx: &RepoCtx) -> Vec<Row> {
    let sparse = cx.sparse;
    let text = cx.sparse_text;
    let mut rows: Vec<Row> = Vec::new();
    rows.extend(in_flight_row(cx));
    rows.push(
        Row::plain(
            t::SPARSE_STATE.get(),
            Control::Info(
                if sparse.enabled {
                    t::SPARSE_ON.get()
                } else {
                    t::SPARSE_OFF.get()
                }
                .to_string(),
            ),
            Target::None,
        )
        .with_help(if sparse.enabled {
            msg::sparse::STATUS_ON.get()
        } else {
            msg::sparse::STATUS_OFF.get()
        }),
    );
    rows.push(
        Row::plain(
            t::SPARSE_PATHS.get(),
            Control::Area(text.to_string()),
            Target::RepoPage(RpTarget::SparsePaths),
        )
        .with_placeholder(t::SPARSE_PLACEHOLDER.get())
        .with_help(t::SPARSE_PATHS_HELP.get()),
    );
    // One row of the buttons that apply: Enable while it is off, else Update,
    // Reapply and Disable.
    let no_paths = text.trim().is_empty();
    let mut buttons = vec![Btn::new(
        if sparse.enabled {
            t::SPARSE_UPDATE.get()
        } else {
            t::SPARSE_ENABLE.get()
        },
        Action::RepoPage(RpButton::Apply),
    )];
    let mut help = vec![if sparse.enabled {
        t::SPARSE_UPDATE_HELP.get()
    } else {
        t::SPARSE_ENABLE_HELP.get()
    }];
    if sparse.enabled {
        buttons.push(Btn::new(
            t::SPARSE_REAPPLY.get(),
            Action::RepoPage(RpButton::Reapply),
        ));
        buttons.push(Btn::new(
            t::SPARSE_DISABLE.get(),
            Action::RepoPage(RpButton::Disable),
        ));
        help.push(t::SPARSE_REAPPLY_HELP.get());
        help.push(t::SPARSE_DISABLE_HELP.get());
        if no_paths {
            buttons[0].enabled = false;
            help.insert(0, t::SPARSE_NEEDS_PATHS.get());
        }
    }
    let row = Row::buttons("", buttons).with_help(&help.join(" "));
    rows.push(if no_paths && !sparse.enabled {
        row.coming(t::SPARSE_NEEDS_PATHS.get())
    } else {
        row
    });
    rows
}

/// The LFS page.
pub fn lfs_rows(cx: &RepoCtx) -> Vec<Row> {
    let mut rows: Vec<Row> = Vec::new();
    rows.extend(in_flight_row(cx));
    let enabled = cx.prefs.lfs_enabled.unwrap_or(cx.config.git.lfs_enabled);
    let info = |text: &str| Row::plain(text, Control::Info(String::new()), Target::None);
    if !enabled {
        rows.push(Row::heading(t::LFS_HEADING_STATE.get()));
        rows.push(info(t::LFS_OFF.get()));
        return rows;
    }
    let repo = cx.repo_label;
    let Some(status) = cx.lfs else {
        rows.push(Row::heading(t::LFS_HEADING_STATE.get()));
        rows.push(info(t::LFS_READING.get()));
        return rows;
    };
    // Initialized: its own hooks are in place; the filters alone are usually
    // the user's global ones.
    let initialized = status.hooks_installed;
    rows.push(Row::heading(t::LFS_HEADING_INIT.get()));
    rows.push(info(&if initialized {
        t::lfs_initialized(repo)
    } else {
        t::lfs_not_initialized(repo)
    }));
    if !initialized {
        if status.uses_lfs {
            rows.push(info(t::LFS_USES.get()));
        }
        rows.push(
            Row::button(t::LFS_INITIALIZE.get(), Action::InitializeLfs)
                .with_help(t::LFS_INITIALIZE_HELP.get()),
        );
    }
    rows.push(Row::heading(t::LFS_HEADING_PATTERNS.get()));
    if status.patterns.is_empty() {
        rows.push(info(t::LFS_NO_PATTERNS.get()));
    } else {
        for (i, p) in status.patterns.iter().enumerate() {
            let row = Row::plain(
                &p.pattern,
                Control::Info(p.source.display().to_string()),
                Target::None,
            );
            rows.push(if i == 0 {
                row.with_help(t::LFS_PATTERNS_HELP.get())
            } else {
                row
            });
        }
    }
    rows
}

// -- Conflict prevention -----------------------------------------------------

/// The pattern table's rows: a pattern and what it matches.
type Example = (&'static str, fn() -> &'static str);
const EXAMPLES: [Example; 4] = [
    ("origin/main", || cp::EX_ONE.get()),
    ("origin/**", || cp::EX_REMOTE.get()),
    ("origin/feature/**", || cp::EX_PREFIX.get()),
    ("!origin/abc", || cp::EX_EXCLUDE.get()),
];

/// The sorted names of the named lists.
pub fn list_names(config: &Config) -> Vec<String> {
    config.conflict_prevention.lists.keys().cloned().collect()
}

/// What this repository follows now: its explicit choice, else what its older
/// settings imply (own patterns when set).
pub fn source_choice(config: &Config, prefs: &RepoPreferences) -> SourceChoice {
    let list = prefs
        .conflict_base_list
        .as_deref()
        .filter(|n| config.conflict_prevention.lists.contains_key(*n))
        .map(str::to_string);
    let own_set = prefs
        .conflict_base_branches
        .as_deref()
        .is_some_and(|t| !parse_base_globs(t).is_empty());
    match prefs.conflict_base_source.as_deref() {
        Some(BASE_SOURCE_OWN) => SourceChoice::Own,
        Some(BASE_SOURCE_LIST) => list.map_or(SourceChoice::Default, SourceChoice::List),
        Some(BASE_SOURCE_DEFAULT) => SourceChoice::Default,
        _ if own_set => SourceChoice::Own,
        _ => list.map_or(SourceChoice::Default, SourceChoice::List),
    }
}

/// The choice's entries with their labels: Default, each list, Own list.
pub fn source_options(config: &Config) -> Vec<(String, SourceChoice)> {
    let default = match config.conflict_prevention.default_patterns().origin {
        BaseOrigin::DefaultList(name) => cp::source_default_list(&name),
        _ => cp::SOURCE_DEFAULT_BUILT_IN.get().to_string(),
    };
    let mut options = vec![(default, SourceChoice::Default)];
    for name in list_names(config) {
        options.push((cp::source_list(&name), SourceChoice::List(name)));
    }
    options.push((cp::SOURCE_OWN.get().to_string(), SourceChoice::Own));
    options
}

/// The patterns this repository uses now.
pub fn patterns_in_force(config: &Config, prefs: &RepoPreferences) -> Vec<String> {
    config
        .conflict_prevention
        .resolve(
            prefs.conflict_base_source.as_deref(),
            prefs.conflict_base_list.as_deref(),
            prefs.conflict_base_branches.as_deref(),
        )
        .patterns
}

/// The Own list's text: what was saved, else the patterns in force (a start to
/// edit from).
pub fn base_branches_text(config: &Config, prefs: &RepoPreferences) -> String {
    match &prefs.conflict_base_branches {
        Some(text) if !parse_base_globs(text).is_empty() => text.clone(),
        _ => patterns_in_force(config, prefs).join("\n"),
    }
}

/// The base branches of a branching workflow as patterns: each name as a local
/// branch and as a branch of any remote.
pub fn workflow_patterns(workflow: &gitpoulpi_core::workflow::Workflow) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for base in &workflow.bases {
        for name in base.all_names() {
            for pattern in [name.to_string(), format!("*/{name}")] {
                if !out.contains(&pattern) {
                    out.push(pattern);
                }
            }
        }
    }
    out
}

/// The text of a list's patterns, for its editor.
pub fn conflict_list_text(config: &Config, index: usize) -> String {
    list_names(config)
        .get(index)
        .and_then(|n| config.conflict_prevention.lists.get(n))
        .map(|l| l.patterns.join("\n"))
        .unwrap_or_default()
}

/// The Conflict prevention page of the repository.
pub fn conflict_rows(cx: &RepoCtx) -> Vec<Row> {
    let prefs = cx.prefs;
    let choice = source_choice(cx.config, prefs);
    let options = source_options(cx.config);
    let index = options.iter().position(|(_, c)| *c == choice).unwrap_or(0);
    let mut rows = vec![
        Row::repo(
            cp::REPO_ENABLE.get(),
            RepoField::ConflictDetection,
            Control::Toggle(prefs.conflict_detection.unwrap_or(true)),
        )
        .live()
        .with_help(&cp::repo_enable_help(cx.repo_label)),
        Row::plain(
            cp::SOURCE.get(),
            Control::Choice {
                options: options.into_iter().map(|(label, _)| label).collect(),
                index,
            },
            Target::RepoPage(RpTarget::BaseSource),
        )
        .with_help(cp::SOURCE_HELP.get()),
    ];
    if choice == SourceChoice::Own {
        rows.push(
            Row::plain(
                cp::BASES.get(),
                Control::Area(base_branches_text(cx.config, prefs)),
                Target::RepoPage(RpTarget::BaseBranches),
            )
            .with_placeholder(cp::BASES_PLACEHOLDER.get())
            .with_help(cp::BASES_HELP.get()),
        );
    } else {
        rows.push(
            Row::plain(
                cp::BASES.get(),
                Control::Info(patterns_in_force(cx.config, prefs).join("  ")),
                Target::None,
            )
            .with_help(cp::FOLLOWS_NOTE.get()),
        );
    }
    rows.push(
        Row::plain(
            cp::SAVE_AS_LIST.get(),
            Control::Text(String::new()),
            Target::RepoPage(RpTarget::SaveAsList),
        )
        .with_help(cp::SAVE_AS_LIST_HELP.get()),
    );
    let nothing_to_reset = prefs.conflict_base_source.is_none()
        && prefs.conflict_base_list.is_none()
        && prefs.conflict_base_branches.is_none();
    let mut reset = Btn::new(
        cp::RESET_REPO.get(),
        Action::RepoPage(RpButton::ConflictResetRepo),
    );
    reset.enabled = !nothing_to_reset;
    let mut buttons = vec![reset];
    if !cx.workflow_patterns.is_empty() {
        buttons.push(Btn::new(
            cp::USE_WORKFLOW.get(),
            Action::RepoPage(RpButton::ConflictUseWorkflow),
        ));
    }
    rows.push(Row::buttons("", buttons).with_help(&format!(
        "{} {}",
        cp::RESET_REPO_HELP.get(),
        cp::USE_WORKFLOW_HELP.get()
    )));
    rows.push(Row::plain(
        cp::EXPLAIN.get(),
        Control::Info(String::new()),
        Target::None,
    ));
    for (pattern, what) in EXAMPLES {
        rows.push(Row::plain(
            pattern,
            Control::Info(what().to_string()),
            Target::None,
        ));
    }
    rows
}

/// The rows after the global switch of the Conflict prevention page: the
/// default list and the named lists.
pub fn conflict_global_rows(config: &Config) -> Vec<Row> {
    let names = list_names(config);
    let default = &config.conflict_prevention.default_list;
    let mut options = vec![cp::BUILT_IN.get().to_string()];
    options.extend(names.iter().cloned());
    let index = names.iter().position(|n| n == default).map_or(0, |i| i + 1);
    let mut rows = vec![Row::plain(
        cp::DEFAULT_LIST.get(),
        Control::Choice { options, index },
        Target::RepoPage(RpTarget::ConflictDefaultList),
    )
    .with_help(cp::DEFAULT_LIST_HELP.get())];
    let mut reset = Btn::new(
        cp::RESET_DEFAULT.get(),
        Action::RepoPage(RpButton::ConflictResetGlobal),
    );
    reset.enabled = !default.is_empty();
    rows.push(Row::buttons("", vec![reset]).with_help(cp::RESET_DEFAULT_HELP.get()));
    rows.push(Row::heading(cp::LISTS_HEADING.get()));
    if names.is_empty() {
        rows.push(Row::plain(
            cp::LISTS_NONE.get(),
            Control::Info(String::new()),
            Target::None,
        ));
    }
    for (i, name) in names.iter().enumerate() {
        let is_default = name == default;
        rows.push(Row::heading(&if is_default {
            cp::list_title_default(name)
        } else {
            name.clone()
        }));
        rows.push(
            Row::plain(
                cp::LIST_NAME.get(),
                Control::Text(name.clone()),
                Target::RepoPage(RpTarget::ConflictListName(i)),
            )
            .with_help(cp::LIST_NAME_HELP.get()),
        );
        let text = config.conflict_prevention.lists[name].patterns.join("\n");
        rows.push(
            Row::plain(
                cp::LIST_PATTERNS.get(),
                Control::Area(text),
                Target::RepoPage(RpTarget::ConflictListPatterns(i)),
            )
            .with_placeholder(cp::BASES_PLACEHOLDER.get())
            .with_help(cp::LIST_PATTERNS_HELP.get()),
        );
        let mut make = Btn::new(
            cp::LIST_MAKE_DEFAULT.get(),
            Action::RepoPage(RpButton::ConflictListDefault(i)),
        );
        make.enabled = !is_default;
        rows.push(Row::buttons(
            "",
            vec![
                make,
                Btn::new(
                    cp::LIST_DELETE.get(),
                    Action::RepoPage(RpButton::ConflictListDelete(i)),
                ),
            ],
        ));
    }
    rows.push(
        Row::plain(
            cp::LIST_NEW.get(),
            Control::Text(String::new()),
            Target::RepoPage(RpTarget::ConflictListNew),
        )
        .with_help(cp::LIST_NEW_HELP.get()),
    );
    rows
}

/// What a conflict-prevention edit asks to be written.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConflictWrite {
    /// The named lists changed: write `[conflict_prevention]` of `config.toml`
    /// (`gitpoulpi_config::set_conflict_prevention_in_file`) and show this
    /// status text.
    pub lists: Option<String>,
    /// The repository's choice changed: write `repo-state.toml`.
    pub repo_state: bool,
}

impl ConflictWrite {
    fn lists(status: String) -> Self {
        Self {
            lists: Some(status),
            repo_state: false,
        }
    }

    fn repo() -> Self {
        Self {
            lists: None,
            repo_state: true,
        }
    }
}

/// A list name typed by the user: trimmed, not empty.
fn clean_list_name(draft: &str) -> Result<String, String> {
    let name = draft.trim().to_string();
    if name.is_empty() {
        return Err(cp::LIST_NAME_EMPTY.get().into());
    }
    Ok(name)
}

/// Creates the list `name`; the name must be free.
fn create_list(config: &mut Config, name: &str, patterns: Vec<String>) -> Result<(), String> {
    if config.conflict_prevention.lists.contains_key(name) {
        return Err(cp::list_exists(name));
    }
    config
        .conflict_prevention
        .lists
        .insert(name.to_string(), BaseList { patterns });
    Ok(())
}

/// Saves the edited Own list (an empty one is stored as "not set"): `true`
/// when `repo-state.toml` is to be written.
pub fn set_base_branches(prefs: &mut RepoPreferences, text: &str) -> bool {
    let lines = parse_base_globs(text);
    let value = (!lines.is_empty()).then(|| lines.join("\n"));
    if value == prefs.conflict_base_branches {
        return false;
    }
    prefs.conflict_base_branches = value;
    true
}

/// Stores the edited patterns of the list at `index`: the status text to show
/// once `[conflict_prevention]` is written, `None` when nothing changed.
pub fn set_conflict_list_patterns(config: &mut Config, index: usize, text: &str) -> Option<String> {
    let name = list_names(config).get(index).cloned()?;
    let patterns = parse_base_globs(text);
    let list = config.conflict_prevention.lists.get_mut(&name)?;
    if list.patterns == patterns {
        return None;
    }
    list.patterns = patterns;
    Some(cp::list_saved(&name))
}

/// The typed text of the rows of these pages. `Err`: refused, the text says
/// why and the field stays open.
pub fn conflict_commit_text(
    config: &mut Config,
    prefs: &mut RepoPreferences,
    target: RpTarget,
    draft: &str,
) -> Result<ConflictWrite, String> {
    match target {
        RpTarget::ConflictListNew => {
            let name = clean_list_name(draft)?;
            create_list(config, &name, ConflictPreventionConfig::built_in())?;
            Ok(ConflictWrite::lists(cp::list_saved(&name)))
        }
        RpTarget::SaveAsList => {
            let name = clean_list_name(draft)?;
            let patterns = patterns_in_force(config, prefs);
            create_list(config, &name, patterns)?;
            prefs.conflict_base_source = Some(BASE_SOURCE_LIST.into());
            prefs.conflict_base_list = Some(name.clone());
            Ok(ConflictWrite {
                lists: Some(cp::list_saved(&name)),
                repo_state: true,
            })
        }
        RpTarget::ConflictListName(index) => {
            let Some(old) = list_names(config).get(index).cloned() else {
                return Ok(ConflictWrite::default());
            };
            let name = clean_list_name(draft)?;
            if name == old {
                return Ok(ConflictWrite::default());
            }
            if config.conflict_prevention.lists.contains_key(&name) {
                return Err(cp::list_exists(&name));
            }
            let section = &mut config.conflict_prevention;
            if let Some(list) = section.lists.remove(&old) {
                section.lists.insert(name.clone(), list);
            }
            if section.default_list == old {
                section.default_list = name.clone();
            }
            // This repository keeps following it; others fall back (the help
            // under the name says so).
            let follows = prefs.conflict_base_list.as_deref() == Some(old.as_str());
            if follows {
                prefs.conflict_base_list = Some(name.clone());
            }
            Ok(ConflictWrite {
                lists: Some(cp::list_saved(&name)),
                repo_state: follows,
            })
        }
        _ => Ok(ConflictWrite::default()),
    }
}

/// A pick of the two choices: the default list, or this repository's source
/// (`next` indexes the row's options).
pub fn conflict_commit_choice(
    config: &mut Config,
    prefs: &mut RepoPreferences,
    target: RpTarget,
    next: usize,
) -> ConflictWrite {
    match target {
        RpTarget::ConflictDefaultList => {
            let name = next
                .checked_sub(1)
                .and_then(|i| list_names(config).get(i).cloned())
                .unwrap_or_default();
            if config.conflict_prevention.default_list == name {
                return ConflictWrite::default();
            }
            config.conflict_prevention.default_list = name.clone();
            ConflictWrite::lists(cp::list_saved(&name))
        }
        RpTarget::BaseSource => {
            let Some((_, choice)) = source_options(config).into_iter().nth(next) else {
                return ConflictWrite::default();
            };
            // Own list starts as a copy of what was in force.
            if choice == SourceChoice::Own {
                let text = base_branches_text(config, prefs);
                prefs.conflict_base_branches = Some(parse_base_globs(&text).join("\n"));
            }
            match choice {
                SourceChoice::Default => {
                    prefs.conflict_base_source = Some(BASE_SOURCE_DEFAULT.into())
                }
                SourceChoice::List(name) => {
                    prefs.conflict_base_source = Some(BASE_SOURCE_LIST.into());
                    prefs.conflict_base_list = Some(name);
                }
                SourceChoice::Own => prefs.conflict_base_source = Some(BASE_SOURCE_OWN.into()),
            }
            ConflictWrite::repo()
        }
        _ => ConflictWrite::default(),
    }
}

/// The conflict-prevention buttons. `workflow_patterns` is
/// [`workflow_patterns`] of the repository's branching workflow.
pub fn conflict_button(
    config: &mut Config,
    prefs: &mut RepoPreferences,
    button: RpButton,
    workflow_patterns: &[String],
) -> ConflictWrite {
    match button {
        RpButton::ConflictResetGlobal => {
            config.conflict_prevention.default_list.clear();
            ConflictWrite::lists(cp::RESET_DEFAULT.get().to_string())
        }
        RpButton::ConflictListDefault(index) => match list_names(config).get(index).cloned() {
            Some(name) => {
                config.conflict_prevention.default_list = name.clone();
                ConflictWrite::lists(cp::list_saved(&name))
            }
            None => ConflictWrite::default(),
        },
        RpButton::ConflictListDelete(index) => {
            let Some(name) = list_names(config).get(index).cloned() else {
                return ConflictWrite::default();
            };
            let section = &mut config.conflict_prevention;
            section.lists.remove(&name);
            if section.default_list == name {
                section.default_list.clear();
            }
            ConflictWrite::lists(cp::list_deleted(&name))
        }
        RpButton::ConflictResetRepo => {
            prefs.conflict_base_source = None;
            prefs.conflict_base_list = None;
            prefs.conflict_base_branches = None;
            ConflictWrite::repo()
        }
        RpButton::ConflictUseWorkflow => {
            if workflow_patterns.is_empty() {
                return ConflictWrite::default();
            }
            prefs.conflict_base_branches = Some(workflow_patterns.join("\n"));
            prefs.conflict_base_source = Some(BASE_SOURCE_OWN.into());
            ConflictWrite::repo()
        }
        _ => ConflictWrite::default(),
    }
}

/// The question before deleting the list at `index` (`None`: no such list).
pub fn list_delete_confirm(
    config: &Config,
    prefs: &RepoPreferences,
    index: usize,
) -> Option<String> {
    let name = list_names(config).get(index).cloned()?;
    let follows = prefs.conflict_base_list.as_deref() == Some(name.as_str())
        && source_choice(config, prefs) == SourceChoice::List(name.clone());
    Some(if follows {
        cp::list_delete_confirm_here(&name)
    } else {
        cp::list_delete_confirm(&name)
    })
}
