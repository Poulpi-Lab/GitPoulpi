//! The New issue and Create pull request forms: what opens them (a seed built from the hosting state), the
//! form each one shows, and the call to the host that submits it. The forms themselves are the shared
//! `form_dialog`; the call runs off the window's thread with the factory's client, so a test hands it a
//! fake host. Restated minimally from the terminal UI's `issue_form` and `pull_request` (no provider
//! types or lists, labels as a comma-separated line).

use std::sync::Arc;

use gitpoulpi_config::Integration;
use gitpoulpi_hosting::{CreatedIssue, CreatedPullRequest, NewIssue, NewPullRequest};
use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_task::ClientFactory;

use super::state::HostingUi;
use crate::form_dialog::{ComboOption, Field, FormSpec, Values};
use crate::meta::{self, Applied, MetaField, MilestoneRef};
use gitpoulpi_link::pr_seed::PrTab;

/// What a create form has chosen with its metadata pickers (nothing is sent until the form is submitted).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetaSel {
    pub assignees: Vec<String>,
    pub reviewers: Vec<String>,
    pub labels: Vec<String>,
    pub milestone: Option<MilestoneRef>,
}

impl MetaSel {
    /// Takes what a picker applied.
    pub fn apply(&mut self, applied: Applied) {
        match applied {
            Applied::List(MetaField::Assignees, l) => self.assignees = l,
            Applied::List(MetaField::Reviewers, l) => self.reviewers = l,
            Applied::List(MetaField::Labels, l) => self.labels = l,
            Applied::List(MetaField::Milestone, _) => {}
            Applied::Milestone(m) => self.milestone = m,
        }
    }

    /// What `field` holds: the values its picker starts ticked on (the milestone by id).
    pub fn values(&self, field: MetaField) -> Vec<String> {
        match field {
            MetaField::Assignees => self.assignees.clone(),
            MetaField::Reviewers => self.reviewers.clone(),
            MetaField::Labels => self.labels.clone(),
            MetaField::Milestone => self.milestone.iter().map(|m| m.id.to_string()).collect(),
        }
    }

    /// What a form's chip for `field` says, the terminal UI's `Assignees: none` / `Labels: bug +1`.
    pub fn chip_label(&self, field: MetaField) -> String {
        use gitpoulpi_i18n::msg::meta_picker as m;
        let name = match field {
            MetaField::Assignees => m::CHIP_ASSIGNEES.get(),
            MetaField::Reviewers => m::CHIP_REVIEWERS.get(),
            MetaField::Labels => m::CHIP_LABELS.get(),
            MetaField::Milestone => m::CHIP_MILESTONE.get(),
        };
        let shown = match field {
            MetaField::Milestone => self.milestone.as_ref().map(|m| m.title.clone()),
            _ => {
                let list = self.values(field);
                match list.as_slice() {
                    [] => None,
                    [only] => Some(only.clone()),
                    [first, rest @ ..] => Some(format!("{first} +{}", rest.len())),
                }
            }
        };
        format!(
            "{name}: {}",
            shown.unwrap_or_else(|| m::NONE.get().to_string())
        )
    }
}

/// What the extra dropdown of the New issue form chooses, by provider (the terminal UI's `ChoiceKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceKind {
    /// A Jira issue type, an Azure or Redmine work item type.
    Type,
    /// A Trello list.
    List,
    /// The status of a local note (its board column), a Linear state, a YouTrack `State`.
    Status,
}

impl ChoiceKind {
    pub fn of(family: gitpoulpi_config::ApiFamily) -> Option<Self> {
        use gitpoulpi_config::ApiFamily as F;
        match family {
            F::Jira | F::AzureDevops | F::Redmine => Some(Self::Type),
            F::Trello => Some(Self::List),
            F::LocalMarkdown | F::Linear | F::YouTrack => Some(Self::Status),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Type => msg::issue_form::FIELD_TYPE.get(),
            Self::List => msg::issue_form::FIELD_LIST.get(),
            Self::Status => msg::local_issues::FIELD_STATUS.get(),
        }
    }
}

