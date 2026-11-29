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
use crate::form_dialog::{Field, FormSpec, Values};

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
}

impl HostingUi {
    /// The seed of the New issue form, `None` until a tracker and a repository are chosen.
    pub fn issue_seed(&self) -> Option<IssueSeed> {
        let source = self.issues_source().filter(|s| !s.project.is_empty())?;
        let all = self.profiles();
        let integration = all.iter().find(|i| i.id == source.integration)?.clone();
        Some(IssueSeed {
            integration,
            all,
            project: source.project.clone(),
        })
    }

    /// The seed of the Create pull request form, or why there is none.
    pub fn pull_seed(&self) -> Result<PullSeed, String> {
        let inputs = self
            .inputs()
            .ok_or_else(|| msg::hosting_ui::WHY_NOT_LINKED.get().to_string())?;
        let local_branch = inputs
            .head_branch
            .clone()
            .ok_or_else(|| msg::hosting_ui::WHY_NO_HEAD_PR.get().to_string())?;
        self.pull_seed_for(local_branch)
    }

    /// The seed of the Create pull request form for `local_branch` (a branch chosen in the Refs pane, not
    /// the checked-out one), or why there is none.
    pub fn pull_seed_for(&self, local_branch: String) -> Result<PullSeed, String> {
        let snap = self
            .linked_snapshot()
            .ok_or_else(|| msg::hosting_ui::WHY_NOT_LINKED.get().to_string())?;
        let all = self.profiles();
        // The shared seed rule: the branch as the remote spells it and the branch to merge into.
        let seed =
            gitpoulpi_link::pr_seed::build_seed(&local_branch, self.refs(), self.remotes(), &all)?;
        let source_branch = seed
            .source_branch
            .ok_or_else(|| msg::pull_request::push_first(&local_branch))?;
        let id = snap.profile_id.clone().unwrap_or_default();
        let integration = all
            .iter()
            .find(|i| i.id == id)
            .ok_or_else(|| msg::pull_request::CONNECT_FIRST.get().to_string())?
            .clone();
        Ok(PullSeed {
            integration,
            all,
            project: snap.project.clone(),
            local_branch,
            source_branch,
            target: seed.target,
        })
    }
}

/// The New issue form.
pub fn issue_spec(seed: &IssueSeed) -> FormSpec {
    FormSpec {
        title: msg::issue_form::TITLE.get().to_string(),
        intro: vec![seed.project.clone()],
        fields: vec![
            Field::text(
                msg::issue_form::FIELD_TITLE.get(),
                msg::issue_form::TITLE_PLACEHOLDER.get(),
                "",
            ),
            Field::area(
                msg::issue_form::FIELD_DESCRIPTION.get(),
                msg::issue_form::DESCRIPTION_PLACEHOLDER.get(),
                "",
            ),
            Field::text(
                msg::issue_form::FIELD_LABELS.get(),
                msg::issue_form::LABELS_PLACEHOLDER.get(),
                "",
            ),
        ],
        submit: msg::issue_form::CREATE.get().to_string(),
        cancel: msg::issue_form::CANCEL.get().to_string(),
    }
}

/// The provider's own new-issue form, prefilled with the fields as typed (needs no token).
pub fn issue_web_url(seed: &IssueSeed, values: &Values) -> Result<String, String> {
    let no_web = || msg::issue_form::NO_WEB.get().to_string();
    if seed.integration.kind.capabilities().local_folder {
        return Err(no_web());
    }
    let base = gitpoulpi_hosting::integration_web_base(&seed.integration).ok_or_else(no_web)?;
    let request = issue_request(seed, values);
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
pub fn pull_web_url(seed: &PullSeed, values: &Values) -> Result<String, String> {
    let base = gitpoulpi_hosting::integration_web_base(&seed.integration)
        .ok_or_else(|| msg::issue_form::NO_WEB.get().to_string())?;
    let request = pull_request(seed, values);
    Ok(gitpoulpi_hosting::new_pull_request_form_url(
        seed.integration.kind,
        &base,
        &gitpoulpi_hosting::PullRequestForm {
            project: &request.project,
            source_project: None,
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

/// Gives a New issue / Create pull request form its Web tool (`Alt+W`).
pub fn add_web_tool(
    form: &gpui_kit::Entity<crate::form_dialog::FormView>,
    provider: String,
    url: impl Fn(&Values) -> Result<String, String> + 'static,
    cx: &mut gpui_kit::App,
) {
    form.update(cx, |f, cx| {
        f.add_tool(
            crate::form_dialog::Tool::Web,
            msg::issue_form::HINT_WEB.get().to_string(),
            move |values, _, cx| open_web(url(values), &provider, cx),
            cx,
        )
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
        let ai = crate::form_dialog::ai::FormAi::new(write_scope(root), 1, true, source);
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
        let source_branch = seed.source_branch.clone();
        let source: crate::form_dialog::ai::SourceFor = std::rc::Rc::new(move |values: &Values| {
            Ok(Box::new(PullRequestSource {
                branches: Arc::new(std::sync::Mutex::new((
                    source_branch.clone(),
                    values.text(2).to_string(),
                ))),
            }) as Box<dyn AiContextSource>)
        });
        let ai = crate::form_dialog::ai::FormAi::new(write_scope(root), 1, false, source);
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

pub fn issue_request(seed: &IssueSeed, values: &Values) -> NewIssue {
    NewIssue {
        project: seed.project.clone(),
        title: values.text(0).to_string(),
        body: values.text(1).to_string(),
        labels: values
            .text(2)
            .split(',')
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string)
            .collect(),
        ..NewIssue::default()
    }
}

/// The Create pull request form: title, description, the branch to merge into and the draft box.
pub fn pull_spec(seed: &PullSeed) -> FormSpec {
    FormSpec {
        title: msg::pull_request::TITLE.get().to_string(),
        intro: vec![format!(
            "{}  {} \u{2192} {}",
            seed.project, seed.source_branch, seed.target
        )],
        fields: vec![
            Field::text(
                msg::pull_request::FIELD_TITLE.get(),
                msg::pull_request::TITLE_PLACEHOLDER.get(),
                "",
            ),
            Field::area(
                msg::pull_request::FIELD_DESCRIPTION.get(),
                msg::pull_request::DESCRIPTION_PLACEHOLDER.get(),
                "",
            ),
            Field::text(msg::pull_request::BRANCH.get(), "", &seed.target),
            Field::check(msg::pull_request::DRAFT.get(), false),
        ],
        submit: msg::pull_request::TITLE.get().to_string(),
        cancel: msg::pull_request::CANCEL.get().to_string(),
    }
}

/// Why the pull request form cannot be submitted yet.
pub fn pull_check(seed: &PullSeed, values: &Values) -> Result<(), String> {
    if values.text(0).is_empty() {
        return Err(msg::pull_request::PICK_TITLE.get().to_string());
    }
    if values.text(2).is_empty() {
        return Err(msg::pull_request::PICK_TO_BRANCH.get().to_string());
    }
    if values.text(2) == seed.source_branch {
        return Err(msg::pull_request::SAME_BRANCHES.get().to_string());
    }
    Ok(())
}

pub fn pull_request(seed: &PullSeed, values: &Values) -> NewPullRequest {
    NewPullRequest {
        project: seed.project.clone(),
        source_branch: seed.source_branch.clone(),
        target_branch: values.text(2).to_string(),
        title: values.text(0).to_string(),
        body: values.text(1).to_string(),
        draft: values.check(3),
        ..NewPullRequest::default()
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
