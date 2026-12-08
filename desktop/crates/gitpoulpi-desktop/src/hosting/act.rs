//! What a menu row, a click or a command of the hosting sections does ([`HostingAct`]) and what the window
//! has to carry out for it ([`Effect`]). Restated from the terminal UI's `HostingAction` / `HostingEffect`:
//! the pure part (looking the item up, deciding which checkout it is) runs here, the rest in
//! `app/workspace/hosting.rs`.

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::conversation::ItemKey;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::item_target::ItemTarget;

use super::local::{LocalJob, LocalKind};
use super::state::HostingUi;
use crate::meta::{MetaField, MetaTarget};

/// What a menu entry or a command does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostingAct {
    /// A submenu row: what each of its rows runs, in order.
    Sub(Vec<Option<HostingAct>>),
    OpenUrl(String),
    CopyText {
        what: String,
        text: String,
    },
    CheckoutBranch {
        branch: String,
        remote: String,
    },
    ViewBranch {
        branch: String,
        remote: String,
    },
    /// A pull request whose head lives in a special ref (or a fork): fetch it into a local branch and
    /// check that out.
    CheckoutPullRequestHead {
        number: u64,
    },
    NewBranchFromIssue(String),
    Refresh,
    /// Start a pull request for a branch (the dim toolbar chip).
    StartPullRequest(String),
    UseProfile(String),
    /// Check out a request: its branch when it is here, else its head fetched into a local branch.
    CheckoutPullRequest {
        number: u64,
    },
    /// The page of a listed request or issue, in the browser.
    OpenItem {
        number: u64,
        pr: bool,
    },
    /// Clear the pinned profile and the pull-request source.
    AutomaticProfile,
    UnlinkIssues,
    UnlinkPulls,
    /// Open the conversation of an issue (`pr: false`) or of a request.
    Conversation {
        number: u64,
        pr: bool,
    },
    /// Open the in-app review of a request.
    Review {
        number: u64,
    },
    /// Choose the assignees, reviewers, labels or milestone of a listed request or issue.
    EditMeta {
        field: MetaField,
        pr: bool,
        number: u64,
    },
    /// Close (`closed`) or reopen a local issue.
    LocalState {
        number: u64,
        closed: bool,
    },
    /// Open the note behind a `file://` URL in Obsidian.
    OpenObsidian(String),
    /// Write `issues.base` next to the local notes.
    CreateObsidianBase,
    /// Push `HEAD` to the review ref of `branch` (a Gerrit change).
    PushForReview {
        branch: String,
    },
    /// The Reconnect row: Settings on the integration (the profile of the list, when it has one).
    Preferences(Option<String>),
}

/// What the window carries out after [`HostingUi::run`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    None,
    Message(String),
    OpenUrl(String),
    Copy {
        what: String,
        text: String,
    },
    /// Check out the source branch of a pull request (a local branch, else its remote-tracking twin).
    Checkout {
        branch: String,
        remote: String,
    },
    /// Fetch a pull request's head ref into a local branch and check it out.
    CheckoutPullRequestHead {
        remote: String,
        remote_ref: String,
        branch: String,
    },
    /// Show the source branch's tip in the Log.
    ViewBranch {
        branch: String,
        remote: String,
    },
    /// Open the new-branch form with this name filled in.
    NewBranch(String),
    /// The conversation of an issue or a request.
    Item(Box<ItemTarget>),
    /// The in-app review of a request.
    Review(Box<gitpoulpi_link::review_model::ReviewTarget>),
    /// The picker of one metadata field of a request or an issue.
    Meta(Box<MetaTarget>, MetaField),
    /// A write to the local notes folder (close, reopen, the Base), run off the window's thread.
    Local(Box<LocalJob>),
    /// Hand an `obsidian://` link to the system; `shown` is the note's path.
    Obsidian {
        link: String,
        shown: String,
    },
    /// The Kanban board of the ISSUES source.
    Board(Box<super::board::BoardTarget>),
    /// Push `HEAD` to `refs/for/<branch>` of `remote`.
    PushForReview {
        remote: String,
        branch: String,
    },
    /// Open the Create pull request form for this branch.
    StartPullRequest(String),
    /// Open Settings on the integrations page (of this profile).
    Preferences(Option<String>),
}

impl HostingUi {
    /// The remote the linked repository's requests are fetched from (`origin` when the snapshot has none).
    pub fn remote_name(&self) -> String {
        match self.linked_snapshot().map(|s| s.remote.clone()) {
            Some(r) if !r.is_empty() => r,
            _ => "origin".to_string(),
        }
    }

