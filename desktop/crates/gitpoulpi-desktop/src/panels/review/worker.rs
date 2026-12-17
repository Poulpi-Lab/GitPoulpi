//! The review's reads and writes: plain threads over channels, drained when the hosting notifier wakes
//! the view; nothing here is awaited on the window's thread. Restated from the terminal UI's
//! `review_view::load` (its host half and its calls) and its `CodeSource`: in a repository's window the
//! request's code comes from git (its head and target branch fetched into `refs/gitpoulpi/pr/<n>` by the
//! shared `gitpoulpi_link::review_load::start_git`, then diffed and read by the daemon); without a clone
//! (the Radar) it comes from the host's API, so the diff's line numbers are the host's own.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

use gitpoulpi_core::domain::{
    BlobBody, BlobBytes, BlobContent, BlobSource, DiffTarget, FileDiff, OperationKind,
    MAX_TEXT_BLOB_BYTES,
};
use gitpoulpi_hosting::review::{ApiCommit, ApiFileDiff};
use gitpoulpi_hosting::{
    HostingClient, MetaKind, ReviewComment, ReviewFile, ReviewOutcome, ReviewSubmission,
};
use gitpoulpi_link::hosting_task::{error_text, request_task_failed, ClientFactory};
use gitpoulpi_link::redraw::NotifySend as _;
use gitpoulpi_link::review_model::{GitData, HostData, ReviewTarget};
use gitpoulpi_link::{Reply, Requester};
use serde_json::json;

/// Where the request's code comes from (the terminal UI's `CodeSource`).
#[derive(Clone)]
pub enum Code {
    /// The window's clone: the request's refs are fetched and diffed by git through its daemon.
    Git(Requester),
    /// The host's API: no repository.
    Api,
}

impl Code {
    pub fn is_git(&self) -> bool {
        matches!(self, Self::Git(_))
    }
}

/// What a load brings: the host's half and the diff, file by file (in the host's file order).
#[derive(Debug, Clone)]
pub struct Loaded {
    pub host: HostData,
    pub diffs: Vec<ApiFileDiff>,
    /// Why the request's code could not be read: the host's half still shows, as the terminal UI's review
    /// keeps its host half when the code's half fails (`git_err`).
    pub code_err: Option<String>,
    /// The fetched refs and the request's commits, when the code came from git.
    pub git: Option<GitData>,
}

impl Loaded {
    /// The commit the request's files are read at: the fetched head, else the head the host names.
    pub fn head_at(&self) -> String {
        self.git
            .as_ref()
            .map_or_else(|| self.host.detail.head_sha.clone(), |g| g.head.to_hex())
    }

    /// What the Files diff starts from: the merge base git found, else the base the host names.
    pub fn base_at(&self) -> String {
        self.git.as_ref().map_or_else(
            || self.host.detail.base_sha.clone(),
            |g| g.diff_base.to_hex(),
        )
    }
}

/// A file of the host's list with no code: its path and status only.
pub fn bare_file(f: &ReviewFile) -> FileDiff {
    use gitpoulpi_core::domain::FileStatus as S;
    use gitpoulpi_hosting::FileStatus as H;
    FileDiff {
        path: f.path.clone().into(),
        status: match f.status {
            H::Added => S::Added,
            H::Removed => S::Deleted,
            H::Renamed => S::Renamed,
            H::Modified => S::Modified,
        },
        hunks: Vec::new(),
        renamed_from: f.previous_path.clone().map(Into::into),
        similarity: None,
    }
}

/// A file git diffed, in the shape the API path gives: its counts from its hunks.
fn api_file(diff: FileDiff) -> ApiFileDiff {
    use gitpoulpi_core::domain::LineOrigin as K;
    let (mut additions, mut deletions) = (0, 0);
    for line in diff.hunks.iter().flat_map(|h| h.lines.iter()) {
        match line.origin {
            K::Add => additions += 1,
            K::Delete => deletions += 1,
            _ => {}
        }
    }
    ApiFileDiff {
        previous_path: diff
            .renamed_from
            .as_ref()
            .map(|p| p.to_string_lossy().into_owned()),
        diff,
        additions,
        deletions,
        omitted: None,
    }
}

