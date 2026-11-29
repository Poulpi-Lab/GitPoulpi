//! The Workspaces tab's data, free of any window: the page's rows built from `workspaces.toml`, the draft
//! the New / Edit form produces and how it is written, the recorded `origin` URL of a repository and the
//! colours. The terminal UI keeps the same rules private to its crate (`workspace_ui::apply`, `task`),
//! restated here over the shared `gitpoulpi_session::Workspaces` and `gitpoulpi_link::workspaces_store`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use gitpoulpi_app::home_workspaces::{WsEntry, WsRepo};
use gitpoulpi_i18n::msg::workspaces as m;
use gitpoulpi_i18n::M;
use gitpoulpi_link::workspaces_store as store;
use gitpoulpi_session::Workspaces;

use crate::app::tabs::store::is_repository;

/// The colours a workspace can wear: theme roles by name, so a theme change recolours them.
pub const COLORS: [(&str, M); 6] = [
    ("accent", m::COLOR_ACCENT),
    ("green", m::COLOR_GREEN),
    ("yellow", m::COLOR_YELLOW),
    ("red", m::COLOR_RED),
    ("blue", m::COLOR_BLUE),
    ("purple", m::COLOR_PURPLE),
];

/// A workspace as the form edits it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Draft {
    /// `None`: a new workspace.
    pub id: Option<String>,
    pub name: String,
    pub color: Option<String>,
    pub description: String,
    pub profile: Option<String>,
    pub repos: Vec<PathBuf>,
}

/// `[[profiles]]` as (id, name).
pub fn profiles(config: &gitpoulpi_config::Config) -> Vec<(String, String)> {
    config
        .profiles
        .iter()
        .map(|p| (p.id.clone(), p.name.clone()))
        .collect()
}

/// The page's rows from `workspaces.toml`; the profile names resolved.
pub fn entries(all: &Workspaces, profiles: &[(String, String)]) -> Vec<WsEntry> {
    all.workspaces
        .iter()
        .map(|w| WsEntry {
            id: w.id.clone(),
            name: w.name.clone(),
            color: w.color.clone(),
            description: w.description.clone(),
            profile: w.profile.as_deref().and_then(|id| {
                profiles
                    .iter()
                    .find(|(p, _)| p == id)
                    .map(|(_, name)| name.clone())
            }),
            repos: w
                .repos
                .iter()
                .map(|p| WsRepo {
                    path: p.clone(),
                    name: label(p),
                    present: is_repository(p),
                    remote: w.remote_of(p).map(str::to_string),
                })
                .collect(),
        })
        .collect()
}

/// The page's data for `session`: the rows and the session's active workspace id.
pub fn load_page(
    config_dir: &Path,
    session: &str,
    profiles: &[(String, String)],
) -> (Vec<WsEntry>, Option<String>) {
    let all = store::load_in(config_dir);
    let active = store::active_in(config_dir, session).map(|w| w.id);
    (entries(&all, profiles), active)
}

/// A repository's name in a line of text: its folder.
pub fn label(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.display().to_string())
}

/// `https://user:token@host/x.git` -> `https://host/x.git`: a recorded URL never carries a credential.
pub fn without_userinfo(url: &str) -> String {
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_string();
    };
    let end = rest.find('/').unwrap_or(rest.len());
    match rest[..end].rfind('@') {
        Some(at) => format!("{scheme}://{}", &rest[at + 1..]),
        None => url.to_string(),
    }
}

/// The repository's `origin` URL, credentials stripped, read from its `config` (no program is run).
pub fn origin_of(repo: &Path) -> Option<String> {
    let config = gitpoulpi_link::repo_remotes::git_config_path(repo)?;
    let text = std::fs::read_to_string(config).ok()?;
    gitpoulpi_link::repo_remotes::parse_remote_urls(&text)
        .into_iter()
        .find(|(name, _)| name == "origin")
        .map(|(_, url)| without_userinfo(&url))
        .filter(|u| !u.is_empty())
}

/// Why `name` cannot name a workspace: empty, or taken (ignoring case) by one of `taken`.
pub fn name_problem(name: &str, taken: &[String]) -> Option<String> {
    let name = name.trim();
    if name.is_empty() {
        return Some(m::NAME_EMPTY.get().to_string());
    }
    if taken.iter().any(|t| t.trim().eq_ignore_ascii_case(name)) {
        return Some(m::name_taken(name));
    }
    None
}

