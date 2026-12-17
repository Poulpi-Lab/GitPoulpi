//! The repository pages of Settings (Git & encoding, Commit, Merge behavior, Commit template, Sparse
//! checkout, LFS, Conflict prevention) for the repository of the active tab: what the pages read, and
//! the rows they build over `gitpoulpi_app::settings::repo`. What is written goes to the repository's
//! own file (`repo-state.toml`), to git's repository config through the daemon, or to `config.toml`.

use std::path::{Path, PathBuf};

use gitpoulpi_app::settings::repo::{self as shared, RepoConfigValues, RepoCtx, TemplateDraft};
use gitpoulpi_app::settings::{Page, Row};
use gitpoulpi_config::Config;
use gitpoulpi_core::domain::{LfsBinary, LfsRepoStatus, SparseState};
use gitpoulpi_i18n::msg;
use gitpoulpi_session::{RepoPreferences, RepoState};

/// The pages of this module, in the Settings order.
pub const PAGES: [Page; 7] = [
    Page::GitAndEncoding,
    Page::SparseCheckout,
    Page::Lfs,
    Page::Commit,
    Page::MergeBehavior,
    Page::CommitTemplate,
    Page::ConflictPrevention,
];

/// What the pages know about the repository of the active tab.
#[derive(Debug, Clone, Default)]
pub struct RepoSnapshot {
    pub root: PathBuf,
    /// The folder name, for the headings.
    pub label: String,
    /// `repo-state.toml` of the repository.
    pub state_path: PathBuf,
    pub prefs: RepoPreferences,
    /// What git reports for its own repository settings (the daemon answers; empty until it does).
    pub repo_config: RepoConfigValues,
    pub remotes: Vec<String>,
    pub sparse: SparseState,
    /// The "Directories to keep" text being edited, `None` while it follows the state.
    pub sparse_draft: Option<String>,
    pub lfs: Option<LfsRepoStatus>,
    pub template: TemplateDraft,
    pub template_external: bool,
    /// What the link is doing for a while (a sparse checkout being applied).
    pub in_flight: Option<String>,
    /// The tuning facts the daemon read (built-in file system monitor, index size): the Git page's file
    /// system monitor and untracked cache rows, and the large-repository hint. `None` until it answers.
    pub tuning: Option<gitpoulpi_core::domain::RepoTuning>,
}

impl RepoSnapshot {
    /// Reads what the files hold; what only the daemon knows comes in later ([`RepoSnapshot::set_remote`]).
    pub fn read(root: &Path) -> Self {
        let state_path = gitpoulpi_link::repo_state_path::repo_state_path(root);
        let prefs = RepoState::load(&state_path)
            .map(|s| s.preferences)
            .unwrap_or_default();
        let label = root
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| root.display().to_string());
        let mut snap = Self {
            root: root.to_path_buf(),
            label,
            state_path,
            prefs,
            ..Self::default()
        };
        snap.follow_template(false);
        snap
    }

    /// Takes the repository's own preferences from the file again.
    pub fn reread_prefs(&mut self) {
        self.prefs = RepoState::load(&self.state_path)
            .map(|s| s.preferences)
            .unwrap_or_default();
    }

    /// Where the template lives now.
    pub fn template_path(&self) -> PathBuf {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
        shared::template_path(
            &self.repo_config,
            &self.root,
            &self.state_path,
            home.as_deref(),
        )
    }

    /// Reads the template file into the draft, unless there are unsaved edits (`force` drops them) or
    /// the same file is already loaded.
    pub fn follow_template(&mut self, force: bool) {
        let path = self.template_path();
        let draft = &self.template;
        if !force && (draft.dirty || (draft.path == path && !draft.path.as_os_str().is_empty())) {
            return;
        }
        let (summary, description) =
            gitpoulpi_session::split_template(&gitpoulpi_session::read_template(&path));
        self.template = TemplateDraft {
            path,
            summary,
            description,
            dirty: false,
        };
        self.template_external =
            shared::template_is_external(&self.repo_config, &self.template.path, &self.state_path);
    }

    /// The daemon's answers came in.
    pub fn set_remote(
        &mut self,
        config: Option<RepoConfigValues>,
        remotes: Option<Vec<String>>,
        sparse: Option<SparseState>,
        lfs: Option<LfsRepoStatus>,
    ) {
        if let Some(config) = config {
            self.repo_config = config;
            self.follow_template(false);
        }
        if let Some(remotes) = remotes {
            self.remotes = remotes;
        }
        if let Some(sparse) = sparse {
            if self.sparse != sparse {
                self.sparse = sparse;
                self.sparse_draft = None;
            }
        }
        if lfs.is_some() {
            self.lfs = lfs;
        }
    }

    /// The "Directories to keep" text.
    pub fn sparse_text(&self) -> String {
        shared::sparse_text(&self.sparse, self.sparse_draft.as_deref())
    }

    /// The `git lfs` program line.
    pub fn lfs_program(&self) -> Option<String> {
        self.lfs.as_ref().map(|s| match &s.binary {
            LfsBinary::Installed { version } => msg::window::lfs_program_installed(version),
            LfsBinary::TooOld { version } => msg::window::lfs_program_too_old(version),
            LfsBinary::Missing => msg::window::LFS_PROGRAM_MISSING.get().to_string(),
        })
    }
}

/// The rows of repository page `page`, `None` when `page` is not one of them.
pub fn rows(page: Page, snap: &RepoSnapshot, config: &Config) -> Option<Vec<Row>> {
    let sparse_text = snap.sparse_text();
    let program = snap.lfs_program();
    let cx = RepoCtx {
        config,
        prefs: &snap.prefs,
        repo_label: &snap.label,
        repo_config: &snap.repo_config,
        remote_names: &snap.remotes,
        lfs_program: program.as_deref(),
        sparse: &snap.sparse,
        sparse_text: &sparse_text,
        lfs: snap.lfs.as_ref(),
        in_flight: snap.in_flight.as_deref(),
        template: &snap.template,
        template_external: snap.template_external,
        summary_typing: None,
        workflow_patterns: &[],
        tuning: snap.tuning.as_ref(),
    };
    Some(match page {
        Page::GitAndEncoding => shared::git_rows(&cx),
        Page::SparseCheckout => shared::sparse_rows(&cx),
        Page::Lfs => shared::lfs_rows(&cx),
        Page::Commit => shared::commit_rows(&cx),
        Page::MergeBehavior => shared::merge_rows(&cx),
        Page::CommitTemplate => shared::template_rows(&cx),
        Page::ConflictPrevention => shared::conflict_rows(&cx),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_repository_page_has_rows() {
        let snap = RepoSnapshot {
            label: "demo".into(),
            ..RepoSnapshot::default()
        };
        let config = Config::default();
        for page in PAGES {
            let rows = rows(page, &snap, &config).unwrap_or_else(|| panic!("{page:?}"));
            assert!(!rows.is_empty(), "{page:?}");
        }
        assert!(rows(Page::General, &snap, &config).is_none());
    }
}