/// Where the New issue form's fields are: Title is 0, then the dropdown some providers have, the
/// description, and the labels line of the providers that have no picker.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct IssueLayout {
    pub choice: Option<(usize, ChoiceKind)>,
    pub body: usize,
    pub labels: Option<usize>,
}

pub fn issue_layout(kind: gitpoulpi_config::IntegrationKind) -> IssueLayout {
    let choice = ChoiceKind::of(kind.family());
    let mut at = 1;
    let choice = choice.map(|k| {
        at += 1;
        (at - 1, k)
    });
    let body = at;
    let labels = (!meta::supports(kind)).then_some(at + 1);
    IssueLayout {
        choice,
        body,
        labels,
    }
}

/// What opens the New issue form: the tracker the ISSUES list reads from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IssueSeed {
    pub integration: Integration,
    pub all: Vec<Integration>,
    pub project: String,
}

/// What opens the Create pull request form: the checked-out branch and where it would go.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PullSeed {
    pub integration: Integration,
    pub all: Vec<Integration>,
    pub project: String,
    pub local_branch: String,
    /// The branch as the remote spells it; the host's API wants this as the source.
    pub source_branch: String,
    pub target: String,
    /// The connected providers that take pull requests, one tab each.
    pub tabs: Vec<PrTab>,
    /// The tab the repository's remote belongs to.
    pub tab: usize,
    /// The remote's branches, for both branch dropdowns.
    pub branches: Vec<String>,
}

impl HostingUi {
    /// The seed of the New issue form, `None` until a tracker and a repository are chosen.
    pub fn issue_seed(&self) -> Option<IssueSeed> {
        let source = self.issues_source().filter(|s| !s.project.is_empty())?;
        let all = self.profiles();
        let integration = all.iter().find(|i| i.id == source.integration)?.clone();
        // A notes folder relative to the repository is read against it, as every other call that reaches
        // the folder (the terminal UI's seed): the form shows it and its Status list reads it.
        let project = if integration.kind.capabilities().local_folder {
            gitpoulpi_hosting::resolve_local_folder(self.repo_root(), &source.project)
                .to_string_lossy()
                .into_owned()
        } else {
            source.project.clone()
        };
        Some(IssueSeed {
            integration,
            all,
            project,
        })
    }

    /// The seed of the Create pull request form, or why there is none.
    pub fn pull_seed(&self) -> Result<PullSeed, String> {
        let inputs = self
            .inputs()
            .ok_or_else(|| msg::hosting_ui::WHY_NOT_LINKED.get().to_string())?;
        // The header's `+`, the key and the palette open the form for the checked-out branch whatever its
        // state: a branch not pushed yet leaves the source empty and the form says so (the terminal UI's
        // `create_pull_request_now`).
        let local_branch = inputs.head_branch.clone().unwrap_or_default();
        self.seed_for(local_branch, false)
    }

    /// The seed of the Create pull request form for `local_branch` (a branch chosen in the Refs pane, not
    /// the checked-out one), or why there is none.
    pub fn pull_seed_for(&self, local_branch: String) -> Result<PullSeed, String> {
        self.seed_for(local_branch, true)
    }

    /// The seed of the Create pull request form for the pair a drop named: both branches filled in, on the
    /// drop's remote (the shared `build_drop_seed`), or why there is none.
    pub fn pull_seed_for_drop(
        &self,
        drop: &gitpoulpi_link::ref_drop::PrDrop,
    ) -> Result<PullSeed, String> {
        self.linked_snapshot()
            .ok_or_else(|| msg::hosting_ui::WHY_NOT_LINKED.get().to_string())?;
        let all = self.profiles();
        let seed =
            gitpoulpi_link::pr_seed::build_drop_seed(drop, self.refs(), self.remotes(), &all)?;
        self.pull_seed_from(
            seed,
            drop.local_branch
                .clone()
                .unwrap_or_else(|| drop.source_branch.clone()),
            drop.source_branch.clone(),
            all,
        )
    }

