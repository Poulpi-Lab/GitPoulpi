//! Helpers shared by the hosting window tests: a fake host (a `ClientFactory` that never opens a socket, with
//! a conversation, comments and creations that are recorded), the fixture repository with a local bare
//! repository as its remote, the window, and the choosers, menus and forms of the hosting sections.
#![allow(dead_code, unused_imports)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use gitpoulpi_config::{Integration, IntegrationKind};
use gitpoulpi_desktop::app::{self, Overrides, Workspace};
use gitpoulpi_desktop::commands::picker;
use gitpoulpi_desktop::hosting::testing;
use gitpoulpi_hosting::conversation::{
    Actor, ActorKind, Comment, ConversationCaps, IdentityKind, ItemHeader, ItemKey, ItemKind,
    Markup, MarkupFlavor, PageCursor, PostingIdentity, TimelineEntry, TimelineOpts, TimelinePage,
    TokenSource,
};
use gitpoulpi_hosting::{
    CreatedIssue, CreatedPullRequest, Error as HostingError, HostedProject, HostedSshKey,
    HostingClient, IssueFilter, IssueSummary, NewIssue, NewPullRequest, PrFilter, PullRequestState,
    PullRequestSummary,
};
use gitpoulpi_link::hosting_task::fake::{issue, pr, project};
use gitpoulpi_link::hosting_task::ClientFactory;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, Keystroke, TestAppContext};

#[path = "../refs_ops_common/mod.rs"]
pub mod refs;
pub use refs::{dialog_open, form, form_error, head, notice, said, submit, type_into, wait_until};

pub type Log = Arc<Mutex<Vec<String>>>;

pub fn profile() -> Integration {
    Integration::new(
        "corp",
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
    )
}

/// What the fake host knows.
#[derive(Clone)]
pub struct Host {
    pub prs: Vec<PullRequestSummary>,
    pub issues: Vec<IssueSummary>,
    pub projects: Vec<HostedProject>,
    pub newest: Vec<TimelineEntry>,
    pub older: Vec<TimelineEntry>,
    /// The host offers a conversation for its items.
    pub readable: bool,
    /// Every call the host saw: `prs ...`, `issues ...`, `post ...`, `create_issue ...`.
    pub seen: Log,
    /// The people, labels and milestones of the project, and what the item carries now (the metadata
    /// pickers' candidates and checked rows).
    pub members: Vec<(String, String)>,
    pub labels: Vec<(String, String)>,
    pub milestones: Vec<(u64, String)>,
    pub current: gitpoulpi_hosting::ItemMeta,
    /// The host refuses to change an issue's state (a refused board move).
    pub refuse_state: bool,
    /// The host refuses to create an issue and to edit an item's people, labels or milestone.
    pub refuse_writes: bool,
    /// While set, a change of state waits (a move in flight).
    pub hold_state: Arc<std::sync::atomic::AtomicBool>,
    /// The types and lists the New issue form of Jira, Trello and the like offers.
    pub options: gitpoulpi_hosting::IssueCreateOptions,
    /// The board's columns are labels (GitLab, GitHub): "Set Column Labels" applies.
    pub label_board: bool,
    /// The request the host reports for the checked-out branch (the toolbar's chip).
    pub head_pr: Option<PullRequestSummary>,
    /// While set, reading a conversation fails as an unreachable host does (a transport error).
    pub offline: Arc<std::sync::atomic::AtomicBool>,
    /// The description of every item, as the host has it now (a task tick writes it back).
    pub description: Arc<Mutex<String>>,
    /// The comments' texts the host was given since (`edit_item_comment`), by id.
    pub edited: Arc<Mutex<Vec<(String, String)>>>,
    /// What the host lets a conversation do.
    pub caps: fn(ItemKind) -> ConversationCaps,
}

/// The description of the mock host's GitHub request #9 and GitLab request !58 (`xtask::mock_host`): a
/// two-item task list, the first open, the second done.
pub const TASK_DESCRIPTION: &str =
    "Adds the **moons** column, see #7.\n\n- [ ] sorted by planet\n- [x] tested";

