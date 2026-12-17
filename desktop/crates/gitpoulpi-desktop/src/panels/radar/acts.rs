//! What an action of the Radar does to the selected row, decided without a window: the one place a key, a
//! menu row, a button and a palette command all arrive at (the terminal UI's `RadarUi::run`). The answer is
//! an [`Out`] the view carries out (open a tab, a URL, a question, a host call).

use std::path::PathBuf;

use gitpoulpi_app::palette::vocab::radar::{Act, ColumnCmd, SizedColumn};
use gitpoulpi_hosting::MergeMethod;
use gitpoulpi_i18n::msg;
use gitpoulpi_link::radar::model::{Item, ItemKind, Row};
use gitpoulpi_link::radar::pending::Pending;
use gitpoulpi_session::SnoozeFor;

use super::columns::Col;
use super::labels::snooze_label;
use super::state::RadarModel;

/// The write to make on the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostAct {
    Merge(MergeMethod),
    Close,
    Ready,
}

/// Everything the host call needs, as plain text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostCall {
    pub act: HostAct,
    pub host_id: String,
    pub project: String,
    pub number: u64,
    /// A request rather than an issue.
    pub pr: bool,
    pub label: String,
}

/// A confirmation before a write that cannot be undone from here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostAsk {
    pub title: String,
    pub lines: Vec<String>,
    /// The answers, in order; the last is Cancel (`None`).
    pub choices: Vec<(String, Option<HostAct>)>,
    pub call: HostCall,
}

/// "How do you want to review this request?": the question a Review asks for a request of an account-wide
/// row, unless the profile's `review_mode` already answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReviewAsk {
    /// The request as the dialog names it (`!58 Round invoice totals`).
    pub caption: String,
    /// `owner/name`.
    pub project: String,
    /// The profile the choice can be remembered for.
    pub profile: String,
    pub profile_id: String,
    /// A clone of the repository is known (offers "Open the local clone", else "Clone it, then review").
    pub cloned: bool,
    pub item: Box<Item>,
}

/// The way a review goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReviewWay {
    Local,
    Clone,
    Api,
}

/// What a Review does for a request, once the profile's mode and the known clone are in (the terminal's `way`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Ask,
    Local,
    Clone,
    Api,
}

/// `mode` is the profile's `review_mode`; `cloned` says a clone is known.
pub fn way(mode: gitpoulpi_config::RemoteReviewMode, cloned: bool) -> Way {
    use gitpoulpi_config::RemoteReviewMode as M;
    match (mode, cloned) {
        (M::Ask, _) => Way::Ask,
        (M::Api, _) => Way::Api,
        (M::Clone, true) => Way::Local,
        (M::Clone, false) => Way::Clone,
    }
}

/// What the view does after an action.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Out {
    None,
    /// The review choice.
    AskReview(Box<ReviewAsk>),
    /// The request's page, as a review for a host with no in-app review.
    ReviewInBrowser(String),
    Say(String),
    /// Switch to the repository's tab (open it when it is not one).
    OpenRepo(PathBuf),
    /// The same, then run this in that tab once its refs or lists are in.
    OpenRepoThen(PathBuf, Box<Pending>),
    /// The Clone dialog on this row's project.
    Clone(String, String, String),
    /// The Clone dialog, then this in the new repository's tab.
    /// url, what to do after, the account and project to choose, the note under the dialog.
    CloneThen(String, Box<Pending>, String, String, String),
    OpenUrl(String),
    /// Ask how long to snooze item `index` of the board.
    Snooze(usize),
    Ask(Box<HostAsk>),
    Call(Box<HostCall>),
    /// Settings, Integrations page, on this profile.
    Integrations(Option<String>),
    /// The picker of one metadata field of the row's request or issue.
    Meta(Box<crate::meta::MetaTarget>, crate::meta::MetaField),
    /// The conversation of the row's issue or request, read in the Radar tab (no clone needed).
    Conversation(Box<gitpoulpi_link::item_target::ItemTarget>),
    /// The in-app review of the row's request, read through the host's API (no clone needed).
    Review(Box<gitpoulpi_link::review_model::ReviewTarget>),
}