/// The request's files as git diffed them, in the order of the host's list (the terminal UI lists the
/// host's files and reads each one's diff from git); a file git did not see keeps its path and status.
fn in_host_order(host: &[ReviewFile], mut diffs: Vec<FileDiff>) -> Vec<ApiFileDiff> {
    host.iter()
        .map(|f| {
            let at = diffs
                .iter()
                .position(|d| d.path.to_string_lossy() == f.path.as_str());
            api_file(match at {
                Some(i) => diffs.remove(i),
                None => bare_file(f),
            })
        })
        .collect()
}

/// Waits for one daemon answer. A poll loop on a worker thread, never the window's.
fn wait<T>(reply: Reply<T>, cancel: &AtomicBool) -> Result<T, String> {
    loop {
        if let Some(answer) = reply.take() {
            return answer.map_err(|e| e.to_string());
        }
        if cancel.load(Ordering::Relaxed) {
            return Err(gitpoulpi_i18n::msg::review_view::LOAD_STOPPED
                .get()
                .to_string());
        }
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// What changed in `target`, as the daemon diffs it.
fn git_diff(
    requester: &Requester,
    target: DiffTarget,
    cancel: &AtomicBool,
) -> Result<Vec<FileDiff>, String> {
    wait(
        requester.call::<Vec<FileDiff>>(OperationKind::Diff, json!({ "target": target })),
        cancel,
    )
}

/// The commits of a fetched request, oldest first (the order the host lists them in).
pub fn git_commits(git: &GitData) -> Vec<ApiCommit> {
    git.commits
        .iter()
        .rev()
        .map(|c| ApiCommit {
            sha: c.id.to_hex(),
            parents: c.parents.iter().map(|p| p.to_hex()).collect(),
            author: c.author_name.clone(),
            date: String::new(),
            summary: c.summary.clone(),
        })
        .collect()
}

pub(super) fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// Starts reading the request: details, files, threads, conversation, metadata and the diff. With a clone
/// the code's half (fetch, merge base, commits, diff) runs beside the host's; `cancel` stops it when the
/// view is gone.
pub fn start(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    code: Code,
    cancel: Arc<AtomicBool>,
) -> mpsc::Receiver<Result<Loaded, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = match code {
            Code::Api => runtime().and_then(|rt| rt.block_on(load(&*factory, &target))),
            Code::Git(requester) => load_git(factory, &target, &requester, &cancel),
        };
        if !cancel.load(Ordering::Relaxed) {
            let _ = tx.send_notify(result);
        }
    });
    rx
}

/// The host's half from the host, the code's half from git (the terminal UI's two loads, side by side,
/// both through `gitpoulpi_link::review_load`).
fn load_git(
    factory: Arc<dyn ClientFactory>,
    target: &ReviewTarget,
    requester: &Requester,
    cancel: &Arc<AtomicBool>,
) -> Result<Loaded, String> {
    let git_rx = gitpoulpi_link::review_load::start_git(
        requester.clone(),
        target,
        target.patch_set,
        cancel.clone(),
    );
    let host_rx = gitpoulpi_link::review_load::start_host(factory, target.clone());
    let stopped = || {
        gitpoulpi_i18n::msg::review_view::LOAD_STOPPED
            .get()
            .to_string()
    };
    let host = host_rx.recv().map_err(|_| stopped())??;
    let code = git_rx
        .recv()
        .map_err(|_| stopped())
        .and_then(|g| g)
        .and_then(|git| {
            let diffs = git_diff(
                requester,
                DiffTarget::CommitRange(git.diff_base, git.head),
                cancel,
            )?;
            Ok((git, diffs))
        });
    Ok(match code {
        Ok((git, diffs)) => Loaded {
            diffs: in_host_order(&host.files, diffs),
            host,
            code_err: None,
            git: Some(git),
        },
        Err(why) => Loaded {
            host,
            diffs: Vec::new(),
            code_err: Some(why),
            git: None,
        },
    })
}