impl Host {
    pub fn new() -> Self {
        let mut p1 = pr(1, "topic", PullRequestState::Open);
        p1.title = "Add the topic".into();
        Self {
            prs: vec![p1, pr(2, "other", PullRequestState::Open)],
            issues: vec![issue(10), issue(11)],
            projects: vec![project("g/p"), project("g/q")],
            newest: vec![
                TimelineEntry::Comment(comment(
                    "c3",
                    "kai",
                    "Newest comment\nsecond line",
                    Some("d1"),
                )),
                TimelineEntry::Comment(comment("c4", "lee", "A comment of somebody else", None)),
            ],
            older: vec![TimelineEntry::Comment(comment(
                "c1",
                "kai",
                "An older comment",
                None,
            ))],
            readable: true,
            seen: Arc::default(),
            members: vec![
                ("kai".into(), "Kai Lee".into()),
                ("lee".into(), "Lee Park".into()),
                ("sam".into(), String::new()),
            ],
            labels: vec![
                ("bug".into(), "d73a4a".into()),
                ("docs".into(), "0075ca".into()),
            ],
            milestones: vec![(1, "v1".into()), (2, "v2".into())],
            current: gitpoulpi_hosting::ItemMeta {
                assignees: vec!["kai".into()],
                labels: vec!["bug".into()],
                ..Default::default()
            },
            refuse_state: false,
            refuse_writes: false,
            hold_state: Arc::default(),
            options: Default::default(),
            label_board: false,
            head_pr: None,
            offline: Arc::default(),
            description: Arc::new(Mutex::new("The description of the item".into())),
            edited: Arc::default(),
            caps: ConversationCaps::github,
        }
    }

    /// The fake whose items carry [`TASK_DESCRIPTION`].
    pub fn with_tasks() -> Self {
        let host = Self::new();
        *host.description.lock().unwrap() = TASK_DESCRIPTION.into();
        host
    }

