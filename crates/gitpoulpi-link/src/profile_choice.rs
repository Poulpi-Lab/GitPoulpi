//! Which profile signs a repository's commits, and the words for it: the
//! model behind the toolbar's profile field, shared by every frontend.
//!
//! **Who wins**: the by-hand choice of this repository, then the active
//! workspace's profile (the repository must be in it), then the global
//! default. [`ProfileChoice::shown_label`] says which one it is: "Work -
//! from workspace Acme". The choice is stored in the repository's own state
//! (`RepoPreferences::profile`), never the machine's global default.

use std::path::Path;

use gitpoulpi_config::Profile;
use gitpoulpi_i18n::msg::profile_bar as msg;

/// Where the profile in effect comes from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Source {
    /// This repository's own choice.
    Repository,
    /// The active workspace's default (its name).
    Workspace(String),
    /// `general.active_profile`.
    Global,
    /// No profile: the identity of the system's own configuration.
    None,
}

/// The inputs of the resolution.
#[derive(Debug, Clone, Default)]
pub struct ProfileChoice {
    pub profiles: Vec<Profile>,
    /// `general.active_profile`.
    pub global: String,
    /// This repository's own choice (`None` inherits).
    pub repo: Option<String>,
    /// The active workspace, when this repository is one of its members:
    /// its name and its default profile id.
    pub workspace: Option<(String, Option<String>)>,
}

impl ProfileChoice {
    pub fn find(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// The profile the *inherited* choice gives: the active workspace's
    /// default when it names an existing profile, else the global one.
    pub fn inherited(&self) -> (Option<&Profile>, Source) {
        if let Some((name, Some(id))) = &self.workspace {
            if let Some(p) = self.find(id) {
                return (Some(p), Source::Workspace(name.clone()));
            }
        }
        match self.find(&self.global) {
            Some(p) => (Some(p), Source::Global),
            None => (None, Source::None),
        }
    }

    /// The profile commits use here and where it comes from: the
    /// repository's choice if it still names a profile, else what is
    /// inherited.
    pub fn resolved(&self) -> (Option<&Profile>, Source) {
        match self.repo.as_deref().and_then(|id| self.find(id)) {
            Some(p) => (Some(p), Source::Repository),
            None => self.inherited(),
        }
    }

    pub fn effective(&self) -> Option<&Profile> {
        self.resolved().0
    }

    /// The label of the first ("inherit") row.
    pub fn default_label(&self) -> String {
        match self.inherited() {
            (Some(p), Source::Workspace(ws)) => {
                gitpoulpi_i18n::msg::workspaces::default_from_workspace(&p.name, ws)
            }
            (Some(p), _) => msg::default_named(&p.name),
            (None, _) => msg::DEFAULT_GIT.get().to_string(),
        }
    }

    /// The field's text: the repository's profile, else the inherited one
    /// with its source.
    pub fn shown_label(&self) -> String {
        match self.resolved() {
            (Some(p), Source::Repository) => p.name.clone(),
            (Some(p), Source::Workspace(ws)) => {
                gitpoulpi_i18n::msg::workspaces::from_workspace(&p.name, ws)
            }
            _ => self.default_label(),
        }
    }

    /// The workspace default applies here (so the field is worth showing
    /// even with a single profile).
    pub fn workspace_applies(&self) -> bool {
        matches!(self.inherited().1, Source::Workspace(_))
    }

    /// Two profiles or more, or a workspace's default is in effect: the
    /// field is worth showing.
    pub fn visible(&self) -> bool {
        self.profiles.len() >= 2 || self.workspace_applies()
    }

    /// The rows of the picker as `(label, value)`: "Default" (`""`), then
    /// every profile by id.
    pub fn options(&self) -> Vec<(String, String)> {
        let mut out = vec![(self.default_label(), String::new())];
        out.extend(self.profiles.iter().map(|p| (p.name.clone(), p.id.clone())));
        out
    }

    /// The value the picker opens on: the repository's own choice while it
    /// still names a profile, else the default row (`""`).
    pub fn selected_value(&self) -> String {
        self.repo
            .clone()
            .filter(|id| self.find(id).is_some())
            .unwrap_or_default()
    }
}

/// The repository's stored choice (`None`: inherits or unreadable).
pub fn stored(repo_root: &Path) -> Option<String> {
    gitpoulpi_session::RepoState::load(&crate::repo_state_path::repo_state_path(repo_root))
        .ok()
        .and_then(|state| state.preferences.profile)
}

/// Stores a pick (`None` = default) in the repository's state. `Err` is the
/// status line's complaint.
pub fn store(repo_root: &Path, choice: Option<&str>) -> Result<(), String> {
    let path = crate::repo_state_path::repo_state_path(repo_root);
    let mut state = gitpoulpi_session::RepoState::load(&path).map_err(|e| e.to_string())?;
    state.preferences.profile = choice.map(str::to_string);
    state.save(&path).map_err(|e| e.to_string())
}

/// The identity to offer writing into the repository's git config, when the
/// profile has a complete one.
pub fn identity_of(profile: Option<&Profile>) -> Option<(String, String)> {
    profile
        .filter(|p| !p.author_name.is_empty() && !p.author_email.is_empty())
        .map(|p| (p.author_name.clone(), p.author_email.clone()))
}

/// The status line's answer to a pick.
pub fn chosen_message(choice: Option<&str>, profile: Option<&Profile>) -> String {
    match (choice, profile) {
        (Some(_), Some(p)) => msg::set_only(&p.name),
        _ => msg::CLEARED.get().to_string(),
    }
}

/// The tooltip of the field.
pub fn tooltip() -> &'static str {
    msg::TOOLTIP.get()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_config::Config;
    use gitpoulpi_session::Workspace;

