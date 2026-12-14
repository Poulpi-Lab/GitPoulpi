//! Typed reads and diffs on top of [`Backend::call`].

use std::future::Future;

use gitpoulpi_core::domain::{
    Blob, BlobContent, BlobSource, DiffTarget, FileDiff, FileStatus, Oid, OperationKind, Ref,
    Stash, Submodule, WorkingTree, Worktree,
};

use super::{Answer, Backend};

type Fut<T> = std::pin::Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'static>>;

/// How many untracked files get an all-added diff at once (the link's own cap): a fresh
/// `node_modules` must not turn one diff into thousands of reads.
const MAX_UNTRACKED_DIFFS: usize = 50;

impl Backend {
    /// The commit HEAD points at; an error on a repository without commits.
    pub fn head(&self) -> Fut<Oid> {
        Box::pin(self.call(OperationKind::Resolve, serde_json::json!({ "rev": "HEAD" })))
    }

    pub fn refs(&self) -> Fut<Vec<Ref>> {
        Box::pin(self.call(OperationKind::Refs, serde_json::json!({})))
    }

    pub fn stashes(&self) -> Fut<Vec<Stash>> {
        Box::pin(self.call(OperationKind::Stashes, serde_json::json!({})))
    }

    pub fn submodules(&self) -> Fut<Vec<Submodule>> {
        Box::pin(self.call(OperationKind::Submodules, serde_json::json!({})))
    }

    pub fn worktrees(&self) -> Fut<Vec<Worktree>> {
        Box::pin(self.call(OperationKind::Worktrees, serde_json::json!({})))
    }

    pub fn status(&self) -> Fut<WorkingTree> {
        Box::pin(self.call(OperationKind::Status, serde_json::json!({})))
    }

    /// Working tree diff: staged (index against HEAD) or unstaged (working tree against index). The
    /// daemon's unstaged diff does not carry untracked files; as the terminal UI's link does, each
    /// untracked text file comes as all added and a new picture as a hunk-less add.
    pub fn working_diff(&self, staged: bool) -> Fut<Vec<FileDiff>> {
        let read = self.working_diff_read(staged);
        match super::file_history::gate::take_working_hold(|| self.repo_root()) {
            Some(token) => Box::pin(async move {
                let files = read.await;
                super::file_history::gate::Held(token).await;
                files
            }),
            None => read,
        }
    }

    fn working_diff_read(&self, staged: bool) -> Fut<Vec<FileDiff>> {
        let target = if staged {
            DiffTarget::IndexVsHead
        } else {
            DiffTarget::WorkingTreeVsIndex
        };
        let diff = self.call(OperationKind::Diff, serde_json::json!({ "target": target }));
        if staged {
            return Box::pin(diff);
        }
        let status = self.call::<WorkingTree>(OperationKind::Status, serde_json::json!({}));
        let (requester, notifier) = (self.requester(), self.notifier.clone());
        Box::pin(async move {
            let mut files: Vec<FileDiff> = diff.await?;
            let Ok(status) = status.await else {
                return Ok(files);
            };
            let untracked: Vec<_> = status
                .files
                .iter()
                .filter(|e| e.index.is_none() && e.worktree == Some(FileStatus::Untracked))
                .filter(|e| !files.iter().any(|f| f.path == e.path))
                .take(MAX_UNTRACKED_DIFFS)
                .map(|e| e.path.clone())
                .collect();
            for path in untracked {
                let read = Answer {
                    reply: requester.call::<Blob>(
                        OperationKind::ReadBlob,
                        serde_json::json!({ "path": path, "source": BlobSource::WorkingTree }),
                    ),
                    notifier: notifier.clone(),
                };
                let Ok(blob) = read.await else { continue };
                match &blob.content {
                    BlobContent::Text { lines, .. } => {
                        files.push(gitpoulpi_link::wip_view::all_added_diff(path, lines));
                    }
                    BlobContent::Binary if blob.image.is_some() => files.push(FileDiff {
                        renamed_from: None,
                        similarity: None,
                        path,
                        status: FileStatus::Added,
                        hunks: Vec::new(),
                    }),
                    _ => {}
                }
            }
            Ok(files)
        })
    }

    pub fn commit_diff(&self, oid: Oid) -> Fut<Vec<FileDiff>> {
        let target = DiffTarget::CommitVsParent(oid);
        Box::pin(self.call(OperationKind::Diff, serde_json::json!({ "target": target })))
    }
}
