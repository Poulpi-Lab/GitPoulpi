//! A worktree removal the frontend should offer to retry.
//!
//! When the worktree's folder is in use (`WorktreeInUse`: nothing was removed) or
//! git removed the worktree but its folder stayed (`WorktreeFolderLeft`), the
//! link's error line alone would leave the user to find the menu row again. The
//! link leaves the action to resend here, keyed by the repository that sent it;
//! the frontend takes it once and asks (the terminal UI: a confirmation with a
//! Retry button).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::Action;

/// What to offer: the question (the error, worded for the UI) and the action
/// the Retry button submits.
#[derive(Debug, Clone, PartialEq)]
pub struct RetryOffer {
    pub prompt: String,
    pub action: Action,
}

static OFFERS: Mutex<Vec<(PathBuf, RetryOffer)>> = Mutex::new(Vec::new());

/// Leaves an offer for the frontend of the repository at `root` (replacing an
/// older one of the same repository).
pub fn offer(root: &Path, offer: RetryOffer) {
    let mut offers = OFFERS.lock().unwrap_or_else(|e| e.into_inner());
    offers.retain(|(r, _)| r != root);
    offers.push((root.to_path_buf(), offer));
}

/// The offer left for the repository at `root`, once.
pub fn take(root: &Path) -> Option<RetryOffer> {
    let mut offers = OFFERS.lock().unwrap_or_else(|e| e.into_inner());
    let at = offers.iter().position(|(r, _)| r == root)?;
    Some(offers.remove(at).1)
}

/// What to resend after `error` ended `action` (a worktree removal): the same
/// removal when nothing was removed, a plain removal of the path (no commit,
/// stash or branch delete: those are done) when only the folder is left.
pub(crate) fn retry_for(action: &Action, error: &gitpoulpi_core::Error) -> Option<Action> {
    let Action::WorktreeRemove { path, .. } = action else {
        return None;
    };
    match error {
        gitpoulpi_core::Error::WorktreeInUse { .. } => Some(action.clone()),
        gitpoulpi_core::Error::WorktreeFolderLeft { .. } => Some(Action::WorktreeRemove {
            path: path.clone(),
            opts: Box::default(),
            delete_branch: None,
            force_branch: false,
        }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::WorktreeRemoveOptions;

    fn removal() -> Action {
        Action::WorktreeRemove {
            path: "/srv/wt".into(),
            opts: Box::new(WorktreeRemoveOptions {
                stash: Some("save".into()),
                ..Default::default()
            }),
            delete_branch: Some("wt-b".into()),
            force_branch: false,
        }
    }

    #[test]
    fn in_use_resends_the_same_removal_and_a_left_folder_only_the_folder() {
        let in_use = gitpoulpi_core::Error::WorktreeInUse {
            path: "/srv/wt".into(),
        };
        assert_eq!(retry_for(&removal(), &in_use), Some(removal()));
        let left = gitpoulpi_core::Error::WorktreeFolderLeft {
            path: "/srv/wt".into(),
            reason: "denied".into(),
        };
        assert_eq!(
            retry_for(&removal(), &left),
            Some(Action::WorktreeRemove {
                path: "/srv/wt".into(),
                opts: Box::default(),
                delete_branch: None,
                force_branch: false,
            })
        );
        assert_eq!(retry_for(&Action::FetchAll, &in_use), None);
        assert_eq!(
            retry_for(&removal(), &gitpoulpi_core::Error::NotFastForward),
            None
        );
    }

    #[test]
    fn an_offer_is_taken_once_by_its_own_repository() {
        let root = Path::new("/srv/offer-test-repo");
        offer(
            root,
            RetryOffer {
                prompt: "p".into(),
                action: removal(),
            },
        );
        assert_eq!(take(Path::new("/srv/other")), None);
        assert_eq!(take(root).map(|o| o.prompt), Some("p".into()));
        assert_eq!(take(root), None);
    }
}
