//! What the review of a pull / merge request holds: the request it is about,
//! where its pending review is kept, what the host and the repository
//! answered, and the focus a page can have. A frontend's review view owns the
//! values; the types are the same for every frontend.

use std::path::PathBuf;

use gitpoulpi_core::domain::{CommitNode, Oid};
use gitpoulpi_hosting::{
    DiffSide, Integration, ItemMeta, PendingComment, PullRequestDetail, ReviewComment, ReviewFile,
    ReviewThread,
};

/// The request under review and where it lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewTarget {
    pub integration: Integration,
    /// Every configured profile (the token source reads them all).
    pub all: Vec<Integration>,
    /// `owner/name`, `group/sub/proj`.
    pub project: String,
    pub number: u64,
    /// `#12` / `!53`.
    pub iid_label: String,
    pub title: String,
    /// The git remote the request's refs are fetched from.
    pub remote: String,
    pub web_url: String,
    pub source_branch: String,
    /// The fork the source branch lives in, when it is not the target project (`None`: the same project).
    pub source_project: Option<String>,
    pub target_branch: String,
    /// The patch set the reviewer picked (Gerrit); `None`: the newest.
    pub patch_set: Option<u32>,
    /// The older patch set the diff starts from (Gerrit "compare with");
    /// `None`: the target branch.
    pub compare_patch_set: Option<u32>,
    /// The repository the work tree belongs to (the draft file lives there);
    /// `None`: reviewed through the host's API, no clone.
    pub repo_root: Option<PathBuf>,
}

impl ReviewTarget {
    /// The request as the conversation widget names it: the Overview shows
    /// the same timeline an issue has.
    pub fn item_target(&self) -> crate::item_target::ItemTarget {
        crate::item_target::ItemTarget {
            integration: self.integration.clone(),
            all: self.all.clone(),
            project: self.project.clone(),
            key: gitpoulpi_hosting::conversation::ItemKey::pull_request(self.number),
            reference: self.iid_label.clone(),
            title: self.title.clone(),
            web_url: self.web_url.clone(),
            repo_root: self.repo_root.clone(),
            bases: Default::default(),
        }
    }

    /// `#12 Fix the thing`, what pickers and the status line call it.
    pub fn caption(&self) -> String {
        format!("{} {}", self.iid_label, self.title)
    }

    /// `host/project`: what `remote-reviews.toml` files a request under.
    pub fn remote_key(&self) -> String {
        gitpoulpi_session::RemoteReviews::project_key(&self.integration.url, &self.project)
    }

    /// The key the local draft is stored under.
    pub fn draft_key(&self) -> String {
        gitpoulpi_session::ReviewDraft::key(&self.integration.id, &self.project, self.number)
    }
}

/// Where the pending review of a request is kept between runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DraftStore {
    /// The repository's own state file.
    Repo(PathBuf),
    /// `remote-reviews.toml`, for a request of a repository that is not
    /// cloned (`None`: no config directory, nothing is kept).
    Remote(Option<PathBuf>),
}

impl DraftStore {
    pub fn load(&self, target: &ReviewTarget) -> gitpoulpi_session::ReviewDraft {
        let key = target.draft_key();
        match self {
            Self::Repo(root) => {
                let path = crate::repo_state_path::repo_state_path(root);
                gitpoulpi_session::RepoState::load(&path)
                    .ok()
                    .and_then(|mut s| s.reviews.remove(&key))
                    .unwrap_or_default()
            }
            Self::Remote(Some(path)) => gitpoulpi_session::RemoteReviews::load(path)
                .drafts
                .remove(&target.remote_key())
                .and_then(|mut of_project| of_project.remove(&key))
                .unwrap_or_default(),
            Self::Remote(None) => Default::default(),
        }
    }

