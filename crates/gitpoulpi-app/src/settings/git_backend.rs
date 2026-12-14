//! The Git backend page as data: the main backend, one row per operation
//! family both backends implement (`git_backend.operations.*`), and the
//! families only system git implements, listed grayed with the reason (a row
//! never disappears because it cannot be changed).
//!
//! The choice rows are plain config rows (in the pool, so the palette and
//! the search find them); the buttons, the notes and the locked rows are
//! built here and placed by [`page_rows`] (or a frontend's own splice, the
//! way the terminal UI's `git_backend_fields` does it).
//!
//! **Git in WSL** (Windows only) is a third choice in every row. It is
//! offered only where it can run: off Windows it is not listed (a config
//! naming it, synced from a Windows machine, still shows it, with the
//! reason); on Windows the WSL distribution row says what the last check
//! found ([`super::Facts::wsl_status`]: the distribution and its git, or why
//! not); the choice is offered once that check found the distribution, and a
//! pick of it while it is unavailable is refused with the reason
//! ([`refusal`]). The check only lists the distributions (`wsl.exe --list`,
//! which does not start the WSL virtual machine): git in the distribution is
//! "not checked yet" until the first git command runs there.

use super::{Action, Btn, Control, PoolCtx, Row, Target};
use gitpoulpi_config::{BackendKind, Config, OperationBackend, OperationFamily};
use gitpoulpi_core::domain::{WslStatus, WslUnavailableReason, GIT_MIN_VERSION};
use gitpoulpi_i18n::msg::settings_backend as t;

/// A button of the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GbButton {
    /// "Reset to default": the main backend back to the built-in one.
    ResetMain,
    /// "Reset all operations": every family back to Inherit.
    ResetAll,
}

/// The main backend's key.
pub const MAIN_KEY: &str = "git_backend.main";
/// The WSL distribution's key.
pub const WSL_DISTRO_KEY: &str = "git_backend.wsl_distro";
/// The older key the main backend replaces (still read).
pub const LEGACY_KEY: &str = "general.default_backend";

/// The label of a family's row.
pub fn label(family: OperationFamily) -> &'static str {
    use OperationFamily as F;
    match family {
        F::Repository => t::OP_REPOSITORY,
        F::Status => t::OP_STATUS,
        F::Log => t::OP_LOG,
        F::Diff => t::OP_DIFF,
        F::Blame => t::OP_BLAME,
        F::Files => t::OP_FILES,
        F::Refs => t::OP_REFS,
        F::Conflicts => t::OP_CONFLICTS,
        F::Stage => t::OP_STAGE,
        F::Commit => t::OP_COMMIT,
        F::Branches => t::OP_BRANCHES,
        F::Tags => t::OP_TAGS,
        F::Reset => t::OP_RESET,
        F::Reword => t::OP_REWORD,
        F::Config => t::OP_CONFIG,
        F::Snapshots => t::OP_SNAPSHOTS,
        F::Network => t::OP_NETWORK,
        F::Checkout => t::OP_CHECKOUT,
        F::Merge => t::OP_MERGE,
        F::Rebase => t::OP_REBASE,
        F::CherryPickRevert => t::OP_CHERRY_PICK_REVERT,
        F::Stash => t::OP_STASH,
        F::Worktrees => t::OP_WORKTREES,
        F::Submodules => t::OP_SUBMODULES,
        F::Rewrite => t::OP_REWRITE,
        F::Lfs => t::OP_LFS,
        F::Patches => t::OP_PATCHES,
        F::FileHistory => t::OP_FILE_HISTORY,
        F::PatchIds => t::OP_PATCH_IDS,
        F::Remotes => t::OP_REMOTES,
        F::ConflictResolution => t::OP_CONFLICT_RESOLUTION,
        F::SparseCheckout => t::OP_SPARSE_CHECKOUT,
        F::FileEdits => t::OP_FILE_EDITS,
        F::Recovery => t::OP_RECOVERY,
    }
    .get()
}

/// The note under a both-capable family's row: the cases libgit2 hands to
/// system git whatever is chosen (`Git2Backend`'s correctness fallbacks),
/// or another limit of the choice. `None` when there is none.
pub fn note(family: OperationFamily) -> Option<&'static str> {
    use OperationFamily as F;
    Some(
        match family {
            F::Repository => t::NOTE_REPOSITORY,
            F::Status => t::NOTE_STATUS,
            F::Log => t::NOTE_LOG,
            F::Diff => t::NOTE_DIFF,
            F::Conflicts => t::NOTE_CONFLICTS,
            F::Stage => t::NOTE_STAGE,
            F::Commit => t::NOTE_COMMIT,
            F::Branches => t::NOTE_BRANCHES,
            F::Reset => t::NOTE_RESET,
            F::Config => t::NOTE_CONFIG,
            F::Snapshots => t::NOTE_SNAPSHOTS,
            _ => return None,
        }
        .get(),
    )
}

