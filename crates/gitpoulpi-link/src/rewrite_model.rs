//! The history-rewrite workbench's model, frontend-neutral: what the run on
//! screen is doing, how the plan relates to the recipe, why Apply is not
//! available, what a refusal from the daemon does to the screen, and where
//! recipes are saved.
//!
//! The recipe's rules are in [`crate::rewrite_rules`], the scope bar in
//! `gitpoulpi_app::rewrite_scope`. A frontend keeps one [`Run`], one
//! [`PlanState`] and the open [`Question`], asks [`apply_blocker`] for the
//! footer line, passes every daemon failure through [`classify_error`] and
//! applies the [`ErrorEffect`] it gets, and saves and lists recipes with
//! [`save_recipe`] and [`saved_recipes`].

use std::path::PathBuf;
use std::time::Instant;

use gitpoulpi_core::domain::rewrite::{
    script::parse_script_failure, PathMove, Recipe, RewriteOutcome, RewritePlan, RewriteProgress,
    RewriteRefusal, RuleKind,
};
use gitpoulpi_core::domain::{short, Oid};
use gitpoulpi_core::Error as CoreError;
use gitpoulpi_i18n::msg::rewrite_view as t;
use gitpoulpi_session::RecipePlace;

use crate::client::error_text;
use crate::rewrite_rules::Validation;
use crate::Reply;

/// How the plan on screen relates to the recipe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanState {
    /// No preview yet.
    None,
    /// The plan is the recipe's.
    Current,
    /// The recipe changed since: Preview again before Apply.
    OutOfDate,
    /// The repository changed since (the daemon said so, or the run is gone).
    Stale,
}

/// What the daemon is doing for this window.
#[derive(Default)]
pub enum Run {
    #[default]
    Idle,
    Previewing {
        reply: Reply<RewritePlan>,
        since: Instant,
        /// The daemon job, known from the first progress report.
        job: Option<u64>,
        progress: Option<RewriteProgress>,
    },
    Applying {
        reply: Reply<RewriteOutcome>,
        since: Instant,
    },
    /// An apply finished: the result panel replaces the preview.
    Done(RewriteOutcome),
}

impl Run {
    /// A preview or an apply is on its way.
    pub fn is_busy(&self) -> bool {
        matches!(self, Run::Previewing { .. } | Run::Applying { .. })
    }
}

/// What the question "trust this script?" goes on to do once answered yes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterTrust {
    Preview,
    Test,
}

/// A question the run waits on. There is no default answer to any of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Question {
    /// Signed commits change: strip, re-sign the signed ones, or re-sign all.
    /// `count` is how many, when the daemon said.
    Signatures { count: Option<u64>, cursor: usize },
    /// How the subdirectory is extracted.
    ExtractMode { cursor: usize },
    /// The run moves refs that are already on a remote.
    ConfirmPushed { prompt: String },
    /// An external script (not sandboxed) that nobody trusted yet: trust it
    /// (kept for its exact text) or not. No answer is preselected.
    TrustScript {
        hash: String,
        then: AfterTrust,
        cursor: Option<usize>,
    },
}

/// A line under the preview: information or a refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub text: String,
    pub error: bool,
}

impl Notice {
    fn info(text: String) -> Self {
        Self { text, error: false }
    }

    fn error(text: String) -> Self {
        Self { text, error: true }
    }
}

/// A refusal that has more to say than a line: what is in the way, as a
/// list, shown in the preview pane until something changes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    pub kind: RewriteRefusal,
    /// The paths or names the daemon listed, one per line.
    pub lines: Vec<String>,
}

