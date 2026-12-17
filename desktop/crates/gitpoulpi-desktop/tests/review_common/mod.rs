//! Helpers of the review window tests: a fake host (a `ClientFactory` that never opens a socket) with a
//! request, two changed files, a code thread, a conversation and a recorded review, the fixture
//! repository with a local bare repository as its remote, the window, and the review's keys and composer.
#![allow(dead_code, unused_imports)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use gitpoulpi_config::Integration;
use gitpoulpi_core::diff_text::parse_hunks;
use gitpoulpi_core::domain::FileStatus;
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::hosting::testing;
use gitpoulpi_desktop::panels::review::ReviewView;
use gitpoulpi_hosting::conversation::{
    ConversationCaps, IdentityKind, ItemKey, ItemKind, PostingIdentity, TokenSource,
};
use gitpoulpi_hosting::review::{ApiCommit, ApiFileDiff};
use gitpoulpi_hosting::{
    DiffSide, Error as HostingError, HostedProject, HostedSshKey, HostingClient, IssueFilter,
    IssueSummary, MergeState, PrFilter, PullRequestDetail, PullRequestState, PullRequestSummary,
    ReviewCapabilities, ReviewComment, ReviewFile, ReviewOutcome, ReviewSubmission, ReviewThread,
};
use gitpoulpi_link::hosting_task::fake::{pr, project};
use gitpoulpi_link::hosting_task::ClientFactory;
use gitpoulpi_testkit::FixtureRepo;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Entity, Focusable as _, Keystroke, TestAppContext,
};

#[path = "../hosting_common/mod.rs"]
pub mod hosting;
pub use hosting::{profile, repo, wait_until};

pub type Log = Arc<Mutex<Vec<String>>>;

pub const LIB_PATCH: &str =
    "@@ -1,3 +1,4 @@\n fn a() {}\n-fn b() {}\n+fn b() { 1 }\n+fn c() {}\n fn d() {}\n";
pub const README_PATCH: &str = "@@ -1 +1,2 @@\n # Title\n+more words\n";

/// What the fake host knows about request 1 of `g/p`.
#[derive(Clone)]
pub struct Host {
    pub threads: Vec<ReviewThread>,
    pub conversation: Vec<ReviewComment>,
    pub caps: ReviewCapabilities,
    /// Every call the host saw: `reply ...`, `resolve ...`, `submit ...`, `post ...`.
    pub seen: Log,
    /// Fail the next review submission with this message.
    pub refuse: Arc<Mutex<Option<String>>>,
    /// The assignees, reviewers and labels the host holds for request 1.
    pub meta: Arc<Mutex<gitpoulpi_hosting::ItemMeta>>,
    /// A Gerrit change: three patch sets, the newest shown unless one is asked for.
    pub gerrit: bool,
    /// The request's code cannot be read: its diff is refused (the host's half still answers).
    pub no_code: bool,
    /// The request's description as the host has it now (a task tick in the Overview writes it back).
    pub description: Arc<Mutex<String>>,
}

pub fn thread(id: &str, path: &str, line: u32, text: &str) -> ReviewThread {
    ReviewThread {
        id: id.into(),
        path: path.into(),
        line: Some(line),
        original_line: Some(line),
        side: DiffSide::New,
        start_line: None,
        resolved: false,
        outdated: false,
        resolvable: true,
        comments: vec![ReviewComment {
            id: format!("{id}-1"),
            author: "lee".into(),
            body: text.into(),
            created_at: "2026-09-29T10:00:00Z".into(),
            in_reply_to: None,
            web_url: None,
        }],
    }
}

impl Host {
    pub fn new() -> Self {
        Self {
            threads: vec![thread("t1", "src/lib.rs", 2, "Why change b?")],
            conversation: vec![ReviewComment {
                id: "c1".into(),
                author: "kai".into(),
                body: "Overall comment".into(),
                created_at: "2026-09-29T09:00:00Z".into(),
                in_reply_to: None,
                web_url: None,
            }],
            caps: ReviewCapabilities {
                review: true,
                approve: true,
                request_changes: true,
                line_ranges: true,
                resolve: true,
            },
            gerrit: false,
            no_code: false,
            seen: Arc::default(),
            refuse: Arc::default(),
            meta: Arc::new(Mutex::new(gitpoulpi_hosting::ItemMeta {
                assignees: vec!["kai".into()],
                reviewers: Vec::new(),
                labels: vec!["bug".into()],
                milestone: None,
            })),
            description: Arc::new(Mutex::new("The description".into())),
        }
    }

