//! What a ref command acts on: one row of the Refs sidebar or one ref pill of the Log, as plain data, and
//! the facts about the current selection the palette's availability rules read.

use gitpoulpi_app::refs_tree::RefRowKind;

/// A ref (or stash) a command acts on. The names are the sidebar's own: a local branch or tag by its
/// name, a remote branch as `remote/name`, a stash by its number.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RefTarget {
    Local(String),
    Remote(String),
    Tag(String),
    Stash(u32),
    /// A row of the WORKTREES section, by its folder.
    Worktree(String),
    /// A row of the SUBMODULES section, by its repository-relative path.
    Submodule(String),
    /// A remote itself (the REMOTE section's folder of that name), not one of its branches.
    RemoteNode(String),
    /// A file of the working-changes lists or of a commit's file list.
    File(String, FileSide),
    /// A row of the commit's changed files or a folder row of a file list, with everything its menu acts on.
    Pane(crate::pane_menu::PaneTarget),
}

/// Where a file row of [`RefTarget::File`] is listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileSide {
    Unstaged,
    Staged,
    /// A commit's changed files.
    Commit,
}

impl RefTarget {
    /// Whether `self` and `other` name the same row: equal, or two spellings of one worktree folder
    /// ([`same_folder_text`]).
    pub fn same_as(&self, other: &RefTarget) -> bool {
        match (self, other) {
            (RefTarget::Worktree(a), RefTarget::Worktree(b)) => same_folder_text(a, b),
            _ => self == other,
        }
    }

    /// The kind of ref, `None` for a stash.
    pub fn kind(&self) -> Option<RefRowKind> {
        match self {
            RefTarget::Local(_) => Some(RefRowKind::Local),
            RefTarget::Remote(_) => Some(RefRowKind::Remote),
            RefTarget::Tag(_) => Some(RefRowKind::Tag),
            _ => None,
        }
    }

    /// The name as shown: the ref's, or `stash@{n}`.
    pub fn name(&self) -> String {
        match self {
            RefTarget::Local(n)
            | RefTarget::Remote(n)
            | RefTarget::Tag(n)
            | RefTarget::Worktree(n)
            | RefTarget::Submodule(n)
            | RefTarget::RemoteNode(n)
            | RefTarget::File(n, _) => n.clone(),
            RefTarget::Stash(id) => crate::strings::stash_name(*id),
            RefTarget::Pane(target) => crate::pane_menu::caption(target),
        }
    }

    pub fn of_kind(kind: RefRowKind, name: &str) -> RefTarget {
        match kind {
            RefRowKind::Local => RefTarget::Local(name.to_string()),
            RefRowKind::Remote => RefTarget::Remote(name.to_string()),
            RefRowKind::Tag => RefTarget::Tag(name.to_string()),
        }
    }
}

/// What is selected in the Refs sidebar, for the palette's availability rules.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SelectionFacts {
    pub local_branch: bool,
    pub remote_branch: bool,
    pub tag: bool,
    pub stash: bool,
    pub folder: bool,
    pub tag_unpushed: bool,
    pub tag_remote_only: bool,
    pub tag_differs: bool,
    /// The repository has at least one stash.
    pub has_stash: bool,
    /// The repository has at least one remote.
    pub has_remotes: bool,
    /// A linked worktree's row, or a submodule's row, is selected.
    pub worktree: bool,
    pub submodule: bool,
    /// The repository has submodules.
    pub has_submodules: bool,
    /// Some ref is soloed, some is hidden from the graph, the name filter is set.
    pub soloing: bool,
    pub hidden_refs: bool,
    pub filtered: bool,
}

/// Whether two folder paths, as text, name the same folder, without touching the disk: equal, or on
/// Windows equal up to the separator, the letter case and a trailing separator. git lists worktrees as
/// `D:/src/wt` while a path from the file system, a command line or an agent reads `D:\src\wt`.
pub fn same_folder_text(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    if !cfg!(windows) {
        return false;
    }
    let plain = |s: &str| {
        s.replace('\\', "/")
            .trim_end_matches('/')
            .to_ascii_lowercase()
    };
    plain(a) == plain(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_the_sidebars_spelling() {
        assert_eq!(RefTarget::Local("main".into()).name(), "main");
        assert_eq!(RefTarget::Stash(2).name(), "stash@{2}");
        assert_eq!(RefTarget::Stash(0).kind(), None);
        assert_eq!(
            RefTarget::of_kind(RefRowKind::Remote, "origin/x"),
            RefTarget::Remote("origin/x".into())
        );
    }

    #[test]
    fn a_worktree_folder_matches_its_other_spelling_on_windows_only() {
        let git = RefTarget::Worktree("D:/src/wt".into());
        let native = RefTarget::Worktree("d:\\src\\wt\\".into());
        assert!(git.same_as(&git.clone()));
        assert_eq!(git.same_as(&native), cfg!(windows));
        assert!(!git.same_as(&RefTarget::Worktree("D:/src/other".into())));
        assert!(!git.same_as(&RefTarget::Local("D:/src/wt".into())));
    }
}
