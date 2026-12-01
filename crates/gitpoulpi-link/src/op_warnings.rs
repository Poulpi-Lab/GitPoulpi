//! What operations completed without doing, as the daemon reported it with
//! the response (`Response::warnings`): queued by the link as the replies
//! arrive, taken by the frontend's render loop for its status line.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use gitpoulpi_core::warnings::OpWarning;

static QUEUE: Mutex<Vec<(PathBuf, OpWarning)>> = Mutex::new(Vec::new());

/// Queues `warnings` of an operation on the repository at `root`.
pub fn push(root: &Path, warnings: Vec<OpWarning>) {
    if warnings.is_empty() {
        return;
    }
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    queue.extend(warnings.into_iter().map(|w| (root.to_path_buf(), w)));
    drop(queue);
    crate::redraw::poke();
}

/// Takes the queued warnings of the repository at `root`.
pub fn take(root: &Path) -> Vec<OpWarning> {
    let mut queue = QUEUE.lock().unwrap_or_else(|e| e.into_inner());
    let (mine, rest): (Vec<_>, Vec<_>) = std::mem::take(&mut *queue)
        .into_iter()
        .partition(|(r, _)| r == root);
    *queue = rest;
    mine.into_iter().map(|(_, w)| w).collect()
}