async fn load(factory: &dyn ClientFactory, target: &ReviewTarget) -> Result<Loaded, String> {
    let client = factory
        .client(&target.integration, &target.all)
        .map_err(|e| error_text(&e))?;
    let (project, number) = (target.project.as_str(), target.number);
    let patch_set = target.patch_set;
    let (detail, files, threads, conversation, meta, diffs) = tokio::join!(
        client.pull_request_detail_at(project, number, patch_set),
        client.pull_request_files_against(project, number, patch_set, target.compare_patch_set),
        client.pull_request_threads_at(project, number, patch_set),
        client.pull_request_conversation(project, number),
        client.item_meta(project, number, MetaKind::PullRequest),
        client.pull_request_diff(project, number, patch_set, target.compare_patch_set),
    );
    let (diffs, code_err) = match diffs {
        Ok(diffs) => (diffs, None),
        Err(e) => (Vec::new(), Some(error_text(&e))),
    };
    Ok(Loaded {
        host: HostData {
            detail: detail.map_err(|e| error_text(&e))?,
            files: files.map_err(|e| error_text(&e))?,
            threads: threads.map_err(|e| error_text(&e))?,
            conversation: conversation.map_err(|e| error_text(&e))?,
            meta: meta.ok(),
        },
        diffs,
        code_err,
        git: None,
    })
}

/// A call that changes something on the host. None of them is journaled: the host owns the result.
#[derive(Debug, Clone)]
pub enum Call {
    /// A reply to a thread, posted at once.
    Reply {
        thread_id: String,
        body: String,
    },
    Resolve {
        thread_id: String,
        resolved: bool,
    },
    /// The pending review: comments and the verdict, in one go.
    Submit(ReviewSubmission),
    /// A comment of the conversation, posted at once.
    Post {
        body: String,
    },
    /// Merge the change on the server (Gerrit). Not undoable.
    SubmitChange,
    /// Abandon the change on the server (Gerrit). Not undoable.
    AbandonChange,
}

/// What a call did, for the view to apply.
#[derive(Debug, Clone)]
pub enum Done {
    Reply {
        thread_id: String,
        comment: ReviewComment,
    },
    Resolved {
        thread_id: String,
        resolved: bool,
    },
    Submitted(ReviewOutcome),
    Posted,
    ChangeSubmitted,
    ChangeAbandoned,
}

pub fn call(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    call: Call,
) -> mpsc::Receiver<Result<Done, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| rt.block_on(perform(&*factory, &target, call)));
        let _ = tx.send_notify(result);
    });
    rx
}

async fn perform(
    factory: &dyn ClientFactory,
    target: &ReviewTarget,
    call: Call,
) -> Result<Done, String> {
    let client: Box<dyn HostingClient> = factory
        .client(&target.integration, &target.all)
        .map_err(|e| error_text(&e))?;
    let (project, number) = (target.project.as_str(), target.number);
    match call {
        Call::Reply { thread_id, body } => client
            .reply_to_thread(project, number, &thread_id, &body)
            .await
            .map(|comment| Done::Reply { thread_id, comment }),
        Call::Resolve {
            thread_id,
            resolved,
        } => client
            .resolve_thread(project, number, &thread_id, resolved)
            .await
            .map(|()| Done::Resolved {
                thread_id,
                resolved,
            }),
        Call::Submit(review) => client
            .submit_review(project, number, &review)
            .await
            .map(Done::Submitted),
        Call::Post { body } => client
            .post_item_comment(project, &target.item_target().key, &body, false)
            .await
            .map(|_| Done::Posted),
        Call::SubmitChange => client
            .submit_change(project, number)
            .await
            .map(|()| Done::ChangeSubmitted),
        Call::AbandonChange => client
            .abandon_change(project, number, None)
            .await
            .map(|()| Done::ChangeAbandoned),
    }
    .map_err(|e| error_text(&e))
}

