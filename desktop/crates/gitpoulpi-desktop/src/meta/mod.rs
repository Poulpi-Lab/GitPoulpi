//! The metadata of a request or an issue: assignees, reviewers, labels and the milestone. Restated from the
//! terminal UI's `meta_picker` (its worker calls and the vocabulary around them; the rules for which
//! provider takes which field are the shared `gitpoulpi_app::provider_caps`).
//!
//! | Module | Role |
//! |--------|------|
//! | `mod`  | [`MetaField`], [`MetaTarget`], the candidates and current values (`start_load`), the edit (`start_edit`) |
//! | `view` | the picker dialog: a filter, a checkbox list (a radio list for the milestone), Apply and Cancel |
//!
//! Candidates and the item's current values are asked of the host when the picker opens, never earlier:
//! hosting is opt-in and a menu nobody opens costs no request. An edit goes out at once and is not
//! journaled: the host owns the result.

pub mod view;

use std::sync::{mpsc, Arc};

use gitpoulpi_config::{Integration, IntegrationKind};
use gitpoulpi_hosting::{HostingClient, IssueEdit, ItemMeta, MetaKind, PrEdit};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::{error_text, request_task_failed, ClientFactory};
use gitpoulpi_link::redraw::NotifySend as _;

/// What a picker chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetaField {
    Assignees,
    Reviewers,
    Labels,
    Milestone,
}

impl MetaField {
    pub const ALL: [MetaField; 4] = [
        MetaField::Assignees,
        MetaField::Reviewers,
        MetaField::Labels,
        MetaField::Milestone,
    ];

    /// The picker's title.
    pub fn title(self) -> &'static str {
        match self {
            MetaField::Assignees => msg::meta_picker::TITLE_ASSIGNEES.get(),
            MetaField::Reviewers => msg::meta_picker::TITLE_REVIEWERS.get(),
            MetaField::Labels => msg::meta_picker::TITLE_LABELS.get(),
            MetaField::Milestone => msg::meta_picker::TITLE_MILESTONE.get(),
        }
    }

    /// The menu row that opens the picker.
    pub fn menu_label(self) -> &'static str {
        match self {
            MetaField::Assignees => msg::hosting_ui::EDIT_ASSIGNEES.get(),
            MetaField::Reviewers => msg::hosting_ui::EDIT_REVIEWERS.get(),
            MetaField::Labels => msg::hosting_ui::EDIT_LABELS.get(),
            MetaField::Milestone => msg::hosting_ui::SET_MILESTONE.get(),
        }
    }

    pub fn is_single(self) -> bool {
        self == MetaField::Milestone
    }
}

/// Whether assignees, reviewers, labels and milestones can be edited on this provider.
pub fn supports(kind: IntegrationKind) -> bool {
    gitpoulpi_app::provider_caps::supports_metadata(kind)
}

/// Whether `field` can be edited on this provider: everything that takes metadata does, except that Redmine
/// has no labels (the picker is hidden, not offered empty).
pub fn supports_field(kind: IntegrationKind, field: MetaField) -> bool {
    supports(kind)
        && !(field == MetaField::Labels && kind.family() == gitpoulpi_config::ApiFamily::Redmine)
}

/// The item a picker works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaTarget {
    pub integration: Integration,
    /// Every configured profile (the token source reads them all).
    pub all: Vec<Integration>,
    pub project: String,
    pub kind: MetaKind,
    pub number: u64,
    /// What the picker says it edits: `#12 Fix the thing`.
    pub caption: String,
}

/// One candidate row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// What is sent: a login, a label name or a milestone id.
    pub value: String,
    pub label: String,
    /// A person's name, a label's description, a milestone's due date.
    pub detail: String,
    /// A label's colour (`0xRRGGBB`).
    pub color: Option<u32>,
    /// A person's initials badge and its colour (`0xRRGGBB`), the terminal UI's avatar badge.
    pub badge: Option<(String, u32)>,
}