    /// The description as the host has it now.
    pub fn description(&self) -> String {
        self.description.lock().unwrap().clone()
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

pub fn comment(id: &str, who: &str, text: &str, discussion: Option<&str>) -> Comment {
    Comment {
        id: id.into(),
        author: Actor::new(who, who, ActorKind::User),
        body: Markup::new(text, MarkupFlavor::Gfm),
        created_at: "2026-09-29T10:00:00Z".into(),
        updated_at: None,
        edited: false,
        reactions: Vec::new(),
        in_reply_to: None,
        discussion_id: discussion.map(str::to_string),
        internal: false,
        can_edit: Some(true),
        can_delete: Some(true),
        web_url: Some(format!("https://gitlab.example.com/g/p/-/notes/{id}")),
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

#[async_trait]
impl HostingClient for Client {
    fn integration(&self) -> &Integration {
        &self.integration
    }
    async fn list_projects(&self) -> gitpoulpi_hosting::Result<Vec<HostedProject>> {
        self.note("projects".into());
        Ok(self.host.projects.clone())
    }
    async fn list_ssh_keys(&self) -> gitpoulpi_hosting::Result<Vec<HostedSshKey>> {
        Ok(Vec::new())
    }
    async fn upload_ssh_key(&self, _: &str, _: &str) -> gitpoulpi_hosting::Result<HostedSshKey> {
        Err(HostingError::Unsupported("upload".into()))
    }
    async fn create_pull_request(
        &self,
        req: &NewPullRequest,
    ) -> gitpoulpi_hosting::Result<CreatedPullRequest> {
        self.note(format!(
            "create_pr {} {}->{} {:?} draft={}",
            req.project, req.source_branch, req.target_branch, req.title, req.draft
        ));
        self.note(format!(
            "pr_extra from={:?} assignees={:?} reviewers={:?} labels={:?} milestone={:?}",
            req.source_project, req.assignees, req.reviewers, req.labels, req.milestone
        ));
        Ok(CreatedPullRequest {
            number: 7,
            web_url: "https://gitlab.example.com/g/p/-/merge_requests/7".into(),
            warning: None,
        })
    }
    async fn list_pull_requests(
        &self,
        project: &str,
        filter: &PrFilter,
    ) -> gitpoulpi_hosting::Result<Vec<PullRequestSummary>> {
        self.note(format!("prs {project} {:?}", filter.state));
        Ok(self.host.prs.clone())
    }
    async fn pull_request_for_branch(
        &self,
        _: &str,
        _: &str,
    ) -> gitpoulpi_hosting::Result<Option<PullRequestSummary>> {
        Ok(self.host.head_pr.clone())
    }
    async fn list_issues(
        &self,
        project: &str,
        filter: &IssueFilter,
    ) -> gitpoulpi_hosting::Result<Vec<IssueSummary>> {
        self.note(format!("issues {project} {:?}", filter.state));
        // Like a host: the state asked for picks the issues (the default list is the open ones).
        Ok(self
            .host
            .issues
            .iter()
            .filter(|i| match filter.state {
                gitpoulpi_hosting::StateFilter::All => true,
                gitpoulpi_hosting::StateFilter::Open => {
                    i.state == gitpoulpi_hosting::IssueState::Open
                }
                gitpoulpi_hosting::StateFilter::Closed => {
                    i.state == gitpoulpi_hosting::IssueState::Closed
                }
            })
            .cloned()
            .collect())
    }
    fn board_source(&self) -> gitpoulpi_hosting::board::BoardSource {
        if self.host.label_board {
            gitpoulpi_hosting::board::BoardSource::Labels
        } else {
            gitpoulpi_hosting::board::BoardSource::OpenClosed
        }
    }
    async fn issue_create_options(
        &self,
        project: &str,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::IssueCreateOptions> {
        self.note(format!("issue_options {project}"));
        Ok(self.host.options.clone())
    }
    async fn create_issue(&self, req: &NewIssue) -> gitpoulpi_hosting::Result<CreatedIssue> {
        self.note(format!(
            "create_issue {} {:?} {:?} {:?}",
            req.project, req.title, req.body, req.labels
        ));
        self.note(format!(
            "issue_extra assignees={:?} milestone={:?} type={:?} list={:?}",
            req.assignees, req.milestone, req.issue_type, req.list_id
        ));
        if self.host.refuse_writes {
            return Err(HostingError::Unsupported("the host said no".into()));
        }
        Ok(CreatedIssue {
            number: 12,
            web_url: "https://gitlab.example.com/g/p/-/issues/12".into(),
            reference: "#12".into(),
        })
    }
    fn conversation_caps(&self, kind: ItemKind) -> ConversationCaps {
        if !self.host.readable {
            return ConversationCaps::NONE;
        }
        (self.host.caps)(kind)
    }
    async fn posting_identity(&self, _: &str) -> gitpoulpi_hosting::Result<PostingIdentity> {
        Ok(PostingIdentity::new(
            Some("kai".into()),
            IdentityKind::PersonalToken,
            TokenSource::Profile { id: "corp".into() },
        ))
    }
    async fn item_timeline(
        &self,
        _: &str,
        key: &ItemKey,
        older: Option<&PageCursor>,
        _: &TimelineOpts,
    ) -> gitpoulpi_hosting::Result<TimelinePage> {
        self.note(format!(
            "timeline {} {}",
            key.number,
            older.map_or("newest", |_| "older")
        ));
        if self.host.offline.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(HostingError::Http("connection refused".into()));
        }
        let header = ItemHeader {
            key: key.clone(),
            reference: format!("#{}", key.number),
            title: "The conversation".into(),
            state_label: "open".into(),
            open: true,
            author: Actor::new("kai", "kai", ActorKind::User),
            body: Markup::new(self.host.description(), MarkupFlavor::Gfm),
            created_at: "2026-09-28T09:00:00Z".into(),
            web_url: format!("https://gitlab.example.com/g/p/-/issues/{}", key.number),
            labels: vec!["bug".into()],
        };
        // A comment the host was given a new text for answers that text.
        let edited = self.host.edited.lock().unwrap().clone();
        let fresh = |entries: &[TimelineEntry]| -> Vec<TimelineEntry> {
            let mut entries = entries.to_vec();
            for e in &mut entries {
                let comments: Vec<&mut Comment> = match e {
                    TimelineEntry::Comment(c) => vec![c],
                    TimelineEntry::Thread(t) => t.comments.iter_mut().collect(),
                    _ => Vec::new(),
                };
                for c in comments {
                    if let Some((_, text)) = edited.iter().rev().find(|(id, _)| *id == c.id) {
                        c.body.text = text.clone();
                    }
                }
            }
            entries
        };
        Ok(match older {
            Some(_) => TimelinePage {
                header,
                entries: fresh(&self.host.older),
                older: None,
                total_hint: None,
            },
            None => TimelinePage {
                header,
                entries: fresh(&self.host.newest),
                older: Some(PageCursor("c1".into())),
                total_hint: Some(3),
            },
        })
    }
    async fn project_members(
        &self,
        project: &str,
        _: &str,
    ) -> gitpoulpi_hosting::Result<Vec<gitpoulpi_hosting::HostedUser>> {
        self.note(format!("members {project}"));
        Ok(self
            .host
            .members
            .iter()
            .map(|(login, name)| gitpoulpi_hosting::HostedUser {
                login: login.clone(),
                name: name.clone(),
                id: login.clone(),
                web_url: None,
            })
            .collect())
    }
    async fn project_labels(
        &self,
        project: &str,
    ) -> gitpoulpi_hosting::Result<Vec<gitpoulpi_hosting::HostedLabel>> {
        self.note(format!("labels {project}"));
        Ok(self
            .host
            .labels
            .iter()
            .map(|(name, color)| gitpoulpi_hosting::HostedLabel {
                name: name.clone(),
                color: color.clone(),
                description: String::new(),
            })
            .collect())
    }
    async fn project_milestones(
        &self,
        project: &str,
    ) -> gitpoulpi_hosting::Result<Vec<gitpoulpi_hosting::HostedMilestone>> {
        self.note(format!("milestones {project}"));
        Ok(self
            .host
            .milestones
            .iter()
            .map(|(id, title)| gitpoulpi_hosting::HostedMilestone {
                id: *id,
                title: title.clone(),
                due_on: None,
                state: "open".into(),
            })
            .collect())
    }
    async fn item_meta(
        &self,
        project: &str,
        number: u64,
        _: gitpoulpi_hosting::MetaKind,
    ) -> gitpoulpi_hosting::Result<gitpoulpi_hosting::ItemMeta> {
        self.note(format!("item_meta {project} {number}"));
        Ok(self.host.current.clone())
    }
    async fn update_issue(
        &self,
        project: &str,
        number: u64,
        edit: &gitpoulpi_hosting::IssueEdit,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!(
            "update_issue {project} {number} assignees={:?} labels={:?} milestone={:?}",
            edit.assignees, edit.labels, edit.milestone
        ));
        if self.host.refuse_writes {
            return Err(HostingError::Unsupported("the host said no".into()));
        }
        Ok(())
    }
    async fn update_pull_request(
        &self,
        project: &str,
        number: u64,
        edit: &gitpoulpi_hosting::PrEdit,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!(
            "update_pr {project} {number} assignees={:?} reviewers={:?} labels={:?} milestone={:?}",
            edit.assignees, edit.reviewers, edit.labels, edit.milestone
        ));
        Ok(())
    }
    async fn set_issue_state(
        &self,
        project: &str,
        number: u64,
        closed: bool,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!(
            "set_issue_state {project} {number} closed={closed}"
        ));
        while self
            .host
            .hold_state
            .load(std::sync::atomic::Ordering::SeqCst)
        {
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        if self.host.refuse_state {
            return Err(HostingError::Unsupported("the host said no".into()));
        }
        Ok(())
    }
    async fn set_issue_status(
        &self,
        project: &str,
        number: u64,
        status: &str,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!("set_issue_status {project} {number} {status}"));
        Ok(())
    }
    async fn post_item_comment(
        &self,
        _: &str,
        key: &ItemKey,
        body: &str,
        internal: bool,
    ) -> gitpoulpi_hosting::Result<Comment> {
        self.note(format!("post {} {body:?} internal={internal}", key.number));
        Ok(comment("new", "kai", body, None))
    }
    async fn reply_in_discussion(
        &self,
        _: &str,
        key: &ItemKey,
        discussion: &str,
        body: &str,
    ) -> gitpoulpi_hosting::Result<Comment> {
        self.note(format!("reply {} {discussion} {body:?}", key.number));
        Ok(comment("new", "kai", body, Some(discussion)))
    }
    async fn edit_item_comment(
        &self,
        _: &str,
        key: &ItemKey,
        id: &str,
        body: &str,
    ) -> gitpoulpi_hosting::Result<Comment> {
        self.note(format!("edit {} {id} {body:?}", key.number));
        self.host
            .edited
            .lock()
            .unwrap()
            .push((id.to_string(), body.to_string()));
        Ok(comment(id, "kai", body, None))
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
    async fn delete_item_comment(
        &self,
        _: &str,
        key: &ItemKey,
        id: &str,
    ) -> gitpoulpi_hosting::Result<()> {
        self.note(format!("delete {} {id}", key.number));
        Ok(())
    }
}

// -- the fixture and the window ------------------------------------------------------------------------

/// A repository on `topic` (pushed, tracking its remote twin), with a local bare repository as `origin`.
/// The status line says a hosting request failed and the Activity Log has its error entry holding `words`
/// (the terminal UI's `report_problem` for a hosting request).
pub fn failed_with(cx: &mut TestAppContext, ws: &Entity<Workspace>, words: &str) -> bool {
    let title = gitpoulpi_i18n::msg::failure_card::TITLE_HOSTING.get();
    notice(cx, ws).starts_with(title) && hosting_entry(cx, ws, words)
}

/// The Activity Log has a "Hosting request failed" error entry holding `words`.
pub fn hosting_entry(cx: &mut TestAppContext, ws: &Entity<Workspace>, words: &str) -> bool {
    let title = gitpoulpi_i18n::msg::failure_card::TITLE_HOSTING.get();
    ws.read_with(cx, |ws, _| ws.backend().host().feed())
        .iter()
        .any(|e| e.title == title && e.details.iter().any(|d| d.contains(words)))
}

pub fn repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .commit_file("a.txt", "a\n", "add a")
        .unwrap()
        .with_origin()
        .unwrap()
        .push("HEAD:refs/heads/main")
        .unwrap()
        .track("main", "origin")
        .unwrap()
        .branch("topic")
        .unwrap()
        .commit_file("t.txt", "t\n", "topic work")
        .unwrap()
        .push("topic")
        .unwrap()
        .checkout("main")
        .unwrap()
        .build();
    repo.git(&["branch", "--set-upstream-to=origin/topic", "topic"]);
    repo.git(&["checkout", "topic"]);
    repo
}

/// Points both lists at `g/p` of the profile `corp`, as a user would have chosen once.
pub fn link_both(repo: &FixtureRepo) {
    let path = gitpoulpi_link::repo_state_path::repo_state_path(repo.root());
    let mut state = gitpoulpi_session::RepoState::default();
    let source = gitpoulpi_session::IssuesSource {
        integration: "corp".into(),
        project: "g/p".into(),
        filter: None,
    };
    state.pulls_source = Some(source.clone());
    state.issues_source = Some(source);
    state.save(&path).unwrap();
}

pub type Opened = (AnyWindowHandle, Entity<Workspace>);

/// Opens the window over `host` and waits until the sections have listed what the host knows.
pub fn open(cx: &mut TestAppContext, repo: &FixtureRepo, host: &Host, linked: bool) -> Opened {
    open_with(cx, repo, host, linked, vec![profile()])
}

/// [`open`] with these profiles instead of the one GitLab profile.
pub fn open_with(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    host: &Host,
    linked: bool,
    profiles: Vec<Integration>,
) -> Opened {
    open_with_ui(cx, repo, host, linked, profiles, "")
}

/// [`open_with`] with lines in the `[ui]` table of the window's `desktop.toml`.
pub fn open_with_ui(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    host: &Host,
    linked: bool,
    profiles: Vec<Integration>,
    ui_toml: &str,
) -> Opened {
    open_with_config(cx, repo, host, linked, profiles, ui_toml, &[])
}

/// [`open_with_ui`] with these profiles written in `config.toml` (what Settings lists).
pub fn open_with_config(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    host: &Host,
    linked: bool,
    profiles: Vec<Integration>,
    ui_toml: &str,
    stored: &[Integration],
) -> Opened {
    if linked {
        link_both(repo);
    }
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    if !ui_toml.is_empty() {
        std::fs::write(
            prefs.path().join("desktop.toml"),
            format!("[ui]\n{ui_toml}\n"),
        )
        .unwrap();
    }
    if !stored.is_empty() {
        let file = gitpoulpi_config::ConfigPaths::for_dir(prefs.path()).config_file();
        std::fs::write(&file, "").unwrap();
        gitpoulpi_config::set_list_in_file(&file, "integrations", stored).unwrap();
    }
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
        testing::install(factory, Arc::new(move || profiles.clone()), cx);
    });
    std::mem::forget(prefs);
    let opened = cx.update(|cx| app::open_main_window(backend, cx).unwrap());
    let ws = opened.1.clone();
    wait_until(cx, "the sections", |cx| {
        ws.read_with(cx, |ws, cx| {
            let sections = ws.refs.read(cx).hosting().read(cx).section_titles();
            if linked {
                sections.len() == 2 && sections.iter().all(|s| !s.contains("(0)"))
            } else {
                !sections.is_empty()
            }
        })
    });
    opened
}

