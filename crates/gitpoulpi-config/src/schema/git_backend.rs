//! The `[git_backend]` part of the config schema: which implementation of
//! `GitBackend` answers each family of operations.
//!
//! ```toml
//! [git_backend]
//! main = "system-git"          # absent: general.default_backend, else libgit2
//!
//! [git_backend.operations]
//! status = "libgit2"           # absent or "inherit": the main backend
//! ```
//!
//! A repository can override both in its `repo-state.toml`
//! (`[preferences.git_backend]`, same shape). The daemon reads the result
//! with every request (`gitpoulpi_daemon::backend`), so a change applies to
//! the next request without a restart.
//!
//! **Room for more kinds.** [`BackendKind`] and [`OperationBackend`] are
//! enums of words, not booleans: a third implementation (git inside WSL on
//! Windows, say) is one more variant and one more word, and every file
//! written today keeps its meaning.
//!
//! **What a choice cannot change.** The families only system git implements
//! ([`OperationFamily::is_locked`]) always go to system git, and libgit2
//! keeps handing the cases it would get wrong to system git (an LFS
//! repository, commit hooks, a path-filtered log...): those correctness
//! fallbacks live in `Git2Backend` and apply whatever is chosen here.

use serde::{Deserialize, Serialize};

use super::DefaultBackend;

config_enum! {
    /// An implementation of `GitBackend`.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum BackendKind {
        /// libgit2, in process: no process per read. Hands what it cannot do
        /// exactly like git to system git.
        #[default]
        #[serde(alias = "git2")]
        Libgit2 => "libgit2",
        /// The installed `git` program.
        #[serde(alias = "system")]
        SystemGit => "system-git",
    }
}

impl From<DefaultBackend> for BackendKind {
    fn from(legacy: DefaultBackend) -> Self {
        match legacy {
            DefaultBackend::Git2 => BackendKind::Libgit2,
            DefaultBackend::System => BackendKind::SystemGit,
        }
    }
}

impl BackendKind {
    /// Runs a git program (rather than a library in process): such a kind can
    /// also do the families only a git program implements
    /// ([`OperationFamily::is_locked`]). A future kind that runs git elsewhere
    /// (git inside WSL on Windows) answers `true` too.
    pub fn is_git_program(self) -> bool {
        match self {
            BackendKind::Libgit2 => false,
            BackendKind::SystemGit => true,
        }
    }

    /// The legacy `general.default_backend` / `--backend` word for this kind.
    pub fn legacy(self) -> DefaultBackend {
        match self {
            BackendKind::Libgit2 => DefaultBackend::Git2,
            BackendKind::SystemGit => DefaultBackend::System,
        }
    }
}

config_enum! {
    /// The choice of one operation family: the main backend, or a kind.
    #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
    pub enum OperationBackend {
        /// Whatever the main backend is.
        #[default]
        Inherit => "inherit",
        #[serde(alias = "git2")]
        Libgit2 => "libgit2",
        #[serde(alias = "system")]
        SystemGit => "system-git",
    }
}

impl OperationBackend {
    /// The kind this choice forces, `None` for [`OperationBackend::Inherit`].
    pub fn forced(self) -> Option<BackendKind> {
        match self {
            OperationBackend::Inherit => None,
            OperationBackend::Libgit2 => Some(BackendKind::Libgit2),
            OperationBackend::SystemGit => Some(BackendKind::SystemGit),
        }
    }
}

