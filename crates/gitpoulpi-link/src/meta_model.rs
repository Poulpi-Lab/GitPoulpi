//! The metadata picker's model: which fields a provider lets you edit, what
//! a picker chooses and sends, the candidate rows with their filter,
//! the checked values and the cursor window, and the two worker calls (load
//! the candidates and the item's current values; send the edit).
//!
//! What a frontend adds is the popup: keys, mouse, the milestone dropdown's
//! widget and the painting. Candidates and current values are asked of the
//! host when a picker opens, never earlier: hosting is opt-in. Plain
//! threads over one-shot channels, drained with `try_recv`.

use std::sync::{mpsc, Arc};

use gitpoulpi_app::diff::Rgb;
use gitpoulpi_config::Integration;
use gitpoulpi_hosting::{HostingClient, IssueEdit, ItemMeta, MetaKind, PrEdit};
use gitpoulpi_i18n::msg::meta_picker as msg;

use crate::hosting_task::{error_text, request_task_failed, ClientFactory};
use crate::redraw::NotifySend as _;

/// Whether GitPoulpi can edit assignees, reviewers, labels and milestones
/// on this provider. GitHub, GitLab, Gitea / Forgejo, Linear, YouTrack, Redmine and
/// the local Markdown source: nothing about metadata shows for any other
/// provider.
pub fn supports(kind: gitpoulpi_config::IntegrationKind) -> bool {
    gitpoulpi_app::provider_caps::supports_metadata(kind)
}

/// Whether `field` can be edited on this provider: everything that takes
/// metadata does, except that Redmine has no labels (the picker is hidden,
/// not offered empty).
pub fn supports_field(kind: gitpoulpi_config::IntegrationKind, field: MetaField) -> bool {
    supports(kind)
        && !(field == MetaField::Labels && kind.family() == gitpoulpi_config::ApiFamily::Redmine)
}

/// What a picker chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MetaField {
    Assignees,
    Reviewers,
    Labels,
    Milestone,
}

impl MetaField {
    /// The popup's title.
    pub fn title(self) -> &'static str {
        match self {
            MetaField::Assignees => msg::TITLE_ASSIGNEES.get(),
            MetaField::Reviewers => msg::TITLE_REVIEWERS.get(),
            MetaField::Labels => msg::TITLE_LABELS.get(),
            MetaField::Milestone => msg::TITLE_MILESTONE.get(),
        }
    }

    /// The short name on a form's chip.
    pub fn chip(self) -> &'static str {
        match self {
            MetaField::Assignees => msg::CHIP_ASSIGNEES.get(),
            MetaField::Reviewers => msg::CHIP_REVIEWERS.get(),
            MetaField::Labels => msg::CHIP_LABELS.get(),
            MetaField::Milestone => msg::CHIP_MILESTONE.get(),
        }
    }

    pub fn is_single(self) -> bool {
        self == MetaField::Milestone
    }
}

/// A chosen milestone: what an edit sends and what a chip shows.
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

/// What a create form carries besides its text.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetaSelection {
    pub assignees: Vec<String>,
    pub reviewers: Vec<String>,
    pub labels: Vec<String>,
    pub milestone: Option<MilestoneRef>,
}

impl MetaSelection {
    pub fn apply(&mut self, applied: Applied) {
        match applied {
            Applied::List(MetaField::Assignees, list) => self.assignees = list,
            Applied::List(MetaField::Reviewers, list) => self.reviewers = list,
            Applied::List(_, list) => self.labels = list,
            Applied::Milestone(m) => self.milestone = m,
        }
    }

    pub fn list(&self, field: MetaField) -> &[String] {
        match field {
            MetaField::Assignees => &self.assignees,
            MetaField::Reviewers => &self.reviewers,
            _ => &self.labels,
        }
    }

    /// What a form chip shows after its name: the choices, or "none".
    pub fn summary(&self, field: MetaField) -> String {
        if field == MetaField::Milestone {
            return match &self.milestone {
                Some(m) => m.title.clone(),
                None => msg::NONE.get().to_string(),
            };
        }
        let list = self.list(field);
        match list {
            [] => msg::NONE.get().to_string(),
            [only] => only.clone(),
            [first, rest @ ..] => format!("{first} +{}", rest.len()),
        }
    }
}