    /// The same request as a Gerrit change with three patch sets.
    pub fn gerrit() -> Self {
        Self {
            gerrit: true,
            ..Self::new()
        }
    }

    pub fn calls(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }

    pub fn saw(&self, prefix: &str) -> usize {
        self.calls()
            .iter()
            .filter(|c| c.starts_with(prefix))
            .count()
    }
}

impl ClientFactory for Host {
    fn client(
        &self,
        integration: &Integration,
        _: &[Integration],
    ) -> gitpoulpi_hosting::Result<Box<dyn HostingClient>> {
        Ok(Box::new(Client {
            host: self.clone(),
            integration: integration.clone(),
        }))
    }
}

struct Client {
    host: Host,
    integration: Integration,
}

impl Client {
    fn note(&self, what: String) {
        self.host.seen.lock().unwrap().push(what);
    }
}

fn summary() -> PullRequestSummary {
    let mut p = pr(1, "topic", PullRequestState::Open);
    p.title = "Add the topic".into();
    p
}

#[async_trait]
impl HostingClient for Client {
    fn integration(&self) -> &Integration {
        &self.integration
    }
    async fn list_projects(&self) -> gitpoulpi_hosting::Result<Vec<HostedProject>> {
        Ok(vec![project("g/p")])
    }
    async fn list_ssh_keys(&self) -> gitpoulpi_hosting::Result<Vec<HostedSshKey>> {
        Ok(Vec::new())
    }
    async fn upload_ssh_key(&self, _: &str, _: &str) -> gitpoulpi_hosting::Result<HostedSshKey> {
        Err(HostingError::Unsupported("upload".into()))
    }
    async fn create_pull_request(
        &self,
        _: &gitpoulpi_hosting::NewPullRequest,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::CreatedPullRequest> {
        Err(HostingError::Unsupported("create".into()))
    }
    async fn list_pull_requests(
        &self,
        _: &str,
        _: &PrFilter,
    ) -> gitpoulpi_hosting::Result<Vec<PullRequestSummary>> {
        Ok(vec![summary()])
    }
    async fn pull_request_for_branch(
        &self,
        _: &str,
        _: &str,
    ) -> gitpoulpi_hosting::Result<Option<PullRequestSummary>> {
        Ok(None)
    }
    async fn list_issues(
        &self,
        _: &str,
        _: &IssueFilter,
    ) -> gitpoulpi_hosting::Result<Vec<IssueSummary>> {
        Ok(Vec::new())
    }
    async fn create_issue(
        &self,
        _: &gitpoulpi_hosting::NewIssue,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::CreatedIssue> {
        Err(HostingError::Unsupported("create".into()))
    }
    fn conversation_caps(&self, kind: ItemKind) -> ConversationCaps {
        ConversationCaps::github(kind)
    }
    async fn edit_pull_request_body(
        &self,
        _: &str,
        number: u64,
        body: &str,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!("edit_body {number} {body:?}"));
        *self.host.description.lock().unwrap() = body.to_string();
        Ok(())
    }
    async fn posting_identity(&self, _: &str) -> gitpoulpi_hosting::Result<PostingIdentity> {
        Ok(PostingIdentity::new(
            Some("kai".into()),
            IdentityKind::PersonalToken,
            TokenSource::Profile { id: "corp".into() },
        ))
    }
    async fn post_item_comment(
        &self,
        _: &str,
        key: &ItemKey,
        body: &str,
        _: bool,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::conversation::Comment> {
        self.note(format!("post {} {body:?}", key.number));
        Err(HostingError::Unsupported("post".into()))
    }
    async fn pull_request_detail_at(
        &self,
        project: &str,
        number: u64,
        patch_set: Option<u32>,
    ) -> gitpoulpi_hosting::Result<PullRequestDetail> {
        self.note(format!("detail_at {number} ps={patch_set:?}"));
        let mut detail = self.pull_request_detail(project, number).await?;
        if self.host.gerrit {
            detail.patch_sets = (1..=3)
                .map(|n| gitpoulpi_hosting::review::PatchSet {
                    number: n,
                    sha: format!("sha{n}"),
                    created_at: "2026-09-28T09:00:00Z".into(),
                })
                .collect();
            detail.shown_patch_set = Some(patch_set.unwrap_or(3));
            // What the server says this user may do with the change.
            detail.can_submit = true;
            detail.can_abandon = true;
        }
        Ok(detail)
    }
    async fn pull_request_detail(
        &self,
        _: &str,
        number: u64,
    ) -> gitpoulpi_hosting::Result<PullRequestDetail> {
        self.note(format!("detail {number}"));
        Ok(PullRequestDetail {
            summary: summary(),
            body: "The description".into(),
            head_sha: "abc123".into(),
            base_sha: "def456".into(),
            merge_state: MergeState::Clean,
            checks: None,
            created_at: "2026-09-28T09:00:00Z".into(),
            additions: Some(3),
            deletions: Some(1),
            changed_files: Some(2),
            capabilities: self.host.caps,
            patch_sets: Vec::new(),
            shown_patch_set: None,
            vote_labels: Vec::new(),
            can_submit: false,
            can_abandon: false,
        })
    }
    async fn pull_request_files(
        &self,
        _: &str,
        _: u64,
    ) -> gitpoulpi_hosting::Result<Vec<ReviewFile>> {
        Ok(vec![
            ReviewFile {
                path: "src/lib.rs".into(),
                previous_path: None,
                status: gitpoulpi_hosting::FileStatus::Modified,
                additions: 2,
                deletions: 1,
            },
            ReviewFile {
                path: "README.md".into(),
                previous_path: None,
                status: gitpoulpi_hosting::FileStatus::Modified,
                additions: 1,
                deletions: 0,
            },
        ])
    }
    async fn pull_request_threads(
        &self,
        _: &str,
        _: u64,
    ) -> gitpoulpi_hosting::Result<Vec<ReviewThread>> {
        Ok(self.host.threads.clone())
    }
    async fn pull_request_conversation(
        &self,
        _: &str,
        _: u64,
    ) -> gitpoulpi_hosting::Result<Vec<ReviewComment>> {
        Ok(self.host.conversation.clone())
    }
    async fn item_meta(
        &self,
        _: &str,
        _: u64,
        _: gitpoulpi_hosting::MetaKind,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::ItemMeta> {
        Ok(self.host.meta.lock().unwrap().clone())
    }
    async fn project_members(
        &self,
        _: &str,
        _: &str,
    ) -> gitpoulpi_hosting::Result<Vec<gitpoulpi_hosting::HostedUser>> {
        Ok(["kai", "lee", "sam"]
            .into_iter()
            .map(|l| gitpoulpi_hosting::HostedUser {
                login: l.into(),
                name: String::new(),
                id: l.into(),
                web_url: None,
            })
            .collect())
    }
    async fn project_labels(
        &self,
        _: &str,
    ) -> gitpoulpi_hosting::Result<Vec<gitpoulpi_hosting::HostedLabel>> {
        Ok(["bug", "docs"]
            .into_iter()
            .map(|n| gitpoulpi_hosting::HostedLabel {
                name: n.into(),
                color: String::new(),
                description: String::new(),
            })
            .collect())
    }
    async fn project_milestones(
        &self,
        _: &str,
    ) -> gitpoulpi_hosting::Result<Vec<gitpoulpi_hosting::HostedMilestone>> {
        Ok(Vec::new())
    }
    async fn update_pull_request(
        &self,
        project: &str,
        number: u64,
        edit: &gitpoulpi_hosting::PrEdit,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!(
            "update_pr {project} {number} assignees={:?} reviewers={:?} labels={:?}",
            edit.assignees, edit.reviewers, edit.labels
        ));
        let mut meta = self.host.meta.lock().unwrap();
        if let Some(a) = &edit.assignees {
            meta.assignees = a.clone();
        }
        if let Some(r) = &edit.reviewers {
            meta.reviewers = r.clone();
        }
        if let Some(l) = &edit.labels {
            meta.labels = l.clone();
        }
        Ok(())
    }
    async fn item_timeline(
        &self,
        _: &str,
        key: &ItemKey,
        _: Option<&gitpoulpi_hosting::conversation::PageCursor>,
        _: &gitpoulpi_hosting::conversation::TimelineOpts,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::conversation::TimelinePage> {
        use gitpoulpi_hosting::conversation::*;
        self.note(format!("timeline {}", key.number));
        let who = Actor::new("lee", "lee", ActorKind::User);
        let first = self.host.threads.first().cloned();
        let (thread_id, path, line) = first.map(|t| (t.id, t.path, t.line)).unwrap_or((
            "t1".into(),
            "src/lib.rs".into(),
            Some(2),
        ));
        let comment = Comment {
            id: "t1-1".into(),
            author: who.clone(),
            body: Markup::new("Why change b?", MarkupFlavor::Gfm),
            created_at: "2026-09-29T10:00:00Z".into(),
            updated_at: None,
            edited: false,
            web_url: None,
            reactions: Vec::new(),
            in_reply_to: None,
            discussion_id: Some("t1".into()),
            can_edit: None,
            can_delete: None,
            internal: false,
        };
        Ok(TimelinePage {
            header: ItemHeader {
                key: key.clone(),
                reference: "#1".into(),
                title: "Add the topic".into(),
                state_label: "open".into(),
                open: true,
                author: who,
                body: Markup::new(
                    self.host.description.lock().unwrap().clone(),
                    MarkupFlavor::Gfm,
                ),
                created_at: "2026-09-28T09:00:00Z".into(),
                web_url: "https://gitlab.example.com/g/p/-/merge_requests/1".into(),
                labels: Vec::new(),
            },
            entries: vec![TimelineEntry::Thread(CodeThread {
                id: thread_id,
                path,
                line,
                original_line: line,
                side: DiffSide::New,
                start_line: None,
                resolved: false,
                outdated: false,
                resolvable: true,
                diff_hunk: None,
                comments: vec![comment],
            })],
            older: None,
            total_hint: None,
        })
    }
    async fn pull_request_diff(
        &self,
        _: &str,
        _: u64,
        patch_set: Option<u32>,
        base: Option<u32>,
    ) -> gitpoulpi_hosting::Result<Vec<ApiFileDiff>> {
        self.note(format!("diff ps={patch_set:?} base={base:?}"));
        if self.host.no_code {
            return Err(HostingError::Unsupported("diff".into()));
        }
        let file = |path: &str, patch: &str, adds, dels| ApiFileDiff {
            diff: parse_hunks(path, FileStatus::Modified, patch),
            previous_path: None,
            additions: adds,
            deletions: dels,
            omitted: None,
        };
        Ok(vec![
            file("src/lib.rs", LIB_PATCH, 2, 1),
            file("README.md", README_PATCH, 1, 0),
        ])
    }
    async fn pull_request_commits(
        &self,
        _: &str,
        _: u64,
    ) -> gitpoulpi_hosting::Result<Vec<ApiCommit>> {
        self.note("commits".to_string());
        let commit = |sha: &str, parent: &str, summary: &str| ApiCommit {
            sha: sha.into(),
            parents: vec![parent.into()],
            author: "kai".into(),
            date: "2026-09-28T09:00:00Z".into(),
            summary: summary.into(),
        };
        // Oldest first, as the host lists them.
        Ok(vec![
            commit("1111111aaaa", "0000000", "first step"),
            commit("2222222bbbb", "1111111aaaa", "second step"),
        ])
    }
    /// `src/lib.rs` as the request leaves it: the patch's four lines, then four more the patch does not
    /// show (the whole-file layout reads them).
    async fn file_content(
        &self,
        _: &str,
        path: &str,
        rev: Option<&str>,
    ) -> gitpoulpi_hosting::Result<Option<Vec<u8>>> {
        self.note(format!("file {path} {}", rev.unwrap_or("")));
        Ok((path == "src/lib.rs").then(|| {
            "fn a() {}\nfn b() { 1 }\nfn c() {}\nfn d() {}\nfn e() {}\nfn f() {}\nfn g() {}\nfn h() {}\n"
                .as_bytes()
                .to_vec()
        }))
    }
    async fn commit_diff(&self, _: &str, sha: &str) -> gitpoulpi_hosting::Result<Vec<ApiFileDiff>> {
        self.note(format!("commit_diff {sha}"));
        let (path, patch) = if sha.starts_with("1111111") {
            ("README.md", README_PATCH)
        } else {
            ("src/lib.rs", LIB_PATCH)
        };
        Ok(vec![ApiFileDiff {
            diff: parse_hunks(path, FileStatus::Modified, patch),
            previous_path: None,
            additions: 1,
            deletions: 0,
            omitted: None,
        }])
    }
    async fn submit_change(&self, _: &str, number: u64) -> gitpoulpi_hosting::Result<()> {
        self.note(format!("change-submit {number}"));
        Ok(())
    }
    async fn abandon_change(
        &self,
        _: &str,
        number: u64,
        _: Option<&str>,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!("change-abandon {number}"));
        Ok(())
    }
    async fn reply_to_thread(
        &self,
        _: &str,
        _: u64,
        thread: &str,
        body: &str,
    ) -> gitpoulpi_hosting::Result<ReviewComment> {
        self.note(format!("reply {thread} {body:?}"));
        Ok(ReviewComment {
            id: "new".into(),
            author: "kai".into(),
            body: body.into(),
            created_at: "2026-09-30T10:00:00Z".into(),
            in_reply_to: None,
            web_url: None,
        })
    }
    async fn resolve_thread(
        &self,
        _: &str,
        _: u64,
        thread: &str,
        resolved: bool,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!("resolve {thread} {resolved}"));
        Ok(())
    }
    async fn submit_review(
        &self,
        _: &str,
        _: u64,
        review: &ReviewSubmission,
    ) -> gitpoulpi_hosting::Result<ReviewOutcome> {
        if let Some(why) = self.host.refuse.lock().unwrap().take() {
            return Err(HostingError::Unsupported(why));
        }
        let lines: Vec<String> = review
            .comments
            .iter()
            .map(|c| {
                format!(
                    "{}:{}:{}-{:?}:{}",
                    c.path,
                    c.side.as_str(),
                    c.start_line.unwrap_or(c.line),
                    c.line,
                    c.body
                )
            })
            .collect();
        self.note(format!(
            "submit {} body={:?} head={:?} [{}]",
            review.event.as_str(),
            review.body,
            review.head_sha,
            lines.join("; ")
        ));
        Ok(ReviewOutcome {
            event: review.event,
            comments: review.comments.len(),
            review_id: None,
        })
    }
}

// -- the window ----------------------------------------------------------------------------------------

pub type Opened = (AnyWindowHandle, Entity<Workspace>);

/// Opens the window over `host` and waits until the pull request list shows request 1.
pub fn open(cx: &mut TestAppContext, repo: &FixtureRepo, host: &Host) -> Opened {
    open_as(cx, repo, host, profile())
}

/// [`open`] with the list linked through `integration` (the same id, another provider kind).
pub fn open_as(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    host: &Host,
    integration: gitpoulpi_config::Integration,
) -> Opened {
    open_with_code(cx, repo, host, integration, false)
}

/// [`open_as`]; `from_git`: the review fetches the request's refs from the remote (the remote must hold
/// them) instead of reading the code through the fake host.
pub fn open_with_code(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    host: &Host,
    integration: gitpoulpi_config::Integration,
    from_git: bool,
) -> Opened {
    link_both(repo);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let backend = gitpoulpi_desktop::daemon::Backend::start(repo.root()).unwrap();
    cx.executor().allow_parking();
    let factory: Arc<dyn ClientFactory> = Arc::new(host.clone());
    cx.update(|cx| {
        app::init(
            cx,
            Some(gitpoulpi_config::ConfigPaths::for_dir(prefs.path())),
            &Overrides::default(),
        )
        .unwrap();
        testing::install(factory, Arc::new(move || vec![integration.clone()]), cx);
        // The fake host serves the request's code and the bare remote has no request refs: the review
        // reads its code through the host (`review_git_window` covers the fetch from git).
        if !from_git {
            testing::review_code_from_host(cx);
        }
    });
    std::mem::forget(prefs);
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let ws = opened.1.clone();
    wait_until(cx, "the sections", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.refs
                .read(cx)
                .hosting()
                .read(cx)
                .section_titles()
                .iter()
                .any(|t| t.contains("(1)"))
        })
    });
    // The "All" group starts folded, as in the terminal UI: the request is under it.
    let h = hosting::hosting(cx, &ws);
    h.update(cx, |h, cx| {
        h.select(
            gitpoulpi_link::hosting_rows::HostingList::Pulls,
            gitpoulpi_link::hosting_rows::HostingRow::Group(
                gitpoulpi_link::hosting_rows::PrGroup::All,
            ),
            cx,
        )
    });
    cx.update_window(opened.0, |_, w, cx| h.update(cx, |h, cx| h.activate(w, cx)))
        .unwrap();
    cx.run_until_parked();
    opened
}