    /// `pushed_only`: a branch with no upstream is refused ("push X first") instead of opening the form
    /// with an empty source (the ref menu's "Start a pull request" is disabled with that reason).
    fn seed_for(&self, local_branch: String, pushed_only: bool) -> Result<PullSeed, String> {
        self.linked_snapshot()
            .ok_or_else(|| msg::hosting_ui::WHY_NOT_LINKED.get().to_string())?;
        let all = self.profiles();
        // The shared seed rule: the branch as the remote spells it and the branch to merge into.
        let seed =
            gitpoulpi_link::pr_seed::build_seed(&local_branch, self.refs(), self.remotes(), &all)?;
        let source_branch = match seed.source_branch.clone() {
            Some(source) => source,
            None if pushed_only => return Err(msg::pull_request::push_first(&local_branch)),
            None => String::new(),
        };
        self.pull_seed_from(seed, local_branch, source_branch, all)
    }

    fn pull_seed_from(
        &self,
        seed: gitpoulpi_link::pr_seed::PullRequestSeed,
        local_branch: String,
        source_branch: String,
        all: Vec<Integration>,
    ) -> Result<PullSeed, String> {
        let snap = self
            .linked_snapshot()
            .ok_or_else(|| msg::hosting_ui::WHY_NOT_LINKED.get().to_string())?;
        let id = snap.profile_id.clone().unwrap_or_default();
        let linked = all
            .iter()
            .find(|i| i.id == id)
            .ok_or_else(|| msg::pull_request::CONNECT_FIRST.get().to_string())?
            .clone();
        // The terminal UI's tab: the provider the remote belongs to, else the first one (the linked profile
        // does not choose it). The repository is the linked one on its own tab, else the remote's.
        let tab = seed.tab;
        let integration = seed
            .tabs
            .get(tab)
            .map(|t| t.integration.clone())
            .unwrap_or_else(|| linked.clone());
        let project = if integration.id == linked.id {
            snap.project.clone()
        } else {
            seed.project.clone().unwrap_or_default()
        };
        Ok(PullSeed {
            tabs: seed.tabs,
            tab,
            branches: seed.branches,
            integration,
            all,
            project,
            local_branch,
            source_branch,
            target: seed.target,
        })
    }
}

/// The New issue form: Title, the Type / List / Status dropdown of the providers that have one, the
/// description, and the labels line of the providers whose labels have no picker.
pub fn issue_spec(seed: &IssueSeed) -> FormSpec {
    use gitpoulpi_config::ApiFamily as F;
    let layout = issue_layout(seed.integration.kind);
    let title = match seed.integration.kind.family() {
        F::AzureDevops => msg::issue_form::TITLE_WORK_ITEM.get(),
        F::Trello => msg::issue_form::TITLE_CARD.get(),
        F::LocalMarkdown => msg::local_issues::NEW_NOTE_TITLE.get(),
        _ => msg::issue_form::TITLE.get(),
    };
    let mut fields = vec![Field::text(
        msg::issue_form::FIELD_TITLE.get(),
        msg::issue_form::TITLE_PLACEHOLDER,
        "",
    )];
    if let Some((_, kind)) = layout.choice {
        fields.push(Field::combo(
            kind.label(),
            msg::issue_form::OPTIONS_LOADING,
            Vec::new(),
            "",
            false,
        ));
    }
    fields.push(Field::area(
        msg::issue_form::FIELD_DESCRIPTION.get(),
        msg::issue_form::DESCRIPTION_PLACEHOLDER,
        "",
    ));
    if layout.labels.is_some() {
        fields.push(Field::text(
            msg::issue_form::FIELD_LABELS.get(),
            msg::issue_form::LABELS_PLACEHOLDER,
            "",
        ));
    }
    // The profile's name (its id when it has none), then the project, as the terminal's first line.
    let profile = if seed.integration.name.trim().is_empty() {
        seed.integration.id.as_str()
    } else {
        seed.integration.name.as_str()
    };
    FormSpec {
        title: title.to_string(),
        intro: vec![format!("{profile} \u{2192} {}", seed.project)],
        fields,
        submit: msg::issue_form::CREATE.get().to_string(),
        cancel: msg::issue_form::CANCEL.get().to_string(),
    }
}