/// Why a locked family only uses system git. `None` for a both-capable one.
pub fn reason(family: OperationFamily) -> Option<&'static str> {
    use OperationFamily as F;
    Some(
        match family {
            F::Network => t::WHY_NETWORK,
            F::Checkout => t::WHY_CHECKOUT,
            F::Merge => t::WHY_MERGE,
            F::Rebase => t::WHY_REBASE,
            F::CherryPickRevert => t::WHY_CHERRY_PICK_REVERT,
            F::Stash => t::WHY_STASH,
            F::Worktrees => t::WHY_WORKTREES,
            F::Submodules => t::WHY_SUBMODULES,
            F::Rewrite => t::WHY_REWRITE,
            F::Lfs => t::WHY_LFS,
            F::Patches => t::WHY_PATCHES,
            F::FileHistory => t::WHY_FILE_HISTORY,
            F::PatchIds => t::WHY_PATCH_IDS,
            F::Remotes => t::WHY_REMOTES,
            F::ConflictResolution => t::WHY_CONFLICT_RESOLUTION,
            F::SparseCheckout => t::WHY_SPARSE_CHECKOUT,
            F::FileEdits => t::WHY_FILE_EDITS,
            F::Recovery => t::WHY_RECOVERY,
            _ => return None,
        }
        .get(),
    )
}

/// The text of why git in WSL cannot be used, in the interface language.
pub fn wsl_reason(reason: &WslUnavailableReason) -> String {
    let (major, minor) = GIT_MIN_VERSION;
    match reason {
        WslUnavailableReason::NotWindows => t::WSL_NOT_WINDOWS.get().to_string(),
        WslUnavailableReason::NotInstalled => t::WSL_NOT_INSTALLED.get().to_string(),
        WslUnavailableReason::NoDistribution => t::WSL_NO_DISTRIBUTION.get().to_string(),
        WslUnavailableReason::DistributionMissing { name } => t::wsl_distribution_missing(name),
        WslUnavailableReason::GitMissing { distro } => t::wsl_git_missing(distro),
        WslUnavailableReason::GitTooOld { distro, version } => {
            t::wsl_git_too_old(distro, version, format!("{major}.{minor}"))
        }
        WslUnavailableReason::HelperNotBuilt => t::WSL_HELPER_NOT_BUILT.get().to_string(),
        WslUnavailableReason::PathUnreachable { path } => t::wsl_path_unreachable(path),
        WslUnavailableReason::Broken { detail } => t::wsl_broken(detail),
    }
}

/// Whether git in WSL is offered as a choice: on Windows, once a check found
/// the distribution (not while the first check runs: a pick must not race
/// it). Its git is checked by the first git command run there.
fn wsl_offered(status: Option<&WslStatus>) -> bool {
    BackendKind::Wsl.unsupported_here().is_none() && status.is_some_and(WslStatus::is_usable)
}

/// Why picking `value` for one of this page's keys is refused (`None`: it
/// is not): git in WSL while it is unavailable here.
pub fn refusal(key: &str, value: &str, status: Option<&WslStatus>) -> Option<String> {
    if key == WSL_DISTRO_KEY || value != BackendKind::Wsl.as_str() {
        return None;
    }
    match status {
        Some(WslStatus::Unavailable(reason)) => Some(t::wsl_unavailable(wsl_reason(reason))),
        _ if BackendKind::Wsl.unsupported_here().is_some() => Some(t::wsl_unavailable(wsl_reason(
            &WslUnavailableReason::NotWindows,
        ))),
        _ => None,
    }
}

/// The main backend row.
fn main_row(config: &Config, status: Option<&WslStatus>) -> Row {
    let main = config.git_backend_main();
    let kinds: Vec<BackendKind> = BackendKind::ALL
        .iter()
        .copied()
        .filter(|k| *k != BackendKind::Wsl || wsl_offered(status) || *k == main)
        .collect();
    Row::global(
        t::MAIN.get(),
        MAIN_KEY,
        Control::Choice {
            options: kinds.iter().map(|k| k.as_str().into()).collect(),
            index: kinds.iter().position(|k| *k == main).unwrap_or(0),
        },
    )
    .with_help(t::MAIN_HELP.get())
}

/// The row of a family: a both-capable one chooses between every backend, one only a git program does
/// between system git and git in WSL (libgit2 is never offered for it).
fn family_row(config: &Config, family: OperationFamily, status: Option<&WslStatus>) -> Option<Row> {
    let key = family.config_key()?;
    let now = config.git_backend.operations.get(family);
    let choices: Vec<OperationBackend> = OperationBackend::ALL
        .iter()
        .copied()
        .filter(|c| !(family.is_locked() && *c == OperationBackend::Libgit2))
        .filter(|c| *c != OperationBackend::Wsl || wsl_offered(status) || *c == now)
        .collect();
    let mut row = Row::global(
        label(family),
        key,
        Control::Choice {
            options: choices.iter().map(|c| c.as_str().into()).collect(),
            index: choices.iter().position(|c| *c == now).unwrap_or(0),
        },
    );
    if let Some(note) = note(family).or_else(|| reason(family)) {
        row = row.with_help(note);
    }
    Some(row)
}