/// A chosen milestone: what an edit sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MilestoneRef {
    pub id: u64,
    pub title: String,
}

/// What a picker applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Applied {
    /// Logins (assignees or reviewers) or label names.
    List(MetaField, Vec<String>),
    /// `None` clears the milestone.
    Milestone(Option<MilestoneRef>),
}

/// What the load thread reports.
pub struct Loaded {
    pub items: Result<Vec<Item>, String>,
    pub current: Option<ItemMeta>,
}

/// The values an item has now for `field` (the milestone by id).
pub fn current_values(field: MetaField, meta: &ItemMeta) -> Vec<String> {
    match field {
        MetaField::Assignees => meta.assignees.clone(),
        MetaField::Reviewers => meta.reviewers.clone(),
        MetaField::Labels => meta.labels.clone(),
        MetaField::Milestone => meta.milestone.iter().map(|m| m.id.to_string()).collect(),
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// `d73a4a` as `0xD73A4A`.
fn hex_rgb(hex: &str) -> Option<u32> {
    let hex = hex.trim().trim_start_matches('#');
    if hex.len() == 6 {
        u32::from_str_radix(hex, 16).ok()
    } else {
        None
    }
}

/// Starts asking the host for `field`'s candidates and the item's current values.
pub fn start_load(
    factory: Arc<dyn ClientFactory>,
    target: &MetaTarget,
    field: MetaField,
) -> mpsc::Receiver<Loaded> {
    let (tx, rx) = mpsc::channel();
    let target = target.clone();
    std::thread::spawn(move || {
        let loaded = match runtime() {
            Ok(rt) => rt.block_on(load(&*factory, &target, field)),
            Err(why) => Loaded {
                items: Err(why),
                current: None,
            },
        };
        let _ = tx.send_notify(loaded);
    });
    rx
}

async fn load(factory: &dyn ClientFactory, target: &MetaTarget, field: MetaField) -> Loaded {
    let client = match factory.client(&target.integration, &target.all) {
        Ok(client) => client,
        Err(e) => {
            return Loaded {
                items: Err(error_text(&e)),
                current: None,
            }
        }
    };
    let items = candidates(&*client, &target.project, field).await;
    // A form that has no item yet (number 0) has no current values either.
    let current = match &items {
        Ok(_) if target.number == 0 => None,
        Ok(_) => client
            .item_meta(&target.project, target.number, target.kind)
            .await
            .ok(),
        Err(_) => None,
    };
    Loaded { items, current }
}

async fn candidates(
    client: &dyn HostingClient,
    project: &str,
    field: MetaField,
) -> Result<Vec<Item>, String> {
    match field {
        MetaField::Assignees | MetaField::Reviewers => client
            .project_members(project, "")
            .await
            .map_err(|e| error_text(&e))
            .map(|people| {
                people
                    .into_iter()
                    .map(|p| {
                        let shown = if p.name.is_empty() { &p.login } else { &p.name };
                        let gitpoulpi_app::diff::Rgb(r, g, b) =
                            gitpoulpi_app::avatar_badge::color_for(&p.login);
                        Item {
                            badge: Some((
                                gitpoulpi_app::avatar_badge::initials(shown),
                                (u32::from(r) << 16) | (u32::from(g) << 8) | u32::from(b),
                            )),
                            value: p.login.clone(),
                            label: p.login,
                            detail: p.name,
                            color: None,
                        }
                    })
                    .collect()
            }),
        MetaField::Labels => client
            .project_labels(project)
            .await
            .map_err(|e| error_text(&e))
            .map(|labels| {
                labels
                    .into_iter()
                    .map(|l| Item {
                        value: l.name.clone(),
                        label: l.name,
                        detail: l.description,
                        color: hex_rgb(&l.color),
                        badge: None,
                    })
                    .collect()
            }),
        MetaField::Milestone => client
            .project_milestones(project)
            .await
            .map_err(|e| error_text(&e))
            .map(|list| {
                list.into_iter()
                    .map(|m| Item {
                        value: m.id.to_string(),
                        label: m.title,
                        detail: m.due_on.map(msg::meta_picker::due).unwrap_or_default(),
                        color: None,
                        badge: None,
                    })
                    .collect()
            }),
    }
}

/// Sends `applied` to the host as an edit of `target`'s item.
pub fn start_edit(
    factory: Arc<dyn ClientFactory>,
    target: MetaTarget,
    applied: Applied,
) -> mpsc::Receiver<Result<(), String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let client = factory
                .client(&target.integration, &target.all)
                .map_err(|e| error_text(&e))?;
            let rt = runtime()?;
            rt.block_on(async {
                match target.kind {
                    MetaKind::Issue => {
                        client
                            .update_issue(&target.project, target.number, &issue_edit(&applied))
                            .await
                    }
                    MetaKind::PullRequest => {
                        client
                            .update_pull_request(&target.project, target.number, &pr_edit(&applied))
                            .await
                    }
                }
                .map_err(|e| error_text(&e))
            })
        })();
        let _ = tx.send_notify(result);
    });
    rx
}