/// The provider's own new-issue form, prefilled with the fields as typed (needs no token).
pub fn issue_web_url(seed: &IssueSeed, values: &Values, meta: &MetaSel) -> Result<String, String> {
    let no_web = || msg::issue_form::NO_WEB.get().to_string();
    if seed.integration.kind.capabilities().local_folder {
        return Err(no_web());
    }
    let base = gitpoulpi_hosting::integration_web_base(&seed.integration).ok_or_else(no_web)?;
    let request = issue_request(seed, values, meta);
    Ok(gitpoulpi_hosting::new_issue_form_url(
        seed.integration.kind,
        &base,
        &seed.project,
        &request.title,
        &request.body,
        &request.labels,
    ))
}

/// The provider's own new pull / merge request form, prefilled with the fields as typed.
pub fn pull_web_url(seed: &PullSeed, values: &Values, meta: &MetaSel) -> Result<String, String> {
    let integration = pull_integration(seed, values);
    let base = gitpoulpi_hosting::integration_web_base(&integration)
        .ok_or_else(|| msg::issue_form::NO_WEB.get().to_string())?;
    let request = pull_request(seed, values, meta);
    Ok(gitpoulpi_hosting::new_pull_request_form_url(
        integration.kind,
        &base,
        &gitpoulpi_hosting::PullRequestForm {
            project: &request.project,
            source_project: request.source_project.as_deref(),
            source_branch: &request.source_branch,
            target_branch: Some(&request.target_branch),
            title: &request.title,
            body: &request.body,
            draft: request.draft,
        },
    ))
}

/// What the Web tool does with the address: opens it and says so, the dialog stays open.
pub fn open_web(url: Result<String, String>, provider: &str, cx: &mut gpui_kit::App) {
    use crate::commands::status;
    match url {
        Ok(url) => {
            cx.open_url(&url);
            status::set(cx, msg::repo_dialogs::web_form_opened(provider));
        }
        Err(why) => status::set(cx, why),
    }
}

/// Gives a New issue / Create pull request form its Web tool (`Alt+W`): the "Create on <provider>" button
/// with its hover tip, and the footer keys of the terminal's form (`Tab next . create . web . preview`).
/// Without `button` (a local folder has no web form) the key and the footer stay, the button is not drawn,
/// as the terminal's.
pub fn add_web_tool(
    form: &gpui_kit::Entity<crate::form_dialog::FormView>,
    provider: String,
    pull: bool,
    button: bool,
    url: impl Fn(&Values) -> Result<String, String> + 'static,
    cx: &mut gpui_kit::App,
) {
    let tip = if pull {
        msg::pull_request::tip_web(&provider)
    } else {
        msg::issue_form::tip_web(&provider)
    };
    // Asked at each paint: the footer follows a language switch while the form is open.
    let hints = move || {
        use gitpoulpi_app::keymap::Action;
        let km = gitpoulpi_app::keymap::current();
        let (tab, next, create) = if pull {
            (
                msg::pull_request::KEY_TAB.get(),
                msg::pull_request::HINT_NEXT.get(),
                msg::pull_request::HINT_CREATE.get(),
            )
        } else {
            (
                msg::issue_form::KEY_TAB.get(),
                msg::issue_form::HINT_NEXT.get(),
                msg::issue_form::HINT_CREATE.get(),
            )
        };
        vec![
            (tab.to_string(), next.to_string()),
            (km.shown(Action::DialogSubmit), create.to_string()),
            (
                km.shown(Action::DialogWeb),
                msg::issue_form::HINT_WEB.get().to_string(),
            ),
            (
                km.shown(Action::MdEditorPreview),
                msg::md_editor::HINT_PREVIEW.get().to_string(),
            ),
        ]
    };
    let label = msg::issue_form::create_on_host(&provider);
    form.update(cx, |f, cx| {
        f.add_tool(
            crate::form_dialog::Tool::Web,
            label,
            move |values, _, cx| open_web(url(values), &provider, cx),
            cx,
        );
        f.set_tool_tip(crate::form_dialog::Tool::Web, tip);
        if !button {
            f.hide_web_button(cx);
        }
        f.set_hints(hints, cx);
    });
}

