//! The connect form of a product: its fields (host, organization, account, token, the two security
//! switches), and what its values plan (the shared `plan_connect`).

use gitpoulpi_app::settings::integrations as shared;
use gitpoulpi_config::{AccountField, Integration, IntegrationKind};
use gitpoulpi_i18n::msg::{
    integrations as msg, integrations_page as msg2, local_issues, settings_screen as screen,
    trust_dialog as tmsg,
};

use super::check::TrustOptions;
use crate::form_dialog::{Field, FormSpec, Values};

/// Where the fields of a connect form are.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Layout {
    host: Option<usize>,
    org: Option<usize>,
    account: Option<usize>,
    token: Option<usize>,
    plain: Option<usize>,
    strict: Option<usize>,
}

fn host_texts(kind: IntegrationKind) -> (&'static str, &'static str, &'static str) {
    use IntegrationKind as K;
    let (name, example) = match kind {
        K::JiraCloud => (msg2::HOST_SITE, msg2::HOST_SITE_EXAMPLE),
        K::AzureDevopsServer => (msg2::HOST_COLLECTION, msg2::HOST_COLLECTION_EXAMPLE),
        K::JiraDataCenter => (msg2::HOST_SERVER, msg2::HOST_SERVER_EXAMPLE),
        K::Youtrack => (msg2::HOST_SITE, msg2::HOST_YOUTRACK_EXAMPLE),
        K::Redmine => (msg2::HOST_SITE, msg2::HOST_REDMINE_EXAMPLE),
        K::Gerrit => (msg2::HOST_SERVER, msg2::HOST_GERRIT_EXAMPLE),
        _ => (msg::HOST_DOMAIN, msg::HOST_EXAMPLE),
    };
    let placeholder = match kind {
        K::Forgejo => "codeberg.org",
        K::Gitea => "gitea.example.com",
        K::Youtrack => "acme.youtrack.cloud",
        K::Redmine => "redmine.example.com",
        K::Gerrit => "gerrit.example.com",
        _ => "gitlab.example.com",
    };
    (name.get(), example.get(), placeholder)
}

/// The form of a product, filled from `editing` when a profile is edited, and the lines drawn under
/// its fields (the example under the address, the scopes under the token, as the terminal UI's form).
pub(super) fn form_spec(
    kind: IntegrationKind,
    editing: Option<&Integration>,
) -> (FormSpec, Layout, Vec<(usize, String)>) {
    let caps = kind.capabilities();
    let mut fields = Vec::new();
    let mut layout = Layout::default();
    let intro = Vec::new();
    let mut notes: Vec<(usize, String)> = Vec::new();
    let current_url = editing.map(|e| e.url.clone()).unwrap_or_default();
    if caps.local_folder {
        layout.host = Some(fields.len());
        fields.push(Field::text(
            local_issues::FOLDER_LABEL.get(),
            "docs/issues",
            &current_url,
        ));
        notes.push((
            fields.len() - 1,
            local_issues::FOLDER_EXAMPLE.get().to_string(),
        ));
    } else if caps.needs_host {
        let (name, example, placeholder) = host_texts(kind);
        layout.host = Some(fields.len());
        let shown = current_url
            .strip_prefix("https://")
            .unwrap_or(&current_url)
            .to_string();
        fields.push(Field::text(name, placeholder, &shown));
        notes.push((fields.len() - 1, example.to_string()));
    }
    if caps.org {
        layout.org = Some(fields.len());
        let org = editing.and_then(|e| e.azure_org()).unwrap_or_default();
        fields.push(Field::text(msg2::ORG_LABEL.get(), "contoso", &org));
        notes.push((fields.len() - 1, msg2::ORG_EXAMPLE.get().to_string()));
    }
    if let Some(account) = caps.account {
        let (name, example) = match account {
            AccountField::Email => (msg2::ACCOUNT_EMAIL, msg2::ACCOUNT_EMAIL_EXAMPLE),
            AccountField::ApiKey => (msg2::ACCOUNT_KEY, msg2::ACCOUNT_KEY_EXAMPLE),
            AccountField::Username => (msg2::ACCOUNT_USERNAME, msg2::ACCOUNT_USERNAME_EXAMPLE),
        };
        layout.account = Some(fields.len());
        fields.push(Field::text(
            name.get(),
            "",
            editing.map(|e| e.account.as_str()).unwrap_or(""),
        ));
        notes.push((fields.len() - 1, example.get().to_string()));
    }
    if !caps.local_folder {
        layout.token = Some(fields.len());
        fields.push(Field::secret(
            msg::TOKEN_LABEL.get(),
            msg::TOKEN_PLACEHOLDER,
        ));
        let token_ix = fields.len() - 1;
        let mut under = Vec::new();
        if editing.is_some() {
            under.push(msg::TOKEN_KEPT.get().to_string());
        }
        if !under.is_empty() {
            notes.push((token_ix, under.join("\n")));
        }
        layout.strict = Some(fields.len());
        fields.push(Field::check(tmsg::STRICT_LABEL.get(), false));
        layout.plain = Some(fields.len());
        fields.push(Field::check(tmsg::PLAIN_LABEL.get(), false));
    }
    let title = match editing {
        Some(e) => format!("{} - {}", msg::EDIT.get(), shared::profile_label(e)),
        None => format!("{} - {}", msg::ADD_PROFILE.get(), kind.label()),
    };
    (
        FormSpec {
            title,
            intro,
            fields,
            submit: msg::CONNECT.get().to_string(),
            cancel: screen::CANCEL.get().to_string(),
        },
        layout,
        notes,
    )
}