    /// Writes `draft` (an empty one removes the request's entry): a small
    /// file, the same load-edit-save the other per-repository choices use.
    pub fn save(&self, target: &ReviewTarget, draft: gitpoulpi_session::ReviewDraft) {
        let key = target.draft_key();
        match self {
            Self::Repo(root) => {
                let path = crate::repo_state_path::repo_state_path(root);
                let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
                if draft.is_empty() {
                    state.reviews.remove(&key);
                } else {
                    state.reviews.insert(key, draft);
                }
                let _ = state.save(&path);
            }
            Self::Remote(Some(path)) => {
                let mut file = gitpoulpi_session::RemoteReviews::load(path);
                file.set_draft(&target.remote_key(), &key, draft);
                let _ = file.save(path);
            }
            Self::Remote(None) => {}
        }
    }
}

/// The host's half of the request.
#[derive(Debug, Clone)]
pub struct HostData {
    pub detail: PullRequestDetail,
    pub files: Vec<ReviewFile>,
    pub threads: Vec<ReviewThread>,
    pub conversation: Vec<ReviewComment>,
    pub meta: Option<ItemMeta>,
}

/// The repository's half: the fetched refs and the request's commits.
#[derive(Debug, Clone)]
pub struct GitData {
    pub head: Oid,
    /// What the Files diff starts from: the merge base, or the older patch
    /// set picked in "compare with".
    pub diff_base: Oid,
    /// `diff_base` is a patch set: the commit list is the head patch set
    /// alone, whose "parent" is that patch set.
    pub comparing: bool,
    /// The request's commits, newest first.
    pub commits: Vec<CommitNode>,
}

/// Which side of a page has the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    List,
    Diff,
}

// -- AI suggestions ----------------------------------------------------------------

/// How much a suggestion matters (a frontend's own copy of the AI crate's
/// severity, so a build without the `ai` feature has it too).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sev {
    Info,
    Warning,
    Issue,
}

impl Sev {
    /// The translated word a card shows for it.
    pub fn word(self) -> &'static str {
        use gitpoulpi_i18n::msg::review_ai as ra;
        match self {
            Self::Info => ra::SEV_INFO,
            Self::Warning => ra::SEV_WARNING,
            Self::Issue => ra::SEV_ISSUE,
        }
        .get()
    }
}

/// Where an accepted suggestion becomes a comment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Place {
    pub side: gitpoulpi_hosting::DiffSide,
    pub line: u32,
    /// For a context line, its number on the other side (GitLab).
    pub other_line: Option<u32>,
    pub start_line: Option<u32>,
}

/// One suggested review comment, waiting for the reviewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    pub id: u64,
    pub path: String,
    /// The line the model named; `0` when it named none.
    pub line: u32,
    pub severity: Sev,
    pub body: String,
    /// `line` is a line of the diff: the suggestion is drawn under it.
    /// Otherwise it is listed as about the file.
    pub anchored: bool,
    /// Where accepting puts it; `None` when the file is not in the diff.
    pub place: Option<Place>,
    /// Text put before the body when accepted ("(about line 40) ").
    pub prefix: String,
}

// -- notes of a file, and the draft's conversions ---------------------------------

impl HostData {
    /// `(index, thread)` of the threads on `path`: the ones at the path
    /// itself and, for a renamed file, the ones at its previous path. The
    /// index is the thread's place in [`HostData::threads`].
    pub fn threads_of(&self, path: &str) -> Vec<(usize, &ReviewThread)> {
        threads_in(&self.threads, &self.files, path)
    }

    /// Where the file at `path` was before the change (a rename).
    pub fn previous_path_of(&self, path: &str) -> Option<String> {
        self.files
            .iter()
            .find(|f| f.path == path)
            .and_then(|f| f.previous_path.clone())
    }
}

/// [`HostData::threads_of`] over the plain lists.
pub fn threads_in<'a>(
    threads: &'a [ReviewThread],
    files: &[ReviewFile],
    path: &str,
) -> Vec<(usize, &'a ReviewThread)> {
    let previous = files
        .iter()
        .find(|f| f.path == path)
        .and_then(|f| f.previous_path.as_ref());
    threads
        .iter()
        .enumerate()
        .filter(|(_, t)| t.path == path || Some(&t.path) == previous)
        .collect()
}