/// One candidate row.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// What is sent: a login, a label name or a milestone id.
    pub value: String,
    pub label: String,
    /// A person's name, a label's description, a milestone's due date.
    pub detail: String,
    /// A label's colour swatch.
    pub color: Option<Rgb>,
    /// A person's initials badge: the initials and the colour (the avatar
    /// fallback, no request).
    pub badge: Option<(String, Rgb)>,
}

/// The item (or the project, for a create form) a picker works on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetaTarget {
    pub integration: Integration,
    /// Every configured profile (the token source reads them all).
    pub all: Vec<Integration>,
    pub project: String,
    pub kind: MetaKind,
    /// `None` for a create form: nothing exists yet to read from.
    pub number: Option<u64>,
    /// What the popup says it edits: `#12 Fix the thing`, or the form.
    pub caption: String,
}

/// What the load thread reports.
pub struct Loaded {
    pub items: Result<Vec<Item>, String>,
    pub current: Option<ItemMeta>,
}

/// The values an item currently has for `field`.
pub fn current_values(field: MetaField, current: &ItemMeta) -> Vec<String> {
    match field {
        MetaField::Assignees => current.assignees.clone(),
        MetaField::Reviewers => current.reviewers.clone(),
        MetaField::Labels => current.labels.clone(),
        MetaField::Milestone => current.milestone.iter().map(|m| m.id.to_string()).collect(),
    }
}

/// The candidate rows, the checked values and the cursor window of one
/// picker, without the widgets around them.
pub struct PickList {
    pub field: MetaField,
    pub items: Vec<Item>,
    /// The checked values, in the order they were checked.
    pub checked: Vec<String>,
    /// The user has toggled something: the loaded current values no longer
    /// replace the choice.
    pub touched: bool,
    pub query: String,
    /// Indexes into `items` that match the filter, best first.
    pub shown: Vec<usize>,
    /// A local Markdown folder takes values nobody used yet: the typed text
    /// is offered as a row of its own.
    pub free_entry: bool,
    /// The index in `items` of that row, while it is on offer.
    pub free: Option<usize>,
    pub cursor: usize,
    pub offset: usize,
    /// How many rows the last paint fit.
    pub rows_visible: usize,
}

impl PickList {
    /// An empty list for `field` with `checked` ticked already (what a
    /// create form has chosen so far).
    pub fn new(field: MetaField, free_entry: bool, checked: Vec<String>) -> Self {
        PickList {
            field,
            items: Vec::new(),
            checked,
            touched: false,
            query: String::new(),
            shown: Vec::new(),
            free_entry,
            free: None,
            cursor: 0,
            offset: 0,
            rows_visible: 8,
        }
    }

    /// Takes the loaded candidates in. The item's current values replace the
    /// choice unless the user already touched it.
    pub fn receive(&mut self, items: Vec<Item>, current: Option<ItemMeta>) {
        self.items = items;
        self.free = None;
        if !self.touched {
            if let Some(current) = current {
                self.checked = current_values(self.field, &current);
            }
        }
        self.refilter();
    }

    /// The milestone dropdown's options as `(label, value)`, after the
    /// "no milestone" one (empty value).
    pub fn milestone_options(&self) -> Vec<(String, String)> {
        let mut options = vec![(msg::NO_MILESTONE.get().to_string(), String::new())];
        options.extend(self.items.iter().map(|i| {
            let label = if i.detail.is_empty() {
                i.label.clone()
            } else {
                format!("{}  ({})", i.label, i.detail)
            };
            (label, i.value.clone())
        }));
        options
    }

