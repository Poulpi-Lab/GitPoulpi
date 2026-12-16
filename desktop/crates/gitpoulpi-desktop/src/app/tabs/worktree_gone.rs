//! A removed worktree takes its tabs with it (the terminal UI's `close_stale_worktree_tabs`), whoever removed
//! it: this window (from the worktree's own tab or another one), the command line or an agent through the
//! daemon, or a hand deleting the folder. Every tab on it closes; when one of them was on screen, the
//! repository's tab (its main worktree's) is shown, opened again if it was closed.
//!
//! The shell learns which folders are linked worktrees, and of which repository, from the WORKTREES lists
//! the tabs' Refs panes read. A listed worktree whose folder is no longer a checkout (no `.git` left) is
//! gone; the check runs at each list a tab reads and at the end of a removal this window sent.

use std::path::{Path, PathBuf};

use gitpoulpi_core::domain::Worktree;
use gitpoulpi_session::same_repo_path;
use gpui_kit::{App, Context, Window};

use super::Shell;

/// A linked worktree some tab listed, and the folder of its repository's main worktree.
#[derive(Debug, Clone)]
pub(crate) struct Known {
    path: PathBuf,
    main: PathBuf,
}

/// The folder is still a checkout (the worktree's `.git` file is there).
fn is_checkout(path: &Path) -> bool {
    path.join(".git").exists()
}

/// A tab's Refs pane read `listed` (its repository's worktrees): [`Shell::note_worktrees`], once the current
/// update is over (the pane's tab may be one that closes).
pub fn note_worktrees(listed: Vec<Worktree>, cx: &mut App) {
    let Some(shell) = super::shell_of(cx) else {
        return;
    };
    let window = shell.read(cx).window;
    cx.defer(move |cx| {
        let _ = window.update(cx, move |_, window, cx| {
            shell.update(cx, |s, cx| s.note_worktrees(&listed, window, cx));
        });
    });
}

impl Shell {
    /// A tab's Refs pane read the worktrees of its repository: the linked ones are remembered, and the tabs
    /// of those that are gone close.
    pub(crate) fn note_worktrees(
        &mut self,
        listed: &[Worktree],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(main) = listed.iter().find(|w| w.is_main) {
            for w in listed.iter().filter(|w| !w.is_main) {
                if !self
                    .known_worktrees
                    .iter()
                    .any(|k| same_repo_path(&k.path, &w.path))
                {
                    self.known_worktrees.push(Known {
                        path: w.path.clone(),
                        main: main.path.clone(),
                    });
                }
            }
        }
        self.close_gone_worktrees(window, cx);
    }

    /// Closes the tabs of every remembered worktree whose folder is no longer a checkout. A gone worktree is
    /// forgotten: a new one made at the same place is learnt again from the next list.
    pub(crate) fn close_gone_worktrees(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let gone: Vec<Known> = self
            .known_worktrees
            .iter()
            .filter(|k| !is_checkout(&k.path))
            .cloned()
            .collect();
        if gone.is_empty() {
            return;
        }
        self.known_worktrees.retain(|k| is_checkout(&k.path));
        for k in gone {
            self.close_worktree_tabs(&k.path, &k.main, window, cx);
        }
    }

    /// The worktree at `path` was removed: every tab on it closes without a question, and when one was on
    /// screen the tab of `main` (the repository's main worktree) is shown, opened if it was closed.
    pub(crate) fn close_worktree_tabs(
        &mut self,
        path: &Path,
        main: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.known_worktrees
            .retain(|k| !same_repo_path(&k.path, path));
        let on = |s: &Shell| -> Vec<usize> {
            s.tabs
                .iter()
                .enumerate()
                .filter(|(_, t)| same_repo_path(&t.path, path))
                .map(|(i, _)| i)
                .collect()
        };
        let indices = on(self);
        if indices.is_empty() {
            return;
        }
        let shown = self.active.index().is_some_and(|i| indices.contains(&i));
        if shown && !same_repo_path(main, path) && is_checkout(main) {
            // The repository's tab first, so closing the worktree's does not show the tab beside it.
            self.open_path(main, window, cx);
        }
        let indices = on(self);
        if !indices.is_empty() {
            self.close_quietly(indices, window, cx);
        }
    }
}
