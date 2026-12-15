//! The tick flow over a fake host, and what each host's "edit the
//! description" sends, over a recorded transport: nothing opens a socket.

use std::sync::{Arc, Mutex};

use super::*;
use crate::client::{client_for, CreatedPullRequest, NewPullRequest};
use crate::conversation::{Actor, ActorKind, CodeThread, ItemHeader, Markup, TimelinePage, WINDOW};
use crate::http::{Method, RecordedTransport};
use crate::integration::{Integration, IntegrationKind};
use crate::project::{HostedProject, HostedSshKey};
use crate::review::model::DiffSide;
use crate::{Error, Result};

fn block_on<F: std::future::Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(f)
}

fn comment(id: &str, body: &str, can_edit: Option<bool>) -> Comment {
    Comment {
        id: id.into(),
        author: Actor::new("tomas", "tomas", ActorKind::User),
        body: Markup::new(body, MarkupFlavor::Gfm),
        created_at: "2026-10-11T08:00:00Z".into(),
        updated_at: None,
        edited: false,
        reactions: Vec::new(),
        in_reply_to: None,
        discussion_id: None,
        internal: false,
        can_edit,
        can_delete: None,
        web_url: None,
    }
}

/// A host with one pull request: its description, a plain comment `c1`, a
/// code thread holding `c2`, and `c-old` in the window before the newest.
/// Writes change what the next read answers, like a real host.
struct Fake {
    integration: Integration,
    caps: ConversationCaps,
    description: Mutex<String>,
    flavor: MarkupFlavor,
    comments: Mutex<Vec<(String, String)>>,
    writes: Mutex<Vec<(String, String)>>,
    refuse: bool,
}

impl Fake {
    fn new(description: &str) -> Self {
        Self {
            integration: Integration::new("f", IntegrationKind::Github, "https://github.com"),
            caps: ConversationCaps::github(ItemKind::PullRequest),
            description: Mutex::new(description.into()),
            flavor: MarkupFlavor::Gfm,
            comments: Mutex::new(vec![
                ("c1".into(), "- [ ] read\n- [x] write".into()),
                ("c2".into(), "* [ ] in a thread".into()),
                ("c-old".into(), "+ [x] long ago".into()),
            ]),
            writes: Mutex::new(Vec::new()),
            refuse: false,
        }
    }

    fn body_of(&self, id: &str) -> String {
        self.comments
            .lock()
            .unwrap()
            .iter()
            .find(|(i, _)| i == id)
            .map(|(_, b)| b.clone())
            .unwrap()
    }