/// The request's commits, oldest first (the Commits page lists them newest first). A host that cannot list
/// them still gets the Files page: the answer is then an error the page shows.
pub fn commits(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
) -> mpsc::Receiver<Result<Vec<ApiCommit>, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| {
            rt.block_on(async {
                let client = factory
                    .client(&target.integration, &target.all)
                    .map_err(|e| error_text(&e))?;
                client
                    .pull_request_commits(&target.project, target.number)
                    .await
                    .map_err(|e| error_text(&e))
            })
        });
        let _ = tx.send_notify(result);
    });
    rx
}

/// What a whole-file read brings: where (`at`, `path`) and the lines, or why there are none.
pub type WholeText = (String, String, Result<Vec<String>, String>);

/// One file's text at `at` (the request's head or a commit), for the whole-file layout: the blob at that
/// commit with a clone, else the host's `file_content`, as the terminal UI's `review_source::blob`.
pub fn file_text(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    code: Code,
    at: String,
    path: String,
) -> mpsc::Receiver<WholeText> {
    use gitpoulpi_i18n::msg;
    let (tx, rx) = mpsc::channel();
    if let Code::Git(requester) = code {
        std::thread::spawn(move || {
            let result = git_text(&requester, &at, &path);
            let _ = tx.send_notify((at, path, result));
        });
        return rx;
    }
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| {
            let raw = rt
                .block_on(async {
                    let client = factory
                        .client(&target.integration, &target.all)
                        .map_err(|e| error_text(&e))?;
                    client
                        .file_content(&target.project, &path, Some(&at))
                        .await
                        .map_err(|e| error_text(&e))
                })?
                .ok_or_else(|| msg::review_view::API_FILE_MISSING.get().to_string())?;
            let size = raw.len() as u64;
            if size > MAX_TEXT_BLOB_BYTES {
                return Err(msg::diff_content::too_large(size));
            }
            match BlobContent::from_bytes(&raw) {
                BlobContent::Text { lines, .. } => Ok(lines),
                BlobContent::Binary => Err(msg::diff_content::BINARY.get().to_string()),
                BlobContent::LfsPointer(_) => Err(msg::diff_content::LFS_OBJECT.get().to_string()),
                BlobContent::TooLarge => Err(msg::diff_content::too_large(size)),
            }
        });
        let _ = tx.send_notify((at, path, result));
    });
    rx
}

/// `path` at commit `at` from the clone, as lines.
fn git_text(requester: &Requester, at: &str, path: &str) -> Result<Vec<String>, String> {
    use gitpoulpi_i18n::msg;
    let oid = gitpoulpi_core::domain::Oid::from_hex(at).ok_or_else(|| at.to_string())?;
    let blob = wait(
        requester.call::<gitpoulpi_core::domain::Blob>(
            OperationKind::ReadBlob,
            json!({ "path": path, "source": BlobSource::Commit(oid) }),
        ),
        &AtomicBool::new(false),
    )?;
    match blob.content {
        BlobContent::Text { lines, .. } => Ok(lines),
        BlobContent::Binary => Err(msg::diff_content::BINARY.get().to_string()),
        BlobContent::LfsPointer(_) => Err(msg::diff_content::LFS_OBJECT.get().to_string()),
        BlobContent::TooLarge => Err(msg::diff_content::too_large(blob.size)),
    }
}

/// `path`'s bytes at commit `at` from the clone (the terminal UI's `recode::bytes_of`).
fn git_bytes(requester: &Requester, at: &str, path: &str) -> Result<Option<Vec<u8>>, String> {
    let oid = gitpoulpi_core::domain::Oid::from_hex(at).ok_or_else(|| at.to_string())?;
    let answer = wait(
        requester.call::<BlobBytes>(
            OperationKind::ReadBlobBytes,
            json!({ "path": path, "source": BlobSource::Commit(oid), "max": MAX_TEXT_BLOB_BYTES }),
        ),
        &AtomicBool::new(false),
    )?;
    match answer.body {
        BlobBody::Bytes(raw) => Ok(Some(raw)),
        BlobBody::Lfs {
            object: Some(raw), ..
        } => Ok(Some(raw)),
        BlobBody::TooLarge => Err(gitpoulpi_i18n::msg::diff_view::ENC_TOO_LARGE
            .get()
            .to_string()),
        BlobBody::Lfs { .. } => Err(gitpoulpi_i18n::msg::diff_view::ENC_LFS_MISSING
            .get()
            .to_string()),
    }
}