/// The WSL distribution row (Windows, or a config that names git in WSL):
/// the setting, with what the last check found under it, and a warning when
/// the index operations are split between git in WSL and Windows.
fn wsl_row(config: &Config, status: Option<&WslStatus>) -> Option<Row> {
    let uses = config.git_backend.uses_wsl() || config.git_backend_main() == BackendKind::Wsl;
    if BackendKind::Wsl.unsupported_here().is_some()
        && !uses
        && config.git_backend.wsl_distro.is_empty()
    {
        return None;
    }
    let found = match status {
        Some(WslStatus::Ready {
            distro,
            git_version,
        }) => t::wsl_ready(distro, git_version),
        Some(WslStatus::Found { distro }) => t::wsl_found(distro),
        Some(WslStatus::Unavailable(reason)) => t::wsl_unavailable(wsl_reason(reason)),
        None => t::WSL_CHECKING.get().to_string(),
    };
    let mut row = Row::global(
        t::WSL_DISTRO.get(),
        WSL_DISTRO_KEY,
        Control::Text(config.git_backend.wsl_distro.clone()),
    )
    .with_help(&format!(
        "{found}
{}",
        t::WSL_DISTRO_HELP.get()
    ));
    if let (true, Some(WslStatus::Unavailable(reason))) = (uses, status) {
        row.warning = Some(t::wsl_unavailable(wsl_reason(reason)));
    } else if gitpoulpi_config::mixes_wsl(
        config.git_backend_main(),
        &config.git_backend.operations,
        None,
    ) {
        row.warning = Some(t::WSL_MIXED.get().to_string());
    }
    Some(row)
}

/// The choice rows (the main backend, the WSL distribution, every family), for the pool.
pub fn pool_rows(cx: &PoolCtx) -> Vec<Row> {
    let status = cx.facts.wsl_status(&cx.config.git_backend.wsl_distro);
    let status = status.as_ref();
    std::iter::once(main_row(cx.config, status))
        .chain(wsl_row(cx.config, status))
        .chain(
            OperationFamily::ALL
                .iter()
                .filter_map(|f| family_row(cx.config, *f, status)),
        )
        .collect()
}

/// Whether anything is set that "Reset to default" would clear.
fn main_is_set(config: &Config) -> bool {
    config.git_backend.main.is_some() || config.general.default_backend != Default::default()
}

/// The rows after the main backend: its reset button and the total commit
/// count, which `log.commit_count` chooses on the Log & graph page.
pub fn main_extras(config: &Config) -> Vec<Row> {
    let mut reset = Btn::new(t::RESET_MAIN.get(), Action::GitBackend(GbButton::ResetMain));
    reset.enabled = main_is_set(config);
    let method = super::choice_labels::label("log.commit_count", config.log.commit_count.as_str());
    vec![
        Row::buttons("", vec![reset]).with_help(t::RESET_MAIN_HELP.get()),
        Row::plain(
            t::COMMIT_COUNT.get(),
            Control::Info(t::commit_count_value(method)),
            Target::None,
        ),
    ]
}

/// The note above the both-capable rows.
pub fn both_intro() -> Row {
    Row::plain(
        t::BOTH_INTRO.get(),
        Control::Info(String::new()),
        Target::None,
    )
}

/// The reset-all button, after the last family row.
pub fn operations_extras(config: &Config) -> Vec<Row> {
    let mut reset = Btn::new(t::RESET_ALL.get(), Action::GitBackend(GbButton::ResetAll));
    reset.enabled = config.git_backend.operations != Default::default();
    vec![Row::buttons("", vec![reset]).with_help(t::RESET_ALL_HELP.get())]
}

/// The note under the heading of the families only a git program does.
pub fn locked_intro() -> Row {
    Row::plain(
        t::LOCKED_INTRO.get(),
        Control::Info(String::new()),
        Target::None,
    )
}

/// The whole page, in order, for a frontend that draws the shared rows as
/// they are.
pub fn page_rows(cx: &PoolCtx) -> Vec<Row> {
    let picked = super::pages::page_rows(super::pages::GIT_BACKEND, cx);
    assemble(picked, cx.config, |r| r.key(), |r| r)
}