    fn writes(&self) -> Vec<(String, String)> {
        self.writes.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl HostingClient for Fake {
    fn integration(&self) -> &Integration {
        &self.integration
    }
    async fn list_projects(&self) -> Result<Vec<HostedProject>> {
        Ok(vec![])
    }
    async fn list_ssh_keys(&self) -> Result<Vec<HostedSshKey>> {
        Ok(vec![])
    }
    async fn upload_ssh_key(&self, _: &str, _: &str) -> Result<HostedSshKey> {
        unreachable!()
    }
    async fn create_pull_request(&self, _: &NewPullRequest) -> Result<CreatedPullRequest> {
        unreachable!()
    }
    fn conversation_caps(&self, kind: ItemKind) -> ConversationCaps {
        if kind == ItemKind::PullRequest {
            self.caps.clone()
        } else {
            ConversationCaps::github(kind)
        }
    }
    async fn item_timeline(
        &self,
        _project: &str,
        key: &ItemKey,
        older: Option<&PageCursor>,
        _opts: &TimelineOpts,
    ) -> Result<TimelinePage> {
        let body = |id: &str| self.body_of(id);
        let mut c1 = comment("c1", &body("c1"), None);
        c1.body.flavor = self.flavor;
        let entries = if older.is_some() {
            vec![TimelineEntry::Comment(comment(
                "c-old",
                &body("c-old"),
                None,
            ))]
        } else {
            vec![
                TimelineEntry::Comment(c1),
                TimelineEntry::Thread(CodeThread {
                    id: "t1".into(),
                    path: "src/a.rs".into(),
                    line: Some(3),
                    original_line: Some(3),
                    side: DiffSide::New,
                    start_line: None,
                    resolved: false,
                    outdated: false,
                    resolvable: true,
                    diff_hunk: None,
                    comments: vec![comment("c2", &body("c2"), Some(true))],
                }),
                TimelineEntry::Comment(comment("c-theirs", "- [ ] locked", Some(false))),
            ]
        };
        Ok(TimelinePage {
            header: ItemHeader {
                key: key.clone(),
                reference: "#9".into(),
                title: "T".into(),
                state_label: "open".into(),
                open: true,
                author: Actor::unknown(),
                body: Markup::new(self.description.lock().unwrap().clone(), self.flavor),
                created_at: String::new(),
                web_url: String::new(),
                labels: Vec::new(),
            },
            entries,
            older: older.is_none().then(|| PageCursor("p2".into())),
            total_hint: Some(WINDOW as u32),
        })
    }
    async fn edit_item_comment(
        &self,
        _project: &str,
        _key: &ItemKey,
        comment_id: &str,
        body: &str,
    ) -> Result<Comment> {
        if self.refuse {
            return Err(Error::Forbidden {
                what: "editing a comment".into(),
                detail: "no".into(),
            });
        }
        self.writes
            .lock()
            .unwrap()
            .push((comment_id.into(), body.into()));
        for (id, b) in self.comments.lock().unwrap().iter_mut() {
            if id == comment_id {
                *b = body.to_string();
            }
        }
        Ok(comment(comment_id, body, None))
    }
    async fn edit_pull_request_body(&self, _project: &str, _number: u64, body: &str) -> Result<()> {
        if self.refuse {
            return Err(Error::Forbidden {
                what: "editing a description".into(),
                detail: "no".into(),
            });
        }
        self.writes
            .lock()
            .unwrap()
            .push(("description".into(), body.into()));
        *self.description.lock().unwrap() = body.to_string();
        Ok(())
    }
}

fn pr() -> ItemKey {
    ItemKey::pull_request(9)
}

fn tick(target: TaskTarget, index: usize, text: &str, checked: bool) -> TaskToggle {
    TaskToggle {
        target,
        index,
        expect: Some(TaskExpect {
            text: text.into(),
            checked: Some(checked),
        }),
        to: Some(!checked),
    }
}

const DESC: &str = "Adds the moons.\n\n```\n- [ ] not a task\n```\n- [ ] sorted\n- [x] tested\n";

#[test]
fn a_description_item_is_ticked_and_ticking_it_again_gives_the_text_back() {
    let host = Fake::new(DESC);
    let done = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(TaskTarget::Description, 0, "sorted", false),
    ))
    .unwrap();
    assert!(done.changed && done.item.checked);
    assert_eq!(done.body, DESC.replace("- [ ] sorted", "- [x] sorted"));
    assert_eq!(
        host.writes(),
        [("description".to_string(), done.body.clone())]
    );
    // The fenced box was not counted and not changed.
    assert!(done.body.contains("- [ ] not a task"));
    // The way back: the same item, ticked again.
    let back = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(TaskTarget::Description, 0, "sorted", true),
    ))
    .unwrap();
    assert_eq!(back.body, DESC);
}

#[test]
fn comments_are_found_in_threads_and_in_older_windows() {
    let host = Fake::new(DESC);
    let in_thread = TaskTarget::Comment { id: "c2".into() };
    let done = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(in_thread, 0, "in a thread", false),
    ))
    .unwrap();
    assert_eq!(done.body, "* [x] in a thread");
    assert!(done.comment.is_some());
    let old = TaskTarget::Comment { id: "c-old".into() };
    let done = block_on(toggle(&host, "o/r", &pr(), &tick(old, 0, "long ago", true))).unwrap();
    assert_eq!(done.body, "+ [ ] long ago");
    let gone = TaskTarget::Comment {
        id: "c-none".into(),
    };
    assert!(matches!(
        block_on(toggle(&host, "o/r", &pr(), &tick(gone, 0, "x", false))),
        Err(TaskError::NoComment(id)) if id == "c-none"
    ));
}