/// Why `act` cannot run on `item` now; `None` when it can. Pure, so the menu, the buttons, the keys and the
/// palette read one answer.
pub fn why_not(item: &Item, act: Act) -> Option<String> {
    let unsupported = || {
        Some(if item.host_label.is_empty() {
            msg::radar::WHY_NO_HOST.get().to_string()
        } else {
            msg::radar::why_not_supported(item.host_label.clone())
        })
    };
    match act {
        Act::Merge => {
            if item.kind != ItemKind::Pr {
                return Some(msg::radar::MSG_NOT_PR.get().to_string());
            }
            if item.host_id.is_empty() || !item.acts.merge {
                return unsupported();
            }
            if item.draft {
                return Some(msg::radar::WHY_MERGE_DRAFT.get().to_string());
            }
            if item.has_conflicts == Some(true) {
                return Some(msg::radar::why_merge_conflicts(item.target.clone()));
            }
            if item.checks == Some(gitpoulpi_hosting::ChecksState::Failing) {
                return Some(msg::radar::WHY_MERGE_CHECKS.get().to_string());
            }
            None
        }
        Act::CloseItem => {
            if item.kind == ItemKind::Wip {
                return Some(msg::radar::MSG_SELECT_ROW.get().to_string());
            }
            if item.host_id.is_empty() || !item.acts.close {
                return unsupported();
            }
            None
        }
        Act::Ready => {
            if item.kind != ItemKind::Pr {
                return Some(msg::radar::MSG_NOT_PR.get().to_string());
            }
            if !item.draft {
                return Some(msg::radar::WHY_NOT_DRAFT.get().to_string());
            }
            if item.host_id.is_empty() || !item.acts.ready {
                return unsupported();
            }
            None
        }
        Act::CloneRepo => {
            if item.kind == ItemKind::Wip {
                return Some(msg::radar::MSG_SELECT_ROW.get().to_string());
            }
            if let Some(path) = &item.repo {
                return Some(msg::radar::why_already_cloned(path.display()));
            }
            if item.clone_url.is_empty() || item.integration.is_empty() {
                return Some(msg::radar::msg_no_clone_url(&item.host_project));
            }
            None
        }
        _ => None,
    }
}

fn method_label(method: MergeMethod) -> &'static str {
    match method {
        MergeMethod::Merge => msg::radar::METHOD_MERGE.get(),
        MergeMethod::Squash => msg::radar::METHOD_SQUASH.get(),
        MergeMethod::Rebase => msg::radar::METHOD_REBASE.get(),
    }
}

impl RadarModel {
    fn say(&mut self, text: String) -> Out {
        self.message = Some(text.clone());
        Out::Say(text)
    }

