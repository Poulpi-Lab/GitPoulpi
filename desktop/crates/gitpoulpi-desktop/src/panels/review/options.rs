//! The "Review options" dialog: what one draft run is given besides the diff (the terminal UI's
//! `review_view/options.rs`). `Draft review` (`s`, the palette row, the bar's button) opens it prefilled
//! with the defaults, the global `[ai.review]` table with the repository's own values over it, and Run
//! starts the draft. Every choice is for that run only, unless "Save as this repository's defaults" is
//! ticked: then the values are also kept in the repository's state file, or in `remote-reviews.toml` for a
//! request reviewed without a clone.
//!
//! The reading and writing of the defaults and the decision of what to pin are restated from the
//! terminal UI (the data is `gitpoulpi_config::RepoAiReview` / `AiReviewContext`, the files are the
//! session crate's).

use gitpoulpi_config::{AiReviewContext, RepoAiReview, RunInRepo};
use gitpoulpi_i18n::msg::review_options as msg;

use crate::form_dialog::{ComboOption, Field, FormSpec, Values};

/// What the dialog starts from, and what it needs to know about the run.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Defaults {
    pub global: AiReviewContext,
    /// The repository's (or the project's) own values.
    pub own: RepoAiReview,
    /// Why "run the agent in the repository" cannot be chosen (an HTTP profile, or no clone).
    pub run_blocked: Option<String>,
    /// The profile's own working folder is the repository: with "Profile setting" the agent reads the files
    /// by itself.
    pub profile_in_repository: bool,
    /// The folder name of a clone's state file (`session.per_repo_state_dir`).
    pub state_dir: String,
    /// The clone's root, where a chosen file is stored relative to.
    pub repo_root: Option<std::path::PathBuf>,
}

impl Defaults {
    /// The values the dialog shows: the repository's over the global ones.
    pub fn shown(&self) -> AiReviewContext {
        AiReviewContext {
            run_in_repository: self
                .own
                .run_in_repository
                .unwrap_or(self.global.run_in_repository),
            include_claude_md: self
                .own
                .include_claude_md
                .unwrap_or(self.global.include_claude_md),
            include_agents_md: self
                .own
                .include_agents_md
                .unwrap_or(self.global.include_agents_md),
            extra_file: self
                .own
                .extra_choice()
                .unwrap_or_else(|| self.global.extra_file.clone())
                .trim()
                .to_string(),
        }
    }
}

/// Reads the defaults for the review of a request: the global `[ai.review]` table, the repository's own
/// values and what the AI profile of the code review allows. Small files, read when the dialog opens.
pub fn load_defaults(
    repo_root: Option<&std::path::Path>,
    remote_file: Option<&std::path::Path>,
    remote_key: &str,
) -> Defaults {
    use gitpoulpi_config::{AgentWorkdir, AiAction, AiProviderKind};
    use gitpoulpi_session::{RemoteReviews, RepoState};
    let Ok(settings) = gitpoulpi_config::Settings::resolve_ambient() else {
        return Defaults::default();
    };
    let config = settings.config();
    let ai = &config.ai;
    let state_dir = config.session.per_repo_state_dir.clone();
    let state = repo_root
        .map(|root| RepoState::load(&RepoState::path_for(root, &state_dir)).unwrap_or_default());
    let own = match (&state, remote_file) {
        (Some(state), _) => state.preferences.ai_review.clone(),
        (None, Some(file)) => RemoteReviews::load(file)
            .ai_review
            .get(remote_key)
            .cloned()
            .unwrap_or_default(),
        (None, None) => RepoAiReview::default(),
    };
    // The profile the review will use: the repository's choice, else the action's, else the default one.
    let from_repo = state
        .as_ref()
        .and_then(|s| s.preferences.ai_override(AiAction::CodeReview.key(), ai))
        .map(|o| o.profile)
        .filter(|id| !id.is_empty());
    let id = from_repo
        .or_else(|| Some(ai.actions.get(AiAction::CodeReview).profile.clone()))
        .filter(|id| !id.is_empty())
        .unwrap_or_else(|| ai.default_profile.clone());
    let profile = ai
        .profile(&id)
        .or_else(|| ai.profile(&ai.default_profile))
        .or_else(|| ai.profiles.first());
    let local = profile.is_some_and(|p| p.kind == AiProviderKind::LocalAgent);
    let run_blocked = if repo_root.is_none() {
        Some(msg::WHY_API.get().to_string())
    } else if profile.is_some() && !local {
        Some(msg::WHY_HTTP.get().to_string())
    } else {
        None
    };
    Defaults {
        global: ai.review.clone(),
        own,
        run_blocked,
        profile_in_repository: local
            && profile.is_some_and(|p| p.workdir == AgentWorkdir::Repository),
        state_dir,
        repo_root: repo_root.map(std::path::Path::to_path_buf),
    }
}