#[test]
fn a_concurrent_edit_is_refused_and_nothing_is_written() {
    let host = Fake::new(DESC);
    // Someone inserted an item above the one the user saw.
    *host.description.lock().unwrap() = "- [ ] review\n- [ ] sorted\n- [x] tested".into();
    let err = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(TaskTarget::Description, 0, "sorted", false),
    ))
    .unwrap_err();
    assert!(matches!(&err, TaskError::Changed { index: 0, now } if now.text == "review"));
    assert!(err.to_string().contains("nothing was written"), "{err}");
    // Someone ticked it first.
    let c1 = TaskTarget::Comment { id: "c1".into() };
    let err = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(c1.clone(), 1, "write", false),
    ));
    assert!(matches!(err, Err(TaskError::Changed { .. })));
    // The item is gone.
    let err = block_on(toggle(&host, "o/r", &pr(), &tick(c1, 5, "write", false)));
    assert!(matches!(err, Err(TaskError::Gone { index: 5, count: 2 })));
    assert!(host.writes().is_empty());
}

#[test]
fn asking_for_the_state_the_item_has_sends_nothing() {
    let host = Fake::new(DESC);
    let done = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &TaskToggle {
            target: TaskTarget::Description,
            index: 1,
            expect: None,
            to: Some(true),
        },
    ))
    .unwrap();
    assert!(!done.changed && done.item.checked);
    assert_eq!(done.body, DESC);
    assert!(host.writes().is_empty());
}

#[test]
fn what_the_host_or_the_item_cannot_do_is_refused_with_its_reason() {
    let mut host = Fake::new(DESC);
    // An issue is never ticked.
    let issue = ItemKey::issue(7);
    let err = block_on(toggle(
        &host,
        "o/r",
        &issue,
        &tick(TaskTarget::Description, 0, "sorted", false),
    ));
    assert!(matches!(err, Err(TaskError::Blocked(Blocked::NotARequest))));
    // The host says the token may not edit someone else's comment.
    let theirs = TaskTarget::Comment {
        id: "c-theirs".into(),
    };
    let err = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(theirs, 0, "locked", false),
    ));
    assert!(matches!(
        err,
        Err(TaskError::Blocked(Blocked::NoPermission))
    ));
    // A host without description edits (Gerrit).
    host.caps = ConversationCaps::gerrit(ItemKind::PullRequest);
    let err = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(TaskTarget::Description, 0, "sorted", false),
    ));
    assert!(matches!(
        err,
        Err(TaskError::Blocked(Blocked::DescriptionReadOnly))
    ));
    let c1 = TaskTarget::Comment { id: "c1".into() };
    let err = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(c1.clone(), 0, "read", false),
    ));
    assert!(matches!(
        err,
        Err(TaskError::Blocked(Blocked::CommentsReadOnly))
    ));
    // Plain text has no task boxes.
    host.caps = ConversationCaps::github(ItemKind::PullRequest);
    host.flavor = MarkupFlavor::PlainText;
    let err = block_on(toggle(&host, "o/r", &pr(), &tick(c1, 0, "read", false)));
    assert!(matches!(err, Err(TaskError::Blocked(Blocked::NotMarkdown))));
    // The host's own refusal comes back as it is.
    host.flavor = MarkupFlavor::Gfm;
    host.refuse = true;
    let err = block_on(toggle(
        &host,
        "o/r",
        &pr(),
        &tick(TaskTarget::Description, 0, "sorted", false),
    ));
    assert!(matches!(err, Err(TaskError::Host(Error::Forbidden { .. }))));
    assert!(host.writes().is_empty());
}

