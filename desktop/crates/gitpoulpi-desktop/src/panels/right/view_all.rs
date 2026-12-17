//! "Files: View All Files" (`a`, `log.view_all_files`, the checkbox under the file list): the commit on show
//! lists its whole tree (`ListTree`, the same read the terminal UI uses) instead of only the files it changed.
//! The changed files keep their rows (status, counts, the diff on a click); the others have none of those and
//! open the File View at that revision. While the listing is on its way, or when it failed, the changed files
//! stay, so the pane never blanks out (an empty list would read as "this commit changed nothing").

use gitpoulpi_i18n::msg;
use std::sync::Arc;

use gitpoulpi_core::domain::{Oid, OperationKind};
use gpui_kit::Context;

use super::{Mode, RightPanel};

impl RightPanel {
    /// The checkbox is on.
    pub fn view_all_on(&self) -> bool {
        self.view_all
    }

    /// The pane shows the commit `oid` (the selection has reached it).
    pub fn shows_commit_at(&self, oid: Oid) -> bool {
        matches!(&self.mode, Mode::Commit(node, _) if node.id == oid)
    }

    /// The pane shows the working changes.
    pub fn is_wip(&self) -> bool {
        matches!(self.mode, Mode::Wip)
    }

    /// The whole tree of the commit on show, once it was listed.
    pub(super) fn tree_on_show(&self) -> Option<Arc<Vec<std::path::PathBuf>>> {
        let Mode::Commit(node, _) = &self.mode else {
            return None;
        };
        match (&self.tree_paths, self.view_all) {
            (Some((at, paths)), true) if *at == node.id => Some(paths.clone()),
            _ => None,
        }
    }

    /// `a`: the whole tree, or the changed files again.
    pub fn toggle_view_all(&mut self, cx: &mut Context<Self>) {
        // The working changes: the whole working tree replaces the two lists (`wip_all`).
        if matches!(self.mode, Mode::Wip) {
            self.view_all = !self.view_all;
            if self.view_all {
                self.load_head_tree(cx);
            }
            return cx.notify();
        }
        let Mode::Commit(node, _) = &self.mode else {
            return self.say(msg::desktop::VIEW_ALL_NEEDS_A_COMMIT.get(), cx);
        };
        let at = node.id;
        self.view_all = !self.view_all;
        if self.view_all {
            self.load_tree(at, cx);
        } else {
            self.tree_paths = None;
        }
        self.rebuild_rows(cx);
    }

    /// Reads the tree of `at` off the render thread; the answer is dropped when another commit is on show.
    pub(super) fn load_tree(&mut self, at: Oid, cx: &mut Context<Self>) {
        let fut = self.backend.call_typed::<Vec<std::path::PathBuf>>(
            OperationKind::ListTree,
            serde_json::json!({ "at": at }),
        );
        cx.spawn(async move |this, cx| {
            let tree = fut.await;
            let _ = this.update(cx, |this, cx| {
                let still = matches!(&this.mode, Mode::Commit(node, _) if node.id == at);
                if !still || !this.view_all {
                    return;
                }
                match tree {
                    Ok(paths) => {
                        this.tree_paths = Some((at, Arc::new(paths)));
                        this.rebuild_rows(cx);
                    }
                    Err(error) => this.say(crate::daemon::host::failure_text(&error), cx),
                }
            });
        })
        .detach();
    }
}