    /// The profile of the PULL REQUESTS list, with every profile.
    fn pulls_profile(&self) -> Option<(Integration, Vec<Integration>)> {
        let snap = self.linked_snapshot()?;
        let id = snap.profile_id.clone()?;
        let all = self.profiles();
        let found = all.iter().find(|i| i.id == id)?.clone();
        Some((found, all))
    }

    /// What the conversation of request `number` opens on, from the list on screen.
    pub fn request_item_target(&self, number: u64) -> Option<ItemTarget> {
        let snap = self.linked_snapshot()?;
        let pr = snap.prs.iter().find(|p| p.number == number)?;
        let (integration, all) = self.pulls_profile()?;
        Some(ItemTarget {
            integration,
            all,
            project: snap.project.clone(),
            key: ItemKey::pull_request(number),
            reference: pr.iid_label.clone(),
            title: pr.title.clone(),
            web_url: pr.web_url.clone(),
            repo_root: Some(self.repo_root().to_path_buf()),
            bases: self.ref_context(),
        })
    }

    /// Whether the in-app review exists for the linked request list's provider.
    pub fn review_supported(&self) -> bool {
        self.linked_snapshot()
            .and_then(|s| s.kind)
            .is_some_and(gitpoulpi_app::provider_caps::supports_review)
    }

    /// What the review of request `number` opens on, from the list on screen.
    pub fn review_target(&self, number: u64) -> Option<gitpoulpi_link::review_model::ReviewTarget> {
        let snap = self.linked_snapshot()?;
        let pr = snap.prs.iter().find(|p| p.number == number)?;
        let (integration, all) = self.pulls_profile()?;
        if !gitpoulpi_app::provider_caps::supports_review(integration.kind) {
            return None;
        }
        Some(gitpoulpi_link::review_model::ReviewTarget {
            integration,
            all,
            project: snap.project.clone(),
            number,
            iid_label: pr.iid_label.clone(),
            title: pr.title.clone(),
            // Empty when the list names none: the review picks the remote of the request's project.
            remote: snap.remote.clone(),
            web_url: pr.web_url.clone(),
            source_branch: pr.source_branch.clone(),
            source_project: pr.source_project.clone(),
            target_branch: pr.target_branch.clone(),
            patch_set: None,
            compare_patch_set: None,
            repo_root: Some(self.repo_root().to_path_buf()),
        })
    }

    /// The effect of "review request `number`".
    pub fn review_effect(&self, number: u64) -> Effect {
        match self.review_target(number) {
            Some(target) => Effect::Review(Box::new(target)),
            None => Effect::Message(msg::hosting_ui::WHY_NO_REVIEW.get().to_string()),
        }
    }

    /// What the conversation of issue `number` opens on, from the list on screen.
    pub fn issue_item_target(&self, number: u64) -> Option<ItemTarget> {
        let snap = self.snapshot()?;
        let target = snap
            .issues_target
            .as_ref()
            .filter(|t| !t.project.is_empty())?;
        let issue = snap.issues.iter().find(|i| i.number == number)?;
        let all = self.profiles();
        let integration = all.iter().find(|i| i.id == target.profile.id)?.clone();
        Some(ItemTarget {
            key: gitpoulpi_link::item_target::issue_key(integration.kind, issue),
            integration,
            all,
            project: target.project.clone(),
            reference: issue.iid_label.clone(),
            title: issue.title.clone(),
            web_url: issue.web_url.clone(),
            repo_root: Some(self.repo_root().to_path_buf()),
            bases: self.ref_context(),
        })
    }

    /// The effect of "open the conversation of #`number`".
    pub fn item_effect(&self, number: u64, pr: bool) -> Effect {
        let target = if pr {
            self.request_item_target(number)
        } else {
            self.issue_item_target(number)
        };
        match target {
            Some(target) => Effect::Item(Box::new(target)),
            None => Effect::Message(msg::item_view::WHY_NO_CONVERSATION.get().to_string()),
        }
    }