/// Keeps `values` as the repository's own review defaults: in a clone's state file, else in the project's
/// entry of `remote-reviews.toml`.
pub fn save_defaults(
    repo_root: Option<&std::path::Path>,
    remote_file: Option<&std::path::Path>,
    remote_key: &str,
    state_dir: &str,
    values: &RepoAiReview,
) -> Result<(), String> {
    use gitpoulpi_session::{RemoteReviews, RepoState};
    match (repo_root, remote_file) {
        (Some(root), _) => {
            let path = RepoState::path_for(root, state_dir);
            let mut state = RepoState::load(&path).map_err(|e| e.to_string())?;
            state.preferences.ai_review = values.clone();
            state.save(&path).map_err(|e| e.to_string())
        }
        (None, Some(file)) => {
            let mut all = RemoteReviews::load(file);
            if values.is_empty() {
                all.ai_review.remove(remote_key);
            } else {
                all.ai_review.insert(remote_key.to_string(), values.clone());
            }
            all.save(file).map_err(|e| e.to_string())
        }
        (None, None) => Err(msg::NO_PLACE.get().to_string()),
    }
}

/// What the reviewer decided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    /// The values of this run (every field set; the run choice is left unset when it cannot be made).
    pub per_run: RepoAiReview,
    /// Also keep them as the repository's defaults.
    pub save: Option<RepoAiReview>,
    /// Where a clone's state file lives (`session.per_repo_state_dir`).
    pub state_dir: String,
}

/// Where each field sits in the form.
#[derive(Debug, Clone, Copy)]
struct Layout {
    run: Option<usize>,
    claude: usize,
    agents: usize,
    extra: usize,
    no_extra: usize,
    save: usize,
}

fn layout(defaults: &Defaults) -> Layout {
    let at = usize::from(defaults.run_blocked.is_none());
    Layout {
        run: defaults.run_blocked.is_none().then_some(0),
        claude: at,
        agents: at + 1,
        extra: at + 2,
        no_extra: at + 3,
        save: at + 4,
    }
}

/// The index of the "extra file" text field (where Browse puts the chosen file).
pub fn extra_field(defaults: &Defaults) -> usize {
    layout(defaults).extra
}

fn run_options() -> Vec<(RunInRepo, String)> {
    vec![
        (RunInRepo::Profile, msg::RUN_PROFILE.get().to_string()),
        (RunInRepo::Yes, msg::RUN_YES.get().to_string()),
        (RunInRepo::No, msg::RUN_NO.get().to_string()),
    ]
}

/// The form: the run choice (when it can be made), the two convention files, the extra file and the save box.
pub fn form_spec(defaults: &Defaults) -> FormSpec {
    let shown = defaults.shown();
    let at = layout(defaults);
    let mut fields = Vec::new();
    if at.run.is_some() {
        // The terminal UI's dropdown (three values), each row standing for its position.
        let options = run_options();
        let selected = options
            .iter()
            .position(|(r, _)| *r == shown.run_in_repository)
            .unwrap_or(0);
        fields.push(Field::combo(
            msg::RUN_LABEL.get(),
            "",
            options
                .into_iter()
                .enumerate()
                .map(|(i, (_, text))| ComboOption::new(text, i.to_string()))
                .collect(),
            &selected.to_string(),
            false,
        ));
    }
    let in_repo = defaults.run_blocked.is_none()
        && match shown.run_in_repository {
            RunInRepo::Yes => true,
            RunInRepo::No => false,
            RunInRepo::Profile => defaults.profile_in_repository,
        };
    let note = |name: &str| {
        if in_repo {
            format!("{name} ({})", msg::READS_ITSELF.get())
        } else {
            name.to_string()
        }
    };
    let no_extra = defaults.own.extra_choice().is_some_and(|f| f.is_empty());
    fields.push(Field::check(note("CLAUDE.md"), shown.include_claude_md)); // i18n-english
    fields.push(Field::check(note("AGENTS.md"), shown.include_agents_md)); // i18n-english
    fields.push(Field::text(
        msg::EXTRA_LABEL.get(),
        if no_extra {
            msg::EXTRA_NONE
        } else {
            msg::EXTRA_PLACEHOLDER
        },
        if no_extra { "" } else { &shown.extra_file },
    ));
    fields.push(Field::check(
        gitpoulpi_i18n::msg::review_options::NO_EXTRA_LABEL.get(),
        no_extra,
    ));
    fields.push(Field::check(msg::SAVE_DEFAULTS.get(), false));
    FormSpec {
        title: format!("{} {}", crate::agent_view::SPARK, msg::TITLE.get()),
        intro: defaults.run_blocked.clone().into_iter().collect(),
        fields,
        submit: msg::RUN.get().to_string(),
        cancel: gitpoulpi_i18n::msg::review_view::CANCEL.get().to_string(),
    }
}