    /// Re-ranks the rows for the filter text.
    pub fn refilter(&mut self) {
        // The previous offer of the typed text: dropped, unless it was
        // ticked (then it is an ordinary row from now on).
        if let Some(i) = self.free.take() {
            if let Some(item) = self.items.get_mut(i) {
                if self.checked.contains(&item.value) {
                    item.label = item.value.clone();
                    item.detail.clear();
                } else {
                    self.items.remove(i);
                }
            }
        }
        let typed = self.query.trim().to_string();
        if self.free_entry
            && !typed.is_empty()
            && !self
                .items
                .iter()
                .any(|i| i.value.eq_ignore_ascii_case(&typed))
        {
            self.items.push(Item {
                value: typed.clone(),
                label: gitpoulpi_i18n::msg::local_issues::add_value(&typed),
                detail: String::new(),
                color: None,
                badge: None,
            });
            self.free = Some(self.items.len() - 1);
        }
        let q = self.query.trim().to_lowercase();
        let mut scored: Vec<(i32, usize)> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| {
                if q.is_empty() {
                    return Some((0, i));
                }
                // A plain case-insensitive substring of the name or the
                // detail (the login), like the app's other pickers: a
                // subsequence match listed unrelated people.
                let hay = format!("{} {}", item.label, item.detail).to_lowercase();
                hay.find(&q).map(|at| (-(at as i32), i))
            })
            .collect();
        if !q.is_empty() {
            scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        }
        self.shown = scored.into_iter().map(|(_, i)| i).collect();
        if let Some(free) = self.free {
            self.shown.retain(|i| *i != free);
            self.shown.insert(0, free);
        }
        self.cursor = self.cursor.min(self.shown.len().saturating_sub(1));
        self.offset = 0;
        self.keep_visible();
    }

    /// Scrolls so the cursor row is inside the window.
    pub fn keep_visible(&mut self) {
        let rows = self.rows_visible.max(1);
        if self.cursor < self.offset {
            self.offset = self.cursor;
        } else if self.cursor >= self.offset + rows {
            self.offset = self.cursor + 1 - rows;
        }
    }

    /// Ticks or unticks the `shown_index`th row and puts the cursor on it.
    /// `false` when there is no such row.
    pub fn toggle_at(&mut self, shown_index: usize) -> bool {
        let Some(&i) = self.shown.get(shown_index) else {
            return false;
        };
        self.cursor = shown_index;
        self.touched = true;
        let value = self.items[i].value.clone();
        if let Some(at) = self.checked.iter().position(|c| *c == value) {
            self.checked.remove(at);
        } else {
            self.checked.push(value);
        }
        true
    }

    /// What `Apply` sends. `chosen` is the milestone dropdown's value (a
    /// milestone picker only).
    pub fn applied(&self, chosen: Option<&str>) -> Applied {
        if self.field.is_single() {
            let chosen = chosen.filter(|v| !v.is_empty());
            return Applied::Milestone(chosen.and_then(|v| {
                let id = v.parse::<u64>().ok()?;
                let title = self
                    .items
                    .iter()
                    .find(|i| i.value == v)
                    .map(|i| i.label.clone())?;
                Some(MilestoneRef { id, title })
            }));
        }
        // Keep the host's own order for what was loaded, then anything
        // checked that the list does not know (a label typed elsewhere).
        let mut out: Vec<String> = self
            .items
            .iter()
            .filter(|i| self.checked.contains(&i.value))
            .map(|i| i.value.clone())
            .collect();
        for c in &self.checked {
            if !out.contains(c) {
                out.push(c.clone());
            }
        }
        Applied::List(self.field, out)
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(request_task_failed)
}

/// Starts asking the host for `field`'s candidates.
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
    // Candidates and current values are independent calls; the current
    // ones are only asked for an item that exists.
    let current = match (target.number, &items) {
        (Some(number), Ok(_)) => client
            .item_meta(&target.project, number, target.kind)
            .await
            .ok(),
        _ => None,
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
                        let initials = gitpoulpi_app::avatar_badge::initials(shown);
                        let color = gitpoulpi_app::avatar_badge::color_for(&p.login);
                        Item {
                            value: p.login.clone(),
                            label: p.login,
                            detail: p.name,
                            color: None,
                            badge: Some((initials, color)),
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
                        color: Rgb::from_hex(&format!("#{}", l.color)),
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
                        detail: m.due_on.map(msg::due).unwrap_or_default(),
                        color: None,
                        badge: None,
                    })
                    .collect()
            }),
    }
}

/// What a running edit reports.
pub struct EditReceiver {
    rx: mpsc::Receiver<Result<(), String>>,
}

impl EditReceiver {
    pub fn try_recv(&self) -> Option<Result<(), String>> {
        self.rx.try_recv().ok()
    }
}

/// Sends `applied` to the host as an edit of `target`'s item.
pub fn start_edit(
    factory: Arc<dyn ClientFactory>,
    target: MetaTarget,
    applied: Applied,
) -> EditReceiver {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| {
            let number = target.number.ok_or("nothing to edit")?; // i18n-english
            let client = factory
                .client(&target.integration, &target.all)
                .map_err(|e| error_text(&e))?;
            let rt = runtime()?;
            rt.block_on(async {
                match target.kind {
                    MetaKind::Issue => {
                        client
                            .update_issue(&target.project, number, &issue_edit(&applied))
                            .await
                    }
                    MetaKind::PullRequest => {
                        client
                            .update_pull_request(&target.project, number, &pr_edit(&applied))
                            .await
                    }
                }
                .map_err(|e| error_text(&e))
            })
        })();
        if result.is_ok() {
            crate::hosting_notify::notify(
                &target.integration.id,
                &target.project,
                match target.kind {
                    MetaKind::Issue => gitpoulpi_ipc::HostingItemKind::Issue,
                    MetaKind::PullRequest => gitpoulpi_ipc::HostingItemKind::PullRequest,
                },
                target.number.unwrap_or_default(),
                "",
                gitpoulpi_ipc::HostingChange::Updated,
            );
        }
        let _ = tx.send_notify(result);
    });
    EditReceiver { rx }
}