    /// Runs `act` on the selected row.
    pub fn run(&mut self, act: Act) -> Out {
        self.message = None;
        // A note's own actions.
        if let Some(Row::Note(i)) = self.rows.get(self.selected) {
            let Some(note) = self.notes.get(*i).cloned() else {
                return Out::None;
            };
            return match (act, note.act) {
                (Act::Link | Act::Reconnect, Some((Act::Reconnect, profile))) => {
                    Out::Integrations(profile)
                }
                (Act::OpenRepo | Act::Link, _) if !note.path.as_os_str().is_empty() => {
                    Out::OpenRepo(note.path)
                }
                _ => Out::None,
            };
        }
        if act == Act::TurnOn {
            let offer = match self.rows.get(self.selected) {
                Some(Row::Hint(i)) => *i,
                _ => 0,
            };
            let text = self.turn_on(offer);
            return self.say(text);
        }
        if let Some(Row::Hint(i)) = self.rows.get(self.selected) {
            let offer = *i;
            return match act {
                Act::Link | Act::OpenRepo => {
                    let text = self.turn_on(offer);
                    self.say(text)
                }
                _ => Out::None,
            };
        }
        let Some(index) = self.selected_item_index() else {
            return self.say(msg::radar::MSG_SELECT_ROW.get().to_string());
        };
        let Some(item) = self.board.items.get(index).cloned() else {
            return Out::None;
        };
        match act {
            Act::OpenBrowser => {
                if item.url.is_empty() {
                    return self.say(msg::radar::MSG_NO_PAGE.get().to_string());
                }
                Out::OpenUrl(item.url)
            }
            Act::OpenRepo => self.open_repo(&item),
            Act::Checkout => {
                if item.kind != ItemKind::Pr {
                    return self.say(msg::radar::MSG_NOT_PR.get().to_string());
                }
                self.open_repo_then(
                    &item,
                    Pending::CheckoutPr {
                        number: item.number,
                    },
                )
            }
            Act::Worktree => match (&item.kind, &item.branch) {
                (ItemKind::Pr, Some(branch)) => self.open_repo_then(
                    &item,
                    Pending::Worktree {
                        branch: branch.clone(),
                    },
                ),
                _ => self.say(msg::radar::MSG_NOT_PR.get().to_string()),
            },
            Act::Show => match item.kind {
                ItemKind::Wip => self.open_repo(&item),
                kind => self.open_repo_then(
                    &item,
                    Pending::Show {
                        pr: kind == ItemKind::Pr,
                        number: item.number,
                    },
                ),
            },
            Act::StartWork => {
                if item.kind != ItemKind::Issue {
                    return self.say(msg::radar::MSG_ONLY_ISSUE.get().to_string());
                }
                let branch = crate::hosting::issue_branch_name(item.number, &item.title);
                self.open_repo_then(&item, Pending::StartWork { branch })
            }
            Act::CloneRepo => match why_not(&item, Act::CloneRepo) {
                Some(why) => self.say(why),
                None => Out::Clone(
                    item.clone_url.clone(),
                    item.integration.clone(),
                    item.host_project.clone(),
                ),
            },
            Act::Pin => {
                let pinned = self.state.toggle_pin(&item.key);
                self.save_state();
                self.rebuild();
                let what = Self::describe(&item);
                self.say(if pinned {
                    msg::radar::msg_pinned(what)
                } else {
                    msg::radar::msg_unpinned(what)
                })
            }
            Act::Snooze => Out::Snooze(index),
            Act::Unsnooze => {
                self.state.unsnooze(&item.key);
                self.save_state();
                self.rebuild();
                self.say(msg::radar::msg_unsnoozed(Self::describe(&item)))
            }
            Act::Conversation => self.conversation(&item),
            Act::Review | Act::ReviewApi | Act::CloneReview => self.review(&item, act),
            Act::Merge | Act::CloseItem | Act::Ready => self.host_act(&item, act),
            Act::EditAssignees | Act::EditReviewers | Act::EditLabels | Act::SetMilestone => {
                self.meta_act(&item, act)
            }
            Act::FitColumn(sized) => {
                let col = match sized {
                    SizedColumn::Repo => Col::Repo,
                    SizedColumn::Branches => Col::Branches,
                    SizedColumn::Num => Col::Num,
                    SizedColumn::Author => Col::Author,
                    SizedColumn::Age => Col::Age,
                };
                let text = self.column_command(&mut Some(col), ColumnCmd::Fit);
                self.say(text)
            }
            Act::FitAllColumns => {
                let text = self.column_command(&mut None, ColumnCmd::FitAll);
                self.say(text)
            }
            // Like the terminal UI: these belong to a note or a hint row, answered above.
            Act::Link | Act::Reconnect | Act::TurnOn => Out::None,
        }
    }