/// Points both lists at `g/p` of the profile `corp`, keeping what the file already holds (a draft).
pub fn link_both(repo: &FixtureRepo) {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    let source = gitpoulpi_session::IssuesSource {
        integration: "corp".into(),
        project: "g/p".into(),
        filter: None,
    };
    state.pulls_source = Some(source.clone());
    state.issues_source = Some(source);
    state.save(&path).unwrap();
}

pub fn key(cx: &mut TestAppContext, window: AnyWindowHandle, keys: &'static str) {
    for k in keys.split(' ') {
        cx.update_window(window, |_, w, cx| {
            w.dispatch_keystroke(Keystroke::parse(k).unwrap(), cx);
        })
        .unwrap();
        cx.run_until_parked();
    }
}

pub fn run(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    hosting::run(cx, window, id)
}

/// The window with the review of request 1 open and loaded, its diff built, on the Files page (most tests
/// are about the code; the review itself opens on the Overview, see [`open_review_on_overview`]).
pub fn open_review(cx: &mut TestAppContext, host: &Host, repo: &FixtureRepo) -> Opened {
    let (window, ws) = open_review_on_overview(cx, host, repo);
    view(cx, &ws).update(cx, |v, cx| {
        v.set_tab(gitpoulpi_app::palette::vocab::review::Tab::Files, cx)
    });
    cx.run_until_parked();
    (window, ws)
}

