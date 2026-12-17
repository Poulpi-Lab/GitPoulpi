//! The conversation's reads and writes: the reads are the shared `gitpoulpi_link::conversation_worker` (the
//! saved copy, the capabilities, the timeline, the identity), re-exported here; a write is a plain thread
//! over a channel, drained when the hosting notifier wakes the view. Nothing here is awaited on the
//! window's thread.

use std::sync::{mpsc, Arc};

pub use gitpoulpi_link::conversation_worker::{start, Failure, Mode, Msg, Source};
use gitpoulpi_link::conversation_write::WriteOp;
use gitpoulpi_link::hosting_task::{error_text, request_task_failed, ClientFactory};
use gitpoulpi_link::redraw::NotifySend as _;

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// What a write does.
pub type Write = WriteOp;

/// Runs a write (a post, a reply, an edit, a delete or a task tick). The answer is the host's text on
/// failure. A
/// write goes out at once and cannot be undone from here: the host owns the result.
pub fn write(
    factory: Arc<dyn ClientFactory>,
    source: Source,
    what: Write,
) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<(), String> {
            let rt = runtime()?;
            let client = factory
                .client(&source.integration, &source.all)
                .map_err(|e| error_text(&e))?;
            let (project, key) = (&source.project, &source.key);
            // A task tick goes through the shared flow (the text read again, the other windows told); its
            // error is already worded.
            if let Write::Task(toggle) = &what {
                return rt
                    .block_on(gitpoulpi_link::conversation_tasks::send(
                        client.as_ref(),
                        &source.integration.id,
                        project,
                        key,
                        toggle,
                    ))
                    .map(|_| ());
            }
            rt.block_on(async {
                match &what {
                    Write::Post { body, internal } => client
                        .post_item_comment(project, key, body, *internal)
                        .await
                        .map(|_| ()),
                    Write::Reply {
                        discussion_id,
                        body,
                    } => client
                        .reply_in_discussion(project, key, discussion_id, body)
                        .await
                        .map(|_| ()),
                    Write::Edit { id, body } => client
                        .edit_item_comment(project, key, id, body)
                        .await
                        .map(|_| ()),
                    Write::Delete { id } => client.delete_item_comment(project, key, id).await,
                    Write::Task(_) => Ok(()),
                }
            })
            .map_err(|e| error_text(&e))?;
            // The other windows and sessions showing the item read it again (the terminal UI's writes do
            // the same).
            gitpoulpi_link::hosting_notify::notify_item(
                &source.integration.id,
                project,
                key,
                what.change(),
            );
            Ok(())
        })();
        let _ = tx.send_notify(result);
    });
    rx
}