/// `(index, comment)` of the pending comments on `path`, in the order they
/// were written; the index is the comment's place in `pending`.
pub fn pending_in<'a>(
    pending: &'a [PendingComment],
    path: &str,
) -> Vec<(usize, &'a PendingComment)> {
    pending
        .iter()
        .enumerate()
        .filter(|(_, c)| c.path == path)
        .collect()
}

/// The pending comment a draft file's entry stands for.
pub fn pending_of(c: &gitpoulpi_session::DraftComment) -> PendingComment {
    PendingComment {
        path: c.path.clone(),
        previous_path: c.previous_path.clone(),
        line: c.line,
        side: from_draft_side(c.side),
        start_line: c.start_line,
        other_line: c.other_line,
        body: c.body.clone(),
    }
}

/// The draft file's entry for a pending comment.
pub fn draft_of(c: &PendingComment) -> gitpoulpi_session::DraftComment {
    gitpoulpi_session::DraftComment {
        path: c.path.clone(),
        previous_path: c.previous_path.clone(),
        line: c.line,
        side: to_draft_side(c.side),
        start_line: c.start_line,
        other_line: c.other_line,
        body: c.body.clone(),
    }
}

fn from_draft_side(side: gitpoulpi_session::DraftSide) -> DiffSide {
    match side {
        gitpoulpi_session::DraftSide::Old => DiffSide::Old,
        gitpoulpi_session::DraftSide::New => DiffSide::New,
    }
}

fn to_draft_side(side: DiffSide) -> gitpoulpi_session::DraftSide {
    match side {
        DiffSide::Old => gitpoulpi_session::DraftSide::Old,
        DiffSide::New => gitpoulpi_session::DraftSide::New,
    }
}

/// The pending comment an accepted suggestion becomes: `None` when the
/// suggestion has no place (its file is not in the diff). `previous_path` is
/// the file's old path ([`HostData::previous_path_of`]), `can_range` whether
/// the host takes line ranges (`detail.capabilities.line_ranges`), `text`
/// the reviewer's edited words instead of the model's.
pub fn accepted(
    item: &Item,
    previous_path: Option<String>,
    can_range: bool,
    text: Option<&str>,
) -> Option<PendingComment> {
    let place = item.place?;
    Some(PendingComment {
        path: item.path.clone(),
        previous_path,
        line: place.line,
        side: place.side,
        start_line: place.start_line.filter(|_| can_range),
        other_line: place.other_line,
        body: format!("{}{}", item.prefix, text.unwrap_or(&item.body).trim()),
    })
}

/// The draft file's entry for an open suggestion.
pub fn item_to_session(i: &Item) -> gitpoulpi_session::AiItem {
    gitpoulpi_session::AiItem {
        path: i.path.clone(),
        line: i.line,
        severity: match i.severity {
            Sev::Info => "info",
            Sev::Warning => "warning",
            Sev::Issue => "issue",
        }
        .to_string(),
        body: i.body.clone(),
        anchored: i.anchored,
        place: i.place.map(|p| gitpoulpi_session::AiPlace {
            side: to_draft_side(p.side),
            line: p.line,
            other_line: p.other_line,
            start_line: p.start_line,
        }),
        prefix: i.prefix.clone(),
    }
}