/// Places the page's own rows among the picked choice rows: after the main
/// backend its reset button and the commit count, before the first family
/// the note, after the last both-capable family the reset-all button, before the first
/// family only a git program does its note. `key_of` names a row's config key, `convert` turns a shared row
/// into the frontend's own.
pub fn assemble<R>(
    mut picked: Vec<R>,
    config: &Config,
    key_of: impl Fn(&R) -> Option<&'static str>,
    convert: impl Fn(Row) -> R,
) -> Vec<R> {
    let at = |rows: &[R], key: &str| rows.iter().position(|r| key_of(r) == Some(key));
    if let Some(i) = at(&picked, MAIN_KEY) {
        let extras: Vec<R> = main_extras(config).into_iter().map(&convert).collect();
        picked.splice(i + 1..i + 1, extras);
    }
    let first = OperationFamily::BOTH
        .iter()
        .filter_map(|f| f.config_key())
        .find_map(|k| at(&picked, k));
    if let Some(i) = first {
        picked.insert(i, convert(both_intro()));
    }
    let last = OperationFamily::BOTH
        .iter()
        .filter_map(|f| f.config_key())
        .filter_map(|k| at(&picked, k))
        .max();
    if let Some(i) = last {
        let extras: Vec<R> = operations_extras(config)
            .into_iter()
            .map(&convert)
            .collect();
        picked.splice(i + 1..i + 1, extras);
    }
    let first_locked = OperationFamily::LOCKED
        .iter()
        .filter_map(|f| f.config_key())
        .find_map(|k| at(&picked, k));
    if let Some(i) = first_locked {
        picked.insert(i, convert(locked_intro()));
    }
    picked
}

/// The keys a button clears from `config.toml` (absent = the default).
pub fn reset_keys(button: GbButton) -> Vec<&'static str> {
    match button {
        GbButton::ResetMain => vec![MAIN_KEY, LEGACY_KEY],
        GbButton::ResetAll => OperationFamily::ALL
            .iter()
            .filter_map(|f| f.config_key())
            .collect(),
    }
}

/// Whether picking `value` for `key` means "remove the key" (Inherit is the
/// default and is never written).
pub fn clears(key: &str, value: &str) -> bool {
    key.starts_with("git_backend.operations.") && value == OperationBackend::Inherit.as_str()
}

/// What a frontend writes when the user picks `value` for one of this page's
/// keys, as `(key, value)` pairs where `None` removes the key: the main
/// backend is written and the older `general.default_backend` removed (the
/// new key is the one in force); a family's Inherit removes its key (the
/// default is never written). `None`: not a key of this page.
pub fn write_plan(key: &str, value: &str) -> Option<Vec<(&'static str, Option<String>)>> {
    if key == WSL_DISTRO_KEY {
        let value = value.trim();
        return Some(vec![(
            WSL_DISTRO_KEY,
            (!value.is_empty()).then(|| value.to_string()),
        )]);
    }
    if key == MAIN_KEY {
        return Some(vec![
            (MAIN_KEY, Some(value.to_string())),
            (LEGACY_KEY, None),
        ]);
    }
    let family = OperationFamily::from_config_key(key)?;
    let key = family.config_key()?;
    Some(vec![(
        key,
        (!clears(key, value)).then(|| value.to_string()),
    )])
}

/// The per-repository row of the Git & encoding page: this repository's
/// own main backend, "(inherited)" first.
pub fn repo_row(prefs: &gitpoulpi_session::RepoPreferences) -> Row {
    use gitpoulpi_i18n::msg::{settings_git, settings_value as v};
    let mut options = vec![
        settings_git::INHERITED.get().to_string(),
        v::COUNT_LIBGIT2.get().to_string(),
        v::COUNT_SYSTEM_GIT.get().to_string(),
    ];
    // Git in WSL where it can run, or when this repository already chose it.
    if BackendKind::Wsl.unsupported_here().is_none()
        || prefs.git_backend.main == Some(BackendKind::Wsl)
    {
        options.push(v::BACKEND_WSL.get().to_string());
    }
    let index = match prefs.git_backend.main {
        None => 0,
        Some(BackendKind::Libgit2) => 1,
        Some(BackendKind::SystemGit) => 2,
        Some(BackendKind::Wsl) => 3,
    };
    Row::repo(
        settings_git::DEFAULT_BACKEND.get(),
        super::repo::RepoField::GitBackend,
        Control::Choice { options, index },
    )
    .live()
    .with_help(t::REPO_BACKEND_HELP.get())
}

/// Applies the pick `index` of [`repo_row`] to `prefs` (0 is "(inherited)").
pub fn set_repo_choice(prefs: &mut gitpoulpi_session::RepoPreferences, index: usize) {
    prefs.git_backend.main = match index {
        1 => Some(BackendKind::Libgit2),
        2 => Some(BackendKind::SystemGit),
        3 => Some(BackendKind::Wsl),
        _ => None,
    };
}

#[cfg(test)]
mod tests;