/// The scope the description's helper runs in: the repository the form was opened over.
#[cfg(feature = "ai")]
fn write_scope(root: &std::path::Path) -> gitpoulpi_link::md_ai::AiScope {
    gitpoulpi_link::md_ai::AiScope {
        session: gitpoulpi_config::default_session_name_from_root(root),
        root: Some(root.to_path_buf()),
    }
}

/// Gives the New issue form's description its "Write with AI" help (`Alt+E`): the helper is told the title
/// as typed when a draft is asked for. A build without AI leaves the form as it is.
#[cfg_attr(not(feature = "ai"), allow(unused_variables))]
pub fn add_issue_write_ai(
    form: &gpui_kit::Entity<crate::form_dialog::FormView>,
    root: &std::path::Path,
    body: usize,
    cx: &mut gpui_kit::App,
) {
    #[cfg(feature = "ai")]
    {
        use gitpoulpi_link::md_ai::{AiContextSource, IssueBodySource};
        let source: crate::form_dialog::ai::SourceFor = std::rc::Rc::new(|values: &Values| {
            Ok(Box::new(IssueBodySource {
                title: Arc::new(std::sync::Mutex::new(values.text(0).to_string())),
            }) as Box<dyn AiContextSource>)
        });
        let ai = crate::form_dialog::ai::FormAi::new(write_scope(root), body, true, source);
        form.update(cx, |f, cx| f.set_write_ai(ai, cx));
    }
}

/// The same for the Create pull request form: the helper is told the branch pair (the source of the
/// request and the branch typed in the form as its target).
#[cfg_attr(not(feature = "ai"), allow(unused_variables))]
pub fn add_pull_write_ai(
    form: &gpui_kit::Entity<crate::form_dialog::FormView>,
    seed: &PullSeed,
    root: &std::path::Path,
    cx: &mut gpui_kit::App,
) {
    #[cfg(feature = "ai")]
    {
        use gitpoulpi_link::md_ai::{AiContextSource, PullRequestSource};
        let layout = pull_layout(seed);
        let source: crate::form_dialog::ai::SourceFor = std::rc::Rc::new(move |values: &Values| {
            Ok(Box::new(PullRequestSource {
                branches: Arc::new(std::sync::Mutex::new((
                    values.text(layout.from_branch).to_string(),
                    values.text(layout.to_branch).to_string(),
                ))),
            }) as Box<dyn AiContextSource>)
        });
        let ai = crate::form_dialog::ai::FormAi::new(write_scope(root), layout.body, false, source);
        form.update(cx, |f, cx| f.set_write_ai(ai, cx));
    }
}

/// Why the issue form cannot be submitted yet.
pub fn issue_check(values: &Values) -> Result<(), String> {
    if values.text(0).is_empty() {
        return Err(msg::issue_form::TYPE_TITLE.get().to_string());
    }
    Ok(())
}

pub fn issue_request(seed: &IssueSeed, values: &Values, meta: &MetaSel) -> NewIssue {
    let layout = issue_layout(seed.integration.kind);
    let uses_meta = meta::supports(seed.integration.kind);
    let blocked = gitpoulpi_hosting::scope::assignment_blocked(&seed.integration.id, &seed.project);
    let chosen = |kind: fn(ChoiceKind) -> bool| {
        layout
            .choice
            .filter(|(_, k)| kind(*k))
            .map(|(ix, _)| values.text(ix).to_string())
            .filter(|v| !v.is_empty())
    };
    NewIssue {
        project: seed.project.clone(),
        title: values.text(0).to_string(),
        body: values.text(layout.body).to_string(),
        labels: match layout.labels {
            Some(ix) => values
                .text(ix)
                .split(',')
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_string)
                .collect(),
            None => meta.labels.clone(),
        },
        assignees: if uses_meta && !blocked {
            meta.assignees.clone()
        } else {
            Vec::new()
        },
        milestone: if uses_meta {
            meta.milestone.as_ref().map(|m| m.id)
        } else {
            None
        },
        issue_type: chosen(|k| k == ChoiceKind::Type),
        list_id: chosen(|k| k != ChoiceKind::Type),
    }
}