    /// What the in-app review opens on: the request of the row, on the profile and project it came from.
    /// Review, Review Through the API, Clone and Review: the terminal's rules (`radar/review_flow.rs`).
    fn review(&mut self, item: &Item, act: Act) -> Out {
        if item.kind != ItemKind::Pr {
            return self.say(msg::radar::MSG_NOT_PR.get().to_string());
        }
        // No in-app review for the host (Azure DevOps, Bitbucket): the request's page, and a line that says why.
        if !item.review {
            if item.url.is_empty() {
                return self.say(msg::radar::MSG_NO_PAGE.get().to_string());
            }
            return Out::ReviewInBrowser(item.url.clone());
        }
        // A request of a repository of the scope: its own window reviews it.
        if item.integration.is_empty() {
            return match act {
                Act::Review => self.start_review(item, ReviewWay::Local),
                _ => self.say(msg::radar::MSG_REVIEW_HERE.get().to_string()),
            };
        }
        let cloned = item.repo.is_some();
        match act {
            Act::ReviewApi => self.start_review(item, ReviewWay::Api),
            Act::CloneReview if cloned => {
                self.message = None;
                self.start_review(item, ReviewWay::Local)
            }
            Act::CloneReview => self.start_review(item, ReviewWay::Clone),
            _ => match way(self.review_mode_of(&item.integration), cloned) {
                Way::Local => self.start_review(item, ReviewWay::Local),
                Way::Clone => self.start_review(item, ReviewWay::Clone),
                Way::Api => self.start_review(item, ReviewWay::Api),
                Way::Ask => Out::AskReview(Box::new(ReviewAsk {
                    caption: Self::describe(item),
                    project: item.project.clone(),
                    profile: self.profile_label(&item.integration),
                    profile_id: item.integration.clone(),
                    cloned,
                    item: Box::new(item.clone()),
                })),
            },
        }
    }

    /// The profile's `review_mode` (`ask` when the file cannot say).
    fn review_mode_of(&self, id: &str) -> gitpoulpi_config::RemoteReviewMode {
        self.dir
            .as_deref()
            .and_then(|dir| gitpoulpi_link::radar::account_fs::integration_in(dir, id))
            .map(|i| i.radar_options().review_mode)
            .unwrap_or_default()
    }

    /// The way chosen, for `item`.
    pub fn start_review(&mut self, item: &Item, way: ReviewWay) -> Out {
        match way {
            ReviewWay::Local => self.open_repo_then(
                item,
                Pending::Review {
                    number: item.number,
                    repo: None,
                    link: (!item.integration.is_empty())
                        .then(|| (item.integration.clone(), item.host_project.clone())),
                },
            ),
            ReviewWay::Api => self.review_api(item),
            ReviewWay::Clone if item.clone_url.is_empty() => {
                self.say(msg::radar::msg_no_clone_url(&item.project))
            }
            ReviewWay::Clone => Out::CloneThen(
                item.clone_url.clone(),
                Box::new(Pending::Review {
                    number: item.number,
                    repo: None,
                    link: None,
                }),
                item.integration.clone(),
                item.host_project.clone(),
                msg::radar::msg_clone_review_note(&item.label),
            ),
        }
    }

    /// Writes the profile's `review_mode` for a clone or API pick (the "Remember" checkbox).
    pub fn remember_review_way(&mut self, id: &str, way: ReviewWay) -> Result<(), String> {
        let mode = match way {
            ReviewWay::Api => gitpoulpi_config::RemoteReviewMode::Api,
            _ => gitpoulpi_config::RemoteReviewMode::Clone,
        };
        let dir = self
            .dir
            .as_deref()
            .ok_or_else(|| msg::radar::WHY_NO_CONFIG.get().to_string())?;
        gitpoulpi_link::radar::account_fs::set_review_mode(dir, id, mode)
    }

    /// The review through the host's API: the in-app review of the row's request, no clone needed.
    fn review_api(&mut self, item: &Item) -> Out {
        let Some((integration, all, project)) = self.host_of(item) else {
            return self.say(msg::radar::MSG_CLONE_FIRST.get().to_string());
        };
        if !gitpoulpi_app::provider_caps::supports_review(integration.kind) {
            return self.say(msg::hosting_ui::WHY_NO_REVIEW.get().to_string());
        }
        Out::Review(Box::new(gitpoulpi_link::review_model::ReviewTarget {
            integration,
            all,
            project,
            number: item.number,
            iid_label: item.label.clone(),
            title: item.title.clone(),
            remote: String::new(),
            web_url: item.url.clone(),
            source_branch: item.branch.clone().unwrap_or_default(),
            source_project: None,
            target_branch: item.target.clone(),
            patch_set: None,
            compare_patch_set: None,
            repo_root: item.repo.clone(),
        }))
    }