/// What a read in another encoding brings: where (`at`, `path`), the encoding, and the file's diff and new
/// side read in it, or why it could not be.
pub type RecodedText = (
    String,
    String,
    gitpoulpi_core::textconv::Charset,
    Result<(gitpoulpi_core::domain::FileDiff, Vec<String>), String>,
);

/// One file read again in `charset`: both its sides from the host (`old` at the request's base or the
/// commit's parent, `None` for none; the new side at `at`), decoded and diffed by the code the terminal UI's
/// clone path uses (`gitpoulpi_link::diff_recode::recode`).
#[allow(clippy::too_many_arguments)]
pub fn recoded(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    code: Code,
    old: Option<String>,
    at: String,
    new_wanted: bool,
    path: String,
    charset: gitpoulpi_core::textconv::Charset,
) -> mpsc::Receiver<RecodedText> {
    use gitpoulpi_i18n::msg;
    let (tx, rx) = mpsc::channel();
    if let Code::Git(requester) = code {
        // Both sides from the clone, then the same decoding and diff (the terminal UI's `recode`).
        std::thread::spawn(move || {
            let result = (|| {
                let old_bytes = match &old {
                    Some(rev) => git_bytes(&requester, rev, &path)?,
                    None => None,
                };
                let new_bytes = if new_wanted {
                    git_bytes(&requester, &at, &path)?
                } else {
                    None
                };
                gitpoulpi_link::diff_recode::recode(
                    std::path::Path::new(&path),
                    old_bytes.as_deref(),
                    new_bytes.as_deref(),
                    charset,
                )
            })();
            let _ = tx.send_notify((at, path, charset, result));
        });
        return rx;
    }
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| {
            let (old_bytes, new_bytes) = rt.block_on(async {
                let client = factory
                    .client(&target.integration, &target.all)
                    .map_err(|e| error_text(&e))?;
                let read = |rev: String| {
                    let client = &client;
                    let (project, path) = (target.project.clone(), path.clone());
                    async move {
                        client
                            .file_content(&project, &path, Some(&rev))
                            .await
                            .map_err(|e| error_text(&e))
                    }
                };
                let old = match old {
                    Some(rev) => read(rev).await?,
                    None => None,
                };
                let new = read(at.clone()).await?;
                Ok::<_, String>((old, new))
            })?;
            for side in [&old_bytes, &new_bytes].into_iter().flatten() {
                let size = side.len() as u64;
                if size > MAX_TEXT_BLOB_BYTES {
                    return Err(msg::diff_content::too_large(size));
                }
            }
            gitpoulpi_link::diff_recode::recode(
                std::path::Path::new(&path),
                old_bytes.as_deref(),
                new_bytes.as_deref(),
                charset,
            )
        });
        let _ = tx.send_notify((at, path, charset, result));
    });
    rx
}

/// What one commit of the request changed (against its first parent), with the commit's id.
pub fn commit_diff(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    code: Code,
    sha: String,
) -> mpsc::Receiver<(String, Result<Vec<ApiFileDiff>, String>)> {
    let (tx, rx) = mpsc::channel();
    if let Code::Git(requester) = code {
        std::thread::spawn(move || {
            let result = gitpoulpi_core::domain::Oid::from_hex(&sha)
                .ok_or_else(|| sha.clone())
                .and_then(|oid| {
                    git_diff(
                        &requester,
                        DiffTarget::CommitVsParent(oid),
                        &AtomicBool::new(false),
                    )
                })
                .map(|files| files.into_iter().map(api_file).collect());
            let _ = tx.send_notify((sha, result));
        });
        return rx;
    }
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| {
            rt.block_on(async {
                let client = factory
                    .client(&target.integration, &target.all)
                    .map_err(|e| error_text(&e))?;
                client
                    .commit_diff(&target.project, &sha)
                    .await
                    .map_err(|e| error_text(&e))
            })
        });
        let _ = tx.send_notify((sha, result));
    });
    rx
}