/// Where the Create pull request form's fields are: the provider choice (only with two or more connected
/// providers), the four repository and branch lists, the title, the description and the draft box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PullLayout {
    pub tab: Option<usize>,
    pub from_repo: usize,
    pub from_branch: usize,
    pub to_repo: usize,
    pub to_branch: usize,
    pub title: usize,
    pub body: usize,
    pub draft: usize,
}

pub fn pull_layout(seed: &PullSeed) -> PullLayout {
    let t = usize::from(seed.tabs.len() > 1);
    PullLayout {
        tab: (t == 1).then_some(0),
        from_repo: t,
        from_branch: t + 1,
        to_repo: t + 2,
        to_branch: t + 3,
        title: t + 4,
        body: t + 5,
        draft: t + 6,
    }
}

/// The profile of the provider tab the form shows.
pub fn pull_integration(seed: &PullSeed, values: &Values) -> Integration {
    let layout = pull_layout(seed);
    let at = layout.tab.map_or(seed.tab, |ix| values.choice(ix));
    seed.tabs
        .get(at)
        .map(|t| t.integration.clone())
        .unwrap_or_else(|| seed.integration.clone())
}

/// The Create pull request form: the provider, the repository and branch each side comes from, the title,
/// the description and the draft box.
pub fn pull_spec(seed: &PullSeed) -> FormSpec {
    let layout = pull_layout(seed);
    let repos = || vec![ComboOption::new(seed.project.clone(), seed.project.clone())];
    let branches = || {
        seed.branches
            .iter()
            .map(|b| ComboOption::new(b.clone(), b.clone()))
            .collect::<Vec<_>>()
    };
    let select = msg::pull_request::SELECT;
    let mut fields = Vec::new();
    if layout.tab.is_some() {
        fields.push(Field::choice(
            msg::hosting_ui::PROVIDER.get(),
            seed.tabs.iter().map(|t| t.label.clone()).collect(),
            seed.tab,
        ));
    }
    fields.extend([
        Field::combo(
            msg::pull_request::FROM_REPO.get(),
            select,
            repos(),
            &seed.project,
            true,
        ),
        Field::combo(
            msg::pull_request::BRANCH.get(),
            select,
            branches(),
            &seed.source_branch,
            true,
        ),
        Field::combo(
            msg::pull_request::TO_REPO.get(),
            select,
            repos(),
            &seed.project,
            true,
        ),
        Field::combo(
            msg::pull_request::BRANCH.get(),
            select,
            branches(),
            &seed.target,
            true,
        ),
        Field::text(
            msg::pull_request::FIELD_TITLE.get(),
            msg::pull_request::TITLE_PLACEHOLDER,
            "",
        ),
        Field::area(
            msg::pull_request::FIELD_DESCRIPTION.get(),
            msg::pull_request::DESCRIPTION_PLACEHOLDER,
            "",
        ),
        Field::check(msg::pull_request::DRAFT.get(), false),
    ]);
    FormSpec {
        title: msg::pull_request::TITLE.get().to_string(),
        // No line above the tabs: the From and To fields say it (the terminal UI's form).
        intro: Vec::new(),
        fields,
        submit: msg::pull_request::TITLE.get().to_string(),
        cancel: msg::pull_request::CANCEL.get().to_string(),
    }
}