/// Writes `draft` into `workspaces.toml` of `config_dir`, recording the origin of every repository the
/// workspace has none for yet (`origins`). Returns (id, name, created).
pub fn write_draft(
    config_dir: &Path,
    draft: &Draft,
    origins: &HashMap<PathBuf, String>,
) -> Result<(String, String, bool), String> {
    let mut all = store::load_in(config_dir);
    let name = draft.name.trim().to_string();
    let (id, created) = match &draft.id {
        Some(id) if all.get(id).is_some() => (id.clone(), false),
        _ => (all.create(&name).id.clone(), true),
    };
    let ws = all.get_mut(&id).ok_or_else(|| id.clone())?;
    ws.name = name.clone();
    ws.color = draft.color.clone().filter(|c| !c.is_empty());
    ws.description = draft.description.trim().to_string();
    ws.profile = draft.profile.clone().filter(|p| !p.is_empty());
    let gone: Vec<PathBuf> = ws
        .repos
        .iter()
        .filter(|r| {
            !draft
                .repos
                .iter()
                .any(|d| gitpoulpi_session::same_repo_path(d, r))
        })
        .cloned()
        .collect();
    for path in gone {
        ws.remove_repo(&path);
    }
    for path in &draft.repos {
        ws.add_repo(path, origins.get(path).map(String::as_str));
    }
    if !store::save_in(config_dir, &all) {
        return Err(m::save_failed(
            Workspaces::file_in(config_dir).display().to_string(),
        ));
    }
    Ok((id, name, created))
}

/// Saves `draft`, reading the origin of each repository the workspace does not know one for yet.
pub fn save(config_dir: &Path, draft: &Draft) -> Result<(String, String, bool), String> {
    let known = store::load_in(config_dir);
    let had = draft.id.as_deref().and_then(|id| known.get(id));
    let origins: HashMap<PathBuf, String> = draft
        .repos
        .iter()
        .filter(|p| !had.is_some_and(|w| w.remote_of(p).is_some()) && p.exists())
        .filter_map(|p| origin_of(p).map(|u| (p.clone(), u)))
        .collect();
    write_draft(config_dir, draft, &origins)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_stripped_from_a_recorded_url() {
        assert_eq!(
            without_userinfo("https://me:tok@host.example/o/r.git"),
            "https://host.example/o/r.git"
        );
        assert_eq!(
            without_userinfo("ssh://u@host.example/o/r.git"),
            "ssh://host.example/o/r.git"
        );
        assert_eq!(without_userinfo("https://host/o@x/r"), "https://host/o@x/r");
    }

    #[test]
    fn saving_a_draft_creates_then_edits_and_keeps_the_ids_stable() {
        let dir = tempfile::tempdir().unwrap();
        let a = dir.path().join("a");
        let b = dir.path().join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let mut origins = HashMap::new();
        origins.insert(a.clone(), "https://h/o/a.git".to_string());
        let draft = Draft {
            name: " Acme ".into(),
            color: Some("green".into()),
            description: "the stack".into(),
            profile: Some("work".into()),
            repos: vec![a.clone(), b.clone()],
            ..Draft::default()
        };
        let (id, name, created) = write_draft(dir.path(), &draft, &origins).unwrap();
        assert_eq!(
            (id.as_str(), name.as_str(), created),
            ("acme", "Acme", true)
        );
        let all = store::load_in(dir.path());
        let ws = all.get("acme").unwrap();
        assert_eq!(ws.repos, vec![a.clone(), b.clone()]);
        assert_eq!(ws.remote_of(&a), Some("https://h/o/a.git"));
        assert_eq!(ws.profile.as_deref(), Some("work"));

        let edit = Draft {
            id: Some("acme".into()),
            name: "Acme Corp".into(),
            repos: vec![a.clone()],
            ..Draft::default()
        };
        let (id, _, created) = write_draft(dir.path(), &edit, &HashMap::new()).unwrap();
        assert_eq!((id.as_str(), created), ("acme", false));
        let ws = store::load_in(dir.path()).get("acme").unwrap().clone();
        assert_eq!(ws.name, "Acme Corp");
        assert_eq!(ws.repos, vec![a.clone()]);
        assert_eq!(ws.profile, None);
        assert_eq!(
            ws.remote_of(&a),
            Some("https://h/o/a.git"),
            "a kept URL stays"
        );
    }

    #[test]
    fn a_name_must_be_new_and_not_empty() {
        let taken = vec!["Acme".to_string()];
        assert!(name_problem("  ", &taken).is_some());
        assert!(name_problem("acme", &taken).is_some());
        assert!(name_problem("Beta", &taken).is_none());
    }
}
