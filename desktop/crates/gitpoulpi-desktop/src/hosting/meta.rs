//! Assignees, reviewers, labels and milestone of a listed request or issue: the row-menu rows, the lists
//! the palette commands offer and the target a picker edits (`crate::meta`). Restated from the terminal
//! UI's `hosting_ui::meta`; which provider takes which field is the shared `provider_caps` rule.

use gitpoulpi_config::IntegrationKind;
use gitpoulpi_hosting::MetaKind;
use gitpoulpi_i18n::msg;

use super::act::{Effect, HostingAct};
use super::menus::MenuRow;
use super::state::HostingUi;
use crate::meta::{self, MetaField, MetaTarget};
use crate::ref_menu::Item;

/// How many items a palette list offers (the sidebar is the place for more).
pub const LIST_LIMIT: usize = 40;

/// The row menu's metadata rows for a request (`pr`) or an issue of a provider of `kind`.
pub fn menu_rows(kind: Option<IntegrationKind>, pr: bool, number: u64) -> Vec<MenuRow> {
    MetaField::ALL
        .into_iter()
        .filter(|f| pr || *f != MetaField::Reviewers)
        .filter(|f| kind.is_none_or(|k| meta::supports_field(k, *f)))
        .map(|field| {
            (
                Item::Action {
                    label: field.menu_label().to_string(),
                    op: None,
                    disabled: None,
                    danger: false,
                    key: None,
                },
                Some(HostingAct::EditMeta { field, pr, number }),
            )
        })
        .collect()
}

impl HostingUi {
    /// The pull / merge request list is on a provider that takes metadata.
    pub fn meta_prs(&self) -> bool {
        self.linked_snapshot()
            .and_then(|s| s.kind)
            .is_some_and(meta::supports)
    }

    /// The issue list is on a provider that takes metadata.
    pub fn meta_issues(&self) -> bool {
        self.snapshot()
            .and_then(|s| s.issues_target.as_ref())
            .is_some_and(|t| meta::supports(t.profile.kind))
    }

    /// The provider of the issue list.
    pub fn issues_kind(&self) -> Option<IntegrationKind> {
        self.snapshot()
            .and_then(|s| s.issues_target.as_ref())
            .map(|t| t.profile.kind)
    }

    /// Whether the repository the requests (`pr`) or issues live in blocks assigning people.
    pub fn assignment_blocked(&self, pr: bool) -> bool {
        let found = if pr {
            self.linked_snapshot()
                .and_then(|s| Some((s.profile_id.clone()?, s.project.clone())))
        } else {
            self.snapshot()
                .and_then(|s| s.issues_target.as_ref())
                .map(|t| (t.profile.id.clone(), t.project.clone()))
        };
        found.is_some_and(|(id, project)| {
            gitpoulpi_hosting::scope::assignment_blocked(&id, &project)
        })
    }

    /// What a picker for request / issue `number` edits, from the lists on screen.
    pub fn meta_target(&self, pr: bool, number: u64) -> Option<MetaTarget> {
        let snap = self.snapshot()?;
        let (profile, project, caption, kind) = if pr {
            let found = snap.prs.iter().find(|p| p.number == number)?;
            (
                snap.profile_id.clone()?,
                snap.project.clone(),
                format!("{} {}", found.iid_label, found.title),
                MetaKind::PullRequest,
            )
        } else {
            let target = snap.issues_target.as_ref()?;
            let found = snap.issues.iter().find(|i| i.number == number)?;
            (
                target.profile.id.clone(),
                target.project.clone(),
                format!("{} {}", found.iid_label, found.title),
                MetaKind::Issue,
            )
        };
        let all = self.profiles();
        let integration = all.iter().find(|i| i.id == profile)?.clone();
        meta::supports(integration.kind).then_some(())?;
        Some(MetaTarget {
            integration,
            all,
            project,
            kind,
            number,
            caption,
        })
    }

    /// The effect of "edit `field` of request / issue `number`".
    pub fn meta_effect(&self, field: MetaField, pr: bool, number: u64) -> Effect {
        if field == MetaField::Assignees && self.assignment_blocked(pr) {
            return Effect::Message(msg::hosting_ui::WHY_ASSIGNMENT_BLOCKED.get().to_string());
        }
        match self.meta_target(pr, number) {
            Some(target) => Effect::Meta(Box::new(target), field),
            None => Effect::Message(msg::hosting_ui::WHY_NO_META.get().to_string()),
        }
    }

    /// The requests and issues a palette command for `field` offers: `(is a request, number, label)`.
    pub fn meta_choices(&self, field: MetaField) -> Vec<(bool, u64, String)> {
        let mut out = Vec::new();
        let Some(snap) = self.snapshot() else {
            return out;
        };
        if self.meta_prs() {
            if let Some(snap) = self.linked_snapshot() {
                out.extend(
                    snap.prs
                        .iter()
                        .take(LIST_LIMIT)
                        .map(|p| (true, p.number, format!("{}  {}", p.iid_label, p.title))),
                );
            }
        }
        if field != MetaField::Reviewers
            && self.meta_issues()
            && self
                .issues_kind()
                .is_none_or(|k| meta::supports_field(k, field))
        {
            out.extend(
                snap.issues
                    .iter()
                    .take(LIST_LIMIT)
                    .map(|i| (false, i.number, format!("{}  {}", i.iid_label, i.title))),
            );
        }
        out
    }
}