#[test]
fn which_hosts_let_the_description_be_replaced() {
    let pr = ItemKind::PullRequest;
    assert!(ConversationCaps::github(pr).edit_description);
    assert!(ConversationCaps::gitlab(pr).edit_description);
    assert!(ConversationCaps::gitea(pr, true).edit_description);
    assert!(ConversationCaps::azure_devops(pr, true).edit_description);
    assert!(ConversationCaps::bitbucket(pr).edit_description);
    assert!(!ConversationCaps::gerrit(pr).edit_description);
    assert!(!ConversationCaps::github(ItemKind::Issue).edit_description);
    assert!(!ConversationCaps::jira(ItemKind::Issue).edit_description);
}

// -- what each host sends -------------------------------------------------------

fn client(kind: IntegrationKind, base: &str, t: &Arc<RecordedTransport>) -> Box<dyn HostingClient> {
    client_for(
        Integration::new("x", kind, base),
        "tok".into(),
        t.clone(),
        &crate::trust::TrustGate::for_tests(),
    )
    .unwrap()
}

fn sent_json(r: &crate::http::HttpRequest) -> serde_json::Value {
    serde_json::from_str(r.body.as_deref().unwrap()).unwrap()
}

const NEW: &str = "- [x] sorted\n- [x] tested";

#[cfg(feature = "github")]
#[test]
fn github_patches_the_pull_request_body() {
    let t = Arc::new(RecordedTransport::new().on("/pulls/9", 200, "{}"));
    let c = client(IntegrationKind::Github, "https://github.com", &t);
    block_on(c.edit_pull_request_body("acme/app", 9, NEW)).unwrap();
    let sent = t.requests();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, Method::Patch);
    assert!(
        sent[0].url.ends_with("/repos/acme/app/pulls/9"),
        "{}",
        sent[0].url
    );
    assert_eq!(sent_json(&sent[0]), serde_json::json!({ "body": NEW }));
}

#[cfg(feature = "github")]
#[test]
fn a_github_refusal_comes_back_as_an_error() {
    let t = Arc::new(RecordedTransport::new().on(
        "/pulls/9",
        403,
        r#"{"message":"Must have admin rights to Repository."}"#,
    ));
    let c = client(IntegrationKind::Github, "https://github.com", &t);
    assert!(block_on(c.edit_pull_request_body("acme/app", 9, NEW)).is_err());
}

#[cfg(feature = "gitlab")]
#[test]
fn gitlab_puts_the_merge_request_description() {
    let t = Arc::new(RecordedTransport::new().on("/merge_requests/58", 200, "{}"));
    let c = client(
        IntegrationKind::GitlabSelfManaged,
        "https://gitlab.example.com",
        &t,
    );
    block_on(c.edit_pull_request_body("group/sub/app", 58, NEW)).unwrap();
    let sent = t.requests();
    assert_eq!(sent[0].method, Method::Put);
    assert!(
        sent[0]
            .url
            .ends_with("/projects/group%2Fsub%2Fapp/merge_requests/58"),
        "{}",
        sent[0].url
    );
    assert_eq!(
        sent_json(&sent[0]),
        serde_json::json!({ "description": NEW })
    );
}

#[cfg(feature = "gitea")]
#[test]
fn gitea_and_forgejo_patch_the_pull_body() {
    for kind in [IntegrationKind::Gitea, IntegrationKind::Forgejo] {
        let t = Arc::new(RecordedTransport::new().on("/pulls/4", 200, "{}"));
        let c = client(kind, "https://git.example.com/", &t);
        block_on(c.edit_pull_request_body("o/r", 4, NEW)).unwrap();
        let sent = t.requests();
        assert_eq!(sent[0].method, Method::Patch, "{kind:?}");
        assert!(
            sent[0].url.ends_with("/repos/o/r/pulls/4"),
            "{}",
            sent[0].url
        );
        assert_eq!(sent_json(&sent[0]), serde_json::json!({ "body": NEW }));
    }
}