/// The first reason Apply is not available, `None` when it is: the footer
/// shows it while Apply is disabled. `busy` is anything running in the
/// workbench (the run, a scan, an analysis, a push).
pub fn apply_blocker(
    busy: bool,
    validation: &Validation,
    plan: Option<&RewritePlan>,
    state: PlanState,
) -> Option<String> {
    if busy {
        return Some(t::B_BUSY.get().to_string());
    }
    if let Validation::Invalid { text, .. } = validation {
        return Some(text.clone());
    }
    match (plan, state) {
        (None, _) | (_, PlanState::None) => Some(t::B_PREVIEW_FIRST.get().to_string()),
        (Some(_), PlanState::OutOfDate) => Some(t::B_PREVIEW_AGAIN.get().to_string()),
        (Some(_), PlanState::Stale) => Some(t::B_STALE.get().to_string()),
        (Some(plan), PlanState::Current) => {
            (plan.counts.commits_changed == 0).then(|| t::B_NOTHING_CHANGES.get().to_string())
        }
    }
}

/// The leading number of the daemon's "N signed commits would be rewritten".
fn leading_count(detail: &str) -> Option<u64> {
    detail.split_whitespace().next()?.parse().ok()
}

/// A refused script as the panel and the table word it: the commit it failed
/// on (short id) when there is one, and the reason.
pub fn failure_lines(detail: &str) -> (Option<Oid>, Vec<String>) {
    let (commit, reason) = parse_script_failure(detail);
    let mut lines = Vec::new();
    match commit {
        Some(oid) => lines.push(format!(
            "{}: {}",
            short(oid),
            reason.lines().next().unwrap_or("")
        )),
        None => lines.extend(reason.lines().map(str::to_string)),
    }
    (commit, lines)
}

/// What a refusal or failure from the daemon does to the screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorEffect {
    /// Open this question (the run goes on once it is answered).
    Ask(Question),
    /// The repository changed since the preview: mark the plan
    /// [`PlanState::Stale`] and show the line.
    Stale(Notice),
    /// Show the refusal in the preview pane, and the line.
    Refused { refusal: Refusal, notice: Notice },
    /// A finding id the history no longer holds: the secrets scan is old.
    SecretsScanStale(Notice),
    /// A protected ref was refused: remember it (the host's how-to is the
    /// way out) and show the line.
    ProtectedRefused(Notice),
    /// Only a line (information for a cancel, an error otherwise).
    Notice(Notice),
}

/// Sorts a daemon failure into what the screen does about it. `scan_present`
/// is whether the Secrets tab holds a scan result (a refused finding id then
/// means the scan is old).
pub fn classify_error(error: &CoreError, scan_present: bool) -> ErrorEffect {
    use gitpoulpi_core::TypedError as T;
    let text = || error_text::error_text(error);
    match error.typed() {
        Some(T::RewriteRefused(RewriteRefusal::SignatureChoiceNeeded, detail)) => {
            ErrorEffect::Ask(Question::Signatures {
                count: leading_count(&detail),
                cursor: 0,
            })
        }
        Some(T::RewriteRefused(RewriteRefusal::ExtractModeNeeded, _)) => {
            ErrorEffect::Ask(Question::ExtractMode { cursor: 0 })
        }
        Some(T::RewriteRefused(RewriteRefusal::ScriptNotTrusted, detail)) => {
            ErrorEffect::Ask(Question::TrustScript {
                hash: detail,
                then: AfterTrust::Preview,
                cursor: None,
            })
        }
        Some(T::RewriteRefused(RewriteRefusal::Stale, _)) => {
            ErrorEffect::Stale(Notice::error(t::B_STALE.get().to_string()))
        }
        Some(T::RewriteRefused(
            kind @ (RewriteRefusal::DirtyPathsTouched
            | RewriteRefusal::CheckedOutElsewhere
            | RewriteRefusal::LfsObjectsMissing
            | RewriteRefusal::PartialClone
            | RewriteRefusal::PathCollision),
            detail,
        )) => ErrorEffect::Refused {
            refusal: Refusal {
                kind,
                lines: detail
                    .lines()
                    // The collision's first line only counts them.
                    .skip(usize::from(kind == RewriteRefusal::PathCollision))
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string)
                    .collect(),
            },
            notice: Notice::error(error_text::rewrite_refusal(kind).get().to_string()),
        },
        Some(T::RewriteRefused(RewriteRefusal::ScriptFailed, detail)) => {
            let (_, lines) = failure_lines(&detail);
            ErrorEffect::Refused {
                refusal: Refusal {
                    kind: RewriteRefusal::ScriptFailed,
                    lines,
                },
                notice: Notice::error(text()),
            }
        }
        Some(T::RewriteRefused(RewriteRefusal::InvalidRule, _)) if scan_present => {
            ErrorEffect::SecretsScanStale(Notice::error(text()))
        }
        Some(T::NeedsConfirmation(prompt)) => ErrorEffect::Ask(Question::ConfirmPushed { prompt }),
        Some(T::RewriteRefused(RewriteRefusal::ProtectedRef, _)) => {
            ErrorEffect::ProtectedRefused(Notice::error(text()))
        }
        Some(T::Canceled { .. }) => {
            ErrorEffect::Notice(Notice::info(t::PREVIEW_CANCELED.get().to_string()))
        }
        _ => ErrorEffect::Notice(Notice::error(text())),
    }
}

