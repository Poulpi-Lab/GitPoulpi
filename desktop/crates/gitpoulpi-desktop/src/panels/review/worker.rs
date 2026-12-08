//! The review's reads and writes: plain threads over channels, drained when the hosting notifier wakes
//! the view; nothing here is awaited on the window's thread. Restated from the terminal UI's
//! `review_view::load` (its host half and its calls); the code of the request comes from the host's API
//! (the terminal UI's no-clone path), so the diff's line numbers are the host's own and no repository is
//! needed.

use std::sync::{mpsc, Arc};

use gitpoulpi_hosting::review::{ApiCommit, ApiFileDiff};
use gitpoulpi_hosting::{HostingClient, MetaKind, ReviewComment, ReviewOutcome, ReviewSubmission};
use gitpoulpi_link::hosting_task::{error_text, request_task_failed, ClientFactory};
use gitpoulpi_link::redraw::NotifySend as _;
use gitpoulpi_link::review_model::{HostData, ReviewTarget};

/// What a load brings: the host's half and the diff, file by file.
#[derive(Debug, Clone)]
pub struct Loaded {
    pub host: HostData,
    pub diffs: Vec<ApiFileDiff>,
    /// Why the request's code could not be read: the host's half still shows, as the terminal UI's review
    /// keeps its host half when the code's half fails (`git_err`).
    pub code_err: Option<String>,
}

pub(super) fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// Starts reading the request: details, files, threads, conversation, metadata and the diff.
pub fn start(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
) -> mpsc::Receiver<Result<Loaded, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = runtime().and_then(|rt| rt.block_on(load(&*factory, &target)));
        let _ = tx.send_notify(result);
    });
    rx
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

/// One file's text at `at` (the request's head or a commit), for the whole-file layout: the host's
/// `file_content`, as the terminal UI's API source reads it (`review_source::blob`, `blob_lines`).
pub fn file_text(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    at: String,
    path: String,
) -> mpsc::Receiver<WholeText> {
    use gitpoulpi_core::domain::{BlobContent, MAX_TEXT_BLOB_BYTES};
    use gitpoulpi_i18n::msg;
    let (tx, rx) = mpsc::channel();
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
pub fn recoded(
    factory: Arc<dyn ClientFactory>,
    target: ReviewTarget,
    old: Option<String>,
    at: String,
    path: String,
    charset: gitpoulpi_core::textconv::Charset,
) -> mpsc::Receiver<RecodedText> {
    use gitpoulpi_core::domain::MAX_TEXT_BLOB_BYTES;
    use gitpoulpi_i18n::msg;
    let (tx, rx) = mpsc::channel();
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
    sha: String,
) -> mpsc::Receiver<(String, Result<Vec<ApiFileDiff>, String>)> {
    let (tx, rx) = mpsc::channel();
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