pub fn run(cx: &mut TestAppContext, window: AnyWindowHandle, id: &'static str) {
    refs::run(cx, window, id)
}

pub fn hosting(
    cx: &mut TestAppContext,
    ws: &Entity<Workspace>,
) -> Entity<gitpoulpi_desktop::panels::hosting::HostingSections> {
    ws.read_with(cx, |ws, cx| ws.refs.read(cx).hosting().clone())
}

/// Puts the keyboard on the hosting sections.
pub fn focus_sections(cx: &mut TestAppContext, window: AnyWindowHandle, ws: &Entity<Workspace>) {
    use gpui_kit::Focusable as _;
    let h = hosting(cx, ws);
    cx.update_window(window, |_, w, cx| {
        let handle = h.read(cx).focus_handle(cx);
        handle.focus(w, cx);
    })
    .unwrap();
    cx.run_until_parked();
}

/// Moves the sections' cursor onto the item whose text contains `text`.
pub fn select_item(cx: &mut TestAppContext, ws: &Entity<Workspace>, text: &str) {
    let h = hosting(cx, ws);
    let (list, row) = h
        .read_with(cx, |h, _| h.find_item(text))
        .unwrap_or_else(|| panic!("{text} is listed"));
    h.update(cx, |h, cx| h.select(list, row, cx));
    frames_for(cx);
}