    fn profiles() -> Vec<Profile> {
        vec![Profile::new("home", "Home"), Profile::new("work", "Work")]
    }

    fn choice(active: &str) -> ProfileChoice {
        ProfileChoice {
            profiles: profiles(),
            global: active.into(),
            ..Default::default()
        }
    }

    fn id(c: &ProfileChoice) -> (String, Source) {
        let (p, s) = c.resolved();
        (p.unwrap().id.clone(), s)
    }

    #[test]
    fn who_wins_is_the_repository_then_the_workspace_then_the_global_default() {
        let mut cfg = Config {
            profiles: profiles(),
            ..Config::default()
        };
        cfg.general.active_profile = "home".into();
        let mut ws = Workspace {
            id: "acme".into(),
            name: "Acme".into(),
            profile: Some("work".into()),
            ..Workspace::default()
        };
        ws.repos.push("/r/in".into());
        let mut c = choice("home");
        let set = |c: &mut ProfileChoice, ws: &Workspace, repo: Option<&str>, member: &str| {
            c.repo = repo.map(str::to_string);
            c.workspace = ws
                .contains(Path::new(member))
                .then(|| (ws.name.clone(), ws.profile.clone()));
        };
        set(&mut c, &ws, None, "/r/out");
        assert_eq!(id(&c), ("home".into(), Source::Global));
        set(&mut c, &ws, None, "/r/in");
        assert_eq!(id(&c), ("work".into(), Source::Workspace("Acme".into())));
        assert_eq!(
            ws.profile_for(&cfg, Path::new("/r/in")).unwrap().id,
            "work",
            "the CLI's resolution agrees"
        );
        assert_eq!(c.shown_label(), "Work - from workspace Acme");
        assert_eq!(c.default_label(), "Default: Work (workspace Acme)");
        set(&mut c, &ws, Some("home"), "/r/in");
        assert_eq!(id(&c), ("home".into(), Source::Repository));
        assert_eq!(c.shown_label(), "Home");
        ws.profile = Some("deleted".into());
        set(&mut c, &ws, None, "/r/in");
        assert_eq!(id(&c), ("home".into(), Source::Global));
    }

    #[test]
    fn a_stale_repository_choice_falls_back_and_the_field_needs_two_profiles() {
        let mut c = choice("home");
        c.repo = Some("work".into());
        assert_eq!(c.effective().unwrap().id, "work");
        assert_eq!(c.selected_value(), "work");
        c.repo = Some("gone".into());
        assert_eq!(c.effective().unwrap().id, "home");
        assert_eq!(c.selected_value(), "");
        assert!(c.visible());
        let rows = c.options();
        assert_eq!(rows[0].1, "");
        assert_eq!(rows.len(), 3);
        assert!(!ProfileChoice::default().visible());
    }

    #[test]
    fn the_answer_names_the_profile_or_says_cleared() {
        let home = Profile::new("home", "Home");
        assert_eq!(chosen_message(None, Some(&home)), msg::CLEARED.get());
        assert_eq!(
            chosen_message(Some("home"), Some(&home)),
            msg::set_only("Home")
        );
        assert_eq!(identity_of(Some(&home)), None);
    }
}