/// The suggestion a draft file's entry stands for (its `id` is `0`: the
/// frontend numbers the ones it loads).
pub fn item_from_session(i: &gitpoulpi_session::AiItem) -> Item {
    Item {
        id: 0,
        path: i.path.clone(),
        line: i.line,
        severity: match i.severity.as_str() {
            "issue" => Sev::Issue,
            "warning" => Sev::Warning,
            _ => Sev::Info,
        },
        body: i.body.clone(),
        anchored: i.anchored,
        place: i.place.as_ref().map(|p| Place {
            side: from_draft_side(p.side),
            line: p.line,
            other_line: p.other_line,
            start_line: p.start_line,
        }),
        prefix: i.prefix.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_hosting::FileStatus;

    fn pending(path: &str, side: DiffSide, body: &str) -> PendingComment {
        PendingComment {
            path: path.into(),
            previous_path: Some("old.rs".into()),
            line: 7,
            side,
            start_line: Some(5),
            other_line: Some(9),
            body: body.into(),
        }
    }

    fn item(place: Option<Place>) -> Item {
        Item {
            id: 3,
            path: "a.rs".into(),
            line: 7,
            severity: Sev::Warning,
            body: "  careful ".into(),
            anchored: true,
            place,
            prefix: "(about line 7) ".into(),
        }
    }

    fn place() -> Place {
        Place {
            side: DiffSide::Old,
            line: 7,
            other_line: Some(9),
            start_line: Some(5),
        }
    }

    #[test]
    fn a_pending_comment_goes_to_the_draft_file_and_back_unchanged() {
        for side in [DiffSide::Old, DiffSide::New] {
            let c = pending("a.rs", side, "why?");
            assert_eq!(pending_of(&draft_of(&c)), c);
        }
        assert_eq!(
            draft_of(&pending("a.rs", DiffSide::Old, "x")).side.as_str(),
            "old"
        );
    }

    #[test]
    fn pending_comments_of_a_file_keep_their_place_in_the_whole_list() {
        let all = vec![
            pending("a.rs", DiffSide::New, "1"),
            pending("b.rs", DiffSide::New, "2"),
            pending("a.rs", DiffSide::Old, "3"),
        ];
        let of_a: Vec<_> = pending_in(&all, "a.rs").iter().map(|(i, _)| *i).collect();
        assert_eq!(of_a, vec![0, 2]);
    }

    #[test]
    fn threads_of_a_renamed_file_include_the_ones_at_its_old_path() {
        let thread = |id: &str, path: &str| ReviewThread {
            id: id.into(),
            path: path.into(),
            line: Some(1),
            original_line: None,
            side: DiffSide::New,
            start_line: None,
            resolved: false,
            outdated: false,
            resolvable: true,
            comments: Vec::new(),
        };
        let threads = vec![
            thread("t0", "old.rs"),
            thread("t1", "other.rs"),
            thread("t2", "new.rs"),
        ];
        let files = vec![ReviewFile {
            path: "new.rs".into(),
            previous_path: Some("old.rs".into()),
            status: FileStatus::Renamed,
            additions: 0,
            deletions: 0,
        }];
        let ids: Vec<_> = threads_in(&threads, &files, "new.rs")
            .iter()
            .map(|(i, t)| (*i, t.id.clone()))
            .collect();
        assert_eq!(ids, vec![(0, "t0".to_string()), (2, "t2".to_string())]);
    }

    #[test]
    fn an_accepted_suggestion_becomes_a_comment_with_its_prefix_and_the_hosts_range_rule() {
        let c = accepted(&item(Some(place())), Some("old.rs".into()), true, None).unwrap();
        assert_eq!(c.body, "(about line 7) careful");
        assert_eq!(
            (c.line, c.side, c.start_line, c.other_line),
            (7, DiffSide::Old, Some(5), Some(9))
        );
        assert_eq!(c.previous_path.as_deref(), Some("old.rs"));
        let c = accepted(&item(Some(place())), None, false, Some(" edited ")).unwrap();
        assert_eq!(
            (c.start_line, c.body.as_str()),
            (None, "(about line 7) edited")
        );
        assert!(accepted(&item(None), None, true, None).is_none());
    }

    #[test]
    fn a_suggestion_survives_the_draft_file_with_its_id_reset() {
        let i = item(Some(place()));
        let back = item_from_session(&item_to_session(&i));
        assert_eq!(back, Item { id: 0, ..i });
    }
}