/// `value` as the repository's own entry: set when it differs from the global one or was already set.
fn pin<T: PartialEq>(value: T, global: T, own: Option<T>) -> Option<T> {
    if value != global || own.is_some() {
        Some(value)
    } else {
        None
    }
}

/// What the reviewer decided, from what the form holds.
pub fn choice_of(defaults: &Defaults, values: &Values) -> Choice {
    let at = layout(defaults);
    let blocked = defaults.run_blocked.is_some();
    let run = at
        .run
        .and_then(|i| values.text(i).parse::<usize>().ok())
        .and_then(|i| run_options().get(i).map(|(r, _)| *r))
        .unwrap_or(defaults.shown().run_in_repository);
    let no_extra = values.check(at.no_extra);
    let extra = if no_extra {
        String::new()
    } else {
        values.text(at.extra).trim().to_string()
    };
    let claude = values.check(at.claude);
    let agents = values.check(at.agents);
    // An empty field is "none" here: the dialog starts from what the run would inherit.
    let none = extra.is_empty();
    let per_run = RepoAiReview {
        run_in_repository: (!blocked).then_some(run),
        include_claude_md: Some(claude),
        include_agents_md: Some(agents),
        extra_file: (!none).then(|| extra.clone()),
        no_extra_file: none.then_some(true),
    };
    let save = values.check(at.save).then(|| {
        // A field is pinned for the repository when it differs from the global value or the repository
        // already had its own: a value that merely agrees with the global one keeps following it.
        let (global, own) = (&defaults.global, &defaults.own);
        let (extra_file, no_extra_file) =
            if extra == global.extra_file.trim() && own.extra_choice().is_none() {
                (None, None)
            } else if none {
                (None, Some(true))
            } else {
                (Some(extra.clone()), None)
            };
        RepoAiReview {
            run_in_repository: if blocked {
                own.run_in_repository
            } else {
                pin(run, global.run_in_repository, own.run_in_repository)
            },
            include_claude_md: pin(claude, global.include_claude_md, own.include_claude_md),
            include_agents_md: pin(agents, global.include_agents_md, own.include_agents_md),
            extra_file,
            no_extra_file,
        }
    });
    Choice {
        per_run,
        save,
        state_dir: defaults.state_dir.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn defaults() -> Defaults {
        Defaults {
            global: AiReviewContext {
                run_in_repository: RunInRepo::Profile,
                include_claude_md: true,
                include_agents_md: true,
                extra_file: "docs/R.md".into(),
            },
            ..Defaults::default()
        }
    }

    fn values(d: &Defaults, edit: impl Fn(&mut Values, Layout)) -> Values {
        let spec = form_spec(d);
        let mut v = Values::default();
        for f in &spec.fields {
            match f {
                Field::Text { value, .. } => {
                    v.texts.push(value.clone());
                    v.checks.push(false);
                    v.choices.push(0);
                }
                Field::Check { checked, .. } => {
                    v.texts.push(String::new());
                    v.checks.push(*checked);
                    v.choices.push(0);
                }
                Field::Combo { value, .. } => {
                    v.texts.push(value.clone());
                    v.checks.push(false);
                    v.choices.push(0);
                }
                _ => {}
            }
        }
        edit(&mut v, layout(d));
        v
    }

    #[test]
    fn the_form_starts_from_the_global_defaults_and_a_run_is_for_that_run_only() {
        let mut d = defaults();
        d.repo_root = Some("/r".into());
        let v = values(&d, |_, _| {});
        assert_eq!(v.text(extra_field(&d)), "docs/R.md");
        let c = choice_of(&d, &v);
        assert_eq!(c.per_run.extra_file.as_deref(), Some("docs/R.md"));
        assert_eq!(c.per_run.run_in_repository, Some(RunInRepo::Profile));
        assert!(c.save.is_none(), "nothing is kept unless asked");
    }

    #[test]
    fn saving_pins_only_what_differs_from_the_global_defaults() {
        let d = defaults();
        let v = values(&d, |v, at| {
            v.checks[at.claude] = false;
            v.checks[at.save] = true;
        });
        let kept = choice_of(&d, &v).save.expect("kept");
        assert_eq!(kept.include_claude_md, Some(false), "differs: pinned");
        assert_eq!(kept.include_agents_md, None, "agrees: keeps following");
        assert_eq!(kept.extra_file, None, "the global extra file is not pinned");
    }

    #[test]
    fn no_extra_file_and_a_blocked_run_choice_shape_the_run() {
        let mut d = defaults();
        d.run_blocked = Some("why".into());
        assert!(layout(&d).run.is_none(), "no run field when it is blocked");
        let v = values(&d, |v, at| v.checks[at.no_extra] = true);
        let c = choice_of(&d, &v);
        assert_eq!(c.per_run.run_in_repository, None);
        assert_eq!(c.per_run.no_extra_file, Some(true));
        assert_eq!(c.per_run.extra_file, None);
    }
}
