//! The rows of the context menus of the PULL REQUESTS and ISSUES sections: the terminal UI's rows in its
//! order (`hosting_ui::actions::row_menu`). A row is a menu [`Item`] and the [`HostingAct`] it runs; a row
//! with no act is dimmed and says why.

use gitpoulpi_hosting::{IssueSummary, PullRequestSummary};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::{provider_name, HostingList, HostingRow};
use gitpoulpi_link::hosting_task::HostingSnapshot;

use super::act::HostingAct;
use super::local::local_rows;
use super::meta::menu_rows as meta_rows;
use super::state::HostingUi;
use super::{edit_url, issue_branch_for};
use crate::ref_menu::Item;

/// One row of a hosting menu.
pub type MenuRow = (Item, Option<HostingAct>);

/// The menu rows and their title.
#[derive(Clone)]
pub struct HostingMenu {
    pub title: String,
    pub rows: Vec<MenuRow>,
}

fn act(label: impl Into<String>, act: HostingAct) -> MenuRow {
    (
        Item::Action {
            label: label.into(),
            op: None,
            disabled: None,
            danger: false,
            key: None,
        },
        Some(act),
    )
}

fn off(label: impl Into<String>, why: impl Into<String>) -> MenuRow {
    (Item::off(label.into(), why.into()), None)
}

fn sep() -> MenuRow {
    (Item::Separator, None)
}

fn checkout_row(snap: &HostingSnapshot, pr: &PullRequestSummary, plain: &str) -> MenuRow {
    use gitpoulpi_hosting::CheckoutSource;
    let Some(kind) = snap.kind else {
        return off(plain, msg::hosting_ui::WHY_NOT_LINKED.get());
    };
    match (gitpoulpi_hosting::spec_for(kind.family()).checkout)(pr) {
        CheckoutSource::HeadRef { .. } if pr.source_project.is_some() => act(
            msg::hosting_ui::CHECKOUT_PR_FORK.get(),
            HostingAct::CheckoutPullRequestHead { number: pr.number },
        ),
        CheckoutSource::HeadRef { .. } => act(
            plain,
            HostingAct::CheckoutBranch {
                branch: pr.source_branch.clone(),
                remote: snap.remote.clone(),
            },
        ),
        CheckoutSource::Branch { fork_url, .. }
            if fork_url.is_some() || pr.source_project.is_some() =>
        {
            off(
                msg::hosting_ui::CHECKOUT_PR_FORK.get(),
                msg::hosting_ui::FROM_FORK_ADD_REMOTE.get(),
            )
        }
        CheckoutSource::Branch { .. } => act(
            msg::hosting_ui::CHECKOUT_PR_BRANCH.get(),
            HostingAct::CheckoutPullRequestHead { number: pr.number },
        ),
    }
}

/// The rows of a pull request.
pub fn pull_menu(snap: &HostingSnapshot, pr: &PullRequestSummary) -> HostingMenu {
    let view = if pr.source_project.is_some() {
        off(
            msg::hosting_ui::VIEW_SOURCE.get(),
            msg::hosting_ui::FROM_FORK.get(),
        )
    } else {
        act(
            msg::hosting_ui::VIEW_SOURCE.get(),
            HostingAct::ViewBranch {
                branch: pr.source_branch.clone(),
                remote: snap.remote.clone(),
            },
        )
    };
    let provider = snap
        .kind
        .map_or(msg::hosting_ui::PROVIDER.get(), provider_name);
    // What Enter does comes first (the terminal UI's `pull_opening`): the review where one exists, else the
    // conversation; a host with neither leads with the page.
    use gitpoulpi_link::hosting_menu::{pull_opening, PullOpening};
    let mut rows = Vec::new();
    let lead = match pull_opening(snap.kind) {
        PullOpening::Review => Some(HostingAct::Review { number: pr.number }),
        PullOpening::Conversation => Some(HostingAct::Conversation {
            number: pr.number,
            pr: true,
        }),
        PullOpening::Page => None,
    };
    if let (Some(label), Some(lead)) = (pull_opening(snap.kind).menu_label(), lead) {
        rows.push(act(label, lead));
        rows.push(sep());
    }
    rows.extend(vec![
        act(
            msg::hosting_ui::OPEN_BROWSER.get(),
            HostingAct::OpenUrl(pr.web_url.clone()),
        ),
        act(
            msg::hosting_ui::edit_on(provider),
            HostingAct::OpenUrl(edit_url(snap.kind, &pr.web_url)),
        ),
        act(
            msg::hosting_ui::COPY_URL.get(),
            HostingAct::CopyText {
                what: msg::hosting_ui::NOUN_PR_URL.get().into(),
                text: pr.web_url.clone(),
            },
        ),
        act(
            msg::hosting_ui::COPY_NUMBER.get(),
            HostingAct::CopyText {
                what: msg::hosting_ui::NOUN_PR_NUMBER.get().into(),
                text: pr.iid_label.clone(),
            },
        ),
        sep(),
        checkout_row(snap, pr, msg::hosting_ui::CHECKOUT_SOURCE.get()),
        view,
    ]);
    if snap.kind.is_some_and(crate::meta::supports) {
        rows.push(sep());
        rows.extend(meta_rows(snap.kind, true, pr.number));
    }
    HostingMenu {
        title: format!("{} {}", pr.iid_label, pr.title),
        rows,
    }
}