/// What an issue edit sends for `applied`.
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

/// What a pull request edit sends for `applied`.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn item(value: &str, detail: &str) -> Item {
        Item {
            value: value.into(),
            label: value.into(),
            detail: detail.into(),
            color: None,
            badge: None,
        }
    }

    fn list(field: MetaField) -> PickList {
        let mut l = PickList::new(field, false, Vec::new());
        l.receive(
            vec![
                item("ada", "Ada Lovelace"),
                item("bob", "Bob"),
                item("cy", ""),
            ],
            None,
        );
        l
    }

    #[test]
    fn the_filter_ranks_and_hides_rows() {
        let mut l = list(MetaField::Assignees);
        assert_eq!(l.shown, [0, 1, 2]);
        l.query = "love".into();
        l.refilter();
        assert_eq!(l.shown, [0]);
    }

    #[test]
    fn the_filter_is_a_substring_not_a_subsequence() {
        let mut l = PickList::new(MetaField::Reviewers, false, Vec::new());
        l.receive(
            vec![
                item("SiGigandet", "Simon Gigandet"),
                item("antoine", "Antoine Dupont"),
            ],
            None,
        );
        l.query = "Antoine".into();
        l.refilter();
        assert_eq!(l.shown, [1]);
    }

    #[test]
    fn toggling_checks_in_order_and_apply_keeps_the_hosts_order() {
        let mut l = list(MetaField::Assignees);
        assert!(l.toggle_at(1));
        assert!(l.toggle_at(0));
        assert_eq!(l.checked, ["bob", "ada"]);
        assert_eq!(
            l.applied(None),
            Applied::List(MetaField::Assignees, vec!["ada".into(), "bob".into()])
        );
        assert!(l.toggle_at(1));
        assert_eq!(l.checked, ["ada"]);
        assert!(!l.toggle_at(9));
    }

    #[test]
    fn current_values_replace_the_choice_until_the_user_touches_it() {
        let mut l = PickList::new(MetaField::Labels, false, vec!["pre".into()]);
        let meta = ItemMeta {
            labels: vec!["bug".into()],
            ..ItemMeta::default()
        };
        l.receive(vec![item("bug", "")], Some(meta.clone()));
        assert_eq!(l.checked, ["bug"]);
        let mut l = PickList::new(MetaField::Labels, false, vec!["pre".into()]);
        l.touched = true;
        l.receive(vec![item("bug", "")], Some(meta));
        assert_eq!(l.checked, ["pre"]);
    }

    #[test]
    fn a_free_entry_offers_the_typed_text_first() {
        let mut l = PickList::new(MetaField::Labels, true, Vec::new());
        l.receive(vec![item("bug", "")], None);
        l.query = "new".into();
        l.refilter();
        assert_eq!(l.shown.first().copied(), l.free);
        assert_eq!(l.items[l.free.unwrap()].value, "new");
    }

    #[test]
    fn a_milestone_applies_as_id_and_title_and_none_clears() {
        let mut l = PickList::new(MetaField::Milestone, false, Vec::new());
        l.receive(vec![item("7", "due soon")], None);
        assert_eq!(
            l.applied(Some("7")),
            Applied::Milestone(Some(MilestoneRef {
                id: 7,
                title: "7".into()
            }))
        );
        assert_eq!(l.applied(Some("")), Applied::Milestone(None));
        assert_eq!(l.milestone_options().len(), 2);
    }

    #[test]
    fn edits_carry_only_what_the_kind_takes() {
        let reviewers = Applied::List(MetaField::Reviewers, vec!["ada".into()]);
        assert_eq!(issue_edit(&reviewers), IssueEdit::default());
        assert_eq!(pr_edit(&reviewers).reviewers, Some(vec!["ada".to_string()]));
    }
}