    /// Runs a menu entry or command action.
    pub fn run(&mut self, act: HostingAct) -> Effect {
        match act {
            HostingAct::Sub(_) => Effect::None,
            HostingAct::StartPullRequest(branch) => Effect::StartPullRequest(branch),
            HostingAct::OpenUrl(url) => Effect::OpenUrl(url),
            HostingAct::CopyText { what, text } => Effect::Copy { what, text },
            HostingAct::Refresh => {
                self.demand();
                Effect::Message(msg::hosting_ui::REFRESHING.get().into())
            }
            HostingAct::Preferences(profile) => Effect::Preferences(profile),
            HostingAct::UseProfile(id) => {
                self.pin_profile(Some(id.clone()));
                Effect::Message(msg::hosting_ui::now_uses_integration(&id))
            }
            HostingAct::UnlinkIssues => {
                self.clear_issues_source();
                Effect::Message(msg::hosting_ui::ISSUES_UNLINKED.get().into())
            }
            HostingAct::UnlinkPulls | HostingAct::AutomaticProfile => {
                self.clear_pulls_source();
                Effect::Message(msg::hosting_ui::PULLS_UNLINKED.get().into())
            }
            HostingAct::CheckoutBranch { branch, remote } => Effect::Checkout { branch, remote },
            HostingAct::ViewBranch { branch, remote } => Effect::ViewBranch { branch, remote },
            HostingAct::NewBranchFromIssue(name) => Effect::NewBranch(name),
            HostingAct::Conversation { number, pr } => self.item_effect(number, pr),
            HostingAct::Review { number } => self.review_effect(number),
            HostingAct::EditMeta { field, pr, number } => self.meta_effect(field, pr, number),
            HostingAct::LocalState { number, closed } => self.local_effect(LocalKind::SetState {
                number,
                closed,
                caption: self.issue_caption(number),
            }),
            HostingAct::OpenObsidian(url) => self.obsidian_effect(&url),
            HostingAct::CreateObsidianBase => self.local_effect(LocalKind::CreateBase),
            HostingAct::PushForReview { branch } => self.push_review_effect(branch),
            HostingAct::CheckoutPullRequestHead { number } => self.checkout_head(number),
            HostingAct::CheckoutPullRequest { number } => {
                let refs = self.refs().to_vec();
                self.checkout_pr(number, &refs)
            }
            HostingAct::OpenItem { number, pr } => {
                let url = self.snapshot().and_then(|s| {
                    if pr {
                        s.prs
                            .iter()
                            .find(|p| p.number == number)
                            .map(|p| p.web_url.clone())
                    } else {
                        s.issues
                            .iter()
                            .find(|p| p.number == number)
                            .map(|p| p.web_url.clone())
                    }
                });
                match url.filter(|u| !u.is_empty()) {
                    Some(url) => Effect::OpenUrl(url),
                    None => Effect::None,
                }
            }
        }
    }

    fn checkout_head(&self, number: u64) -> Effect {
        use gitpoulpi_hosting::CheckoutSource;
        let found = self.linked_snapshot().and_then(|s| {
            let pr = s.prs.iter().find(|p| p.number == number)?;
            let kind = s.kind?;
            Some((
                (gitpoulpi_hosting::spec_for(kind.family()).checkout)(pr),
                pr,
            ))
        });
        let remote = self.remote_name();
        match found {
            Some((CheckoutSource::HeadRef { remote_ref, local }, _)) => {
                Effect::CheckoutPullRequestHead {
                    remote,
                    remote_ref,
                    branch: local,
                }
            }
            Some((
                CheckoutSource::Branch {
                    fork_url,
                    branch,
                    local,
                },
                pr,
            )) => match fork_url.or_else(|| pr.source_project.clone()) {
                Some(fork) => {
                    Effect::Message(msg::hosting_ui::fork_needs_remote(number, fork, branch))
                }
                None => Effect::CheckoutPullRequestHead {
                    remote,
                    remote_ref: format!("refs/heads/{branch}"),
                    branch: local,
                },
            },
            None => Effect::Message(msg::hosting_ui::NO_PR_HEADS.get().into()),
        }
    }

    /// The effect of "check out this pull request": the plain branch checkout when its branch is in this
    /// repository and known here, else the fetch of its head into a local branch.
    pub fn checkout_pr(&self, number: u64, refs: &[gitpoulpi_core::domain::Ref]) -> Effect {
        let same_repo = self.linked_snapshot().and_then(|s| {
            let pr = s.prs.iter().find(|p| p.number == number)?;
            pr.source_project
                .is_none()
                .then(|| (pr.source_branch.clone(), s.remote.clone()))
        });
        if let Some((branch, remote)) = same_repo {
            if super::branch_target(refs, &remote, &branch).is_some() {
                return Effect::Checkout { branch, remote };
            }
        }
        self.checkout_head(number)
    }
}