    /// The profile (with every profile) and the project a row's host calls go to.
    fn host_of(
        &self,
        item: &Item,
    ) -> Option<(
        gitpoulpi_config::Integration,
        Vec<gitpoulpi_config::Integration>,
        String,
    )> {
        let id = if item.host_id.is_empty() {
            &item.integration
        } else {
            &item.host_id
        };
        let project = if item.host_project.is_empty() {
            &item.project
        } else {
            &item.host_project
        };
        if id.is_empty() || project.is_empty() {
            return None;
        }
        let all = self.dir.as_deref().map(super::prepare::integrations_in);
        let all = all.unwrap_or_default();
        let integration = all.iter().find(|i| &i.id == id).cloned()?;
        Some((integration, all, project.clone()))
    }

    /// What a metadata picker edits: the profile and project the row came from.
    fn meta_act(&mut self, item: &Item, act: Act) -> Out {
        use crate::meta::{self, MetaField};
        let field = match act {
            Act::EditAssignees => MetaField::Assignees,
            Act::EditReviewers => MetaField::Reviewers,
            Act::EditLabels => MetaField::Labels,
            _ => MetaField::Milestone,
        };
        if item.kind == ItemKind::Wip {
            return self.say(msg::radar::MSG_SELECT_ROW.get().to_string());
        }
        let pr = item.kind == ItemKind::Pr;
        if field == MetaField::Reviewers && !pr {
            return self.say(msg::radar::MSG_NOT_PR.get().to_string());
        }
        if field == MetaField::Assignees
            && gitpoulpi_link::radar::item_rules::assignment_blocked(item)
        {
            return self.say(msg::hosting_ui::WHY_ASSIGNMENT_BLOCKED.get().to_string());
        }
        let id = if item.host_id.is_empty() {
            &item.integration
        } else {
            &item.host_id
        };
        let project = if item.host_project.is_empty() {
            &item.project
        } else {
            &item.host_project
        };
        let all = self
            .dir
            .as_deref()
            .map(super::prepare::integrations_in)
            .unwrap_or_default();
        let integration = all.iter().find(|i| &i.id == id).cloned();
        let Some(integration) = integration.filter(|i| meta::supports_field(i.kind, field)) else {
            return self.say(msg::hosting_ui::WHY_NO_META.get().to_string());
        };
        if project.is_empty() {
            return self.say(msg::radar::MSG_CLONE_FIRST.get().to_string());
        }
        Out::Meta(
            Box::new(meta::MetaTarget {
                integration,
                all,
                project: project.clone(),
                kind: if pr {
                    gitpoulpi_hosting::MetaKind::PullRequest
                } else {
                    gitpoulpi_hosting::MetaKind::Issue
                },
                number: item.number,
                caption: Self::describe(item),
            }),
            field,
        )
    }

    /// What the conversation view opens on: the profile and project the row came from.
    fn conversation(&mut self, item: &Item) -> Out {
        let id = if item.host_id.is_empty() {
            &item.integration
        } else {
            &item.host_id
        };
        let project = if item.host_project.is_empty() {
            &item.project
        } else {
            &item.host_project
        };
        if id.is_empty() || project.is_empty() {
            return self.say(msg::radar::MSG_CLONE_FIRST.get().to_string());
        }
        let all = self.dir.as_deref().map(super::prepare::integrations_in);
        let all = all.unwrap_or_default();
        let Some(integration) = all.iter().find(|i| &i.id == id).cloned() else {
            return self.say(msg::item_view::WHY_NO_CONVERSATION.get().to_string());
        };
        let key = if item.kind == ItemKind::Pr {
            gitpoulpi_hosting::conversation::ItemKey::pull_request(item.number)
        } else {
            gitpoulpi_hosting::conversation::ItemKey::issue(item.number)
        };
        Out::Conversation(Box::new(gitpoulpi_link::item_target::ItemTarget {
            integration,
            all,
            project: project.clone(),
            key,
            reference: item.label.clone(),
            title: item.title.clone(),
            web_url: item.url.clone(),
            repo_root: item.repo.clone(),
            bases: Default::default(),
        }))
    }