/// What the form holds, read into the shared form of the model.
struct Typed {
    host: String,
    org: String,
    account: String,
    token: String,
}

fn typed(layout: Layout, values: &Values) -> Typed {
    let text = |at: Option<usize>| at.map(|i| values.text(i).to_string()).unwrap_or_default();
    Typed {
        host: text(layout.host),
        org: text(layout.org),
        account: text(layout.account),
        token: layout
            .token
            .map(|i| values.texts.get(i).cloned().unwrap_or_default())
            .unwrap_or_default(),
    }
}

impl Layout {
    /// The strict pinning box and the plain http box, where the form has them.
    pub(super) fn trust_boxes(&self) -> (Option<usize>, Option<usize>) {
        (self.strict, self.plain)
    }
}

/// Which trust switches the typed address offers: strict pinning for an https:// address, "Allow plain
/// http" for a plain http one to another machine (the terminal UI's `strict_offered` and
/// `plain_http_offered`).
pub(super) fn trust_offered(
    kind: IntegrationKind,
    layout: Layout,
    values: &Values,
) -> (bool, bool) {
    let t = typed(layout, values);
    let form = shared::ConnectForm {
        kind,
        host: &t.host,
        org: &t.org,
        account: &t.account,
    };
    let plain = form
        .url()
        .is_some_and(|u| gitpoulpi_hosting::trust::origin::is_plain_http_remote(&u));
    (form.strict_offered(), plain)
}

/// The scopes line of the product, drawn under the switches in the warning colour (the terminal UI's hint
/// box), when it has one.
pub(super) fn scopes_line(kind: IntegrationKind) -> Option<String> {
    kind.token_help()
        .map(|h| format!("{}{}", msg::SCOPES.get(), h.scopes.join(", ")))
}

/// The "Generate a token" button under the scopes line: its words and the page it opens, `None` while the
/// typed values do not say where yet (the terminal UI's link: the host it opens on, else what to type first).
pub(super) fn token_link(
    kind: IntegrationKind,
    layout: Layout,
    values: &Values,
) -> (String, Option<String>) {
    let t = typed(layout, values);
    let form = shared::ConnectForm {
        kind,
        host: &t.host,
        org: &t.org,
        account: &t.account,
    };
    let url = form.token_url();
    let host = url.as_ref().map(|u| {
        let rest = u.split_once("://").map_or(u.as_str(), |(_, r)| r);
        let host = rest.split(['/', '?']).next().unwrap_or(rest);
        if host.chars().count() > 30 {
            let mut cut: String = host.chars().take(29).collect();
            cut.push('\u{2026}');
            cut
        } else {
            host.to_string()
        }
    });
    let label = match &host {
        Some(h) => msg::generate_on(h),
        None if kind.capabilities().account == Some(AccountField::ApiKey) => {
            msg2::GENERATE_NEED_KEY.get().to_string()
        }
        None => msg::GENERATE_NEED_HOST.get().to_string(),
    };
    (label, url)
}

/// Plans a Connect from the typed values, against the profiles in the file.
pub(super) fn plan_of(
    kind: IntegrationKind,
    layout: Layout,
    values: &Values,
    editing: Option<&Integration>,
    stored_token: bool,
    existing: &[Integration],
) -> Result<(shared::ConnectPlan, TrustOptions), shared::ConnectRefusal> {
    let t = typed(layout, values);
    let form = shared::ConnectForm {
        kind,
        host: &t.host,
        org: &t.org,
        account: &t.account,
    };
    let url = form.url().unwrap_or_default();
    let local = kind.capabilities().local_folder;
    // An absolute folder must exist; a relative one is read against each repository.
    let folder_missing =
        local && std::path::Path::new(&url).is_absolute() && !std::path::Path::new(&url).is_dir();
    // A changed address is only accepted together with a token typed for it.
    let address_moved = editing.is_some_and(|e| {
        !local
            && gitpoulpi_hosting::trust::integration_origin(e).ok()
                != gitpoulpi_hosting::trust::normalize(&url)
    });
    let plan = shared::plan_connect(
        &shared::ConnectInput {
            form,
            token: &t.token,
            editing,
            stored_token,
            address_moved,
            folder_missing,
        },
        existing,
    )?;
    let trust = TrustOptions {
        trust_new_origin: plan.trust_new_origin,
        allow_plain_http: layout.plain.is_some_and(|i| values.check(i))
            && gitpoulpi_hosting::trust::origin::is_plain_http_remote(&plan.integration.url),
        strict: layout.strict.is_some_and(|i| values.check(i))
            && plan
                .integration
                .url
                .to_ascii_lowercase()
                .starts_with("https://"),
    };
    Ok((plan, trust))
}
