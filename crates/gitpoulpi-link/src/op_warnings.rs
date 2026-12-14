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

/// The localized text of one warning, as a status line says it.
pub fn text(warning: &OpWarning) -> String {
    match warning {
        OpWarning::FolderLeftInPlace { path } => {
            gitpoulpi_i18n::msg::window::folder_left_in_place(path)
        }
        OpWarning::AutoStashKept { stash } => gitpoulpi_i18n::msg::window::autostash_kept(*stash),
    }
}

/// The queued warnings of the repository at `root`, as status-line texts.
pub fn texts(root: &Path) -> Vec<String> {
    take(root).iter().map(text).collect()
}

/// `message` followed by the warnings' texts.
pub fn appended(message: String, warned: Vec<String>) -> String {
    if warned.is_empty() {
        message
    } else {
        format!("{message} - {}", warned.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_left_in_place_reads_like_the_english_sentence() {
        let w = OpWarning::FolderLeftInPlace {
            path: "legacy".into(),
        };
        assert_eq!(
            text(&w),
            "Folder legacy left in place: in use by another program"
        );
        assert_eq!(
            appended("Checked out next".into(), vec![text(&w)]),
            "Checked out next - Folder legacy left in place: in use by another program"
        );
        assert_eq!(appended("Done".into(), vec![]), "Done");
    }
}
