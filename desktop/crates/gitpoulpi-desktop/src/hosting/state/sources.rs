//! The sources this repository remembers: which profile the PULL REQUESTS and ISSUES lists read from,
//! kept in the repository's own state file and applied to the snapshot on screen at once.

use std::path::PathBuf;

use gitpoulpi_link::hosting_task::IssuesTarget;

use super::HostingUi;

impl HostingUi {
    fn state_path(&self) -> PathBuf {
        gitpoulpi_link::repo_state_path::repo_state_path(self.repo_root())
    }

    fn edit_state(&self, f: impl FnOnce(&mut gitpoulpi_session::RepoState)) {
        let path = self.state_path();
        let mut state = gitpoulpi_session::RepoState::load(&path).unwrap_or_default();
        f(&mut state);
        let _ = state.save(&path);
    }

    /// Pins the integration profile this repository uses, or clears the pin.
    pub fn pin_profile(&mut self, id: Option<String>) {
        let value = id.clone();
        self.edit_state(|s| s.hosting_integration = value);
        self.override_id = id;
        self.demand();
    }

    /// Points the ISSUES section at `project` of `profile_id`: remembered for this repository, shown at
    /// once, and asked again.
    pub fn set_issues_source(&mut self, profile_id: &str, project: String) {
        let filter = self
            .issues_source
            .as_ref()
            .filter(|s| s.integration == profile_id && s.project == project)
            .and_then(|s| s.filter.clone());
        let source = gitpoulpi_session::IssuesSource {
            integration: profile_id.to_string(),
            project: project.clone(),
            filter,
        };
        let saved = source.clone();
        self.edit_state(|s| s.issues_source = Some(saved));
        self.issues_source = Some(source);
        if let Some(snap) = self.snapshot.as_mut() {
            if let Some(profile) = snap.issue_profiles.iter().find(|p| p.id == profile_id) {
                snap.issues_target = Some(IssuesTarget {
                    profile: profile.clone(),
                    project,
                    chosen: true,
                });
                snap.issues.clear();
                snap.issues_problem = None;
            }
        }
        self.issue_query.clear();
        self.demand();
    }

    /// Points the PULL REQUESTS section at `project` of `profile_id`.
    pub fn set_pulls_source(&mut self, profile_id: &str, project: String) {
        let source = gitpoulpi_session::IssuesSource {
            integration: profile_id.to_string(),
            project: project.clone(),
            filter: None,
        };
        let saved = source.clone();
        self.edit_state(|s| {
            s.pulls_source = Some(saved);
            // The pick is the pin: the older pinned profile would out-rank nothing, keep them in step.
            s.hosting_integration = None;
        });
        self.pulls_source = Some(source);
        self.override_id = None;
        if let Some(snap) = self.snapshot.as_mut() {
            if let Some(profile) = snap.pull_profiles.iter().find(|p| p.id == profile_id) {
                snap.pulls_target = Some(IssuesTarget {
                    profile: profile.clone(),
                    project: project.clone(),
                    chosen: true,
                });
                snap.prs.clear();
                snap.head_pr = None;
                snap.problem = None;
                snap.profile_id = (!project.is_empty()).then(|| profile_id.to_string());
                snap.project = project;
                snap.can_pulls = snap.profile_id.is_some();
                snap.kind = Some(profile.kind);
                snap.profile_label = profile.label.clone();
            }
        }
        self.pr_query.clear();
        self.demand();
    }

    /// Unlinks the PULL REQUESTS section (and any pinned profile).
    pub fn clear_pulls_source(&mut self) {
        self.edit_state(|s| {
            s.pulls_source = None;
            s.hosting_integration = None;
        });
        self.pulls_source = None;
        self.override_id = None;
        if let Some(snap) = self.snapshot.as_mut() {
            snap.pulls_target = None;
            snap.profile_id = None;
            snap.can_pulls = false;
            snap.prs.clear();
            snap.head_pr = None;
            snap.problem = None;
        }
        self.pr_query.clear();
        self.demand();
    }

    /// Drops this repository's chosen issue source; the remotes only suggest, they never re-link.
    pub fn clear_issues_source(&mut self) {
        self.edit_state(|s| s.issues_source = None);
        self.issues_source = None;
        if let Some(snap) = self.snapshot.as_mut() {
            snap.issues_target = None;
            snap.issues.clear();
            snap.issues_problem = None;
        }
        self.issue_query.clear();
        self.demand();
    }

    /// Saves the issue source's extra query (`None` clears it), asks the host again and answers the line to
    /// say.
    pub fn set_issue_query(&mut self, query: Option<String>) -> String {
        let source = self.issues_source.clone();
        let q = query.clone();
        self.edit_state(|s| {
            if s.issues_source.is_none() {
                s.issues_source = source;
            }
            if let Some(src) = s.issues_source.as_mut() {
                src.filter = q;
            }
        });
        if let Some(source) = self.issues_source.as_mut() {
            source.filter = query.clone();
        }
        self.demand();
        match query {
            Some(q) => gitpoulpi_i18n::msg::hosting_ui::issue_query_set(q),
            None => gitpoulpi_i18n::msg::hosting_ui::ISSUE_QUERY_CLEARED
                .get()
                .to_string(),
        }
    }

    pub fn pulls_linked(&self) -> bool {
        self.pulls_source.is_some() || self.override_id.is_some()
    }

    pub fn issues_linked(&self) -> bool {
        self.issues_source.is_some()
    }

    pub fn issues_source(&self) -> Option<&gitpoulpi_session::IssuesSource> {
        self.issues_source.as_ref()
    }
}