// ------------------------------------------------------------- recipes

/// A saved recipe offered by Load.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedRecipe {
    pub name: String,
    pub place: RecipePlace,
    pub path: PathBuf,
}

/// Where recipes are saved.
#[derive(Debug, Clone, Default)]
pub struct RecipeStore {
    pub repo_root: PathBuf,
    /// The user's config dir (`None` when the OS gave none: only-for-me
    /// saves are then refused).
    pub config_dir: Option<PathBuf>,
}

impl RecipeStore {
    /// The folder of `place`, `None` for the user's when there is no config dir.
    pub fn dir(&self, place: RecipePlace) -> Option<PathBuf> {
        match place {
            RecipePlace::Shared => Some(gitpoulpi_session::shared_recipes_dir(&self.repo_root)),
            RecipePlace::Mine => self
                .config_dir
                .as_deref()
                .map(gitpoulpi_session::my_recipes_dir),
        }
    }
}

/// The recipe as it is written to disk: no secret, no answer of a run.
pub fn recipe_for_disk(recipe: &Recipe) -> Recipe {
    let mut recipe = recipe.saved();
    recipe.options.signatures = None;
    for rule in &mut recipe.rules {
        if let RuleKind::MovePaths(PathMove::ExtractSubdir { mode, .. }) = &mut rule.kind {
            *mode = None;
        }
    }
    recipe
}

/// Writes the recipe to the shared or the user's recipes and says what
/// happened. A recipe needs a name; secret values and the answers of a run are
/// not written.
pub fn save_recipe(store: &RecipeStore, place: RecipePlace, recipe: &Recipe) -> Notice {
    if recipe.name.trim().is_empty() {
        return Notice::error(t::E_NAME_NEEDED.get().to_string());
    }
    let Some(dir) = store.dir(place) else {
        return Notice::error(t::E_NO_CONFIG_DIR.get().to_string());
    };
    match gitpoulpi_session::save_recipe(&dir, place, &recipe_for_disk(recipe)) {
        Ok(path) => {
            let shown = path.display();
            Notice::info(if recipe.holds_secrets() {
                t::saved_without_secrets(shown)
            } else {
                match place {
                    RecipePlace::Shared => t::saved_shared(shown),
                    RecipePlace::Mine => t::saved_mine(shown),
                }
            })
        }
        Err(error) => Notice::error(t::save_failed(error)),
    }
}