/// Why the pull request form cannot be submitted yet (the terminal UI's order of checks).
pub fn pull_check(seed: &PullSeed, values: &Values) -> Result<(), String> {
    let l = pull_layout(seed);
    let need = |ix: usize, why: gitpoulpi_i18n::M| -> Result<(), String> {
        if values.text(ix).is_empty() {
            Err(why.get().to_string())
        } else {
            Ok(())
        }
    };
    need(l.to_repo, msg::pull_request::PICK_TO_REPO)?;
    need(l.from_repo, msg::pull_request::PICK_FROM_REPO)?;
    need(l.from_branch, msg::pull_request::PICK_FROM_BRANCH)?;
    need(l.to_branch, msg::pull_request::PICK_TO_BRANCH)?;
    need(l.title, msg::pull_request::PICK_TITLE)?;
    if values
        .text(l.from_repo)
        .eq_ignore_ascii_case(values.text(l.to_repo))
        && values.text(l.from_branch) == values.text(l.to_branch)
    {
        return Err(msg::pull_request::SAME_BRANCHES.get().to_string());
    }
    Ok(())
}

pub fn pull_request(seed: &PullSeed, values: &Values, meta: &MetaSel) -> NewPullRequest {
    let l = pull_layout(seed);
    let integration = pull_integration(seed, values);
    let uses_meta = meta::supports(integration.kind);
    let to_repo = values.text(l.to_repo).to_string();
    let from_repo = values.text(l.from_repo).to_string();
    let blocked = gitpoulpi_hosting::scope::assignment_blocked(&integration.id, &to_repo);
    NewPullRequest {
        source_project: (!from_repo.eq_ignore_ascii_case(&to_repo)).then_some(from_repo),
        project: to_repo,
        source_branch: values.text(l.from_branch).to_string(),
        target_branch: values.text(l.to_branch).to_string(),
        title: values.text(l.title).to_string(),
        body: values.text(l.body).to_string(),
        draft: values.check(l.draft),
        assignees: if uses_meta && !blocked {
            meta.assignees.clone()
        } else {
            Vec::new()
        },
        reviewers: if uses_meta {
            meta.reviewers.clone()
        } else {
            Vec::new()
        },
        labels: if uses_meta {
            meta.labels.clone()
        } else {
            Vec::new()
        },
        milestone: if uses_meta {
            meta.milestone.as_ref().map(|m| m.id)
        } else {
            None
        },
    }
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(gitpoulpi_link::hosting_task::request_task_failed)
}

/// Creates the issue on the host. Blocking: call it off the window's thread.
pub fn create_issue(
    factory: Arc<dyn ClientFactory>,
    integration: Integration,
    all: Vec<Integration>,
    request: NewIssue,
) -> Result<CreatedIssue, String> {
    let rt = runtime()?;
    let client = factory
        .client(&integration, &all)
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
    rt.block_on(client.create_issue(&request))
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))
}

/// Creates the issue, then puts it in `status` (the board column a local note starts in). Blocking: call
/// it off the window's thread.
pub fn create_issue_in(
    factory: Arc<dyn ClientFactory>,
    integration: Integration,
    all: Vec<Integration>,
    request: NewIssue,
    status: Option<String>,
) -> Result<CreatedIssue, String> {
    let local = integration.kind.capabilities().local_folder;
    let project = request.project.clone();
    let rt = runtime()?;
    let client = factory
        .client(&integration, &all)
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
    let created = rt
        .block_on(client.create_issue(&request))
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
    if let Some(status) = status.filter(|_| local) {
        rt.block_on(client.set_issue_status(&project, created.number, &status))
            .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
    }
    Ok(created)
}

/// Creates the pull request on the host. Blocking: call it off the window's thread.
pub fn create_pull_request(
    factory: Arc<dyn ClientFactory>,
    integration: Integration,
    all: Vec<Integration>,
    request: NewPullRequest,
) -> Result<CreatedPullRequest, String> {
    let rt = runtime()?;
    let client = factory
        .client(&integration, &all)
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))?;
    rt.block_on(client.create_pull_request(&request))
        .map_err(|e| gitpoulpi_link::hosting_task::error_text(&e))
}

pub use super::create_forms::{
    open_issue_form as open_issue_form_with, open_pull_form as open_pull_form_with, IssueStart,
};