/// The rows of an issue.
pub fn issue_menu(snap: &HostingSnapshot, issue: &IssueSummary, local: bool) -> HostingMenu {
    let kind = snap.issues_target.as_ref().map(|t| t.profile.kind);
    HostingMenu {
        title: format!("{} {}", issue.iid_label, issue.title),
        // The conversation only where the host's issues can be read in the app (the terminal UI's
        // `conversation_issues`).
        rows: kind
            .is_some_and(gitpoulpi_link::hosting_menu::issue_opens_conversation)
            .then(|| {
                act(
                    msg::item_view::OPEN_CONVERSATION.get(),
                    HostingAct::Conversation {
                        number: issue.number,
                        pr: false,
                    },
                )
            })
            .into_iter()
            .chain(vec![
                act(
                    if local {
                        msg::local_issues::OPEN_NOTE.get()
                    } else {
                        msg::hosting_ui::OPEN_BROWSER.get()
                    },
                    HostingAct::OpenUrl(issue.web_url.clone()),
                ),
                act(
                    msg::hosting_ui::COPY_URL.get(),
                    HostingAct::CopyText {
                        what: msg::hosting_ui::NOUN_ISSUE_URL.get().into(),
                        text: issue.web_url.clone(),
                    },
                ),
                act(
                    msg::hosting_ui::COPY_NUMBER.get(),
                    HostingAct::CopyText {
                        what: msg::hosting_ui::NOUN_ISSUE_NUMBER.get().into(),
                        text: issue.iid_label.clone(),
                    },
                ),
                sep(),
                act(
                    msg::hosting_ui::BRANCH_FROM_ISSUE.get(),
                    HostingAct::NewBranchFromIssue(issue_branch_for(
                        snap.issues_target.as_ref().map(|t| t.profile.kind.family()),
                        issue,
                    )),
                ),
            ])
            .chain(
                local
                    .then(|| std::iter::once(sep()).chain(local_rows(issue)))
                    .into_iter()
                    .flatten(),
            )
            .chain(
                kind.is_some_and(crate::meta::supports)
                    .then(|| std::iter::once(sep()).chain(meta_rows(kind, false, issue.number)))
                    .into_iter()
                    .flatten(),
            )
            .collect(),
    }
}

impl HostingUi {
    /// The profile the Reconnect row of `list` is about.
    pub fn reconnect_profile(&self, list: HostingList) -> Option<String> {
        let snap = self.snapshot()?;
        match list {
            HostingList::Pulls => snap.profile_id.clone(),
            HostingList::Issues => snap.issues_target.as_ref().map(|t| t.profile.id.clone()),
        }
    }

    /// The menu of a row of a list (right-click, the menu key): `None` for a row with no menu.
    pub fn row_menu(&self, list: HostingList, row: &HostingRow) -> Option<HostingMenu> {
        let snap = self.snapshot()?;
        match row {
            HostingRow::Pull(_, i) => Some(pull_menu(snap, snap.prs.get(*i)?)),
            HostingRow::Issue(i) => {
                Some(issue_menu(snap, snap.issues.get(*i)?, self.issues_local()))
            }
            HostingRow::Reconnect => Some(HostingMenu {
                title: msg::hosting_ui::MENU_INTEGRATION.get().to_string(),
                rows: vec![act(
                    msg::hosting_ui::RECONNECT_PREFS.get(),
                    HostingAct::Preferences(self.reconnect_profile(list)),
                )],
            }),
            _ => None,
        }
    }

    /// The rows of the toolbar chip's menu (the linked request of the checked-out branch).
    pub fn head_menu(&self) -> Option<HostingMenu> {
        let snap = self.linked_snapshot()?;
        let pr = self.head_pr()?;
        Some(pull_menu(snap, pr))
    }
}
