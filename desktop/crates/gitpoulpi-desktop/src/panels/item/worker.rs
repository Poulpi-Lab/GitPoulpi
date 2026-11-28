//! The conversation's reads and writes: a plain thread over a channel, drained when the hosting notifier
//! wakes the view; nothing here is awaited on the window's thread. Restated from the terminal UI's
//! `conversation_ui::worker` (minus the on-disk copy of the timeline).
//!
//! One read answers, in order: the provider's capabilities, the timeline (the newest window, or the one
//! before a cursor) and, on an open, who a post would be made as. A failed read says whether the host was
//! unreachable, said to slow down, refused, or has no conversation for the item.

use std::sync::{mpsc, Arc};

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::conversation::{
    ConversationCaps, ItemKey, PageCursor, PostingIdentity, TimelineOpts, TimelinePage,
};
use gitpoulpi_hosting::Error;
use gitpoulpi_link::hosting_task::{error_text, request_task_failed, ClientFactory};
use gitpoulpi_link::redraw::NotifySend as _;

/// Which item and on which profile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Source {
    pub integration: Integration,
    /// Every profile (the token source reads them all).
    pub all: Vec<Integration>,
    pub project: String,
    pub key: ItemKey,
}

/// What one read does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mode {
    /// The host, then who a post would be made as.
    Open,
    /// The host only (F5, after a post).
    Refresh,
    /// The window before this cursor.
    Older(PageCursor),
}

/// Why a read failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    Offline(String),
    RateLimited(String),
    Unsupported(String),
    Other(String),
}

impl Failure {
    pub fn text(&self) -> &str {
        match self {
            Failure::Offline(t)
            | Failure::RateLimited(t)
            | Failure::Unsupported(t)
            | Failure::Other(t) => t,
        }
    }
}

pub enum Msg {
    Caps(ConversationCaps),
    Fresh(Box<TimelinePage>),
    Older(Box<TimelinePage>),
    Identity(Result<PostingIdentity, String>),
    Failed(Failure),
    /// The read is over (the channel holds nothing more).
    Done,
}

fn classify(err: &Error) -> Failure {
    let text = error_text(err);
    match err {
        Error::Http(_) => Failure::Offline(text),
        Error::RateLimited { .. } => Failure::RateLimited(text),
        Error::Unsupported(_) | Error::NotImplemented(_) => Failure::Unsupported(text),
        _ => Failure::Other(text),
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// Starts a read.
pub fn start(factory: Arc<dyn ClientFactory>, source: Source, mode: Mode) -> mpsc::Receiver<Msg> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let rt = match runtime() {
            Ok(rt) => rt,
            Err(e) => {
                let _ = tx.send_notify(Msg::Failed(Failure::Other(e)));
                let _ = tx.send_notify(Msg::Done);
                return;
            }
        };
        rt.block_on(async {
            let client = match factory.client(&source.integration, &source.all) {
                Ok(c) => c,
                Err(e) => {
                    let _ = tx.send_notify(Msg::Failed(classify(&e)));
                    return;
                }
            };
            let caps = client.conversation_caps(source.key.kind);
            let readable = caps.read;
            let _ = tx.send_notify(Msg::Caps(caps));
            if !readable {
                let _ = tx.send_notify(Msg::Failed(Failure::Unsupported(
                    gitpoulpi_i18n::msg::item_view::NOT_READABLE
                        .get()
                        .to_string(),
                )));
                return;
            }
            let older = match &mode {
                Mode::Older(c) => Some(c.clone()),
                _ => None,
            };
            let page = client
                .item_timeline(
                    &source.project,
                    &source.key,
                    older.as_ref(),
                    &TimelineOpts { events: true },
                )
                .await;
            match page {
                Ok(page) if older.is_some() => {
                    let _ = tx.send_notify(Msg::Older(Box::new(page)));
                }
                Ok(page) => {
                    let _ = tx.send_notify(Msg::Fresh(Box::new(page)));
                }
                Err(e) => {
                    let _ = tx.send_notify(Msg::Failed(classify(&e)));
                    return;
                }
            }
            if mode == Mode::Open {
                let identity = client
                    .posting_identity(&source.project)
                    .await
                    .map_err(|e| error_text(&e));
                let _ = tx.send_notify(Msg::Identity(identity));
            }
        });
        let _ = tx.send_notify(Msg::Done);
    });
    rx
}

/// What a write does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Write {
    Post { body: String, internal: bool },
    Reply { discussion_id: String, body: String },
    Edit { id: String, body: String },
    Delete { id: String },
}

/// Runs a write (a post, a reply, an edit or a delete). The answer is the host's text on failure. A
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
                }
            })
            .map_err(|e| error_text(&e))
        })();
        let _ = tx.send_notify(result);
    });
    rx
}