pub fn issue_edit(applied: &Applied) -> IssueEdit {
    let mut edit = IssueEdit::default();
    match applied {
        Applied::List(MetaField::Assignees, list) => edit.assignees = Some(list.clone()),
        Applied::List(MetaField::Labels, list) => edit.labels = Some(list.clone()),
        Applied::List(..) => {}
        Applied::Milestone(m) => edit.milestone = Some(m.as_ref().map(|m| m.id)),
    }
    edit
}

pub fn pr_edit(applied: &Applied) -> PrEdit {
    let mut edit = PrEdit::default();
    match applied {
        Applied::List(MetaField::Assignees, list) => edit.assignees = Some(list.clone()),
        Applied::List(MetaField::Reviewers, list) => edit.reviewers = Some(list.clone()),
        Applied::List(MetaField::Labels, list) => edit.labels = Some(list.clone()),
        Applied::List(..) => {}
        Applied::Milestone(m) => edit.milestone = Some(m.as_ref().map(|m| m.id)),
    }
    edit
}

/// What the status line says once the host took the edit.
pub fn saved_text(applied: &Applied, caption: &str) -> String {
    match applied {
        Applied::List(MetaField::Assignees, _) => msg::meta_picker::saved_assignees(caption),
        Applied::List(MetaField::Reviewers, _) => msg::meta_picker::saved_reviewers(caption),
        Applied::List(..) => msg::meta_picker::saved_labels(caption),
        Applied::Milestone(_) => msg::meta_picker::saved_milestone(caption),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_edit_carries_only_its_own_field() {
        let a = Applied::List(MetaField::Labels, vec!["bug".into()]);
        assert_eq!(issue_edit(&a).labels, Some(vec!["bug".to_string()]));
        assert!(issue_edit(&a).assignees.is_none() && pr_edit(&a).reviewers.is_none());
        let m = Applied::Milestone(None);
        assert_eq!(pr_edit(&m).milestone, Some(None));
        // Reviewers mean nothing on an issue.
        assert!(issue_edit(&Applied::List(MetaField::Reviewers, vec!["x".into()])).is_empty());
    }

    #[test]
    fn redmine_has_no_labels_and_other_providers_no_metadata() {
        assert!(supports_field(IntegrationKind::Github, MetaField::Labels));
        assert!(!supports_field(IntegrationKind::Redmine, MetaField::Labels));
        assert!(!supports(IntegrationKind::JiraCloud));
    }

    #[test]
    fn a_label_colour_is_hex_without_the_hash() {
        assert_eq!(hex_rgb("d73a4a"), Some(0xD73A4A));
        assert_eq!(hex_rgb(""), None);
    }
}