#[cfg(feature = "azure-devops")]
#[test]
fn azure_devops_patches_the_description_and_refuses_one_over_its_limit() {
    let t = Arc::new(
        RecordedTransport::new()
            .on(
                "git/repositories/Repo?",
                200,
                r#"{"id":"r-1","name":"Repo"}"#,
            )
            .on("pullRequests/9?", 200, "{}"),
    );
    let c = client(
        IntegrationKind::AzureDevops,
        "https://dev.azure.com/acme",
        &t,
    );
    block_on(c.edit_pull_request_body("Proj/Repo", 9, NEW)).unwrap();
    let sent = t.requests();
    let patch = sent.last().unwrap();
    assert_eq!(patch.method, Method::Patch);
    assert!(
        patch.url.starts_with(
            "https://dev.azure.com/acme/Proj/_apis/git/repositories/r-1/pullRequests/9?"
        ),
        "{}",
        patch.url
    );
    assert_eq!(sent_json(patch), serde_json::json!({ "description": NEW }));
    let long = "x".repeat(4001);
    assert!(block_on(c.edit_pull_request_body("Proj/Repo", 9, &long)).is_err());
    assert_eq!(
        t.requests().len(),
        sent.len(),
        "nothing sent over the limit"
    );
}

#[cfg(feature = "bitbucket")]
#[test]
fn bitbucket_cloud_puts_the_description() {
    let t = Arc::new(RecordedTransport::new().on("/pullrequests/12", 200, "{}"));
    let c = client(IntegrationKind::Bitbucket, "https://bitbucket.org", &t);
    block_on(c.edit_pull_request_body("ws/repo", 12, NEW)).unwrap();
    let sent = t.requests();
    assert_eq!(sent[0].method, Method::Put);
    assert_eq!(
        sent[0].url,
        "https://api.bitbucket.org/2.0/repositories/ws/repo/pullrequests/12"
    );
    assert_eq!(
        sent_json(&sent[0]),
        serde_json::json!({ "description": NEW })
    );
}

#[cfg(feature = "bitbucket")]
#[test]
fn bitbucket_data_center_sends_the_version_title_and_reviewers_it_read() {
    let t = Arc::new(RecordedTransport::new().on(
        "/pull-requests/12",
        200,
        r#"{"id":12,"version":7,"title":"Round totals","description":"old",
            "reviewers":[{"user":{"name":"ann","displayName":"Ann"},"approved":false}]}"#,
    ));
    let c = client(
        IntegrationKind::BitbucketDataCenter,
        "https://git.example.com/",
        &t,
    );
    block_on(c.edit_pull_request_body("PRJ/repo", 12, NEW)).unwrap();
    let sent = t.requests();
    assert_eq!(sent[0].method, Method::Get);
    assert_eq!(sent[1].method, Method::Put);
    assert!(
        sent[1]
            .url
            .ends_with("/rest/api/1.0/projects/PRJ/repos/repo/pull-requests/12"),
        "{}",
        sent[1].url
    );
    assert_eq!(
        sent_json(&sent[1]),
        serde_json::json!({
            "version": 7,
            "title": "Round totals",
            "description": NEW,
            "reviewers": [{ "user": { "name": "ann" } }],
        })
    );
}

#[cfg(feature = "gerrit")]
#[test]
fn gerrit_cannot_replace_a_description() {
    let t = Arc::new(RecordedTransport::new());
    let c = client(IntegrationKind::Gerrit, "http://127.0.0.1:8081/", &t);
    assert!(!c.conversation_caps(ItemKind::PullRequest).edit_description);
    assert!(matches!(
        block_on(c.edit_pull_request_body("p", 1, NEW)),
        Err(Error::Unsupported(_))
    ));
    assert!(t.requests().is_empty());
}

#[cfg(feature = "jira")]
#[test]
fn an_issue_tracker_has_no_description_edit() {
    let t = Arc::new(RecordedTransport::new());
    let c = client(IntegrationKind::JiraCloud, "https://acme.atlassian.net", &t);
    assert!(matches!(
        block_on(c.edit_pull_request_body("P", 1, NEW)),
        Err(Error::Unsupported(_))
    ));
}