    fn open_repo_then(&mut self, item: &Item, then: Pending) -> Out {
        match self.open_repo(item) {
            Out::OpenRepo(path) => Out::OpenRepoThen(path, Box::new(then)),
            other => other,
        }
    }

    fn open_repo(&mut self, item: &Item) -> Out {
        let Some(repo) = item.repo.as_ref() else {
            return self.say(msg::radar::MSG_CLONE_FIRST.get().to_string());
        };
        if !repo.exists() {
            return self.say(msg::radar::msg_not_a_repo(repo.display()));
        }
        Out::OpenRepo(repo.clone())
    }

    /// Records the snooze the user picked for item `index`.
    pub fn snooze(&mut self, index: usize, how: SnoozeFor) -> Out {
        let Some(item) = self.board.items.get(index).cloned() else {
            return Out::None;
        };
        let now = self.now();
        self.state.snooze(&item.key, how, now, &item.stamp());
        self.save_state();
        self.rebuild();
        self.say(msg::radar::msg_snoozed(
            Self::describe(&item),
            snooze_label(how),
        ))
    }

    /// Merge, Close, Mark as ready on `item`: the refusal, the confirmation, or the call.
    fn host_act(&mut self, item: &Item, act: Act) -> Out {
        if let Some(why) = why_not(item, act) {
            return self.say(why);
        }
        let pr = item.kind == ItemKind::Pr;
        let call = |act| HostCall {
            act,
            host_id: item.host_id.clone(),
            project: item.host_project.clone(),
            number: item.number,
            pr,
            label: item.label.clone(),
        };
        match act {
            Act::Ready => Out::Call(Box::new(call(HostAct::Ready))),
            Act::Merge => {
                let mut choices: Vec<(String, Option<HostAct>)> = MergeMethod::ALL
                    .into_iter()
                    .filter(|m| item.acts.takes(*m))
                    .map(|m| (method_label(m).to_string(), Some(HostAct::Merge(m))))
                    .collect();
                choices.push((msg::radar::CONFIRM_CANCEL.get().to_string(), None));
                let body = msg::radar::merge_body(
                    item.title.clone(),
                    item.branches_text(),
                    item.host_project.clone(),
                );
                Out::Ask(Box::new(HostAsk {
                    title: msg::radar::merge_title(item.label.clone()),
                    lines: body.lines().map(str::to_string).collect(),
                    choices,
                    call: call(HostAct::Merge(MergeMethod::Merge)),
                }))
            }
            _ => {
                let body = if pr {
                    msg::radar::close_body(
                        item.title.clone(),
                        item.branches_text(),
                        item.host_project.clone(),
                    )
                } else {
                    msg::radar::close_issue_body(item.title.clone(), item.host_project.clone())
                };
                Out::Ask(Box::new(HostAsk {
                    title: msg::radar::close_title(item.label.clone()),
                    lines: body.lines().map(str::to_string).collect(),
                    choices: vec![
                        (
                            msg::radar::CONFIRM_CLOSE.get().to_string(),
                            Some(HostAct::Close),
                        ),
                        (msg::radar::CONFIRM_CANCEL.get().to_string(), None),
                    ],
                    call: call(HostAct::Close),
                }))
            }
        }
    }

    /// The text a finished host call says, and the lists asked again so the row changes.
    pub fn host_done(&mut self, call: &HostCall, answer: Result<(), String>) -> String {
        let label = call.label.clone();
        let text = match answer {
            Ok(()) => {
                self.reload();
                match call.act {
                    HostAct::Merge(_) => msg::radar::msg_merged(label),
                    HostAct::Close => msg::radar::msg_closed(label),
                    HostAct::Ready => msg::radar::msg_ready(label),
                }
            }
            Err(why) => msg::radar::msg_host_failed(label, why),
        };
        self.message = Some(text.clone());
        text
    }
}