/// [`open_review`] left on the page it opens on (the Overview, as the terminal UI's).
pub fn open_review_on_overview(cx: &mut TestAppContext, host: &Host, repo: &FixtureRepo) -> Opened {
    open_review_on_overview_as(cx, host, repo, profile())
}

/// [`open_review_on_overview`] through `integration`.
pub fn open_review_on_overview_as(
    cx: &mut TestAppContext,
    host: &Host,
    repo: &FixtureRepo,
    integration: gitpoulpi_config::Integration,
) -> Opened {
    let (window, ws) = open_as(cx, repo, host, integration);
    hosting::focus_sections(cx, window, &ws);
    hosting::select_item(cx, &ws, "Add the topic");
    key(cx, window, "enter");
    wait_until(cx, "the review", |cx| {
        let Some(v) = review(cx, &ws) else {
            return false;
        };
        v.read_with(cx, |v, cx| {
            v.loaded().is_some() && v.diff().read(cx).row_count() > 0
        })
    });
    (window, ws)
}

pub fn review(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Option<Entity<ReviewView>> {
    ws.read_with(cx, |ws, _| ws.review().cloned())
}

pub fn view(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Entity<ReviewView> {
    review(cx, ws).expect("a review is open")
}

/// Puts the keyboard on the review's list side.
pub fn focus_review(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let v = view(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let h = v.read(cx).focus_handle(cx);
        h.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Moves the diff's cursor onto line `line` of the new side.
pub fn go_to(cx: &mut TestAppContext, ws: &Entity<Workspace>, line: u32) {
    let v = view(cx, ws);
    let diff = v.read_with(cx, |v, _| v.diff().clone());
    let found = diff.update(cx, |d, cx| d.go_to_line(DiffSide::New, line, cx));
    assert!(found, "line {line} is in the diff");
    cx.run_until_parked();
}

pub fn type_composer(
    cx: &mut TestAppContext,
    window: AnyWindowHandle,
    ws: &Entity<Workspace>,
    text: &str,
) {
    let v = view(cx, ws);
    cx.update_window(window, |_, w, cx| {
        v.update(cx, |v, cx| v.set_composer_text(text, w, cx))
    })
    .unwrap();
    cx.run_until_parked();
}

pub fn send(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    let v = view(cx, ws);
    cx.update_window(window, |_, w, cx| v.update(cx, |v, cx| v.send(w, cx)))
        .unwrap();
    cx.run_until_parked();
}

pub fn answer_question(cx: &mut TestAppContext, window: AnyWindowHandle, ix: usize) {
    let done = cx
        .update_window(window, |_, w, cx| {
            gitpoulpi_desktop::dialogs::answer_open(ix, w, cx)
        })
        .unwrap();
    assert!(done, "a question is open");
    cx.run_until_parked();
}

/// What the draft file holds for request 1, read as the terminal UI would.
pub fn stored(repo: &FixtureRepo) -> gitpoulpi_session::ReviewDraft {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
    state
        .reviews
        .get(&gitpoulpi_session::ReviewDraft::key("corp", "g/p", 1))
        .cloned()
        .unwrap_or_default()
}

pub fn notice(cx: &mut TestAppContext) -> String {
    cx.update(|cx| {
        gitpoulpi_desktop::commands::status::current(cx)
            .map(|t| t.to_string())
            .unwrap_or_default()
    })
}