fn frames_for(cx: &mut TestAppContext) {
    cx.run_until_parked();
}

pub fn item_labels(
    cx: &mut TestAppContext,
    ws: &Entity<Workspace>,
    list: gitpoulpi_link::hosting_rows::HostingList,
) -> Vec<String> {
    hosting(cx, ws).read_with(cx, |h, _| h.item_labels(list))
}

/// The open list of a field (the filter or the provider of a section), if any.
fn open_combo(
    cx: &mut TestAppContext,
) -> Option<Entity<gitpoulpi_desktop::combo_popup::ComboPopup>> {
    cx.update(|cx| gitpoulpi_desktop::combo_popup::current(cx))
}

/// Chooses the row of the open chooser whose label contains `text`: a field's list by a click on the row,
/// else the searchable chooser.
pub fn choose(cx: &mut TestAppContext, window: AnyWindowHandle, text: &str) {
    if let Some(combo) = open_combo(cx) {
        let (prefix, at) = combo.read_with(cx, |c, _| {
            (
                c.prefix(),
                c.rows()
                    .iter()
                    .position(|r| r.label.to_lowercase().contains(&text.to_lowercase())),
            )
        });
        let at = at.unwrap_or_else(|| panic!("{text} is offered"));
        let sel: &'static str = Box::leak(format!("{prefix}-row-{at}").into_boxed_str());
        let mut v = gpui_kit::VisualTestContext::from_window(window, cx);
        v.run_until_parked();
        let row = v.debug_bounds(sel).expect("the row is drawn");
        v.simulate_click(row.center(), gpui_kit::Modifiers::default());
        v.run_until_parked();
        return;
    }
    let p = cx
        .update(|cx| picker::current(cx))
        .expect("a chooser is open");
    cx.update_window(window, |_, w, cx| {
        p.update(cx, |p, cx| p.set_query(text, w, cx))
    })
    .unwrap();
    let found = p.read_with(cx, |p, _| p.rows().first().map(|r| r.label.to_string()));
    assert!(
        found
            .as_deref()
            .is_some_and(|l| l.to_lowercase().contains(&text.to_lowercase())),
        "{text} is offered, the first row is {found:?}"
    );
    cx.update_window(window, |_, w, cx| p.update(cx, |p, cx| p.confirm(w, cx)))
        .unwrap();
    cx.run_until_parked();
}

pub fn chooser_labels(cx: &mut TestAppContext) -> Vec<String> {
    if let Some(combo) = open_combo(cx) {
        return combo.read_with(cx, |c, _| {
            c.rows().iter().map(|r| r.label.clone()).collect()
        });
    }
    let p = cx
        .update(|cx| picker::current(cx))
        .expect("a chooser is open");
    p.read_with(cx, |p, _| {
        p.rows().iter().map(|r| r.label.to_string()).collect()
    })
}

/// The open ref menu's labels.
pub fn menu_labels(cx: &mut TestAppContext, ws: &Entity<Workspace>) -> Vec<String> {
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open");
    menu.read_with(cx, |m, _| m.labels())
}

pub fn menu_run(cx: &mut TestAppContext, ws: &Entity<Workspace>, label: &str) {
    let menu = ws
        .read_with(cx, |ws, _| ws.ref_menu().cloned())
        .expect("a menu is open");
    let at = menu
        .read_with(cx, |m, _| m.labels().iter().position(|l| l.contains(label)))
        .unwrap_or_else(|| panic!("{label} in the menu"));
    menu.update(cx, |m, cx| m.activate(at, cx));
    cx.run_until_parked();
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