/// Declares the families and the `[git_backend.operations]` table in one
/// place: each both-capable family is a field named by its key, so the
/// struct, the dotted keys and the family list cannot disagree.
macro_rules! families {
    (
        both { $( $(#[$bmeta:meta])* $both:ident => $bkey:ident ),+ $(,)? }
        locked { $( $(#[$lmeta:meta])* $locked:ident => $lkey:literal ),+ $(,)? }
    ) => {
        /// A family of `GitBackend` operations, as Settings lists them.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum OperationFamily {
            $( $(#[$bmeta])* $both, )+
            $( $(#[$lmeta])* $locked, )+
        }

        impl OperationFamily {
            /// Every family: the ones both backends implement, then the ones
            /// only system git does, in the Settings order.
            pub const ALL: &'static [OperationFamily] = &[
                $( OperationFamily::$both, )+
                $( OperationFamily::$locked, )+
            ];

            /// The families both backends implement (each a key of
            /// `[git_backend.operations]`).
            pub const BOTH: &'static [OperationFamily] = &[ $( OperationFamily::$both, )+ ];

            /// The families only system git implements.
            pub const LOCKED: &'static [OperationFamily] = &[ $( OperationFamily::$locked, )+ ];

            /// The family's stable id (`status`, `network`).
            pub const fn id(self) -> &'static str {
                match self {
                    $( OperationFamily::$both => stringify!($bkey), )+
                    $( OperationFamily::$locked => $lkey, )+
                }
            }

            /// The dotted config key of a both-capable family
            /// (`git_backend.operations.status`), `None` for a locked one.
            pub const fn config_key(self) -> Option<&'static str> {
                match self {
                    $( OperationFamily::$both => Some(concat!("git_backend.operations.", stringify!($bkey))), )+
                    $( OperationFamily::$locked => None, )+
                }
            }

            /// Only system git implements it: no choice applies.
            pub const fn is_locked(self) -> bool {
                match self {
                    $( OperationFamily::$both => false, )+
                    $( OperationFamily::$locked => true, )+
                }
            }

            /// The family a dotted config key names.
            pub fn from_config_key(key: &str) -> Option<Self> {
                Self::BOTH.iter().copied().find(|f| f.config_key() == Some(key))
            }
        }

        /// `[git_backend.operations]`: one choice per family both backends
        /// implement. Absent keys inherit the main backend.
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(default)]
        pub struct OperationBackends {
            $( pub $bkey: OperationBackend, )+
        }

        impl OperationBackends {
            /// The choice of `family` (`Inherit` for a locked one).
            pub fn get(&self, family: OperationFamily) -> OperationBackend {
                match family {
                    $( OperationFamily::$both => self.$bkey, )+
                    _ => OperationBackend::Inherit,
                }
            }

            /// Sets the choice of a both-capable family; a locked one is
            /// left alone (it has no choice). `false` for a locked family.
            pub fn set(&mut self, family: OperationFamily, choice: OperationBackend) -> bool {
                match family {
                    $( OperationFamily::$both => { self.$bkey = choice; true } )+
                    _ => false,
                }
            }
        }
    };
}

families! {
    both {
        /// `discover`, `init`: no repository yet, so only the global
        /// choices apply.
        Repository => repository,
        /// `status`, `rebase_state`.
        Status => status,
        /// `log`, commit messages and stats, reflog, mailmap names.
        Log => log,
        /// `diff`, `diff_files`, `diff_paths`.
        Diff => diff,
        Blame => blame,
        /// File contents and trees: blobs, tree listings, grep, LFS pointers.
        Files => files,
        /// Branch, tag, remote, stash, worktree and submodule lists, rev
        /// resolution, merge bases, ahead/behind.
        Refs => refs,
        /// Conflict lists and stages, the 3-way document, conflict prediction.
        Conflicts => conflicts,
        /// `stage`, `unstage`, `discard`.
        Stage => stage,
        Commit => commit,
        /// Create, rename, delete, set upstream, fast-forward.
        Branches => branches,
        /// Create, delete, annotate, move.
        Tags => tags,
        Reset => reset,
        /// `reword`, `amend_commit`.
        Reword => reword,
        /// Repository config, SSH command, remote URLs.
        Config => config,
        /// The undo journal's snapshots: ref snapshots, index trees, file
        /// snapshots and hashes.
        Snapshots => snapshots,
    }
    locked {
        /// Fetch, pull, push, clone, remote checks and remote refs.
        Network => "network",
        /// Checkout, a tracking branch checked out, `reset --keep`.
        Checkout => "checkout",
        Merge => "merge",
        Rebase => "rebase",
        CherryPickRevert => "cherry_pick_revert",
        Stash => "stash",
        Worktrees => "worktrees",
        Submodules => "submodules",
        /// History rewrite, split commit, mailmap edits.
        Rewrite => "rewrite",
        Lfs => "lfs",
        /// Patch files, `git am`, hunk discards.
        Patches => "patches",
        FileHistory => "file_history",
        /// Patch-id equivalence (`git cherry`).
        PatchIds => "patch_ids",
        /// Add, rename, remove remotes.
        Remotes => "remotes",
        ConflictResolution => "conflict_resolution",
        SparseCheckout => "sparse_checkout",
        /// Ignore, attribute and line-ending edits, deleting files.
        FileEdits => "file_edits",
        /// Interrupted operations, the index lock, lost commits.
        Recovery => "recovery",
    }
}

/// `[git_backend]` (and a repository's `[preferences.git_backend]`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GitBackendConfig {
    /// Live: the main backend. `None`: `general.default_backend` (the older
    /// key, still read), else libgit2. For a repository, `None` follows the
    /// global one.
    pub main: Option<BackendKind>,
    /// Live: per-family choices.
    pub operations: OperationBackends,
}

impl GitBackendConfig {
    /// Nothing chosen: what a repository that never overrode anything holds.
    pub fn is_empty(&self) -> bool {
        self.main.is_none() && self.operations == OperationBackends::default()
    }
}

/// Which kind answers `family`, from the choices in force.
///
/// Strongest first: a locked family goes to a git program (the main backend
/// when it is one, else system git); then the
/// repository's choice for the family, the repository's main backend, the
/// global choice for the family, and the global main backend
/// (`global_main`, already resolved: [`crate::Config::git_backend_main`] or
/// a `--backend` pin). A repository's main backend wins over a global
/// per-family choice: a repository that needs one backend needs it for
/// everything.
pub fn backend_kind_for(
    family: OperationFamily,
    global_main: BackendKind,
    global: &OperationBackends,
    repo: Option<&GitBackendConfig>,
) -> BackendKind {
    if family.is_locked() {
        // Only a git program can: the main backend when it is one (a future
        // kind such as git in WSL), else system git.
        return repo
            .and_then(|r| r.main)
            .filter(|k| k.is_git_program())
            .or_else(|| Some(global_main).filter(|k| k.is_git_program()))
            .unwrap_or(BackendKind::SystemGit);
    }
    repo.and_then(|r| r.operations.get(family).forced())
        .or_else(|| repo.and_then(|r| r.main))
        .or_else(|| global.get(family).forced())
        .unwrap_or(global_main)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locked_family_follows_a_main_backend_that_runs_a_git_program() {
        assert!(!BackendKind::Libgit2.is_git_program());
        assert!(BackendKind::SystemGit.is_git_program());
        // Whatever runs a git program can do the locked families: today only
        // system git, so a libgit2 main still sends them there.
        let none = OperationBackends::default();
        for main in BackendKind::ALL {
            let want = if main.is_git_program() {
                *main
            } else {
                BackendKind::SystemGit
            };
            assert_eq!(
                backend_kind_for(OperationFamily::Network, *main, &none, None),
                want
            );
        }
    }

    #[test]
    fn every_both_capable_family_has_a_key_and_no_locked_one_does() {
        for family in OperationFamily::ALL {
            assert_eq!(
                family.config_key().is_none(),
                family.is_locked(),
                "{family:?}"
            );
            if let Some(key) = family.config_key() {
                assert_eq!(OperationFamily::from_config_key(key), Some(*family));
                assert!(key.ends_with(family.id()));
            }
        }
        assert_eq!(
            OperationFamily::BOTH.len() + OperationFamily::LOCKED.len(),
            OperationFamily::ALL.len()
        );
    }

    #[test]
    fn a_locked_family_is_system_git_whatever_is_chosen() {
        let mut all_libgit2 = OperationBackends::default();
        for family in OperationFamily::BOTH {
            all_libgit2.set(*family, OperationBackend::Libgit2);
        }
        let repo = GitBackendConfig {
            main: Some(BackendKind::Libgit2),
            operations: all_libgit2,
        };
        for family in OperationFamily::LOCKED {
            assert_eq!(
                backend_kind_for(*family, BackendKind::Libgit2, &all_libgit2, Some(&repo)),
                BackendKind::SystemGit,
                "{family:?}"
            );
            // It has no choice to set either.
            let mut copy = all_libgit2;
            assert!(!copy.set(*family, OperationBackend::Libgit2));
        }
    }

    #[test]
    fn the_strongest_choice_wins() {
        use BackendKind::{Libgit2, SystemGit};
        let f = OperationFamily::Status;
        let none = OperationBackends::default();
        let mut forced_system = OperationBackends::default();
        forced_system.set(f, OperationBackend::SystemGit);
        let mut forced_libgit2 = OperationBackends::default();
        forced_libgit2.set(f, OperationBackend::Libgit2);
        // The global main.
        assert_eq!(backend_kind_for(f, Libgit2, &none, None), Libgit2);
        assert_eq!(backend_kind_for(f, SystemGit, &none, None), SystemGit);
        // A global per-family choice beats the global main.
        assert_eq!(
            backend_kind_for(f, Libgit2, &forced_system, None),
            SystemGit
        );
        // Another family keeps inheriting.
        assert_eq!(
            backend_kind_for(OperationFamily::Diff, Libgit2, &forced_system, None),
            Libgit2
        );
        // The repository's main beats the global per-family choice.
        let repo_main = GitBackendConfig {
            main: Some(Libgit2),
            operations: none,
        };
        assert_eq!(
            backend_kind_for(f, SystemGit, &forced_system, Some(&repo_main)),
            Libgit2
        );
        // The repository's per-family choice beats everything.
        let repo_family = GitBackendConfig {
            main: Some(Libgit2),
            operations: forced_system,
        };
        assert_eq!(
            backend_kind_for(f, Libgit2, &forced_libgit2, Some(&repo_family)),
            SystemGit
        );
        // An empty repository override changes nothing.
        assert_eq!(
            backend_kind_for(
                f,
                Libgit2,
                &forced_system,
                Some(&GitBackendConfig::default())
            ),
            SystemGit
        );
    }

    #[test]
    fn the_words_round_trip_and_the_legacy_words_still_read() {
        #[derive(Deserialize)]
        struct Probe {
            k: BackendKind,
            o: OperationBackend,
        }
        let read = |k: &str, o: &str| {
            toml::from_str::<Probe>(&format!("k = \"{k}\"\no = \"{o}\"")).map(|p| (p.k, p.o))
        };
        assert_eq!(
            read("libgit2", "inherit").unwrap(),
            (BackendKind::Libgit2, OperationBackend::Inherit)
        );
        assert_eq!(
            read("system-git", "system-git").unwrap(),
            (BackendKind::SystemGit, OperationBackend::SystemGit)
        );
        assert_eq!(
            read("git2", "system").unwrap(),
            (BackendKind::Libgit2, OperationBackend::SystemGit)
        );
        assert!(read("mercurial", "inherit").is_err());
        assert!(read("libgit2", "maybe").is_err());
        for kind in BackendKind::ALL {
            assert_eq!(BackendKind::from(kind.legacy()), *kind);
        }
    }

    #[test]
    fn an_unknown_family_key_in_a_newer_file_is_ignored() {
        let parsed: GitBackendConfig =
            toml::from_str("main = \"system-git\"\n[operations]\nstatus = \"libgit2\"\nfuture_family = \"libgit2\"\n")
                .unwrap();
        assert_eq!(parsed.main, Some(BackendKind::SystemGit));
        assert_eq!(parsed.operations.status, OperationBackend::Libgit2);
        assert_eq!(parsed.operations.diff, OperationBackend::Inherit);
        assert!(!parsed.is_empty());
        assert!(GitBackendConfig::default().is_empty());
    }
}
