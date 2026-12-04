//! The Git backend page as data: the main backend, one row per operation
//! family both backends implement (`git_backend.operations.*`), and the
//! families only system git implements, listed grayed with the reason (a row
//! never disappears because it cannot be changed).
//!
//! The choice rows are plain config rows (in the pool, so the palette and
//! the search find them); the buttons, the notes and the locked rows are
//! built here and placed by [`page_rows`] (or a frontend's own splice, the
//! way the terminal UI's `git_backend_fields` does it).

use super::{Action, Btn, Control, PoolCtx, Row, Target};
use gitpoulpi_config::{BackendKind, Config, OperationBackend, OperationFamily};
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

/// The main backend row.
fn main_row(config: &Config) -> Row {
    let main = config.git_backend_main();
    Row::global(
        t::MAIN.get(),
        MAIN_KEY,
        Control::Choice {
            options: BackendKind::ALL.iter().map(|k| k.as_str().into()).collect(),
            index: BackendKind::ALL
                .iter()
                .position(|k| *k == main)
                .unwrap_or(0),
        },
    )
    .with_help(t::MAIN_HELP.get())
}

/// The row of a both-capable family.
fn family_row(config: &Config, family: OperationFamily) -> Option<Row> {
    let key = family.config_key()?;
    let now = config.git_backend.operations.get(family);
    let mut row = Row::global(
        label(family),
        key,
        Control::Choice {
            options: OperationBackend::ALL
                .iter()
                .map(|c| c.as_str().into())
                .collect(),
            index: OperationBackend::ALL
                .iter()
                .position(|c| *c == now)
                .unwrap_or(0),
        },
    );
    if let Some(note) = note(family) {
        row = row.with_help(note);
    }
    Some(row)
}

/// The choice rows (the main backend and every both-capable family), for
/// the pool.
pub fn pool_rows(cx: &PoolCtx) -> Vec<Row> {
    std::iter::once(main_row(cx.config))
        .chain(
            OperationFamily::BOTH
                .iter()
                .filter_map(|f| family_row(cx.config, *f)),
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

/// The heading, its note and one grayed row per family only system git
/// implements, each with its reason.
pub fn locked_rows() -> Vec<Row> {
    let mut rows = vec![
        Row::heading(t::HEADING_LOCKED.get()),
        Row::plain(
            t::LOCKED_INTRO.get(),
            Control::Info(String::new()),
            Target::None,
        ),
    ];
    for family in OperationFamily::LOCKED {
        let mut row = Row::plain(label(*family), Control::Info(String::new()), Target::None)
            .coming(t::LOCKED_VALUE.get());
        if let Some(why) = reason(*family) {
            row = row.with_help(why);
        }
        rows.push(row);
    }
    rows
}

/// The whole page, in order, for a frontend that draws the shared rows as
/// they are.
pub fn page_rows(cx: &PoolCtx) -> Vec<Row> {
    let picked = super::pages::page_rows(super::pages::GIT_BACKEND, cx);
    assemble(picked, cx.config, |r| r.key(), |r| r)
}

/// Places the page's own rows among the picked choice rows: after the main
/// backend its reset button and the commit count, before the first family
/// the note, after the last family the reset-all button, then the locked
/// families. `key_of` names a row's config key, `convert` turns a shared row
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
    picked.extend(locked_rows().into_iter().map(convert));
    picked
}

/// The keys a button clears from `config.toml` (absent = the default).
pub fn reset_keys(button: GbButton) -> Vec<&'static str> {
    match button {
        GbButton::ResetMain => vec![MAIN_KEY, LEGACY_KEY],
        GbButton::ResetAll => OperationFamily::BOTH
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
    let options = vec![
        settings_git::INHERITED.get().to_string(),
        v::COUNT_LIBGIT2.get().to_string(),
        v::COUNT_SYSTEM_GIT.get().to_string(),
    ];
    let index = match prefs.git_backend.main {
        None => 0,
        Some(BackendKind::Libgit2) => 1,
        Some(BackendKind::SystemGit) => 2,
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
        _ => None,
    };
}

#[cfg(test)]
mod tests;