/// Every saved recipe: the repository's, then the user's.
pub fn saved_recipes(store: &RecipeStore) -> Vec<SavedRecipe> {
    let mut out = Vec::new();
    for place in [RecipePlace::Shared, RecipePlace::Mine] {
        if let Some(dir) = store.dir(place) {
            out.extend(
                gitpoulpi_session::list_recipes(&dir)
                    .into_iter()
                    .map(|e| SavedRecipe {
                        name: e.name,
                        place,
                        path: e.path,
                    }),
            );
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::rewrite::{Counts, PlanDigest, Rule, RunId, Scope};

    fn recipe(name: &str) -> Recipe {
        Recipe::new(
            name,
            Scope::CurrentBranch { since: None },
            vec![Rule::new(RuleKind::CommitterFromAuthor)],
        )
    }

    fn plan(changed: u64) -> RewritePlan {
        RewritePlan {
            run: RunId("r".into()),
            digest: PlanDigest("d".into()),
            counts: Counts {
                commits_changed: changed,
                ..Counts::default()
            },
            refs: Vec::new(),
            warnings: Vec::new(),
            per_rule: Vec::new(),
            rows: Vec::new(),
        }
    }

    #[test]
    fn apply_is_blocked_until_a_current_plan_changes_something() {
        let ok = Validation::Ok;
        let blocked = |busy, plan: Option<&RewritePlan>, state| {
            apply_blocker(busy, &ok, plan, state).is_some()
        };
        assert!(blocked(true, None, PlanState::Current));
        assert!(blocked(false, None, PlanState::None));
        let p = plan(2);
        assert!(blocked(false, Some(&p), PlanState::OutOfDate));
        assert!(blocked(false, Some(&p), PlanState::Stale));
        assert!(!blocked(false, Some(&p), PlanState::Current));
        let nothing = plan(0);
        assert!(blocked(false, Some(&nothing), PlanState::Current));
    }

    fn refused(kind: RewriteRefusal, detail: &str) -> CoreError {
        CoreError::RewriteRefused(kind, detail.to_string())
    }

    #[test]
    fn a_refusal_becomes_a_question_a_stale_marker_or_a_listed_refusal() {
        let sign = classify_error(
            &refused(RewriteRefusal::SignatureChoiceNeeded, "3 signed"),
            false,
        );
        assert_eq!(
            sign,
            ErrorEffect::Ask(Question::Signatures {
                count: Some(3),
                cursor: 0
            })
        );
        assert!(matches!(
            classify_error(&refused(RewriteRefusal::Stale, ""), false),
            ErrorEffect::Stale(_)
        ));
        let ErrorEffect::Refused { refusal, .. } = classify_error(
            &refused(RewriteRefusal::PathCollision, "2 collide\n a/x\n b/x\n"),
            false,
        ) else {
            panic!("a collision lists its paths");
        };
        assert_eq!(refusal.lines, ["a/x", "b/x"], "the count line is skipped");
        let ErrorEffect::Ask(Question::TrustScript { hash, .. }) =
            classify_error(&refused(RewriteRefusal::ScriptNotTrusted, "abc"), false)
        else {
            panic!("an untrusted script asks");
        };
        assert_eq!(hash, "abc");
    }

    #[test]
    fn a_finding_the_history_lost_marks_the_scan_old_only_when_there_is_one() {
        let error = refused(RewriteRefusal::InvalidRule, "gone");
        assert!(matches!(
            classify_error(&error, true),
            ErrorEffect::SecretsScanStale(_)
        ));
        assert!(matches!(
            classify_error(&error, false),
            ErrorEffect::Notice(Notice { error: true, .. })
        ));
    }

    #[test]
    fn a_recipe_needs_a_name_and_is_listed_after_it_is_saved() {
        let dir = tempfile::tempdir().unwrap();
        let store = RecipeStore {
            repo_root: dir.path().to_path_buf(),
            config_dir: None,
        };
        assert!(save_recipe(&store, RecipePlace::Shared, &recipe(" ")).error);
        assert!(
            save_recipe(&store, RecipePlace::Mine, &recipe("named")).error,
            "no config dir: only-for-me saves are refused"
        );
        let saved = save_recipe(&store, RecipePlace::Shared, &recipe("named"));
        assert!(!saved.error, "{}", saved.text);
        let listed = saved_recipes(&store);
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "named");
        assert_eq!(listed[0].place, RecipePlace::Shared);
    }
}
